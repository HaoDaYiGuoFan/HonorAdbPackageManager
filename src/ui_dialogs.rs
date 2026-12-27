//! Modal dialogs and the log window. Only one dialog is drawn at a time; the
//! order in `render_dialogs` reflects the stacking priority (topmost first).

use crate::app::*;
use crate::models::*;
use crate::theme::*;
use crate::widgets::{self, *};
use eframe::egui::{
    self, Align, Align2, Color32, FontFamily, FontId, Layout, RichText, Sense, Stroke, StrokeKind, Ui,
};

pub fn render_dialogs(app: &mut App, ctx: &egui::Context) {
    let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let enter = ctx.input(|i| i.key_pressed(egui::Key::Enter));
    if app.msg.is_some() {
        msg_dialog(app, ctx, esc, enter);
    } else if app.confirm.is_some() {
        confirm_dialog(app, ctx, esc, enter);
    } else if app.risk.is_some() {
        risk_dialog(app, ctx, esc, enter);
    } else if app.input.is_some() {
        input_dialog(app, ctx, esc, enter);
    } else if app.pairing.is_some() {
        pairing_dialog(app, ctx, esc, enter);
    } else if app.device_chooser.is_some() {
        chooser_dialog(app, ctx, esc, enter);
    } else if app.show_log {
        log_window(app, ctx, esc);
    } else if app.detail.is_some() {
        detail_dialog(app, ctx, esc);
    }
}

// ───────────────────────── shared pieces ─────────────────────────

/// Rounded soft-blue explanation block (original `WindowBackBrush`).
fn note_block(ui: &mut Ui, text: &str, fill: Color32, border: Color32) {
    egui::Frame::new()
        .fill(fill)
        .stroke(if border == Color32::TRANSPARENT {
            Stroke::NONE
        } else {
            Stroke::new(1.0_f32, border)
        })
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(text).size(12.5).color(TEXT_PRIMARY)).wrap());
        });
}

/// Tinted warning banner: glyph + bold title.
fn banner(ui: &mut Ui, glyph: &str, title: &str, fg: Color32, bg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(RichText::new(glyph).size(16.0).color(fg));
                ui.label(bold_size(title, 13.5).color(fg));
            });
        });
}

/// Message banner with a colored circle icon (matches `AppMessageDialog`).
fn icon_banner(ui: &mut Ui, glyph: &str, title: &str, fg: Color32, bg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let (rect, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), Sense::hover());
                let p = ui.painter();
                p.circle_filled(rect.center(), 11.0, fg);
                p.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    glyph,
                    FontId::new(13.0, FontFamily::Proportional),
                    Color32::WHITE,
                );
                ui.label(bold_size(title, 14.5).color(fg));
            });
        });
}

/// Right-aligned row of buttons: first added = rightmost.
fn buttons_right(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        add(ui);
    });
}

// ───────────────────────── message dialog ─────────────────────────

fn msg_dialog(app: &mut App, ctx: &egui::Context, esc: bool, enter: bool) {
    let Some(m) = app.msg.as_ref() else { return };
    let (solid, light, glyph) = match m.kind {
        MsgKind::Success => (SAFE, SAFE_LIGHT, "✓"),
        MsgKind::Warn => (WARN, WARN_LIGHT, "!"),
        MsgKind::Error => (DANGER, DANGER_LIGHT, "✕"),
        MsgKind::Info => (ACCENT, INFO_LIGHT, "i"),
    };
    let title = m.title.clone();
    let text = m.text.clone();
    let kind = m.kind;
    let wireless_retry = m.wireless_retry;
    let mut ok = false;
    let mut retry = false;
    let (_, backdrop_clicked) = widgets::modal_layer_with_backdrop(ctx, "dlg_msg", 520.0, |ui| {
        icon_banner(ui, glyph, &title, solid, light);
        ui.add_space(12.0);
        note_block(ui, &text, SOFT_PANEL, Color32::TRANSPARENT);
        ui.add_space(16.0);
        buttons_right(ui, |ui| {
            let st = if kind == MsgKind::Error {
                BtnStyle::danger().with_min_width(96.0)
            } else {
                BtnStyle::accent().with_min_width(96.0).with_bold()
            };
            if button(ui, "确定", true, &st).clicked() {
                ok = true;
            }
            if wireless_retry
                && button(ui, "重新输入地址", true, &BtnStyle::ghost().with_min_width(110.0)).clicked()
            {
                retry = true;
            }
        });
    });
    if retry {
        app.msg = None;
        app.open_wireless_input();
    } else if ok || esc || enter || backdrop_clicked {
        app.msg = None;
    }
}

