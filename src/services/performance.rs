//! Phone status + game performance sampling data source (ported from
//! PerformanceMonitorService.cs). All parsers are resilient to missing data.

use crate::models::{PerformanceSample, StatusSnapshot};
use crate::services::adb_service::AdbService;
use crate::services::log_service::LogService;
use regex::Regex;
use std::collections::HashSet;
use std::sync::OnceLock;
use std::time::Instant;

fn re_battery() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?m)^\s*(level|status|temperature):\s*(\d+)").unwrap())
}

fn re_thermal() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"mValue=([\d.]+),\s*mType=\d+,\s*mName=CPU").unwrap())
}

fn re_month_bucket() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^\s*st=(\d+)\s+rb=(\d+)\s+rp=(\d+)\s+tb=(\d+)\s+tp=(\d+)").unwrap()
    })
}

fn re_primary() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"primary=CellSignalStrength(\w+)").unwrap())
}

fn re_phone_id() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"mPhoneId=(\d+)").unwrap())
}

fn re_level() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"level\s*=\s*(\d)").unwrap())
}

fn re_active_net() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"Active default network:\s*(\d+)").unwrap())
}

fn re_mobile_rat() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"ni\{MOBILE\[(\w+)\]").unwrap())
}

fn re_cell_connected() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"ni\{MOBILE\[(\w+)\][^}]*CONNECTED").unwrap())
}

fn re_resumed() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"u0 ([\w.]+)/").unwrap())
}

// ───────────────────────── Status snapshot ─────────────────────────

pub fn get_status_snapshot(
    adb: &AdbService,
    serial: &str,
    month_start_epoch_secs: i64,
    include_traffic: bool,
) -> StatusSnapshot {
    // No grep here: Honor dumpsys battery lines are unindented and anchored
    // filters would drop level/status/temperature.
    let bat = adb.shell(serial, "dumpsys battery", 20_000);
    let sig = adb.shell(
        serial,
        "dumpsys telephony.registry | grep -E 'mSignalStrength|mDataConnectionState='",
        20_000,
    );
    let conn = adb.shell(
        serial,
        "dumpsys connectivity | grep -E 'Active default network|NetworkAgentInfo\\{'",
        20_000,
    );

    let (level, status, temp) = parse_battery(&bat.stdout);

    let mut snapshot = StatusSnapshot {
        battery_level: level,
        battery_status_text: parse_battery_status(status).to_string(),
        battery_temp: temp,
        signal_text: parse_signal(&sig.stdout),
        network_text: parse_network(&conn.stdout),
        traffic_ok: false,
        mobile_rx: 0,
        mobile_tx: 0,
        wifi_rx: 0,
        wifi_tx: 0,
    };

    if include_traffic {
        let net = adb.shell(serial, "dumpsys netstats", 30_000);
        if let Some((mrx, mtx, wrx, wtx)) = parse_monthly_traffic(&net.stdout, month_start_epoch_secs) {
            snapshot.traffic_ok = true;
            snapshot.mobile_rx = mrx;
            snapshot.mobile_tx = mtx;
            snapshot.wifi_rx = wrx;
            snapshot.wifi_tx = wtx;
        }
    }
    snapshot
}

/// Current resumed foreground package (`u0 <pkg>/`).
pub fn get_foreground_package(adb: &AdbService, serial: &str) -> Option<String> {
    let r = adb.shell(serial, "dumpsys activity activities | grep ResumedActivity", 20_000);
    re_resumed()
        .captures(&r.stdout)
        .map(|c| c[1].to_string())
}

// ───────────────────────── Battery ─────────────────────────

pub fn parse_battery(text: &str) -> (i32, i32, f64) {
    let mut level = 0;
    let mut status = 0;
    let mut temp = 0.0;
    for cap in re_battery().captures_iter(text) {
        let value: i32 = cap[2].parse().unwrap_or(0);
        match &cap[1] {
            "level" => level = value,
            "status" => status = value,
            "temperature" => temp = value as f64 / 10.0,
            _ => {}
        }
    }
    (level, status, temp)
}

pub fn parse_battery_status(status: i32) -> &'static str {
    match status {
        2 => "充电中",
        3 => "放电中",
        4 => "未在充电",
        5 => "已充满",
        _ => "未知",
    }
}

