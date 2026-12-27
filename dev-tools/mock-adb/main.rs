//! Mock `adb.exe` used only for local UI smoke-testing of the Rust port.
//! It is NOT part of the shipped application. Point `HONOR_ADB_PATH` at
//! `mock_adb.exe` to walk through device/package/detail/tweak/monitor flows
//! without a physical phone.
//!
//! Build:  rustc -O main.rs -o mock_adb.exe
//! Data:   packages.txt (next to the exe)  ->  pkg|system|disabled|version|firstInstall|lastUpdate
//!         settings-defaults.txt           ->  space|key|value (copied to mock_settings.txt on first run)

use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn dir() -> PathBuf {
    env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Clone)]
struct Pkg {
    name: String,
    system: bool,
    disabled: bool,
    version: String,
    install: String,
    update: String,
}

fn load_pkgs() -> Vec<Pkg> {
    let mut out = Vec::new();
    let Ok(text) = fs::read_to_string(dir().join("packages.txt")) else {
        return out;
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = line.split('|').collect();
        if f.len() < 5 {
            continue;
        }
        out.push(Pkg {
            name: f[0].to_string(),
            system: f[1] == "1",
            disabled: f[2] == "1",
            version: f[3].to_string(),
            install: f[4].to_string(),
            update: f.get(5).map(|s| s.to_string()).unwrap_or_else(|| f[4].to_string()),
        });
    }
    out
}

fn apk_path(p: &Pkg) -> String {
    if p.system {
        format!("/product/app/{0}/{0}.apk", p.name)
    } else {
        format!("/data/app/~~abc123==/{0}-xyz789==/base.apk", p.name)
    }
}

// ───────────────────────── settings persistence ─────────────────────────

fn load_settings() -> Vec<(String, String, String)> {
    let path = dir().join("mock_settings.txt");
    if !path.exists() {
        let _ = fs::copy(dir().join("settings-defaults.txt"), &path);
    }
    let mut out = Vec::new();
    if let Ok(text) = fs::read_to_string(&path) {
        for line in text.lines() {
            let mut it = line.splitn(3, '|');
            let (Some(s), Some(k), Some(v)) = (it.next(), it.next(), it.next()) else {
                continue;
            };
            if s.is_empty() {
                continue;
            }
            out.push((s.to_string(), k.to_string(), v.to_string()));
        }
    }
    out
}

fn save_settings(list: &[(String, String, String)]) {
    let mut buf = String::new();
    for (s, k, v) in list {
        buf.push_str(s);
        buf.push('|');
        buf.push_str(k);
        buf.push('|');
        buf.push_str(v);
        buf.push('\n');
    }
    let _ = fs::write(dir().join("mock_settings.txt"), buf);
}

fn setting_get(space: &str, key: &str) -> Option<String> {
    load_settings()
        .into_iter()
        .find(|(s, k, _)| s == space && k == key)
        .map(|(_, _, v)| v)
}

// ───────────────────────── canned outputs ─────────────────────────

const PROPS: &[(&str, &str)] = &[
    ("ro.product.model", "PGT-AN00"),
    ("ro.product.brand", "HONOR"),
    ("ro.product.device", "PGT-AN00"),
    ("ro.build.version.release", "16"),
    ("ro.build.version.sdk", "36"),
    ("ro.build.version.magic", "10.0.0"),
    ("ro.build.version.security_patch", "2026-11-01"),
    ("ro.build.version.incremental", "10.0.0.156(C00E156R102P8)"),
];

const PERMISSIONS: &str = "\
+ permission:android.permission.CAMERA
  label: take pictures and videos
  protectionLevel: dangerous
+ permission:android.permission.RECORD_AUDIO
  label: record audio
  protectionLevel: dangerous
+ permission:android.permission.READ_CONTACTS
  label: read your contacts
  protectionLevel: dangerous
+ permission:android.permission.ACCESS_FINE_LOCATION
  label: precise location
  protectionLevel: dangerous
+ permission:android.permission.POST_NOTIFICATIONS
  label: post notifications
  protectionLevel: dangerous
+ permission:android.permission.READ_PHONE_STATE
  label: read phone state
  protectionLevel: dangerous
