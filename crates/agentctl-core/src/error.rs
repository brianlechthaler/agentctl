use thiserror::Error;

pub type Result<T> = std::result::Result<T, AgentCtlError>;

#[derive(Debug, Error)]
pub enum AgentCtlError {
    #[error("not found: {0}")]
    NotFound(String),

    #[error("validation error: {0}")]
    Validation(String),

    #[error("provider error: {0}")]
    Provider(String),

    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("{0}")]
    Other(String),
}

impl From<anyhow::Error> for AgentCtlError {
    fn from(value: anyhow::Error) -> Self {
        Self::Other(value.to_string())
    }
}