// ───────────────────────── confirm (Yes/No) dialog ─────────────────────────

fn confirm_dialog(app: &mut App, ctx: &egui::Context, esc: bool, enter: bool) {
    let Some(c) = app.confirm.as_ref() else { return };
    let title = c.title.clone();
    let text = c.text.clone();
    let yes_label = c.yes_label.clone();
    let no_label = c.no_label.clone();
    let danger = c.danger;
    let mut yes = false;
    let mut no = false;
    widgets::modal_layer(ctx, "dlg_confirm", 520.0, |ui| {
        if danger {
            banner(ui, "⚠", &title, DANGER, DANGER_LIGHT);
        } else {
            icon_banner(ui, "?", &title, ACCENT, INFO_LIGHT);
        }
        ui.add_space(12.0);
        note_block(ui, &text, SOFT_PANEL, Color32::TRANSPARENT);
        ui.add_space(16.0);
        buttons_right(ui, |ui| {
            let yes_st = if danger {
                BtnStyle::danger().with_min_width(92.0)
            } else {
                BtnStyle::accent().with_min_width(92.0).with_bold()
            };
            if button(ui, &yes_label, true, &yes_st).clicked() {
                yes = true;
            }
            if button(ui, &no_label, true, &BtnStyle::ghost().with_min_width(92.0)).clicked() {
                no = true;
            }
        });
    });
    if yes || (enter && !no) {
        app.confirm_yes();
    } else if no || esc {
        app.confirm_no();
    }
}

// ───────────────────────── risk-confirm dialog ─────────────────────────

fn risk_dialog(app: &mut App, ctx: &egui::Context, esc: bool, enter: bool) {
    let Some(rc) = app.risk.as_mut() else { return };
    let item = app.packages.iter().find(|p| p.package_name == rc.package).cloned();
    let pkg = rc.package.clone();
    let body = rc.text.clone();
    let (app_name, version, risk_display, is_unknown, high) = match &item {
        Some(it) => (
            if it.app_label.is_empty() { "(未知应用)".to_string() } else { it.app_label.clone() },
            it.version_name.clone(),
            it.risk_display().to_string(),
            it.is_unknown,
            it.is_unknown || it.uninstall_risk == RiskLevel::High,
        ),
        None => (pkg.clone(), String::new(), "—".to_string(), false, false),
    };
    let risk_title = if high {
        "高危操作 - 请务必确认"
    } else {
        "高风险操作确认"
    };
    let mut confirmed = false;
    let mut cancelled = false;
    let was_checked = {
        let checked = &mut rc.checked;
        widgets::modal_layer(ctx, "dlg_risk", 520.0, |ui| {
            banner(ui, "⚠", risk_title, DANGER, DANGER_LIGHT);
            ui.add_space(14.0);
            ui.label(bold_size(&app_name, 15.0).color(TEXT_PRIMARY));
            ui.add_space(2.0);
            ui.label(RichText::new(format!("{pkg}    v{version}")).size(12.0).color(TEXT_SECONDARY));
            ui.add_space(2.0);
            let risk_line = format!(
                "风险等级：{risk_display}{}",
                if is_unknown { "（未知应用，风险未评估）" } else { "" }
            );
            ui.label(RichText::new(risk_line).size(12.0).color(WARN));
            ui.add_space(12.0);
            note_block(ui, &body, SOFT_PANEL, Color32::TRANSPARENT);
            ui.add_space(14.0);
            checkbox(ui, checked, "我已知晓风险，确认执行", true);
            ui.add_space(16.0);
            let can_confirm = *checked;
            buttons_right(ui, |ui| {
                if button(ui, "确认执行", can_confirm, &BtnStyle::danger().with_min_width(110.0)).clicked() {
                    confirmed = true;
                }
                if button(ui, "取消", true, &BtnStyle::ghost().with_min_width(86.0)).clicked() {
                    cancelled = true;
                }
            });
        });
        *checked
    };
    if confirmed || (enter && was_checked) {
        app.risk_confirm_yes();
    } else if cancelled || esc {
        app.risk_confirm_no();
    }
}

