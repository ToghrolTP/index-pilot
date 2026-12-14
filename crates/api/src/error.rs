use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{FromRequest, Request};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use index_pilot_core::error::CoreError;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Uniform JSON error wrapper returned for every failed HTTP request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorEnvelope {
    pub error: ErrorDetail,
}

/// Machine-readable error code and human-facing summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorDetail {
    pub code: String,
    pub message: String,
}

/// Domain and HTTP extractor error type mapped into `ErrorEnvelope`.
#[derive(Debug)]
pub enum ApiError {
    Core(CoreError),
    Busy(String),
    BadRequest {
        status: StatusCode,
        code: &'static str,
        message: String,
    },
}

impl ApiError {
    /// Construct a `409 Conflict` error when a single-flight DB mutation lock is already held.
    pub fn busy(message: impl Into<String>) -> Self {
        Self::Busy(message.into())
    }
}

impl From<CoreError> for ApiError {
    fn from(err: CoreError) -> Self {
        Self::Core(err)
    }
}

pub(crate) fn map_database_error(
    is_query: bool,
    is_connectivity: bool,
    detail: String,
) -> (StatusCode, &'static str, String) {
    if is_query {
        tracing::debug!(error = %detail, "PostgreSQL rejected SQL/DDL query");
        (StatusCode::BAD_REQUEST, "sql_error", detail)
    } else if is_connectivity {
        tracing::warn!(error = %detail, "PostgreSQL unavailable during request");
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "database_unavailable",
            "PostgreSQL is currently unavailable".to_string(),
        )
    } else {
        tracing::error!(error = %detail, "unexpected PostgreSQL failure");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "database_error",
            "Database operation failed".to_string(),
        )
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message) = match self {
            Self::Core(err) => {
                let is_query = err.is_db_query_error();
                let is_connectivity = err.is_db_connectivity_error();
                match err {
                    CoreError::UnsafeQuery(_) => {
                        (StatusCode::BAD_REQUEST, "unsafe_query", err.to_string())
                    }
                    CoreError::InvalidIndexDdl(_) => (
                        StatusCode::BAD_REQUEST,
                        "invalid_index_ddl",
                        err.to_string(),
                    ),
                    CoreError::Database(_) => {
                        map_database_error(is_query, is_connectivity, err.to_string())
                    }
                    CoreError::LlmUnavailable { .. } => {
                        let msg = err.to_string();
                        tracing::warn!(error = %msg, "LLM backend unavailable");
                        (StatusCode::SERVICE_UNAVAILABLE, "llm_unavailable", msg)
                    }
                    CoreError::LlmParse { raw, message } => {
                        tracing::warn!(%raw, %message, "failed to parse LLM JSON response");
                        (StatusCode::BAD_GATEWAY, "llm_parse_error", message)
                    }
                    other @ (CoreError::QueryExecution(_)
                    | CoreError::Config(_)
                    | CoreError::Io(_)) => {
                        let msg = other.to_string();
                        tracing::error!(error = %msg, "internal core error");
                        (StatusCode::INTERNAL_SERVER_ERROR, "internal_error", msg)
                    }
                }
            }
            Self::Busy(message) => (StatusCode::CONFLICT, "operation_in_progress", message),
            Self::BadRequest {
                status,
                code,
                message,
            } => (status, code, message),
        };

        (
            status,
            Json(ErrorEnvelope {
                error: ErrorDetail {
                    code: code.to_string(),
                    message,
                },
            }),
        )
            .into_response()
    }
}

/// Custom JSON extractor that wraps Axum rejections into `ApiError` (`ErrorEnvelope`).
pub struct ApiJson<T>(pub T);

impl<T, S> FromRequest<S> for ApiJson<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        Json::<T>::from_request(req, state)
            .await
            .map(|Json(value)| Self(value))
            .map_err(ApiError::from)
    }
}

