//! Data models shared by services, background workers and the UI.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ───────────────────────── Package enums ─────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PackageType {
    ThirdParty,
    SystemNormal,
    SystemCritical,
}

impl PackageType {
    pub fn display(self) -> &'static str {
        match self {
            PackageType::ThirdParty => "第三方",
            PackageType::SystemNormal => "系统",
            PackageType::SystemCritical => "核心系统",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RiskLevel {
    Safe,
    Low,
    High,
    Forbidden,
}

impl RiskLevel {
    pub fn display(self) -> &'static str {
        match self {
            RiskLevel::Safe => "安全",
            RiskLevel::Low => "低风险",
            RiskLevel::High => "高风险",
            RiskLevel::Forbidden => "禁止操作",
        }
    }

    pub fn from_kb(risk: &str) -> Self {
        match risk.trim() {
            "安全" => RiskLevel::Safe,
            "低风险" => RiskLevel::Low,
            "高风险" => RiskLevel::High,
            "禁止操作" => RiskLevel::Forbidden,
            _ => RiskLevel::Low,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PackageStatus {
    Enabled,
    Disabled,
    Uninstalled,
}

impl PackageStatus {
    pub fn display(self) -> &'static str {
        match self {
            PackageStatus::Enabled => "已启用",
            PackageStatus::Disabled => "已停用",
            PackageStatus::Uninstalled => "已卸载",
        }
    }
}

// ───────────────────────── Device / logs ─────────────────────────

#[derive(Clone, Debug, Default)]
pub struct DeviceInfo {
    pub serial: String,
    pub state: String,
    pub model: String,
    pub brand: String,
    pub android_version: String,
    pub sdk_version: String,
    pub magic_os_version: String,
}

impl DeviceInfo {
    pub fn is_online(&self) -> bool {
        self.state.eq_ignore_ascii_case("device")
    }

    pub fn is_unauthorized(&self) -> bool {
        self.state.eq_ignore_ascii_case("unauthorized")
    }

    pub fn display_name(&self) -> String {
        if self.model.is_empty() {
            self.serial.clone()
        } else {
            format!("{} ({})", self.model, self.serial)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Command,
    Output,
    Error,
}

impl LogLevel {
    pub fn short(self) -> &'static str {
        match self {
            LogLevel::Info => "INF",
            LogLevel::Command => "CMD",
            LogLevel::Output => "OUT",
            LogLevel::Error => "ERR",
        }
    }
}

#[derive(Clone, Debug)]
pub struct LogEntry {
    pub time: chrono::DateTime<chrono::Local>,
    pub level: LogLevel,
    pub message: String,
}

impl LogEntry {
    pub fn time_text(&self) -> String {
        self.time.format("%H:%M:%S%.3f").to_string()
    }

    pub fn to_line(&self) -> String {
        format!(
            "[{}] [{}] {}",
            self.time.format("%Y-%m-%d %H:%M:%S%.3f"),
            self.level.short(),
            self.message
        )
    }
}

// ───────────────────────── Knowledge base ─────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct KnowledgeEntry {
    #[serde(rename = "Name", default)]
    pub name: String,
    #[serde(rename = "Desc", default)]
    pub desc: String,
    #[serde(rename = "Risk", default = "default_risk")]
    pub risk: String,
    #[serde(rename = "CanDisable", default = "default_true")]
    pub can_disable: bool,
    #[serde(rename = "Remark", default)]
    pub remark: String,
}

fn default_risk() -> String {
    "低风险".to_string()
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Deserialize)]
pub struct KnowledgeDatabase {
    #[serde(rename = "SchemaVersion", default)]
    pub schema_version: String,
    #[serde(rename = "UpdatedAt", default)]
    pub updated_at: String,
    #[serde(rename = "Packages", default)]
    pub packages: HashMap<String, KnowledgeEntry>,
}

// ───────────────────────── Malicious signatures ─────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MaliciousEntry {
    #[serde(rename = "Name", default)]
    pub name: String,
    #[serde(rename = "Category", default)]
    pub category: String,
    #[serde(rename = "Reason", default)]
    pub reason: String,
    #[serde(rename = "Severity", default = "default_severity")]
    pub severity: String,
    #[serde(rename = "Source", default)]
    pub source: String,
    #[serde(rename = "MatchMode", default = "default_match_mode")]
    pub match_mode: String,
}

fn default_severity() -> String {
    "疑似".to_string()
}

fn default_match_mode() -> String {
    "Exact".to_string()
}

#[derive(Clone, Debug, Deserialize)]
pub struct MaliciousDatabase {
    #[serde(rename = "SchemaVersion", default)]
    pub schema_version: String,
    #[serde(rename = "UpdatedAt", default)]
    pub updated_at: String,
    #[serde(rename = "Disclaimer", default)]
    pub disclaimer: String,
    #[serde(rename = "Packages", default)]
    pub packages: HashMap<String, MaliciousEntry>,
}

// ───────────────────────── Package row ─────────────────────────

#[derive(Clone, Debug)]
pub struct PackageItem {
    pub package_name: String,
    pub app_label: String,
    pub package_type: PackageType,
    pub uninstall_risk: RiskLevel,
    pub status: PackageStatus,
    pub can_uninstall: bool,
    pub description: String,
    pub version_name: String,
    pub install_time: String,
    pub last_update_time: String,
    pub source_apk_path: String,
    pub remark: String,
    pub kb_name: String,
    pub kb_description: String,
    pub is_unknown: bool,
    pub is_malicious: bool,
    pub malicious_name: String,
    pub malicious_category: String,
    pub malicious_reason: String,
    pub malicious_severity: String,
    pub malicious_source: String,
    /// Session operation history, newest first.
    pub history: Vec<String>,
}

impl PackageItem {
    pub fn new(package_name: String, apk_path: String) -> Self {
        Self {
            package_name,
            app_label: String::new(),
            package_type: PackageType::ThirdParty,
            uninstall_risk: RiskLevel::Low,
            status: PackageStatus::Enabled,
            can_uninstall: true,
            description: String::new(),
            version_name: String::new(),
            install_time: String::new(),
            last_update_time: String::new(),
            source_apk_path: apk_path,
            remark: String::new(),
            kb_name: String::new(),
            kb_description: String::new(),
            is_unknown: false,
            is_malicious: false,
            malicious_name: String::new(),
            malicious_category: String::new(),
            malicious_reason: String::new(),
            malicious_severity: String::new(),
            malicious_source: String::new(),
            history: Vec::new(),
        }
    }