// ───────────────────────── Signal ─────────────────────────

const DBM_FIELDS: &[&str] = &["ssRsrp", "rsrp", "rssi", "rscp", "cdmaDbm"];
const INVALID_DBM: i64 = 2_147_483_647;

pub fn parse_signal(text: &str) -> String {
    let mut cards: Vec<String> = Vec::new();
    for block in text.split("mSignalStrength=").skip(1) {
        let Some(primary) = re_primary().captures(block) else {
            continue;
        };
        let tech_raw = &primary[1];
        let tech = match tech_raw {
            "Nr" => "NR(5G)".to_string(),
            "Lte" => "LTE(4G)".to_string(),
            "Gsm" => "GSM(2G)".to_string(),
            "Wcdma" => "WCDMA(3G)".to_string(),
            "Cdma" => "CDMA".to_string(),
            other => other.to_string(),
        };
        let marker = format!("m{tech_raw}=");
        let Some(start) = block.find(&marker) else {
            continue;
        };
        let after = start + marker.len();
        let end = block[after..].find(",m").map(|i| after + i);
        let seg = match end {
            Some(e) if e > start => &block[start..e],
            _ => &block[start..],
        };

        let mut dbm: Option<i64> = None;
        for field in DBM_FIELDS {
            let re = Regex::new(&format!(r"{field}\s*=\s*(-?\d+)")).ok();
            if let Some(cap) = re.as_ref().and_then(|re| re.captures(seg)) {
                if let Ok(v) = cap[1].parse::<i64>() {
                    if v != INVALID_DBM {
                        dbm = Some(v);
                        break;
                    }
                }
            }
        }
        let level = re_level()
            .captures(seg)
            .and_then(|c| c[1].parse::<i32>().ok())
            .map(|l| l.min(5))
            .unwrap_or(0);
        let id = re_phone_id()
            .captures(block)
            .and_then(|c| c[1].parse::<i32>().ok())
            .map(|v| v + 1)
            .unwrap_or(cards.len() as i32 + 1);
        let dbm_text = dbm.map(|v| format!(" {v}dBm")).unwrap_or_default();
        cards.push(format!("卡{id}: {tech}{dbm_text}（{level}格）"));
    }
    if cards.is_empty() {
        "无信号数据".to_string()
    } else {
        cards.join("\n")
    }
}

// ───────────────────────── Network ─────────────────────────

pub fn parse_network(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    if let Some(cap) = re_active_net().captures(text) {
        let id = &cap[1];
        let wifi_active = Regex::new(&format!(r"network\{{{id}\}}[^\n]*ni\{{WIFI"))
            .map(|re| re.is_match(text))
            .unwrap_or(false);
        let rat = re_mobile_rat()
            .captures(text)
            .map(|c| c[1].to_string())
            .unwrap_or_default();
        if wifi_active {
            lines.push("当前上网：Wi-Fi".to_string());
        } else {
            lines.push(format!(
                "当前上网：移动数据 {}",
                if rat == "NR" { "NR(5G)".to_string() } else { rat }
            ));
        }
    }
    if text.contains("ni{WIFI") {
        // `\b` after WIFI: boundary between I and non-word character.
        let connected = Regex::new(r"ni\{WIFI\b[^}]*CONNECTED")
            .map(|re| re.is_match(text))
            .unwrap_or(false);
        lines.push(if connected { "Wi-Fi：已连接" } else { "Wi-Fi：未连接" }.to_string());
    }
    if let Some(cap) = re_cell_connected().captures(text) {
        let rat = &cap[1];
        lines.push(format!(
            "移动数据：已连接（{}{}）",
            rat,
            if rat == "NR" { "(5G)" } else { "" }
        ));
    } else {
        lines.push("移动数据：未连接".to_string());
    }
    if lines.is_empty() {
        "—（解析失败）".to_string()
    } else {
        lines.join("\n")
    }
}

// ───────────────────────── Monthly traffic ─────────────────────────

