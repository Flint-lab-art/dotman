use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;

use clap::{Arg, ArgAction, Parser, Subcommand};
use crossterm::style::Stylize;

use crate::core::{
    config, diff,
    error::DotError,
    file, git,
    store::{self, Entry},
};

#[derive(Parser)]
#[command(
    name = "dotman",
    version,
    about = "Manage configuration files",
    disable_help_subcommand = true,
    subcommand_required = false,
    arg_required_else_help = false
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
}

pub fn localized_command() -> clap::Command {
    use clap::CommandFactory;

    let command = Cli::command()
        .disable_help_flag(true)
        .disable_version_flag(true)
        .about(crate::i18n::tr("Manage configuration files", "管理配置文件"))
        .long_about(crate::i18n::tr(
            "Manage configuration files from a versioned local store.",
            "使用本地版本库管理配置文件。",
        ))
        .help_template(crate::i18n::tr(
            "{before-help}{about-with-newline}\nUsage: {usage}\n\nCommands:\n{subcommands}\n\nOptions:\n{options}\n{after-help}",
            "{before-help}{about-with-newline}\n用法：{usage}\n\n命令：\n{subcommands}\n\n选项：\n{options}\n{after-help}",
        ))
        .arg(localized_help_arg())
        .arg(
            Arg::new("version")
                .short('V')
                .long("version")
                .action(ArgAction::Version)
                .help(crate::i18n::tr("Print version", "显示版本信息")),
        );
    let command = command
        .mut_subcommand("init", |subcommand| {
            subcommand
                .about(crate::i18n::tr(
                    "Create the data directory and initialize settings.",
                    "创建数据目录并初始化设置。",
                ))
                .mut_arg("path", |arg| {
                    arg.help(crate::i18n::tr("Data directory", "数据目录"))
                })
                .mut_arg("no_git", |arg| {
                    arg.help(crate::i18n::tr("Do not initialize Git", "不初始化 Git"))
                })
                .mut_arg("git", |arg| {
                    arg.help(crate::i18n::tr(
                        "Initialize Git without prompting",
                        "直接初始化 Git，不询问",
                    ))
                })
        })
        .mut_subcommand("add", |subcommand| {
            subcommand
                .about(crate::i18n::tr(
                    "Add a file or directory to managed storage.",
                    "将文件或目录添加到托管目录。",
                ))
                .mut_arg("path", |arg| {
                    arg.help(crate::i18n::tr(
                        "File or directory to add",
                        "要添加的文件或目录",
                    ))
                })
                .mut_arg("name", |arg| {
                    arg.help(crate::i18n::tr(
                        "Entry name (inferred when omitted)",
                        "条目名称（省略时根据文件名推断）",
                    ))
                })
                .mut_arg("target", |arg| {
                    arg.help(crate::i18n::tr(
                        "Target path for apply",
                        "应用配置时的目标路径",
                    ))
                })
        })
        .mut_subcommand("list", |subcommand| {
            subcommand
                .about(crate::i18n::tr("List managed entries.", "列出托管条目。"))
                .mut_arg("plain", |arg| {
                    arg.help(crate::i18n::tr(
                        "Print tab-separated output for scripts",
                        "以制表符分隔格式输出，供脚本使用",
                    ))
                })
        })
        .mut_subcommand("remove", |subcommand| {
            subcommand
                .about(crate::i18n::tr(
                    "Remove an entry and its stored copy; keep the target.",
                    "删除条目及托管副本，保留目标文件。",
                ))
                .mut_arg("name", |arg| {
                    arg.help(crate::i18n::tr("Entry name", "条目名称"))
                })
        })
        .mut_subcommand("status", |subcommand| {
            subcommand
                .about(crate::i18n::tr(
                    "Compare managed files with their targets.",
                    "比较托管文件与目标文件。",
                ))
                .mut_arg("plain", |arg| {
                    arg.help(crate::i18n::tr(
                        "Print tab-separated output for scripts",
                        "以制表符分隔格式输出，供脚本使用",
                    ))
                })
        })
        .mut_subcommand("diff", |subcommand| {
            subcommand
                .about(crate::i18n::tr(
                    "Show changes between the stored file and target.",
                    "显示托管文件与目标文件之间的差异。",
                ))
                .mut_arg("name", |arg| {
                    arg.help(crate::i18n::tr("Entry name", "条目名称"))
                })
        })
        .mut_subcommand("apply", |subcommand| {
            subcommand
                .about(crate::i18n::tr(
                    "Apply stored files to their targets.",
                    "将托管文件应用到目标位置。",
                ))
                .mut_arg("names", |arg| {
                    arg.help(crate::i18n::tr("Entry names", "条目名称"))
                })
                .mut_arg("all", |arg| {
                    arg.help(crate::i18n::tr(
                        "Apply every managed entry",
                        "应用所有托管条目",
                    ))
                })
                .mut_arg("yes", |arg| {
                    arg.help(crate::i18n::tr(
                        "Skip confirmation for batch apply",
                        "批量应用时跳过确认",
                    ))
                })
        })
        .mut_subcommand("edit", |subcommand| {
            subcommand
                .about(crate::i18n::tr("Edit a stored file.", "编辑托管文件。"))
                .mut_arg("name", |arg| {
                    arg.help(crate::i18n::tr("Entry name", "条目名称"))
                })
        })
        .mut_subcommand("git", |subcommand| {
            subcommand.about(crate::i18n::tr(
                "Run Git in the dotman data directory.",
                "在 dotman 数据目录中运行 Git。",
            ))
        })
        .mut_subcommand("sync", |subcommand| {
            subcommand.about(crate::i18n::tr(
                "Commit local changes and push the current branch.",
                "提交本地变更并推送当前分支。",
            ))
        })
        .mut_subcommand("tui", |subcommand| {
            subcommand.about(crate::i18n::tr(
                "Open the interactive configuration manager.",
                "打开交互式配置管理界面。",
            ))
        })
        .mut_subcommand("version", |subcommand| {
            subcommand.about(crate::i18n::tr(
                "Print the dotman version.",
                "输出 dotman 版本号。",
            ))
        });
    let subcommand_template = crate::i18n::tr(
        "{before-help}{about-with-newline}\nUsage: {usage}\n\nArguments:\n{positionals}\n\nOptions:\n{options}\n{after-help}",
        "{before-help}{about-with-newline}\n用法：{usage}\n\n参数：\n{positionals}\n\n选项：\n{options}\n{after-help}",
    );
    command
        .mut_subcommands(|subcommand| {
            subcommand
                .disable_help_flag(true)
                .arg(localized_help_arg())
                .help_template(subcommand_template)
        })
        .mut_subcommand("help", |subcommand| {
            subcommand
                .about(crate::i18n::tr(
                    "Show help for dotman or a command.",
                    "显示 dotman 或指定命令的帮助。",
                ))
                .mut_arg("command", |arg| {
                    arg.help(crate::i18n::tr("Command name", "命令名称"))
                })
        })
}

