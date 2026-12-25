//! Settings (`~/.config/ricesack/config.toml`) and rice/skin selection.
use serde::{Deserialize, Serialize};
use std::{env, fs, io, path::PathBuf};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    #[default]
    System,
    Windows10,
    Luna,
    Macos,
    Phantom,
}

impl Theme {
    pub const OFFERED: [Self; 5] = [
        Self::System,
        Self::Windows10,
        Self::Luna,
        Self::Macos,
        Self::Phantom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System (follow rice)",
            Self::Windows10 => "Windows 10",
            Self::Luna => "Luna",
            Self::Macos => "Mac",
            Self::Phantom => "Phantom",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name
            .trim()
            .to_ascii_lowercase()
            .replace(['_', ' '], "-")
            .as_str()
        {
            "system" | "default" => Some(Self::System),
            "windows10" | "windows-10" | "win10" | "10" | "cobalt" => Some(Self::Windows10),
            "xp" | "xp-luna" | "windows-xp" | "windowsxp" | "luna" => Some(Self::Luna),
            "macos" | "mac-os" | "mac" | "macrice" | "meridian" => Some(Self::Macos),
            "phantom" | "noir" | "noir-comic" => Some(Self::Phantom),
            _ => None,
        }
    }

    pub fn resolve(self, detected: Option<Self>) -> Self {
        match self {
            Self::System => detected
                .filter(|t| *t != Self::System)
                .unwrap_or(Self::Windows10),
            concrete => concrete,
        }
    }
}

pub fn detect_rice() -> Option<Theme> {
    for key in ["RICEBOWL_RICE", "RICEBOWL_THEME"] {
        if let Ok(val) = env::var(key)
            && let Some(theme) = Theme::parse(&val).filter(|t| *t != Theme::System)
        {
            return Some(theme);
        }
    }
    if let Some(active) = crate::active_theme::load()
        && let Some(theme) = Theme::parse(&active.base_theme).filter(|t| *t != Theme::System)
    {
        return Some(theme);
    }
    detect_rice_from(
        |key| env::var(key).ok(),
        |path| fs::read_to_string(path).ok(),
        read_active_recipe_file,
    )
}

/// Path of the live RiceBowl selection file (`.active-recipe`).
pub fn active_recipe_path(var: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    if let Some(base) = var("XDG_CONFIG_HOME").filter(|v| v.starts_with('/')) {
        return Some(PathBuf::from(base).join("ricebowl/recipes/.active-recipe"));
    }
    let home = var("HOME").filter(|v| !v.is_empty())?;
    Some(PathBuf::from(home).join(".config/ricebowl/recipes/.active-recipe"))
}

/// Reads the selection file only if it is a small, private, regular file
/// owned by the current user. Anything else is ignored.
pub fn read_active_recipe_file(path: &std::path::Path) -> Option<String> {
    use std::io::Read;
    use std::os::unix::fs::MetadataExt;
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.file_type().is_file()
        || meta.len() > ACTIVE_RECIPE_MAX
        || meta.mode() & 0o077 != 0
        // SAFETY: geteuid has no preconditions and cannot fail.
        || meta.uid() != unsafe { libc::geteuid() }
    {
        return None;
    }
    let mut text = String::new();
    fs::File::open(path)
        .ok()?
        .take(ACTIVE_RECIPE_MAX + 1)
        .read_to_string(&mut text)
        .ok()?;
    (text.len() as u64 <= ACTIVE_RECIPE_MAX).then_some(text)
}

const ACTIVE_RECIPE_MAX: u64 = 2048;

/// Extracts a strictly validated `"active":"<id>"` value from the selection JSON.
pub fn parse_active_recipe(text: &str) -> Option<String> {
    let text = text.trim();
    if !(text.starts_with('{') && text.ends_with('}')) || text.len() as u64 > ACTIVE_RECIPE_MAX {
        return None;
    }
    let after = text.split_once("\"active\"")?.1.trim_start();
    let after = after.strip_prefix(':')?.trim_start();
    let id = after.strip_prefix('"')?.split_once('"')?.0;
    let mut chars = id.chars();
    let valid = (2..=32).contains(&id.len())
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    valid.then(|| id.to_owned())
}

