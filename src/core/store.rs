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
    let manifest: Manifest = toml::from_str(&std::fs::read_to_string(path)?)?;
    validate(&manifest)?;
    Ok(manifest)
}

pub fn validate(manifest: &Manifest) -> Result<(), DotError> {
    use std::path::{Component, Path};
    let root = config::root()?;
    for (index, entry) in manifest.entry.iter().enumerate() {
        if manifest.entry[..index]
            .iter()
            .any(|other| other.name == entry.name)
        {
            return Err(DotError::Message(format!(
                "entry '{}': duplicate name",
                entry.name
            )));
        }
        let source = Path::new(&entry.source);
        if source.is_absolute()
            || source
                .components()
                .any(|c| matches!(c, Component::ParentDir))
            || !source.starts_with("files")
        {
            return Err(DotError::Message(format!(
                "entry '{}': source must be inside the dotman files directory",
                entry.name
            )));
        }
        if entry.target.trim().is_empty() {
            return Err(DotError::Message(format!(
                "entry '{}': target is empty",
                entry.name
            )));
        }
        let target = config::expand(&entry.target)?;
        let managed_data = ["files", "backups", "manifest.toml", "config.toml"]
            .iter()
            .map(|name| root.join(name))
            .any(|path| target == path || target.starts_with(path));
        if target == Path::new("/") || target == root || managed_data {
            return Err(DotError::Message(format!(
                "entry '{}': target is a dangerous path",
                entry.name
            )));
        }
        for other in &manifest.entry[..index] {
            let other_target = config::expand(&other.target)?;
            if targets_conflict(&target, &other_target) {
                return Err(DotError::Message(format!(
                    "entries '{}' and '{}': target paths overlap",
                    other.name, entry.name
                )));
            }
        }
    }
    Ok(())
}

fn targets_conflict(left: &std::path::Path, right: &std::path::Path) -> bool {
    let left = normalize(left);
    let right = normalize(right);
    left == right || left.starts_with(&right) || right.starts_with(&left)
}

fn normalize(path: &std::path::Path) -> std::path::PathBuf {
    use std::path::Component;
    let mut result = std::path::PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                result.pop();
            }
            other => result.push(other.as_os_str()),
        }
    }
    result
}

pub fn save(manifest: &Manifest) -> Result<(), DotError> {
    let path = config::manifest()?;
    std::fs::create_dir_all(config::root()?)?;
    let temp = path.with_extension("toml.tmp");
    std::fs::write(&temp, toml::to_string_pretty(manifest)?)?;
    std::fs::rename(temp, path)?;
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::{Entry, Manifest, validate};

    fn entry(name: &str, source: &str, target: &str) -> Entry {
        Entry {
            name: name.into(),
            source: source.into(),
            target: target.into(),
            backup: true,
            description: None,
        }
    }

    #[test]
    fn rejects_duplicate_names_and_invalid_sources() {
        assert!(
            validate(&Manifest {
                entry: vec![
                    entry("same", "files/a", "/tmp/a"),
                    entry("same", "files/b", "/tmp/b")
                ]
            })
            .unwrap_err()
            .to_string()
            .contains("same")
        );
        for source in ["../outside", "/absolute", "other/file"] {
            assert!(
                validate(&Manifest {
                    entry: vec![entry("bad", source, "/tmp/target")]
                })
                .is_err()
            );
        }
    }

    #[test]
    fn rejects_empty_dangerous_and_conflicting_targets() {
        assert!(
            validate(&Manifest {
                entry: vec![entry("empty", "files/a", " ")]
            })
            .is_err()
        );
        assert!(
            validate(&Manifest {
                entry: vec![entry("root", "files/a", "/")]
            })
            .is_err()
        );
        for (left, right) in [
            ("/tmp/dotman-conflict", "/tmp/dotman-conflict"),
            ("/tmp/dotman-parent", "/tmp/dotman-parent/child"),
        ] {
            assert!(
                validate(&Manifest {
                    entry: vec![
                        entry("first", "files/a", left),
                        entry("second", "files/b", right)
                    ]
                })
                .is_err()
            );
        }
    }
}
