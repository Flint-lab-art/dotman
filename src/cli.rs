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
    Init,
    Add {
        path: PathBuf,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        target: Option<String>,
    },
    List,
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

pub fn init() -> Result<(), DotError> {
    config::initialize()?;
    println!("Initialized dotman at {}", config::root()?.display());
    Ok(())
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
