//! Small reusable custom-painted widgets (buttons, chips, switches,
//! checkboxes, modal layer) so the egui UI matches the original Aero style.

use crate::theme::*;
use eframe::egui::{self, Align2, Color32, CursorIcon, FontFamily, FontId, Id, Order, Response, RichText, Sense, Stroke, StrokeKind, Ui};
use eframe::egui::epaint::Shadow;

#[derive(Clone, Debug)]
pub struct BtnStyle {
    pub bg: Color32,
    pub hover: Color32,
    pub fg: Color32,
    pub hover_fg: Color32,
    pub border: Color32,
    pub hover_border: Color32,
    pub radius: u8,
    pub height: f32,
    pub pad_x: f32,
    pub min_width: f32,
    pub font_size: f32,
    pub bold: bool,
}

impl BtnStyle {
    pub fn accent() -> Self {
        Self {
            bg: ACCENT, hover: ACCENT_HOVER, fg: Color32::WHITE, hover_fg: Color32::WHITE,
            border: Color32::TRANSPARENT, hover_border: Color32::TRANSPARENT,
            radius: 7, height: 32.0, pad_x: 13.0, min_width: 0.0, font_size: 13.0, bold: false,
        }
    }
    pub fn ghost() -> Self {
        Self {
            bg: Color32::from_rgba_unmultiplied(255, 255, 255, 235), hover: ACCENT_SOFT,
            fg: TEXT_PRIMARY, hover_fg: ACCENT_PRESSED,
            border: BORDER_STRONG, hover_border: ACCENT,
            radius: 7, height: 32.0, pad_x: 13.0, min_width: 0.0, font_size: 13.0, bold: false,
        }
    }
    pub fn danger() -> Self {
        Self {
            bg: DANGER, hover: Color32::from_rgb(0xEB, 0x6A, 0x61), fg: Color32::WHITE, hover_fg: Color32::WHITE,
            border: Color32::TRANSPARENT, hover_border: Color32::TRANSPARENT,
            radius: 7, height: 32.0, pad_x: 14.0, min_width: 0.0, font_size: 13.0, bold: true,
        }
    }
    pub fn danger_outline() -> Self {
        Self {
            bg: DANGER_LIGHT, hover: Color32::from_rgb(0xFD, 0xE3, 0xE1), fg: DANGER_DARK, hover_fg: DANGER_DARK,
            border: DANGER_BORDER, hover_border: DANGER,
            radius: 7, height: 32.0, pad_x: 13.0, min_width: 0.0, font_size: 13.0, bold: false,
        }
    }
    pub fn success() -> Self {
        Self {
            bg: SAFE, hover: Color32::from_rgb(0x1F, 0xB8, 0x8D), fg: Color32::WHITE, hover_fg: Color32::WHITE,
            border: Color32::TRANSPARENT, hover_border: Color32::TRANSPARENT,
            radius: 7, height: 32.0, pad_x: 13.0, min_width: 0.0, font_size: 13.0, bold: false,
        }
    }
    pub fn soft() -> Self {
        Self {
            bg: ACCENT_SOFT, hover: Color32::from_rgb(0xD6, 0xE6, 0xFF), fg: ACCENT_PRESSED, hover_fg: ACCENT_PRESSED,
            border: Color32::TRANSPARENT, hover_border: Color32::TRANSPARENT,
            radius: 6, height: 26.0, pad_x: 9.0, min_width: 0.0, font_size: 12.0, bold: false,
        }
    }
    pub fn tiny_danger() -> Self {
        Self {
            bg: DANGER_LIGHT, hover: Color32::from_rgb(0xFB, 0xDC, 0xD9), fg: DANGER_DARK, hover_fg: DANGER_DARK,
            border: DANGER_BORDER, hover_border: DANGER,
            radius: 5, height: 25.0, pad_x: 8.0, min_width: 0.0, font_size: 12.0, bold: false,
        }
    }
    pub fn tiny_restore() -> Self {
        Self {
            bg: SAFE_LIGHT, hover: Color32::from_rgb(0xD3, 0xF1, 0xE6), fg: SAFE, hover_fg: SAFE,
            border: SAFE_BORDER, hover_border: SAFE,
            radius: 5, height: 25.0, pad_x: 8.0, min_width: 0.0, font_size: 12.0, bold: false,
        }
    }
    pub fn with_height(mut self, h: f32) -> Self { self.height = h; self }
    pub fn with_pad(mut self, p: f32) -> Self { self.pad_x = p; self }
    pub fn with_min_width(mut self, w: f32) -> Self { self.min_width = w; self }
    pub fn with_font(mut self, s: f32) -> Self { self.font_size = s; self }
    pub fn with_bold(mut self) -> Self { self.bold = true; self }
}