+ permission:android.permission.INTERNET
  label: full network access
  protectionLevel: normal
+ permission:android.permission.WAKE_LOCK
  label: prevent device from sleeping
  protectionLevel: normal
+ permission:android.permission.RECEIVE_BOOT_COMPLETED
  label: run at startup
  protectionLevel: normal
+ permission:android.permission.SYSTEM_ALERT_WINDOW
  label: display over other apps
  protectionLevel: signature|appop
+ permission:android.permission.WRITE_SETTINGS
  label: modify system settings
  protectionLevel: signature|appop|pre23
";

fn print_props() {
    for (k, v) in PROPS {
        println!("[{k}]: [{v}]");
    }
}

fn print_prop(name: &str) -> i32 {
    if let Some((_, v)) = PROPS.iter().find(|(k, _)| *k == name) {
        println!("{v}");
    }
    0
}

fn battery_text() -> String {
    let level = 70 + ((unix_ms() / 4000) % 12) as i32;
    let temp = 33.0 + ((unix_ms() / 5000) % 5) as f64 * 0.4;
    format!(
        "Current Battery Service state:\n  AC powered: false\n  USB powered: true\n  Wireless powered: false\n  status: 2\n  health: 2\n  present: true\n  level: {level}\n  scale: 100\n  voltage: 4321\n  temperature: {}\n  technology: Li-poly\n",
        (temp * 10.0) as i32
    )
}

fn thermal_text() -> String {
    let v = 40.5 + ((unix_ms() / 4000) % 6) as f64 * 0.8;
    format!("      mValue={v:.1}, mType=0, mName=CPU\n      mValue=38.0, mType=1, mName=GPU\n")
}

fn signal_text() -> String {
    let lvl = 3 + ((unix_ms() / 6000) % 3) as i32;
    let rsrp = -80 - ((unix_ms() / 6000) % 3) as i32 * 3;
    format!(
        "  mSignalStrength=SignalStrength{{ primary=CellSignalStrengthLte, mPhoneId=0, mLte=CellSignalStrengthLte{{ rsrp={rsrp}, level={lvl}, rssnr=120 }}}}\n  mSignalStrength=SignalStrength{{ primary=CellSignalStrengthNr, mPhoneId=1, mNr=CellSignalStrengthNr{{ ssRsrp={rsrp}, level={lvl} }}}}\n"
    )
}

fn network_text() -> String {
    "  Active default network: 100\n  NetworkAgentInfo{network{100}  ni{WIFI CONNECTED&VALIDATED}}  lp{{}}  nc{{[ Transports: WIFI Capabilities: INTERNET&NOT_RESTRICTED]}}\n  NetworkAgentInfo{network{101}  ni{MOBILE[NR] CONNECTED}}  lp{{}}\n"
        .to_string()
}

fn netstats_text() -> String {
    // st is newer than the start of December 2026 (works whenever "today" is late Dec 2026;
    // otherwise monthly traffic simply stays unavailable, which is harmless).
    "  ident=[{type=1, subscriberId=null, wifiNetworkKey=\"HomeWiFi\"}]\n  st=1797732000 rb=523456789 rp=1420 tb=87654321 tp=880\n  ident=[{type=0, subscriberId=1, metered=true}]\n  st=1797732000 rb=23456789 rp=96 tb=9876543 tp=150\n  ident=[{type=1, subscriberId=null, wifiNetworkKey=\"HomeWiFi\"}]\n  st=1796000000 rb=999999999 rp=100 tb=111111111 tp=10\nmAppUidStatsMap:\n10123 1000 2 500 3\n110123 4000 4 2500 5\n999 1 1 1 1\nmStatsMapA:\n".to_string()
}

fn diskstats_text() -> String {
    let pkgs = load_pkgs();
    let names: Vec<String> = pkgs.iter().map(|p| p.name.clone()).collect();
    let app: Vec<String> = (0..pkgs.len()).map(|i| (800_000 + i * 13_765).to_string()).collect();
    let data: Vec<String> = (0..pkgs.len()).map(|i| (1_500_000 + i * 23_456).to_string()).collect();
    let cache: Vec<String> = (0..pkgs.len()).map(|i| (50_000 + i * 1_111).to_string()).collect();
    format!(
        "Latency: 1\nPackage Names: [{}]\nApp Sizes: [{}]\nApp Data Sizes: [{}]\nCache Sizes: [{}]\n",
        names.join(", "),
        app.join(", "),
        data.join(", "),
        cache.join(", ")
    )
}

