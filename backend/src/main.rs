mod agents;
mod api;
mod config;
mod error;
mod jobs;
mod models;
mod storage;
mod tools;

use tracing_subscriber::EnvFilter;

use crate::agents::AgentToolkit;
use crate::api::{build_router, AppState};
use crate::config::AppConfig;
use crate::jobs::manager::JobManager;
use crate::storage::auth_store::AuthStore;
use crate::storage::cache::DiskCache;
use crate::storage::json_store::JsonStore;

const DEFAULT_LOG_FILTER: &str = "wybie_backend=info,tower_http=info";

#[tokio::main]
async fn main() {
    init_tracing();

    let config = AppConfig::from_env();
    let address = format!("{}:{}", config.host, config.port);
    let agents = AgentToolkit::from_config(&config);
    let state = AppState {
        store: JsonStore::new(&config.data_dir),
        auth: AuthStore::new(&config.data_dir),
        cache: DiskCache::new(&config.data_dir),
        jobs: JobManager::new(),
        agents,
        config,
    };

    seed_mock_closet(&state).await;

    let router = build_router(state.clone());
    let listener = match tokio::net::TcpListener::bind(&address).await {
        Ok(bound) => bound,
        Err(err) => {
            tracing::error!(address = %address, detail = %err, "No se pudo enlazar el servidor");
            std::process::exit(1);
        }
    };

    tracing::info!(
        address = %address,
        mock_mode = state.config.mock_mode,
        "Wybie backend escuchando peticiones HTTP"
    );

    if let Err(err) = axum::serve(listener, router).await {
        tracing::error!(detail = %err, "Error fatal en el servidor HTTP");
        std::process::exit(1);
    }
}

fn init_tracing() {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(DEFAULT_LOG_FILTER));
    tracing_subscriber::fmt().with_env_filter(filter).init();
}

async fn seed_mock_closet(state: &AppState) {
    if !state.config.mock_mode {
        return;
    }

    match crate::storage::seed::seed_closet_if_empty(&state.store).await {
        Ok(0) => {}
        Ok(count) => tracing::info!(count, "Clóset inicial sembrado en MOCK_MODE"),
        Err(err) => tracing::warn!(detail = %err, "No se pudo sembrar el clóset inicial"),
    }
}