/// Maps a RiceBowl recipe id to a skin.
pub fn theme_for_recipe(id: &str) -> Option<Theme> {
    match id {
        "win10" => Some(Theme::Windows10),
        "xp-luna-columns" | "xp-luna" => Some(Theme::Luna),
        "meridian" => Some(Theme::Macos),
        "phantom" => Some(Theme::Phantom),
        _ => None,
    }
}

/// Resolution order: explicit env, live `.active-recipe`, RiceProfile file,
/// then the (possibly stale) `RICEBOWL_DE_RECIPE`.
pub fn detect_rice_from(
    var: impl Fn(&str) -> Option<String>,
    read: impl Fn(&str) -> Option<String>,
    read_active: impl Fn(&std::path::Path) -> Option<String>,
) -> Option<Theme> {
    for key in ["RICEBOWL_RICE", "RICEBOWL_THEME"] {
        if let Some(theme) = var(key)
            .and_then(|v| Theme::parse(&v))
            .filter(|t| *t != Theme::System)
        {
            return Some(theme);
        }
    }
    if let Some(theme) = active_recipe_path(&var)
        .and_then(|path| read_active(&path))
        .and_then(|text| parse_active_recipe(&text))
        .and_then(|id| theme_for_recipe(&id))
    {
        return Some(theme);
    }
    if let Some(theme) = var("RICEBOWL_RICEFIELD_THEME_FILE")
        .and_then(|file| read(&file))
        .and_then(|source| {
            source.lines().find_map(|line| {
                let (key, value) = line.split_once('=')?;
                (key.trim() == "base_theme")
                    .then(|| Theme::parse(value.trim().trim_matches('"')))
                    .flatten()
                    .filter(|t| *t != Theme::System)
            })
        })
    {
        return Some(theme);
    }
    var("RICEBOWL_DE_RECIPE")
        .and_then(|v| Theme::parse(&v))
        .filter(|t| *t != Theme::System)
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    #[default]
    Auto,
    English,
    German,
    Romanian,
    French,
    Spanish,
    Italian,
    Portuguese,
    Dutch,
    Polish,
}

impl Language {
    pub const ALL: [Self; 10] = [
        Self::Auto,
        Self::English,
        Self::German,
        Self::Romanian,
        Self::French,
        Self::Spanish,
        Self::Italian,
        Self::Portuguese,
        Self::Dutch,
        Self::Polish,
    ];

