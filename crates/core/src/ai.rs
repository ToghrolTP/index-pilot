use std::fmt::Write as _;
use std::time::Duration;

use reqwest::Client;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::CoreConfig;
use crate::db::MAX_PG_IDENT_BYTES;
use crate::error::CoreError;
use crate::models::{
    AiRecommendation, Lang, LlmProviderMode, PlanMetrics, SchemaContext, SuggestedIndex,
};

fn truncate_text(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{prefix}...")
    } else {
        prefix
    }
}

fn format_http_error(raw_body: &str) -> String {
    if let Ok(json) = serde_json::from_str::<Value>(raw_body) {
        let top_msg = json.pointer("/error/message").and_then(Value::as_str);
        let raw_meta = json.pointer("/error/metadata/raw").and_then(Value::as_str);
        if let Some(meta) = raw_meta {
            let detail = serde_json::from_str::<Value>(meta)
                .ok()
                .and_then(|v| {
                    v.get("detail")
                        .or_else(|| v.get("message"))
                        .and_then(Value::as_str)
                        .map(ToString::to_string)
                })
                .unwrap_or_else(|| meta.to_string());
            let combined = match top_msg {
                Some(msg) if !msg.is_empty() && !detail.contains(msg) => format!("{msg}: {detail}"),
                _ => detail,
            };
            return truncate_text(&combined, 240);
        }
        if let Some(msg) = top_msg {
            return truncate_text(msg, 240);
        }
    }
    truncate_text(raw_body.trim(), 240)
}

fn recommendation_response_format() -> Value {
    json!({
        "type": "json_schema",
        "json_schema": {
            "name": "ai_recommendation",
            "strict": true,
            "schema": {
                "type": "object",
                "additionalProperties": false,
                "required": ["bottleneck_summary", "suggested_indexes", "optimized_query"],
                "properties": {
                    "bottleneck_summary": { "type": "string" },
                    "suggested_indexes": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "additionalProperties": false,
                            "required": ["name", "table", "ddl", "rationale"],
                            "properties": {
                                "name": { "type": "string" },
                                "table": { "type": "string" },
                                "ddl": { "type": "string" },
                                "rationale": { "type": "string" }
                            }
                        }
                    },
                    "optimized_query": { "type": ["string", "null"] }
                }
            }
        }
    })
}

/// Calls either a local Ollama server or an OpenAI-compatible API (with optional auto fallback).
#[derive(Clone)]
pub struct AiAdvisor {
    mode: LlmProviderMode,
    client: Client,
    ollama_url: String,
    ollama_model: String,
    openai_api_url: String,
    openai_api_key: Option<String>,
    openai_model: String,
}

impl AiAdvisor {
    pub fn from_config(config: &CoreConfig) -> Result<Self, CoreError> {
        let client = Client::builder()
            .timeout(Duration::from_secs(config.llm_timeout_secs))
            .build()
            .map_err(|e| CoreError::Config(format!("failed to build HTTP client: {e}")))?;

        Ok(Self {
            mode: config.llm_provider,
            client,
            ollama_url: config.ollama_url.trim_end_matches('/').to_string(),
            ollama_model: config.ollama_model.clone(),
            openai_api_url: config.openai_api_url.trim_end_matches('/').to_string(),
            openai_api_key: config.openai_api_key.clone(),
            openai_model: config.openai_model.clone(),
        })
    }

    pub fn provider_status_label(&self) -> String {
        match self.mode {
            LlmProviderMode::Auto if self.openai_api_key.is_some() => {
                "auto (ollama->cloud)".to_string()
            }
            LlmProviderMode::Auto => "auto (ollama)".to_string(),
            LlmProviderMode::Ollama => "ollama".to_string(),
            LlmProviderMode::OpenAi => "openai".to_string(),
        }
    }

