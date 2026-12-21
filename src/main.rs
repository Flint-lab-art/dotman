mod cli;
mod core;
mod i18n;
mod logging;
mod util;

use cli::{Cli, Command};
use core::error::DotError;

fn main() {
    logging::init();
    logging::info("dotman started");
    if let Err(error) = run() {
        logging::error(&format!("command failed: {error:?}"));
        eprintln!(
            "{}: {}",
            i18n::tr("error", "错误"),
            i18n::error_message(&error)
        );
        std::process::exit(1);
    }
    logging::info("command completed successfully");
}

fn run() -> Result<(), DotError> {
    use clap::FromArgMatches;

    let matches = cli::localized_command().get_matches();
    let cli = Cli::from_arg_matches(&matches).expect("clap command matches Cli definition");
    let Some(command) = cli.command else {
        return match core::config::default_ui()? {
            core::config::DefaultUi::Cli => cli::show_help(None),
            core::config::DefaultUi::Tui => cli::tui(),
        };
    };
    match command {
        Command::Init { path, no_git, git } => cli::init(path, no_git, git),
        Command::Add { path, name, target } => cli::add(path, name, target),
        Command::List { plain } => cli::list(plain),
        Command::Remove { name } => cli::remove(&name),
        Command::Status { plain } => cli::status(plain),
        Command::Diff { name } => cli::diff(&name),
        Command::Apply { names, all, yes } => cli::apply(&names, all, yes),
        Command::Edit { name } => cli::edit(&name),
        Command::Git { args } => cli::git(args),
        Command::Sync => cli::sync(),
        Command::Tui => cli::tui(),
        Command::Version => {
            cli::version();
            Ok(())
        }
        Command::Help { command } => cli::show_help(command.as_deref()),
        Command::Completions { shell } => cli::completions(shell),
    }
}
