use serde::{Deserialize, Serialize};

/// Output language for AI summaries and Markdown reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    En,
    Fa,
}

impl Lang {
    /// Short lowercase code used in filenames and metadata.
    pub fn as_code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Fa => "fa",
        }
    }
}

/// LLM routing mode configured via `LLM_PROVIDER`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LlmProviderMode {
    Auto,
    Ollama,
    OpenAi,
}

impl LlmProviderMode {
    /// Parse a provider mode string (`auto`, `ollama`, `openai`).
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "ollama" => Some(Self::Ollama),
            "openai" | "cloud" => Some(Self::OpenAi),
            _ => None,
        }
    }

    /// Display label for status indicators.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Ollama => "ollama",
            Self::OpenAi => "openai",
        }
    }
}

/// Column metadata extracted from `information_schema.columns`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnInfo {
    pub name: String,
    pub data_type: String,
    pub is_nullable: bool,
    pub is_primary_key: bool,
}

/// Index metadata extracted from `pg_indexes`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexInfo {
    pub table_name: String,
    pub index_name: String,
    pub definition: String,
    pub is_optimizer_managed: bool,
}

/// Table schema including estimated row count, columns, and indexes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableSchema {
    pub name: String,
    pub estimated_rows: i64,
    pub columns: Vec<ColumnInfo>,
    pub indexes: Vec<IndexInfo>,
}

/// Full public schema snapshot passed to the UI and AI advisor.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaContext {
    pub tables: Vec<TableSchema>,
}

/// Parsed execution metrics from PostgreSQL `EXPLAIN (ANALYZE, BUFFERS, FORMAT JSON)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanMetrics {
    pub execution_time_ms: f64,
    pub planning_time_ms: f64,
    pub total_cost: f64,
    pub startup_cost: f64,
    pub actual_rows: u64,
    pub shared_hit_blocks: u64,
    pub shared_read_blocks: u64,
    pub scan_types: Vec<String>,
    pub raw_plan: serde_json::Value,
}

/// Single index suggested by the AI advisor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuggestedIndex {
    pub name: String,
    pub table: String,
    pub ddl: String,
    pub rationale: String,
}

/// Structured AI optimization output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiRecommendation {
    pub lang: Lang,
    pub provider_used: String,
    pub bottleneck_summary: String,
    pub suggested_indexes: Vec<SuggestedIndex>,
    pub optimized_query: Option<String>,
}

/// Combined baseline plan and AI recommendation for a single SQL query.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalysisResult {
    pub query: String,
    pub baseline: PlanMetrics,
    pub recommendation: AiRecommendation,
}

/// Relative speedup metrics between two execution plans.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpeedupSummary {
    pub execution_time_speedup: f64,
    pub execution_time_reduction_pct: f64,
    pub cost_reduction_pct: f64,
    pub shared_read_reduction_pct: f64,
}

/// Full Before vs. After benchmark report produced by the validator.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BenchmarkReport {
    pub query: String,
    pub applied_indexes: Vec<SuggestedIndex>,
    pub before: PlanMetrics,
    pub after: PlanMetrics,
    pub speedup: SpeedupSummary,
    pub optimized_query: Option<String>,
    pub after_optimized: Option<PlanMetrics>,
    pub optimized_speedup: Option<SpeedupSummary>,
}

/// Row counts and timing produced by the e-commerce dataset seeder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeedStats {
    pub customers: u64,
    pub products: u64,
    pub orders: u64,
    pub order_items: u64,
    pub total_rows: u64,
    pub elapsed_ms: u64,
}

/// Built-in slow demo query entry for the TUI and API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetQuery {
    pub id: String,
    pub title: String,
    pub description: String,
    pub sql: String,
}