/// Paint a button into an existing rect (used by the custom table painter).
pub fn paint_button(
    p: &egui::Painter,
    rect: egui::Rect,
    label: &str,
    enabled: bool,
    st: &BtnStyle,
    hovered: bool,
    pressed: bool,
) {
    let font = if st.bold {
        FontId::new(st.font_size, bold_family())
    } else {
        FontId::new(st.font_size, FontFamily::Proportional)
    };
    let hovered = enabled && hovered;
    let pressed = enabled && pressed;
    let fill = if !enabled {
        Color32::from_rgb(0xE9, 0xEE, 0xF6)
    } else if pressed {
        darken(if st.hover == Color32::TRANSPARENT { st.bg } else { st.hover }, 0.12)
    } else if hovered {
        st.hover
    } else {
        st.bg
    };
    let fg = if !enabled {
        Color32::from_rgb(0xA9, 0xB6, 0xC8)
    } else if hovered && st.hover_fg != Color32::TRANSPARENT {
        st.hover_fg
    } else {
        st.fg
    };
    if fill != Color32::TRANSPARENT {
        p.rect_filled(rect, st.radius as f32, fill);
    }
    let bcol = if !enabled {
        Color32::from_rgb(0xDC, 0xE4, 0xEF)
    } else if hovered {
        st.hover_border
    } else {
        st.border
    };
    if bcol != Color32::TRANSPARENT {
        p.rect_stroke(rect, st.radius as f32, Stroke::new(1.0_f32, bcol), StrokeKind::Inside);
    }
    let galley = p.layout_no_wrap(label.to_owned(), font, fg);
    let pos = rect.center() - galley.size() / 2.0;
    p.galley(pos, galley, fg);
}

/// Paint a chip/badge into an existing rect.
pub fn paint_chip(
    p: &egui::Painter,
    rect: egui::Rect,
    text: &str,
    fg: Color32,
    bg: Color32,
    border: Color32,
) {
    let font = FontId::new(11.0, FontFamily::Proportional);
    p.rect_filled(rect, 4.0, bg);
    if border != Color32::TRANSPARENT {
        p.rect_stroke(rect, 4.0, Stroke::new(1.0_f32, border), StrokeKind::Inside);
    }
    let galley = p.layout_no_wrap(text.to_owned(), font, fg);
    let pos = rect.center() - galley.size() / 2.0;
    p.galley(pos, galley, fg);
}

/// Custom-painted button with hover colors and disabled state.
pub fn button(ui: &mut Ui, label: &str, enabled: bool, st: &BtnStyle) -> Response {
    let font = if st.bold {
        FontId::new(st.font_size, bold_family())
    } else {
        FontId::new(st.font_size, FontFamily::Proportional)
    };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font.clone(), st.fg);
    let w = (galley.size().x + st.pad_x * 2.0).max(st.min_width);
    let h = st.height;
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), sense);
    if ui.is_rect_visible(rect) {
        paint_button(
            ui.painter(),
            rect,
            label,
            enabled,
            st,
            resp.hovered(),
            resp.is_pointer_button_down_on(),
        );
    }
    if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    }
}

pub fn darken(c: Color32, amount: f32) -> Color32 {
    let f = |v: u8| (v as f32 * (1.0 - amount)).clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(f(c.r()), f(c.g()), f(c.b()), c.a())
}

/// Small rounded tag (non-interactive). Returns the response so callers can
/// attach a tooltip.
pub fn chip(ui: &mut Ui, text: &str, fg: Color32, bg: Color32, border: Color32) -> Response {
    let font = FontId::new(11.5, FontFamily::Proportional);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), fg);
    let w = galley.size().x + 14.0;
    let h = 21.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect_filled(rect, 5.0, bg);
        if border != Color32::TRANSPARENT {
            p.rect_stroke(rect, 5.0, Stroke::new(1.0_f32, border), StrokeKind::Inside);
        }
        let pos = rect.center() - galley.size() / 2.0;
        p.galley(pos, galley, fg);
    }
    resp
}

