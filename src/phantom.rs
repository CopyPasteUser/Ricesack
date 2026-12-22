//! Shared noir-comic toolkit for the Phantom skin: own window frame with a cut
//! title plate, slanted buttons and tags, paper cards, stars and the display
//! font. All shapes are original and painted in code. The same file is used by
//! every small Riceware app, so keep it free of app-specific parts.
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontFamily, FontId, Id, LayerId, Mesh, Order, Painter, Pos2,
    Rect, Response, Sense, Shape, Stroke, StrokeKind, UiBuilder, Vec2, ViewportCommand, WidgetInfo,
    WidgetType, pos2, vec2, viewport::ResizeDirection,
};
use std::sync::Arc;

pub const INK: Color32 = Color32::from_rgb(0x0A, 0x0A, 0x0C);
pub const COAL: Color32 = Color32::from_rgb(0x1B, 0x1B, 0x20);
pub const PAPER: Color32 = Color32::WHITE;
pub const RED: Color32 = Color32::from_rgb(0xD9, 0x04, 0x16);
pub const RED_HOT: Color32 = Color32::from_rgb(0xFF, 0x1F, 0x33);
pub const MUTED: Color32 = Color32::from_rgb(0x8C, 0x8C, 0x96);
/// Horizontal lean of buttons and tags.
pub const SKEW: f32 = 8.0;
pub const CAPTION_H: f32 = 48.0;
/// Space the window frame takes from the content at the sides and the bottom.
pub const EDGE: i8 = 5;

// --- fonts -----------------------------------------------------------------

fn family() -> FontFamily {
    FontFamily::Name("phantom-display".into())
}

