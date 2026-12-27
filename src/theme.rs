//! Visual theme: light-blue "Aero glass" palette, Chinese fonts and widget
//! style. Colors are ported from the original WPF `Styles.xaml`.

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle};
use std::sync::Arc;

pub const ACCENT: Color32 = Color32::from_rgb(0x2E, 0x7C, 0xF6);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x5B, 0x9C, 0xFF);
pub const ACCENT_PRESSED: Color32 = Color32::from_rgb(0x1F, 0x5F, 0xD0);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0xE8, 0xF1, 0xFE);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0x1B, 0x2B, 0x45);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x70, 0x89, 0xA6);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x9A, 0xAD, 0xC4);
pub const DANGER: Color32 = Color32::from_rgb(0xE1, 0x54, 0x4B);
pub const DANGER_DARK: Color32 = Color32::from_rgb(0xB8, 0x3A, 0x32);
pub const DANGER_LIGHT: Color32 = Color32::from_rgb(0xFF, 0xF1, 0xF0);
pub const DANGER_BORDER: Color32 = Color32::from_rgb(0xF3, 0xC4, 0xC0);
pub const WARN: Color32 = Color32::from_rgb(0xD9, 0x8A, 0x18);
pub const WARN_LIGHT: Color32 = Color32::from_rgb(0xFF, 0xF7, 0xE8);
pub const WARN_BORDER: Color32 = Color32::from_rgb(0xF3, 0xD9, 0xAE);
pub const SAFE: Color32 = Color32::from_rgb(0x17, 0xA6, 0x7E);
pub const SAFE_LIGHT: Color32 = Color32::from_rgb(0xE9, 0xF8, 0xF2);
pub const SAFE_BORDER: Color32 = Color32::from_rgb(0xBF, 0xE8, 0xDA);
pub const BG: Color32 = Color32::from_rgb(0xEC, 0xF3, 0xFC);
pub const CARD: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
pub const CARD_SOFT: Color32 = Color32::from_rgb(0xF7, 0xFA, 0xFF);
pub const BORDER: Color32 = Color32::from_rgb(0xD5, 0xE3, 0xF7);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(0xB9, 0xCF, 0xEC);
pub const ROW_ALT: Color32 = Color32::from_rgb(0xF6, 0xF9, 0xFE);
pub const ROW_HOVER: Color32 = Color32::from_rgb(0xEC, 0xF4, 0xFF);
pub const ROW_SELECTED: Color32 = Color32::from_rgb(0xDD, 0xEA, 0xFD);
pub const INFO_LIGHT: Color32 = Color32::from_rgb(0xEA, 0xF3, 0xFF);
/// Original `WindowBackBrush` (#EEF6FF): soft blue block used inside dialogs.
pub const SOFT_PANEL: Color32 = Color32::from_rgb(0xEE, 0xF6, 0xFF);
/// Original `GlassInputBrush` (#FAFDFF): inset tiles / inputs on cards.
pub const INPUT_BG: Color32 = Color32::from_rgb(0xFA, 0xFD, 0xFF);
/// Original `ConsoleGlassBrush` / `ConsoleTextBrush`.
pub const CONSOLE_BG: Color32 = Color32::from_rgb(0xF2, 0xF8, 0xFF);
pub const CONSOLE_TEXT: Color32 = Color32::from_rgb(0x2B, 0x4A, 0x6B);

pub fn bold_family() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn bold(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text.into()).family(bold_family())
}

pub fn bold_size(text: impl Into<String>, size: f32) -> egui::RichText {
    egui::RichText::new(text.into()).family(bold_family()).size(size)
}

fn load_font_file(path: &str) -> Option<Vec<u8>> {
    std::fs::read(path).ok()
}