    pub fn type_display(&self) -> &'static str {
        self.package_type.display()
    }

    pub fn risk_display(&self) -> &'static str {
        self.uninstall_risk.display()
    }

    pub fn status_display(&self) -> &'static str {
        self.status.display()
    }

    pub fn install_time_display(&self) -> &str {
        if self.install_time.is_empty() {
            "—"
        } else {
            &self.install_time
        }
    }

    pub fn install_tooltip(&self) -> String {
        if self.install_time.is_empty() && self.last_update_time.is_empty() {
            "设备未提供安装时间信息（部分 ROM 不输出 firstInstallTime）".to_string()
        } else if self.last_update_time.is_empty() {
            format!("首次安装：{}", self.install_time)
        } else {
            format!(
                "首次安装：{}\n最近更新：{}",
                if self.install_time.is_empty() { "—" } else { &self.install_time },
                self.last_update_time
            )
        }
    }

    pub fn action_button_text(&self) -> &'static str {
        match self.package_type {
            PackageType::ThirdParty => "卸载",
            _ => "停用",
        }
    }

    pub fn malicious_display(&self) -> String {
        if !self.is_malicious {
            String::new()
        } else if self.malicious_category.is_empty() {
            self.malicious_severity.clone()
        } else {
            format!("{} · {}", self.malicious_severity, self.malicious_category)
        }
    }

    pub fn malicious_tooltip(&self) -> String {
        if !self.is_malicious {
            return String::new();
        }
        format!(
            "{}\n类型：{}\n危险程度：{}\n说明：{}\n来源：{}\n\n仅作风险提示，请结合权限与行为人工核实。",
            self.malicious_name,
            self.malicious_category,
            self.malicious_severity,
            self.malicious_reason,
            self.malicious_source
        )
    }

    pub fn add_history(&mut self, action: &str) {
        let line = format!("[{}] {}", chrono::Local::now().format("%H:%M:%S"), action);
        self.history.insert(0, line);
        if self.history.len() > 50 {
            self.history.truncate(50);
        }
    }

    pub fn initial(&self) -> String {
        self.package_name
            .chars()
            .next()
            .map(|c| c.to_ascii_uppercase().to_string())
            .unwrap_or_else(|| "?".to_string())
    }
}

// ───────────────────────── Package detail models ─────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermLevel {
    Dangerous,
    Normal,
    Signature,
    Development,
    Unknown,
}

