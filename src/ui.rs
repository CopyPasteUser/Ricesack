//! The egui front end for RiceSack: a Baobab/DaisyDisk style split view.
//!
//! * Top: toolbar (Scan Folder…, Home, Rescan, Cancel), clickable breadcrumb, status bar.
//! * Left: sortable list (name, share bar, exact size, file count). Right: Treemap or Sunburst.
//! * Windows narrower than [`NARROW`] show either the list or the chart (toggle).
//! * Skins: Windows 10 (Cobalt), Luna (menu bar, always light), Meridian (Mac) and Phantom
//!   (own window frame and surface, see `surface`).
//!
//! The chart is a pointer visual; every action it offers is also reachable from the list and
//! the keyboard, so the list rows carry the AccessKit names.
mod surface;

use crate::{
    config::{self, Appearance, ChartMode, Language, Settings, Theme},
    i18n::{Lang, shortcut_label, tr},
    layout::{self, SunburstArc, TreemapTile},
    phantom,
    scan::{
        Kind, Progress, RootError, ScanEvent, ScanHandle, ScanResult, ScanStats, Tree,
        format_count, format_exact, format_percent, format_size,
    },
    skin::{self, Palette, rgb},
    system_scheme,
};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Key, Margin, Modifiers, Pos2,
    Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, WidgetType,
};
use std::{
    f32::consts::{FRAC_PI_2, TAU},
    fs,
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

/// Below this window width the list and the chart no longer fit side by side.
const NARROW: f32 = 700.0;
const ROW_H: f32 = 26.0;
/// Clicks right after a drill-down are ignored, so a double click cannot drill twice.
const NAV_DEBOUNCE: Duration = Duration::from_millis(280);

enum Dialog {
    Open(DirBrowser),
    About,
    Shortcuts,
}

struct DirBrowser {
    dir: PathBuf,
    dir_text: String,
    entries: Vec<String>,
    show_hidden: bool,
    error: bool,
}

impl DirBrowser {
    fn new(dir: PathBuf) -> Self {
        let mut b = Self {
            dir_text: String::new(),
            dir,
            entries: Vec::new(),
            show_hidden: false,
            error: false,
        };
        b.refresh();
        b
    }

    fn refresh(&mut self) {
        self.dir_text = self.dir.display().to_string();
        self.error = false;
        let show_hidden = self.show_hidden;
        let mut list: Vec<String> = match fs::read_dir(&self.dir) {
            Ok(rd) => rd
                .filter_map(Result::ok)
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
                    (is_dir && (show_hidden || !name.starts_with('.'))).then_some(name)
                })
                .collect(),
            Err(_) => {
                self.error = true;
                Vec::new()
            }
        };
        list.sort_by_cached_key(|a| a.to_lowercase());
        self.entries = list;
    }

    fn enter(&mut self, next: PathBuf) {
        self.dir = next;
        self.refresh();
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SortKey {
    Name,
    Size,
    Files,
}

enum Phase {
    /// Nothing scanned yet.
    Empty,
    Scanning {
        handle: ScanHandle,
        progress: Progress,
        started: Instant,
        cancelling: bool,
    },
    Ready(Box<ScanResult>),
}

/// Sorted child ids of the current folder, recomputed only when folder or sort changes.
struct OrderCache {
    node: u32,
    key: SortKey,
    asc: bool,
    ids: Vec<u32>,
}

/// Chart geometry of the current folder, recomputed only when folder, mode or size changes.
struct ChartCache {
    node: u32,
    mode: ChartMode,
    size: [i32; 2],
    tiles: Vec<TreemapTile>,
    arcs: Vec<SunburstArc>,
}

struct View {
    /// Node ids from the scan root (index 0) down to the folder being shown.
    stack: Vec<u32>,
    cur_path: PathBuf,
    selected: Option<u32>,
    scroll_to_selected: bool,
    hover: Option<u32>,
    hover_next: Option<u32>,
    key: SortKey,
    asc: bool,
    order: Option<OrderCache>,
    chart: Option<ChartCache>,
    chart_on_narrow: bool,
    last_nav: Instant,
}

impl View {
    fn new() -> Self {
        Self {
            stack: vec![Tree::ROOT],
            cur_path: PathBuf::new(),
            selected: None,
            scroll_to_selected: false,
            hover: None,
            hover_next: None,
            key: SortKey::Size,
            asc: false,
            order: None,
            chart: None,
            chart_on_narrow: false,
            last_nav: Instant::now() - Duration::from_secs(5),
        }
    }

    fn reset(&mut self, root: PathBuf) {
        self.stack = vec![Tree::ROOT];
        self.cur_path = root;
        self.selected = None;
        self.hover = None;
        self.hover_next = None;
        self.order = None;
        self.chart = None;
    }

    fn cur(&self) -> u32 {
        *self.stack.last().unwrap_or(&Tree::ROOT)
    }

    fn can_drill(&self) -> bool {
        self.last_nav.elapsed() >= NAV_DEBOUNCE
    }

    /// Sort by `key`; the active column flips its direction.
    fn sort_by(&mut self, key: SortKey) {
        if self.key == key {
            self.asc = !self.asc;
        } else {
            self.key = key;
            self.asc = key == SortKey::Name;
        }
    }
}

/// Everything the drawing code needs besides the data: language and skin colors.
#[derive(Clone, Copy)]
struct Env {
    lang: Lang,
    skin: Theme,
    p: Palette,
    colors: [Color32; 8],
}

impl Env {
    fn t(&self, key: &'static str) -> &'static str {
        tr(self.lang, key)
    }

    fn phantom(&self) -> bool {
        self.skin == Theme::Phantom
    }

    /// Poster UPPERCASE for headings in the Phantom skin; user data never is.
    fn heading(&self, text: &str) -> String {
        if self.phantom() {
            text.to_uppercase()
        } else {
            text.to_owned()
        }
    }

    fn german(&self) -> bool {
        self.lang == Lang::De
    }

    fn rounding(&self) -> u8 {
        match self.skin {
            Theme::Macos => 5,
            _ => 2,
        }
    }
}

/// Requests collected while drawing and applied after the frame.
#[derive(Default)]
struct Actions {
    /// Child folders to enter, outermost first.
    drill: Vec<u32>,
    /// Keep only this many entries of the navigation stack.
    truncate: Option<usize>,
    /// Open a child (`Some(id)`) or the current folder (`None`) in the file manager.
    open: Option<Option<u32>>,
    copy: Option<Option<u32>>,
    cancel: bool,
    rescan: bool,
    scan_path: Option<PathBuf>,
    scan_home: bool,
    scan_dialog: bool,
}

pub struct RicesackApp {
    pub settings: Settings,
    pub lang: Lang,
    pub skin: Theme,
    pub dark: bool,
    system_dark: Option<bool>,
    initial_scheme_rx: Option<mpsc::Receiver<Option<bool>>>,
    _scheme_watcher: system_scheme::Watcher,
    active_theme: Option<crate::active_theme::ActiveTheme>,
    theme_watcher: Option<crate::active_theme::Watcher>,
    was_focused: bool,

    root_path: Option<PathBuf>,
    phase: Phase,
    view: View,
    open_rx: mpsc::Receiver<String>,
    open_tx: mpsc::Sender<String>,

    dialog: Option<Dialog>,
    toast: Option<(String, Instant)>,
    icon_tex: Option<egui::TextureHandle>,
    bench_started: Option<Instant>,
    bench_close: bool,
}

pub fn app_icon() -> Option<egui::IconData> {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icons/ricesack-128.png")).ok()
}

enum Seg {
    /// A folder above the scan root: clicking starts a new scan there.
    Rescan(PathBuf),
    /// Keep this many entries of the navigation stack.
    Tree(usize),
}

/// Folders above `root`, outermost first, starting at `home` when the root lies below it.
fn ancestor_crumbs(
    root: &std::path::Path,
    home: Option<&std::path::Path>,
    home_label: &str,
) -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    for a in root.ancestors().skip(1) {
        let label = if home == Some(a) {
            home_label.to_owned()
        } else {
            a.file_name()
                .map_or_else(|| "/".to_owned(), |n| n.to_string_lossy().into_owned())
        };
        out.push((label, a.to_path_buf()));
        if home == Some(a) {
            break;
        }
    }
    out.reverse();
    out
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

/// A button whose AccessKit name is always its label.
fn named_button(ui: &mut Ui, enabled: bool, label: &str) -> egui::Response {
    let r = ui.add_enabled(enabled, egui::Button::new(label));
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
    r
}

fn link_button(ui: &mut Ui, color: Color32, label: &str) -> egui::Response {
    let r = ui.add(egui::Button::new(RichText::new(label).color(color)).frame(false));
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    r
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
        let (open_tx, open_rx) = mpsc::channel();
        let mut app = Self {
            settings,
            lang,
            skin,
            dark,
            system_dark,
            initial_scheme_rx: Some(initial_scheme_rx),
            _scheme_watcher: system_scheme::Watcher::start(ctx.clone()),
            active_theme: crate::active_theme::load(),
            theme_watcher: crate::active_theme::Watcher::start(ctx.clone()),
            was_focused: true,
            root_path: None,
            phase: Phase::Empty,
            view: View::new(),
            open_rx,
            open_tx,
            dialog: None,
            toast: None,
            icon_tex: None,
            bench_started: None,
            bench_close: false,
        };
        if let Some(dir) = dir {
            app.start_scan(ctx, dir);
        }
        app
    }

    pub fn enable_first_frame_bench(&mut self, started_at: Instant, close_after: bool) {
        self.bench_started = Some(started_at);
        self.bench_close = close_after;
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

    fn env(&self) -> Env {
        Env {
            lang: self.lang,
            skin: self.skin,
            p: skin::palette_with_override(
                self.skin,
                self.dark,
                (self.settings.theme == Theme::System)
                    .then_some(self.active_theme.as_ref())
                    .flatten(),
            ),
            colors: skin::chart_colors(self.skin, self.dark),
        }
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

    fn toast_text(&mut self, text: String, secs: u64) {
        self.toast = Some((text, Instant::now() + Duration::from_secs(secs)));
    }

    fn show_toast(&mut self, key: &'static str) {
        self.toast_text(self.t(key).to_owned(), 2);
    }

    fn scanning(&self) -> bool {
        matches!(self.phase, Phase::Scanning { .. })
    }

    fn start_scan(&mut self, ctx: &egui::Context, path: PathBuf) {
        let root = fs::canonicalize(&path).unwrap_or(path);
        self.root_path = Some(root.clone());
        self.view.reset(root.clone());
        // Dropping the previous phase cancels a running scan and frees the old tree.
        self.phase = Phase::Scanning {
            handle: ScanHandle::spawn(root, ctx.clone()),
            progress: Progress::default(),
            started: Instant::now(),
            cancelling: false,
        };
    }

    fn apply_theme_and_dark(&mut self, ctx: &egui::Context) {
        self.dark = Self::compute_dark(self.skin, self.settings.appearance, self.system_dark, ctx);
        skin::load_fonts_async(ctx.clone(), self.skin);
        let custom = (self.settings.theme == Theme::System)
            .then_some(self.active_theme.as_ref())
            .flatten();
        skin::apply_visuals_with_palette(
            ctx,
            self.skin,
            skin::palette_with_override(self.skin, self.dark, custom),
        );
    }

    /// Re-detects the active rice (cheap, event driven) and re-applies the
    /// skin only when the resolved skin actually changed.
    fn refresh_skin(&mut self, ctx: &egui::Context) {
        let next_active = crate::active_theme::load();
        let next = self.settings.theme.resolve(config::detect_rice());
        if next != self.skin || next_active != self.active_theme {
            self.active_theme = next_active;
            self.skin = next;
            self.apply_theme_and_dark(ctx);
            ctx.request_repaint();
        }
    }

    fn poll_async(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|i| i.viewport().focused).unwrap_or(true);
        if focused && !self.was_focused {
            self.refresh_skin(ctx);
        }
        self.was_focused = focused;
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
        if self.theme_watcher.as_ref().is_some_and(|w| w.take_changed()) {
            self.refresh_skin(ctx);
        }
        if let Some(dark) = self._scheme_watcher.take_change() {
            self.refresh_skin(ctx);
            self.system_dark = Some(dark);
            let next =
                Self::compute_dark(self.skin, self.settings.appearance, self.system_dark, ctx);
            if next != self.dark {
                self.dark = next;
                skin::apply_visuals(ctx, self.skin, self.dark);
            }
        }
        if let Phase::Scanning {
            handle, progress, ..
        } = &mut self.phase
        {
            let mut done = None;
            while let Some(ev) = handle.try_recv() {
                match ev {
                    ScanEvent::Progress(p) => *progress = p,
                    ScanEvent::Done(r) => {
                        done = Some(r);
                        break;
                    }
                }
            }
            if let Some(result) = done {
                self.view.reset(result.root.clone());
                self.phase = Phase::Ready(result);
            }
        }
        while let Ok(msg) = self.open_rx.try_recv() {
            self.toast_text(msg, 5);
        }
    }

    fn handle_keyboard(&mut self, ctx: &egui::Context, act: &mut Actions) {
        if self.dialog.is_some() {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.dialog = None;
            }
            return;
        }
        let no_focus = ctx.memory(|m| m.focused().is_none());
        let can_up = self.view.stack.len() > 1;
        let scanning = self.scanning();
        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::CTRL, Key::Q) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            if i.consume_key(Modifiers::CTRL, Key::O) {
                act.scan_dialog = true;
            }
            if i.consume_key(Modifiers::CTRL, Key::T) {
                self.settings.view = match self.settings.view {
                    ChartMode::Treemap => ChartMode::Sunburst,
                    ChartMode::Sunburst => ChartMode::Treemap,
                };
                let _ = self.settings.save();
            }
            // egui reports Ctrl+C as a copy event, not as a key press.
            if i.events.iter().any(|e| matches!(e, egui::Event::Copy)) {
                act.copy = Some(self.view.selected);
            }
            if i.consume_key(Modifiers::CTRL, Key::E) {
                act.open = Some(self.view.selected);
            }
            if i.consume_key(Modifiers::NONE, Key::F5) {
                act.rescan = true;
            }
            if i.consume_key(Modifiers::NONE, Key::F1) {
                self.dialog = Some(Dialog::Shortcuts);
            }
            if scanning && i.consume_key(Modifiers::NONE, Key::Escape) {
                act.cancel = true;
            }
            if can_up
                && (i.consume_key(Modifiers::NONE, Key::Backspace)
                    || i.consume_key(Modifiers::ALT, Key::ArrowUp))
            {
                act.truncate = Some(self.view.stack.len() - 1);
            }
            if no_focus {
                let step = if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                    1isize
                } else if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                    -1
                } else {
                    0
                };
                if step != 0
                    && let Some(order) = &self.view.order
                    && !order.ids.is_empty()
                {
                    let pos = self
                        .view
                        .selected
                        .and_then(|s| order.ids.iter().position(|&x| x == s));
                    let next = match pos {
                        None if step > 0 => 0,
                        None => order.ids.len() - 1,
                        Some(p) => p.saturating_add_signed(step).min(order.ids.len() - 1),
                    };
                    self.view.selected = Some(order.ids[next]);
                    self.view.scroll_to_selected = true;
                }
                if i.consume_key(Modifiers::NONE, Key::Enter)
                    && let Some(sel) = self.view.selected
                    && let Phase::Ready(res) = &self.phase
                    && res.tree.node(sel).is_dir()
                {
                    act.drill.push(sel);
                }
            }
        });
    }

    fn apply_actions(&mut self, ctx: &egui::Context, mut act: Actions) {
        if act.cancel
            && let Phase::Scanning {
                handle, cancelling, ..
            } = &mut self.phase
        {
            handle.cancel();
            *cancelling = true;
        }
        if act.scan_home
            && let Some(home) = home_dir()
        {
            self.start_scan(ctx, home);
            return;
        }
        if let Some(path) = act.scan_path.take() {
            self.start_scan(ctx, path);
            return;
        }
        if act.rescan
            && let Some(root) = self.root_path.clone()
        {
            self.start_scan(ctx, root);
            return;
        }
        if act.scan_dialog {
            let start = self
                .root_path
                .clone()
                .or_else(home_dir)
                .unwrap_or_else(|| PathBuf::from("/"));
            self.dialog = Some(Dialog::Open(DirBrowser::new(start)));
        }
        let mut changed = false;
        if let Some(n) = act.truncate {
            let n = n.max(1);
            if n < self.view.stack.len() {
                self.view.stack.truncate(n);
                changed = true;
            }
        }
        if !act.drill.is_empty() {
            self.view.stack.extend(act.drill);
            self.view.last_nav = Instant::now();
            changed = true;
        }
        if changed {
            self.view.selected = None;
            self.view.scroll_to_selected = false;
            self.view.cur_path = self.node_path(None, false).unwrap_or_default();
        }
        if let Some(target) = act.open
            && let Some(path) = self.node_path(target, true)
        {
            self.open_in_file_manager(ctx, path);
        }
        if let Some(target) = act.copy
            && let Some(path) = self.node_path(target, false)
        {
            ctx.copy_text(path.display().to_string());
            self.show_toast("Path copied.");
        }
    }

    /// Name of the folder being shown, for the Phantom title plate.
    fn folder_name(&self) -> String {
        let path = match &self.phase {
            Phase::Ready(_) => Some(&self.view.cur_path),
            _ => self.root_path.as_ref(),
        };
        path.map_or_else(String::new, |p| {
            p.file_name().map_or_else(
                || p.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            )
        })
    }

    /// Path of the current folder, or of a child of it. With `folder_only`, a file (or an
    /// aggregate) resolves to the folder that contains it.
    fn node_path(&self, child: Option<u32>, folder_only: bool) -> Option<PathBuf> {
        let Phase::Ready(res) = &self.phase else {
            return None;
        };
        let mut chain = self.view.stack.clone();
        if let Some(id) = child
            && (!folder_only || res.tree.node(id).is_dir())
        {
            chain.push(id);
        }
        Some(res.tree.path_of(&res.root, &chain))
    }

    /// Spawn `xdg-open` detached; a failure is reported honestly in a toast.
    fn open_in_file_manager(&mut self, ctx: &egui::Context, path: PathBuf) {
        let failed = self.t("Could not open the file manager");
        match Command::new("xdg-open")
            .arg(&path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(mut child) => {
                let tx = self.open_tx.clone();
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let ok = child.wait().is_ok_and(|s| s.success());
                    if !ok {
                        let _ = tx.send(format!("{failed} (xdg-open)"));
                        ctx.request_repaint();
                    }
                });
            }
            Err(e) => self.toast_text(format!("{failed}: {e}"), 5),
        }
    }

    fn view_items(&mut self, ui: &mut Ui) {
        for (mode, key) in [
            (ChartMode::Treemap, "Treemap"),
            (ChartMode::Sunburst, "Sunburst"),
        ] {
            if ui
                .selectable_label(self.settings.view == mode, self.t(key))
                .clicked()
            {
                self.settings.view = mode;
                self.save_settings();
                ui.close();
            }
        }
        ui.separator();
    }

    fn settings_menu_contents(&mut self, ctx: &egui::Context, ui: &mut Ui) {
        self.view_items(ui);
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

    fn luna_menu(&mut self, ctx: &egui::Context, env: Env, act: &mut Actions) {
        let p = env.p;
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
                            .button(format!(
                                "{}   {}",
                                self.t("Scan Folder…"),
                                self.sc("Ctrl+O")
                            ))
                            .clicked()
                        {
                            act.scan_dialog = true;
                            ui.close();
                        }
                        if ui
                            .add_enabled(
                                home_dir().is_some(),
                                egui::Button::new(self.t("Scan Home")),
                            )
                            .clicked()
                        {
                            act.scan_home = true;
                            ui.close();
                        }
                        if ui
                            .add_enabled(
                                self.root_path.is_some(),
                                egui::Button::new(format!(
                                    "{}   {}",
                                    self.t("Rescan"),
                                    self.sc("F5")
                                )),
                            )
                            .clicked()
                        {
                            act.rescan = true;
                            ui.close();
                        }
                        if ui
                            .add_enabled(
                                matches!(self.phase, Phase::Ready(_)),
                                egui::Button::new(format!(
                                    "{}   {}",
                                    self.t("Open in file manager"),
                                    self.sc("Ctrl+E")
                                )),
                            )
                            .clicked()
                        {
                            act.open = Some(self.view.selected);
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

    fn show_toolbar(&mut self, ctx: &egui::Context, env: Env, act: &mut Actions) {
        let p = env.p;
        if env.phantom() {
            self.phantom_toolbar(ctx, act);
            return;
        }
        let is_luna = self.skin == Theme::Luna;
        if is_luna {
            self.luna_menu(ctx, env, act);
        }
        let narrow = ctx.content_rect().width() < NARROW;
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
                    if named_button(ui, true, self.t("Scan Folder…")).clicked() {
                        act.scan_dialog = true;
                    }
                    if named_button(ui, home_dir().is_some(), self.t("Home")).clicked() {
                        act.scan_home = true;
                    }
                    if named_button(ui, self.root_path.is_some(), self.t("Rescan")).clicked() {
                        act.rescan = true;
                    }
                    if self.scanning() {
                        let cancelling = matches!(
                            self.phase,
                            Phase::Scanning {
                                cancelling: true,
                                ..
                            }
                        );
                        if named_button(ui, !cancelling, self.t("Cancel")).clicked() {
                            act.cancel = true;
                        }
                    }
                    ui.separator();
                    if narrow {
                        let list = ui.selectable_label(!self.view.chart_on_narrow, self.t("List"));
                        list.widget_info(|| {
                            WidgetInfo::labeled(WidgetType::Button, true, self.t("List"))
                        });
                        if list.clicked() {
                            self.view.chart_on_narrow = false;
                        }
                        let chart = ui.selectable_label(self.view.chart_on_narrow, self.t("Chart"));
                        chart.widget_info(|| {
                            WidgetInfo::labeled(WidgetType::Button, true, self.t("Chart"))
                        });
                        if chart.clicked() {
                            self.view.chart_on_narrow = true;
                        }
                    } else {
                        let up = named_button(ui, self.view.stack.len() > 1, self.t("Up"));
                        if up.clicked() {
                            act.truncate = Some(self.view.stack.len() - 1);
                        }
                        ui.separator();
                        for (mode, key) in [
                            (ChartMode::Treemap, "Treemap"),
                            (ChartMode::Sunburst, "Sunburst"),
                        ] {
                            let r = ui.selectable_label(self.settings.view == mode, self.t(key));
                            r.widget_info(|| {
                                WidgetInfo::labeled(WidgetType::Button, true, self.t(key))
                            });
                            if r.clicked() {
                                self.settings.view = mode;
                                self.save_settings();
                            }
                        }
                    }
                    if !is_luna {
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            let more = named_button(ui, true, self.t("More"));
                            let pop_mod = skin::menu_popup_style(self.skin, self.dark);
                            egui::Popup::menu(&more).show(|ui| {
                                pop_mod.apply(ui.style_mut());
                                self.settings_menu_contents(ctx, ui);
                            });
                        });
                    }
                });
            });
    }

    fn show_crumbs(&self, ctx: &egui::Context, env: Env, act: &mut Actions) {
        let Some(root) = self.root_path.as_ref() else {
            return;
        };
        let p = env.p;
        let home = home_dir();
        let mut segments: Vec<(String, Seg)> =
            ancestor_crumbs(root, home.as_deref(), env.t("Home"))
                .into_iter()
                .map(|(label, path)| (label, Seg::Rescan(path)))
                .collect();
        let root_name = root
            .file_name()
            .map_or_else(|| "/".to_owned(), |n| n.to_string_lossy().into_owned());
        let root_name = if home.as_deref() == Some(root.as_path()) {
            env.t("Home").to_owned()
        } else {
            root_name
        };
        match &self.phase {
            Phase::Ready(res) if res.root_error.is_none() => {
                for (i, &id) in self.view.stack.iter().enumerate() {
                    let label = if i == 0 {
                        root_name.clone()
                    } else {
                        res.tree.name(id).into_owned()
                    };
                    segments.push((label, Seg::Tree(i + 1)));
                }
            }
            _ => segments.push((root_name, Seg::Tree(1))),
        }
        let navigable = matches!(&self.phase, Phase::Ready(r) if r.root_error.is_none());
        let budget = ctx.content_rect().width() - 24.0;
        let phantom_skin = env.phantom();
        let frame = egui::Frame::NONE.fill(p.panel_bg);
        egui::TopBottomPanel::top("rs-crumbs")
            .exact_height(if phantom_skin { 36.0 } else { 28.0 })
            .show_separator_line(!phantom_skin)
            .frame(if phantom_skin {
                frame.inner_margin(Margin::symmetric(14, 4))
            } else {
                frame
                    .inner_margin(Margin::symmetric(8, 2))
                    .stroke(Stroke::new(1.0_f32, p.border))
            })
            .show(ctx, |ui| {
                egui::ScrollArea::horizontal()
                    .auto_shrink([false, true])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .stick_to_right(true)
                    .show(ui, |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing.x = if phantom_skin { 6.0 } else { 2.0 };
                            let separator = |ui: &mut Ui| {
                                if phantom_skin {
                                    surface::crumb_separator(ui);
                                } else {
                                    ui.label(RichText::new(" › ").color(p.subtle));
                                }
                            };
                            let last = segments.len() - 1;
                            let widths: Vec<f32> = segments
                                .iter()
                                .map(|(s, _)| {
                                    if phantom_skin {
                                        surface::crumb_width(ui.ctx(), s) + 26.0
                                    } else {
                                        s.chars().count() as f32 * 7.5 + 26.0
                                    }
                                })
                                .collect();
                            let mut tail = 1usize;
                            if widths.iter().sum::<f32>() > budget && last >= 2 {
                                tail = 2;
                                while tail < last
                                    && widths[0] + 30.0 + widths[tail..].iter().sum::<f32>()
                                        > budget
                                {
                                    tail += 1;
                                }
                            }
                            let activate = |seg: &Seg, act: &mut Actions| match seg {
                                Seg::Rescan(path) => act.scan_path = Some(path.clone()),
                                Seg::Tree(n) => act.truncate = Some(*n),
                            };
                            for (i, (label, seg)) in segments.iter().enumerate() {
                                if i >= 1 && i < tail {
                                    if i == 1 {
                                        separator(ui);
                                        let r = if phantom_skin {
                                            surface::crumb(ui, p, "…", false, false)
                                        } else {
                                            ui.add(
                                                egui::Button::new(
                                                    RichText::new("…").color(p.accent),
                                                )
                                                .frame(false),
                                            )
                                        };
                                        r.widget_info(|| {
                                            WidgetInfo::labeled(
                                                WidgetType::Button,
                                                true,
                                                env.t("Parent folders"),
                                            )
                                        });
                                        if r.clicked() {
                                            activate(&segments[tail - 1].1, act);
                                        }
                                    }
                                    continue;
                                }
                                if i > 0 {
                                    separator(ui);
                                }
                                if phantom_skin {
                                    let current =
                                        matches!(seg, Seg::Tree(_)) && (i == last || !navigable);
                                    let outside = matches!(seg, Seg::Rescan(_));
                                    let mut r = surface::crumb(ui, p, label, current, outside);
                                    if outside {
                                        r = r.on_hover_text(env.t("Rescan from here"));
                                    }
                                    if r.clicked() {
                                        activate(seg, act);
                                    }
                                    continue;
                                }
                                match seg {
                                    Seg::Rescan(_) => {
                                        let hint = env.t("Rescan from here");
                                        let r = ui.add(
                                            egui::Button::new(
                                                RichText::new(label).italics().color(p.subtle),
                                            )
                                            .frame(false),
                                        );
                                        r.widget_info(|| {
                                            WidgetInfo::labeled(
                                                WidgetType::Button,
                                                true,
                                                format!("{label}, {hint}"),
                                            )
                                        });
                                        if r.on_hover_text(hint).clicked() {
                                            activate(seg, act);
                                        }
                                    }
                                    Seg::Tree(_) if i == last || !navigable => {
                                        ui.label(RichText::new(label).strong().color(p.text));
                                    }
                                    Seg::Tree(_) => {
                                        if link_button(ui, p.accent, label).clicked() {
                                            activate(seg, act);
                                        }
                                    }
                                }
                            }
                        });
                    });
            });
    }

    fn show_banner(&self, ctx: &egui::Context, env: Env, act: &mut Actions) {
        let Phase::Ready(res) = &self.phase else {
            return;
        };
        if !res.cancelled {
            return;
        }
        let p = env.p;
        let phantom_skin = env.phantom();
        egui::TopBottomPanel::top("rs-banner")
            .exact_height(if phantom_skin { 38.0 } else { 30.0 })
            .show_separator_line(!phantom_skin)
            .frame(if phantom_skin {
                egui::Frame::NONE
                    .fill(phantom::RED)
                    .inner_margin(Margin::symmetric(14, 4))
            } else {
                egui::Frame::NONE
                    .fill(p.canvas_bg.lerp_to_gamma(p.error, 0.16))
                    .inner_margin(Margin::symmetric(10, 3))
                    .stroke(Stroke::new(1.0_f32, p.border))
            })
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new(
                            env.t("Scan cancelled. Results are partial: sizes are incomplete."),
                        )
                        .color(if phantom_skin {
                            phantom::PAPER
                        } else {
                            p.text
                        }),
                    );
                    if state_button(ui, env, true, env.t("Rescan"), false).clicked() {
                        act.rescan = true;
                    }
                });
            });
    }

    /// Status segments: the current folder's facts, and the scan's warnings
    /// (`true` marks an error).
    fn status_parts(&self, env: Env) -> (Vec<String>, Vec<(String, bool)>) {
        let german = env.german();
        let stats: Option<&ScanStats> = match &self.phase {
            Phase::Ready(r) => Some(&r.stats),
            Phase::Scanning { progress, .. } => Some(&progress.stats),
            Phase::Empty => None,
        };
        let mut warnings = Vec::new();
        if let Some(s) = stats {
            if s.errors > 0 {
                let text = format!(
                    "{} {} ({} {})",
                    format_count(s.errors, german),
                    env.t("items not readable"),
                    format_count(s.denied, german),
                    env.t("permission denied")
                );
                warnings.push((text, true));
            }
            if s.other_fs > 0 {
                let text = format!(
                    "{}: {}",
                    env.t("Other filesystems skipped"),
                    format_count(s.other_fs, german)
                );
                warnings.push((text, false));
            }
        }
        let facts = match &self.phase {
            Phase::Ready(res) if res.root_error.is_none() => {
                let n = res.tree.node(self.view.cur());
                vec![
                    self.view.cur_path.display().to_string(),
                    format!("{}: {}", env.t("Total size"), format_size(n.size, german)),
                    format!(
                        "{}: {}",
                        env.t("Files"),
                        format_count(res.tree.files(self.view.cur()), german)
                    ),
                ]
            }
            Phase::Scanning { .. } => vec![env.t("Scanning...").to_owned()],
            _ => Vec::new(),
        };
        (facts, warnings)
    }

    fn show_status(&self, ctx: &egui::Context, env: Env) {
        let p = env.p;
        let (facts, warnings) = self.status_parts(env);
        let phantom_skin = env.phantom();
        egui::TopBottomPanel::bottom("rs-status")
            .exact_height(if phantom_skin { 30.0 } else { 24.0 })
            .show_separator_line(!phantom_skin)
            .frame(if phantom_skin {
                // Room below the text for the window frame.
                egui::Frame::NONE.fill(phantom::INK).inner_margin(Margin {
                    left: 14,
                    right: 14,
                    top: 2,
                    bottom: 5,
                })
            } else {
                egui::Frame::NONE
                    .fill(p.status_bg)
                    .inner_margin(Margin::symmetric(10, 2))
                    .stroke(Stroke::new(1.0_f32, p.border))
            })
            .show(ctx, |ui| {
                if phantom_skin {
                    surface::status(ui, &facts, &warnings);
                    return;
                }
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    for (text, error) in &warnings {
                        let color = if *error { p.error } else { p.subtle };
                        ui.label(RichText::new(text).color(color).small());
                    }
                    ui.with_layout(egui::Layout::left_to_right(Align::Center), |ui| {
                        let text = facts.join("  •  ");
                        ui.add(
                            egui::Label::new(RichText::new(text).color(p.subtle).small())
                                .truncate(),
                        );
                    });
                });
            });
    }

    fn show_body(&mut self, ctx: &egui::Context, env: Env, act: &mut Actions) {
        let p = env.p;
        let narrow = ctx.content_rect().width() < NARROW;
        let mode = self.settings.view;
        let ready = matches!(&self.phase, Phase::Ready(r) if r.root_error.is_none());
        let phantom_skin = env.phantom();
        if !ready {
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::NONE
                        .fill(p.canvas_bg)
                        .inner_margin(Margin::same(if phantom_skin { 14 } else { 12 })),
                )
                .show(ctx, |ui| {
                    if phantom_skin {
                        surface::page(ui, p);
                    }
                    match &self.phase {
                        Phase::Empty => empty_view(ui, env, act),
                        Phase::Scanning {
                            progress,
                            started,
                            cancelling,
                            ..
                        } => {
                            scanning_view(ui, env, progress, *started, *cancelling, act);
                            ctx.request_repaint_after(Duration::from_millis(250));
                        }
                        Phase::Ready(res) => error_view(ui, env, res, act),
                    }
                });
            return;
        }
        let Phase::Ready(res) = &self.phase else {
            return;
        };
        let view = &mut self.view;
        let cur = view.cur();
        ensure_order(view, &res.tree, cur);
        view.hover_next = None;
        // Phantom: star page behind both halves, the list on a paper card.
        let list_frame = if phantom_skin {
            egui::Frame::NONE
        } else {
            egui::Frame::NONE
                .fill(p.panel_bg)
                .inner_margin(Margin::symmetric(8, 8))
                .stroke(Stroke::new(1.0_f32, p.border))
        };
        let chart_frame = egui::Frame::NONE
            .fill(p.canvas_bg)
            .inner_margin(Margin::same(if phantom_skin { 14 } else { 10 }));
        let list_panel = |ui: &mut Ui, view: &mut View, act: &mut Actions| {
            if !phantom_skin {
                list_ui(ui, env, res, view, act);
                return;
            }
            let area = ui.max_rect();
            phantom::backdrop(ui.painter(), area, p.dark);
            let card = Rect::from_min_max(
                area.min + Vec2::new(14.0, 12.0),
                area.max - Vec2::new(10.0, 14.0),
            );
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(card));
            surface::card_frame(p)
                .inner_margin(Margin::same(10))
                .show(&mut child, |ui| {
                    ui.set_min_size(ui.available_size());
                    surface::list(ui, env, res, view, act);
                });
        };
        let chart_panel = |ui: &mut Ui, view: &mut View, act: &mut Actions| {
            if phantom_skin {
                surface::page(ui, p);
            }
            chart_ui(ui, env, res, view, mode, act);
        };
        if narrow {
            if view.chart_on_narrow {
                egui::CentralPanel::default()
                    .frame(chart_frame)
                    .show(ctx, |ui| chart_panel(ui, view, act));
            } else {
                egui::CentralPanel::default()
                    .frame(list_frame)
                    .show(ctx, |ui| list_panel(ui, view, act));
            }
        } else {
            let w = ctx.content_rect().width();
            egui::SidePanel::left("rs-list")
                .resizable(true)
                .show_separator_line(!phantom_skin)
                .default_width((w * 0.46).clamp(340.0, 640.0))
                .width_range(300.0..=(w * 0.72))
                .frame(list_frame)
                .show(ctx, |ui| {
                    if phantom_skin {
                        ui.set_min_size(ui.available_size());
                    }
                    list_panel(ui, view, act)
                });
            egui::CentralPanel::default()
                .frame(chart_frame)
                .show(ctx, |ui| chart_panel(ui, view, act));
        }
        view.hover = view.hover_next;
    }

    fn show_dialogs(&mut self, ctx: &egui::Context, env: Env) {
        let p = env.p;
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let mut keep = true;
        let mut start: Option<PathBuf> = None;
        match &mut dialog {
            Dialog::Open(b) => {
                egui::Window::new(env.heading(self.t("Scan Folder")))
                    .collapsible(false)
                    .default_size([480.0, 360.0])
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                    .frame(dialog_frame(ctx, env))
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(self.t("Folder")).color(p.subtle));
                            let te = ui.add(
                                egui::TextEdit::singleline(&mut b.dir_text)
                                    .hint_text(self.t("Folder"))
                                    .desired_width(
                                        ui.available_width()
                                            - if env.phantom() {
                                                surface::button_width(ctx, self.t("Up"))
                                                    + surface::button_width(ctx, self.t("Home"))
                                                    + 16.0
                                            } else {
                                                130.0
                                            },
                                    ),
                            );
                            if te.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                b.enter(PathBuf::from(b.dir_text.clone()));
                            }
                            if state_button(ui, env, b.dir.parent().is_some(), self.t("Up"), false)
                                .clicked()
                                && let Some(parent) = b.dir.parent()
                            {
                                b.enter(parent.to_path_buf());
                            }
                            if state_button(ui, env, home_dir().is_some(), self.t("Home"), false)
                                .clicked()
                                && let Some(home) = home_dir()
                            {
                                b.enter(home);
                            }
                        });
                        if ui
                            .checkbox(&mut b.show_hidden, self.t("Show hidden folders"))
                            .changed()
                        {
                            b.refresh();
                        }
                        ui.separator();
                        if b.error {
                            ui.label(
                                RichText::new(self.t("This folder cannot be read.")).color(p.error),
                            );
                        }
                        let mut next = None;
                        egui::ScrollArea::vertical()
                            .max_height(230.0)
                            .auto_shrink([false, false])
                            .show_rows(ui, 22.0, b.entries.len(), |ui, range| {
                                for pos in range {
                                    let name = &b.entries[pos];
                                    if ui.selectable_label(false, name).clicked() {
                                        next = Some(b.dir.join(name));
                                    }
                                }
                            });
                        if let Some(n) = next {
                            b.enter(n);
                        }
                        ui.separator();
                        ui.horizontal(|ui| {
                            if state_button(ui, env, !b.error, self.t("Scan"), true).clicked() {
                                start = Some(b.dir.clone());
                                keep = false;
                            }
                            if state_button(ui, env, true, self.t("Cancel"), false).clicked() {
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
                egui::Window::new(env.heading(self.t("About RiceSack")))
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                    .frame(dialog_frame(ctx, env))
                    .show(ctx, |ui| {
                        ui.vertical_centered(|ui| {
                            if let Some(tex) = &self.icon_tex {
                                ui.image((tex.id(), Vec2::splat(72.0)));
                            }
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(format!("RiceSack {}", env!("CARGO_PKG_VERSION")))
                                    .strong()
                                    .size(16.0)
                                    .color(p.text),
                            );
                            ui.label(self.t("A small riceable disk usage analyzer for RiceBowl."));
                            ui.add_space(10.0);
                            if state_button(ui, env, true, self.t("OK"), true).clicked() {
                                keep = false;
                            }
                        });
                    });
            }
            Dialog::Shortcuts => {
                egui::Window::new(env.heading(self.t("Keyboard shortcuts")))
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                    .frame(dialog_frame(ctx, env))
                    .show(ctx, |ui| {
                        egui::Grid::new("rs-sc")
                            .num_columns(2)
                            .spacing([20.0, 4.0])
                            .show(ui, |ui| {
                                for (k, desc) in [
                                    ("Ctrl+O", "Scan Folder"),
                                    ("F5", "Rescan"),
                                    ("Esc", "Cancel scan"),
                                    ("Ctrl+T", "Switch view"),
                                    ("Up / Down", "Select entry"),
                                    ("Enter", "Open selected folder"),
                                    ("Ctrl+E", "Open in file manager"),
                                    ("Backspace / Alt+Up", "Up"),
                                    ("Ctrl+C", "Copy path"),
                                    ("F1", "Keyboard shortcuts"),
                                    ("Ctrl+Q", "Quit"),
                                ] {
                                    ui.label(
                                        RichText::new(self.sc(k))
                                            .monospace()
                                            .strong()
                                            .color(p.text),
                                    );
                                    ui.label(self.t(desc));
                                    ui.end_row();
                                }
                            });
                        ui.add_space(10.0);
                        if state_button(ui, env, true, self.t("Close"), false).clicked() {
                            keep = false;
                        }
                    });
            }
        }
        if keep {
            self.dialog = Some(dialog);
        }
        if let Some(path) = start {
            self.start_scan(ctx, path);
        }
    }
}

