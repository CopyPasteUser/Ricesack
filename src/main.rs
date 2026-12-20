use ricesack::{
    config::Settings,
    ui::{RicesackApp, app_icon},
};
use std::{env, path::PathBuf, process::ExitCode, time::Instant};

const HELP: &str = "RiceSack — a lightweight riceable disk usage analyzer

USAGE
  ricesack [DIR]
  ricesack --scan-bench <DIR>   scan without a window; print counters, time and peak RSS
  ricesack --help | --version

ENVIRONMENT
  RICESACK_TRACE_STARTUP=1      print the time to the first frame to stderr

RICEBOWL
  Export RICEBOWL_RICE=<windows10|luna|macos|phantom> to pick a skin. Without it the
  skin follows the active RiceBowl rice. RICEBOWL_COLOR_SCHEME=prefer-dark turns
  on the dark appearance while it is set to Automatic.
  Settings: ~/.config/ricesack/config.toml
";

/// Value of a `/proc/self/status` field in kB (e.g. `VmHWM`).
fn proc_status_kb(field: &str) -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|l| l.starts_with(field))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

fn scan_bench(dir: &std::path::Path) -> ExitCode {
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let r = ricesack::scan::scan_blocking(dir, &cancel, &mut |_| {});
    if let Some(e) = &r.root_error {
        eprintln!("ricesack: cannot scan {}: {e:?}", dir.display());
        return ExitCode::FAILURE;
    }
    println!(
        "dirs={} files={} bytes={} nodes={} names_kb={} tree_heap_kb={} errors={} denied={} other_fs={} hard_links={} elapsed_ms={} VmHWM_kB={} VmRSS_kB={}",
        r.stats.dirs,
        r.stats.files,
        r.stats.bytes,
        r.tree.len(),
        r.tree.names_bytes() / 1024,
        r.tree.heap_bytes() / 1024,
        r.stats.errors,
        r.stats.denied,
        r.stats.other_fs,
        r.stats.hard_links,
        r.elapsed.as_millis(),
        proc_status_kb("VmHWM:").unwrap_or(0),
        proc_status_kb("VmRSS:").unwrap_or(0),
    );
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let started_at = Instant::now();
    let bench = env::var_os("RICESACK_BENCH_FIRST_FRAME").is_some_and(|v| v == "1");
    let trace = env::var_os("RICESACK_TRACE_STARTUP").is_some_and(|v| v == "1");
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
            "--scan-bench" => {
                let Some(target) = env::args().skip_while(|a| a != "--scan-bench").nth(1) else {
                    eprintln!("ricesack: --scan-bench needs a directory");
                    return ExitCode::FAILURE;
                };
                return scan_bench(&PathBuf::from(target));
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
            if bench || trace {
                app.enable_first_frame_bench(started_at, bench);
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
