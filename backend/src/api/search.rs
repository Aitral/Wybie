use axum::extract::{FromRequest, Multipart, Request, State};
use axum::http::{header, StatusCode};
use axum::Json;

use crate::api::AppState;
use crate::error::AppError;
use crate::models::garment::GarmentCategory;
use crate::models::job::JobAcceptedResponse;
use crate::models::search::{FoundItem, SearchMode, SearchRequest};
use crate::storage::files::validate_image;
use crate::storage::validate_http_url;

const MULTIPART_CONTENT_TYPE_PREFIX: &str = "multipart/form-data";
const FILE_FIELD_NAME: &str = "file";

const STEP_ANALYZING_IMAGE: &str = "Analizando imagen de referencia...";
const STEP_PREPARING_SEARCH: &str = "Preparando búsqueda de prendas...";
const STEP_SEARCHING_CATALOGS: &str = "Consultando catálogos de moda...";
const STEP_FILTERING_RESULTS: &str = "Ordenando coincidencias relevantes...";
const STEP_SEARCH_COMPLETED: &str = "Búsqueda completada.";

const PROGRESS_SEARCHING: u8 = 40;
const PROGRESS_FILTERING: u8 = 80;

const ERR_INVALID_JSON_SEARCH: &str =
    "Solicitud de búsqueda inválida. Envía JSON válido o una imagen en multipart.";
const ERR_IMAGE_MODE_NEEDS_MULTIPART: &str =
    "Para buscar por imagen debes enviar multipart/form-data con el campo 'file'.";
const ERR_EMPTY_QUERY: &str = "Debes ingresar un término o enlace para buscar.";
const ERR_MULTIPART_READ: &str = "No se pudo leer el formulario de imagen enviado.";
const ERR_FILE_BYTES_READ: &str = "No se pudo leer el contenido de la imagen enviada.";
const ERR_MISSING_FILE: &str = "Debes adjuntar una imagen en el campo 'file'.";
const ERR_SERIALIZE_RESULTS: &str = "No se pudo preparar los resultados de búsqueda.";

/// Busca prendas por texto, enlace o imagen de referencia en un trabajo asíncrono.
pub async fn search_garments(
    State(state): State<AppState>,
    req: Request,
) -> Result<(StatusCode, Json<JobAcceptedResponse>), AppError> {
    if is_multipart_request(&req) {
        return handle_image_search(state, req).await;
    }

    handle_text_or_link_search(state, req).await
}

fn is_multipart_request(req: &Request) -> bool {
    req.headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|ct| {
            ct.trim()
                .to_ascii_lowercase()
                .starts_with(MULTIPART_CONTENT_TYPE_PREFIX)
        })
        .unwrap_or(false)
}

async fn handle_image_search(
    state: AppState,
    req: Request,
) -> Result<(StatusCode, Json<JobAcceptedResponse>), AppError> {
    let multipart = Multipart::from_request(req, &state).await.map_err(|err| {
        tracing::warn!(detail = %err, "Error al leer el multipart de búsqueda");
        AppError::bad_request(ERR_MULTIPART_READ)
    })?;

    let bytes = extract_file_bytes(multipart).await?;
    validate_image(&bytes, state.config.max_upload_bytes)?;

    let job_id = state.jobs.create_job(STEP_ANALYZING_IMAGE).await;
    let items = mock_image_results();
    spawn_mock_search_job(state, job_id.clone(), items);

    Ok((StatusCode::ACCEPTED, Json(JobAcceptedResponse { job_id })))
}

