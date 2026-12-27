//! `pm list packages` record and `dumpsys package` text parser.

use regex::Regex;
use std::sync::OnceLock;

#[derive(Clone, Debug, Default)]
pub struct PackageEntry {
    pub package_name: String,
    pub apk_path: String,
}

#[derive(Clone, Debug)]
pub struct DumpInfo {
    pub version_name: String,
    pub enabled: bool,
    pub system_app: bool,
    pub apk_path: String,
    pub first_install_time: String,
    pub last_update_time: String,
}

fn re_version() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"versionName=(?P<v>[^\s]+)").unwrap())
}

fn re_enabled() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?m)^\s*enabled=(?P<v>\d+)").unwrap())
}

fn re_codepath() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?m)^\s*codePath=(?P<p>.+)$").unwrap())
}

fn re_baseapk() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"baseApk=(?P<p>\S+)").unwrap())
}

fn re_first_install() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?m)^\s*firstInstallTime=(?P<v>.+)$").unwrap())
}

fn re_last_update() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?m)^\s*lastUpdateTime=(?P<v>.+)$").unwrap())
}

/// Parse `dumpsys package <pkg>`. Empty/whitespace output returns `None`.
pub fn parse(dump: &str) -> Option<DumpInfo> {
    if dump.trim().is_empty() {
        return None;
    }

    let mut info = DumpInfo {
        version_name: String::new(),
        enabled: true,
        system_app: false,
        apk_path: String::new(),
        first_install_time: String::new(),
        last_update_time: String::new(),
    };

    if let Some(c) = re_version().captures(dump) {
        info.version_name = c["v"].trim().to_string();
    }

    if let Some(c) = re_enabled().captures(dump) {
        if let Ok(en) = c["v"].parse::<i32>() {
            info.enabled = en != 0;
        }
    }

    if let Some(c) = re_codepath().captures(dump) {
        let path = c["p"].trim();
        let lower = path.to_ascii_lowercase();
        info.system_app = ["/system", "/vendor", "/product", "/odm", "/system_ext"]
            .iter()
            .any(|prefix| lower.starts_with(prefix));
        info.apk_path = path.to_string();
    }

    if let Some(c) = re_baseapk().captures(dump) {
        info.apk_path = c["p"].trim().to_string();
    }

    if let Some(c) = re_first_install().captures(dump) {
        info.first_install_time = normalize_time(c["v"].as_ref());
    }

    if let Some(c) = re_last_update().captures(dump) {
        info.last_update_time = normalize_time(c["v"].as_ref());
    }

    Some(info)
}

/// Accept both device date strings (`2026-12-13 10:23:45`) and Unix timestamps
/// in milliseconds. Unrecognized values are returned untouched.
pub fn normalize_time(raw: &str) -> String {
    let v = raw.trim();
    if v.is_empty() {
        return String::new();
    }

    if let Ok(ms) = v.parse::<i64>() {
        if ms > 0 {
            use chrono::{Local, TimeZone};
            if let Some(dt) = Local.timestamp_millis_opt(ms).single() {
                return dt.format("%Y-%m-%d %H:%M").to_string();
            }
            return v.to_string();
        }
    }

    use chrono::NaiveDateTime;
    const FORMATS: &[&str] = &[
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d %H:%M",
        "%Y/%m/%d %H:%M:%S",
        "%Y/%m/%d %H:%M",
    ];
    for fmt in FORMATS {
        if let Ok(dt) = NaiveDateTime::parse_from_str(v, fmt) {
            return dt.format("%Y-%m-%d %H:%M").to_string();
        }
    }
    // Handle strings such as "2026-12-13 10:23:45.123 +0800" by trying the
    // first two whitespace-separated tokens (date + time).
    let parts: Vec<&str> = v.split_whitespace().collect();
    if parts.len() >= 2 {
        let candidate = format!("{} {}", parts[0], parts[1]);
        for fmt in ["%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M:%S%.f"] {
            if let Ok(dt) = NaiveDateTime::parse_from_str(&candidate, fmt) {
                return dt.format("%Y-%m-%d %H:%M").to_string();
            }
        }
    }
    v.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
Packages:
  Package [com.example.app] (abc123):
    appId=10123
    versionName=2.3.4
    codePath=/data/app/~~abc==/com.example.app-xyz==/base.apk
    enabled=1
    firstInstallTime=2026-12-13 10:23:45
    lastUpdateTime=1765602225000
"#;

    #[test]
    fn parses_dump_fields() {
        let info = parse(SAMPLE).unwrap();
        assert_eq!(info.version_name, "2.3.4");
        assert!(info.enabled);
        assert!(!info.system_app);
        assert!(info.apk_path.starts_with("/data/app/~~abc=="));
        assert_eq!(info.first_install_time, "2026-12-13 10:23");
        assert!(!info.last_update_time.is_empty());
    }

    #[test]
    fn system_path_detection() {
        let dump = "versionName=1.0\ncodePath=/product/app/Foo/Foo.apk\nenabled=0\n";
        let info = parse(dump).unwrap();
        assert!(info.system_app);
        assert!(!info.enabled);
        assert!(info.first_install_time.is_empty());
    }

    #[test]
    fn empty_dump_is_none() {
        assert!(parse("  \n").is_none());
    }

    #[test]
    fn timestamp_normalization_falls_back_verbatim() {
        assert_eq!(normalize_time("not-a-date"), "not-a-date");
        assert_eq!(normalize_time("2026-12-13 10:23:45"), "2026-12-13 10:23");
    }
}
