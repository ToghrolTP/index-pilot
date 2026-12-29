pub mod ai;
pub mod db;
pub mod error;
pub mod models;
pub mod report;
pub mod validator;

use error::CoreError;
use models::LlmProviderMode;

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_string())
}

fn http_url(var: &str, raw: &str) -> Result<String, CoreError> {
    let url = raw.trim().trim_end_matches('/');
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
        .ok_or_else(|| CoreError::Config(format!("{var} must start with http:// or https://")))?;
    let host = rest.split('/').next().unwrap_or("");
    if host.is_empty() || host.chars().any(char::is_whitespace) {
        return Err(CoreError::Config(format!("{var} must have a valid host")));
    }
    Ok(url.to_string())
}

/// Shared runtime settings loaded from `.env` and environment variables.
/// Intentionally omits `Debug`/`Serialize` so DB passwords and API keys aren't printed.
#[derive(Clone, PartialEq, Eq)]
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

impl Default for CoreConfig {
    fn default() -> Self {
        Self {
            database_url: "postgres://postgres:postgres@localhost:5432/index_pilot".into(),
            llm_provider: LlmProviderMode::Ollama,
            ollama_url: "http://localhost:11434".into(),
            ollama_model: "qwen2.5-coder:7b".into(),
            openai_api_url: "https://api.openai.com/v1".into(),
            openai_api_key: None,
            openai_model: "gpt-4o-mini".into(),
            llm_timeout_secs: 60,
        }
    }
}

impl CoreConfig {
    /// Load settings from `.env` (if present) and process environment variables.
    pub fn from_env() -> Result<Self, CoreError> {
        let _ = dotenvy::dotenv();
        let d = Self::default();

        let provider = env_or("LLM_PROVIDER", d.llm_provider.as_str());
        let llm_provider = LlmProviderMode::parse(&provider).ok_or_else(|| {
            CoreError::Config(format!(
                "unsupported LLM_PROVIDER '{provider}' (expected ollama or openai)"
            ))
        })?;

        let llm_timeout_secs = env_or("LLM_TIMEOUT_SECS", "60")
            .parse::<u64>()
            .map_err(|e| CoreError::Config(format!("invalid LLM_TIMEOUT_SECS: {e}")))?;
        if llm_timeout_secs == 0 {
            return Err(CoreError::Config(
                "LLM_TIMEOUT_SECS must be greater than 0".into(),
            ));
        }

        let openai_api_key = std::env::var("OPENAI_API_KEY")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());

        Ok(Self {
            database_url: env_or("DATABASE_URL", &d.database_url),
            llm_provider,
            ollama_url: http_url("OLLAMA_URL", &env_or("OLLAMA_URL", &d.ollama_url))?,
            ollama_model: env_or("OLLAMA_MODEL", &d.ollama_model),
            openai_api_url: http_url(
                "OPENAI_API_URL",
                &env_or("OPENAI_API_URL", &d.openai_api_url),
            )?,
            openai_api_key,
            openai_model: env_or("OPENAI_MODEL", &d.openai_model),
            llm_timeout_secs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_url_accepts_valid_and_rejects_bad_scheme() {
        assert_eq!(
            http_url("OLLAMA_URL", "http://localhost:11434/").unwrap(),
            "http://localhost:11434"
        );
        assert!(http_url("OLLAMA_URL", "ftp://example.com").is_err());
        assert!(http_url("OLLAMA_URL", "http://").is_err());
    }
}
