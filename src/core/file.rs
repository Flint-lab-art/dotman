use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::{fs::OpenOptions, io};

use crate::core::{
    config,
    error::DotError,
    store::{self, Entry},
};

static BACKUP_SEQUENCE: AtomicU64 = AtomicU64::new(0);
static APPLY_SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub fn source_path(source: &str) -> Result<PathBuf, DotError> {
    source_path_at(&config::root()?, source)
}

pub fn add(path: &Path, name: &str, target: Option<String>) -> Result<Entry, DotError> {
    crate::logging::info(&format!("add started name={name} path={}", path.display()));
    store::validate_name(name)?;
    let mut manifest = store::load()?;
    if manifest.entry.iter().any(|item| item.name == name) {
        return Err(DotError::Message(format!(
            "{}: {name}",
            crate::i18n::tr("entry already exists", "条目已存在")
        )));
    }
    let expanded = config::expand(&path.to_string_lossy())?;
    let input = expanded.canonicalize()?;
    if !input.is_file() && !input.is_dir() {
        return Err(DotError::Message(
            crate::i18n::tr(
                "add accepts regular files and directories",
                "只能添加普通文件或目录。",
            )
            .into(),
        ));
    }
    let file_name = input
        .file_name()
        .ok_or_else(|| DotError::InvalidPath(input.clone()))?
        .to_string_lossy();
    let source = format!("files/{name}-{file_name}");
    let destination = source_path(&source)?;
    std::fs::create_dir_all(destination.parent().unwrap())?;
    let copy_result = if input.is_dir() {
        copy_tree(&input, &destination)
    } else {
        std::fs::copy(&input, &destination)
            .map(|_| ())
            .map_err(Into::into)
    };
    if let Err(error) = copy_result {
        if destination.is_dir() {
            let _ = std::fs::remove_dir_all(&destination);
        } else {
            let _ = std::fs::remove_file(&destination);
        }
        return Err(error);
    }
    let entry = Entry {
        name: name.into(),
        source: source.clone(),
        target: target.unwrap_or_else(|| path.to_string_lossy().into_owned()),
        backup: true,
        description: None,
    };
    manifest.entry.push(entry.clone());
    if let Err(error) = store::save(&manifest) {
        if destination.is_dir() {
            let _ = std::fs::remove_dir_all(destination);
        } else {
            let _ = std::fs::remove_file(destination);
        }
        return Err(error);
    }
    crate::logging::info(&format!("add completed name={name} source={source}"));
    Ok(entry)
}

pub fn create(name: &str, target: &str, contents: &str) -> Result<Entry, DotError> {
    create_at(&config::root()?, name, target, contents)
}

fn create_at(root: &Path, name: &str, target: &str, contents: &str) -> Result<Entry, DotError> {
    store::validate_name(name)?;
    let mut manifest = store::load()?;
    if manifest.entry.iter().any(|entry| entry.name == name) {
        return Err(DotError::Message(format!(
            "{}: {name}",
            crate::i18n::tr("entry already exists", "条目已存在")
        )));
    }
    let source = format!("files/{name}");
    let path = source_path_at(root, &source)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    if let Err(error) = io::Write::write_all(&mut file, contents.as_bytes()) {
        let _ = std::fs::remove_file(&path);
        return Err(error.into());
    }
    let entry = Entry {
        name: name.into(),
        source,
        target: target.into(),
        backup: true,
        description: None,
    };
    manifest.entry.push(entry.clone());
    if let Err(error) = store::save(&manifest) {
        let _ = std::fs::remove_file(path);
        return Err(error);
    }
    Ok(entry)
}

fn copy_tree(source: &Path, destination: &Path) -> Result<(), DotError> {
    for item in walkdir::WalkDir::new(source).follow_links(false) {
        let item = item.map_err(|error| DotError::Message(error.to_string()))?;
        let item_type = item.file_type();
        if item_type.is_symlink() {
            return Err(DotError::Message(format!(
                "{}: {}",
                crate::i18n::tr("symbolic links are not supported", "暂不支持符号链接"),
                item.path().display()
            )));
        }
        let relative = item
            .path()
            .strip_prefix(source)
            .map_err(|_| DotError::InvalidPath(item.path().to_path_buf()))?;
        let output = destination.join(relative);
        if item_type.is_dir() {
            std::fs::create_dir_all(output)?;
        } else if item_type.is_file() {
            if let Some(parent) = output.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(item.path(), output)?;
        }
    }
    Ok(())
}

