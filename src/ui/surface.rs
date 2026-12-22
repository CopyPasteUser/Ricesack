//! The Phantom surface: noir-comic toolbar, path tags, list card, chart paint and status strip.
use super::*;
use crate::phantom::{self, COAL, INK, PAPER, RED, RED_HOT, SKEW, Tone};
use eframe::egui::{Shadow, Shape, text::LayoutJob, vec2};

/// Chart fills, ordered so that neighbours differ clearly in lightness.
const FILLS: [Color32; 8] = [
    RED,
    PAPER,
    Color32::from_rgb(0x6E, 0x05, 0x10),
    Color32::from_rgb(0x8C, 0x8C, 0x96),
    Color32::from_rgb(0x2A, 0x2A, 0x31),
    Color32::from_rgb(0xA8, 0x03, 0x12),
    Color32::from_rgb(0xD6, 0xD6, 0xDC),
    Color32::from_rgb(0x55, 0x55, 0x5E),
];
const OTHER_FILL: Color32 = Color32::from_rgb(0x3C, 0x3C, 0x44);

fn luminance(c: Color32) -> f32 {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// Ink or white, whichever reads better on `fill`.
fn label_color(fill: Color32) -> Color32 {
    let l = luminance(fill);
    if (l + 0.05) / (luminance(INK) + 0.05) > 1.05 / (l + 0.05) {
        INK
    } else {
        PAPER
    }
}

fn outline(p: Palette) -> Color32 {
    if p.dark { PAPER } else { INK }
}

/// Paper card with the crimson offset shadow.
pub(super) fn card_frame(p: Palette) -> egui::Frame {
    egui::Frame::NONE
        .fill(p.panel_bg)
        .stroke(Stroke::new(2.5_f32, p.border))
        .shadow(Shadow {
            offset: [6, 6],
            blur: 0,
            spread: 0,
            color: RED,
        })
}

pub(super) fn button_width(ctx: &egui::Context, label: &str) -> f32 {
    phantom::text_width(ctx, &label.to_uppercase(), phantom::font(ctx, 13.0)) + 2.0 * SKEW + 15.0
}

/// Slanted poster button whose accessible name keeps the normal spelling.
pub(super) fn button(ui: &mut Ui, label: &str, tone: Tone, enabled: bool) -> egui::Response {
    phantom::button(ui, label, label, tone, enabled)
}

/// Quiet star page behind the whole of `ui`.
pub(super) fn page(ui: &Ui, p: Palette) {
    phantom::backdrop(ui.painter(), ui.max_rect().expand(14.0), p.dark);
}

fn band(fill: Color32, x: i8, y: i8) -> egui::Frame {
    egui::Frame::NONE
        .fill(fill)
        .inner_margin(Margin::symmetric(x, y))
}

fn bottom_rule(ui: &Ui, color: Color32) {
    let r = ui.max_rect().expand2(vec2(20.0, 0.0));
    let y = ui.clip_rect().bottom() - 1.0;
    ui.painter()
        .hline(r.x_range(), y, Stroke::new(2.0_f32, color));
}

fn slanted(painter: &egui::Painter, rect: Rect, skew: f32, fill: Color32, line: Stroke) {
    phantom::quad(painter, phantom::slant(rect, skew), fill, line);
}

impl RicesackApp {
    pub(super) fn phantom_toolbar(&mut self, ctx: &egui::Context, act: &mut Actions) {
        let narrow = ctx.content_rect().width() < NARROW;
        egui::TopBottomPanel::top("rs-toolbar")
            .exact_height(46.0)
            .show_separator_line(false)
            .frame(band(INK, 14, 0))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = if narrow { 4.0 } else { 8.0 };
                    if button(ui, self.t("Scan Folder…"), Tone::Main, true).clicked() {
                        act.scan_dialog = true;
                    }
                    let home = home_dir().is_some();
                    if button(ui, self.t("Home"), Tone::Dark, home).clicked() {
                        act.scan_home = true;
                    }
                    let rescan = self.root_path.is_some();
                    if button(ui, self.t("Rescan"), Tone::Dark, rescan).clicked() {
                        act.rescan = true;
                    }
                    if let Phase::Scanning { cancelling, .. } = self.phase
                        && button(ui, self.t("Cancel"), Tone::Light, !cancelling).clicked()
                    {
                        act.cancel = true;
                    }
                    if narrow {
                        ui.add_space(6.0);
                        for (chart, key) in [(false, "List"), (true, "Chart")] {
                            let on = self.view.chart_on_narrow == chart;
                            let tone = if on { Tone::Main } else { Tone::Light };
                            if button(ui, self.t(key), tone, true).clicked() {
                                self.view.chart_on_narrow = chart;
                            }
                        }
                    } else {
                        let up = self.view.stack.len() > 1;
                        if button(ui, self.t("Up"), Tone::Dark, up).clicked() {
                            act.truncate = Some(self.view.stack.len() - 1);
                        }
                        ui.add_space(10.0);
                        for (mode, key) in [
                            (ChartMode::Treemap, "Treemap"),
                            (ChartMode::Sunburst, "Sunburst"),
                        ] {
                            let on = self.settings.view == mode;
                            let tone = if on { Tone::Main } else { Tone::Light };
                            if button(ui, self.t(key), tone, true).clicked() {
                                self.settings.view = mode;
                                self.save_settings();
                            }
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let more = button(ui, self.t("More"), Tone::Dark, true);
                        let pop_mod = skin::menu_popup_style(self.skin, self.dark);
                        egui::Popup::menu(&more).show(|ui| {
                            pop_mod.apply(ui.style_mut());
                            self.settings_menu_contents(ctx, ui);
                        });
                    });
                });
                bottom_rule(ui, RED);
            });
    }
}

