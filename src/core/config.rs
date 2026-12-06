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

pub fn backups() -> Result<PathBuf, DotError> {
    Ok(root()?.join("backups"))
}

pub fn backup_enabled() -> Result<bool, DotError> {
    let path = root()?.join("config.toml");
    if !path.exists() {
        return Ok(true);
    }
    #[derive(serde::Deserialize)]
    struct Settings {
        #[serde(default = "default_backup")]
        backup: bool,
    }
    fn default_backup() -> bool {
        true
    }
    let settings: Settings = toml::from_str(&std::fs::read_to_string(path)?)?;
    Ok(settings.backup)
}

pub fn initialize_at(root: &std::path::Path) -> Result<(), DotError> {
    std::fs::create_dir_all(root.join("files"))?;
    std::fs::create_dir_all(root.join("backups"))?;
    let manifest = root.join("manifest.toml");
    if !manifest.exists() {
        std::fs::write(
            &manifest,
            toml::to_string_pretty(&crate::core::store::Manifest { entry: Vec::new() })?,
        )?;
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