pub fn apply(entry: &Entry) -> Result<Option<PathBuf>, DotError> {
    crate::logging::info(&format!(
        "apply started name={} source={} target={}",
        entry.name, entry.source, entry.target
    ));
    let source = source_path(&entry.source)?;
    let target = config::expand(&entry.target)?;
    validate_target_path(&target)
        .map_err(|error| DotError::Message(format!("entry '{}': {error}", entry.name)))?;
    if !source.is_file() && !source.is_dir() {
        return Err(DotError::Message(format!(
            "entry '{}': source does not exist: {}",
            entry.name,
            source.display()
        )));
    }
    if source.is_dir() {
        return apply_directory(entry, &source, &target);
    }
    if !source.is_file() {
        return Err(DotError::Message(format!(
            "{}: {}",
            crate::i18n::tr("source file does not exist", "来源文件不存在"),
            source.display()
        )));
    }
    let backup = if target.exists() && entry.backup && config::backup_enabled()? {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let backup_dir = config::backups()?;
        std::fs::create_dir_all(&backup_dir)?;
        Some(create_backup(&target, &backup_dir, &entry.name, stamp)?)
    } else {
        None
    };
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    atomic_replace(&source, &target)?;
    crate::logging::info(&format!(
        "apply completed name={} backup={}",
        entry.name,
        backup
            .as_ref()
            .map_or_else(|| "none".into(), |path| path.display().to_string())
    ));
    Ok(backup)
}

fn validate_target_path(target: &Path) -> Result<(), DotError> {
    let root = config::root()?;

    let managed_data = ["files", "backups", "manifest.toml", "config.toml"]
        .iter()
        .map(|name| root.join(name))
        .any(|path| target == path || target.starts_with(path));
    if target == root || managed_data {
        return Err(DotError::Message(
            "target path overlaps with dotman data directory".into(),
        ));
    }

    Ok(())
}

fn apply_directory(
    entry: &Entry,
    source: &Path,
    target: &Path,
) -> Result<Option<PathBuf>, DotError> {
    validate_target_path(target)?;

    let backup = if target.exists() && entry.backup && config::backup_enabled()? {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let backups = config::backups()?;
        std::fs::create_dir_all(&backups)?;
        let destination = unique_directory(&backups, &entry.name, stamp)?;
        copy_tree(target, &destination)?;
        Some(destination)
    } else {
        None
    };
    mirror_directory(source, target)?;
    Ok(backup)
}

fn validate_target_symlinks(target: &Path) -> Result<(), DotError> {
    // 检查目标路径及其所有父级目录
    let mut current = Some(target);

    while let Some(path) = current {
        match std::fs::symlink_metadata(path) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() {
                    return Err(DotError::Message(format!(
                        "target path contains a symbolic link: {}",
                        path.display()
                    )));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }

        current = path.parent();
    }

    // 检查目标目录内部是否存在符号链接
    if target.is_dir() {
        for item in walkdir::WalkDir::new(target).follow_links(false) {
            let item = item.map_err(|error| DotError::Message(error.to_string()))?;

            if item.file_type().is_symlink() {
                return Err(DotError::Message(format!(
                    "target path contains a symbolic link: {}",
                    item.path().display()
                )));
            }
        }
    }

    Ok(())
}

fn mirror_directory(source: &Path, target: &Path) -> Result<(), DotError> {
    let changes = directory_plan_for_paths(source, target)?;
    for change in changes
        .iter()
        .filter(|change| change.kind != ChangeKind::Delete)
    {
        let from = source.join(&change.path);
        let to = target.join(&change.path);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        atomic_replace(&from, &to)?;
    }
    for change in changes
        .iter()
        .filter(|change| change.kind == ChangeKind::Delete)
    {
        std::fs::remove_file(target.join(&change.path))?;
    }
    prune_empty_directories(target)?;
    Ok(())
}

