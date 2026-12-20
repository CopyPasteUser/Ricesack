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
}

impl Theme {
    pub const OFFERED: [Self; 4] = [Self::System, Self::Windows10, Self::Luna, Self::Macos];

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System (follow rice)",
            Self::Windows10 => "Windows 10",
            Self::Luna => "Luna",
            Self::Macos => "Mac",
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
    detect_rice_from(
        |key| env::var(key).ok(),
        |path| fs::read_to_string(path).ok(),
    )
}

pub fn detect_rice_from(
    var: impl Fn(&str) -> Option<String>,
    read: impl Fn(&str) -> Option<String>,
) -> Option<Theme> {
    for key in ["RICEBOWL_RICE", "RICEBOWL_THEME"] {
        if let Some(theme) = var(key)
            .and_then(|v| Theme::parse(&v))
            .filter(|t| *t != Theme::System)
        {
            return Some(theme);
        }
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
            detect_rice_from(live_and_stale, |_| Some(
                "base_theme = \"xp-luna\"\n".to_owned()
            )),
            Some(Theme::Luna)
        );
        let explicit = |k: &str| match k {
            "RICEBOWL_RICE" => Some("cobalt".to_owned()),
            "RICEBOWL_RICEFIELD_THEME_FILE" => Some("/run/rf.toml".to_owned()),
            _ => None,
        };
        assert_eq!(
            detect_rice_from(explicit, |_| Some("base_theme = \"xp-luna\"\n".to_owned())),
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
}
