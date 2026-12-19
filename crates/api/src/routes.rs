use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use chrono::Utc;
use index_pilot_core::db::validate_read_only_sql;
use index_pilot_core::models::{
    AnalysisResult, BenchmarkReport, Lang, LlmProviderMode, PresetQuery, SchemaContext, SeedStats,
    SuggestedIndex, preset_queries,
};
use index_pilot_core::report::render_markdown_report;
use index_pilot_core::validator::Validator;
use serde::{Deserialize, Serialize};
use tokio::sync::OwnedMutexGuard;

use crate::AppState;
use crate::error::ApiError;

fn default_lang_en() -> Lang {
    Lang::En
}

fn lock_db_mutations(state: &AppState) -> Result<OwnedMutexGuard<()>, ApiError> {
    Arc::clone(&state.mutation_lock)
        .try_lock_owned()
        .map_err(|_| ApiError::Busy("another database operation is already running"))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub db_connected: bool,
    pub db_detail: String,
    pub llm_provider: LlmProviderMode,
    pub llm_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresetsResponse {
    pub presets: Vec<PresetQuery>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzeRequest {
    pub sql: String,
    #[serde(default = "default_lang_en")]
    pub lang: Lang,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkRequest {
    pub sql: String,
    pub indexes: Vec<SuggestedIndex>,
    #[serde(default)]
    pub optimized_query: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollbackResponse {
    pub dropped_indexes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportRequest {
    pub analysis: AnalysisResult,
    #[serde(default)]
    pub benchmark: Option<BenchmarkReport>,
    pub lang: Lang,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportResponse {
    pub filename: String,
    pub markdown: String,
}

pub async fn health(State(state): State<AppState>) -> Json<HealthResponse> {
    let (status, db_connected, db_detail) = match state.db.health_check().await {
        Ok(()) => ("ok".to_string(), true, "Connected".to_string()),
        Err(_) => (
            "degraded".to_string(),
            false,
            "PostgreSQL unreachable".to_string(),
        ),
    };

    Json(HealthResponse {
        status,
        db_connected,
        db_detail,
        llm_provider: state.llm_provider,
        llm_status: state.advisor.provider_status_label(),
    })
}

pub async fn presets() -> Json<PresetsResponse> {
    Json(PresetsResponse {
        presets: preset_queries(),
    })
}

pub async fn schema(State(state): State<AppState>) -> Result<Json<SchemaContext>, ApiError> {
    Ok(Json(state.db.extract_schema().await?))
}

pub async fn analyze(
    State(state): State<AppState>,
    Json(req): Json<AnalyzeRequest>,
) -> Result<Json<AnalysisResult>, ApiError> {
    let query = validate_read_only_sql(&req.sql)?;
    let schema = state.db.extract_schema().await?;
    let baseline = state.db.explain_analyze(&query).await?;
    let recommendation = state
        .advisor
        .analyze(&query, &schema, &baseline, req.lang)
        .await?;
    Ok(Json(AnalysisResult {
        query,
        baseline,
        recommendation,
    }))
}

pub async fn benchmark(
    State(state): State<AppState>,
    Json(req): Json<BenchmarkRequest>,
) -> Result<Json<BenchmarkReport>, ApiError> {
    let _guard = lock_db_mutations(&state)?;
    let report = Validator::new(state.db.clone())
        .apply_and_benchmark(&req.sql, &req.indexes, req.optimized_query.as_deref())
        .await?;
    Ok(Json(report))
}

pub async fn rollback(State(state): State<AppState>) -> Result<Json<RollbackResponse>, ApiError> {
    let _guard = lock_db_mutations(&state)?;
    let dropped_indexes = Validator::new(state.db.clone())
        .rollback_optimizer_indexes()
        .await?;
    Ok(Json(RollbackResponse { dropped_indexes }))
}

pub async fn seed(State(state): State<AppState>) -> Result<Json<SeedStats>, ApiError> {
    let _guard = lock_db_mutations(&state)?;
    Ok(Json(state.db.seed_ecommerce_data().await?))
}

pub async fn report(Json(req): Json<ReportRequest>) -> Json<ReportResponse> {
    let markdown = render_markdown_report(&req.analysis, req.benchmark.as_ref(), req.lang);
    let filename = format!(
        "index-pilot-{}-{}.md",
        Utc::now().format("%Y%m%d-%H%M%S"),
        req.lang.as_code()
    );
    Json(ReportResponse { filename, markdown })
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{Body, to_bytes};
    use axum::http::{Method, Request, StatusCode, header};
    use index_pilot_core::CoreConfig;
    use index_pilot_core::models::{AiRecommendation, PlanMetrics};
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use crate::build_router;

    fn test_router() -> axum::Router {
        let cfg = CoreConfig {
            database_url: "postgres://postgres:postgres@127.0.0.1:1/index_pilot".into(),
            ..Default::default()
        };
        let state = AppState::from_config(&cfg).unwrap();
        build_router(state, &["http://localhost:5173".into()]).unwrap()
    }

    #[tokio::test]
    async fn presets_endpoint_returns_five_queries() {
        let res = test_router()
            .oneshot(Request::get("/api/v1/presets").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let bytes = to_bytes(res.into_body(), 64 * 1024).await.unwrap();
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["presets"].as_array().unwrap().len(), 5);
    }

    #[tokio::test]
    async fn analyze_rejects_unsafe_sql_before_db() {
        let res = test_router()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/analyze")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"sql":"DROP TABLE orders;","lang":"en"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn report_endpoint_renders_persian_markdown() {
        let payload = ReportRequest {
            analysis: AnalysisResult {
                query: "SELECT 1".into(),
                baseline: PlanMetrics {
                    execution_time_ms: 1.0,
                    planning_time_ms: 0.1,
                    total_cost: 1.0,
                    startup_cost: 0.0,
                    actual_rows: 1,
                    shared_hit_blocks: 1,
                    shared_read_blocks: 0,
                    scan_types: vec![],
                    raw_plan: json!([]),
                },
                recommendation: AiRecommendation {
                    lang: Lang::Fa,
                    provider_used: "ollama".into(),
                    bottleneck_summary: "مشکل".into(),
                    suggested_indexes: vec![],
                    optimized_query: None,
                },
            },
            benchmark: None,
            lang: Lang::Fa,
        };
        let res = test_router()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/report")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_string(&payload).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let bytes = to_bytes(res.into_body(), 64 * 1024).await.unwrap();
        let report: ReportResponse = serde_json::from_slice(&bytes).unwrap();
        assert!(report.filename.ends_with("-fa.md"));
        assert!(report.markdown.contains("گزارش بهینه‌سازی"));
    }
}