// ───────────────────────── single-line input dialog ─────────────────────────

fn input_dialog(app: &mut App, ctx: &egui::Context, esc: bool, enter: bool) {
    let (submit, cancel) = {
        let Some(inp) = app.input.as_mut() else { return };
        let mut submit = false;
        let mut cancel = false;
        let title = inp.title.clone();
        let prompt = inp.prompt.clone();
        widgets::modal_layer(ctx, "dlg_input", 460.0, |ui| {
            ui.label(bold_size(&title, 16.0).color(TEXT_PRIMARY));
            ui.add_space(6.0);
            ui.add(egui::Label::new(RichText::new(&prompt).size(12.5).color(TEXT_SECONDARY)).wrap());
            ui.add_space(12.0);
            let id = widgets::text_input_id("input_dialog_value");
            let w = ui.available_width();
            let resp = widgets::text_input(ui, "input_dialog_value", &mut inp.value, "", w);
            if !ctx.memory(|m| m.has_focus(id)) {
                resp.request_focus();
            }
            ui.add_space(16.0);
            buttons_right(ui, |ui| {
                if button(ui, "确定", true, &BtnStyle::accent().with_min_width(88.0).with_bold()).clicked() {
                    submit = true;
                }
                if button(ui, "取消", true, &BtnStyle::ghost().with_min_width(88.0)).clicked() {
                    cancel = true;
                }
            });
        });
        (submit, cancel)
    };
    if submit || (enter && !cancel) {
        app.input_submit();
    } else if cancel || esc {
        app.input = None;
    }
}

// ───────────────────────── wireless pairing dialog ─────────────────────────

fn pairing_dialog(app: &mut App, ctx: &egui::Context, esc: bool, enter: bool) {
    let (submit, cancel) = {
        let Some(p) = app.pairing.as_mut() else { return };
        let mut submit = false;
        let mut cancel = false;
        let error = p.error.clone();
        widgets::modal_layer(ctx, "dlg_pairing", 480.0, |ui| {
            let mut x_close = false;
            if dialog_header(ui, "无线 ADB 配对", Some(&mut x_close)) {
                cancel = true;
            }
            ui.add(egui::Label::new(RichText::new("与手机配对（首次使用只需一次）").size(13.5).color(TEXT_PRIMARY)).wrap());
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    RichText::new("手机端打开：设置 → 开发人员选项 → 无线调试 → 『使用配对码配对设备』，保持弹窗停留，把弹窗显示的 IP:端口 与 6 位配对码填到下面。注意配对端口与连接端口（37453 这类）不同，且每次打开弹窗都会变化。")
                        .size(12.0)
                        .color(TEXT_SECONDARY),
                )
                .wrap(),
            );
            ui.add_space(12.0);
            ui.label(RichText::new("配对地址（手机弹窗显示的 IP:端口）").size(12.0).color(TEXT_SECONDARY));
            ui.add_space(4.0);
            let addr_id = widgets::text_input_id("pair_addr");
            let w = ui.available_width();
            let addr_resp = widgets::text_input(ui, "pair_addr", &mut p.pair_addr, "192.168.x.x:41253", w);
            ui.add_space(8.0);
            ui.label(RichText::new("6 位配对码").size(12.0).color(TEXT_SECONDARY));
            ui.add_space(4.0);
            p.code.retain(|c| c.is_ascii_alphanumeric());
            p.code.make_ascii_uppercase();
            if p.code.len() > 6 {
                p.code.truncate(6);
            }
            let code_id = widgets::text_input_id("pair_code");
            let code_resp = widgets::text_input(ui, "pair_code", &mut p.code, "6 位配对码", 160.0);
            if !ctx.memory(|m| m.has_focus(addr_id) || m.has_focus(code_id)) {
                addr_resp.request_focus();
            }
            let _ = code_resp;
            if !error.is_empty() {
                ui.add_space(8.0);
                ui.add(egui::Label::new(RichText::new(&error).size(12.0).color(DANGER_DARK)).wrap());
            }
            ui.add_space(16.0);
            buttons_right(ui, |ui| {
                if button(ui, "配对", true, &BtnStyle::accent().with_min_width(88.0).with_bold()).clicked() {
                    submit = true;
                }
                if button(ui, "取消", true, &BtnStyle::ghost().with_min_width(88.0)).clicked() {
                    cancel = true;
                }
            });
        });
        (submit, cancel)
    };
    if submit || (enter && !cancel) {
        app.pair_submit();
    } else if cancel || esc {
        app.pairing = None;
    }
}

