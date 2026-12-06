use std::path::{Component, Path, PathBuf};

use crate::core::{
    config,
    error::DotError,
    store::{self, Entry},
};

pub fn source_path(source: &str) -> Result<PathBuf, DotError> {
    source_path_at(&config::root()?, source)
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
    if target.exists() && entry.backup && config::backup_enabled()? {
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

pub fn remove(name: &str) -> Result<Entry, DotError> {
    let root = config::root()?;
    let mut manifest = store::load()?;
    let index = manifest
        .entry
        .iter()
        .position(|entry| entry.name == name)
        .ok_or_else(|| DotError::EntryNotFound(name.into()))?;
    let entry = &manifest.entry[index];
    let source = source_path_at(&root, &entry.source)?;
    if source.is_file() {
        std::fs::remove_file(&source)?;
    }
    let entry = manifest.entry.remove(index);
    store::save(&manifest)?;
    Ok(entry)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    SourceMissing,
    TargetMissing,
    Synced,
    Different,
}

pub fn status(entry: &Entry) -> Result<Status, DotError> {
    status_at(&config::root()?, entry)
}

fn status_at(root: &Path, entry: &Entry) -> Result<Status, DotError> {
    let source = source_path_at(root, &entry.source)?;
    if !source.is_file() {
        return Ok(Status::SourceMissing);
    }
    let target = expand_at(root, &entry.target)?;
    let target_contents = match std::fs::read(&target) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Status::TargetMissing);
        }
        Err(error) => return Err(error.into()),
    };
    if std::fs::read(source)? == target_contents {
        Ok(Status::Synced)
    } else {
        Ok(Status::Different)
    }
}

fn source_path_at(root: &Path, source: &str) -> Result<PathBuf, DotError> {
    let relative = Path::new(source);
    if relative.is_absolute()
        || relative
            .components()
            .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(DotError::InvalidPath(relative.to_path_buf()));
    }
    Ok(root.join(relative))
}

fn expand_at(root: &Path, target: &str) -> Result<PathBuf, DotError> {
    if target == "~" {
        return Ok(root.to_path_buf());
    }
    if let Some(rest) = target.strip_prefix("~/") {
        return Ok(root.join(rest));
    }
    Ok(PathBuf::from(target))
}

#[cfg(test)]
mod tests {
    use super::{Status, remove, status_at};
    use crate::core::store::{self, Entry, Manifest};

    fn test_home() -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "dotman-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn entry() -> Entry {
        Entry {
            name: "sample".into(),
            source: "files/sample".into(),
            target: "".into(),
            backup: true,
            description: None,
        }
    }

    #[test]
    fn status_distinguishes_missing_and_different_files() {
        let home = test_home();
        let mut entry = entry();
        entry.target = home.join("target/sample").to_string_lossy().into_owned();
        std::fs::create_dir_all(home.join("files")).unwrap();
        std::fs::write(home.join("files/sample"), "source").unwrap();
        assert_eq!(status_at(&home, &entry).unwrap(), Status::TargetMissing);
        std::fs::create_dir_all(home.join("target")).unwrap();
        std::fs::write(home.join("target/sample"), "other").unwrap();
        assert_eq!(status_at(&home, &entry).unwrap(), Status::Different);
        std::fs::write(home.join("target/sample"), "source").unwrap();
        assert_eq!(status_at(&home, &entry).unwrap(), Status::Synced);
        std::fs::remove_file(home.join("files/sample")).unwrap();
        assert_eq!(status_at(&home, &entry).unwrap(), Status::SourceMissing);
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn remove_deletes_manifest_entry_and_managed_file() {
        let home = test_home();
        unsafe { std::env::set_var("DOTMAN_HOME", &home) };
        let entry = entry();
        std::fs::create_dir_all(home.join("files")).unwrap();
        std::fs::write(home.join("files/sample"), "managed").unwrap();
        store::save(&Manifest { entry: vec![entry] }).unwrap();
        assert_eq!(remove("sample").unwrap().name, "sample");
        assert!(!home.join("files/sample").exists());
        assert!(store::load().unwrap().entry.is_empty());
        unsafe { std::env::remove_var("DOTMAN_HOME") };
        std::fs::remove_dir_all(home).unwrap();
    }
}
