use std::path::{Component, Path, PathBuf};

use crate::core::{
    config,
    error::DotError,
    store::{self, Entry},
};

pub fn source_path(source: &str) -> Result<PathBuf, DotError> {
    let relative = Path::new(source);
    if relative.is_absolute()
        || relative
            .components()
            .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(DotError::InvalidPath(relative.to_path_buf()));
    }
    Ok(config::root()?.join(relative))
}

pub fn add(path: &Path, name: &str, target: Option<String>) -> Result<Entry, DotError> {
    store::validate_name(name)?;
    let mut manifest = store::load()?;
    if manifest.entry.iter().any(|item| item.name == name) {
        return Err(DotError::Message(format!("entry already exists: {name}")));
    }
    let input = path.canonicalize()?;
    if !input.is_file() {
        return Err(DotError::Message("add currently accepts files only".into()));
    }
    let file_name = input
        .file_name()
        .ok_or_else(|| DotError::InvalidPath(input.clone()))?
        .to_string_lossy();
    let source = format!("files/{name}-{file_name}");
    let destination = source_path(&source)?;
    std::fs::create_dir_all(destination.parent().unwrap())?;
    std::fs::copy(&input, &destination)?;
    let entry = Entry {
        name: name.into(),
        source,
        target: target.unwrap_or_else(|| path.to_string_lossy().into_owned()),
        backup: true,
        description: None,
    };
    manifest.entry.push(entry.clone());
    if let Err(error) = store::save(&manifest) {
        let _ = std::fs::remove_file(destination);
        return Err(error);
    }
    Ok(entry)
}

pub fn apply(entry: &Entry) -> Result<(), DotError> {
    let source = source_path(&entry.source)?;
    let target = config::expand(&entry.target)?;
    if !source.is_file() {
        return Err(DotError::Message(format!(
            "source file does not exist: {}",
            source.display()
        )));
    }
    if target.exists() && entry.backup {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let backup = config::backups()?.join(format!("{}-{stamp}", entry.name));
        std::fs::create_dir_all(config::backups()?)?;
        std::fs::copy(&target, backup)?;
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::copy(source, target)?;
    Ok(())
}
