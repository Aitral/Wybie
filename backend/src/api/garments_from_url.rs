use std::time::Duration;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde_json::Value;
use uuid::Uuid;

use crate::api::auth::resolve_request_store;
use crate::api::AppState;
use crate::error::AppError;
use crate::models::garment::{CreateGarmentFromUrlRequest, Garment, GarmentCategory, Season};
use crate::models::job::JobAcceptedResponse;
use crate::storage::files::{save_raw_image, validate_image};
use crate::storage::json_store::{JsonStore, MAX_GARMENT_NAME_LEN};
use crate::storage::validate_http_url;

const DEFAULT_IMPORTED_GARMENT_NAME: &str = "Prenda importada de tienda";

const STEP_IMPORTING: &str = "Importando prenda desde enlace...";
const STEP_DOWNLOADING: &str = "Descargando imagen del producto...";
const STEP_CLASSIFYING: &str = "Clasificando prenda en el clóset...";
const STEP_COMPLETED: &str = "Prenda importada en el clóset.";

const PROGRESS_DOWNLOADING: u8 = 40;
const PROGRESS_CLASSIFYING: u8 = 80;

const ERR_HTTP_CLIENT: &str = "No se pudo preparar la descarga de la imagen.";
const ERR_DOWNLOAD_FAILED: &str = "No se pudo descargar la imagen desde el enlace indicado.";
const ERR_REMOTE_STATUS: &str = "El servidor de origen rechazó la descarga de la imagen.";
const ERR_READ_REMOTE_BYTES: &str = "No se pudo leer la imagen descargada.";
const ERR_IMAGE_TOO_LARGE: &str = "La imagen del enlace excede el tamaño máximo permitido.";
const ERR_SERIALIZE_GARMENT: &str = "No se pudo preparar la prenda importada.";

/// Valida el enlace externo y encola la importación asíncrona de la prenda.
pub async fn create_garment_from_url(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<CreateGarmentFromUrlRequest>,
) -> Result<(StatusCode, Json<JobAcceptedResponse>), AppError> {
    let store = resolve_request_store(&state, &headers).await?;
    let validated_url = validate_http_url(&payload.image_url)?;
    let garment_name = resolve_garment_name(payload.title_hint.as_deref())?;

    let job_id = state.jobs.create_job(STEP_IMPORTING).await;
    let job_id_for_task = job_id.clone();

    // TODO(T1.2): conectar agents::curator::run_curator
    tokio::spawn(async move {
        run_import_job(state, store, job_id_for_task, validated_url, garment_name).await;
    });

    Ok((StatusCode::ACCEPTED, Json(JobAcceptedResponse { job_id })))
}

fn resolve_garment_name(title_hint: Option<&str>) -> Result<String, AppError> {
    let Some(raw) = title_hint else {
        return Ok(DEFAULT_IMPORTED_GARMENT_NAME.to_string());
    };

    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(DEFAULT_IMPORTED_GARMENT_NAME.to_string());
    }

    if trimmed.chars().count() > MAX_GARMENT_NAME_LEN {
        return Err(AppError::bad_request(format!(
            "El nombre sugerido no puede exceder {MAX_GARMENT_NAME_LEN} caracteres."
        )));
    }

    Ok(trimmed.to_string())
}

async fn run_import_job(
    state: AppState,
    store: JsonStore,
    job_id: String,
    validated_url: String,
    garment_name: String,
) {
    match process_import(&state, &store, &job_id, validated_url, garment_name).await {
        Ok(value) => state.jobs.complete(&job_id, STEP_COMPLETED, value).await,
        Err(err) => {
            log_internal_error(&job_id, &err);
            state.jobs.fail(&job_id, err.to_string()).await;
        }
    }
}

async fn process_import(
    state: &AppState,
    store: &JsonStore,
    job_id: &str,
    validated_url: String,
    garment_name: String,
) -> Result<Value, AppError> {
    state
        .jobs
        .set_processing(job_id, STEP_DOWNLOADING, PROGRESS_DOWNLOADING)
        .await;

    let garment_id = Uuid::new_v4().to_string();
    let image_url = resolve_imported_image_url(state, &garment_id, &validated_url).await?;

    state
        .jobs
        .set_processing(job_id, STEP_CLASSIFYING, PROGRESS_CLASSIFYING)
        .await;

    let garment = build_imported_garment(garment_id, image_url, validated_url, garment_name);
    let saved = store.add_garment(garment).await?;
    serde_json::to_value(&saved)
        .map_err(|err| AppError::internal(ERR_SERIALIZE_GARMENT, err.to_string()))
}

async fn resolve_imported_image_url(
    state: &AppState,
    garment_id: &str,
    validated_url: &str,
) -> Result<String, AppError> {
    if state.config.mock_mode {
        return Ok(validated_url.to_string());
    }

    let bytes = download_image_bytes(
        validated_url,
        state.config.http_timeout_secs,
        state.config.max_upload_bytes,
    )
    .await?;
    let (_raw_path, raw_url, _format) = save_raw_image(
        &state.config.data_dir,
        garment_id,
        &bytes,
        state.config.max_upload_bytes,
    )
    .await?;
    Ok(raw_url)
}