fn directory_plan_for_paths(
    source: &Path,
    target: &Path,
) -> Result<Vec<DirectoryChange>, DotError> {
    directory_plan_paths(source, target)
}

fn prune_empty_directories(target: &Path) -> Result<(), DotError> {
    if !target.is_dir() {
        return Ok(());
    }
    let mut dirs = walkdir::WalkDir::new(target)
        .min_depth(1)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|item| item.file_type().is_dir())
        .map(|item| item.into_path())
        .collect::<Vec<_>>();
    dirs.sort_by_key(|path| std::cmp::Reverse(path.components().count()));
    for path in dirs {
        if std::fs::read_dir(&path)?.next().is_none() {
            std::fs::remove_dir(path)?;
        }
    }
    Ok(())
}

fn unique_directory(directory: &Path, name: &str, stamp: u128) -> Result<PathBuf, DotError> {
    loop {
        let sequence = BACKUP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let candidate = directory.join(format!("{name}-{stamp}-{sequence}"));
        match std::fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        }
    }
}

fn atomic_replace(source: &Path, target: &Path) -> Result<(), DotError> {
    let parent = target
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let file_name = target
        .file_name()
        .ok_or_else(|| DotError::InvalidPath(target.to_path_buf()))?;

    loop {
        let sequence = APPLY_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let mut temp_name = file_name.to_os_string();
        temp_name.push(format!(".dotman-tmp-{}-{sequence}", std::process::id()));
        let temp_path = parent.join(temp_name);
        let mut temp = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        };

        let result = (|| -> io::Result<()> {
            let mut input = std::fs::File::open(source)?;
            io::copy(&mut input, &mut temp)?;
            temp.set_permissions(input.metadata()?.permissions())?;
            temp.sync_all()?;
            drop(temp);
            replace_file(&temp_path, target)
        })();
        if let Err(error) = result {
            let _ = std::fs::remove_file(&temp_path);
            return Err(error.into());
        }
        return Ok(());
    }
}

#[cfg(windows)]
fn replace_file(temp: &Path, target: &Path) -> io::Result<()> {
    if target.exists() {
        let backup = target.with_extension(format!("dotman-old-{}", std::process::id()));
        std::fs::rename(target, &backup)?;
        match std::fs::rename(temp, target) {
            Ok(()) => {
                let _ = std::fs::remove_file(backup);
                Ok(())
            }
            Err(error) => {
                let _ = std::fs::rename(backup, target);
                Err(error)
            }
        }
    } else {
        std::fs::rename(temp, target)
    }
}

#[cfg(not(windows))]
fn replace_file(temp: &Path, target: &Path) -> io::Result<()> {
    std::fs::rename(temp, target)
}

