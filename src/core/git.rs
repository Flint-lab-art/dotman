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
