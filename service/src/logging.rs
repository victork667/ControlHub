use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::EnvFilter;

const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;

#[derive(Clone)]
struct DualLogWriter {
    inner: Arc<Mutex<LogFileState>>,
}

struct LogFileState {
    path: PathBuf,
    file: Option<File>,
    written: u64,
}

impl DualLogWriter {
    fn new(log_path: PathBuf) -> Self {
        if let Some(parent) = log_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let existing_len = fs::metadata(&log_path).map(|m| m.len()).unwrap_or(0);
        let file = OpenOptions::new().create(true).append(true).open(&log_path).ok();
        Self {
            inner: Arc::new(Mutex::new(LogFileState {
                path: log_path,
                file,
                written: existing_len,
            })),
        }
    }
}

struct DualLogGuard {
    inner: Arc<Mutex<LogFileState>>,
}

impl Write for DualLogGuard {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let _ = io::stderr().write_all(buf);
        if let Ok(mut guard) = self.inner.lock() {
            if guard.written > MAX_LOG_BYTES {
                guard.file = None;
                let rotated = guard.path.with_extension("log.1");
                let _ = fs::rename(&guard.path, rotated);
                guard.file = OpenOptions::new()
                    .create(true)
                    .write(true)
                    .truncate(true)
                    .open(&guard.path)
                    .ok();
                guard.written = 0;
            }
            if let Some(ref mut f) = guard.file {
                let _ = f.write_all(buf);
                guard.written += buf.len() as u64;
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let _ = io::stderr().flush();
        if let Ok(mut guard) = self.inner.lock() {
            if let Some(ref mut f) = guard.file {
                let _ = f.flush();
            }
        }
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for DualLogWriter {
    type Writer = DualLogGuard;

    fn make_writer(&'a self) -> Self::Writer {
        DualLogGuard {
            inner: Arc::clone(&self.inner),
        }
    }
}

/// Inicializa `tracing` gravando em `%PROGRAMDATA%\ControlHub\logs\service.log` com rotação.
pub fn init_service_logging(data_dir: &Path) {
    let filter = EnvFilter::try_from_env("CONTROLHUB_LOG_LEVEL")
        .unwrap_or_else(|_| EnvFilter::new("info"));
    let log_path = data_dir.join("logs").join("service.log");
    let writer = DualLogWriter::new(log_path);

    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_writer(writer)
        .try_init();
}

/// Cria cópia de segurança do SQLite antes de migrations (Seção 16.2).
pub fn backup_database_if_needed(data_dir: &Path, db_path: &Path) {
    if !db_path.is_file() {
        return;
    }
    let backup_dir = data_dir.join("backups");
    let _ = fs::create_dir_all(&backup_dir);
    let backup_file = backup_dir.join("controlhub.db.latest.bak");
    let _ = fs::copy(db_path, backup_file);
}
