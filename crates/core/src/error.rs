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

impl CoreError {
    /// Returns `true` when PostgreSQL rejected user SQL/DDL due to syntax, object, or data error (`42*` / `22*`).
    pub fn is_db_query_error(&self) -> bool {
        let Self::Database(sqlx::Error::Database(db_err)) = self else {
            return false;
        };
        db_err
            .code()
            .is_some_and(|code| code.starts_with("42") || code.starts_with("22"))
    }

    /// Returns `true` when the error indicates unreachable PostgreSQL, startup/shutdown, or pool/connection exhaustion.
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
            Self::Database(sqlx::Error::Database(db_err)) => db_err.code().is_some_and(|code| {
                code.starts_with("08") || code.starts_with("57P") || code == "53300"
            }),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;
    use std::error::Error as StdError;
    use std::fmt;
    use std::io;

    use sqlx::error::{DatabaseError, ErrorKind};

    use super::*;

    #[derive(Debug)]
    struct FakeDbError {
        code: Option<&'static str>,
        message: &'static str,
    }

    impl fmt::Display for FakeDbError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(self.message)
        }
    }

    impl StdError for FakeDbError {}

    impl DatabaseError for FakeDbError {
        fn message(&self) -> &str {
            self.message
        }

        fn code(&self) -> Option<Cow<'_, str>> {
            self.code.map(Cow::Borrowed)
        }

        fn as_error(&self) -> &(dyn StdError + Send + Sync + 'static) {
            self
        }

        fn as_error_mut(&mut self) -> &mut (dyn StdError + Send + Sync + 'static) {
            self
        }

        fn into_error(self: Box<Self>) -> Box<dyn StdError + Send + Sync + 'static> {
            self
        }

        fn kind(&self) -> ErrorKind {
            ErrorKind::Other
        }
    }

    fn fake_db_error(code: Option<&'static str>, message: &'static str) -> CoreError {
        CoreError::Database(sqlx::Error::Database(Box::new(FakeDbError {
            code,
            message,
        })))
    }

    #[test]
    fn is_db_query_error_should_match_sqlstate_classes_42_and_22_only() {
        assert!(fake_db_error(Some("42601"), "syntax error at or near FROM").is_db_query_error());
        assert!(
            fake_db_error(Some("22P02"), "invalid input syntax for type integer")
                .is_db_query_error()
        );
        assert!(
            !fake_db_error(
                Some("23505"),
                "duplicate key value violates unique constraint"
            )
            .is_db_query_error()
        );
        assert!(!fake_db_error(None, "missing sqlstate").is_db_query_error());
        assert!(!CoreError::UnsafeQuery("bad".to_string()).is_db_query_error());
    }

    #[test]
    fn is_db_connectivity_error_should_match_transport_and_pool_failures() {
        let io_err = CoreError::Database(sqlx::Error::Io(io::Error::new(
            io::ErrorKind::ConnectionRefused,
            "connection refused",
        )));
        assert!(io_err.is_db_connectivity_error());
        assert!(CoreError::Database(sqlx::Error::PoolTimedOut).is_db_connectivity_error());
        assert!(CoreError::Database(sqlx::Error::PoolClosed).is_db_connectivity_error());
        assert!(
            CoreError::Database(sqlx::Error::Protocol("bad packet".to_string()))
                .is_db_connectivity_error()
        );
        assert!(
            CoreError::Database(sqlx::Error::Tls("handshake failed".into()))
                .is_db_connectivity_error()
        );
        assert!(CoreError::Database(sqlx::Error::WorkerCrashed).is_db_connectivity_error());

        assert!(!CoreError::Database(sqlx::Error::RowNotFound).is_db_connectivity_error());
        assert!(!CoreError::Config("bad cfg".to_string()).is_db_connectivity_error());
    }

    #[test]
    fn is_db_connectivity_error_should_match_pg_startup_shutdown_capacity_and_connection_sqlstates()
    {
        for (code, message) in [
            ("57P03", "the database system is starting up"),
            (
                "57P01",
                "terminating connection due to administrator command",
            ),
            ("53300", "sorry, too many clients already"),
            ("08006", "connection failure"),
        ] {
            assert!(
                fake_db_error(Some(code), message).is_db_connectivity_error(),
                "expected SQLSTATE {code} to be treated as DB connectivity error"
            );
        }

        for (code, message) in [
            (Some("42601"), "syntax error at or near FROM"),
            (
                Some("23505"),
                "duplicate key value violates unique constraint",
            ),
            (None, "missing sqlstate"),
        ] {
            assert!(
                !fake_db_error(code, message).is_db_connectivity_error(),
                "expected SQLSTATE {code:?} not to be treated as DB connectivity error"
            );
        }
    }
}
