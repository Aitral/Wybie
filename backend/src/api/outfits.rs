use axum::extract::{Multipart, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::agents::stylist::run_stylist;
use crate::api::auth::resolve_request_store;
use crate::api::AppState;
use crate::error::AppError;
use crate::models::job::JobAcceptedResponse;
use crate::models::outfit::{OutfitProposal, OutfitRequest};
use crate::storage::files::save_raw_image;

pub const MIN_CLOSET_FOR_OUTFITS: usize = 2;

const FILE_FIELD_NAME: &str = "file";
const REF_IMAGE_PREFIX: &str = "ref-";
const UPLOADS_URL_PREFIX: &str = "/uploads/";

const MISSING_FILE_ERROR: &str = "Debes adjuntar una imagen en el campo 'file'.";
const MULTIPART_READ_ERROR: &str = "No se pudo leer la imagen enviada. Verifica el formato y tamaño.";
const FILE_BYTES_READ_ERROR: &str = "No se pudo leer el contenido de la imagen subida.";
const EMPTY_OCCASION_ERROR: &str = "La ocasión no puede estar vacía.";
const EMPTY_STYLE_ERROR: &str = "El estilo no puede estar vacío.";
const INVALID_REFERENCE_URL_ERROR: &str = "La URL de imagen de referencia es inválida.";
const MIN_CLOSET_ERROR: &str = "Necesitas al menos 2 prendas en tu clóset para generar outfits.";
const STEP_PREPARING_OUTFITS: &str = "Preparando propuestas de outfits...";

/// Respuesta al subir una imagen de referencia para inspirar outfits.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReferenceImageResponse {
    pub image_url: String,
}

/// Lista todas las propuestas de outfits guardadas.
pub async fn list_outfits(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<OutfitProposal>>, AppError> {
    let store = resolve_request_store(&state, &headers).await?;
    Ok(Json(store.list_outfits().await?))
}

/// Valida y guarda una imagen de referencia para usarla al generar outfits.
pub async fn upload_reference(
    State(state): State<AppState>,
    headers: HeaderMap,
    multipart: Multipart,
) -> Result<Json<ReferenceImageResponse>, AppError> {
    let _store = resolve_request_store(&state, &headers).await?;
    let bytes = extract_upload_bytes(multipart).await?;
    let ref_id = format!("{REF_IMAGE_PREFIX}{}", Uuid::new_v4());
    let (_, raw_url, _) = save_raw_image(&state.config.data_dir, &ref_id, &bytes, state.config.max_upload_bytes).await?;
    Ok(Json(ReferenceImageResponse { image_url: raw_url }))
}

/// Valida la solicitud y encola la generación asíncrona de propuestas de outfits.
pub async fn generate_outfits(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<OutfitRequest>,
) -> Result<(StatusCode, Json<JobAcceptedResponse>), AppError> {
    let store = resolve_request_store(&state, &headers).await?;
    let validated = validate_outfit_request(payload)?;
    let closet = store.list_garments().await?;
    if closet.len() < MIN_CLOSET_FOR_OUTFITS {
        return Err(AppError::bad_request(MIN_CLOSET_ERROR));
    }
    let job_id = state.jobs.create_job(STEP_PREPARING_OUTFITS).await;
    let job_id_for_task = job_id.clone();

    tokio::spawn(async move {
        run_stylist(state, store, job_id_for_task, validated, closet).await;
    });
    Ok((StatusCode::ACCEPTED, Json(JobAcceptedResponse { job_id })))
}

async fn extract_upload_bytes(mut multipart: Multipart) -> Result<Vec<u8>, AppError> {
    while let Some(field) = multipart
        .next_field().await
        .map_err(|err| AppError::bad_request(log_warn(MULTIPART_READ_ERROR, err)))?
    {
        if field.name() != Some(FILE_FIELD_NAME) {
            continue;
        }
        let bytes = field
            .bytes().await
            .map_err(|err| AppError::bad_request(log_warn(FILE_BYTES_READ_ERROR, err)))?;
        return Ok(bytes.to_vec());
    }
    Err(AppError::bad_request(MISSING_FILE_ERROR))
}

fn log_warn(user_msg: &'static str, err: impl std::fmt::Display) -> &'static str {
    tracing::warn!(detail = %err, "{user_msg}");
    user_msg
}

fn validate_outfit_request(mut payload: OutfitRequest) -> Result<OutfitRequest, AppError> {
    payload.occasion = require_non_empty(&payload.occasion, EMPTY_OCCASION_ERROR)?;
    payload.style = require_non_empty(&payload.style, EMPTY_STYLE_ERROR)?;
    if let Some(ref raw_url) = payload.reference_image_url {
        payload.reference_image_url = Some(validate_reference_url(raw_url)?);
    }
    Ok(payload)
}

fn require_non_empty(raw: &str, err_msg: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::bad_request(err_msg));
    }
    Ok(trimmed.to_string())
}

