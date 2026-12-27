//! Background workers. Every long-running adb operation runs on a worker
//! thread and reports back through a single crossbeam channel (`Msg`); the UI
//! thread never blocks on adb.

use crate::models::*;
use crate::services::adb_service::{AdbResult, AdbService};
use crate::services::dump_parser;
use crate::services::icon_service::{DecodedIcon, IconCacheService};
use crate::services::knowledge::KnowledgeService;
use crate::services::log_service::LogService;
use crate::services::malicious::MaliciousService;
use crate::services::package_detail;
use crate::services::performance;
use crate::services::system_settings::SystemSettingsService;
use crate::services::tweaks_data::{ANIM_DEFS, ICON_DEFS, QUICK_DEFS};
use chrono::{Datelike, Local, TimeZone};
use crossbeam_channel::Sender;
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Uninstall,
    Disable,
    Enable,
}

pub enum Msg {
    DeviceScanDone(Vec<DeviceInfo>),
    DeviceSelected(Result<DeviceInfo, String>),
    PackagesProgress { done: usize, total: usize },
    PackagesLoaded { items: Vec<PackageItem> },
    PackagesFailed(String),
    ActionDone { package: String, kind: ActionKind, ok: bool, reason: String },
    BackupDone { package: String, ok: bool, message: String, dir: String },
    WirelessDone { addr: String, ok: bool, output: String, diag: String },
    PairDone { pair_addr: String, connect_addr: String, pair_ok: bool, pair_msg: String, connect_ok: bool, connect_msg: String },
    Disconnected,
    DetailLoaded { package: String, result: Result<PackageDetail, String> },
    DetailOpDone { package: String, ok: bool, message: String },
    IconLoaded { package: String, icon: Option<DecodedIcon> },
    TweakReadDone(TweakReadResult),
    TweakOpDone { target: TweakTarget, result: Result<String, String> },
    MonitorStatus(StatusSnapshot),
    ForegroundProbe(Option<String>),
    MonitorSample(PerformanceSample),
    MonitorSamplerStopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TweakTarget {
    Anim,
    Timeout,
    RefreshRange,
    LockHz,
    RestoreSmart,
    StatusBarApply,
    StatusBarRestore,
    Quick(usize),
}

pub struct TweakReadResult {
    pub aosp_version: String,
    pub build_info: String,
    pub resolution: String,
    pub current_refresh: String,
    pub anim_values: Vec<(String, String)>,
    pub timeout_status: String,
    pub icon_states: Vec<(bool, bool)>,
    pub quick_states: Vec<(bool, bool)>,
}

#[derive(Clone, Debug)]
pub struct StatusBarChange {
    pub index: usize,
    pub checked: bool,
}

fn spawn<F: FnOnce() + Send + 'static>(f: F) {
    std::thread::spawn(f);
}

// ───────────────────────── Device ─────────────────────────

pub fn spawn_scan_devices(adb: Arc<AdbService>, tx: Sender<Msg>) {
    spawn(move || {
        let devices = adb.list_devices();
        let mut result = Vec::new();
        for d in devices {
            if d.is_online() {
                result.push(adb.get_device_info(&d.serial));
            } else if d.is_unauthorized() {
                result.push(d);
            }
        }
        let _ = tx.send(Msg::DeviceScanDone(result));
    });
}

pub fn spawn_select_device(adb: Arc<AdbService>, serial: String, tx: Sender<Msg>) {
    spawn(move || {
        let info = adb.get_device_info(&serial);
        let _ = tx.send(Msg::DeviceSelected(Ok(info)));
    });
}

// ───────────────────────── Packages ─────────────────────────