    /// Ask the configured LLM for index and query-rewrite suggestions.
    pub async fn analyze(
        &self,
        query: &str,
        schema: &SchemaContext,
        plan: &PlanMetrics,
        lang: Lang,
    ) -> Result<AiRecommendation, CoreError> {
        let (system_prompt, user_prompt) = build_prompts(query, schema, plan, lang);

        match self.mode {
            LlmProviderMode::Ollama => {
                let raw = self.call_ollama(&system_prompt, &user_prompt).await?;
                parse_ai_response(&raw, lang, format!("ollama ({})", self.ollama_model))
            }
            LlmProviderMode::OpenAi => {
                let raw = self.call_openai(&system_prompt, &user_prompt).await?;
                parse_ai_response(&raw, lang, format!("openai ({})", self.openai_model))
            }
            LlmProviderMode::Auto => {
                let ollama_result = self
                    .call_ollama(&system_prompt, &user_prompt)
                    .await
                    .and_then(|raw| {
                        parse_ai_response(&raw, lang, format!("ollama ({})", self.ollama_model))
                    });

                if let Ok(rec) = ollama_result {
                    return Ok(rec);
                }
                let ollama_err = ollama_result.unwrap_err();

                if self.openai_api_key.is_none() {
                    return Err(CoreError::LlmUnavailable {
                        details: format!(
                            "Ollama failed ({ollama_err}); set OPENAI_API_KEY to enable online fallback"
                        ),
                    });
                }

                let cloud_result = self
                    .call_openai(&system_prompt, &user_prompt)
                    .await
                    .and_then(|raw| {
                        parse_ai_response(
                            &raw,
                            lang,
                            format!("openai ({})-fallback", self.openai_model),
                        )
                    });

                cloud_result.map_err(|cloud_err| CoreError::LlmUnavailable {
                    details: format!(
                        "Ollama failed ({ollama_err}); online API also failed ({cloud_err})"
                    ),
                })
            }
        }
    }

    async fn call_ollama(
        &self,
        system_prompt: &str,
        user_prompt: &str,
    ) -> Result<String, CoreError> {
        let url = format!("{}/api/generate", self.ollama_url);
        let payload = json!({
            "model": self.ollama_model,
            "system": system_prompt,
            "prompt": user_prompt,
            "format": "json",
            "stream": false
        });

        let resp = self
            .client
            .post(&url)
            .json(&payload)
            .send()
            .await
            .map_err(|e| CoreError::LlmUnavailable {
                details: format!("Ollama request failed: {e}"),
            })?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = format_http_error(&resp.text().await.unwrap_or_default());
            return Err(CoreError::LlmUnavailable {
                details: format!("Ollama HTTP {status}: {body}"),
            });
        }

        let body: Value = resp.json().await.map_err(|e| CoreError::LlmParse {
            raw: String::new(),
            message: format!("invalid Ollama JSON: {e}"),
        })?;
        body.get("response")
            .and_then(Value::as_str)
            .map(ToString::to_string)
            .ok_or_else(|| CoreError::LlmParse {
                raw: body.to_string(),
                message: "missing 'response' field in Ollama output".into(),
            })
    }

    async fn call_openai(
        &self,
        system_prompt: &str,
        user_prompt: &str,
    ) -> Result<String, CoreError> {
        let api_key = self
            .openai_api_key
            .as_deref()
            .ok_or_else(|| CoreError::LlmUnavailable {
                details: "OPENAI_API_KEY is not set".into(),
            })?;

        let url = format!("{}/chat/completions", self.openai_api_url);
        let send_chat = |response_format: Value| {
            let payload = json!({
                "model": self.openai_model,
                "temperature": 0.1,
                "response_format": response_format,
                "messages": [
                    { "role": "system", "content": system_prompt },
                    { "role": "user", "content": user_prompt }
                ]
            });
            self.client.post(&url).bearer_auth(api_key).json(&payload)
        };

        let mut resp = send_chat(recommendation_response_format())
            .send()
            .await
            .map_err(|e| CoreError::LlmUnavailable {
                details: format!("OpenAI-compatible request failed: {e}"),
            })?;

        // Fall back to json_object if a provider rejects strict json_schema.
        if resp.status() == reqwest::StatusCode::BAD_REQUEST {
            let err_text = resp.text().await.unwrap_or_default();
            let schema_unsupported = err_text.contains("json_schema")
                || err_text.contains("response_format")
                || err_text.contains("structured_outputs");
            if !schema_unsupported {
                let body = format_http_error(&err_text);
                return Err(CoreError::LlmUnavailable {
                    details: format!("OpenAI-compatible HTTP 400 Bad Request: {body}"),
                });
            }
            resp = send_chat(json!({ "type": "json_object" }))
                .send()
                .await
                .map_err(|e| CoreError::LlmUnavailable {
                    details: format!("OpenAI-compatible request failed: {e}"),
                })?;
        }

        if !resp.status().is_success() {
            let status = resp.status();
            let body = format_http_error(&resp.text().await.unwrap_or_default());
            return Err(CoreError::LlmUnavailable {
                details: format!("OpenAI-compatible HTTP {status}: {body}"),
            });
        }

        let body: Value = resp.json().await.map_err(|e| CoreError::LlmParse {
            raw: String::new(),
            message: format!("invalid OpenAI JSON: {e}"),
        })?;
        body.pointer("/choices/0/message/content")
            .and_then(Value::as_str)
            .map(ToString::to_string)
            .ok_or_else(|| CoreError::LlmParse {
                raw: body.to_string(),
                message: "missing choices[0].message.content".into(),
            })
    }
}