impl From<JsonRejection> for ApiError {
    fn from(rejection: JsonRejection) -> Self {
        match rejection {
            JsonRejection::MissingJsonContentType(err) => Self::BadRequest {
                status: StatusCode::UNSUPPORTED_MEDIA_TYPE,
                code: "unsupported_media_type",
                message: err.body_text(),
            },
            JsonRejection::BytesRejection(err) => {
                let message = err.body_text();
                let status = err.into_response().status();
                if status == StatusCode::PAYLOAD_TOO_LARGE {
                    Self::BadRequest {
                        status: StatusCode::PAYLOAD_TOO_LARGE,
                        code: "payload_too_large",
                        message,
                    }
                } else {
                    Self::BadRequest {
                        status: StatusCode::BAD_REQUEST,
                        code: "invalid_json",
                        message,
                    }
                }
            }
            JsonRejection::JsonSyntaxError(err) => Self::BadRequest {
                status: StatusCode::BAD_REQUEST,
                code: "invalid_json",
                message: err.body_text(),
            },
            JsonRejection::JsonDataError(err) => Self::BadRequest {
                status: StatusCode::BAD_REQUEST,
                code: "invalid_json",
                message: err.body_text(),
            },
            other => Self::BadRequest {
                status: StatusCode::BAD_REQUEST,
                code: "invalid_json",
                message: other.body_text(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use axum::body::to_bytes;
    use serde_json::Value;

    use super::*;

    async fn decode_response(err: ApiError) -> (StatusCode, Value) {
        let res = err.into_response();
        let status = res.status();
        let bytes = to_bytes(res.into_body(), 64 * 1024)
            .await
            .expect("body bytes");
        let json: Value = serde_json::from_slice(&bytes).expect("valid json error envelope");
        (status, json)
    }

    #[tokio::test]
    async fn api_error_should_map_core_and_busy_variants_to_uniform_json_envelope() {
        let cases: Vec<(ApiError, StatusCode, &str)> = vec![
            (
                ApiError::from(CoreError::UnsafeQuery("DROP blocked".to_string())),
                StatusCode::BAD_REQUEST,
                "unsafe_query",
            ),
            (
                ApiError::from(CoreError::InvalidIndexDdl("bad idx".to_string())),
                StatusCode::BAD_REQUEST,
                "invalid_index_ddl",
            ),
            (
                ApiError::from(CoreError::LlmUnavailable {
                    details: "ollama down".to_string(),
                }),
                StatusCode::SERVICE_UNAVAILABLE,
                "llm_unavailable",
            ),
            (
                ApiError::from(CoreError::QueryExecution("bad explain".to_string())),
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
            ),
            (
                ApiError::from(CoreError::Config("bad port".to_string())),
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
            ),
            (
                ApiError::from(CoreError::Io(io::Error::other("disk full"))),
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
            ),
            (
                ApiError::busy("mutation already active"),
                StatusCode::CONFLICT,
                "operation_in_progress",
            ),
        ];

        for (err, expected_status, expected_code) in cases {
            let (status, body) = decode_response(err).await;
            assert_eq!(status, expected_status);
            assert_eq!(body["error"]["code"], expected_code);
            assert!(
                body["error"]["message"]
                    .as_str()
                    .is_some_and(|m| !m.is_empty())
            );
        }
    }

    #[tokio::test]
    async fn api_error_should_map_llm_parse_to_502_and_omit_raw_payload() {
        let (status, body) = decode_response(ApiError::from(CoreError::LlmParse {
            raw: "SECRET_RAW_MODEL_DUMP".to_string(),
            message: "expected JSON object".to_string(),
        }))
        .await;

        assert_eq!(status, StatusCode::BAD_GATEWAY);
        assert_eq!(body["error"]["code"], "llm_parse_error");
        let serialized = body.to_string();
        assert!(!serialized.contains("SECRET_RAW_MODEL_DUMP"));
        assert!(serialized.contains("expected JSON object"));
    }

    #[test]
    fn map_database_error_should_classify_query_connectivity_and_other_branches() {
        let (s1, c1, m1) = map_database_error(true, false, "syntax error near SELECT".to_string());
        assert_eq!((s1, c1), (StatusCode::BAD_REQUEST, "sql_error"));
        assert!(m1.contains("syntax error"));

        let (s2, c2, m2) = map_database_error(false, true, "internal pg socket error".to_string());
        assert_eq!(
            (s2, c2),
            (StatusCode::SERVICE_UNAVAILABLE, "database_unavailable")
        );
        assert!(!m2.contains("socket"));

        let (s3, c3, m3) = map_database_error(false, false, "unexpected row decode".to_string());
        assert_eq!(
            (s3, c3),
            (StatusCode::INTERNAL_SERVER_ERROR, "database_error")
        );
        assert!(!m3.contains("decode"));
    }

    #[tokio::test]
    async fn api_json_should_extract_valid_payload_and_wrap_rejections_into_envelope() {
        use axum::body::Body;
        use axum::http::header;
        use serde::Deserialize;

        #[derive(Debug, Deserialize, PartialEq, Eq)]
        struct Payload {
            count: u32,
        }

        let valid_req = Request::builder()
            .method("POST")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(r#"{"count":42}"#))
            .expect("valid request");
        let extracted = ApiJson::<Payload>::from_request(valid_req, &())
            .await
            .expect("valid json payload");
        assert_eq!(extracted.0, Payload { count: 42 });

        let missing_ct_req = Request::builder()
            .method("POST")
            .body(Body::from(r#"{"count":42}"#))
            .expect("missing content-type request");
        let Err(err) = ApiJson::<Payload>::from_request(missing_ct_req, &()).await else {
            panic!("missing content-type should fail");
        };
        let (status, body) = decode_response(err).await;
        assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
        assert_eq!(body["error"]["code"], "unsupported_media_type");

        let bad_syntax_req = Request::builder()
            .method("POST")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from("{bad json"))
            .expect("bad json request");
        let Err(err) = ApiJson::<Payload>::from_request(bad_syntax_req, &()).await else {
            panic!("invalid json syntax should fail");
        };
        let (status, body) = decode_response(err).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["error"]["code"], "invalid_json");

        let bad_data_req = Request::builder()
            .method("POST")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(r#"{"count":"nope"}"#))
            .expect("bad json data request");
        let Err(err) = ApiJson::<Payload>::from_request(bad_data_req, &()).await else {
            panic!("invalid json data should fail");
        };
        let (status, body) = decode_response(err).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["error"]["code"], "invalid_json");
    }
}