fn validate_reference_url(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if !trimmed.starts_with(UPLOADS_URL_PREFIX) {
        return crate::storage::validate_http_url(trimmed);
    }
    let invalid_chars = trimmed.chars().any(|ch| ch.is_whitespace() || ch.is_control());
    if trimmed.len() <= UPLOADS_URL_PREFIX.len() || trimmed.contains("..") || invalid_chars {
        return Err(AppError::bad_request(INVALID_REFERENCE_URL_ERROR));
    }
    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::path::PathBuf;
    use std::time::Duration;

    use axum::routing::{get, post};
    use axum::Router;
    use reqwest::{multipart, Client, StatusCode as ReqwestStatus};
    use tokio::task::JoinHandle;

    use super::*;
    use crate::agents::stylist::STEP_LOOKBOOK_READY;
    use crate::agents::AgentToolkit;
    use crate::api::jobs::get_job;
    use crate::config::{
        AppConfig, DEFAULT_FRONTEND_ORIGIN, DEFAULT_GEMINI_MODEL, DEFAULT_HTTP_TIMEOUT_SECS,
        DEFAULT_MAX_UPLOAD_BYTES,
    };
    use crate::jobs::manager::JobManager;
    use crate::models::garment::Season;
    use crate::models::job::{JobState, JobStatus};
    use crate::storage::auth_store::AuthStore;
    use crate::storage::cache::DiskCache;
    use crate::storage::json_store::JsonStore;
    use crate::storage::seed::seed_closet_if_empty;

    fn sample_png() -> Vec<u8> {
        vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00]
    }

    fn test_client() -> Client {
        Client::builder()
            .no_proxy()
            .build()
            .expect("debe construir cliente HTTP de pruebas")
    }

    fn build_test_state(data_dir: PathBuf) -> AppState {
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

        let agents = AgentToolkit::from_config(&config);
        AppState {
            store: JsonStore::new(&data_dir),
            auth: AuthStore::new(&data_dir),
            cache: DiskCache::new(&data_dir),
            jobs: JobManager::new(),
            agents,
            config,
        }
    }

    async fn spawn_test_server() -> (String, AppState, PathBuf, JoinHandle<()>) {
        let data_dir =
            std::env::temp_dir().join(format!("wybie_outfits_test_{}", Uuid::new_v4()));
        let state = build_test_state(data_dir.clone());
        let app = Router::new()
            .route("/api/outfits", get(list_outfits))
            .route("/api/outfits/generate", post(generate_outfits))
            .route("/api/outfits/reference", post(upload_reference))
            .route("/api/jobs/{id}", get(get_job))
            .with_state(state.clone());

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("debe enlazar puerto efímero");
        let addr = listener.local_addr().expect("debe obtener dirección local");
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        (format!("http://{addr}"), state, data_dir, handle)
    }

    async fn cleanup(data_dir: PathBuf, handle: JoinHandle<()>) {
        handle.abort();
        let _ = tokio::fs::remove_dir_all(&data_dir).await;
    }

    fn sample_request(occasion: &str, style: &str) -> OutfitRequest {
        OutfitRequest {
            anchor_garment_ids: vec!["seed-top-1".to_string(), "inexistente".to_string()],
            occasion: occasion.to_string(),
            season: Season::Primavera,
            style: style.to_string(),
            reference_image_url: None,
        }
    }

    #[tokio::test]
    async fn list_outfits_empty_and_generate_validation_errors() {
        let (base_url, _state, data_dir, handle) = spawn_test_server().await;
        let client = test_client();

        let list_res = client
            .get(format!("{base_url}/api/outfits"))
            .send()
            .await
            .expect("GET /api/outfits debe responder");
        assert_eq!(list_res.status(), ReqwestStatus::OK);
        let outfits: Vec<OutfitProposal> = list_res.json().await.unwrap();
        assert!(outfits.is_empty());

        let empty_closet_res = client
            .post(format!("{base_url}/api/outfits/generate"))
            .json(&sample_request("Cena casual", "Minimalista"))
            .send()
            .await
            .expect("POST /api/outfits/generate debe responder");
        assert_eq!(empty_closet_res.status(), ReqwestStatus::BAD_REQUEST);

        let empty_occasion_res = client
            .post(format!("{base_url}/api/outfits/generate"))
            .json(&sample_request("   ", "Minimalista"))
            .send()
            .await
            .expect("POST con ocasión vacía debe responder");
        assert_eq!(empty_occasion_res.status(), ReqwestStatus::BAD_REQUEST);

        cleanup(data_dir, handle).await;
    }

    #[tokio::test]
    async fn generate_outfits_with_seeded_closet_completes_job_and_persists() {
        let (base_url, state, data_dir, handle) = spawn_test_server().await;
        let client = test_client();

        let seeded = seed_closet_if_empty(&state.store).await.unwrap();
        assert_eq!(seeded, 5);
        let closet_ids: HashSet<String> = state
            .store
            .list_garments()
            .await
            .unwrap()
            .into_iter()
            .map(|g| g.id)
            .collect();

        let mut req = sample_request("Reunión creativa", "Editorial");
        req.reference_image_url = Some("/uploads/raw/ref-demo.png".to_string());

        let gen_res = client
            .post(format!("{base_url}/api/outfits/generate"))
            .json(&req)
            .send()
            .await
            .expect("POST /api/outfits/generate debe responder");
        assert_eq!(gen_res.status(), ReqwestStatus::ACCEPTED);

        let accepted: JobAcceptedResponse = gen_res.json().await.unwrap();
        let mut completed_job: Option<JobState> = None;
        for _ in 0..60 {
            tokio::task::yield_now().await;
            let job_res = client
                .get(format!("{base_url}/api/jobs/{}", accepted.job_id))
                .send()
                .await
                .unwrap();
            assert_eq!(job_res.status(), ReqwestStatus::OK);
            let job: JobState = job_res.json().await.unwrap();
            assert_ne!(job.status, JobStatus::Failed);
            if job.status == JobStatus::Completed {
                completed_job = Some(job);
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }

        let job = completed_job.expect("el job de outfits debe completarse");
        assert_eq!(job.progress, 100);
        assert_eq!(job.step, STEP_LOOKBOOK_READY);

        let outfits_res = client
            .get(format!("{base_url}/api/outfits"))
            .send()
            .await
            .unwrap();
        assert_eq!(outfits_res.status(), ReqwestStatus::OK);
        let outfits: Vec<OutfitProposal> = outfits_res.json().await.unwrap();
        assert_eq!(outfits.len(), 2);
        for outfit in &outfits {
            assert!(outfit.garment_ids.contains(&"seed-top-1".to_string()));
            assert!(outfit.garment_ids.iter().all(|id| closet_ids.contains(id)));
        }

        cleanup(data_dir, handle).await;
    }

    #[tokio::test]
    async fn upload_reference_accepts_valid_png() {
        let (base_url, _state, data_dir, handle) = spawn_test_server().await;
        let client = test_client();

        let form = multipart::Form::new().part(
            "file",
            multipart::Part::bytes(sample_png()).file_name("referencia.png"),
        );
        let res = client
            .post(format!("{base_url}/api/outfits/reference"))
            .multipart(form)
            .send()
            .await
            .expect("POST /api/outfits/reference debe responder");
        assert_eq!(res.status(), ReqwestStatus::OK);

        let body: ReferenceImageResponse = res.json().await.unwrap();
        assert!(body.image_url.starts_with("/uploads/raw/ref-"));
        assert!(body.image_url.ends_with(".png"));

        cleanup(data_dir, handle).await;
    }
}
