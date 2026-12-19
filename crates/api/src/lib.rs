pub mod config;
pub mod error;
pub mod routes;

use std::sync::Arc;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::{HeaderValue, Method, header};
use axum::routing::{get, post};
use index_pilot_core::CoreConfig;
use index_pilot_core::ai::AiAdvisor;
use index_pilot_core::db::DbClient;
use index_pilot_core::error::CoreError;
use index_pilot_core::models::LlmProviderMode;
use tokio::sync::Mutex;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::trace::TraceLayer;

use config::validate_cors_origin;

pub const MAX_REQUEST_BODY_BYTES: usize = 2 * 1024 * 1024;

/// Shared state passed directly to Axum route handlers.
#[derive(Clone)]
pub struct AppState {
    pub db: DbClient,
    pub advisor: AiAdvisor,
    pub llm_provider: LlmProviderMode,
    pub mutation_lock: Arc<Mutex<()>>,
}

impl AppState {
    pub fn from_config(config: &CoreConfig) -> Result<Self, CoreError> {
        Ok(Self {
            db: DbClient::connect_lazy(&config.database_url)?,
            advisor: AiAdvisor::from_config(config)?,
            llm_provider: config.llm_provider,
            mutation_lock: Arc::new(Mutex::new(())),
        })
    }
}

/// Build the Axum router under `/api/v1` with CORS, body limit, and request tracing.
pub fn build_router(state: AppState, cors_origins: &[String]) -> Result<Router, CoreError> {
    if cors_origins.is_empty() {
        return Err(CoreError::Config("CORS_ORIGINS cannot be empty".into()));
    }

    let origins: Vec<HeaderValue> = cors_origins
        .iter()
        .map(|raw| {
            let clean = validate_cors_origin(raw)?;
            HeaderValue::from_str(&clean)
                .map_err(|e| CoreError::Config(format!("invalid CORS origin '{raw}': {e}")))
        })
        .collect::<Result<Vec<_>, _>>()?;

    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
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
