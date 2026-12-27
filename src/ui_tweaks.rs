//! "动画调节" (ui_tweaks) and "功能" (ui_features) tabs.

use crate::app::*;
use crate::services::tweaks_data::{ANIM_CHOICES, ICON_DEFS, QUICK_DEFS};
use crate::theme::*;
use crate::widgets::*;
use eframe::egui::{self, Align, Color32, Layout, RichText, Stroke, Ui};

const FOOTER_NOTE: &str = "以上修改通过 adb shell settings 命令写入系统设置，部分项目荣耀 MagicOS 可能接管或限制；写入前均弹确认框，写入后立即回读验证。所有修改重启手机后仍保留，可通过对应『还原』或系统设置恢复。";

const HINT_ANIM: &str = "（修改立即生效，无需重启）";
const HINT_TIMEOUT: &str =
    "屏幕自动熄灭前的等待时长；默认 5 分钟，可设置 5 ~ 600 分钟（通过 adb 修改 system.screen_off_timeout）";
const HINT_REFRESH: &str = "设置系统动态刷新率上下限；方案：90/120 智能均衡 · 60/60 锁定省电 · 120/120 全程流畅。荣耀部分机型由 MagicOS 接管，写入可能被忽略";
const HINT_LOCK: &str = "真机实测的档位方案：写荣耀档位键 secure/hw_screen_freq（60→0 / 90→3 / 120→1，档位机制直接接管硬件显示模式并覆盖 AOSP 投票）+ AOSP min/peak=所选档位 双保险。写入后需锁屏再点亮一次生效";
const HINT_STATUS_BAR: &str = "勾选 = 显示图标；取消勾选 = 隐藏。图标隐藏写入系统 icon_blacklist，支持时立即生效；部分厂商 ROM 可能不响应";
const HINT_QUICK: &str = "勾选即请求开启，取消即请求关闭（每次弹确认）";

#[derive(Default)]
struct TweakActions {
    anim: bool,
    timeout: bool,
    refresh: bool,
    lock: bool,
    restore_smart: bool,
    status_apply: bool,
    status_restore: bool,
    quick: Option<usize>,
}

// ───────────────────────── shared widgets ─────────────────────────

/// Card container matching WPF `GlassCardBrush` + 12px radius + 16/12 padding.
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

/// Card title row: emoji glyph + bold title + optional secondary hint.
fn card_title(ui: &mut Ui, glyph: &str, title: &str, hint: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(RichText::new(glyph).size(15.0));
        ui.label(bold_size(title, 14.5).color(TEXT_PRIMARY));
        if !hint.is_empty() {
            ui.add_space(2.0);
            ui.add(
                egui::Label::new(RichText::new(hint).size(11.5).color(TEXT_SECONDARY))
                    .wrap()
                    .extend(),
            );
        }
    });
    ui.add_space(4.0);
}

/// Thin separator for rows inside a card.
fn row_sep(ui: &mut Ui) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, BORDER);
}

/// Colored status badge (green ✓ = success, red = failure).
fn status_badge(ui: &mut Ui, style: (Color32, Color32, Color32), text: &str) {
    if text.trim().is_empty() {
        return;
    }
    let (fg, bg, border) = style;
    ui.add_space(6.0);
    egui::Frame::new()
        .fill(bg)
        .stroke(if border == Color32::TRANSPARENT {
            Stroke::NONE
        } else {
            Stroke::new(1.0_f32, border)
        })
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(9, 5))
        .show(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(text).size(12.0).color(fg)).wrap());
        });
}

fn small_text(ui: &mut Ui, text: &str, size: f32, color: Color32) {
    ui.add(egui::Label::new(RichText::new(text).size(size).color(color)).wrap());
}

