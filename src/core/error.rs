use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum DotError {
    #[error("{0}")]
    Message(String),
    #[error("entry not found: {0}")]
    EntryNotFound(String),
    #[error("invalid path: {0}")]
    InvalidPath(PathBuf),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    TomlDecode(#[from] toml::de::Error),
    #[error(transparent)]
    TomlEncode(#[from] toml::ser::Error),
}
