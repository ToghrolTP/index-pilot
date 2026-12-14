use std::future::Future;
use std::pin::Pin;

use index_pilot_core::CoreConfig;
use index_pilot_core::ai::AiAdvisor;
use index_pilot_core::db::{DbClient, validate_read_only_sql};
use index_pilot_core::error::CoreError;
use index_pilot_core::models::{
    AnalysisResult, BenchmarkReport, Lang, LlmProviderMode, SchemaContext, SeedStats,
    SuggestedIndex,
};
use index_pilot_core::validator::Validator;

/// Boxed `Send` future alias avoiding proc-macro `async_trait` dependencies.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Backend orchestration seam separating HTTP handlers from PostgreSQL and LLM clients.
pub trait ApiService: Send + Sync {
    fn health_check(&self) -> BoxFuture<'_, Result<(), CoreError>>;
    fn llm_provider_mode(&self) -> LlmProviderMode;
    fn llm_status_label(&self) -> String;
    fn extract_schema(&self) -> BoxFuture<'_, Result<SchemaContext, CoreError>>;
    fn analyze<'a>(
        &'a self,
        sql: &'a str,
        lang: Lang,
    ) -> BoxFuture<'a, Result<AnalysisResult, CoreError>>;
    fn benchmark<'a>(
        &'a self,
        sql: &'a str,
        indexes: &'a [SuggestedIndex],
        optimized_query: Option<&'a str>,
    ) -> BoxFuture<'a, Result<BenchmarkReport, CoreError>>;
    fn rollback_indexes(&self) -> BoxFuture<'_, Result<Vec<String>, CoreError>>;
    fn seed_database(&self) -> BoxFuture<'_, Result<SeedStats, CoreError>>;
}

/// Production service delegating directly to `index-pilot-core`.
#[derive(Clone)]
pub struct CoreService {
    db: DbClient,
    advisor: AiAdvisor,
    llm_provider: LlmProviderMode,
}

impl CoreService {
    /// Construct a production service with a lazy PostgreSQL pool and HTTP LLM client.
    pub fn from_config(config: &CoreConfig) -> Result<Self, CoreError> {
        let db = DbClient::connect_lazy(&config.database_url)?;
        let advisor = AiAdvisor::from_config(config)?;
        Ok(Self {
            db,
            advisor,
            llm_provider: config.llm_provider,
        })
    }

    /// Construct a service from pre-built core clients (used by integration tests).
    pub fn new(db: DbClient, advisor: AiAdvisor, llm_provider: LlmProviderMode) -> Self {
        Self {
            db,
            advisor,
            llm_provider,
        }
    }
}

impl ApiService for CoreService {
    fn health_check(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { self.db.health_check().await })
    }

    fn llm_provider_mode(&self) -> LlmProviderMode {
        self.llm_provider
    }

    fn llm_status_label(&self) -> String {
        self.advisor.provider_status_label()
    }

    fn extract_schema(&self) -> BoxFuture<'_, Result<SchemaContext, CoreError>> {
        Box::pin(async move { self.db.extract_schema().await })
    }

    fn analyze<'a>(
        &'a self,
        sql: &'a str,
        lang: Lang,
    ) -> BoxFuture<'a, Result<AnalysisResult, CoreError>> {
        Box::pin(async move {
            let validated_sql = validate_read_only_sql(sql)?;
            let schema = self.db.extract_schema().await?;
            let baseline = self.db.explain_analyze(&validated_sql).await?;
            let recommendation = self
                .advisor
                .analyze(&validated_sql, &schema, &baseline, lang)
                .await?;
            Ok(AnalysisResult {
                query: validated_sql,
                baseline,
                recommendation,
            })
        })
    }

    fn benchmark<'a>(
        &'a self,
        sql: &'a str,
        indexes: &'a [SuggestedIndex],
        optimized_query: Option<&'a str>,
    ) -> BoxFuture<'a, Result<BenchmarkReport, CoreError>> {
        Box::pin(async move {
            let validator = Validator::new(self.db.clone());
            validator
                .apply_and_benchmark(sql, indexes, optimized_query)
                .await
        })
    }

    fn rollback_indexes(&self) -> BoxFuture<'_, Result<Vec<String>, CoreError>> {
        Box::pin(async move {
            let validator = Validator::new(self.db.clone());
            validator.rollback_optimizer_indexes().await
        })
    }

    fn seed_database(&self) -> BoxFuture<'_, Result<SeedStats, CoreError>> {
        Box::pin(async move { self.db.seed_ecommerce_data().await })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn core_service_analyze_should_reject_unsafe_sql_before_network() {
        let cfg = CoreConfig::from_lookup(|k| match k {
            "DATABASE_URL" => {
                Some("postgres://postgres:postgres@127.0.0.1:1/index_pilot".to_string())
            }
            _ => None,
        })
        .expect("config");
        let svc = CoreService::from_config(&cfg).expect("lazy core service");

        let err = svc
            .analyze("DROP TABLE orders;", Lang::En)
            .await
            .expect_err("non-SELECT SQL must fail upfront");
        assert!(matches!(err, CoreError::UnsafeQuery(_)));
    }

    #[tokio::test]
    async fn core_service_new_and_benchmark_should_expose_llm_info_and_validate_before_network() {
        let cfg = CoreConfig::from_lookup(|k| match k {
            "DATABASE_URL" => {
                Some("postgres://postgres:postgres@127.0.0.1:1/index_pilot".to_string())
            }
            "LLM_PROVIDER" => Some("ollama".to_string()),
            _ => None,
        })
        .expect("config");
        let db = DbClient::connect_lazy(&cfg.database_url).expect("lazy db");
        let advisor = AiAdvisor::from_config(&cfg).expect("advisor");
        let svc = CoreService::new(db, advisor, cfg.llm_provider);

        assert_eq!(svc.llm_provider_mode(), LlmProviderMode::Ollama);
        assert_eq!(svc.llm_status_label(), "ollama");

        let sql_err = svc
            .benchmark("DELETE FROM orders;", &[], None)
            .await
            .expect_err("unsafe SQL must fail before DB");
        assert!(matches!(sql_err, CoreError::UnsafeQuery(_)));

        let bad_idx = [SuggestedIndex {
            name: "bad_idx".to_string(),
            table: "orders".to_string(),
            ddl: "CREATE INDEX bad_idx ON orders (status);".to_string(),
            rationale: "bad".to_string(),
        }];
        let ddl_err = svc
            .benchmark("SELECT 1;", &bad_idx, None)
            .await
            .expect_err("non-idx_opt DDL must fail before DB");
        assert!(matches!(ddl_err, CoreError::InvalidIndexDdl(_)));
    }
}
