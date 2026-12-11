use reqwest::header::CONTENT_TYPE;
use reqwest::StatusCode;
use serde_json::{json, Value};

use crate::models::garment::{Garment, Season};
use crate::models::outfit::{OutfitProposal, OutfitRequest};
use crate::tools::gemini_parse::{
    extract_response_text, parse_outfits, parse_search_query, parse_tagged_garment,
};
use crate::tools::http::{build_http_client, encode_base64, send_with_single_retry};
use crate::tools::{StylistLlm, TaggedGarmentData, ToolError, ToolFuture, VisionTagger};

pub const DEFAULT_GEMINI_BASE_URL: &str = "https://generativelanguage.googleapis.com/v1beta/models";

const GEMINI_API_KEY_HEADER: &str = "x-goog-api-key";
const APPLICATION_JSON: &str = "application/json";
const GENERATION_TEMPERATURE: f32 = 0.2;
const MAX_DETAIL_CHARS: usize = 200;

const ERR_INVALID_CONFIG: &str = "La configuración de Gemini es inválida o está incompleta.";
const ERR_EMPTY_IMAGE: &str = "La imagen enviada está vacía o no tiene tipo válido.";
const ERR_EMPTY_CLOSET: &str = "Tu clóset necesita al menos una prenda para generar outfits.";
const ERR_AUTH: &str = "La clave de Gemini no es válida o no tiene permisos.";
const ERR_RATE_LIMIT: &str = "El servicio de IA está temporalmente saturado. Intenta de nuevo en unos segundos.";
const ERR_GENERIC: &str = "El servicio de IA no pudo completar la solicitud. Intenta de nuevo.";
const ERR_NETWORK: &str = "No se pudo conectar con el servicio de IA. Verifica tu conexión.";

const PROMPT_TAG_GARMENT: &str = "Eres curador editorial de moda para un clóset digital en español. \
Analiza la prenda principal y responde ÚNICAMENTE en JSON con: `name` (nombre editorial conciso en español, máx. 80 caracteres), \
`category` (top|bottom|outerwear|shoes|dress|accessory), `colors` (1-3 colores en español minúsculas), \
`style_tags` (2-4 etiquetas en español minúsculas) y `seasons` (primavera|verano|otono|invierno).";

const PROMPT_SEARCH_QUERY: &str = "Eres comprador experto de moda en español. Analiza la prenda principal de la imagen \
y responde ÚNICAMENTE en JSON `{\"query\":\"...\"}` con 3 a 7 palabras clave comerciales en español (tipo, material o corte y color).";

#[derive(Clone)]
pub struct GeminiClient {
    client: reqwest::Client,
    api_key: String,
    model: String,
    base_url: String,
}

impl GeminiClient {
    /// Crea un cliente Gemini Flash apuntando a la API oficial de Google.
    pub fn new(api_key: String, model: String, timeout_secs: u64) -> Result<Self, ToolError> {
        Self::with_base_url(api_key, model, DEFAULT_GEMINI_BASE_URL.to_string(), timeout_secs)
    }

    /// Crea un cliente Gemini con una URL base personalizada para pruebas o entornos alternos.
    pub fn with_base_url(
        api_key: String, model: String, base_url: String, timeout_secs: u64,
    ) -> Result<Self, ToolError> {
        let clean_key = require_non_empty(&api_key, "GEMINI_API_KEY vacía")?;
        let clean_model = require_non_empty(&model, "GEMINI_MODEL vacío")?;
        let clean_url = require_non_empty(base_url.trim_end_matches('/'), "base_url vacía")?;
        Ok(Self { client: build_http_client(timeout_secs)?, api_key: clean_key, model: clean_model, base_url: clean_url })
    }

