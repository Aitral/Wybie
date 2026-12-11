use std::path::PathBuf;

pub const DEFAULT_HOST: &str = "0.0.0.0";
pub const DEFAULT_PORT: u16 = 8080;
pub const DEFAULT_DATA_DIR: &str = "./data";
pub const DEFAULT_MAX_UPLOAD_BYTES: usize = 8 * 1024 * 1024;
pub const DEFAULT_HTTP_TIMEOUT_SECS: u64 = 25;
pub const DEFAULT_FRONTEND_ORIGIN: &str = "http://localhost:5173";
pub const DEFAULT_GEMINI_MODEL: &str = "gemini-2.5-flash";

const DEFAULT_MOCK_MODE: bool = true;

/// Configuración global del servidor backend cargada desde variables de entorno.
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub mock_mode: bool,
    pub data_dir: PathBuf,
    pub max_upload_bytes: usize,
    pub http_timeout_secs: u64,
    pub frontend_origin: String,
    pub gemini_api_key: Option<String>,
    pub gemini_model: String,
    pub remove_bg_api_key: Option<String>,
    pub serper_api_key: Option<String>,
}

impl AppConfig {
    /// Carga la configuración desde `.env` (si existe) y variables de entorno del sistema.
    pub fn from_env() -> Self {
        dotenvy::dotenv().ok();

        Self {
            host: env_string("HOST", DEFAULT_HOST),
            port: env_parsed("PORT", DEFAULT_PORT),
            mock_mode: env_bool("MOCK_MODE", DEFAULT_MOCK_MODE),
            data_dir: PathBuf::from(env_string("DATA_DIR", DEFAULT_DATA_DIR)),
            max_upload_bytes: env_parsed("MAX_UPLOAD_BYTES", DEFAULT_MAX_UPLOAD_BYTES),
            http_timeout_secs: env_parsed("HTTP_TIMEOUT_SECS", DEFAULT_HTTP_TIMEOUT_SECS),
            frontend_origin: env_string("FRONTEND_ORIGIN", DEFAULT_FRONTEND_ORIGIN),
            gemini_api_key: env_optional_secret("GEMINI_API_KEY"),
            gemini_model: env_string("GEMINI_MODEL", DEFAULT_GEMINI_MODEL),
            remove_bg_api_key: env_optional_secret("REMOVE_BG_API_KEY"),
            serper_api_key: env_optional_secret("SERPER_API_KEY"),
        }
    }
}

fn env_string(key: &str, default: &str) -> String {
    env_optional_secret(key).unwrap_or_else(|| default.to_string())
}

fn env_optional_secret(key: &str) -> Option<String> {
    let Ok(raw) = std::env::var(key) else {
        return None;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.to_string())
}

fn env_parsed<T: std::str::FromStr>(key: &str, default: T) -> T {
    let Ok(raw) = std::env::var(key) else {
        return default;
    };
    raw.trim().parse::<T>().unwrap_or(default)
}

fn env_bool(key: &str, default: bool) -> bool {
    let Ok(raw) = std::env::var(key) else {
        return default;
    };
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "si" => true,
        "false" | "0" | "no" => false,
        _ => default,
    }
}
