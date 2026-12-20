//! The egui front end for RiceSack: interactive Treemap & Sunburst across 3 skins.
//!
//! * Windows 10: flat top toolbar, breadcrumb bar, split list + chart, status bar.
//! * Luna: XP beige menu bar, toolbar, sunken split panel, status bar.
//! * Meridian (Mac): unified rounded top bar (`Treemap | Sunburst`), left breakdown sidebar, chart.
use crate::{
    config::{self, Appearance, ChartMode, Language, Settings, Theme},
    i18n::{Lang, shortcut_label, tr},
    layout::{self, SunburstArc},
    scan::{self, DiskNode, ScanEvent, ScanHandle},
    skin::{self, Palette, rgb},
    system_scheme,
};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Key, Margin, Modifiers, Pos2, Rect,
    RichText, Sense, Stroke, StrokeKind, Vec2, WidgetInfo, WidgetType,
};
use std::{
    f32::consts::FRAC_PI_2,
    fs,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

enum Dialog {
    Open(DirBrowser),
    About,
    Shortcuts,
}

struct DirBrowser {
    dir: PathBuf,
    dir_text: String,
    entries: Vec<String>,
}

impl DirBrowser {
    fn new(dir: PathBuf) -> Self {
        let mut b = Self {
            dir_text: String::new(),
            dir,
            entries: Vec::new(),
        };
        b.refresh();
        b
    }

    fn refresh(&mut self) {
        self.dir_text = self.dir.display().to_string();
        let mut list: Vec<String> = fs::read_dir(&self.dir)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                (!name.starts_with('.') && e.path().is_dir()).then_some(name)
            })
            .collect();
        list.sort_by_key(|a| a.to_lowercase());
        self.entries = list;
    }

    fn enter(&mut self, next: PathBuf) {
        self.dir = next;
        self.refresh();
    }
}

pub struct RicesackApp {
    pub settings: Settings,
    pub lang: Lang,
    pub skin: Theme,
    pub dark: bool,
    system_dark: Option<bool>,
    initial_scheme_rx: Option<mpsc::Receiver<Option<bool>>>,
    _scheme_watcher: system_scheme::Watcher,

    root_path: PathBuf,
    tree: Option<DiskNode>,
    nav_stack: Vec<usize>,
    scan: Option<ScanHandle>,
    hovered_path: Option<Vec<usize>>,

    dialog: Option<Dialog>,
    toast: Option<(String, Instant)>,
    icon_tex: Option<egui::TextureHandle>,
    bench_started: Option<Instant>,
}

pub fn app_icon() -> Option<egui::IconData> {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icons/ricesack-128.png")).ok()
}

impl RicesackApp {
    pub fn new(ctx: &egui::Context, settings: Settings, dir: Option<PathBuf>) -> Self {
        let lang = Lang::resolve(settings.language);
        let skin = settings.theme.resolve(config::detect_rice());
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        skin::load_fonts_async(ctx.clone(), skin);
        let system_dark = config::env_prefers_dark(|k| std::env::var(k).ok());
        let (scheme_tx, initial_scheme_rx) = mpsc::channel();
        let scheme_ctx = ctx.clone();
        std::thread::spawn(move || {
            let detected = system_scheme::current();
            let _ = scheme_tx.send(detected);
            scheme_ctx.request_repaint();
        });
        let dark = Self::compute_dark(skin, settings.appearance, system_dark, ctx);
        skin::apply_visuals(ctx, skin, dark);
        let root_path = dir
            .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."));
        let scan = Some(ScanHandle::spawn(root_path.clone(), ctx.clone()));
        Self {
            settings,
            lang,
            skin,
            dark,
            system_dark,
            initial_scheme_rx: Some(initial_scheme_rx),
            _scheme_watcher: system_scheme::Watcher::start(ctx.clone()),
            root_path,
            tree: None,
            nav_stack: Vec::new(),
            scan,
            hovered_path: None,
            dialog: None,
            toast: None,
            icon_tex: None,
            bench_started: None,
        }
    }

    pub fn enable_first_frame_bench(&mut self, started_at: Instant) {
        self.bench_started = Some(started_at);
    }

    fn compute_dark(
        skin: Theme,
        appearance: Appearance,
        system_dark: Option<bool>,
        ctx: &egui::Context,
    ) -> bool {
        if !skin::supports_dark(skin) {
            return false;
        }
        config::resolve_dark(appearance, system_dark, || {
            ctx.system_theme().is_some_and(|t| t == egui::Theme::Dark)
        })
    }

