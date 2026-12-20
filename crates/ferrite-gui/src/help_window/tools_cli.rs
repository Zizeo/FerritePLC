//! Category 11: Tools, PLCopen XML, Studio Workspace, Shortcuts, CLI/TUI, and Installer.

use iced::Element;
use iced::widget::column;

use super::widgets::{
    Availability, callout_box, paragraph, section_title, table_card, topic_header,
};
use crate::i18n::UiLanguage;
use crate::theme::StudioTheme;

pub(super) fn render_tools_plcopen_xml<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr("PLCopen TC6 XML Export & Import", "Import & Export PLCopen TC6 XML"),
            &[Availability::StudioGui, Availability::CliTui],
            lang,
        ),
        paragraph(lang.tr(
            "Export and import projects using the PLCopen TC6 XML v2.01 envelope via `File -> Export/Import PLCopen XML...` or `ferrite export-plcopen` / `ferrite import-plcopen`.",
            "Exportez et importez des projets au format PLCopen TC6 XML v2.01 via `Fichier -> Exporter/Importer PLCopen XML...` ou `ferrite export-plcopen` / `ferrite import-plcopen`."
        )),
        section_title(lang.tr("Actual Export & Import Scope", "Périmètre Réel d'Import / Export")),
        table_card(
            &[
                lang.tr("Element", "Élément"),
                lang.tr("Export Behavior", "Comportement à l'Export"),
                lang.tr("Import Behavior", "Comportement à l'Import"),
            ],
            &[
                &[
                    lang.tr("Headers & Globals", "En-têtes & Globales"),
                    lang.tr("Writes `<fileHeader>`, `<contentHeader>`, and `<globalVars>` (`name`, `address`, `<type>`, `<documentation>`).", "Écrit `<fileHeader>`, `<contentHeader>` et `<globalVars>` (`name`, `address`, `<type>`, `<documentation>`)."),
                    lang.tr("Reads project name and `<globalVars>` using the 6 core types: `BOOL`, `INT`, `DINT`, `REAL`, `TIME`, `STRING`.", "Lit le nom et `<globalVars>` pour les 6 types de base : `BOOL`, `INT`, `DINT`, `REAL`, `TIME`, `STRING`."),
                ],
                &[
                    lang.tr("Structured Text POUs", "POUs Structured Text"),
                    lang.tr("Standard `<ST><xhtml><![CDATA[...]]></xhtml></ST>`.", "Conteneur standard `<ST><xhtml><![CDATA[...]]></xhtml></ST>`."),
                    lang.tr("Imports standard `<ST>` body directly into `pous/<name>.st`.", "Importe directement le corps `<ST>` vers `pous/<name>.st`."),
                ],
                &[
                    lang.tr("Graphical POUs (LD/SFC/FBD)", "POUs Graphiques (LD/SFC/FBD)"),
                    lang.tr("Wraps FerritePLC's internal JSON AST inside `<LD>`, `<SFC>`, or `<FBD>` CDATA.", "Encapsule l'AST JSON interne de FerritePLC dans `<LD>`, `<SFC>` ou `<FBD>` CDATA."),
                    lang.tr("Parses FerritePLC JSON CDATA inside `<LD>`/`<SFC>`/`<FBD>` (third-party graphical TC6 XML is not parsed).", "Lit le JSON FerritePLC dans `<LD>`/`<SFC>`/`<FBD>` (le XML graphique tiers n'est pas interprété)."),
                ],
                &[
                    lang.tr("Tasks & Metadata", "Tâches & Métadonnées"),
                    lang.tr("Exports `<task>` priority/interval and `<pouInstance>`.", "Exporte priorité/intervalle `<task>` et `<pouInstance>`."),
                    lang.tr("Scaffolds a base project first (`Project::scaffold`) and ignores `<task>`, `initialValue`, `retain`, and `fb_instances`.", "Initialise un projet de base (`Project::scaffold`) et ignore `<task>`, `initialValue`, `retain` et `fb_instances`."),
                ],
            ],
        ),
        callout_box(
            lang.tr("Interoperability Limitations", "Limites d'Interopérabilité Actuelles"),
            lang.tr(
                "Note that `import_project` currently rejects projects containing the 11 extended elementary types (`BYTE`, `WORD`, `DWORD`, `LWORD`, `SINT`, `USINT`, `UINT`, `UDINT`, `LINT`, `ULINT`, `LREAL`), and because it starts from `Project::scaffold`, default starter POUs remain alongside imported POUs unless overwritten by name.",
                "`import_project` rejette actuellement les 11 types étendus (`BYTE`, `WORD`, `DWORD`, `LWORD`, `SINT`, `USINT`, `UINT`, `UDINT`, `LINT`, `ULINT`, `LREAL`), et conserve les POUs d'exemple du modèle de base sauf écrasement par nom identique."
            ),
            StudioTheme::ACCENT_AMBER,
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_studio_workspace<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Studio Workspace, Detachable Panels, Themes & Clipboard",
                "Espace Studio, Panneaux Détachables, Thèmes & Presse-Papier"
            ),
            &[Availability::StudioGui],
            lang,
        ),
        paragraph(lang.tr(
            "FerritePLC Studio is organized around four top menus (`File`, `PLC`, `Panels`, `Options`), a central multi-language editor, three collapsible/detachable dock panels, a persistent bottom status bar (live status dot/message, clickable diagnostics issue count, and `Modified` / `Saved` pill; the window title also appends `*` when unsaved), and three standalone tool windows.",
            "FerritePLC Studio s'articule autour de quatre menus (`Fichier`, `API`, `Panneaux`, `Options`), d'un éditeur central, de trois panneaux détachables, d'une barre d'état inférieure persistante (indicateur de statut, compteur cliquable de diagnostics et badge `Modifié` / `Enregistré` ; le titre affiche aussi `*` si non enregistré) et de trois fenêtres d'outils autonomes."
        )),
        section_title(lang.tr("Multi-Window Panels & Explorer", "Panneaux Multi-Fenêtres & Explorateur")),
        table_card(
            &[
                lang.tr("UI Element", "Élément UI"),
                lang.tr("Capabilities", "Capacités"),
            ],
            &[
                &[lang.tr("Detachable Dock Panels (3)", "Panneaux Détachables (3)"), lang.tr("`Project Explorer` (left), `Memory & I/O Rack` (right), and `Bottom Diagnostics Dock` (7 tabs: `Diagnostics`, `Trend Oscilloscope`, `ISA-18.2 Alarms`, `Modbus TCP`, `PROFIBUS DP`, `GPIO / HAL`, `In-Scan Trace`) can each detach into independent OS windows via `Panels` or the detach icon; closing the OS window re-docks automatically.", "Explorateur de Projet, Rack Mémoire & E/S et Dock Inférieur (7 onglets : `Diagnostics`, `Oscilloscope`, `Alarmes ISA-18.2`, `Modbus TCP`, `PROFIBUS DP`, `GPIO / HAL`, `Trace Synchrone`) peuvent se détacher en fenêtres OS indépendantes ; fermer la fenêtre les ré-ancre automatiquement.")],
                &[lang.tr("Standalone Tool Windows (3)", "Fenêtres Autonomes (3)"), lang.tr("`Function Block Library`, `2D Digital Twin`, and `Help & Reference Manual (F1)` open as independent OS windows.", "`Bibliothèque de Blocs`, `Jumeau Numérique 2D` et `Aide & Manuel (F1)` s'ouvrent dans leurs propres fenêtres OS.")],
                &[lang.tr("Project Explorer", "Explorateur de Projet"), lang.tr("Search POUs, see `*italic` unsaved markers, drag POUs to reorder execution, right-click a POU for `Save`/`Rename`/`Delete` (`Rename` rewrites cross-POU qualified references), and use inline `+ Add POU`.", "Filtre de recherche, marqueur `*italique`, réordonnancement par glisser-déposer, menu clic droit (`Enregistrer`/`Renommer`/`Supprimer`) et ajout rapide `+ Ajouter POU`.")],
                &[lang.tr("Themes & 5 Languages", "Thèmes & 5 Langues"), lang.tr("Switch `Dark Theme` / `Light Theme` in `Options` and cycle 5 UI languages (`EN`, `FR`, `DE`, `ES`, `IT`) via `Options -> Language` or the header button (persisted to `settings.json`). Note: Help Manual body is provided in EN & FR with EN fallback.", "Thèmes Sombre/Clair dans `Options` et 5 langues UI (`EN`, `FR`, `DE`, `ES`, `IT`) mémorisées dans `settings.json` (le Manuel d'Aide est en EN/FR avec repli EN).")],
                &[lang.tr("JSON Clipboard (`Ctrl+C`/`Ctrl+V`)", "Presse-Papier JSON (`Ctrl+C`/`Ctrl+V`)"), lang.tr("Copies and pastes LD rungs, SFC step/transition selections (auto-renumbered, forced Normal, offset +2/+2), and FBD blocks (auto-suffixed `_2`/`_3`, offset +40/+40 px).", "Copie/colle des rungs LD, sélections SFC (renumérotées, décalage +2/+2) et blocs FBD (suffixe `_2`/`_3`, décalage +40/+40 px).")],
            ],
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_canvas_shortcuts<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Studio Navigation & Verified Keyboard Shortcuts",
                "Navigation Studio & Raccourcis Clavier Vérifiés"
            ),
            &[Availability::StudioGui],
            lang,
        ),
        paragraph(lang.tr(
            "Every shortcut listed below is verified directly against `crates/ferrite-gui/src/app.rs` and the individual canvas key handlers.",
            "Tous les raccourcis ci-dessous sont vérifiés directement par rapport à `crates/ferrite-gui/src/app.rs` et aux éditeurs graphiques."
        )),
        section_title(lang.tr("Global Studio Shortcuts", "Raccourcis Clavier Globaux")),
        table_card(
            &[
                lang.tr("Shortcut", "Raccourci"),
                lang.tr("Command", "Commande"),
                lang.tr("Exact Behavior", "Comportement Exact"),
            ],
            &[
                &["F1", lang.tr("Help & Manual", "Aide & Manuel"), lang.tr("Toggles this floating reference manual window.", "Ouvre ou ferme cette fenêtre de manuel.")],
                &["Ctrl + S", lang.tr("Save Active POU", "Sauvegarder POU Active"), lang.tr("Saves the active POU when a POU tab is open, or saves the whole project otherwise.", "Sauvegarde la POU active si un onglet POU est ouvert, sinon tout le projet.")],
                &["Ctrl + Shift + S", lang.tr("Save Project", "Sauvegarder Projet"), lang.tr("Atomically saves the manifest, symbols, all POUs, and Digital Twin.", "Sauvegarde atomiquement manifeste, symboles, toutes les POUs et le Jumeau Numérique.")],
                &["Ctrl + O", lang.tr("Open Folder", "Ouvrir Dossier"), lang.tr("Opens the native folder picker to load a project directory.", "Ouvre le sélecteur de dossier pour charger un projet.")],
                &["Ctrl + Z", lang.tr("Undo", "Annuler"), lang.tr("Reverts the last edit (100-entry history, 800 ms coalescing).", "Annule la dernière modification (historique de 100 actions, fusion 800 ms).")],
                &["Ctrl + Y / Ctrl + Shift + Z", lang.tr("Redo", "Rétablir"), lang.tr("Restores the last undone operation.", "Rétablit la dernière modification annulée.")],
                &["Ctrl + C / Ctrl + V", lang.tr("Copy / Paste", "Copier / Coller"), lang.tr("Copies/pastes selected LD rung, SFC selection, or FBD block.", "Copie/colle le rung LD, la sélection SFC ou le bloc FBD.")],
                &["Delete", lang.tr("Delete Selected", "Supprimer Sélection"), lang.tr("Deletes the selected LD/SFC/FBD/Twin-Edit element (prompts modal only for SFC multi-delete > 1 item).", "Supprime l'élément sélectionné (fenêtre de confirmation uniquement pour suppression multiple SFC > 1).")],
                &[lang.tr("Esc", "Échap"), lang.tr("Dismiss Overlay / Cancel", "Fermer / Annuler"), lang.tr("Closes open menus/submenus, POU or Digital Twin context menus, cancels inline POU rename, or dismisses open confirmation modals.", "Ferme les menus, menus contextuels (POU / Jumeau Numérique), annule un renommage de POU ou ferme les fenêtres de confirmation.")],
            ],
        ),
        section_title(lang.tr("Per-Canvas Mouse & Keyboard Controls", "Contrôles Souris & Clavier par Canvas")),
        table_card(
            &[
                lang.tr("Canvas", "Éditeur"),
                lang.tr("Controls", "Contrôles"),
            ],
            &[
                &["LD / SFC / FBD", lang.tr("Middle-Click Drag = Pan viewport; Mouse Wheel = Zoom (0.25x..3.0x) around cursor.", "Clic Molette Glisser = Déplacer la vue ; Molette = Zoom (0.25x..3.0x) centré sur le curseur.")],
                &["Ladder (LD)", lang.tr("Left-drag empty space = Marquee select; `Ctrl/Cmd + Click` = Toggle multi-select; drag contacts onto contacts to branch; `Delete`/`Backspace` = Delete; click element to edit in Bottom Inspector.", "Clic gauche dans le vide = Cadre de sélection ; `Ctrl/Cmd + Clic` = Multi-sélection ; glisser-déposer pour réordonner/brancher ; `Suppr`/`Retour` = Supprimer.")],
                &["Grafcet (SFC)", lang.tr("Left-drag empty space = Marquee select; drag ports to wire (Step->Step auto-inserts Transition); right-click port/node = Disconnect; click pills to edit inline (`Enter`/`Esc`); `Delete`/`Backspace` = Delete.", "Cadre de sélection ; glisser entre ports pour câbler (Étape->Étape insère une Transition) ; clic droit pour déconnecter ; clic pour éditer sur place.")],
                &["FBD", lang.tr("Drag block body (10 px snap); drag output pin to wire (Bezier curve); click ID/input/output to edit inline (`Enter`/`Esc`); click header badge to change kind; right-click pin to unlink or header to delete.", "Déplacer bloc (grille 10 px) ; glisser sortie pour câbler (courbe de Bézier) ; clic sur ID/broche pour éditer ; clic droit sur ligne pour débrancher ou en-tête pour supprimer.")],
                &["Digital Twin (Edit)", lang.tr("Drag object (10 px snap), corner handles (resize), top amber handle (rotate 15° snap), right-click context menu, `Delete` to remove.", "Déplacer (grille 10 px), poignées de coin, poignée ambre de rotation (15°), menu clic droit, `Suppr` pour effacer.")],
            ],
        ),
        callout_box(
            lang.tr("Simulation Menu Actions", "Commandes du Menu API"),
            lang.tr(
                "Run/Pause, Single Step, Warm Reset, Cold Reset, Check & Compile, and Run Scenarios are triggered from the Studio header bar and `PLC` menu (no global F4/F5/F7/F10/Space hotkeys are bound in the Studio).",
                "Exécuter/Pause, Pas Unique, Reset Chaud/Froid, Vérifier et Scénarios se déclenchent depuis l'en-tête ou le menu `API` (aucun raccourci global F4/F5/F7/F10/Espace n'est lié dans le Studio)."
            ),
            StudioTheme::ACCENT_CYAN,
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_tools_cli_tui<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "CLI Subcommands & Terminal UI (`ferrite`)",
                "Sous-Commandes CLI & Interface Terminal (`ferrite`)"
            ),
            &[Availability::CliTui],
            lang,
        ),
        paragraph(lang.tr(
            "The `ferrite` binary (`ferrite-cli`) manages projects, validates cross-language builds, exports/imports PLCopen XML, runs headless CI scenarios, and hosts an interactive terminal simulator (`ratatui`). Running `ferrite` with no subcommand launches the desktop Studio.",
            "Le binaire `ferrite` (`ferrite-cli`) gère les projets, valide les POUs, exporte/importe en PLCopen XML, exécute les scénarios sans écran et offre un simulateur terminal (`ratatui`). Sans argument, `ferrite` lance le Studio graphique."
        )),
        section_title(lang.tr("All 8 CLI Subcommands", "Les 8 Sous-Commandes CLI")),
        table_card(
            &[
                lang.tr("Command", "Commande"),
                lang.tr("Purpose & Flags", "Rôle & Options"),
            ],
            &[
                &["ferrite new <name> [-p <dir>]", lang.tr("Scaffolds a new multi-language project with 5 starter POUs, 3 FBs, and scenarios.toml.", "Crée un nouveau projet multi-langages avec 5 POUs de départ, 3 FB et scenarios.toml.")],
                &["ferrite save [-p <path>]", lang.tr("Loads and atomically re-saves/normalizes the project manifest, symbols, and POUs.", "Charge et ré-enregistre atomiquement manifeste, symboles et POUs.")],
                &["ferrite add-pou <name> -l <ld|sfc|st|fbd> [-p <dir>]", lang.tr("Creates a new POU source file and registers it in `FerriteProject.fplc`.", "Crée une nouvelle POU et l'enregistre dans `FerriteProject.fplc`.")],
                &["ferrite check [-p <dir>] [--format <text|json>]", lang.tr("Validates all POUs, cross-language symbol types, and combinational loops.", "Valide toutes les POUs, le typage inter-langages et l'absence de boucles combinatoires.")],
                &["ferrite sim [--headless] [-p <dir>] [--format <text|json>]", lang.tr("With `--headless`, runs all `sim/scenarios.toml` assertions (or 10 default scans if empty); without it, opens the interactive TUI.", "Avec `--headless`, exécute `sim/scenarios.toml` (ou 10 cycles par défaut) ; sinon ouvre le simulateur TUI.")],
                &["ferrite gui [-p <dir>] [-l <en|fr|de|es|it>]", lang.tr("Launches FerritePLC Studio directly with the specified project and UI locale.", "Lance FerritePLC Studio sur le projet et la langue spécifiés.")],
                &["ferrite export-plcopen -o <file> [-p <dir>]", lang.tr("Exports the project to PLCopen TC6 XML.", "Exporte le projet au format PLCopen TC6 XML.")],
                &["ferrite import-plcopen -i <file> -t <target_dir>", lang.tr("Imports a PLCopen TC6 XML file into a target directory.", "Importe un fichier PLCopen TC6 XML dans un répertoire cible.")],
            ],
        ),
        section_title(lang.tr("Interactive TUI Simulator Controls", "Contrôles du Simulateur TUI")),
        paragraph(lang.tr(
            "The TUI displays 4 panes (Telemetry & Watchdog header, Unified Symbol Table, Shared FB Instances, Controls footer). Keys: `Space` = Run/Pause, `r` = Run, `s` = Single Step, `Up`/`Down` = Select symbol, `Enter`/`t` = Toggle selected non-SFC-RO `BOOL` tag, `q`/`Esc` = Quit.",
            "Le TUI affiche 4 zones (Télémétrie & Watchdog, Table de Symboles, Instances FB, Aide). Touches : `Espace` = Run/Pause, `r` = Run, `s` = Pas unique, `Haut`/`Bas` = Sélectionner, `Entrée`/`t` = Basculer `BOOL` non-SFC-RO, `q`/`Échap` = Quitter."
        )),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_tools_installer<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Windows Installer & Release Packaging",
                "Installeur Windows & Empaquetage"
            ),
            &[Availability::Windows],
            lang,
        ),
        paragraph(lang.tr(
            "`FerritePLC-Installer.exe` (`crates/ferrite-installer`) ships a self-contained Windows installer embedding `FerritePLC.exe` (with sibling binary fallback) and requesting administrator rights (UAC `requireAdministrator`).",
            "`FerritePLC-Installer.exe` (`crates/ferrite-installer`) embarque `FerritePLC.exe` (ou le lit à côté de l'exécutable) et demande l'élévation UAC (`requireAdministrator`)."
        )),
        section_title(lang.tr("Installation Steps & CLI Flags", "Étapes d'Installation & Options")),
        table_card(
            &[
                lang.tr("Aspect", "Élément"),
                lang.tr("Behavior", "Comportement"),
            ],
            &[
                &[lang.tr("Install Directory", "Dossier d'Installation"), "C:\\Program Files\\FerritePLC\\FerritePLC.exe"],
                &[lang.tr("System Environment", "Variables Système"), lang.tr("Sets `FERRITEPLC_HOME=C:\\Program Files\\FerritePLC` and appends it to system `Path` in `HKLM\\...\\Environment` (preserving REG_SZ / REG_EXPAND_SZ).", "Définit `FERRITEPLC_HOME` et l'ajoute au `Path` système dans `HKLM\\...\\Environment`.")],
                &[lang.tr("Desktop Shortcut", "Raccourci Bureau"), lang.tr("Creates `%PUBLIC%\\Desktop\\FerritePLC.lnk`.", "Crée `%PUBLIC%\\Desktop\\FerritePLC.lnk`.")],
                &[lang.tr("Installer CLI Flags", "Options CLI"), lang.tr("`-h`/`--help`, `--dry-run` (prints plan without modifying disk/registry), `--no-pause` (exit without waiting for Enter).", "`-h`/`--help`, `--dry-run` (simulation sans écriture), `--no-pause` (fermeture sans attente).")],
            ],
        ),
    ]
    .spacing(12)
    .into()
}
