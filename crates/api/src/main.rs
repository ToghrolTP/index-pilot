use std::process::ExitCode;

use index_pilot_api::config::ApiConfig;
use index_pilot_api::{AppState, build_router};
use tracing_subscriber::EnvFilter;

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = ApiConfig::from_env()?;
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("index_pilot_api=info,tower_http=info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let state = AppState::from_config(&cfg.core)?;
    let router = build_router(state, &cfg.cors_origins)?;
    let listener = tokio::net::TcpListener::bind((cfg.host.as_str(), cfg.port)).await?;
    tracing::info!(addr = %listener.local_addr()?, "starting index-pilot-api");

    axum::serve(listener, router)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
            tracing::info!("shutting down");
        })
        .await?;

    Ok(())
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("index-pilot-api error: {err}");
            ExitCode::FAILURE
        }
    }
}
