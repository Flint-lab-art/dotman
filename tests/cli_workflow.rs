use std::{
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct TestHome(PathBuf);

impl TestHome {
    fn new() -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("dotman-cli-{}-{unique}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_dotman"))
            .args(args)
            .env("DOTMAN_HOME", self.path())
            .env("LC_ALL", "C")
            .output()
            .unwrap()
    }
}

impl Drop for TestHome {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn stdout(output: Output) -> String {
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn cli_can_add_compare_apply_and_remove_a_config_file() {
    let home = TestHome::new();
    let input = home.path().join("input.conf");
    let target = home.path().join("target").join("app.conf");
    std::fs::write(&input, "version = 1\n").unwrap();

    assert!(home.run(&["init", "--no-git"]).status.success());
    assert!(
        home.run(&[
            "add",
            input.to_str().unwrap(),
            "--name",
            "app",
            "--target",
            target.to_str().unwrap(),
        ])
        .status
        .success()
    );
    let status = home.run(&["status"]);
    assert!(
        status.status.success(),
        "{}",
        String::from_utf8_lossy(&status.stderr)
    );
    assert!(String::from_utf8_lossy(&status.stdout).contains("target-missing"));
    let applied = home.run(&["apply", "app"]);
    assert!(
        applied.status.success(),
        "{}",
        String::from_utf8_lossy(&applied.stderr)
    );
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "version = 1\n");
    assert!(home.run(&["apply", "app"]).status.success());
    assert!(home.run(&["apply", "app"]).status.success());
    let backups = std::fs::read_dir(home.path().join("backups"))
        .unwrap()
        .count();
    assert_eq!(backups, 2);
    assert!(stdout(home.run(&["status"])).contains("synced"));

    std::fs::write(&input, "version = 2\n").unwrap();
    std::fs::write(&target, "version = 0\n").unwrap();
    assert!(stdout(home.run(&["status"])).contains("different"));
    let diff = stdout(home.run(&["diff", "app"]));
    assert!(diff.contains("-version = 0"));
    assert!(diff.contains("+version = 1"));

    assert!(home.run(&["remove", "app"]).status.success());
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "version = 0\n");
    assert!(stdout(home.run(&["list"])).contains("No managed entries"));
    assert!(!home.path().join("files/app-input.conf").exists());
}

#[test]
fn cli_add_apply_and_remove_preserves_nested_directory_structure() {
    let home = TestHome::new();
    let input = home.path().join("nvim");
    let target_home = TestHome::new();
    let target = target_home.path().join("target").join("nvim");
    std::fs::create_dir_all(input.join("lua/plugins")).unwrap();
    std::fs::write(input.join("init.lua"), "vim.opt.number = true\n").unwrap();
    std::fs::write(input.join("lua/plugins/example.lua"), "return {}\n").unwrap();
    std::fs::create_dir_all(target.join("obsolete")).unwrap();
    std::fs::write(target.join("obsolete/old.lua"), "old\n").unwrap();

    assert!(home.run(&["init", "--no-git"]).status.success());
    let add = Command::new(env!("CARGO_BIN_EXE_dotman"))
        .arg("add")
        .arg(&input)
        .args(["--name", "nvim", "--target"])
        .arg(&target)
        .env("DOTMAN_HOME", home.path())
        .env("LC_ALL", "C")
        .output()
        .unwrap();
    assert!(
        add.status.success(),
        "{}",
        String::from_utf8_lossy(&add.stderr)
    );

    assert!(stdout(home.run(&["status"])).contains("different"));
    let applied = home.run(&["apply", "nvim"]);
    assert!(
        applied.status.success(),
        "{}",
        String::from_utf8_lossy(&applied.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(target.join("init.lua")).unwrap(),
        "vim.opt.number = true\n"
    );
    assert_eq!(
        std::fs::read_to_string(target.join("lua/plugins/example.lua")).unwrap(),
        "return {}\n"
    );
    assert!(!target.join("obsolete/old.lua").exists());
    assert!(stdout(home.run(&["status"])).contains("synced"));

    std::fs::write(
        target.join("lua/plugins/example.lua"),
        "return { changed = true }\n",
    )
    .unwrap();
    let diff = stdout(home.run(&["diff", "nvim"]));
    assert!(diff.contains("lua/plugins/example.lua"));
    assert!(diff.contains("-return { changed = true }"));
    assert!(diff.contains("+return {}"));

    assert!(home.run(&["remove", "nvim"]).status.success());
    assert!(target.join("init.lua").exists());
    assert!(!home.path().join("files/nvim-nvim").exists());
}

#[test]
fn add_expands_tilde_in_source_path() {
    let home = TestHome::new();
    let user_home = home.path().join("user-home");
    let source = user_home.join(".config/uv");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(source.join("config.toml"), "cache-dir = '/tmp/cache'\n").unwrap();
    assert!(home.run(&["init", "--no-git"]).status.success());

    let output = Command::new(env!("CARGO_BIN_EXE_dotman"))
        .args(["add", "~/.config/uv", "--name", "uv"])
        .env("DOTMAN_HOME", home.path())
        .env("HOME", &user_home)
        .env("LC_ALL", "C")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(home.path().join("files/uv-uv/config.toml")).unwrap(),
        "cache-dir = '/tmp/cache'\n"
    );
}