/// Device info bar shared by both tabs.
fn tweak_info_bar(app: &mut App, ui: &mut Ui) {
    let mut read = false;
    {
        let tw = &app.tweaks;
        egui::Frame::new()
            .fill(Color32::from_rgb(0xF8, 0xFB, 0xFF))
            .stroke(Stroke::new(1.0_f32, BORDER))
            .corner_radius(12)
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let st = BtnStyle::accent().with_height(32.0).with_pad(14.0);
                    if button(ui, "读取设备信息", !tw.reading, &st).clicked() {
                        read = true;
                    }
                    if tw.reading {
                        ui.add(egui::Spinner::new().size(15.0).color(ACCENT));
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        small_text(ui, &tw.aosp_version, 12.5, TEXT_PRIMARY);
                        if !tw.build_info.is_empty() {
                            small_text(ui, &tw.build_info, 11.0, TEXT_SECONDARY);
                        }
                    });
                });
            });
    }
    if read {
        app.tweak_read_all();
    }
}

/// Condense the raw `dumpsys display | grep ...` output into a single line.
fn compact_refresh(raw: &str) -> String {
    let mut picked: Vec<String> = Vec::new();
    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if t.contains("refreshRate") || t.contains("mActiveModeId") || t.contains("fps") {
            picked.push(t.to_string());
            if picked.len() >= 2 {
                break;
            }
        }
    }
    if picked.is_empty() {
        if let Some(first) = raw.lines().map(|l| l.trim()).find(|l| !l.is_empty()) {
            picked.push(first.to_string());
        }
    }
    let mut s = picked.join("   ");
    if s.chars().count() > 160 {
        s = s.chars().take(160).collect::<String>() + "…";
    }
    s
}

impl App {
    // ───────────────────────── 动画调节 tab ─────────────────────────

