//! Tiny string table: English text is the key, German is looked up.
//! German uses the formal "Sie".
use crate::config::Language;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lang {
    En,
    De,
}

impl Lang {
    pub fn resolve(setting: Language) -> Self {
        Self::resolve_with(setting, |k| std::env::var(k).ok())
    }

    pub fn resolve_with(setting: Language, var: impl Fn(&str) -> Option<String>) -> Self {
        match setting {
            Language::English => Self::En,
            Language::German => Self::De,
            Language::Auto => {
                let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
                    .iter()
                    .find_map(|k| var(k).filter(|v| !v.is_empty()))
                    .unwrap_or_default();
                if locale.to_ascii_lowercase().starts_with("de") {
                    Self::De
                } else {
                    Self::En
                }
            }
        }
    }
}

pub fn tr(lang: Lang, key: &str) -> &str {
    if lang == Lang::En {
        return key;
    }
    German
        .iter()
        .find(|(en, _)| *en == key)
        .map_or(key, |(_, de)| de)
}

pub fn shortcut_label(shortcut: &str, german: bool) -> String {
    if !german {
        return shortcut.to_owned();
    }
    shortcut
        .replace("Ctrl", "Strg")
        .replace("Shift", "Umschalt")
        .replace("Del", "Entf")
}

pub fn has_german(key: &str) -> bool {
    German.iter().any(|(en, _)| *en == key)
}

#[allow(non_upper_case_globals)]
static German: &[(&str, &str)] = &[
    ("File", "Datei"),
    ("View", "Ansicht"),
    ("Help", "Hilfe"),
    ("Open folder", "Ordner öffnen"),
    ("Open...", "Öffnen..."),
    ("Folder", "Ordner"),
    ("Rescan", "Neu scannen"),
    ("Up", "Nach oben"),
    ("Treemap", "Treemap"),
    ("Sunburst", "Sunburst"),
    ("Switch view", "Ansicht wechseln"),
    ("Copy path", "Pfad kopieren"),
    ("Path copied.", "Pfad kopiert."),
    ("Scanning...", "Wird gescannt..."),
    ("Total size", "Gesamtgröße"),
    ("Files", "Dateien"),
    ("Name", "Name"),
    ("Size", "Größe"),
    ("Share", "Anteil"),
    ("Empty folder", "Leerer Ordner"),
    ("Skin", "Darstellung"),
    ("Appearance", "Erscheinungsbild"),
    (
        "Automatic (follow desktop)",
        "Automatisch (folgt dem Desktop)",
    ),
    ("Light", "Hell"),
    ("Dark", "Dunkel"),
    ("Language", "Sprache"),
    ("Automatic", "Automatisch"),
    ("English", "Englisch"),
    ("German", "Deutsch"),
    ("Windows 10", "Windows 10"),
    ("Luna", "Luna"),
    ("Mac", "Mac"),
    ("System (follow rice)", "System (folgt dem Rice)"),
    ("More", "Mehr"),
    ("About RiceSack", "Über RiceSack"),
    ("Keyboard shortcuts", "Tastenkürzel"),
    ("Quit", "Beenden"),
    ("Close", "Schließen"),
    ("Cancel", "Abbrechen"),
    ("Open", "Öffnen"),
    ("OK", "OK"),
    (
        "A small riceable disk usage analyzer for RiceBowl.",
        "Eine kleine, riceable Speicherplatz-Analyse für RiceBowl.",
    ),
    (
        "The Luna skin has no dark variant, like Windows XP.",
        "Die Luna-Darstellung hat wie Windows XP keine dunkle Variante.",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_and_checks_duplicates() {
        assert_eq!(tr(Lang::De, "Rescan"), "Neu scannen");
        assert_eq!(tr(Lang::En, "Rescan"), "Rescan");
        let mut keys: Vec<_> = German.iter().map(|(k, _)| *k).collect();
        keys.sort_unstable();
        let n = keys.len();
        keys.dedup();
        assert_eq!(n, keys.len());
    }
}
