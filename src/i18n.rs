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
        .replace("Enter", "Eingabe")
        .replace("Backspace", "Rücktaste")
        .replace("Down", "Pfeil runter")
        .replace("Up", "Pfeil hoch")
}

pub fn has_german(key: &str) -> bool {
    German.iter().any(|(en, _)| *en == key)
}

#[allow(non_upper_case_globals)]
static German: &[(&str, &str)] = &[
    ("File", "Datei"),
    ("View", "Ansicht"),
    ("Help", "Hilfe"),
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
    ("Scan Folder", "Ordner scannen"),
    ("Scan Folder…", "Ordner scannen…"),
    ("Scan", "Scannen"),
    ("Scan Home", "Home-Ordner scannen"),
    ("Home", "Home-Ordner"),
    ("Open in file manager", "In Dateimanager öffnen"),
    (
        "Could not open the file manager",
        "Der Dateimanager konnte nicht geöffnet werden",
    ),
    ("Cancel scan", "Scan abbrechen"),
    ("Cancelling…", "Wird abgebrochen…"),
    ("Select entry", "Eintrag auswählen"),
    ("Open selected folder", "Ausgewählten Ordner öffnen"),
    ("List", "Liste"),
    ("Chart", "Diagramm"),
    ("Folders", "Ordner"),
    ("Rescan from here", "Ab hier neu scannen"),
    ("Parent folders", "Übergeordnete Ordner"),
    ("Elapsed", "Verstrichene Zeit"),
    ("items not readable", "Elemente nicht lesbar"),
    ("permission denied", "Zugriff verweigert"),
    (
        "Other filesystems skipped",
        "Andere Dateisysteme übersprungen",
    ),
    ("other files", "weitere Dateien"),
    ("Nothing scanned yet", "Noch nichts gescannt"),
    (
        "Choose a folder to see what uses your disk space.",
        "Wählen Sie einen Ordner, um zu sehen, was Speicherplatz belegt.",
    ),
    (
        "The total is unknown until the scan finishes.",
        "Die Gesamtgröße ist erst nach Abschluss des Scans bekannt.",
    ),
    (
        "Scan cancelled. Results are partial: sizes are incomplete.",
        "Scan abgebrochen. Die Ergebnisse sind unvollständig: Die Größen sind nicht vollständig.",
    ),
    (
        "Could not scan this folder",
        "Dieser Ordner konnte nicht gescannt werden",
    ),
    ("This path is not a folder.", "Dieser Pfad ist kein Ordner."),
    (
        "This folder cannot be read.",
        "Dieser Ordner kann nicht gelesen werden.",
    ),
    ("Show hidden folders", "Versteckte Ordner anzeigen"),
    ("Share of parent folder", "Anteil am übergeordneten Ordner"),
    (
        "Click to open this folder.",
        "Klicken Sie, um diesen Ordner zu öffnen.",
    ),
    (
        "Smaller files are grouped to save memory. Their count and total size are exact.",
        "Kleinere Dateien sind zusammengefasst, um Speicher zu sparen. Anzahl und Gesamtgröße sind exakt.",
    ),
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
    ("Phantom", "Phantom"),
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
        assert!(German.iter().all(|(k, v)| !k.is_empty() && !v.is_empty()));
        keys.sort_unstable();
        let n = keys.len();
        keys.dedup();
        assert_eq!(n, keys.len());
    }

    #[test]
    fn german_uses_formal_address_and_key_names() {
        for (_, de) in German {
            for informal in [" du ", " dein", " dir ", "Du ", "Dein"] {
                assert!(!de.contains(informal), "informal German: {de}");
            }
        }
        assert_eq!(shortcut_label("Ctrl+Shift+Del", true), "Strg+Umschalt+Entf");
        assert_eq!(shortcut_label("Enter", true), "Eingabe");
        assert_eq!(
            shortcut_label("Backspace / Alt+Up", true),
            "Rücktaste / Alt+Pfeil hoch"
        );
        assert_eq!(shortcut_label("Ctrl+O", false), "Ctrl+O");
    }
}
