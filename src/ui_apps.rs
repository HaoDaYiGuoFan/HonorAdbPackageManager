//! "应用管理" tab: device panel, package table (custom painted, virtualized)
//! and the bottom detail panel.

use crate::app::*;
use crate::models::*;
use crate::theme::*;
use crate::widgets::*;
use eframe::egui::{
    self, Align, Color32, CursorIcon, FontFamily, FontId, Layout, Painter, Rect, RichText, Sense, Stroke,
    StrokeKind, Ui,
};

const TABLE_HEADERS: [&str; 11] = [
    "图标",
    "应用名称",
    "包名",
    "类型",
    "风险等级",
    "恶意应用",
    "当前状态",
    "安装时间",
    "知识库条目",
    "功能说明",
    "操作",
];

const SORT_COLS: [Option<SortCol>; 11] = [
    None,
    Some(SortCol::AppName),
    Some(SortCol::PackageName),
    Some(SortCol::PackageType),
    Some(SortCol::Risk),
    Some(SortCol::Malicious),
    Some(SortCol::Status),
    Some(SortCol::InstallTime),
    Some(SortCol::Kb),
    None,
    None,
];

/// Ideal widths (when there is plenty of room).
const COL_BASE: [f32; 11] = [52.0, 180.0, 270.0, 88.0, 92.0, 180.0, 78.0, 136.0, 230.0, 220.0, 126.0];
/// Smallest acceptable widths before a horizontal scrollbar is used.
const COL_MIN: [f32; 11] = [40.0, 88.0, 100.0, 70.0, 70.0, 56.0, 56.0, 108.0, 88.0, 56.0, 88.0];

const ROW_H: f32 = 52.0;
const HEADER_H: f32 = 34.0;

/// Column width allocator: when space is tight every column gives up the same
/// fraction of its own slack (`base - min`) until the available width is
/// reached, so narrow fixed-content columns (chips, times) keep their readable
/// minimum while wide text columns absorb most of the squeeze. Below the sum
/// of the minimums the table falls back to horizontal scrolling.
fn alloc_col_widths(avail: f32) -> ([f32; 11], f32) {
    let total_min: f32 = COL_MIN.iter().sum();
    if avail <= total_min {
        return (COL_MIN, total_min);
    }
    let total_base: f32 = COL_BASE.iter().sum();
    if avail >= total_base {
        return (COL_BASE, total_base);
    }
    let t = (avail - total_min) / (total_base - total_min);
    let mut w = [0.0_f32; 11];
    for i in 0..COL_BASE.len() {
        w[i] = COL_MIN[i] + t * (COL_BASE[i] - COL_MIN[i]);
    }
    (w, avail)
}

fn risk_colors(level: RiskLevel) -> (Color32, Color32) {
    match level {
        RiskLevel::Safe => (SAFE, SAFE_LIGHT),
        RiskLevel::Low => (ACCENT, INFO_LIGHT),
        RiskLevel::High => (WARN, WARN_LIGHT),
        RiskLevel::Forbidden => (DANGER, DANGER_LIGHT),
    }
}

fn type_chip_bg(t: PackageType) -> Color32 {
    match t {
        PackageType::ThirdParty => SAFE_LIGHT,
        PackageType::SystemNormal => INFO_LIGHT,
        PackageType::SystemCritical => DANGER_LIGHT,
    }
}