/// Add the poster font; called while the skin's fonts are assembled.
pub fn add_font(fonts: &mut egui::FontDefinitions) {
    let bytes = [
        "/usr/share/fonts/truetype/ricebowl-phantom/Anton-Regular.ttf",
        "/usr/lib/ricebowl-wayland/assets/fonts/phantom/Anton-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
    ]
    .iter()
    .find_map(|path| std::fs::read(path).ok());
    let mut chain = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if let Some(bytes) = bytes {
        fonts.font_data.insert(
            "phantom-display".into(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        chain.insert(0, "phantom-display".into());
    }
    fonts.families.insert(family(), chain);
}

/// Poster font, or the UI font until the fonts are loaded.
pub fn font(ctx: &egui::Context, size: f32) -> FontId {
    let ready = ctx.fonts(|f| f.definitions().families.contains_key(&family()));
    FontId::new(
        size,
        if ready {
            family()
        } else {
            FontFamily::Proportional
        },
    )
}

/// Poster font at `size`, or smaller so that `text` fits into `width`.
pub fn fitted(ctx: &egui::Context, text: &str, size: f32, width: f32) -> FontId {
    let natural = text_width(ctx, text, font(ctx, size)).max(1.0);
    font(ctx, (size * (width / natural).min(1.0)).max(9.0).floor())
}

/// One line of text, shortened with an ellipsis; returns the painted rect.
pub fn text(
    painter: &Painter,
    pos: Pos2,
    anchor: Align2,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
) -> Rect {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping {
        max_width: max_width.max(8.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let galley = painter.layout_job(job);
    let rect = anchor.anchor_size(pos, galley.size());
    painter.galley(rect.min, galley, color);
    rect
}

pub fn text_width(ctx: &egui::Context, text: &str, font: FontId) -> f32 {
    ctx.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font, PAPER).size().x)
}

// --- shapes ----------------------------------------------------------------

/// Parallelogram whose top edge is shifted right by `skew`.
pub fn slant(rect: Rect, skew: f32) -> Vec<Pos2> {
    vec![
        pos2(rect.left() + skew, rect.top()),
        rect.right_top(),
        pos2(rect.right() - skew, rect.bottom()),
        rect.left_bottom(),
    ]
}

/// Unevenly cut sheet: all corners stay inside `rect`.
fn cut(rect: Rect) -> Vec<Pos2> {
    vec![
        rect.left_top() + vec2(4.0, 3.0),
        rect.right_top(),
        rect.right_bottom() - vec2(5.0, 0.0),
        rect.left_bottom() - vec2(0.0, 3.0),
    ]
}

pub fn quad(painter: &Painter, points: Vec<Pos2>, fill: Color32, line: Stroke) {
    painter.add(Shape::convex_polygon(points, fill, line));
}

pub fn star(painter: &Painter, center: Pos2, outer: f32, fill: Color32, line: Stroke) {
    let points: Vec<Pos2> = (0..10)
        .map(|i| {
            let angle = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0 + 0.16;
            let radius = if i % 2 == 0 { outer } else { outer * 0.45 };
            center + vec2(angle.cos(), angle.sin()) * radius
        })
        .collect();
    // A star is not convex: fan it out from its centre.
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, fill);
    for (i, point) in points.iter().enumerate() {
        mesh.colored_vertex(*point, fill);
        mesh.add_triangle(0, 1 + i as u32, 1 + (i as u32 + 1) % 10);
    }
    painter.add(Shape::mesh(mesh));
    if line.width > 0.0 {
        painter.add(Shape::closed_line(points, line));
    }
}

/// Paper card with a crimson offset shadow. Keep content ~10 px inside.
pub fn card(painter: &Painter, rect: Rect, fill: Color32, line: Color32) {
    let body = Rect::from_min_max(rect.min, rect.max - vec2(5.0, 5.0));
    quad(
        painter,
        cut(body.translate(vec2(5.0, 5.0))),
        RED,
        Stroke::NONE,
    );
    quad(painter, cut(body), fill, Stroke::new(2.5_f32, line));
}

/// Slanted label with its left centre at `pos`; returns its rect.
pub fn tag(
    painter: &Painter,
    pos: Pos2,
    label: &str,
    size: f32,
    fill: Color32,
    ink: Color32,
) -> Rect {
    let font = font(painter.ctx(), size);
    let label = label.to_uppercase();
    let width = text_width(painter.ctx(), &label, font.clone()) + 2.0 * SKEW + 8.0;
    let rect = Rect::from_min_size(pos - vec2(0.0, size * 0.85), vec2(width, size * 1.7));
    let line = if fill == INK { PAPER } else { INK };
    quad(painter, slant(rect, 6.0), fill, Stroke::new(2.0_f32, line));
    text(
        painter,
        rect.center(),
        Align2::CENTER_CENTER,
        &label,
        font,
        ink,
        width,
    );
    rect
}

/// Quiet star pattern for the page behind the cards.
pub fn backdrop(painter: &Painter, rect: Rect, dark: bool) {
    let (page, mark) = if dark {
        (INK, Color32::from_rgb(0x17, 0x17, 0x1C))
    } else {
        (
            Color32::from_rgb(0xF5, 0xF5, 0xF5),
            Color32::from_rgb(0xE6, 0xE6, 0xE9),
        )
    };
    let painter = painter.with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, page);
    let step = 86.0;
    for row in 0..=(rect.height() / step) as i32 + 1 {
        for col in 0..=(rect.width() / step) as i32 + 1 {
            let shift = if row % 2 == 0 { 0.0 } else { step / 2.0 };
            let at = rect.min + vec2(col as f32 * step + shift, row as f32 * step);
            star(
                &painter,
                at,
                12.0 + ((row * 7 + col * 5) % 4) as f32 * 7.0,
                mark,
                Stroke::NONE,
            );
        }
    }
}

/// Crimson band with a dot screen that fades to the left.
pub fn red_band(painter: &Painter, rect: Rect) {
    painter.rect_filled(rect, 0.0, RED);
    let dot = Color32::from_rgb(0xA8, 0x00, 0x10);
    let painter = painter.with_clip_rect(rect);
    for col in 0..34 {
        let x = rect.right() - col as f32 * 8.0;
        let r = 2.8 * (1.0 - col as f32 / 34.0);
        let mut y = rect.top() + if col % 2 == 0 { 2.0 } else { 6.0 };
        while y < rect.bottom() {
            painter.circle_filled(pos2(x, y), r, dot);
            y += 8.0;
        }
    }
}

// --- controls --------------------------------------------------------------

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Tone {
    /// Crimson: the main or the selected action.
    Main,
    /// Black plate, white line.
    Dark,
    /// White plate, black line.
    Light,
}

