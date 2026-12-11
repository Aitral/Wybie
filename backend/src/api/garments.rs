use axum::extract::{Multipart, Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde_json::Value;
use uuid::Uuid;

use crate::api::auth::resolve_request_store;
use crate::api::AppState;
use crate::error::AppError;
use crate::models::garment::{Garment, GarmentCategory, Season, UpdateGarmentRequest};
use crate::models::job::JobAcceptedResponse;
use crate::storage::files::{save_clean_png, save_raw_image, ImageFormat};
use crate::storage::json_store::JsonStore;

const FILE_FIELD_NAME: &str = "file";
const MISSING_FILE_ERROR: &str = "Debes adjuntar una imagen en el campo 'file'.";
const MULTIPART_READ_ERROR: &str =
    "No se pudo leer la imagen enviada. Verifica el formato y tamaño.";
const FILE_BYTES_READ_ERROR: &str = "No se pudo leer el contenido de la imagen subida.";
const SERIALIZATION_ERROR: &str = "No se pudo preparar el resultado de la prenda.";

const STEP_PREPARING_IMAGE: &str = "Preparando imagen de la prenda...";
const STEP_REMOVING_BG: &str = "Quitando fondo de la prenda...";
const STEP_CLASSIFYING: &str = "Clasificando categoría y estilo...";
const STEP_COMPLETED: &str = "Prenda lista en el clóset.";

const PROGRESS_REMOVING_BG: u8 = 35;
const PROGRESS_CLASSIFYING: u8 = 75;
const DEFAULT_MOCK_GARMENT_NAME: &str = "Prenda casual neutra";

/// Lista todas las prendas guardadas en el clóset.
pub async fn list_garments(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<Garment>>, AppError> {
    let store = resolve_request_store(&state, &headers).await?;
    let garments = store.list_garments().await?;
    Ok(Json(garments))
}

/// Actualiza el nombre visible de una prenda existente.
pub async fn update_garment_name(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(payload): Json<UpdateGarmentRequest>,
) -> Result<Json<Garment>, AppError> {
    let store = resolve_request_store(&state, &headers).await?;
    let updated = store.update_garment_name(&id, &payload.name).await?;
    Ok(Json(updated))
}

/// Elimina una prenda del clóset por su identificador.
pub async fn delete_garment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    let store = resolve_request_store(&state, &headers).await?;
    store.delete_garment(&id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Valida y guarda la imagen subida, luego encola su procesamiento asíncrono.
pub async fn upload_garment(
    State(state): State<AppState>,
    headers: HeaderMap,
    multipart: Multipart,
) -> Result<(StatusCode, Json<JobAcceptedResponse>), AppError> {
    let store = resolve_request_store(&state, &headers).await?;
    let bytes = extract_upload_bytes(multipart).await?;
    let garment_id = Uuid::new_v4().to_string();
    let (_raw_path, raw_url, format) = save_raw_image(
        &state.config.data_dir,
        &garment_id,
        &bytes,
        state.config.max_upload_bytes,
    )
    .await?;

    let job_id = state.jobs.create_job(STEP_PREPARING_IMAGE).await;
    let job_id_for_task = job_id.clone();

    // TODO(T1.2): conectar agents::curator::run_curator cuando se integre feat/ai-agents
    tokio::spawn(async move {
        run_mock_curator_job(
            state,
            store,
            job_id_for_task,
            garment_id,
            raw_url,
            format,
            bytes,
        )
        .await;
    });

    Ok((StatusCode::ACCEPTED, Json(JobAcceptedResponse { job_id })))
}

async fn extract_upload_bytes(mut multipart: Multipart) -> Result<Vec<u8>, AppError> {
    while let Some(field) = multipart.next_field().await.map_err(|err| {
        tracing::warn!(detail = %err, "Error al leer el formulario multipart");
        AppError::bad_request(MULTIPART_READ_ERROR)
    })? {
        if field.name() != Some(FILE_FIELD_NAME) {
            continue;
        }

        let bytes = field.bytes().await.map_err(|err| {
            tracing::warn!(detail = %err, "Error al leer los bytes del archivo");
            AppError::bad_request(FILE_BYTES_READ_ERROR)
        })?;
        return Ok(bytes.to_vec());
    }

    Err(AppError::bad_request(MISSING_FILE_ERROR))
}

async fn run_mock_curator_job(
    state: AppState,
    store: JsonStore,
    job_id: String,
    garment_id: String,
    raw_url: String,
    format: ImageFormat,
    bytes: Vec<u8>,
) {
    state
        .jobs
        .set_processing(&job_id, STEP_REMOVING_BG, PROGRESS_REMOVING_BG)
        .await;

    let result =
        process_mock_garment(&state, &store, &job_id, garment_id, raw_url, format, &bytes).await;
    match result {
        Ok(value) => state.jobs.complete(&job_id, STEP_COMPLETED, value).await,
        Err(err) => {
            log_internal_error(&job_id, &err);
            state.jobs.fail(&job_id, err.to_string()).await;
        }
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
            "Error interno procesando prenda en job"
        );
    }
}

async fn process_mock_garment(
    state: &AppState,
    store: &JsonStore,
    job_id: &str,
    garment_id: String,
    raw_url: String,
    format: ImageFormat,
    bytes: &[u8],
) -> Result<Value, AppError> {
    let image_url = resolve_clean_image_url(state, &garment_id, &raw_url, format, bytes).await?;

    state
        .jobs
        .set_processing(job_id, STEP_CLASSIFYING, PROGRESS_CLASSIFYING)
        .await;

    let garment = build_mock_garment(garment_id, image_url, raw_url);
    let saved = store.add_garment(garment).await?;
    serde_json::to_value(&saved).map_err(|err| AppError::internal(SERIALIZATION_ERROR, err.to_string()))
}

async fn resolve_clean_image_url(
    state: &AppState,
    garment_id: &str,
    raw_url: &str,
    format: ImageFormat,
    bytes: &[u8],
) -> Result<String, AppError> {
    if format != ImageFormat::Png {
        return Ok(raw_url.to_string());
    }

    let (_clean_path, clean_url) =
        save_clean_png(&state.config.data_dir, garment_id, bytes).await?;
    Ok(clean_url)
}

fn build_mock_garment(id: String, image_url: String, original_url: String) -> Garment {
    Garment {
        id,
        name: DEFAULT_MOCK_GARMENT_NAME.to_string(),
        image_url,
        original_url,
        category: GarmentCategory::Top,
        colors: vec!["neutro".to_string()],
        style_tags: vec!["casual".to_string(), "minimalista".to_string()],
        seasons: vec![Season::Primavera, Season::Otono],
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use reqwest::{multipart, Client, StatusCode as ReqwestStatus};
    use serde_json::{json, Value};
    use tokio::task::JoinHandle;
    use uuid::Uuid;

    use crate::api::{build_router, AppState};
    use crate::config::{
        AppConfig, DEFAULT_FRONTEND_ORIGIN, DEFAULT_GEMINI_MODEL, DEFAULT_HTTP_TIMEOUT_SECS,
        DEFAULT_MAX_UPLOAD_BYTES,
    };
    use crate::jobs::manager::JobManager;
    use crate::models::garment::Garment;
    use crate::models::job::{JobAcceptedResponse, JobState};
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

    async fn spawn_test_server() -> (String, PathBuf, JoinHandle<()>) {
        let data_dir = std::env::temp_dir().join(format!("wybie_api_test_{}", Uuid::new_v4()));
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

        let app = build_router(state);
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

    #[tokio::test]
    async fn health_and_empty_garments_return_ok() {
        let (base_url, data_dir, handle) = spawn_test_server().await;
        let client = test_client();

        let health_res = client
            .get(format!("{base_url}/api/health"))
            .send()
            .await
            .expect("GET /api/health debe responder");
        assert_eq!(health_res.status(), ReqwestStatus::OK);
        let health_json: Value = health_res.json().await.expect("JSON de health válido");
        assert_eq!(health_json["status"], "ok");
        assert_eq!(health_json["mock_mode"], true);

        let garments_res = client
            .get(format!("{base_url}/api/garments"))
            .send()
            .await
            .expect("GET /api/garments debe responder");
        assert_eq!(garments_res.status(), ReqwestStatus::OK);
        let garments: Vec<Garment> = garments_res.json().await.expect("lista de prendas válida");
        assert!(garments.is_empty());

        cleanup(data_dir, handle).await;
    }

    #[tokio::test]
    async fn patch_delete_and_missing_job_return_expected_errors() {
        let (base_url, data_dir, handle) = spawn_test_server().await;
        let client = test_client();

        let empty_name_res = client
            .patch(format!("{base_url}/api/garments/inexistente"))
            .json(&json!({ "name": "   " }))
            .send()
            .await
            .expect("PATCH nombre vacío debe responder");
        assert_eq!(empty_name_res.status(), ReqwestStatus::BAD_REQUEST);

        let not_found_patch_res = client
            .patch(format!("{base_url}/api/garments/inexistente"))
            .json(&json!({ "name": "Camisa lino" }))
            .send()
            .await
            .expect("PATCH inexistente debe responder");
        assert_eq!(not_found_patch_res.status(), ReqwestStatus::NOT_FOUND);

        let delete_res = client
            .delete(format!("{base_url}/api/garments/inexistente"))
            .send()
            .await
            .expect("DELETE inexistente debe responder");
        assert_eq!(delete_res.status(), ReqwestStatus::NOT_FOUND);

        let job_res = client
            .get(format!("{base_url}/api/jobs/inexistente"))
            .send()
            .await
            .expect("GET /api/jobs/inexistente debe responder");
        assert_eq!(job_res.status(), ReqwestStatus::NOT_FOUND);

        cleanup(data_dir, handle).await;
    }

    #[tokio::test]
    async fn upload_validates_file_field_and_accepts_png() {
        let (base_url, data_dir, handle) = spawn_test_server().await;
        let client = test_client();

        let missing_form = multipart::Form::new().text("other", "sin archivo");
        let missing_res = client
            .post(format!("{base_url}/api/garments/upload"))
            .multipart(missing_form)
            .send()
            .await
            .expect("POST sin campo file debe responder");
        assert_eq!(missing_res.status(), ReqwestStatus::BAD_REQUEST);

        let valid_form = multipart::Form::new().part(
            "file",
            multipart::Part::bytes(sample_png()).file_name("prenda.png"),
        );
        let upload_res = client
            .post(format!("{base_url}/api/garments/upload"))
            .multipart(valid_form)
            .send()
            .await
            .expect("POST PNG válido debe responder");
        assert_eq!(upload_res.status(), ReqwestStatus::ACCEPTED);

        let accepted: JobAcceptedResponse =
            upload_res.json().await.expect("JobAcceptedResponse válido");
        let job_res = client
            .get(format!("{base_url}/api/jobs/{}", accepted.job_id))
            .send()
            .await
            .expect("GET /api/jobs/{id} debe responder");
        assert_eq!(job_res.status(), ReqwestStatus::OK);
        let job_state: JobState = job_res.json().await.expect("JobState válido");
        assert_eq!(job_state.id, accepted.job_id);

        cleanup(data_dir, handle).await;
    }
}