// ───────────────────────── multi-device chooser ─────────────────────────

fn chooser_dialog(app: &mut App, ctx: &egui::Context, esc: bool, enter: bool) {
    let Some(devices) = app.device_chooser.as_ref() else { return };
    let n = devices.len();
    let sel_id = egui::Id::new("device_chooser_sel");
    let mut sel: usize = ctx.data(|d| d.get_temp(sel_id)).unwrap_or(0);
    if sel >= n {
        sel = 0;
    }
    let mut chosen: Option<usize> = None;
    let mut cancel = false;
    widgets::modal_layer(ctx, "dlg_chooser", 440.0, |ui| {
        let mut x_close = false;
        if dialog_header(ui, "选择设备", Some(&mut x_close)) {
            cancel = true;
        }
        ui.add(
            egui::Label::new(RichText::new("检测到多台设备，请选择要管理的设备：").size(13.0).color(TEXT_PRIMARY))
                .wrap(),
        );
        ui.add_space(10.0);
        egui::Frame::new()
            .fill(SOFT_PANEL)
            .corner_radius(8)
            .inner_margin(egui::Margin::same(6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical()
                    .id_salt("chooser_list")
                    .max_height(180.0)
                    .min_scrolled_height(180.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (i, d) in devices.iter().enumerate() {
                            let state_text = if d.is_unauthorized() {
                                "待授权".to_string()
                            } else {
                                d.state.clone()
                            };
                            let display = if d.model.is_empty() {
                                format!("{}  [{}]", d.serial, state_text)
                            } else {
                                format!("{}  ({})  [{}]", d.model, d.serial, state_text)
                            };
                            let w = ui.available_width();
                            let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 28.0), Sense::click());
                            let selected = i == sel;
                            if selected {
                                ui.painter().rect_filled(rect, 5.0, Color32::from_rgb(0xCF, 0xE2, 0xFD));
                            } else if resp.hovered() {
                                ui.painter().rect_filled(rect, 5.0, Color32::WHITE);
                            }
                            let color = if selected { ACCENT_PRESSED } else { TEXT_PRIMARY };
                            let g = widgets::ellipsis_galley(
                                ui.painter(),
                                &display,
                                FontId::new(12.5, FontFamily::Monospace),
                                color,
                                rect.width() - 16.0,
                            );
                            ui.painter().galley(
                                egui::pos2(rect.left() + 8.0, rect.center().y - g.size().y / 2.0),
                                g,
                                color,
                            );
                            if resp.clicked() {
                                sel = i;
                            }
                            if resp.double_clicked() {
                                chosen = Some(i);
                            }
                        }
                    });
            });
        ui.add_space(14.0);
        buttons_right(ui, |ui| {
            if button(ui, "连接", true, &BtnStyle::accent().with_min_width(86.0).with_bold()).clicked() {
                chosen = Some(sel);
            }
            if button(ui, "取消", true, &BtnStyle::ghost().with_min_width(86.0)).clicked() {
                cancel = true;
            }
        });
    });
    ctx.data_mut(|d| d.insert_temp(sel_id, sel));
    if let Some(i) = chosen {
        app.pick_device(i);
    } else if cancel || esc || enter {
        app.device_chooser = None;
    }
}