/// iOS-like toggle switch.
pub fn switch(ui: &mut Ui, on: &mut bool, enabled: bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(egui::vec2(38.0, 20.0), if enabled { Sense::click() } else { Sense::hover() });
    if enabled && resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let track = if !enabled {
            if *on { Color32::from_rgb(0xB9, 0xCF, 0xEC) } else { Color32::from_rgb(0xE1, 0xE8, 0xF2) }
        } else if *on {
            if resp.hovered() { ACCENT_HOVER } else { ACCENT }
        } else if resp.hovered() {
            Color32::from_rgb(0xC3, 0xD1, 0xE3)
        } else {
            Color32::from_rgb(0xCF, 0xD9, 0xE6)
        };
        p.rect_filled(rect, 10.0, track);
        let cx = if *on { rect.right() - 10.0 } else { rect.left() + 10.0 };
        p.circle_filled(egui::pos2(cx, rect.center().y), 7.5, Color32::WHITE);
    }
    if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// Custom checkbox (box + optional label). Returns the response.
pub fn checkbox(ui: &mut Ui, checked: &mut bool, label: &str, enabled: bool) -> Response {
    let font = FontId::new(12.5, FontFamily::Proportional);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, if enabled { TEXT_PRIMARY } else { TEXT_MUTED });
    let w = 18.0 + if label.is_empty() { 0.0 } else { 6.0 + galley.size().x };
    let h = 22.0;
    let (rect, mut resp) = ui.allocate_exact_size(egui::vec2(w, h), if enabled { Sense::click() } else { Sense::hover() });
    if enabled && resp.clicked() {
        *checked = !*checked;
        resp.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let box_rect = egui::Rect::from_min_size(
            egui::pos2(rect.left(), rect.center().y - 8.0),
            egui::vec2(16.0, 16.0),
        );
        let p = ui.painter();
        let border = if *checked {
            ACCENT
        } else if enabled && resp.hovered() {
            ACCENT_HOVER
        } else {
            Color32::from_rgb(0xB6, 0xC6, 0xDB)
        };
        p.rect_filled(box_rect, 4.0, if *checked { ACCENT } else { Color32::WHITE });
        p.rect_stroke(box_rect, 4.0, Stroke::new(1.2_f32, border), StrokeKind::Inside);
        if *checked {
            let pts = vec![
                egui::pos2(box_rect.left() + 3.6, box_rect.center().y + 0.2),
                egui::pos2(box_rect.left() + 6.8, box_rect.center().y + 3.6),
                egui::pos2(box_rect.right() - 3.4, box_rect.top() + 4.2),
            ];
            p.add(egui::Shape::line(pts, Stroke::new(2.0_f32, Color32::WHITE)));
        }
        if !label.is_empty() {
            let pos = egui::pos2(box_rect.right() + 6.0, rect.center().y - galley.size().y / 2.0);
            p.galley(pos, galley, TEXT_PRIMARY);
        }
    }
    if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// Styled single-line input (uses egui TextEdit with light Aero frame).
/// Canonical `egui::Id` used by `text_input`, so callers can check focus with
/// `ctx.memory(|m| m.has_focus(text_input_id(...)))` reliably.
pub fn text_input_id(id: impl std::hash::Hash) -> Id {
    Id::new(id)
}

pub fn text_input(ui: &mut Ui, id: impl std::hash::Hash, value: &mut String, hint: &str, width: f32) -> Response {
    let resp = ui.add(
        egui::TextEdit::singleline(value)
            .id(text_input_id(id))
            .hint_text(RichText::new(hint).color(TEXT_MUTED))
            .desired_width(width)
            .font(FontId::new(13.0, FontFamily::Proportional))
            .margin(egui::Margin::symmetric(10, 7))
            .frame(true),
    );
    resp
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(10)
        .inner_margin(egui::Margin::same(14))
}

pub fn modal_shadow() -> Shadow {
    Shadow {
        offset: [0, 8],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(60),
    }
}