/// Build system and user prompts for English (`en`) or Persian (`fa`) output.
pub fn build_prompts(
    query: &str,
    schema: &SchemaContext,
    plan: &PlanMetrics,
    lang: Lang,
) -> (String, String) {
    let language_rule = match lang {
        Lang::En => "Write `bottleneck_summary` and `rationale` in concise English.",
        Lang::Fa => {
            "Write `bottleneck_summary` and `rationale` in clear Persian (Farsi). Keep SQL, `idx_opt_...` names, `ddl`, and `optimized_query` strictly in English SQL."
        }
    };

    let system = format!(
        "You are a PostgreSQL 16 query optimizer.\n\
         Return ONLY one JSON object (no markdown fences):\n\
         {{\"bottleneck_summary\":\"...\",\"suggested_indexes\":[{{\"name\":\"idx_opt_<table>_<cols>\",\"table\":\"table_name\",\"ddl\":\"CREATE INDEX IF NOT EXISTS idx_opt_<table>_<cols> ON <table> (<cols>);\",\"rationale\":\"...\"}}],\"optimized_query\":null}}\n\
         Rules:\n\
         1. Index names must start with `idx_opt_` (lowercase snake_case).\n\
         2. Prefer 1-3 useful indexes and do not duplicate existing ones.\n\
         3. {language_rule}"
    );

    let mut schema_text = String::new();
    for table in &schema.tables {
        let _ = writeln!(
            schema_text,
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
        let _ = writeln!(schema_text, "  Columns: {}", cols.join(", "));
        for idx in &table.indexes {
            let _ = writeln!(schema_text, "  Index: {}", idx.definition);
        }
    }

    let raw_plan = truncate_text(
        &serde_json::to_string(&plan.raw_plan).unwrap_or_default(),
        3500,
    );
    let scans = if plan.scan_types.is_empty() {
        "(none)".to_string()
    } else {
        plan.scan_types.join(", ")
    };

    let user = format!(
        "SQL:\n{query}\n\nSchema:\n{schema_text}\nBaseline EXPLAIN:\n\
         - Execution Time: {:.3} ms\n- Planning Time: {:.3} ms\n- Total Cost: {:.2}\n\
         - Actual Rows: {}\n- Shared Hit: {}\n- Shared Read: {}\n- Scans: {scans}\n- Plan JSON: {raw_plan}",
        plan.execution_time_ms,
        plan.planning_time_ms,
        plan.total_cost,
        plan.actual_rows,
        plan.shared_hit_blocks,
        plan.shared_read_blocks,
    );

    (system, user)
}

#[derive(Deserialize)]
struct RawAiPayload {
    bottleneck_summary: String,
    // Required so malformed responses that drop `suggested_indexes` fail instead of showing (none).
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
    if let Some(after) = trimmed.strip_prefix("```")
        && let Some(inner) = after.trim_end().strip_suffix("```")
    {
        if let Some(nl) = inner.find('\n') {
            return inner[nl + 1..].trim();
        }
        return inner.trim_start_matches("json").trim();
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
    normalized.truncate(MAX_PG_IDENT_BYTES);
    while normalized.ends_with('_') && normalized.len() > "idx_opt_".len() {
        normalized.pop();
    }
    if normalized.len() <= "idx_opt_".len() {
        return Err(CoreError::LlmParse {
            raw: raw.to_string(),
            message: format!("invalid suggested index name '{name}'"),
        });
    }
    Ok(normalized)
}

/// Ensure the index name inside `CREATE [UNIQUE] INDEX ... ON ...` matches `expected_name`.
fn align_ddl_index_name(ddl: &str, expected_name: &str, raw: &str) -> Result<String, CoreError> {
    let trimmed = ddl.trim().trim_end_matches(';').trim();
    let mut tokens: Vec<&str> = trimmed.split_whitespace().collect();
    let mut pos = 0;

    let fail = |msg: &str| CoreError::LlmParse {
        raw: raw.to_string(),
        message: format!("invalid DDL for '{expected_name}': {msg}"),
    };

    if tokens
        .get(pos)
        .is_none_or(|t| !t.eq_ignore_ascii_case("CREATE"))
    {
        return Err(fail("expected CREATE"));
    }
    pos += 1;
    if tokens
        .get(pos)
        .is_some_and(|t| t.eq_ignore_ascii_case("UNIQUE"))
    {
        pos += 1;
    }
    if tokens
        .get(pos)
        .is_none_or(|t| !t.eq_ignore_ascii_case("INDEX"))
    {
        return Err(fail("expected INDEX"));
    }
    pos += 1;
    if tokens
        .get(pos)
        .is_some_and(|t| t.eq_ignore_ascii_case("CONCURRENTLY"))
    {
        pos += 1;
    }
    if tokens
        .get(pos)
        .is_some_and(|t| t.eq_ignore_ascii_case("IF"))
    {
        if tokens
            .get(pos + 1)
            .is_none_or(|t| !t.eq_ignore_ascii_case("NOT"))
            || tokens
                .get(pos + 2)
                .is_none_or(|t| !t.eq_ignore_ascii_case("EXISTS"))
        {
            return Err(fail("expected IF NOT EXISTS"));
        }
        pos += 3;
    }

    if pos >= tokens.len() || tokens[pos].eq_ignore_ascii_case("ON") {
        return Err(fail("missing index name before ON"));
    }
    if tokens
        .get(pos + 1)
        .is_none_or(|t| !t.eq_ignore_ascii_case("ON"))
    {
        return Err(fail("expected ON after index name"));
    }

    tokens[pos] = expected_name;
    Ok(format!("{};", tokens.join(" ")))
}

/// Parse raw JSON text returned by an LLM into a normalized `AiRecommendation`.
pub fn parse_ai_response(
    raw: &str,
    lang: Lang,
    provider_used: String,
) -> Result<AiRecommendation, CoreError> {
    let payload: RawAiPayload =
        serde_json::from_str(strip_markdown_fences(raw)).map_err(|e| CoreError::LlmParse {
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
    use serde_json::json;

    #[test]
    fn build_prompts_switches_language_instruction() {
        let plan = PlanMetrics {
            execution_time_ms: 10.0,
            planning_time_ms: 0.2,
            total_cost: 50.0,
            startup_cost: 0.0,
            actual_rows: 10,
            shared_hit_blocks: 5,
            shared_read_blocks: 2,
            scan_types: vec!["Seq Scan".into()],
            raw_plan: json!([]),
        };
        let (sys_en, _) = build_prompts("SELECT 1", &SchemaContext::default(), &plan, Lang::En);
        let (sys_fa, _) = build_prompts("SELECT 1", &SchemaContext::default(), &plan, Lang::Fa);
        assert!(sys_en.contains("concise English"));
        assert!(sys_fa.contains("Persian"));
    }

    #[test]
    fn parse_ai_response_strips_fences_and_normalizes_prefix() {
        let raw = "```json\n{\"bottleneck_summary\":\"Seq scan\",\"suggested_indexes\":[{\"name\":\"orders_status\",\"table\":\"orders\",\"ddl\":\"CREATE INDEX orders_status ON orders (status)\",\"rationale\":\"Faster lookup\"}],\"optimized_query\":null}\n```";
        let rec = parse_ai_response(raw, Lang::En, "ollama".into()).unwrap();
        assert_eq!(rec.suggested_indexes[0].name, "idx_opt_orders_status");
        assert_eq!(
            rec.suggested_indexes[0].ddl,
            "CREATE INDEX idx_opt_orders_status ON orders (status);"
        );
        assert!(rec.optimized_query.is_none());
    }

    #[test]
    fn format_http_error_extracts_nested_provider_detail() {
        let body = r#"{"error":{"message":"Provider returned error","code":400,"metadata":{"raw":"{\"status\":400,\"detail\":\"DEGRADED function cannot be invoked\"}"}}}"#;
        assert_eq!(
            format_http_error(body),
            "Provider returned error: DEGRADED function cannot be invoked"
        );
        assert_eq!(format_http_error("plain failure"), "plain failure");
    }

    #[test]
    fn parse_ai_response_requires_suggested_indexes_field() {
        let missing = r#"{"bottleneck_summary":"Seq scan','suggested_indexes':[{"}"#;
        assert!(matches!(
            parse_ai_response(missing, Lang::En, "openai".into()),
            Err(CoreError::LlmParse { .. })
        ));

        let empty = r#"{"bottleneck_summary":"Already indexed","suggested_indexes":[],"optimized_query":null}"#;
        let rec = parse_ai_response(empty, Lang::En, "openai".into()).unwrap();
        assert!(rec.suggested_indexes.is_empty());
    }
}
