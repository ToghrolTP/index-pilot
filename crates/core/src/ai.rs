use std::fmt::Write as _;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::CoreConfig;
use crate::error::CoreError;
use crate::models::{
    AiRecommendation, Lang, LlmProviderMode, PlanMetrics, SchemaContext, SuggestedIndex,
};

const MAX_ERROR_BODY_CHARS: usize = 512;

fn truncate_error_body(body: &str, max_chars: usize) -> String {
    let mut chars = body.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{prefix}...")
    } else {
        prefix
    }
}

/// Thin async seam implemented by Ollama, OpenAI-compatible, and test mock backends.
pub trait LlmBackend: Send + Sync {
    /// Human-readable provider and model identifier (e.g. `ollama (qwen2.5-coder:7b)`).
    fn provider_label(&self) -> String;

    /// Send system + user prompts and return raw JSON text from the model.
    fn generate_json<'a>(
        &'a self,
        system_prompt: &'a str,
        user_prompt: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<String, CoreError>> + Send + 'a>>;
}

/// Local or remote Ollama `/api/generate` backend using JSON mode.
pub struct OllamaBackend {
    client: Client,
    base_url: String,
    model: String,
}

impl OllamaBackend {
    pub fn new(client: Client, base_url: String, model: String) -> Self {
        Self {
            client,
            base_url: base_url.trim_end_matches('/').to_string(),
            model,
        }
    }
}

#[derive(Serialize)]
struct OllamaGenerateRequest<'a> {
    model: &'a str,
    system: &'a str,
    prompt: &'a str,
    format: &'a str,
    stream: bool,
}

#[derive(Deserialize)]
struct OllamaGenerateResponse {
    response: String,
}

impl LlmBackend for OllamaBackend {
    fn provider_label(&self) -> String {
        format!("ollama ({})", self.model)
    }

    fn generate_json<'a>(
        &'a self,
        system_prompt: &'a str,
        user_prompt: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<String, CoreError>> + Send + 'a>> {
        Box::pin(async move {
            let url = format!("{}/api/generate", self.base_url);
            let payload = OllamaGenerateRequest {
                model: &self.model,
                system: system_prompt,
                prompt: user_prompt,
                format: "json",
                stream: false,
            };

            let resp = self
                .client
                .post(&url)
                .json(&payload)
                .send()
                .await
                .map_err(|e| CoreError::LlmUnavailable {
                    details: format!("Ollama request to {url} failed: {e}"),
                })?;

            if !resp.status().is_success() {
                let status = resp.status();
                let body = truncate_error_body(
                    &resp.text().await.unwrap_or_default(),
                    MAX_ERROR_BODY_CHARS,
                );
                return Err(CoreError::LlmUnavailable {
                    details: format!("Ollama HTTP {status}: {body}"),
                });
            }

            let raw_body = resp.text().await.map_err(|e| CoreError::LlmUnavailable {
                details: format!("failed to read Ollama response body: {e}"),
            })?;
            let parsed: OllamaGenerateResponse =
                serde_json::from_str(&raw_body).map_err(|e| CoreError::LlmParse {
                    raw: raw_body,
                    message: format!("invalid Ollama JSON envelope: {e}"),
                })?;
            Ok(parsed.response)
        })
    }
}

/// OpenAI-compatible `/chat/completions` backend (OpenAI, OpenRouter, Groq, DeepSeek, etc.).
pub struct OpenAiBackend {
    client: Client,
    base_url: String,
    api_key: String,
    model: String,
}

impl OpenAiBackend {
    pub fn new(client: Client, base_url: String, api_key: String, model: String) -> Self {
        Self {
            client,
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key,
            model,
        }
    }
}

#[derive(Serialize)]
struct OpenAiMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Serialize)]
struct OpenAiResponseFormat<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
}

#[derive(Serialize)]
struct OpenAiChatRequest<'a> {
    model: &'a str,
    temperature: f32,
    response_format: OpenAiResponseFormat<'a>,
    messages: [OpenAiMessage<'a>; 2],
}

impl LlmBackend for OpenAiBackend {
    fn provider_label(&self) -> String {
        format!("openai ({})", self.model)
    }

    fn generate_json<'a>(
        &'a self,
        system_prompt: &'a str,
        user_prompt: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<String, CoreError>> + Send + 'a>> {
        Box::pin(async move {
            let url = format!("{}/chat/completions", self.base_url);
            let payload = OpenAiChatRequest {
                model: &self.model,
                temperature: 0.1,
                response_format: OpenAiResponseFormat {
                    kind: "json_object",
                },
                messages: [
                    OpenAiMessage {
                        role: "system",
                        content: system_prompt,
                    },
                    OpenAiMessage {
                        role: "user",
                        content: user_prompt,
                    },
                ],
            };

            let resp = self
                .client
                .post(&url)
                .bearer_auth(&self.api_key)
                .json(&payload)
                .send()
                .await
                .map_err(|e| CoreError::LlmUnavailable {
                    details: format!("OpenAI-compatible request to {url} failed: {e}"),
                })?;

            if !resp.status().is_success() {
                let status = resp.status();
                let body = truncate_error_body(
                    &resp.text().await.unwrap_or_default(),
                    MAX_ERROR_BODY_CHARS,
                );
                return Err(CoreError::LlmUnavailable {
                    details: format!("OpenAI-compatible HTTP {status}: {body}"),
                });
            }

            let raw_body = resp.text().await.map_err(|e| CoreError::LlmUnavailable {
                details: format!("failed to read OpenAI response body: {e}"),
            })?;
            let body: Value = serde_json::from_str(&raw_body).map_err(|e| CoreError::LlmParse {
                raw: raw_body,
                message: format!("invalid OpenAI JSON envelope: {e}"),
            })?;

            let content = body
                .pointer("/choices/0/message/content")
                .and_then(Value::as_str)
                .ok_or_else(|| CoreError::LlmParse {
                    raw: body.to_string(),
                    message: "missing choices[0].message.content in OpenAI response".to_string(),
                })?;

            Ok(content.to_string())
        })
    }
}

