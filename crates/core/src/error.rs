use thiserror::Error;

/// Domain errors returned by `index-pilot-core` operations.
#[derive(Debug, Error)]
pub enum CoreError {
    /// A query failed static read-only validation.
    #[error("unsafe or non-SELECT query rejected: {0}")]
    UnsafeQuery(String),

    /// An optimizer index DDL statement failed safety validation.
    #[error("invalid optimizer index DDL: {0}")]
    InvalidIndexDdl(String),

    /// PostgreSQL driver or connection error.
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),

    /// Query execution or EXPLAIN JSON parsing failure.
    #[error("query execution error: {0}")]
    QueryExecution(String),

    /// Neither Ollama nor cloud fallback LLM could serve the request.
    #[error("LLM unavailable: {details}")]
    LlmUnavailable { details: String },

    /// The LLM responded, but JSON parsing or schema validation failed.
    #[error("failed to parse LLM response: {message}")]
    LlmParse { raw: String, message: String },

    /// Invalid or missing runtime configuration.
    #[error("configuration error: {0}")]
    Config(String),

    /// Filesystem I/O failure.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}