fn package_dump(pkg: &str) -> String {
    let pk = load_pkgs().into_iter().find(|p| p.name == pkg);
    let (path, version, enabled, install, update) = match pk {
        Some(p) => (
            apk_path(&p),
            p.version,
            if p.disabled { "0".to_string() } else { "1".to_string() },
            p.install,
            p.update,
        ),
        None => (
            format!("/data/app/~~unknown==/{pkg}-xyz==/base.apk"),
            "1.0.0".to_string(),
            "1".to_string(),
            "2025-01-01 00:00:00".to_string(),
            "2025-01-01 00:00:00".to_string(),
        ),
    };
    format!(
        r#"Packages:
  Package [{pkg}] (abc123):
    appId=10123
    userId=10123
    pkg=Package{{abc123 {pkg}}}
    codePath={path}
    versionName={version}
    enabled={enabled}
    firstInstallTime={install}
    lastUpdateTime={update}
    User 0: ceDataInode=1 installed=true
      runtime permissions:
        android.permission.CAMERA: granted=true, flags=[ USER_SET ]
    requested permissions:
      android.permission.INTERNET
      android.permission.CAMERA
      android.permission.RECORD_AUDIO
      android.permission.READ_CONTACTS
      android.permission.ACCESS_FINE_LOCATION
      android.permission.POST_NOTIFICATIONS
      android.permission.READ_PHONE_STATE
      android.permission.WAKE_LOCK
      android.permission.RECEIVE_BOOT_COMPLETED
      android.permission.SYSTEM_ALERT_WINDOW
      android.permission.WRITE_SETTINGS
    install permissions:
      android.permission.INTERNET: granted=true
      android.permission.WAKE_LOCK: granted=true
    runtime permissions:
      android.permission.CAMERA: granted=true
      android.permission.READ_CONTACTS: granted=false
    User 999: ceDataInode=2
      runtime permissions:
        android.permission.CAMERA: granted=true
Receiver Resolver Table:
  Non-Data Actions:
      android.intent.action.BOOT_COMPLETED:
        1234567 {pkg}/.BootReceiver filter abc
      android.intent.action.LOCKED_BOOT_COMPLETED:
        2345678 {pkg}/.LockedReceiver filter def
      android.intent.action.OTHER:
        3456789 {pkg}/.OtherReceiver filter ghi
Package Changes:
  User 0:
    disabledComponents:
      {pkg}/.BootReceiver
    enabledComponents:
    otherField: 1
"#
    )
}

fn layer_list() -> String {
    "SurfaceView[com.tencent.mm/com.tencent.mm.ui.LauncherUI](BLAST)\ncom.tencent.mm/com.tencent.mm.ui.LauncherUI#0\nBackground for SurfaceView[com.tencent.mm/com.tencent.mm.ui.LauncherUI](BLAST)\nStatusBar#0\nNavigationBar#0\n"
        .to_string()
}

fn latency_output() -> String {
    let ms = unix_ms();
    let phase = (ms / 500) % 5;
    let spacing: i64 = match phase {
        0 => 15_800_000,
        1 => 16_600_000,
        2 => 17_400_000,
        3 => 18_400_000,
        _ => 19_600_000,
    };
    let mut out = String::from("16666667\n");
    let base = 1_000_000_000_000i64;
    for i in 0..60i64 {
        let mut t = base + i * spacing;
        if (i == 22 || i == 49) && phase >= 3 {
            t += 26_000_000;
        }
        out.push_str(&format!("0\t{t}\t{t}\t0\n"));
    }
    out
}

fn jiffies_output() -> String {
    let secs = unix_ms() as f64 / 1000.0;
    let pct = 118.0 + ((unix_ms() / 2000) % 9) as f64 * 4.5;
    let base = 5_000_000.0 + secs * pct;
    format!("{}\n{}\n", base as i64, (base + 37.0) as i64)
}