/// Coordinates Ollama-first analysis with configurable OpenAI-compatible fallback.
#[derive(Clone)]
pub struct AiAdvisor {
    mode: LlmProviderMode,
    ollama: Option<Arc<dyn LlmBackend>>,
    openai: Option<Arc<dyn LlmBackend>>,
}

impl AiAdvisor {
    /// Construct an `AiAdvisor` from `CoreConfig`.
    pub fn from_config(config: &CoreConfig) -> Result<Self, CoreError> {
        let client = Client::builder()
            .timeout(Duration::from_secs(config.llm_timeout_secs))
            .build()
            .map_err(|e| CoreError::Config(format!("failed to build HTTP client: {e}")))?;

        let ollama: Arc<dyn LlmBackend> = Arc::new(OllamaBackend::new(
            client.clone(),
            config.ollama_url.clone(),
            config.ollama_model.clone(),
        ));

        let openai: Option<Arc<dyn LlmBackend>> = config.openai_api_key.as_ref().map(|key| {
            let backend: Arc<dyn LlmBackend> = Arc::new(OpenAiBackend::new(
                client,
                config.openai_api_url.clone(),
                key.clone(),
                config.openai_model.clone(),
            ));
            backend
        });

        Ok(Self::with_backends(
            config.llm_provider,
            Some(ollama),
            openai,
        ))
    }

    /// Construct an `AiAdvisor` with custom backends (useful for testing).
    pub fn with_backends(
        mode: LlmProviderMode,
        ollama: Option<Arc<dyn LlmBackend>>,
        openai: Option<Arc<dyn LlmBackend>>,
    ) -> Self {
        Self {
            mode,
            ollama,
            openai,
        }
    }

    /// Concise status string for UI footers and diagnostics.
    pub fn provider_status_label(&self) -> String {
        match self.mode {
            LlmProviderMode::Auto => {
                if self.openai.is_some() {
                    "auto (ollama->cloud)".to_string()
                } else {
                    "auto (ollama)".to_string()
                }
            }
            LlmProviderMode::Ollama => "ollama".to_string(),
            LlmProviderMode::OpenAi => "openai".to_string(),
        }
    }

    /// Request structured PostgreSQL optimization advice for a query and baseline plan.
    pub async fn analyze(
        &self,
        query: &str,
        schema: &SchemaContext,
        plan: &PlanMetrics,
        lang: Lang,
    ) -> Result<AiRecommendation, CoreError> {
        let (system_prompt, user_prompt) = build_prompts(query, schema, plan, lang);

        let (raw_json, provider_used) = match self.mode {
            LlmProviderMode::Ollama => {
                let backend = self
                    .ollama
                    .as_ref()
                    .ok_or_else(|| CoreError::LlmUnavailable {
                        details: "Ollama backend is not configured".to_string(),
                    })?;
                let raw = backend.generate_json(&system_prompt, &user_prompt).await?;
                (raw, backend.provider_label())
            }
            LlmProviderMode::OpenAi => {
                let backend = self
                    .openai
                    .as_ref()
                    .ok_or_else(|| CoreError::LlmUnavailable {
                        details: "OPENAI_API_KEY is not set for LLM_PROVIDER=openai".to_string(),
                    })?;
                let raw = backend.generate_json(&system_prompt, &user_prompt).await?;
                (raw, backend.provider_label())
            }
            LlmProviderMode::Auto => {
                let ollama_err = match &self.ollama {
                    Some(backend) => {
                        match backend
                            .generate_json(&system_prompt, &user_prompt)
                            .await
                            .and_then(|raw| parse_ai_response(&raw, lang, backend.provider_label()))
                        {
                            Ok(rec) => return Ok(rec),
                            Err(err) => err.to_string(),
                        }
                    }
                    None => "Ollama backend not configured".to_string(),
                };

                match &self.openai {
                    Some(fallback) => {
                        match fallback
                            .generate_json(&system_prompt, &user_prompt)
                            .await
                            .and_then(|raw| {
                                parse_ai_response(
                                    &raw,
                                    lang,
                                    format!("{}-fallback", fallback.provider_label()),
                                )
                            }) {
                            Ok(rec) => return Ok(rec),
                            Err(fallback_err) => {
                                return Err(CoreError::LlmUnavailable {
                                    details: format!(
                                        "Ollama failed ({ollama_err}); cloud fallback also failed ({fallback_err})"
                                    ),
                                });
                            }
                        }
                    }
                    None => {
                        return Err(CoreError::LlmUnavailable {
                            details: format!(
                                "Ollama failed ({ollama_err}); set OPENAI_API_KEY in .env to enable cloud fallback"
                            ),
                        });
                    }
                }
            }
        };

        parse_ai_response(&raw_json, lang, provider_used)
    }
}

