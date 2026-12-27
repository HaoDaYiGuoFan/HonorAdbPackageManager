//! Package detail loader: permissions, storage, traffic and startup controls.
//! Ported from PackageDetailService.cs (MagicOS real-device data sources):
//!   dumpsys package / pm list permissions -g -f / dumpsys diskstats /
//!   dumpsys netstats / appops get / dumpsys deviceidle whitelist.

use crate::models::{
    PackageDetail, PackageItem, PermLevel, PermissionItem, StartupControlItem, StartupToggleKind,
    StartupTone, ToggleMode,
};
use crate::services::adb_service::{AdbResult, AdbService};
use crate::services::permission_descriptions;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

const SPECIAL_APP_OPS: &[(&str, &str)] = &[
    ("SYSTEM_ALERT_WINDOW", "android.permission.SYSTEM_ALERT_WINDOW"),
    ("WRITE_SETTINGS", "android.permission.WRITE_SETTINGS"),
];

/// protectionLevel cache: serial -> permission -> (level, label, description).
type LevelMap = HashMap<String, (String, String, String)>;

fn level_cache() -> &'static Mutex<HashMap<String, LevelMap>> {
    static CACHE: OnceLock<Mutex<HashMap<String, LevelMap>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Invalidate the cached permission table (useful after reconnecting a device
/// with a different ROM / OS version).
pub fn clear_permission_cache(serial: &str) {
    level_cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(serial);
}

/// `pm grant/revoke` / `appops set` success heuristic: success prints nothing
/// (or "Success"); failures print Exception / Failure / not allowed / ...
pub fn is_perm_op_success(r: &AdbResult) -> bool {
    let outp = r.combined().to_lowercase();
    r.exit_code == 0
        && ![
            "exception",
            "failure",
            "not allowed",
            "not revoking",
            "not granting",
            "not permitted",
            "bad argument",
            "unknown",
            "denied",
        ]
        .iter()
        .any(|k| outp.contains(k))
}

/// Load everything shown in the detail dialog (about 4-7 adb commands).
pub fn load(adb: &AdbService, serial: &str, item: &PackageItem) -> PackageDetail {
    let dump = adb.shell(
        serial,
        &format!("dumpsys package {}", item.package_name),
        20_000,
    );
    let pkg = parse_package_dump(&dump.stdout);
    let levels = get_permission_levels(adb, serial, &dump.stdout);

    let disk = adb.shell(serial, "dumpsys diskstats", 30_000);
    let sizes = parse_disk_stats(&disk.stdout, &item.package_name);

    let net = adb.shell(serial, "dumpsys netstats", 30_000);
    let (rx, tx, traffic_ok) = parse_net_stats(&net.stdout, pkg.app_id, &pkg.users);

    let op_bg = adb.shell(serial, &format!("appops get {} RUN_IN_BACKGROUND", item.package_name), 20_000);
    let op_bg_any = adb.shell(
        serial,
        &format!("appops get {} RUN_ANY_IN_BACKGROUND", item.package_name),
        20_000,
    );
    let idle = adb.shell(serial, "dumpsys deviceidle whitelist", 15_000);

    // Current special-permission (overlay / write settings) state from appops.
    let mut app_op_modes: HashMap<String, String> = HashMap::new();
    for (op, perm) in SPECIAL_APP_OPS {
        if pkg.requested.iter().any(|p| p == perm) {
            let r = adb.shell(
                serial,
                &format!("appops get {} {op}", item.package_name),
                20_000,
            );
            app_op_modes.insert((*op).to_string(), parse_app_op_mode(&r.stdout, op));
        }
    }

    let groups = build_permission_groups(&pkg, &levels, &app_op_modes);

    let doze_whitelisted = idle.stdout.lines().any(|l| {
        l.trim()
            .to_lowercase()
            .ends_with(&item.package_name.to_lowercase())
    });

    PackageDetail {
        app_label: item.app_label.clone(),
        package_name: item.package_name.clone(),
        version_name: item.version_name.clone(),
        status_display: item.status_display().to_string(),
        groups,
        storage_available: sizes.is_some(),
        app_size_text: sizes.map(|s| crate::models::format_size(s.0)).unwrap_or_else(|| "—".into()),
        data_size_text: sizes.map(|s| crate::models::format_size(s.1)).unwrap_or_else(|| "—".into()),
        cache_size_text: sizes.map(|s| crate::models::format_size(s.2)).unwrap_or_else(|| "—".into()),
        total_size_text: sizes
            .map(|s| crate::models::format_size(s.0 + s.1 + s.2))
            .unwrap_or_else(|| "—".into()),
        traffic_available: traffic_ok,
        rx_text: if traffic_ok { crate::models::format_size(rx) } else { "—".into() },
        tx_text: if traffic_ok { crate::models::format_size(tx) } else { "—".into() },
        total_traffic_text: if traffic_ok {
            crate::models::format_size(rx + tx)
        } else {
            "—".into()
        },
        startup_controls: build_startup_controls(item, &dump.stdout, &op_bg.stdout, &op_bg_any.stdout, doze_whitelisted),
    }
}

// ───────────────────────── Permissions ─────────────────────────

#[derive(Clone, Debug, Default)]
pub struct PkgDump {
    pub requested: Vec<String>,
    pub install: HashMap<String, bool>,
    pub runtime: HashMap<String, bool>,
    pub app_id: i32,
    pub users: Vec<i32>,
}

fn re_user() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\s*User (\d+):").unwrap())
}