    fn t(&self, key: &'static str) -> &'static str {
        tr(self.lang, key)
    }

    fn sc(&self, shortcut: &str) -> String {
        shortcut_label(shortcut, self.lang == Lang::De)
    }

    fn save_settings(&self) {
        let _ = self.settings.save();
    }

    fn show_toast(&mut self, key: &'static str) {
        self.toast = Some((
            self.t(key).to_owned(),
            Instant::now() + Duration::from_secs(2),
        ));
    }

    fn start_scan(&mut self, ctx: &egui::Context, path: PathBuf) {
        self.root_path = path.clone();
        self.nav_stack.clear();
        self.hovered_path = None;
        self.scan = Some(ScanHandle::spawn(path, ctx.clone()));
    }

    fn active_node(&self) -> Option<&DiskNode> {
        self.tree.as_ref()?.node_at(&self.nav_stack)
    }

    fn apply_theme_and_dark(&mut self, ctx: &egui::Context) {
        self.dark = Self::compute_dark(self.skin, self.settings.appearance, self.system_dark, ctx);
        skin::load_fonts_async(ctx.clone(), self.skin);
        skin::apply_visuals(ctx, self.skin, self.dark);
    }

    fn poll_async(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.initial_scheme_rx {
            match rx.try_recv() {
                Ok(detected) => {
                    self.initial_scheme_rx = None;
                    if let Some(dark) = detected {
                        self.system_dark = Some(dark);
                        let next = Self::compute_dark(
                            self.skin,
                            self.settings.appearance,
                            self.system_dark,
                            ctx,
                        );
                        if next != self.dark {
                            self.dark = next;
                            skin::apply_visuals(ctx, self.skin, self.dark);
                        }
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => self.initial_scheme_rx = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(dark) = self._scheme_watcher.take_change() {
            self.system_dark = Some(dark);
            let next =
                Self::compute_dark(self.skin, self.settings.appearance, self.system_dark, ctx);
            if next != self.dark {
                self.dark = next;
                skin::apply_visuals(ctx, self.skin, self.dark);
            }
        }
        if let Some(handle) = &self.scan
            && let Some(ScanEvent::Done(node)) = handle.try_recv()
        {
            self.tree = Some(node);
            self.scan = None;
        }
    }

    fn handle_keyboard(&mut self, ctx: &egui::Context) {
        if self.dialog.is_some() {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.dialog = None;
            }
            return;
        }
        let mut copy_path = None;
        let mut rescan = false;
        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::CTRL, Key::Q) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            if i.consume_key(Modifiers::CTRL, Key::O) {
                self.dialog = Some(Dialog::Open(DirBrowser::new(self.root_path.clone())));
            }
            if i.consume_key(Modifiers::CTRL, Key::T) {
                self.settings.view = match self.settings.view {
                    ChartMode::Treemap => ChartMode::Sunburst,
                    ChartMode::Sunburst => ChartMode::Treemap,
                };
                self.save_settings();
            }
            if i.consume_key(Modifiers::CTRL, Key::C) {
                copy_path = Some(
                    self.active_node()
                        .map_or_else(|| self.root_path.clone(), |n| n.path.clone()),
                );
            }
            if i.consume_key(Modifiers::NONE, Key::F5) {
                rescan = true;
            }
            if i.consume_key(Modifiers::NONE, Key::F1) {
                self.dialog = Some(Dialog::Shortcuts);
            }
            if i.consume_key(Modifiers::NONE, Key::Backspace) && !self.nav_stack.is_empty() {
                self.nav_stack.pop();
            }
        });
        if let Some(p) = copy_path {
            ctx.copy_text(p.display().to_string());
            self.show_toast("Path copied.");
        }
        if rescan {
            self.start_scan(ctx, self.root_path.clone());
        }
    }

    fn settings_menu_contents(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.menu_button(self.t("Skin"), |ui| {
            for theme in Theme::OFFERED {
                if ui
                    .selectable_label(self.settings.theme == theme, self.t(theme.label()))
                    .clicked()
                {
                    self.settings.theme = theme;
                    self.skin = theme.resolve(config::detect_rice());
                    self.apply_theme_and_dark(ctx);
                    self.save_settings();
                    ui.close();
                }
            }
        });
        ui.menu_button(self.t("Appearance"), |ui| {
            let luna = !skin::supports_dark(self.skin);
            for (app, key) in [
                (Appearance::Auto, "Automatic (follow desktop)"),
                (Appearance::Light, "Light"),
                (Appearance::Dark, "Dark"),
            ] {
                let disabled = luna && app == Appearance::Dark;
                let resp = ui.add_enabled(
                    !disabled,
                    egui::Button::selectable(self.settings.appearance == app, self.t(key)),
                );
                if disabled {
                    resp.on_disabled_hover_text(
                        self.t("The Luna skin has no dark variant, like Windows XP."),
                    );
                } else if resp.clicked() {
                    self.settings.appearance = app;
                    self.apply_theme_and_dark(ctx);
                    self.save_settings();
                    ui.close();
                }
            }
        });
        ui.menu_button(self.t("Language"), |ui| {
            for (lang, key) in [
                (Language::Auto, "Automatic"),
                (Language::English, "English"),
                (Language::German, "German"),
            ] {
                if ui
                    .selectable_label(self.settings.language == lang, self.t(key))
                    .clicked()
                {
                    self.settings.language = lang;
                    self.lang = Lang::resolve(lang);
                    self.save_settings();
                    ui.close();
                }
            }
        });
        ui.separator();
        if ui
            .button(format!(
                "{}   {}",
                self.t("Keyboard shortcuts"),
                self.sc("F1")
            ))
            .clicked()
        {
            self.dialog = Some(Dialog::Shortcuts);
            ui.close();
        }
        if ui.button(self.t("About RiceSack")).clicked() {
            self.dialog = Some(Dialog::About);
            ui.close();
        }
        ui.separator();
        if ui
            .button(format!("{}   {}", self.t("Quit"), self.sc("Ctrl+Q")))
            .clicked()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            ui.close();
        }
    }