// ───────────────────────── command handling ─────────────────────────

fn handle_shell(cmd: &str) -> i32 {
    let cmd = cmd.trim();

    // Composite commands from the performance sampler.
    if cmd.starts_with("dumpsys battery") && cmd.contains("===T===") {
        print!("{}===T===\n{}===U===\n0.00 0.00\n", battery_text(), thermal_text());
        return 0;
    }
    if cmd.starts_with("for p in $(pidof") {
        print!("{}", jiffies_output());
        return 0;
    }
    if cmd.starts_with("cat /proc/uptime") {
        println!("0.00 0.00");
        return 0;
    }

    if cmd == "getprop" {
        print_props();
        return 0;
    }
    if let Some(prop) = cmd.strip_prefix("getprop ") {
        return print_prop(prop.trim());
    }

    if cmd.starts_with("pm list packages") {
        let flags: Vec<&str> = cmd.split_whitespace().skip(3).collect();
        let pkgs = load_pkgs();
        let with_f = flags.contains(&"-f");
        let emit = |p: &Pkg| {
            if with_f {
                println!("package:{}={}", apk_path(p), p.name);
            } else {
                println!("package:{}", p.name);
            }
        };
        if flags.contains(&"-d") {
            for p in pkgs.iter().filter(|p| p.disabled) {
                emit(p);
            }
        } else if flags.contains(&"-s") {
            for p in pkgs.iter().filter(|p| p.system) {
                emit(p);
            }
        } else if flags.contains(&"-3") {
            for p in pkgs.iter().filter(|p| !p.system) {
                emit(p);
            }
        } else {
            for p in &pkgs {
                emit(p);
            }
        }
        return 0;
    }

    if cmd.starts_with("pm list permissions") {
        print!("{PERMISSIONS}");
        return 0;
    }

    if let Some(pkg) = cmd.strip_prefix("dumpsys package ") {
        print!("{}", package_dump(pkg.trim()));
        return 0;
    }

    if cmd == "dumpsys battery" || cmd.starts_with("dumpsys battery ") {
        print!("{}", battery_text());
        return 0;
    }
    if cmd.starts_with("dumpsys thermalservice") {
        print!("{}", thermal_text());
        return 0;
    }
    if cmd.starts_with("dumpsys telephony.registry") {
        print!("{}", signal_text());
        return 0;
    }
    if cmd.starts_with("dumpsys connectivity") {
        print!("{}", network_text());
        return 0;
    }
    if cmd.starts_with("dumpsys netstats") {
        print!("{}", netstats_text());
        return 0;
    }
    if cmd.starts_with("dumpsys diskstats") {
        print!("{}", diskstats_text());
        return 0;
    }
    if cmd.starts_with("dumpsys display") {
        println!("mActiveModeId=1\nrefreshRate=120.0\nfps=120.0");
        return 0;
    }
    if cmd.starts_with("dumpsys activity activities") {
        println!("  mResumedActivity: ActivityRecord{{abc123 u0 com.tencent.mm/.ui.LauncherUI t12}}");
        return 0;
    }
    if cmd.starts_with("dumpsys SurfaceFlinger --list") {
        print!("{}", layer_list());
        return 0;
    }
    if cmd.starts_with("dumpsys SurfaceFlinger --latency") {
        print!("{}", latency_output());
        return 0;
    }
    if cmd.starts_with("dumpsys deviceidle whitelist") {
        return 0;
    }
    if cmd == "wm size" {
        println!("Physical size: 1280x2800");
        return 0;
    }

    if cmd.starts_with("settings get ") {
        let f: Vec<&str> = cmd.split_whitespace().collect();
        if f.len() >= 4 {
            match setting_get(f[2], f[3]) {
                Some(v) if !v.is_empty() => println!("{v}"),
                Some(_) => println!(""),
                None => println!("null"),
            }
        }
        return 0;
    }
    if cmd.starts_with("settings put ") {
        let f: Vec<&str> = cmd.split_whitespace().collect();
        if f.len() >= 5 {
            let raw = f[4];
            let value = if raw == "\"\"" || raw == "''" { "" } else { raw };
            let mut list = load_settings();
            if let Some(e) = list.iter_mut().find(|(s, k, _)| s == f[2] && k == f[3]) {
                e.2 = value.to_string();
            } else {
                list.push((f[2].to_string(), f[3].to_string(), value.to_string()));
            }
            save_settings(&list);
        }
        return 0;
    }
    if cmd.starts_with("settings delete ") {
        let f: Vec<&str> = cmd.split_whitespace().collect();
        if f.len() >= 4 {
            let mut list = load_settings();
            list.retain(|(s, k, _)| !(s == f[2] && k == f[3]));
            save_settings(&list);
            println!("Deleted 1 rows");
        }
        return 0;
    }

    if cmd.starts_with("appops get ") {
        if cmd.ends_with("RUN_IN_BACKGROUND") || cmd.ends_with("RUN_ANY_IN_BACKGROUND") {
            let op = cmd.rsplit(' ').next().unwrap_or("");
            println!("{op}: allow; time=+12s ago");
        } else {
            println!("No operations.");
        }
        return 0;
    }
    if cmd.starts_with("appops set ") {
        return 0;
    }

    if let Some(rest) = cmd.strip_prefix("pm uninstall ") {
        let pkg = rest.split_whitespace().last().unwrap_or("");
        println!("Success");
        let _ = pkg;
        return 0;
    }
    if let Some(rest) = cmd.strip_prefix("pm disable-user ") {
        let pkg = rest.split_whitespace().last().unwrap_or("");
        println!("Package {pkg} new state: disabled-user");
        return 0;
    }
    if let Some(rest) = cmd.strip_prefix("pm enable ") {
        let pkg = rest.split_whitespace().last().unwrap_or("");
        println!("Package {pkg} new state: enabled");
        return 0;
    }
    if cmd.starts_with("pm grant ") || cmd.starts_with("pm revoke ") {
        return 0;
    }
    if cmd.starts_with("input ") || cmd.starts_with("am ") || cmd.starts_with("cmd ") {
        return 0;
    }

    // Unknown command: succeed silently.
    0
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut idx = 0usize;
    if args.first().map(|s| s.as_str()) == Some("-s") {
        idx = 2;
    }
    let rest: &[String] = if idx <= args.len() { &args[idx..] } else { &[] };
    let cmd = rest.first().map(|s| s.as_str()).unwrap_or("");

    match cmd {
        "devices" => {
            print!(
                "List of devices attached\nMOCK1230001\tdevice product:PGT-AN00 model:PGT-AN00 device:PGT-AN00 transport_id:1\n"
            );
        }
        "shell" => {
            let shell_cmd = rest[1..].join(" ");
            std::process::exit(handle_shell(&shell_cmd));
        }
        "pull" => {
            let remote = rest.get(1).cloned().unwrap_or_default();
            let local = rest.get(2).cloned().unwrap_or_default();
            if !local.is_empty() {
                let lp = PathBuf::from(&local);
                let target_dir = if lp.extension().is_some() && lp.parent().map(|p| p.is_dir()).unwrap_or(false) {
                    lp.parent().unwrap().to_path_buf()
                } else {
                    lp.clone()
                };
                let _ = fs::create_dir_all(&target_dir);
                let fname = remote.rsplit('/').next().unwrap_or("pulled.bin");
                let _ = fs::write(target_dir.join(fname), b"mock-pulled-file");
            }
            println!("1 file pulled. 0 files skipped.");
        }
        "install" => {
            println!("Success");
        }
        "connect" => {
            let addr = rest.get(1).cloned().unwrap_or_else(|| "192.168.1.100:5555".into());
            println!("connected to {addr}");
        }
        "disconnect" => {
            println!("disconnected everything");
        }
        "pair" => {
            let addr = rest.get(1).cloned().unwrap_or_default();
            println!("Successfully paired to {addr} [guid=adb-mock]");
        }
        "version" => {
            println!("Android Debug Bridge version 1.0.41\nVersion 35.0.2-12147458");
        }
        _ => {}
    }
}
