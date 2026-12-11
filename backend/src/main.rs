#[allow(dead_code)]
mod config;
#[allow(dead_code)]
mod error;
#[allow(dead_code)]
mod models;
#[allow(dead_code)]
mod storage;
#[allow(dead_code)]
mod tools;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let cfg = config::AppConfig::from_env();
    tracing::info!(
        host = %cfg.host,
        port = cfg.port,
        mock_mode = cfg.mock_mode,
        "Wybie backend — T1.1 inicializado."
    );
}