fn localized_help_arg() -> Arg {
    Arg::new("help")
        .short('h')
        .long("help")
        .action(ArgAction::Help)
        .help(crate::i18n::tr("Print help", "显示帮助信息"))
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
    /// Add a file to managed storage.
    Add {
        /// File to copy into dotman storage.
        path: PathBuf,
        /// Optional entry name; inferred from the filename when omitted.
        #[arg(long)]
        name: Option<String>,
        /// Target path used by `apply` (defaults to the input path).
        #[arg(long)]
        target: Option<String>,
    },
    /// List managed entries.
    List {
        #[arg(long, help = "Print tab-separated output for scripts")]
        plain: bool,
    },
    /// Remove an entry and its stored copy without changing the target.
    Remove {
        /// Entry name.
        name: String,
    },
    /// Show whether managed files match their targets.
    Status {
        #[arg(long, help = "Print tab-separated output for scripts")]
        plain: bool,
    },
    /// Show a line diff between a managed file and its target.
    Diff {
        /// Entry name.
        name: String,
    },
    /// Apply one or more stored files to their targets.
    Apply {
        #[arg(value_name = "NAME")]
        names: Vec<String>,
        #[arg(long, conflicts_with = "names", help = "Apply every managed entry")]
        all: bool,
        #[arg(short, long, help = "Skip confirmation for batch apply")]
        yes: bool,
    },
    /// Edit a stored file with the configured editor.
    Edit {
        /// Entry name.
        name: String,
    },
    Git {
        #[arg(trailing_var_arg = true)]
        args: Vec<String>,
    },
    /// Commit local changes and push the current branch.
    Sync,
    Tui,
    /// Print the dotman version.
    Version,
    /// Show localized help for dotman or a command.
    Help {
        /// Optional command name.
        command: Option<String>,
    },
    /// Generate shell completion definitions.
    Completions {
        /// Shell to generate completions for.
        shell: CompletionShell,
    },
}

