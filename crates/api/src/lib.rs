pub mod config;
pub mod error;
pub mod routes;
pub mod service;

use std::sync::Arc;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::{HeaderValue, Method, header};
use axum::routing::{get, post};
use index_pilot_core::error::CoreError;
use tokio::sync::Mutex;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::trace::TraceLayer;

use config::validate_cors_origin;
use service::ApiService;

/// Maximum JSON request body size accepted by API routes (2 MiB).
pub const MAX_REQUEST_BODY_BYTES: usize = 2 * 1024 * 1024;

/// Shared application state injected into Axum handlers.
#[derive(Clone)]
pub struct AppState {
    pub service: Arc<dyn ApiService>,
    pub db_mutation_lock: Arc<Mutex<()>>,
}

impl AppState {
    /// Wrap an `ApiService` implementation with a fresh mutation lock.
    pub fn new(service: Arc<dyn ApiService>) -> Self {
        Self {
            service,
            db_mutation_lock: Arc::new(Mutex::new(())),
        }
    }
}

/// Construct the Axum router mounted under `/api/v1` with CORS, body limit, and tracing.
pub fn build_router(state: AppState, cors_origins: &[String]) -> Result<Router, CoreError> {
    if cors_origins.is_empty() {
        return Err(CoreError::Config(
            "CORS_ORIGINS must contain at least one origin".to_string(),
        ));
    }

    let origin_headers: Vec<HeaderValue> = cors_origins
        .iter()
        .map(|origin| {
            let clean = validate_cors_origin(origin)?;
            HeaderValue::from_str(&clean).map_err(|e| {
                CoreError::Config(format!("invalid CORS origin header '{origin}': {e}"))
            })
        })
        .collect::<Result<Vec<_>, _>>()?;

    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(origin_headers))
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers([header::CONTENT_TYPE, header::ACCEPT]);

    let api_v1 = Router::new()
        .route("/health", get(routes::health))
        .route("/presets", get(routes::presets))
        .route("/schema", get(routes::schema))
        .route("/analyze", post(routes::analyze))
        .route("/benchmark", post(routes::benchmark))
        .route("/rollback", post(routes::rollback))
        .route("/seed", post(routes::seed))
        .route("/report", post(routes::report));

    Ok(Router::new()
        .nest("/api/v1", api_v1)
        .layer(DefaultBodyLimit::max(MAX_REQUEST_BODY_BYTES))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use index_pilot_core::CoreConfig;
    use index_pilot_core::error::CoreError;

    use super::*;
    use crate::service::CoreService;

    #[tokio::test]
    async fn build_router_should_reject_empty_and_invalid_cors_origins() {
        let cfg = CoreConfig::from_lookup(|_| None).expect("default config");
        let svc = Arc::new(CoreService::from_config(&cfg).expect("lazy core service"));
        let state = AppState::new(svc);

        let empty_err = build_router(state.clone(), &[]).expect_err("empty origins must fail");
        assert!(matches!(empty_err, CoreError::Config(_)));

        let bad_err = build_router(state, &["ftp://localhost:5173".to_string()])
            .expect_err("non-http origin must fail");
        assert!(matches!(bad_err, CoreError::Config(_)));
    }
}
