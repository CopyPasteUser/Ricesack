//! Skin tokens: palettes (light and dark), fonts, visuals and chart colors.
use crate::config::Theme;
use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Shadow, Stroke, Style,
    TextStyle, style::StyleModifier,
};
use std::{fs, path::PathBuf, process::Command, sync::Arc};

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    pub chrome: Color32,
    pub menu_bar: Color32,
    pub canvas_bg: Color32,
    pub panel_bg: Color32,
    pub text: Color32,
    pub subtle: Color32,
    pub border: Color32,
    pub sel_bg: Color32,
    pub sel_fg: Color32,
    pub hover: Color32,
    pub menu_bg: Color32,
    pub menu_hl: Color32,
    pub menu_hl_text: Color32,
    pub status_bg: Color32,
    pub accent: Color32,
    pub error: Color32,
    pub radius: u8,
}

pub fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub fn supports_dark(skin: Theme) -> bool {
    skin != Theme::Luna
}

pub fn chart_colors(skin: Theme, dark: bool) -> [Color32; 8] {
    match (skin, dark && supports_dark(skin)) {
        (Theme::Luna, _) => [
            rgb(0x316AC5),
            rgb(0x529338),
            rgb(0xE08A1E),
            rgb(0x2B8F8F),
            rgb(0xC24938),
            rgb(0x6D5CAE),
            rgb(0x4E8CD4),
            rgb(0x8E9D53),
        ],
        (Theme::Macos, true) => [
            rgb(0x3B82F6),
            rgb(0x2DD4BF),
            rgb(0x6366F1),
            rgb(0xF59E0B),
            rgb(0xEC4899),
            rgb(0x38BDF8),
            rgb(0x10B981),
            rgb(0xA78BFA),
        ],
        (Theme::Macos, false) => [
            rgb(0x2D6FE4),
            rgb(0x14B8A6),
            rgb(0x5856D6),
            rgb(0xFF9F0A),
            rgb(0xD946EF),
            rgb(0x0EA5E9),
            rgb(0x22C55E),
            rgb(0x8B5CF6),
        ],
        (_, true) => [
            rgb(0x0078D7),
            rgb(0x0099BC),
            rgb(0x4A5459),
            rgb(0x00B294),
            rgb(0xF7630C),
            rgb(0x8764B8),
            rgb(0x038387),
            rgb(0x2D7D9A),
        ],
        (_, false) => [
            rgb(0x0078D7),
            rgb(0x0099BC),
            rgb(0x10893E),
            rgb(0xCA5010),
            rgb(0x8764B8),
            rgb(0x038387),
            rgb(0x4A82C3),
            rgb(0x69797E),
        ],
    }
}

