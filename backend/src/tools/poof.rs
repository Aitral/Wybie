use crate::tools::http::{build_http_client, send_with_single_retry};
use crate::tools::{BgRemover, ToolError, ToolFuture};

pub const DEFAULT_POOF_URL: &str = "https://api.poof.bg/v1/remove";

const PNG_MAGIC: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
const DEFAULT_UPLOAD_FILENAME: &str = "prenda.png";
const POOF_FORMAT: &str = "png";
const API_KEY_HEADER: &str = "x-api-key";

/// Cliente HTTP para eliminar el fondo de prendas usando la API de Poof.bg.
#[derive(Clone)]
pub struct PoofClient {
    client: reqwest::Client,
    api_key: String,
    endpoint: String,
}

impl PoofClient {
    /// Crea un cliente apuntando al endpoint oficial de Poof.bg.
    pub fn new(api_key: String, timeout_secs: u64) -> Result<Self, ToolError> {
        Self::with_endpoint(api_key, DEFAULT_POOF_URL.to_string(), timeout_secs)
    }

    /// Crea un cliente apuntando a un endpoint personalizado (útil para pruebas locales).
    pub fn with_endpoint(
        api_key: String,
        endpoint: String,
        timeout_secs: u64,
    ) -> Result<Self, ToolError> {
        if api_key.trim().is_empty() {
            return Err(ToolError::new(
                "Falta configurar la clave de Poof.bg.",
                "api_key vacía al inicializar PoofClient",
            ));
        }
        if endpoint.trim().is_empty() {
            return Err(ToolError::new(
                "La URL del servicio de recorte es inválida.",
                "endpoint vacío al inicializar PoofClient",
            ));
        }

        let client = build_http_client(timeout_secs)?;
        Ok(Self {
            client,
            api_key,
            endpoint,
        })
    }

    fn build_multipart_form(&self, image_bytes: Vec<u8>, filename: String) -> reqwest::multipart::Form {
        let part = reqwest::multipart::Part::bytes(image_bytes).file_name(filename);
        reqwest::multipart::Form::new()
            .part("file", part)
            .text("format", POOF_FORMAT)
    }
}

impl BgRemover for PoofClient {
    fn remove_background(
        &self,
        image_bytes: Vec<u8>,
        filename: String,
    ) -> ToolFuture<'_, Vec<u8>> {
        Box::pin(async move {
            if image_bytes.is_empty() {
                return Err(ToolError::new(
                    "La imagen enviada está vacía.",
                    "image_bytes vacío en PoofClient::remove_background",
                ));
            }
            let response = self.send_request(&image_bytes, &normalize_filename(&filename)).await?;
            parse_poof_response(response).await
        })
    }
}

impl PoofClient {
    async fn send_request(
        &self,
        image_bytes: &[u8],
        safe_name: &str,
    ) -> Result<reqwest::Response, ToolError> {
        send_with_single_retry(|| {
            let form = self.build_multipart_form(image_bytes.to_vec(), safe_name.to_string());
            self.client
                .post(&self.endpoint)
                .header(API_KEY_HEADER, &self.api_key)
                .multipart(form)
                .send()
        })
        .await
        .map_err(|err| {
            ToolError::new(
                "No se pudo conectar con el servicio de recorte de fondo.",
                format!("Error de red en Poof.bg: {err}"),
            )
        })
    }
}

fn normalize_filename(filename: &str) -> String {
    let trimmed = filename.trim();
    if trimmed.is_empty() {
        return DEFAULT_UPLOAD_FILENAME.to_string();
    }
    trimmed.to_string()
}

async fn parse_poof_response(response: reqwest::Response) -> Result<Vec<u8>, ToolError> {
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(map_http_error(status, body));
    }

    let bytes = response.bytes().await.map_err(|err| {
        ToolError::new(
            "No se pudo leer la imagen recortada del servicio.",
            format!("Error leyendo bytes de Poof.bg: {err}"),
        )
    })?;

    if !bytes.starts_with(&PNG_MAGIC) {
        return Err(ToolError::new(
            "El servicio de recorte devolvió un archivo inválido.",
            format!("Respuesta de Poof.bg sin cabecera PNG ({} bytes)", bytes.len()),
        ));
    }

    Ok(bytes.to_vec())
}

