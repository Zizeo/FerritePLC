//! Categories 6 & 7: Memory/Tags and Simulation/Diagnostics help topics.

use iced::Element;
use iced::widget::column;

use super::widgets::{
    Availability, callout_box, code_snippet, paragraph, section_title, table_card, topic_header,
};
use crate::i18n::UiLanguage;
use crate::theme::StudioTheme;

// ---------------------------------------------------------------------------
// 6. Memory & Tags
// ---------------------------------------------------------------------------

pub(super) fn render_mem_direct<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Direct Memory Addressing (%I, %Q, %M)",
                "Adressage Direct Mémoire (%I, %Q, %M)"
            ),
            &[
                Availability::StudioGui,
                Availability::CliTui,
                Availability::RustLibrary
            ],
            lang,
        ),
        paragraph(lang.tr(
            "In accordance with IEC 61131-3, FerritePLC maps direct addresses as `%<Area><Width><Index>[.<Bit>]` (case-insensitive) over a 1,024-byte buffer per memory area (`ProcessImage::DEFAULT_MEMORY_AREA_BYTES`).",
            "Conformément à la norme CEI 61131-3, FerritePLC adresse la mémoire directe via `%<Zone><Taille><Index>[.<Bit>]` (insensible à la casse) sur des tampons de 1 024 octets par zone."
        )),
        section_title(lang.tr("Memory Areas", "Zones Mémoire")),
        table_card(
            &[
                lang.tr("Prefix", "Préfixe"),
                lang.tr("Area", "Zone"),
                lang.tr("Examples", "Exemples"),
            ],
            &[
                &[
                    "%I",
                    lang.tr("Inputs (latched from hardware / stimuli)", "Entrées (verrouillées depuis matériel / stimuli)"),
                    "%IX0.0 (Byte 0 Bit 0), %IW2 (Word 2), %IL0 (LWord 0)",
                ],
                &[
                    "%Q",
                    lang.tr("Outputs (committed to actuators / Modbus / Twin)", "Sorties (envoyées aux actionneurs / Modbus / Twin)"),
                    "%QX0.1 (Byte 0 Bit 1), %QW0 (Word 0), %QD4 (DWord 4)",
                ],
                &[
                    "%M",
                    lang.tr("Internal Markers (shared read/write memory)", "Mémentos Internes (mémoire partagée R/W)"),
                    "%MX10.0 (Bit), %MB2 (Byte), %MW100 (Word), %ML10 (LWord)",
                ],
            ],
        ),
        section_title(lang.tr("All 5 Size Specifiers & Bounds", "Les 5 Spécificateurs de Taille & Bornes")),
        table_card(
            &[
                lang.tr("Code", "Code"),
                lang.tr("Width", "Largeur"),
                lang.tr("Valid Index Range (1024 B)", "Plage d'Index (1024 o)"),
                lang.tr("Default IEC Type", "Type CEI par Défaut"),
            ],
            &[
                &["X", "1 bit", lang.tr("Byte 0..=1023, Bit 0..=7", "Octet 0..=1023, Bit 0..=7"), "BOOL"],
                &["B", lang.tr("8 bits (1 B)", "8 bits (1 o)"), "0..=1023", lang.tr("INT (byte-backed)", "INT (sur 1 octet)")],
                &["W", lang.tr("16 bits (2 B LE)", "16 bits (2 o LE)"), "0..=511", "INT"],
                &["D", lang.tr("32 bits (4 B LE)", "32 bits (4 o LE)"), "0..=255", "DINT"],
                &["L", lang.tr("64 bits (8 B LE)", "64 bits (8 o LE)"), "0..=127", "LWORD"],
            ],
        ),
        callout_box(
            lang.tr("Bounds & Narrowing Safety", "Contrôle des Bornes & Troncature"),
            lang.tr(
                "Out-of-bounds indices return `AddressOutOfBounds`, and writes reject silent narrowing (e.g. writing REAL or DINT to %MW returns `TypeMismatch`). Note: the Structured Text lexer currently accepts widths X, B, W, and D; `%IL/%QL/%ML` 64-bit addresses work in Core, Tags, LD, and FBD.",
                "Tout dépassement d'index renvoie `AddressOutOfBounds`, et les écritures rejettent les troncatures silencieuses (`TypeMismatch`). Note : le lexer ST accepte actuellement X, B, W, D ; les adresses 64 bits `%IL/%QL/%ML` fonctionnent dans Core, Tags, LD et FBD."
            ),
            StudioTheme::ACCENT_CYAN,
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_mem_tags<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Symbolic Tag Table & All 17 IEC Data Types",
                "Table des Variables & les 17 Types CEI"
            ),
            &[
                Availability::StudioGui,
                Availability::CliTui,
                Availability::RustLibrary
            ],
            lang,
        ),
        paragraph(lang.tr(
            "Configure symbolic variables (`symbols/global_tags.toml`), shared Function Block instances (`symbols/fb_instances.toml`), scan period (`scan_cycle_ms`), and watchdog (`watchdog_us`) in the `Symbols & Config` center tab.",
            "Configurez vos variables symboliques (`symbols/global_tags.toml`), instances de FB (`symbols/fb_instances.toml`), période de cycle (`scan_cycle_ms`) et watchdog (`watchdog_us`) dans l'onglet `Symboles & Config`."
        )),
        section_title(lang.tr("All 17 Elementary IEC Data Types", "Les 17 Types Élémentaires CEI")),
        table_card(
            &[
                lang.tr("Type", "Type"),
                lang.tr("Width", "Taille"),
                lang.tr("Range / Representation", "Plage / Représentation"),
                lang.tr("Default", "Défaut"),
            ],
            &[
                &["BOOL", "1 bit", "TRUE / FALSE", "FALSE"],
                &["SINT / INT / DINT / LINT", "8 / 16 / 32 / 64b", lang.tr("Signed integers (i8 / i16 / i32 / i64)", "Entiers signés (i8 / i16 / i32 / i64)"), "0"],
                &["USINT / UINT / UDINT / ULINT", "8 / 16 / 32 / 64b", lang.tr("Unsigned integers (u8 / u16 / u32 / u64)", "Entiers non signés (u8 / u16 / u32 / u64)"), "0"],
                &["REAL / LREAL", "32 / 64b", lang.tr("IEEE 754 single (f32) & double (f64) precision float", "Flottants IEEE 754 simple (f32) & double (f64) précision"), "0.0"],
                &["BYTE / WORD / DWORD / LWORD", "8 / 16 / 32 / 64b", lang.tr("Unsigned bit-strings (16#XX..16#...)", "Chaînes de bits non signées (16#XX..16#...)"), "0"],
                &["TIME", "64b", lang.tr("Unsigned duration in milliseconds (u64 ms, T#500ms, T#1d2h)", "Durée non signée en millisecondes (u64 ms, T#500ms, T#1d2h)"), "T#0ms"],
                &["STRING", lang.tr("Dynamic", "Dynamique"), lang.tr("UTF-8 character sequence", "Chaîne de caractères UTF-8"), "''"],
            ],
        ),
        callout_box(
            lang.tr("RETAIN Attribute & FB Instances", "Attribut RETAIN & Instances de Blocs"),
            lang.tr(
                "Tags marked `retain = true` in `symbols/global_tags.toml` preserve their values across Warm Restarts (note: the GUI Symbols table does not yet expose a RETAIN checkbox). In `Symbols & Config`, the Shared FB Instances dropdown covers 14 core blocks (`TON`, `TOF`, `TP`, `CTU`, `CTD`, `R_TRIG`, `F_TRIG`, `SR`, `RS`, `P`, `PI`, `PID_PARALLEL`, `PID_SERIES`, `PID_MIXED`); newer blocks (`CTUD`, `BLINK`, `HYSTERESIS`, `RAMP_REAL`, `SCALE_LIN`) can be added via the FBD Library or `fb_instances.toml`.",
                "Les variables avec `retain = true` dans `symbols/global_tags.toml` conservent leur valeur au redémarrage à chaud (sans case à cocher dédiée dans l'UI pour l'instant). Dans `Symboles & Config`, la liste d'instances couvre 14 blocs de base ; les blocs récents (`CTUD`, `BLINK`, `HYSTERESIS`, `RAMP_REAL`, `SCALE_LIN`) s'ajoutent via la Bibliothèque FBD ou `fb_instances.toml`."
            ),
            StudioTheme::ACCENT_AMBER,
        ),
    ]
    .spacing(12)
    .into()
}