/// Build system and user prompts tailored to `Lang::En` or `Lang::Fa`.
pub fn build_prompts(
    query: &str,
    schema: &SchemaContext,
    plan: &PlanMetrics,
    lang: Lang,
) -> (String, String) {
    let language_rule = match lang {
        Lang::En => {
            "Write `bottleneck_summary` and each index's `rationale` in concise technical English."
        }
        Lang::Fa => {
            "Write `bottleneck_summary` and each index's `rationale` in clear technical Persian (Farsi). Keep all SQL identifiers, index names (`idx_opt_...`), `ddl`, and `optimized_query` strictly in valid English PostgreSQL SQL."
        }
    };

    let system_prompt = format!(
        r#"You are a senior PostgreSQL 16 query optimization and indexing engineer.
Return ONLY a single valid JSON object matching this exact schema (no markdown fences, no extra keys):
{{
  "bottleneck_summary": "concise diagnosis of the main execution bottlenecks",
  "suggested_indexes": [
    {{
      "name": "idx_opt_<table>_<cols>",
      "table": "table_name",
      "ddl": "CREATE INDEX IF NOT EXISTS idx_opt_<table>_<cols> ON <table> (<cols>);",
      "rationale": "why this index eliminates scans/sorts"
    }}
  ],
  "optimized_query": "optional rewritten read-only SELECT SQL, or null if original query is already optimal with the indexes"
}}

Rules:
1. Every suggested index name MUST start with `idx_opt_` and use lowercase snake_case `[a-z0-9_]`.
2. Every `ddl` MUST be a single valid PostgreSQL `CREATE INDEX IF NOT EXISTS idx_opt_... ON <table> (...);` statement.
3. Prefer 1-3 high-impact composite or covering indexes over redundant single-column indexes.
4. Do NOT duplicate indexes that already exist in the schema.
5. {language_rule}"#
    );

    let mut schema_summary = String::new();
    for table in &schema.tables {
        let _ = writeln!(
            schema_summary,
            "Table {} (~{} rows):",
            table.name, table.estimated_rows
        );
        let cols: Vec<String> = table
            .columns
            .iter()
            .map(|c| {
                if c.is_primary_key {
                    format!("{} {} PK", c.name, c.data_type)
                } else {
                    format!("{} {}", c.name, c.data_type)
                }
            })
            .collect();
        let _ = writeln!(schema_summary, "  Columns: {}", cols.join(", "));
        if table.indexes.is_empty() {
            let _ = writeln!(schema_summary, "  Existing indexes: (none)");
        } else {
            let _ = writeln!(schema_summary, "  Existing indexes:");
            for idx in &table.indexes {
                let _ = writeln!(schema_summary, "    - {}", idx.definition);
            }
        }
    }

    let compact_plan = serde_json::to_string(&plan.raw_plan).unwrap_or_default();
    let truncated_plan: String = compact_plan.chars().take(4000).collect();

    let user_prompt = format!(
        "### SQL Query\n{query}\n\n### Database Schema & Existing Indexes\n{schema_summary}\n### Baseline EXPLAIN (ANALYZE, BUFFERS)\n- Execution Time: {:.3} ms\n- Planning Time: {:.3} ms\n- Total Cost: {:.2}\n- Actual Rows: {}\n- Shared Hit Blocks: {}\n- Shared Read Blocks: {}\n- Scan Node Types: {}\n- Raw Plan JSON (truncated): {truncated_plan}",
        plan.execution_time_ms,
        plan.planning_time_ms,
        plan.total_cost,
        plan.actual_rows,
        plan.shared_hit_blocks,
        plan.shared_read_blocks,
        if plan.scan_types.is_empty() {
            "(none)".to_string()
        } else {
            plan.scan_types.join(", ")
        }
    );

    (system_prompt, user_prompt)
}

#[derive(Deserialize)]
struct RawAiPayload {
    bottleneck_summary: String,
    #[serde(default)]
    suggested_indexes: Vec<RawSuggestedIndex>,
    #[serde(default)]
    optimized_query: Option<String>,
}

#[derive(Deserialize)]
struct RawSuggestedIndex {
    name: String,
    table: String,
    ddl: String,
    #[serde(default)]
    rationale: String,
}

