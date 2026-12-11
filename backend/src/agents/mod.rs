pub mod curator;
pub mod scout;
pub mod stylist;

use std::sync::Arc;

use crate::config::AppConfig;
use crate::error::AppError;
use crate::models::{garment::Garment, outfit::{OutfitProposal, OutfitRequest}, search::FoundItem};
use crate::tools::gemini::GeminiClient;
use crate::tools::mock_tools::MockTools;
use crate::tools::remove_bg::RemoveBgClient;
use crate::tools::serper::SerperClient;
use crate::tools::{BgRemover, StylistLlm, TaggedGarmentData, ToolError, ToolFuture, VisionTagger, WebScout};

const ENV_REMOVE_BG: &str = "REMOVE_BG_API_KEY";
const ENV_GEMINI: &str = "GEMINI_API_KEY";
const ENV_SERPER: &str = "SERPER_API_KEY";
const FEATURE_REMOVE_BG: &str = "el recorte de fondo";
const FEATURE_VISION: &str = "el análisis visual de prendas";
const FEATURE_WEB_SCOUT: &str = "la búsqueda en tiendas";
const FEATURE_STYLIST: &str = "el estilista de outfits";

/// Herramienta de respaldo cuando falta configurar una clave de API en modo real.
#[derive(Debug, Clone, Copy)]
pub struct MissingKeyTool {
    pub env_var: &'static str,
    pub feature: &'static str,
}

impl MissingKeyTool {
    fn error(self) -> ToolError {
        ToolError::new(
            format!("Falta configurar {} en .env para usar {}, o activa MOCK_MODE=true.", self.env_var, self.feature),
            "missing api key",
        )
    }
}

impl BgRemover for MissingKeyTool {
    fn remove_background(&self, _: Vec<u8>, _: String) -> ToolFuture<'_, Vec<u8>> { Box::pin(async move { Err(self.error()) }) }
}
impl VisionTagger for MissingKeyTool {
    fn tag_garment(&self, _: Vec<u8>, _: String) -> ToolFuture<'_, TaggedGarmentData> { Box::pin(async move { Err(self.error()) }) }
    fn extract_search_query(&self, _: Vec<u8>, _: String) -> ToolFuture<'_, String> { Box::pin(async move { Err(self.error()) }) }
}
impl WebScout for MissingKeyTool {
    fn search_shopping(&self, _: String) -> ToolFuture<'_, Vec<FoundItem>> { Box::pin(async move { Err(self.error()) }) }
    fn extract_from_link(&self, _: String) -> ToolFuture<'_, FoundItem> { Box::pin(async move { Err(self.error()) }) }
}
impl StylistLlm for MissingKeyTool {
    fn generate_outfits(&self, _: Vec<Garment>, _: OutfitRequest, _: Option<(Vec<u8>, String)>) -> ToolFuture<'_, Vec<OutfitProposal>> {
        Box::pin(async move { Err(self.error()) })
    }
}

/// Selector de implementaciones de herramientas IA activas para los agentes.
#[derive(Clone)]
pub struct AgentToolkit {
    pub bg_remover: Arc<dyn BgRemover>,
    pub vision_tagger: Arc<dyn VisionTagger>,
    pub web_scout: Arc<dyn WebScout>,
    pub stylist_llm: Arc<dyn StylistLlm>,
}

impl AgentToolkit {
    /// Construye el kit de herramientas según `MOCK_MODE` y las claves configuradas.
    pub fn from_config(config: &AppConfig) -> Self {
        if config.mock_mode {
            let mock = Arc::new(MockTools);
            return Self::with_tools(mock.clone(), mock.clone(), mock.clone(), mock);
        }
        let (vision_tagger, stylist_llm) = build_gemini_tools(config);
        Self::with_tools(build_bg_remover(config), vision_tagger, build_web_scout(config), stylist_llm)
    }

    /// Construye un kit con implementaciones explícitas (útil para pruebas).
    pub fn with_tools(
        bg_remover: Arc<dyn BgRemover>, vision_tagger: Arc<dyn VisionTagger>,
        web_scout: Arc<dyn WebScout>, stylist_llm: Arc<dyn StylistLlm>,
    ) -> Self {
        Self { bg_remover, vision_tagger, web_scout, stylist_llm }
    }
}

pub(crate) fn tool_to_app_error(err: ToolError) -> AppError {
    AppError::internal(err.user_message, err.internal_detail)
}