#[test]
fn custom_init_path_is_used_by_later_commands_without_environment_override() {
    let home = TestHome::new();
    let data = home.path().join("selected-data");
    let config = home.path().join("config");
    let binary = env!("CARGO_BIN_EXE_dotman");

    let init = Command::new(binary)
        .args(["init", "--path"])
        .arg(&data)
        .arg("--no-git")
        .env("DOTMAN_CONFIG_DIR", &config)
        .env("LC_ALL", "C")
        .output()
        .unwrap();
    assert!(
        init.status.success(),
        "{}",
        String::from_utf8_lossy(&init.stderr)
    );

    let list = Command::new(binary)
        .arg("list")
        .env("DOTMAN_CONFIG_DIR", &config)
        .output()
        .unwrap();
    assert!(list.status.success());
    assert!(config.join("dotman-location.toml").is_file());
    assert!(data.join("manifest.toml").is_file());
}

#[test]
fn plain_output_and_batch_apply_have_script_safe_behavior() {
    let home = TestHome::new();
    assert!(home.run(&["init", "--no-git"]).status.success());
    for name in ["one", "two"] {
        let source = home.path().join(format!("{name}.conf"));
        let target = home.path().join("targets").join(format!("{name}.conf"));
        std::fs::write(&source, format!("{name}\n")).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_dotman"))
            .arg("add")
            .arg(&source)
            .args(["--name", name, "--target"])
            .arg(&target)
            .env("DOTMAN_HOME", home.path())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let blocked = home.run(&["apply", "--all"]);
    assert!(!blocked.status.success());
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("requires --yes"));

    let applied = home.run(&["apply", "--all", "--yes"]);
    assert!(
        applied.status.success(),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&applied.stdout),
        String::from_utf8_lossy(&applied.stderr)
    );
    assert!(home.path().join("targets/one.conf").is_file());
    assert!(home.path().join("targets/two.conf").is_file());

    let list = stdout(home.run(&["list", "--plain"]));
    assert!(list.lines().all(|line| line.contains('\t')));
    assert!(stdout(home.run(&["status", "--plain"])).contains("\tsynced\t"));

    let missing = home.run(&["diff", "missing"]);
    assert!(String::from_utf8_lossy(&missing.stderr).contains("available entries: one, two"));
}

#[test]
fn help_text_follows_locale_and_documents_both_languages() {
    let binary = env!("CARGO_BIN_EXE_dotman");
    let chinese = Command::new(binary)
        .arg("add")
        .arg("--help")
        .env("LC_ALL", "zh_CN.UTF-8")
        .output()
        .unwrap();
    let chinese = String::from_utf8(chinese.stdout).unwrap();
    assert!(chinese.contains("用法："));
    assert!(chinese.contains("要添加的文件或目录"));
    assert!(chinese.contains("显示帮助信息"));

    let english = Command::new(binary)
        .arg("add")
        .arg("--help")
        .env("LC_ALL", "C")
        .output()
        .unwrap();
    let english = String::from_utf8(english.stdout).unwrap();
    assert!(english.contains("Usage:"));
    assert!(english.contains("File or directory to add"));
    assert!(english.contains("Print help"));
}

#[test]
fn version_subcommand_prints_package_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_dotman"))
        .arg("version")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        stdout(output).trim(),
        format!("dotman {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn bare_dotman_uses_configured_default_ui_and_explicit_commands_still_work() {
    let home = TestHome::new();
    assert!(home.run(&["init", "--no-git"]).status.success());
    let config_path = home.path().join("config.toml");
    let config = std::fs::read_to_string(&config_path).unwrap();
    assert!(config.contains("default_ui = \"cli\""));

    let bare = home.run(&[]);
    assert!(bare.status.success());
    assert!(stdout(bare).contains("Usage: dotman"));

    std::fs::write(&config_path, "backup = true\ndefault_ui = \"tui\"\n").unwrap();
    let explicit = home.run(&["--version"]);
    assert!(explicit.status.success());
    assert!(stdout(explicit).starts_with("dotman "));
}

#[test]
fn zsh_completion_generation_includes_commands_and_options() {
    let output = Command::new(env!("CARGO_BIN_EXE_dotman"))
        .args(["completions", "zsh"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let completion = String::from_utf8(output.stdout).unwrap();
    assert!(completion.starts_with("#compdef dotman"));
    assert!(completion.contains("(apply)"));
    assert!(completion.contains("--all"));
    assert!(completion.contains("_files"));
}