/// Package icon: extracted texture if available, otherwise a rounded soft tile
/// with the package initial.
fn paint_pkg_icon(
    p: &Painter,
    rect: Rect,
    tex: Option<&egui::TextureHandle>,
    initial: &str,
    font_size: f32,
) {
    if let Some(t) = tex {
        p.image(
            t.id(),
            rect,
            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        p.rect_filled(rect, 8.0, Color32::from_rgb(0xF2, 0xF7, 0xFE));
        p.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        let g = p.layout_no_wrap(initial.to_owned(), FontId::new(font_size, bold_family()), ACCENT);
        p.galley(rect.center() - g.size() / 2.0, g, ACCENT);
    }
}

/// Paint a small chip inside a table cell (left aligned, ellipsized to fit).
fn paint_chip_in(
    p: &Painter,
    cell: Rect,
    text: &str,
    fg: Color32,
    bg: Color32,
    border: Color32,
) -> Rect {
    let max_w = (cell.width() - 12.0).max(16.0);
    let g = ellipsis_galley(
        p,
        text,
        FontId::new(11.0, FontFamily::Proportional),
        fg,
        (max_w - 12.0).max(8.0),
    );
    let w = g.size().x + 12.0;
    let rect = Rect::from_min_size(
        egui::pos2(cell.left() + 6.0, cell.center().y - 10.0),
        egui::vec2(w, 20.0),
    );
    p.rect_filled(rect, 4.0, bg);
    if border != Color32::TRANSPARENT {
        p.rect_stroke(rect, 4.0, Stroke::new(1.0_f32, border), StrokeKind::Inside);
    }
    p.galley(
        egui::pos2(rect.center().x - g.size().x / 2.0, rect.center().y - g.size().y / 2.0),
        g,
        fg,
    );
    rect
}

fn stat_tile(ui: &mut Ui, w: f32, value: &str, label: &str, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 52.0), Sense::hover());
    let p = ui.painter();
    paint_card(p, rect, 8, INPUT_BG, BORDER);
    let vg = p.layout_no_wrap(value.to_owned(), FontId::new(19.0, bold_family()), color);
    p.galley(egui::pos2(rect.left() + 10.0, rect.top() + 5.0), vg, color);
    let lg = p.layout_no_wrap(label.to_owned(), FontId::new(11.0, FontFamily::Proportional), TEXT_SECONDARY);
    p.galley(
        egui::pos2(rect.left() + 10.0, rect.bottom() - 5.0 - lg.size().y),
        lg,
        TEXT_SECONDARY,
    );
}

#[derive(Default)]
struct TableEvents {
    select: Option<String>,
    detail: Option<String>,
    action: Option<String>,
    sort: Option<SortCol>,
    icons: Vec<String>,
}