    fn show_toolbar(&mut self, ctx: &egui::Context, p: Palette) {
        let is_luna = self.skin == Theme::Luna;
        if is_luna {
            egui::TopBottomPanel::top("rs-luna-menu")
                .exact_height(24.0)
                .frame(
                    egui::Frame::NONE
                        .fill(p.menu_bar)
                        .inner_margin(Margin::symmetric(4, 1))
                        .stroke(Stroke::new(1.0_f32, rgb(0xACA899))),
                )
                .show(ctx, |ui| {
                    let bar_mod = skin::menu_bar_style(self.skin, self.dark);
                    let pop_mod = skin::menu_popup_style(self.skin, self.dark);
                    egui::MenuBar::new().ui(ui, |ui| {
                        bar_mod.apply(ui.style_mut());
                        ui.menu_button(self.t("File"), |ui| {
                            pop_mod.apply(ui.style_mut());
                            if ui
                                .button(format!("{}   {}", self.t("Open..."), self.sc("Ctrl+O")))
                                .clicked()
                            {
                                self.dialog =
                                    Some(Dialog::Open(DirBrowser::new(self.root_path.clone())));
                                ui.close();
                            }
                            if ui
                                .button(format!("{}   {}", self.t("Rescan"), self.sc("F5")))
                                .clicked()
                            {
                                self.start_scan(ctx, self.root_path.clone());
                                ui.close();
                            }
                            ui.separator();
                            if ui
                                .button(format!("{}   {}", self.t("Quit"), self.sc("Ctrl+Q")))
                                .clicked()
                            {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                ui.close();
                            }
                        });
                        ui.menu_button(self.t("View"), |ui| {
                            pop_mod.apply(ui.style_mut());
                            if ui
                                .selectable_label(
                                    self.settings.view == ChartMode::Treemap,
                                    self.t("Treemap"),
                                )
                                .clicked()
                            {
                                self.settings.view = ChartMode::Treemap;
                                self.save_settings();
                                ui.close();
                            }
                            if ui
                                .selectable_label(
                                    self.settings.view == ChartMode::Sunburst,
                                    self.t("Sunburst"),
                                )
                                .clicked()
                            {
                                self.settings.view = ChartMode::Sunburst;
                                self.save_settings();
                                ui.close();
                            }
                            ui.separator();
                            self.settings_menu_contents(ctx, ui);
                        });
                        ui.menu_button(self.t("Help"), |ui| {
                            pop_mod.apply(ui.style_mut());
                            if ui
                                .button(format!(
                                    "{}   {}",
                                    self.t("Keyboard shortcuts"),
                                    self.sc("F1")
                                ))
                                .clicked()
                            {
                                self.dialog = Some(Dialog::Shortcuts);
                                ui.close();
                            }
                            if ui.button(self.t("About RiceSack")).clicked() {
                                self.dialog = Some(Dialog::About);
                                ui.close();
                            }
                        });
                    });
                });
        }

        let bar_h = if self.skin == Theme::Macos {
            44.0
        } else {
            40.0
        };
        egui::TopBottomPanel::top("rs-toolbar")
            .exact_height(bar_h)
            .frame(
                egui::Frame::NONE
                    .fill(if is_luna { p.chrome } else { p.menu_bar })
                    .inner_margin(Margin::symmetric(10, 5))
                    .stroke(Stroke::new(1.0_f32, p.border)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let open_btn = ui.button(self.t("Open folder"));
                    open_btn.widget_info(|| {
                        WidgetInfo::labeled(
                            WidgetType::Button,
                            true,
                            self.t("Open folder").to_owned(),
                        )
                    });
                    if open_btn.clicked() {
                        self.dialog = Some(Dialog::Open(DirBrowser::new(self.root_path.clone())));
                    }
                    let rescan_btn = ui.button(self.t("Rescan"));
                    rescan_btn.widget_info(|| {
                        WidgetInfo::labeled(WidgetType::Button, true, self.t("Rescan").to_owned())
                    });
                    if rescan_btn.clicked() {
                        self.start_scan(ctx, self.root_path.clone());
                    }
                    let up_enabled = !self.nav_stack.is_empty();
                    let up_btn = ui.add_enabled(up_enabled, egui::Button::new(self.t("Up")));
                    up_btn.widget_info(|| {
                        WidgetInfo::labeled(WidgetType::Button, up_enabled, self.t("Up").to_owned())
                    });
                    if up_btn.clicked() {
                        self.nav_stack.pop();
                    }
                    ui.separator();
                    let tm_btn = ui.selectable_label(
                        self.settings.view == ChartMode::Treemap,
                        self.t("Treemap"),
                    );
                    tm_btn.widget_info(|| {
                        WidgetInfo::labeled(WidgetType::Button, true, self.t("Treemap").to_owned())
                    });
                    if tm_btn.clicked() {
                        self.settings.view = ChartMode::Treemap;
                        self.save_settings();
                    }
                    let sb_btn = ui.selectable_label(
                        self.settings.view == ChartMode::Sunburst,
                        self.t("Sunburst"),
                    );
                    sb_btn.widget_info(|| {
                        WidgetInfo::labeled(WidgetType::Button, true, self.t("Sunburst").to_owned())
                    });
                    if sb_btn.clicked() {
                        self.settings.view = ChartMode::Sunburst;
                        self.save_settings();
                    }

                    if !is_luna {
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            let more = ui.button("•••");
                            more.widget_info(|| {
                                WidgetInfo::labeled(
                                    WidgetType::Button,
                                    true,
                                    self.t("More").to_owned(),
                                )
                            });
                            let pop_mod = skin::menu_popup_style(self.skin, self.dark);
                            egui::Popup::menu(&more).show(|ui| {
                                pop_mod.apply(ui.style_mut());
                                self.settings_menu_contents(ctx, ui);
                            });
                        });
                    }
                });
            });

        // Breadcrumb / status bar
        let german = self.lang == Lang::De;
        egui::TopBottomPanel::bottom("rs-status")
            .exact_height(24.0)
            .frame(
                egui::Frame::NONE
                    .fill(p.status_bg)
                    .inner_margin(Margin::symmetric(10, 2))
                    .stroke(Stroke::new(1.0_f32, p.border)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if let Some(node) = self.active_node() {
                        ui.label(
                            RichText::new(format!(
                                "{}  •  {}: {}  •  {}: {}",
                                node.path.display(),
                                self.t("Total size"),
                                scan::format_size(node.size, german),
                                self.t("Files"),
                                node.file_count
                            ))
                            .color(p.subtle)
                            .small(),
                        );
                    } else if self.scan.is_some() {
                        ui.label(RichText::new(self.t("Scanning...")).color(p.subtle).small());
                    }
                });
            });
    }

    fn show_breakdown_sidebar(&mut self, ctx: &egui::Context, p: Palette) {
        let german = self.lang == Lang::De;
        let colors = skin::chart_colors(self.skin, self.dark);
        let width = if self.skin == Theme::Macos {
            280.0
        } else {
            300.0
        };
        let mut drill = None;
        let active_clone = self.active_node().cloned();
        egui::SidePanel::left("rs-list")
            .exact_width(width)
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(p.panel_bg)
                    .inner_margin(Margin::symmetric(10, 8))
                    .stroke(Stroke::new(1.0_f32, p.border)),
            )
            .show(ctx, |ui| {
                if let Some(node) = active_clone {
                    ui.label(RichText::new(&node.name).color(p.text).strong());
                    ui.label(
                        RichText::new(format!(
                            "{}  •  {} {}",
                            scan::format_size(node.size, german),
                            node.file_count,
                            self.t("Files")
                        ))
                        .color(p.subtle)
                        .small(),
                    );
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(4.0);
                    if node.children.is_empty() {
                        ui.label(RichText::new(self.t("Empty folder")).color(p.subtle));
                    } else {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            for (idx, child) in node.children.iter().enumerate() {
                                let frac = if node.size > 0 {
                                    child.size as f32 / node.size as f32
                                } else {
                                    0.0
                                };
                                let color = colors[idx % colors.len()];
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 34.0),
                                    if child.is_dir {
                                        Sense::click()
                                    } else {
                                        Sense::hover()
                                    },
                                );
                                resp.widget_info(|| {
                                    WidgetInfo::labeled(
                                        WidgetType::Button,
                                        child.is_dir,
                                        child.name.clone(),
                                    )
                                });
                                if resp.hovered() {
                                    ui.painter()
                                        .rect_filled(rect, CornerRadius::same(4), p.hover);
                                }
                                let swatch = Rect::from_min_size(
                                    rect.min + Vec2::new(4.0, 10.0),
                                    Vec2::new(10.0, 14.0),
                                );
                                ui.painter()
                                    .rect_filled(swatch, CornerRadius::same(2), color);
                                let name_lbl = truncate(&child.name, 20);
                                ui.painter().text(
                                    Pos2::new(rect.left() + 20.0, rect.top() + 10.0),
                                    Align2::LEFT_CENTER,
                                    name_lbl,
                                    FontId::proportional(12.5),
                                    p.text,
                                );
                                let pct = format!("{:.1}%", frac * 100.0);
                                let pct = if german { pct.replace('.', ",") } else { pct };
                                ui.painter().text(
                                    Pos2::new(rect.right() - 6.0, rect.top() + 10.0),
                                    Align2::RIGHT_CENTER,
                                    format!("{}  ({pct})", scan::format_size(child.size, german)),
                                    FontId::proportional(11.0),
                                    p.subtle,
                                );
                                let bar_rect = Rect::from_min_size(
                                    Pos2::new(rect.left() + 20.0, rect.bottom() - 9.0),
                                    Vec2::new(rect.width() - 26.0, 4.0),
                                );
                                ui.painter().rect_filled(
                                    bar_rect,
                                    CornerRadius::same(2),
                                    p.border.gamma_multiply(0.5),
                                );
                                let fill = Rect::from_min_size(
                                    bar_rect.min,
                                    Vec2::new(bar_rect.width() * frac, 4.0),
                                );
                                ui.painter().rect_filled(fill, CornerRadius::same(2), color);
                                if child.is_dir && resp.clicked() {
                                    drill = Some(idx);
                                }
                                ui.add_space(2.0);
                            }
                        });
                    }
                } else {
                    ui.label(RichText::new(self.t("Scanning...")).color(p.subtle));
                }
            });
        if let Some(idx) = drill {
            self.nav_stack.push(idx);
        }
    }

    fn show_chart(&mut self, ctx: &egui::Context, p: Palette) {
        let german = self.lang == Lang::De;
        let colors = skin::chart_colors(self.skin, self.dark);
        let active_clone = self.active_node().cloned();
        let mut drill_path: Option<Vec<usize>> = None;
        let mut hover_tip: Option<(String, Pos2)> = None;

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(p.canvas_bg)
                    .inner_margin(Margin::same(12)),
            )
            .show(ctx, |ui| {
                let rect = ui.available_rect_before_wrap();
                let Some(node) = active_clone else {
                    ui.centered_and_justified(|ui| {
                        ui.label(
                            RichText::new(self.t("Scanning..."))
                                .color(p.subtle)
                                .size(16.0),
                        );
                    });
                    return;
                };
                if node.size == 0 || node.children.is_empty() {
                    ui.centered_and_justified(|ui| {
                        ui.label(
                            RichText::new(self.t("Empty folder"))
                                .color(p.subtle)
                                .size(16.0),
                        );
                    });
                    return;
                }

                let pointer = ctx.input(|i| i.pointer.hover_pos());
                let clicked = ctx.input(|i| i.pointer.primary_clicked());
                let painter = ui.painter();

                match self.settings.view {
                    ChartMode::Treemap => {
                        let sizes: Vec<u64> = node.children.iter().map(|c| c.size).collect();
                        let tiles = layout::squarify(
                            &sizes,
                            [rect.left(), rect.top(), rect.width(), rect.height()],
                        );
                        for tile in tiles {
                            let child = &node.children[tile.index];
                            let r = Rect::from_min_size(
                                Pos2::new(tile.rect[0] + 1.5, tile.rect[1] + 1.5),
                                Vec2::new(
                                    (tile.rect[2] - 3.0).max(1.0),
                                    (tile.rect[3] - 3.0).max(1.0),
                                ),
                            );
                            let base = colors[tile.index % colors.len()];
                            let is_hover = pointer.is_some_and(|pos| r.contains(pos));
                            let fill = if is_hover {
                                base.gamma_multiply(0.88)
                            } else {
                                base
                            };
                            painter.rect_filled(
                                r,
                                CornerRadius::same(if self.skin == Theme::Macos { 5 } else { 2 }),
                                fill,
                            );
                            painter.rect_stroke(
                                r,
                                CornerRadius::same(if self.skin == Theme::Macos { 5 } else { 2 }),
                                Stroke::new(
                                    if is_hover { 2.0_f32 } else { 1.0_f32 },
                                    if is_hover {
                                        Color32::WHITE
                                    } else {
                                        p.canvas_bg
                                    },
                                ),
                                StrokeKind::Inside,
                            );
                            if r.width() > 64.0 && r.height() > 30.0 {
                                let label = truncate(&child.name, (r.width() / 8.0) as usize);
                                painter.text(
                                    r.left_top() + Vec2::new(8.0, 12.0),
                                    Align2::LEFT_CENTER,
                                    label,
                                    FontId::proportional(12.5),
                                    Color32::WHITE,
                                );
                                if r.height() > 46.0 {
                                    painter.text(
                                        r.left_top() + Vec2::new(8.0, 29.0),
                                        Align2::LEFT_CENTER,
                                        scan::format_size(child.size, german),
                                        FontId::proportional(11.0),
                                        Color32::from_white_alpha(220),
                                    );
                                }
                            }
                            if is_hover {
                                let frac = (child.size as f64 / node.size as f64) * 100.0;
                                let pct = format!("{frac:.1}%");
                                let pct = if german { pct.replace('.', ",") } else { pct };
                                hover_tip = Some((
                                    format!(
                                        "{} — {} ({pct})",
                                        child.name,
                                        scan::format_size(child.size, german)
                                    ),
                                    pointer.unwrap_or(r.center()),
                                ));
                                if clicked && child.is_dir {
                                    drill_path = Some(vec![tile.index]);
                                }
                            }
                        }
                    }
                    ChartMode::Sunburst => {
                        let center = rect.center();
                        let max_r = (rect.width().min(rect.height()) * 0.45).max(80.0);
                        let inner_r = max_r * 0.24;
                        let max_depth = 3usize;
                        let ring_w = (max_r - inner_r) / max_depth as f32;
                        let arcs = layout::build_sunburst(&node, max_depth);

                        let hovered_arc: Option<&SunburstArc> = pointer.and_then(|pos| {
                            let dx = pos.x - center.x;
                            let dy = pos.y - center.y;
                            let dist = (dx * dx + dy * dy).sqrt();
                            if dist < inner_r || dist > max_r {
                                return None;
                            }
                            let depth = ((dist - inner_r) / ring_w).floor() as usize + 1;
                            let mut angle = dy.atan2(dx) + FRAC_PI_2;
                            if angle < 0.0 {
                                angle += std::f32::consts::TAU;
                            }
                            arcs.iter().find(|a| {
                                a.depth == depth && angle >= a.start_angle && angle <= a.end_angle
                            })
                        });

                        for arc in &arcs {
                            let r0 = inner_r + (arc.depth - 1) as f32 * ring_w + 1.5;
                            let r1 = r0 + ring_w - 3.0;
                            let base = colors[arc.color_idx % colors.len()];
                            let alpha = match arc.depth {
                                1 => 1.0,
                                2 => 0.8,
                                _ => 0.6,
                            };
                            let is_hover = hovered_arc == Some(arc);
                            let fill = if is_hover {
                                base
                            } else {
                                base.gamma_multiply(alpha)
                            };
                            paint_arc_sector(
                                painter,
                                center,
                                r0,
                                r1,
                                arc.start_angle - FRAC_PI_2,
                                arc.end_angle - FRAC_PI_2,
                                fill,
                                p.canvas_bg,
                            );
                        }

                        // Center hub showing total size
                        painter.circle_filled(center, inner_r - 2.0, p.panel_bg);
                        painter.text(
                            center - Vec2::new(0.0, 8.0),
                            Align2::CENTER_CENTER,
                            truncate(&node.name, 12),
                            FontId::proportional(11.5),
                            p.subtle,
                        );
                        painter.text(
                            center + Vec2::new(0.0, 9.0),
                            Align2::CENTER_CENTER,
                            scan::format_size(node.size, german),
                            FontId::proportional(12.5),
                            p.text,
                        );

                        if let Some(arc) = hovered_arc
                            && let Some(target) = node.node_at(&arc.path_indices)
                        {
                            let frac = (target.size as f64 / node.size as f64) * 100.0;
                            let pct = format!("{frac:.1}%");
                            let pct = if german { pct.replace('.', ",") } else { pct };
                            hover_tip = Some((
                                format!(
                                    "{} — {} ({pct})",
                                    target.name,
                                    scan::format_size(target.size, german)
                                ),
                                pointer.unwrap_or(center),
                            ));
                            if clicked && target.is_dir {
                                drill_path = Some(arc.path_indices.clone());
                            }
                        }
                    }
                }

                if let Some((tip, pos)) = hover_tip {
                    let tw = (tip.len() as f32 * 7.2 + 20.0).min(380.0);
                    let tip_pos = Pos2::new(
                        (pos.x + 12.0).min(rect.right() - tw),
                        (pos.y - 30.0).max(rect.top() + 4.0),
                    );
                    let tr = Rect::from_min_size(tip_pos, Vec2::new(tw, 24.0));
                    painter.rect_filled(tr, CornerRadius::same(4), Color32::from_black_alpha(210));
                    painter.text(
                        tr.center(),
                        Align2::CENTER_CENTER,
                        tip,
                        FontId::proportional(11.5),
                        Color32::WHITE,
                    );
                }
            });

        if let Some(rel) = drill_path {
            self.nav_stack.extend(rel);
        }
    }

    fn show_dialogs(&mut self, ctx: &egui::Context, p: Palette) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let mut keep = true;
        match &mut dialog {
            Dialog::Open(b) => {
                egui::Window::new(self.t("Open folder"))
                    .collapsible(false)
                    .default_size([480.0, 340.0])
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                    .frame(
                        egui::Frame::window(&ctx.style())
                            .fill(p.panel_bg)
                            .stroke(Stroke::new(1.0_f32, p.border)),
                    )
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(self.t("Folder")).color(p.subtle));
                            let te = ui.add(
                                egui::TextEdit::singleline(&mut b.dir_text)
                                    .desired_width(ui.available_width() - 60.0),
                            );
                            if te.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                b.enter(PathBuf::from(b.dir_text.clone()));
                            }
                            if ui.button(self.t("Up")).clicked()
                                && let Some(parent) = b.dir.parent()
                            {
                                b.enter(parent.to_path_buf());
                            }
                        });
                        ui.separator();
                        egui::ScrollArea::vertical()
                            .max_height(220.0)
                            .show(ui, |ui| {
                                for name in b.entries.clone() {
                                    if ui
                                        .selectable_label(false, format!("[DIR] {name}"))
                                        .clicked()
                                    {
                                        b.enter(b.dir.join(&name));
                                    }
                                }
                            });
                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui.button(self.t("Open")).clicked() {
                                let chosen = b.dir.clone();
                                self.start_scan(ctx, chosen);
                                keep = false;
                            }
                            if ui.button(self.t("Cancel")).clicked() {
                                keep = false;
                            }
                        });
                    });
            }
            Dialog::About => {
                if self.icon_tex.is_none() {
                    self.icon_tex = app_icon().map(|icon| {
                        let image = egui::ColorImage::from_rgba_unmultiplied(
                            [icon.width as usize, icon.height as usize],
                            &icon.rgba,
                        );
                        ctx.load_texture("ricesack-icon", image, egui::TextureOptions::LINEAR)
                    });
                }
                egui::Window::new(self.t("About RiceSack"))
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                    .frame(
                        egui::Frame::window(&ctx.style())
                            .fill(p.panel_bg)
                            .stroke(Stroke::new(1.0_f32, p.border)),
                    )
                    .show(ctx, |ui| {
                        ui.vertical_centered(|ui| {
                            if let Some(tex) = &self.icon_tex {
                                ui.image((tex.id(), Vec2::splat(72.0)));
                            }
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(format!("RiceSack {}", env!("CARGO_PKG_VERSION")))
                                    .strong()
                                    .size(16.0),
                            );
                            ui.label(self.t("A small riceable disk usage analyzer for RiceBowl."));
                            ui.add_space(10.0);
                            if ui.button(self.t("OK")).clicked() {
                                keep = false;
                            }
                        });
                    });
            }
            Dialog::Shortcuts => {
                egui::Window::new(self.t("Keyboard shortcuts"))
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                    .frame(
                        egui::Frame::window(&ctx.style())
                            .fill(p.panel_bg)
                            .stroke(Stroke::new(1.0_f32, p.border)),
                    )
                    .show(ctx, |ui| {
                        egui::Grid::new("rs-sc")
                            .num_columns(2)
                            .spacing([20.0, 4.0])
                            .show(ui, |ui| {
                                for (k, desc) in [
                                    ("Ctrl+O", "Open folder"),
                                    ("F5", "Rescan"),
                                    ("Ctrl+T", "Switch view"),
                                    ("Ctrl+C", "Copy path"),
                                    ("Backspace", "Up"),
                                    ("Ctrl+Q", "Quit"),
                                ] {
                                    ui.label(RichText::new(self.sc(k)).monospace().strong());
                                    ui.label(self.t(desc));
                                    ui.end_row();
                                }
                            });
                        ui.add_space(10.0);
                        if ui.button(self.t("Close")).clicked() {
                            keep = false;
                        }
                    });
            }
        }
        if keep {
            self.dialog = Some(dialog);
        }
    }
}