    pub const fn native_label(self) -> &'static str {
        match self {
            Self::Auto => "Automatic",
            Self::English => "English",
            Self::German => "Deutsch",
            Self::Romanian => "Română",
            Self::French => "Français",
            Self::Spanish => "Español",
            Self::Italian => "Italiano",
            Self::Portuguese => "Português",
            Self::Dutch => "Nederlands",
            Self::Polish => "Polski",
        }
    }

    pub const fn is_partial(self) -> bool {
        matches!(
            self,
            Self::French
                | Self::Spanish
                | Self::Italian
                | Self::Portuguese
                | Self::Dutch
                | Self::Polish
        )
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Appearance {
    #[default]
    Auto,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChartMode {
    #[default]
    Treemap,
    Sunburst,
}

pub fn resolve_dark(
    appearance: Appearance,
    system: Option<bool>,
    fallback: impl FnOnce() -> bool,
) -> bool {
    match appearance {
        Appearance::Light => false,
        Appearance::Dark => true,
        Appearance::Auto => system.unwrap_or_else(fallback),
    }
}

pub fn env_prefers_dark(var: impl Fn(&str) -> Option<String>) -> Option<bool> {
    if let Some(scheme) = var("RICEBOWL_COLOR_SCHEME").filter(|v| !v.trim().is_empty()) {
        let scheme = scheme.trim().to_ascii_lowercase();
        return Some(scheme == "prefer-dark" || scheme == "dark");
    }
    var("GTK_THEME")
        .filter(|v| !v.is_empty())
        .map(|v| {
            v.to_ascii_lowercase().ends_with(":dark") || v.to_ascii_lowercase().ends_with("-dark")
        })
        .filter(|dark| *dark)
}

pub const CONFIG_VERSION: u32 = 1;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Settings {
    pub config_version: u32,
    pub theme: Theme,
    pub language: Language,
    pub appearance: Appearance,
    pub view: ChartMode,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            config_version: CONFIG_VERSION,
            theme: Theme::System,
            language: Language::Auto,
            appearance: Appearance::Auto,
            view: ChartMode::Treemap,
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let Ok(path) = config_file() else {
            return Self::default();
        };
        fs::read_to_string(path)
            .ok()
            .and_then(|text| Self::parse(&text))
            .unwrap_or_default()
    }

    pub fn parse(text: &str) -> Option<Self> {
        let table: toml::Table = toml::from_str(text).ok()?;
        let mut settings: Self = table.try_into().ok()?;
        settings.config_version = CONFIG_VERSION;
        Some(settings)
    }

    pub fn save(&self) -> io::Result<()> {
        let path = config_file()?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let text = toml::to_string_pretty(self).map_err(io::Error::other)?;
        fs::write(path, text)
    }
}

pub fn config_file() -> io::Result<PathBuf> {
    if let Some(base) = env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        let base = PathBuf::from(base);
        if base.is_absolute() {
            return Ok(base.join("ricesack/config.toml"));
        }
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "XDG_CONFIG_HOME must be absolute",
        ));
    }
    let home = env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?;
    Ok(PathBuf::from(home).join(".config/ricesack/config.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_profile_beats_stale_de_recipe_and_explicit_beats_both() {
        let live_and_stale = |k: &str| match k {
            "RICEBOWL_RICEFIELD_THEME_FILE" => Some("/run/rf.toml".to_owned()),
            "RICEBOWL_DE_RECIPE" => Some("meridian".to_owned()),
            _ => None,
        };
        assert_eq!(
            detect_rice_from(
                live_and_stale,
                |_| Some("base_theme = \"xp-luna\"\n".to_owned()),
                |_| None
            ),
            Some(Theme::Luna)
        );
        let explicit = |k: &str| match k {
            "RICEBOWL_RICE" => Some("cobalt".to_owned()),
            "RICEBOWL_RICEFIELD_THEME_FILE" => Some("/run/rf.toml".to_owned()),
            _ => None,
        };
        assert_eq!(
            detect_rice_from(
                explicit,
                |_| Some("base_theme = \"xp-luna\"\n".to_owned()),
                |_| Some("{\"active\":\"phantom\"}".to_owned())
            ),
            Some(Theme::Windows10)
        );
    }

    #[test]
    fn settings_round_trip() {
        let s = Settings {
            theme: Theme::Macos,
            view: ChartMode::Sunburst,
            ..Settings::default()
        };
        let toml_text = toml::to_string_pretty(&s).unwrap();
        assert_eq!(Settings::parse(&toml_text).unwrap(), s);
    }

    fn home_env(k: &str) -> Option<String> {
        (k == "HOME").then(|| "/home/x".to_owned())
    }

    fn with_file(json: &'static str, extra: Option<(&'static str, &'static str)>) -> Option<Theme> {
        let var = move |k: &str| match (k, extra) {
            (key, Some((name, val))) if key == name => Some(val.to_owned()),
            _ => home_env(k),
        };
        detect_rice_from(
            var,
            |_| Some("base_theme = \"win7\"\n".to_owned()),
            |path| {
                assert!(path.ends_with(".config/ricebowl/recipes/.active-recipe"));
                Some(json.to_owned())
            },
        )
    }

    #[test]
    fn phantom_parses_and_is_offered() {
        for name in ["phantom", "Noir", "noir-comic", "noir comic"] {
            assert_eq!(Theme::parse(name), Some(Theme::Phantom), "{name}");
        }
        assert!(Theme::OFFERED.contains(&Theme::Phantom));
        assert_eq!(Theme::Phantom.label(), "Phantom");
        let s = Settings {
            theme: Theme::Phantom,
            ..Settings::default()
        };
        let text = toml::to_string_pretty(&s).unwrap();
        assert!(text.contains("phantom"));
        assert_eq!(Settings::parse(&text).unwrap(), s);
    }

    #[test]
    fn active_recipe_maps_to_skins() {
        for (id, theme) in [
            ("win10", Theme::Windows10),
            ("xp-luna-columns", Theme::Luna),
            ("xp-luna", Theme::Luna),
            ("meridian", Theme::Macos),
            ("phantom", Theme::Phantom),
        ] {
            let json = format!(
                "{{\"schema_version\":2,\"active\":\"{id}\",\"previous\":\"win10\",\"active_sha256\":\"ab\"}}"
            );
            assert_eq!(parse_active_recipe(&json).as_deref(), Some(id));
            assert_eq!(theme_for_recipe(id), Some(theme));
        }
        assert_eq!(theme_for_recipe("unknown"), None);
    }

    #[test]
    fn active_recipe_beats_profile_and_stale_recipe_but_not_env() {
        let json = "{\"schema_version\":1,\"active\":\"phantom\",\"previous\":\"win10\"}";
        assert_eq!(with_file(json, None), Some(Theme::Phantom));
        assert_eq!(
            with_file(json, Some(("RICEBOWL_DE_RECIPE", "meridian"))),
            Some(Theme::Phantom)
        );
        assert_eq!(
            with_file(json, Some(("RICEBOWL_RICE", "luna"))),
            Some(Theme::Luna)
        );
        // Unknown recipe falls through to the profile file, which says win7 (no skin).
        assert_eq!(with_file("{\"active\":\"custom\"}", None), None);
        assert_eq!(
            with_file(
                "{\"active\":\"custom\"}",
                Some(("RICEBOWL_DE_RECIPE", "meridian"))
            ),
            Some(Theme::Macos)
        );
    }

    #[test]
    fn malformed_active_recipe_is_ignored() {
        for bad in [
            "",
            "active: phantom",
            "{\"active\":phantom}",
            "{\"active\":\"Phantom\"}",
            "{\"active\":\"../x\"}",
            "{\"active\":\"p\"}",
            "{\"active\":\"-bad\"}",
            "{\"active_sha256\":\"phantom\"}",
        ] {
            assert_eq!(parse_active_recipe(bad), None, "{bad}");
        }
        let big = format!("{{\"active\":\"phantom\",\"x\":\"{}\"}}", "a".repeat(3000));
        assert_eq!(parse_active_recipe(&big), None);
    }

    #[test]
    fn active_recipe_path_prefers_absolute_xdg() {
        let var = |k: &str| match k {
            "XDG_CONFIG_HOME" => Some("/cfg".to_owned()),
            "HOME" => Some("/home/x".to_owned()),
            _ => None,
        };
        assert_eq!(
            active_recipe_path(var).unwrap(),
            PathBuf::from("/cfg/ricebowl/recipes/.active-recipe")
        );
        let relative = |k: &str| match k {
            "XDG_CONFIG_HOME" => Some("cfg".to_owned()),
            "HOME" => Some("/home/x".to_owned()),
            _ => None,
        };
        assert_eq!(
            active_recipe_path(relative).unwrap(),
            PathBuf::from("/home/x/.config/ricebowl/recipes/.active-recipe")
        );
    }

    #[test]
    fn active_recipe_file_safety_checks() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let d = crate::scan::testing::TempDir::new("active");
        let json = "{\"schema_version\":1,\"active\":\"phantom\"}";
        let good = d.0.join("good");
        fs::write(&good, json).unwrap();
        fs::set_permissions(&good, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(read_active_recipe_file(&good).as_deref(), Some(json));
        let open = d.0.join("open");
        fs::write(&open, json).unwrap();
        fs::set_permissions(&open, fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(read_active_recipe_file(&open), None);
        let big = d.0.join("big");
        fs::write(&big, vec![b' '; 4000]).unwrap();
        fs::set_permissions(&big, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(read_active_recipe_file(&big), None);
        let link = d.0.join("link");
        symlink(&good, &link).unwrap();
        assert_eq!(read_active_recipe_file(&link), None);
        assert_eq!(read_active_recipe_file(&d.0.join("missing")), None);
    }
}
