use reqwest::header::USER_AGENT;
use serde::{Deserialize, Serialize};

use crate::models::search::FoundItem;
use crate::tools::html_meta::{extract_host_label, extract_page_meta, infer_category_hint};
use crate::tools::http::{build_http_client, send_with_single_retry};
use crate::tools::{ToolError, ToolFuture, WebScout};

pub const DEFAULT_SERPER_SHOPPING_URL: &str = "https://google.serper.dev/shopping";
pub const DEFAULT_SERPER_SEARCH_URL: &str = "https://google.serper.dev/search";

const MAX_HTML_BYTES: usize = 512 * 1024;
const DEFAULT_NUM_RESULTS: u8 = 8;
const HEADER_API_KEY: &str = "X-API-KEY";
const SERPER_GL: &str = "mx";
const SERPER_HL: &str = "es";
const BROWSER_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

const ERR_EMPTY_API_KEY: &str = "Falta configurar la clave de búsqueda web.";
const ERR_EMPTY_QUERY: &str = "Ingresa un término o enlace para buscar.";
const ERR_INVALID_URL: &str = "El enlace debe comenzar con http:// o https://.";
const ERR_INVALID_API_KEY: &str = "La clave de búsqueda web no es válida.";
const ERR_RATE_LIMITED: &str = "El buscador está temporalmente saturado. Intenta de nuevo en unos segundos.";
const ERR_SERPER_FAILED: &str = "No se pudo completar la búsqueda en este momento.";
const ERR_SERPER_PARSE: &str = "La respuesta del buscador no tiene el formato esperado.";
const ERR_LINK_FETCH: &str = "No se pudo abrir el enlace proporcionado.";
const ERR_LINK_READ: &str = "No se pudo leer el contenido del enlace.";

/// Cliente HTTP para búsquedas de moda con Serper.dev y extracción OpenGraph de tiendas.
#[derive(Clone)]
pub struct SerperClient {
    client: reqwest::Client,
    api_key: String,
    shopping_url: String,
    search_url: String,
}

impl SerperClient {
    /// Crea un cliente configurado contra los endpoints oficiales de Serper.dev.
    pub fn new(api_key: String, timeout_secs: u64) -> Result<Self, ToolError> {
        Self::with_endpoints(api_key, DEFAULT_SERPER_SHOPPING_URL.into(), DEFAULT_SERPER_SEARCH_URL.into(), timeout_secs)
    }

    /// Crea un cliente con endpoints configurables para pruebas o entornos aislados.
    pub fn with_endpoints(api_key: String, shopping_url: String, search_url: String, timeout_secs: u64) -> Result<Self, ToolError> {
        let key = api_key.trim();
        if key.is_empty() { return Err(ToolError::new(ERR_EMPTY_API_KEY, "SERPER_API_KEY vacío")); }
        let client = build_http_client(timeout_secs)?;
        Ok(Self { client, api_key: key.to_string(), shopping_url, search_url })
    }

    async fn run_search(&self, query: &str) -> Result<Vec<FoundItem>, ToolError> {
        let trimmed = query.trim();
        if trimmed.is_empty() { return Err(ToolError::new(ERR_EMPTY_QUERY, "Query de búsqueda vacía")); }
        let shopping_resp = self.post_serper(&self.shopping_url, trimmed).await?;
        let items: Vec<FoundItem> = shopping_resp.shopping.into_iter().filter_map(normalize_item).collect();
        if !items.is_empty() { return Ok(items); }
        let organic_resp = self.post_serper(&self.search_url, trimmed).await?;
        Ok(organic_resp.organic.into_iter().filter_map(normalize_item).collect())
    }