impl eframe::App for RicesackApp {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        phantom::fix_input(ctx, raw);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        phantom::sync_frame(ctx, self.skin == Theme::Phantom);
        self.poll_async(ctx);
        let mut act = Actions::default();
        self.handle_keyboard(ctx, &mut act);
        let env = self.env();
        if env.phantom() {
            phantom::caption(ctx, "RiceSack", &self.folder_name(), env.german());
        }
        self.show_toolbar(ctx, env, &mut act);
        self.show_crumbs(ctx, env, &mut act);
        self.show_banner(ctx, env, &mut act);
        self.show_status(ctx, env);
        self.show_body(ctx, env, &mut act);
        self.apply_actions(ctx, act);
        self.show_dialogs(ctx, env);

        if let Some((msg, until)) = &self.toast {
            if Instant::now() < *until && env.phantom() {
                let id = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("rs-toast"));
                surface::toast(&ctx.layer_painter(id), ctx.content_rect(), msg);
                ctx.request_repaint_after(Duration::from_millis(500));
            } else if Instant::now() < *until {
                let sr = ctx.content_rect();
                let pill = Rect::from_center_size(
                    Pos2::new(sr.center().x, sr.bottom() - 40.0),
                    Vec2::new(
                        (msg.chars().count() as f32 * 7.0 + 28.0).min(sr.width() - 16.0),
                        28.0,
                    ),
                );
                let painter = ctx.layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    egui::Id::new("rs-toast"),
                ));
                painter.rect_filled(pill, CornerRadius::same(6), Color32::from_black_alpha(200));
                painter.with_clip_rect(pill).text(
                    pill.center(),
                    Align2::CENTER_CENTER,
                    msg,
                    FontId::proportional(12.5),
                    Color32::WHITE,
                );
                ctx.request_repaint_after(Duration::from_millis(500));
            } else {
                self.toast = None;
            }
        }

        if env.phantom() {
            phantom::edges(ctx);
        }

        if let Some(started) = self.bench_started.take() {
            eprintln!("first_frame_ms={}", started.elapsed().as_millis());
            if self.bench_close {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

fn dialog_frame(ctx: &egui::Context, env: Env) -> egui::Frame {
    let frame = egui::Frame::window(&ctx.style())
        .fill(env.p.panel_bg)
        .stroke(Stroke::new(1.0_f32, env.p.border));
    if env.phantom() {
        frame.inner_margin(Margin::same(14))
    } else {
        frame
    }
}

// ----- state views ---------------------------------------------------------------------

fn card(ui: &mut Ui, env: Env, add: impl FnOnce(&mut Ui)) {
    ui.with_layout(egui::Layout::top_down(Align::Center), |ui| {
        if !env.phantom() {
            ui.add_space((ui.available_height() * 0.26).max(8.0));
            add(ui);
            return;
        }
        ui.add_space((ui.available_height() * 0.16).max(14.0));
        let width = (ui.available_width() - 16.0).min(480.0);
        let sheet = surface::card_frame(env.p)
            .inner_margin(Margin::symmetric(18, 20))
            .show(ui, |ui| {
                ui.set_width(width - 36.0);
                ui.vertical_centered(add);
            });
        let at = sheet.response.rect.right_top() + Vec2::new(-4.0, 2.0);
        let line = Stroke::new(2.0_f32, phantom::INK);
        phantom::star(ui.painter(), at, 17.0, phantom::PAPER, line);
        phantom::star(ui.painter(), at, 9.0, phantom::RED, Stroke::NONE);
    });
}

/// Heading of a state view; poster lettering in the Phantom skin.
fn title(ui: &mut Ui, env: Env, text: &str, size: f32, color: Color32) {
    let text = if env.phantom() {
        RichText::new(env.heading(text)).font(phantom::font(ui.ctx(), size + 6.0))
    } else {
        RichText::new(text).size(size).strong()
    };
    ui.label(text.color(color));
}

/// Button of a state view or dialog; `main` marks the primary action of the Phantom skin.
fn state_button(ui: &mut Ui, env: Env, enabled: bool, label: &str, main: bool) -> egui::Response {
    if !env.phantom() {
        return named_button(ui, enabled, label);
    }
    let tone = if main {
        phantom::Tone::Main
    } else {
        phantom::Tone::Dark
    };
    surface::button(ui, label, tone, enabled)
}

/// The two ways to start over, centred.
fn start_buttons(ui: &mut Ui, env: Env, act: &mut Actions) {
    ui.horizontal(|ui| {
        let w = ui.available_width();
        let row = if env.phantom() {
            surface::button_width(ui.ctx(), env.t("Scan Home"))
                + surface::button_width(ui.ctx(), env.t("Scan Folder…"))
                + ui.spacing().item_spacing.x
        } else {
            250.0
        };
        ui.add_space((w - row).max(0.0) / 2.0);
        if state_button(ui, env, home_dir().is_some(), env.t("Scan Home"), false).clicked() {
            act.scan_home = true;
        }
        if state_button(ui, env, true, env.t("Scan Folder…"), true).clicked() {
            act.scan_dialog = true;
        }
    });
}

fn empty_view(ui: &mut Ui, env: Env, act: &mut Actions) {
    card(ui, env, |ui| {
        title(ui, env, env.t("Nothing scanned yet"), 20.0, env.p.text);
        ui.add_space(4.0);
        ui.label(
            RichText::new(env.t("Choose a folder to see what uses your disk space."))
                .color(env.p.subtle),
        );
        ui.add_space(14.0);
        start_buttons(ui, env, act);
    });
}

fn scanning_view(
    ui: &mut Ui,
    env: Env,
    progress: &Progress,
    started: Instant,
    cancelling: bool,
    act: &mut Actions,
) {
    let g = env.german();
    let s = &progress.stats;
    card(ui, env, |ui| {
        // The Phantom skin has no spinner: it would repaint without pause.
        if !env.phantom() {
            ui.add(egui::Spinner::new().size(30.0).color(env.p.accent));
            ui.add_space(8.0);
        }
        let heading = if cancelling {
            env.t("Cancelling…")
        } else {
            env.t("Scanning...")
        };
        title(ui, env, heading, 18.0, env.p.text);
        ui.add_space(6.0);
        ui.label(
            RichText::new(format!(
                "{}: {}   •   {}: {}   •   {}",
                env.t("Folders"),
                format_count(s.dirs, g),
                env.t("Files"),
                format_count(s.files, g),
                format_size(s.bytes, g)
            ))
            .color(env.p.text),
        );
        if s.errors > 0 {
            ui.label(
                RichText::new(format!(
                    "{} {} ({} {})",
                    format_count(s.errors, g),
                    env.t("items not readable"),
                    format_count(s.denied, g),
                    env.t("permission denied")
                ))
                .color(env.p.error),
            );
        }
        ui.label(
            RichText::new(format!(
                "{}: {} s",
                env.t("Elapsed"),
                started.elapsed().as_secs()
            ))
            .color(env.p.subtle)
            .small(),
        );
        ui.add_space(4.0);
        ui.add(
            egui::Label::new(RichText::new(&progress.current).color(env.p.subtle).small())
                .truncate(),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(env.t("The total is unknown until the scan finishes."))
                .color(env.p.subtle)
                .small(),
        );
        ui.add_space(10.0);
        if state_button(ui, env, !cancelling, env.t("Cancel"), true).clicked() {
            act.cancel = true;
        }
    });
}

fn error_view(ui: &mut Ui, env: Env, res: &ScanResult, act: &mut Actions) {
    card(ui, env, |ui| {
        title(
            ui,
            env,
            env.t("Could not scan this folder"),
            20.0,
            env.p.error,
        );
        ui.add_space(4.0);
        ui.label(RichText::new(res.root.display().to_string()).color(env.p.text));
        let detail = match &res.root_error {
            Some(RootError::Io(e)) => e.clone(),
            Some(RootError::NotADirectory) => env.t("This path is not a folder.").to_owned(),
            None => String::new(),
        };
        ui.label(RichText::new(detail).color(env.p.subtle));
        ui.add_space(14.0);
        start_buttons(ui, env, act);
    });
}

// ----- list ----------------------------------------------------------------------------

/// Lay out `text` on one line, shortened with an ellipsis to fit `max_w`.
fn elided(
    painter: &egui::Painter,
    text: &str,
    font: FontId,
    color: Color32,
    max_w: f32,
) -> (std::sync::Arc<egui::Galley>, bool) {
    let full = painter.layout_no_wrap(text.to_owned(), font.clone(), color);
    if full.size().x <= max_w {
        return (full, false);
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let t: String = chars[..mid].iter().collect::<String>() + "…";
        if painter.layout_no_wrap(t, font.clone(), color).size().x <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let t: String = chars[..lo].iter().collect::<String>() + "…";
    (painter.layout_no_wrap(t, font, color), true)
}

fn node_label(env: Env, tree: &Tree, id: u32) -> String {
    let n = tree.node(id);
    match n.kind() {
        Kind::Other => format!(
            "<{} {}>",
            format_count(tree.files(id), env.german()),
            env.t("other files")
        ),
        _ => tree.name(id).into_owned(),
    }
}

fn ensure_order(view: &mut View, tree: &Tree, cur: u32) {
    if matches!(&view.order, Some(o) if o.node == cur && o.key == view.key && o.asc == view.asc) {
        return;
    }
    let mut ids: Vec<u32> = tree.children(cur).collect();
    match view.key {
        SortKey::Name => ids.sort_by_cached_key(|&i| {
            (
                tree.node(i).kind() == Kind::Other,
                tree.name(i).to_lowercase(),
            )
        }),
        SortKey::Size => ids.sort_by_key(|&i| (tree.node(i).size, i)),
        SortKey::Files => ids.sort_by_key(|&i| (tree.files(i), tree.node(i).size, i)),
    }
    // Every key was sorted ascending above.
    if !view.asc {
        ids.reverse();
    }
    view.order = Some(OrderCache {
        node: cur,
        key: view.key,
        asc: view.asc,
        ids,
    });
}

struct Cols {
    name: (f32, f32),
    bar: Option<(f32, f32)>,
    pct: (f32, f32),
    size: (f32, f32),
    files: Option<(f32, f32)>,
}

fn cols(l: f32, r: f32) -> Cols {
    let w = r - l;
    let mut x = r - 8.0;
    let files = (w >= 340.0).then(|| {
        let c = (x - 64.0, x);
        x = c.0 - 8.0;
        c
    });
    let size = (x - 76.0, x);
    x = size.0 - 8.0;
    let pct = (x - 46.0, x);
    x = pct.0 - 6.0;
    let bar = (w >= 300.0).then(|| {
        let c = (x - if w >= 470.0 { 70.0 } else { 52.0 }, x);
        x = c.0 - 8.0;
        c
    });
    Cols {
        name: (l + 24.0, x),
        bar,
        pct,
        size,
        files,
    }
}

fn paint_sort_arrow(painter: &egui::Painter, at: Pos2, up: bool, color: Color32) {
    let (a, b) = if up { (-3.5, 3.5) } else { (3.5, -3.5) };
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(at.x - 4.0, at.y + a),
            Pos2::new(at.x + 4.0, at.y + a),
            Pos2::new(at.x, at.y + b),
        ],
        color,
        Stroke::NONE,
    ));
}