fn build_item(
    entry: &dump_parser::PackageEntry,
    dump: &str,
    system: bool,
    disabled: bool,
    kb: &KnowledgeService,
    mal: &MaliciousService,
) -> PackageItem {
    let mut item = PackageItem::new(entry.package_name.clone(), entry.apk_path.clone());
    let info = dump_parser::parse(dump);
    if let Some(info) = &info {
        item.version_name = info.version_name.clone();
        if !info.apk_path.is_empty() {
            item.source_apk_path = info.apk_path.clone();
        }
        item.status = if info.enabled { PackageStatus::Enabled } else { PackageStatus::Disabled };
        item.install_time = info.first_install_time.clone();
        item.last_update_time = info.last_update_time.clone();
    }
    if disabled {
        item.status = PackageStatus::Disabled;
    }
    let is_system = system || info.as_ref().map(|i| i.system_app).unwrap_or(false);

    if let Some(kb_entry) = kb.match_pkg(&entry.package_name) {
        item.app_label = kb_entry.name.clone();
        item.description = kb_entry.desc.clone();
        item.remark = kb_entry.remark.clone();
        item.kb_name = kb_entry.name.clone();
        item.kb_description = kb_entry.desc.clone();
        item.uninstall_risk = RiskLevel::from_kb(&kb_entry.risk);
        item.package_type = if is_system {
            if item.uninstall_risk == RiskLevel::Forbidden {
                PackageType::SystemCritical
            } else {
                PackageType::SystemNormal
            }
        } else {
            PackageType::ThirdParty
        };
        item.can_uninstall = kb_entry.can_disable && item.uninstall_risk != RiskLevel::Forbidden;
    } else {
        item.app_label = entry.package_name.clone();
        item.description = String::new();
        item.remark = "未知应用：未收录在知识库中，操作前请确认来源".to_string();
        item.is_unknown = true;
        item.uninstall_risk = RiskLevel::Low;
        item.package_type = if is_system { PackageType::SystemNormal } else { PackageType::ThirdParty };
        item.can_uninstall = true;
    }

    if let Some(m) = mal.match_pkg(&entry.package_name) {
        item.is_malicious = true;
        item.malicious_name = m.name.clone();
        item.malicious_category = m.category.clone();
        item.malicious_reason = m.reason.clone();
        item.malicious_severity = m.severity.clone();
        item.malicious_source = m.source.clone();
        let warning = format!("⚠ 恶意应用特征命中：{}（{}）", m.name, m.severity);
        item.remark = if item.remark.is_empty() {
            warning
        } else {
            format!("{}\n{}", item.remark, warning)
        };
    }
    item
}

pub fn spawn_load_packages(
    adb: Arc<AdbService>,
    serial: String,
    kb: Arc<RwLock<KnowledgeService>>,
    mal: Arc<RwLock<MaliciousService>>,
    log: LogService,
    tx: Sender<Msg>,
) {
    spawn(move || {
        let all = adb.list_packages(&serial, false, false);
        let sys_set: HashSet<String> = adb
            .list_packages(&serial, true, false)
            .into_iter()
            .map(|p| p.package_name)
            .collect();
        let disabled_set = adb.list_disabled_packages(&serial);
        log.info(format!(
            "共获取 {} 个包（系统 {} / 已停用 {}）",
            all.len(),
            sys_set.len(),
            disabled_set.len()
        ));

        let total = all.len();
        let _ = tx.send(Msg::PackagesProgress { done: 0, total });
        if total == 0 {
            let _ = tx.send(Msg::PackagesLoaded { items: Vec::new() });
            return;
        }

        let queue: Mutex<VecDeque<(usize, dump_parser::PackageEntry)>> =
            Mutex::new(all.into_iter().enumerate().collect());
        let results: Mutex<Vec<Option<PackageItem>>> = Mutex::new((0..total).map(|_| None).collect());
        let done = AtomicUsize::new(0);

        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| loop {
                    let next = {
                        let mut q = queue.lock().unwrap_or_else(|e| e.into_inner());
                        q.pop_front()
                    };
                    let Some((idx, entry)) = next else { break };
                    let dump = adb.dump_package(&serial, &entry.package_name);
                    let system = sys_set.contains(&entry.package_name);
                    let disabled = disabled_set.contains(&entry.package_name);
                    let kb_guard = kb.read().unwrap_or_else(|e| e.into_inner());
                    let mal_guard = mal.read().unwrap_or_else(|e| e.into_inner());
                    let item = build_item(&entry, &dump.stdout, system, disabled, &kb_guard, &mal_guard);
                    drop(kb_guard);
                    drop(mal_guard);
                    results.lock().unwrap_or_else(|e| e.into_inner())[idx] = Some(item);
                    let d = done.fetch_add(1, Ordering::SeqCst) + 1;
                    if d % 20 == 0 || d == total {
                        let _ = tx.send(Msg::PackagesProgress { done: d, total });
                    }
                });
            }
        });

        let mut items: Vec<PackageItem> = results
            .into_inner()
            .unwrap_or_else(|e| e.into_inner())
            .into_iter()
            .flatten()
            .collect();
        items.shrink_to_fit();
        let _ = tx.send(Msg::PackagesLoaded { items });
    });
}

