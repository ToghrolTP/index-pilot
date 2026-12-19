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

impl CoreError {
    /// True when PostgreSQL rejected the query/DDL itself (syntax or data error: 42* / 22*).
    pub fn is_db_query_error(&self) -> bool {
        matches!(
            self,
            Self::Database(sqlx::Error::Database(err))
                if err.code().is_some_and(|c| c.starts_with("42") || c.starts_with("22"))
        )
    }

    /// True when PostgreSQL is unreachable, starting up, or out of connections.
    pub fn is_db_connectivity_error(&self) -> bool {
        match self {
            Self::Database(
                sqlx::Error::Io(_)
                | sqlx::Error::PoolTimedOut
                | sqlx::Error::PoolClosed
                | sqlx::Error::Tls(_)
                | sqlx::Error::Protocol(_)
                | sqlx::Error::WorkerCrashed,
            ) => true,
            Self::Database(sqlx::Error::Database(err)) => err
                .code()
                .is_some_and(|c| c.starts_with("08") || c.starts_with("57P") || c == "53300"),
            _ => false,
        }
    }
}