async fn download_image_bytes(
    url: &str,
    timeout_secs: u64,
    max_bytes: usize,
) -> Result<Vec<u8>, AppError> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .map_err(|err| AppError::internal(ERR_HTTP_CLIENT, err.to_string()))?;

    let response = client
        .get(url)
        .send()
        .await
        .map_err(|err| AppError::internal(ERR_DOWNLOAD_FAILED, err.to_string()))?;
    if !response.status().is_success() {
        return Err(AppError::bad_request(ERR_REMOTE_STATUS));
    }
    if response.content_length().is_some_and(|len| len > max_bytes as u64) {
        return Err(AppError::bad_request(ERR_IMAGE_TOO_LARGE));
    }

    let bytes = response
        .bytes()
        .await
        .map_err(|err| AppError::internal(ERR_READ_REMOTE_BYTES, err.to_string()))?;
    validate_image(&bytes, max_bytes)?;
    Ok(bytes.to_vec())
}

fn build_imported_garment(
    id: String,
    image_url: String,
    original_url: String,
    name: String,
) -> Garment {
    Garment {
        id,
        name,
        image_url,
        original_url,
        category: GarmentCategory::Top,
        colors: vec!["neutro".to_string()],
        style_tags: vec!["importada".to_string(), "casual".to_string()],
        seasons: vec![Season::Primavera, Season::Otono],
    }
}

fn log_internal_error(job_id: &str, err: &AppError) {
    if let AppError::Internal {
        internal_detail, ..
    } = err
    {
        tracing::error!(
            job_id = %job_id,
            detail = %internal_detail,
            "Error interno importando prenda desde URL"
        );
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use axum::routing::{get, post};
    use axum::Router;
    use reqwest::{Client, StatusCode as ReqwestStatus};
    use serde_json::json;
    use tokio::task::JoinHandle;
    use uuid::Uuid;

    use super::*;
    use crate::api::garments::list_garments;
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

    fn test_client() -> Client {
        Client::builder()
            .no_proxy()
            .build()
            .expect("debe construir cliente HTTP de pruebas")
    }

    async fn spawn_import_server() -> (String, PathBuf, JoinHandle<()>) {
        let data_dir =
            std::env::temp_dir().join(format!("wybie_from_url_test_{}", Uuid::new_v4()));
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
            .route("/api/garments/from-url", post(create_garment_from_url))
            .route("/api/garments", get(list_garments))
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
    async fn from_url_rejects_invalid_url_and_long_title() {
        let (base_url, data_dir, handle) = spawn_import_server().await;
        let client = test_client();

        let bad_url_res = client
            .post(format!("{base_url}/api/garments/from-url"))
            .json(&json!({ "image_url": "javascript:alert(1)", "title_hint": null }))
            .send()
            .await
            .expect("POST URL inválida debe responder");
        assert_eq!(bad_url_res.status(), ReqwestStatus::BAD_REQUEST);

        let long_title = "a".repeat(MAX_GARMENT_NAME_LEN + 1);
        let long_title_res = client
            .post(format!("{base_url}/api/garments/from-url"))
            .json(&json!({
                "image_url": "https://tienda.ejemplo.com/camisa.jpg",
                "title_hint": long_title
            }))
            .send()
            .await
            .expect("POST título largo debe responder");
        assert_eq!(long_title_res.status(), ReqwestStatus::BAD_REQUEST);

        cleanup(data_dir, handle).await;
    }

    #[tokio::test]
    async fn from_url_mock_mode_imports_and_persists_garment() {
        let (base_url, data_dir, handle) = spawn_import_server().await;
        let client = test_client();

        let source_url = "https://tienda.ejemplo.com/camisa-lino.jpg";
        let res = client
            .post(format!("{base_url}/api/garments/from-url"))
            .json(&json!({
                "image_url": source_url,
                "title_hint": "  Camisa lino crudo  "
            }))
            .send()
            .await
            .expect("POST URL válida debe responder");
        assert_eq!(res.status(), ReqwestStatus::ACCEPTED);

        let accepted: JobAcceptedResponse = res.json().await.expect("JobAcceptedResponse válido");
        let job = wait_for_completed_job(&client, &base_url, &accepted.job_id).await;
        assert_eq!(job.status, JobStatus::Completed);

        let garments_res = client
            .get(format!("{base_url}/api/garments"))
            .send()
            .await
            .expect("GET /api/garments debe responder");
        assert_eq!(garments_res.status(), ReqwestStatus::OK);

        let garments: Vec<Garment> = garments_res.json().await.expect("lista de prendas válida");
        assert_eq!(garments.len(), 1);
        assert_eq!(garments[0].name, "Camisa lino crudo");
        assert_eq!(garments[0].image_url, source_url);
        assert_eq!(garments[0].original_url, source_url);

        cleanup(data_dir, handle).await;
    }
}
