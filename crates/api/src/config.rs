use std::fmt;

use axum::http::HeaderValue;
use index_pilot_core::CoreConfig;
use index_pilot_core::error::CoreError;

/// Runtime HTTP and core configuration for `index-pilot-api`.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiConfig {
    pub core: CoreConfig,
    pub host: String,
    pub port: u16,
    pub cors_origins: Vec<String>,
}

impl fmt::Debug for ApiConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ApiConfig")
            .field("core", &self.core)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("cors_origins", &self.cors_origins)
            .finish()
    }
}

/// Validate and normalize a single `<scheme>://<host>[:<port>]` CORS origin.
pub fn validate_cors_origin(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim().trim_end_matches('/');
    let rest = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
        .ok_or_else(|| {
            CoreError::Config(format!(
                "CORS_ORIGINS entry must start with http:// or https:// (got '{raw}')"
            ))
        })?;

    if rest.is_empty()
        || rest.starts_with(':')
        || rest.contains(['/', '?', '#', '@'])
        || rest.chars().any(char::is_whitespace)
    {
        return Err(CoreError::Config(format!(
            "CORS_ORIGINS entry must be an origin without path or query (got '{raw}')"
        )));
    }

    HeaderValue::from_str(trimmed).map_err(|e| {
        CoreError::Config(format!(
            "CORS_ORIGINS entry '{raw}' is not a valid header value: {e}"
        ))
    })?;

    Ok(trimmed.to_string())
}

impl ApiConfig {
    /// Load API and core configuration from `.env` (if present) and environment variables.
    pub fn from_env() -> Result<Self, CoreError> {
        let _ = dotenvy::dotenv();
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    /// Parse API configuration from an arbitrary lookup closure (pure, testable).
    pub fn from_lookup<F>(lookup: F) -> Result<Self, CoreError>
    where
        F: Fn(&str) -> Option<String>,
    {
        let core = CoreConfig::from_lookup(&lookup)?;

        let get_non_empty = |key: &str| {
            lookup(key)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };

        let host = match lookup("API_HOST") {
            Some(raw) if raw.trim().is_empty() => {
                return Err(CoreError::Config("API_HOST cannot be blank".to_string()));
            }
            Some(raw) => {
                let h = raw.trim().to_string();
                if h.chars().any(char::is_whitespace) {
                    return Err(CoreError::Config(format!(
                        "API_HOST must not contain whitespace (got '{raw}')"
                    )));
                }
                h
            }
            None => "127.0.0.1".to_string(),
        };

        let port = match get_non_empty("API_PORT") {
            Some(raw) => {
                let p = raw
                    .parse::<u16>()
                    .map_err(|e| CoreError::Config(format!("invalid API_PORT '{raw}': {e}")))?;
                if p == 0 {
                    return Err(CoreError::Config(
                        "API_PORT must be between 1 and 65535".to_string(),
                    ));
                }
                p
            }
            None => 8080,
        };

        let cors_origins = match lookup("CORS_ORIGINS") {
            Some(raw) => {
                let origins: Vec<String> = raw
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(validate_cors_origin)
                    .collect::<Result<Vec<_>, _>>()?;
                if origins.is_empty() {
                    return Err(CoreError::Config(
                        "CORS_ORIGINS must contain at least one origin".to_string(),
                    ));
                }
                origins
            }
            None => vec!["http://localhost:5173".to_string()],
        };

        Ok(Self {
            core,
            host,
            port,
            cors_origins,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn api_config_should_apply_defaults() {
        let env: HashMap<&str, &str> = HashMap::new();
        let cfg = ApiConfig::from_lookup(|k| env.get(k).map(|v| (*v).to_string()))
            .expect("default api config");
        assert_eq!(cfg.host, "127.0.0.1");
        assert_eq!(cfg.port, 8080);
        assert_eq!(cfg.cors_origins, vec!["http://localhost:5173".to_string()]);
    }

    #[test]
    fn api_config_should_parse_custom_values_and_trim_trailing_slashes_on_cors() {
        let env = HashMap::from([
            ("API_HOST", " 0.0.0.0 "),
            ("API_PORT", "9090"),
            (
                "CORS_ORIGINS",
                "http://localhost:5173/, https://pilot.example.com",
            ),
        ]);
        let cfg = ApiConfig::from_lookup(|k| env.get(k).map(|v| (*v).to_string()))
            .expect("custom api config");
        assert_eq!(cfg.host, "0.0.0.0");
        assert_eq!(cfg.port, 9090);
        assert_eq!(
            cfg.cors_origins,
            vec![
                "http://localhost:5173".to_string(),
                "https://pilot.example.com".to_string(),
            ]
        );
    }

    #[test]
    fn api_config_should_reject_invalid_host_port_and_cors_origins() {
        for (key, bad_val) in [
            ("API_HOST", "   "),
            ("API_HOST", "bad host"),
            ("API_PORT", "0"),
            ("API_PORT", "abc"),
            ("API_PORT", "70000"),
            ("CORS_ORIGINS", ""),
            ("CORS_ORIGINS", " , "),
            ("CORS_ORIGINS", "/"),
            ("CORS_ORIGINS", "ftp://localhost:5173"),
            ("CORS_ORIGINS", "http://localhost:5173/app"),
            ("CORS_ORIGINS", "http://localhost:5173?foo=bar"),
            ("CORS_ORIGINS", "http://:5173"),
        ] {
            let env = HashMap::from([(key, bad_val)]);
            assert!(
                matches!(
                    ApiConfig::from_lookup(|k| env.get(k).map(|v| (*v).to_string())),
                    Err(CoreError::Config(_))
                ),
                "expected Config error for {key}={bad_val}"
            );
        }
    }

    #[test]
    fn api_config_debug_should_redact_core_secrets() {
        let env = HashMap::from([
            (
                "DATABASE_URL",
                "postgres://bob:very_secret_pw@db.internal:5432/index_pilot",
            ),
            ("OPENAI_API_KEY", "sk-secret-key-999"),
        ]);
        let cfg = ApiConfig::from_lookup(|k| env.get(k).map(|v| (*v).to_string()))
            .expect("valid api config");
        let dbg_out = format!("{cfg:?}");
        assert!(!dbg_out.contains("very_secret_pw"));
        assert!(!dbg_out.contains("sk-secret-key-999"));
        assert!(dbg_out.contains("bob:[REDACTED]@db.internal"));
        assert!(dbg_out.contains("[REDACTED]"));
    }
}
