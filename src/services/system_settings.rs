//! Android `settings get/put/delete` wrapper (global / system / secure) with
//! read-back verification. Every write is confirmed by reading the value back;
//! a mismatch is reported as an error instead of pretending success.

use crate::services::adb_service::AdbService;
use std::sync::Arc;

#[derive(Clone, Debug, Default)]
pub struct SettingsResult {
    pub ok: bool,
    pub value: String,
    pub error: String,
}

impl SettingsResult {
    fn fail(error: impl Into<String>) -> Self {
        Self {
            ok: false,
            value: String::new(),
            error: error.into(),
        }
    }
}

pub struct SystemSettingsService {
    adb: Arc<AdbService>,
}

impl SystemSettingsService {
    pub fn new(adb: Arc<AdbService>) -> Self {
        Self { adb }
    }

    pub fn get(&self, serial: &str, space: &str, key: &str) -> SettingsResult {
        let r = self
            .adb
            .shell(serial, &format!("settings get {space} {key}"), 10_000);
        if !r.ok() {
            return SettingsResult::fail(r.stderr.trim().to_string());
        }
        let val = r.stdout.trim().to_string();
        SettingsResult {
            ok: true,
            value: if val == "null" { String::new() } else { val },
            error: String::new(),
        }
    }

    pub fn put(&self, serial: &str, space: &str, key: &str, value: &str) -> SettingsResult {
        let r = self
            .adb
            .shell(serial, &format!("settings put {space} {key} {value}"), 10_000);
        if !r.ok() {
            return SettingsResult::fail(r.stderr.trim().to_string());
        }
        let check = self.get(serial, space, key);
        if check.value != value {
            let shown = if check.value.is_empty() {
                "空"
            } else {
                check.value.as_str()
            };
            return SettingsResult::fail(format!(
                "写入后回读不一致（读到：{shown}）——系统可能限制了该设置项"
            ));
        }
        SettingsResult {
            ok: true,
            value: value.to_string(),
            error: String::new(),
        }
    }

    pub fn delete(&self, serial: &str, space: &str, key: &str) -> SettingsResult {
        let r = self
            .adb
            .shell(serial, &format!("settings delete {space} {key}"), 10_000);
        if !r.ok() {
            return SettingsResult::fail(r.stderr.trim().to_string());
        }
        let check = self.get(serial, space, key);
        if !check.value.is_empty() {
            return SettingsResult::fail(format!(
                "删除后回读仍有值（{}）——系统可能限制了该设置项",
                check.value
            ));
        }
        SettingsResult {
            ok: true,
            value: String::new(),
            error: String::new(),
        }
    }

    /// Write the AOSP status-bar icon blacklist (`secure/icon_blacklist`).
    /// Clearing requires passing an explicit empty string argument.
    pub fn put_icon_blacklist(&self, serial: &str, csv: &str) -> SettingsResult {
        let arg = if csv.is_empty() { "\"\"" } else { csv };
        let r = self.adb.shell(
            serial,
            &format!("settings put secure icon_blacklist {arg}"),
            10_000,
        );
        if !r.ok() {
            return SettingsResult::fail(r.stderr.trim().to_string());
        }
        let check = self.get(serial, "secure", "icon_blacklist");
        if check.value != csv {
            return SettingsResult::fail(format!("写入后回读不一致（读到：{}）", check.value));
        }
        SettingsResult {
            ok: true,
            value: csv.to_string(),
            error: String::new(),
        }
    }

    pub fn get_prop(&self, serial: &str, prop: &str) -> String {
        let r = self.adb.shell(serial, &format!("getprop {prop}"), 10_000);
        if r.ok() {
            r.stdout.trim().to_string()
        } else {
            String::new()
        }
    }

    pub fn get_current_refresh_rate(&self, serial: &str) -> String {
        let r = self.adb.shell(
            serial,
            "dumpsys display | grep -E 'mActiveModeId|refreshRate|fps' | head -5",
            10_000,
        );
        r.stdout.trim().to_string()
    }

    pub fn get_resolution(&self, serial: &str) -> String {
        let r = self.adb.shell(serial, "wm size", 10_000);
        r.stdout
            .lines()
            .find(|l| l.contains("Physical size") || l.contains("Override size"))
            .map(|l| l.trim().to_string())
            .unwrap_or_default()
    }
}
