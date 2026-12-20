use ricesack::{
    config::Settings,
    ui::{RicesackApp, app_icon},
};
use std::{env, path::PathBuf, process::ExitCode, time::Instant};

const HELP: &str = "RiceSack — a lightweight riceable disk usage analyzer

USAGE
  ricesack [DIR]
  ricesack --help | --version

RICEBOWL
  Export RICEBOWL_RICE=<windows10|luna|macos> to pick a skin. Without it the
  skin follows the active RiceBowl rice. RICEBOWL_COLOR_SCHEME=prefer-dark turns
  on the dark appearance while it is set to Automatic.
  Settings: ~/.config/ricesack/config.toml
";

fn main() -> ExitCode {
    let started_at = Instant::now();
    let bench = env::var_os("RICESACK_BENCH_FIRST_FRAME").is_some_and(|v| v == "1");
    let mut dir = None;
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "--help" | "-h" => {
                print!("{HELP}");
                return ExitCode::SUCCESS;
            }
            "--version" | "-V" => {
                println!("RiceSack {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            other if other.starts_with("--") => {
                eprintln!("ricesack: unknown option {other}");
                return ExitCode::FAILURE;
            }
            path => {
                if dir.is_none() {
                    dir = Some(PathBuf::from(path));
                }
            }
        }
    }
    let settings = Settings::load();
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("RiceSack")
        .with_inner_size([1000.0, 700.0])
        .with_min_inner_size([560.0, 380.0])
        .with_app_id("ricesack");
    if let Some(icon) = app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let result = eframe::run_native(
        "RiceSack",
        options,
        Box::new(move |cc| {
            let mut app = RicesackApp::new(&cc.egui_ctx, settings, dir);
            if bench {
                app.enable_first_frame_bench(started_at);
            }
            Ok(Box::new(app))
        }),
    );
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("ricesack: GUI startup failed: {error}");
            ExitCode::FAILURE
        }
    }
}
