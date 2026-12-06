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
    assert!(stdout(home.run(&["status"])).contains("target-missing"));
    assert!(home.run(&["apply", "app"]).status.success());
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
        assert!(output.status.success());
    }

    let blocked = home.run(&["apply", "--all"]);
    assert!(!blocked.status.success());
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("requires --yes"));

    let applied = home.run(&["apply", "--all", "--yes"]);
    assert!(applied.status.success());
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
    assert!(chinese.contains("要添加的文件"));
    assert!(chinese.contains("显示帮助信息"));

    let english = Command::new(binary)
        .arg("add")
        .arg("--help")
        .env("LC_ALL", "C")
        .output()
        .unwrap();
    let english = String::from_utf8(english.stdout).unwrap();
    assert!(english.contains("Usage:"));
    assert!(english.contains("File to add"));
    assert!(english.contains("Print help"));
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