#[derive(clap::ValueEnum, Clone, Copy)]
pub enum CompletionShell {
    Zsh,
    Bash,
    Fish,
}

pub fn show_help(command_name: Option<&str>) -> Result<(), DotError> {
    let mut command = localized_command();
    if let Some(name) = command_name {
        command = command.mut_subcommand(name, |subcommand| {
            subcommand.bin_name(format!("dotman {name}"))
        });
        let subcommand = command.find_subcommand_mut(name).ok_or_else(|| {
            DotError::Message(format!(
                "{}: {name}",
                crate::i18n::tr("unknown command", "未知命令")
            ))
        })?;
        subcommand.write_help(&mut io::stdout())?;
    } else {
        command.write_help(&mut io::stdout())?;
    }
    Ok(())
}

pub fn version() {
    println!("dotman {}", env!("CARGO_PKG_VERSION"));
}

pub fn completions(shell: CompletionShell) -> Result<(), DotError> {
    use clap_complete::{Shell, generate};

    let shell = match shell {
        CompletionShell::Zsh => Shell::Zsh,
        CompletionShell::Bash => Shell::Bash,
        CompletionShell::Fish => Shell::Fish,
    };
    let mut command = localized_command();
    generate(shell, &mut command, "dotman", &mut io::stdout());
    Ok(())
}

pub fn init(path: Option<PathBuf>, no_git: bool, force_git: bool) -> Result<(), DotError> {
    let default_root = config::root()?;
    let interactive = io::stdin().is_terminal() && io::stdout().is_terminal();
    let root = match path {
        Some(path) => path,
        None if interactive => {
            let value = prompt(
                crate::i18n::tr("Data directory", "数据目录"),
                &default_root.display().to_string(),
            )?;
            PathBuf::from(value)
        }
        None => default_root,
    };
    let (use_git, remote, backup, default_ui) = if interactive {
        let use_git = if no_git {
            false
        } else if force_git {
            true
        } else {
            prompt_yes_no(
                crate::i18n::tr("Initialize Git repository", "初始化 Git 仓库"),
                true,
            )?
        };
        let remote = if use_git {
            let value = prompt(
                crate::i18n::tr("Git remote URL (optional)", "Git 远程地址（可选）"),
                "",
            )?;
            (!value.trim().is_empty()).then_some(value)
        } else {
            None
        };
        let backup = prompt_yes_no(
            crate::i18n::tr(
                "Back up existing targets before apply",
                "应用前备份已有目标文件",
            ),
            true,
        )?;
        let default_ui = prompt_default_ui()?;
        (use_git, remote, backup, default_ui)
    } else {
        (!no_git, None, true, config::DefaultUi::Cli)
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
                crate::i18n::tr(
                    "origin remote already exists; update it with `dotman git remote set-url origin <url>`",
                    "origin 远程地址已存在；可使用 `dotman git remote set-url origin <url>` 更新。",
                ).into(),
            ));
        }
        git::add_remote(&root, remote)?;
    }
    let settings = format!(
        "backup = {backup}\ndefault_ui = \"{}\"\n",
        match default_ui {
            config::DefaultUi::Cli => "cli",
            config::DefaultUi::Tui => "tui",
        }
    );
    std::fs::write(root.join("config.toml"), settings)?;
    println!(
        "{} {}",
        crate::i18n::tr("Initialized dotman at", "dotman 已初始化于"),
        root.display()
    );
    Ok(())
}

