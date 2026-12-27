//! ADB process runner and device/package commands.
//!
//! Every invocation uses the resolved absolute `adb.exe` path (never PATH),
//! redirects stdout/stderr as UTF-8, enforces a timeout, and mirrors commands
//! and output into the global log.

use crate::models::DeviceInfo;
use crate::services::dump_parser::PackageEntry;
use crate::services::log_service::LogService;
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, TcpStream, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug, Default)]
pub struct AdbResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl AdbResult {
    pub fn ok(&self) -> bool {
        self.exit_code == 0
    }

    pub fn combined(&self) -> String {
        let mut parts: Vec<&str> = Vec::new();
        if !self.stdout.trim().is_empty() {
            parts.push(self.stdout.trim());
        }
        if !self.stderr.trim().is_empty() {
            parts.push(self.stderr.trim());
        }
        parts.join("\r\n")
    }
}

#[derive(Clone)]
pub struct AdbService {
    adb_path: Option<PathBuf>,
    log: LogService,
}

impl AdbService {
    pub fn new(log: LogService, adb_path: Option<PathBuf>) -> Self {
        Self { adb_path, log }
    }

    pub fn is_ready(&self) -> bool {
        self.adb_path.is_some()
    }

    pub fn adb_path(&self) -> String {
        self.adb_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    }

    fn device_prefix(serial: &str) -> Vec<String> {
        if serial.trim().is_empty() {
            Vec::new()
        } else {
            vec!["-s".to_string(), serial.to_string()]
        }
    }

    /// Run adb with arbitrary arguments.
    pub fn run(&self, args: &[String], timeout_ms: u64, log_command: bool) -> AdbResult {
        let Some(adb) = self.adb_path.clone() else {
            self.log.error("ADB 不可用：未找到 adb.exe");
            return AdbResult {
                exit_code: -1,
                stderr: "adb.exe 不存在".to_string(),
                ..Default::default()
            };
        };

        if log_command {
            self.log.command(format!("adb {}", args.join(" ")));
        }

        let mut command = Command::new(&adb);
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW);

        let mut child = match command.spawn() {
            Ok(c) => c,
            Err(err) => {
                self.log.error(format!("ADB 启动失败：{err}"));
                return AdbResult {
                    exit_code: -1,
                    stderr: err.to_string(),
                    ..Default::default()
                };
            }
        };