    async fn post_serper(&self, endpoint: &str, query: &str) -> Result<SerperResponse, ToolError> {
        let payload = SerperRequest { q: query, gl: SERPER_GL, hl: SERPER_HL, num: DEFAULT_NUM_RESULTS };
        let response = send_with_single_retry(|| {
            self.client
                .post(endpoint)
                .header(HEADER_API_KEY, &self.api_key)
                .json(&payload)
                .send()
        })
        .await
        .map_err(|err| ToolError::new(ERR_SERPER_FAILED, format!("Error HTTP hacia Serper: {err}")))?;
        let status = response.status();
        if !status.is_success() { return Err(map_serper_status(status.as_u16())); }
        response.json::<SerperResponse>().await
            .map_err(|err| ToolError::new(ERR_SERPER_PARSE, format!("JSON inválido de Serper: {err}")))
    }

    async fn fetch_link_item(&self, url: &str) -> Result<FoundItem, ToolError> {
        let trimmed = url.trim();
        if !is_valid_http_url(trimmed) { return Err(ToolError::new(ERR_INVALID_URL, "URL de enlace inválida")); }
        let response = self.client.get(trimmed).header(USER_AGENT, BROWSER_USER_AGENT).send().await
            .map_err(|err| ToolError::new(ERR_LINK_FETCH, format!("Error GET enlace: {err}")))?;
        if !response.status().is_success() {
            return Err(ToolError::new(ERR_LINK_FETCH, format!("HTTP {} al abrir enlace", response.status().as_u16())));
        }
        let html = read_limited_html(response).await?;
        Ok(build_link_found_item(&html, trimmed))
    }
}

impl WebScout for SerperClient {
    fn search_shopping(&self, query: String) -> ToolFuture<'_, Vec<FoundItem>> {
        Box::pin(async move { self.run_search(&query).await })
    }

    fn extract_from_link(&self, url: String) -> ToolFuture<'_, FoundItem> {
        Box::pin(async move { self.fetch_link_item(&url).await })
    }
}

#[derive(Serialize)]
struct SerperRequest<'a> { q: &'a str, gl: &'a str, hl: &'a str, num: u8 }

#[derive(Deserialize)]
struct SerperResponse {
    #[serde(default)]
    shopping: Vec<SerperItem>,
    #[serde(default)]
    organic: Vec<SerperItem>,
}

#[derive(Deserialize)]
struct SerperItem {
    title: Option<String>,
    source: Option<String>,
    price: Option<String>,
    #[serde(rename = "imageUrl")]
    image_url: Option<String>,
    #[serde(rename = "thumbnailUrl")]
    thumbnail_url: Option<String>,
    link: Option<String>,
}

fn map_serper_status(status: u16) -> ToolError {
    let detail = format!("Serper respondió con estado HTTP {status}");
    match status {
        401 | 403 => ToolError::new(ERR_INVALID_API_KEY, detail),
        429 | 503 => ToolError::new(ERR_RATE_LIMITED, detail),
        _ => ToolError::new(ERR_SERPER_FAILED, detail),
    }
}

fn normalize_item(item: SerperItem) -> Option<FoundItem> {
    let title = item.title?.trim().to_string();
    let product_url = item.link?.trim().to_string();
    if title.is_empty() || !is_valid_http_url(&product_url) { return None; }
    let store = clean_opt(item.source).unwrap_or_else(|| extract_host_label(&product_url));
    let price = clean_opt(item.price);
    let image_url = clean_opt(item.image_url).or_else(|| clean_opt(item.thumbnail_url)).unwrap_or_default();
    let category_hint = infer_category_hint(&title);
    Some(FoundItem { title, store, price, image_url, product_url, category_hint })
}

fn build_link_found_item(html: &str, url: &str) -> FoundItem {
    let host = extract_host_label(url);
    let fallback_host = if host.is_empty() { "tienda".to_string() } else { host };
    let meta = extract_page_meta(html, url);
    let title = meta.title.unwrap_or_else(|| format!("Prenda encontrada en {fallback_host}"));
    let store = meta.site_name.unwrap_or(fallback_host);
    let category_hint = infer_category_hint(&title);
    FoundItem { title, store, price: meta.price, image_url: meta.image_url.unwrap_or_default(), product_url: url.to_string(), category_hint }
}

