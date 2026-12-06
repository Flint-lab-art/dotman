use std::path::PathBuf;

use crate::core::error::DotError;

pub fn root() -> Result<PathBuf, DotError> {
    if let Some(path) = std::env::var_os("DOTMAN_HOME") {
        return Ok(PathBuf::from(path));
    }
    Ok(dirs::config_dir()
        .ok_or_else(|| DotError::Message("cannot determine config directory".into()))?
        .join("dotman"))
}

pub fn manifest() -> Result<PathBuf, DotError> {
    Ok(root()?.join("manifest.toml"))
}

pub fn files() -> Result<PathBuf, DotError> {
    Ok(root()?.join("files"))
}

pub fn backups() -> Result<PathBuf, DotError> {
    Ok(root()?.join("backups"))
}

pub fn initialize() -> Result<(), DotError> {
    std::fs::create_dir_all(files()?)?;
    std::fs::create_dir_all(backups()?)?;
    let manifest = manifest()?;
    if !manifest.exists() {
        crate::core::store::save(&crate::core::store::Manifest { entry: Vec::new() })?;
    }
    Ok(())
}

pub fn expand(path: &str) -> Result<PathBuf, DotError> {
    if path == "~" {
        return dirs::home_dir()
            .ok_or_else(|| DotError::Message("cannot determine home directory".into()));
    }
    if let Some(rest) = path.strip_prefix("~/") {
        return Ok(dirs::home_dir()
            .ok_or_else(|| DotError::Message("cannot determine home directory".into()))?
            .join(rest));
    }
    Ok(PathBuf::from(path))
}
