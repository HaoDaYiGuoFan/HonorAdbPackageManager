//! Application state, message pump, top-level layout and deferred actions.

use crate::models::*;
use crate::services::adb_service::AdbService;
use crate::services::icon_service::IconCacheService;
use crate::services::knowledge::KnowledgeService;
use crate::services::log_service::LogService;
use crate::services::malicious::MaliciousService;
use crate::services::paths::AppPaths;
use crate::services::settings::SettingsService;
use crate::services::tweaks_data::{ANIM_DEFS, ICON_DEFS, QUICK_DEFS};
use crate::services::xlsx::{self, Sheet, XCell};
use crate::theme;
use crate::widgets::*;
use crate::workers::{self, ActionKind, Msg, StatusBarChange, TweakReadResult, TweakTarget};
use crossbeam_channel::{Receiver, Sender};
use eframe::egui::{self, Color32, RichText};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Apps,
    Toolbox,
    Tweaks,
    Features,
    Monitor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortCol {
    AppName,
    PackageName,
    PackageType,
    Risk,
    Malicious,
    Status,
    InstallTime,
    Kb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FinalKind {
    Uninstall,
    Disable,
}

impl From<FinalKind> for ActionKind {
    fn from(k: FinalKind) -> Self {
        match k {
            FinalKind::Uninstall => ActionKind::Uninstall,
            FinalKind::Disable => ActionKind::Disable,
        }
    }
}

#[derive(Clone, Debug)]
pub enum ActionOrigin {
    Main,
    Toolbox { key: String },
    PresetQueue { key: String },
    RestoreQueue { key: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueExpect {
    Disable,
    Enable,
}

#[derive(Clone, Debug)]
pub struct QueueEntry {
    pub package: String,
    pub origin: ActionOrigin,
    pub expect: QueueExpect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueKind {
    SafePreset,
    RestoreAll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MsgKind {
    Info,
    Warn,
    Error,
    Success,
}

pub struct MessageDialog {
    pub title: String,
    pub text: String,
    pub kind: MsgKind,
    /// Show a "重新输入地址" shortcut on wireless connection failures.
    pub wireless_retry: bool,
}

#[derive(Clone, Debug)]
pub enum ConfirmAction {
    None,
    FinalAction { package: String, kind: FinalKind },
    Enable { package: String },
    StartPairing { addr: String },
    AnimApply { values: Vec<(String, String, String)> },
    TimeoutApply { minutes: i64 },
    RefreshRange { min: i64, max: i64 },
    LockHz { hz: String },
    RestoreSmart,
    StatusBarApply { changes: Vec<StatusBarChange> },
    StatusBarRestore,
    QuickToggle { index: usize, target_on: bool },
    DetailPerm { package: String, perm: String, grant: bool, mode: ToggleMode, op: String },
    DetailBoot { package: String, allow: bool, components: Vec<String> },
    DetailBg { package: String, allow: bool },
}

pub struct ConfirmState {
    pub title: String,
    pub text: String,
    pub yes_label: String,
    pub no_label: String,
    pub danger: bool,
    pub action: ConfirmAction,
}

pub struct RiskConfirmState {
    pub title: String,
    pub package: String,
    pub text: String,
    pub checked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputAction {
    WirelessConnect,
}

pub struct InputState {
    pub title: String,
    pub prompt: String,
    pub value: String,
    pub action: InputAction,
}

#[derive(Clone)]
pub struct PairingState {
    pub connect_addr: String,
    pub pair_addr: String,
    pub code: String,
    pub error: String,
}

pub struct DetailState {
    pub package: String,
    pub item: PackageItem,
    pub loading: bool,
    pub detail: Option<PackageDetail>,
    pub error: Option<String>,
    pub status: Option<(bool, String)>,
    pub pending_ops: usize,
}

impl DetailState {
    pub fn new(item: PackageItem) -> Self {
        Self {
            package: item.package_name.clone(),
            item,
            loading: true,
            detail: None,
            error: None,
            status: None,
            pending_ops: 0,
        }
    }
}

#[derive(Clone)]
pub struct AnimState {
    pub key: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub suggestion: &'static str,
    pub selected: String,
    pub custom: String,
    pub system_value: String,
}

impl AnimState {
    pub fn effective(&self) -> String {
        if self.custom.trim().is_empty() {
            self.selected.clone()
        } else {
            self.custom.trim().to_string()
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ToggleState {
    pub checked: bool,
    pub committed: bool,
}

pub struct TweaksState {
    pub anims: Vec<AnimState>,
    pub aosp_version: String,
    pub build_info: String,
    pub resolution: String,
    pub current_refresh: String,
    pub anim_status: String,
    pub timeout_text: String,
    pub timeout_status: String,
    pub refresh_min: String,
    pub refresh_max: String,
    pub refresh_status: String,
    pub lock_hz: String,
    pub lock_status: String,
    pub restore_status: String,
    pub icons: Vec<ToggleState>,
    pub status_bar_status: String,
    pub quick: Vec<ToggleState>,
    pub quick_status: String,
    pub reading: bool,
    pub pending_ops: usize,
}

impl TweaksState {
    pub fn new() -> Self {
        let anims = ANIM_DEFS
            .iter()
            .map(|a| AnimState {
                key: a.key,
                name: a.name,
                desc: a.desc,
                suggestion: a.suggestion,
                selected: a.default.to_string(),
                custom: String::new(),
                system_value: String::new(),
            })
            .collect();
        let icons = ICON_DEFS
            .iter()
            .map(|d| ToggleState { checked: d.default_on, committed: d.default_on })
            .collect();
        let quick = QUICK_DEFS
            .iter()
            .map(|d| {
                let on = d.read_only || d.default == "1";
                ToggleState { checked: on, committed: on }
            })
            .collect();
        Self {
            anims,
            aosp_version: "点击【读取设备信息】查询".to_string(),
            build_info: String::new(),
            resolution: String::new(),
            current_refresh: String::new(),
            anim_status: String::new(),
            timeout_text: "5".to_string(),
            timeout_status: String::new(),
            refresh_min: "90".to_string(),
            refresh_max: "120".to_string(),
            refresh_status: String::new(),
            lock_hz: "120".to_string(),
            lock_status: String::new(),
            restore_status: String::new(),
            icons,
            status_bar_status: String::new(),
            quick,
            quick_status: String::new(),
            reading: false,
            pending_ops: 0,
        }
    }
}

pub struct MonitorUi {
    pub snapshot: Option<StatusSnapshot>,
    pub refresh_text: String,
    pub traffic_refreshed: bool,
    pub probing: bool,
    pub sampling: bool,
    pub samples: Vec<PerformanceSample>,
    pub target_pkg: Option<String>,
    pub target_text: String,
    pub live_text: String,
    pub bat_legend: String,
    pub cpu_legend: String,
    pub elapsed_text: String,
    pub summary: Option<String>,
    pub battery_start: i32,
}

impl MonitorUi {
    pub fn new() -> Self {
        Self {
            snapshot: None,
            refresh_text: "尚未刷新".to_string(),
            traffic_refreshed: false,
            probing: false,
            sampling: false,
            samples: Vec::new(),
            target_pkg: None,
            target_text: "未开始（开始统计时自动检测前台应用）".to_string(),
            live_text: "实时：— FPS".to_string(),
            bat_legend: "电池温度°C".to_string(),
            cpu_legend: "CPU温度°C".to_string(),
            elapsed_text: String::new(),
            summary: None,
            battery_start: -1,
        }
    }
}

pub struct App {
    pub paths: AppPaths,
    pub log: LogService,
    pub adb: Arc<AdbService>,
    pub icons: Arc<IconCacheService>,
    pub settings: SettingsService,
    pub kb: Arc<RwLock<KnowledgeService>>,
    pub mal: Arc<RwLock<MaliciousService>>,
    pub kb_source: String,
    pub tx: Sender<Msg>,
    pub rx: Receiver<Msg>,

    pub device: Option<DeviceInfo>,
    pub devices_scan: bool,
    pub startup_scan_pending: bool,
    pub device_selecting: bool,
    pub packages: Vec<PackageItem>,
    pub loaded: bool,
    pub loading: bool,
    pub progress_done: usize,
    pub progress_total: usize,
    pub progress_text: String,
    pub selected: Option<String>,
    pub search: String,
    pub type_filter: String,
    pub hide_disabled: bool,
    pub sort: Option<(SortCol, bool)>,
    pub busy_actions: usize,
    pub session_actions: usize,
    pub session_records: Vec<String>,
    pub backup_progress: Option<String>,

    pub tab: Tab,
    pub icon_textures: HashMap<String, egui::TextureHandle>,
    pub icon_pending: HashSet<String>,
    pub icon_failed: HashSet<String>,

    pub msg: Option<MessageDialog>,
    pub confirm: Option<ConfirmState>,
    pub risk: Option<RiskConfirmState>,
    pub input: Option<InputState>,
    pub device_chooser: Option<Vec<DeviceInfo>>,
    pub pairing: Option<PairingState>,
    pub pairing_last: Option<PairingState>,
    pub show_log: bool,
    pub log_auto_scroll: bool,
    pub log_clear_count: usize,
    pub log_cache: Option<(u64, usize, String)>,
    pub detail: Option<DetailState>,

    pub queue: VecDeque<QueueEntry>,
    pub queue_kind: Option<QueueKind>,
    pub pending_origin: ActionOrigin,
    pub inflight_origin: Option<ActionOrigin>,

    pub toolbox_session: Vec<String>,

    pub tweaks: TweaksState,
    pub monitor: MonitorUi,
    pub status_gen: Arc<AtomicU64>,
    pub sampler_gen: Arc<AtomicU64>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::setup(&cc.egui_ctx);
        let paths = AppPaths::detect();
        paths.ensure_dirs();
        paths.ensure_adb();
        let log = LogService::new(paths.clone());
        log.start_session_file();
        log.info("=== 荣耀 ADB 应用包管理工具 启动 ===");
        let adb_path = paths.locate_adb();
        let adb = Arc::new(AdbService::new(log.clone(), adb_path.clone()));
        match &adb_path {
            Some(p) => log.info(format!("ADB 就绪：{}", p.display())),
            None => log.error("未找到 adb.exe，请将其放入程序目录 adb\\ 文件夹。"),
        }
        let kb = KnowledgeService::load(&paths, &log);
        let kb_source = kb.source.clone();
        let mal = MaliciousService::load(&paths, &log);
        let settings = SettingsService::load(&paths.settings_file());
        let icons = Arc::new(IconCacheService::new(&paths, log.clone()));
        let (tx, rx) = crossbeam_channel::unbounded();
        Self {
            paths,
            log,
            adb,
            icons,
            settings,
            kb: Arc::new(RwLock::new(kb)),
            mal: Arc::new(RwLock::new(mal)),
            kb_source,
            tx,
            rx,
            device: None,
            devices_scan: false,
            startup_scan_pending: true,
            device_selecting: false,
            packages: Vec::new(),
            loaded: false,
            loading: false,
            progress_done: 0,
            progress_total: 0,
            progress_text: String::new(),
            selected: None,
            search: String::new(),
            type_filter: "全部".to_string(),
            hide_disabled: false,
            sort: None,
            busy_actions: 0,
            session_actions: 0,
            session_records: Vec::new(),
            backup_progress: None,
            tab: Tab::Apps,
            icon_textures: HashMap::new(),
            icon_pending: HashSet::new(),
            icon_failed: HashSet::new(),
            msg: None,
            confirm: None,
            risk: None,
            input: None,
            device_chooser: None,
            pairing: None,
            pairing_last: None,
            show_log: false,
            log_auto_scroll: true,
            log_clear_count: 0,
            log_cache: None,
            detail: None,
            queue: VecDeque::new(),
            queue_kind: None,
            pending_origin: ActionOrigin::Main,
            inflight_origin: None,
            toolbox_session: Vec::new(),
            tweaks: TweaksState::new(),
            monitor: MonitorUi::new(),
            status_gen: Arc::new(AtomicU64::new(0)),
            sampler_gen: Arc::new(AtomicU64::new(0)),
        }
    }

    // ───────────────────────── Basic helpers ─────────────────────────

    pub fn serial(&self) -> Option<String> {
        self.device.as_ref().filter(|d| d.is_online()).map(|d| d.serial.clone())
    }

    pub fn device_online(&self) -> bool {
        self.device.as_ref().map(|d| d.is_online()).unwrap_or(false)
    }

    pub fn device_status_text(&self) -> String {
        match &self.device {
            None => "未连接设备".to_string(),
            Some(d) if d.is_unauthorized() => "设备待授权（请在手机上允许 USB 调试）".to_string(),
            Some(d) if d.is_online() => format!("已连接：{}", d.display_name()),
            Some(d) => format!("设备状态异常：{}", d.state),
        }
    }

    pub fn show_message(&mut self, title: &str, text: impl Into<String>, kind: MsgKind) {
        self.msg = Some(MessageDialog {
            title: title.to_string(),
            text: text.into(),
            kind,
            wireless_retry: false,
        });
    }

    pub fn show_confirm(&mut self, title: &str, text: impl Into<String>, danger: bool, action: ConfirmAction) {
        self.confirm = Some(ConfirmState {
            title: title.to_string(),
            text: text.into(),
            yes_label: "是".to_string(),
            no_label: "否".to_string(),
            danger,
            action,
        });
    }

    pub fn record_session(&mut self, text: String) {
        let line = format!("[{}] {}", chrono::Local::now().format("%H:%M:%S"), text);
        self.session_records.insert(0, line);
        if self.session_records.len() > 40 {
            self.session_records.truncate(40);
        }
    }

    pub fn blocking_dialog_open(&self) -> bool {
        self.msg.is_some()
            || self.confirm.is_some()
            || self.risk.is_some()
            || self.input.is_some()
            || self.pairing.is_some()
            || self.device_chooser.is_some()
            || self.detail.is_some()
            || self.show_log
    }

    pub fn status_style(&self, s: &str) -> (Color32, Color32, Color32) {
        if s.starts_with('✓') {
            (theme::SAFE, theme::SAFE_LIGHT, theme::SAFE_BORDER)
        } else if s.is_empty() {
            (theme::TEXT_SECONDARY, Color32::TRANSPARENT, Color32::TRANSPARENT)
        } else {
            (theme::DANGER_DARK, theme::DANGER_LIGHT, theme::DANGER_BORDER)
        }
    }

    // ───────────────────────── Device flow ─────────────────────────

    pub fn refresh_device(&mut self) {
        if self.devices_scan {
            return;
        }
        if !self.adb.is_ready() {
            self.show_message("缺少 ADB", "未找到 adb.exe，请将其放入程序目录 adb\\ 文件夹。", MsgKind::Warn);
            return;
        }
        self.devices_scan = true;
        self.log.info("正在扫描 ADB 设备…");
        workers::spawn_scan_devices(self.adb.clone(), self.tx.clone());
    }

    fn stop_monitor_threads(&mut self) {
        self.status_gen.fetch_add(1, Ordering::SeqCst);
        self.sampler_gen.fetch_add(1, Ordering::SeqCst);
        self.monitor.sampling = false;
        self.monitor.probing = false;
    }

    fn apply_device(&mut self, info: DeviceInfo) {
        let changed = self.device.as_ref().map(|d| d.serial != info.serial).unwrap_or(true);
        if changed {
            self.stop_monitor_threads();
            self.monitor = MonitorUi::new();
            self.packages.clear();
            self.loaded = false;
            self.loading = false;
            self.selected = None;
            self.detail = None;
            self.progress_done = 0;
            self.progress_total = 0;
            self.progress_text.clear();
            self.session_actions = 0;
            self.session_records.clear();
            self.toolbox_session.clear();
            self.queue.clear();
            self.queue_kind = None;
            if self.tab == Tab::Monitor {
                self.tab = Tab::Apps;
            }
        }
        self.device_selecting = false;
        let online = info.is_online();
        self.device = Some(info);
        if online {
            self.restart_status_loop();
        }
    }

    fn begin_select_device(&mut self, d: DeviceInfo) {
        if d.is_unauthorized() {
            self.device = Some(d);
            self.log.error("设备未授权：请在手机上允许 USB 调试授权后重新刷新。");
            self.show_message(
                "待授权",
                "设备已连接但未授权。\n\n请在手机屏幕上点击『允许 USB 调试』后再点【刷新设备】。",
                MsgKind::Warn,
            );
            return;
        }
        self.device_selecting = true;
        workers::spawn_select_device(self.adb.clone(), d.serial.clone(), self.tx.clone());
    }

    pub fn pick_device(&mut self, idx: usize) {
        let Some(list) = self.device_chooser.take() else { return };
        if let Some(d) = list.get(idx).cloned() {
            self.begin_select_device(d);
        }
    }

    // ───────────────────────── Packages flow ─────────────────────────

    pub fn load_packages(&mut self) {
        if self.loading {
            return;
        }
        let Some(serial) = self.serial() else {
            self.show_message("提示", "请先连接设备。", MsgKind::Info);
            return;
        };
        if !self.adb.is_ready() {
            self.show_message("缺少 ADB", "未找到 adb.exe，请将其放入程序目录 adb\\ 文件夹。", MsgKind::Warn);
            return;
        }
        self.loading = true;
        self.loaded = false;
        self.progress_text = "正在获取包列表…".to_string();
        self.progress_done = 0;
        self.progress_total = 0;
        self.packages.clear();
        self.selected = None;
        self.detail = None;
        self.queue.clear();
        self.queue_kind = None;
        workers::spawn_load_packages(
            self.adb.clone(),
            serial,
            self.kb.clone(),
            self.mal.clone(),
            self.log.clone(),
            self.tx.clone(),
        );
    }

    pub fn ensure_icon(&mut self, package: &str) {
        if self.icon_textures.contains_key(package) || self.icon_pending.contains(package) || self.icon_failed.contains(package) {
            return;
        }
        let Some(serial) = self.serial() else { return };
        let Some(item) = self.packages.iter().find(|p| p.package_name == package) else { return };
        let apk = item.source_apk_path.clone();
        if apk.is_empty() || !apk.to_ascii_lowercase().ends_with(".apk") {
            self.icon_failed.insert(package.to_string());
            return;
        }
        self.icon_pending.insert(package.to_string());
        workers::spawn_icon_extract(self.icons.clone(), self.adb.clone(), serial, package.to_string(), apk, self.tx.clone());
    }

    pub fn start_detail(&mut self, package: &str) {
        let Some(serial) = self.serial() else {
            self.show_message("提示", "设备未连接，无法查询详情。", MsgKind::Warn);
            return;
        };
        let Some(item) = self.packages.iter().find(|p| p.package_name == package).cloned() else { return };
        self.detail = Some(DetailState::new(item.clone()));
        workers::spawn_detail_load(self.adb.clone(), serial, item, self.tx.clone());
    }

    // ───────────────────────── Package actions ─────────────────────────

    pub fn request_package_action(&mut self, package: &str) {
        self.request_package_action_origin(package, ActionOrigin::Main);
    }

    pub fn request_package_action_origin(&mut self, package: &str, origin: ActionOrigin) {
        let Some(item) = self.packages.iter().find(|p| p.package_name == package).cloned() else { return };
        self.selected = Some(package.to_string());
        self.ensure_icon(package);
        if !self.device_online() {
            self.show_message("提示", "设备未连接。", MsgKind::Warn);
            return;
        }
        if !item.can_uninstall {
            self.show_message("禁止操作", "该组件为系统核心，禁用会导致设备异常，已拦截操作。", MsgKind::Error);
            return;
        }
        self.pending_origin = origin;
        match item.status {
            PackageStatus::Enabled => {
                let is_third = item.package_type == PackageType::ThirdParty;
                let mut risk_text = if is_third {
                    "这是第三方应用，执行『pm uninstall -k --user 0』将从当前用户卸载。\n卸载后需要原 APK 才能重装。".to_string()
                } else {
                    "这是系统应用，执行『pm disable-user --user 0』将停用该组件（模拟卸载）。\n停用后可随时一键还原。".to_string()
                };
                if item.is_unknown {
                    risk_text = format!("【未知应用】该包未收录在知识库中，风险未知！\n\n{risk_text}");
                }
                self.risk = Some(RiskConfirmState {
                    title: if is_third { "确认卸载第三方应用".to_string() } else { "确认停用系统组件".to_string() },
                    package: item.package_name.clone(),
                    text: risk_text,
                    checked: false,
                });
            }
            PackageStatus::Disabled => {
                let label = item.app_label.clone();
                self.show_confirm(
                    "还原确认",
                    format!("确认还原启用『{label}』吗？"),
                    false,
                    ConfirmAction::Enable { package: item.package_name.clone() },
                );
            }
            PackageStatus::Uninstalled => {
                self.pending_origin = ActionOrigin::Main;
                self.show_message(
                    "无法还原",
                    "第三方应用已彻底卸载，无法通过 ADB 还原；\n请使用『备份选中 APK』或本地 APK 重新安装。",
                    MsgKind::Info,
                );
            }
        }
    }

    pub fn risk_confirm_yes(&mut self) {
        let Some(rc) = self.risk.take() else { return };
        let Some(item) = self.packages.iter().find(|p| p.package_name == rc.package).cloned() else {
            self.pending_origin = ActionOrigin::Main;
            return;
        };
        let is_third = item.package_type == PackageType::ThirdParty;
        let label = item.app_label.clone();
        let final_hint = if is_third {
            format!("最后确认：真的要卸载『{label}』吗？\n\n卸载后需要原 APK 才能恢复。")
        } else {
            format!("最后确认：真的要停用『{label}』吗？\n\n停用后可随时一键还原。")
        };
        self.confirm = Some(ConfirmState {
            title: "最终确认".to_string(),
            text: final_hint,
            yes_label: "是".to_string(),
            no_label: "否".to_string(),
            danger: true,
            action: ConfirmAction::FinalAction {
                package: rc.package,
                kind: if is_third { FinalKind::Uninstall } else { FinalKind::Disable },
            },
        });
    }

    pub fn risk_confirm_no(&mut self) {
        self.risk = None;
        self.pending_origin = ActionOrigin::Main;
    }

    pub fn confirm_yes(&mut self) {
        let Some(c) = self.confirm.take() else { return };
        self.execute_confirm(c.action);
    }

    pub fn confirm_no(&mut self) {
        let Some(c) = self.confirm.take() else { return };
        self.pending_origin = ActionOrigin::Main;
        if let ConfirmAction::QuickToggle { index, .. } = c.action {
            if let Some(q) = self.tweaks.quick.get_mut(index) {
                q.checked = q.committed;
            }
        }
    }

    fn execute_confirm(&mut self, action: ConfirmAction) {
        match action {
            ConfirmAction::None => {}
            ConfirmAction::FinalAction { package, kind } => {
                let Some(serial) = self.serial() else {
                    self.pending_origin = ActionOrigin::Main;
                    self.show_message("提示", "设备未连接。", MsgKind::Warn);
                    return;
                };
                self.inflight_origin = Some(std::mem::replace(&mut self.pending_origin, ActionOrigin::Main));
                self.busy_actions += 1;
                workers::spawn_package_action(self.adb.clone(), serial, package, kind.into(), self.tx.clone());
            }
            ConfirmAction::Enable { package } => {
                let Some(serial) = self.serial() else {
                    self.pending_origin = ActionOrigin::Main;
                    self.show_message("提示", "设备未连接。", MsgKind::Warn);
                    return;
                };
                self.inflight_origin = Some(std::mem::replace(&mut self.pending_origin, ActionOrigin::Main));
                self.busy_actions += 1;
                workers::spawn_package_action(self.adb.clone(), serial, package, ActionKind::Enable, self.tx.clone());
            }
            ConfirmAction::StartPairing { addr } => {
                let host = addr.rsplit_once(':').map(|(h, _)| h.to_string()).unwrap_or_else(|| addr.clone());
                self.pairing = Some(PairingState {
                    connect_addr: addr,
                    pair_addr: format!("{host}:"),
                    code: String::new(),
                    error: String::new(),
                });
            }
            ConfirmAction::AnimApply { values } => {
                let Some(serial) = self.serial() else {
                    self.show_message("提示", "设备未连接。", MsgKind::Warn);
                    return;
                };
                self.tweaks.pending_ops += 1;
                self.tweaks.anim_status = "正在写入…".to_string();
                let n = values.len();
                workers::spawn_anim_apply(self.adb.clone(), serial, values, self.tx.clone());
                self.log.info(format!("动画参数写入：{n} 项"));
            }
            ConfirmAction::TimeoutApply { minutes } => {
                let Some(serial) = self.serial() else {
                    self.show_message("提示", "设备未连接。", MsgKind::Warn);
                    return;
                };
                self.tweaks.pending_ops += 1;
                workers::spawn_timeout_apply(self.adb.clone(), serial, minutes, self.tx.clone());
            }
            ConfirmAction::RefreshRange { min, max } => {
                let Some(serial) = self.serial() else {
                    self.show_message("提示", "设备未连接。", MsgKind::Warn);
                    return;
                };
                self.tweaks.pending_ops += 1;
                workers::spawn_refresh_range(self.adb.clone(), serial, min, max, self.tx.clone());
            }
            ConfirmAction::LockHz { hz } => {
                let Some(serial) = self.serial() else {
                    self.show_message("提示", "设备未连接。", MsgKind::Warn);
                    return;
                };
                self.tweaks.pending_ops += 1;
                self.tweaks.lock_status = "正在写入…".to_string();
                workers::spawn_lock_hz(self.adb.clone(), serial, hz, self.tx.clone());
            }
            ConfirmAction::RestoreSmart => {
                let Some(serial) = self.serial() else {
                    self.show_message("提示", "设备未连接。", MsgKind::Warn);
                    return;
                };
                self.tweaks.pending_ops += 1;
                workers::spawn_restore_smart_refresh(self.adb.clone(), serial, self.tx.clone());
            }
            ConfirmAction::StatusBarApply { changes } => {
                let Some(serial) = self.serial() else {
                    self.show_message("提示", "设备未连接。", MsgKind::Warn);
                    return;
                };
                self.tweaks.pending_ops += 1;
                workers::spawn_status_bar_apply(self.adb.clone(), serial, changes, self.log.clone(), self.tx.clone());
            }
            ConfirmAction::StatusBarRestore => {
                let Some(serial) = self.serial() else {
                    self.show_message("提示", "设备未连接。", MsgKind::Warn);
                    return;
                };
                self.tweaks.pending_ops += 1;
                workers::spawn_status_bar_restore(self.adb.clone(), serial, self.tx.clone());
            }
            ConfirmAction::QuickToggle { index, target_on } => {
                let Some(serial) = self.serial() else {
                    self.show_message("提示", "设备未连接。", MsgKind::Warn);
                    return;
                };
                self.tweaks.pending_ops += 1;
                workers::spawn_quick_toggle(self.adb.clone(), serial, index, target_on, self.tx.clone());
            }
            ConfirmAction::DetailPerm { package, perm, grant, mode, op } => {
                let Some(serial) = self.serial() else {
                    self.show_message("提示", "设备未连接。", MsgKind::Warn);
                    return;
                };
                if let Some(d) = self.detail.as_mut().filter(|d| d.package == package) {
                    d.pending_ops += 1;
                    d.status = None;
                }
                workers::spawn_detail_perm(self.adb.clone(), serial, package, perm, grant, mode, op, self.tx.clone());
            }
            ConfirmAction::DetailBoot { package, allow, components } => {
                let Some(serial) = self.serial() else {
                    self.show_message("提示", "设备未连接。", MsgKind::Warn);
                    return;
                };
                if let Some(d) = self.detail.as_mut().filter(|d| d.package == package) {
                    d.pending_ops += 1;
                }
                workers::spawn_detail_boot(self.adb.clone(), serial, package, components, allow, self.tx.clone());
            }
            ConfirmAction::DetailBg { package, allow } => {
                let Some(serial) = self.serial() else {
                    self.show_message("提示", "设备未连接。", MsgKind::Warn);
                    return;
                };
                if let Some(d) = self.detail.as_mut().filter(|d| d.package == package) {
                    d.pending_ops += 1;
                }
                workers::spawn_detail_bg(self.adb.clone(), serial, package, allow, self.tx.clone());
            }
        }
    }

    /// Advance the batch-operation queue when no blocking dialog is open.
    pub fn try_process_queue(&mut self) {
        if self.blocking_dialog_open() {
            return;
        }
        while let Some(entry) = self.queue.pop_front() {
            let Some(item) = self.packages.iter().find(|p| p.package_name == entry.package) else { continue };
            let ready = match entry.expect {
                QueueExpect::Disable => item.status == PackageStatus::Enabled && item.can_uninstall,
                QueueExpect::Enable => item.status == PackageStatus::Disabled,
            };
            if !ready {
                continue;
            }
            self.request_package_action_origin(&entry.package, entry.origin);
            // A blocking dialog (risk / confirm / message) should now be open.
            if self.blocking_dialog_open() {
                return;
            }
        }
        if let Some(kind) = self.queue_kind.take() {
            match kind {
                QueueKind::SafePreset => self.show_message("完成", "冗余服务处理完成。", MsgKind::Info),
                QueueKind::RestoreAll => self.show_message("完成", "还原完成。", MsgKind::Info),
            }
        }
    }

    // ───────────────────────── Toolbox batch ops ─────────────────────────

    pub fn bind_toolbox_item(&self, item: &crate::services::toolbox_data::ToolboxEntry) -> Option<&PackageItem> {
        for p in &self.packages {
            if p.package_name.eq_ignore_ascii_case(item.package) {
                return Some(p);
            }
            for alt in item.alternates {
                if p.package_name.eq_ignore_ascii_case(alt) {
                    return Some(p);
                }
            }
        }
        None
    }

    pub fn toolbox_action(&mut self, item: &crate::services::toolbox_data::ToolboxEntry) {
        if self.loading {
            self.show_message("加载中", "包列表正在加载中，请稍候再试（加载完成后此条目会自动绑定可用）。", MsgKind::Info);
            return;
        }
        let Some(bound) = self.bind_toolbox_item(item) else { return };
        let pkg = bound.package_name.clone();
        let origin = if bound.status == PackageStatus::Disabled {
            ActionOrigin::Main
        } else {
            ActionOrigin::Toolbox { key: item.name.to_string() }
        };
        self.request_package_action_origin(&pkg, origin);
    }

    pub fn start_safe_preset(&mut self) {
        let mut targets: Vec<(String, String)> = Vec::new(); // (key, package)
        for cat in crate::services::toolbox_data::CATEGORIES {
            for it in cat.items {
                if !it.safe_preset {
                    continue;
                }
                if let Some(b) = self.bind_toolbox_item(it) {
                    if b.status == PackageStatus::Enabled && b.can_uninstall {
                        if !targets.iter().any(|(_, p)| p == &b.package_name) {
                            targets.push((it.name.to_string(), b.package_name.clone()));
                        }
                    }
                }
            }
        }
        if targets.is_empty() {
            self.show_message("一键停用", "没有可停用的冗余服务（可能已全部停用或未加载包列表）。", MsgKind::Info);
            return;
        }
        let list_text = targets
            .iter()
            .map(|(name, pkg)| {
                let status = self.packages.iter().find(|p| &p.package_name == pkg).map(|p| p.status_display()).unwrap_or("");
                format!("  • {name}（{pkg}）- {status}")
            })
            .collect::<Vec<_>>()
            .join("\n");
        let text = format!(
            "将逐个双重确认后停用以下 {} 个冗余服务：\n\n{list_text}\n\n每个包都会弹出确认弹窗，你可以在弹窗中逐个取消。\n\n继续吗？",
            targets.len()
        );
        self.queue.clear();
        for (key, pkg) in targets {
            self.queue.push_back(QueueEntry { package: pkg, origin: ActionOrigin::PresetQueue { key }, expect: QueueExpect::Disable });
        }
        self.queue_kind = Some(QueueKind::SafePreset);
        self.show_confirm("一键停用冗余服务", text, false, ConfirmAction::None);
    }

    pub fn start_restore_all(&mut self) {
        if self.toolbox_session.is_empty() {
            self.show_message("还原所有操作", "本次会话没有通过工具箱停用过任何包。", MsgKind::Info);
            return;
        }
        // Resolve session keys to currently bound, disabled packages.
        let mut entries: Vec<(String, String)> = Vec::new(); // (key, package)
        for key in &self.toolbox_session {
            for cat in crate::services::toolbox_data::CATEGORIES {
                let mut found = false;
                for it in cat.items {
                    if it.name == key {
                        if let Some(b) = self.bind_toolbox_item(it) {
                            if b.status == PackageStatus::Disabled {
                                entries.push((key.clone(), b.package_name.clone()));
                            }
                        }
                        found = true;
                        break;
                    }
                }
                if found {
                    break;
                }
            }
        }
        if entries.is_empty() {
            self.show_message("还原所有操作", "本次会话通过工具箱停用的包均已无需还原。", MsgKind::Info);
            return;
        }
        let restore_list = entries
            .iter()
            .map(|(key, pkg)| format!("  • {key}（{pkg}）"))
            .collect::<Vec<_>>()
            .join("\n");
        let text = format!(
            "将还原本次会话通过工具箱停用的 {} 个包（逐个双重确认）：\n\n{restore_list}\n\n继续吗？",
            entries.len()
        );
        self.queue.clear();
        for (key, pkg) in entries {
            self.queue.push_back(QueueEntry { package: pkg, origin: ActionOrigin::RestoreQueue { key }, expect: QueueExpect::Enable });
        }
        self.queue_kind = Some(QueueKind::RestoreAll);
        self.show_confirm("还原所有操作", text, false, ConfirmAction::None);
    }

    // ───────────────────────── Wireless / misc commands ─────────────────────────

    pub fn open_wireless_input(&mut self) {
        self.input = Some(InputState {
            title: "连接无线 ADB".to_string(),
            prompt: "输入手机 IP:端口（如 192.168.1.100:5555）。\n手机需先在开发者选项中开启『无线调试』并处于同一 Wi-Fi。".to_string(),
            value: self.settings.last_wireless_address.clone(),
            action: InputAction::WirelessConnect,
        });
    }

    pub fn input_submit(&mut self) {
        let Some(input) = self.input.take() else { return };
        match input.action {
            InputAction::WirelessConnect => {
                let addr = input.value.trim().to_string();
                if addr.is_empty() {
                    return;
                }
                self.busy_actions += 1;
                workers::spawn_wireless_connect(self.adb.clone(), addr, self.tx.clone());
            }
        }
    }

    pub fn pair_submit(&mut self) {
        let Some(mut p) = self.pairing.take() else { return };
        let pair_addr = p.pair_addr.trim().to_string();
        let code = p.code.trim().to_string();
        if pair_addr.is_empty() || code.is_empty() {
            p.error = "请填写配对地址与 6 位配对码。".to_string();
            self.pairing = Some(p);
            return;
        }
        p.pair_addr = pair_addr.clone();
        p.code = code.clone();
        let connect_addr = p.connect_addr.clone();
        self.pairing_last = Some(p);
        self.busy_actions += 1;
        workers::spawn_pair(self.adb.clone(), pair_addr, code, connect_addr, self.tx.clone());
    }

    pub fn disconnect_device(&mut self) {
        let serial = self.device.as_ref().map(|d| d.serial.clone());
        let msg = match &serial {
            Some(s) if s.contains(':') => format!("已断开：{s}"),
            _ => "已断开全部无线连接".to_string(),
        };
        self.log.info(msg);
        let target = serial.filter(|s| s.contains(':'));
        self.stop_monitor_threads();
        self.monitor = MonitorUi::new();
        self.device = None;
        self.packages.clear();
        self.loaded = false;
        self.selected = None;
        self.detail = None;
        self.device_chooser = None;
        self.pairing = None;
        self.queue.clear();
        self.queue_kind = None;
        self.busy_actions += 1;
        workers::spawn_disconnect(self.adb.clone(), target, self.tx.clone());
    }

    pub fn import_knowledge(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("导入外部知识库 JSON")
            .add_filter("JSON 文件 (*.json)", &["json"])
            .add_filter("所有文件 (*.*)", &["*"])
            .pick_file()
        else {
            return;
        };
        let result = {
            let mut kb = self.kb.write().unwrap_or_else(|e| e.into_inner());
            kb.import(&path, &self.log)
        };
        match result {
            Ok(_added) => {
                self.kb_source = self.kb.read().unwrap_or_else(|e| e.into_inner()).source.clone();
                let count = self.kb.read().unwrap_or_else(|e| e.into_inner()).count();
                self.show_message(
                    "导入成功",
                    format!("知识库导入成功，当前共 {count} 条。\n重新拉取包列表后生效。"),
                    MsgKind::Success,
                );
            }
            Err(e) => self.show_message("导入失败", format!("导入失败：{e}"), MsgKind::Error),
        }
    }

    pub fn export_log(&mut self) {
        match self.log.export() {
            Ok(file) => {
                let p = file.display().to_string();
                self.log.info(format!("日志已导出：{p}"));
                self.show_message("导出成功", format!("日志已导出：\n{p}"), MsgKind::Success);
            }
            Err(e) => self.show_message("导出失败", format!("导出失败：{e}"), MsgKind::Error),
        }
    }

    pub fn backup_selected(&mut self) {
        let Some(pkg) = self.selected.clone() else {
            self.show_message("提示", "请先在列表中选择一个应用。", MsgKind::Info);
            return;
        };
        let Some(item) = self.packages.iter().find(|p| p.package_name == pkg).cloned() else { return };
        if item.source_apk_path.is_empty() || !item.source_apk_path.to_ascii_lowercase().ends_with(".apk") {
            self.show_message("无法备份", "该包没有可备份的 APK 路径（可能是拆分 APK 或无权限读取）。", MsgKind::Warn);
            return;
        }
        let serial = self.device.as_ref().map(|d| d.serial.clone()).unwrap_or_else(|| "device".to_string());
        let dir = self.paths.backup_dir.join(&serial);
        self.busy_actions += 1;
        self.backup_progress = Some(format!("正在备份 {} …", item.package_name));
        workers::spawn_backup(self.adb.clone(), serial, item.package_name.clone(), item.source_apk_path.clone(), dir, self.tx.clone());
    }

    // ───────────────────────── Message pump ─────────────────────────

    pub fn handle_msg(&mut self, msg: Msg, ctx: &egui::Context) {
        match msg {
            Msg::DeviceScanDone(devices) => {
                self.devices_scan = false;
                if devices.is_empty() {
                    self.stop_monitor_threads();
                    self.device = None;
                    self.log.info("未检测到设备。请：1) 插上 USB；2) 手机打开 USB 调试；3) 在手机上允许 RSA 调试授权弹窗。");
                    if self.loading {
                        self.loading = false;
                        self.progress_text.clear();
                    }
                    self.show_message(
                        "无设备",
                        "未检测到设备。\n\n请检查：\n1. 手机已插 USB 线\n2. 已开启开发者选项与 USB 调试\n3. 手机弹出的『允许 USB 调试』已点允许",
                        MsgKind::Info,
                    );
                    return;
                }
                if devices.len() == 1 {
                    let d = devices[0].clone();
                    self.begin_select_device(d);
                } else {
                    self.device_chooser = Some(devices);
                }
            }
            Msg::DeviceSelected(Ok(info)) => {
                self.log.info(format!(
                    "设备就绪：{} {} | {} | Android {} (API {})",
                    info.brand, info.model, info.magic_os_version, info.android_version, info.sdk_version
                ));
                self.apply_device(info);
            }
            Msg::DeviceSelected(Err(e)) => {
                self.device_selecting = false;
                self.show_message("错误", format!("读取设备信息失败：{e}"), MsgKind::Error);
            }
            Msg::PackagesProgress { done, total } => {
                self.progress_done = done;
                self.progress_total = total;
                self.progress_text = if done == 0 {
                    "正在解析包详情…".to_string()
                } else {
                    format!("解析进度 {done}/{total}")
                };
            }
            Msg::PackagesLoaded { items } => {
                self.loading = false;
                self.loaded = true;
                self.packages = items;
                let unknown = self.packages.iter().filter(|p| p.is_unknown).count();
                let critical = self.packages.iter().filter(|p| p.package_type == PackageType::SystemCritical).count();
                self.progress_text = format!("加载完成：{} 个包", self.packages.len());
                self.log.info(format!(
                    "包列表加载完成：{} 个（未知 {} / 核心禁止 {}）",
                    self.packages.len(),
                    unknown,
                    critical
                ));
                self.selected = None;
                self.sort = None;
            }
            Msg::PackagesFailed(e) => {
                self.loading = false;
                self.progress_text.clear();
                self.log.error(format!("拉取包列表失败：{e}"));
                self.show_message("错误", format!("拉取包列表失败：{e}"), MsgKind::Error);
            }
            Msg::ActionDone { package, kind, ok, reason } => {
                self.busy_actions = self.busy_actions.saturating_sub(1);
                let origin = self.inflight_origin.take().unwrap_or(ActionOrigin::Main);
                let label = self.packages.iter().find(|p| p.package_name == package).map(|p| p.app_label.clone()).unwrap_or_else(|| package.clone());
                let verb = match kind {
                    ActionKind::Uninstall => "卸载",
                    ActionKind::Disable => "停用",
                    ActionKind::Enable => "还原",
                };
                if ok {
                    if let Some(item) = self.packages.iter_mut().find(|p| p.package_name == package) {
                        item.status = match kind {
                            ActionKind::Uninstall => PackageStatus::Uninstalled,
                            ActionKind::Disable => PackageStatus::Disabled,
                            ActionKind::Enable => PackageStatus::Enabled,
                        };
                        let hist = match kind {
                            ActionKind::Uninstall => "卸载成功 (pm uninstall -k --user 0)".to_string(),
                            ActionKind::Disable => "停用成功 (pm disable-user --user 0)".to_string(),
                            ActionKind::Enable => "还原启用成功 (pm enable)".to_string(),
                        };
                        item.add_history(&hist);
                    }
                    self.session_actions += 1;
                    self.record_session(format!("{verb}成功：{label}（{package}）"));
                    self.log.info(format!("[{package}] {verb}成功"));
                    // Toolbox session bookkeeping
                    match (&kind, origin) {
                        (ActionKind::Disable, ActionOrigin::Toolbox { key }) | (ActionKind::Disable, ActionOrigin::PresetQueue { key }) => {
                            if !self.toolbox_session.iter().any(|k| k == &key) {
                                self.toolbox_session.push(key);
                            }
                        }
                        (ActionKind::Enable, ActionOrigin::Toolbox { key }) | (ActionKind::Enable, ActionOrigin::RestoreQueue { key }) => {
                            self.toolbox_session.retain(|k| k != &key);
                        }
                        _ => {}
                    }
                    match kind {
                        ActionKind::Uninstall => self.show_message("成功", format!("『{label}』卸载成功。"), MsgKind::Success),
                        ActionKind::Disable => self.show_message("成功", format!("『{label}』停用成功。"), MsgKind::Success),
                        ActionKind::Enable => self.show_message("成功", format!("『{label}』已还原启用。"), MsgKind::Success),
                    }
                } else {
                    if let Some(item) = self.packages.iter_mut().find(|p| p.package_name == package) {
                        item.add_history(&format!("{verb}失败：{reason}"));
                    }
                    self.record_session(format!("{verb}失败：{label}（{reason}）"));
                    self.log.error(format!("[{package}] {verb}失败：{reason}"));
                    if kind == ActionKind::Enable {
                        self.show_message("操作失败", format!("『{label}』还原失败。\n\n可能原因：{reason}"), MsgKind::Error);
                    } else {
                        self.show_message(
                            "操作失败",
                            format!("『{label}』{verb}失败。\n\n可能原因：{reason}\n\n详见日志窗口。"),
                            MsgKind::Error,
                        );
                    }
                }
            }
            Msg::BackupDone { package, ok, message, dir } => {
                self.busy_actions = self.busy_actions.saturating_sub(1);
                self.backup_progress = None;
                let label = self.packages.iter().find(|p| p.package_name == package).map(|p| p.app_label.clone()).unwrap_or_else(|| package.clone());
                if ok {
                    if let Some(item) = self.packages.iter_mut().find(|p| p.package_name == package) {
                        item.add_history(&format!("APK 已备份到 {dir}"));
                    }
                    self.session_actions += 1;
                    self.record_session(format!("APK 备份：{label} → {dir}"));
                    self.log.info(format!("[{package}] APK 备份完成：{dir}"));
                    self.show_message("备份成功", format!("备份完成！\n\n目录：{dir}"), MsgKind::Success);
                } else {
                    self.log.error(format!("[{package}] 备份失败：{message}"));
                    self.show_message("备份失败", format!("备份失败：\n{message}"), MsgKind::Error);
                }
            }
            Msg::WirelessDone { addr, ok, output, diag } => {
                self.busy_actions = self.busy_actions.saturating_sub(1);
                if ok {
                    self.settings.last_wireless_address = addr.clone();
                    self.settings.save(&self.paths.settings_file());
                    self.log.info(format!("无线连接成功：{addr}（已记住地址）"));
                    self.refresh_device();
                } else {
                    self.log.error(format!("无线连接失败：{}", output.trim()));
                    if diag.contains("配对") {
                        self.show_confirm(
                            "需要配对",
                            format!("{diag}\n\n现在进行配对吗？（手机端请先打开「无线调试 → 使用配对码配对设备」弹窗）"),
                            false,
                            ConfirmAction::StartPairing { addr },
                        );
                    } else {
                        self.show_message("无线 ADB", diag, MsgKind::Error);
                        if let Some(m) = self.msg.as_mut() {
                            m.wireless_retry = true;
                        }
                    }
                }
            }
            Msg::PairDone { pair_addr, connect_addr, pair_ok, pair_msg, connect_ok, connect_msg } => {
                self.busy_actions = self.busy_actions.saturating_sub(1);
                if !pair_ok {
                    self.show_message(
                        "配对失败",
                        format!(
                            "配对失败：\n{pair_msg}\n\n常见原因：\n① 配对端口填成了主页面端口（配对端口在『使用配对码配对设备』弹窗里，每次打开都不同）；\n② 配对码已超时刷新 → 关闭手机弹窗重开一次；\n③ 手机弹窗已关闭 → 需重新打开后再试。"
                        ),
                        MsgKind::Error,
                    );
                    // Reopen the pairing dialog with the previous values for retry.
                    if let Some(mut last) = self.pairing_last.clone() {
                        last.error = String::new();
                        self.pairing = Some(last);
                    }
                } else {
                    self.pairing_last = None;
                    self.log.info(format!("配对成功：{pair_addr}"));
                    if connect_ok {
                        self.settings.last_wireless_address = connect_addr.clone();
                        self.settings.save(&self.paths.settings_file());
                        self.log.info(format!("无线连接成功：{connect_addr}（配对后自动重连）"));
                        self.refresh_device();
                    } else {
                        self.show_message(
                            "无线 ADB",
                            format!("配对已成功，但连接 {connect_addr} 仍失败：\n{connect_msg}"),
                            MsgKind::Warn,
                        );
                    }
                }
            }
            Msg::Disconnected => {
                self.busy_actions = self.busy_actions.saturating_sub(1);
            }
            Msg::DetailLoaded { package, result } => {
                if let Some(d) = self.detail.as_mut().filter(|d| d.package == package) {
                    d.loading = false;
                    match result {
                        Ok(detail) => {
                            d.detail = Some(detail);
                            d.error = None;
                        }
                        Err(e) => {
                            d.error = Some(e);
                        }
                    }
                }
            }
            Msg::DetailOpDone { package, ok, message } => {
                if let Some(d) = self.detail.as_mut().filter(|d| d.package == package) {
                    d.pending_ops = d.pending_ops.saturating_sub(1);
                    d.status = Some((ok, message));
                    // Reload on both success and failure so switches always
                    // reflect the real state on the device.
                    d.loading = true;
                    let item = d.item.clone();
                    if let Some(serial) = self.serial() {
                        workers::spawn_detail_load(self.adb.clone(), serial, item, self.tx.clone());
                    }
                }
            }
            Msg::IconLoaded { package, icon } => {
                self.icon_pending.remove(&package);
                match icon {
                    Some(dec) => {
                        let image = egui::ColorImage::from_rgba_unmultiplied([dec.width, dec.height], &dec.rgba);
                        let tex = ctx.load_texture(format!("icon_{package}"), image, egui::TextureOptions::LINEAR);
                        self.icon_textures.insert(package, tex);
                    }
                    None => {
                        self.icon_failed.insert(package);
                    }
                }
            }
            Msg::TweakReadDone(res) => self.apply_tweak_read(res),
            Msg::TweakOpDone { target, result } => self.apply_tweak_op(target, result),
            Msg::MonitorStatus(snapshot) => {
                if snapshot.traffic_ok {
                    self.monitor.traffic_refreshed = true;
                }
                self.monitor.refresh_text = format!("更新于 {}", chrono::Local::now().format("%H:%M:%S"));
                self.monitor.snapshot = Some(snapshot);
            }
            Msg::ForegroundProbe(pkg) => {
                self.monitor.probing = false;
                let Some(pkg) = pkg else {
                    self.show_message("提示", "无法获取当前前台应用，请确认设备已连接且屏幕已解锁。", MsgKind::Warn);
                    return;
                };
                if pkg.to_lowercase().ends_with(".launcher") || pkg.ends_with("Launcher") {
                    self.show_message("提示", "当前前台是桌面。请先打开要监测的游戏/应用，再点击【开始统计】。", MsgKind::Info);
                    return;
                }
                self.monitor_start_sampler(pkg);
            }
            Msg::MonitorSample(s) => {
                if !self.monitor.sampling {
                    return;
                }
                if self.monitor.battery_start < 0 {
                    self.monitor.battery_start = s.battery_level;
                }
                let n = s.second + 1;
                self.monitor.live_text = format!(
                    "实时：{} FPS · 电池 {:.1}°C · CPU {:.1}°C · CPU占用 {:.0}% · 卡顿帧 {:.0}%{}",
                    s.fps, s.battery_temp, s.cpu_temp, s.cpu_percent, s.jank_percent,
                    if s.fps == 0 { "（未捕获渲染帧，重试中）" } else { "" }
                );
                self.monitor.bat_legend = format!("电池温度 {:.1}°C", s.battery_temp);
                self.monitor.cpu_legend = format!("CPU温度 {:.1}°C", s.cpu_temp);
                self.monitor.elapsed_text = format!("已统计 {n} 秒 · {}分{}秒 · {}% 电量", n / 60, n % 60, s.battery_level);
                self.monitor.samples.push(s);
            }
            Msg::MonitorSamplerStopped => {}
        }
    }

    // ───────────────────────── Tweaks logic ─────────────────────────

    pub fn tweak_read_all(&mut self) {
        let Some(serial) = self.serial() else {
            self.show_message("提示", "设备未连接。", MsgKind::Warn);
            return;
        };
        if self.tweaks.reading {
            return;
        }
        self.tweaks.reading = true;
        workers::spawn_tweak_read_all(self.adb.clone(), serial, self.tx.clone());
    }

    fn apply_tweak_read(&mut self, res: TweakReadResult) {
        self.tweaks.reading = false;
        self.tweaks.aosp_version = res.aosp_version;
        self.tweaks.build_info = res.build_info;
        self.tweaks.resolution = res.resolution;
        self.tweaks.current_refresh = res.current_refresh;
        for (key, val) in &res.anim_values {
            if let Some(a) = self.tweaks.anims.iter_mut().find(|a| a.key == key) {
                a.system_value = val.clone();
                if let Ok(f) = val.trim().parse::<f64>() {
                    a.selected = if f == f.trunc() {
                        format!("{}", f as i64)
                    } else {
                        trim_float(f, 2)
                    };
                } else {
                    a.selected = val.clone();
                }
            }
        }
        if !res.timeout_status.is_empty() {
            self.tweaks.timeout_status = res.timeout_status;
        }
        for (i, (checked, committed)) in res.icon_states.into_iter().enumerate() {
            if let Some(t) = self.tweaks.icons.get_mut(i) {
                t.checked = checked;
                t.committed = committed;
            }
        }
        for (i, (checked, committed)) in res.quick_states.into_iter().enumerate() {
            if let Some(t) = self.tweaks.quick.get_mut(i) {
                t.checked = checked;
                t.committed = committed;
            }
        }
    }

    fn apply_tweak_op(&mut self, target: TweakTarget, result: Result<String, String>) {
        self.tweaks.pending_ops = self.tweaks.pending_ops.saturating_sub(1);
        match target {
            TweakTarget::Anim => {
                self.tweaks.anim_status = result.unwrap_or_else(|e| e);
            }
            TweakTarget::Timeout => {
                self.tweaks.timeout_status = result.unwrap_or_else(|e| e);
            }
            TweakTarget::RefreshRange => {
                self.tweaks.refresh_status = result.unwrap_or_else(|e| e);
            }
            TweakTarget::LockHz => {
                self.tweaks.lock_status = result.unwrap_or_else(|e| e);
            }
            TweakTarget::RestoreSmart => {
                self.tweaks.restore_status = result.unwrap_or_else(|e| e);
            }
            TweakTarget::StatusBarApply => match result {
                Ok(s) => {
                    for t in self.tweaks.icons.iter_mut() {
                        t.committed = t.checked;
                    }
                    self.tweaks.status_bar_status = s;
                }
                Err(e) => self.tweaks.status_bar_status = e,
            },
            TweakTarget::StatusBarRestore => match result {
                Ok(s) => {
                    for t in self.tweaks.icons.iter_mut() {
                        t.checked = true;
                        t.committed = true;
                    }
                    self.tweaks.status_bar_status = s;
                }
                Err(e) => self.tweaks.status_bar_status = e,
            },
            TweakTarget::Quick(i) => match result {
                Ok(s) => {
                    if let Some(q) = self.tweaks.quick.get_mut(i) {
                        q.committed = q.checked;
                    }
                    self.tweaks.quick_status = s;
                }
                Err(e) => {
                    if let Some(q) = self.tweaks.quick.get_mut(i) {
                        q.checked = q.committed;
                    }
                    self.tweaks.quick_status = e;
                }
            },
        }
    }

    pub fn apply_animations(&mut self) {
        if self.serial().is_none() {
            self.show_message("提示", "设备未连接。", MsgKind::Warn);
            return;
        }
        let mut values: Vec<(String, String, String)> = Vec::new();
        let mut lines: Vec<String> = Vec::new();
        let mut too_large: Vec<String> = Vec::new();
        for a in &self.tweaks.anims {
            let v = a.effective();
            let parsed = v.trim().parse::<f64>().ok().filter(|f| f.is_finite() && (0.0..=10.0).contains(f));
            let Some(f) = parsed else {
                self.show_message(
                    "输入有误",
                    format!("「{}」的倍数无效：{v}\n\n需要 0 ~ 10 之间的数字（0 = 关闭动画）。", a.name),
                    MsgKind::Warn,
                );
                return;
            };
            let value = trim_float(f, 3);
            lines.push(format!("  • {}: x{}", a.name, value));
            if f > 5.0 {
                too_large.push(format!("  • {}: x{}", a.name, value));
            }
            values.push((a.name.to_string(), a.key.to_string(), value));
        }
        if !too_large.is_empty() {
            let text = format!(
                "以下动画倍数设置得很大，动画播放会非常缓慢（慢动作效果），可能被误认为卡顿：\n\n{}\n\n确定要继续吗？",
                too_large.join("\n")
            );
            self.show_confirm("倍数过大提醒", text, false, ConfirmAction::AnimApply { values });
            return;
        }
        let text = format!(
            "将修改以下系统动画参数：\n\n{}\n\n修改立即生效（无需重启）。确认执行吗？",
            lines.join("\n")
        );
        self.show_confirm("修改动画缩放", text, false, ConfirmAction::AnimApply { values });
    }

    pub fn apply_timeout(&mut self) {
        let Ok(minutes) = self.tweaks.timeout_text.trim().parse::<i64>() else {
            self.show_message("输入有误", "请输入 5 ~ 600 之间的分钟数（秒数自动换算：分钟 × 60000ms）。", MsgKind::Warn);
            return;
        };
        if !(5..=600).contains(&minutes) {
            self.show_message("输入有误", "请输入 5 ~ 600 之间的分钟数（秒数自动换算：分钟 × 60000ms）。", MsgKind::Warn);
            return;
        }
        let ms = minutes * 60_000;
        let text = format!("将亮屏超时设置为 {minutes} 分钟（{ms} 毫秒）。\n\n过长亮屏会增加耗电，确认执行吗？");
        self.show_confirm("设置亮屏时间", text, false, ConfirmAction::TimeoutApply { minutes });
    }

    pub fn apply_refresh_range(&mut self) {
        let min = self.tweaks.refresh_min.trim().parse::<i64>().ok();
        let max = self.tweaks.refresh_max.trim().parse::<i64>().ok();
        let (Some(min), Some(max)) = (min, max) else {
            self.show_message("输入有误", "刷新率范围无效：需要 30 ~ 165 之间的数值，且最小值 ≤ 最大值。\n\n常见方案：90/120（默认智能）、60/60（锁定 60Hz 省电）、120/120（锁定 120Hz 全开）。", MsgKind::Warn);
            return;
        };
        if !(30..=165).contains(&min) || !(30..=165).contains(&max) || min > max {
            self.show_message("输入有误", "刷新率范围无效：需要 30 ~ 165 之间的数值，且最小值 ≤ 最大值。\n\n常见方案：90/120（默认智能）、60/60（锁定 60Hz 省电）、120/120（锁定 120Hz 全开）。", MsgKind::Warn);
            return;
        }
        let mode_text = if min == max {
            if min <= 60 { format!("锁定在 {min}Hz（省电）。") } else { format!("锁定在 {min}Hz（流畅优先）。") }
        } else {
            "智能动态切换。".to_string()
        };
        let text = format!("将屏幕刷新率范围设为 {min} ~ {max} Hz。\n\n{mode_text}\n\n部分机型系统可能限制该设置，确认执行吗？");
        self.show_confirm("设置刷新率", text, false, ConfirmAction::RefreshRange { min, max });
    }

    pub fn lock_selected_hz(&mut self) {
        let hz = self.tweaks.lock_hz.clone();
        let gear = match hz.as_str() {
            "60" => "0",
            "90" => "3",
            _ => "1",
        };
        let extra = if hz == "120" {
            "② 荣耀高频键 hw_screen_high_freq = 120（沿用已验证链路）\n".to_string()
        } else {
            String::new()
        };
        let aosp_no = if hz == "120" { "③" } else { "②" };
        let text = format!(
            "将系统全局锁定为 {hz}Hz。\n\n写入内容：\n① 荣耀档位键 secure/hw_screen_freq = {gear}（{hz}Hz 档，真机实测映射）\n{extra}{aosp_no} AOSP 键 min_refresh_rate = peak_refresh_rate = {hz}（双保险）\n\n生效方式：写入后需要【锁屏再点亮屏幕一次】（硬件模式切换只在显示重建时应用）。\n还原：点【恢复智能调度】。\n\n确认执行吗？"
        );
        self.show_confirm(&format!("全局锁定 {hz}Hz"), text, false, ConfirmAction::LockHz { hz });
    }

    pub fn restore_smart_refresh(&mut self) {
        let text = "恢复系统智能刷新率调度（回到荣耀默认档位）。\n\n写入内容：\n① 荣耀档位键 hw_screen_freq = 2（智能动态档，真机实测映射；注意 0 是标准 60Hz 档）\n② 删除 min/peak_refresh_rate 强制值\n\n生效方式：写入后需要【锁屏再点亮屏幕一次】。\n\n确认执行吗？".to_string();
        self.show_confirm("恢复智能调度", text, false, ConfirmAction::RestoreSmart);
    }

    pub fn apply_status_bar(&mut self) {
        let changes: Vec<StatusBarChange> = self
            .tweaks
            .icons
            .iter()
            .enumerate()
            .filter(|(_, t)| t.checked != t.committed)
            .map(|(i, t)| StatusBarChange { index: i, checked: t.checked })
            .collect();
        if changes.is_empty() {
            self.show_message("提示", "没有勾选变化，无需执行。", MsgKind::Info);
            return;
        }
        let lines = changes
            .iter()
            .map(|c| format!("  • {}: {}", ICON_DEFS[c.index].name, if c.checked { "显示" } else { "隐藏" }))
            .collect::<Vec<_>>()
            .join("\n");
        let text = format!(
            "将修改以下状态栏图标显示：\n\n{lines}\n\n图标隐藏通过系统 icon_blacklist 写入，支持时立即生效；厂商定制 SystemUI 可能不响应。\n\n确认执行吗？"
        );
        self.show_confirm("状态栏精简", text, false, ConfirmAction::StatusBarApply { changes });
    }

    pub fn restore_status_bar(&mut self) {
        let text = "将还原全部状态栏图标为默认显示状态（清空本工具管理的 icon_blacklist 词条，并把厂商开关置为显示）。\n\n确认执行吗？".to_string();
        self.show_confirm("还原状态栏", text, false, ConfirmAction::StatusBarRestore);
    }

    pub fn request_quick_toggle(&mut self, index: usize) {
        let def = &QUICK_DEFS[index];
        if def.read_only {
            self.show_message("只读项", "该项为基础调试开关，请在系统设置中操作（关闭 ADB 调试会导致本工具断连）。", MsgKind::Info);
            return;
        }
        let Some(q) = self.tweaks.quick.get(index) else { return };
        let target_on = q.checked;
        let action = if target_on { "开启" } else { "关闭" };
        let text = format!("将{action}「{}」。\n\n说明：{}\n\n确认执行吗？", def.name, def.desc);
        self.show_confirm(def.name, text, false, ConfirmAction::QuickToggle { index, target_on });
    }

    // ───────────────────────── Detail operations ─────────────────────────

    pub fn request_detail_perm(&mut self, perm: &PermissionItem) {
        let Some(d) = self.detail.as_ref() else { return };
        if !perm.can_toggle || d.pending_ops > 0 {
            return;
        }
        let package = d.package.clone();
        let grant = !perm.granted;
        let action_word = if grant { "授予" } else { "撤销" };
        let text = format!(
            "将{action_word}『{}』的权限：\n\n{}\n{}\n\n{}\n\n确认执行吗？",
            d.item.app_label, perm.name, perm.display_text(), perm.description
        );
        let danger = !grant && perm.level == PermLevel::Dangerous;
        self.show_confirm(
            "权限确认",
            text,
            danger,
            ConfirmAction::DetailPerm {
                package,
                perm: perm.name.clone(),
                grant,
                mode: perm.toggle_mode,
                op: perm.op_name.clone(),
            },
        );
    }

    pub fn request_detail_boot(&mut self, ctrl: &StartupControlItem) {
        let Some(d) = self.detail.as_ref() else { return };
        if !ctrl.has_toggle || d.pending_ops > 0 {
            return;
        }
        let allow = !ctrl.toggle_on;
        let text = if allow {
            format!("将允许『{}』开机自启动：启用 {} 个 BOOT_COMPLETED 接收器组件（pm enable）。\n\n确认执行吗？", d.item.app_label, ctrl.components.len())
        } else {
            format!("将禁止『{}』开机自启动：停用 {} 个 BOOT_COMPLETED 接收器组件（pm disable-user --user 0），可随时重新允许。\n\n确认执行吗？", d.item.app_label, ctrl.components.len())
        };
        self.show_confirm(
            "开机自启动",
            text,
            false,
            ConfirmAction::DetailBoot { package: d.package.clone(), allow, components: ctrl.components.clone() },
        );
    }

    pub fn request_detail_bg(&mut self, ctrl: &StartupControlItem) {
        let Some(d) = self.detail.as_ref() else { return };
        if !ctrl.has_toggle || d.pending_ops > 0 {
            return;
        }
        let allow = !ctrl.toggle_on;
        let text = format!(
            "将{}『{}』的后台活动（appops RUN_ANY_IN_BACKGROUND {}）。\n\n确认执行吗？",
            if allow { "允许" } else { "禁止" },
            d.item.app_label,
            if allow { "allow" } else { "deny" }
        );
        self.show_confirm(
            "后台活动",
            text,
            false,
            ConfirmAction::DetailBg { package: d.package.clone(), allow },
        );
    }

    // ───────────────────────── Monitor logic ─────────────────────────

    pub fn restart_status_loop(&mut self) {
        let Some(serial) = self.serial() else { return };
        let my = self.status_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.monitor.refresh_text = "正在刷新…".to_string();
        workers::spawn_monitor_status(self.adb.clone(), serial, self.status_gen.clone(), my, self.tx.clone());
    }

    pub fn monitor_refresh_now(&mut self) {
        if self.serial().is_some() {
            self.monitor.traffic_refreshed = false;
            self.restart_status_loop();
        }
    }

    pub fn monitor_start_game(&mut self) {
        if self.monitor.sampling || self.monitor.probing {
            return;
        }
        let Some(serial) = self.serial() else {
            self.show_message("提示", "设备未连接。", MsgKind::Warn);
            return;
        };
        self.monitor.probing = true;
        workers::spawn_foreground_probe(self.adb.clone(), serial, self.tx.clone());
    }

    fn monitor_start_sampler(&mut self, pkg: String) {
        let label = self
            .packages
            .iter()
            .find(|p| p.package_name == pkg)
            .map(|p| p.app_label.clone())
            .or_else(|| self.kb.read().unwrap_or_else(|e| e.into_inner()).match_pkg(&pkg).map(|e| e.name.clone()))
            .unwrap_or_default();
        self.monitor.sampling = true;
        self.monitor.samples.clear();
        self.monitor.summary = None;
        self.monitor.battery_start = -1;
        self.monitor.target_text = if label.is_empty() {
            format!("目标：{pkg}（开始统计时的前台应用）")
        } else {
            format!("目标：{label}（{pkg}） · 开始统计时的前台应用")
        };
        self.monitor.target_pkg = Some(pkg.clone());
        self.monitor.live_text = "实时：— FPS".to_string();
        self.monitor.bat_legend = "电池温度°C".to_string();
        self.monitor.cpu_legend = "CPU温度°C".to_string();
        self.monitor.elapsed_text = "已统计 0 秒 · 0分0秒".to_string();
        self.log.info(format!("[性能监测] 开始统计：{pkg}"));
        let my = self.sampler_gen.fetch_add(1, Ordering::SeqCst) + 1;
        workers::spawn_game_sampler(self.adb.clone(), self.serial().unwrap_or_default(), pkg, self.log.clone(), self.sampler_gen.clone(), my, self.tx.clone());
    }

    pub fn monitor_stop_game(&mut self) {
        if !self.monitor.sampling {
            return;
        }
        self.monitor.sampling = false;
        self.sampler_gen.fetch_add(1, Ordering::SeqCst);
        let count = self.monitor.samples.len();
        self.monitor.summary = Some(build_monitor_summary(&self.monitor.samples, self.monitor.battery_start));
        self.log.info(format!("[性能监测] 统计结束，样本 {count} 个"));
        if count > 0 {
            self.show_message(
                "统计完成",
                format!("统计完成：{count} 秒样本。\n\n摘要已显示，可点击【导出 Excel】保存完整数据。"),
                MsgKind::Info,
            );
        }
    }

    pub fn monitor_export(&mut self) {
        if self.monitor.samples.is_empty() {
            return;
        }
        let default_name = format!("游戏性能统计_{}.xlsx", chrono::Local::now().format("%Y%m%d_%H%M%S"));
        let Some(path) = rfd::FileDialog::new()
            .set_title("导出游戏性能统计")
            .add_filter("Excel 工作簿 (*.xlsx)", &["xlsx"])
            .set_file_name(&default_name)
            .save_file()
        else {
            return;
        };
        let path = if path.extension().map(|e| e.eq_ignore_ascii_case("xlsx")).unwrap_or(false) {
            path
        } else {
            path.with_extension("xlsx")
        };
        match export_monitor_xlsx(&path, &self.monitor) {
            Ok(()) => {
                let count = self.monitor.samples.len();
                let p = path.display().to_string();
                self.log.info(format!("游戏性能统计已导出：{p}"));
                self.show_message(
                    "导出成功",
                    format!("已导出：\n{p}\n\n包含「监测明细」（{count} 行逐秒数据）与「统计摘要」两个工作表。"),
                    MsgKind::Success,
                );
            }
            Err(e) => self.show_message("导出失败", format!("导出失败：{e}"), MsgKind::Error),
        }
    }

    // ───────────────────────── Filtering / sorting ─────────────────────────

    pub fn view_indices(&self) -> Vec<usize> {
        let tokens: Vec<String> = normalize_search(&self.search)
            .split_whitespace()
            .map(|s| s.to_lowercase())
            .collect();
        let mut idx: Vec<usize> = (0..self.packages.len())
            .filter(|&i| {
                let it = &self.packages[i];
                if self.hide_disabled && it.status == PackageStatus::Disabled {
                    return false;
                }
                if self.type_filter != "全部" && self.type_filter != it.type_display() {
                    return false;
                }
                for t in &tokens {
                    let hay = [
                        it.package_name.as_str(),
                        it.app_label.as_str(),
                        it.description.as_str(),
                        it.remark.as_str(),
                        it.malicious_name.as_str(),
                        it.malicious_category.as_str(),
                        it.malicious_reason.as_str(),
                    ];
                    if !hay.iter().any(|h| h.to_lowercase().contains(t.as_str())) {
                        return false;
                    }
                }
                true
            })
            .collect();
        if let Some((col, asc)) = self.sort {
            idx.sort_by(|&a, &b| {
                let ia = &self.packages[a];
                let ib = &self.packages[b];
                let ord = match col {
                    SortCol::AppName => ia.app_label.to_lowercase().cmp(&ib.app_label.to_lowercase()),
                    SortCol::PackageName => ia.package_name.cmp(&ib.package_name),
                    SortCol::PackageType => (ia.package_type as u8).cmp(&(ib.package_type as u8)),
                    SortCol::Risk => (ia.uninstall_risk as u8).cmp(&(ib.uninstall_risk as u8)),
                    SortCol::Malicious => ia.is_malicious.cmp(&ib.is_malicious),
                    SortCol::Status => (ia.status as u8).cmp(&(ib.status as u8)),
                    SortCol::InstallTime => ia.install_time.cmp(&ib.install_time),
                    SortCol::Kb => ia.kb_name.to_lowercase().cmp(&ib.kb_name.to_lowercase()),
                };
                let ord = ord.then_with(|| ia.package_name.cmp(&ib.package_name));
                if asc { ord } else { ord.reverse() }
            });
        }
        idx
    }

    pub fn toggle_sort(&mut self, col: SortCol) {
        self.sort = match self.sort {
            Some((c, asc)) if c == col => {
                if asc { Some((col, false)) } else { None }
            }
            _ => Some((col, true)),
        };
    }

    pub fn log_display_text(&mut self) -> String {
        let rev = self.log.revision();
        let skip = self.log_clear_count;
        if let Some((r, s, text)) = &self.log_cache {
            if *r == rev && *s == skip {
                return text.clone();
            }
        }
        let entries = self.log.entries();
        let skip = skip.min(entries.len());
        let mut lines: Vec<String> = Vec::with_capacity(entries.len().saturating_sub(skip));
        for (i, e) in entries.iter().enumerate().skip(skip) {
            lines.push(format!("{:>5}  {}", i - skip + 1, e.to_line()));
        }
        let mut text = lines.join("\n");
        const MAX_CHARS: usize = 60_000;
        let count = text.chars().count();
        if count > MAX_CHARS {
            let cut = count - MAX_CHARS;
            if let Some((byte_idx, _)) = text.char_indices().nth(cut) {
                let mut start = byte_idx;
                if let Some(nl) = text[byte_idx..].find('\n') {
                    start = byte_idx + nl + 1;
                }
                let mut kept = String::with_capacity(MAX_CHARS + 64);
                kept.push_str("…(较早日志已省略，行号仍连续递增；导出 TXT 仍含完整内容)…\n");
                kept.push_str(&text[start..]);
                text = kept;
            }
        }
        self.log_cache = Some((rev, skip, text.clone()));
        text
    }
}

// ───────────────────────── Free helpers ─────────────────────────

pub fn normalize_search(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c == '\u{3000}' {
            out.push(' ');
        } else if ('\u{FF01}'..='\u{FF5E}').contains(&c) {
            if let Some(ch) = char::from_u32(c as u32 - 0xFEE0) {
                out.push(ch);
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() { 0.0 } else { v.iter().sum::<f64>() / v.len() as f64 }
}

fn max_f(v: &[f64]) -> f64 {
    v.iter().cloned().fold(0.0, f64::max)
}

pub fn build_monitor_summary(samples: &[PerformanceSample], battery_start: i32) -> String {
    if samples.is_empty() {
        return String::new();
    }
    let fps: Vec<f64> = samples.iter().map(|s| s.fps as f64).filter(|f| *f > 0.0).collect();
    let avg_fps = mean(&fps);
    let std = if fps.len() > 1 {
        (fps.iter().map(|f| (f - avg_fps).powi(2)).sum::<f64>() / fps.len() as f64).sqrt()
    } else {
        0.0
    };
    let wave_rate = if avg_fps > 0.0 { std / avg_fps * 100.0 } else { 0.0 };
    let wave_level = if std < 2.0 {
        "低（稳定）"
    } else if std < 5.0 {
        "中（一般波动）"
    } else {
        "高（明显波动）"
    };
    let mut lines = vec![
        format!(
            "统计时长：{} 秒（{} 分钟） · 样本 {} 个",
            samples.len(),
            trim_float(samples.len() as f64 / 60.0, 1),
            samples.len()
        ),
        if !fps.is_empty() {
            format!(
                "帧率：平均 {} · 最高 {} · 最低 {}",
                trim_float(avg_fps, 1),
                trim_float(max_f(&fps), 1),
                trim_float(fps.iter().cloned().fold(f64::INFINITY, f64::min), 1)
            )
        } else {
            "帧率：未采集到渲染数据（游戏可能使用独立渲染通道）".to_string()
        },
        format!("帧率波动：±{}（波动率 {}%，{}）", trim_float(std, 1), trim_float(wave_rate, 1), wave_level),
        format!(
            "卡顿帧占比（帧间隔>20ms）：{}%（平均）",
            trim_float(mean(&samples.iter().map(|s| s.jank_percent).filter(|j| *j > 0.0).collect::<Vec<_>>()), 1)
        ),
        format!(
            "电池温度：平均 {}°C · 最高 {}°C",
            trim_float(mean(&samples.iter().map(|s| s.battery_temp).collect::<Vec<_>>()), 1),
            trim_float(max_f(&samples.iter().map(|s| s.battery_temp).collect::<Vec<_>>()), 1)
        ),
        format!(
            "CPU 温度：平均 {}°C · 最高 {}°C",
            trim_float(mean(&samples.iter().filter(|s| s.cpu_temp > 0.0).map(|s| s.cpu_temp).collect::<Vec<_>>()), 1),
            trim_float(max_f(&samples.iter().map(|s| s.cpu_temp).collect::<Vec<_>>()), 1)
        ),
        format!(
            "CPU 占用：平均 {}% · 峰值 {}%",
            trim_float(mean(&samples.iter().map(|s| s.cpu_percent).collect::<Vec<_>>()), 1),
            trim_float(max_f(&samples.iter().map(|s| s.cpu_percent).collect::<Vec<_>>()), 1)
        ),
    ];
    let last = samples.last().unwrap();
    if battery_start >= 0 && last.battery_level != battery_start {
        let drop = battery_start - last.battery_level;
        let per_hour = if samples.len() > 60 {
            Some(drop as f64 / (samples.len() as f64 / 3600.0))
        } else {
            None
        };
        lines.push(format!(
            "电量：{}% → {}%（下降 {}%{}）",
            battery_start,
            last.battery_level,
            drop,
            per_hour.map(|p| format!("，约 {}%/小时", trim_float(p, 1))).unwrap_or_default()
        ));
    }
    lines.join("\n")
}

fn export_monitor_xlsx(path: &std::path::Path, m: &MonitorUi) -> anyhow::Result<()> {
    let mut detail: Vec<Vec<XCell>> = Vec::new();
    detail.push(
        ["时间", "相对秒", "FPS", "电池温度°C", "CPU温度°C", "CPU占用%", "卡顿帧占比%", "电量%"]
            .iter()
            .map(|s| XCell::from(*s))
            .collect(),
    );
    for s in &m.samples {
        detail.push(vec![
            XCell::from(s.time.format("%H:%M:%S").to_string()),
            XCell::from(s.second as i64),
            XCell::from(s.fps as i64),
            XCell::from(s.battery_temp),
            XCell::from(s.cpu_temp),
            XCell::from(s.cpu_percent),
            XCell::from(s.jank_percent),
            XCell::from(s.battery_level as i64),
        ]);
    }
    let samples = &m.samples;
    let fps: Vec<f64> = samples.iter().map(|s| s.fps as f64).filter(|f| *f > 0.0).collect();
    let avg_fps = mean(&fps);
    let std = if fps.len() > 1 {
        (fps.iter().map(|f| (f - avg_fps).powi(2)).sum::<f64>() / fps.len() as f64).sqrt()
    } else {
        0.0
    };
    let round = |v: f64, d: i32| -> f64 {
        let p = 10f64.powi(d);
        (v * p).round() / p
    };
    let summary_rows: Vec<(&str, XCell)> = vec![
        ("指标", XCell::from("数值")),
        ("目标应用", XCell::from(m.target_text.clone())),
        ("统计时长(秒)", XCell::from(samples.len() as i64)),
        ("帧率-平均", XCell::from(round(avg_fps, 1))),
        ("帧率-最高", XCell::from(if fps.is_empty() { 0.0 } else { max_f(&fps) })),
        ("帧率-最低", XCell::from(if fps.is_empty() { 0.0 } else { fps.iter().cloned().fold(f64::INFINITY, f64::min) })),
        ("帧率波动(标准差)", XCell::from(round(std, 2))),
        ("波动率%", XCell::from(if avg_fps > 0.0 { std / avg_fps * 100.0 } else { 0.0 })),
        ("卡顿帧占比%(平均)", XCell::from(round(mean(&samples.iter().map(|s| s.jank_percent).collect::<Vec<_>>()), 2))),
        ("电池温度-平均°C", XCell::from(round(mean(&samples.iter().map(|s| s.battery_temp).collect::<Vec<_>>()), 1))),
        ("电池温度-最高°C", XCell::from(round(max_f(&samples.iter().map(|s| s.battery_temp).collect::<Vec<_>>()), 1))),
        ("CPU温度-平均°C", XCell::from(round(mean(&samples.iter().map(|s| s.cpu_temp).collect::<Vec<_>>()), 1))),
        ("CPU温度-最高°C", XCell::from(round(max_f(&samples.iter().map(|s| s.cpu_temp).collect::<Vec<_>>()), 1))),
        ("CPU占用-平均%", XCell::from(round(mean(&samples.iter().map(|s| s.cpu_percent).collect::<Vec<_>>()), 1))),
        ("CPU占用-峰值%", XCell::from(round(max_f(&samples.iter().map(|s| s.cpu_percent).collect::<Vec<_>>()), 1))),
        ("电量-起始%", XCell::from(m.battery_start.max(0) as i64)),
        ("电量-结束%", XCell::from(samples.last().map(|s| s.battery_level).unwrap_or(0) as i64)),
    ];
    let summary: Vec<Vec<XCell>> = summary_rows.into_iter().map(|(k, v)| vec![XCell::from(k), v]).collect();
    xlsx::write_xlsx(path, &[Sheet::new("监测明细", detail), Sheet::new("统计摘要", summary)])
}

// ───────────────────────── eframe App ─────────────────────────

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Auto-detect ADB devices once on startup (matches the original app:
        // "程序启动后自动检测 adb\adb.exe 与连接的设备").
        if self.startup_scan_pending {
            self.startup_scan_pending = false;
            self.refresh_device();
        }
        while let Ok(msg) = self.rx.try_recv() {
            self.handle_msg(msg, ctx);
        }
        self.try_process_queue();

        // ── Top area: warning banner, toolbar, tabs ──
        egui::TopBottomPanel::top("top_area")
            .frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::same(0)))
            .show_separator_line(false)
            .show(ctx, |ui| {
                // Warning banner
                egui::Frame::new()
                    .fill(theme::DANGER_LIGHT)
                    .inner_margin(egui::Margin::symmetric(16, 7))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new("⚠ 本工具为 ADB 调试辅助，非 ROOT 工具：系统包仅停用不删除；操作前建议备份手机数据；禁用核心包可能导致设备异常。")
                                    .size(12.5)
                                    .color(theme::DANGER_DARK),
                            );
                        });
                    });
                // thin separator
                let (sep_rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
                ui.painter().rect_filled(sep_rect, 0.0, theme::DANGER_BORDER);

                // Toolbar
                egui::Frame::new()
                    .fill(Color32::from_rgb(0xF8, 0xFB, 0xFF))
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        self.ui_toolbar(ui);
                    });
                let (sep_rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
                ui.painter().rect_filled(sep_rect, 0.0, theme::BORDER);

                // Tabs
                egui::Frame::new()
                    .fill(theme::BG)
                    .inner_margin(egui::Margin::symmetric(14, 6))
                    .show(ui, |ui| {
                        self.ui_tabs(ui);
                    });
            });

        // ── Bottom status bar ──
        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(0xF7, 0xFA, 0xFF))
                    .inner_margin(egui::Margin::symmetric(14, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let total = self.packages.len();
                    let enabled = self.packages.iter().filter(|p| p.status == PackageStatus::Enabled).count();
                    let disabled = self.packages.iter().filter(|p| p.status == PackageStatus::Disabled).count();
                    let uninstalled = self.packages.iter().filter(|p| p.status == PackageStatus::Uninstalled).count();
                    let left = if total == 0 {
                        format!("知识库：{}  |  尚未加载数据", self.kb_source)
                    } else {
                        format!(
                            "知识库：{}  |  共 {} 个包（启用 {} / 停用 {} / 已卸载 {}）",
                            self.kb_source, total, enabled, disabled, uninstalled
                        )
                    };
                    ui.label(RichText::new(left).size(12.0).color(theme::TEXT_SECONDARY));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new("仅自用 · 操作前建议备份手机 · 不做系统限制绕过").size(12.0).color(theme::TEXT_SECONDARY));
                    });
                });
            });

        // ── Central content ──
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::symmetric(14, 10)))
            .show(ctx, |ui| match self.tab {
                Tab::Apps => self.ui_apps(ui),
                Tab::Toolbox => self.ui_toolbox(ui),
                Tab::Tweaks => self.ui_tweaks(ui),
                Tab::Features => self.ui_features(ui),
                Tab::Monitor => self.ui_monitor(ui),
            });

        // ── Dialogs (always on top) ──
        crate::ui_dialogs::render_dialogs(self, ctx);

        if self.loading || self.devices_scan || self.device_selecting || self.busy_actions > 0 || self.tweaks.pending_ops > 0 || self.monitor.sampling || self.monitor.probing {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        } else if self.monitor.snapshot.is_some() || self.device_online() {
            ctx.request_repaint_after(std::time::Duration::from_millis(400));
        }
    }
}