impl PermLevel {
    pub fn key(self) -> &'static str {
        match self {
            PermLevel::Dangerous => "dangerous",
            PermLevel::Normal => "normal",
            PermLevel::Signature => "signature",
            PermLevel::Development => "development",
            PermLevel::Unknown => "unknown",
        }
    }

    pub fn display(self) -> &'static str {
        match self {
            PermLevel::Dangerous => "危险",
            PermLevel::Normal => "普通",
            PermLevel::Signature => "签名/系统",
            PermLevel::Development => "开发",
            PermLevel::Unknown => "未知",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToggleMode {
    Pm,
    AppOp,
    None,
}

#[derive(Clone, Debug)]
pub struct PermissionItem {
    pub name: String,
    pub label: String,
    pub description: String,
    pub level: PermLevel,
    pub granted: bool,
    pub can_toggle: bool,
    pub toggle_mode: ToggleMode,
    pub op_name: String,
}

impl PermissionItem {
    pub fn display_text(&self) -> &str {
        if self.label.is_empty() {
            &self.name
        } else {
            &self.label
        }
    }

    pub fn toggle_hint(&self) -> &'static str {
        if !self.can_toggle {
            "安装时授予的普通/签名级权限，adb 无法更改"
        } else if self.toggle_mode == ToggleMode::AppOp {
            "特殊权限（悬浮窗/修改设置），通过 appops 切换；停用会弹确认"
        } else {
            "运行时权限，通过 pm grant/revoke 切换；停用会弹确认"
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartupTone {
    Muted,
    Safe,
    Warn,
    Danger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartupToggleKind {
    None,
    Boot,
    AppOpsBg,
}

#[derive(Clone, Debug)]
pub struct StartupControlItem {
    pub title: String,
    pub value_text: String,
    pub tone: StartupTone,
    pub note: String,
    pub has_toggle: bool,
    pub toggle_on: bool,
    pub toggle_kind: StartupToggleKind,
    pub toggle_hint: String,
    /// Boot receiver components like `pkg/.Receiver`.
    pub components: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct PackageDetail {
    pub app_label: String,
    pub package_name: String,
    pub version_name: String,
    pub status_display: String,
    pub groups: Vec<(PermLevel, Vec<PermissionItem>)>,
    pub storage_available: bool,
    pub app_size_text: String,
    pub data_size_text: String,
    pub cache_size_text: String,
    pub total_size_text: String,
    pub traffic_available: bool,
    pub rx_text: String,
    pub tx_text: String,
    pub total_traffic_text: String,
    pub startup_controls: Vec<StartupControlItem>,
}

impl PackageDetail {
    pub fn permission_total(&self) -> usize {
        self.groups.iter().map(|(_, items)| items.len()).sum()
    }
}

// ───────────────────────── Performance samples ─────────────────────────

#[derive(Clone, Debug)]
pub struct PerformanceSample {
    pub time: chrono::DateTime<chrono::Local>,
    pub second: i32,
    pub fps: i32,
    pub battery_temp: f64,
    pub cpu_temp: f64,
    pub cpu_percent: f64,
    pub jank_percent: f64,
    pub battery_level: i32,
}

#[derive(Clone, Debug)]
pub struct StatusSnapshot {
    pub battery_level: i32,
    pub battery_status_text: String,
    pub battery_temp: f64,
    pub signal_text: String,
    pub network_text: String,
    pub traffic_ok: bool,
    pub mobile_rx: i64,
    pub mobile_tx: i64,
    pub wifi_rx: i64,
    pub wifi_tx: i64,
}

/// Shared formatting helper matching the original app's `0.##` byte formatting.
pub fn format_size(bytes: i64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if bytes >= (1_i64 << 30) {
        format!("{} GB", trim_float(b / GB, 2))
    } else if bytes >= (1_i64 << 20) {
        format!("{} MB", trim_float(b / MB, 2))
    } else if bytes >= (1_i64 << 10) {
        format!("{} KB", trim_float(b / KB, 2))
    } else if bytes > 0 {
        format!("{bytes} B")
    } else {
        "0 B".to_string()
    }
}

/// Format with up to `max_decimals` decimals, dropping trailing zeros.
pub fn trim_float(value: f64, max_decimals: usize) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    let s = format!("{value:.max_decimals$}");
    if s.contains('.') {
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        if trimmed.is_empty() || trimmed == "-" {
            "0".to_string()
        } else {
            trimmed.to_string()
        }
    } else {
        s
    }
}

pub fn format_bytes_1dp(value: f64) -> String {
    format!("{value:.1}")
}
