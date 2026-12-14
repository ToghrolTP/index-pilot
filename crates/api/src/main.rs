use std::process::ExitCode;
use std::sync::Arc;

use axum::Router;
use index_pilot_api::config::ApiConfig;
use index_pilot_api::service::CoreService;
use index_pilot_api::{AppState, build_router};
use index_pilot_core::error::CoreError;
use tracing_subscriber::EnvFilter;

fn build_app(cfg: &ApiConfig) -> Result<Router, CoreError> {
    let service = Arc::new(CoreService::from_config(&cfg.core)?);
    let state = AppState::new(service);
    build_router(state, &cfg.cors_origins)
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(err) = tokio::signal::ctrl_c().await {
            tracing::error!(error = %err, "failed to install Ctrl+C signal handler");
            std::future::pending::<()>().await;
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sigterm) => {
                sigterm.recv().await;
            }
            Err(err) => {
                tracing::error!(error = %err, "failed to install SIGTERM signal handler");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }

    tracing::info!("shutdown signal received, draining connections");
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    // Load .env via ApiConfig::from_env() before EnvFilter reads RUST_LOG.
    let cfg = ApiConfig::from_env()?;
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("index_pilot_api=info,tower_http=info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let router = build_app(&cfg)?;

    let listener = tokio::net::TcpListener::bind((cfg.host.as_str(), cfg.port)).await?;
    let local_addr = listener.local_addr()?;
    tracing::info!(config = ?cfg, addr = %local_addr, "starting index-pilot-api");

    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("index-pilot-api fatal error: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode};
    use serde_json::Value;
    use tower::ServiceExt;

    use super::*;

    #[tokio::test]
    async fn build_app_should_construct_router_serving_presets_without_live_postgres() {
        let env = HashMap::from([(
            "DATABASE_URL",
            "postgres://postgres:postgres@127.0.0.1:1/index_pilot",
        )]);
        let cfg = ApiConfig::from_lookup(|k| env.get(k).map(|v| (*v).to_string()))
            .expect("valid api config");
        let router = build_app(&cfg).expect("build router lazily");

        let res = router
            .oneshot(
                Request::builder()
                    .uri("/api/v1/presets")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(res.status(), StatusCode::OK);

        let bytes = to_bytes(res.into_body(), 64 * 1024)
            .await
            .expect("body bytes");
        let json: Value = serde_json::from_slice(&bytes).expect("json");
        assert_eq!(json["presets"].as_array().map(Vec::len), Some(5));
    }
}
