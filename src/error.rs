use thiserror::Error;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("bucket `{0}` not found")]
    NoBucket(String),

    #[error("object `{0}` not found")]
    NoObject(String),

    // object is in archive and hasn't been restored yet
    #[error("object `{0}` is archived, run `restore` first")]
    Archived(String),

    #[error("object `{0}` already exists")]
    Exists(String),

    #[error("bad tier name `{0}`")]
    BadTier(String),

    #[error("config error: {0}")]
    Config(String),

    #[error(transparent)]
    Io(#[from] std::io::Error),

    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, StoreError>;