fn swatch_color(env: Env, tree: &Tree, id: u32, cur: u32) -> Color32 {
    match tree.node(id).kind() {
        Kind::Other => Color32::from_gray(if env.p.dark { 96 } else { 170 }),
        _ => env.colors[(id - tree.first_child(cur)) as usize % env.colors.len()],
    }
}

fn list_ui(ui: &mut Ui, env: Env, res: &ScanResult, view: &mut View, act: &mut Actions) {
    let p = env.p;
    let g = env.german();
    let tree = &res.tree;
    let cur = view.cur();
    let node = tree.node(cur);
    let title = list_title(res, view);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.add(egui::Label::new(RichText::new(title).color(p.text).strong()).truncate());
            ui.label(
                RichText::new(list_summary(env, tree, cur))
                    .color(p.subtle)
                    .small(),
            );
        });
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if named_button(ui, true, env.t("Open in file manager")).clicked() {
            act.open = Some(view.selected);
        }
    });
    ui.add_space(4.0);

    // Column headers (click to sort).
    let width = ui.available_width();
    let (hrect, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
    let c = cols(hrect.left(), hrect.right());
    let header_font = FontId::proportional(12.0);
    let headers: [(SortKey, &'static str, f32, f32, Align2); 3] = [
        (
            SortKey::Name,
            "Name",
            c.name.0,
            c.name.1,
            Align2::LEFT_CENTER,
        ),
        (
            SortKey::Size,
            "Size",
            c.size.0,
            c.size.1,
            Align2::RIGHT_CENTER,
        ),
        (
            SortKey::Files,
            "Files",
            c.files.map_or(0.0, |f| f.0),
            c.files.map_or(0.0, |f| f.1),
            Align2::RIGHT_CENTER,
        ),
    ];
    for (key, label, x0, x1, align) in headers {
        if key == SortKey::Files && c.files.is_none() {
            continue;
        }
        let cell = Rect::from_min_max(
            Pos2::new(
                x0 - if key == SortKey::Name { 22.0 } else { 0.0 },
                hrect.top(),
            ),
            Pos2::new(x1, hrect.bottom()),
        );
        let resp = ui.interact(cell, ui.id().with(("hdr", label)), Sense::click());
        let name = env.t(label);
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
        let active = view.key == key;
        let color = if resp.hovered() || active {
            p.text
        } else {
            p.subtle
        };
        let left = align == Align2::LEFT_CENTER;
        let tx = if left { x0 } else { x1 - 12.0 };
        let text_rect = ui.painter().text(
            Pos2::new(tx, cell.center().y),
            align,
            name,
            header_font.clone(),
            color,
        );
        if active {
            let ax = if left {
                text_rect.right() + 9.0
            } else {
                x1 - 5.0
            };
            paint_sort_arrow(
                ui.painter(),
                Pos2::new(ax, cell.center().y),
                view.asc,
                color,
            );
        }
        if resp.clicked() {
            view.sort_by(key);
        }
    }
    ui.painter().text(
        Pos2::new(c.pct.1, hrect.center().y),
        Align2::RIGHT_CENTER,
        env.t("Share"),
        header_font,
        p.subtle,
    );
    ui.painter().hline(
        hrect.x_range(),
        hrect.bottom(),
        Stroke::new(1.0_f32, p.border),
    );

    let mut rows = Rows::new(view);
    let Some(order) = &view.order else { return };
    if order.ids.is_empty() {
        ui.add_space(12.0);
        ui.label(RichText::new(env.t("Empty folder")).color(p.subtle));
        return;
    }
    let ids = &order.ids;
    ui.spacing_mut().item_spacing.y = 0.0;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_rows(ui, ROW_H, ids.len(), |ui, range| {
            for &id in &ids[range] {
                let n = tree.node(id);
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_H), Sense::click());
                let is_sel = rows.selected == Some(id);
                let hot = resp.hovered() || rows.hover == Some(id);
                if is_sel {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(2), p.sel_bg);
                } else if hot {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(2), p.hover);
                }
                let fg = if is_sel { p.sel_fg } else { p.text };
                let sub = if is_sel { p.sel_fg } else { p.subtle };
                let c = cols(rect.left(), rect.right());
                let color = swatch_color(env, tree, id, cur);
                let sw = Rect::from_center_size(
                    Pos2::new(rect.left() + 12.0, rect.center().y),
                    Vec2::new(10.0, 12.0),
                );
                if n.kind() == Kind::File {
                    ui.painter().rect_stroke(
                        sw,
                        CornerRadius::same(2),
                        Stroke::new(1.5_f32, color),
                        StrokeKind::Inside,
                    );
                } else {
                    ui.painter().rect_filled(sw, CornerRadius::same(2), color);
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
                    ui.painter().rect_filled(
                        track,
                        CornerRadius::same(2),
                        if is_sel {
                            p.sel_fg.gamma_multiply(0.35)
                        } else {
                            p.border.gamma_multiply(0.6)
                        },
                    );
                    let fill = Rect::from_min_size(
                        track.min,
                        Vec2::new(
                            if frac > 0.0 {
                                (track.width() * frac as f32).max(1.0)
                            } else {
                                0.0
                            },
                            track.height(),
                        ),
                    );
                    ui.painter().rect_filled(
                        fill,
                        CornerRadius::same(2),
                        if is_sel { p.sel_fg } else { p.accent },
                    );
                }
                let small = FontId::proportional(12.0);
                ui.painter().text(
                    Pos2::new(c.pct.1, rect.center().y),
                    Align2::RIGHT_CENTER,
                    format_percent(frac, g),
                    small.clone(),
                    sub,
                );
                ui.painter().text(
                    Pos2::new(c.size.1, rect.center().y),
                    Align2::RIGHT_CENTER,
                    format_size(n.size, g),
                    small.clone(),
                    fg,
                );
                if let Some(f) = c.files {
                    ui.painter().text(
                        Pos2::new(f.1, rect.center().y),
                        Align2::RIGHT_CENTER,
                        format_count(tree.files(id), g),
                        small,
                        sub,
                    );
                }
                rows.events(ui, env, tree, id, &label, cut, resp, act);
            }
        });
    rows.finish(view);
}

