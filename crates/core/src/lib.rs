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
    let url = raw.trim().trim_end_matches('/');
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
        .ok_or_else(|| {
            CoreError::Config(format!("{var_name} must start with http:// or https://"))
        })?;
    let host = rest.split('/').next().unwrap_or("");
    if host.is_empty() || host.chars().any(char::is_whitespace) {
        return Err(CoreError::Config(format!(
            "{var_name} must have a valid host"
        )));
    }
    Ok(url.to_string())
}

fn redact_db_url(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_string();
    };
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let (authority, suffix) = rest.split_at(end);
    if let Some((userinfo, host)) = authority.rsplit_once('@')
        && let Some((user, _)) = userinfo.split_once(':')
    {
        return format!("{scheme}://{user}:***@{host}{suffix}");
    }
    url.to_string()
}

fn env_or_default(key: &str, default: &str) -> String {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_string())
}

/// Shared runtime settings loaded from `.env` and environment variables.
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

impl Default for CoreConfig {
    fn default() -> Self {
        Self {
            database_url: "postgres://postgres:postgres@localhost:5432/index_pilot".to_string(),
            llm_provider: LlmProviderMode::Auto,
            ollama_url: "http://localhost:11434".to_string(),
            ollama_model: "qwen2.5-coder:7b".to_string(),
            openai_api_url: "https://api.openai.com/v1".to_string(),
            openai_api_key: None,
            openai_model: "gpt-4o-mini".to_string(),
            llm_timeout_secs: 60,
        }
    }
}

impl fmt::Debug for CoreConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CoreConfig")
            .field("database_url", &redact_db_url(&self.database_url))
            .field("llm_provider", &self.llm_provider)
            .field("ollama_url", &self.ollama_url)
            .field("ollama_model", &self.ollama_model)
            .field("openai_api_url", &self.openai_api_url)
            .field(
                "openai_api_key",
                &self.openai_api_key.as_ref().map(|_| "***"),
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
        let defaults = Self::default();

        let provider_raw = env_or_default("LLM_PROVIDER", defaults.llm_provider.as_str());
        let llm_provider = LlmProviderMode::parse(&provider_raw).ok_or_else(|| {
            CoreError::Config(format!(
                "unsupported LLM_PROVIDER '{provider_raw}' (expected auto, ollama, or openai)"
            ))
        })?;

        let ollama_url = validate_http_url(
            "OLLAMA_URL",
            &env_or_default("OLLAMA_URL", &defaults.ollama_url),
        )?;
        let openai_api_url = validate_http_url(
            "OPENAI_API_URL",
            &env_or_default("OPENAI_API_URL", &defaults.openai_api_url),
        )?;

        let timeout_raw = env_or_default("LLM_TIMEOUT_SECS", "60");
        let llm_timeout_secs = timeout_raw
            .parse::<u64>()
            .map_err(|e| CoreError::Config(format!("invalid LLM_TIMEOUT_SECS: {e}")))?;
        if llm_timeout_secs == 0 {
            return Err(CoreError::Config(
                "LLM_TIMEOUT_SECS must be greater than 0".to_string(),
            ));
        }

        let openai_api_key = std::env::var("OPENAI_API_KEY")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());

        Ok(Self {
            database_url: env_or_default("DATABASE_URL", &defaults.database_url),
            llm_provider,
            ollama_url,
            ollama_model: env_or_default("OLLAMA_MODEL", &defaults.ollama_model),
            openai_api_url,
            openai_api_key,
            openai_model: env_or_default("OPENAI_MODEL", &defaults.openai_model),
            llm_timeout_secs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_and_json_redact_secrets() {
        let cfg = CoreConfig {
            database_url: "postgres://user:secret_pw@localhost:5432/db".to_string(),
            openai_api_key: Some("sk-secret-key".to_string()),
            ..Default::default()
        };
        let dbg = format!("{cfg:?}");
        assert!(!dbg.contains("secret_pw"));
        assert!(!dbg.contains("sk-secret-key"));
        assert!(
            !serde_json::to_string(&cfg)
                .unwrap()
                .contains("sk-secret-key")
        );
    }

    #[test]
    fn validate_http_url_rejects_bad_scheme() {
        assert!(validate_http_url("OLLAMA_URL", "http://localhost:11434/").is_ok());
        assert!(validate_http_url("OLLAMA_URL", "ftp://example.com").is_err());
        assert!(validate_http_url("OLLAMA_URL", "http://").is_err());
    }
}