fn re_granted() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^([\w.]+):\s*granted=(true|false)").unwrap())
}

fn re_appop_grants() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^([\w.]+):\s*granted=(true|false)").unwrap())
}

/// Parse `dumpsys package <pkg>`: requested/install/runtime permissions,
/// appId and user list.
pub fn parse_package_dump(text: &str) -> PkgDump {
    let mut out = PkgDump::default();
    let mut section: Option<&str> = None;
    // `None` = top-level (current user) sections, `Some(uid)` = inside a
    // per-user `User N:` block.
    let mut current_user: Option<i32> = None;
    let mut top_runtime: HashMap<String, bool> = HashMap::new();

    for raw in text.split('\n') {
        let line = raw.trim_end_matches('\r');
        let trimmed_start = line.trim_start();
        if trimmed_start.starts_with("appId=") {
            if let Some((_, v)) = line.split_once('=') {
                out.app_id = v.trim().parse().unwrap_or(out.app_id);
            }
        }
        if let Some(c) = re_user().captures(line) {
            if let Ok(u) = c[1].parse::<i32>() {
                out.users.push(u);
                current_user = Some(u);
            }
            section = None; // runtime permissions repeat per user block
            continue;
        }
        let trimmed = line.trim();
        if trimmed == "requested permissions:" {
            section = Some("requested");
            current_user = None;
            continue;
        }
        if trimmed == "install permissions:" {
            section = Some("install");
            current_user = None;
            continue;
        }
        if trimmed == "runtime permissions:" {
            section = Some("runtime");
            continue;
        }
        if trimmed.is_empty() {
            if section == Some("requested") {
                section = None;
            }
            continue;
        }
        match section {
            Some("requested") => {
                if trimmed.ends_with(':') || trimmed.starts_with("User ") {
                    section = None;
                    continue;
                }
                if trimmed.contains(' ') || !trimmed.contains('.') {
                    section = None;
                    continue;
                }
                out.requested.push(trimmed.to_string());
            }
            Some("install") | Some("runtime") => {
                let Some(c) = re_granted().captures(trimmed) else {
                    if !trimmed.starts_with("android.")
                        && !trimmed.starts_with("com.")
                        && !trimmed.contains(".permission.")
                    {
                        section = None;
                    }
                    continue;
                };
                let key = c[1].to_string();
                let granted = &c[2] == "true";
                match (section, current_user) {
                    (Some("install"), _) => {
                        out.install.entry(key).or_insert(granted);
                    }
                    // Top-level runtime section reflects the active user: it wins.
                    (Some("runtime"), None) => {
                        top_runtime.insert(key, granted);
                    }
                    // Per-user block: only the main user is relevant, and only
                    // when the top-level section did not list the permission.
                    (Some("runtime"), Some(0)) => {
                        out.runtime.entry(key).or_insert(granted);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    for (k, v) in top_runtime {
        out.runtime.insert(k, v);
    }

    if !out.users.contains(&0) {
        out.users.insert(0, 0);
    }
    let mut seen = HashSet::new();
    out.users.retain(|u| seen.insert(*u));
    out
}

fn get_permission_levels(adb: &AdbService, serial: &str, _package_dump: &str) -> LevelMap {
    if let Some(cached) = level_cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(serial)
    {
        return cached.clone();
    }
    let r = adb.shell(serial, "pm list permissions -g -f", 30_000);
    let map = parse_permission_levels(&r.stdout);
    if !map.is_empty() {
        level_cache()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(serial.to_string(), map.clone());
    }
    map
}

/// Parse `pm list permissions -g -f`:
/// `+ permission:xxx` / `label:` / `description:` / `protectionLevel:`.
pub fn parse_permission_levels(text: &str) -> LevelMap {
    let mut levels: HashMap<String, String> = HashMap::new();
    let mut labels: HashMap<String, String> = HashMap::new();
    let mut descs: HashMap<String, String> = HashMap::new();
    let mut current: Option<String> = None;
    for raw in text.split('\n') {
        let line = raw.trim_end_matches('\r').trim();
        if let Some(rest) = line.strip_prefix("+ permission:") {
            current = Some(rest.trim().to_string());
        } else if let Some(cur) = current.as_ref() {
            if let Some(level) = line.strip_prefix("protectionLevel:") {
                levels.insert(cur.clone(), level.trim().to_string());
                current = None;
            } else if let Some(label) = line.strip_prefix("label:") {
                let label = label.trim();
                if !label.is_empty() && label != "null" {
                    labels.insert(cur.clone(), label.to_string());
                }
            } else if let Some(desc) = line.strip_prefix("description:") {
                let desc = desc.trim();
                if !desc.is_empty() && desc != "null" {
                    descs.insert(cur.clone(), desc.to_string());
                }
            }
        }
    }
    levels
        .into_iter()
        .map(|(k, level)| {
            let label = labels.get(&k).cloned().unwrap_or_default();
            let desc = descs.get(&k).cloned().unwrap_or_default();
            (k, (level, label, desc))
        })
        .collect()
}

pub fn map_level(protection: Option<&str>) -> PermLevel {
    let Some(p) = protection else {
        return PermLevel::Unknown;
    };
    if p.is_empty() {
        return PermLevel::Unknown;
    }
    let first = p.split('|').next().unwrap_or("").trim();
    match first {
        "dangerous" => PermLevel::Dangerous,
        "normal" => PermLevel::Normal,
        "signature" | "signatureOrSystem" => PermLevel::Signature,
        "development" => PermLevel::Development,
        _ => PermLevel::Unknown,
    }
}

fn build_permission_groups(
    pkg: &PkgDump,
    levels: &LevelMap,
    app_op_modes: &HashMap<String, String>,
) -> Vec<(PermLevel, Vec<PermissionItem>)> {
    let mut items: Vec<PermissionItem> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for name in &pkg.requested {
        if !seen.insert(name.as_str()) {
            continue;
        }
        let (level_raw, mut label, mut desc) = match levels.get(name) {
            Some((lv, lb, de)) => (Some(lv.as_str()), lb.clone(), de.clone()),
            None => (None, String::new(), String::new()),
        };
        let mut level = map_level(level_raw);

        if let Some((zh_label, zh_desc)) = permission_descriptions::try_get(name) {
            if !zh_label.is_empty() {
                label = zh_label;
            }
            if !zh_desc.is_empty() {
                desc = zh_desc;
            }
        }
        if desc.is_empty() {
            desc = permission_descriptions::fallback(name);
        }
        // privileged / knownSigner etc. belong to the signature/system block.
        if level == PermLevel::Unknown && level_raw.is_some() {
            level = PermLevel::Signature;
        }

        let special_op = SPECIAL_APP_OPS
            .iter()
            .find(|(_, perm)| *perm == name.as_str())
            .map(|(op, _)| *op);
        let mut granted;
        let can_toggle;
        let toggle_mode;
        let mut op_name = String::new();
        if let Some(op) = special_op {
            if let Some(mode) = app_op_modes.get(op).filter(|m| m.as_str() != "unknown") {
                granted = mode.contains("allow");
                can_toggle = true;
                toggle_mode = ToggleMode::AppOp;
                op_name = op.to_string();
            } else {
                granted = pkg.install.get(name).copied().unwrap_or(false)
                    || pkg.runtime.get(name).copied().unwrap_or(false);
                can_toggle = pkg.runtime.contains_key(name);
                toggle_mode = if can_toggle { ToggleMode::Pm } else { ToggleMode::None };
            }
        } else {
            granted = pkg.install.get(name).copied().unwrap_or(false)
                || pkg.runtime.get(name).copied().unwrap_or(false);
            can_toggle = pkg.runtime.contains_key(name);
            toggle_mode = if can_toggle { ToggleMode::Pm } else { ToggleMode::None };
        }
        // Silence "unused assignment" style warnings without changing semantics.
        let _ = &mut granted;

        items.push(PermissionItem {
            name: name.clone(),
            label,
            description: desc,
            level,
            granted,
            can_toggle,
            toggle_mode,
            op_name,
        });
    }

    let order = [
        PermLevel::Dangerous,
        PermLevel::Signature,
        PermLevel::Normal,
        PermLevel::Development,
        PermLevel::Unknown,
    ];
    let mut groups = Vec::new();
    for lv in order {
        let mut list: Vec<PermissionItem> = items
            .iter()
            .filter(|i| i.level == lv)
            .cloned()
            .collect();
        if list.is_empty() {
            continue;
        }
        list.sort_by(|a, b| a.name.cmp(&b.name));
        groups.push((lv, list));
    }
    groups
}

// ───────────────────────── Storage ─────────────────────────

fn find_array_line<'a>(text: &'a str, key: &str) -> &'a str {
    text.split('\n')
        .find(|l| l.trim_start().starts_with(key))
        .unwrap_or("")
}

fn array_body(line: &str) -> &str {
    match line.find('[') {
        Some(i) => line[i + 1..].trim_end_matches([']', '\r']),
        None => "",
    }
}

fn parse_string_array(line: &str) -> Vec<String> {
    if !line.contains('[') {
        return Vec::new();
    }
    array_body(line)
        .split(',')
        .map(|x| x.trim().trim_matches('"').to_string())
        .collect()
}

fn parse_long_array(line: &str) -> Vec<i64> {
    if !line.contains('[') {
        return Vec::new();
    }
    array_body(line)
        .split(',')
        .map(|x| x.trim().parse::<i64>().unwrap_or(0))
        .collect()
}

/// Parse `dumpsys diskstats` parallel arrays.
/// Returns `(app, data, cache)` in bytes.
pub fn parse_disk_stats(text: &str, package_name: &str) -> Option<(i64, i64, i64)> {
    let names = parse_string_array(find_array_line(text, "Package Names:"));
    let app = parse_long_array(find_array_line(text, "App Sizes:"));
    let data = parse_long_array(find_array_line(text, "App Data Sizes:"));
    let cache = parse_long_array(find_array_line(text, "Cache Sizes:"));
    let idx = names
        .iter()
        .position(|n| n.eq_ignore_ascii_case(package_name))?;
    if app.len() <= idx {
        return None;
    }
    Some((
        app[idx],
        data.get(idx).copied().unwrap_or(0),
        cache.get(idx).copied().unwrap_or(0),
    ))
}

// ───────────────────────── Traffic ─────────────────────────

/// Parse `mAppUidStatsMap` in `dumpsys netstats` (since-boot cumulative,
/// Wi-Fi + mobile). `(rx, tx, matched)`.
pub fn parse_net_stats(text: &str, app_id: i32, users: &[i32]) -> (i64, i64, bool) {
    if app_id <= 0 {
        return (0, 0, false);
    }
    let mut candidates: HashSet<i32> = HashSet::new();
    candidates.insert(app_id);
    for u in users {
        if *u > 0 {
            candidates.insert(u * 100_000 + app_id);
        }
    }
    let mut rx = 0i64;
    let mut tx = 0i64;
    let mut in_map = false;
    let mut hit = false;
    for raw in text.split('\n') {
        let line = raw.trim();
        if line == "mAppUidStatsMap:" {
            in_map = true;
            continue;
        }
        if !in_map {
            continue;
        }
        if line.starts_with("mStatsMap") || line.is_empty() {
            break;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 5 {
            continue;
        }
        let Ok(uid) = parts[0].parse::<i32>() else {
            continue;
        };
        if !candidates.contains(&uid) {
            continue;
        }
        hit = true;
        rx += parts[1].parse::<i64>().unwrap_or(0);
        tx += parts[3].parse::<i64>().unwrap_or(0);
    }
    (rx, tx, hit)
}

// ───────────────────────── Startup controls ─────────────────────────

fn parse_app_op_mode(output: &str, op_name: &str) -> String {
    let prefix = format!("{op_name}:");
    for raw in output.split('\n') {
        let line = raw.trim();
        if let Some(rest) = line.strip_prefix(&prefix) {
            return rest.split(';').next().unwrap_or("").trim().to_string();
        }
    }
    if output.to_lowercase().contains("default mode:") {
        if let Ok(re) = Regex::new(r"Default mode:\s*(\w+)") {
            if let Some(c) = re.captures(output) {
                return format!("default ({})", &c[1]);
            }
        }
        return "default".to_string();
    }
    "unknown".to_string()
}

pub fn full_class(component: &str, pkg: &str) -> String {
    let cls = match component.split_once('/') {
        Some((_, c)) => c,
        None => return component.to_string(),
    };
    if let Some(rest) = cls.strip_prefix('.') {
        return format!("{pkg}.{rest}");
    }
    if cls.starts_with(&format!("{pkg}.")) {
        return cls.to_string();
    }
    format!("{pkg}.{cls}")
}

/// Parse boot receivers (`BOOT_COMPLETED` / `LOCKED_BOOT_COMPLETED`) and the
/// main user's `disabledComponents` list from `dumpsys package`.
pub fn parse_boot_receivers(text: &str, pkg: &str) -> (Vec<String>, HashSet<String>) {
    let mut comps: Vec<String> = Vec::new();
    let mut disabled: HashSet<String> = HashSet::new();
    let mut resolver_base: Option<usize> = None;
    let mut resolver_done = false;
    let mut current_action: Option<String> = None;
    let mut disabled_base: Option<usize> = None;
    let mut disabled_captured = false;
    let pkg_prefix = format!("{pkg}/");

    for raw in text.split('\n') {
        let line = raw.trim_end_matches('\r');
        let t = line.trim();
        let indent = line.len() - line.trim_start().len();

        if !resolver_done {
            let Some(base) = resolver_base else {
                if t == "Receiver Resolver Table:" {
                    resolver_base = Some(indent);
                }
                continue;
            };
            if t.is_empty() {
                continue;
            }
            // A line at or left of the table's own indentation starts the next
            // top-level section: the resolver table has ended.
            if indent <= base {
                resolver_done = true;
                resolver_base = None;
                current_action = None;
                // fall through: this line may be inside a later section.
            } else {
                if t.ends_with(':') {
                    current_action = Some(t.trim_end_matches(':').to_string());
                    continue;
                }
                if matches!(
                    current_action.as_deref(),
                    Some("android.intent.action.BOOT_COMPLETED")
                        | Some("android.intent.action.LOCKED_BOOT_COMPLETED")
                ) {
                    let parts: Vec<&str> = t.split_whitespace().collect();
                    if parts.len() >= 2 && parts[1].starts_with(&pkg_prefix) {
                        comps.push(parts[1].to_string());
                    }
                }
                continue;
            }
        }

        // After the resolver section: capture the first disabledComponents list
        // (main user block; secondary-user lists are ignored).
        if !disabled_captured && !t.is_empty() {
            if let Some(base) = disabled_base {
                if indent <= base {
                    disabled_base = None;
                    disabled_captured = true;
                } else {
                    disabled.insert(t.to_string());
                    continue;
                }
            }
            if t == "disabledComponents:" {
                disabled_base = Some(indent);
            }
        }
    }

    let mut seen = HashSet::new();
    comps.retain(|c| seen.insert(c.clone()));
    (comps, disabled)
}

fn build_startup_controls(
    item: &PackageItem,
    pkg_dump: &str,
    op_bg_out: &str,
    op_bg_any_out: &str,
    doze_whitelisted: bool,
) -> Vec<StartupControlItem> {
    let (boot_comps, boot_disabled) = parse_boot_receivers(pkg_dump, &item.package_name);
    let mut list: Vec<StartupControlItem> = Vec::new();

    list.push(StartupControlItem {
        title: "自动管理（MagicOS）".into(),
        value_text: "状态不可读（存储于系统私有存储）".into(),
        tone: StartupTone::Muted,
        note: "请在手机 设置→应用→应用启动管理 查看；真机实测切换开关时设置表/appops/组件状态均无变化".into(),
        has_toggle: false,
        toggle_on: false,
        toggle_kind: StartupToggleKind::None,
        toggle_hint: String::new(),
        components: Vec::new(),
    });

    if boot_comps.is_empty() {
        list.push(StartupControlItem {
            title: "允许自启动（开机广播）".into(),
            value_text: "该应用无开机广播接收器（系统层面无法开机自启）".into(),
            tone: StartupTone::Muted,
            note: "未声明 BOOT_COMPLETED/LOCKED_BOOT_COMPLETED 接收器".into(),
            has_toggle: false,
            toggle_on: false,
            toggle_kind: StartupToggleKind::None,
            toggle_hint: String::new(),
            components: Vec::new(),
        });
    } else {
        let enabled_count = boot_comps
            .iter()
            .filter(|c| !boot_disabled.contains(&full_class(c, &item.package_name)))
            .count();
        let all_enabled = enabled_count == boot_comps.len();
        list.push(StartupControlItem {
            title: "允许自启动（开机广播）".into(),
            value_text: if all_enabled {
                format!("允许（{} 个开机接收器已启用）", boot_comps.len())
            } else {
                format!(
                    "已禁止（{}/{} 个接收器已禁用）",
                    boot_comps.len() - enabled_count,
                    boot_comps.len()
                )
            },
            tone: if all_enabled { StartupTone::Warn } else { StartupTone::Safe },
            note: "Android 层等效控制：禁用/启用 BOOT_COMPLETED 接收器组件（pm disable-user/enable）".into(),
            has_toggle: true,
            toggle_on: all_enabled,
            toggle_kind: StartupToggleKind::Boot,
            toggle_hint: "开关=允许/禁止开机自启（组件级，可随时恢复）".into(),
            components: boot_comps.clone(),
        });
    }

    list.push(StartupControlItem {
        title: "允许关联启动（被其他应用拉起）".into(),
        value_text: "MagicOS 私有开关，ADB 不可读写".into(),
        tone: StartupTone::Muted,
        note: "标准 Android 无对应控制点；请在手机 设置→应用→应用启动管理 查看/调整".into(),
        has_toggle: false,
        toggle_on: false,
        toggle_kind: StartupToggleKind::None,
        toggle_hint: String::new(),
        components: Vec::new(),
    });

    let mode_any = if op_bg_any_out.to_lowercase().contains("unknown operation") {
        "unknown".to_string()
    } else {
        parse_app_op_mode(op_bg_any_out, "RUN_ANY_IN_BACKGROUND")
    };
    let bg_allowed: Option<bool> = if mode_any == "unknown" {
        None
    } else {
        Some(mode_any.contains("allow"))
    };
    let mode_bg = parse_app_op_mode(op_bg_out, "RUN_IN_BACKGROUND");
    match bg_allowed {
        None => {
            let (text, _) = describe_bg_mode(&mode_bg, None);
            list.push(StartupControlItem {
                title: "允许后台活动（RUN_ANY_IN_BACKGROUND）".into(),
                value_text: "该系统不支持此 appops 操作".into(),
                tone: StartupTone::Muted,
                note: format!("RUN_IN_BACKGROUND 模式：{text}"),
                has_toggle: false,
                toggle_on: false,
                toggle_kind: StartupToggleKind::None,
                toggle_hint: String::new(),
                components: Vec::new(),
            });
        }
        Some(allowed) => {
            list.push(StartupControlItem {
                title: "允许后台活动（RUN_ANY_IN_BACKGROUND）".into(),
                value_text: if allowed { "允许（默认）" } else { "禁止" }.into(),
                tone: if allowed { StartupTone::Warn } else { StartupTone::Safe },
                note: format!(
                    "Android 层等效控制（appops set allow/deny）；{}",
                    if mode_bg.contains("deny") {
                        "注意 RUN_IN_BACKGROUND 已被显式禁止"
                    } else {
                        "MagicOS「后台活动」开关不可读，此处为标准层等效开关"
                    }
                ),
                has_toggle: true,
                toggle_on: allowed,
                toggle_kind: StartupToggleKind::AppOpsBg,
                toggle_hint: "开关=允许/禁止后台活动（appops；禁止后推送/下载等后台行为将被拦截）".into(),
                components: Vec::new(),
            });
        }
    }

    list.push(StartupControlItem {
        title: "电池优化白名单".into(),
        value_text: if doze_whitelisted {
            "在白名单内（后台不受 Doze 限制）".into()
        } else {
            "不在白名单".into()
        },
        tone: if doze_whitelisted { StartupTone::Warn } else { StartupTone::Muted },
        note: "dumpsys deviceidle whitelist".into(),
        has_toggle: false,
        toggle_on: false,
        toggle_kind: StartupToggleKind::None,
        toggle_hint: String::new(),
        components: Vec::new(),
    });

    list
}

fn describe_bg_mode(mode: &str, _mode_any: Option<&str>) -> (String, StartupTone) {
    let m = if mode.starts_with("default") { "allow" } else { mode };
    let (text, tone) = match m {
        "allow" => ("允许（默认）", StartupTone::Warn),
        "ignore" => ("受限（系统忽略后台启动）", StartupTone::Muted),
        "foreground" => ("受限（仅前台可用）", StartupTone::Muted),
        "deny" => ("禁止", StartupTone::Danger),
        other => (other, StartupTone::Muted),
    };
    (text.to_string(), tone)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DUMP: &str = r#"
Packages:
  Package [com.example.app] (abc):
    appId=10123
    User 0: ceDataInode=1 installed=true
      runtime permissions:
        android.permission.CAMERA: granted=true, flags=[ USER_SET ]
    requested permissions:
      android.permission.INTERNET
      android.permission.CAMERA
      android.permission.SYSTEM_ALERT_WINDOW
      com.example.CUSTOM
    install permissions:
      android.permission.INTERNET: granted=true
    runtime permissions:
      android.permission.CAMERA: granted=false
    User 999: ceDataInode=2
      runtime permissions:
        android.permission.CAMERA: granted=true
Receiver Resolver Table:
  Non-Data Actions:
      android.intent.action.BOOT_COMPLETED:
        1234567 com.example.app/.BootReceiver filter abc
      android.intent.action.LOCKED_BOOT_COMPLETED:
        2345678 com.example.app/com.example.app.LockedReceiver filter def
      android.intent.action.OTHER:
        3456789 com.example.app/.OtherReceiver filter ghi
Package Changes:
  User 0: 
    disabledComponents:
      com.example.app/.BootReceiver
    enabledComponents:
    otherField: 1
"#;

    #[test]
    fn parse_dump_sections() {
        let pkg = parse_package_dump(DUMP);
        assert_eq!(pkg.app_id, 10123);
        assert_eq!(pkg.users, vec![0, 999]);
        assert_eq!(pkg.requested.len(), 4);
        assert!(pkg.install.get("android.permission.INTERNET").copied().unwrap_or(false));
        assert_eq!(pkg.runtime.get("android.permission.CAMERA"), Some(&false));
    }

    #[test]
    fn boot_receivers_and_disabled_components() {
        let (comps, disabled) = parse_boot_receivers(DUMP, "com.example.app");
        assert_eq!(comps, vec!["com.example.app/.BootReceiver", "com.example.app/com.example.app.LockedReceiver"]);
        assert!(disabled.contains("com.example.app/.BootReceiver"));
        assert_eq!(full_class("com.example.app/.BootReceiver", "com.example.app"), "com.example.app.BootReceiver");
        assert_eq!(full_class("com.example.app/com.example.app.LockedReceiver", "com.example.app"), "com.example.app.LockedReceiver");
    }

    #[test]
    fn diskstats_arrays() {
        let text = "Latency: 1\nPackage Names: [com.a, com.example.app, com.b]\nApp Sizes: [100, 2048, 300]\nApp Data Sizes: [1, 4096, 2]\nCache Sizes: [0, 512, 0]\n";
        assert_eq!(parse_disk_stats(text, "com.example.app"), Some((2048, 4096, 512)));
        assert_eq!(parse_disk_stats(text, "com.missing"), None);
    }

    #[test]
    fn netstats_app_uid_map() {
        let text = "mAppUidStatsMap: OK\nmAppUidStatsMap:\n10123 1000 2 500 3\n110123 4000 4 2500 5\n999 1 1 1 1\nmStatsMapA:\n";
        assert_eq!(parse_net_stats(text, 10123, &[0, 1]), (5000, 3000, true));
        assert_eq!(parse_net_stats(text, 42, &[0]), (0, 0, false));
    }

    #[test]
    fn appop_mode_parsing() {
        assert_eq!(parse_app_op_mode("RUN_ANY_IN_BACKGROUND: allow; time=+1s ago\n", "RUN_ANY_IN_BACKGROUND"), "allow");
        assert_eq!(parse_app_op_mode("Default mode: deny\n", "RUN_IN_BACKGROUND"), "default (deny)");
        assert_eq!(parse_app_op_mode("No operations.\n", "RUN_IN_BACKGROUND"), "unknown");
    }

    #[test]
    fn permission_levels_parsing() {
        let text = "+ permission:android.permission.CAMERA\n  label: take pictures\n  description: Allows access\n  protectionLevel: dangerous\n+ permission:android.permission.INTERNET\n  protectionLevel: normal\n";
        let map = parse_permission_levels(text);
        assert_eq!(map.get("android.permission.CAMERA").unwrap().0, "dangerous");
        assert_eq!(map.get("android.permission.CAMERA").unwrap().1, "take pictures");
        assert_eq!(map.get("android.permission.INTERNET").unwrap().0, "normal");
    }

    #[test]
    fn perm_op_success_rejects_soft_denials() {
        let ok = |code, out: &str| crate::services::adb_service::AdbResult {
            exit_code: code,
            stdout: out.to_string(),
            stderr: String::new(),
        };
        assert!(is_perm_op_success(&ok(0, "")));
        assert!(!is_perm_op_success(&ok(0, "Not revoking android.permission.CAMERA: not granted")));
        assert!(!is_perm_op_success(&ok(0, "Operation not allowed: permission is fixed")));
        assert!(!is_perm_op_success(&ok(1, "Error: unknown permission")));
    }
}
