//! "快速工具箱" tab: batch action bar + responsive grid of category cards.

use crate::app::*;
use crate::models::*;
use crate::services::toolbox_data::{ToolboxCategory, ToolboxEntry, CATEGORIES};
use crate::theme::*;
use crate::widgets::*;
use eframe::egui::{
    self, Color32, CursorIcon, FontFamily, FontId, Rect, Sense, Stroke, Ui,
};

enum RowMode {
    Action(&'static str),
    Restore,
    Forbidden,
    Plain,
}

const ROW_H: f32 = 48.0;

impl App {
    pub fn ui_toolbox(&mut self, ui: &mut Ui) {
        // ── Top batch bar (soft red glass) ──
        let mut preset = false;
        let mut restore = false;
        egui::Frame::new()
            .fill(Color32::from_rgb(0xFF, 0xF6, 0xF5))
            .stroke(Stroke::new(1.0_f32, BORDER_STRONG))
            .corner_radius(12)
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(10.0, 6.0);
                    ui.label(bold_size("⚡ 批量操作（每个包都会双重确认防误触）", 13.0).color(DANGER));
                    ui.add_space(4.0);
                    if button(
                        ui,
                        "一键停用冗余服务",
                        true,
                        &BtnStyle::danger().with_height(31.0).with_pad(14.0),
                    )
                    .clicked()
                    {
                        preset = true;
                    }
                    if button(
                        ui,
                        "还原本会话所有停用",
                        true,
                        &BtnStyle::ghost().with_height(31.0).with_pad(14.0),
                    )
                    .clicked()
                    {
                        restore = true;
                    }
                });
            });
        if preset {
            self.start_safe_preset();
        }
        if restore {
            self.start_restore_all();
        }
        ui.add_space(10.0);

        // ── Cards grid ──
        egui::ScrollArea::vertical()
            .id_salt("toolbox_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let avail = ui.available_width();
                let gap = 10.0;
                let cols = (((avail + gap) / (330.0 + gap)).floor() as usize).clamp(1, 6);
                let card_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32)
                    .floor()
                    .max(220.0);
                let total = CATEGORIES.len();
                let rows = (total + cols - 1) / cols;
                for r in 0..rows {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(gap, 0.0);
                        for c in 0..cols {
                            let i = r * cols + c;
                            if i >= total {
                                break;
                            }
                            self.draw_toolbox_card(ui, &CATEGORIES[i], card_w);
                        }
                    });
                    ui.add_space(gap);
                }
            });
    }

    fn draw_toolbox_card(&mut self, ui: &mut Ui, cat: &'static ToolboxCategory, w: f32) {
        let header_color = Color32::from_rgb(cat.color.0, cat.color.1, cat.color.2);
        let mut action: Option<&'static ToolboxEntry> = None;
        {
            let app: &App = &*self;
            let loaded = app.loaded;
            egui::Frame::new()
                .fill(CARD)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(12)
                .show(ui, |ui| {
                    // `Frame::show` inherits the parent layout (left-to-right in
                    // the card grid), so switch to a vertical stack first.
                    ui.vertical(|ui| {
                    ui.set_width(w);
                    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);

                    // Coloured header with rounded top corners
                    let (hrect, _) = ui.allocate_exact_size(egui::vec2(w, 34.0), Sense::hover());
                    {
                        let p = ui.painter();
                        p.rect_filled(
                            Rect::from_min_size(hrect.min, egui::vec2(w, 34.0)),
                            egui::CornerRadius { nw: 11, ne: 11, sw: 0, se: 0 },
                            header_color,
                        );
                        let g = p.layout_no_wrap(
                            cat.name.to_owned(),
                            FontId::new(13.5, bold_family()),
                            Color32::WHITE,
                        );
                        p.galley(
                            egui::pos2(
                                hrect.center().x - g.size().x / 2.0,
                                hrect.center().y - g.size().y / 2.0,
                            ),
                            g,
                            Color32::WHITE,
                        );
                    }

                    // Item rows
                    for item in cat.items {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(w, ROW_H), Sense::hover());
                        let hovered = ui.rect_contains_pointer(r);
                        if hovered {
                            ui.painter().rect_filled(r, 0.0, ROW_HOVER);
                        }
                        ui.painter().line_segment(
                            [
                                egui::pos2(r.left() + 10.0, r.bottom() - 0.5),
                                egui::pos2(r.right() - 10.0, r.bottom() - 0.5),
                            ],
                            Stroke::new(1.0_f32, BORDER),
                        );

                        let (status_text, status_color, mode) = if !loaded {
                            ("未加载".to_string(), TEXT_MUTED, RowMode::Plain)
                        } else if let Some(b) = app.bind_toolbox_item(item) {
                            if !b.can_uninstall {
                                ("禁止操作".to_string(), DANGER, RowMode::Forbidden)
                            } else {
                                match b.status {
                                    PackageStatus::Enabled => {
                                        let label = if b.package_type == PackageType::ThirdParty {
                                            "卸载"
                                        } else {
                                            "停用"
                                        };
                                        (b.status_display().to_string(), TEXT_SECONDARY, RowMode::Action(label))
                                    }
                                    PackageStatus::Disabled => {
                                        (b.status_display().to_string(), WARN, RowMode::Restore)
                                    }
                                    PackageStatus::Uninstalled => {
                                        (b.status_display().to_string(), DANGER, RowMode::Plain)
                                    }
                                }
                            }
                        } else {
                            ("未安装".to_string(), TEXT_MUTED, RowMode::Plain)
                        };

                        let pad = 10.0;
                        let btn_w = 54.0;
                        let btn_h = 25.0;
                        let text_w = (w - pad * 2.0 - btn_w - 6.0).max(40.0);
                        {
                            let p = ui.painter();
                            let ng = ellipsis_galley(
                                p,
                                item.name,
                                FontId::new(13.0, bold_family()),
                                TEXT_PRIMARY,
                                text_w,
                            );
                            p.galley(egui::pos2(r.left() + pad, r.top() + 6.0), ng, TEXT_PRIMARY);
                            let sg = ellipsis_galley(
                                p,
                                &status_text,
                                FontId::new(11.0, FontFamily::Proportional),
                                status_color,
                                text_w,
                            );
                            p.galley(
                                egui::pos2(r.left() + pad, r.bottom() - 7.0 - sg.size().y),
                                sg,
                                status_color,
                            );
                        }

                        let right = r.right() - pad;
                        match mode {
                            RowMode::Action(label) => {
                                let btn_rect = Rect::from_min_size(
                                    egui::pos2(right - btn_w, r.center().y - btn_h / 2.0),
                                    egui::vec2(btn_w, btn_h),
                                );
                                let resp = ui
                                    .interact(
                                        btn_rect,
                                        ui.id().with(("tb_act", cat.name, item.name)),
                                        Sense::click(),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand);
                                let st = BtnStyle {
                                    height: btn_h,
                                    font_size: 12.0,
                                    pad_x: 10.0,
                                    radius: 6,
                                    ..BtnStyle::accent()
                                };
                                paint_button(
                                    ui.painter(),
                                    btn_rect,
                                    label,
                                    true,
                                    &st,
                                    resp.hovered(),
                                    resp.is_pointer_button_down_on(),
                                );
                                if resp.clicked() {
                                    action = Some(item);
                                }
                            }
                            RowMode::Restore => {
                                let btn_rect = Rect::from_min_size(
                                    egui::pos2(right - btn_w, r.center().y - btn_h / 2.0),
                                    egui::vec2(btn_w, btn_h),
                                );
                                let resp = ui
                                    .interact(
                                        btn_rect,
                                        ui.id().with(("tb_act", cat.name, item.name)),
                                        Sense::click(),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand);
                                let st = BtnStyle {
                                    height: btn_h,
                                    font_size: 12.0,
                                    pad_x: 10.0,
                                    radius: 6,
                                    ..BtnStyle::ghost()
                                };
                                paint_button(
                                    ui.painter(),
                                    btn_rect,
                                    "还原",
                                    true,
                                    &st,
                                    resp.hovered(),
                                    resp.is_pointer_button_down_on(),
                                );
                                if resp.clicked() {
                                    action = Some(item);
                                }
                            }
                            RowMode::Forbidden => {
                                let p = ui.painter();
                                let g = p.layout_no_wrap(
                                    "禁止操作".to_owned(),
                                    FontId::new(11.0, FontFamily::Proportional),
                                    DANGER,
                                );
                                let pos = egui::pos2(
                                    right - g.size().x,
                                    r.center().y - g.size().y / 2.0,
                                );
                                let tip_rect = Rect::from_min_size(
                                    egui::pos2(pos.x - 4.0, r.top()),
                                    egui::vec2(g.size().x + 8.0, r.height()),
                                );
                                p.galley(pos, g, DANGER);
                                let _ = ui
                                    .interact(
                                        tip_rect,
                                        ui.id().with(("tb_forbid", cat.name, item.name)),
                                        Sense::hover(),
                                    )
                                    .on_hover_text("该组件为系统核心，禁用会导致设备异常");
                            }
                            RowMode::Plain => {
                                // Uninstalled / 未加载 / 未安装: no button on the right.
                                let _ = &status_text;
                            }
                        }
                    }
                    ui.add_space(6.0);
                    });
                });
        }
        if let Some(item) = action {
            self.toolbox_action(item);
        }
    }
}