    async fn generate_content(&self, payload: &Value) -> Result<Value, ToolError> {
        let url = format!("{}/{}:generateContent", self.base_url, self.model);
        let response = send_with_single_retry(|| {
            self.client.post(&url).header(GEMINI_API_KEY_HEADER, &self.api_key)
                .header(CONTENT_TYPE, APPLICATION_JSON).json(payload).send()
        })
        .await
        .map_err(|err| ToolError::new(ERR_NETWORK, format!("Error HTTP hacia Gemini: {err}")))?;
        let status = response.status();
        if !status.is_success() {
            return Err(map_http_error(status, &response.text().await.unwrap_or_default()));
        }
        response.json::<Value>().await
            .map_err(|err| ToolError::new(ERR_GENERIC, format!("JSON inválido de Gemini: {err}")))
    }

    async fn run_vision_json(
        &self, prompt: &str, image_bytes: &[u8], mime_type: &str, schema: Value,
    ) -> Result<String, ToolError> {
        if image_bytes.is_empty() || mime_type.trim().is_empty() {
            return Err(ToolError::new(ERR_EMPTY_IMAGE, "Imagen o mime_type vacío"));
        }
        let payload = build_payload(prompt, Some((image_bytes, mime_type.trim())), schema);
        extract_response_text(&self.generate_content(&payload).await?)
    }
}

impl VisionTagger for GeminiClient {
    fn tag_garment(&self, image_bytes: Vec<u8>, mime_type: String) -> ToolFuture<'_, TaggedGarmentData> {
        Box::pin(async move {
            let text = self.run_vision_json(PROMPT_TAG_GARMENT, &image_bytes, &mime_type, garment_schema()).await?;
            parse_tagged_garment(&text)
        })
    }

    fn extract_search_query(&self, image_bytes: Vec<u8>, mime_type: String) -> ToolFuture<'_, String> {
        Box::pin(async move {
            let schema = json!({ "type": "OBJECT", "required": ["query"], "properties": { "query": { "type": "STRING" } } });
            let text = self.run_vision_json(PROMPT_SEARCH_QUERY, &image_bytes, &mime_type, schema).await?;
            parse_search_query(&text)
        })
    }
}

impl StylistLlm for GeminiClient {
    fn generate_outfits(
        &self, closet: Vec<Garment>, request: OutfitRequest, reference_bytes: Option<(Vec<u8>, String)>,
    ) -> ToolFuture<'_, Vec<OutfitProposal>> {
        Box::pin(async move {
            if closet.is_empty() { return Err(ToolError::new(ERR_EMPTY_CLOSET, "Clóset vacío")); }
            let image_ref = reference_bytes.as_ref()
                .filter(|(bytes, mime)| !bytes.is_empty() && !mime.trim().is_empty())
                .map(|(bytes, mime)| (bytes.as_slice(), mime.trim()));
            let prompt = build_stylist_prompt(&closet, &request, image_ref.is_some())?;
            let payload = build_payload(&prompt, image_ref, outfits_schema());
            let body = self.generate_content(&payload).await?;
            parse_outfits(&extract_response_text(&body)?, &closet)
        })
    }
}

fn require_non_empty(raw: &str, detail: &str) -> Result<String, ToolError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() { return Err(ToolError::new(ERR_INVALID_CONFIG, detail)); }
    Ok(trimmed.to_string())
}

fn map_http_error(status: StatusCode, body: &str) -> ToolError {
    let snippet: String = body.chars().take(MAX_DETAIL_CHARS).collect();
    let user_message = match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => ERR_AUTH,
        StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE => ERR_RATE_LIMIT,
        _ => ERR_GENERIC,
    };
    ToolError::new(user_message, format!("Gemini HTTP {}: {snippet}", status.as_u16()))
}

fn build_payload(prompt: &str, image: Option<(&[u8], &str)>, schema: Value) -> Value {
    let mut parts = vec![json!({ "text": prompt })];
    if let Some((bytes, mime)) = image {
        parts.push(json!({ "inlineData": { "mimeType": mime, "data": encode_base64(bytes) } }));
    }
    json!({
        "contents": [{ "parts": parts }],
        "generationConfig": { "responseMimeType": APPLICATION_JSON, "responseSchema": schema, "temperature": GENERATION_TEMPERATURE }
    })
}