impl App {
    fn ui_toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
            let ghost = BtnStyle::ghost().with_height(32.0).with_pad(12.0);
            let accent = BtnStyle::accent().with_height(32.0).with_pad(13.0).with_bold();

            if button(ui, "刷新设备", !self.devices_scan && !self.device_selecting, &ghost).clicked() {
                self.refresh_device();
            }
            if button(ui, "连接无线 ADB", self.busy_actions == 0, &ghost).clicked() {
                self.open_wireless_input();
            }
            if button(ui, "断开连接", self.device.is_some(), &ghost).clicked() {
                self.disconnect_device();
            }
            if button(ui, "拉取全部应用包", self.device_online() && !self.loading, &accent).clicked() {
                self.load_packages();
            }
            if button(ui, "备份选中 APK", self.selected.is_some() && !self.loading && self.device_online(), &ghost).clicked() {
                self.backup_selected();
            }
            if button(ui, "导入外部知识库", true, &ghost).clicked() {
                self.import_knowledge();
            }
            if button(ui, "执行日志", true, &ghost).clicked() {
                self.show_log = true;
            }

            // divider
            let (rect, _) = ui.allocate_exact_size(egui::vec2(9.0, 22.0), egui::Sense::hover());
            let x = rect.center().x;
            ui.painter().line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())], egui::Stroke::new(1.0_f32, theme::BORDER_STRONG));

            // search box
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .id(egui::Id::new("search_box"))
                    .hint_text(RichText::new("搜索应用名称 / 包名，空格分隔多关键词").color(theme::TEXT_MUTED))
                    .desired_width(250.0)
                    .font(egui::FontId::new(13.0, egui::FontFamily::Proportional))
                    .margin(egui::Margin::symmetric(10, 7)),
            );

            // type filter dropdown
            egui::ComboBox::from_id_salt("type_filter")
                .selected_text(RichText::new(self.type_filter.clone()).size(13.0))
                .width(92.0)
                .show_ui(ui, |ui| {
                    for opt in ["全部", "第三方", "系统", "核心系统"] {
                        ui.selectable_value(&mut self.type_filter, opt.to_string(), opt);
                    }
                });

            let mut hide = self.hide_disabled;
            if checkbox(ui, &mut hide, "隐藏已停用包", true).changed() {
                self.hide_disabled = hide;
                if hide && self.selected.as_ref().map(|pkg| self.packages.iter().any(|p| &p.package_name == pkg && p.status == PackageStatus::Disabled)).unwrap_or(false) {
                    self.selected = None;
                }
            }

            if self.loading || self.device_selecting {
                ui.spinner();
                let txt = if self.device_selecting { "正在读取设备信息…".to_string() } else { self.progress_text.clone() };
                ui.label(RichText::new(txt).size(12.0).color(theme::ACCENT_PRESSED));
            } else if let Some(bp) = &self.backup_progress {
                ui.label(RichText::new(bp.clone()).size(12.0).color(theme::ACCENT_PRESSED));
            }
        });
    }

    fn ui_tabs(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 0.0);
            let tabs: [(Tab, &str, bool); 5] = [
                (Tab::Apps, "应用管理", true),
                (Tab::Toolbox, "快速工具箱", true),
                (Tab::Tweaks, "动画调节", true),
                (Tab::Features, "功能", true),
                (Tab::Monitor, "手机性能监测", self.device_online()),
            ];
            for (tab, label, enabled) in tabs {
                let active = self.tab == tab;
                if tab_button(ui, label, active, enabled).clicked() {
                    self.tab = tab;
                }
            }
        });
    }
}