fn prompt_default_ui() -> Result<config::DefaultUi, DotError> {
    let value = prompt(
        crate::i18n::tr("Default interface (cli/tui)", "默认界面（cli/tui）"),
        "cli",
    )?;
    match value.trim().to_ascii_lowercase().as_str() {
        "cli" => Ok(config::DefaultUi::Cli),
        "tui" => Ok(config::DefaultUi::Tui),
        _ => Err(DotError::Message(
            crate::i18n::tr("choose cli or tui", "请选择 cli 或 tui。").into(),
        )),
    }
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
            "{} {value}",
            crate::i18n::tr("expected yes or no, got", "请输入 yes 或 no，收到：")
        ))),
    }
}

pub fn add(path: PathBuf, name: Option<String>, target: Option<String>) -> Result<(), DotError> {
    let inferred = name
        .or_else(|| path.file_name().map(infer_name))
        .ok_or_else(|| {
            DotError::Message(
                crate::i18n::tr(
                    "cannot infer entry name; pass --name",
                    "无法从文件或目录名推断条目名称，请使用 --name 指定。",
                )
                .into(),
            )
        })?;
    let entry = file::add(&path, &inferred, target)?;
    println!(
        "{} {}\n  {}: {}\n  {}: {}",
        crate::i18n::tr("Added", "已添加"),
        entry.name,
        crate::i18n::tr("source", "来源"),
        entry.source,
        crate::i18n::tr("target", "目标"),
        entry.target
    );
    Ok(())
}

fn infer_name(file_name: &std::ffi::OsStr) -> String {
    file_name
        .to_string_lossy()
        .trim_start_matches('.')
        .replace('.', "-")
}

pub fn list(plain: bool) -> Result<(), DotError> {
    let entries = store::load()?.entry;
    if entries.is_empty() {
        if !plain {
            println!(
                "{}",
                crate::i18n::tr(
                    "No managed entries. Add one with: dotman add <path>",
                    "还没有托管条目。可运行：dotman add <文件或目录>"
                )
            );
        }
        return Ok(());
    }
    if plain {
        for entry in entries {
            println!("{}\t{}\t{}", entry.name, entry.source, entry.target);
        }
    } else {
        let rows = entries
            .iter()
            .map(|entry| {
                vec![
                    entry.name.clone(),
                    entry.source.clone(),
                    entry.target.clone(),
                ]
            })
            .collect::<Vec<_>>();
        print_table(
            &[
                crate::i18n::tr("NAME", "名称"),
                crate::i18n::tr("SOURCE", "来源"),
                crate::i18n::tr("TARGET", "目标"),
            ],
            &rows,
        );
    }
    Ok(())
}

pub fn remove(name: &str) -> Result<(), DotError> {
    let entry = file::remove(name)?;
    println!("{} {}", crate::i18n::tr("Removed", "已移除"), entry.name);
    Ok(())
}

pub fn status(plain: bool) -> Result<(), DotError> {
    let entries = store::load()?.entry;
    if entries.is_empty() {
        if !plain {
            println!(
                "{}",
                crate::i18n::tr(
                    "No managed entries. Add one with: dotman add <path>",
                    "还没有托管条目。可运行：dotman add <文件或目录>"
                )
            );
        }
        return Ok(());
    }
    let mut rows = Vec::with_capacity(entries.len());
    for entry in entries {
        let status_value = file::status(&entry)?;
        let label = match status_value {
            file::Status::Synced => crate::i18n::tr("synced", "已同步"),
            file::Status::Different => crate::i18n::tr("different", "有差异"),
            file::Status::SourceMissing => crate::i18n::tr("source-missing", "来源缺失"),
            file::Status::TargetMissing => crate::i18n::tr("target-missing", "目标缺失"),
        };
        let status = if plain {
            status_value.to_string()
        } else if io::stdout().is_terminal() {
            match status_value {
                file::Status::Synced => label.green().to_string(),
                file::Status::Different => label.yellow().to_string(),
                _ => label.red().to_string(),
            }
        } else {
            label.to_string()
        };
        rows.push(vec![entry.name, status, entry.target]);
    }
    if plain {
        for row in rows {
            println!("{}\t{}\t{}", row[0], row[1], row[2]);
        }
    } else {
        print_table(
            &[
                crate::i18n::tr("NAME", "名称"),
                crate::i18n::tr("STATUS", "状态"),
                crate::i18n::tr("TARGET", "目标"),
            ],
            &rows,
        );
    }
    Ok(())
}

