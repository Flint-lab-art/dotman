use serde::{Deserialize, Serialize};

use crate::core::{config, error::DotError};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    #[serde(default)]
    pub entry: Vec<Entry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    pub source: String,
    pub target: String,
    #[serde(default = "yes")]
    pub backup: bool,
    pub description: Option<String>,
}

fn yes() -> bool {
    true
}

pub fn load() -> Result<Manifest, DotError> {
    let path = config::manifest()?;
    if !path.exists() {
        return Ok(Manifest { entry: Vec::new() });
    }
    Ok(toml::from_str(&std::fs::read_to_string(path)?)?)
}

pub fn save(manifest: &Manifest) -> Result<(), DotError> {
    let path = config::manifest()?;
    std::fs::create_dir_all(config::root()?)?;
    let temp = path.with_extension("toml.tmp");
    std::fs::write(&temp, toml::to_string_pretty(manifest)?)?;
    std::fs::rename(temp, path)?;
    Ok(())
}

pub fn find(name: &str) -> Result<Entry, DotError> {
    load()?
        .entry
        .into_iter()
        .find(|entry| entry.name == name)
        .ok_or_else(|| DotError::EntryNotFound(name.into()))
}

pub fn validate_name(name: &str) -> Result<(), DotError> {
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
    {
        return Err(DotError::Message(
            "name must contain only ASCII letters, digits, '-' or '_'".into(),
        ));
    }
    Ok(())
}