/// Paint the plate of a slanted button and return its body rect and ink colour.
/// The pressed plate moves onto its shadow.
pub fn plate(
    painter: &Painter,
    rect: Rect,
    resp: &Response,
    tone: Tone,
    enabled: bool,
) -> (Rect, Color32) {
    let hot = enabled && (resp.hovered() || resp.has_focus());
    let down = enabled && resp.is_pointer_button_down_on();
    let (fill, ink) = match (enabled, tone) {
        (false, _) => (COAL, MUTED),
        (true, Tone::Main) => (if hot { RED_HOT } else { RED }, PAPER),
        (true, _) if hot => (RED, PAPER),
        (true, Tone::Dark) => (INK, PAPER),
        (true, Tone::Light) => (PAPER, INK),
    };
    let body = Rect::from_min_max(rect.min, rect.max - vec2(3.0, 3.0));
    let skew = SKEW.min(rect.width() * 0.12);
    let shift = vec2(3.0, 3.0);
    let shadow = if fill == RED || fill == RED_HOT {
        INK
    } else {
        RED
    };
    if enabled {
        quad(
            painter,
            slant(body.translate(shift), skew),
            shadow,
            Stroke::NONE,
        );
    }
    let body = if down {
        body.translate(shift * 0.7)
    } else {
        body
    };
    let line = if fill == PAPER { INK } else { PAPER };
    let line = if enabled { line } else { MUTED };
    quad(painter, slant(body, skew), fill, Stroke::new(2.0_f32, line));
    (body, ink)
}

/// Slanted poster button, as wide as its label.
pub fn button(ui: &mut egui::Ui, label: &str, name: &str, tone: Tone, enabled: bool) -> Response {
    let font = font(ui.ctx(), 13.0);
    let caps = label.to_uppercase();
    let width = text_width(ui.ctx(), &caps, font.clone()) + 2.0 * SKEW + 15.0;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 28.0), sense);
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, name.to_owned()));
    let (body, ink) = plate(ui.painter(), rect, &resp, tone, enabled);
    text(
        ui.painter(),
        body.center(),
        Align2::CENTER_CENTER,
        &caps,
        font,
        ink,
        width,
    );
    resp
}

/// Dialog button: a poster button in the Phantom skin, egui's own otherwise.
/// `main` marks the action that confirms the dialog.
pub fn dialog_button(ui: &mut egui::Ui, own: bool, label: &str, main: bool) -> Response {
    if own {
        let tone = if main { Tone::Main } else { Tone::Dark };
        let enabled = ui.is_enabled();
        button(ui, label, label, tone, enabled)
    } else {
        ui.button(label)
    }
}

// --- window frame ----------------------------------------------------------

fn swallowed() -> Id {
    Id::new("phantom-release")
}