fn print_table(headers: &[&str], rows: &[Vec<String>]) {
    let widths = headers
        .iter()
        .enumerate()
        .map(|(index, header)| {
            rows.iter()
                .map(|row| row[index].chars().count())
                .fold(header.len(), usize::max)
        })
        .collect::<Vec<_>>();
    for (index, header) in headers.iter().enumerate() {
        if index > 0 {
            print!("  ");
        }
        print!("{header:<width$}", width = widths[index]);
    }
    println!();
    for (index, width) in widths.iter().enumerate() {
        if index > 0 {
            print!("  ");
        }
        print!("{}", "-".repeat(*width));
    }
    println!();
    for row in rows {
        for (index, value) in row.iter().enumerate() {
            if index > 0 {
                print!("  ");
            }
            print!("{value:<width$}", width = widths[index]);
        }
        println!();
    }
}

fn print_apply_preview(entries: &[Entry]) {
    let headers = [
        crate::i18n::tr("NAME", "名称"),
        crate::i18n::tr("STATUS", "状态"),
        crate::i18n::tr("TARGET", "目标"),
    ];
    let mut rows = Vec::with_capacity(entries.len());
    for entry in entries {
        let status = file::status(entry)
            .map(|status| {
                match status {
                    file::Status::Synced => crate::i18n::tr("synced", "已同步"),
                    file::Status::Different => crate::i18n::tr("will replace", "将覆盖"),
                    file::Status::SourceMissing => crate::i18n::tr("source missing", "来源缺失"),
                    file::Status::TargetMissing => crate::i18n::tr("will create", "将创建"),
                }
                .to_string()
            })
            .unwrap_or_else(|error| crate::i18n::error_message(&error));
        rows.push(vec![entry.name.clone(), status, entry.target.clone()]);
    }
    if !io::stdout().is_terminal() {
        print_table(&headers, &rows);
        return;
    }
    let widths = headers
        .iter()
        .enumerate()
        .map(|(index, header)| {
            rows.iter()
                .map(|row| row[index].chars().count())
                .fold(header.chars().count(), usize::max)
        })
        .collect::<Vec<_>>();
    print_table(&headers, &rows);
    for entry in entries {
        let Ok(Some(plan)) = file::directory_plan(entry) else {
            continue;
        };
        use file::ChangeKind::{Add, Delete, Modify};
        let added = plan.iter().filter(|item| item.kind == Add).count();
        let modified = plan.iter().filter(|item| item.kind == Modify).count();
        let deleted = plan.iter().filter(|item| item.kind == Delete).count();
        println!("{}: +{added} ~{modified} -{deleted} files", entry.name);
        if deleted > 0 {
            println!(
                "{}",
                crate::i18n::tr(
                    "WARNING: extra target files will be deleted",
                    "警告：目标中多余的文件将被删除"
                )
                .red()
                .bold()
            );
        }
        for item in plan.iter().take(20) {
            let (mark, label) = match item.kind {
                Add => ("+".green(), "ADD"),
                Modify => ("~".yellow(), "MODIFY"),
                Delete => ("-".red().bold(), "DELETE"),
            };
            println!("  {} {:<6} {}", mark, label, item.path.display());
        }
        if plan.len() > 20 {
            println!("  ... {} more", plan.len() - 20);
        }
    }
    for (entry, row) in entries.iter().zip(rows.iter()) {
        let status = &row[1];
        let styled = match status.as_str() {
            "will create" | "将创建" => status.clone().green().bold(),
            "will replace" | "将覆盖" => status.clone().yellow().bold(),
            "synced" | "已同步" => status.clone().dark_grey(),
            _ => status.clone().red().bold(),
        };
        println!(
            "{:<name_width$}  {:<status_width$}  {}",
            entry.name,
            styled,
            entry.target,
            name_width = widths[0],
            status_width = widths[1]
        );
    }
}