impl App {
    pub fn ui_apps(&mut self, ui: &mut Ui) {
        let selected_item: Option<PackageItem> = self
            .selected
            .as_ref()
            .and_then(|pkg| self.packages.iter().find(|p| &p.package_name == pkg))
            .cloned();

        // ── Bottom detail panel (spans the full width, below the two columns) ──
        if let Some(item) = selected_item {
            let tex = self.icon_textures.get(&item.package_name).cloned();
            egui::TopBottomPanel::bottom("apps_detail_panel")
                .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin {
                    left: 0,
                    right: 0,
                    top: 10,
                    bottom: 0,
                }))
                .show_separator_line(false)
                .show_inside(ui, |ui| {
                    draw_detail_panel(ui, &item, tex.as_ref());
                });
        }

        // ── Two columns: left device panel + right package list ──
        let body_h = ui.available_height().max(120.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(12.0, 0.0);
            let total_w = ui.available_width();
            let left_outer = 270.0_f32.min((total_w * 0.34).max(200.0));
            let right_outer = (total_w - left_outer - 12.0).max(200.0);
            self.draw_left_card(ui, left_outer, body_h);
            self.draw_right_card(ui, right_outer, body_h);
        });
    }

    fn draw_left_card(&self, ui: &mut Ui, outer_w: f32, body_h: f32) {
        egui::Frame::new()
            .fill(CARD)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .corner_radius(10)
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                // `Frame::show` inherits the parent layout (here: left-to-right
                // from `horizontal_top`), so switch to a vertical stack first.
                ui.vertical(|ui| {
                let inner_h = (body_h - 28.0).max(80.0);
                ui.set_width(outer_w - 28.0);
                ui.set_min_height(inner_h);
                ui.set_max_height(inner_h);
                egui::ScrollArea::vertical()
                    .id_salt("left_panel_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // Title + adb path
                        ui.label(bold_size("设备信息", 15.0).color(TEXT_PRIMARY));
                        ui.add_space(4.0);
                        let adb_path = self.adb.adb_path();
                        let adb_text = if adb_path.is_empty() {
                            "adb: 未找到 adb.exe".to_string()
                        } else {
                            format!("adb: {adb_path}")
                        };
                        ui.add(
                            egui::Label::new(RichText::new(adb_text).size(11.0).color(TEXT_SECONDARY))
                                .wrap(),
                        );
                        ui.add_space(12.0);

                        // Connection status block
                        egui::Frame::new()
                            .fill(INPUT_BG)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .corner_radius(8)
                            .inner_margin(egui::Margin::symmetric(12, 10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 18.0), Sense::hover());
                                    let dot = if self.device_online() {
                                        SAFE
                                    } else {
                                        Color32::from_rgb(0xC2, 0xC7, 0xCC)
                                    };
                                    ui.painter().circle_filled(r.center(), 5.0, dot);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(self.device_status_text()).size(12.5).color(TEXT_PRIMARY),
                                        )
                                        .wrap(),
                                    );
                                });
                            });
                        ui.add_space(12.0);

                        // Device key/value rows
                        let d = self.device.as_ref();
                        let rows: [(&str, String); 5] = [
                            ("型号", d.map(|d| d.model.clone()).unwrap_or_default()),
                            ("品牌", d.map(|d| d.brand.clone()).unwrap_or_default()),
                            ("MagicOS", d.map(|d| d.magic_os_version.clone()).unwrap_or_default()),
                            ("Android", d.map(|d| d.android_version.clone()).unwrap_or_default()),
                            ("SDK", d.map(|d| d.sdk_version.clone()).unwrap_or_default()),
                        ];
                        for (k, v) in rows {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                ui.allocate_ui_with_layout(
                                    egui::vec2(58.0, 20.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.label(RichText::new(k).size(12.0).color(TEXT_SECONDARY));
                                    },
                                );
                                let v = if v.trim().is_empty() { "—".to_string() } else { v };
                                ui.add(egui::Label::new(RichText::new(v).size(12.0).color(TEXT_PRIMARY)).wrap());
                            });
                        }
                        ui.add_space(12.0);

                        // Warning block
                        egui::Frame::new()
                            .fill(WARN_LIGHT)
                            .corner_radius(8)
                            .inner_margin(egui::Margin::symmetric(12, 9))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(
                                            "手机需开启开发者选项与 USB 调试；首次连接请在手机上允许 RSA 调试授权。",
                                        )
                                        .size(11.5)
                                        .color(WARN),
                                    )
                                    .wrap(),
                                );
                            });
                        ui.add_space(12.0);

                        // Package statistics
                        let total = self.packages.len();
                        let enabled = self.packages.iter().filter(|p| p.status == PackageStatus::Enabled).count();
                        let disabled = self.packages.iter().filter(|p| p.status == PackageStatus::Disabled).count();
                        let unknown = self.packages.iter().filter(|p| p.is_unknown).count();
                        ui.label(bold_size("包统计", 14.0).color(TEXT_PRIMARY));
                        ui.add_space(8.0);
                        let gap = 6.0;
                        let tw = ((ui.available_width() - gap) / 2.0).max(40.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            stat_tile(ui, tw, &total.to_string(), "全部", ACCENT);
                            stat_tile(ui, tw, &enabled.to_string(), "已启用", SAFE);
                        });
                        ui.add_space(gap);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            stat_tile(ui, tw, &disabled.to_string(), "已停用", WARN);
                            stat_tile(ui, tw, &unknown.to_string(), "未知应用", TEXT_PRIMARY);
                        });
                        ui.add_space(12.0);

                        // Session records
                        ui.label(bold_size("会话操作记录", 14.0).color(TEXT_PRIMARY));
                        ui.add_space(8.0);
                        egui::Frame::new()
                            .fill(INPUT_BG)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .corner_radius(8)
                            .inner_margin(egui::Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new(format!("本次会话已执行 {} 次操作", self.session_actions))
                                        .size(12.0)
                                        .color(TEXT_SECONDARY),
                                );
                                ui.add_space(2.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new("选中列表条目可在底部详情查看该包的操作历史。")
                                            .size(11.0)
                                            .color(TEXT_SECONDARY),
                                    )
                                    .wrap(),
                                );
                            });
                    });
                });
            });
    }

    fn draw_right_card(&mut self, ui: &mut Ui, outer_w: f32, body_h: f32) {
        let mut hide_changed: Option<bool> = None;
        let loading = self.loading;
        let progress_text = self.progress_text.clone();
        let progress_done = self.progress_done;
        let progress_total = self.progress_total;
        let busy = self.busy_actions > 0 || self.backup_progress.is_some();
        let busy_text = self
            .backup_progress
            .clone()
            .unwrap_or_else(|| {
                if self.progress_text.is_empty() {
                    "正在执行操作…".to_string()
                } else {
                    self.progress_text.clone()
                }
            });

        egui::Frame::new()
            .fill(CARD)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .corner_radius(10)
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                // Vertical stack (see note in `draw_left_card`).
                ui.vertical(|ui| {
                let inner_h = (body_h - 28.0).max(80.0);
                ui.set_width((outer_w - 28.0).max(100.0));
                ui.set_min_height(inner_h);
                ui.set_max_height(inner_h);

                // ── Header row ──
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(bold_size("应用包列表", 15.0).color(TEXT_PRIMARY));
                    ui.add_space(6.0);
                    let mut hide = self.hide_disabled;
                    let resp = checkbox(ui, &mut hide, "隐藏已停用包", true).on_hover_text(
                        "勾选后列表不显示已停用的包；停用成功后该行即时消失，还原后重新出现",
                    );
                    if resp.changed() {
                        hide_changed = Some(hide);
                    }
                    if loading {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            ui.label(RichText::new(&progress_text).size(12.0).color(TEXT_SECONDARY));
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(180.0, 6.0), Sense::hover());
                            let frac = if progress_total > 0 {
                                progress_done as f32 / progress_total as f32
                            } else {
                                0.0
                            };
                            let t = ui.input(|i| i.time) as f32;
                            paint_progress(ui.painter(), rect, frac, progress_total == 0, t);
                        });
                    }
                });
                if let Some(h) = hide_changed {
                    self.hide_disabled = h;
                    if h {
                        let selected_now_disabled = self
                            .selected
                            .as_ref()
                            .map(|pkg| {
                                self.packages
                                    .iter()
                                    .any(|p| &p.package_name == pkg && p.status == PackageStatus::Disabled)
                            })
                            .unwrap_or(false);
                        if selected_now_disabled {
                            self.selected = None;
                        }
                    }
                }
                ui.add_space(6.0);

                // ── Table / empty hint ──
                let indices = self.view_indices();
                let table_h = (ui.available_height() - if busy { 40.0 } else { 0.0 }).max(90.0);
                let avail_w = ui.available_width();
                if indices.is_empty() {
                    ui.allocate_ui_with_layout(
                        egui::vec2(avail_w, table_h),
                        Layout::top_down(Align::Center),
                        |ui| {
                            ui.add_space(table_h * 0.26);
                            if self.loading && self.packages.is_empty() {
                                ui.spinner();
                                ui.add_space(8.0);
                                ui.label(RichText::new(&self.progress_text).size(13.0).color(TEXT_SECONDARY));
                            } else if self.packages.is_empty() {
                                ui.label(RichText::new("📦").size(44.0));
                                ui.add_space(10.0);
                                ui.label(
                                    RichText::new("连接设备后点击【拉取全部应用包】")
                                        .size(13.5)
                                        .color(TEXT_SECONDARY),
                                );
                            } else {
                                ui.label(RichText::new("🔍").size(38.0));
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new("没有符合条件的应用包").size(13.5).color(TEXT_SECONDARY),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new("可调整搜索关键词、类型筛选，或取消「隐藏已停用包」")
                                        .size(11.5)
                                        .color(TEXT_MUTED),
                                );
                            }
                        },
                    );
                } else {
                    let events = draw_table(ui, self, &indices, avail_w, table_h);
                    for pkg in events.icons {
                        self.ensure_icon(&pkg);
                    }
                    if let Some(col) = events.sort {
                        self.toggle_sort(col);
                    }
                    if let Some(pkg) = events.select {
                        self.ensure_icon(&pkg);
                        self.selected = Some(pkg);
                    }
                    if let Some(pkg) = events.detail {
                        self.start_detail(&pkg);
                    }
                    if let Some(pkg) = events.action {
                        self.request_package_action(&pkg);
                    }
                }

                // ── Busy strip ──
                if busy {
                    ui.add_space(6.0);
                    egui::Frame::new()
                        .fill(WARN_LIGHT)
                        .corner_radius(6)
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 9.0;
                                ui.add(egui::Spinner::new().size(15.0).color(WARN));
                                ui.label(RichText::new(&busy_text).size(12.0).color(WARN));
                            });
                        });
                }
                });
            });
    }
}