fn build_bg_remover(config: &AppConfig) -> Arc<dyn BgRemover> {
    let key = config.remove_bg_api_key.as_deref();
    match init_client(key, ENV_REMOVE_BG, "RemoveBgClient", |k| RemoveBgClient::new(k, config.http_timeout_secs)) {
        Some(client) => Arc::new(client),
        None => Arc::new(MissingKeyTool { env_var: ENV_REMOVE_BG, feature: FEATURE_REMOVE_BG }),
    }
}

fn build_gemini_tools(config: &AppConfig) -> (Arc<dyn VisionTagger>, Arc<dyn StylistLlm>) {
    let key = config.gemini_api_key.as_deref();
    match init_client(key, ENV_GEMINI, "GeminiClient", |k| GeminiClient::new(k, config.gemini_model.clone(), config.http_timeout_secs)) {
        Some(client) => { let shared = Arc::new(client); (shared.clone(), shared) }
        None => (
            Arc::new(MissingKeyTool { env_var: ENV_GEMINI, feature: FEATURE_VISION }),
            Arc::new(MissingKeyTool { env_var: ENV_GEMINI, feature: FEATURE_STYLIST }),
        ),
    }
}

fn build_web_scout(config: &AppConfig) -> Arc<dyn WebScout> {
    let key = config.serper_api_key.as_deref();
    match init_client(key, ENV_SERPER, "SerperClient", |k| SerperClient::new(k, config.http_timeout_secs)) {
        Some(client) => Arc::new(client),
        None => Arc::new(MissingKeyTool { env_var: ENV_SERPER, feature: FEATURE_WEB_SCOUT }),
    }
}

fn init_client<T>(
    raw_key: Option<&str>, env_var: &'static str, label: &str, build: impl FnOnce(String) -> Result<T, ToolError>,
) -> Option<T> {
    let Some(key) = raw_key.map(str::trim).filter(|k| !k.is_empty()).map(str::to_string) else {
        tracing::warn!(env_var, "API key faltante en modo real");
        return None;
    };
    match build(key) {
        Ok(client) => Some(client),
        Err(err) => { tracing::warn!(detail = %err.internal_detail, "Error creando {label}"); None }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::config::{
        DEFAULT_FRONTEND_ORIGIN, DEFAULT_GEMINI_MODEL, DEFAULT_HTTP_TIMEOUT_SECS,
        DEFAULT_MAX_UPLOAD_BYTES,
    };

    fn config_real_without_keys() -> AppConfig {
        AppConfig {
            host: "127.0.0.1".to_string(),
            port: 0,
            mock_mode: false,
            data_dir: PathBuf::from("./tmp"),
            max_upload_bytes: DEFAULT_MAX_UPLOAD_BYTES,
            http_timeout_secs: DEFAULT_HTTP_TIMEOUT_SECS,
            frontend_origin: DEFAULT_FRONTEND_ORIGIN.to_string(),
            gemini_api_key: None,
            gemini_model: DEFAULT_GEMINI_MODEL.to_string(),
            remove_bg_api_key: None,
            serper_api_key: None,
        }
    }

    #[tokio::test]
    async fn real_mode_without_keys_injects_safe_missing_key_errors() {
        let toolkit = AgentToolkit::from_config(&config_real_without_keys());

        let bg_err = toolkit
            .bg_remover
            .remove_background(vec![1, 2], "a.png".to_string())
            .await
            .unwrap_err();
        assert!(bg_err.user_message.contains("REMOVE_BG_API_KEY"));
        assert!(bg_err.user_message.contains("MOCK_MODE=true"));

        let vision_err = toolkit
            .vision_tagger
            .tag_garment(vec![1, 2], "image/png".to_string())
            .await
            .unwrap_err();
        assert!(vision_err.user_message.contains("GEMINI_API_KEY"));

        let scout_err = toolkit
            .web_scout
            .search_shopping("camisa".to_string())
            .await
            .unwrap_err();
        assert!(scout_err.user_message.contains("SERPER_API_KEY"));

        let stylist_err = toolkit
            .stylist_llm
            .generate_outfits(
                vec![],
                OutfitRequest {
                    anchor_garment_ids: vec![],
                    occasion: "diario".to_string(),
                    season: crate::models::garment::Season::Primavera,
                    style: "casual".to_string(),
                    reference_image_url: None,
                },
                None,
            )
            .await
            .unwrap_err();
        assert!(stylist_err.user_message.contains("GEMINI_API_KEY"));
    }
}