/// One path segment as a slanted tag: crimson for the current folder, outlined when clickable.
pub(super) fn crumb(
    ui: &mut Ui,
    p: Palette,
    label: &str,
    current: bool,
    outside: bool,
) -> egui::Response {
    let font = FontId::proportional(13.0);
    let width = crumb_width(ui.ctx(), label);
    let sense = if current {
        Sense::hover()
    } else {
        Sense::click()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 24.0), sense);
    let hot = !current && (resp.hovered() || resp.has_focus());
    let fill = if current || hot { RED } else { p.panel_bg };
    let ink = if current || hot {
        PAPER
    } else if outside {
        p.subtle
    } else {
        p.text
    };
    let line = if outside { p.subtle } else { p.border };
    let body = rect.shrink(1.0);
    slanted(ui.painter(), body, 6.0, fill, Stroke::new(1.5_f32, line));
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, label, font, ink);
    resp.widget_info(|| {
        let kind = if current {
            WidgetType::Label
        } else {
            WidgetType::Button
        };
        WidgetInfo::labeled(kind, true, label)
    });
    resp
}

pub(super) fn crumb_width(ctx: &egui::Context, label: &str) -> f32 {
    phantom::text_width(ctx, label, FontId::proportional(13.0)) + 24.0
}

pub(super) fn crumb_separator(ui: &mut Ui) {
    ui.label(RichText::new("//").color(RED).strong());
}

/// Status line: segments separated by crimson slashes on ink.
pub(super) fn status(ui: &mut Ui, left: &[String], right: &[(String, bool)]) {
    let job = |parts: &mut dyn Iterator<Item = (&str, Color32)>| {
        let mut job = LayoutJob::default();
        let format = |color| egui::TextFormat::simple(FontId::proportional(11.5), color);
        for (i, (text, color)) in parts.enumerate() {
            if i > 0 {
                job.append("  //  ", 0.0, format(RED_HOT));
            }
            job.append(text, 0.0, format(color));
        }
        job
    };
    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
        if !right.is_empty() {
            ui.label(job(&mut right.iter().map(|(t, error)| {
                (t.as_str(), if *error { RED_HOT } else { phantom::MUTED })
            })));
            ui.add_space(8.0);
        }
        ui.with_layout(egui::Layout::left_to_right(Align::Center), |ui| {
            let left = job(&mut left.iter().map(|t| (t.as_str(), PAPER)));
            ui.add(egui::Label::new(left).truncate());
        });
    });
}