fn strip_markdown_fences(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(after_open) = trimmed.strip_prefix("```")
        && let Some(before_close) = after_open.trim_end().strip_suffix("```")
    {
        if let Some(newline_idx) = before_close.find('\n') {
            return before_close[newline_idx + 1..].trim();
        }
        let single_line = before_close.trim_start();
        if let Some(stripped) = single_line
            .strip_prefix("json")
            .filter(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
        {
            return stripped.trim();
        }
        return single_line.trim();
    }
    trimmed
}

fn normalize_index_name(name: &str, raw: &str) -> Result<String, CoreError> {
    let clean: String = name
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let mut normalized = if clean.starts_with("idx_opt_") {
        clean
    } else if let Some(rest) = clean.strip_prefix("idx_") {
        format!("idx_opt_{rest}")
    } else {
        format!("idx_opt_{clean}")
    };

    if normalized.len() > crate::db::MAX_PG_IDENT_BYTES {
        normalized.truncate(crate::db::MAX_PG_IDENT_BYTES);
    }
    while normalized.ends_with('_') && normalized.len() > "idx_opt_".len() {
        normalized.pop();
    }

    let suffix = normalized
        .strip_prefix("idx_opt_")
        .unwrap_or_default()
        .trim_matches('_');
    if suffix.is_empty() {
        return Err(CoreError::LlmParse {
            raw: raw.to_string(),
            message: format!("suggested index name '{name}' is empty after normalization"),
        });
    }

    Ok(normalized)
}

fn next_sql_token<'a>(input: &'a str, pos: &mut usize) -> Option<(usize, usize, &'a str)> {
    let bytes = input.as_bytes();
    while *pos < bytes.len() && bytes[*pos].is_ascii_whitespace() {
        *pos += 1;
    }
    if *pos >= bytes.len() {
        return None;
    }
    let start = *pos;
    if bytes[*pos] == b'"' {
        *pos += 1;
        while *pos < bytes.len() {
            if bytes[*pos] == b'"' {
                *pos += 1;
                if *pos < bytes.len() && bytes[*pos] == b'"' {
                    *pos += 1;
                } else {
                    break;
                }
            } else {
                *pos += 1;
            }
        }
    } else {
        while *pos < bytes.len() && !bytes[*pos].is_ascii_whitespace() {
            *pos += 1;
        }
    }
    Some((start, *pos, &input[start..*pos]))
}

fn align_ddl_index_name(ddl: &str, expected_name: &str, raw: &str) -> Result<String, CoreError> {
    let trimmed = ddl.trim().trim_end_matches(';').trim();
    if trimmed.is_empty() {
        return Err(CoreError::LlmParse {
            raw: raw.to_string(),
            message: format!("empty DDL for suggested index '{expected_name}'"),
        });
    }

    let parse_err = |msg: &str| CoreError::LlmParse {
        raw: raw.to_string(),
        message: format!("invalid CREATE INDEX DDL for '{expected_name}': {msg}"),
    };

    let mut pos = 0;
    let (_, _, create_tok) =
        next_sql_token(trimmed, &mut pos).ok_or_else(|| parse_err("missing CREATE"))?;
    if !create_tok.eq_ignore_ascii_case("CREATE") {
        return Err(parse_err("expected CREATE"));
    }

    let mut tok = next_sql_token(trimmed, &mut pos).ok_or_else(|| parse_err("expected INDEX"))?;
    if tok.2.eq_ignore_ascii_case("UNIQUE") {
        tok = next_sql_token(trimmed, &mut pos).ok_or_else(|| parse_err("expected INDEX"))?;
    }
    if !tok.2.eq_ignore_ascii_case("INDEX") {
        return Err(parse_err("expected INDEX"));
    }

    tok = next_sql_token(trimmed, &mut pos).ok_or_else(|| parse_err("missing index name"))?;
    if tok.2.eq_ignore_ascii_case("CONCURRENTLY") {
        tok = next_sql_token(trimmed, &mut pos).ok_or_else(|| parse_err("missing index name"))?;
    }
    if tok.2.eq_ignore_ascii_case("IF") {
        let not_tok =
            next_sql_token(trimmed, &mut pos).ok_or_else(|| parse_err("expected NOT EXISTS"))?;
        let exists_tok =
            next_sql_token(trimmed, &mut pos).ok_or_else(|| parse_err("expected EXISTS"))?;
        if !not_tok.2.eq_ignore_ascii_case("NOT") || !exists_tok.2.eq_ignore_ascii_case("EXISTS") {
            return Err(parse_err("expected IF NOT EXISTS"));
        }
        tok = next_sql_token(trimmed, &mut pos).ok_or_else(|| parse_err("missing index name"))?;
    }

    let (name_start, name_end, index_name_tok) = tok;
    if index_name_tok.eq_ignore_ascii_case("ON")
        || index_name_tok.trim_matches('"').trim().is_empty()
    {
        return Err(parse_err("missing index name before ON"));
    }

    let (_, _, on_tok) =
        next_sql_token(trimmed, &mut pos).ok_or_else(|| parse_err("expected ON clause"))?;
    if !on_tok.eq_ignore_ascii_case("ON") {
        return Err(parse_err("expected ON after index name"));
    }

    Ok(format!(
        "{}{}{};",
        &trimmed[..name_start],
        expected_name,
        &trimmed[name_end..]
    ))
}

