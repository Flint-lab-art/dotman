mod cli;
mod core;
mod util;

use clap::Parser;
use cli::{Cli, Command};
use core::error::DotError;

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), DotError> {
    let cli = Cli::parse();
    match cli.command {
        Command::Init { path, no_git, git } => cli::init(path, no_git, git),
        Command::Add { path, name, target } => cli::add(path, name, target),
        Command::List => cli::list(),
        Command::Remove { name } => cli::remove(&name),
        Command::Status => cli::status(),
        Command::Diff { name } => cli::diff(&name),
        Command::Apply { name } => cli::apply(&name),
        Command::Edit { name } => cli::edit(&name),
        Command::Git { args } => cli::git(args),
        Command::Tui => cli::tui(),
    }
}
