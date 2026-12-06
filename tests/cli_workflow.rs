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
    assert!(stdout(home.run(&["status"])).contains("TargetMissing"));
    assert!(home.run(&["apply", "app"]).status.success());
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "version = 1\n");
    assert!(stdout(home.run(&["status"])).contains("Synced"));

    std::fs::write(&input, "version = 2\n").unwrap();
    std::fs::write(&target, "version = 0\n").unwrap();
    assert!(stdout(home.run(&["status"])).contains("Different"));
    let diff = stdout(home.run(&["diff", "app"]));
    assert!(diff.contains("-version = 0"));
    assert!(diff.contains("+version = 1"));

    assert!(home.run(&["remove", "app"]).status.success());
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "version = 0\n");
    assert!(stdout(home.run(&["list"])).is_empty());
    assert!(!home.path().join("files/app-input.conf").exists());
}
