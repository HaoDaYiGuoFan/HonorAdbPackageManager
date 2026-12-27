//! "手机性能监测" tab: device status panel (battery / signal / network /
//! monthly traffic) + live game performance statistics (FPS / temperature
//! chart + Excel export).

use crate::app::*;
use crate::models::*;
use crate::theme::*;
use crate::widgets::*;
use eframe::egui::{
    self, Align, Color32, FontFamily, FontId, Layout, Painter, Pos2, Rect, RichText, Sense, Stroke, Ui,
};
use std::sync::Arc;

const FOOTNOTE_TRAFFIC: &str = "流量口径：系统网络统计（netstats 小时桶）自本月 1 日 0 点起的收发合计；受系统保留时长限制，开机/清零会重新累计";
const USAGE_TEXT: &str = "用法：手机进入游戏后点击【开始统计】，每秒采样一次；【结束统计】后显示摘要并可导出 Excel";
const LIVE_TOOLTIP: &str = "CPU 占用为游戏进程全部线程在多核上的合计：150% 表示 1.5 个核心满载，多核下可超过 100%（单核上限 100%）";
const FOOTNOTE_SOURCE: &str = "帧率来源：SurfaceFlinger 图层帧时间戳（逐帧真实渲染节拍）；帧间隔 > 20ms 计为卡顿帧；CPU 占用为多核合计（可超 100%，150% = 1.5 个核心满载）。个别纯 Vulkan/独立渲染引擎的游戏若取不到图层，FPS 显示 0 属正常现象，温度/CPU 占用不受影响";

#[derive(Default)]
struct MonitorActions {
    refresh: bool,
    start: bool,
    stop: bool,
    export: bool,
}

// ───────────────────────── small local helpers ─────────────────────────

fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(12)
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    ui.add_space(12.0);
}

fn small_text(ui: &mut Ui, text: &str, size: f32, color: Color32) {
    ui.add(egui::Label::new(RichText::new(text).size(size).color(color)).wrap());
}

struct TileLine {
    text: String,
    size: f32,
    bold: bool,
    color: Color32,
}

struct TileSpec {
    label: &'static str,
    lines: Vec<TileLine>,
}

/// Row of equal-width stat tiles (WPF `UniformGrid Columns=4` with
/// `StatCardLite`). All tiles share the tallest content height.
fn paint_status_tiles(ui: &mut Ui, specs: &[TileSpec]) {
    let gap = 10.0;
    let n = specs.len() as f32;
    let avail = ui.available_width();
    let w = ((avail - gap * (n - 1.0)) / n).floor().max(120.0);
    let p = ui.painter().clone();
    let wrap_w = (w - 24.0).max(40.0);
    let line_font = |size: f32, bold: bool| {
        if bold {
            FontId::new(size, bold_family())
        } else {
            FontId::new(size, FontFamily::Proportional)
        }
    };

    struct Laid {
        label: Arc<egui::Galley>,
        lines: Vec<Arc<egui::Galley>>,
    }

    let mut laid: Vec<Laid> = Vec::with_capacity(specs.len());
    let mut max_h: f32 = 0.0;
    for s in specs {
        let label = p.layout(
            s.label.to_owned(),
            FontId::new(11.0, FontFamily::Proportional),
            TEXT_SECONDARY,
            wrap_w,
        );
        let mut lines = Vec::with_capacity(s.lines.len());
        let mut h = label.size().y + 2.0;
        for l in &s.lines {
            let g = p.layout(l.text.clone(), line_font(l.size, l.bold), l.color, wrap_w);
            h += g.size().y;
            lines.push(g);
        }
        max_h = max_h.max(h);
        laid.push(Laid { label, lines });
    }
    let row_h = (max_h + 16.0).ceil();

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(gap, 0.0);
        for (i, s) in specs.iter().enumerate() {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(w, row_h), Sense::hover());
            let p = ui.painter();
            paint_card(p, rect, 10, CARD_SOFT, BORDER);
            let x = rect.left() + 12.0;
            let mut y = rect.top() + 8.0;
            p.galley(egui::pos2(x, y), laid[i].label.clone(), TEXT_SECONDARY);
            y += laid[i].label.size().y + 2.0;
            for (li, g) in laid[i].lines.iter().enumerate() {
                let color = s.lines[li].color;
                p.galley(egui::pos2(x, y), g.clone(), color);
                y += g.size().y;
            }
        }
    });
}