fn create_backup(
    source: &Path,
    directory: &Path,
    name: &str,
    stamp: u128,
) -> Result<PathBuf, DotError> {
    loop {
        let sequence = BACKUP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let candidate = directory.join(format!("{name}-{stamp}-{sequence}"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut destination) => {
                if let Err(error) = io::copy(&mut std::fs::File::open(source)?, &mut destination) {
                    let _ = std::fs::remove_file(candidate);
                    return Err(error.into());
                }
                return Ok(candidate);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        }
    }
}

pub fn remove(name: &str) -> Result<Entry, DotError> {
    crate::logging::info(&format!("remove started name={name}"));
    let root = config::root()?;
    let mut manifest = store::load()?;
    let index = manifest
        .entry
        .iter()
        .position(|entry| entry.name == name)
        .ok_or_else(|| DotError::EntryNotFound(name.into()))?;
    let entry = &manifest.entry[index];
    let source = source_path_at(&root, &entry.source)?;
    let tombstone = if source.exists() {
        let path = source.with_extension(format!("dotman-remove-{}", std::process::id()));
        std::fs::rename(&source, &path)?;
        Some(path)
    } else {
        None
    };
    let entry = manifest.entry.remove(index);
    if let Err(error) = store::save(&manifest) {
        if let Some(tombstone) = tombstone.as_ref() {
            let _ = std::fs::rename(tombstone, &source);
        }
        return Err(error);
    }
    if let Some(tombstone) = tombstone {
        if tombstone.is_dir() {
            std::fs::remove_dir_all(tombstone)?;
        } else {
            std::fs::remove_file(tombstone)?;
        }
    }
    crate::logging::info(&format!("remove completed name={name}"));
    Ok(entry)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    SourceMissing,
    TargetMissing,
    Synced,
    Different,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Add,
    Modify,
    Delete,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectoryChange {
    pub kind: ChangeKind,
    pub path: PathBuf,
}

pub fn directory_plan(entry: &Entry) -> Result<Option<Vec<DirectoryChange>>, DotError> {
    let source = source_path(&entry.source)?;
    if !source.is_dir() {
        return Ok(None);
    }
    let target = config::expand(&entry.target)?;
    Ok(Some(directory_plan_paths(&source, &target)?))
}

fn directory_plan_paths(source: &Path, target: &Path) -> Result<Vec<DirectoryChange>, DotError> {
    validate_target_path(target)?;
    validate_target_symlinks(target)?;
    if target.exists() && !target.is_dir() {
        return Err(DotError::Message(format!(
            "target is not a directory: {}",
            target.display()
        )));
    }
    let mut changes = Vec::new();
    let mut expected = std::collections::HashSet::new();
    for item in walkdir::WalkDir::new(source).follow_links(false) {
        let item = item.map_err(|error| DotError::Message(error.to_string()))?;
        if item.file_type().is_symlink() {
            return Err(DotError::Message(format!(
                "symbolic link in source: {}",
                item.path().display()
            )));
        }
        if !item.file_type().is_file() {
            continue;
        }
        let relative = item
            .path()
            .strip_prefix(source)
            .map_err(|_| DotError::InvalidPath(item.path().to_path_buf()))?
            .to_path_buf();
        expected.insert(relative.clone());
        let destination = target.join(&relative);
        let kind = match std::fs::read(&destination) {
            Ok(contents) if contents == std::fs::read(item.path())? => continue,
            Ok(_) => ChangeKind::Modify,
            Err(error) if error.kind() == io::ErrorKind::NotFound => ChangeKind::Add,
            Err(error) => return Err(error.into()),
        };
        changes.push(DirectoryChange {
            kind,
            path: relative,
        });
    }
    if target.is_dir() {
        for item in walkdir::WalkDir::new(target).follow_links(false) {
            let item = item.map_err(|error| DotError::Message(error.to_string()))?;
            if item.file_type().is_file() {
                let relative = item
                    .path()
                    .strip_prefix(target)
                    .map_err(|_| DotError::InvalidPath(item.path().to_path_buf()))?
                    .to_path_buf();
                if !expected.contains(&relative) {
                    changes.push(DirectoryChange {
                        kind: ChangeKind::Delete,
                        path: relative,
                    });
                }
            }
        }
    }
    changes.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(changes)
}

impl std::fmt::Display for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::SourceMissing => "source-missing",
            Self::TargetMissing => "target-missing",
            Self::Synced => "synced",
            Self::Different => "different",
        })
    }
}

pub fn status(entry: &Entry) -> Result<Status, DotError> {
    let result = status_at(&config::root()?, entry);
    match &result {
        Ok(status) => crate::logging::info(&format!("status name={} result={status}", entry.name)),
        Err(error) => {
            crate::logging::error(&format!("status name={} failed: {error:?}", entry.name))
        }
    }
    result
}

