pub mod ai;
pub mod db;
pub mod error;
pub mod models;
pub mod report;
pub mod validator;

use std::fmt;

use error::CoreError;
use models::LlmProviderMode;
use serde::{Deserialize, Serialize};

fn validate_http_url(var_name: &str, raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim().trim_end_matches('/');
    let rest = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
        .ok_or_else(|| {
            CoreError::Config(format!(
                "{var_name} must start with http:// or https:// (got '{raw}')"
            ))
        })?;
    let host = rest.split('/').next().unwrap_or("");
    if host.is_empty() || host.chars().any(char::is_whitespace) {
        return Err(CoreError::Config(format!(
            "{var_name} must include a valid host (got '{raw}')"
        )));
    }
    Ok(trimmed.to_string())
}

fn redact_database_url(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_string();
    };
    let authority_end = rest.find(['/', '?']).unwrap_or(rest.len());
    let (authority, suffix) = rest.split_at(authority_end);
    let Some((userinfo, host)) = authority.rsplit_once('@') else {
        return url.to_string();
    };
    if let Some((user, _pass)) = userinfo.split_once(':') {
        format!("{scheme}://{user}:[REDACTED]@{host}{suffix}")
    } else {
        url.to_string()
    }
}

/// Shared runtime configuration for `index-pilot-core`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreConfig {
    pub database_url: String,
    pub llm_provider: LlmProviderMode,
    pub ollama_url: String,
    pub ollama_model: String,
    pub openai_api_url: String,
    #[serde(default, skip_serializing)]
    pub openai_api_key: Option<String>,
    pub openai_model: String,
    pub llm_timeout_secs: u64,
}

impl fmt::Debug for CoreConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CoreConfig")
            .field("database_url", &redact_database_url(&self.database_url))
            .field("llm_provider", &self.llm_provider)
            .field("ollama_url", &self.ollama_url)
            .field("ollama_model", &self.ollama_model)
            .field("openai_api_url", &self.openai_api_url)
            .field(
                "openai_api_key",
                &self.openai_api_key.as_ref().map(|_| "[REDACTED]"),
            )
            .field("openai_model", &self.openai_model)
            .field("llm_timeout_secs", &self.llm_timeout_secs)
            .finish()
    }
}

