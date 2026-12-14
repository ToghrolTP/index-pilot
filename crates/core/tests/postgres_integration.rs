use index_pilot_core::db::DbClient;
use index_pilot_core::models::{SuggestedIndex, preset_queries};
use index_pilot_core::validator::Validator;

#[tokio::test]
#[ignore = "requires live PostgreSQL via DATABASE_URL (e.g. docker compose up -d)"]
async fn end_to_end_seed_explain_apply_benchmark_and_rollback() {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://postgres:postgres@localhost:5432/index_pilot".to_string());

    let db = DbClient::connect(&url)
        .await
        .expect("connect to docker postgres");
    db.health_check().await.expect("health check");

    let stats = db.seed_ecommerce_data().await.expect("seed 230k rows");
    assert_eq!(stats.total_rows, 230_000);

    let schema = db.extract_schema().await.expect("extract schema");
    assert_eq!(schema.tables.len(), 4);
    assert!(
        schema
            .tables
            .iter()
            .any(|t| t.name == "order_items" && t.estimated_rows >= 100_000)
    );

    let preset = &preset_queries()[0];
    let baseline = db
        .explain_analyze(&preset.sql)
        .await
        .expect("baseline plan");
    assert!(baseline.execution_time_ms > 0.0);
    assert!(baseline.scan_types.iter().any(|s| s.contains("Seq Scan")));

    let suggested = vec![SuggestedIndex {
        name: "idx_opt_orders_status_created_total".to_string(),
        table: "orders".to_string(),
        ddl: "CREATE INDEX IF NOT EXISTS idx_opt_orders_status_created_total ON orders (status, created_at, total_cents DESC);".to_string(),
        rationale: "Covers status + created_at range filter.".to_string(),
    }];

    let validator = Validator::new(db.clone());
    let report = validator
        .apply_and_benchmark(&preset.sql, &suggested, None)
        .await
        .expect("apply and benchmark");
    assert!(report.after.execution_time_ms <= report.before.execution_time_ms);
    assert!(
        report
            .after
            .scan_types
            .iter()
            .any(|s| s.contains("Index") || s.contains("Bitmap")),
        "expected index/bitmap scan after applying index, got {:?}",
        report.after.scan_types
    );

    let dropped = validator
        .rollback_optimizer_indexes()
        .await
        .expect("rollback idx_opt_*");
    assert!(
        dropped
            .iter()
            .any(|n| n == "idx_opt_orders_status_created_total")
    );

    let remaining = db
        .list_optimizer_indexes()
        .await
        .expect("list remaining optimizer indexes");
    assert!(remaining.is_empty());
}