/// Install Chinese fonts (Microsoft YaHei with bold face) and tune the global
/// style. Falls back gracefully to egui's bundled fonts if none are found.
pub fn setup(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let prop_defaults = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let mono_defaults = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    let mut regular = None;
    for (path, index) in [
        (r"C:\Windows\Fonts\msyh.ttc", 0u32),
        (r"C:\Windows\Fonts\msyh.ttf", 0u32),
        (r"C:\Windows\Fonts\simhei.ttf", 0u32),
        (r"C:\Windows\Fonts\simsun.ttc", 0u32),
    ] {
        if let Some(bytes) = load_font_file(path) {
            let mut fd = FontData::from_owned(bytes);
            fd.index = index;
            fonts.font_data.insert("zh".to_owned(), Arc::new(fd));
            regular = Some("zh".to_owned());
            break;
        }
    }
    let mut bold_name: Option<String> = None;
    for (path, index) in [
        (r"C:\Windows\Fonts\msyhbd.ttc", 0u32),
        (r"C:\Windows\Fonts\msyhbd.ttf", 0u32),
    ] {
        if let Some(bytes) = load_font_file(path) {
            let mut fd = FontData::from_owned(bytes);
            fd.index = index;
            fonts.font_data.insert("zh_bold".to_owned(), Arc::new(fd));
            bold_name = Some("zh_bold".to_owned());
            break;
        }
    }
    let mut symbol_name: Option<String> = None;
    for path in [
        r"C:\Windows\Fonts\seguisym.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
    ] {
        if let Some(bytes) = load_font_file(path) {
            fonts
                .font_data
                .insert("symbols".to_owned(), Arc::new(FontData::from_owned(bytes)));
            symbol_name = Some("symbols".to_owned());
            break;
        }
    }

    let mut prop: Vec<String> = Vec::new();
    let mut bold_list: Vec<String> = Vec::new();
    let mut mono: Vec<String> = Vec::new();
    if let Some(b) = &bold_name {
        bold_list.push(b.clone());
    }
    if let Some(r) = &regular {
        prop.push(r.clone());
        bold_list.push(r.clone());
        mono.push(r.clone());
    }
    if let Some(s) = &symbol_name {
        prop.push(s.clone());
        bold_list.push(s.clone());
    }
    prop.extend(prop_defaults.iter().cloned());
    bold_list.extend(prop_defaults.iter().cloned());
    // Monospace: keep the default monospace font first for aligned logs, add
    // the Chinese font and symbol font so mixed lines still render.
    let mut mono_list = mono_defaults.clone();
    if let Some(r) = &regular {
        mono_list.push(r.clone());
    }
    if let Some(s) = &symbol_name {
        mono_list.push(s.clone());
    }
    let _ = &mut mono;
    fonts.families.insert(FontFamily::Proportional, prop);
    fonts.families.insert(FontFamily::Monospace, mono_list);
    fonts.families.insert(bold_family(), bold_list);
    ctx.set_fonts(fonts);

    ctx.style_mut(|style| {
        style.text_styles.insert(
            TextStyle::Body,
            FontId::new(13.5, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(13.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(11.5, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(17.0, bold_family()),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(12.0, FontFamily::Monospace),
        );
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        style.spacing.scroll.bar_width = 10.0;
        style.spacing.scroll.floating = false;
        style.visuals = egui::Visuals::light();
        style.visuals.override_text_color = Some(TEXT_PRIMARY);
        style.visuals.panel_fill = BG;
        style.visuals.window_fill = CARD;
        style.visuals.window_stroke = Stroke::new(1.0_f32, BORDER);
        style.visuals.window_corner_radius = egui::CornerRadius::same(12);
        style.visuals.menu_corner_radius = egui::CornerRadius::same(8);
        style.visuals.extreme_bg_color = Color32::WHITE;
        style.visuals.faint_bg_color = CARD_SOFT;
        style.visuals.selection.bg_fill = Color32::from_rgb(0xCF, 0xE2, 0xFD);
        style.visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
        style.visuals.hyperlink_color = ACCENT;
        style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
        style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
        style.visuals.widgets.inactive.bg_fill = Color32::WHITE;
        style.visuals.widgets.inactive.weak_bg_fill = Color32::WHITE;
        style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
        style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
        style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(6);
        style.visuals.widgets.hovered.bg_fill = ACCENT_SOFT;
        style.visuals.widgets.hovered.weak_bg_fill = ACCENT_SOFT;
        style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_HOVER);
        style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
        style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(6);
        style.visuals.widgets.active.bg_fill = ACCENT_SOFT;
        style.visuals.widgets.active.weak_bg_fill = ACCENT_SOFT;
        style.visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
        style.visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
        style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(6);
        style.visuals.widgets.open.bg_fill = CARD;
        style.visuals.widgets.open.weak_bg_fill = CARD;
    });
}