async fn read_limited_html(mut response: reqwest::Response) -> Result<String, ToolError> {
    let mut buf = Vec::new();
    while let Some(chunk) = response.chunk().await
        .map_err(|err| ToolError::new(ERR_LINK_READ, format!("Error leyendo HTML: {err}")))?
    {
        let remaining = MAX_HTML_BYTES.saturating_sub(buf.len());
        if remaining == 0 { break; }
        buf.extend_from_slice(&chunk[..chunk.len().min(remaining)]);
        if buf.len() >= MAX_HTML_BYTES { break; }
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

fn clean_opt(value: Option<String>) -> Option<String> {
    value.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

fn is_valid_http_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://")) && !extract_host_label(url).is_empty()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    use axum::extract::State;
    use axum::http::{HeaderMap, StatusCode};
    use axum::response::Html;
    use axum::routing::{get, post};
    use axum::{Json, Router};
    use serde_json::{json, Value};
    use tokio::task::JoinHandle;

    use super::*;
    use crate::models::garment::GarmentCategory;

    #[derive(Clone, Default)]
    struct MockState {
        shopping_calls: Arc<AtomicUsize>,
        search_calls: Arc<AtomicUsize>,
        mode: MockMode,
    }

    #[derive(Clone, Copy, PartialEq, Eq, Default)]
    enum MockMode {
        #[default]
        ShoppingOk,
        FallbackToSearch,
        RetryOnce429,
        Forbidden403,
    }

    async fn spawn_mock_server(state: MockState) -> (String, JoinHandle<()>) {
        let app = Router::new()
            .route("/shopping", post(handle_shopping))
            .route("/search", post(handle_search))
            .route("/product", get(handle_product_html))
            .route("/plain", get(handle_plain_html))
            .with_state(state);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        (format!("http://{addr}"), handle)
    }

    async fn handle_shopping(
        State(state): State<MockState>,
        headers: HeaderMap,
        Json(body): Json<Value>,
    ) -> (StatusCode, Json<Value>) {
        let attempt = state.shopping_calls.fetch_add(1, Ordering::SeqCst);
        assert_eq!(headers.get("X-API-KEY").and_then(|v| v.to_str().ok()), Some("secret-test-key"));
        assert_eq!(body["gl"], "mx");
        assert_eq!(body["hl"], "es");
        assert_eq!(body["num"], 8);

        match state.mode {
            MockMode::Forbidden403 => (StatusCode::FORBIDDEN, Json(json!({ "message": "Forbidden" }))),
            MockMode::RetryOnce429 if attempt == 0 => (StatusCode::TOO_MANY_REQUESTS, Json(json!({ "message": "Rate limit" }))),
            MockMode::FallbackToSearch => (StatusCode::OK, Json(json!({ "shopping": [] }))),
            MockMode::ShoppingOk | MockMode::RetryOnce429 => (
                StatusCode::OK,
                Json(json!({
                    "shopping": [
                        {
                            "title": "Gabardina lino beige",
                            "source": "Tienda Centro",
                            "price": "$1,499",
                            "imageUrl": "https://cdn.tienda.mx/gabardina.jpg",
                            "link": "https://tienda.mx/gabardina"
                        },
                        { "title": "", "link": "https://tienda.mx/vacio" },
                        { "title": "Enlace inválido", "link": "ftp://tienda.mx/malo" }
                    ]
                })),
            ),
        }
    }

    async fn handle_search(State(state): State<MockState>) -> Json<Value> {
        state.search_calls.fetch_add(1, Ordering::SeqCst);
        Json(json!({
            "organic": [{
                "title": "Vestido midi satín",
                "link": "https://www.boutique.mx/vestido",
                "thumbnailUrl": "https://cdn.boutique.mx/vestido.jpg"
            }]
        }))
    }

    async fn handle_product_html(headers: HeaderMap) -> Html<String> {
        let ua = headers.get(USER_AGENT).and_then(|v| v.to_str().ok()).unwrap_or("");
        assert!(ua.contains("Mozilla/5.0"));
        Html(r#"<html><head>
            <meta property="og:title" content="Camisa oxford azul">
            <meta property="og:image" content="/img/camisa.jpg">
            <meta property="og:site_name" content="Casa Oxford">
            <meta property="product:price:amount" content="890.00">
            <meta property="product:price:currency" content="MXN">
        </head></html>"#.to_string())
    }

    async fn handle_plain_html() -> Html<String> {
        Html("<html><body>Sin metadatos</body></html>".to_string())
    }

    #[tokio::test]
    async fn shopping_normalizes_valid_items_and_sends_api_key() {
        let state = MockState { mode: MockMode::ShoppingOk, ..Default::default() };
        let (base, handle) = spawn_mock_server(state.clone()).await;
        let client = SerperClient::with_endpoints(
            "secret-test-key".to_string(),
            format!("{base}/shopping"),
            format!("{base}/search"),
            5,
        ).unwrap();

        let items = client.search_shopping("gabardina".to_string()).await.unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Gabardina lino beige");
        assert_eq!(items[0].store, "Tienda Centro");
        assert_eq!(items[0].price.as_deref(), Some("$1,499"));
        assert_eq!(items[0].category_hint, Some(GarmentCategory::Outerwear));
        assert_eq!(state.search_calls.load(Ordering::SeqCst), 0);
        handle.abort();
    }

    #[tokio::test]
    async fn empty_shopping_falls_back_to_organic_search() {
        let state = MockState { mode: MockMode::FallbackToSearch, ..Default::default() };
        let (base, handle) = spawn_mock_server(state.clone()).await;
        let client = SerperClient::with_endpoints(
            "secret-test-key".to_string(),
            format!("{base}/shopping"),
            format!("{base}/search"),
            5,
        ).unwrap();

        let items = client.search_shopping("vestido".to_string()).await.unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].store, "boutique.mx");
        assert_eq!(items[0].category_hint, Some(GarmentCategory::Dress));
        assert_eq!(state.search_calls.load(Ordering::SeqCst), 1);
        handle.abort();
    }

    #[tokio::test]
    async fn extract_from_link_reads_opengraph_and_fallbacks() {
        let (base, handle) = spawn_mock_server(MockState::default()).await;
        let client = SerperClient::new("secret-test-key".to_string(), 5).unwrap();

        let item = client.extract_from_link(format!("{base}/product")).await.unwrap();
        assert_eq!(item.title, "Camisa oxford azul");
        assert_eq!(item.store, "Casa Oxford");
        assert_eq!(item.image_url, format!("{base}/img/camisa.jpg"));
        assert_eq!(item.price.as_deref(), Some("890.00 MXN"));
        assert_eq!(item.category_hint, Some(GarmentCategory::Top));

        let plain = client.extract_from_link(format!("{base}/plain")).await.unwrap();
        assert_eq!(plain.title, "Prenda encontrada en 127.0.0.1");
        assert_eq!(plain.store, "127.0.0.1");
        handle.abort();
    }

    #[tokio::test]
    async fn retries_once_on_429_and_rejects_403_safely() {
        let retry_state = MockState { mode: MockMode::RetryOnce429, ..Default::default() };
        let (base_retry, h1) = spawn_mock_server(retry_state.clone()).await;
        let client_retry = SerperClient::with_endpoints(
            "secret-test-key".to_string(),
            format!("{base_retry}/shopping"),
            format!("{base_retry}/search"),
            5,
        ).unwrap();
        let items = client_retry.search_shopping("gabardina".to_string()).await.unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(retry_state.shopping_calls.load(Ordering::SeqCst), 2);
        h1.abort();

        let err_state = MockState { mode: MockMode::Forbidden403, ..Default::default() };
        let (base_err, h2) = spawn_mock_server(err_state.clone()).await;
        let client_err = SerperClient::with_endpoints(
            "secret-test-key".to_string(),
            format!("{base_err}/shopping"),
            format!("{base_err}/search"),
            5,
        ).unwrap();
        let err = client_err.search_shopping("gabardina".to_string()).await.unwrap_err();
        assert_eq!(err.user_message, "La clave de búsqueda web no es válida.");
        assert_eq!(err_state.shopping_calls.load(Ordering::SeqCst), 1);
        h2.abort();
    }
}