/// Heading of the list: the full path at the scan root, the folder name below it.
fn list_title(res: &ScanResult, view: &View) -> String {
    if view.stack.len() == 1 {
        res.root.display().to_string()
    } else {
        res.tree.name(view.cur()).into_owned()
    }
}

fn list_summary(env: Env, tree: &Tree, cur: u32) -> String {
    let g = env.german();
    let size = tree.node(cur).size;
    format!(
        "{} ({})  •  {} {}",
        format_size(size, g),
        format_exact(size, g),
        format_count(tree.files(cur), g),
        env.t("Files")
    )
}

/// What the rows of either list style do with the pointer and the selection.
struct Rows {
    selected: Option<u32>,
    hover: Option<u32>,
    new_selected: Option<u32>,
    new_hover: Option<u32>,
    scroll_to: bool,
    can_drill: bool,
}

impl Rows {
    fn new(view: &mut View) -> Self {
        Self {
            selected: view.selected,
            hover: view.hover,
            new_selected: view.selected,
            new_hover: None,
            scroll_to: std::mem::take(&mut view.scroll_to_selected),
            can_drill: view.can_drill(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn events(
        &mut self,
        ui: &mut Ui,
        env: Env,
        tree: &Tree,
        id: u32,
        label: &str,
        cut: bool,
        resp: egui::Response,
        act: &mut Actions,
    ) {
        let g = env.german();
        let n = tree.node(id);
        let is_sel = self.selected == Some(id);
        resp.widget_info(|| {
            WidgetInfo::labeled(
                WidgetType::Button,
                true,
                format!(
                    "{label}, {}, {} {}",
                    format_size(n.size, g),
                    format_count(tree.files(id), g),
                    env.t("Files")
                ),
            )
        });
        if self.scroll_to && is_sel {
            resp.scroll_to_me(None);
        }
        if resp.hovered() {
            self.new_hover = Some(id);
            if n.is_dir() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
        }
        if resp.clicked() {
            self.new_selected = Some(id);
            if n.is_dir() && self.can_drill {
                act.drill.push(id);
            }
        }
        if resp.double_clicked() && !n.is_dir() {
            act.open = Some(Some(id));
        }
        let resp = if cut && n.kind() != Kind::Other {
            resp.on_hover_text(label)
        } else if n.kind() == Kind::Other {
            resp.on_hover_text(env.t(
                "Smaller files are grouped to save memory. Their count and total size are exact.",
            ))
        } else {
            resp
        };
        resp.context_menu(|ui| {
            if ui.button(env.t("Open in file manager")).clicked() {
                act.open = Some(Some(id));
                ui.close();
            }
            if n.kind() != Kind::Other && ui.button(env.t("Copy path")).clicked() {
                act.copy = Some(Some(id));
                ui.close();
            }
        });
    }

    fn finish(self, view: &mut View) {
        view.selected = self.new_selected;
        view.hover_next = self.new_hover.or(view.hover_next);
    }
}

// ----- chart ---------------------------------------------------------------------------

fn tooltip_ui(ui: &mut Ui, env: Env, tree: &Tree, id: u32, parent: u32) {
    let g = env.german();
    let n = tree.node(id);
    let parent_size = tree.node(parent).size;
    ui.set_max_width(340.0);
    ui.label(
        RichText::new(node_label(env, tree, id))
            .strong()
            .color(env.p.text),
    );
    ui.label(format!(
        "{}: {} ({})",
        env.t("Size"),
        format_size(n.size, g),
        format_exact(n.size, g)
    ));
    let frac = if parent_size > 0 {
        n.size as f64 / parent_size as f64
    } else {
        0.0
    };
    ui.label(format!(
        "{}: {}",
        env.t("Share of parent folder"),
        format_percent(frac, g)
    ));
    ui.label(format!(
        "{}: {}",
        env.t("Files"),
        format_count(tree.files(id), g)
    ));
    match n.kind() {
        Kind::Dir => {
            ui.label(RichText::new(env.t("Click to open this folder.")).small());
        }
        Kind::Other => {
            ui.label(
                RichText::new(env.t(
                    "Smaller files are grouped to save memory. Their count and total size are exact.",
                ))
                .small(),
            );
        }
        Kind::File => {}
    }
}

fn chart_ui(
    ui: &mut Ui,
    env: Env,
    res: &ScanResult,
    view: &mut View,
    mode: ChartMode,
    act: &mut Actions,
) {
    let p = env.p;
    let tree = &res.tree;
    let cur = view.cur();
    let node = tree.node(cur);
    let rect = ui.available_rect_before_wrap();
    if node.size == 0 || tree.child_count(cur) == 0 {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new(env.t("Empty folder"))
                    .color(p.subtle)
                    .size(16.0),
            );
        });
        return;
    }
    let size_key = [rect.width().round() as i32, rect.height().round() as i32];
    let stale = !matches!(&view.chart, Some(c)
        if c.node == cur && c.mode == mode && c.size == size_key);
    if stale {
        let mut cache = ChartCache {
            node: cur,
            mode,
            size: size_key,
            tiles: Vec::new(),
            arcs: Vec::new(),
        };
        match mode {
            ChartMode::Treemap => {
                let sizes: Vec<u64> = tree.child_slice(cur).iter().map(|c| c.size).collect();
                cache.tiles = layout::squarify(&sizes, [0.0, 0.0, rect.width(), rect.height()]);
            }
            ChartMode::Sunburst => cache.arcs = layout::build_sunburst(tree, cur, 3),
        }
        view.chart = Some(cache);
    }
    let Some(cache) = &view.chart else { return };
    let resp = ui.allocate_rect(rect, Sense::click());
    resp.widget_info(|| {
        WidgetInfo::labeled(
            WidgetType::Other,
            true,
            match mode {
                ChartMode::Treemap => env.t("Treemap"),
                ChartMode::Sunburst => env.t("Sunburst"),
            },
        )
    });
    let painter = ui.painter_at(rect);
    let pointer = resp.hover_pos();
    let first = tree.first_child(cur);
    let listed_hover = view.hover;
    let mut hovered: Option<u32> = None;
    let mut drill: Vec<u32> = Vec::new();
    let mut hub_hot = false;

