use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use chrono::Utc;
use index_pilot_core::models::{
    AnalysisResult, BenchmarkReport, Lang, LlmProviderMode, PresetQuery, SchemaContext, SeedStats,
    SuggestedIndex, preset_queries,
};
use index_pilot_core::report::render_markdown_report;
use serde::{Deserialize, Serialize};
use tokio::sync::OwnedMutexGuard;

use crate::AppState;
use crate::error::{ApiError, ApiJson};

fn default_lang_en() -> Lang {
    Lang::En
}

fn try_acquire_mutation_lock(state: &AppState) -> Result<OwnedMutexGuard<()>, ApiError> {
    Arc::clone(&state.db_mutation_lock)
        .try_lock_owned()
        .map_err(|_| ApiError::busy("another database mutation operation is already in progress"))
}

/// Response payload for `GET /api/v1/health`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub db_connected: bool,
    pub db_detail: String,
    pub llm_provider: LlmProviderMode,
    pub llm_status: String,
}

/// Response payload for `GET /api/v1/presets`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetsResponse {
    pub presets: Vec<PresetQuery>,
}

/// Request payload for `POST /api/v1/analyze`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalyzeRequest {
    pub sql: String,
    #[serde(default = "default_lang_en")]
    pub lang: Lang,
}

/// Request payload for `POST /api/v1/benchmark`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BenchmarkRequest {
    pub sql: String,
    pub indexes: Vec<SuggestedIndex>,
    #[serde(default)]
    pub optimized_query: Option<String>,
}

/// Response payload for `POST /api/v1/rollback`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RollbackResponse {
    pub dropped_indexes: Vec<String>,
}

/// Request payload for `POST /api/v1/report`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReportRequest {
    pub analysis: AnalysisResult,
    #[serde(default)]
    pub benchmark: Option<BenchmarkReport>,
    pub lang: Lang,
}

/// Response payload for `POST /api/v1/report`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportResponse {
    pub filename: String,
    pub markdown: String,
}

/// `GET /api/v1/health` — reports database and LLM configuration readiness.
pub async fn health(State(state): State<AppState>) -> Json<HealthResponse> {
    let (status, db_connected, db_detail) = match state.service.health_check().await {
        Ok(()) => ("ok".to_string(), true, "Connected".to_string()),
        Err(err) => {
            tracing::warn!(error = %err, "database health check failed");
            (
                "degraded".to_string(),
                false,
                "PostgreSQL unreachable".to_string(),
            )
        }
    };

    Json(HealthResponse {
        status,
        db_connected,
        db_detail,
        llm_provider: state.service.llm_provider_mode(),
        llm_status: state.service.llm_status_label(),
    })
}

/// `GET /api/v1/presets` — lists built-in slow demo SQL queries.
pub async fn presets() -> Json<PresetsResponse> {
    Json(PresetsResponse {
        presets: preset_queries(),
    })
}

/// `GET /api/v1/schema` — returns current `public` PostgreSQL schema metadata.
pub async fn schema(State(state): State<AppState>) -> Result<Json<SchemaContext>, ApiError> {
    let schema = state.service.extract_schema().await?;
    Ok(Json(schema))
}

/// `POST /api/v1/analyze` — validates read-only SQL, runs EXPLAIN ANALYZE, and invokes AI advisor.
pub async fn analyze(
    State(state): State<AppState>,
    ApiJson(req): ApiJson<AnalyzeRequest>,
) -> Result<Json<AnalysisResult>, ApiError> {
    let result = state.service.analyze(&req.sql, req.lang).await?;
    Ok(Json(result))
}

/// `POST /api/v1/benchmark` — applies `idx_opt_*` indexes and benchmarks Before vs. After plans.
pub async fn benchmark(
    State(state): State<AppState>,
    ApiJson(req): ApiJson<BenchmarkRequest>,
) -> Result<Json<BenchmarkReport>, ApiError> {
    let _guard = try_acquire_mutation_lock(&state)?;
    let report = state
        .service
        .benchmark(&req.sql, &req.indexes, req.optimized_query.as_deref())
        .await?;
    Ok(Json(report))
}