// ---------------------------------------------------------------------------
// 7. Simulation & Diagnostics
// ---------------------------------------------------------------------------

pub(super) fn render_sim_exec_forces<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Scan Engine, Restarts, Speed & I/O Forcing",
                "Moteur de Scan, Redémarrages, Vitesse & Forçage E/S"
            ),
            &[Availability::StudioGui, Availability::CliTui],
            lang,
        ),
        paragraph(lang.tr(
            "Control execution from the Studio header bar and override live tags or physical I/O in the right-hand Memory & I/O Rack.",
            "Pilotez l'exécution depuis la barre d'en-tête du Studio et forcez les variables ou E/S dans le panneau droit Rack Mémoire & E/S."
        )),
        section_title(lang.tr("Header Simulation Controls", "Commandes de Simulation")),
        table_card(
            &[
                lang.tr("Control", "Commande"),
                lang.tr("Action & Behavior", "Action & Comportement"),
            ],
            &[
                &[
                    lang.tr("Run / Pause", "Exécuter / Pause"),
                    lang.tr(
                        "Toggles continuous scan execution in the Studio header (or `PLC` menu).",
                        "Lance ou met en pause l'exécution cyclique continue depuis l'en-tête (ou menu `API`).",
                    ),
                ],
                &[
                    lang.tr("Step", "Pas"),
                    lang.tr(
                        "Executes exactly ONE deterministic scan cycle and stays paused.",
                        "Exécute exactement UN cycle de scan déterministe puis reste en pause.",
                    ),
                ],
                &[
                    lang.tr("Warm (Warm Restart)", "Chaud (Warm Restart)"),
                    lang.tr(
                        "Preserves `retain = true` tags, `%M` markers, active forces, alarms, and trace history; resets non-retain tags, `%I`/`%Q`, FBs, scan_count, and virtual clock, then pauses.",
                        "Préserve variables `retain = true`, mémentos `%M`, forçages actifs, alarmes et trace ; réinitialise tags non-rémanents, `%I`/`%Q`, FB, compteurs et met en pause.",
                    ),
                ],
                &[
                    lang.tr("Cold (Cold Restart)", "Froid (Cold Restart)"),
                    lang.tr(
                        "Unforces all variables, clears ProcessImage, resets all tags to initial values, resets FBs/alarms/journal/trace/deadline violations/clocks, and pauses.",
                        "Supprime tous les forçages, efface la ProcessImage, réinitialise toutes les variables, FB, alarmes, journaux, horloge et met en pause.",
                    ),
                ],
                &[
                    lang.tr("Speed (`0.1x`..`Max`)", "Vitesse (`0.1x`..`Max`)"),
                    lang.tr(
                        "Pick-list (`0.1x`, `1x`, `2x`, `5x`, `10x`, `Max`) adjusting UI tick cadence and scans-per-tick batch size (`1` to `50`). Edit `scan_cycle_ms` in `Symbols & Config` to change virtual time per scan.",
                        "Sélecteur (`0.1x`, `1x`, `2x`, `5x`, `10x`, `Max`) ajustant cadence et lot de scans par tick (`1` à `50`). Modifiez `scan_cycle_ms` dans `Symboles & Config`.",
                    ),
                ],
                &[
                    lang.tr("Online Change", "Modification en Ligne"),
                    lang.tr(
                        "Editing POUs and clicking `Check` (or starting Run) recompiles POUs while preserving live ProcessImage, tag values, active forces, alarms, clocks, and matching FB states.",
                        "Éditer une POU puis cliquer `Vérifier` (ou `Exécuter`) recompile en préservant mémoire vive, forçages, alarmes, horloge et états de FB.",
                    ),
                ],
            ],
        ),
        section_title(lang.tr("Memory & I/O Rack Forcing", "Forçage dans le Rack Mémoire & E/S")),
        paragraph(lang.tr(
            "Filter by `ALL`, `%I`, `%Q`, `%M`, or `SFC`. Click any `BOOL` tag value to toggle and force it (forced `BOOL` and numeric tags display a lock icon and red highlight). For numeric/string tags, type a value into `Force val:` and click the tag value to lock it; click again to unforce.",
            "Filtrez par `ALL`, `%I`, `%Q`, `%M` ou `SFC`. Cliquez sur la valeur d'un `BOOL` pour le basculer et le forcer (les tags `BOOL` et numériques forcés affichent un cadenas et un surlignage rouge). Pour un tag numérique/chaîne, saisissez `Val forçage :` puis cliquez sur la valeur ; recliquez pour déforcer."
        )),
        callout_box(
            lang.tr("[!] FORCES ACTIVE Banner", "Bannière [!] FORÇAGES ACTIFS"),
            lang.tr(
                "Whenever `active_forces_count() > 0`, an amber `[!] FORCES ACTIVE (N)` badge and red `Unforce All` button appear in the Studio header bar.",
                "Dès qu'au moins un forçage est actif, le badge ambre `[!] FORÇAGES ACTIFS (N)` et le bouton rouge `Tout Déforcer` s'affichent dans l'en-tête."
            ),
            StudioTheme::ACCENT_AMBER,
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_sim_alarms_retain<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "ISA-18.2 Alarms & Retain Snapshots",
                "Alarmes ISA-18.2 & Sauvegardes Rémanentes"
            ),
            &[Availability::StudioGui, Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "Phase 4 of every scan evaluates registered `AlarmDefinition`s (`High >= limit`, `Low <= limit`, `Digital == value`) across four severities (`Warning`, `Minor`, `Major`, `Critical`) and records transitions in a 1,000-entry FIFO journal.",
            "La phase 4 de chaque cycle évalue les `AlarmDefinition` (`High`, `Low`, `Digital`) selon 4 sévérités (`Warning`, `Minor`, `Major`, `Critical`) et journalise jusqu'à 1 000 événements."
        )),
        section_title(lang.tr("ISA-18.2 State Machine & GUI Panel", "Machine d'États ISA-18.2 & Panneau")),
        table_card(
            &[
                lang.tr("State", "État"),
                lang.tr("Transition", "Transition"),
                lang.tr("Studio Panel Display", "Affichage dans le Panneau Studio"),
            ],
            &[
                &["Normal", lang.tr("Condition FALSE & acknowledged", "Condition FAUX & acquittée"), lang.tr("Hidden from Active Alarms table; shown as `NORMAL` in SOE journal.", "Absente de la table active ; affichée `NORMAL` dans le journal SOE.")],
                &["ActiveUnacknowledged", lang.tr("Condition turns TRUE", "Condition passe à VRAI"), lang.tr("Listed in Active Alarms with `UNACK` badge and `ACK` button; shown as `ACTIVE (UNACK)` in SOE journal.", "Affichée dans Alarmes Actives (`UNACK` + bouton `ACK`) et `ACTIVE (UNACK)` dans le journal SOE.")],
                &["ActiveAcknowledged", lang.tr("Operator clicks ACK / Acknowledge All", "Opérateur clique ACK / Tout Acquitter"), lang.tr("Listed in Active Alarms with `ACKED` badge while TRUE; shown as `ACTIVE (ACK)` in SOE journal.", "Affichée dans Alarmes Actives (`ACKED`) tant que VRAIE et `ACTIVE (ACK)` dans le journal SOE.")],
                &["ClearedUnacknowledged", lang.tr("Condition clears before ACK", "Condition disparaît avant ACK"), lang.tr("Counted in the Unack badge and shown as `CLEARED (UNACK)` in SOE journal until `Acknowledge All`.", "Comptée dans le badge Unack et affichée `CLEARED (UNACK)` dans le journal SOE jusqu'à `Tout Acquitter`.")],
            ],
        ),
        callout_box(
            lang.tr(
                "Default Alarms & Library Retain Snapshots",
                "Alarmes par Défaut & Retain Snapshots (Bibliothèque)"
            ),
            lang.tr(
                "When projects define tags named `Tank_Temp` (High >= 70.0, Critical), `Overpressure_Fault` (Digital true, Major), or `High_Temp_Alarm` (Digital true, Warning), `PlcRuntime::from_project` auto-registers alarms for them. `PlcRuntime::save_retain_snapshot` / `load_retain_snapshot` (atomic JSON + `.bak` fallback) are implemented in `ferrite-runtime` (`Rust Library`) and not yet wired to a GUI button.",
                "Si le projet contient `Tank_Temp`, `Overpressure_Fault` ou `High_Temp_Alarm`, `PlcRuntime::from_project` enregistre automatiquement leurs alarmes. `save_retain_snapshot` / `load_retain_snapshot` (JSON atomique + `.bak`) existent dans `ferrite-runtime` (`Bibliothèque Rust`) et ne sont pas encore câblés à un bouton GUI."
            ),
            StudioTheme::ACCENT_AMBER,
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_sim_trend_plotter<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr("Real-Time Trend Oscilloscope", "Oscilloscope & Traceur de Tendances"),
            &[Availability::StudioGui],
            lang,
        ),
        paragraph(lang.tr(
            "The Bottom Dock `Trend Oscilloscope` tab streams real-time closed-loop regulation waveforms directly from the runtime without adding hot-path heap allocations.",
            "L'onglet `Oscilloscope` du dock inférieur affiche en direct les courbes de régulation sans surcoût mémoire sur le cycle."
        )),
        section_title(lang.tr("Current Studio Oscilloscope Behavior", "Fonctionnement Actuel de l'Oscilloscope")),
        table_card(
            &[
                lang.tr("Aspect", "Paramètre"),
                lang.tr("Implemented Behavior", "Comportement Implémenté"),
            ],
            &[
                &[lang.tr("Pre-Wired Channels (4)", "Voies Pré-Câblées (4)"), lang.tr("Automatically samples `SP`, `PV`, `OUT`, and `ERR` from the first corrector/PID Function Block in `fb_instances.toml`.", "Échantillonne automatiquement `SP`, `PV`, `OUT` et `ERR` du premier bloc correcteur/PID de `fb_instances.toml`.")],
                &[lang.tr("Window & Buffer", "Fenêtre & Tampon"), lang.tr("Selectable sliding time window (`10s`, `30s`, or `60s`; default `30s`, clamped `5..300 s`), 2,000 samples per channel, auto-scaled Y axis (`0..100` min bounds) computed over the visible window.", "Fenêtre glissante sélectionnable (`10s`, `30s` ou `60s` ; `30s` par défaut, bornée `5..300 s`), 2 000 points par voie, échelle Y automatique sur la fenêtre visible.")],
                &[lang.tr("Controls", "Commandes"), lang.tr("`Pause` / `Resume` (freezes the time axis without gaps on resume), `Clear`, `10s`/`30s`/`60s` window selector, and clickable channel legend chips with live values to toggle `SP`/`PV`/`OUT`/`ERR`. (For arbitrary tag capture, use `In-Scan Trace`.)", "`Pause` / `Reprendre` (fige l'axe du temps sans saut à la reprise), `Effacer`, sélecteur `10s`/`30s`/`60s` et pastilles de légende cliquables avec valeurs en direct. (Pour tracer d'autres variables, utilisez `Trace Synchrone`.)")],
            ],
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_sim_breakpoints_trace<'a, Message: 'a>(
    lang: UiLanguage,
) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Commissioning Breakpoints & In-Scan Trace",
                "Points d'Arrêt & Trace Synchrone In-Scan"
            ),
            &[Availability::StudioGui, Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "Inspect exact scan-by-scan execution using Commissioning Breakpoints (Bottom Dock -> `Diagnostics` right pane) and the synchronous `In-Scan Trace` ring buffer.",
            "Analysez l'exécution cycle par cycle grâce aux Points d'Arrêt (`Diagnostics`, volet droit) et à l'enregistreur synchrone `Trace Synchrone`."
        )),
        section_title(lang.tr("Commissioning Breakpoints", "Points d'Arrêt de Mise au Point")),
        table_card(
            &[
                lang.tr("Mode", "Mode"),
                lang.tr("Trigger Condition", "Condition de Déclenchement"),
            ],
            &[
                &["Scan #", lang.tr("Pauses simulation (and aborts batch scan) as soon as `scan_count == target`.", "Met en pause (et interrompt le lot de scans) dès que `scan_count == cible`.")],
                &["Symbol == TRUE", lang.tr("Pauses at Phase 4 when the watched BOOL tag evaluates to TRUE.", "Met en pause en Phase 4 dès que la variable BOOL surveillée vaut VRAI.")],
                &["POU Exec", lang.tr("Pauses only on scans where the specified POU actually executed (respecting task intervals/events).", "Met en pause uniquement lors des cycles où la POU ciblée s'est exécutée.")],
            ],
        ),
        section_title(lang.tr("In-Scan Synchronous Trace (`TraceBuffer`)", "Trace Synchrone In-Scan (`TraceBuffer`)")),
        paragraph(lang.tr(
            "In the `In-Scan Trace` tab, enter tag names (separated by commas, spaces, or semicolons) and a ring-buffer capacity (default `100`), then click `Start Trace`. The runtime captures exact tag snapshots at Phase 4 using recycled pre-allocated buffers. Click `Drain Samples` to inspect the latest 50 rows (`Scan #`, `Time ms`, `tag = value`).",
            "Dans l'onglet `Trace Synchrone`, saisissez les noms de variables (séparés par virgule, espace ou point-virgule) et la capacité (100 par défaut), puis cliquez `Démarrer Trace`. Utilisez `Récupérer Échantillons` pour afficher les 50 derniers échantillons."
        )),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_sim_scenarios<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Automated Headless Scenarios (sim/scenarios.toml)",
                "Scénarios Automatisés Sans Écran (sim/scenarios.toml)"
            ),
            &[Availability::StudioGui, Availability::CliTui],
            lang,
        ),
        paragraph(lang.tr(
            "Define deterministic regression tests in `sim/scenarios.toml`. Run them from the Studio (`Scenarios` header button or `PLC -> Run Scenarios`) or CI (`ferrite sim --headless [--format json]`).",
            "Définissez vos tests de non-régression déterministes dans `sim/scenarios.toml`. Exécutez-les dans le Studio (`Scenarios` ou `API -> Exécuter Scénarios`) ou en CI (`ferrite sim --headless [--format json]`)."
        )),
        section_title(lang.tr("Scenario Schema & Assertions", "Schéma de Scénario & Assertions")),
        code_snippet(lang.tr(
            concat!(
                "[[scenarios]]\n",
                "name = \"Batch_Startup\"\n",
                "total_scans = 50\n",
                "\n",
                "[[scenarios.steps]]\n",
                "scan = 1\n",
                "set = { Start_Button = true }\n",
                "expect = { Safety_OK = true }\n",
                "\n",
                "[[scenarios.asserts]]\n",
                "sfc_step = \"batch_seq.X1\"     # checks <step>.state (defaults to true)\n",
                "\n",
                "[[scenarios.asserts]]\n",
                "fb = \"Mix_Timer.ET\"           # or fb = \"Mix_Timer\", field = \"ET\"\n",
                "op = \"in_range\"               # ==, !=, <, <=, >, >=, in_range\n",
                "min = 500\n",
                "max = 2000"
            ),
            concat!(
                "[[scenarios]]\n",
                "name = \"Batch_Startup\"\n",
                "total_scans = 50\n",
                "\n",
                "[[scenarios.steps]]\n",
                "scan = 1\n",
                "set = { Start_Button = true }\n",
                "expect = { Safety_OK = true }\n",
                "\n",
                "[[scenarios.asserts]]\n",
                "sfc_step = \"batch_seq.X1\"     # vérifie <étape>.state (vrai par défaut)\n",
                "\n",
                "[[scenarios.asserts]]\n",
                "fb = \"Mix_Timer.ET\"           # ou fb = \"Mix_Timer\", field = \"ET\"\n",
                "op = \"in_range\"               # ==, !=, <, <=, >, >=, in_range\n",
                "min = 500\n",
                "max = 2000"
            ),
        )),
        callout_box(
            lang.tr("Execution Order", "Ordre d'Exécution"),
            lang.tr(
                "For each step: `set` stimuli are applied BEFORE the scan runs; `expect` tag equality and step `asserts` are verified AFTER that scan; top-level `[[scenarios.asserts]]` are verified after `total_scans` completes.",
                "À chaque pas : `set` s'applique AVANT le cycle ; `expect` et les `asserts` du pas sont vérifiés APRÈS le cycle ; les `[[scenarios.asserts]]` globaux sont évalués après `total_scans`."
            ),
            StudioTheme::ACCENT_CYAN,
        ),
    ]
    .spacing(12)
    .into()
}
