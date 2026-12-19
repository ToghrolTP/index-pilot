use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use index_pilot_core::error::CoreError;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ErrorEnvelope {
    pub error: ErrorDetail,
}

#[derive(Debug, Clone, Serialize)]
pub struct ErrorDetail {
    pub code: &'static str,
    pub message: String,
}

/// API error type converted into a uniform `{ "error": { "code", "message" } }` JSON response.
#[derive(Debug)]
pub enum ApiError {
    Core(CoreError),
    Busy(&'static str),
}

impl From<CoreError> for ApiError {
    fn from(err: CoreError) -> Self {
        Self::Core(err)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message) = match self {
            Self::Busy(msg) => (
                StatusCode::CONFLICT,
                "operation_in_progress",
                msg.to_string(),
            ),
            Self::Core(err) => {
                let is_query = err.is_db_query_error();
                let is_conn = err.is_db_connectivity_error();
                match err {
                    CoreError::UnsafeQuery(_) => {
                        (StatusCode::BAD_REQUEST, "unsafe_query", err.to_string())
                    }
                    CoreError::InvalidIndexDdl(_) => (
                        StatusCode::BAD_REQUEST,
                        "invalid_index_ddl",
                        err.to_string(),
                    ),
                    CoreError::Database(_) if is_query => {
                        (StatusCode::BAD_REQUEST, "sql_error", err.to_string())
                    }
                    CoreError::Database(_) if is_conn => (
                        StatusCode::SERVICE_UNAVAILABLE,
                        "database_unavailable",
                        "PostgreSQL is currently unavailable".to_string(),
                    ),
                    CoreError::Database(_) => (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "database_error",
                        "Database operation failed".to_string(),
                    ),
                    CoreError::LlmUnavailable { .. } => (
                        StatusCode::SERVICE_UNAVAILABLE,
                        "llm_unavailable",
                        err.to_string(),
                    ),
                    CoreError::LlmParse { message, .. } => {
                        (StatusCode::BAD_GATEWAY, "llm_parse_error", message)
                    }
                    other => (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "internal_error",
                        other.to_string(),
                    ),
                }
            }
        };

        (
            status,
            Json(ErrorEnvelope {
                error: ErrorDetail { code, message },
            }),
        )
            .into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_errors_to_expected_status_codes() {
        let res = ApiError::Core(CoreError::UnsafeQuery("DROP".into())).into_response();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);

        let busy = ApiError::Busy("busy").into_response();
        assert_eq!(busy.status(), StatusCode::CONFLICT);
    }
}