fn build_stylist_prompt(closet: &[Garment], req: &OutfitRequest, has_ref: bool) -> Result<String, ToolError> {
    let compact: Vec<Value> = closet.iter().map(|g| json!({
        "id": g.id, "name": g.name, "category": g.category, "colors": g.colors, "style_tags": g.style_tags, "seasons": g.seasons
    })).collect();
    let inventory_json = serde_json::to_string(&compact)
        .map_err(|err| ToolError::new(ERR_GENERIC, format!("Error serializando clóset: {err}")))?;
    let anchors_json = serde_json::to_string(&req.anchor_garment_ids).unwrap_or_else(|_| "[]".into());
    let season = match req.season { Season::Primavera => "primavera", Season::Verano => "verano", Season::Otono => "otoño", Season::Invierno => "invierno" };
    let ref_note = if has_ref { "Usa la imagen adjunta como inspiración visual." } else { "Sin imagen de referencia." };
    Ok(format!(
        "Eres estilista editorial de Wybie. Todo en español.\nInventario (JSON): {inventory_json}\n\
        Ocasión o petición: {} | Temporada: {season} | Estilo: {} | Anclas: {anchors_json}\n{ref_note}\n\
        Genera 2-3 outfits en JSON usando SOLO `id`s exactos del inventario en `garment_ids`, `title` breve, \
        `editorial_note` (1-2 frases), `palette` (3 hex `#RRGGBB`) y `missing_piece_query` (null o 3-6 palabras clave).",
        req.occasion.trim(), req.style.trim()
    ))
}

fn arr_str() -> Value { json!({ "type": "ARRAY", "items": { "type": "STRING" } }) }

fn garment_schema() -> Value {
    json!({
        "type": "OBJECT", "required": ["name", "category", "colors", "style_tags", "seasons"],
        "properties": {
            "name": { "type": "STRING" }, "colors": arr_str(), "style_tags": arr_str(),
            "category": { "type": "STRING", "enum": ["top", "bottom", "outerwear", "shoes", "dress", "accessory"] },
            "seasons": { "type": "ARRAY", "items": { "type": "STRING", "enum": ["primavera", "verano", "otono", "invierno"] } }
        }
    })
}