fn action_success(r: &AdbResult) -> bool {
    let output = r.combined().to_lowercase();
    r.exit_code == 0
        && !output.contains("failed")
        && !output.contains("not installed")
        && !output.contains("exception")
}

pub fn describe_action_failure(r: &AdbResult) -> String {
    let output = r.combined();
    let lower = output.to_lowercase();
    if lower.contains("not installed for user") {
        return "该包未为当前用户安装".to_string();
    }
    if lower.contains("permission denial") || lower.contains("securityexception") {
        return "系统安全限制，拒绝操作（SPC/系统保护）".to_string();
    }
    if lower.contains("failed") {
        return output.trim().to_string();
    }
    if r.exit_code != 0 {
        return format!("adb 返回码 {}；{}", r.exit_code, output.trim());
    }
    output.trim().to_string()
}

pub fn spawn_package_action(
    adb: Arc<AdbService>,
    serial: String,
    package: String,
    kind: ActionKind,
    tx: Sender<Msg>,
) {
    spawn(move || {
        let r = match kind {
            ActionKind::Uninstall => adb.uninstall(&serial, &package),
            ActionKind::Disable => adb.disable(&serial, &package),
            ActionKind::Enable => adb.enable(&serial, &package),
        };
        let ok = action_success(&r);
        let reason = if ok { String::new() } else { describe_action_failure(&r) };
        let _ = tx.send(Msg::ActionDone { package, kind, ok, reason });
    });
}

pub fn spawn_backup(
    adb: Arc<AdbService>,
    serial: String,
    package: String,
    apk_path: String,
    backup_dir: PathBuf,
    tx: Sender<Msg>,
) {
    spawn(move || {
        let dir = backup_dir.display().to_string();
        let r = adb.pull(&serial, &apk_path, &backup_dir);
        let ok = r.ok();
        let message = if ok { dir.clone() } else { r.combined().trim().to_string() };
        let _ = tx.send(Msg::BackupDone { package, ok, message, dir });
    });
}

// ───────────────────────── Wireless ADB ─────────────────────────

pub fn spawn_wireless_connect(adb: Arc<AdbService>, addr: String, tx: Sender<Msg>) {
    spawn(move || {
        let r = adb.connect(&addr);
        let ok = r.stdout.to_lowercase().contains("connected");
        let output = r.combined();
        let diag = if ok { String::new() } else { AdbService::diagnose_connect_failure(&addr, &r) };
        let _ = tx.send(Msg::WirelessDone { addr, ok, output, diag });
    });
}

pub fn spawn_pair(
    adb: Arc<AdbService>,
    pair_addr: String,
    code: String,
    connect_addr: String,
    tx: Sender<Msg>,
) {
    spawn(move || {
        let pr = adb.pair(&pair_addr, &code);
        let combined = pr.combined();
        let lower = combined.to_lowercase();
        let pair_ok = lower.contains("successfully paired") || (pr.ok() && lower.contains("paired"));
        if !pair_ok {
            let _ = tx.send(Msg::PairDone {
                pair_addr,
                connect_addr,
                pair_ok: false,
                pair_msg: combined.trim().to_string(),
                connect_ok: false,
                connect_msg: String::new(),
            });
            return;
        }
        let cr = adb.connect(&connect_addr);
        let connect_ok = cr.stdout.to_lowercase().contains("connected");
        let connect_msg = if connect_ok {
            String::new()
        } else {
            format!("{}\n\n{}", cr.combined().trim(), AdbService::diagnose_connect_failure(&connect_addr, &cr))
        };
        let _ = tx.send(Msg::PairDone {
            pair_addr,
            connect_addr,
            pair_ok: true,
            pair_msg: String::new(),
            connect_ok,
            connect_msg,
        });
    });
}

pub fn spawn_disconnect(adb: Arc<AdbService>, serial: Option<String>, tx: Sender<Msg>) {
    spawn(move || {
        adb.disconnect(serial.as_deref());
        let _ = tx.send(Msg::Disconnected);
    });
}

// ───────────────────────── Detail dialog ─────────────────────────