/// Parse `dumpsys netstats` Xt buckets newer than `month_start_epoch_secs`.
/// Returns `None` when no bucket was matched (traffic unavailable).
pub fn parse_monthly_traffic(text: &str, month_start_epoch_secs: i64) -> Option<(i64, i64, i64, i64)> {
    let mut mobile_rx = 0i64;
    let mut mobile_tx = 0i64;
    let mut wifi_rx = 0i64;
    let mut wifi_tx = 0i64;
    let mut is_wifi = false;
    let mut is_metered = false;
    let mut matched = false;

    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        if line.contains("ident=[{") {
            is_wifi = line.contains("type=1") || line.contains("wifiNetworkKey=");
            is_metered = line.contains("metered=true");
            continue;
        }
        let Some(cap) = re_month_bucket().captures(line) else {
            continue;
        };
        let (Ok(st), Ok(rb), Ok(tb)) = (
            cap[1].parse::<i64>(),
            cap[2].parse::<i64>(),
            cap[4].parse::<i64>(),
        ) else {
            continue;
        };
        if st < month_start_epoch_secs {
            continue;
        }
        matched = true;
        if is_wifi {
            wifi_rx += rb;
            wifi_tx += tb;
        } else if is_metered {
            mobile_rx += rb;
            mobile_tx += tb;
        }
    }
    if matched {
        Some((mobile_rx, mobile_tx, wifi_rx, wifi_tx))
    } else {
        None
    }
}

// ───────────────────────── Game sampler ─────────────────────────