async fn handle_text_or_link_search(
    state: AppState,
    req: Request,
) -> Result<(StatusCode, Json<JobAcceptedResponse>), AppError> {
    let Json(payload) = Json::<SearchRequest>::from_request(req, &state)
        .await
        .map_err(|err| {
            tracing::warn!(detail = %err, "JSON inválido en solicitud de búsqueda");
            AppError::bad_request(ERR_INVALID_JSON_SEARCH)
        })?;

    if payload.mode == SearchMode::Image {
        return Err(AppError::bad_request(ERR_IMAGE_MODE_NEEDS_MULTIPART));
    }

    let trimmed_query = payload.query.trim();
    if trimmed_query.is_empty() {
        return Err(AppError::bad_request(ERR_EMPTY_QUERY));
    }

    let items = build_text_or_link_items(&payload.mode, trimmed_query)?;
    let job_id = state.jobs.create_job(STEP_PREPARING_SEARCH).await;
    spawn_mock_search_job(state, job_id.clone(), items);

    Ok((StatusCode::ACCEPTED, Json(JobAcceptedResponse { job_id })))
}

fn build_text_or_link_items(mode: &SearchMode, query: &str) -> Result<Vec<FoundItem>, AppError> {
    if *mode == SearchMode::Link {
        let validated_url = validate_http_url(query)?;
        return Ok(vec![mock_link_result(&validated_url)]);
    }

    Ok(mock_text_results(query))
}

async fn extract_file_bytes(mut multipart: Multipart) -> Result<Vec<u8>, AppError> {
    while let Some(field) = multipart.next_field().await.map_err(|err| {
        tracing::warn!(detail = %err, "Error iterando campos multipart de búsqueda");
        AppError::bad_request(ERR_MULTIPART_READ)
    })? {
        if field.name() != Some(FILE_FIELD_NAME) {
            continue;
        }

        let bytes = field.bytes().await.map_err(|err| {
            tracing::warn!(detail = %err, "Error leyendo bytes de imagen en búsqueda");
            AppError::bad_request(ERR_FILE_BYTES_READ)
        })?;
        return Ok(bytes.to_vec());
    }

    Err(AppError::bad_request(ERR_MISSING_FILE))
}

fn spawn_mock_search_job(state: AppState, job_id: String, items: Vec<FoundItem>) {
    // TODO(T2.3): conectar agents::scout::run_scout cuando se integre feat/ai-agents
    tokio::spawn(async move {
        state
            .jobs
            .set_processing(&job_id, STEP_SEARCHING_CATALOGS, PROGRESS_SEARCHING)
            .await;
        state
            .jobs
            .set_processing(&job_id, STEP_FILTERING_RESULTS, PROGRESS_FILTERING)
            .await;

        match serde_json::to_value(&items) {
            Ok(value) => {
                state
                    .jobs
                    .complete(&job_id, STEP_SEARCH_COMPLETED, value)
                    .await;
            }
            Err(err) => {
                tracing::error!(job_id = %job_id, detail = %err, "Error serializando búsqueda");
                state.jobs.fail(&job_id, ERR_SERIALIZE_RESULTS).await;
            }
        }
    });
}

const MOCK_CDN_BASE: &str = "https://cdn.wybie.example/mock";
const MOCK_STORE_BASE: &str = "https://tienda.wybie.example";

fn found_item(
    title: impl Into<String>,
    store: &str,
    price: &str,
    slug: &str,
    product_url: Option<&str>,
    category: GarmentCategory,
) -> FoundItem {
    FoundItem {
        title: title.into(),
        store: store.to_string(),
        price: Some(price.to_string()),
        image_url: format!("{MOCK_CDN_BASE}/{slug}.jpg"),
        product_url: product_url.map_or_else(|| format!("{MOCK_STORE_BASE}/{slug}"), str::to_string),
        category_hint: Some(category),
    }
}

fn mock_link_result(validated_url: &str) -> FoundItem {
    found_item("Chaqueta sastre lino beige", "Atelier Norte", "129,00 EUR", "chaqueta-lino-beige", Some(validated_url), GarmentCategory::Outerwear)
}