/// Parse and normalize raw LLM JSON output into an `AiRecommendation`.
pub fn parse_ai_response(
    raw: &str,
    lang: Lang,
    provider_used: String,
) -> Result<AiRecommendation, CoreError> {
    let cleaned = strip_markdown_fences(raw);
    let payload: RawAiPayload = serde_json::from_str(cleaned).map_err(|e| CoreError::LlmParse {
        raw: raw.to_string(),
        message: format!("invalid recommendation JSON: {e}"),
    })?;

    let suggested_indexes = payload
        .suggested_indexes
        .into_iter()
        .map(|item| {
            let name = normalize_index_name(&item.name, raw)?;
            let ddl = align_ddl_index_name(&item.ddl, &name, raw)?;
            Ok(SuggestedIndex {
                name,
                table: item.table.trim().to_string(),
                ddl,
                rationale: item.rationale.trim().to_string(),
            })
        })
        .collect::<Result<Vec<_>, CoreError>>()?;

    let optimized_query = payload
        .optimized_query
        .map(|q| q.trim().to_string())
        .filter(|q| !q.is_empty() && !q.eq_ignore_ascii_case("null"));

    Ok(AiRecommendation {
        lang,
        provider_used,
        bottleneck_summary: payload.bottleneck_summary.trim().to_string(),
        suggested_indexes,
        optimized_query,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ColumnInfo, IndexInfo, TableSchema};
    use serde_json::json;

    struct MockBackend {
        label: String,
        outcome: Result<String, String>,
    }

    impl LlmBackend for MockBackend {
        fn provider_label(&self) -> String {
            self.label.clone()
        }

        fn generate_json<'a>(
            &'a self,
            _system_prompt: &'a str,
            _user_prompt: &'a str,
        ) -> Pin<Box<dyn Future<Output = Result<String, CoreError>> + Send + 'a>> {
            let result = match &self.outcome {
                Ok(text) => Ok(text.clone()),
                Err(msg) => Err(CoreError::LlmUnavailable {
                    details: msg.clone(),
                }),
            };
            Box::pin(async move { result })
        }
    }

    fn sample_schema() -> SchemaContext {
        SchemaContext {
            tables: vec![TableSchema {
                name: "orders".to_string(),
                estimated_rows: 80_000,
                columns: vec![
                    ColumnInfo {
                        name: "id".to_string(),
                        data_type: "integer".to_string(),
                        is_nullable: false,
                        is_primary_key: true,
                    },
                    ColumnInfo {
                        name: "status".to_string(),
                        data_type: "text".to_string(),
                        is_nullable: false,
                        is_primary_key: false,
                    },
                ],
                indexes: vec![IndexInfo {
                    table_name: "orders".to_string(),
                    index_name: "orders_pkey".to_string(),
                    definition: "CREATE UNIQUE INDEX orders_pkey ON public.orders USING btree (id)"
                        .to_string(),
                    is_optimizer_managed: false,
                }],
            }],
        }
    }

    fn sample_plan() -> PlanMetrics {
        PlanMetrics {
            execution_time_ms: 92.4,
            planning_time_ms: 0.3,
            total_cost: 2400.0,
            startup_cost: 0.0,
            actual_rows: 50,
            shared_hit_blocks: 120,
            shared_read_blocks: 880,
            scan_types: vec!["Seq Scan".to_string()],
            raw_plan: json!([{"Plan": {"Node Type": "Seq Scan"}}]),
        }
    }

    fn valid_llm_json() -> String {
        r#"```json
{
  "bottleneck_summary": "Full sequential scan on orders due to missing index on status.",
  "suggested_indexes": [
    {
      "name": "orders_status",
      "table": "orders",
      "ddl": "CREATE INDEX IF NOT EXISTS idx_opt_orders_status ON orders (status);",
      "rationale": "Enables Index Scan on status predicate."
    }
  ],
  "optimized_query": null
}
```"#
            .to_string()
    }

    #[tokio::test]
    async fn auto_mode_should_fallback_to_openai_when_ollama_fails() {
        let ollama = Arc::new(MockBackend {
            label: "ollama (qwen2.5-coder:7b)".to_string(),
            outcome: Err("connection refused".to_string()),
        });
        let openai = Arc::new(MockBackend {
            label: "openai (gpt-4o-mini)".to_string(),
            outcome: Ok(valid_llm_json()),
        });

        let advisor = AiAdvisor::with_backends(LlmProviderMode::Auto, Some(ollama), Some(openai));
        let rec = advisor
            .analyze(
                "SELECT * FROM orders WHERE status = 'paid'",
                &sample_schema(),
                &sample_plan(),
                Lang::En,
            )
            .await
            .expect("fallback succeeds");

        assert!(rec.provider_used.contains("fallback"));
        assert_eq!(rec.suggested_indexes.len(), 1);
        assert_eq!(rec.suggested_indexes[0].name, "idx_opt_orders_status");
    }

    #[tokio::test]
    async fn ollama_mode_should_not_fallback_even_if_openai_is_present() {
        let ollama = Arc::new(MockBackend {
            label: "ollama (qwen2.5-coder:7b)".to_string(),
            outcome: Err("ollama down".to_string()),
        });
        let openai = Arc::new(MockBackend {
            label: "openai (gpt-4o-mini)".to_string(),
            outcome: Ok(valid_llm_json()),
        });

        let advisor = AiAdvisor::with_backends(LlmProviderMode::Ollama, Some(ollama), Some(openai));
        let err = advisor
            .analyze(
                "SELECT * FROM orders WHERE status = 'paid'",
                &sample_schema(),
                &sample_plan(),
                Lang::En,
            )
            .await
            .expect_err("ollama mode must not fall back");

        assert!(matches!(err, CoreError::LlmUnavailable { .. }));
    }

    #[test]
    fn build_prompts_should_instruct_persian_prose_for_fa_and_english_for_en() {
        let (sys_fa, user_fa) = build_prompts(
            "SELECT * FROM orders",
            &sample_schema(),
            &sample_plan(),
            Lang::Fa,
        );
        assert!(sys_fa.contains("Persian"));
        assert!(user_fa.contains("orders"));

        let (sys_en, _) = build_prompts(
            "SELECT * FROM orders",
            &sample_schema(),
            &sample_plan(),
            Lang::En,
        );
        assert!(sys_en.contains("English"));
    }

    #[test]
    fn parse_ai_response_should_strip_fences_and_normalize_idx_opt_prefix() {
        let rec = parse_ai_response(&valid_llm_json(), Lang::En, "ollama".to_string())
            .expect("parse valid json");
        assert_eq!(rec.suggested_indexes[0].name, "idx_opt_orders_status");
        assert!(rec.suggested_indexes[0].ddl.ends_with(';'));
    }

    #[tokio::test]
    async fn ollama_mode_should_propagate_backend_error_details() {
        let ollama = Arc::new(MockBackend {
            label: "ollama (qwen2.5-coder:7b)".to_string(),
            outcome: Err("ollama down".to_string()),
        });
        let openai = Arc::new(MockBackend {
            label: "openai (gpt-4o-mini)".to_string(),
            outcome: Ok(valid_llm_json()),
        });

        let advisor = AiAdvisor::with_backends(LlmProviderMode::Ollama, Some(ollama), Some(openai));
        let err = advisor
            .analyze(
                "SELECT * FROM orders WHERE status = 'paid'",
                &sample_schema(),
                &sample_plan(),
                Lang::En,
            )
            .await
            .expect_err("ollama mode must fail");

        match err {
            CoreError::LlmUnavailable { details } => assert!(details.contains("ollama down")),
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[tokio::test]
    async fn openai_mode_should_use_openai_or_report_missing_key() {
        let openai = Arc::new(MockBackend {
            label: "openai (gpt-4o-mini)".to_string(),
            outcome: Ok(valid_llm_json()),
        });
        let advisor = AiAdvisor::with_backends(LlmProviderMode::OpenAi, None, Some(openai));
        let rec = advisor
            .analyze(
                "SELECT * FROM orders",
                &sample_schema(),
                &sample_plan(),
                Lang::En,
            )
            .await
            .expect("openai succeeds");
        assert_eq!(rec.provider_used, "openai (gpt-4o-mini)");

        let unconfigured = AiAdvisor::with_backends(LlmProviderMode::OpenAi, None, None);
        let err = unconfigured
            .analyze(
                "SELECT * FROM orders",
                &sample_schema(),
                &sample_plan(),
                Lang::En,
            )
            .await
            .expect_err("missing openai key must fail");
        match err {
            CoreError::LlmUnavailable { details } => assert!(details.contains("OPENAI_API_KEY")),
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[tokio::test]
    async fn auto_mode_should_report_combined_error_when_both_backends_fail() {
        let ollama = Arc::new(MockBackend {
            label: "ollama (qwen2.5-coder:7b)".to_string(),
            outcome: Err("conn refused".to_string()),
        });
        let openai = Arc::new(MockBackend {
            label: "openai (gpt-4o-mini)".to_string(),
            outcome: Err("rate limited".to_string()),
        });
        let advisor = AiAdvisor::with_backends(LlmProviderMode::Auto, Some(ollama), Some(openai));
        let err = advisor
            .analyze(
                "SELECT * FROM orders",
                &sample_schema(),
                &sample_plan(),
                Lang::En,
            )
            .await
            .expect_err("both failed");
        match err {
            CoreError::LlmUnavailable { details } => {
                assert!(details.contains("conn refused"));
                assert!(details.contains("rate limited"));
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn provider_status_label_should_reflect_mode_and_cloud_availability() {
        let openai = Arc::new(MockBackend {
            label: "openai".to_string(),
            outcome: Ok(String::new()),
        });
        assert_eq!(
            AiAdvisor::with_backends(LlmProviderMode::Auto, None, Some(openai))
                .provider_status_label(),
            "auto (ollama->cloud)"
        );
        assert_eq!(
            AiAdvisor::with_backends(LlmProviderMode::Auto, None, None).provider_status_label(),
            "auto (ollama)"
        );
        assert_eq!(
            AiAdvisor::with_backends(LlmProviderMode::Ollama, None, None).provider_status_label(),
            "ollama"
        );
        assert_eq!(
            AiAdvisor::with_backends(LlmProviderMode::OpenAi, None, None).provider_status_label(),
            "openai"
        );
    }

    #[test]
    fn parse_ai_response_should_normalize_names_ddl_and_reject_invalid_json() {
        let raw = r#"{
          "bottleneck_summary": "  Seq scan  ",
          "suggested_indexes": [
            {"name": "idx_orders_created", "table": " orders ", "ddl": "CREATE INDEX IF NOT EXISTS idx_opt_orders_created ON orders (created_at)", "rationale": " speed "}
          ],
          "optimized_query": "   "
        }"#;
        let rec = parse_ai_response(raw, Lang::Fa, "ollama".to_string()).expect("valid json");
        assert_eq!(rec.lang, Lang::Fa);
        assert_eq!(rec.bottleneck_summary, "Seq scan");
        assert_eq!(rec.suggested_indexes[0].name, "idx_opt_orders_created");
        assert_eq!(rec.suggested_indexes[0].table, "orders");
        assert_eq!(rec.suggested_indexes[0].rationale, "speed");
        assert!(rec.suggested_indexes[0].ddl.ends_with(';'));
        assert_eq!(rec.optimized_query, None);

        let err = parse_ai_response("not json", Lang::En, "ollama".to_string())
            .expect_err("invalid json must fail");
        assert!(matches!(err, CoreError::LlmParse { .. }));
    }

    #[test]
    fn from_config_should_wire_backends_based_on_openai_key() {
        let mut cfg = CoreConfig::from_lookup(|_| None).expect("default config");
        let advisor_local = AiAdvisor::from_config(&cfg).expect("from_config local");
        assert_eq!(advisor_local.provider_status_label(), "auto (ollama)");

        cfg.openai_api_key = Some("sk-test-key".to_string());
        let advisor_cloud = AiAdvisor::from_config(&cfg).expect("from_config cloud");
        assert_eq!(
            advisor_cloud.provider_status_label(),
            "auto (ollama->cloud)"
        );
    }

    #[tokio::test]
    async fn auto_mode_should_fallback_to_openai_when_ollama_returns_malformed_json() {
        let ollama = Arc::new(MockBackend {
            label: "ollama (qwen2.5-coder:7b)".to_string(),
            outcome: Ok("{not valid json".to_string()),
        });
        let openai = Arc::new(MockBackend {
            label: "openai (gpt-4o-mini)".to_string(),
            outcome: Ok(valid_llm_json()),
        });

        let advisor = AiAdvisor::with_backends(LlmProviderMode::Auto, Some(ollama), Some(openai));
        let rec = advisor
            .analyze(
                "SELECT * FROM orders WHERE status = 'paid'",
                &sample_schema(),
                &sample_plan(),
                Lang::En,
            )
            .await
            .expect("fallback succeeds on ollama malformed json");

        assert!(rec.provider_used.contains("fallback"));
        assert_eq!(rec.suggested_indexes.len(), 1);
        assert_eq!(rec.suggested_indexes[0].name, "idx_opt_orders_status");
    }

    #[test]
    fn parse_ai_response_should_reject_empty_index_names_and_ddls() {
        for bad_name in ["", "   ", "idx_", "idx_opt_"] {
            let raw = json!({
                "bottleneck_summary": "Seq scan",
                "suggested_indexes": [{
                    "name": bad_name,
                    "table": "orders",
                    "ddl": "CREATE INDEX IF NOT EXISTS idx_opt_orders_status ON orders (status);",
                    "rationale": "speed"
                }]
            })
            .to_string();
            let err = parse_ai_response(&raw, Lang::En, "ollama".to_string())
                .expect_err("empty normalized index name must fail");
            assert!(matches!(err, CoreError::LlmParse { .. }));
        }

        for bad_ddl in [
            "",
            "   ",
            ";",
            "CREATE INDEX ON orders (status);",
            "CREATE INDEX IF NOT EXISTS ON orders (status);",
            "CREATE UNIQUE INDEX CONCURRENTLY ON orders (status);",
        ] {
            let raw = json!({
                "bottleneck_summary": "Seq scan",
                "suggested_indexes": [{
                    "name": "orders_status",
                    "table": "orders",
                    "ddl": bad_ddl,
                    "rationale": "speed"
                }]
            })
            .to_string();
            let err = parse_ai_response(&raw, Lang::En, "ollama".to_string())
                .expect_err("empty or unnamed DDL must fail");
            assert!(matches!(err, CoreError::LlmParse { .. }));
        }
    }

    #[test]
    fn parse_ai_response_should_align_ddl_index_name_with_normalized_name() {
        let raw = json!({
            "bottleneck_summary": "Seq scan",
            "suggested_indexes": [
                {
                    "name": "orders_status",
                    "table": "orders",
                    "ddl": "CREATE INDEX orders_status ON orders (status)",
                    "rationale": "speed"
                },
                {
                    "name": "idx_orders_created_at",
                    "table": "orders",
                    "ddl": "CREATE UNIQUE INDEX CONCURRENTLY IF NOT EXISTS wrong_idx ON public.orders (created_at);",
                    "rationale": "sort"
                }
            ]
        })
        .to_string();

        let rec = parse_ai_response(&raw, Lang::En, "ollama".to_string()).expect("valid json");
        assert_eq!(rec.suggested_indexes[0].name, "idx_opt_orders_status");
        assert_eq!(
            rec.suggested_indexes[0].ddl,
            "CREATE INDEX idx_opt_orders_status ON orders (status);"
        );
        assert_eq!(rec.suggested_indexes[1].name, "idx_opt_orders_created_at");
        assert_eq!(
            rec.suggested_indexes[1].ddl,
            "CREATE UNIQUE INDEX CONCURRENTLY IF NOT EXISTS idx_opt_orders_created_at ON public.orders (created_at);"
        );
    }

    #[test]
    fn parse_ai_response_should_handle_single_line_fences_null_string_and_63_byte_limit() {
        let long_name = format!("orders_{}", "x".repeat(80));
        let raw = format!(
            r#"```json {{"bottleneck_summary": "Slow scan", "suggested_indexes": [{{"name": "{long_name}", "table": "orders", "ddl": "CREATE INDEX {long_name} ON orders (status);", "rationale": "fast"}}], "optimized_query": "null"}}```"#
        );
        let rec = parse_ai_response(&raw, Lang::En, "ollama".to_string()).expect("valid json");
        assert_eq!(rec.optimized_query, None);
        assert_eq!(rec.suggested_indexes[0].name.len(), 63);
        assert!(
            crate::validator::validate_optimizer_index_ddl(&rec.suggested_indexes[0].ddl).is_ok()
        );
    }

    async fn spawn_one_shot_http_server(
        status_line: &'static str,
        content_type: &'static str,
        body: String,
    ) -> (String, tokio::sync::oneshot::Receiver<String>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loopback");
        let addr = listener.local_addr().expect("local addr");
        let (tx, rx) = tokio::sync::oneshot::channel();

        tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                let mut req_buf = Vec::new();
                let mut tmp = [0u8; 1024];
                while let Ok(n) = stream.read(&mut tmp).await {
                    if n == 0 {
                        break;
                    }
                    req_buf.extend_from_slice(&tmp[..n]);
                    if req_buf.windows(4).any(|w| w == b"\r\n\r\n") {
                        break;
                    }
                }
                let _ = tx.send(String::from_utf8_lossy(&req_buf).to_string());
                let resp = format!(
                    "HTTP/1.1 {status_line}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes()).await;
            }
        });

        (format!("http://{addr}"), rx)
    }

    #[tokio::test]
    async fn ollama_and_openai_backends_should_handle_http_success_errors_and_raw_parse_failures() {
        let client = Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .expect("http client");

        // 1. Ollama success
        let (url, req_rx) = spawn_one_shot_http_server(
            "200 OK",
            "application/json",
            json!({"response": "{\"ok\":true}"}).to_string(),
        )
        .await;
        let ollama = OllamaBackend::new(client.clone(), url, "qwen2.5-coder:7b".to_string());
        let out = ollama
            .generate_json("sys", "usr")
            .await
            .expect("ollama 200");
        assert_eq!(out, "{\"ok\":true}");
        assert!(req_rx.await.expect("req").starts_with("POST /api/generate"));

        // 2. Ollama HTTP 500 truncated error body
        let huge_err = "x".repeat(700);
        let (url, _) =
            spawn_one_shot_http_server("500 Internal Server Error", "text/plain", huge_err).await;
        let ollama_err = OllamaBackend::new(client.clone(), url, "qwen".to_string());
        match ollama_err.generate_json("s", "u").await.expect_err("500") {
            CoreError::LlmUnavailable { details } => {
                assert!(details.contains("500"));
                assert!(details.ends_with("..."));
                assert!(details.len() < 600);
            }
            other => panic!("unexpected: {other:?}"),
        }

        // 3. Ollama invalid envelope preserves raw body
        let (url, _) =
            spawn_one_shot_http_server("200 OK", "text/html", "<html>oops</html>".to_string())
                .await;
        let ollama_bad = OllamaBackend::new(client.clone(), url, "qwen".to_string());
        match ollama_bad
            .generate_json("s", "u")
            .await
            .expect_err("bad json")
        {
            CoreError::LlmParse { raw, .. } => assert_eq!(raw, "<html>oops</html>"),
            other => panic!("unexpected: {other:?}"),
        }

        // 4. OpenAI success checks Authorization header
        let (url, req_rx) = spawn_one_shot_http_server(
            "200 OK",
            "application/json",
            json!({"choices": [{"message": {"content": "{\"ok\":1}"}}]}).to_string(),
        )
        .await;
        let openai = OpenAiBackend::new(
            client.clone(),
            url,
            "sk-secret".to_string(),
            "gpt-4o-mini".to_string(),
        );
        let out = openai
            .generate_json("sys", "usr")
            .await
            .expect("openai 200");
        assert_eq!(out, "{\"ok\":1}");
        let raw_req = req_rx.await.expect("req");
        assert!(raw_req.contains("POST /chat/completions"));
        assert!(
            raw_req
                .to_ascii_lowercase()
                .contains("authorization: bearer sk-secret"),
            "missing bearer header in {raw_req}"
        );

        // 5. OpenAI invalid envelope preserves raw body
        let (url, _) =
            spawn_one_shot_http_server("200 OK", "text/plain", "not-json-envelope".to_string())
                .await;
        let openai_bad = OpenAiBackend::new(client, url, "sk".to_string(), "gpt".to_string());
        match openai_bad
            .generate_json("s", "u")
            .await
            .expect_err("bad env")
        {
            CoreError::LlmParse { raw, .. } => assert_eq!(raw, "not-json-envelope"),
            other => panic!("unexpected: {other:?}"),
        }
    }
}