    match mode {
        ChartMode::Treemap => {
            let off = rect.min.to_vec2();
            let inset = |t: &TreemapTile| {
                Rect::from_min_size(
                    Pos2::new(t.rect[0], t.rect[1]) + off + Vec2::splat(1.5),
                    Vec2::new((t.rect[2] - 3.0).max(1.0), (t.rect[3] - 3.0).max(1.0)),
                )
            };
            if let Some(pos) = pointer {
                hovered = cache
                    .tiles
                    .iter()
                    .find(|t| inset(t).contains(pos))
                    .map(|t| first + t.index as u32);
            }
            let radius = CornerRadius::same(env.rounding());
            for (rank, t) in cache.tiles.iter().enumerate() {
                let id = first + t.index as u32;
                let r = inset(t);
                if r.width() < 2.0 || r.height() < 2.0 {
                    continue;
                }
                if env.phantom() {
                    let hot =
                        hovered == Some(id) || (hovered.is_none() && listed_hover == Some(id));
                    surface::tile(
                        &painter,
                        env,
                        r,
                        rank,
                        tree.node(id).kind() == Kind::Other,
                        hot,
                        &node_label(env, tree, id),
                        &format_size(tree.node(id).size, env.german()),
                    );
                    continue;
                }
                let base = swatch_color(env, tree, id, cur);
                let hot = hovered == Some(id) || (hovered.is_none() && listed_hover == Some(id));
                painter.rect_filled(
                    r,
                    radius,
                    if hot { base.gamma_multiply(0.86) } else { base },
                );
                painter.rect_stroke(
                    r,
                    radius,
                    Stroke::new(
                        if hot { 2.0_f32 } else { 1.0_f32 },
                        if hot { Color32::WHITE } else { p.canvas_bg },
                    ),
                    StrokeKind::Inside,
                );
                if r.width() > 40.0 && r.height() > 30.0 {
                    let clip = painter.with_clip_rect(r);
                    let max_w = r.width() - 14.0;
                    let (g1, _) = elided(
                        &painter,
                        &node_label(env, tree, id),
                        FontId::proportional(12.5),
                        Color32::WHITE,
                        max_w,
                    );
                    clip.galley(
                        r.left_top() + Vec2::new(8.0, 12.0 - g1.size().y / 2.0),
                        g1,
                        Color32::WHITE,
                    );
                    if r.height() > 46.0 {
                        let g2 = painter.layout_no_wrap(
                            format_size(tree.node(id).size, env.german()),
                            FontId::proportional(11.0),
                            Color32::from_white_alpha(225),
                        );
                        if g2.size().x <= max_w {
                            clip.galley(
                                r.left_top() + Vec2::new(8.0, 29.0 - g2.size().y / 2.0),
                                g2,
                                Color32::WHITE,
                            );
                        }
                    }
                }
            }
            if resp.clicked()
                && view.can_drill()
                && let Some(id) = hovered
                && tree.node(id).is_dir()
            {
                drill.push(id);
            }
        }
        ChartMode::Sunburst => {
            let center = rect.center();
            let max_r = (rect.width().min(rect.height()) * 0.47).max(80.0);
            let inner_r = max_r * 0.26;
            let max_depth = 3usize;
            let ring_w = (max_r - inner_r) / max_depth as f32;
            let arcs = &cache.arcs;
            let mut hovered_arc: Option<usize> = None;
            if let Some(pos) = pointer {
                let d = pos - center;
                let dist = d.length();
                if dist < inner_r {
                    hub_hot = view.stack.len() > 1;
                } else if dist <= max_r {
                    let depth = ((dist - inner_r) / ring_w).floor() as usize + 1;
                    let mut angle = d.y.atan2(d.x) + FRAC_PI_2;
                    if angle < 0.0 {
                        angle += TAU;
                    }
                    hovered_arc = arcs.iter().position(|a| {
                        a.depth == depth && angle >= a.start_angle && angle <= a.end_angle
                    });
                }
            }
            hovered = hovered_arc.map(|i| arcs[i].node);
            for (i, arc) in arcs.iter().enumerate() {
                let r0 = inner_r + (arc.depth - 1) as f32 * ring_w + 1.5;
                let r1 = r0 + ring_w - 3.0;
                let base = swatch_color(env, tree, first + arc.color_idx as u32, cur);
                let alpha = match arc.depth {
                    1 => 1.0,
                    2 => 0.82,
                    _ => 0.64,
                };
                let hot =
                    hovered_arc == Some(i) || (hovered.is_none() && listed_hover == Some(arc.node));
                let angles = (arc.start_angle - FRAC_PI_2, arc.end_angle - FRAC_PI_2);
                if env.phantom() {
                    let other = tree.node(arc.node).kind() == Kind::Other;
                    let fill = surface::arc_fill(arc.color_idx, arc.depth, i, other);
                    let line = if p.dark { phantom::PAPER } else { phantom::INK };
                    let line = Stroke::new(2.0_f32, line);
                    paint_arc_sector(&painter, center, r0, r1, angles.0, angles.1, fill, fill);
                    surface::arc_outline(&painter, center, (r0, r1), angles, line);
                    if hot {
                        for (width, color) in [(6.0_f32, phantom::RED_HOT), (2.0, phantom::PAPER)] {
                            let line = Stroke::new(width, color);
                            surface::arc_outline(&painter, center, (r0, r1), angles, line);
                        }
                    }
                    continue;
                }
                paint_arc_sector(
                    &painter,
                    center,
                    r0,
                    r1,
                    angles.0,
                    angles.1,
                    if hot {
                        base
                    } else {
                        base.gamma_multiply(alpha)
                    },
                    p.canvas_bg,
                );
            }
            let hub_name = if view.stack.len() == 1 {
                res.root.file_name().map_or_else(
                    || res.root.display().to_string(),
                    |n| n.to_string_lossy().into_owned(),
                )
            } else {
                tree.name(cur).into_owned()
            };
            if env.phantom() {
                let size = format_size(node.size, env.german());
                surface::hub(&painter, center, inner_r, hub_hot, &hub_name, &size);
            } else {
                painter.circle_filled(
                    center,
                    inner_r - 2.0,
                    if hub_hot { p.hover } else { p.panel_bg },
                );
                let hub_clip = painter
                    .with_clip_rect(Rect::from_center_size(center, Vec2::splat(inner_r * 1.8)));
                hub_clip.text(
                    center - Vec2::new(0.0, 8.0),
                    Align2::CENTER_CENTER,
                    hub_name,
                    FontId::proportional(11.5),
                    p.subtle,
                );
                hub_clip.text(
                    center + Vec2::new(0.0, 9.0),
                    Align2::CENTER_CENTER,
                    format_size(node.size, env.german()),
                    FontId::proportional(12.5),
                    p.text,
                );
            }
            if resp.clicked() && view.can_drill() {
                if let Some(i) = hovered_arc
                    && tree.node(arcs[i].node).is_dir()
                {
                    drill = layout::arc_chain(arcs, i);
                } else if hub_hot {
                    act.truncate = Some(view.stack.len() - 1);
                }
            }
        }
    }