/// Draw a dimmed backdrop and a centered modal card. Blocks interaction with
/// the UI underneath because the dim layer sits in the foreground. Returns
/// `(card_result, backdrop_clicked)` so message dialogs can also be dismissed
/// by clicking outside the card.
pub fn modal_layer<R>(
    ctx: &egui::Context,
    id: &str,
    width: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    modal_layer_with_backdrop(ctx, id, width, add).0
}

pub fn modal_layer_with_backdrop<R>(
    ctx: &egui::Context,
    id: &str,
    width: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> (R, bool) {
    let screen = ctx.screen_rect();
    let backdrop_clicked = egui::Area::new(Id::new("modal_dim").with(id))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(rect, 0.0, Color32::from_black_alpha(70));
            resp.clicked()
        })
        .inner;
    let area = egui::Area::new(Id::new("modal_card").with(id))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0]);
    let inner = area
        .show(ctx, |ui| {
            ui.set_max_width(width);
            egui::Frame::new()
                .fill(CARD)
                .stroke(Stroke::new(1.0_f32, BORDER_STRONG))
                .corner_radius(12)
                .inner_margin(egui::Margin::same(20))
                .shadow(modal_shadow())
                .show(ui, |ui| {
                    ui.set_width(width - 40.0);
                    add(ui)
                })
                .inner
        })
        .inner;
    (inner, backdrop_clicked)
}

/// Dialog title row with optional close ("×") button. Returns true when the
/// close button was clicked.
pub fn dialog_header(ui: &mut Ui, title: &str, close: Option<&mut bool>) -> bool {
    let mut closed = false;
    ui.horizontal(|ui| {
        ui.label(bold_size(title, 16.5).color(TEXT_PRIMARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(close) = close {
                let st = BtnStyle {
                    bg: Color32::TRANSPARENT, hover: DANGER_LIGHT, fg: TEXT_SECONDARY, hover_fg: DANGER,
                    border: Color32::TRANSPARENT, hover_border: Color32::TRANSPARENT,
                    radius: 6, height: 26.0, pad_x: 8.0, min_width: 0.0, font_size: 15.0, bold: true,
                };
                if button(ui, "×", true, &st).clicked() {
                    *close = true;
                    closed = true;
                }
            }
        });
    });
    ui.add_space(4.0);
    closed
}

/// A label whose text is selectable (for logs / summaries).
pub fn selectable_mono(text: &str, size: f32, color: Color32) -> RichText {
    RichText::new(text).monospace().size(size).color(color)
}

pub fn hsep(ui: &mut Ui) {
    ui.add_space(2.0);
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, BORDER);
    ui.add_space(2.0);
}

/// Paint a rounded card background (fill + optional inside stroke).
pub fn paint_card(p: &egui::Painter, rect: egui::Rect, radius: u8, fill: Color32, stroke: Color32) {
    p.rect_filled(rect, radius as f32, fill);
    if stroke != Color32::TRANSPARENT {
        p.rect_stroke(rect, radius as f32, Stroke::new(1.0_f32, stroke), StrokeKind::Inside);
    }
}