fn draw_table(ui: &mut Ui, app: &App, indices: &[usize], avail_w: f32, avail_h: f32) -> TableEvents {
    let mut ev = TableEvents::default();
    let (widths, content_w) = alloc_col_widths(avail_w);

    egui::ScrollArea::horizontal()
        .id_salt("pkg_table_h")
        .auto_shrink([false, false])
        .max_height(avail_h)
        .show(ui, |ui| {
            ui.set_width(content_w);
            ui.set_min_width(content_w);
            ui.set_max_width(content_w);
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);

            // ── Header row ──
            let (hdr_rect, _) = ui.allocate_exact_size(egui::vec2(content_w, HEADER_H), Sense::hover());
            {
                let p = ui.painter();
                p.rect_filled(hdr_rect, 0.0, Color32::from_rgb(0xF1, 0xF6, 0xFD));
                p.line_segment(
                    [
                        egui::pos2(hdr_rect.left(), hdr_rect.bottom() - 0.5),
                        egui::pos2(hdr_rect.right(), hdr_rect.bottom() - 0.5),
                    ],
                    Stroke::new(1.0_f32, BORDER_STRONG),
                );
            }
            let mut x = hdr_rect.left();
            for (i, title) in TABLE_HEADERS.iter().enumerate() {
                let cell = Rect::from_min_max(
                    egui::pos2(x, hdr_rect.top()),
                    egui::pos2(x + widths[i], hdr_rect.bottom()),
                );
                let sort_col = SORT_COLS[i];
                let active = match (sort_col, app.sort) {
                    (Some(c), Some((sc, _))) => c == sc,
                    _ => false,
                };
                let mut label = title.to_string();
                if let (Some(c), Some((sc, asc))) = (sort_col, app.sort) {
                    if c == sc {
                        label.push_str(if asc { " ▲" } else { " ▼" });
                    }
                }
                let mut color = if active { ACCENT_PRESSED } else { TEXT_SECONDARY };
                if let Some(sc) = sort_col {
                    let resp = ui
                        .interact(cell, ui.id().with(("pkg_hdr", i)), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    if resp.hovered() {
                        color = ACCENT_PRESSED;
                    }
                    if resp.clicked() {
                        ev.sort = Some(sc);
                    }
                }
                let p = ui.painter();
                let g = ellipsis_galley(
                    p,
                    &label,
                    FontId::new(11.5, bold_family()),
                    color,
                    cell.width() - 10.0,
                );
                p.galley(
                    egui::pos2(cell.left() + 7.0, cell.center().y - g.size().y / 2.0),
                    g,
                    color,
                );
                x += widths[i];
            }

            // ── Virtualized rows ──
            ui.add_space(2.0);
            let vh = (avail_h - HEADER_H - 2.0).max(60.0);
            egui::ScrollArea::vertical()
                .id_salt("pkg_table_v")
                .max_height(vh)
                .min_scrolled_height(vh)
                .auto_shrink([false, false])
                .show_rows(ui, ROW_H, indices.len(), |ui, range| {
                    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                    for i in range {
                        draw_row(ui, app, indices[i], i, &widths, content_w, &mut ev);
                    }
                });
        });
    ev
}

