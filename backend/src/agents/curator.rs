use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::agents::tool_to_app_error;
use crate::api::AppState;
use crate::error::AppError;
use crate::models::garment::{Garment, GarmentCategory, Season};
use crate::storage::cache::DiskCache;
use crate::storage::files::{save_clean_png, save_raw_image, validate_image, ImageFormat};
use crate::storage::json_store::{JsonStore, MAX_GARMENT_NAME_LEN};
use crate::tools::http::build_http_client;
use crate::tools::TaggedGarmentData;

const CACHE_BG_REMOVE: &str = "bg_remove";
const CACHE_VISION_TAG: &str = "vision_tag";
const PNG_MIME: &str = "image/png";
const DEFAULT_IMPORTED_NAME: &str = "Prenda importada";

const STEP_DOWNLOADING: &str = "Descargando imagen del producto...";
const STEP_REMOVING_BG: &str = "Recortando fondo de la prenda...";
const STEP_TAGGING: &str = "Analizando categoría, colores y estilo...";
const STEP_SAVING: &str = "Guardando prenda en tu clóset...";
const STEP_COMPLETED: &str = "Prenda lista en tu clóset.";

const PROGRESS_DOWNLOADING: u8 = 10;
const PROGRESS_REMOVING_BG: u8 = 25;
const PROGRESS_TAGGING: u8 = 70;
const PROGRESS_SAVING: u8 = 90;

const ERR_DOWNLOAD_FAILED: &str = "No se pudo descargar la imagen desde el enlace indicado.";
const ERR_REMOTE_STATUS: &str = "El servidor de origen rechazó la descarga de la imagen.";
const ERR_READ_REMOTE_BYTES: &str = "No se pudo leer la imagen descargada.";
const ERR_IMAGE_TOO_LARGE: &str = "La imagen del enlace excede el tamaño máximo permitido.";
const ERR_SERIALIZE_GARMENT: &str = "No se pudo preparar el resultado de la prenda.";

const MOCK_COLOR: &str = "neutro";
const MOCK_TAG_IMPORTED: &str = "importada";
const MOCK_TAG_CASUAL: &str = "casual";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedTag {
    name: String, category: GarmentCategory, colors: Vec<String>, style_tags: Vec<String>, seasons: Vec<Season>,
}

impl From<TaggedGarmentData> for CachedTag {
    fn from(d: TaggedGarmentData) -> Self {
        Self { name: d.name, category: d.category, colors: d.colors, style_tags: d.style_tags, seasons: d.seasons }
    }
}

struct CuratorInput {
    garment_id: String, raw_url: String, format: ImageFormat, bytes: Vec<u8>, title_hint: Option<String>,
}

/// Procesa una prenda subida recortando su fondo, etiquetándola con IA y guardándola en el clóset.
pub async fn run_curator_upload(
    state: AppState, store: JsonStore, job_id: String,
    garment_id: String, raw_url: String, format: ImageFormat, bytes: Vec<u8>,
) {
    let input = CuratorInput { garment_id, raw_url, format, bytes, title_hint: None };
    let result = process_garment_pipeline(&state, &store, &job_id, input).await;
    complete_or_fail_garment(&state, &job_id, result).await;
}

/// Importa una prenda desde URL (vía rápida en `MOCK_MODE` o descarga y pipeline IA completo en real).
pub async fn run_curator_from_url(
    state: AppState, store: JsonStore, job_id: String, validated_url: String, title_hint: Option<String>,
) {
    if state.config.mock_mode {
        state.jobs.set_processing(&job_id, STEP_SAVING, PROGRESS_SAVING).await;
        let result = store.add_garment(build_mock_url_garment(validated_url, title_hint)).await;
        complete_or_fail_garment(&state, &job_id, result).await;
        return;
    }
    let result = process_url_real(&state, &store, &job_id, validated_url, title_hint).await;
    complete_or_fail_garment(&state, &job_id, result).await;
}

async fn process_url_real(
    state: &AppState, store: &JsonStore, job_id: &str, validated_url: String, title_hint: Option<String>,
) -> Result<Garment, AppError> {
    state.jobs.set_processing(job_id, STEP_DOWNLOADING, PROGRESS_DOWNLOADING).await;
    let bytes = download_image_bytes(&validated_url, state.config.http_timeout_secs, state.config.max_upload_bytes).await?;
    let garment_id = Uuid::new_v4().to_string();
    let (_, raw_url, format) = save_raw_image(&state.config.data_dir, &garment_id, &bytes, state.config.max_upload_bytes).await?;
    process_garment_pipeline(state, store, job_id, CuratorInput { garment_id, raw_url, format, bytes, title_hint }).await
}