/// Lay out a single line of text, trimming with an ellipsis when it does not
/// fit inside `max_width`.
pub fn ellipsis_galley(
    painter: &egui::Painter,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let full = painter.layout_no_wrap(text.to_owned(), font.clone(), color);
    if full.size().x <= max_width || text.is_empty() {
        return full;
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let mut s: String = chars[..mid].iter().collect();
        s.push('…');
        let g = painter.layout_no_wrap(s, font.clone(), color);
        if g.size().x <= max_width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut s: String = chars[..lo].iter().collect();
    s.push('…');
    painter.layout_no_wrap(s, font.clone(), color)
}

/// Indeterminate / determinate slim progress bar.
pub fn paint_progress(p: &egui::Painter, rect: egui::Rect, frac: f32, indeterminate: bool, time: f32) {
    p.rect_filled(rect, rect.height() / 2.0, Color32::from_rgb(0xDD, 0xE8, 0xF6));
    if indeterminate {
        let w = (rect.width() * 0.32).max(10.0);
        let span = rect.width() + w;
        let cycle = (time * 0.9).fract() as f32;
        let left = rect.left() - w + span * cycle;
        let x0 = left.max(rect.left());
        let x1 = (left + w).min(rect.right());
        if x1 > x0 {
            let r = egui::Rect::from_min_max(egui::pos2(x0, rect.top()), egui::pos2(x1, rect.bottom()));
            p.rect_filled(r, rect.height() / 2.0, ACCENT);
        }
    } else {
        let f = frac.clamp(0.0, 1.0);
        if f > 0.0 {
            let r = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width() * f, rect.height()));
            p.rect_filled(r, rect.height() / 2.0, ACCENT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Event, PointerButton, RawInput};

    /// Draws the two pairing fields with the same focus policy as
    /// `ui_dialogs::pairing_dialog`, returning the code field's rect.
    fn frame(
        ctx: &egui::Context,
        screen: egui::Rect,
        events: Vec<Event>,
        addr: &mut String,
        code: &mut String,
    ) -> egui::Rect {
        let addr_id = text_input_id("pair_addr");
        let code_id = text_input_id("pair_code");
        let mut code_rect = egui::Rect::NOTHING;
        ctx.run(
            RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::Area::new(Id::new("test_pairing_dialog")).show(ctx, |ui| {
                    ui.set_width(400.0);
                    let addr_resp = text_input(ui, "pair_addr", addr, "", 360.0);
                    ui.add_space(8.0);
                    let code_resp = text_input(ui, "pair_code", code, "", 160.0);
                    code_rect = code_resp.rect;
                    if !ctx.memory(|m| m.has_focus(addr_id) || m.has_focus(code_id)) {
                        addr_resp.request_focus();
                    }
                });
            },
        );
        code_rect
    }

    /// Regression for wireless pairing: focus checks must use the exact same
    /// `Id` as `text_input`. Otherwise clicking the 6-digit code box leaves
    /// focus in the address box and typed digits are appended to the address.
    #[test]
    fn pairing_code_click_receives_focus_and_text() {
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(480.0, 360.0));
        let mut addr = String::new();
        let mut code = String::new();

        let _ = frame(&ctx, screen, vec![], &mut addr, &mut code);
        assert_eq!(ctx.memory(|m| m.focused()), Some(text_input_id("pair_addr")));

        // Type into the initially focused address field.
        frame(&ctx, screen, vec![Event::Text("192.168.1.8:37753".into())], &mut addr, &mut code);
        assert_eq!(addr, "192.168.1.8:37753");

        // Click the 6-digit code field.
        let code_rect = frame(&ctx, screen, vec![], &mut addr, &mut code);
        let pos = code_rect.center();
        let click = vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            },
        ];
        frame(&ctx, screen, click, &mut addr, &mut code);
        assert_eq!(ctx.memory(|m| m.focused()), Some(text_input_id("pair_code")));

        // Typing now must land in the code field, never appended to the address.
        frame(&ctx, screen, vec![Event::Text("123456".into())], &mut addr, &mut code);
        assert_eq!(addr, "192.168.1.8:37753");
        assert_eq!(code, "123456");
    }

    fn modal_frame(
        ctx: &egui::Context,
        screen: egui::Rect,
        events: Vec<Event>,
        btn_rect: &mut egui::Rect,
    ) -> (bool, bool) {
        let mut clicked = false;
        let mut backdrop = false;
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ctx| {
                (clicked, backdrop) = modal_layer_with_backdrop(ctx, "test_modal", 300.0, |ui| {
                    let resp = button(ui, "确定", true, &BtnStyle::accent());
                    *btn_rect = resp.rect;
                    resp.clicked()
                });
            },
        );
        (clicked, backdrop)
    }

    fn click_events(pos: egui::Pos2) -> Vec<Event> {
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            },
        ]
    }

    /// The dimmed backdrop must not steal clicks from buttons inside the modal
    /// card, while clicking outside the card dismisses the dialog.
    #[test]
    fn modal_backdrop_allows_card_clicks() {
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(480.0, 360.0));
        let mut btn_rect = egui::Rect::NOTHING;

        // First two frames settle the anchored Area size, then click the button.
        modal_frame(&ctx, screen, vec![], &mut btn_rect);
        modal_frame(&ctx, screen, vec![], &mut btn_rect);
        let p = btn_rect.center();
        assert_eq!(
            modal_frame(&ctx, screen, click_events(p), &mut btn_rect),
            (true, false)
        );
        assert_eq!(
            modal_frame(&ctx, screen, click_events(egui::pos2(10.0, 10.0)), &mut btn_rect),
            (false, true)
        );
    }
}
