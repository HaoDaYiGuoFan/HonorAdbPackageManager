//! Runtime directory layout. Supports two modes:
//!
//! * **Portable folder** (default when `adb\adb.exe` or `Data\HonorPackageDb.json`
//!   sits next to the exe or in the working directory): everything is read from
//!   and written to that folder.
//! * **Single-file exe** (no sibling files): the ADB binaries are embedded in
//!   the exe and extracted once to `%LOCALAPPDATA%\HonorAdbPackageManager\adb\`,
//!   while the knowledge / malicious databases fall back to their embedded
//!   copies and settings/cache/logs/backups live under `%LOCALAPPDATA%`.
//!
//! `HONOR_ADB_PATH` always takes precedence over everything else.

use std::path::{Path, PathBuf};

/// ADB 37.0.1 binaries embedded into the executable for single-file builds.
const EMBEDDED_ADB: [(&str, &[u8]); 3] = [
    ("adb.exe", include_bytes!("../../adb/adb.exe")),
    ("AdbWinApi.dll", include_bytes!("../../adb/AdbWinApi.dll")),
    ("AdbWinUsbApi.dll", include_bytes!("../../adb/AdbWinUsbApi.dll")),
];
const EMBEDDED_ADB_TAG: &str = "adb-37.0.1-15733141-embedded-v1";

#[derive(Clone, Debug)]
pub struct AppPaths {
    pub exe_dir: PathBuf,
    pub base_dir: PathBuf,
    pub adb_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub icons_dir: PathBuf,
    pub backup_dir: PathBuf,
    pub logs_dir: PathBuf,
    /// True when running as a standalone exe with no portable layout beside it.
    pub single_file: bool,
}

fn has_portable_layout(dir: &Path) -> bool {
    dir.join("adb").join("adb.exe").is_file()
        || dir.join("Data").join("HonorPackageDb.json").is_file()
}

fn app_data_root() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("TEMP").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("HonorAdbPackageManager")
}

impl AppPaths {
    pub fn detect() -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        // Developer convenience: when running from `target\debug` via `cargo run`,
        // fall back to the project root (cwd) if it holds the portable layout.
        let current = std::env::current_dir().ok();
        if let Some(cwd) = current {
            if cwd != exe_dir && has_portable_layout(&cwd) {
                return Self::from_base(cwd, exe_dir, false);
            }
        }
        if has_portable_layout(&exe_dir) {
            return Self::from_base(exe_dir.clone(), exe_dir, false);
        }
        Self::from_base(app_data_root(), exe_dir, true)
    }

    pub fn from_base(base_dir: PathBuf, exe_dir: PathBuf, single_file: bool) -> Self {
        let adb_dir = base_dir.join("adb");
        let data_dir = base_dir.join("Data");
        let cache_dir = base_dir.join("Cache");
        let icons_dir = cache_dir.join("icons");
        let backup_dir = base_dir.join("Backup");
        let logs_dir = base_dir.join("Logs");
        Self {
            exe_dir,
            base_dir,
            adb_dir,
            data_dir,
            cache_dir,
            icons_dir,
            backup_dir,
            logs_dir,
            single_file,
        }
    }

    /// Create the writable runtime directory layout. Failures are intentionally
    /// ignored (the app may live in a read-only folder; logging still works in memory).
    pub fn ensure_dirs(&self) {
        for dir in [
            &self.adb_dir,
            &self.data_dir,
            &self.cache_dir,
            &self.icons_dir,
            &self.backup_dir,
            &self.logs_dir,
        ] {
            let _ = std::fs::create_dir_all(dir);
        }
    }

    /// Extract the embedded ADB binaries once for standalone single-file exe use.
    /// Existing ADB next to the exe is never overwritten.
    pub fn ensure_adb(&self) {
        if !self.single_file
            || self.exe_dir.join("adb").join("adb.exe").is_file()
            || self.exe_dir.join("adb.exe").is_file()
        {
            return;
        }
        let tag = self.adb_dir.join(".embedded_tag");
        if std::fs::read_to_string(&tag).ok().as_deref() == Some(EMBEDDED_ADB_TAG)
            && EMBEDDED_ADB
                .iter()
                .all(|(name, _)| self.adb_dir.join(name).is_file())
        {
            return;
        }
        if std::fs::create_dir_all(&self.adb_dir).is_err() {
            return;
        }
        for (name, bytes) in EMBEDDED_ADB {
            if std::fs::write(self.adb_dir.join(name), bytes).is_err() {
                return;
            }
        }
        let _ = std::fs::write(tag, EMBEDDED_ADB_TAG);
    }

    /// Prefer user-provided `Data` next to the exe, then the writable runtime dir.
    fn data_file(&self, name: &str) -> PathBuf {
        let beside_exe = self.exe_dir.join("Data").join(name);
        if beside_exe.is_file() {
            beside_exe
        } else {
            self.data_dir.join(name)
        }
    }

    pub fn knowledge_file(&self) -> PathBuf {
        self.data_file("HonorPackageDb.json")
    }

    pub fn malicious_file(&self) -> PathBuf {
        self.data_file("MaliciousPackageDb.json")
    }

    pub fn settings_file(&self) -> PathBuf {
        self.data_file("settings.json")
    }

    /// Locate adb.exe: explicit `HONOR_ADB_PATH` wins, then ADB beside the exe,
    /// then the extracted embedded ADB.
    pub fn locate_adb(&self) -> Option<PathBuf> {
        if let Ok(custom) = std::env::var("HONOR_ADB_PATH") {
            let p = PathBuf::from(custom);
            if p.is_file() {
                return Some(p);
            }
        }
        let candidates = [
            self.exe_dir.join("adb").join("adb.exe"),
            self.exe_dir.join("adb.exe"),
            self.adb_dir.join("adb.exe"),
            self.base_dir.join("adb").join("adb.exe"),
            self.base_dir.join("adb.exe"),
        ];
        candidates.into_iter().find(|p| p.is_file())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_adb_is_present() {
        assert_eq!(EMBEDDED_ADB.len(), 3);
        for (name, bytes) in EMBEDDED_ADB {
            assert!(!bytes.is_empty(), "{name} is empty");
        }
        assert!(EMBEDDED_ADB[0].1.starts_with(b"MZ"));
    }
}