fn status_at(root: &Path, entry: &Entry) -> Result<Status, DotError> {
    let source = source_path_at(root, &entry.source)?;
    if source.is_dir() {
        return status_directory(&source, &config::expand(&entry.target)?);
    }
    if !source.is_file() {
        return Ok(Status::SourceMissing);
    }
    let target = config::expand(&entry.target)?;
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

fn status_directory(source: &Path, target: &Path) -> Result<Status, DotError> {
    if !target.is_dir() {
        return Ok(Status::TargetMissing);
    }
    let mut source_files = std::collections::HashSet::new();
    for item in walkdir::WalkDir::new(source).follow_links(false) {
        let item = item.map_err(|error| DotError::Message(error.to_string()))?;
        if item.file_type().is_symlink() {
            return Err(DotError::Message(format!(
                "{}: {}",
                crate::i18n::tr("symbolic links are not supported", "暂不支持符号链接"),
                item.path().display()
            )));
        }
        if item.file_type().is_file() {
            let relative = item
                .path()
                .strip_prefix(source)
                .map_err(|_| DotError::InvalidPath(item.path().to_path_buf()))?;
            source_files.insert(relative.to_path_buf());
            match std::fs::read(target.join(relative)) {
                Ok(contents) if contents == std::fs::read(item.path())? => {}
                Ok(_) => return Ok(Status::Different),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    return Ok(Status::Different);
                }
                Err(error) => return Err(error.into()),
            }
        }
    }
    for item in walkdir::WalkDir::new(target).follow_links(false) {
        let item = item.map_err(|error| DotError::Message(error.to_string()))?;
        if item.file_type().is_symlink() {
            return Err(DotError::Message(format!(
                "{}: {}",
                crate::i18n::tr("symbolic links are not supported", "暂不支持符号链接"),
                item.path().display()
            )));
        }
        if item.file_type().is_file() {
            let relative = item
                .path()
                .strip_prefix(target)
                .map_err(|_| DotError::InvalidPath(item.path().to_path_buf()))?;
            if !source_files.contains(relative) {
                return Ok(Status::Different);
            }
        }
    }
    for item in walkdir::WalkDir::new(target).follow_links(false) {
        let item = item.map_err(|error| DotError::Message(error.to_string()))?;
        if item.file_type().is_dir() {
            let relative = item
                .path()
                .strip_prefix(target)
                .map_err(|_| DotError::InvalidPath(item.path().to_path_buf()))?;
            if !relative.as_os_str().is_empty() && !source.join(relative).is_dir() {
                return Ok(Status::Different);
            }
        }
    }
    Ok(Status::Synced)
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

#[cfg(test)]
mod tests {
    use super::{Status, atomic_replace, remove, status_at};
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
            target: "/tmp/dotman-sample-target".into(),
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
    fn directory_status_expands_tilde_using_the_user_home() {
        let home = test_home();
        let source = home.join("managed");
        let user_home = home.join("user-home");
        let target = user_home.join(".config/uv");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(source.join("config.toml"), "mode = 'strict'\n").unwrap();
        std::fs::write(target.join("config.toml"), "mode = 'strict'\n").unwrap();

        unsafe { std::env::set_var("HOME", &user_home) };
        let entry = Entry {
            name: "uv".into(),
            source: "managed".into(),
            target: "~/.config/uv/".into(),
            backup: true,
            description: None,
        };
        assert_eq!(status_at(&home, &entry).unwrap(), Status::Synced);
        unsafe { std::env::remove_var("HOME") };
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

    #[test]
    fn atomic_replace_writes_complete_file_and_cleans_up_after_failure() {
        let home = test_home();
        let source = home.join("source");
        let target = home.join("target");
        std::fs::write(&source, "complete contents").unwrap();
        std::fs::write(&target, "old contents").unwrap();

        atomic_replace(&source, &target).unwrap();
        assert_eq!(
            std::fs::read_to_string(&target).unwrap(),
            "complete contents"
        );

        let bad_source = home.join("missing");
        assert!(atomic_replace(&bad_source, &target).is_err());
        assert_eq!(
            std::fs::read_to_string(&target).unwrap(),
            "complete contents"
        );
        assert_eq!(
            std::fs::read_dir(&home)
                .unwrap()
                .filter_map(Result::ok)
                .filter(|entry| entry.file_name().to_string_lossy().contains("dotman-tmp"))
                .count(),
            0
        );
        std::fs::remove_dir_all(home).unwrap();
    }
}