pub fn spawn_detail_load(adb: Arc<AdbService>, serial: String, item: PackageItem, tx: Sender<Msg>) {
    let package = item.package_name.clone();
    spawn(move || {
        let detail = package_detail::load(&adb, &serial, &item);
        let _ = tx.send(Msg::DetailLoaded { package, result: Ok(detail) });
    });
}

pub fn spawn_detail_perm(
    adb: Arc<AdbService>,
    serial: String,
    package: String,
    perm: String,
    grant: bool,
    mode: ToggleMode,
    op: String,
    tx: Sender<Msg>,
) {
    spawn(move || {
        let r = match mode {
            ToggleMode::AppOp => adb.shell(
                &serial,
                &format!("appops set {package} {op} {}", if grant { "allow" } else { "deny" }),
                20_000,
            ),
            _ => adb.shell(
                &serial,
                &format!("pm {} {package} {perm}", if grant { "grant" } else { "revoke" }),
                20_000,
            ),
        };
        let cmd_ok = package_detail::is_perm_op_success(&r);
        // Some MagicOS builds return exit 0 while silently ignoring `pm revoke`.
        // Re-read the actual state so the UI never reports a false success.
        let effective = if cmd_ok {
            match mode {
                ToggleMode::AppOp => {
                    let check = adb.shell(&serial, &format!("appops get {package} {op}"), 20_000);
                    let out = check.combined().to_lowercase();
                    let op_l = op.to_lowercase();
                    check.ok()
                        && if out.contains(&format!("{op_l}: deny")) {
                            !grant
                        } else {
                            grant && (out.contains(&format!("{op_l}: allow")) || out.contains("no operations"))
                        }
                }
                _ => {
                    let check = adb.shell(&serial, &format!("dumpsys package {package}"), 20_000);
                    let actual = package_detail::parse_package_dump(&check.stdout)
                        .runtime
                        .get(&perm)
                        .copied();
                    check.ok() && actual.unwrap_or(!grant) == grant
                }
            }
        } else {
            false
        };
        let action = if grant { "授予" } else { "撤销" };
        let message = if effective {
            format!("已{action}「{perm}」")
        } else if cmd_ok {
            format!(
                "已下发{action}命令，但系统未实际变更「{perm}」权限（可能受 MagicOS 限制或该权限由系统固定）；可在手机系统设置中手动调整。"
            )
        } else {
            format!("{action}失败：{}", r.combined().trim())
        };
        let _ = tx.send(Msg::DetailOpDone {
            package,
            ok: effective,
            message,
        });
    });
}

pub fn spawn_detail_boot(
    adb: Arc<AdbService>,
    serial: String,
    package: String,
    components: Vec<String>,
    allow: bool,
    tx: Sender<Msg>,
) {
    spawn(move || {
        let mut failed: Vec<String> = Vec::new();
        for comp in &components {
            let cmd = if allow {
                format!("pm enable {comp}")
            } else {
                format!("pm disable-user --user 0 {comp}")
            };
            let r = adb.shell(&serial, &cmd, 20_000);
            let lower = r.combined().to_lowercase();
            let ok = r.exit_code == 0
                && !lower.contains("error")
                && !lower.contains("exception")
                && !lower.contains("failed")
                && !lower.contains("not found");
            if !ok {
                failed.push(format!("{comp}: {}", r.combined().trim()));
            }
        }
        let (ok, message) = if failed.is_empty() {
            (
                true,
                if allow {
                    format!("已允许自启动（{} 个开机接收器已启用）", components.len())
                } else {
                    format!("已禁止自启动（{} 个开机接收器已禁用）", components.len())
                },
            )
        } else {
            (false, format!("部分组件操作失败：{}", failed.join("；")))
        };
        let _ = tx.send(Msg::DetailOpDone { package, ok, message });
    });
}

pub fn spawn_detail_bg(
    adb: Arc<AdbService>,
    serial: String,
    package: String,
    allow: bool,
    tx: Sender<Msg>,
) {
    spawn(move || {
        let r = adb.shell(
            &serial,
            &format!(
                "appops set {package} RUN_ANY_IN_BACKGROUND {}",
                if allow { "allow" } else { "deny" }
            ),
            20_000,
        );
        let ok = package_detail::is_perm_op_success(&r);
        let message = if ok {
            if allow { "已允许后台活动".to_string() } else { "已禁止后台活动".to_string() }
        } else {
            format!("操作失败：{}", r.combined().trim())
        };
        let _ = tx.send(Msg::DetailOpDone { package, ok, message });
    });
}