async fn process_garment_pipeline(
    state: &AppState, store: &JsonStore, job_id: &str, input: CuratorInput,
) -> Result<Garment, AppError> {
    state.jobs.set_processing(job_id, STEP_REMOVING_BG, PROGRESS_REMOVING_BG).await;
    let filename = format!("{}.{}", input.garment_id, input.format.extension());
    let clean_bytes = remove_bg_cached(state, input.bytes, filename).await?;
    let (_, clean_url) = save_clean_png(&state.config.data_dir, &input.garment_id, &clean_bytes).await?;

    state.jobs.set_processing(job_id, STEP_TAGGING, PROGRESS_TAGGING).await;
    let tagged = tag_garment_cached(state, clean_bytes).await?;

    state.jobs.set_processing(job_id, STEP_SAVING, PROGRESS_SAVING).await;
    let name = resolve_final_name(input.title_hint.as_deref(), tagged.name);
    let garment = Garment {
        id: input.garment_id, name, image_url: clean_url, original_url: input.raw_url,
        category: tagged.category, colors: tagged.colors, style_tags: tagged.style_tags, seasons: tagged.seasons,
    };
    store.add_garment(garment).await
}

async fn remove_bg_cached(state: &AppState, bytes: Vec<u8>, filename: String) -> Result<Vec<u8>, AppError> {
    let key = DiskCache::key_for_bytes(&bytes);
    if let Some(cached) = state.cache.get_bytes(CACHE_BG_REMOVE, &key).await? { return Ok(cached); }
    let clean = state.agents.bg_remover.remove_background(bytes, filename).await.map_err(tool_to_app_error)?;
    state.cache.put_bytes(CACHE_BG_REMOVE, &key, &clean).await?;
    Ok(clean)
}

async fn tag_garment_cached(state: &AppState, clean_bytes: Vec<u8>) -> Result<CachedTag, AppError> {
    let key = DiskCache::key_for_bytes(&clean_bytes);
    if let Some(cached) = state.cache.get_json::<CachedTag>(CACHE_VISION_TAG, &key).await? { return Ok(cached); }
    let data = state.agents.vision_tagger.tag_garment(clean_bytes, PNG_MIME.to_string()).await.map_err(tool_to_app_error)?;
    let cached = CachedTag::from(data);
    state.cache.put_json(CACHE_VISION_TAG, &key, &cached).await?;
    Ok(cached)
}

async fn download_image_bytes(url: &str, timeout_secs: u64, max_bytes: usize) -> Result<Vec<u8>, AppError> {
    let client = build_http_client(timeout_secs).map_err(tool_to_app_error)?;
    let response = client.get(url).send().await.map_err(|e| AppError::internal(ERR_DOWNLOAD_FAILED, e.to_string()))?;
    if !response.status().is_success() { return Err(AppError::bad_request(ERR_REMOTE_STATUS)); }
    if response.content_length().is_some_and(|len| len > max_bytes as u64) {
        return Err(AppError::bad_request(ERR_IMAGE_TOO_LARGE));
    }
    let bytes = response.bytes().await.map_err(|e| AppError::internal(ERR_READ_REMOTE_BYTES, e.to_string()))?;
    validate_image(&bytes, max_bytes)?;
    Ok(bytes.to_vec())
}

fn build_mock_url_garment(validated_url: String, title_hint: Option<String>) -> Garment {
    Garment {
        id: Uuid::new_v4().to_string(),
        name: resolve_final_name(title_hint.as_deref(), DEFAULT_IMPORTED_NAME.to_string()),
        image_url: validated_url.clone(), original_url: validated_url, category: GarmentCategory::Top,
        colors: vec![MOCK_COLOR.to_string()],
        style_tags: vec![MOCK_TAG_IMPORTED.to_string(), MOCK_TAG_CASUAL.to_string()],
        seasons: vec![Season::Primavera, Season::Otono],
    }
}

fn resolve_final_name(title_hint: Option<&str>, fallback: String) -> String {
    let Some(hint) = title_hint.map(str::trim).filter(|s| !s.is_empty()) else { return fallback; };
    hint.chars().take(MAX_GARMENT_NAME_LEN).collect()
}