pub fn palette(skin: Theme, dark: bool) -> Palette {
    let dark = dark && supports_dark(skin);
    match (skin, dark) {
        (Theme::Luna, _) => Palette {
            dark: false,
            chrome: rgb(0xECE9D8),
            menu_bar: rgb(0xECE9D8),
            canvas_bg: Color32::WHITE,
            panel_bg: rgb(0xF4F3EE),
            text: Color32::BLACK,
            subtle: rgb(0x444444),
            border: rgb(0x7F9DB9),
            sel_bg: rgb(0x316AC5),
            sel_fg: Color32::WHITE,
            hover: rgb(0xE8F1FD),
            menu_bg: Color32::WHITE,
            menu_hl: rgb(0x316AC5),
            menu_hl_text: Color32::WHITE,
            status_bg: rgb(0xECE9D8),
            accent: rgb(0x316AC5),
            error: rgb(0xA00000),
            radius: 3,
        },
        (Theme::Phantom, true) => Palette {
            dark: true,
            chrome: rgb(0x0A0A0C),
            menu_bar: rgb(0x0A0A0C),
            canvas_bg: rgb(0x0A0A0C),
            panel_bg: rgb(0x141418),
            text: Color32::WHITE,
            subtle: rgb(0xB8B8C0),
            border: Color32::WHITE,
            sel_bg: rgb(0xD90416),
            sel_fg: Color32::WHITE,
            hover: rgb(0xFF1F33),
            menu_bg: rgb(0x141418),
            menu_hl: rgb(0xD90416),
            menu_hl_text: Color32::WHITE,
            status_bg: rgb(0x141418),
            accent: rgb(0xD90416),
            error: rgb(0xFF1F33),
            radius: 0,
        },
        (Theme::Phantom, false) => Palette {
            dark: false,
            chrome: rgb(0xF5F5F5),
            menu_bar: rgb(0xF5F5F5),
            canvas_bg: rgb(0xF5F5F5),
            panel_bg: Color32::WHITE,
            text: rgb(0x0A0A0C),
            subtle: rgb(0x4A4A52),
            border: rgb(0x0A0A0C),
            sel_bg: rgb(0xD90416),
            sel_fg: Color32::WHITE,
            hover: rgb(0xFF1F33),
            menu_bg: Color32::WHITE,
            menu_hl: rgb(0xD90416),
            menu_hl_text: Color32::WHITE,
            status_bg: Color32::WHITE,
            accent: rgb(0xD90416),
            error: rgb(0xD90416),
            radius: 0,
        },
        (Theme::Macos, false) => Palette {
            dark: false,
            chrome: rgb(0xECECEC),
            menu_bar: rgb(0xF4F4F5),
            canvas_bg: Color32::WHITE,
            panel_bg: rgb(0xE8E8EC),
            text: rgb(0x1D1D1F),
            subtle: rgb(0x6E6E73),
            border: rgb(0xD1D1D6),
            sel_bg: rgb(0x2D6FE4),
            sel_fg: Color32::WHITE,
            hover: rgb(0xEAEAEF),
            menu_bg: rgb(0xF2F2F3),
            menu_hl: rgb(0x2D6FE4),
            menu_hl_text: Color32::WHITE,
            status_bg: rgb(0xF4F4F5),
            accent: rgb(0x2D6FE4),
            error: rgb(0xD70015),
            radius: 6,
        },
        (Theme::Macos, true) => Palette {
            dark: true,
            chrome: rgb(0x232325),
            menu_bar: rgb(0x2C2C2E),
            canvas_bg: rgb(0x1A1A1C),
            panel_bg: rgb(0x242426),
            text: rgb(0xEBEBF0),
            subtle: rgb(0x98989D),
            border: rgb(0x3D3D40),
            sel_bg: rgb(0x2D6FE4),
            sel_fg: Color32::WHITE,
            hover: rgb(0x323236),
            menu_bg: rgb(0x2C2C2E),
            menu_hl: rgb(0x2D6FE4),
            menu_hl_text: Color32::WHITE,
            status_bg: rgb(0x252527),
            accent: rgb(0x2D6FE4),
            error: rgb(0xFF6961),
            radius: 6,
        },
        (_, true) => Palette {
            dark: true,
            chrome: rgb(0x202020),
            menu_bar: rgb(0x1F1F1F),
            canvas_bg: rgb(0x141414),
            panel_bg: rgb(0x242424),
            text: rgb(0xE8E8E8),
            subtle: rgb(0xA8A8A8),
            border: rgb(0x3A3A3A),
            sel_bg: rgb(0x0078D7),
            sel_fg: Color32::WHITE,
            hover: rgb(0x333333),
            menu_bg: rgb(0x2B2B2B),
            menu_hl: rgb(0x414141),
            menu_hl_text: Color32::WHITE,
            status_bg: rgb(0x1F1F1F),
            accent: rgb(0x0078D7),
            error: rgb(0xFF99A4),
            radius: 2,
        },
        (_, false) => Palette {
            dark: false,
            chrome: rgb(0xF3F3F3),
            menu_bar: rgb(0xFAFAFA),
            canvas_bg: Color32::WHITE,
            panel_bg: rgb(0xF9F9F9),
            text: rgb(0x1A1A1A),
            subtle: rgb(0x5A5A5A),
            border: rgb(0xD2D2D2),
            sel_bg: rgb(0x0078D7),
            sel_fg: Color32::WHITE,
            hover: rgb(0xE5F3FF),
            menu_bg: rgb(0xF2F2F2),
            menu_hl: rgb(0x91C9F7),
            menu_hl_text: Color32::BLACK,
            status_bg: rgb(0xF0F0F0),
            accent: rgb(0x0078D7),
            error: rgb(0xB00020),
            radius: 2,
        },
    }
}

pub fn load_fonts_async(ctx: egui::Context, skin: Theme) {
    std::thread::spawn(move || {
        load_fonts(&ctx, skin);
        ctx.request_repaint();
    });
}

pub fn load_fonts(ctx: &egui::Context, skin: Theme) {
    let mut fonts = FontDefinitions::default();
    let pattern = match skin {
        Theme::Luna => "Tahoma,Verdana,DejaVu Sans",
        Theme::Macos => "SF Pro Text,Inter,Cantarell,Noto Sans",
        _ => "Segoe UI,Selawik,Noto Sans",
    };
    if let Some(bytes) = system_font(pattern) {
        fonts
            .font_data
            .insert("skin-ui".into(), Arc::new(FontData::from_owned(bytes)));
        if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
            family.insert(0, "skin-ui".into());
        }
    }
    if skin == Theme::Phantom {
        crate::phantom::add_font(&mut fonts);
    }
    ctx.set_fonts(fonts);
}