// ───────────────────────── Icons ─────────────────────────

pub fn spawn_icon_extract(
    icons: Arc<IconCacheService>,
    adb: Arc<AdbService>,
    serial: String,
    package: String,
    apk: String,
    tx: Sender<Msg>,
) {
    spawn(move || {
        let icon = icons.get_icon(&adb, &serial, &apk);
        let _ = tx.send(Msg::IconLoaded { package, icon });
    });
}

// ───────────────────────── Tweaks: read all ─────────────────────────

pub fn spawn_tweak_read_all(adb: Arc<AdbService>, serial: String, tx: Sender<Msg>) {
    spawn(move || {
        let settings = SystemSettingsService::new(adb);
        let sdk = settings.get_prop(&serial, "ro.build.version.sdk");
        let release = settings.get_prop(&serial, "ro.build.version.release");
        let magic = settings.get_prop(&serial, "ro.build.version.magic");
        let patch = settings.get_prop(&serial, "ro.build.version.security_patch");
        let mut aosp_version = format!("Android {release} (API {sdk})");
        if !magic.is_empty() {
            aosp_version.push_str(&format!(" · MagicOS {magic}"));
        }
        if !patch.is_empty() {
            aosp_version.push_str(&format!("\n安全补丁：{patch}"));
        }
        let brand = settings.get_prop(&serial, "ro.product.brand");
        let device = settings.get_prop(&serial, "ro.product.device");
        let incremental = settings.get_prop(&serial, "ro.build.version.incremental");
        let build_info = format!("{brand} {device} · {incremental}");
        let resolution = settings.get_resolution(&serial);
        let current_refresh = settings.get_current_refresh_rate(&serial);

        let mut anim_values = Vec::new();
        for a in ANIM_DEFS.iter() {
            let r = settings.get(&serial, "global", a.key);
            if r.ok && !r.value.is_empty() {
                anim_values.push((a.key.to_string(), r.value));
            }
        }
        let mut timeout_status = String::new();
        let t = settings.get(&serial, "system", "screen_off_timeout");
        if t.ok {
            if let Ok(ms) = t.value.parse::<i64>() {
                timeout_status = format!("当前：{} 分钟", trim_float(ms as f64 / 60000.0, 1));
            }
        }

        let blacklist = settings.get(&serial, "secure", "icon_blacklist");
        let hidden: HashSet<String> = blacklist
            .value
            .split(',')
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        let mut icon_states = Vec::new();
        for def in ICON_DEFS.iter() {
            let mut checked = def.default_on;
            if !def.token.is_empty() {
                checked = !hidden.contains(&def.token.to_lowercase());
            } else if let Some((space, key)) = def.keys.first() {
                let v = settings.get(&serial, space, key);
                if v.ok && !v.value.is_empty() {
                    checked = v.value != "0";
                }
            }
            icon_states.push((checked, checked));
        }
        let mut quick_states = Vec::new();
        for def in QUICK_DEFS.iter() {
            // readOnly item (adb_enabled) is not read back; shown as on.
            let mut checked = def.read_only || def.default == "1";
            if !def.read_only {
                let r = settings.get(&serial, def.space, def.key);
                if r.ok {
                    checked = !r.value.is_empty() && r.value != "0";
                }
            }
            quick_states.push((checked, checked));
        }
        let _ = tx.send(Msg::TweakReadDone(TweakReadResult {
            aosp_version,
            build_info,
            resolution,
            current_refresh,
            anim_values,
            timeout_status,
            icon_states,
            quick_states,
        }));
    });
}

// ───────────────────────── Tweaks: operations ─────────────────────────

pub fn spawn_anim_apply(adb: Arc<AdbService>, serial: String, values: Vec<(String, String, String)>, tx: Sender<Msg>) {
    spawn(move || {
        let settings = SystemSettingsService::new(adb);
        let total = values.len();
        let mut ok = 0usize;
        let mut last_err = String::new();
        for (name, key, value) in &values {
            let r = settings.put(&serial, "global", key, value);
            if r.ok {
                ok += 1;
            } else {
                last_err = format!("「{name}」{}", r.error);
            }
        }
        let result = if ok == total {
            Ok(format!("✓ 全部 {ok} 项动画参数写入成功，立即生效"))
        } else {
            Err(format!("部分成功：{ok}/{total}（{last_err}）"))
        };
        let _ = tx.send(Msg::TweakOpDone { target: TweakTarget::Anim, result });
    });
}