pub fn diff(name: &str) -> Result<(), DotError> {
    diff::show(&find_entry(name)?)
}
pub fn apply(names: &[String], all: bool, yes: bool) -> Result<(), DotError> {
    let entries = store::load()?.entry;
    let selected = if all {
        entries
    } else {
        if names.is_empty() {
            return Err(DotError::Message(
                crate::i18n::tr(
                    "provide one or more names, or use --all",
                    "请指定一个或多个名称，或使用 --all。",
                )
                .into(),
            ));
        }
        names
            .iter()
            .map(|name| {
                entries
                    .iter()
                    .find(|entry| entry.name == *name)
                    .cloned()
                    .ok_or_else(|| missing_entry(name, &entries))
            })
            .collect::<Result<Vec<_>, _>>()?
    };
    if selected.is_empty() {
        return Err(DotError::Message(
            crate::i18n::tr("no managed entries to apply", "没有可应用的托管条目。").into(),
        ));
    }
    let batch = selected.len() > 1;
    if batch {
        println!(
            "{}",
            crate::i18n::tr("Entries to apply:", "将应用以下条目：")
        );
        print_apply_preview(&selected);
        if !yes
            && io::stdin().is_terminal()
            && io::stdout().is_terminal()
            && !prompt_yes_no(
                crate::i18n::tr("Apply these entries", "确认应用这些条目"),
                false,
            )?
        {
            println!("{}", crate::i18n::tr("Apply cancelled", "已取消应用"));
            return Ok(());
        }
        if !yes && !(io::stdin().is_terminal() && io::stdout().is_terminal()) {
            return Err(DotError::Message(
                crate::i18n::tr(
                    "batch apply requires --yes when stdin is not interactive",
                    "非交互批量应用时必须指定 --yes。",
                )
                .into(),
            ));
        }
    }
    for (index, entry) in selected.iter().enumerate() {
        let backup = match file::apply(entry) {
            Ok(backup) => backup,
            Err(error) => {
                let completed = selected[..index]
                    .iter()
                    .map(|e| e.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                let pending = selected[index + 1..]
                    .iter()
                    .map(|e| e.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                return Err(DotError::Message(format!(
                    "apply failed for '{}': {}; completed: [{}]; not executed: [{}]",
                    entry.name, error, completed, pending
                )));
            }
        };
        if let Some(path) = backup {
            println!(
                "{} {} -> {} ({}: {})",
                crate::i18n::tr("Applied", "已应用"),
                entry.name,
                entry.target,
                crate::i18n::tr("backup", "备份"),
                path.display()
            );
        } else {
            println!(
                "{} {} -> {}",
                crate::i18n::tr("Applied", "已应用"),
                entry.name,
                entry.target
            );
        }
    }
    Ok(())
}
pub fn edit(name: &str) -> Result<(), DotError> {
    let entry = find_entry(name)?;
    crate::util::edit(&file::source_path(&entry.source)?)
}

fn find_entry(name: &str) -> Result<Entry, DotError> {
    let entries = store::load()?.entry;
    entries
        .iter()
        .find(|entry| entry.name == name)
        .cloned()
        .ok_or_else(|| missing_entry(name, &entries))
}

fn missing_entry(name: &str, entries: &[Entry]) -> DotError {
    let available = entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect::<Vec<_>>();
    if available.is_empty() {
        DotError::Message(format!(
            "{} '{name}'",
            crate::i18n::tr(
                "entry not found; no entries are managed yet",
                "未找到条目，当前没有托管条目"
            )
        ))
    } else {
        DotError::Message(format!(
            "{} '{name}'{}{}{}{}",
            crate::i18n::tr("entry not found", "未找到条目"),
            crate::i18n::tr("; ", "；"),
            crate::i18n::tr("available entries", "可用条目"),
            crate::i18n::tr(": ", "："),
            available.join(", ")
        ))
    }
}
pub fn git(args: Vec<String>) -> Result<(), DotError> {
    git::run(args)
}

pub fn sync() -> Result<(), DotError> {
    git::sync()
}

pub fn tui() -> Result<(), DotError> {
    crate::core::tui::run()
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
