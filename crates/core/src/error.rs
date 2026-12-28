use thiserror::Error;

/// Errors returned by `index-pilot-core`.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("unsafe or non-SELECT query rejected: {0}")]
    UnsafeQuery(String),

    #[error("invalid optimizer index DDL: {0}")]
    InvalidIndexDdl(String),

    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("query execution error: {0}")]
    QueryExecution(String),

    #[error("LLM unavailable: {details}")]
    LlmUnavailable { details: String },

    #[error("failed to parse LLM response: {message}")]
    LlmParse { raw: String, message: String },

    #[error("configuration error: {0}")]
    Config(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}