pub fn spawn_timeout_apply(adb: Arc<AdbService>, serial: String, minutes: i64, tx: Sender<Msg>) {
    spawn(move || {
        let settings = SystemSettingsService::new(adb);
        let ms = minutes * 60_000;
        let r = settings.put(&serial, "system", "screen_off_timeout", &ms.to_string());
        let result = if r.ok {
            Ok(format!("✓ 亮屏超时已设为 {minutes} 分钟"))
        } else {
            Err(format!("写入失败：{}", r.error))
        };
        let _ = tx.send(Msg::TweakOpDone { target: TweakTarget::Timeout, result });
    });
}

pub fn spawn_refresh_range(adb: Arc<AdbService>, serial: String, min: i64, max: i64, tx: Sender<Msg>) {
    spawn(move || {
        let settings = SystemSettingsService::new(adb);
        let err = |e: String| format!("写入失败：{e}（荣耀部分机型由 MagicOS 智能调度接管）");
        let r1 = settings.put(&serial, "system", "min_refresh_rate", &min.to_string());
        let result = if !r1.ok {
            Err(err(r1.error))
        } else {
            let r2 = settings.put(&serial, "system", "peak_refresh_rate", &max.to_string());
            if r2.ok {
                Ok(format!("✓ 刷新率范围已设为 {min}~{max}Hz"))
            } else {
                Err(err(r2.error))
            }
        };
        let _ = tx.send(Msg::TweakOpDone { target: TweakTarget::RefreshRange, result });
    });
}

pub fn spawn_lock_hz(adb: Arc<AdbService>, serial: String, hz: String, tx: Sender<Msg>) {
    spawn(move || {
        let settings = SystemSettingsService::new(adb);
        let gear = match hz.as_str() {
            "60" => "0",
            "90" => "3",
            _ => "1",
        };
        let mut error: Option<String> = None;
        let r1 = settings.put(&serial, "secure", "hw_screen_freq", gear);
        if !r1.ok {
            error = Some(r1.error);
        }
        if error.is_none() && hz == "120" {
            let r2 = settings.put(&serial, "secure", "hw_screen_high_freq", "120");
            if !r2.ok {
                error = Some(r2.error);
            }
        }
        if error.is_none() {
            let r3 = settings.put(&serial, "system", "min_refresh_rate", &hz);
            if !r3.ok {
                error = Some(r3.error);
            }
        }
        if error.is_none() {
            let r4 = settings.put(&serial, "system", "peak_refresh_rate", &hz);
            if !r4.ok {
                error = Some(r4.error);
            }
        }
        let result = match error {
            None => Ok(format!("✓ 已写入 {hz}Hz 锁定：荣耀档位键 + AOSP 双保险 → 请锁屏再点亮屏幕一次生效")),
            Some(e) => Err(format!("写入失败：{e}")),
        };
        let _ = tx.send(Msg::TweakOpDone { target: TweakTarget::LockHz, result });
    });
}

pub fn spawn_restore_smart_refresh(adb: Arc<AdbService>, serial: String, tx: Sender<Msg>) {
    spawn(move || {
        let settings = SystemSettingsService::new(adb);
        let r1 = settings.put(&serial, "secure", "hw_screen_freq", "2");
        let mut err: Option<String> = if r1.ok { None } else { Some(r1.error) };
        let d1 = settings.delete(&serial, "system", "min_refresh_rate");
        if err.is_none() && !d1.ok {
            err = Some(d1.error);
        }
        let d2 = settings.delete(&serial, "system", "peak_refresh_rate");
        if err.is_none() && !d2.ok {
            err = Some(d2.error);
        }
        let result = match err {
            None => Ok("✓ 已恢复智能调度（请锁屏一次并点亮生效）".to_string()),
            Some(e) => Err(format!("还原失败：{e}")),
        };
        let _ = tx.send(Msg::TweakOpDone { target: TweakTarget::RestoreSmart, result });
    });
}