#[allow(clippy::too_many_arguments)]
fn draw_row(
    ui: &mut Ui,
    app: &App,
    idx: usize,
    row_no: usize,
    widths: &[f32; 11],
    content_w: f32,
    ev: &mut TableEvents,
) {
    let item = &app.packages[idx];
    let pkg = item.package_name.as_str();
    let (rect, row_resp) = ui.allocate_exact_size(egui::vec2(content_w, ROW_H), Sense::click());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let selected = app.selected.as_deref() == Some(pkg);
    let hovered = ui.rect_contains_pointer(rect);
    {
        let p = ui.painter();
        let bg = if selected {
            ROW_SELECTED
        } else if hovered {
            ROW_HOVER
        } else if row_no % 2 == 1 {
            ROW_ALT
        } else {
            Color32::TRANSPARENT
        };
        if bg != Color32::TRANSPARENT {
            p.rect_filled(rect, 0.0, bg);
        }
        p.line_segment(
            [
                egui::pos2(rect.left(), rect.bottom() - 0.5),
                egui::pos2(rect.right(), rect.bottom() - 0.5),
            ],
            Stroke::new(1.0_f32, Color32::from_rgb(0xE4, 0xEF, 0xFB)),
        );
    }
    if row_resp.clicked() {
        ev.select = Some(item.package_name.clone());
    }

    let cell_of = |i: usize, x: f32| {
        Rect::from_min_max(
            egui::pos2(x, rect.top()),
            egui::pos2(x + widths[i], rect.bottom()),
        )
    };
    let mut x = rect.left();

    // 0 ── Icon ──
    {
        let cell = cell_of(0, x);
        let irect = Rect::from_center_size(
            egui::pos2(cell.left() + 8.0 + 16.0, cell.center().y),
            egui::vec2(32.0, 32.0),
        );
        let tex = app.icon_textures.get(pkg);
        {
            let p = ui.painter();
            paint_pkg_icon(p, irect, tex, &item.initial(), 14.0);
        }
        if tex.is_none() && !app.icon_pending.contains(pkg) && !app.icon_failed.contains(pkg) {
            ev.icons.push(item.package_name.clone());
        }
        x += widths[0];
    }

    // 1 ── App name + version (click → detail dialog) ──
    {
        let cell = cell_of(1, x);
        {
            let p = ui.painter();
            let max_w = (cell.width() - 12.0).max(20.0);
            let name = if item.app_label.trim().is_empty() {
                "(未知应用)"
            } else {
                item.app_label.as_str()
            };
            let name_color = if item.is_malicious { DANGER } else { TEXT_PRIMARY };
            let g1 = ellipsis_galley(
                p,
                name,
                FontId::new(12.5, bold_family()),
                name_color,
                max_w,
            );
            p.galley(egui::pos2(cell.left() + 7.0, cell.top() + 8.0), g1, name_color);
            if !item.version_name.is_empty() {
                let g2 = ellipsis_galley(
                    p,
                    &item.version_name,
                    FontId::new(10.5, FontFamily::Proportional),
                    TEXT_SECONDARY,
                    max_w,
                );
                p.galley(
                    egui::pos2(cell.left() + 7.0, cell.bottom() - 8.0 - g2.size().y),
                    g2,
                    TEXT_SECONDARY,
                );
            }
        }
        let resp = ui
            .interact(cell, ui.id().with(("pkg_name", pkg)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("点击查看权限 / 存储 / 流量 / 启动控制详情");
        if resp.clicked() {
            ev.detail = Some(item.package_name.clone());
        }
        x += widths[1];
    }

    // 2 ── Package name ──
    {
        let cell = cell_of(2, x);
        {
            let p = ui.painter();
            let color = if item.is_malicious { DANGER } else { TEXT_SECONDARY };
            let g = ellipsis_galley(
                p,
                pkg,
                FontId::new(11.5, FontFamily::Proportional),
                color,
                cell.width() - 12.0,
            );
            p.galley(
                egui::pos2(cell.left() + 7.0, cell.center().y - g.size().y / 2.0),
                g,
                color,
            );
        }
        let _ = ui
            .interact(cell, ui.id().with(("pkg_tip", pkg, 2usize)), Sense::hover())
            .on_hover_text(pkg);
        x += widths[2];
    }

    // 3 ── Type chip ──
    {
        let cell = cell_of(3, x);
        let p = ui.painter();
        paint_chip_in(
            p,
            cell,
            item.type_display(),
            TEXT_PRIMARY,
            type_chip_bg(item.package_type),
            Color32::TRANSPARENT,
        );
        x += widths[3];
    }

    // 4 ── Risk chip ──
    {
        let cell = cell_of(4, x);
        let (fg, bg) = risk_colors(item.uninstall_risk);
        let p = ui.painter();
        paint_chip_in(p, cell, item.risk_display(), fg, bg, Color32::TRANSPARENT);
        x += widths[4];
    }

    // 5 ── Malicious chip ──
    {
        let cell = cell_of(5, x);
        if item.is_malicious {
            let high = item.malicious_severity == "高危";
            let (fg, bg) = if high { (DANGER, DANGER_LIGHT) } else { (WARN, WARN_LIGHT) };
            {
                let p = ui.painter();
                paint_chip_in(p, cell, &item.malicious_display(), fg, bg, Color32::TRANSPARENT);
            }
            let _ = ui
                .interact(cell, ui.id().with(("pkg_tip", pkg, 5usize)), Sense::hover())
                .on_hover_text(item.malicious_tooltip());
        }
        x += widths[5];
    }

    // 6 ── Status ──
    {
        let cell = cell_of(6, x);
        let color = match item.status {
            PackageStatus::Enabled => SAFE,
            PackageStatus::Disabled => WARN,
            PackageStatus::Uninstalled => DANGER,
        };
        let p = ui.painter();
        let g = ellipsis_galley(
            p,
            item.status_display(),
            FontId::new(12.0, FontFamily::Proportional),
            color,
            cell.width() - 12.0,
        );
        p.galley(
            egui::pos2(cell.left() + 7.0, cell.center().y - g.size().y / 2.0),
            g,
            color,
        );
        x += widths[6];
    }

    // 7 ── Install time ──
    {
        let cell = cell_of(7, x);
        {
            let p = ui.painter();
            let g = ellipsis_galley(
                p,
                item.install_time_display(),
                FontId::new(11.5, FontFamily::Proportional),
                TEXT_SECONDARY,
                cell.width() - 12.0,
            );
            p.galley(
                egui::pos2(cell.left() + 7.0, cell.center().y - g.size().y / 2.0),
                g,
                TEXT_SECONDARY,
            );
        }
        let _ = ui
            .interact(cell, ui.id().with(("pkg_tip", pkg, 7usize)), Sense::hover())
            .on_hover_text(item.install_tooltip());
        x += widths[7];
    }

    // 8 ── Knowledge base entry ──
    {
        let cell = cell_of(8, x);
        {
            let p = ui.painter();
            let max_w = (cell.width() - 12.0).max(20.0);
            if !item.kb_name.is_empty() {
                let g1 = ellipsis_galley(
                    p,
                    &item.kb_name,
                    FontId::new(12.0, bold_family()),
                    TEXT_PRIMARY,
                    max_w,
                );
                p.galley(egui::pos2(cell.left() + 7.0, cell.top() + 8.0), g1, TEXT_PRIMARY);
            }
            let missing = item.kb_description.is_empty();
            let desc = if missing { "未收录" } else { item.kb_description.as_str() };
            let dcol = if missing { TEXT_MUTED } else { TEXT_SECONDARY };
            let g2 = ellipsis_galley(
                p,
                desc,
                FontId::new(10.5, FontFamily::Proportional),
                dcol,
                max_w,
            );
            p.galley(
                egui::pos2(cell.left() + 7.0, cell.bottom() - 8.0 - g2.size().y),
                g2,
                dcol,
            );
        }
        if !item.kb_description.is_empty() {
            let _ = ui
                .interact(cell, ui.id().with(("pkg_tip", pkg, 8usize)), Sense::hover())
                .on_hover_text(&item.kb_description);
        }
        x += widths[8];
    }

    // 9 ── Remark ──
    {
        let cell = cell_of(9, x);
        {
            let p = ui.painter();
            let g = ellipsis_galley(
                p,
                &item.remark,
                FontId::new(11.5, FontFamily::Proportional),
                TEXT_SECONDARY,
                cell.width() - 12.0,
            );
            p.galley(
                egui::pos2(cell.left() + 7.0, cell.center().y - g.size().y / 2.0),
                g,
                TEXT_SECONDARY,
            );
        }
        if !item.remark.is_empty() {
            let _ = ui
                .interact(cell, ui.id().with(("pkg_tip", pkg, 9usize)), Sense::hover())
                .on_hover_text(&item.remark);
        }
        x += widths[9];
    }

    // 10 ── Action button ──
    {
        let cell = cell_of(10, x);
        let btn_w = (cell.width() - 12.0).clamp(44.0, 96.0);
        let btn_rect = Rect::from_center_size(
            egui::pos2(cell.left() + 6.0 + btn_w / 2.0, cell.center().y),
            egui::vec2(btn_w, 26.0),
        );
        let accent_btn = BtnStyle {
            height: 26.0,
            font_size: 11.5,
            pad_x: 8.0,
            radius: 6,
            ..BtnStyle::accent()
        };
        let ghost_btn = BtnStyle {
            height: 26.0,
            font_size: 11.5,
            pad_x: 8.0,
            radius: 6,
            ..BtnStyle::ghost()
        };
        let (label, btn_enabled, style, tip): (&str, bool, BtnStyle, &str) = match item.status {
            PackageStatus::Enabled => {
                if item.can_uninstall {
                    (item.action_button_text(), true, accent_btn, "")
                } else {
                    ("禁止操作", false, ghost_btn, "该组件为系统核心，禁用会导致设备异常")
                }
            }
            PackageStatus::Disabled => {
                if item.can_uninstall {
                    ("还原启用", true, ghost_btn, "")
                } else {
                    ("禁止操作", false, ghost_btn, "该组件为系统核心，禁用会导致设备异常")
                }
            }
            PackageStatus::Uninstalled => {
                ("无法还原", false, ghost_btn, "第三方应用已彻底卸载，需要 APK 重新安装")
            }
        };
        if btn_enabled {
            let resp = ui
                .interact(btn_rect, ui.id().with(("pkg_act", pkg)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            paint_button(
                ui.painter(),
                btn_rect,
                label,
                true,
                &style,
                resp.hovered(),
                resp.is_pointer_button_down_on(),
            );
            if resp.clicked() {
                ev.action = Some(item.package_name.clone());
            }
        } else {
            let _ = ui
                .interact(btn_rect, ui.id().with(("pkg_act", pkg)), Sense::hover())
                .on_hover_text(tip);
            paint_button(ui.painter(), btn_rect, label, false, &style, false, false);
        }
    }
}

fn draw_detail_panel(ui: &mut Ui, item: &PackageItem, tex: Option<&egui::TextureHandle>) {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;

                // Icon 64
                let (irect, _) = ui.allocate_exact_size(egui::vec2(64.0, 64.0), Sense::hover());
                paint_pkg_icon(ui.painter(), irect, tex, &item.initial(), 26.0);

                // Reserve the history column on the right.
                let avail = ui.available_width();
                let hist_outer = 330.0_f32.min((avail - 220.0).max(170.0));
                let mid_w = (avail - hist_outer - 16.0).max(120.0);

                ui.allocate_ui_with_layout(
                    egui::vec2(mid_w, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(mid_w);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(10.0, 4.0);
                            let name = if item.app_label.trim().is_empty() {
                                "(未知应用)".to_string()
                            } else {
                                item.app_label.clone()
                            };
                            ui.label(bold_size(name, 17.0).color(TEXT_PRIMARY));
                            let (rfg, rbg) = risk_colors(item.uninstall_risk);
                            chip(ui, item.risk_display(), rfg, rbg, Color32::TRANSPARENT);
                            ui.label(
                                RichText::new(format!("状态：{}", item.status_display()))
                                    .size(12.0)
                                    .color(TEXT_SECONDARY),
                            );
                        });
                        ui.add_space(3.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&item.package_name).size(12.5).color(TEXT_SECONDARY),
                            )
                            .wrap(),
                        );
                        if !item.description.is_empty() {
                            ui.add_space(6.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&item.description).size(12.0).color(TEXT_PRIMARY),
                                )
                                .wrap(),
                            );
                        }
                        ui.add_space(6.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("版本：{}", item.version_name))
                                    .size(11.5)
                                    .color(TEXT_SECONDARY),
                            )
                            .wrap(),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("APK：{}", item.source_apk_path))
                                    .size(11.5)
                                    .color(TEXT_SECONDARY),
                            )
                            .wrap(),
                        );
                        match item.package_type {
                            PackageType::ThirdParty => {
                                ui.add_space(6.0);
                                ui.add(
                                    egui::Label::new(
                                        bold_size("第三方应用：卸载后需要原 APK 才能还原安装。", 12.0)
                                            .color(ACCENT),
                                    )
                                    .wrap(),
                                );
                            }
                            PackageType::SystemNormal => {
                                ui.add_space(6.0);
                                ui.add(
                                    egui::Label::new(
                                        bold_size("荣耀系统可停用包：仅停用，数据保留，可随时一键还原。", 12.0)
                                            .color(SAFE),
                                    )
                                    .wrap(),
                                );
                            }
                            PackageType::SystemCritical => {
                                ui.add_space(6.0);
                                ui.add(
                                    egui::Label::new(
                                        bold_size(
                                            "核心系统包：禁用可能导致相机、桌面、通话、指纹等异常，禁止操作！",
                                            12.5,
                                        )
                                        .color(DANGER),
                                    )
                                    .wrap(),
                                );
                            }
                        }
                    },
                );

                // History column
                egui::Frame::new()
                    .fill(INPUT_BG)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .corner_radius(8)
                    .inner_margin(egui::Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                        ui.set_width((hist_outer - 26.0).max(120.0));
                        ui.label(bold_size("操作历史（本次会话）", 12.5).color(TEXT_PRIMARY));
                        ui.add_space(4.0);
                        if item.history.is_empty() {
                            ui.label(
                                RichText::new("暂无操作记录").size(11.5).color(TEXT_SECONDARY),
                            );
                        } else {
                            egui::ScrollArea::vertical()
                                .id_salt("detail_history_scroll")
                                .max_height(92.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for line in &item.history {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(line).size(11.5).color(TEXT_SECONDARY),
                                            )
                                            .wrap(),
                                        );
                                        ui.add_space(2.0);
                                    }
                                });
                        }
                        });
                    });
            });
        });
}
