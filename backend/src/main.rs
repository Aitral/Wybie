#[allow(dead_code)]
mod models;
#[allow(dead_code)]
mod tools;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    tracing::info!("Wybie backend — contratos Fase 0 inicializados.");
}