/// Centered legend row: `[colour bar] label` items separated by 16 px.
fn paint_legend(ui: &mut Ui, items: &[(Color32, String)]) {
    let (outer, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 18.0), Sense::hover());
    let p = ui.painter();
    let font = FontId::new(11.0, FontFamily::Proportional);
    let galleys: Vec<_> = items
        .iter()
        .map(|(c, t)| p.layout_no_wrap(t.clone(), font.clone(), *c))
        .collect();
    let bar_w = 14.0;
    let gap_bar = 5.0;
    let gap_item = 16.0;
    let mut total = 0.0;
    for g in &galleys {
        total += bar_w + gap_bar + g.size().x;
    }
    total += gap_item * items.len().saturating_sub(1) as f32;
    let mut x = outer.center().x - total / 2.0;
    let cy = outer.center().y;
    for (i, g) in galleys.into_iter().enumerate() {
        let color = items[i].0;
        let bar = Rect::from_min_size(egui::pos2(x, cy - 1.5), egui::vec2(bar_w, 3.0));
        p.rect_filled(bar, 1.0, color);
        x += bar_w + gap_bar;
        let h = g.size().y;
        p.galley(egui::pos2(x, cy - h / 2.0), g.clone(), color);
        x += g.size().x + gap_item;
    }
}

fn dashed_line(p: &Painter, a: Pos2, b: Pos2, color: Color32, dash: f32, gap: f32) {
    let d = b - a;
    let len = d.length();
    if len <= 0.0 {
        return;
    }
    let dir = d / len;
    let mut t = 0.0;
    while t < len {
        let t2 = (t + dash).min(len);
        p.line_segment([a + dir * t, a + dir * t2], Stroke::new(1.0_f32, color));
        t += dash + gap;
    }
}

