pub mod auth;
pub mod garments;
pub mod garments_from_url;
pub mod jobs;
pub mod outfits;
pub mod search;

use axum::extract::{DefaultBodyLimit, State};
use axum::http::{header, HeaderValue, Method};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use serde::Serialize;
use tower_http::cors::{AllowOrigin, Any, CorsLayer};
use tower_http::services::ServeDir;

use crate::agents::AgentToolkit;
use crate::config::AppConfig;
use crate::jobs::manager::JobManager;
use crate::storage::auth_store::AuthStore;
use crate::storage::cache::DiskCache;
use crate::storage::json_store::JsonStore;

const MULTIPART_OVERHEAD_BYTES: usize = 256 * 1024;
const MOCK_ASSETS_DIR: &str = "assets/mock";
const UPLOADS_SUBDIR: &str = "uploads";
const WILDCARD_ORIGIN: &str = "*";
const HEALTH_STATUS_OK: &str = "ok";

const ROUTE_HEALTH: &str = "/api/health";
const ROUTE_AUTH_REGISTER: &str = "/api/auth/register";
const ROUTE_AUTH_LOGIN: &str = "/api/auth/login";
const ROUTE_AUTH_ME: &str = "/api/auth/me";
const ROUTE_AUTH_LOGOUT: &str = "/api/auth/logout";
const ROUTE_GARMENTS: &str = "/api/garments";
const ROUTE_GARMENTS_UPLOAD: &str = "/api/garments/upload";
const ROUTE_GARMENTS_FROM_URL: &str = "/api/garments/from-url";
const ROUTE_GARMENT_BY_ID: &str = "/api/garments/{id}";
const ROUTE_SEARCH: &str = "/api/search";
const ROUTE_OUTFITS: &str = "/api/outfits";
const ROUTE_OUTFITS_GENERATE: &str = "/api/outfits/generate";
const ROUTE_OUTFITS_REFERENCE: &str = "/api/outfits/reference";
const ROUTE_JOB_BY_ID: &str = "/api/jobs/{id}";
const ROUTE_UPLOADS: &str = "/uploads";
const ROUTE_MOCK_ASSETS: &str = "/assets/mock";

/// Estado compartido por todos los handlers HTTP del backend.
#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub store: JsonStore,
    pub auth: AuthStore,
    pub cache: DiskCache,
    pub jobs: JobManager,
    pub agents: AgentToolkit,
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    mock_mode: bool,
}

/// Construye el router HTTP principal con rutas de API, estáticos, CORS y límite de cuerpo.
pub fn build_router(state: AppState) -> Router {
    let body_limit = state
        .config
        .max_upload_bytes
        .saturating_add(MULTIPART_OVERHEAD_BYTES);
    let cors = build_cors_layer(&state.config.frontend_origin);
    let uploads_dir = state.config.data_dir.join(UPLOADS_SUBDIR);

    Router::new()
        .route(ROUTE_HEALTH, get(health))
        .route(ROUTE_AUTH_REGISTER, post(auth::register))
        .route(ROUTE_AUTH_LOGIN, post(auth::login))
        .route(ROUTE_AUTH_ME, get(auth::me))
        .route(ROUTE_AUTH_LOGOUT, post(auth::logout))
        .route(ROUTE_GARMENTS, get(garments::list_garments))
        .route(ROUTE_GARMENTS_UPLOAD, post(garments::upload_garment))
        .route(
            ROUTE_GARMENTS_FROM_URL,
            post(garments_from_url::create_garment_from_url),
        )
        .route(
            ROUTE_GARMENT_BY_ID,
            patch(garments::update_garment_name).delete(garments::delete_garment),
        )
        .route(ROUTE_SEARCH, post(search::search_garments))
        .route(ROUTE_OUTFITS, get(outfits::list_outfits))
        .route(ROUTE_OUTFITS_GENERATE, post(outfits::generate_outfits))
        .route(ROUTE_OUTFITS_REFERENCE, post(outfits::upload_reference))
        .route(ROUTE_JOB_BY_ID, get(jobs::get_job))
        .nest_service(ROUTE_UPLOADS, ServeDir::new(uploads_dir))
        .nest_service(ROUTE_MOCK_ASSETS, ServeDir::new(MOCK_ASSETS_DIR))
        .layer(DefaultBodyLimit::max(body_limit))
        .layer(cors)
        .with_state(state)
}

async fn health(State(state): State<AppState>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: HEALTH_STATUS_OK,
        mock_mode: state.config.mock_mode,
    })
}

fn build_cors_layer(frontend_origin: &str) -> CorsLayer {
    let base = CorsLayer::new()
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::CONTENT_TYPE,
            header::ACCEPT,
            header::AUTHORIZATION,
        ]);

    match parse_allowed_origins(frontend_origin) {
        Some(origins) => base.allow_origin(AllowOrigin::list(origins)),
        None => base.allow_origin(Any),
    }
}

fn parse_allowed_origins(raw: &str) -> Option<Vec<HeaderValue>> {
    let entries: Vec<&str> = raw
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .collect();

    if entries.is_empty() || entries.contains(&WILDCARD_ORIGIN) {
        return None;
    }

    let origins: Vec<HeaderValue> = entries
        .into_iter()
        .filter_map(|entry| HeaderValue::from_str(entry).ok())
        .collect();

    if origins.is_empty() {
        return None;
    }

    Some(origins)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_allowed_origins_handles_wildcard_and_empty() {
        assert!(parse_allowed_origins("").is_none());
        assert!(parse_allowed_origins("   ").is_none());
        assert!(parse_allowed_origins("*").is_none());
        assert!(parse_allowed_origins("http://localhost:5173, *").is_none());
    }

    #[test]
    fn parse_allowed_origins_supports_single_and_lan_list() {
        let single = parse_allowed_origins("http://localhost:5173").unwrap();
        assert_eq!(single.len(), 1);
        assert_eq!(single[0], "http://localhost:5173");

        let lan = parse_allowed_origins("http://localhost:5173, http://192.168.1.42:5173 ").unwrap();
        assert_eq!(lan.len(), 2);
        assert_eq!(lan[0], "http://localhost:5173");
        assert_eq!(lan[1], "http://192.168.1.42:5173");
    }
}

#[cfg(test)]
mod e2e_tests;
