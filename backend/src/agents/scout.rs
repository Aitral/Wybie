use crate::agents::tool_to_app_error;
use crate::api::AppState;
use crate::error::AppError;
use crate::models::search::FoundItem;
use crate::storage::cache::DiskCache;

const CACHE_SCOUT_TEXT: &str = "scout_text";
const CACHE_SCOUT_LINK: &str = "scout_link";
const CACHE_SCOUT_IMG_QUERY: &str = "scout_img_query";

const STEP_IDENTIFYING_IMAGE: &str = "Identificando prenda en tu fotografía...";
const STEP_SEARCHING_STORES: &str = "Buscando opciones reales en tiendas...";
const STEP_ANALYZING_LINK: &str = "Analizando enlace del producto...";
const STEP_COMPLETED: &str = "Búsqueda completada.";

const PROGRESS_IDENTIFYING: u8 = 30;
const PROGRESS_LINK: u8 = 50;
const PROGRESS_SEARCHING: u8 = 65;

const ERR_SERIALIZE_RESULTS: &str = "No se pudo preparar los resultados de búsqueda.";

/// Busca prendas por texto comercial utilizando `WebScout` y caché en disco.
pub async fn run_scout_text(state: AppState, job_id: String, query: String) {
    state.jobs.set_processing(&job_id, STEP_SEARCHING_STORES, PROGRESS_SEARCHING).await;
    let result = search_text_cached(&state, &query).await;
    complete_or_fail_items(&state, &job_id, result).await;
}

/// Extrae metadatos OpenGraph/HTML de un enlace de tienda con caché en disco.
pub async fn run_scout_link(state: AppState, job_id: String, validated_url: String) {
    state.jobs.set_processing(&job_id, STEP_ANALYZING_LINK, PROGRESS_LINK).await;
    let result = extract_link_cached(&state, validated_url).await.map(|item| vec![item]);
    complete_or_fail_items(&state, &job_id, result).await;
}

/// Identifica la prenda en una imagen y encadena una búsqueda comercial en tiendas.
pub async fn run_scout_image(state: AppState, job_id: String, bytes: Vec<u8>, mime_type: String) {
    state.jobs.set_processing(&job_id, STEP_IDENTIFYING_IMAGE, PROGRESS_IDENTIFYING).await;
    let result = search_by_image(&state, &job_id, bytes, mime_type).await;
    complete_or_fail_items(&state, &job_id, result).await;
}

async fn search_by_image(
    state: &AppState, job_id: &str, bytes: Vec<u8>, mime_type: String,
) -> Result<Vec<FoundItem>, AppError> {
    let query = extract_query_cached(state, bytes, mime_type).await?;
    state.jobs.set_processing(job_id, STEP_SEARCHING_STORES, PROGRESS_SEARCHING).await;
    search_text_cached(state, &query).await
}

async fn extract_query_cached(state: &AppState, bytes: Vec<u8>, mime_type: String) -> Result<String, AppError> {
    let key = DiskCache::key_for_bytes(&bytes);
    if let Some(cached) = state.cache.get_json::<String>(CACHE_SCOUT_IMG_QUERY, &key).await? {
        return Ok(cached);
    }
    let query = state.agents.vision_tagger.extract_search_query(bytes, mime_type).await.map_err(tool_to_app_error)?;
    state.cache.put_json(CACHE_SCOUT_IMG_QUERY, &key, &query).await?;
    Ok(query)
}

async fn search_text_cached(state: &AppState, query: &str) -> Result<Vec<FoundItem>, AppError> {
    let key = DiskCache::key_for_str(query);
    if let Some(cached) = state.cache.get_json::<Vec<FoundItem>>(CACHE_SCOUT_TEXT, &key).await? {
        return Ok(cached);
    }
    let items = state.agents.web_scout.search_shopping(query.to_string()).await.map_err(tool_to_app_error)?;
    state.cache.put_json(CACHE_SCOUT_TEXT, &key, &items).await?;
    Ok(items)
}

async fn extract_link_cached(state: &AppState, validated_url: String) -> Result<FoundItem, AppError> {
    let key = DiskCache::key_for_str(&validated_url);
    if let Some(cached) = state.cache.get_json::<FoundItem>(CACHE_SCOUT_LINK, &key).await? {
        return Ok(cached);
    }
    let item = state.agents.web_scout.extract_from_link(validated_url).await.map_err(tool_to_app_error)?;
    state.cache.put_json(CACHE_SCOUT_LINK, &key, &item).await?;
    Ok(item)
}