fn csv_tokens(csv: &str) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::new();
    for part in csv.split(',') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        if !tokens.iter().any(|t| t.eq_ignore_ascii_case(p)) {
            tokens.push(p.to_string());
        }
    }
    tokens
}

fn tokens_csv(tokens: &[String]) -> String {
    let mut list: Vec<String> = tokens.to_vec();
    list.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));
    list.join(",")
}

pub fn spawn_status_bar_apply(
    adb: Arc<AdbService>,
    serial: String,
    changes: Vec<StatusBarChange>,
    log: LogService,
    tx: Sender<Msg>,
) {
    spawn(move || {
        let settings = SystemSettingsService::new(adb);
        let run = || -> Result<String, String> {
            let current = settings.get(&serial, "secure", "icon_blacklist");
            if !current.ok {
                return Err(format!("读取 icon_blacklist 失败：{}", current.error));
            }
            let mut tokens = csv_tokens(&current.value);
            let mut blacklist_dirty = false;
            for c in &changes {
                let token = ICON_DEFS[c.index].token;
                if token.is_empty() {
                    continue;
                }
                blacklist_dirty = true;
                if c.checked {
                    tokens.retain(|t| !t.eq_ignore_ascii_case(token));
                } else if !tokens.iter().any(|t| t.eq_ignore_ascii_case(token)) {
                    tokens.push(token.to_string());
                }
            }
            let mut errors: Vec<String> = Vec::new();
            let mut private_ok = 0usize;
            for c in &changes {
                let value = if c.checked { "1" } else { "0" };
                for (space, key) in ICON_DEFS[c.index].keys {
                    let r = settings.put(&serial, space, key, value);
                    if r.ok {
                        private_ok += 1;
                    } else {
                        errors.push(format!("「{}」{space}/{key}：{}", ICON_DEFS[c.index].name, r.error));
                    }
                }
            }
            let csv = tokens_csv(&tokens);
            let mut blacklist_ok = true;
            if blacklist_dirty {
                let r = settings.put_icon_blacklist(&serial, &csv);
                if !r.ok {
                    blacklist_ok = false;
                    errors.push(format!("icon_blacklist {}", r.error));
                }
            }
            if blacklist_ok && errors.is_empty() {
                Ok(format!(
                    "✓ 已写入 {} 项（黑名单：{}；私有键成功 {} 个）；若状态栏无变化，说明该 ROM 未响应此设置",
                    changes.len(),
                    if csv.is_empty() { "空" } else { csv.as_str() },
                    private_ok
                ))
            } else {
                Err(format!("部分失败：{}", errors.iter().take(2).cloned().collect::<Vec<_>>().join("；")))
            }
        };
        let result = run();
        match &result {
            Ok(_) => log.info(format!("状态栏写入：变更 {} 项，黑名单 成功，私有键 成功", changes.len())),
            Err(_) => log.info(format!("状态栏写入：变更 {} 项，部分失败", changes.len())),
        }
        let _ = tx.send(Msg::TweakOpDone { target: TweakTarget::StatusBarApply, result });
    });
}

pub fn spawn_status_bar_restore(adb: Arc<AdbService>, serial: String, tx: Sender<Msg>) {
    spawn(move || {
        let settings = SystemSettingsService::new(adb);
        let current = settings.get(&serial, "secure", "icon_blacklist");
        if !current.ok {
            let _ = tx.send(Msg::TweakOpDone {
                target: TweakTarget::StatusBarRestore,
                result: Err(format!("读取 icon_blacklist 失败：{}（已取消还原，避免误清空）", current.error)),
            });
            return;
        }
        let mut tokens = csv_tokens(&current.value);
        for def in ICON_DEFS.iter() {
            if !def.token.is_empty() {
                tokens.retain(|t| !t.eq_ignore_ascii_case(def.token));
            }
        }
        let csv = tokens_csv(&tokens);
        let r = settings.put_icon_blacklist(&serial, &csv);
        for def in ICON_DEFS.iter() {
            for (space, key) in def.keys {
                settings.put(&serial, space, key, "1");
            }
        }
        let result = if r.ok {
            Ok(format!(
                "✓ 已还原（黑名单：{}）；如无变化说明该 ROM 未响应",
                if csv.is_empty() { "空" } else { csv.as_str() }
            ))
        } else {
            Err(format!("还原失败：{}", r.error))
        };
        let _ = tx.send(Msg::TweakOpDone { target: TweakTarget::StatusBarRestore, result });
    });
}