// ───────────────────────── log window ─────────────────────────

fn log_window(app: &mut App, ctx: &egui::Context, esc: bool) {
    let text = app.log_display_text();
    let rev = app.log.revision();
    let skip = app.log_clear_count;
    // Only jump to the bottom when new content arrived (or on first open), so
    // the user can scroll up while auto-scroll stays enabled.
    let rev_key = egui::Id::new("log_view_rev");
    let prev: Option<(u64, usize)> = ctx.data(|d| d.get_temp(rev_key));
    let changed = prev != Some((rev, skip));
    ctx.data_mut(|d| d.insert_temp(rev_key, (rev, skip)));
    let auto = app.log_auto_scroll;
    let stick = auto && (changed || prev.is_none());

    let screen = ctx.screen_rect();
    let width = 900.0_f32.min(screen.width() - 60.0);
    let log_h = (screen.height() - 320.0).clamp(180.0, 560.0);
    let mut close = false;
    let mut export = false;
    let mut clear = false;
    let mut auto_scroll = app.log_auto_scroll;

    widgets::modal_layer(ctx, "dlg_log", width, |ui| {
        let mut x_close = false;
        if dialog_header(ui, "ADB 执行日志", Some(&mut x_close)) {
            close = true;
        }
        ui.horizontal(|ui| {
            ui.label(bold_size("ADB 命令实时输出（stdout / stderr + 返回码）", 13.0).color(TEXT_PRIMARY));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if button(ui, "导出 TXT", true, &BtnStyle::accent().with_height(28.0).with_pad(12.0)).clicked() {
                    export = true;
                }
                if button(ui, "清空显示", true, &BtnStyle::ghost().with_height(28.0).with_pad(12.0)).clicked() {
                    clear = true;
                }
                ui.add_space(4.0);
                checkbox(ui, &mut auto_scroll, "自动滚动", true);
            });
        });
        ui.add_space(8.0);
        egui::Frame::new()
            .fill(CONSOLE_BG)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .corner_radius(10)
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical()
                    .id_salt("log_scroll")
                    .max_height(log_h)
                    .min_scrolled_height(log_h)
                    .auto_shrink([false, false])
                    .stick_to_bottom(stick)
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(&text).monospace().size(12.0).color(CONSOLE_TEXT))
                                .wrap()
                                .selectable(true),
                        );
                    });
            });
        ui.add_space(8.0);
        ui.label(RichText::new("日志仅本次会话内存保存，关闭程序自动清空。").size(11.0).color(TEXT_SECONDARY));
    });

    app.log_auto_scroll = auto_scroll;
    if clear {
        app.log_clear_count = app.log.count();
        app.log_cache = None;
    }
    if export {
        app.export_log();
    }
    if close || esc {
        app.show_log = false;
    }
}

// ───────────────────────── package detail dialog ─────────────────────────

fn detail_card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(CARD_SOFT)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    ui.add_space(10.0);
}

