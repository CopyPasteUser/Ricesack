<div align="center">

<img src="assets/icons/ricesack-128.png" alt="RiceSack application icon" width="88">

# RiceSack

**How heavy is your rice sack? A small disk usage analyzer with four desktop looks.**

Shows what fills your disk as a list, a treemap or a sunburst. Written in Rust (egui); follows the
rice of [RiceBowl](https://github.com/CopyPasteUser/Ricebowl) and works fine without it.

[Features](#features) · [Install](#install) · [Shortcuts](#shortcuts) · [Skins](#skins) · [Configuration](#configuration)

**Version 1.0** · **Linux** · **X11 and Wayland** · **MIT licensed**

</div>

| Cobalt | Luna |
| :---: | :---: |
| [![RiceSack in the Cobalt look](docs/screenshots/windows10.png)](docs/screenshots/windows10.png) | [![RiceSack in the Luna look](docs/screenshots/luna.png)](docs/screenshots/luna.png) |
| **Meridian (macOS-like)** | **Phantom** |
| [![RiceSack in the Meridian look](docs/screenshots/macos.png)](docs/screenshots/macos.png) | [![RiceSack in the Phantom look](docs/screenshots/phantom.png)](docs/screenshots/phantom.png) |

<sub>Captures of the running app under RiceBowl, 22 December 2026, with example files.</sub>

## Features

- **Baobab/DaisyDisk style split view:** left a sortable list (name, share bar, exact size, file
  count; click a header to sort), right an interactive Treemap or Sunburst (`Ctrl+T`) with a hover
  tooltip (name, exact size, share of the parent folder, file count). Hovering a row highlights
  the matching tile and vice versa.
- **Navigation:** clickable breadcrumb, `Scan Folder...`, `Home`, `Rescan`, `Cancel` (only while
  scanning), `Up`. Click a folder in the list or the chart to drill down. `Open in file manager`
  (German: `In Dateimanager öffnen`) (button, context menu, `Ctrl+E`, double-click on a file) runs
  `xdg-open` detached and reports a failure honestly.
- **Honest states:** empty state with `Scan Home`, live counters while scanning (folders, files,
  bytes, unreadable items; no fake percentage because the total is unknown), a banner when a scan
  was cancelled (sizes are then partial), a real unreadable-items / permission-denied counter,
  and an error page when the root cannot be read.
- **Lean scanner:** one file system only (other mounts and `/proc`, `/sys`, `/dev`, `/run` are not
  entered), symlinks are never followed, hard links are counted once. Per folder all sub-folders
  and the 25 largest files are kept; the rest are folded into one `<N other files>` entry whose
  count and total size are exact, so totals never change. The tree is a compact arena (16 bytes
  per entry, one shared name pool, no per-node path); paths are rebuilt on demand.
- **Responsive:** below 700 px the list and the chart become a `List` / `Chart` toggle.
- **Live dark mode:** follows the desktop's XDG Portal `org.freedesktop.appearance color-scheme`
  via `gdbus monitor` (`PR_SET_PDEATHSIG` + killed on drop), with `gsettings` and `GTK_THEME`
  fallbacks; explicit Light/Dark wins. Luna stays light, like Windows XP.
- **English & German UI:** follows `LC_ALL` / `LC_MESSAGES` / `LANG` or manual choice; German uses
  formal "Sie", decimal comma `,` and `Strg` / `Umschalt` / `Entf` shortcut labels. A unit test
  enforces that every UI string has a German translation.
- **Accessibility & Identity:** AccessKit names on all buttons, list rows and sort headers;
  original blue Riceware sack icon (`assets/icons/`); Wayland app id `ricesack`.

## Install

**Finished program (Linux x86_64):** download the archive from
[Releases](https://github.com/CopyPasteUser/Ricesack/releases/latest), unpack it and run
`./install.sh`. It installs for your user only; no root rights and no Rust needed.

**From source:** needs a current [Rust toolchain](https://rustup.rs/).

```bash
git clone https://github.com/CopyPasteUser/Ricesack.git
cd Ricesack
./install.sh     # cargo install to ~/.cargo/bin, desktop entry and icons in ~/.local/share
ricesack [folder]
```

Develop with `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`.

## Shortcuts

Labels show `Ctrl` (German UI shows `Strg` / `Umschalt` / `Entf`).

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+O` | Scan Folder... |
| `F5` | Rescan |
| `Esc` | Cancel the running scan |
| `Ctrl+T` | Switch between Treemap and Sunburst |
| `Up` / `Down` | Select the previous / next entry |
| `Enter` | Open the selected folder |
| `Ctrl+E` | Open the selected entry (or the current folder) in the file manager |
| `Backspace` / `Alt+Up` | Go up one level |
| `Ctrl+C` | Copy the path of the selected entry (or the current folder) |
| `F1` | Keyboard shortcuts |
| `Ctrl+Q` | Quit |

## Skins

- **Cobalt** ("Windows 10" in the theme menu): flat toolbar, breakdown sidebar with colored swatches and proportional bars,
  Treemap/Sunburst canvas and status bar. Complete light and dark palettes.
- **Luna**: XP-style beige menu bar (`File` / `View` / `Help`), toolbar, breakdown list and status
  bar with a classic Luna-toned chart palette. Stays light, like XP.
- **Meridian (macOS-like)**: rounded top toolbar, clean sidebar and harmonious vibrant chart palette.
  Complete light and dark palettes.
- **Phantom**: original red, black and white comic look with its own title bar, window buttons and
  slanted controls.
- **System**: follows the active RiceBowl rice live: explicit `RICEBOWL_RICE` / `RICEBOWL_THEME`,
  then `base_theme` from `RICEBOWL_RICEFIELD_THEME_FILE`, then `RICEBOWL_DE_RECIPE`, falling back
  to Cobalt.

## Configuration

Settings live in `~/.config/ricesack/config.toml` (skin, language, appearance, default view).
Environment overrides: `RICEBOWL_RICE=<windows10|luna|macos|phantom>` selects a skin;
`RICEBOWL_COLOR_SCHEME=prefer-dark` requests dark mode while Appearance is set to Automatic.

## Limits

The skins are original drawings that imitate the layout and colours of their models. They do not
use any Microsoft or Apple assets, fonts or logos, and they are not pixel-exact copies.
Window title bars and buttons come from the compositor, except in Phantom, where RiceSack draws its own.
Apparent file sizes (`stat::len`) are reported rather than filesystem block allocations, and
symbolic links are intentionally skipped to avoid double-counting or loops. Read-only analyzer
(no built-in file deletion). Folders that cannot be read are counted, not hidden.

<details>
<summary><b>Measured memory and startup</b></summary>

Measured with `ricesack --scan-bench ~` (release build, one run of a headless scan, peak RSS
`VmHWM` read from `/proc/self/status`) on the development machine:

| Scan target | Folders | Files | Data | Peak RSS | Time |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `~` (home folder) | 186,883 | 1,956,996 | 714 GiB | 43.9 MB | 6.0 s |

The old scanner kept one `PathBuf` and `String` per file and used about 2 GB on the same kind of
tree. The process baseline (binary and libraries) is about 3.7 MB of that. Time to the first
frame (`RICESACK_TRACE_STARTUP=1`, release): about 60 ms on a live Wayland session, 276 ms under
the software-rendered headless compositor used for the screenshots. These numbers are
measurements of one machine, not guarantees; folders with very many long file names need more.

```bash
ricesack --scan-bench ~       # scan without a window, print counters, time and peak RSS
RICESACK_TRACE_STARTUP=1 ricesack
```

</details>

<details>
<summary><b>Dependencies</b></summary>

Zero extra heavy dependencies and no GTK.

- `eframe` / `egui` 0.33 (`glow`, `x11`, `wayland`, `accesskit`) — matches the Riceware suite.
- `libc` 0.2 — `PR_SET_PDEATHSIG` for the `gdbus monitor` child in `system_scheme.rs`.
- `serde` / `toml` — configuration persistence.

</details>

## Riceware

RiceSack is part of the Riceware suite for [RiceBowl](https://github.com/CopyPasteUser/Ricebowl):
[RiceField](https://github.com/CopyPasteUser/Ricefield) · [Taskotto](https://github.com/CopyPasteUser/Taskotto) · [Ricepaper](https://github.com/CopyPasteUser/Ricepaper) ·
[RiceView](https://github.com/CopyPasteUser/Riceview) · [RiceCalc](https://github.com/CopyPasteUser/Ricecalc) · [RiceBale](https://github.com/CopyPasteUser/Ricebale)

## License

RiceSack is independent of Microsoft and Apple. All bundled graphics are original.
MIT licensed.