/// `POST /api/v1/rollback` — drops all optimizer-managed `idx_opt_*` indexes.
pub async fn rollback(State(state): State<AppState>) -> Result<Json<RollbackResponse>, ApiError> {
    let _guard = try_acquire_mutation_lock(&state)?;
    let dropped_indexes = state.service.rollback_indexes().await?;
    Ok(Json(RollbackResponse { dropped_indexes }))
}

/// `POST /api/v1/seed` — populates realistic 230k-row e-commerce tables.
pub async fn seed(State(state): State<AppState>) -> Result<Json<SeedStats>, ApiError> {
    let _guard = try_acquire_mutation_lock(&state)?;
    let stats = state.service.seed_database().await?;
    Ok(Json(stats))
}

/// `POST /api/v1/report` — stateless Markdown report renderer (works offline).
pub async fn report(ApiJson(req): ApiJson<ReportRequest>) -> Json<ReportResponse> {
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
    use std::sync::{Arc, Mutex as StdMutex};

    use axum::body::{Body, to_bytes};
    use axum::http::{Method, Request, StatusCode, header};
    use index_pilot_core::error::CoreError;
    use index_pilot_core::models::{
        AiRecommendation, ColumnInfo, IndexInfo, PlanMetrics, SpeedupSummary, TableSchema,
    };
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use super::*;
    use crate::MAX_REQUEST_BODY_BYTES;
    use crate::build_router;
    use crate::service::{ApiService, BoxFuture};

    enum HealthBehavior {
        Ok,
        Err(String),
    }

    enum AnalyzeBehavior {
        Ok,
        UnsafeQuery,
        LlmUnavailable,
        LlmParse { raw: String, message: String },
    }

    struct MockApiService {
        health: HealthBehavior,
        analyze: AnalyzeBehavior,
        fail_schema: bool,
        seen_analyze_langs: StdMutex<Vec<Lang>>,
    }

    impl Default for MockApiService {
        fn default() -> Self {
            Self {
                health: HealthBehavior::Ok,
                analyze: AnalyzeBehavior::Ok,
                fail_schema: false,
                seen_analyze_langs: StdMutex::new(Vec::new()),
            }
        }
    }

    fn sample_plan(ms: f64, scan: &str) -> PlanMetrics {
        PlanMetrics {
            execution_time_ms: ms,
            planning_time_ms: 0.25,
            total_cost: 120.0,
            startup_cost: 0.0,
            actual_rows: 42,
            shared_hit_blocks: 10,
            shared_read_blocks: 20,
            scan_types: vec![scan.to_string()],
            raw_plan: json!([{ "Plan": { "Node Type": scan } }]),
        }
    }

    fn sample_analysis(lang: Lang) -> AnalysisResult {
        let summary = match lang {
            Lang::En => "Sequential scan on orders",
            Lang::Fa => "اسکن ترتیبی روی جدول orders",
        };
        AnalysisResult {
            query: "SELECT * FROM orders WHERE status = 'paid';".to_string(),
            baseline: sample_plan(45.0, "Seq Scan"),
            recommendation: AiRecommendation {
                lang,
                provider_used: "ollama (qwen2.5-coder:7b)".to_string(),
                bottleneck_summary: summary.to_string(),
                suggested_indexes: vec![SuggestedIndex {
                    name: "idx_opt_orders_status".to_string(),
                    table: "orders".to_string(),
                    ddl: "CREATE INDEX IF NOT EXISTS idx_opt_orders_status ON orders (status);"
                        .to_string(),
                    rationale: "Avoids full table scan".to_string(),
                }],
                optimized_query: None,
            },
        }
    }

    fn sample_benchmark() -> BenchmarkReport {
        BenchmarkReport {
            query: "SELECT * FROM orders WHERE status = 'paid';".to_string(),
            applied_indexes: vec![SuggestedIndex {
                name: "idx_opt_orders_status".to_string(),
                table: "orders".to_string(),
                ddl: "CREATE INDEX IF NOT EXISTS idx_opt_orders_status ON orders (status);"
                    .to_string(),
                rationale: "Avoids full table scan".to_string(),
            }],
            before: sample_plan(45.0, "Seq Scan"),
            after: sample_plan(1.5, "Index Scan"),
            speedup: SpeedupSummary {
                execution_time_speedup: 30.0,
                execution_time_reduction_pct: 96.7,
                cost_reduction_pct: 90.0,
                shared_read_reduction_pct: 95.0,
            },
            optimized_query: None,
            after_optimized: None,
            optimized_speedup: None,
        }
    }

    impl ApiService for MockApiService {
        fn health_check(&self) -> BoxFuture<'_, Result<(), CoreError>> {
            let msg = match &self.health {
                HealthBehavior::Ok => Ok(()),
                HealthBehavior::Err(s) => Err(CoreError::Config(s.clone())),
            };
            Box::pin(async move { msg })
        }

        fn llm_provider_mode(&self) -> LlmProviderMode {
            LlmProviderMode::Auto
        }

        fn llm_status_label(&self) -> String {
            "auto (ollama->cloud)".to_string()
        }

        fn extract_schema(&self) -> BoxFuture<'_, Result<SchemaContext, CoreError>> {
            let fail = self.fail_schema;
            Box::pin(async move {
                if fail {
                    return Err(CoreError::QueryExecution("mock db offline".to_string()));
                }
                Ok(SchemaContext {
                    tables: vec![TableSchema {
                        name: "orders".to_string(),
                        estimated_rows: 80_000,
                        columns: vec![ColumnInfo {
                            name: "id".to_string(),
                            data_type: "bigint".to_string(),
                            is_nullable: false,
                            is_primary_key: true,
                        }],
                        indexes: vec![IndexInfo {
                            table_name: "orders".to_string(),
                            index_name: "orders_pkey".to_string(),
                            definition:
                                "CREATE UNIQUE INDEX orders_pkey ON public.orders USING btree (id)"
                                    .to_string(),
                            is_optimizer_managed: false,
                        }],
                    }],
                })
            })
        }

        fn analyze<'a>(
            &'a self,
            _sql: &'a str,
            lang: Lang,
        ) -> BoxFuture<'a, Result<AnalysisResult, CoreError>> {
            self.seen_analyze_langs
                .lock()
                .expect("lock langs")
                .push(lang);
            Box::pin(async move {
                match &self.analyze {
                    AnalyzeBehavior::Ok => Ok(sample_analysis(lang)),
                    AnalyzeBehavior::UnsafeQuery => {
                        Err(CoreError::UnsafeQuery("DROP blocked".to_string()))
                    }
                    AnalyzeBehavior::LlmUnavailable => Err(CoreError::LlmUnavailable {
                        details: "both ollama and openai failed".to_string(),
                    }),
                    AnalyzeBehavior::LlmParse { raw, message } => Err(CoreError::LlmParse {
                        raw: raw.clone(),
                        message: message.clone(),
                    }),
                }
            })
        }

        fn benchmark<'a>(
            &'a self,
            _sql: &'a str,
            _indexes: &'a [SuggestedIndex],
            _optimized_query: Option<&'a str>,
        ) -> BoxFuture<'a, Result<BenchmarkReport, CoreError>> {
            Box::pin(async move { Ok(sample_benchmark()) })
        }

        fn rollback_indexes(&self) -> BoxFuture<'_, Result<Vec<String>, CoreError>> {
            Box::pin(async move { Ok(vec!["idx_opt_orders_status".to_string()]) })
        }

        fn seed_database(&self) -> BoxFuture<'_, Result<SeedStats, CoreError>> {
            Box::pin(async move {
                Ok(SeedStats {
                    customers: 20_000,
                    products: 10_000,
                    orders: 80_000,
                    order_items: 120_000,
                    total_rows: 230_000,
                    elapsed_ms: 420,
                })
            })
        }
    }

    async fn read_json(res: axum::response::Response) -> (StatusCode, Value) {
        let status = res.status();
        let bytes = to_bytes(res.into_body(), 1024 * 1024)
            .await
            .expect("response body bytes");
        let val: Value = serde_json::from_slice(&bytes).expect("json body");
        (status, val)
    }

    fn test_router(mock: Arc<MockApiService>) -> (AppState, axum::Router) {
        let state = AppState::new(mock);
        let router = build_router(state.clone(), &["http://localhost:5173".to_string()])
            .expect("test router");
        (state, router)
    }

    #[tokio::test]
    async fn health_should_report_ok_degraded_and_zero_secrets() {
        let (_state, router) = test_router(Arc::new(MockApiService::default()));
        let res = router
            .oneshot(
                Request::builder()
                    .uri("/api/v1/health")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        let (status, json) = read_json(res).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["status"], "ok");
        assert_eq!(json["db_connected"], true);
        assert_eq!(json["db_detail"], "Connected");

        let degraded_mock = Arc::new(MockApiService {
            health: HealthBehavior::Err("postgres://user:topsecret_pw@db/index_pilot".to_string()),
            ..Default::default()
        });
        let (_state, degraded_router) = test_router(degraded_mock);
        let res = degraded_router
            .oneshot(
                Request::builder()
                    .uri("/api/v1/health")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        let (status, json) = read_json(res).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["status"], "degraded");
        assert_eq!(json["db_connected"], false);
        assert_eq!(json["db_detail"], "PostgreSQL unreachable");
        let text = json.to_string();
        assert!(!text.contains("topsecret_pw"));
        assert!(!text.contains("openai_api_key"));
    }

    #[tokio::test]
    async fn presets_and_schema_endpoints_should_return_expected_dtos() {
        let (_state, router) = test_router(Arc::new(MockApiService::default()));

        let (status, json) = read_json(
            router
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/api/v1/presets")
                        .body(Body::empty())
                        .expect("request"),
                )
                .await
                .expect("response"),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["presets"].as_array().map(Vec::len), Some(5));

        let (status, json) = read_json(
            router
                .oneshot(
                    Request::builder()
                        .uri("/api/v1/schema")
                        .body(Body::empty())
                        .expect("request"),
                )
                .await
                .expect("response"),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["tables"][0]["name"], "orders");
    }

    #[tokio::test]
    async fn schema_endpoint_should_return_internal_error_when_service_fails() {
        let failing_mock = Arc::new(MockApiService {
            fail_schema: true,
            ..Default::default()
        });
        let (_state, router) = test_router(failing_mock);

        let (status, json) = read_json(
            router
                .oneshot(
                    Request::builder()
                        .uri("/api/v1/schema")
                        .body(Body::empty())
                        .expect("request"),
                )
                .await
                .expect("response"),
        )
        .await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(json["error"]["code"], "internal_error");
    }

    #[tokio::test]
    async fn analyze_should_default_lang_to_en_and_map_core_errors() {
        let mock = Arc::new(MockApiService::default());
        let (_state, router) = test_router(mock.clone());

        let (status, json) = read_json(
            router
                .clone()
                .oneshot(
                    Request::builder()
                        .method(Method::POST)
                        .uri("/api/v1/analyze")
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(r#"{"sql":"SELECT 1"}"#))
                        .expect("request"),
                )
                .await
                .expect("response"),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["recommendation"]["lang"], "en");

        let (status, json) = read_json(
            router
                .oneshot(
                    Request::builder()
                        .method(Method::POST)
                        .uri("/api/v1/analyze")
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(r#"{"sql":"SELECT 1","lang":"fa"}"#))
                        .expect("request"),
                )
                .await
                .expect("response"),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["recommendation"]["lang"], "fa");
        assert_eq!(
            *mock.seen_analyze_langs.lock().expect("langs"),
            vec![Lang::En, Lang::Fa]
        );

        for (behavior, expected_status, expected_code, forbidden) in [
            (
                AnalyzeBehavior::UnsafeQuery,
                StatusCode::BAD_REQUEST,
                "unsafe_query",
                None,
            ),
            (
                AnalyzeBehavior::LlmUnavailable,
                StatusCode::SERVICE_UNAVAILABLE,
                "llm_unavailable",
                None,
            ),
            (
                AnalyzeBehavior::LlmParse {
                    raw: "SENSITIVE_RAW_DUMP".to_string(),
                    message: "bad json".to_string(),
                },
                StatusCode::BAD_GATEWAY,
                "llm_parse_error",
                Some("SENSITIVE_RAW_DUMP"),
            ),
        ] {
            let err_mock = Arc::new(MockApiService {
                analyze: behavior,
                ..Default::default()
            });
            let (_state, err_router) = test_router(err_mock);
            let (status, body) = read_json(
                err_router
                    .oneshot(
                        Request::builder()
                            .method(Method::POST)
                            .uri("/api/v1/analyze")
                            .header(header::CONTENT_TYPE, "application/json")
                            .body(Body::from(r#"{"sql":"SELECT 1"}"#))
                            .expect("request"),
                    )
                    .await
                    .expect("response"),
            )
            .await;
            assert_eq!(status, expected_status);
            assert_eq!(body["error"]["code"], expected_code);
            if let Some(secret) = forbidden {
                assert!(!body.to_string().contains(secret));
            }
        }
    }

    #[tokio::test]
    async fn mutating_endpoints_should_succeed_when_unlocked_and_return_409_when_locked() {
        let (state, router) = test_router(Arc::new(MockApiService::default()));

        let bench_body = serde_json::to_string(&BenchmarkRequest {
            sql: "SELECT 1;".to_string(),
            indexes: vec![SuggestedIndex {
                name: "idx_opt_orders_status".to_string(),
                table: "orders".to_string(),
                ddl: "CREATE INDEX IF NOT EXISTS idx_opt_orders_status ON orders (status);"
                    .to_string(),
                rationale: "idx".to_string(),
            }],
            optimized_query: None,
        })
        .expect("bench json");

        let (status, json) = read_json(
            router
                .clone()
                .oneshot(
                    Request::builder()
                        .method(Method::POST)
                        .uri("/api/v1/benchmark")
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(bench_body.clone()))
                        .expect("req"),
                )
                .await
                .expect("res"),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["speedup"]["execution_time_speedup"], 30.0);

        let (status, json) = read_json(
            router
                .clone()
                .oneshot(
                    Request::builder()
                        .method(Method::POST)
                        .uri("/api/v1/rollback")
                        .body(Body::empty())
                        .expect("req"),
                )
                .await
                .expect("res"),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["dropped_indexes"][0], "idx_opt_orders_status");

        let (status, json) = read_json(
            router
                .clone()
                .oneshot(
                    Request::builder()
                        .method(Method::POST)
                        .uri("/api/v1/seed")
                        .body(Body::empty())
                        .expect("req"),
                )
                .await
                .expect("res"),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["total_rows"], 230_000);

        let _held = state.db_mutation_lock.clone().lock_owned().await;
        for (uri, body_bytes, with_ct) in [
            ("/api/v1/benchmark", bench_body.into_bytes(), true),
            ("/api/v1/rollback", Vec::new(), false),
            ("/api/v1/seed", Vec::new(), false),
        ] {
            let mut req = Request::builder().method(Method::POST).uri(uri);
            if with_ct {
                req = req.header(header::CONTENT_TYPE, "application/json");
            }
            let (status, err_json) = read_json(
                router
                    .clone()
                    .oneshot(req.body(Body::from(body_bytes)).expect("req"))
                    .await
                    .expect("res"),
            )
            .await;
            assert_eq!(status, StatusCode::CONFLICT, "expected 409 for {uri}");
            assert_eq!(err_json["error"]["code"], "operation_in_progress");
        }
    }

    #[tokio::test]
    async fn report_endpoint_should_render_offline_for_en_and_fa() {
        let offline_mock = Arc::new(MockApiService {
            health: HealthBehavior::Err("pg offline".to_string()),
            analyze: AnalyzeBehavior::LlmUnavailable,
            fail_schema: true,
            ..Default::default()
        });
        let (_state, router) = test_router(offline_mock);

        for (lang, expected_ext, expected_text, benchmark, expected_section, absent_section) in [
            (
                Lang::En,
                "-en.md",
                "# Index Pilot — PostgreSQL Optimization Report",
                Some(sample_benchmark()),
                "## Before vs. After Benchmark",
                "## Baseline Metrics",
            ),
            (
                Lang::En,
                "-en.md",
                "# Index Pilot — PostgreSQL Optimization Report",
                None,
                "## Baseline Metrics",
                "## Before vs. After Benchmark",
            ),
            (
                Lang::Fa,
                "-fa.md",
                "# گزارش بهینه‌سازی کوئری PostgreSQL — Index Pilot",
                Some(sample_benchmark()),
                "## مقایسه عملکرد قبل و بعد",
                "## شاخص‌های پایه (قبل از ایندکس)",
            ),
            (
                Lang::Fa,
                "-fa.md",
                "# گزارش بهینه‌سازی کوئری PostgreSQL — Index Pilot",
                None,
                "## شاخص‌های پایه (قبل از ایندکس)",
                "## مقایسه عملکرد قبل و بعد",
            ),
        ] {
            let payload = serde_json::to_string(&ReportRequest {
                analysis: sample_analysis(lang),
                benchmark,
                lang,
            })
            .expect("serialize report req");
            let (status, json) = read_json(
                router
                    .clone()
                    .oneshot(
                        Request::builder()
                            .method(Method::POST)
                            .uri("/api/v1/report")
                            .header(header::CONTENT_TYPE, "application/json")
                            .body(Body::from(payload))
                            .expect("req"),
                    )
                    .await
                    .expect("res"),
            )
            .await;
            assert_eq!(status, StatusCode::OK);
            let filename = json["filename"].as_str().expect("filename");
            assert!(filename.starts_with("index-pilot-"));
            assert!(filename.ends_with(expected_ext));
            let markdown = json["markdown"].as_str().expect("markdown");
            assert!(markdown.contains(expected_text));
            assert!(markdown.contains(expected_section));
            assert!(!markdown.contains(absent_section));
        }
    }

    #[tokio::test]
    async fn json_extractor_rejections_and_cors_headers_should_be_enforced() {
        let (_state, router) = test_router(Arc::new(MockApiService::default()));

        let (status, json) = read_json(
            router
                .clone()
                .oneshot(
                    Request::builder()
                        .method(Method::POST)
                        .uri("/api/v1/analyze")
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from("{not-json"))
                        .expect("req"),
                )
                .await
                .expect("res"),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(json["error"]["code"], "invalid_json");

        let (status, json) = read_json(
            router
                .clone()
                .oneshot(
                    Request::builder()
                        .method(Method::POST)
                        .uri("/api/v1/analyze")
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from("{}"))
                        .expect("req"),
                )
                .await
                .expect("res"),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(json["error"]["code"], "invalid_json");

        let (status, json) = read_json(
            router
                .clone()
                .oneshot(
                    Request::builder()
                        .method(Method::POST)
                        .uri("/api/v1/analyze")
                        .body(Body::from(r#"{"sql":"SELECT 1"}"#))
                        .expect("req"),
                )
                .await
                .expect("res"),
        )
        .await;
        assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
        assert_eq!(json["error"]["code"], "unsupported_media_type");

        let oversized = vec![b' '; MAX_REQUEST_BODY_BYTES + 128];
        let (status, json) = read_json(
            router
                .clone()
                .oneshot(
                    Request::builder()
                        .method(Method::POST)
                        .uri("/api/v1/analyze")
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(oversized))
                        .expect("req"),
                )
                .await
                .expect("res"),
        )
        .await;
        assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(json["error"]["code"], "payload_too_large");

        let allowed_res = router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::OPTIONS)
                    .uri("/api/v1/analyze")
                    .header(header::ORIGIN, "http://localhost:5173")
                    .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                    .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "content-type")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(
            allowed_res
                .headers()
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN),
            Some(&header::HeaderValue::from_static("http://localhost:5173"))
        );

        let denied_res = router
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/v1/presets")
                    .header(header::ORIGIN, "https://evil.example")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("res");
        assert!(
            denied_res
                .headers()
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .is_none()
        );
    }
}