fn extract_layer_name(line: &str) -> Option<String> {
    let mut t = line.trim();
    if t.is_empty() {
        return None;
    }
    if let Some(rest) = t.strip_prefix("RequestedLayerState{") {
        t = rest;
        if let Some(close) = t.rfind('}') {
            t = &t[..close];
        }
        if let Some(pid) = t.find(" parentId=") {
            if pid > 0 {
                t = &t[..pid];
            }
        }
    }
    let t = t.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

pub fn parse_max_cpu_temp(text: &str) -> f64 {
    let mut max = 0.0f64;
    for cap in re_thermal().captures_iter(text) {
        if let Ok(v) = cap[1].parse::<f64>() {
            if v > max {
                max = v;
            }
        }
    }
    max
}

/// Per-second sampler that keeps frame/jiffies baselines for deltas.
pub struct GameSampler {
    serial: String,
    pkg: String,
    last_jiffies: i64,
    last_time: Option<Instant>,
    last_layer: Option<String>,
    candidates: Vec<String>,
    now_ns: i64,
}

impl GameSampler {
    pub fn new(serial: impl Into<String>, pkg: impl Into<String>) -> Self {
        Self {
            serial: serial.into(),
            pkg: pkg.into(),
            last_jiffies: -1,
            last_time: None,
            last_layer: None,
            candidates: Vec::new(),
            now_ns: 0,
        }
    }

    pub fn sample(&mut self, adb: &AdbService, log: &LogService, second: i32) -> PerformanceSample {
        let now_wall = chrono::Local::now();
        let now_instant = Instant::now();

        // 1) battery + thermal + uptime (single shell round trip)
        let bt = adb.shell(
            &self.serial,
            "dumpsys battery; echo ===T===; dumpsys thermalservice | grep 'mName=CPU'; echo ===U===; cat /proc/uptime",
            20_000,
        );
        let (bat_part, rest) = bt.stdout.split_once("===T===").unwrap_or((bt.stdout.as_str(), ""));
        let (thermal_part, uptime_part) = rest.split_once("===U===").unwrap_or((rest, ""));
        let (level, _, bat_temp) = parse_battery(bat_part);
        let cpu_temp = parse_max_cpu_temp(thermal_part);
        if let Some(first) = uptime_part.trim().split_whitespace().next() {
            if let Ok(up_sec) = first.parse::<f64>() {
                self.now_ns = (up_sec * 1e9) as i64;
            }
        }

        // 2) frames
        let (fps, jank) = self.sample_fps(adb, log);

        // 3) game process CPU (jiffies delta)
        let proc = adb.shell(
            &self.serial,
            &format!(
                "for p in $(pidof {}); do awk '{{print $14+$15}}' /proc/$p/stat 2>/dev/null; done",
                self.pkg
            ),
            15_000,
        );
        let mut jiffies: i64 = 0;
        for token in proc.stdout.split(|c: char| !c.is_ascii_digit()) {
            if !token.is_empty() {
                if let Ok(v) = token.parse::<i64>() {
                    jiffies += v;
                }
            }
        }
        let mut cpu_pct = 0.0f64;
        if self.last_jiffies >= 0 {
            if let Some(last) = self.last_time {
                let dt = now_instant.duration_since(last).as_secs_f64();
                if dt > 0.2 {
                    cpu_pct = ((jiffies - self.last_jiffies) as f64 / 100.0 / dt * 100.0).max(0.0);
                }
            }
        }
        self.last_jiffies = jiffies;
        self.last_time = Some(now_instant);

        PerformanceSample {
            time: now_wall,
            second,
            fps,
            battery_temp: bat_temp,
            cpu_temp,
            cpu_percent: cpu_pct,
            jank_percent: jank,
            battery_level: level,
        }
    }

    fn sample_fps(&mut self, adb: &AdbService, log: &LogService) -> (i32, f64) {
        if self.last_layer.is_none() {
            let list = adb.shell(&self.serial, "dumpsys SurfaceFlinger --list", 20_000);
            let mut seen: HashSet<String> = HashSet::new();
            let mut names: Vec<String> = Vec::new();
            for line in list.stdout.lines() {
                if let Some(name) = extract_layer_name(line) {
                    if name.starts_with("Background for")
                        || name.starts_with("Bounds for")
                        || name.contains("InputSink")
                    {
                        continue;
                    }
                    if seen.insert(name.clone()) {
                        names.push(name);
                    }
                }
            }
            let pkg = self.pkg.clone();
            let mut candidates: Vec<String> = Vec::new();
            let add_best = |pred: &dyn Fn(&str) -> bool, candidates: &mut Vec<String>| {
                if let Some(found) = names.iter().find(|n| pred(n)) {
                    candidates.push(found.clone());
                }
            };
            // SurfaceView[..](BLAST) game surface
            let p1 = pkg.clone();
            add_best(
                &|l: &str| l.contains(&format!("SurfaceView[{p1}")) && l.contains("(BLAST)"),
                &mut candidates,
            );
            // VRI root
            let p2 = pkg.clone();
            add_best(&|l: &str| l.contains(&format!("VRI-{p2}")), &mut candidates);
            // leash layer
            let p3 = pkg.clone();
            add_best(
                &|l: &str| l.contains(&format!("{p3}/")) && !l.starts_with("ActivityRecord{"),
                &mut candidates,
            );
            // ActivityRecord container
            let p4 = pkg.clone();
            add_best(
                &|l: &str| l.starts_with("ActivityRecord{") && l.contains(&format!(" u0 {p4}/")),
                &mut candidates,
            );
            // any other SurfaceView
            let p5 = pkg.clone();
            add_best(&|l: &str| l.contains(&format!("SurfaceView[{p5}")), &mut candidates);
            candidates.dedup();
            candidates.truncate(6);
            if candidates.is_empty() {
                return (0, 0.0);
            }
            log.info(format!(
                "[性能监测] {} 图层候选({})：{}",
                self.pkg,
                candidates.len(),
                candidates[0]
            ));
            self.candidates = candidates;
        }

        let mut try_list: Vec<String> = Vec::new();
        if let Some(layer) = &self.last_layer {
            try_list.push(layer.clone());
        }
        for c in &self.candidates {
            if Some(c) != self.last_layer.as_ref() {
                try_list.push(c.clone());
            }
        }

        for cand in try_list {
            let r = adb.shell(
                &self.serial,
                &format!("dumpsys SurfaceFlinger --latency '{cand}'"),
                20_000,
            );
            let lines: Vec<&str> = r
                .stdout
                .lines()
                .map(|l| l.trim())
                .filter(|l| !l.is_empty())
                .collect();
            if lines.len() < 2 {
                continue;
            }
            let mut refresh: i64 = lines[0].parse().unwrap_or(16_666_667);
            if refresh <= 0 {
                refresh = 16_666_667;
            }
            let mut presents: Vec<i64> = Vec::new();
            for line in lines.iter().skip(1) {
                let vals: Vec<i64> = line
                    .split(|c: char| c == ' ' || c == '\t')
                    .filter(|s| !s.is_empty())
                    .map(|v| v.parse::<i64>().unwrap_or(0))
                    .collect();
                let present = if vals.len() >= 3 {
                    vals[1].max(vals[2])
                } else if vals.len() == 2 {
                    vals[1]
                } else {
                    0
                };
                if present > 0 {
                    presents.push(present);
                }
            }
            if presents.is_empty() {
                continue;
            }
            self.last_layer = Some(cand.clone());
            presents.sort_unstable();

            let newest = *presents.last().unwrap();
            if self.now_ns > 0 && newest < self.now_ns - 1_500_000_000 {
                // Buffer is stale: app stopped rendering.
                self.last_layer = None;
                return (0, 0.0);
            }
            let oldest = presents[0];
            let span = (newest - oldest) as f64 / 1_000_000_000.0;
            let fps = if span > 0.001 {
                (presents.len() as f64 - 1.0) / span
            } else {
                0.0
            };

            let mut jank_pct = 0.0f64;
            if presents.len() >= 2 {
                let threshold = ((refresh as f64 / 1_000_000.0) * 1.5).max(20.0);
                let mut jank = 0usize;
                let intervals = (presents.len() - 1) as f64;
                for i in 1..presents.len() {
                    let iv = (presents[i] - presents[i - 1]) as f64 / 1_000_000.0;
                    if iv > threshold {
                        jank += 1;
                    }
                }
                jank_pct = jank as f64 * 100.0 / intervals;
            }

            if fps < 1.0 {
                // Buffer contains only stale frames: reselect the layer next round.
                self.last_layer = None;
            }
            return (fps.min(240.0) as i32, jank_pct);
        }

        self.last_layer = None;
        (0, 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_parser() {
        let text = "Current Battery Service state:\n  AC powered: false\n  level: 73\n  status: 2\n  temperature: 345\n";
        let (level, status, temp) = parse_battery(text);
        assert_eq!(level, 73);
        assert_eq!(status, 2);
        assert!((temp - 34.5).abs() < 1e-9);
        assert_eq!(parse_battery_status(status), "充电中");
    }

    #[test]
    fn network_parser() {
        let text = "  Active default network: 101\n  NetworkAgentInfo{network{101} ni{WIFI CONNECTED} }\n";
        let out = parse_network(text);
        assert!(out.contains("当前上网：Wi-Fi"));
        assert!(out.contains("Wi-Fi：已连接"));
        assert!(out.contains("移动数据：未连接"));
    }

    #[test]
    fn monthly_traffic_parser() {
        let text = "\
  ident=[{type=1, metered=false, wifiNetworkKey=\"wifi\"}]
    st=1767225600 rb=100 rp=1 tb=40 tp=1
  ident=[{type=0, metered=true}]
    st=1767225700 rb=200 rp=2 tb=80 tp=2
    st=1700000000 rb=999 rp=9 tb=999 tp=9
";
        let (mrx, mtx, wrx, wtx) = parse_monthly_traffic(text, 1_767_225_600).unwrap();
        assert_eq!((mrx, mtx, wrx, wtx), (200, 80, 100, 40));
        assert!(parse_monthly_traffic("nothing", 0).is_none());
    }

    #[test]
    fn signal_parser_extracts_cards() {
        let text = "mSignalStrength=SignalStrength: rsrp=-95 level=3 primary=CellSignalStrengthLte,mLte=CellSignalStrengthLte{ ssRsrp = -95, rsrp = -95, level = 4 },mPhoneId=0\n";
        let out = parse_signal(text);
        assert!(out.contains("卡1: LTE(4G)"), "got: {out}");
        assert!(out.contains("-95dBm"));
        assert!(out.contains("4格"));
    }

    #[test]
    fn layer_name_extraction() {
        assert_eq!(
            extract_layer_name("RequestedLayerState{VRI-com.foo/com.foo.Main#0 parentId=12 z=1}"),
            Some("VRI-com.foo/com.foo.Main#0".to_string())
        );
        assert_eq!(extract_layer_name("  plain-layer  "), Some("plain-layer".to_string()));
    }

    #[test]
    fn thermal_parser() {
        let text = "mValue=42.3, mType=0, mName=CPU\nmValue=51.7, mType=1, mName=CPU\nmValue=70.0, mType=0, mName=BATTERY\n";
        assert!((parse_max_cpu_temp(text) - 51.7).abs() < 1e-9);
    }
}