fn outfits_schema() -> Value {
    json!({
        "type": "OBJECT", "required": ["outfits"],
        "properties": { "outfits": { "type": "ARRAY", "items": {
            "type": "OBJECT", "required": ["title", "garment_ids", "editorial_note", "palette"],
            "properties": {
                "title": { "type": "STRING" }, "garment_ids": arr_str(), "editorial_note": { "type": "STRING" },
                "palette": arr_str(), "missing_piece_query": { "type": "STRING", "nullable": true }
            }
        }}}
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use axum::extract::{Path, State};
    use axum::http::HeaderMap;
    use axum::routing::post;
    use axum::{Json, Router};
    use tokio::task::JoinHandle;

    use super::*;
    use crate::models::garment::GarmentCategory;

    type HandlerResponse = (StatusCode, Value);
    type ResponderFn = Arc<dyn Fn(usize, &Value) -> HandlerResponse + Send + Sync>;

    #[derive(Clone)]
    struct MockGeminiState {
        expected_key: String,
        expected_path: String,
        calls: Arc<AtomicUsize>,
        recorded_bodies: Arc<Mutex<Vec<Value>>>,
        responder: ResponderFn,
    }

    async fn mock_generate_handler(
        State(state): State<MockGeminiState>,
        Path(model_action): Path<String>,
        headers: HeaderMap,
        Json(body): Json<Value>,
    ) -> (StatusCode, Json<Value>) {
        assert_eq!(model_action, state.expected_path);
        assert_eq!(
            headers.get(GEMINI_API_KEY_HEADER).and_then(|v| v.to_str().ok()),
            Some(state.expected_key.as_str())
        );
        let content_type = headers.get(CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("");
        assert!(content_type.starts_with(APPLICATION_JSON));

        let attempt = state.calls.fetch_add(1, Ordering::SeqCst);
        state.recorded_bodies.lock().expect("mutex").push(body.clone());
        let (status, payload) = (state.responder)(attempt, &body);
        (status, Json(payload))
    }

    async fn spawn_mock_gemini(
        responder: impl Fn(usize, &Value) -> HandlerResponse + Send + Sync + 'static,
    ) -> (String, MockGeminiState, JoinHandle<()>) {
        let state = MockGeminiState {
            expected_key: "test-gemini-key".to_string(),
            expected_path: "gemini-2.5-flash:generateContent".to_string(),
            calls: Arc::new(AtomicUsize::new(0)),
            recorded_bodies: Arc::new(Mutex::new(Vec::new())),
            responder: Arc::new(responder),
        };
        let app = Router::new()
            .route("/{model_action}", post(mock_generate_handler))
            .with_state(state.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("debe enlazar mock server");
        let addr = listener.local_addr().expect("debe leer puerto");
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        (format!("http://{addr}"), state, handle)
    }

    fn gemini_ok(inner_json: Value) -> HandlerResponse {
        (
            StatusCode::OK,
            json!({
                "candidates": [{
                    "content": { "parts": [{ "text": inner_json.to_string() }] }
                }]
            }),
        )
    }

    fn sample_closet() -> Vec<Garment> {
        vec![
            Garment {
                id: "g-top-1".to_string(),
                name: "Camisa lino blanca".to_string(),
                image_url: "/uploads/clean/g-top-1.png".to_string(),
                original_url: "/uploads/raw/g-top-1.jpg".to_string(),
                category: GarmentCategory::Top,
                colors: vec!["blanco".to_string()],
                style_tags: vec!["minimalista".to_string()],
                seasons: vec![Season::Primavera, Season::Verano],
            },
            Garment {
                id: "g-bottom-1".to_string(),
                name: "Pantalón sastre beige".to_string(),
                image_url: "/uploads/clean/g-bottom-1.png".to_string(),
                original_url: "/uploads/raw/g-bottom-1.jpg".to_string(),
                category: GarmentCategory::Bottom,
                colors: vec!["beige".to_string()],
                style_tags: vec!["editorial".to_string()],
                seasons: vec![Season::Primavera, Season::Otono],
            },
        ]
    }

    #[tokio::test]
    async fn tag_garment_and_extract_search_query_send_inline_data_and_schema() {
        let (base_url, state, handle) = spawn_mock_gemini(|attempt, body| {
            assert_eq!(body.pointer("/generationConfig/responseMimeType"), Some(&json!("application/json")));
            assert!(body.pointer("/generationConfig/responseSchema").is_some());
            assert_eq!(body.pointer("/contents/0/parts/1/inlineData/mimeType"), Some(&json!("image/png")));
            assert_eq!(body.pointer("/contents/0/parts/1/inlineData/data"), Some(&json!("aG9sYQ==")));
            if attempt == 0 {
                gemini_ok(json!({
                    "name": "Chamarra de mezclilla",
                    "category": "chamarra",
                    "colors": ["azul"],
                    "style_tags": ["urbano"],
                    "seasons": ["otoño"]
                }))
            } else {
                gemini_ok(json!({ "query": "chamarra mezclilla azul corte recto" }))
            }
        })
        .await;

        let client = GeminiClient::with_base_url(
            "test-gemini-key".to_string(),
            "gemini-2.5-flash".to_string(),
            base_url,
            10,
        )
        .unwrap();

        let tagged = client.tag_garment(b"hola".to_vec(), "image/png".to_string()).await.unwrap();
        assert_eq!(tagged.name, "Chamarra de mezclilla");
        assert_eq!(tagged.category, GarmentCategory::Outerwear);
        assert_eq!(tagged.seasons, vec![Season::Otono]);

        let query = client.extract_search_query(b"hola".to_vec(), "image/png".to_string()).await.unwrap();
        assert_eq!(query, "chamarra mezclilla azul corte recto");
        assert_eq!(state.calls.load(Ordering::SeqCst), 2);
        handle.abort();
    }

    #[tokio::test]
    async fn generate_outfits_supports_reference_bytes_and_filters_ids() {
        let (base_url, state, handle) = spawn_mock_gemini(|_, _| {
            gemini_ok(json!({
                "outfits": [
                    {
                        "title": "Galería luminosa",
                        "garment_ids": ["g-top-1", "alucinado-9", "g-bottom-1"],
                        "editorial_note": "Tonos neutros con silueta relajada.",
                        "palette": ["#ffffff", "#d8cbb8", "#0047ab"],
                        "missing_piece_query": "mocasines piel café"
                    },
                    {
                        "title": "Segunda opción",
                        "garment_ids": ["g-top-1"],
                        "editorial_note": "Base ligera de lino.",
                        "palette": ["#FFFFFF", "#0A0A0A", "#0047AB"],
                        "missing_piece_query": null
                    }
                ]
            }))
        })
        .await;

        let client = GeminiClient::with_base_url(
            "test-gemini-key".to_string(),
            "gemini-2.5-flash".to_string(),
            base_url,
            10,
        )
        .unwrap();
        let request = OutfitRequest {
            anchor_garment_ids: vec!["g-top-1".to_string()],
            occasion: "Comida con amigos en terraza soleada con aire fresco al caer la tarde".to_string(),
            season: Season::Primavera,
            style: "Minimalista".to_string(),
            reference_image_url: None,
        };

        let outfits = client
            .generate_outfits(sample_closet(), request.clone(), Some((b"ref".to_vec(), "image/jpeg".to_string())))
            .await
            .unwrap();
        assert_eq!(outfits.len(), 2);
        assert_eq!(outfits[0].garment_ids, vec!["g-top-1", "g-bottom-1"]);
        assert_eq!(outfits[0].missing_piece_query.as_deref(), Some("mocasines piel café"));
        assert!(outfits[1].missing_piece_query.is_none());

        let without_ref = client.generate_outfits(sample_closet(), request, None).await.unwrap();
        assert_eq!(without_ref.len(), 2);

        let bodies = state.recorded_bodies.lock().expect("mutex");
        assert_eq!(bodies[0].pointer("/contents/0/parts/1/inlineData/mimeType"), Some(&json!("image/jpeg")));
        assert!(bodies[1].pointer("/contents/0/parts/1").is_none());
        let prompt = bodies[0].pointer("/contents/0/parts/0/text").and_then(Value::as_str).unwrap();
        assert!(prompt.contains("terraza soleada"));
        assert!(prompt.contains("g-top-1"));
        assert!(!prompt.contains("/uploads/clean/"));
        handle.abort();
    }

    #[tokio::test]
    async fn retries_once_after_429_and_maps_401_safely() {
        let (retry_url, retry_state, retry_handle) = spawn_mock_gemini(|attempt, _| {
            if attempt == 0 {
                (StatusCode::TOO_MANY_REQUESTS, json!({ "error": "rate limit" }))
            } else {
                gemini_ok(json!({ "query": "gabardina camel clásica" }))
            }
        })
        .await;
        let retry_client = GeminiClient::with_base_url(
            "test-gemini-key".to_string(),
            "gemini-2.5-flash".to_string(),
            retry_url,
            10,
        )
        .unwrap();
        let query = retry_client
            .extract_search_query(b"img".to_vec(), "image/png".to_string())
            .await
            .expect("debe recuperarse en el reintento");
        assert_eq!(query, "gabardina camel clásica");
        assert_eq!(retry_state.calls.load(Ordering::SeqCst), 2);
        retry_handle.abort();

        let (auth_url, auth_state, auth_handle) = spawn_mock_gemini(|_, _| {
            (StatusCode::UNAUTHORIZED, json!({ "error": "API_KEY_INVALID sensitive-detail" }))
        })
        .await;
        let auth_client = GeminiClient::with_base_url(
            "test-gemini-key".to_string(),
            "gemini-2.5-flash".to_string(),
            auth_url,
            10,
        )
        .unwrap();
        let err = auth_client
            .extract_search_query(b"img".to_vec(), "image/png".to_string())
            .await
            .expect_err("401 debe fallar");
        assert_eq!(err.user_message, ERR_AUTH);
        assert!(!err.user_message.contains("sensitive-detail"));
        assert!(!err.user_message.contains("test-gemini-key"));
        assert_eq!(auth_state.calls.load(Ordering::SeqCst), 1);
        auth_handle.abort();
    }
}