/// The compositor swallows the button release after a window move or resize;
/// call this from `App::raw_input_hook` so the pointer does not stay pressed.
pub fn fix_input(ctx: &egui::Context, raw: &mut egui::RawInput) {
    if ctx
        .data_mut(|d| d.remove_temp::<bool>(swallowed()))
        .is_some()
    {
        raw.events.push(egui::Event::PointerButton {
            pos: ctx.pointer_latest_pos().unwrap_or_default(),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        raw.events.push(egui::Event::PointerGone);
    }
}

/// Tell the compositor whether this app draws its own frame, and keep dialog
/// titles in the poster font while it is loaded. Call first in every frame.
pub fn sync_frame(ctx: &egui::Context, own: bool) {
    let title = if own {
        font(ctx, 1.0).family
    } else {
        FontFamily::Proportional
    };
    let style = egui::TextStyle::Heading;
    if ctx.style().text_styles[&style].family != title {
        ctx.style_mut(|s| {
            // Roomier dialogs than egui's default of 6 px.
            s.spacing.window_margin = egui::Margin::same(if own { 14 } else { 6 });
            if let Some(font) = s.text_styles.get_mut(&style) {
                font.family = title.clone();
            }
        });
    }
    let id = Id::new("phantom-own-frame");
    if ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false) != own {
        ctx.data_mut(|d| d.insert_temp(id, own));
        ctx.send_viewport_cmd(ViewportCommand::Decorations(!own));
    }
}

fn maximized(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

/// Title panel: `APP // detail` on a cut black plate, plus the window buttons.
/// The detail (often a file name) keeps its own spelling.
pub fn caption(ctx: &egui::Context, app: &str, detail: &str, german: bool) {
    egui::TopBottomPanel::top("phantom-caption")
        .exact_height(CAPTION_H)
        .frame(egui::Frame::NONE)
        .show_separator_line(false)
        .show(ctx, |ui| {
            let full = ui.max_rect();
            let area = ui.interact(full, Id::new("phantom-title"), Sense::click_and_drag());
            if area.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                ctx.data_mut(|d| d.insert_temp(swallowed(), true));
            }
            if area.double_clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized(ctx)));
            }
            let p = ui.painter();
            red_band(p, full);
            let app = app.to_uppercase();
            let big = font(ctx, 23.0);
            let mut first = app.chars();
            let initial = first.next().unwrap_or(' ').to_string();
            let rest = first.as_str().to_owned();
            let sep = if detail.is_empty() { "" } else { "  //  " };
            let rest_w = text_width(ctx, &rest, big.clone());
            let sep_w = text_width(ctx, sep, big.clone());
            let detail_w = text_width(ctx, detail, big.clone());
            let room = full.width() - 150.0;
            let head = 80.0 + rest_w;
            let detail_max = (room - head - sep_w - 34.0).max(0.0);
            let shown = !detail.is_empty() && detail_max > 40.0;
            let extra = if shown {
                sep_w + detail_w.min(detail_max)
            } else {
                0.0
            };
            let width = (head + extra + 34.0).min(room);
            let (l, t, b) = (full.left(), full.top(), full.bottom());
            let edge = vec![
                pos2(l, t),
                pos2(l + width, t),
                pos2(l + width - 20.0, b - 5.0),
                pos2(l, b),
            ];
            quad(
                p,
                edge.iter().map(|q| *q + vec2(6.0, 0.0)).collect(),
                PAPER,
                Stroke::NONE,
            );
            quad(p, edge, INK, Stroke::NONE);
            star(p, pos2(l + 26.0, t + 23.0), 14.0, PAPER, Stroke::NONE);
            star(p, pos2(l + 26.0, t + 23.0), 8.0, RED, Stroke::NONE);
            // Cut-out initial on a tilted crimson snippet.
            let box_c = pos2(l + 61.0, t + 22.0);
            let snippet = [(-13.0, -13.0), (12.0, -16.0), (14.0, 14.0), (-11.0, 16.0)];
            quad(
                p,
                snippet.iter().map(|(x, y)| box_c + vec2(*x, *y)).collect(),
                RED,
                Stroke::new(1.5_f32, PAPER),
            );
            let mid = t + 22.0;
            text(
                p,
                box_c,
                Align2::CENTER_CENTER,
                &initial,
                font(ctx, 25.0),
                PAPER,
                40.0,
            );
            let at = text(
                p,
                pos2(l + 79.0, mid),
                Align2::LEFT_CENTER,
                &rest,
                big.clone(),
                PAPER,
                rest_w + 2.0,
            );
            if shown {
                let at = text(
                    p,
                    pos2(at.right(), mid),
                    Align2::LEFT_CENTER,
                    sep,
                    big.clone(),
                    RED_HOT,
                    sep_w + 2.0,
                );
                text(
                    p,
                    pos2(at.right(), mid),
                    Align2::LEFT_CENTER,
                    detail,
                    big,
                    PAPER,
                    detail_max,
                );
            }
            window_buttons(ui, full, german);
        });
}

