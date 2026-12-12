use thiserror::Error;

#[derive(Debug, Error)]
pub enum NovaError {
    #[error("configuration error: {0}")]
    Config(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("TOML parse error: {0}")]
    Toml(#[from] toml::de::Error),

    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("provider error ({provider}): {message}")]
    Provider { provider: String, message: String },

    #[error("sandbox policy denied: {0}")]
    SandboxDenied(String),

    #[error("approval required: {0}")]
    ApprovalRequired(String),

    #[error("tool error ({tool}): {message}")]
    Tool { tool: String, message: String },

    #[error("channel error ({channel}): {message}")]
    Channel { channel: String, message: String },

    #[error("validation error: {0}")]
    Validation(String),
}

pub type Result<T> = std::result::Result<T, NovaError>;