fn system_font(pattern: &str) -> Option<Vec<u8>> {
    let out = Command::new("fc-match")
        .args(["-f", "%{file}", pattern])
        .output()
        .ok()?;
    let path = PathBuf::from(String::from_utf8(out.stdout).ok()?);
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if ext != "ttf" && ext != "otf" {
        return None;
    }
    if fs::metadata(&path).ok()?.len() > 20 * 1024 * 1024 {
        return None;
    }
    fs::read(path).ok()
}

pub fn palette_with_override(
    skin: Theme,
    dark: bool,
    custom: Option<&crate::active_theme::ActiveTheme>,
) -> Palette {
    let mut p = palette(skin, dark);
    let Some(active) = custom.filter(|t| t.use_custom_palette) else {
        return p;
    };
    let c = |s: &str, fallback: Color32| {
        crate::active_theme::parse_hex_color(s)
            .map(|[r, g, b]| Color32::from_rgb(r, g, b))
            .unwrap_or(fallback)
    };
    p.dark = active.color_mode == "dark";
    p.chrome = c(&active.palette.surface, p.chrome);
    p.menu_bar = c(&active.palette.surface_alt, p.menu_bar);
    p.panel_bg = p.menu_bar;
    p.menu_bg = p.menu_bar;
    p.status_bg = p.menu_bar;
    p.canvas_bg = c(&active.palette.canvas, p.canvas_bg);
    p.text = c(&active.palette.text, p.text);
    p.subtle = c(&active.palette.subtle, p.subtle);
    p.border = c(&active.palette.border, p.border);
    p.accent = c(&active.palette.accent, p.accent);
    p.sel_bg = p.accent;
    p.hover = p.accent;
    p.menu_hl = p.accent;
    p.sel_fg = c(&active.palette.accent_text, p.sel_fg);
    p.menu_hl_text = p.sel_fg;
    p.error = c(&active.palette.error, p.error);
    p.radius = active.palette.corner_radius;
    p
}

pub fn apply_visuals(ctx: &egui::Context, skin: Theme, dark: bool) {
    apply_visuals_with_palette(ctx, skin, palette(skin, dark));
}

pub fn apply_visuals_with_palette(ctx: &egui::Context, skin: Theme, p: Palette) {
    let mut visuals = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let radius = CornerRadius::same(p.radius);
    for w in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        w.fg_stroke.color = p.text;
        w.corner_radius = radius;
        w.expansion = 0.0;
    }
    visuals.panel_fill = p.chrome;
    visuals.window_fill = p.panel_bg;
    visuals.extreme_bg_color = p.canvas_bg;
    visuals.faint_bg_color = p.panel_bg;
    visuals.selection.bg_fill = p.sel_bg;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.sel_fg);
    visuals.window_stroke = Stroke::new(1.0_f32, p.border);
    if skin == Theme::Phantom {
        phantom_visuals(&mut visuals, &p);
    }
    visuals.popup_shadow = Shadow {
        offset: [2, 3],
        blur: 6,
        spread: 0,
        color: Color32::from_black_alpha(if p.dark { 110 } else { 45 }),
    };
    ctx.set_visuals(visuals);
    let size = if skin == Theme::Luna { 12.0 } else { 13.0 };
    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.button_padding = egui::vec2(8.0, 3.0);
        style.interaction.selectable_labels = false;
        style.interaction.tooltip_delay = 0.1;
        for (text_style, font) in style.text_styles.iter_mut() {
            match text_style {
                TextStyle::Body | TextStyle::Button => font.size = size,
                TextStyle::Small => font.size = size - 2.0,
                TextStyle::Heading => font.size = size + 3.0,
                _ => {}
            }
        }
    });
}

/// Hard-contour noir styling: square corners, 1 px borders, red selection.
fn phantom_visuals(visuals: &mut egui::Visuals, p: &Palette) {
    let hard = Stroke::new(1.0_f32, p.border);
    visuals.window_corner_radius = CornerRadius::ZERO;
    visuals.menu_corner_radius = CornerRadius::ZERO;
    visuals.window_shadow = Shadow {
        offset: [6, 6],
        blur: 0,
        spread: 0,
        color: p.sel_bg,
    };
    visuals.popup_shadow = Shadow::NONE;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.noninteractive.bg_stroke = hard;
    visuals.widgets.noninteractive.bg_fill = p.panel_bg;
    for w in [&mut visuals.widgets.inactive, &mut visuals.widgets.open] {
        w.bg_fill = p.panel_bg;
        w.weak_bg_fill = p.panel_bg;
        w.bg_stroke = hard;
        w.corner_radius = CornerRadius::ZERO;
    }
    let hovered = &mut visuals.widgets.hovered;
    hovered.bg_fill = p.hover;
    hovered.weak_bg_fill = p.hover;
    hovered.bg_stroke = Stroke::new(2.0_f32, p.border);
    hovered.fg_stroke.color = Color32::WHITE;
    hovered.corner_radius = CornerRadius::ZERO;
    let active = &mut visuals.widgets.active;
    active.bg_fill = p.accent;
    active.weak_bg_fill = p.accent;
    active.bg_stroke = Stroke::new(2.0_f32, if p.dark { Color32::WHITE } else { p.border });
    active.fg_stroke.color = Color32::WHITE;
    active.corner_radius = CornerRadius::ZERO;
}