fn tile(ui: &mut Ui, width: f32, value: &str, label: &str, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 48.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 8.0, INPUT_BG);
    p.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    let vg = widgets::ellipsis_galley(p, value, FontId::new(15.0, bold_family()), color, rect.width() - 16.0);
    p.galley(egui::pos2(rect.left() + 9.0, rect.top() + 6.0), vg, color);
    let lg = p.layout_no_wrap(label.to_owned(), FontId::new(10.5, FontFamily::Proportional), TEXT_SECONDARY);
    p.galley(
        egui::pos2(rect.left() + 9.0, rect.bottom() - 6.0 - lg.size().y),
        lg,
        TEXT_SECONDARY,
    );
}

fn detail_dialog(app: &mut App, ctx: &egui::Context, esc: bool) {
    let Some(d) = app.detail.as_ref() else { return };
    let item = d.item.clone();
    let loading = d.loading;
    let error = d.error.clone();
    let status = d.status.clone();
    let detail = d.detail.clone();
    let pending_ops = d.pending_ops;
    let app_label = if item.app_label.is_empty() {
        "(未知应用)".to_string()
    } else {
        item.app_label.clone()
    };
    let screen = ctx.screen_rect();
    let width = 680.0_f32.min(screen.width() - 40.0);
    let body_h = (screen.height() - 320.0).clamp(180.0, 520.0);
    let mut close = false;
    let mut req_perm: Option<PermissionItem> = None;
    let mut req_boot: Option<StartupControlItem> = None;
    let mut req_bg: Option<StartupControlItem> = None;

    widgets::modal_layer(ctx, "dlg_detail", width, |ui| {
        let mut x_close = false;
        if dialog_header(ui, &format!("应用详情 · {app_label}"), Some(&mut x_close)) {
            close = true;
        }
        // Header card: app identity
        egui::Frame::new()
            .fill(CARD_SOFT)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .corner_radius(10)
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(bold_size(&app_label, 16.0).color(TEXT_PRIMARY));
                    if !item.version_name.is_empty() {
                        ui.label(RichText::new(format!("v{}", item.version_name)).size(12.0).color(TEXT_SECONDARY));
                    }
                    ui.label(RichText::new(item.status_display()).size(11.5).color(WARN));
                });
                ui.label(RichText::new(&item.package_name).size(11.5).color(TEXT_SECONDARY));
            });
        if pending_ops > 0 {
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!("⏳ 正在执行权限 / 启动控制操作（{pending_ops} 项），请稍候…"))
                    .size(12.0)
                    .color(TEXT_SECONDARY),
            );
        }
        if let Some((ok, msg)) = &status {
            ui.add_space(6.0);
            ui.add(
                egui::Label::new(RichText::new(msg).size(12.0).color(if *ok { SAFE } else { DANGER_DARK }))
                    .wrap(),
            );
        }
        ui.add_space(8.0);

        if loading {
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), body_h),
                Layout::top_down(Align::Center),
                |ui| {
                    ui.add_space(body_h * 0.36);
                    ui.label(RichText::new("⏳ 正在查询权限 / 存储 / 流量 / 启动控制 …").size(13.0).color(TEXT_SECONDARY));
                    if let Some(err) = &error {
                        ui.add_space(8.0);
                        ui.add(egui::Label::new(RichText::new(err).size(12.0).color(DANGER)).wrap());
                    }
                },
            );
        } else if let Some(det) = &detail {
            egui::ScrollArea::vertical()
                .id_salt("detail_scroll")
                .max_height(body_h)
                .min_scrolled_height(body_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());

                    // ── Permissions ──
                    detail_card(ui, |ui| {
                        ui.label(bold_size("🔒 手机权限", 14.0).color(TEXT_PRIMARY));
                        ui.add_space(2.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new("按保护级别分块：危险（红）/ 签名·系统（蓝）/ 普通（灰）/ 开发（橙）；✓ 已允许 · ✗ 已禁止")
                                    .size(11.0)
                                    .color(TEXT_SECONDARY),
                            )
                            .wrap(),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new("开关说明：运行时权限（危险级）与悬浮窗/修改设置可启用/停用，停用会弹确认；普通/签名级由安装时授予，adb 无法更改")
                                    .size(11.0)
                                    .color(TEXT_SECONDARY),
                            )
                            .wrap(),
                        );
                        ui.add_space(4.0);
                        if det.groups.is_empty() {
                            ui.label(RichText::new("该包未声明任何权限").size(12.0).color(TEXT_SECONDARY));
                        }
                        for (level, items) in &det.groups {
                            let granted = items.iter().filter(|p| p.granted).count();
                            let total = items.len();
                            let denied = total.saturating_sub(granted);
                            let gcolor = match level {
                                PermLevel::Dangerous => DANGER,
                                PermLevel::Signature => ACCENT,
                                PermLevel::Development => WARN,
                                PermLevel::Normal => TEXT_PRIMARY,
                                PermLevel::Unknown => TEXT_SECONDARY,
                            };
                            ui.add_space(6.0);
                            ui.label(
                                bold_size(format!("{}权限（{granted} 允许 / {denied} 禁止）", level.display()), 12.5)
                                    .color(gcolor),
                            );
                            for perm in items {
                                ui.horizontal(|ui| {
                                    let aw = ui.available_width();
                                    let col_w = (aw - 52.0).max(80.0);
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(col_w, 0.0),
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            ui.set_width(col_w);
                                            ui.horizontal_wrapped(|ui| {
                                                ui.spacing_mut().item_spacing.x = 8.0;
                                                let r = ui.label(
                                                    RichText::new(perm.display_text()).size(11.5).color(TEXT_PRIMARY),
                                                );
                                                if perm.name != perm.display_text() {
                                                    r.on_hover_text(&perm.name);
                                                }
                                                ui.label(
                                                    RichText::new(if perm.granted { "✓ 已允许" } else { "✗ 已禁止" })
                                                        .size(11.0)
                                                        .color(if perm.granted { SAFE } else { DANGER }),
                                                );
                                            });
                                            if !perm.description.is_empty() {
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(&perm.description)
                                                            .size(10.5)
                                                            .color(TEXT_SECONDARY),
                                                    )
                                                    .wrap(),
                                                );
                                            }
                                        },
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.add_space(4.0);
                                        let mut on = perm.granted;
                                        let resp = switch(ui, &mut on, perm.can_toggle && pending_ops == 0)
                                            .on_hover_text(if pending_ops > 0 { "正在执行上一步操作，请稍候" } else { perm.toggle_hint() });
                                        if resp.changed() {
                                            req_perm = Some(perm.clone());
                                        }
                                    });
                                });
                                ui.add_space(2.0);
                            }
                        }
                    });

                    // ── Storage ──
                    detail_card(ui, |ui| {
                        ui.label(bold_size("💾 占用存储空间", 14.0).color(TEXT_PRIMARY));
                        ui.add_space(8.0);
                        let gap = 6.0;
                        let tw = ((ui.available_width() - gap * 3.0) / 4.0).max(40.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            tile(ui, tw, &det.app_size_text, "应用", ACCENT);
                            tile(ui, tw, &det.data_size_text, "数据", ACCENT);
                            tile(ui, tw, &det.cache_size_text, "缓存", ACCENT);
                            tile(ui, tw, &det.total_size_text, "总计", SAFE);
                        });
                        ui.add_space(6.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new("来源 dumpsys diskstats（系统聚合快照）；数值为 0 表示该维度暂无占用")
                                    .size(10.5)
                                    .color(TEXT_SECONDARY),
                            )
                            .wrap(),
                        );
                    });

                    // ── Traffic ──
                    detail_card(ui, |ui| {
                        ui.label(bold_size("📶 流量使用情况", 14.0).color(TEXT_PRIMARY));
                        ui.add_space(8.0);
                        let gap = 6.0;
                        let tw = ((ui.available_width() - gap * 2.0) / 3.0).max(40.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            tile(ui, tw, &det.rx_text, "下载", ACCENT);
                            tile(ui, tw, &det.tx_text, "上传", ACCENT);
                            tile(ui, tw, &det.total_traffic_text, "合计", SAFE);
                        });
                        ui.add_space(6.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new("来源 dumpsys netstats（BPF 统计，开机以来累计，含 WLAN 与移动数据）；分身/隐私空间同应用的流量已合并")
                                    .size(10.5)
                                    .color(TEXT_SECONDARY),
                            )
                            .wrap(),
                        );
                    });

                    // ── Startup controls ──
                    detail_card(ui, |ui| {
                        ui.label(bold_size("🚀 启动管理", 14.0).color(TEXT_PRIMARY));
                        ui.add_space(2.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new("MagicOS 应用启动管理（自动/手动 + 三开关）经真机实测完全存于系统私有存储，ADB 不可读写；下方开关为 Android 标准层等效控制，作用面见各行说明")
                                    .size(11.0)
                                    .color(TEXT_SECONDARY),
                            )
                            .wrap(),
                        );
                        ui.add_space(6.0);
                        for c in &det.startup_controls {
                            ui.horizontal(|ui| {
                                let aw = ui.available_width();
                                let col_w = (aw - 52.0).max(80.0);
                                ui.allocate_ui_with_layout(
                                    egui::vec2(col_w, 0.0),
                                    Layout::top_down(Align::Min),
                                    |ui| {
                                        ui.set_width(col_w);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing.x = 10.0;
                                            ui.label(RichText::new(&c.title).size(12.0).color(TEXT_SECONDARY));
                                            let vcolor = match c.tone {
                                                StartupTone::Safe => SAFE,
                                                StartupTone::Warn => WARN,
                                                StartupTone::Danger => DANGER,
                                                StartupTone::Muted => TEXT_SECONDARY,
                                            };
                                            ui.add(
                                                egui::Label::new(bold_size(&c.value_text, 12.0).color(vcolor)).wrap(),
                                            );
                                        });
                                        if !c.note.is_empty() {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&c.note).size(10.5).color(TEXT_SECONDARY),
                                                )
                                                .wrap(),
                                            );
                                        }
                                    },
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.add_space(4.0);
                                    let mut on = c.toggle_on;
                                    let resp = switch(ui, &mut on, c.has_toggle && pending_ops == 0)
                                        .on_hover_text(if pending_ops > 0 { "正在执行上一步操作，请稍候" } else { &c.toggle_hint });
                                    if resp.changed() {
                                        match c.toggle_kind {
                                            StartupToggleKind::Boot => req_boot = Some(c.clone()),
                                            StartupToggleKind::AppOpsBg => req_bg = Some(c.clone()),
                                            StartupToggleKind::None => {}
                                        }
                                    }
                                });
                            });
                            ui.add_space(4.0);
                        }
                    });
                });
        } else {
            let msg = error.unwrap_or_else(|| "未获取到详情数据".to_string());
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), body_h),
                Layout::top_down(Align::Center),
                |ui| {
                    ui.add_space(body_h * 0.36);
                    ui.add(egui::Label::new(RichText::new(msg).size(12.5).color(DANGER)).wrap());
                },
            );
        }

        ui.add_space(8.0);
        ui.add(
            egui::Label::new(
                RichText::new("数据来源：dumpsys package / diskstats / netstats / appops（Android 标准层）；MagicOS 应用启动管理为私有存储，ADB 不可读。")
                    .size(10.5)
                    .color(TEXT_SECONDARY),
            )
            .wrap(),
        );
        ui.add_space(8.0);
        buttons_right(ui, |ui| {
            if button(ui, "关闭", true, &BtnStyle::ghost().with_min_width(90.0).with_height(30.0)).clicked() {
                close = true;
            }
        });
    });

    if let Some(p) = req_perm {
        app.request_detail_perm(&p);
    }
    if let Some(c) = req_boot {
        app.request_detail_boot(&c);
    }
    if let Some(c) = req_bg {
        app.request_detail_bg(&c);
    }
    if close || esc {
        app.detail = None;
    }
}
