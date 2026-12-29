use std::fmt::Write as _;
use std::time::Duration;

use reqwest::{Client, StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::CoreConfig;
use crate::db::MAX_PG_IDENT_BYTES;
use crate::error::CoreError;
use crate::models::{
    AiRecommendation, LlmProviderMode, PlanMetrics, SchemaContext, SuggestedIndex,
};
use crate::validator::index_name_pos;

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
    let Ok(json) = serde_json::from_str::<Value>(raw_body) else {
        return truncate_text(raw_body.trim(), 240);
    };
    let top = json.pointer("/error/message").and_then(Value::as_str);
    let detail = json
        .pointer("/error/metadata/raw")
        .and_then(Value::as_str)
        .map(|meta| {
            serde_json::from_str::<Value>(meta)
                .ok()
                .and_then(|v| {
                    v.get("detail")
                        .or_else(|| v.get("message"))
                        .and_then(Value::as_str)
                        .map(ToString::to_string)
                })
                .unwrap_or_else(|| meta.to_string())
        });
    let combined = match (top, detail) {
        (Some(m), Some(d)) if !m.is_empty() && !d.contains(m) => format!("{m}: {d}"),
        (_, Some(d)) => d,
        (Some(m), None) => m.to_string(),
        (None, None) => raw_body.trim().to_string(),
    };
    truncate_text(&combined, 240)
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

/// Calls either a local Ollama server or an OpenAI-compatible API.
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
            LlmProviderMode::Ollama => format!("ollama ({})", self.ollama_model),
            LlmProviderMode::OpenAi => format!("openai ({})", self.openai_model),
        }
    }

    /// Ask the configured LLM for index and query-rewrite suggestions.
    pub async fn analyze(
        &self,
        query: &str,
        schema: &SchemaContext,
        plan: &PlanMetrics,
    ) -> Result<AiRecommendation, CoreError> {
        let (system, user) = build_prompts(query, schema, plan);
        let raw = match self.mode {
            LlmProviderMode::Ollama => self.call_ollama(&system, &user).await?,
            LlmProviderMode::OpenAi => self.call_openai(&system, &user).await?,
        };
        parse_ai_response(&raw, self.provider_status_label())
    }

    async fn call_ollama(&self, system: &str, user: &str) -> Result<String, CoreError> {
        let payload = json!({
            "model": self.ollama_model,
            "system": system,
            "prompt": user,
            "format": "json",
            "stream": false
        });
        let resp = self
            .client
            .post(format!("{}/api/generate", self.ollama_url))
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

    async fn call_openai(&self, system: &str, user: &str) -> Result<String, CoreError> {
        let api_key = self
            .openai_api_key
            .as_deref()
            .ok_or_else(|| CoreError::LlmUnavailable {
                details: "OPENAI_API_KEY is not set".into(),
            })?;
        let url = format!("{}/chat/completions", self.openai_api_url);
        let send = |format: Value| {
            let payload = json!({
                "model": self.openai_model,
                "temperature": 0.1,
                "response_format": format,
                "messages": [
                    { "role": "system", "content": system },
                    { "role": "user", "content": user }
                ]
            });
            self.client.post(&url).bearer_auth(api_key).json(&payload)
        };

        let mut resp = send(recommendation_response_format())
            .send()
            .await
            .map_err(|e| CoreError::LlmUnavailable {
                details: format!("OpenAI-compatible request failed: {e}"),
            })?;

        // Fall back to json_object if a provider rejects strict json_schema.
        if resp.status() == StatusCode::BAD_REQUEST {
            let err_text = resp.text().await.unwrap_or_default();
            if !(err_text.contains("json_schema")
                || err_text.contains("response_format")
                || err_text.contains("structured_outputs"))
            {
                return Err(CoreError::LlmUnavailable {
                    details: format!(
                        "OpenAI-compatible HTTP 400 Bad Request: {}",
                        format_http_error(&err_text)
                    ),
                });
            }
            resp = send(json!({ "type": "json_object" }))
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

/// Build system and user prompts for PostgreSQL optimization advice.
pub fn build_prompts(query: &str, schema: &SchemaContext, plan: &PlanMetrics) -> (String, String) {
    let system = "You are a PostgreSQL 16 query optimizer.\n\
         Return ONLY one JSON object (no markdown fences):\n\
         {\"bottleneck_summary\":\"...\",\"suggested_indexes\":[{\"name\":\"idx_opt_<table>_<cols>\",\"table\":\"table_name\",\"ddl\":\"CREATE INDEX IF NOT EXISTS idx_opt_<table>_<cols> ON <table> (<cols>);\",\"rationale\":\"...\"}],\"optimized_query\":null}\n\
         Rules:\n\
         1. Index names must start with `idx_opt_` (lowercase snake_case).\n\
         2. Prefer 1-3 useful indexes and do not duplicate existing ones.\n\
         3. Write `bottleneck_summary` and `rationale` in concise English."
        .to_string();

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

fn strip_fences(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(after) = trimmed.strip_prefix("```")
        && let Some(inner) = after.trim_end().strip_suffix("```")
    {
        return inner.find('\n').map_or_else(
            || inner.trim_start_matches("json").trim(),
            |nl| inner[nl + 1..].trim(),
        );
    }
    trimmed
}

fn normalize_name_and_ddl(name: &str, ddl: &str, raw: &str) -> Result<(String, String), CoreError> {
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

    let mut tokens: Vec<&str> = ddl
        .trim()
        .trim_end_matches(';')
        .split_whitespace()
        .collect();
    let pos = index_name_pos(&tokens).map_err(|e| CoreError::LlmParse {
        raw: raw.to_string(),
        message: format!("invalid DDL for '{normalized}': {e}"),
    })?;
    if pos >= tokens.len()
        || tokens[pos].eq_ignore_ascii_case("ON")
        || !tokens
            .get(pos + 1)
            .is_some_and(|t| t.eq_ignore_ascii_case("ON"))
    {
        return Err(CoreError::LlmParse {
            raw: raw.to_string(),
            message: format!("invalid DDL for '{normalized}': expected index name before ON"),
        });
    }
    tokens[pos] = &normalized;
    let normalized_ddl = format!("{};", tokens.join(" "));
    Ok((normalized, normalized_ddl))
}

/// Parse raw JSON text returned by an LLM into a normalized `AiRecommendation`.
pub fn parse_ai_response(raw: &str, provider_used: String) -> Result<AiRecommendation, CoreError> {
    let payload: RawAiPayload =
        serde_json::from_str(strip_fences(raw)).map_err(|e| CoreError::LlmParse {
            raw: raw.to_string(),
            message: format!("invalid recommendation JSON: {e}"),
        })?;

    let suggested_indexes = payload
        .suggested_indexes
        .into_iter()
        .map(|item| {
            let (name, ddl) = normalize_name_and_ddl(&item.name, &item.ddl, raw)?;
            Ok(SuggestedIndex {
                name,
                table: item.table.trim().to_string(),
                ddl,
                rationale: item.rationale.trim().to_string(),
            })
        })
        .collect::<Result<Vec<_>, CoreError>>()?;

    Ok(AiRecommendation {
        provider_used,
        bottleneck_summary: payload.bottleneck_summary.trim().to_string(),
        suggested_indexes,
        optimized_query: payload
            .optimized_query
            .map(|q| q.trim().to_string())
            .filter(|q| !q.is_empty() && !q.eq_ignore_ascii_case("null")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn build_prompts_includes_english_instruction_and_scans() {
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
        let (sys, user) = build_prompts("SELECT 1", &SchemaContext::default(), &plan);
        assert!(sys.contains("concise English"));
        assert!(user.contains("Seq Scan"));
    }

    #[test]
    fn parse_ai_response_strips_fences_and_normalizes_prefix() {
        let raw = "```json\n{\"bottleneck_summary\":\"Seq scan\",\"suggested_indexes\":[{\"name\":\"orders_status\",\"table\":\"orders\",\"ddl\":\"CREATE INDEX orders_status ON orders (status)\",\"rationale\":\"Faster lookup\"}],\"optimized_query\":null}\n```";
        let rec = parse_ai_response(raw, "ollama".into()).unwrap();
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
        assert!(matches!(
            parse_ai_response(r#"{"bottleneck_summary":"Seq scan"}"#, "openai".into()),
            Err(CoreError::LlmParse { .. })
        ));
        let empty = r#"{"bottleneck_summary":"Already indexed","suggested_indexes":[],"optimized_query":null}"#;
        assert!(
            parse_ai_response(empty, "openai".into())
                .unwrap()
                .suggested_indexes
                .is_empty()
        );
    }
}
