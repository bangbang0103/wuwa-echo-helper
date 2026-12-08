//! Structured persistent key logging (`logs/wuwa-echo-helper.log`) with secret redaction.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

static LOGGER: OnceLock<Mutex<Option<File>>> = OnceLock::new();

pub const DEFAULT_LOG_PATH: &str = "logs/wuwa-echo-helper.log";

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Initializes the global file logger (idempotent).
pub fn init_logging(path: Option<&Path>) {
    let target = path
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_LOG_PATH));
    let _ = LOGGER.get_or_init(|| {
        if let Some(parent) = target.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&target)
            .ok();
        Mutex::new(file)
    });
}

/// Redacts sensitive substrings (`token=...`, `devCode=...`, Bearer tokens).
pub fn redact_secrets(input: &str) -> String {
    let mut out = input.to_string();
    for key in ["token=", "devCode=", "Authorization="] {
        if let Some(pos) = out.find(key) {
            let start = pos + key.len();
            let end = out[start..]
                .find(|c: char| c.is_whitespace() || c == '&' || c == ';' || c == ',')
                .map(|off| start + off)
                .unwrap_or(out.len());
            if end > start {
                out.replace_range(start..end, "***");
            }
        }
    }
    out
}

fn write_log(level: &str, module: &str, msg: &str) {
    let safe_msg = redact_secrets(msg);
    let line = format!("[{}][{}][{}] {}", now_unix_secs(), level, module, safe_msg);

    if std::env::var("WUWA_LOG_STDERR").as_deref() == Ok("1") {
        eprintln!("{}", line);
    }

    if let Some(lock) = LOGGER.get() {
        if let Ok(mut guard) = lock.lock() {
            if let Some(file) = guard.as_mut() {
                let _ = writeln!(file, "{}", line);
                let _ = file.flush();
            }
        }
    }
}

pub fn log_info(module: &str, msg: &str) {
    write_log("INFO", module, msg);
}

pub fn log_warn(module: &str, msg: &str) {
    write_log("WARN", module, msg);
}

pub fn log_error(module: &str, msg: &str) {
    write_log("ERROR", module, msg);
}

/// Resolves the application root directory containing `data/characters.json`:
/// 1) current working directory, 2) executable directory, 3) up to 3 ancestor directories of the executable
/// (so launching the executable from `target/release` or `src-tauri/target/release` finds the repo root).
pub fn resolve_app_root() -> Option<PathBuf> {
    if let Ok(cwd) = std::env::current_dir() {
        if cwd.join("data/characters.json").is_file() {
            return Some(cwd);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            for ancestor in exe_dir.ancestors().take(4) {
                if ancestor.join("data/characters.json").is_file() {
                    return Some(ancestor.to_path_buf());
                }
            }
        }
    }
    None
}

/// Installs a global panic hook that writes panic payload and location into `logs/wuwa-echo-helper.log`.
pub fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "unknown panic payload".to_string()
        };
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".to_string());
        log_error("panic", &format!("{} (at {})", payload, loc));
        prev(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_secrets_masks_tokens() {
        let s = "POST /gamer/role/list token=secret12345&devCode=abc999 done";
        let r = redact_secrets(s);
        assert!(!r.contains("secret12345"));
        assert!(!r.contains("abc999"));
        assert!(r.contains("token=***"));
        assert!(r.contains("devCode=***"));
    }

    #[test]
    fn writes_to_log_file() {
        let dir = std::env::temp_dir().join("wuwa_echo_log_test");
        let _ = fs::create_dir_all(&dir);
        let p = dir.join("test.log");
        let _ = fs::remove_file(&p);
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&p)
            .unwrap();
        let mut f = file;
        let line = format!("[{}][INFO][test] hello token=xyz", now_unix_secs());
        writeln!(f, "{}", redact_secrets(&line)).unwrap();
        let content = fs::read_to_string(&p).unwrap();
        assert!(content.contains("hello token=***"));
        let _ = fs::remove_dir_all(&dir);
    }
}