fn mock_text_results(query: &str) -> Vec<FoundItem> {
    vec![
        found_item(format!("Camisa fluida estilo {query}"), "Estudio Brisa", "54,90 EUR", "camisa-fluida", None, GarmentCategory::Top),
        found_item(format!("Pantalón pinzas corte recto ({query})"), "Casa Textil", "79,00 EUR", "pantalon-pinzas", None, GarmentCategory::Bottom),
        found_item(format!("Sobrecamisa estructurada {query}"), "Mercado Urbano", "89,50 EUR", "sobrecamisa-urbana", None, GarmentCategory::Outerwear),
    ]
}

fn mock_image_results() -> Vec<FoundItem> {
    vec![
        found_item("Blazer oversize lana fría gris", "Atelier Norte", "145,00 EUR", "blazer-gris", None, GarmentCategory::Outerwear),
        found_item("Top punto canalé marfil", "Estudio Brisa", "39,90 EUR", "top-marfil", None, GarmentCategory::Top),
        found_item("Mocasín piel cepillada negro", "Taller Calzado", "115,00 EUR", "mocasin-negro", None, GarmentCategory::Shoes),
    ]
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use axum::routing::{get, post};
    use axum::Router;
    use reqwest::{multipart, Client, StatusCode as ReqwestStatus};
    use serde_json::json;
    use tokio::task::JoinHandle;
    use uuid::Uuid;

    use super::*;
    use crate::api::jobs::get_job;
    use crate::config::{
        AppConfig, DEFAULT_FRONTEND_ORIGIN, DEFAULT_GEMINI_MODEL, DEFAULT_HTTP_TIMEOUT_SECS,
        DEFAULT_MAX_UPLOAD_BYTES,
    };
    use crate::jobs::manager::JobManager;
    use crate::models::job::{JobState, JobStatus};
    use crate::storage::auth_store::AuthStore;
    use crate::storage::cache::DiskCache;
    use crate::storage::json_store::JsonStore;

    fn sample_png() -> Vec<u8> {
        vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00]
    }

    fn test_client() -> Client {
        Client::builder()
            .no_proxy()
            .build()
            .expect("debe construir cliente HTTP de pruebas")
    }

    async fn spawn_search_server() -> (String, PathBuf, JoinHandle<()>) {
        let data_dir = std::env::temp_dir().join(format!("wybie_search_test_{}", Uuid::new_v4()));
        let config = AppConfig {
            host: "127.0.0.1".to_string(),
            port: 0,
            mock_mode: true,
            data_dir: data_dir.clone(),
            max_upload_bytes: DEFAULT_MAX_UPLOAD_BYTES,
            http_timeout_secs: DEFAULT_HTTP_TIMEOUT_SECS,
            frontend_origin: DEFAULT_FRONTEND_ORIGIN.to_string(),
            gemini_api_key: None,
            gemini_model: DEFAULT_GEMINI_MODEL.to_string(),
            remove_bg_api_key: None,
            serper_api_key: None,
        };

        let state = AppState {
            store: JsonStore::new(&config.data_dir),
            auth: AuthStore::new(&config.data_dir),
            cache: DiskCache::new(&config.data_dir),
            jobs: JobManager::new(),
            config,
        };

        let app = Router::new()
            .route("/api/search", post(search_garments))
            .route("/api/jobs/{id}", get(get_job))
            .with_state(state);

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("debe enlazar puerto efímero");
        let addr = listener.local_addr().expect("debe obtener dirección local");
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        (format!("http://{addr}"), data_dir, handle)
    }

    async fn cleanup(data_dir: PathBuf, handle: JoinHandle<()>) {
        handle.abort();
        let _ = tokio::fs::remove_dir_all(&data_dir).await;
    }

    async fn wait_for_completed_job(client: &Client, base_url: &str, job_id: &str) -> JobState {
        for _ in 0..100 {
            let res = client
                .get(format!("{base_url}/api/jobs/{job_id}"))
                .send()
                .await
                .expect("GET /api/jobs/{id} debe responder");
            assert_eq!(res.status(), ReqwestStatus::OK);

            let job: JobState = res.json().await.expect("JobState válido");
            if job.status == JobStatus::Completed || job.status == JobStatus::Failed {
                return job;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("El job {job_id} no finalizó dentro del tiempo esperado");
    }

    #[tokio::test]
    async fn search_rejects_empty_text_and_invalid_link() {
        let (base_url, data_dir, handle) = spawn_search_server().await;
        let client = test_client();

        let empty_res = client
            .post(format!("{base_url}/api/search"))
            .json(&json!({ "mode": "text", "query": "   " }))
            .send()
            .await
            .expect("POST texto vacío debe responder");
        assert_eq!(empty_res.status(), ReqwestStatus::BAD_REQUEST);

        let invalid_link_res = client
            .post(format!("{base_url}/api/search"))
            .json(&json!({ "mode": "link", "query": "ftp://tienda.com/prenda" }))
            .send()
            .await
            .expect("POST link inválido debe responder");
        assert_eq!(invalid_link_res.status(), ReqwestStatus::BAD_REQUEST);

        cleanup(data_dir, handle).await;
    }

    #[tokio::test]
    async fn search_text_completes_with_found_items() {
        let (base_url, data_dir, handle) = spawn_search_server().await;
        let client = test_client();

        let res = client
            .post(format!("{base_url}/api/search"))
            .json(&json!({ "mode": "text", "query": "lino beige" }))
            .send()
            .await
            .expect("POST texto válido debe responder");
        assert_eq!(res.status(), ReqwestStatus::ACCEPTED);

        let accepted: JobAcceptedResponse = res.json().await.expect("JobAcceptedResponse válido");
        let job = wait_for_completed_job(&client, &base_url, &accepted.job_id).await;
        assert_eq!(job.status, JobStatus::Completed);

        let items: Vec<FoundItem> =
            serde_json::from_value(job.result.expect("job debe incluir result"))
                .expect("result debe deserializar a Vec<FoundItem>");
        assert_eq!(items.len(), 3);

        cleanup(data_dir, handle).await;
    }

    #[tokio::test]
    async fn search_link_completes_with_single_found_item() {
        let (base_url, data_dir, handle) = spawn_search_server().await;
        let client = test_client();

        let target_url = "https://tienda.ejemplo.com/chaqueta-lino";
        let res = client
            .post(format!("{base_url}/api/search"))
            .json(&json!({ "mode": "link", "query": target_url }))
            .send()
            .await
            .expect("POST link válido debe responder");
        assert_eq!(res.status(), ReqwestStatus::ACCEPTED);

        let accepted: JobAcceptedResponse = res.json().await.expect("JobAcceptedResponse válido");
        let job = wait_for_completed_job(&client, &base_url, &accepted.job_id).await;
        assert_eq!(job.status, JobStatus::Completed);

        let items: Vec<FoundItem> =
            serde_json::from_value(job.result.expect("job debe incluir result"))
                .expect("result debe deserializar a Vec<FoundItem>");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].product_url, target_url);

        cleanup(data_dir, handle).await;
    }

    #[tokio::test]
    async fn search_multipart_png_completes_successfully() {
        let (base_url, data_dir, handle) = spawn_search_server().await;
        let client = test_client();

        let form = multipart::Form::new().part(
            "file",
            multipart::Part::bytes(sample_png()).file_name("referencia.png"),
        );
        let res = client
            .post(format!("{base_url}/api/search"))
            .multipart(form)
            .send()
            .await
            .expect("POST multipart PNG válido debe responder");
        assert_eq!(res.status(), ReqwestStatus::ACCEPTED);

        let accepted: JobAcceptedResponse = res.json().await.expect("JobAcceptedResponse válido");
        let job = wait_for_completed_job(&client, &base_url, &accepted.job_id).await;
        assert_eq!(job.status, JobStatus::Completed);

        let items: Vec<FoundItem> =
            serde_json::from_value(job.result.expect("job debe incluir result"))
                .expect("result debe deserializar a Vec<FoundItem>");
        assert_eq!(items.len(), 3);

        cleanup(data_dir, handle).await;
    }
}
