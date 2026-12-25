//! Multi-language string tables: English is the key; German and Romanian are complete.
//! French, Spanish, Italian, Portuguese, Dutch and Polish cover core UI labels.
use crate::config::Language;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lang {
    En,
    De,
    Ro,
    Fr,
    Es,
    It,
    Pt,
    Nl,
    Pl,
}

impl Lang {
    pub fn resolve(setting: Language) -> Self {
        Self::resolve_with_prefs(
            setting,
            |k| std::env::var(k).ok(),
            read_ricebowl_ui_language(),
        )
    }

    pub fn resolve_with(setting: Language, var: impl Fn(&str) -> Option<String>) -> Self {
        Self::resolve_with_prefs(setting, var, None)
    }

    pub fn resolve_with_prefs(
        setting: Language,
        var: impl Fn(&str) -> Option<String>,
        ricebowl_pref: Option<String>,
    ) -> Self {
        match setting {
            Language::English => Self::En,
            Language::German => Self::De,
            Language::Romanian => Self::Ro,
            Language::French => Self::Fr,
            Language::Spanish => Self::Es,
            Language::Italian => Self::It,
            Language::Portuguese => Self::Pt,
            Language::Dutch => Self::Nl,
            Language::Polish => Self::Pl,
            Language::Auto => {
                for key in ["LC_ALL", "LC_MESSAGES", "LANGUAGE"] {
                    if let Some(val) = var(key).filter(|v| !v.is_empty()) {
                        return Self::from_locale(&val);
                    }
                }
                if let Some(pref) = ricebowl_pref.filter(|v| !v.is_empty() && v != "auto") {
                    return Self::from_locale(&pref);
                }
                if let Some(val) = var("LANG").filter(|v| !v.is_empty()) {
                    return Self::from_locale(&val);
                }
                Self::En
            }
        }
    }

    pub fn from_locale(locale: &str) -> Self {
        let primary = locale.split(':').next().unwrap_or("");
        let code = primary.split(['_', '-', '.', '@']).next().unwrap_or("");
        if code.eq_ignore_ascii_case("de") {
            Self::De
        } else if code.eq_ignore_ascii_case("ro") {
            Self::Ro
        } else if code.eq_ignore_ascii_case("fr") {
            Self::Fr
        } else if code.eq_ignore_ascii_case("es") {
            Self::Es
        } else if code.eq_ignore_ascii_case("it") {
            Self::It
        } else if code.eq_ignore_ascii_case("pt") {
            Self::Pt
        } else if code.eq_ignore_ascii_case("nl") {
            Self::Nl
        } else if code.eq_ignore_ascii_case("pl") {
            Self::Pl
        } else {
            Self::En
        }
    }
}

/// Safely read ``$XDG_CONFIG_HOME/ricebowl/ui-language.json`` (rejects symlinks & oversized files).
pub fn read_ricebowl_ui_language() -> Option<String> {
    use std::path::PathBuf;
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    let path = base.join("ricebowl").join("ui-language.json");
    let meta = std::fs::symlink_metadata(&path).ok()?;
    if !meta.file_type().is_file() || meta.len() > 1024 {
        return None;
    }
    let text = std::fs::read_to_string(&path).ok()?;
    if !text.contains("\"version\": 1") && !text.contains("\"version\":1") {
        return None;
    }
    let (_, after) = text.split_once("\"language\"")?;
    let after = after.trim_start().strip_prefix(':')?.trim_start();
    let rest = after.strip_prefix('"')?;
    let (code, _) = rest.split_once('"')?;
    (code != "auto" && !code.is_empty()).then(|| code.to_owned())
}

fn lookup<'a>(table: &[(&str, &'a str)], key: &str) -> Option<&'a str> {
    table.iter().find(|(en, _)| *en == key).map(|(_, val)| *val)
}

/// Translate an English UI string; unknown strings fall back to English.
pub fn tr(lang: Lang, key: &str) -> &str {
    match lang {
        Lang::En => key,
        Lang::De => lookup(German, key).unwrap_or(key),
        Lang::Ro => lookup(Romanian, key).unwrap_or(key),
        Lang::Fr => lookup(French, key).unwrap_or(key),
        Lang::Es => lookup(Spanish, key).unwrap_or(key),
        Lang::It => lookup(Italian, key).unwrap_or(key),
        Lang::Pt => lookup(Portuguese, key).unwrap_or(key),
        Lang::Nl => lookup(Dutch, key).unwrap_or(key),
        Lang::Pl => lookup(Polish, key).unwrap_or(key),
    }
}