pub fn spawn_quick_toggle(adb: Arc<AdbService>, serial: String, index: usize, target_on: bool, tx: Sender<Msg>) {
    spawn(move || {
        let settings = SystemSettingsService::new(adb);
        let def = &QUICK_DEFS[index];
        let target = if target_on { "1" } else { "0" };
        let action = if target_on { "开启" } else { "关闭" };
        let r = settings.put(&serial, def.space, def.key, target);
        let result = if r.ok {
            Ok(format!("✓ 「{}」已{action}（{}/{}={target}）", def.name, def.space, def.key))
        } else {
            Err(format!("「{}」{action}失败：{}", def.name, r.error))
        };
        let _ = tx.send(Msg::TweakOpDone { target: TweakTarget::Quick(index), result });
    });
}

// ───────────────────────── Monitor ─────────────────────────

fn month_start_epoch() -> i64 {
    let now = Local::now();
    let first = now.date_naive().with_day(1).unwrap_or_else(|| now.date_naive());
    if let Some(naive) = first.and_hms_opt(0, 0, 0) {
        if let Some(dt) = Local.from_local_datetime(&naive).single() {
            return dt.timestamp();
        }
    }
    now.timestamp() - 30 * 86400
}

pub fn spawn_foreground_probe(adb: Arc<AdbService>, serial: String, tx: Sender<Msg>) {
    spawn(move || {
        let pkg = performance::get_foreground_package(&adb, &serial);
        let _ = tx.send(Msg::ForegroundProbe(pkg));
    });
}

pub fn spawn_monitor_status(
    adb: Arc<AdbService>,
    serial: String,
    gen: Arc<AtomicU64>,
    my_gen: u64,
    tx: Sender<Msg>,
) {
    spawn(move || {
        let month_start = month_start_epoch();
        let mut tick: u64 = 0;
        loop {
            if gen.load(Ordering::Relaxed) != my_gen {
                break;
            }
            let include_traffic = tick % 12 == 0;
            let snapshot = performance::get_status_snapshot(&adb, &serial, month_start, include_traffic);
            if gen.load(Ordering::Relaxed) != my_gen {
                break;
            }
            if tx.send(Msg::MonitorStatus(snapshot)).is_err() {
                break;
            }
            tick += 1;
            let mut waited = 0u64;
            let mut alive = true;
            while waited < 5000 {
                std::thread::sleep(Duration::from_millis(250));
                waited += 250;
                if gen.load(Ordering::Relaxed) != my_gen {
                    alive = false;
                    break;
                }
            }
            if !alive {
                break;
            }
        }
    });
}

pub fn spawn_game_sampler(
    adb: Arc<AdbService>,
    serial: String,
    pkg: String,
    log: LogService,
    gen: Arc<AtomicU64>,
    my_gen: u64,
    tx: Sender<Msg>,
) {
    spawn(move || {
        let mut sampler = performance::GameSampler::new(serial.clone(), pkg.clone());
        let mut second = 0;
        loop {
            if gen.load(Ordering::Relaxed) != my_gen {
                break;
            }
            let started = Instant::now();
            let sample = sampler.sample(&adb, &log, second);
            if gen.load(Ordering::Relaxed) != my_gen {
                break;
            }
            if tx.send(Msg::MonitorSample(sample)).is_err() {
                break;
            }
            second += 1;
            let mut alive = true;
            while started.elapsed() < Duration::from_millis(1000) {
                std::thread::sleep(Duration::from_millis(100));
                if gen.load(Ordering::Relaxed) != my_gen {
                    alive = false;
                    break;
                }
            }
            if !alive {
                break;
            }
        }
        let _ = tx.send(Msg::MonitorSamplerStopped);
    });
}

/// Trigger an early status refresh by bumping the generation and respawning
/// the polling loop (used by the "立即刷新" button).
pub fn restart_monitor_status(
    adb: Arc<AdbService>,
    serial: String,
    gen: &Arc<AtomicU64>,
    tx: Sender<Msg>,
) -> u64 {
    let my_gen = gen.fetch_add(1, Ordering::SeqCst) + 1;
    spawn_monitor_status(adb, serial, gen.clone(), my_gen, tx);
    my_gen
}
