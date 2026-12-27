//! On-demand app icon cache: pull the APK of the currently selected package,
//! extract the best launcher PNG inside it, cache it under `Cache/icons/` and
//! decode it for the UI. Only the selected row triggers extraction.

use crate::services::adb_service::AdbService;
use crate::services::log_service::LogService;
use crate::services::paths::AppPaths;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub struct DecodedIcon {
    pub rgba: Vec<u8>,
    pub width: usize,
    pub height: usize,
}

pub struct IconCacheService {
    log: LogService,
    cache_dir: PathBuf,
    failed: Mutex<HashSet<String>>,
    lock: Mutex<()>,
}

impl IconCacheService {
    pub fn new(paths: &AppPaths, log: LogService) -> Self {
        let _ = std::fs::create_dir_all(&paths.icons_dir);
        Self {
            log,
            cache_dir: paths.icons_dir.clone(),
            failed: Mutex::new(HashSet::new()),
            lock: Mutex::new(()),
        }
    }

    fn cache_file(&self, apk: &str) -> PathBuf {
        let digest = Sha256::digest(apk.as_bytes());
        let hex: String = digest.iter().map(|b| format!("{b:02X}")).collect();
        self.cache_dir.join(format!("{}.png", &hex[..24]))
    }

    /// Fetch (or reuse) the cached icon for `apk`. Returns `None` when the APK
    /// has no usable launcher PNG or `adb pull` failed.
    pub fn get_icon(&self, adb: &AdbService, serial: &str, apk: &str) -> Option<DecodedIcon> {
        if apk.is_empty() || !apk.to_ascii_lowercase().ends_with(".apk") {
            return None;
        }
        let cache_file = self.cache_file(apk);
        if cache_file.is_file() {
            if let Some(icon) = load_png(&cache_file) {
                return Some(icon);
            }
        }

        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        // Another thread may have completed extraction while we waited.
        if cache_file.is_file() {
            if let Some(icon) = load_png(&cache_file) {
                return Some(icon);
            }
        }
        {
            let failed = self.failed.lock().unwrap_or_else(|e| e.into_inner());
            if failed.contains(apk) {
                return None;
            }
        }

        let result = self.extract(adb, serial, apk, &cache_file);
        if result.is_none() {
            self.failed
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(apk.to_string());
        }
        result
    }

    fn extract(&self, adb: &AdbService, serial: &str, apk: &str, cache_file: &Path) -> Option<DecodedIcon> {
        if !adb.is_ready() || serial.trim().is_empty() {
            return None;
        }
        let key = cache_file.file_stem()?.to_string_lossy().to_string();
        let tmp_dir = self.cache_dir.join(format!("tmp_{key}"));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).ok()?;

        let cleanup = |dir: &Path| {
            let _ = std::fs::remove_dir_all(dir);
        };

        let r = adb.pull(serial, apk, &tmp_dir);
        if !r.ok() {
            self.log.error(format!("图标提取失败（pull）：{apk}"));
            cleanup(&tmp_dir);
            return None;
        }
        let pulled = std::fs::read_dir(&tmp_dir).ok().and_then(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| {
                    p.is_file()
                        && p.extension()
                            .map(|e| e.to_string_lossy().eq_ignore_ascii_case("apk"))
                            .unwrap_or(false)
                })
                .next()
        });
        let Some(apk_file) = pulled else {
            cleanup(&tmp_dir);
            return None;
        };

        let best = best_launcher_png(&apk_file);
        cleanup(&tmp_dir);
        let data = best?;
        if std::fs::write(cache_file, &data).is_err() {
            return None;
        }
        load_png(cache_file)
    }
}

fn best_launcher_png(apk_file: &Path) -> Option<Vec<u8>> {
    let file = std::fs::File::open(apk_file).ok()?;
    let mut archive = zip::ZipArchive::new(file).ok()?;
    let mut best: Option<Vec<u8>> = None;
    for i in 0..archive.len() {
        let Ok(mut entry) = archive.by_index(i) else {
            continue;
        };
        let name = entry.name().to_string();
        let lower = name.to_lowercase();
        if !lower.ends_with(".png") {
            continue;
        }
        // Only launcher icons: ic_launcher / icon; skip adaptive layers.
        if !(lower.contains("ic_launcher") || lower.contains("icon")) {
            continue;
        }
        if lower.contains("round")
            || lower.contains("foreground")
            || lower.contains("background")
            || lower.contains("monochrome")
        {
            continue;
        }
        let mut data = Vec::new();
        if entry.read_to_end(&mut data).is_err() {
            continue;
        }
        if !data.is_empty() && best.as_ref().map(|b| data.len() > b.len()).unwrap_or(true) {
            best = Some(data);
        }
    }
    best
}

fn load_png(path: &Path) -> Option<DecodedIcon> {
    let bytes = std::fs::read(path).ok()?;
    let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    if width == 0 || height == 0 {
        return None;
    }
    Some(DecodedIcon {
        rgba: img.into_raw(),
        width: width as usize,
        height: height as usize,
    })
}
