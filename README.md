<div align="center">

<img src="assets/icons/ricesack-128.png" alt="RiceSack application icon" width="88">

# RiceSack

**How heavy is your rice sack? A small Rust disk usage analyzer with three desktop personalities.**

A lightweight Linux disk usage analyzer (Rust + egui) with interactive Treemap and Sunburst views,
following the rice of [RiceBowl](https://github.com/CopyPasteUser/Ricebowl).
Part of the Riceware suite, next to [RiceField](https://github.com/CopyPasteUser/Ricefield),
[Taskotto](https://github.com/CopyPasteUser/Taskotto),
[Ricepaper](https://github.com/CopyPasteUser/Ricepaper),
[RiceView](https://github.com/CopyPasteUser/Riceview),
[RiceCalc](https://github.com/CopyPasteUser/Ricecalc) and
[RiceBale](https://github.com/CopyPasteUser/Ricebale).

[Features](#features) - [Skins](#skins) - [Shortcuts](#shortcuts) - [Install](#install) - [Configuration](#configuration)

**Linux** - **X11 and Wayland** - **MIT licensed**

</div>

| Windows 10 (Treemap) | XP Luna (Treemap) | macOS (Sunburst) |
| :---: | :---: | :---: |
| [![Windows 10 skin](docs/screenshots/windows10.png)](docs/screenshots/windows10.png) | [![XP Luna skin](docs/screenshots/luna.png)](docs/screenshots/luna.png) | [![macOS skin](docs/screenshots/macos.png)](docs/screenshots/macos.png) |

Every picture is an unedited capture of the running app.

## Features

- **Treemap & Sunburst views:** switch live between a proportional squarified Treemap and a
  seamless multi-ring Sunburst chart (`Ctrl+T` or toolbar toggle).
- **Interactive drill-down:** hover any tile or arc for name, exact size and percentage share;
  click any folder tile, arc or sidebar entry to drill in; press `Backspace` or `Up` to go back.
- **Safe background scanner:** recursively measures folder sizes without following symlinks on
  a cancellable background thread (`Arc<AtomicBool>` stopped on drop; event-driven repaint via
  `mpsc`, zero polling).
- **Live dark mode:** follows the desktop's XDG Portal `org.freedesktop.appearance color-scheme`
  via `gdbus monitor` (`PR_SET_PDEATHSIG` + killed on drop), with `gsettings` and `GTK_THEME`
  fallbacks; explicit Light/Dark wins. Luna stays light, like Windows XP.
- **English & German UI:** follows `LC_ALL` / `LC_MESSAGES` / `LANG` or manual choice; German uses
  formal "Sie", decimal comma `,` and `Strg` / `Umschalt` / `Entf` shortcut labels. A unit test
  enforces that every UI string has a German translation.
- **Accessibility & Identity:** AccessKit names on all buttons; original blue Riceware sack icon
  (`assets/icons/`, SVG + small SVG + 16–256 px PNGs); Wayland app id `ricesack` matching
  `ricesack.desktop`.
- **Fast startup:** fonts and the initial portal check run off the first frame (~72 ms median on
  live Wayland in release mode).

## Shortcuts

Labels show `Ctrl` (German UI shows `Strg` / `Umschalt` / `Entf`).

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+O` | Open folder |
| `F5` | Rescan current folder |
| `Ctrl+T` | Switch between Treemap and Sunburst |
| `Ctrl+C` | Copy active folder path |
| `Backspace` | Go up one level |
| `F1` | Keyboard shortcuts |
| `Ctrl+Q` | Quit |

## Skins

- **Windows 10**: flat toolbar, breakdown sidebar with colored swatches and proportional bars,
  Treemap/Sunburst canvas and status bar. Complete light and dark palettes.
- **Luna**: XP-style beige menu bar (`File` / `View` / `Help`), toolbar, breakdown list and status
  bar with a classic Luna-toned chart palette. Stays light, like XP.
- **Mac (Meridian)**: rounded top toolbar, clean sidebar and harmonious vibrant chart palette.
  Complete light and dark palettes.
- **System**: follows the active RiceBowl rice live: explicit `RICEBOWL_RICE` / `RICEBOWL_THEME`,
  then `base_theme` from `RICEBOWL_RICEFIELD_THEME_FILE`, then `RICEBOWL_DE_RECIPE`, falling back
  to Windows 10.

### What is approximate

The skins are original drawings that imitate the layout and colours of their models. They do not
use any Microsoft or Apple assets, fonts or logos, and they are not pixel-exact copies.
Window title bars and window buttons come from the compositor (the rice), not from RiceSack.
Apparent file sizes (`stat::len`) are reported rather than filesystem block allocations, and
symbolic links are intentionally skipped to avoid double-counting or loops. Read-only analyzer
in v1 (no built-in file deletion).

## Install

Needs a current [Rust toolchain](https://rustup.rs/) and an X11 or Wayland session.

```bash
git clone https://github.com/CopyPasteUser/Ricesack.git
cd Ricesack
./install.sh     # cargo install to ~/.cargo/bin, desktop entry and icons in ~/.local/share
ricesack [folder]
```

Develop with `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`.

## Configuration

Settings live in `~/.config/ricesack/config.toml` (skin, language, appearance, default view).
Environment overrides: `RICEBOWL_RICE=<windows10|luna|macos>` selects a skin;
`RICEBOWL_COLOR_SCHEME=prefer-dark` requests dark mode while Appearance is set to Automatic.

## Dependencies

Zero extra heavy dependencies and no GTK.

- `eframe` / `egui` 0.33 (`glow`, `x11`, `wayland`, `accesskit`) — matches the Riceware suite.
- `libc` 0.2 — `PR_SET_PDEATHSIG` for the `gdbus monitor` child in `system_scheme.rs`.
- `serde` / `toml` — configuration persistence.

## License

RiceSack is independent of Microsoft and Apple. All bundled graphics are original.
MIT licensed.