impl eframe::App for RicesackApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_async(ctx);
        self.handle_keyboard(ctx);
        let p = skin::palette(self.skin, self.dark);
        self.show_toolbar(ctx, p);
        self.show_breakdown_sidebar(ctx, p);
        self.show_chart(ctx, p);
        self.show_dialogs(ctx, p);

        if let Some((msg, until)) = &self.toast {
            if Instant::now() < *until {
                let sr = ctx.content_rect();
                let pill = Rect::from_center_size(
                    Pos2::new(sr.center().x, sr.bottom() - 36.0),
                    Vec2::new((msg.len() as f32 * 7.2 + 28.0).min(sr.width() - 28.0), 28.0),
                );
                let painter = ctx.layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    egui::Id::new("rs-toast"),
                ));
                painter.rect_filled(pill, CornerRadius::same(6), Color32::from_black_alpha(190));
                painter.text(
                    pill.center(),
                    Align2::CENTER_CENTER,
                    msg,
                    FontId::proportional(12.5),
                    Color32::WHITE,
                );
            } else {
                self.toast = None;
            }
        }

        if let Some(started) = self.bench_started.take() {
            eprintln!("first_frame_ms={}", started.elapsed().as_millis());
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_arc_sector(
    painter: &egui::Painter,
    center: Pos2,
    r0: f32,
    r1: f32,
    a0: f32,
    a1: f32,
    fill: Color32,
    stroke_color: Color32,
) {
    let steps = ((a1 - a0).abs() * 14.0).ceil().clamp(3.0, 48.0) as usize;
    let mut pts = Vec::with_capacity((steps + 1) * 2);
    for i in 0..=steps {
        let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
        pts.push(Pos2::new(center.x + r1 * a.cos(), center.y + r1 * a.sin()));
    }
    for i in (0..=steps).rev() {
        let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
        pts.push(Pos2::new(center.x + r0 * a.cos(), center.y + r0 * a.sin()));
    }
    // Convex decomposition as quad strips avoids concave polygon artifacts.
    let mut idx = 0;
    while idx < steps {
        let a = a0 + (a1 - a0) * (idx as f32 / steps as f32);
        let b = a0 + (a1 - a0) * ((idx + 1) as f32 / steps as f32);
        let quad = vec![
            Pos2::new(center.x + r0 * a.cos(), center.y + r0 * a.sin()),
            Pos2::new(center.x + r1 * a.cos(), center.y + r1 * a.sin()),
            Pos2::new(center.x + r1 * b.cos(), center.y + r1 * b.sin()),
            Pos2::new(center.x + r0 * b.cos(), center.y + r0 * b.sin()),
        ];
        painter.add(egui::Shape::convex_polygon(quad, fill, Stroke::NONE));
        idx += 1;
    }
    let _ = pts;
    painter.line_segment(
        [
            Pos2::new(center.x + r0 * a0.cos(), center.y + r0 * a0.sin()),
            Pos2::new(center.x + r1 * a0.cos(), center.y + r1 * a0.sin()),
        ],
        Stroke::new(1.0_f32, stroke_color),
    );
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_owned();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ui_string_has_a_german_translation() {
        let full = include_str!("ui.rs");
        let source = &full[..full.find("#[cfg(test)]").unwrap()];
        let mut missing = Vec::new();
        for marker in ["tr(", "self.t("] {
            let mut rest = source;
            while let Some(pos) = rest.find(marker) {
                rest = &rest[pos + marker.len()..];
                let head: String = rest
                    .chars()
                    .take_while(|c| *c != '"' && *c != ')')
                    .collect();
                let is_call = head
                    .chars()
                    .all(|c| c.is_alphanumeric() || c.is_whitespace() || "_.,".contains(c));
                let needs_lang = marker == "tr(";
                if !is_call
                    || rest[head.len()..].starts_with(')')
                    || (needs_lang && !head.contains(','))
                {
                    continue;
                }
                let literal = &rest[head.len() + 1..];
                let key = &literal[..literal.find('"').unwrap()];
                if key.is_empty() || key.contains('\\') {
                    continue;
                }
                if !crate::i18n::has_german(key) {
                    missing.push(key.to_owned());
                }
            }
        }
        for key in [
            "Automatic (follow desktop)",
            "Light",
            "Dark",
            "Automatic",
            "English",
            "German",
            "Open folder",
            "Rescan",
            "Switch view",
            "Copy path",
            "Up",
            "Quit",
        ] {
            if !crate::i18n::has_german(key) {
                missing.push(key.to_owned());
            }
        }
        for theme in Theme::OFFERED {
            if !crate::i18n::has_german(theme.label()) {
                missing.push(theme.label().to_owned());
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "untranslated: {missing:?}");
    }
}
