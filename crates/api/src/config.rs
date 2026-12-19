use axum::http::HeaderValue;
use index_pilot_core::CoreConfig;
use index_pilot_core::error::CoreError;

/// Runtime settings for the HTTP API server.
#[derive(Debug, Clone)]
pub struct ApiConfig {
    pub core: CoreConfig,
    pub host: String,
    pub port: u16,
    pub cors_origins: Vec<String>,
}

pub fn validate_cors_origin(raw: &str) -> Result<String, CoreError> {
    let origin = raw.trim().trim_end_matches('/');
    let rest = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))
        .ok_or_else(|| {
            CoreError::Config(format!(
                "CORS origin must start with http:// or https://: '{raw}'"
            ))
        })?;
    if rest.is_empty()
        || rest.contains(['/', '?', '#', '@'])
        || rest.chars().any(char::is_whitespace)
    {
        return Err(CoreError::Config(format!("invalid CORS origin: '{raw}'")));
    }
    HeaderValue::from_str(origin)
        .map_err(|e| CoreError::Config(format!("invalid CORS origin header: {e}")))?;
    Ok(origin.to_string())
}

impl ApiConfig {
    pub fn from_env() -> Result<Self, CoreError> {
        let core = CoreConfig::from_env()?;

        let host = std::env::var("API_HOST")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "127.0.0.1".to_string());

        let port = match std::env::var("API_PORT") {
            Ok(raw) if !raw.trim().is_empty() => {
                let p = raw
                    .trim()
                    .parse::<u16>()
                    .map_err(|e| CoreError::Config(format!("invalid API_PORT: {e}")))?;
                if p == 0 {
                    return Err(CoreError::Config("API_PORT must be > 0".into()));
                }
                p
            }
            _ => 8080,
        };

        let cors_origins = match std::env::var("CORS_ORIGINS") {
            Ok(raw) => {
                let list: Vec<String> = raw
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(validate_cors_origin)
                    .collect::<Result<Vec<_>, _>>()?;
                if list.is_empty() {
                    return Err(CoreError::Config("CORS_ORIGINS cannot be empty".into()));
                }
                list
            }
            Err(_) => vec!["http://localhost:5173".to_string()],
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
    use super::*;

    #[test]
    fn validates_cors_origin() {
        assert_eq!(
            validate_cors_origin("http://localhost:5173/").unwrap(),
            "http://localhost:5173"
        );
        assert!(validate_cors_origin("ftp://localhost:5173").is_err());
        assert!(validate_cors_origin("http://localhost:5173/path").is_err());
    }
}
