use std::process::Command;

use crate::core::{config, error::DotError};

pub fn sync() -> Result<(), DotError> {
    let root = config::root()?;
    crate::logging::info(&format!("git sync started root={}", root.display()));
    let output = Command::new("git")
        .args(["rev-parse", "--is-inside-work-tree"])
        .current_dir(&root)
        .output()?;
    if !output.status.success() {
        return Err(DotError::Message(
            crate::i18n::tr(
                "Git is not initialized in the data directory",
                "数据目录尚未初始化 Git",
            )
            .into(),
        ));
    }
    let branch = Command::new("git")
        .args(["branch", "--show-current"])
        .current_dir(&root)
        .output()?;
    let branch = String::from_utf8_lossy(&branch.stdout).trim().to_string();
    if branch.is_empty() {
        return Err(DotError::Message(
            crate::i18n::tr(
                "cannot sync a detached HEAD",
                "无法在 detached HEAD 状态下同步",
            )
            .into(),
        ));
    }
    let status = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(&root)
        .output()?;
    if !status.status.success() {
        return Err(DotError::Message("git status failed".into()));
    }
    if !status.stdout.is_empty() {
        let add = Command::new("git")
            .args(["add", "-A"])
            .current_dir(&root)
            .output()?;
        if !add.status.success() {
            return Err(DotError::Message(format!(
                "git add failed: {}",
                String::from_utf8_lossy(&add.stderr).trim()
            )));
        }
        let commit = Command::new("git")
            .args(["commit", "-m", "Update dotfiles"])
            .current_dir(&root)
            .output()?;
        if !commit.status.success() {
            return Err(DotError::Message(format!(
                "git commit failed: {}",
                String::from_utf8_lossy(&commit.stderr).trim()
            )));
        }
    }
    let remote = Command::new("git")
        .args(["remote", "get-url", "origin"])
        .current_dir(&root)
        .output()?;
    if !remote.status.success() {
        return Err(DotError::Message(
            crate::i18n::tr("no origin remote configured", "尚未配置 origin 远程地址").into(),
        ));
    }
    let push = Command::new("git")
        .args(["push", "-u", "origin", &branch])
        .current_dir(&root)
        .output()?;
    if !push.status.success() {
        return Err(DotError::Message(format!(
            "git push failed: {}",
            String::from_utf8_lossy(&push.stderr).trim()
        )));
    }
    crate::logging::info(&format!("git sync completed branch={branch}"));
    Ok(())
}

pub fn run(args: Vec<String>) -> Result<(), DotError> {
    let root = config::root()?;
    crate::logging::info("git command started");
    std::fs::create_dir_all(&root)?;
    let status = Command::new("git").args(args).current_dir(root).status()?;
    if !status.success() {
        return Err(DotError::Message(format!(
            "{}: {status}",
            crate::i18n::tr("git command failed", "Git 命令失败")
        )));
    }
    crate::logging::info("git command completed successfully");
    Ok(())
}

pub fn initialize(root: &std::path::Path, remote: Option<&str>) -> Result<(), DotError> {
    crate::logging::info(&format!("git init started root={}", root.display()));
    if let Some(remote) = remote.filter(|url| !url.trim().is_empty())
        && !valid_remote(remote)
    {
        return Err(DotError::Message(format!(
            "{}: {remote}",
            crate::i18n::tr("invalid Git remote URL", "Git 远程地址格式无效")
        )));
    }
    let status = Command::new("git")
        .args(["init", "--initial-branch=main"])
        .current_dir(root)
        .status()?;
    if !status.success() {
        return Err(DotError::Message(format!(
            "{}: {status}",
            crate::i18n::tr("git init failed", "Git 初始化失败")
        )));
    }
    if let Some(remote) = remote.filter(|url| !url.trim().is_empty()) {
        let status = Command::new("git")
            .args(["remote", "add", "origin", remote])
            .current_dir(root)
            .status()?;
        if !status.success() {
            return Err(DotError::Message(format!(
                "{}: {status}",
                crate::i18n::tr("git remote add failed", "添加 Git 远程地址失败")
            )));
        }
    }
    crate::logging::info("git init completed");
    Ok(())
}

pub fn add_remote(root: &std::path::Path, remote: &str) -> Result<(), DotError> {
    if !valid_remote(remote) {
        return Err(DotError::Message(format!(
            "{}: {remote}",
            crate::i18n::tr("invalid Git remote URL", "Git 远程地址格式无效")
        )));
    }
    let output = Command::new("git")
        .args(["remote", "add", "origin", remote])
        .current_dir(root)
        .output()?;
    if !output.status.success() {
        return Err(DotError::Message(format!(
            "{}: {}",
            crate::i18n::tr("git remote add failed", "添加 Git 远程地址失败"),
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