pub(super) fn list(ui: &mut Ui, env: Env, res: &ScanResult, view: &mut View, act: &mut Actions) {
    let p = env.p;
    let g = env.german();
    let tree = &res.tree;
    let cur = view.cur();
    let node = tree.node(cur);
    ui.add(
        egui::Label::new(
            RichText::new(list_title(res, view))
                .color(p.text)
                .size(15.0),
        )
        .truncate(),
    );
    ui.add(
        egui::Label::new(
            RichText::new(list_summary(env, tree, cur))
                .color(p.subtle)
                .small(),
        )
        .truncate(),
    );
    ui.add_space(4.0);
    if button(ui, env.t("Open in file manager"), Tone::Dark, true).clicked() {
        act.open = Some(view.selected);
    }
    ui.add_space(8.0);

    // Column headers (click to sort) on an ink strip.
    let width = ui.available_width();
    let (hrect, _) = ui.allocate_exact_size(vec2(width, 26.0), Sense::hover());
    let c = cols(hrect.left(), hrect.right());
    slanted(
        ui.painter(),
        hrect,
        6.0,
        INK,
        Stroke::new(1.0_f32, p.border),
    );
    let font = phantom::font(ui.ctx(), 13.0);
    let mid = hrect.center().y;
    let headers = [
        (Some(SortKey::Name), "Name", Some(c.name)),
        (None, "Share", Some(c.pct)),
        (Some(SortKey::Size), "Size", Some(c.size)),
        (Some(SortKey::Files), "Files", c.files),
    ];
    for (key, label, span) in headers {
        let Some((x0, x1)) = span else { continue };
        let name = env.t(label);
        let left = key == Some(SortKey::Name);
        let active = key.is_some() && key == Some(view.key);
        let mut color = if active { PAPER } else { phantom::MUTED };
        if let Some(key) = key {
            let cell = Rect::from_min_max(
                Pos2::new(x0 - if left { 14.0 } else { 0.0 }, hrect.top()),
                Pos2::new(x1, hrect.bottom()),
            );
            let resp = ui.interact(cell, ui.id().with(("hdr", label)), Sense::click());
            resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
            if resp.hovered() || resp.has_focus() {
                color = PAPER;
            }
            if resp.clicked() {
                view.sort_by(key);
            }
        }
        let (at, align) = if left {
            (x0, Align2::LEFT_CENTER)
        } else if key.is_some() {
            (x1 - 12.0, Align2::RIGHT_CENTER)
        } else {
            (x1, Align2::RIGHT_CENTER)
        };
        let text = ui.painter().text(
            Pos2::new(at, mid),
            align,
            name.to_uppercase(),
            font.clone(),
            color,
        );
        if active {
            let x = if left { text.right() + 9.0 } else { x1 - 5.0 };
            paint_sort_arrow(ui.painter(), Pos2::new(x, mid), view.asc, RED_HOT);
        }
    }
    ui.add_space(3.0);

    let mut rows = Rows::new(view);
    let Some(order) = &view.order else { return };
    if order.ids.is_empty() {
        ui.add_space(12.0);
        ui.label(RichText::new(env.t("Empty folder")).color(p.subtle));
        return;
    }
    ui.spacing_mut().item_spacing.y = 0.0;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_rows(ui, ROW_H, order.ids.len(), |ui, range| {
            for &id in &order.ids[range] {
                let n = tree.node(id);
                let (rect, resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
                let is_sel = rows.selected == Some(id);
                let lit = is_sel || resp.hovered() || rows.hover == Some(id);
                if lit {
                    let line = if is_sel {
                        Stroke::new(2.0_f32, outline(p))
                    } else {
                        Stroke::NONE
                    };
                    slanted(ui.painter(), rect.shrink(1.0), 7.0, RED, line);
                }
                let fg = if lit { PAPER } else { p.text };
                let sub = if lit { PAPER } else { p.subtle };
                let c = cols(rect.left(), rect.right());
                // Folders get a solid marker, files an outlined one.
                let mark = Rect::from_center_size(
                    Pos2::new(rect.left() + 14.0, rect.center().y),
                    vec2(10.0, 11.0),
                );
                let mark_color = if lit { PAPER } else { RED };
                if n.kind() == Kind::File {
                    let line = Stroke::new(1.5_f32, mark_color);
                    slanted(ui.painter(), mark, 3.0, Color32::TRANSPARENT, line);
                } else {
                    slanted(ui.painter(), mark, 3.0, mark_color, Stroke::NONE);
                }
                let label = node_label(env, tree, id);
                let (galley, cut) = elided(
                    ui.painter(),
                    &label,
                    FontId::proportional(13.0),
                    if n.kind() == Kind::Other { sub } else { fg },
                    c.name.1 - c.name.0,
                );
                ui.painter().galley(
                    Pos2::new(c.name.0, rect.center().y - galley.size().y / 2.0),
                    galley,
                    fg,
                );
                let frac = if node.size > 0 {
                    n.size as f64 / node.size as f64
                } else {
                    0.0
                };
                if let Some(b) = c.bar {
                    let track = Rect::from_min_max(
                        Pos2::new(b.0, rect.center().y - 4.0),
                        Pos2::new(b.1, rect.center().y + 4.0),
                    );
                    let back = if lit {
                        INK
                    } else if p.dark {
                        COAL
                    } else {
                        Color32::from_rgb(0xD6, 0xD6, 0xDC)
                    };
                    slanted(ui.painter(), track, 4.0, back, Stroke::NONE);
                    if frac > 0.0 {
                        let w = (track.width() * frac as f32).max(5.0);
                        let fill = Rect::from_min_size(track.min, vec2(w, track.height()));
                        let color = if lit { PAPER } else { RED };
                        slanted(ui.painter(), fill, 4.0, color, Stroke::NONE);
                    }
                }
                let small = FontId::proportional(12.0);
                let cell = |x: f32, text: String, color: Color32| {
                    ui.painter().text(
                        Pos2::new(x, rect.center().y),
                        Align2::RIGHT_CENTER,
                        text,
                        small.clone(),
                        color,
                    );
                };
                cell(c.pct.1, format_percent(frac, g), sub);
                cell(c.size.1, format_size(n.size, g), fg);
                if let Some(f) = c.files {
                    cell(f.1 - 4.0, format_count(tree.files(id), g), sub);
                }
                rows.events(ui, env, tree, id, &label, cut, resp, act);
            }
        });
    rows.finish(view);
}

/// A treemap tile; `rank` is its position by size, so neighbours get different fills.
#[allow(clippy::too_many_arguments)]
pub(super) fn tile(
    painter: &egui::Painter,
    env: Env,
    r: Rect,
    rank: usize,
    other: bool,
    hot: bool,
    label: &str,
    size: &str,
) {
    let fill = if other { OTHER_FILL } else { FILLS[rank % 8] };
    painter.rect_filled(r, 0.0, fill);
    painter.rect_stroke(
        r,
        0.0,
        Stroke::new(2.0_f32, outline(env.p)),
        StrokeKind::Inside,
    );
    if hot {
        painter.rect_stroke(r, 0.0, Stroke::new(5.0_f32, RED_HOT), StrokeKind::Inside);
        painter.rect_stroke(
            r.shrink(5.0),
            0.0,
            Stroke::new(2.0_f32, PAPER),
            StrokeKind::Inside,
        );
    }
    if r.width() > 40.0 && r.height() > 30.0 {
        let ink = label_color(fill);
        let clip = painter.with_clip_rect(r.shrink(3.0));
        let max_w = r.width() - 22.0;
        let (name, _) = elided(painter, label, FontId::proportional(12.5), ink, max_w);
        clip.galley(
            r.left_top() + vec2(12.0, 19.0 - name.size().y / 2.0),
            name,
            ink,
        );
        if r.height() > 54.0 {
            let size = painter.layout_no_wrap(size.to_owned(), FontId::proportional(11.0), ink);
            if size.size().x <= max_w {
                clip.galley(
                    r.left_top() + vec2(12.0, 36.0 - size.size().y / 2.0),
                    size,
                    ink,
                );
            }
        }
    }
}

/// Fill of a sunburst arc: the branch's colour, shaded per ring and alternating between
/// neighbouring arcs.
pub(super) fn arc_fill(branch: usize, depth: usize, index: usize, other: bool) -> Color32 {
    let base = if other { OTHER_FILL } else { FILLS[branch % 8] };
    if depth <= 1 {
        return base;
    }
    let shaded = base.lerp_to_gamma(INK, 0.22 * (depth - 1) as f32);
    if index.is_multiple_of(2) {
        shaded
    } else {
        shaded.lerp_to_gamma(PAPER, 0.16)
    }
}

/// Closed contour of a ring sector.
pub(super) fn arc_outline(
    painter: &egui::Painter,
    center: Pos2,
    (r0, r1): (f32, f32),
    (a0, a1): (f32, f32),
    stroke: Stroke,
) {
    let steps = ((a1 - a0).abs() * 18.0).ceil().clamp(4.0, 64.0) as usize;
    let at = |r: f32, i: usize| {
        let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
        center + vec2(a.cos(), a.sin()) * r
    };
    let points = (0..=steps)
        .map(|i| at(r1, i))
        .chain((0..=steps).rev().map(|i| at(r0, i)))
        .collect();
    painter.add(Shape::closed_line(points, stroke));
}

/// The sunburst's centre: folder name and size on an ink disc.
pub(super) fn hub(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    hot: bool,
    name: &str,
    size: &str,
) {
    painter.circle(
        center,
        radius - 3.0,
        if hot { RED } else { INK },
        Stroke::new(2.5_f32, PAPER),
    );
    let max_w = radius * 1.5;
    // A small disc only has room for the size.
    let named = radius >= 40.0;
    if named {
        let (name, _) = elided(painter, name, FontId::proportional(11.5), PAPER, max_w);
        painter.galley(center - vec2(name.size().x / 2.0, 18.0), name, PAPER);
    }
    let font = phantom::fitted(painter.ctx(), size, 20.0, max_w);
    let drop = if named { 11.0 } else { 0.0 };
    painter.text(
        center + vec2(0.0, drop),
        Align2::CENTER_CENTER,
        size,
        font,
        PAPER,
    );
}

pub(super) fn toast(painter: &egui::Painter, screen: Rect, msg: &str) {
    let font = FontId::proportional(12.5);
    let width = phantom::text_width(painter.ctx(), msg, font.clone()) + 36.0;
    let pill = Rect::from_center_size(
        Pos2::new(screen.center().x, screen.bottom() - 50.0),
        vec2(width.min(screen.width() - 24.0), 30.0),
    );
    slanted(
        painter,
        pill.translate(vec2(4.0, 4.0)),
        8.0,
        RED,
        Stroke::NONE,
    );
    slanted(painter, pill, 8.0, INK, Stroke::new(2.0_f32, PAPER));
    painter
        .with_clip_rect(pill)
        .text(pill.center(), Align2::CENTER_CENTER, msg, font, PAPER);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chart_labels_stay_readable_on_every_fill() {
        for fill in FILLS.into_iter().chain([OTHER_FILL]) {
            let (a, b) = (luminance(fill), luminance(label_color(fill)));
            let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
            assert!(ratio >= 4.5, "{fill:?}: {ratio}");
        }
    }
}