/// Built-in slow e-commerce queries designed to expose missing indexes.
pub fn preset_queries() -> Vec<PresetQuery> {
    vec![
        PresetQuery {
            id: "recent_paid_orders".to_string(),
            title: "1. Recent Paid Orders (Filter + Sort)".to_string(),
            description: "Filters 80k orders by status & date range, then sorts by total_cents DESC.".to_string(),
            sql: "SELECT id, customer_id, status, total_cents, created_at\nFROM orders\nWHERE status = 'paid'\n  AND created_at >= NOW() - INTERVAL '90 days'\nORDER BY total_cents DESC\nLIMIT 50;".to_string(),
        },
        PresetQuery {
            id: "unindexed_join_category".to_string(),
            title: "2. Regional Category Sales (3-Table Join)".to_string(),
            description: "Joins orders, order_items, and products without foreign-key or category indexes.".to_string(),
            sql: "SELECT p.category, COUNT(*) AS line_count, SUM(oi.quantity * oi.unit_price_cents) AS revenue_cents\nFROM orders o\nJOIN order_items oi ON oi.order_id = o.id\nJOIN products p ON p.id = oi.product_id\nWHERE o.region = 'eu-west'\n  AND p.category = 'Electronics'\nGROUP BY p.category;".to_string(),
        },
        PresetQuery {
            id: "top_enterprise_customers".to_string(),
            title: "3. Top Enterprise Customers (Tier + Status)".to_string(),
            description: "Joins customers and orders filtered by enterprise tier and paid status.".to_string(),
            sql: "SELECT c.id, c.email, COUNT(o.id) AS order_count, SUM(o.total_cents) AS lifetime_cents\nFROM customers c\nJOIN orders o ON o.customer_id = c.id\nWHERE c.tier = 'enterprise'\n  AND o.status = 'paid'\nGROUP BY c.id, c.email\nORDER BY lifetime_cents DESC\nLIMIT 25;".to_string(),
        },
        PresetQuery {
            id: "customer_email_history".to_string(),
            title: "4. Customer Email Lookup + Order History".to_string(),
            description: "Looks up a customer by unindexed email and loads all their orders newest first.".to_string(),
            sql: "SELECT c.full_name, o.id AS order_id, o.status, o.total_cents, o.created_at\nFROM customers c\nJOIN orders o ON o.customer_id = c.id\nWHERE c.email = 'customer1042@example.com'\nORDER BY o.created_at DESC;".to_string(),
        },
        PresetQuery {
            id: "high_value_line_items".to_string(),
            title: "5. High-Value Bulk Line Items (120k Scan)".to_string(),
            description: "Scans 120k order_items for high unit prices and bulk quantities joined to products.".to_string(),
            sql: "SELECT oi.order_id, p.sku, p.name, oi.quantity, oi.unit_price_cents\nFROM order_items oi\nJOIN products p ON p.id = oi.product_id\nWHERE oi.unit_price_cents >= 40000\n  AND oi.quantity >= 4\nORDER BY oi.unit_price_cents DESC\nLIMIT 100;".to_string(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_queries_should_return_five_non_empty_select_queries() {
        let presets = preset_queries();
        assert_eq!(presets.len(), 5);
        for preset in &presets {
            assert!(!preset.id.is_empty());
            assert!(!preset.title.is_empty());
            assert!(
                preset
                    .sql
                    .trim_start()
                    .to_ascii_uppercase()
                    .starts_with("SELECT")
            );
        }
    }

    #[test]
    fn dto_roundtrip_should_serialize_and_deserialize_json() {
        let rec = AiRecommendation {
            lang: Lang::Fa,
            provider_used: "ollama (qwen2.5-coder:7b)".to_string(),
            bottleneck_summary: "Sequential scan on orders".to_string(),
            suggested_indexes: vec![SuggestedIndex {
                name: "idx_opt_orders_status".to_string(),
                table: "orders".to_string(),
                ddl: "CREATE INDEX IF NOT EXISTS idx_opt_orders_status ON orders (status);"
                    .to_string(),
                rationale: "Filters by status".to_string(),
            }],
            optimized_query: None,
        };
        let encoded = serde_json::to_string(&rec).expect("serialize");
        let decoded: AiRecommendation = serde_json::from_str(&encoded).expect("deserialize");
        assert_eq!(decoded, rec);
        assert!(encoded.contains("\"lang\":\"fa\""));
    }
}
