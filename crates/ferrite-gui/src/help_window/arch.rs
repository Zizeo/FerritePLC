//! Category 1: System Architecture help topics.

use iced::Element;
use iced::widget::column;

use super::widgets::{
    Availability, callout_box, code_snippet, paragraph, section_title, symbol_card, table_card,
    topic_header,
};
use crate::i18n::UiLanguage;
use crate::theme::StudioTheme;

pub(super) fn render_arch_scan_loop<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Deterministic PLC Scan Cycle, Tasks & Virtual Clock",
                "Cycle de Scan Déterministe, Tâches & Horloge Virtuelle"
            ),
            &[
                Availability::StudioGui,
                Availability::CliTui,
                Availability::RustLibrary
            ],
            lang,
        ),
        paragraph(lang.tr(
            "FerritePLC enforces a strictly deterministic 4-phase scan model conforming to IEC 61131-3. Each scan executes atomically on a single deterministic runtime thread with pre-allocated tables on the hot path.",
            "FerritePLC applique un modèle d'exécution déterministe en 4 phases conforme à la norme CEI 61131-3. Chaque cycle s'exécute de manière atomique sans allocation dynamique sur le chemin critique."
        )),
        section_title(lang.tr("The Four Atomic Scan Phases", "Les Quatre Phases Atomiques du Cycle")),
        table_card(
            &[
                lang.tr("Phase", "Phase"),
                lang.tr("Name", "Nom"),
                lang.tr("Operation Description", "Description de l'Opération"),
            ],
            &[
                &[
                    "1",
                    lang.tr("Input Scan", "Lecture Entrées"),
                    lang.tr(
                        "Advances scan_count and virtual_time_ms (+scan_cycle_ms), latches hardware/simulated %I inputs (while keeping active forces), and syncs non-forced %I tag bindings.",
                        "Incrémente scan_count et virtual_time_ms (+scan_cycle_ms), verrouille les entrées %I (en préservant les forçages) et synchronise les variables %I non forcées.",
                    ),
                ],
                &[
                    "2",
                    lang.tr("Task & POU Execution", "Exécution Tâches & POUs"),
                    lang.tr(
                        "Runs scheduled tasks sequentially in ascending priority order (lower number = higher priority, runs first): Continuous, Cyclic (interval_ms), and Event (rising edge of trigger_symbol).",
                        "Exécute les tâches séquentiellement par priorité croissante (plus petit nombre = priorité plus haute) : Continuous, Cyclic (interval_ms) et Event (front montant de trigger_symbol).",
                    ),
                ],
                &[
                    "3",
                    lang.tr("Output Scan", "Écriture Sorties"),
                    lang.tr(
                        "Commits %Q output memory to the hardware output buffer (applying any active output forces), ready for HAL GPIO, Modbus TCP, PROFIBUS DP, and Digital Twin snapshots.",
                        "Transfère la mémoire de sortie %Q vers le tampon matériel (avec application des forçages actifs) pour le HAL GPIO, Modbus TCP, PROFIBUS DP et le Jumeau Numérique.",
                    ),
                ],
                &[
                    "4",
                    lang.tr("Diagnostics & Watchdog", "Diagnostics & Chien de Garde"),
                    lang.tr(
                        "Records last_scan_duration_us and max_scan_duration_us, checks global watchdog_us, captures TraceBuffer samples, evaluates ISA-18.2 alarms, and checks breakpoints.",
                        "Enregistre last/max_scan_duration_us, vérifie le watchdog global, échantillonne le TraceBuffer, évalue les alarmes ISA-18.2 et contrôle les points d'arrêt.",
                    ),
                ],
            ],
        ),
        code_snippet(lang.tr(
            concat!(
                "+--------------+      +-----------------+      +--------------+      +-------------------+\n",
                "| 1. Input     | ---> | 2. Tasks & POUs | ---> | 3. Output    | ---> | 4. Watchdog,      |\n",
                "|    Scan %I   |      |    (LD/SFC/ST/  |      |    Scan %Q   |      |    Trace & Alarms |\n",
                "|              |      |     FBD)        |      |              |      |                   |\n",
                "+--------------+      +-----------------+      +--------------+      +-------------------+\n",
                "       ^                                                                      |\n",
                "       +------------------------- Next Cycle Tick ----------------------------+"
            ),
            concat!(
                "+--------------+      +-----------------+      +--------------+      +-------------------+\n",
                "| 1. Lecture   | ---> | 2. Tâches &     | ---> | 3. Écriture  | ---> | 4. Watchdog,      |\n",
                "|    %I        |      |    POUs (LD/SFC |      |    %Q        |      |    Trace & Alarmes|\n",
                "|              |      |    /ST/FBD)     |      |              |      |                   |\n",
                "+--------------+      +-----------------+      +--------------+      +-------------------+\n",
                "       ^                                                                      |\n",
                "       +--------------------------- Cycle Suivant ----------------------------+"
            ),
        )),
        callout_box(
            lang.tr("Virtual Clock & Per-Task Watchdog", "Horloge Virtuelle & Watchdog par Tâche"),
            lang.tr(
                "Virtual time advances strictly by scan_cycle_ms (default 50 ms) per scan, making timers (TON, TOF, TP) and SFC step timers (X<i>.t) 100% deterministic. Per-task watchdogs log overrun violations (up to 1000 records) or fault immediately when strict_deadline_mode is enabled.",
                "L'horloge virtuelle avance exactement de scan_cycle_ms (50 ms par défaut) par cycle, rendant les temporisateurs et X<i>.t 100 % reproductibles. Les watchdogs par tâche journalisent les dépassements (jusqu'à 1000 entrées) ou mettent l'automate en défaut en mode strict."
            ),
            StudioTheme::ACCENT_CYAN,
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_arch_project_files<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr("Project Structure & Manifest (.fplc)", "Structure du Projet & Manifeste (.fplc)"),
            &[Availability::StudioGui, Availability::CliTui],
            lang,
        ),
        paragraph(lang.tr(
            "FerritePLC projects are self-contained, Git-friendly directories managed by a TOML manifest (FerriteProject.fplc) with schema_version = 1.",
            "Les projets FerritePLC sont des répertoires autonomes et lisibles sous Git, pilotés par un manifeste TOML (FerriteProject.fplc) avec schema_version = 1."
        )),
        section_title(lang.tr("On-Disk Project Directory", "Arborescence du Projet sur Disque")),
        code_snippet(lang.tr(
            concat!(
                "my_automation_plant/\n",
                "├── FerriteProject.fplc        # Manifest (schema_version, name, scan_cycle_ms, watchdog_us, [[tasks]], [[pous]])\n",
                "├── symbols/\n",
                "│   ├── global_tags.toml       # Global tags (%I/%Q/%M bindings, IEC types, initial_value, retain, comment)\n",
                "│   └── fb_instances.toml      # Shared Function Block instances (TON, CTU, PID_MIXED, etc.)\n",
                "├── pous/\n",
                "│   ├── main_safety.ld.json    # Ladder Diagram POU (JSON AST)\n",
                "│   ├── batch_seq.sfc.json     # Grafcet / SFC sequence POU (JSON AST)\n",
                "│   ├── cip_clean.sfc.json     # CIP cleaning SFC sequence POU (JSON AST)\n",
                "│   ├── math_pid.st            # Structured Text POU (plain UTF-8 text)\n",
                "│   └── pump_ctrl.fbd.json     # Function Block Diagram POU (JSON AST + local composites)\n",
                "├── fieldbus/                  # Optional PROFIBUS DP configuration (profibus.toml, *.gsd)\n",
                "└── sim/\n",
                "    ├── scenarios.toml         # Headless stimulus & assertion test scenarios\n",
                "    └── digital_twin.json      # 2D Digital Twin HMI/SCADA mimic layout"
            ),
            concat!(
                "my_automation_plant/\n",
                "├── FerriteProject.fplc        # Manifeste (schema_version, name, scan_cycle_ms, watchdog_us, [[tasks]], [[pous]])\n",
                "├── symbols/\n",
                "│   ├── global_tags.toml       # Variables globales (liaisons %I/%Q/%M, types CEI, initial_value, retain, comment)\n",
                "│   └── fb_instances.toml      # Instances de Blocs Fonctionnels partagées (TON, CTU, PID_MIXED, etc.)\n",
                "├── pous/\n",
                "│   ├── main_safety.ld.json    # POU Ladder / Schéma à Contacts (AST JSON)\n",
                "│   ├── batch_seq.sfc.json     # POU Séquence Grafcet / SFC (AST JSON)\n",
                "│   ├── cip_clean.sfc.json     # POU Séquence NEP / CIP Grafcet (AST JSON)\n",
                "│   ├── math_pid.st            # POU Texte Structuré (texte brut UTF-8)\n",
                "│   └── pump_ctrl.fbd.json     # POU Schéma de Blocs Fonctionnels (AST JSON + composites locaux)\n",
                "├── fieldbus/                  # Configuration PROFIBUS DP optionnelle (profibus.toml, *.gsd)\n",
                "└── sim/\n",
                "    ├── scenarios.toml         # Scénarios de test sans écran (stimuli & assertions)\n",
                "    └── digital_twin.json      # Synoptique IHM/SCADA du Jumeau Numérique 2D"
            ),
        )),
        section_title(lang.tr("Per-User Studio Configuration Files", "Fichiers de Configuration Utilisateur")),
        paragraph(lang.tr(
            "Global Studio preferences (language and Dark/Light theme in settings.json) and reusable custom ST Function Blocks (custom_fbd_library.json) are stored in your OS user configuration directory: %APPDATA%\\FerritePLC\\ on Windows, or $XDG_CONFIG_HOME/ferrite_plc/ (~/.ferrite_plc/ fallback) on Linux/macOS.",
            "Les préférences globales du Studio (langue et thème Sombre/Clair dans settings.json) et les blocs FBD ST personnalisés (custom_fbd_library.json) sont stockés dans votre dossier utilisateur : %APPDATA%\\FerritePLC\\ sous Windows, ou $XDG_CONFIG_HOME/ferrite_plc/ (~/.ferrite_plc/) sous Linux/macOS."
        )),
        callout_box(
            lang.tr("Atomic Saves & Path Sandboxing", "Sauvegardes Atomiques & Confinement des Chemins"),
            lang.tr(
                "Saving writes to a temporary file, calls sync_all(), and atomically renames it to prevent partial corruption. Manifest POU paths are strictly sandboxed within the project directory to block path traversal.",
                "Chaque sauvegarde écrit dans un fichier temporaire, exécute sync_all() puis renomme atomiquement pour éviter toute corruption. Les chemins de POUs du manifeste sont strictement confinés au répertoire du projet."
            ),
            StudioTheme::ACCENT_AMBER,
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_arch_inter_lang<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Inter-Language Communication & Process Image",
                "Communication Inter-Langages & Image Processus"
            ),
            &[
                Availability::StudioGui,
                Availability::CliTui,
                Availability::RustLibrary
            ],
            lang,
        ),
        paragraph(lang.tr(
            "All four IEC 61131-3 / IEC 60848 languages (LD, SFC, ST, FBD) share a single deterministic ProcessImage, unified TagTable, shared FB instances, and auto-exposed SFC step symbols inside ScanContext.",
            "Les quatre langages CEI 61131-3 / CEI 60848 (LD, SFC, ST, FBD) partagent une unique ProcessImage déterministe, une TagTable unifiée, les instances de FB partagées et les symboles d'étapes SFC dans le ScanContext."
        )),
        section_title(lang.tr("Shared Memory & Symbol Spaces", "Espaces Mémoire & Symboles Partagés")),
        table_card(
            &[
                lang.tr("Segment", "Segment"),
                lang.tr("Prefix / Syntax", "Préfixe / Syntaxe"),
                lang.tr("Inter-Language Role", "Rôle Inter-Langages"),
            ],
            &[
                &[
                    lang.tr("Inputs", "Entrées"),
                    "%I",
                    lang.tr(
                        "Latched at scan start; readable by LD contacts, SFC receptivities, ST expressions, and FBD pins.",
                        "Verrouillées au début du cycle ; lisibles par contacts LD, réceptivités SFC, ST et broches FBD.",
                    ),
                ],
                &[
                    lang.tr("Outputs", "Sorties"),
                    "%Q",
                    lang.tr(
                        "Written by LD coils, ST assignments, SFC actions, or FBD output bindings; committed at cycle end.",
                        "Écrites par bobines LD, affectations ST, actions SFC ou sorties FBD ; validées en fin de cycle.",
                    ),
                ],
                &[
                    lang.tr("Internal Markers", "Mémentos Internes"),
                    "%M",
                    lang.tr(
                        "Shared read/write memory accessible across all POUs during the scan cycle.",
                        "Mémoire partagée en lecture/écriture accessible à toutes les POUs durant le cycle.",
                    ),
                ],
                &[
                    lang.tr("SFC Introspection", "Introspection SFC"),
                    "X<i>.state / X<i>.t",
                    lang.tr(
                        "Auto-published step activity (BOOL, read-only outside SFC) and elapsed time (TIME ms) usable in LD/ST/FBD.",
                        "État d'activité (BOOL, lecture seule hors SFC) et temps écoulé (TIME ms) utilisables dans LD/ST/FBD.",
                    ),
                ],
            ],
        ),
        section_title(lang.tr("Cross-Language Execution Examples", "Exemples de Liaisons Inter-Langages")),
        symbol_card(
            "LD -> SFC",
            lang.tr(
                "Ladder Safety Interlock -> Grafcet Transition",
                "Interverrouillage Ladder -> Transition Grafcet",
            ),
            lang.tr("Safety Permissive Coordination", "Coordination de Sécurité"),
            lang.tr(
                "A Ladder safety rung drives a shared boolean coil 'Permissive_OK'. An SFC transition binds directly to 'Permissive_OK AND Sensor_Ready' as its receptivity.",
                "Un rung Ladder pilote une bobine partagée 'Permissive_OK'. Une transition Grafcet utilise directement 'Permissive_OK AND Sensor_Ready' comme réceptivité.",
            ),
            "LD: --[ Estop_OK ]--[ Door_Closed ]--( Permissive_OK )--  ==>  SFC: Permissive_OK AND Sensor_Ready",
        ),
        symbol_card(
            "SFC -> ST / FBD",
            lang.tr(
                "Active Step Action -> ST / FBD Execution",
                "Action d'Étape -> Exécution ST / FBD",
            ),
            lang.tr("Sequence-Triggered Control", "Commande Déclenchée par Séquence"),
            lang.tr(
                "Step 5 drives boolean 'Heat_Enable' via an N action (or runs an inline ST statement once on entry via a P/S/R action). An ST POU or FBD block reads Heat_Enable or X5.state.",
                "L'étape 5 pilote le booléen 'Heat_Enable' avec un qualificateur N (ou exécute une instruction ST sur front avec P/S/R). Une POU ST ou FBD lit Heat_Enable ou X5.state.",
            ),
            "SFC Step 5 [N: Heat_Enable] & [P: Target_Temp := 85.0;]  ==>  ST: IF X5.state THEN ... END_IF;",
        ),
        symbol_card(
            "FBD -> LD",
            lang.tr(
                "FBD Comparator / PID -> Ladder Permissive Contact",
                "Comparateur / PID FBD -> Contact Ladder",
            ),
            lang.tr("Closed-Loop Feedback into Interlocks", "Retour de Boucle dans les Interverrouillages"),
            lang.tr(
                "An FBD GT comparator writes 'High_Temp_Alarm' (BOOL). A Ladder rung uses an NC contact --[/ High_Temp_Alarm ]-- to drop the heater contactor immediately.",
                "Un comparateur GT en FBD écrit 'High_Temp_Alarm' (BOOL). Un rung Ladder utilise un contact NF --[/ High_Temp_Alarm ]-- pour couper le contacteur.",
            ),
            "FBD: GT(Temp, 90.0) -> High_Temp_Alarm  ==>  LD: --[/ High_Temp_Alarm ]--( Heater_Contactor )--",
        ),
        callout_box(
            lang.tr("ExecutablePou Contract", "Contrat d'Exécution ExecutablePou"),
            lang.tr(
                "Every compiled POU (.ld.json, .sfc.json, .st, .fbd.json) implements the Rust `ExecutablePou` trait and executes against `&mut ScanContext`.",
                "Chaque POU compilée (.ld.json, .sfc.json, .st, .fbd.json) implémente le trait Rust `ExecutablePou` et s'exécute sur `&mut ScanContext`."
            ),
            StudioTheme::ACCENT_CYAN,
        ),
    ]
    .spacing(12)
    .into()
}