/// Format a menu label for a `Language` variant using native names + `(partly English)`.
pub fn language_menu_label(lang: Lang, setting: Language) -> String {
    if setting == Language::Auto {
        tr(lang, "Automatic").to_owned()
    } else if setting.is_partial() {
        format!("{} ({})", setting.native_label(), tr(lang, "partly English"))
    } else {
        setting.native_label().to_owned()
    }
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

/// Whether a German entry exists (used by tests to catch missing strings).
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
    ("partly English", "teilweise Englisch"),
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

#[allow(non_upper_case_globals)]
static Romanian: &[(&str, &str)] = &[
    ("File", "Fișier"),
    ("View", "Vizualizare"),
    ("Help", "Ajutor"),
    ("Folder", "Dosar"),
    ("Rescan", "Rescanează"),
    ("Up", "Sus"),
    ("Treemap", "Hartă arbore"),
    ("Sunburst", "Raze concentrice"),
    ("Switch view", "Schimbă vizualizarea"),
    ("Copy path", "Copiază calea"),
    ("Path copied.", "Cale copiată."),
    ("Scanning...", "Se scanează..."),
    ("Total size", "Dimensiune totală"),
    ("Files", "Fișiere"),
    ("Scan Folder", "Scanează dosar"),
    ("Scan Folder…", "Scanează dosar…"),
    ("Scan", "Scanează"),
    ("Scan Home", "Scanează dosarul acasă"),
    ("Home", "Acasă"),
    ("Open in file manager", "Deschide în managerul de fișiere"),
    ("Could not open the file manager", "Managerul de fișiere nu a putut fi deschis"),
    ("Cancel scan", "Anulează scanarea"),
    ("Cancelling…", "Se anulează…"),
    ("Select entry", "Selectează elementul"),
    ("Open selected folder", "Deschide dosarul selectat"),
    ("List", "Listă"),
    ("Chart", "Diagramă"),
    ("Folders", "Dosare"),
    ("Rescan from here", "Rescanează de aici"),
    ("Parent folders", "Dosare părinte"),
    ("Elapsed", "Timp scurs"),
    ("items not readable", "elemente ilizibile"),
    ("permission denied", "acces refuzat"),
    ("Other filesystems skipped", "Alte sisteme de fișiere omise"),
    ("other files", "alte fișiere"),
    ("Nothing scanned yet", "Nimic scanat încă"),
    ("Choose a folder to see what uses your disk space.", "Alegeți un dosar pentru a vedea ce ocupă spațiu pe disc."),
    ("The total is unknown until the scan finishes.", "Totalul este necunoscut până la finalizarea scanării."),
    ("Scan cancelled. Results are partial: sizes are incomplete.", "Scanare anulată. Rezultatele sunt parțiale: dimensiunile sunt incomplete."),
    ("Could not scan this folder", "Acest dosar nu a putut fi scanat"),
    ("This path is not a folder.", "Această cale nu este un dosar."),
    ("This folder cannot be read.", "Acest dosar nu poate fi citit."),
    ("Show hidden folders", "Afișează dosarele ascunse"),
    ("Share of parent folder", "Pondere din dosarul părinte"),
    ("Click to open this folder.", "Faceți clic pentru a deschide acest dosar."),
    ("Smaller files are grouped to save memory. Their count and total size are exact.", "Fișierele mai mici sunt grupate pentru a economisi memorie. Numărul și mărimea totală sunt exacte."),
    ("Name", "Nume"),
    ("Size", "Dimensiune"),
    ("Share", "Pondere"),
    ("Empty folder", "Dosar gol"),
    ("Skin", "Temă"),
    ("Appearance", "Aspect"),
    ("Automatic (follow desktop)", "Automat (urmează desktopul)"),
    ("Light", "Luminos"),
    ("Dark", "Întunecat"),
    ("Language", "Limbă"),
    ("Automatic", "Automat"),
    ("English", "Engleză"),
    ("German", "Germană"),
    ("partly English", "parțial engleză"),
    ("Windows 10", "Windows 10"),
    ("Luna", "Luna"),
    ("Mac", "Mac"),
    ("System (follow rice)", "Sistem (urmează rice-ul)"),
    ("More", "Mai mult"),
    ("About RiceSack", "Despre RiceSack"),
    ("Keyboard shortcuts", "Comenzi rapide"),
    ("Quit", "Ieșire"),
    ("Close", "Închide"),
    ("Cancel", "Anulează"),
    ("Open", "Deschide"),
    ("OK", "OK"),
    ("A small riceable disk usage analyzer for RiceBowl.", "Un mic analizor de spațiu pe disc adaptabil pentru RiceBowl."),
    ("Phantom", "Phantom"),
    ("The Luna skin has no dark variant, like Windows XP.", "Tema Luna nu are variantă întunecată, la fel ca Windows XP."),
];

#[allow(non_upper_case_globals)]
static French: &[(&str, &str)] = &[
    ("File", "Fichier"),
    ("Edit", "Édition"),
    ("Format", "Format"),
    ("View", "Affichage"),
    ("Image", "Image"),
    ("Help", "Aide"),
    ("New", "Nouveau"),
    ("Open", "Ouvrir"),
    ("Open...", "Ouvrir..."),
    ("Save", "Enregistrer"),
    ("Save As...", "Enregistrer sous..."),
    ("Quit", "Quitter"),
    ("Close", "Fermer"),
    ("Cancel", "Annuler"),
    ("OK", "OK"),
    ("Error", "Erreur"),
    ("Copy", "Copier"),
    ("Cut", "Couper"),
    ("Paste", "Coller"),
    ("Undo", "Annuler"),
    ("Redo", "Rétablir"),
    ("Delete", "Supprimer"),
    ("Find", "Rechercher"),
    ("Replace", "Remplacer"),
    ("Previous", "Précédent"),
    ("Next", "Suivant"),
    ("Settings", "Paramètres"),
    ("More", "Plus"),
    ("Skin", "Thème"),
    ("Appearance", "Apparence"),
    ("Light", "Clair"),
    ("Dark", "Sombre"),
    ("Automatic (follow desktop)", "Automatique (suivre le bureau)"),
    ("System (follow rice)", "Système (suivre le rice)"),
    ("Language", "Langue"),
    ("Automatic", "Automatique"),
    ("English", "Anglais"),
    ("German", "Allemand"),
    ("partly English", "partiellement en anglais"),
    ("Keyboard shortcuts", "Raccourcis clavier"),
    ("Folder", "Dossier"),
    ("Up", "Monter"),
    ("Name", "Nom"),
    ("Size", "Taille"),
    ("Zoom", "Zoom"),
    ("Zoom in", "Zoom avant"),
    ("Zoom out", "Zoom arrière"),
    ("Rescan", "Rescanner"),
    ("History", "Historique"),
    ("Result", "Résultat"),
    ("Extract", "Extraire"),
    ("Extract all", "Tout extraire"),
    ("Create", "Créer"),
    ("Print", "Imprimer"),
    ("Print...", "Imprimer..."),
];

#[allow(non_upper_case_globals)]
static Spanish: &[(&str, &str)] = &[
    ("File", "Archivo"),
    ("Edit", "Editar"),
    ("Format", "Formato"),
    ("View", "Ver"),
    ("Image", "Imagen"),
    ("Help", "Ayuda"),
    ("New", "Nuevo"),
    ("Open", "Abrir"),
    ("Open...", "Abrir..."),
    ("Save", "Guardar"),
    ("Save As...", "Guardar como..."),
    ("Quit", "Salir"),
    ("Close", "Cerrar"),
    ("Cancel", "Cancelar"),
    ("OK", "Aceptar"),
    ("Error", "Error"),
    ("Copy", "Copiar"),
    ("Cut", "Cortar"),
    ("Paste", "Pegar"),
    ("Undo", "Deshacer"),
    ("Redo", "Rehacer"),
    ("Delete", "Eliminar"),
    ("Find", "Buscar"),
    ("Replace", "Reemplazar"),
    ("Previous", "Anterior"),
    ("Next", "Siguiente"),
    ("Settings", "Configuración"),
    ("More", "Más"),
    ("Skin", "Tema"),
    ("Appearance", "Aspecto"),
    ("Light", "Claro"),
    ("Dark", "Oscuro"),
    ("Automatic (follow desktop)", "Automático (seguir escritorio)"),
    ("System (follow rice)", "Sistema (seguir el rice)"),
    ("Language", "Idioma"),
    ("Automatic", "Automático"),
    ("English", "Inglés"),
    ("German", "Alemán"),
    ("partly English", "parcialmente en inglés"),
    ("Keyboard shortcuts", "Atajos de teclado"),
    ("Folder", "Carpeta"),
    ("Up", "Subir"),
    ("Name", "Nombre"),
    ("Size", "Tamaño"),
    ("Zoom", "Zoom"),
    ("Zoom in", "Acercar"),
    ("Zoom out", "Alejar"),
    ("Rescan", "Volver a escanear"),
    ("History", "Historial"),
    ("Result", "Resultado"),
    ("Extract", "Extraer"),
    ("Extract all", "Extraer todo"),
    ("Create", "Crear"),
    ("Print", "Imprimir"),
    ("Print...", "Imprimir..."),
];

#[allow(non_upper_case_globals)]
static Italian: &[(&str, &str)] = &[
    ("File", "File"),
    ("Edit", "Modifica"),
    ("Format", "Formato"),
    ("View", "Visualizza"),
    ("Image", "Immagine"),
    ("Help", "Aiuto"),
    ("New", "Nuovo"),
    ("Open", "Apri"),
    ("Open...", "Apri..."),
    ("Save", "Salva"),
    ("Save As...", "Salva con nome..."),
    ("Quit", "Esci"),
    ("Close", "Chiudi"),
    ("Cancel", "Annulla"),
    ("OK", "OK"),
    ("Error", "Errore"),
    ("Copy", "Copia"),
    ("Cut", "Taglia"),
    ("Paste", "Incolla"),
    ("Undo", "Annulla"),
    ("Redo", "Ripristina"),
    ("Delete", "Elimina"),
    ("Find", "Trova"),
    ("Replace", "Sostituisci"),
    ("Previous", "Precedente"),
    ("Next", "Successivo"),
    ("Settings", "Impostazioni"),
    ("More", "Altro"),
    ("Skin", "Tema"),
    ("Appearance", "Aspetto"),
    ("Light", "Chiaro"),
    ("Dark", "Scuro"),
    ("Automatic (follow desktop)", "Automatico (segui il desktop)"),
    ("System (follow rice)", "Sistema (segui il rice)"),
    ("Language", "Lingua"),
    ("Automatic", "Automatico"),
    ("English", "Inglese"),
    ("German", "Tedesco"),
    ("partly English", "parzialmente in inglese"),
    ("Keyboard shortcuts", "Scorciatoie da tastiera"),
    ("Folder", "Cartella"),
    ("Up", "Su"),
    ("Name", "Nome"),
    ("Size", "Dimensione"),
    ("Zoom", "Zoom"),
    ("Zoom in", "Ingrandisci"),
    ("Zoom out", "Riduci"),
    ("Rescan", "Riesegui scansione"),
    ("History", "Cronologia"),
    ("Result", "Risultato"),
    ("Extract", "Estrai"),
    ("Extract all", "Estrai tutto"),
    ("Create", "Crea"),
    ("Print", "Stampa"),
    ("Print...", "Stampa..."),
];

#[allow(non_upper_case_globals)]
static Portuguese: &[(&str, &str)] = &[
    ("File", "Ficheiro"),
    ("Edit", "Editar"),
    ("Format", "Formato"),
    ("View", "Ver"),
    ("Image", "Imagem"),
    ("Help", "Ajuda"),
    ("New", "Novo"),
    ("Open", "Abrir"),
    ("Open...", "Abrir..."),
    ("Save", "Guardar"),
    ("Save As...", "Guardar como..."),
    ("Quit", "Sair"),
    ("Close", "Fechar"),
    ("Cancel", "Cancelar"),
    ("OK", "OK"),
    ("Error", "Erro"),
    ("Copy", "Copiar"),
    ("Cut", "Cortar"),
    ("Paste", "Colar"),
    ("Undo", "Desfazer"),
    ("Redo", "Refazer"),
    ("Delete", "Eliminar"),
    ("Find", "Procurar"),
    ("Replace", "Substituir"),
    ("Previous", "Anterior"),
    ("Next", "Seguinte"),
    ("Settings", "Definições"),
    ("More", "Mais"),
    ("Skin", "Tema"),
    ("Appearance", "Aspeto"),
    ("Light", "Claro"),
    ("Dark", "Escuro"),
    ("Automatic (follow desktop)", "Automático (seguir ambiente)"),
    ("System (follow rice)", "Sistema (seguir o rice)"),
    ("Language", "Idioma"),
    ("Automatic", "Automático"),
    ("English", "Inglês"),
    ("German", "Alemão"),
    ("partly English", "parcialmente em inglês"),
    ("Keyboard shortcuts", "Atalhos de teclado"),
    ("Folder", "Pasta"),
    ("Up", "Acima"),
    ("Name", "Nome"),
    ("Size", "Tamanho"),
    ("Zoom", "Zoom"),
    ("Zoom in", "Ampliar"),
    ("Zoom out", "Reduzir"),
    ("Rescan", "Voltar a analisar"),
    ("History", "Histórico"),
    ("Result", "Resultado"),
    ("Extract", "Extrair"),
    ("Extract all", "Extrair tudo"),
    ("Create", "Criar"),
    ("Print", "Imprimir"),
    ("Print...", "Imprimir..."),
];

#[allow(non_upper_case_globals)]
static Dutch: &[(&str, &str)] = &[
    ("File", "Bestand"),
    ("Edit", "Bewerken"),
    ("Format", "Opmaak"),
    ("View", "Beeld"),
    ("Image", "Afbeelding"),
    ("Help", "Help"),
    ("New", "Nieuw"),
    ("Open", "Openen"),
    ("Open...", "Openen..."),
    ("Save", "Opslaan"),
    ("Save As...", "Opslaan als..."),
    ("Quit", "Afsluiten"),
    ("Close", "Sluiten"),
    ("Cancel", "Annuleren"),
    ("OK", "OK"),
    ("Error", "Fout"),
    ("Copy", "Kopiëren"),
    ("Cut", "Knippen"),
    ("Paste", "Plakken"),
    ("Undo", "Ongedaan maken"),
    ("Redo", "Opnieuw"),
    ("Delete", "Verwijderen"),
    ("Find", "Zoeken"),
    ("Replace", "Vervangen"),
    ("Previous", "Vorige"),
    ("Next", "Volgende"),
    ("Settings", "Instellingen"),
    ("More", "Meer"),
    ("Skin", "Thema"),
    ("Appearance", "Weergave"),
    ("Light", "Licht"),
    ("Dark", "Donker"),
    ("Automatic (follow desktop)", "Automatisch (bureaublad volgen)"),
    ("System (follow rice)", "Systeem (rice volgen)"),
    ("Language", "Taal"),
    ("Automatic", "Automatisch"),
    ("English", "Engels"),
    ("German", "Duits"),
    ("partly English", "gedeeltelijk in het Engels"),
    ("Keyboard shortcuts", "Sneltoetsen"),
    ("Folder", "Map"),
    ("Up", "Omhoog"),
    ("Name", "Naam"),
    ("Size", "Grootte"),
    ("Zoom", "Zoom"),
    ("Zoom in", "Inzoomen"),
    ("Zoom out", "Uitzoomen"),
    ("Rescan", "Opnieuw scannen"),
    ("History", "Geschiedenis"),
    ("Result", "Resultaat"),
    ("Extract", "Uitpakken"),
    ("Extract all", "Alles uitpakken"),
    ("Create", "Maken"),
    ("Print", "Afdrukken"),
    ("Print...", "Afdrukken..."),
];

#[allow(non_upper_case_globals)]
static Polish: &[(&str, &str)] = &[
    ("File", "Plik"),
    ("Edit", "Edycja"),
    ("Format", "Format"),
    ("View", "Widok"),
    ("Image", "Obraz"),
    ("Help", "Pomoc"),
    ("New", "Nowy"),
    ("Open", "Otwórz"),
    ("Open...", "Otwórz..."),
    ("Save", "Zapisz"),
    ("Save As...", "Zapisz jako..."),
    ("Quit", "Zakończ"),
    ("Close", "Zamknij"),
    ("Cancel", "Anuluj"),
    ("OK", "OK"),
    ("Error", "Błąd"),
    ("Copy", "Kopiuj"),
    ("Cut", "Wytnij"),
    ("Paste", "Wklej"),
    ("Undo", "Cofnij"),
    ("Redo", "Ponów"),
    ("Delete", "Usuń"),
    ("Find", "Znajdź"),
    ("Replace", "Zamień"),
    ("Previous", "Poprzedni"),
    ("Next", "Następny"),
    ("Settings", "Ustawienia"),
    ("More", "Więcej"),
    ("Skin", "Motyw"),
    ("Appearance", "Wygląd"),
    ("Light", "Jasny"),
    ("Dark", "Ciemny"),
    ("Automatic (follow desktop)", "Automatyczny (jak pulpit)"),
    ("System (follow rice)", "Systemowy (jak rice)"),
    ("Language", "Język"),
    ("Automatic", "Automatyczny"),
    ("English", "Angielski"),
    ("German", "Niemiecki"),
    ("partly English", "częściowo po angielsku"),
    ("Keyboard shortcuts", "Skróty klawiszowe"),
    ("Folder", "Folder"),
    ("Up", "W górę"),
    ("Name", "Nazwa"),
    ("Size", "Rozmiar"),
    ("Zoom", "Powiększenie"),
    ("Zoom in", "Powiększ"),
    ("Zoom out", "Pomniejsz"),
    ("Rescan", "Skanuj ponownie"),
    ("History", "Historia"),
    ("Result", "Wynik"),
    ("Extract", "Rozpakuj"),
    ("Extract all", "Rozpakuj wszystko"),
    ("Create", "Utwórz"),
    ("Print", "Drukuj"),
    ("Print...", "Drukuj..."),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_with_english_fallback() {
        assert_eq!(tr(Lang::De, "Quit"), "Beenden");
        assert_eq!(tr(Lang::Ro, "Quit"), "Ieșire");
        assert_eq!(tr(Lang::En, "Quit"), "Quit");
        assert_eq!(tr(Lang::De, "no such key"), "no such key");
    }

    #[test]
    fn romanian_covers_all_german_keys_without_cedillas() {
        for (en, _) in German {
            let ro = lookup(Romanian, en).unwrap_or_else(|| panic!("missing RO for {en:?}"));
            assert!(!ro.trim().is_empty(), "empty RO for {en:?}");
            assert!(!ro.chars().any(|c| matches!(c, 'ş' | 'ţ' | 'Ş' | 'Ţ')), "cedilla in {ro:?}");
        }
    }

    #[test]
    fn unified_language_resolution() {
        let de = |k: &str| (k == "LANG").then(|| "de_DE.UTF-8".to_owned());
        let ro = |k: &str| (k == "LANGUAGE").then(|| "ro:en".to_owned());
        let debug = |k: &str| (k == "LANG").then(|| "debug".to_owned());
        let none = |_k: &str| None;
        assert_eq!(Lang::resolve_with(Language::Auto, de), Lang::De);
        assert_eq!(Lang::resolve_with(Language::Auto, ro), Lang::Ro);
        assert_eq!(Lang::resolve_with(Language::Auto, debug), Lang::En);
        assert_eq!(
            Lang::resolve_with_prefs(Language::Auto, none, Some("fr".to_owned())),
            Lang::Fr
        );
        assert_eq!(
            Lang::resolve_with_prefs(Language::Auto, ro, Some("es".to_owned())),
            Lang::Ro
        );
        assert_eq!(Lang::resolve_with(Language::Polish, de), Lang::Pl);
        assert_eq!(tr(Lang::Fr, "partly English"), "partiellement en anglais");
        assert_eq!(tr(Lang::Es, "Language"), "Idioma");
    }

    #[test]
    fn no_duplicate_keys() {
        let mut keys: Vec<_> = German.iter().map(|(k, _)| *k).collect();
        keys.sort_unstable();
        let before = keys.len();
        keys.dedup();
        assert_eq!(before, keys.len());
    }
}
