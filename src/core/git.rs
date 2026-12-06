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