    pub fn ui_tweaks(&mut self, ui: &mut Ui) {
        tweak_info_bar(self, ui);
        ui.add_space(10.0);
        let mut act = TweakActions::default();
        egui::ScrollArea::vertical()
            .id_salt("tweaks_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.draw_anim_card(ui, &mut act);
                small_text(ui, FOOTER_NOTE, 11.5, TEXT_SECONDARY);
                ui.add_space(10.0);
            });
        if act.anim {
            self.apply_animations();
        }
    }

    fn draw_anim_card(&mut self, ui: &mut Ui, act: &mut TweakActions) {
        let status = self.tweaks.anim_status.clone();
        let style = self.status_style(&status);
        let tweaks = &mut self.tweaks;
        let accent = BtnStyle::accent().with_height(30.0).with_pad(14.0);
        card(ui, |ui| {
            card_title(ui, "🎬", "动画缩放调节", HINT_ANIM);
            for (i, a) in tweaks.anims.iter_mut().enumerate() {
                let avail = ui.available_width();
                let left_w = (avail - 260.0).max(140.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.allocate_ui_with_layout(
                        egui::vec2(left_w, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(left_w);
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(bold_size(a.name, 13.0).color(TEXT_PRIMARY));
                            small_text(ui, a.desc, 11.5, TEXT_SECONDARY);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                ui.label(RichText::new(a.suggestion).size(11.0).color(WARN));
                                if !a.system_value.is_empty() {
                                    ui.label(
                                        RichText::new(format!("当前系统值：{}", a.system_value))
                                            .size(11.0)
                                            .color(TEXT_SECONDARY),
                                    );
                                }
                            });
                        },
                    );

                    // Preset dropdown
                    let sel_label = ANIM_CHOICES
                        .iter()
                        .find(|(_, v)| *v == a.selected)
                        .map(|(l, _)| *l)
                        .unwrap_or(a.selected.as_str());
                    egui::ComboBox::from_id_salt(("anim_sel", i))
                        .selected_text(RichText::new(sel_label).size(13.0))
                        .width(130.0)
                        .show_ui(ui, |ui| {
                            for (label, value) in ANIM_CHOICES.iter() {
                                if ui.selectable_label(a.selected == *value, *label).clicked() {
                                    a.selected = value.to_string();
                                }
                            }
                        });

                    // Custom multiplier (takes priority when non-empty)
                    text_input(ui, ("anim_custom", i), &mut a.custom, "", 72.0).on_hover_text(
                        "自定义倍数：直接输入数字（如 0.7），应用时优先于左侧下拉框",
                    );
                    ui.label(RichText::new("x").size(11.5).color(TEXT_SECONDARY));
                });
                row_sep(ui);
                ui.add_space(4.0);
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if button(ui, "应用动画设置", true, &accent).clicked() {
                    act.anim = true;
                }
            });
            status_badge(ui, style, &status);
        });
    }

    // ───────────────────────── 功能 tab ─────────────────────────

    pub fn ui_features(&mut self, ui: &mut Ui) {
        tweak_info_bar(self, ui);
        ui.add_space(10.0);
        let mut act = TweakActions::default();
        egui::ScrollArea::vertical()
            .id_salt("features_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.draw_display_card(ui, &mut act);
                self.draw_status_bar_card(ui, &mut act);
                self.draw_quick_card(ui, &mut act);
                ui.add_space(2.0);
                small_text(ui, FOOTER_NOTE, 11.5, TEXT_SECONDARY);
                ui.add_space(10.0);
            });
        if act.timeout {
            self.apply_timeout();
        }
        if act.refresh {
            self.apply_refresh_range();
        }
        if act.lock {
            self.lock_selected_hz();
        }
        if act.restore_smart {
            self.restore_smart_refresh();
        }
        if act.status_apply {
            self.apply_status_bar();
        }
        if act.status_restore {
            self.restore_status_bar();
        }
        if let Some(i) = act.quick {
            self.request_quick_toggle(i);
        }
    }

    fn draw_display_card(&mut self, ui: &mut Ui, act: &mut TweakActions) {
        let timeout_status = self.tweaks.timeout_status.clone();
        let refresh_status = self.tweaks.refresh_status.clone();
        let lock_status = self.tweaks.lock_status.clone();
        let restore_status = self.tweaks.restore_status.clone();
        let st_timeout = self.status_style(&timeout_status);
        let st_refresh = self.status_style(&refresh_status);
        let st_lock = self.status_style(&lock_status);
        let st_restore = self.status_style(&restore_status);
        let tweaks = &mut self.tweaks;
        let accent = BtnStyle::accent().with_height(30.0).with_pad(12.0);
        let ghost = BtnStyle::ghost().with_height(30.0).with_pad(12.0);

        card(ui, |ui| {
            card_title(ui, "🖥", "屏幕与显示", &tweaks.resolution);
            let refresh_info = compact_refresh(&tweaks.current_refresh);
            if !refresh_info.is_empty() {
                small_text(ui, &format!("当前刷新率：{refresh_info}"), 11.0, TEXT_SECONDARY);
                ui.add_space(2.0);
            }
            ui.add_space(4.0);

            // ── Screen-off timeout ──
            ui.label(bold_size("亮屏时间（分钟）", 13.0).color(TEXT_PRIMARY));
            ui.add_space(2.0);
            small_text(ui, HINT_TIMEOUT, 11.5, TEXT_SECONDARY);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                text_input(ui, "tweak_timeout", &mut tweaks.timeout_text, "5", 80.0);
                if button(ui, "应用亮屏时间", true, &accent).clicked() {
                    act.timeout = true;
                }
            });
            status_badge(ui, st_timeout, &timeout_status);
            ui.add_space(6.0);
            row_sep(ui);
            ui.add_space(6.0);

            // ── Refresh rate range ──
            ui.label(bold_size("屏幕刷新率范围（Hz）", 13.0).color(TEXT_PRIMARY));
            ui.add_space(2.0);
            small_text(ui, HINT_REFRESH, 11.5, TEXT_SECONDARY);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                text_input(ui, "tweak_refresh_min", &mut tweaks.refresh_min, "90", 70.0);
                ui.label(RichText::new("~").size(13.0).color(TEXT_SECONDARY));
                text_input(ui, "tweak_refresh_max", &mut tweaks.refresh_max, "120", 70.0);
                ui.add_space(2.0);
                if button(ui, "应用刷新率", true, &accent).clicked() {
                    act.refresh = true;
                }
            });
            status_badge(ui, st_refresh, &refresh_status);
            ui.add_space(6.0);
            row_sep(ui);
            ui.add_space(6.0);

            // ── Global lock (60 / 90 / 120) ──
            ui.label(bold_size("全局锁定自定义 Hz（60 / 90 / 120 三档）", 13.0).color(TEXT_PRIMARY));
            ui.add_space(2.0);
            small_text(ui, HINT_LOCK, 11.5, TEXT_SECONDARY);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let hz_now = tweaks.lock_hz.clone();
                let sel_label = match hz_now.as_str() {
                    "60" => "60（省电）",
                    "90" => "90（均衡）",
                    "120" => "120（流畅）",
                    other => other,
                };
                egui::ComboBox::from_id_salt("tweak_lock_hz")
                    .selected_text(RichText::new(sel_label).size(13.0))
                    .width(130.0)
                    .show_ui(ui, |ui| {
                        for (label, value) in
                            [("60（省电）", "60"), ("90（均衡）", "90"), ("120（流畅）", "120")]
                        {
                            if ui
                                .selectable_label(tweaks.lock_hz == value, label)
                                .clicked()
                            {
                                tweaks.lock_hz = value.to_string();
                            }
                        }
                    });
                let btn_label = format!("锁定全局 {}Hz", tweaks.lock_hz);
                if button(ui, &btn_label, true, &accent).clicked() {
                    act.lock = true;
                }
                if button(ui, "恢复智能调度", true, &ghost).clicked() {
                    act.restore_smart = true;
                }
            });
            status_badge(ui, st_lock, &lock_status);
            status_badge(ui, st_restore, &restore_status);
        });
    }

    fn draw_status_bar_card(&mut self, ui: &mut Ui, act: &mut TweakActions) {
        let status = self.tweaks.status_bar_status.clone();
        let style = self.status_style(&status);
        let tweaks = &mut self.tweaks;
        let accent = BtnStyle::accent().with_height(30.0).with_pad(14.0);
        let ghost = BtnStyle::ghost().with_height(30.0).with_pad(14.0);
        card(ui, |ui| {
            card_title(ui, "📊", "状态栏图标精简", HINT_STATUS_BAR);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 2.0);
                for (i, t) in tweaks.icons.iter_mut().enumerate() {
                    let def = &ICON_DEFS[i];
                    let tip = if !def.token.is_empty() {
                        format!("通过系统 icon_blacklist 的「{}」词条控制", def.token)
                    } else if let Some((space, key)) = def.keys.first() {
                        format!("通过厂商设置键 {space}/{key} 控制")
                    } else {
                        def.name.to_string()
                    };
                    ui.allocate_ui_with_layout(
                        egui::vec2(190.0, 26.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            let mut on = t.checked;
                            if checkbox(ui, &mut on, def.name, true)
                                .on_hover_text(tip)
                                .changed()
                            {
                                t.checked = on;
                            }
                        },
                    );
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if button(ui, "执行（应用勾选）", true, &accent).clicked() {
                    act.status_apply = true;
                }
                if button(ui, "还原（默认显示）", true, &ghost).clicked() {
                    act.status_restore = true;
                }
            });
            status_badge(ui, style, &status);
        });
    }

    fn draw_quick_card(&mut self, ui: &mut Ui, act: &mut TweakActions) {
        let status = self.tweaks.quick_status.clone();
        let style = self.status_style(&status);
        let tweaks = &mut self.tweaks;
        card(ui, |ui| {
            card_title(ui, "⚡", "开发者快捷开关", HINT_QUICK);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 2.0);
                for (i, t) in tweaks.quick.iter_mut().enumerate() {
                    let def = &QUICK_DEFS[i];
                    ui.allocate_ui_with_layout(
                        egui::vec2(280.0, 26.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            let mut on = t.checked;
                            let resp = checkbox(ui, &mut on, def.name, true).on_hover_text(def.desc);
                            if resp.changed() {
                                if def.read_only {
                                    // Read-only debug switch: bounce back and only show the hint.
                                    t.checked = t.committed;
                                } else {
                                    t.checked = on;
                                }
                                if act.quick.is_none() {
                                    act.quick = Some(i);
                                }
                            }
                        },
                    );
                }
            });
            status_badge(ui, style, &status);
        });
    }
}
