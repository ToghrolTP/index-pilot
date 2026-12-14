use std::collections::HashMap;
use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use index_pilot_api::routes::{BenchmarkRequest, HealthResponse, RollbackResponse};
use index_pilot_api::service::CoreService;
use index_pilot_api::{AppState, build_router};
use index_pilot_core::CoreConfig;
use index_pilot_core::models::{
    BenchmarkReport, SchemaContext, SeedStats, SuggestedIndex, preset_queries,
};
use serde::de::DeserializeOwned;
use tower::ServiceExt;

async fn send_json<T: DeserializeOwned>(
    router: &axum::Router,
    method: Method,
    uri: &str,
    body: Option<String>,
) -> T {
    let mut req = Request::builder().method(method).uri(uri);
    let payload = match body {
        Some(json) => {
            req = req.header(header::CONTENT_TYPE, "application/json");
            Body::from(json)
        }
        None => Body::empty(),
    };
    let res = router
        .clone()
        .oneshot(req.body(payload).expect("valid request"))
        .await
        .expect("router response");
    let status = res.status();
    let bytes = to_bytes(res.into_body(), 2 * 1024 * 1024)
        .await
        .expect("response bytes");
    assert_eq!(
        status,
        StatusCode::OK,
        "unexpected status for {uri}: {}",
        String::from_utf8_lossy(&bytes)
    );
    serde_json::from_slice(&bytes).expect("valid JSON response DTO")
}

#[tokio::test]
#[ignore = "requires live PostgreSQL via DATABASE_URL (e.g. docker compose up -d)"]
async fn end_to_end_api_health_seed_schema_benchmark_and_rollback() {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://postgres:postgres@localhost:5432/index_pilot".to_string());
    let env = HashMap::from([("DATABASE_URL", url.as_str())]);
    let cfg = CoreConfig::from_lookup(|k| env.get(k).map(|v| (*v).to_string()))
        .expect("valid CoreConfig");

    let service = Arc::new(CoreService::from_config(&cfg).expect("CoreService"));
    let router = build_router(
        AppState::new(service),
        &["http://localhost:5173".to_string()],
    )
    .expect("build_router");

    let health: HealthResponse = send_json(&router, Method::GET, "/api/v1/health", None).await;
    assert_eq!(health.status, "ok");
    assert!(health.db_connected);

    let seed: SeedStats = send_json(&router, Method::POST, "/api/v1/seed", None).await;
    assert_eq!(seed.total_rows, 230_000);

    let schema: SchemaContext = send_json(&router, Method::GET, "/api/v1/schema", None).await;
    assert_eq!(schema.tables.len(), 4);

    let preset = &preset_queries()[0];
    let bench_req = serde_json::to_string(&BenchmarkRequest {
        sql: preset.sql.clone(),
        indexes: vec![SuggestedIndex {
            name: "idx_opt_orders_status_created_total".to_string(),
            table: "orders".to_string(),
            ddl: "CREATE INDEX IF NOT EXISTS idx_opt_orders_status_created_total ON orders (status, created_at, total_cents DESC);".to_string(),
            rationale: "Covers status + created_at filter and total_cents DESC sort.".to_string(),
        }],
        optimized_query: None,
    })
    .expect("serialize BenchmarkRequest");

    let report: BenchmarkReport =
        send_json(&router, Method::POST, "/api/v1/benchmark", Some(bench_req)).await;
    assert!(
        report.after.execution_time_ms <= report.before.execution_time_ms,
        "expected after <= before, got before={}ms after={}ms",
        report.before.execution_time_ms,
        report.after.execution_time_ms
    );
    assert!(
        report
            .after
            .scan_types
            .iter()
            .any(|s| s.contains("Index") || s.contains("Bitmap")),
        "expected index/bitmap scan after applying index, got {:?}",
        report.after.scan_types
    );

    let rollback: RollbackResponse =
        send_json(&router, Method::POST, "/api/v1/rollback", None).await;
    assert!(
        rollback
            .dropped_indexes
            .iter()
            .any(|n| n == "idx_opt_orders_status_created_total")
    );

    let remaining: RollbackResponse =
        send_json(&router, Method::POST, "/api/v1/rollback", None).await;
    assert!(remaining.dropped_indexes.is_empty());
}