    let drillable = hovered.is_some_and(|id| tree.node(id).is_dir()) || hub_hot;
    if drillable {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if let Some(id) = hovered {
        view.hover_next = Some(id);
        resp.on_hover_ui_at_pointer(|ui| tooltip_ui(ui, env, tree, id, cur));
    }
    act.drill.extend(drill);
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
    let steps = ((a1 - a0).abs() * 18.0).ceil().clamp(4.0, 64.0) as usize;
    let mut mesh = egui::Mesh::default();
    for i in 0..=steps {
        let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
        let (sa, ca) = a.sin_cos();
        mesh.vertices.push(egui::epaint::Vertex {
            pos: Pos2::new(center.x + r0 * ca, center.y + r0 * sa),
            uv: egui::epaint::WHITE_UV,
            color: fill,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: Pos2::new(center.x + r1 * ca, center.y + r1 * sa),
            uv: egui::epaint::WHITE_UV,
            color: fill,
        });
    }
    for i in 0..steps as u32 {
        let i0 = i * 2;
        let i1 = i0 + 1;
        let i2 = i0 + 2;
        let i3 = i0 + 3;
        mesh.indices.extend_from_slice(&[i0, i1, i2, i1, i3, i2]);
    }
    painter.add(egui::Shape::mesh(mesh));
    painter.line_segment(
        [
            Pos2::new(center.x + r0 * a0.cos(), center.y + r0 * a0.sin()),
            Pos2::new(center.x + r1 * a0.cos(), center.y + r1 * a0.sin()),
        ],
        Stroke::new(1.0_f32, stroke_color),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ui_string_has_a_german_translation() {
        let full = include_str!("ui.rs");
        let source = &full[..full.find("#[cfg(test)]").unwrap()];
        let mut missing = Vec::new();
        for marker in ["tr(", "self.t(", "env.t("] {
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
            "Rescan",
            "Switch view",
            "Copy path",
            "Up",
            "Quit",
            "Name",
            "Size",
            "Files",
            "Share",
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

    #[test]
    fn order_cache_sorts_each_key_both_ways() {
        use crate::scan::testing::{TempDir, scan};
        let d = TempDir::new("order");
        fs::write(d.0.join("b.txt"), vec![0u8; 10]).unwrap();
        fs::write(d.0.join("A.txt"), vec![0u8; 30]).unwrap();
        fs::create_dir(d.0.join("z")).unwrap();
        fs::write(d.0.join("z/1"), b"1").unwrap();
        fs::write(d.0.join("z/2"), b"2").unwrap();
        let r = scan(&d.0);
        let mut v = View::new();
        let names = |v: &View| -> Vec<String> {
            v.order
                .as_ref()
                .unwrap()
                .ids
                .iter()
                .map(|&i| r.tree.name(i).into_owned())
                .collect()
        };
        ensure_order(&mut v, &r.tree, 0);
        assert_eq!(names(&v), ["A.txt", "b.txt", "z"]);
        v.asc = true;
        ensure_order(&mut v, &r.tree, 0);
        assert_eq!(names(&v), ["z", "b.txt", "A.txt"]);
        v.key = SortKey::Name;
        ensure_order(&mut v, &r.tree, 0);
        assert_eq!(names(&v), ["A.txt", "b.txt", "z"]);
        v.asc = false;
        ensure_order(&mut v, &r.tree, 0);
        assert_eq!(names(&v), ["z", "b.txt", "A.txt"]);
        v.key = SortKey::Files;
        ensure_order(&mut v, &r.tree, 0);
        assert_eq!(names(&v)[0], "z");
    }

    #[test]
    fn ancestor_crumbs_start_at_home_or_root() {
        use std::path::Path;
        let under_home =
            ancestor_crumbs(Path::new("/home/u/a/b"), Some(Path::new("/home/u")), "Home");
        let labels: Vec<_> = under_home.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(labels, ["Home", "a"]);
        assert_eq!(under_home[0].1, Path::new("/home/u"));
        let elsewhere = ancestor_crumbs(Path::new("/srv/x"), Some(Path::new("/home/u")), "Home");
        let labels: Vec<_> = elsewhere.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(labels, ["/", "srv"]);
        assert!(ancestor_crumbs(Path::new("/"), None, "Home").is_empty());
    }
}