async fn complete_or_fail_items(state: &AppState, job_id: &str, result: Result<Vec<FoundItem>, AppError>) {
    let serialized = result.and_then(|items| {
        serde_json::to_value(&items).map_err(|e| AppError::internal(ERR_SERIALIZE_RESULTS, e.to_string()))
    });
    match serialized {
        Ok(value) => state.jobs.complete(job_id, STEP_COMPLETED, value).await,
        Err(err) => {
            if let AppError::Internal { ref internal_detail, .. } = err {
                tracing::error!(job_id = %job_id, detail = %internal_detail, "Error en agente scout");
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

    use uuid::Uuid;

    use super::*;
    use crate::agents::AgentToolkit;
    use crate::config::{
        AppConfig, DEFAULT_FRONTEND_ORIGIN, DEFAULT_GEMINI_MODEL, DEFAULT_HTTP_TIMEOUT_SECS,
        DEFAULT_MAX_UPLOAD_BYTES,
    };
    use crate::jobs::manager::JobManager;
    use crate::models::garment::{GarmentCategory, Season};
    use crate::models::job::JobStatus;
    use crate::storage::auth_store::AuthStore;
    use crate::storage::json_store::JsonStore;
    use crate::tools::mock_tools::MockTools;
    use crate::tools::{TaggedGarmentData, ToolError, ToolFuture, VisionTagger, WebScout};

    struct CountingVisionQuery {
        calls: Arc<AtomicUsize>,
    }

    impl VisionTagger for CountingVisionQuery {
        fn tag_garment(&self, _: Vec<u8>, _: String) -> ToolFuture<'_, TaggedGarmentData> {
            Box::pin(async move {
                Ok(TaggedGarmentData {
                    name: "Abrigo".to_string(),
                    category: GarmentCategory::Outerwear,
                    colors: vec!["camel".to_string()],
                    style_tags: vec!["clásico".to_string()],
                    seasons: vec![Season::Otono],
                })
            })
        }

        fn extract_search_query(&self, _: Vec<u8>, _: String) -> ToolFuture<'_, String> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Box::pin(async move { Ok("gabardina camel lino".to_string()) })
        }
    }

    struct CountingWebScout {
        shopping_calls: Arc<AtomicUsize>,
    }

    impl WebScout for CountingWebScout {
        fn search_shopping(&self, query: String) -> ToolFuture<'_, Vec<FoundItem>> {
            self.shopping_calls.fetch_add(1, Ordering::SeqCst);
            Box::pin(async move {
                Ok(vec![FoundItem {
                    title: format!("Resultado para {query}"),
                    store: "Tienda Demo".to_string(),
                    price: Some("$999 MXN".to_string()),
                    image_url: "https://cdn.ejemplo.com/item.jpg".to_string(),
                    product_url: "https://ejemplo.com/item".to_string(),
                    category_hint: Some(GarmentCategory::Outerwear),
                }])
            })
        }

        fn extract_from_link(&self, _: String) -> ToolFuture<'_, FoundItem> {
            Box::pin(async move { Err(ToolError::new("no usado", "no usado")) })
        }
    }

    fn build_scout_state(
        data_dir: PathBuf,
        vision_calls: Arc<AtomicUsize>,
        shopping_calls: Arc<AtomicUsize>,
    ) -> AppState {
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
        let mock = Arc::new(MockTools);
        let agents = AgentToolkit::with_tools(
            mock.clone(),
            Arc::new(CountingVisionQuery { calls: vision_calls }),
            Arc::new(CountingWebScout { shopping_calls }),
            mock,
        );
        AppState {
            store: JsonStore::new(&data_dir),
            auth: AuthStore::new(&data_dir),
            cache: DiskCache::new(&data_dir),
            jobs: JobManager::new(),
            agents,
            config,
        }
    }

    #[tokio::test]
    async fn image_search_chains_extract_query_to_shopping_and_hits_cache() {
        let data_dir = std::env::temp_dir().join(format!("wybie_scout_test_{}", Uuid::new_v4()));
        let vision_calls = Arc::new(AtomicUsize::new(0));
        let shopping_calls = Arc::new(AtomicUsize::new(0));
        let state = build_scout_state(data_dir.clone(), vision_calls.clone(), shopping_calls.clone());
        let img_bytes = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x01];

        let job1 = state.jobs.create_job("Inicio").await;
        run_scout_image(state.clone(), job1.clone(), img_bytes.clone(), "image/png".to_string()).await;

        let state1 = state.jobs.get_job(&job1).await.unwrap();
        assert_eq!(state1.status, JobStatus::Completed);
        let items: Vec<FoundItem> = serde_json::from_value(state1.result.unwrap()).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Resultado para gabardina camel lino");
        assert_eq!(vision_calls.load(Ordering::SeqCst), 1);
        assert_eq!(shopping_calls.load(Ordering::SeqCst), 1);

        // Segunda búsqueda con misma imagen y búsqueda por texto equivalente deben usar caché.
        let job2 = state.jobs.create_job("Inicio").await;
        run_scout_image(state.clone(), job2.clone(), img_bytes, "image/png".to_string()).await;
        let job3 = state.jobs.create_job("Inicio").await;
        run_scout_text(state.clone(), job3.clone(), "  GABARDINA CAMEL LINO ".to_string()).await;

        assert_eq!(state.jobs.get_job(&job2).await.unwrap().status, JobStatus::Completed);
        assert_eq!(state.jobs.get_job(&job3).await.unwrap().status, JobStatus::Completed);
        assert_eq!(vision_calls.load(Ordering::SeqCst), 1);
        assert_eq!(shopping_calls.load(Ordering::SeqCst), 1);

        let _ = tokio::fs::remove_dir_all(&data_dir).await;
    }
}
