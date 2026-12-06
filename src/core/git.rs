use std::process::Command;

use crate::core::{config, error::DotError};

pub fn run(args: Vec<String>) -> Result<(), DotError> {
    let root = config::root()?;
    std::fs::create_dir_all(&root)?;
    let status = Command::new("git").args(args).current_dir(root).status()?;
    if !status.success() {
        return Err(DotError::Message(format!("git exited with {status}")));
    }
    Ok(())
}

pub fn initialize(root: &std::path::Path, remote: Option<&str>) -> Result<(), DotError> {
    if let Some(remote) = remote.filter(|url| !url.trim().is_empty())
        && !valid_remote(remote)
    {
        return Err(DotError::Message(format!(
            "invalid Git remote URL: {remote}"
        )));
    }
    let status = Command::new("git")
        .args(["init", "--initial-branch=main"])
        .current_dir(root)
        .status()?;
    if !status.success() {
        return Err(DotError::Message(format!("git init exited with {status}")));
    }
    if let Some(remote) = remote.filter(|url| !url.trim().is_empty()) {
        let status = Command::new("git")
            .args(["remote", "add", "origin", remote])
            .current_dir(root)
            .status()?;
        if !status.success() {
            return Err(DotError::Message(format!(
                "git remote add exited with {status}"
            )));
        }
    }
    Ok(())
}

pub fn add_remote(root: &std::path::Path, remote: &str) -> Result<(), DotError> {
    if !valid_remote(remote) {
        return Err(DotError::Message(format!(
            "invalid Git remote URL: {remote}"
        )));
    }
    let output = Command::new("git")
        .args(["remote", "add", "origin", remote])
        .current_dir(root)
        .output()?;
    if !output.status.success() {
        return Err(DotError::Message(format!(
            "git remote add failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(())
}

fn valid_remote(remote: &str) -> bool {
    let value = remote.trim();
    if value.is_empty() || value.chars().any(char::is_whitespace) {
        return false;
    }
    if let Some((scheme, rest)) = value.split_once("://") {
        return matches!(scheme, "https" | "http" | "ssh" | "git")
            && !rest.is_empty()
            && rest.contains('/');
    }
    value.contains(':')
        && value
            .split_once(':')
            .is_some_and(|(host, path)| !host.is_empty() && !path.is_empty())
}

#[cfg(test)]
mod tests {
    use super::{initialize, valid_remote};

    #[test]
    fn validates_common_git_remote_forms() {
        assert!(valid_remote("https://github.com/org/repo.git"));
        assert!(valid_remote("git@github.com:org/repo.git"));
        assert!(!valid_remote("not a url"));
        assert!(!valid_remote("https://"));
    }

    #[test]
    fn rejects_invalid_remote_before_creating_repository() {
        let root =
            std::env::temp_dir().join(format!("dotman-invalid-remote-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        assert!(initialize(&root, Some("not a remote")).is_err());
        assert!(!root.join(".git").exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}
