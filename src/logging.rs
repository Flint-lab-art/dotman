use std::{
    fs::{File, OpenOptions},
    io::Write,
    sync::{Mutex, OnceLock},
};

static LOG: OnceLock<Option<Mutex<File>>> = OnceLock::new();

pub fn init() {
    LOG.get_or_init(|| {
        let path = std::env::var_os("DOTMAN_LOG")?;
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .ok()?;
        Some(Mutex::new(file))
    });
}

pub fn info(message: &str) {
    write("INFO", message);
}

pub fn error(message: &str) {
    write("ERROR", message);
}

fn write(level: &str, message: &str) {
    let threshold = std::env::var("DOTMAN_LOG_LEVEL").unwrap_or_else(|_| "info".into());
    if level == "INFO" && threshold.eq_ignore_ascii_case("error") {
        return;
    }
    if let Some(Some(file)) = LOG.get()
        && let Ok(mut file) = file.lock()
    {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let _ = writeln!(
            file,
            "{timestamp} pid={} {level} {message}",
            std::process::id()
        );
    }
}