fn map_http_error(status: reqwest::StatusCode, body: String) -> ToolError {
    let detail = format!("Poof.bg HTTP {}: {}", status.as_u16(), body);
    match status {
        reqwest::StatusCode::UNAUTHORIZED
        | reqwest::StatusCode::PAYMENT_REQUIRED
        | reqwest::StatusCode::FORBIDDEN => ToolError::new(
            "El servicio de recorte no tiene créditos o clave válida.",
            detail,
        ),
        reqwest::StatusCode::UNPROCESSABLE_ENTITY => ToolError::new(
            "No se pudo procesar la imagen para recortar el fondo.",
            detail,
        ),
        reqwest::StatusCode::TOO_MANY_REQUESTS | reqwest::StatusCode::SERVICE_UNAVAILABLE => {
            ToolError::new(
                "El servicio de recorte está temporalmente saturado. Intenta de nuevo en unos segundos.",
                detail,
            )
        }
        _ => ToolError::new(
            "El servicio de recorte devolvió un error inesperado.",
            detail,
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use axum::extract::{Multipart, State};
    use axum::http::{HeaderMap, StatusCode};
    use axum::routing::post;
    use axum::Router;

    use super::*;

    #[derive(Clone)]
    struct MockPoofState {
        calls: Arc<AtomicUsize>,
        captured_key: Arc<Mutex<Option<String>>>,
        captured_fields: Arc<Mutex<Vec<String>>>,
        mode: MockMode,
    }

    #[derive(Clone, Copy)]
    enum MockMode {
        OkPng,
        RetryOnceThenOk,
        Unauthorized401,
        InvalidNonPng,
    }

    fn sample_png() -> Vec<u8> {
        let mut bytes = PNG_MAGIC.to_vec();
        bytes.extend_from_slice(&[0x00, 0x01, 0x02, 0x03]);
        bytes
    }

    async fn mock_poof_handler(
        State(state): State<MockPoofState>,
        headers: HeaderMap,
        mut multipart: Multipart,
    ) -> (StatusCode, Vec<u8>) {
        let call_idx = state.calls.fetch_add(1, Ordering::SeqCst);
        let key = headers
            .get(API_KEY_HEADER)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        *state.captured_key.lock().unwrap() = key;

        let mut fields = Vec::new();
        while let Ok(Some(field)) = multipart.next_field().await {
            if let Some(name) = field.name() {
                fields.push(name.to_string());
            }
            let _ = field.bytes().await;
        }
        *state.captured_fields.lock().unwrap() = fields;

        match state.mode {
            MockMode::OkPng => (StatusCode::OK, sample_png()),
            MockMode::RetryOnceThenOk => {
                if call_idx == 0 {
                    (StatusCode::TOO_MANY_REQUESTS, b"rate limit".to_vec())
                } else {
                    (StatusCode::OK, sample_png())
                }
            }
            MockMode::Unauthorized401 => (StatusCode::UNAUTHORIZED, b"invalid key".to_vec()),
            MockMode::InvalidNonPng => (StatusCode::OK, b"not-a-png".to_vec()),
        }
    }

    async fn spawn_mock_server(mode: MockMode) -> (String, MockPoofState) {
        let state = MockPoofState {
            calls: Arc::new(AtomicUsize::new(0)),
            captured_key: Arc::new(Mutex::new(None)),
            captured_fields: Arc::new(Mutex::new(Vec::new())),
            mode,
        };
        let app = Router::new()
            .route("/v1/remove", post(mock_poof_handler))
            .with_state(state.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        (format!("http://{addr}/v1/remove"), state)
    }

    #[tokio::test]
    async fn returns_png_and_sends_api_key_and_multipart_fields() {
        let (endpoint, state) = spawn_mock_server(MockMode::OkPng).await;
        let client = PoofClient::with_endpoint("secret-poof".to_string(), endpoint, 5).unwrap();

        let result = client
            .remove_background(vec![1, 2, 3], "chamarra.jpg".to_string())
            .await
            .unwrap();

        assert_eq!(result, sample_png());
        assert_eq!(state.calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            state.captured_key.lock().unwrap().as_deref(),
            Some("secret-poof")
        );
        let fields = state.captured_fields.lock().unwrap().clone();
        assert!(fields.contains(&"file".to_string()));
        assert!(fields.contains(&"format".to_string()));
    }

    #[tokio::test]
    async fn retries_once_after_429_and_succeeds() {
        let (endpoint, state) = spawn_mock_server(MockMode::RetryOnceThenOk).await;
        let client = PoofClient::with_endpoint("secret-poof".to_string(), endpoint, 5).unwrap();

        let result = client
            .remove_background(vec![9, 8, 7], "foto.png".to_string())
            .await
            .unwrap();

        assert_eq!(result, sample_png());
        assert_eq!(state.calls.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn maps_401_to_safe_spanish_error() {
        let (endpoint, _) = spawn_mock_server(MockMode::Unauthorized401).await;
        let client = PoofClient::with_endpoint("bad-key".to_string(), endpoint, 5).unwrap();

        let err = client
            .remove_background(vec![1, 2], "foto.jpg".to_string())
            .await
            .unwrap_err();

        assert_eq!(
            err.user_message,
            "El servicio de recorte no tiene créditos o clave válida."
        );
        assert!(err.internal_detail.contains("401"));
    }

    #[tokio::test]
    async fn rejects_non_png_payload() {
        let (endpoint, _) = spawn_mock_server(MockMode::InvalidNonPng).await;
        let client = PoofClient::with_endpoint("secret-poof".to_string(), endpoint, 5).unwrap();

        let err = client
            .remove_background(vec![1, 2], "foto.jpg".to_string())
            .await
            .unwrap_err();

        assert_eq!(
            err.user_message,
            "El servicio de recorte devolvió un archivo inválido."
        );
    }
}
