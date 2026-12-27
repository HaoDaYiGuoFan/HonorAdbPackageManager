//! Thread-safe global log: in-memory ring buffer + incremental session file +
//! on-demand export.

use crate::models::{LogEntry, LogLevel};
use crate::services::paths::AppPaths;
use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

const MAX_ENTRIES: usize = 5000;
const MAX_ENTRY_LENGTH: usize = 4000;

#[derive(Clone)]
pub struct LogService {
    inner: Arc<Inner>,
}

struct Inner {
    entries: Mutex<VecDeque<LogEntry>>,
    dropped: AtomicU64,
    revision: AtomicU64,
    paths: AppPaths,
    session_file: Mutex<Option<PathBuf>>,
    file_lock: Mutex<()>,
}

impl LogService {
    pub fn new(paths: AppPaths) -> Self {
        Self {
            inner: Arc::new(Inner {
                entries: Mutex::new(VecDeque::new()),
                dropped: AtomicU64::new(0),
                revision: AtomicU64::new(0),
                paths,
                session_file: Mutex::new(None),
                file_lock: Mutex::new(()),
            }),
        }
    }

    pub fn info(&self, msg: impl Into<String>) {
        self.add(LogLevel::Info, msg.into());
    }

    pub fn command(&self, msg: impl Into<String>) {
        self.add(LogLevel::Command, msg.into());
    }

    pub fn output(&self, msg: impl Into<String>) {
        self.add(LogLevel::Output, msg.into());
    }

    pub fn error(&self, msg: impl Into<String>) {
        self.add(LogLevel::Error, msg.into());
    }

    fn add(&self, level: LogLevel, mut msg: String) {
        if msg.is_empty() {
            return;
        }
        if msg.chars().count() > MAX_ENTRY_LENGTH {
            let total = msg.chars().count();
            let truncated: String = msg.chars().take(MAX_ENTRY_LENGTH).collect();
            msg = format!(
                "{truncated}\n…(输出过长，已截断 {} 字符)",
                total - MAX_ENTRY_LENGTH
            );
        }
        let entry = LogEntry {
            time: chrono::Local::now(),
            level,
            message: msg,
        };
        {
            let mut entries = self.inner.entries.lock().unwrap_or_else(|e| e.into_inner());
            entries.push_back(entry.clone());
            while entries.len() > MAX_ENTRIES {
                entries.pop_front();
                self.inner.dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
        self.inner.revision.fetch_add(1, Ordering::Relaxed);
        self.append_to_session_file(&entry);
    }

    /// Start writing every log entry to `Logs/log_yyyyMMdd_HHmmss_session.txt`.
    pub fn start_session_file(&self) {
        let _ = std::fs::create_dir_all(&self.inner.paths.logs_dir);
        let name = format!(
            "log_{}_session.txt",
            chrono::Local::now().format("%Y%m%d_%H%M%S")
        );
        let path = self.inner.paths.logs_dir.join(name);
        let header = format!(
            "HonorAdbPackageManager 会话日志  {}\r\n{}\r\n",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
            "=".repeat(60)
        );
        match std::fs::write(&path, header.as_bytes()) {
            Ok(_) => {
                *self.inner.session_file.lock().unwrap_or_else(|e| e.into_inner()) = Some(path);
            }
            Err(_) => {
                *self.inner.session_file.lock().unwrap_or_else(|e| e.into_inner()) = None;
            }
        }
    }

    fn append_to_session_file(&self, entry: &LogEntry) {
        let path = self
            .inner
            .session_file
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let Some(path) = path else { return };
        let _guard = self.inner.file_lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Ok(mut file) = OpenOptions::new().append(true).open(path) {
            let _ = writeln!(file, "{}", entry.to_line());
        }
    }

    pub fn revision(&self) -> u64 {
        self.inner.revision.load(Ordering::Relaxed)
    }

    /// Number of entries currently held in memory (for "clear display").
    pub fn count(&self) -> usize {
        self.inner
            .entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .len()
    }

    pub fn entries(&self) -> Vec<LogEntry> {
        self.inner
            .entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .cloned()
            .collect()
    }

    pub fn export_to_text(&self) -> String {
        let mut out = String::new();
        for e in self.entries() {
            out.push_str(&e.to_line());
            out.push_str("\r\n");
        }
        out
    }

    /// Export all current log entries to `Logs/log_yyyyMMdd_HHmmss.txt`.
    pub fn export(&self) -> anyhow::Result<PathBuf> {
        std::fs::create_dir_all(&self.inner.paths.logs_dir)?;
        let path = self
            .inner
            .paths
            .logs_dir
            .join(format!("log_{}.txt", chrono::Local::now().format("%Y%m%d_%H%M%S")));
        let mut text = format!(
            "HonorAdbPackageManager 日志导出  {}\r\n",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
        );
        let dropped = self.inner.dropped.load(Ordering::Relaxed);
        if dropped > 0 {
            text.push_str(&format!("(早期日志已截断，丢弃 {dropped} 条)\r\n"));
        }
        text.push_str(&format!("{}\r\n", "=".repeat(60)));
        for e in self.entries() {
            text.push_str(&e.to_line());
            text.push_str("\r\n");
        }
        let mut file = File::create(&path)?;
        file.write_all(text.as_bytes())?;
        Ok(path)
    }
}