        let mut stdout_pipe = child.stdout.take();
        let mut stderr_pipe = child.stderr.take();
        let out_handle = std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(pipe) = stdout_pipe.as_mut() {
                let _ = pipe.read_to_end(&mut buf);
            }
            buf
        });
        let err_handle = std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(pipe) = stderr_pipe.as_mut() {
                let _ = pipe.read_to_end(&mut buf);
            }
            buf
        });

        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        let mut timed_out = false;
        let exit_status;
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    exit_status = Some(status);
                    break;
                }
                Ok(None) => {
                    if Instant::now() >= deadline {
                        let _ = child.kill();
                        let _ = child.wait();
                        timed_out = true;
                        exit_status = None;
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(err) => {
                    self.log.error(format!("ADB 等待进程失败：{err}"));
                    let _ = child.kill();
                    let _ = child.wait();
                    exit_status = None;
                    break;
                }
            }
        }

        let stdout = out_handle
            .join()
            .map(|b| String::from_utf8_lossy(&b).to_string())
            .unwrap_or_default();
        let stderr = err_handle
            .join()
            .map(|b| String::from_utf8_lossy(&b).to_string())
            .unwrap_or_default();

        if timed_out {
            self.log
                .error(format!("ADB 命令超时({timeout_ms}ms)：adb {}", args.join(" ")));
            return AdbResult {
                exit_code: -2,
                stdout,
                stderr: format!("命令超时（{timeout_ms}ms）"),
            };
        }

        if !stdout.trim().is_empty() {
            self.log.output(stdout.trim_end().to_string());
        }
        if !stderr.trim().is_empty() {
            self.log.output(stderr.trim_end().to_string());
        }

        AdbResult {
            exit_code: exit_status.and_then(|s| s.code()).unwrap_or(-1),
            stdout,
            stderr,
        }
    }

    fn run_str(&self, args: &[&str], timeout_ms: u64) -> AdbResult {
        let owned: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
        self.run(&owned, timeout_ms, true)
    }

    /// Run a shell command on a specific device.
    pub fn shell(&self, serial: &str, shell_command: &str, timeout_ms: u64) -> AdbResult {
        let mut args = Self::device_prefix(serial);
        args.push("shell".to_string());
        args.push(shell_command.to_string());
        self.run(&args, timeout_ms, true)
    }

    // ───────────────────────── Device management ─────────────────────────

    pub fn list_devices(&self) -> Vec<DeviceInfo> {
        let result = self.run_str(&["devices", "-l"], 10_000);
        let mut devices = Vec::new();
        for raw in result.stdout.lines() {
            let line = raw.trim();
            if line.is_empty() {
                continue;
            }
            let lower = line.to_ascii_lowercase();
            if lower.starts_with("list of devices")
                || line.starts_with("* ")
                || lower.starts_with("adb.exe:")
                || lower.starts_with("adb:")
            {
                continue;
            }
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 2 {
                continue;
            }
            if parts[0].eq_ignore_ascii_case("adb") {
                continue;
            }
            devices.push(DeviceInfo {
                serial: parts[0].to_string(),
                state: parts[1].to_string(),
                magic_os_version: "未知".to_string(),
                ..Default::default()
            });
        }
        devices
    }

    /// Read `getprop` and populate model / brand / Android / MagicOS fields.
    pub fn get_device_info(&self, serial: &str) -> DeviceInfo {
        let mut info = DeviceInfo {
            serial: serial.to_string(),
            state: "device".to_string(),
            magic_os_version: "未知".to_string(),
            ..Default::default()
        };
        let props = self.shell(serial, "getprop", 15_000);
        let mut magic_raw: Option<String> = None;
        let mut emui_raw: Option<String> = None;
        let mut magicsize_raw: Option<String> = None;

        for raw in props.stdout.lines() {
            let line = raw.trim();
            let Some((key_part, rest)) = line.split_once(": [") else {
                continue;
            };
            let key = key_part
                .trim()
                .trim_start_matches('[')
                .trim_end_matches(']');
            let val = rest.trim().trim_end_matches(']').trim();
            match key {
                "ro.product.model" => info.model = val.to_string(),
                "ro.product.brand" => info.brand = val.to_string(),
                "ro.build.version.release" => info.android_version = val.to_string(),
                "ro.build.version.sdk" => info.sdk_version = val.to_string(),
                "ro.build.version.magic" => magic_raw = Some(val.to_string()),
                "ro.build.version.emui" => emui_raw = Some(val.to_string()),
                "ro.config.hw_magicsize" => magicsize_raw = Some(val.to_string()),
                _ => {}
            }
        }

        if let Some(val) = magic_raw.filter(|v| !v.is_empty()) {
            if val.to_ascii_lowercase().starts_with("magicos") {
                info.magic_os_version = val;
            } else {
                info.magic_os_version = format!("MagicOS {val}");
            }
        } else if let Some(val) = emui_raw.filter(|v| !v.is_empty()) {
            info.magic_os_version = val;
        } else if let Some(val) = magicsize_raw.filter(|v| !v.is_empty()) {
            info.magic_os_version = val;
        }
        info
    }

    pub fn connect(&self, host_port: &str) -> AdbResult {
        self.run_str(&["connect", host_port], 15_000)
    }

    pub fn pair(&self, host_port: &str, code: &str) -> AdbResult {
        self.run_str(&["pair", host_port, code], 20_000)
    }

    pub fn disconnect(&self, host_port: Option<&str>) -> AdbResult {
        match host_port.filter(|s| !s.trim().is_empty()) {
            Some(addr) => self.run_str(&["disconnect", addr], 10_000),
            None => self.run_str(&["disconnect"], 10_000),
        }
    }

    /// True when the PC already has an ADB RSA key (`~/.adbkey`).
    pub fn has_adb_key() -> bool {
        let home = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from);
        home.map(|h| h.join(".adbkey").is_file()).unwrap_or(false)
    }

    /// Local IPv4 address the OS would use when connecting to `target`.
    /// `UdpSocket::connect` only picks a route; it sends no packets.
    fn local_ipv4_for(target: Ipv4Addr) -> Option<Ipv4Addr> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
        socket.connect((target, 9)).ok()?;
        match socket.local_addr().ok()?.ip() {
            IpAddr::V4(v4) if !v4.is_unspecified() && !v4.is_link_local() => Some(v4),
            _ => None,
        }
    }

    /// Common home / small-office LAN subnets (/24 for 192.168.x.x and 10.x.x.x,
    /// /16 for 172.16-31.x.x).
    fn same_lan_subnet(a: Ipv4Addr, b: Ipv4Addr) -> bool {
        let (a, b) = (a.octets(), b.octets());
        if a[..3] == b[..3] {
            return true;
        }
        if a[0] == 10 && b[0] == 10 {
            return true;
        }
        a[0] == 172
            && b[0] == 172
            && (16..=31).contains(&a[1])
            && a[1] == b[1]
    }

    /// Smart diagnosis for a failed wireless connect: network mismatch vs
    /// TCP reachable but TLS handshake / pairing rejected.
    pub fn diagnose_connect_failure(host_port: &str, result: &AdbResult) -> String {
        let host = host_port
            .rsplit_once(':')
            .map(|(h, _)| h.trim_start_matches('[').trim_end_matches(']').to_string())
            .unwrap_or_else(|| host_port.to_string());
        let target_ip = (host.as_str(), 0)
            .to_socket_addrs()
            .ok()
            .and_then(|addrs| addrs.into_iter().next())
            .map(|a| a.ip());

        let local_ip = match target_ip {
            Some(IpAddr::V4(v4)) => Self::local_ipv4_for(v4),
            _ => Self::local_ipv4_for(Ipv4Addr::new(192, 168, 1, 1)),
        };
        let subnet_hint = match (target_ip, local_ip) {
            (Some(IpAddr::V4(target)), Some(local)) if !Self::same_lan_subnet(local, target) => {
                format!(
                    "电脑当前访问外网的 IPv4 为 {local}，与手机地址 {target} 不在同一网段（手机端提示『不在同一网络』通常就是这个原因）。\n请让手机与电脑连接同一个 Wi-Fi；若电脑同时连着网线、其他 Wi-Fi 或 VPN/代理，请先断开并切换到手机所在 Wi-Fi；如在同一 Wi-Fi 仍不通，请关闭路由器的 AP 隔离。\n\n"
                )
            }
            _ => String::new(),
        };

        let tcp_reachable = {
            let parse_port = host_port.rsplit_once(':').and_then(|(host, port)| {
                let port: u16 = port.parse().ok()?;
                let host = host.trim_start_matches('[').trim_end_matches(']');
                (host, port).to_socket_addrs().ok().map(|addrs| {
                    addrs
                        .filter_map(|addr| {
                            TcpStream::connect_timeout(&addr, Duration::from_millis(2500)).ok()
                        })
                        .next()
                        .is_some()
                })
            });
            parse_port.unwrap_or(false)
        };

        if !tcp_reachable {
            return format!(
                "{subnet_hint}无法建立 TCP 连接到 {host_port}。请检查：\n① 手机与电脑是否在同一 Wi-Fi（同一网段）；\n② 手机『无线调试』页面显示的 IP:端口 与输入是否一致（端口每次开关会变）；\n③ 路由器是否开启了 AP 隔离（可尝试关闭后重试）。"
            );
        }

        if !Self::has_adb_key() {
            return "TCP 端口可达，但 ADB 握手被设备拒绝：这台电脑从未与手机完成过『配对』。\n请重新连接一次，工具将引导你完成配对（手机端：无线调试 → 使用配对码配对设备）。".to_string();
        }

        let output = result.combined();
        format!(
            "TCP 端口可达，但 ADB 握手被设备拒绝。可能原因：\n① 手机端撤销过调试授权或密钥失效 → 重新配对一次即可；\n② 无线调试开关刚被切换，端口已变 → 回手机页面确认新端口；\n③ 详细输出：{}",
            if output.trim().is_empty() { "无" } else { output.trim() }
        )
    }

    // ───────────────────────── Package operations ─────────────────────────

    /// `pm list packages [-s] [-3]` with `-f` when no class flag is supplied.
    pub fn list_packages(&self, serial: &str, system: bool, third: bool) -> Vec<PackageEntry> {
        let mut flags: Vec<&str> = Vec::new();
        if system {
            flags.push("-s");
        }
        if third {
            flags.push("-3");
        }
        if flags.is_empty() {
            flags.push("-f");
        }
        let cmd = format!("pm list packages {}", flags.join(" "));
        let result = self.shell(serial, &cmd, 30_000);
        let mut list = Vec::new();
        for raw in result.stdout.lines() {
            let line = raw.trim();
            let Some(body) = line.strip_prefix("package:") else {
                continue;
            };
            let (apk_path, name) = match body.rfind('=') {
                Some(eq) if eq > 0 => (&body[..eq], &body[eq + 1..]),
                _ => ("", body),
            };
            if !name.is_empty() {
                list.push(PackageEntry {
                    package_name: name.to_string(),
                    apk_path: apk_path.to_string(),
                });
            }
        }
        list
    }

    /// `pm list packages -d` → disabled package names.
    pub fn list_disabled_packages(&self, serial: &str) -> std::collections::HashSet<String> {
        let result = self.shell(serial, "pm list packages -d", 20_000);
        let mut set = std::collections::HashSet::new();
        for raw in result.stdout.lines() {
            if let Some(name) = raw.trim().strip_prefix("package:") {
                set.insert(name.trim().to_string());
            }
        }
        set
    }

    pub fn dump_package(&self, serial: &str, package: &str) -> AdbResult {
        self.shell(serial, &format!("dumpsys package {package}"), 20_000)
    }

    pub fn uninstall(&self, serial: &str, package: &str) -> AdbResult {
        self.shell(
            serial,
            &format!("pm uninstall -k --user 0 {package}"),
            30_000,
        )
    }

    pub fn disable(&self, serial: &str, package: &str) -> AdbResult {
        self.shell(
            serial,
            &format!("pm disable-user --user 0 {package}"),
            30_000,
        )
    }

    pub fn enable(&self, serial: &str, package: &str) -> AdbResult {
        self.shell(serial, &format!("pm enable {package}"), 30_000)
    }

    /// Full shell command, optionally on a specific serial.
    pub fn shell_any(&self, serial: Option<&str>, shell_command: &str, timeout_ms: u64) -> AdbResult {
        match serial {
            Some(s) => self.shell(s, shell_command, timeout_ms),
            None => self.shell("", shell_command, timeout_ms),
        }
    }

    /// `adb pull <device_path> <local_dir>`.
    pub fn pull(&self, serial: &str, device_path: &str, local_dir: &Path) -> AdbResult {
        let _ = std::fs::create_dir_all(local_dir);
        let mut args = Self::device_prefix(serial);
        args.push("pull".to_string());
        args.push(device_path.to_string());
        args.push(local_dir.display().to_string());
        self.run(&args, 300_000, true)
    }

    /// `adb install -r <local_apk>`.
    pub fn install(&self, serial: &str, local_apk: &Path) -> AdbResult {
        let mut args = Self::device_prefix(serial);
        args.push("install".to_string());
        args.push("-r".to_string());
        args.push(local_apk.display().to_string());
        self.run(&args, 600_000, true)
    }
}

/// Shared ADB service handle used by background workers.
pub type SharedAdb = Arc<AdbService>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lan_subnet_detection() {
        let ip = |s: &str| s.parse::<Ipv4Addr>().unwrap();
        assert!(AdbService::same_lan_subnet(ip("192.168.1.8"), ip("192.168.1.20")));
        assert!(!AdbService::same_lan_subnet(ip("192.168.0.5"), ip("192.168.1.8")));
        assert!(AdbService::same_lan_subnet(ip("10.0.12.3"), ip("10.0.98.7")));
        assert!(AdbService::same_lan_subnet(ip("172.16.3.4"), ip("172.16.9.9")));
        assert!(!AdbService::same_lan_subnet(ip("172.16.3.4"), ip("172.20.9.9")));
    }

    #[test]
    fn diagnose_explains_different_subnet() {
        // 192.0.2.x (RFC 5737 TEST-NET-1) is never on a home LAN.
        let diag = AdbService::diagnose_connect_failure("192.0.2.8:38023", &AdbResult::default());
        assert!(diag.contains("不在同一网段"), "{diag}");
        assert!(diag.contains("VPN"), "{diag}");
        assert!(diag.contains("同一 Wi-Fi"), "{diag}");
    }
}