fn window_buttons(ui: &mut egui::Ui, full: Rect, german: bool) {
    let ctx = ui.ctx().clone();
    let (r, t) = (full.right(), full.top());
    let plate = |grow: f32| {
        vec![
            pos2(r - 122.0 - grow, t),
            pos2(r, t),
            pos2(r, t + 33.0 + grow * 0.6),
            pos2(r - 134.0 - grow * 1.2, t + 33.0 + grow * 0.6),
        ]
    };
    quad(ui.painter(), plate(4.0), PAPER, Stroke::NONE);
    quad(ui.painter(), plate(0.0), INK, Stroke::NONE);
    let large = maximized(&ctx);
    let names = if german {
        [
            "Minimieren",
            if large {
                "Wiederherstellen"
            } else {
                "Maximieren"
            },
            "Schließen",
        ]
    } else {
        [
            "Minimize",
            if large { "Restore" } else { "Maximize" },
            "Close",
        ]
    };
    for (index, name) in names.into_iter().enumerate() {
        let rect = Rect::from_min_size(
            pos2(r - 118.0 + index as f32 * 37.0, t + 3.0),
            vec2(35.0, 27.0),
        );
        let resp = ui.interact(rect, Id::new(("phantom-window", index)), Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
        let p = ui.painter();
        let hot = resp.hovered() || resp.has_focus();
        if hot {
            quad(
                p,
                slant(rect, 6.0),
                if index == 2 { PAPER } else { RED },
                Stroke::NONE,
            );
        }
        let c = rect.center();
        match index {
            0 => {
                p.rect_filled(
                    Rect::from_center_size(c + vec2(0.0, 6.0), vec2(15.0, 3.5)),
                    0.0,
                    PAPER,
                );
            }
            1 => {
                let frame = Rect::from_center_size(c, vec2(15.0, 13.0));
                p.rect_stroke(frame, 0.0, Stroke::new(2.8_f32, PAPER), StrokeKind::Inside);
            }
            _ => {
                for (width, color) in [(8.0_f32, PAPER), (4.0, RED)] {
                    for dir in [-1.0, 1.0] {
                        let d = vec2(7.0, 7.0 * dir);
                        p.line_segment([c - d, c + d], Stroke::new(width, color));
                    }
                }
            }
        }
        if resp.clicked() {
            ctx.send_viewport_cmd(match index {
                0 => ViewportCommand::Minimized(true),
                1 => ViewportCommand::Maximized(!large),
                _ => ViewportCommand::Close,
            });
        }
    }
}

/// Ink frame with a white inner line and the resize grips. Call last.
pub fn edges(ctx: &egui::Context) {
    if maximized(ctx) {
        return;
    }
    let full = ctx.content_rect();
    let id = Id::new("phantom-edges");
    let ui = egui::Ui::new(
        ctx.clone(),
        id,
        UiBuilder::new()
            .layer_id(LayerId::new(Order::Middle, id))
            .max_rect(full),
    );
    let p = ui.painter();
    p.rect_stroke(full, 0.0, Stroke::new(4.0_f32, INK), StrokeKind::Inside);
    p.rect_stroke(
        full.shrink(2.5),
        0.0,
        Stroke::new(1.5_f32, PAPER),
        StrokeKind::Inside,
    );
    use ResizeDirection as D;
    let (size, corner) = (full.size(), 12.0);
    let grip = |x: f32, y: f32, w: f32, h: f32| {
        Rect::from_min_size(full.min + vec2(x, y), Vec2::new(w, h))
    };
    let (w, h, e) = (size.x, size.y, 5.0);
    for (index, (rect, direction, cursor)) in [
        (grip(0.0, 0.0, w, e), D::North, CursorIcon::ResizeNorth),
        (grip(0.0, h - e, w, e), D::South, CursorIcon::ResizeSouth),
        (grip(0.0, 0.0, e, h), D::West, CursorIcon::ResizeWest),
        (grip(w - e, 0.0, e, h), D::East, CursorIcon::ResizeEast),
        (
            grip(0.0, 0.0, corner, corner),
            D::NorthWest,
            CursorIcon::ResizeNorthWest,
        ),
        (
            grip(w - corner, 0.0, corner, e),
            D::NorthEast,
            CursorIcon::ResizeNorthEast,
        ),
        (
            grip(0.0, h - corner, corner, corner),
            D::SouthWest,
            CursorIcon::ResizeSouthWest,
        ),
        (
            grip(w - corner, h - corner, corner, corner),
            D::SouthEast,
            CursorIcon::ResizeSouthEast,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let resp = ui.interact(rect, id.with(index), Sense::drag());
        if resp.hovered() {
            ctx.set_cursor_icon(cursor);
        }
        if resp.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
            ctx.data_mut(|d| d.insert_temp(swallowed(), true));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slanted_and_cut_shapes_stay_inside_their_rect() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(120.0, 30.0));
        for point in slant(rect, SKEW).into_iter().chain(cut(rect)) {
            assert!(rect.contains(point), "{point:?}");
        }
    }

    #[test]
    fn display_font_falls_back_until_loaded() {
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            assert_eq!(font(ctx, 12.0).family, FontFamily::Proportional);
        });
        let mut fonts = egui::FontDefinitions::default();
        add_font(&mut fonts);
        assert!(!fonts.families[&family()].is_empty());
        ctx.set_fonts(fonts);
        let _ = ctx.run(Default::default(), |ctx| {
            assert_eq!(font(ctx, 12.0).family, family());
        });
    }

    #[test]
    fn swallowed_release_is_sent_exactly_once() {
        let ctx = egui::Context::default();
        ctx.data_mut(|d| d.insert_temp(swallowed(), true));
        let mut raw = egui::RawInput::default();
        fix_input(&ctx, &mut raw);
        assert_eq!(raw.events.len(), 2);
        fix_input(&ctx, &mut raw);
        assert_eq!(raw.events.len(), 2);
    }
}