/// Custom tab header with accent underline for the active tab.
pub fn tab_button(ui: &mut egui::Ui, label: &str, active: bool, enabled: bool) -> egui::Response {
    let font = if active {
        egui::FontId::new(13.5, theme::bold_family())
    } else {
        egui::FontId::new(13.5, egui::FontFamily::Proportional)
    };
    let color = if !enabled {
        theme::TEXT_MUTED
    } else if active {
        theme::ACCENT_PRESSED
    } else {
        theme::TEXT_SECONDARY
    };
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), color);
    let w = galley.size().x + 26.0;
    let h = 34.0;
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), sense);
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if active {
            p.rect_filled(egui::Rect::from_min_max(rect.min, egui::pos2(rect.max.x, rect.max.y - 2.0)), 8.0, Color32::WHITE);
        } else if enabled && resp.hovered() {
            p.rect_filled(egui::Rect::from_min_max(rect.min, egui::pos2(rect.max.x, rect.max.y - 2.0)), 8.0, Color32::from_rgba_unmultiplied(255, 255, 255, 140));
        }
        if active {
            let bar = egui::Rect::from_min_max(egui::pos2(rect.left() + 8.0, rect.bottom() - 3.0), egui::pos2(rect.right() - 8.0, rect.bottom()));
            p.rect_filled(bar, 2.0, theme::ACCENT);
        }
        let pos = egui::pos2(rect.center().x - galley.size().x / 2.0, rect.center().y - galley.size().y / 2.0 - 1.0);
        p.galley(pos, galley, color);
    }
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}