/// Paint the FPS / battery temperature / CPU temperature chart inside the
/// already allocated row. Mirrors `PhoneMonitorViewModel.RedrawChart` and the
/// 760x230 WPF canvas, scaled uniformly to fit the available width.
fn paint_chart(ui: &mut Ui, m: &MonitorUi) {
    let samples = &m.samples;
    if samples.is_empty() {
        return;
    }
    const CW: f32 = 760.0;
    const CH: f32 = 230.0;
    const ML: f32 = 46.0;
    const MR: f32 = 46.0;
    const MB: f32 = 44.0;
    const LW: f32 = ML + CW + MR; // 852
    const LH: f32 = CH + MB; // 274

    let avail_w = ui.available_width();
    let scale = (avail_w / LW).clamp(0.55, 1.15);
    let total_w = LW * scale;
    let total_h = LH * scale;
    let (outer, _) = ui.allocate_exact_size(egui::vec2(avail_w, total_h), Sense::hover());
    let p = ui.painter();
    let ox = outer.left() + (avail_w - total_w) / 2.0;
    let oy = outer.top();
    let plot = Rect::from_min_size(
        egui::pos2(ox + ML * scale, oy),
        egui::vec2(CW * scale, CH * scale),
    );
    let tx = |x: f32| plot.left() + x / CW * plot.width();
    let ty = |y: f32| plot.top() + y / CH * plot.height();

    // ── Axis maxima (same integer-step logic as the original) ──
    let max_fps_data = samples.iter().map(|s| s.fps as f64).fold(0.0_f64, f64::max);
    let raw_max = 60.0_f64.max(max_fps_data * 1.1);
    const NICE: [f64; 13] = [
        5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 40.0, 50.0, 60.0, 80.0, 100.0, 150.0, 200.0,
    ];
    let step = NICE
        .iter()
        .copied()
        .find(|s| *s >= raw_max / 4.0)
        .unwrap_or_else(|| (raw_max / 4.0 / 5.0).ceil() * 5.0);
    let max_fps = 60.0_f64.max(step * 4.0);
    let max_t = samples
        .iter()
        .map(|s| s.battery_temp.max(s.cpu_temp))
        .fold(0.0_f64, f64::max);
    let max_temp = 50.0_f64.max((max_t / 10.0).ceil() * 10.0);

    // ── Plot background, dashed grid, axes ──
    p.rect_filled(plot, 0.0, Color32::from_white_alpha(0x14));
    for k in 1..4 {
        let f = k as f32 / 4.0;
        let y = plot.top() + f * plot.height();
        dashed_line(
            p,
            egui::pos2(plot.left(), y),
            egui::pos2(plot.right(), y),
            BORDER_STRONG,
            4.0 * scale,
            3.0 * scale,
        );
        let x = plot.left() + f * plot.width();
        dashed_line(
            p,
            egui::pos2(x, plot.top()),
            egui::pos2(x, plot.bottom()),
            BORDER_STRONG,
            4.0 * scale,
            3.0 * scale,
        );
    }
    let axis = Stroke::new(1.0_f32, BORDER_STRONG);
    p.line_segment([plot.left_top(), plot.right_top()], axis);
    p.line_segment([plot.left_bottom(), plot.right_bottom()], axis);
    p.line_segment([plot.left_top(), plot.left_bottom()], axis);
    p.line_segment([plot.right_top(), plot.right_bottom()], axis);

    // ── Series polylines ──
    let n = samples.len();
    let x_of = |i: usize| -> f32 {
        if n == 1 {
            0.0
        } else {
            i as f32 / (n - 1) as f32 * CW
        }
    };
    let y_of = |val: f64, max: f64| -> f32 {
        let frac = (val / max).clamp(0.0, 1.0) as f32;
        CH - frac * CH
    };
    let build = |vals: &mut dyn Iterator<Item = (usize, f64)>, max: f64| -> Vec<Pos2> {
        vals.map(|(i, v)| egui::pos2(tx(x_of(i)), ty(y_of(v, max)))).collect()
    };
    let cpu_pts = build(&mut samples.iter().enumerate().map(|(i, s)| (i, s.cpu_temp)), max_temp);
    let bat_pts = build(&mut samples.iter().enumerate().map(|(i, s)| (i, s.battery_temp)), max_temp);
    let fps_pts = build(&mut samples.iter().enumerate().map(|(i, s)| (i, s.fps as f64)), max_fps);

    let draw_line = |pts: &[Pos2], color: Color32, w: f32| {
        if pts.len() >= 2 {
            p.add(egui::Shape::line(pts.to_vec(), Stroke::new(w * scale, color)));
        } else if let Some(&pt) = pts.first() {
            p.circle_filled(pt, 1.8 * scale, color);
        }
    };
    draw_line(&cpu_pts, DANGER, 1.6);
    draw_line(&bat_pts, WARN, 1.6);
    draw_line(&fps_pts, ACCENT, 2.0);

    // ── Tick labels ──
    let tick_size = (10.0 * scale).clamp(10.0, 12.0);
    let font = FontId::new(tick_size, FontFamily::Proportional);
    let tick_y = |k: usize, g_h: f32| -> f32 {
        match k {
            0 => plot.top(),
            4 => plot.bottom() - g_h,
            _ => plot.top() + (k as f32 / 4.0) * plot.height(),
        }
    };

    // Left Y axis: FPS ticks (accent blue)
    let fps_vals = [max_fps, max_fps * 0.75, max_fps * 0.5, max_fps * 0.25, 0.0];
    for (k, v) in fps_vals.iter().enumerate() {
        let text = if *v >= 10.0 {
            format!("{v:.0}")
        } else {
            trim_float(*v, 1)
        };
        let g = p.layout_no_wrap(text, font.clone(), ACCENT);
        let y = tick_y(k, g.size().y);
        p.galley(
            egui::pos2(plot.left() - 4.0 * scale - g.size().x, y),
            g,
            ACCENT,
        );
    }

    // Right Y axis: temperature ticks (warn orange)
    let temp_vals = [max_temp, max_temp * 0.75, max_temp * 0.5, max_temp * 0.25, 0.0];
    for (k, v) in temp_vals.iter().enumerate() {
        let g = p.layout_no_wrap(format!("{v:.0}°"), font.clone(), WARN);
        let y = tick_y(k, g.size().y);
        p.galley(egui::pos2(plot.right() + 4.0 * scale, y), g, WARN);
    }

    // X axis: time ticks
    let total = n as f64;
    let x_ticks: [String; 5] = [
        "0".to_string(),
        trim_float(total / 4.0, 1),
        trim_float(total / 2.0, 1),
        trim_float(total * 3.0 / 4.0, 1),
        format!("{n}秒"),
    ];
    let tick_top = plot.bottom() + 3.0 * scale;
    let mut tick_h = 0.0_f32;
    for (k, text) in x_ticks.iter().enumerate() {
        let g = p.layout_no_wrap(text.clone(), font.clone(), TEXT_SECONDARY);
        tick_h = tick_h.max(g.size().y);
        let x = match k {
            0 => plot.left(),
            4 => plot.right() - g.size().x,
            _ => tx(tx_pos(k)),
        };
        p.galley(egui::pos2(x, tick_top), g, TEXT_SECONDARY);
    }
    let title = p.layout_no_wrap("时间（秒）".to_string(), font.clone(), TEXT_SECONDARY);
    p.galley(
        egui::pos2(
            plot.center().x - title.size().x / 2.0,
            tick_top + tick_h + 2.0 * scale,
        ),
        title,
        TEXT_SECONDARY,
    );
}