impl CoreConfig {
    /// Load configuration from `.env` (if present) and process environment variables.
    pub fn from_env() -> Result<Self, CoreError> {
        let _ = dotenvy::dotenv();
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    /// Parse configuration from an arbitrary key lookup function (pure, testable).
    pub fn from_lookup<F>(lookup: F) -> Result<Self, CoreError>
    where
        F: Fn(&str) -> Option<String>,
    {
        let get_non_empty = |key: &str| {
            lookup(key)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };

        let database_url = get_non_empty("DATABASE_URL").unwrap_or_else(|| {
            "postgres://postgres:postgres@localhost:5432/index_pilot".to_string()
        });

        let llm_provider = match get_non_empty("LLM_PROVIDER") {
            Some(raw) => LlmProviderMode::parse(&raw).ok_or_else(|| {
                CoreError::Config(format!(
                    "unsupported LLM_PROVIDER '{raw}' (expected auto, ollama, or openai)"
                ))
            })?,
            None => LlmProviderMode::Auto,
        };

        let ollama_url = match lookup("OLLAMA_URL") {
            Some(raw) if !raw.trim().is_empty() => validate_http_url("OLLAMA_URL", &raw)?,
            _ => "http://localhost:11434".to_string(),
        };
        let ollama_model =
            get_non_empty("OLLAMA_MODEL").unwrap_or_else(|| "qwen2.5-coder:7b".to_string());

        let openai_api_url = match lookup("OPENAI_API_URL") {
            Some(raw) if !raw.trim().is_empty() => validate_http_url("OPENAI_API_URL", &raw)?,
            _ => "https://api.openai.com/v1".to_string(),
        };
        let openai_api_key = get_non_empty("OPENAI_API_KEY");
        let openai_model =
            get_non_empty("OPENAI_MODEL").unwrap_or_else(|| "gpt-4o-mini".to_string());

        let llm_timeout_secs = match get_non_empty("LLM_TIMEOUT_SECS") {
            Some(raw) => {
                let secs = raw.parse::<u64>().map_err(|e| {
                    CoreError::Config(format!("invalid LLM_TIMEOUT_SECS '{raw}': {e}"))
                })?;
                if secs == 0 {
                    return Err(CoreError::Config(
                        "LLM_TIMEOUT_SECS must be greater than 0".to_string(),
                    ));
                }
                secs
            }
            None => 60,
        };

        Ok(Self {
            database_url,
            llm_provider,
            ollama_url,
            ollama_model,
            openai_api_url,
            openai_api_key,
            openai_model,
            llm_timeout_secs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn config_from_lookup_should_apply_sensible_defaults() {
        let env: HashMap<&str, &str> = HashMap::new();
        let cfg = CoreConfig::from_lookup(|k| env.get(k).map(|v| (*v).to_string()))
            .expect("default config");
        assert_eq!(
            cfg.database_url,
            "postgres://postgres:postgres@localhost:5432/index_pilot"
        );
        assert_eq!(cfg.llm_provider, LlmProviderMode::Auto);
        assert_eq!(cfg.ollama_url, "http://localhost:11434");
        assert_eq!(cfg.ollama_model, "qwen2.5-coder:7b");
        assert_eq!(cfg.openai_api_url, "https://api.openai.com/v1");
        assert_eq!(cfg.openai_api_key, None);
        assert_eq!(cfg.openai_model, "gpt-4o-mini");
        assert_eq!(cfg.llm_timeout_secs, 60);
    }

    #[test]
    fn config_from_lookup_should_reject_unknown_provider() {
        let env = HashMap::from([("LLM_PROVIDER", "invalid_provider")]);
        let err = CoreConfig::from_lookup(|k| env.get(k).map(|v| (*v).to_string()))
            .expect_err("invalid provider must fail");
        assert!(matches!(err, CoreError::Config(_)));
    }

    #[test]
    fn config_from_lookup_should_treat_blank_openai_key_as_none() {
        let env = HashMap::from([("OPENAI_API_KEY", "   "), ("LLM_TIMEOUT_SECS", "45")]);
        let cfg = CoreConfig::from_lookup(|k| env.get(k).map(|v| (*v).to_string()))
            .expect("valid config");
        assert_eq!(cfg.openai_api_key, None);
        assert_eq!(cfg.llm_timeout_secs, 45);
    }

    #[test]
    fn config_from_lookup_should_reject_zero_timeout_and_malformed_urls() {
        let zero_env = HashMap::from([("LLM_TIMEOUT_SECS", "0")]);
        assert!(matches!(
            CoreConfig::from_lookup(|k| zero_env.get(k).map(|v| (*v).to_string())),
            Err(CoreError::Config(_))
        ));

        for bad_url in ["/", "http://", "https://   ", "ftp://example.com"] {
            let env = HashMap::from([("OLLAMA_URL", bad_url)]);
            assert!(
                matches!(
                    CoreConfig::from_lookup(|k| env.get(k).map(|v| (*v).to_string())),
                    Err(CoreError::Config(_))
                ),
                "expected Config error for OLLAMA_URL={bad_url}"
            );
        }
    }

    #[test]
    fn config_debug_and_serialize_should_redact_secrets() {
        let env = HashMap::from([
            (
                "DATABASE_URL",
                "postgres://alice:super_secret_pw@db.internal:5432/index_pilot",
            ),
            ("OPENAI_API_KEY", "sk-live-secret-12345"),
        ]);
        let cfg = CoreConfig::from_lookup(|k| env.get(k).map(|v| (*v).to_string()))
            .expect("valid config");

        let dbg_out = format!("{cfg:?}");
        assert!(!dbg_out.contains("super_secret_pw"));
        assert!(!dbg_out.contains("sk-live-secret-12345"));
        assert!(dbg_out.contains("alice:[REDACTED]@db.internal"));
        assert!(dbg_out.contains("[REDACTED]"));

        let json_out = serde_json::to_string(&cfg).expect("serialize");
        assert!(!json_out.contains("sk-live-secret-12345"));
        assert!(!json_out.contains("openai_api_key"));
    }
}
