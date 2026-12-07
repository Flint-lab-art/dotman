use std::path::PathBuf;

use crate::core::error::DotError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DefaultUi {
    Cli,
    Tui,
}

pub fn root() -> Result<PathBuf, DotError> {
    if let Some(path) = std::env::var_os("DOTMAN_HOME") {
        return Ok(PathBuf::from(path));
    }
    let config_root = config_root()?;
    let location = config_root.join("dotman-location.toml");
    if location.exists() {
        #[derive(serde::Deserialize)]
        struct Location {
            path: PathBuf,
        }
        let value: Location = toml::from_str(&std::fs::read_to_string(location)?)?;
        return Ok(value.path);
    }
    Ok(config_root.join("dotman"))
}

fn config_root() -> Result<PathBuf, DotError> {
    if let Some(path) = std::env::var_os("DOTMAN_CONFIG_DIR") {
        return Ok(PathBuf::from(path));
    }
    dirs::config_dir().ok_or_else(|| {
        DotError::Message(
            crate::i18n::tr(
                "cannot determine config directory",
                "无法确定系统配置目录。",
            )
            .into(),
        )
    })
}

pub fn set_root(root: &std::path::Path) -> Result<(), DotError> {
    if std::env::var_os("DOTMAN_HOME").is_some() {
        return Ok(());
    }
    let location = config_root()?.join("dotman-location.toml");
    std::fs::create_dir_all(location.parent().expect("location has a parent"))?;
    let path = root.canonicalize()?;
    std::fs::write(location, toml::to_string(&Location { path })?)?;
    Ok(())
}

#[derive(serde::Serialize)]
struct Location {
    path: PathBuf,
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

pub fn default_ui() -> Result<DefaultUi, DotError> {
    let path = root()?.join("config.toml");
    if !path.exists() {
        return Ok(DefaultUi::Cli);
    }
    #[derive(serde::Deserialize)]
    struct Settings {
        #[serde(default = "default_cli")]
        default_ui: DefaultUi,
    }
    fn default_cli() -> DefaultUi {
        DefaultUi::Cli
    }
    let settings: Settings = toml::from_str(&std::fs::read_to_string(path)?)?;
    Ok(settings.default_ui)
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
        return dirs::home_dir().ok_or_else(|| {
            DotError::Message(
                crate::i18n::tr("cannot determine home directory", "无法确定用户主目录。").into(),
            )
        });
    }
    if let Some(rest) = path.strip_prefix("~/") {
        return Ok(dirs::home_dir()
            .ok_or_else(|| {
                DotError::Message(
                    crate::i18n::tr("cannot determine home directory", "无法确定用户主目录。")
                        .into(),
                )
            })?
            .join(rest));
    }
    Ok(PathBuf::from(path))
}