pub fn menu_bar_style(skin: Theme, dark: bool) -> StyleModifier {
    let p = palette(skin, dark);
    StyleModifier::from(move |style: &mut Style| {
        egui::containers::menu::menu_style(style);
        style.spacing.button_padding = egui::vec2(6.0, 2.0);
        style.spacing.item_spacing.x = 0.0;
        let w = &mut style.visuals.widgets;
        for v in [&mut w.hovered, &mut w.open, &mut w.active] {
            v.weak_bg_fill = p.menu_hl;
            v.bg_fill = p.menu_hl;
            v.bg_stroke = Stroke::NONE;
            v.fg_stroke.color = p.menu_hl_text;
            v.corner_radius = CornerRadius::same(0);
        }
        w.inactive.fg_stroke.color = p.text;
    })
}

pub fn menu_popup_style(skin: Theme, dark: bool) -> StyleModifier {
    let p = palette(skin, dark);
    StyleModifier::from(move |style: &mut Style| {
        egui::containers::menu::menu_style(style);
        style.visuals.window_fill = p.menu_bg;
        style.visuals.window_stroke = Stroke::new(1.0_f32, p.border);
        style.visuals.menu_corner_radius =
            CornerRadius::same(if skin == Theme::Macos { 7 } else { 0 });
        style.spacing.menu_width = 210.0;
        let w = &mut style.visuals.widgets;
        for v in [&mut w.hovered, &mut w.open, &mut w.active] {
            v.weak_bg_fill = p.menu_hl;
            v.bg_fill = p.menu_hl;
            v.bg_stroke = Stroke::NONE;
            v.fg_stroke.color = p.menu_hl_text;
            v.corner_radius = CornerRadius::same(if skin == Theme::Macos { 4 } else { 0 });
        }
        w.inactive.fg_stroke.color = p.text;
        w.noninteractive.fg_stroke.color = p.text;
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_palettes_only_where_supported() {
        assert!(palette(Theme::Windows10, true).dark);
        assert!(palette(Theme::Macos, true).dark);
        assert!(!palette(Theme::Luna, true).dark, "XP had no dark mode");
        assert!(palette(Theme::Phantom, true).dark);
        assert!(!palette(Theme::Phantom, false).dark);
    }

    #[test]
    fn phantom_palette_matches_spec() {
        let d = palette(Theme::Phantom, true);
        assert_eq!(d.canvas_bg, rgb(0x0A0A0C));
        assert_eq!(d.panel_bg, rgb(0x141418));
        assert_eq!(d.border, Color32::WHITE);
        assert_eq!(d.sel_bg, rgb(0xD90416));
        assert_eq!(d.sel_fg, Color32::WHITE);
        assert_eq!(d.subtle, rgb(0xB8B8C0));
        let l = palette(Theme::Phantom, false);
        assert_eq!(l.canvas_bg, rgb(0xF5F5F5));
        assert_eq!(l.panel_bg, Color32::WHITE);
        assert_eq!(l.border, rgb(0x0A0A0C));
        assert_eq!(l.text, rgb(0x0A0A0C));
        assert_eq!(l.subtle, rgb(0x4A4A52));
        assert_eq!((d.radius, l.radius), (0, 0));
    }

    #[test]
    fn phantom_visuals_are_square_and_red() {
        for dark in [true, false] {
            let ctx = egui::Context::default();
            apply_visuals(&ctx, Theme::Phantom, dark);
            let v = ctx.style().visuals.clone();
            assert_eq!(v.selection.bg_fill, rgb(0xD90416));
            assert_eq!(v.widgets.active.bg_fill, rgb(0xD90416));
            assert_eq!(v.widgets.inactive.corner_radius, CornerRadius::ZERO);
            assert_eq!(v.widgets.hovered.corner_radius, CornerRadius::ZERO);
            assert_eq!(v.window_corner_radius, CornerRadius::ZERO);
            assert_eq!(v.panel_fill, palette(Theme::Phantom, dark).chrome);
            assert!(v.widgets.inactive.bg_stroke.width >= 1.0);
        }
    }
}