async fn complete_or_fail_garment(state: &AppState, job_id: &str, result: Result<Garment, AppError>) {
    let serialized = result.and_then(|g| {
        serde_json::to_value(&g).map_err(|e| AppError::internal(ERR_SERIALIZE_GARMENT, e.to_string()))
    });
    match serialized {
        Ok(value) => state.jobs.complete(job_id, STEP_COMPLETED, value).await,
        Err(err) => {
            if let AppError::Internal { ref internal_detail, .. } = err {
                tracing::error!(job_id = %job_id, detail = %internal_detail, "Error en agente curator");
            }
            state.jobs.fail(job_id, err.to_string()).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    use super::*;
    use crate::agents::AgentToolkit;
    use crate::config::{
        AppConfig, DEFAULT_FRONTEND_ORIGIN, DEFAULT_GEMINI_MODEL, DEFAULT_HTTP_TIMEOUT_SECS,
        DEFAULT_MAX_UPLOAD_BYTES,
    };
    use crate::jobs::manager::JobManager;
    use crate::models::job::JobStatus;
    use crate::storage::auth_store::AuthStore;
    use crate::tools::mock_tools::MockTools;
    use crate::tools::{BgRemover, ToolFuture, VisionTagger};

    struct CountingBgRemover {
        calls: Arc<AtomicUsize>,
    }

    impl BgRemover for CountingBgRemover {
        fn remove_background(&self, _: Vec<u8>, _: String) -> ToolFuture<'_, Vec<u8>> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Box::pin(async move {
                Ok(vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x42])
            })
        }
    }

    struct CountingVisionTagger {
        calls: Arc<AtomicUsize>,
    }

    impl VisionTagger for CountingVisionTagger {
        fn tag_garment(&self, _: Vec<u8>, _: String) -> ToolFuture<'_, TaggedGarmentData> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Box::pin(async move {
                Ok(TaggedGarmentData {
                    name: "Chaqueta sastre gris".to_string(),
                    category: GarmentCategory::Outerwear,
                    colors: vec!["gris".to_string()],
                    style_tags: vec!["editorial".to_string()],
                    seasons: vec![Season::Otono],
                })
            })
        }

        fn extract_search_query(&self, _: Vec<u8>, _: String) -> ToolFuture<'_, String> {
            Box::pin(async move { Ok("chaqueta gris".to_string()) })
        }
    }

    fn test_state(data_dir: PathBuf, bg_calls: Arc<AtomicUsize>, vision_calls: Arc<AtomicUsize>) -> (AppState, JsonStore) {
        let config = AppConfig {
            host: "127.0.0.1".to_string(),
            port: 0,
            mock_mode: false,
            data_dir: data_dir.clone(),
            max_upload_bytes: DEFAULT_MAX_UPLOAD_BYTES,
            http_timeout_secs: DEFAULT_HTTP_TIMEOUT_SECS,
            frontend_origin: DEFAULT_FRONTEND_ORIGIN.to_string(),
            gemini_api_key: None,
            gemini_model: DEFAULT_GEMINI_MODEL.to_string(),
            remove_bg_api_key: None,
            serper_api_key: None,
        };
        let store = JsonStore::new(&data_dir);
        let mock = Arc::new(MockTools);
        let agents = AgentToolkit::with_tools(
            Arc::new(CountingBgRemover { calls: bg_calls }),
            Arc::new(CountingVisionTagger { calls: vision_calls }),
            mock.clone(),
            mock,
        );
        let state = AppState {
            store: store.clone(),
            auth: AuthStore::new(&data_dir),
            cache: DiskCache::new(&data_dir),
            jobs: JobManager::new(),
            agents,
            config,
        };
        (state, store)
    }

    #[tokio::test]
    async fn identical_uploads_hit_bg_remove_and_vision_tag_cache() {
        let data_dir = std::env::temp_dir().join(format!("wybie_curator_test_{}", Uuid::new_v4()));
        let bg_calls = Arc::new(AtomicUsize::new(0));
        let vision_calls = Arc::new(AtomicUsize::new(0));
        let (state, store) = test_state(data_dir.clone(), bg_calls.clone(), vision_calls.clone());
        let sample_bytes = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x11, 0x22];

        let job1 = state.jobs.create_job("Inicio").await;
        run_curator_upload(
            state.clone(), store.clone(), job1.clone(),
            "g-1".to_string(), "/uploads/raw/g-1.jpg".to_string(), ImageFormat::Jpeg, sample_bytes.clone(),
        ).await;

        let job2 = state.jobs.create_job("Inicio").await;
        run_curator_upload(
            state.clone(), store.clone(), job2.clone(),
            "g-2".to_string(), "/uploads/raw/g-2.jpg".to_string(), ImageFormat::Jpeg, sample_bytes,
        ).await;

        let state1 = state.jobs.get_job(&job1).await.unwrap();
        let state2 = state.jobs.get_job(&job2).await.unwrap();
        assert_eq!(state1.status, JobStatus::Completed);
        assert_eq!(state2.status, JobStatus::Completed);
        assert_eq!(bg_calls.load(Ordering::SeqCst), 1);
        assert_eq!(vision_calls.load(Ordering::SeqCst), 1);

        let garments = store.list_garments().await.unwrap();
        assert_eq!(garments.len(), 2);
        assert_eq!(garments[0].name, "Chaqueta sastre gris");
        assert_eq!(garments[1].name, "Chaqueta sastre gris");

        let _ = tokio::fs::remove_dir_all(&data_dir).await;
    }
}