/// Logical x position (in the 760-wide chart canvas) of the 25/50/75 % ticks.
fn tx_pos(k: usize) -> f32 {
    match k {
        1 => 190.0,
        2 => 380.0,
        3 => 570.0,
        _ => 0.0,
    }
}

// ───────────────────────── App tab ─────────────────────────

impl App {
    pub fn ui_monitor(&mut self, ui: &mut Ui) {
        let mut act = MonitorActions::default();
        egui::ScrollArea::vertical()
            .id_salt("monitor_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.draw_status_card(ui, &mut act);
                self.draw_game_card(ui, &mut act);
                ui.add_space(6.0);
            });
        if act.refresh {
            self.monitor_refresh_now();
        }
        if act.start {
            self.monitor_start_game();
        }
        if act.stop {
            self.monitor_stop_game();
        }
        if act.export {
            self.monitor_export();
        }
    }

    fn draw_status_card(&self, ui: &mut Ui, act: &mut MonitorActions) {
        let m = &self.monitor;
        card(ui, |ui| {
            // Header row: 📶 设备状态  <refresh text>  [立即刷新]
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new("📶").size(15.0));
                ui.label(bold_size("设备状态", 14.5).color(TEXT_PRIMARY));
                ui.add_space(8.0);
                ui.label(RichText::new(&m.refresh_text).size(11.0).color(TEXT_SECONDARY));
                ui.add_space(8.0);
                let st = BtnStyle::ghost()
                    .with_height(26.0)
                    .with_pad(10.0)
                    .with_font(11.5);
                if button(ui, "立即刷新", true, &st).clicked() {
                    act.refresh = true;
                }
            });
            ui.add_space(8.0);

            // Stat tiles
            let (battery_lines, signal_val, network_val, traffic_val) = match &m.snapshot {
                Some(s) => {
                    let traffic = if s.traffic_ok {
                        format!(
                            "移动数据：收 {} / 发 {}（合计 {}）\nWi-Fi：收 {} / 发 {}（合计 {}）",
                            format_size(s.mobile_rx),
                            format_size(s.mobile_tx),
                            format_size(s.mobile_rx + s.mobile_tx),
                            format_size(s.wifi_rx),
                            format_size(s.wifi_tx),
                            format_size(s.wifi_rx + s.wifi_tx),
                        )
                    } else {
                        "暂无统计数据\n（以系统流量统计范围为准）".to_string()
                    };
                    let pick = |t: &str| {
                        if t.trim().is_empty() {
                            "—".to_string()
                        } else {
                            t.to_string()
                        }
                    };
                    (
                        vec![
                            TileLine {
                                text: format!(
                                    "电量 {}%（{}）",
                                    s.battery_level, s.battery_status_text
                                ),
                                size: 15.0,
                                bold: true,
                                color: TEXT_PRIMARY,
                            },
                            TileLine {
                                text: format!("{:.1}°C", s.battery_temp),
                                size: 11.0,
                                bold: false,
                                color: WARN,
                            },
                        ],
                        pick(&s.signal_text),
                        pick(&s.network_text),
                        traffic,
                    )
                }
                None => (
                    vec![
                        TileLine {
                            text: "—".to_string(),
                            size: 15.0,
                            bold: true,
                            color: TEXT_PRIMARY,
                        },
                        TileLine {
                            text: "—".to_string(),
                            size: 11.0,
                            bold: false,
                            color: WARN,
                        },
                    ],
                    "—".to_string(),
                    "—".to_string(),
                    "尚未统计".to_string(),
                ),
            };
            let specs = [
                TileSpec {
                    label: "电量",
                    lines: battery_lines,
                },
                TileSpec {
                    label: "SIM 信号",
                    lines: vec![TileLine {
                        text: signal_val,
                        size: 11.5,
                        bold: true,
                        color: TEXT_PRIMARY,
                    }],
                },
                TileSpec {
                    label: "网络",
                    lines: vec![TileLine {
                        text: network_val,
                        size: 11.5,
                        bold: true,
                        color: TEXT_PRIMARY,
                    }],
                },
                TileSpec {
                    label: "本月流量（移动 / Wi-Fi）",
                    lines: vec![TileLine {
                        text: traffic_val,
                        size: 11.5,
                        bold: true,
                        color: TEXT_PRIMARY,
                    }],
                },
            ];
            paint_status_tiles(ui, &specs);
            ui.add_space(8.0);
            small_text(ui, FOOTNOTE_TRAFFIC, 10.5, TEXT_SECONDARY);
        });
    }

    fn draw_game_card(&self, ui: &mut Ui, act: &mut MonitorActions) {
        let m = &self.monitor;
        let accent = BtnStyle::accent().with_height(29.0).with_pad(14.0);
        let ghost = BtnStyle::ghost().with_height(29.0).with_pad(14.0);
        let ghost_sm = BtnStyle::ghost().with_height(29.0).with_pad(12.0);
        card(ui, |ui| {
            // Header row: title on the left, action buttons pinned right.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new("🎮").size(15.0));
                ui.label(bold_size("游戏性能统计", 14.5).color(TEXT_PRIMARY));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let can_export = !m.samples.is_empty() && !m.sampling;
                    if button(ui, "导出 Excel", can_export, &ghost_sm)
                        .on_hover_text("导出逐秒明细与统计摘要（xlsx）")
                        .clicked()
                    {
                        act.export = true;
                    }
                    if m.sampling {
                        if button(ui, "结束统计", true, &accent).clicked() {
                            act.stop = true;
                        }
                        let _ = button(ui, "⏳ 监控中…", false, &ghost);
                    } else if button(ui, "开始统计", !m.probing, &accent).clicked() {
                        act.start = true;
                    }
                    // Remaining space left of the buttons: target description.
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add_space(8.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&m.target_text)
                                    .size(11.5)
                                    .color(TEXT_SECONDARY),
                            )
                            .truncate(),
                        );
                    });
                });
            });
            ui.add_space(6.0);
            if m.sampling {
                small_text(ui, "正在统计中…", 11.0, WARN);
                ui.add_space(4.0);
            }
            small_text(ui, USAGE_TEXT, 10.5, TEXT_SECONDARY);
            ui.add_space(8.0);

            // Live numbers bar
            let live = egui::Frame::new()
                .fill(INPUT_BG)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(8)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(12.0, 4.0);
                        ui.add(
                            egui::Label::new(bold_size(&m.live_text, 12.5).color(TEXT_PRIMARY))
                                .wrap(),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(&m.elapsed_text)
                                    .size(11.5)
                                    .color(TEXT_SECONDARY),
                            )
                            .wrap(),
                        );
                    });
                });
            live.response.on_hover_text(LIVE_TOOLTIP);
            ui.add_space(8.0);

            // Chart + summary
            if !m.samples.is_empty() {
                egui::Frame::new()
                    .fill(INPUT_BG)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .corner_radius(8)
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let last = m.samples.last().unwrap();
                        let items: [(Color32, String); 3] = [
                            (ACCENT, format!("FPS {}", last.fps)),
                            (WARN, m.bat_legend.clone()),
                            (DANGER, m.cpu_legend.clone()),
                        ];
                        paint_legend(ui, &items);
                        ui.add_space(4.0);
                        paint_chart(ui, m);
                    });
                ui.add_space(8.0);
            }

            if let Some(summary) = &m.summary {
                if !summary.trim().is_empty() {
                    egui::Frame::new()
                        .fill(INPUT_BG)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .corner_radius(8)
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.add(
                                egui::Label::new(
                                    RichText::new(summary.as_str())
                                        .family(FontFamily::Monospace)
                                        .size(12.0)
                                        .color(TEXT_PRIMARY),
                                )
                                .wrap(),
                            );
                        });
                    ui.add_space(8.0);
                }
            }

            small_text(ui, FOOTNOTE_SOURCE, 10.5, TEXT_SECONDARY);
        });
    }
}
