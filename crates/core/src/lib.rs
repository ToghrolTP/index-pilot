pub mod ai;
pub mod db;
pub mod error;
pub mod models;
pub mod report;
pub mod validator;

use error::CoreError;
use models::LlmProviderMode;
use serde::{Deserialize, Serialize};

/// Shared runtime configuration for `index-pilot-core`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreConfig {
    pub database_url: String,
    pub llm_provider: LlmProviderMode,
    pub ollama_url: String,
    pub ollama_model: String,
    pub openai_api_url: String,
    pub openai_api_key: Option<String>,
    pub openai_model: String,
    pub llm_timeout_secs: u64,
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

        let ollama_url = get_non_empty("OLLAMA_URL")
            .unwrap_or_else(|| "http://localhost:11434".to_string())
            .trim_end_matches('/')
            .to_string();
        let ollama_model =
            get_non_empty("OLLAMA_MODEL").unwrap_or_else(|| "qwen2.5-coder:7b".to_string());

        let openai_api_url = get_non_empty("OPENAI_API_URL")
            .unwrap_or_else(|| "https://api.openai.com/v1".to_string())
            .trim_end_matches('/')
            .to_string();
        let openai_api_key = get_non_empty("OPENAI_API_KEY");
        let openai_model =
            get_non_empty("OPENAI_MODEL").unwrap_or_else(|| "gpt-4o-mini".to_string());

        let llm_timeout_secs = match get_non_empty("LLM_TIMEOUT_SECS") {
            Some(raw) => raw
                .parse::<u64>()
                .map_err(|e| CoreError::Config(format!("invalid LLM_TIMEOUT_SECS '{raw}': {e}")))?,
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
}
