use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;

use clap::{Parser, Subcommand};

use crate::core::{
    config, diff,
    error::DotError,
    file, git,
    store::{self, Entry, Manifest},
};

#[derive(Parser)]
#[command(name = "dotman", version, about = "Manage configuration files")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Create the dotman directory structure and empty manifest.
    Init {
        #[arg(long)]
        path: Option<PathBuf>,
        #[arg(long, conflicts_with = "git")]
        no_git: bool,
        #[arg(long)]
        git: bool,
    },
    Add {
        path: PathBuf,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        target: Option<String>,
    },
    List,
    Remove {
        name: String,
    },
    Status,
    Diff {
        name: String,
    },
    Apply {
        name: String,
    },
    Edit {
        name: String,
    },
    Git {
        #[arg(trailing_var_arg = true)]
        args: Vec<String>,
    },
    Tui,
}

pub fn init(path: Option<PathBuf>, no_git: bool, force_git: bool) -> Result<(), DotError> {
    let default_root = config::root()?;
    let interactive = io::stdin().is_terminal() && io::stdout().is_terminal();
    let root = match path {
        Some(path) => path,
        None if interactive => {
            let value = prompt("Data directory", &default_root.display().to_string())?;
            PathBuf::from(value)
        }
        None => default_root,
    };
    let (use_git, remote, backup) = if interactive {
        let use_git = if no_git {
            false
        } else if force_git {
            true
        } else {
            prompt_yes_no("Initialize Git repository", true)?
        };
        let remote = if use_git {
            let value = prompt("Git remote URL (optional)", "")?;
            (!value.trim().is_empty()).then_some(value)
        } else {
            None
        };
        let backup = prompt_yes_no("Back up existing targets before apply", true)?;
        (use_git, remote, backup)
    } else {
        (!no_git, None, true)
    };

    config::initialize_at(&root)?;
    config::set_root(&root)?;
    if use_git && !root.join(".git").exists() {
        git::initialize(&root, remote.as_deref())?;
    } else if use_git && let Some(remote) = remote.as_deref() {
        let output = std::process::Command::new("git")
            .args(["remote", "get-url", "origin"])
            .current_dir(&root)
            .output()?;
        if output.status.success() {
            return Err(DotError::Message(
                "origin remote already exists; update it with `dotman git remote set-url origin <url>`".into(),
            ));
        }
        git::add_remote(&root, remote)?;
    }
    let settings = format!("backup = {backup}\n");
    std::fs::write(root.join("config.toml"), settings)?;
    println!("Initialized dotman at {}", root.display());
    Ok(())
}

fn prompt(label: &str, default: &str) -> Result<String, DotError> {
    if default.is_empty() {
        print!("{label}: ");
    } else {
        print!("{label} [{default}]: ");
    }
    io::stdout().flush()?;
    let mut value = String::new();
    io::stdin().read_line(&mut value)?;
    let value = value.trim();
    Ok(if value.is_empty() {
        default.to_string()
    } else {
        value.to_string()
    })
}

fn prompt_yes_no(label: &str, default: bool) -> Result<bool, DotError> {
    let suffix = if default { "Y/n" } else { "y/N" };
    let value = prompt(&format!("{label} ({suffix})"), "")?;
    match value.to_ascii_lowercase().as_str() {
        "" => Ok(default),
        "y" | "yes" => Ok(true),
        "n" | "no" => Ok(false),
        _ => Err(DotError::Message(format!(
            "expected yes or no, got {value}"
        ))),
    }
}

pub fn add(path: PathBuf, name: Option<String>, target: Option<String>) -> Result<(), DotError> {
    let inferred = name
        .or_else(|| path.file_name().map(infer_name))
        .ok_or_else(|| DotError::Message("cannot infer entry name; pass --name".into()))?;
    let entry = file::add(&path, &inferred, target)?;
    println!("Added {} -> {}", entry.name, entry.source);
    Ok(())
}

fn infer_name(file_name: &std::ffi::OsStr) -> String {
    file_name
        .to_string_lossy()
        .trim_start_matches('.')
        .replace('.', "-")
}

pub fn list() -> Result<(), DotError> {
    for entry in store::load()?.entry {
        println!("{}\t{}\t{}", entry.name, entry.source, entry.target);
    }
    Ok(())
}

pub fn remove(name: &str) -> Result<(), DotError> {
    let entry = file::remove(name)?;
    println!("Removed {}", entry.name);
    Ok(())
}

pub fn status() -> Result<(), DotError> {
    for entry in store::load()?.entry {
        let status = file::status(&entry)?;
        println!("{}\t{}\t{}", entry.name, status, entry.target);
    }
    Ok(())
}

pub fn diff(name: &str) -> Result<(), DotError> {
    diff::show(&store::find(name)?)
}
pub fn apply(name: &str) -> Result<(), DotError> {
    let entry = store::find(name)?;
    file::apply(&entry)?;
    println!("Applied {} to {}", entry.name, entry.target);
    Ok(())
}
pub fn edit(name: &str) -> Result<(), DotError> {
    let entry = store::find(name)?;
    crate::util::edit(&file::source_path(&entry.source)?)
}
pub fn git(args: Vec<String>) -> Result<(), DotError> {
    git::run(args)
}

pub fn tui() -> Result<(), DotError> {
    crate::core::tui::run()
}

#[allow(dead_code)]
fn _manifest_type(_: Manifest, _: Entry) {
    let _ = config::root();
}

#[cfg(test)]
mod tests {
    use super::infer_name;
    use std::ffi::OsStr;

    #[test]
    fn hidden_file_name_does_not_start_with_a_dash() {
        assert_eq!(infer_name(OsStr::new(".zshrc")), "zshrc");
    }

    #[test]
    fn dots_inside_file_name_become_dashes() {
        assert_eq!(infer_name(OsStr::new("foo.bar")), "foo-bar");
    }
}
