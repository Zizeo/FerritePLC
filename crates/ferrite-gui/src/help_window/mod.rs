//! In-application help manual and comprehensive symbol reference guide.

mod arch;
mod fieldbus_hw_twin;
mod languages_ld_sfc;
mod languages_st_fbd;
mod memory_sim;
mod tools_cli;
mod widgets;

use iced::widget::{Space, button, column, container, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::i18n::UiLanguage;
use crate::theme::StudioTheme;

use widgets::{text_muted_style, text_primary_style, text_secondary_style};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HelpCategory {
    Architecture,
    LadderDiagram,
    SfcGrafcet,
    StructuredText,
    FunctionBlockDiagram,
    MemoryAddressing,
    Simulation,
    FieldbusProtocols,
    HardwareEmbedded,
    DigitalTwin,
    ProjectTools,
}

impl HelpCategory {
    pub fn all() -> &'static [HelpCategory] {
        &[
            HelpCategory::Architecture,
            HelpCategory::LadderDiagram,
            HelpCategory::SfcGrafcet,
            HelpCategory::StructuredText,
            HelpCategory::FunctionBlockDiagram,
            HelpCategory::MemoryAddressing,
            HelpCategory::Simulation,
            HelpCategory::FieldbusProtocols,
            HelpCategory::HardwareEmbedded,
            HelpCategory::DigitalTwin,
            HelpCategory::ProjectTools,
        ]
    }

    pub fn title(self, lang: UiLanguage) -> &'static str {
        match self {
            HelpCategory::Architecture => {
                lang.tr("1. System Architecture", "1. Architecture Système")
            }
            HelpCategory::LadderDiagram => {
                lang.tr("2. Ladder Diagram (LD)", "2. Schéma Ladder (LD)")
            }
            HelpCategory::SfcGrafcet => lang.tr("3. Grafcet / SFC", "3. Grafcet / SFC"),
            HelpCategory::StructuredText => {
                lang.tr("4. Structured Text (ST)", "4. Texte Structuré (ST)")
            }
            HelpCategory::FunctionBlockDiagram => lang.tr(
                "5. Function Block Diagram (FBD)",
                "5. Blocs Fonctionnels (FBD)",
            ),
            HelpCategory::MemoryAddressing => lang.tr("6. Memory & Tags", "6. Mémoire & Variables"),
            HelpCategory::Simulation => {
                lang.tr("7. Simulation & Diagnostics", "7. Simulation & Diagnostics")
            }
            HelpCategory::FieldbusProtocols => lang.tr(
                "8. Fieldbus & Communication",
                "8. Bus de Terrain & Communication",
            ),
            HelpCategory::HardwareEmbedded => {
                lang.tr("9. Hardware & Embedded HAL", "9. Matériel & HAL Embarqué")
            }
            HelpCategory::DigitalTwin => lang.tr("10. 2D Digital Twin", "10. Jumeau Numérique 2D"),
            HelpCategory::ProjectTools => {
                lang.tr("11. Tools, CLI & Studio", "11. Outils, CLI & Studio")
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HelpTopic {
    // 1. Architecture
    ArchScanLoop,
    ArchProjectFiles,
    ArchInterLang,
    // 2. Ladder Diagram
    LdContacts,
    LdCoils,
    LdBranches,
    LdCompareMath,
    LdInlineFb,
    // 3. SFC / Grafcet
    SfcSteps,
    SfcActions,
    SfcDivergenceConvergence,
    SfcIntrospection,
    // 4. Structured Text
    StSyntax,
    StControlFlow,
    StMathFunctions,
    StStringBitConvert,
    // 5. Function Block Diagram
    FbdStandardBlocks,
    FbdPidController,
    FbdLogicMath,
    FbdCustomComposite,
    // 6. Memory & Tags
    MemDirectAddressing,
    MemTagTable,
    // 7. Simulation & Diagnostics
    SimExecutionAndForces,
    SimAlarmsAndRetain,
    SimTrendPlotter,
    SimBreakpointsAndTrace,
    SimHeadlessScenarios,
    // 8. Fieldbus & Protocols
    FieldbusTcpIot,
    FieldbusModbusRtu,
    FieldbusProfibusDp,
    // 9. Hardware & Embedded
    HardwareRpiGpio,
    // 10. Digital Twin
    DigitalTwinSimulation,
    // 11. Tools, CLI & Studio
    ToolsPlcOpenXml,
    StudioWorkspaceAndPanels,
    CanvasShortcuts,
    ToolsCliAndTui,
    ToolsInstallerAndPackaging,
}

pub struct HelpTopicMeta {
    pub id: HelpTopic,
    pub category: HelpCategory,
    pub title_en: &'static str,
    pub title_fr: &'static str,
    pub keywords: &'static [&'static str],
}

pub static TOPIC_CATALOG: &[HelpTopicMeta] = &[
    // 1. Architecture
    HelpTopicMeta {
        id: HelpTopic::ArchScanLoop,
        category: HelpCategory::Architecture,
        title_en: "Deterministic Scan Cycle, Tasks & Clock",
        title_fr: "Cycle de Scan Déterministe, Tâches & Horloge",
        keywords: &[
            "scan",
            "cycle",
            "loop",
            "clock",
            "watchdog",
            "phases",
            "virtual time",
            "inputs",
            "outputs",
            "continuous",
            "cyclic",
            "event",
            "priority",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::ArchProjectFiles,
        category: HelpCategory::Architecture,
        title_en: "Project Structure, Manifest (.fplc) & Configs",
        title_fr: "Structure du Projet, Manifeste (.fplc) & Configs",
        keywords: &[
            "project",
            "manifest",
            "fplc",
            "file",
            "pou",
            "symbols",
            "scaffold",
            "json",
            "toml",
            "settings.json",
            "custom_fbd_library",
            "sandbox",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::ArchInterLang,
        category: HelpCategory::Architecture,
        title_en: "Inter-Language Communication & Process Image",
        title_fr: "Communication Inter-Langages & Image Processus",
        keywords: &[
            "inter-language",
            "process image",
            "memory map",
            "pou",
            "executablepou",
            "cross-language",
            "shared",
            "context",
        ],
    },
    // 2. Ladder Diagram
    HelpTopicMeta {
        id: HelpTopic::LdContacts,
        category: HelpCategory::LadderDiagram,
        title_en: "Ladder Contacts (--[ ]--, --[/]--, --[P]--, --[N]--)",
        title_fr: "Contacts Ladder (--[ ]--, --[/]--, --[P]--, --[N]--)",
        keywords: &[
            "contact",
            "ld",
            "ladder",
            "normally open",
            "normally closed",
            "no",
            "nc",
            "rising edge",
            "falling edge",
            "pulse",
            "--[ ]--",
            "--[/]--",
            "--[P]--",
            "--[N]--",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::LdCoils,
        category: HelpCategory::LadderDiagram,
        title_en: "Ladder Coils (--( )--, --(/)--, --[S]--, --[R]--, --(P)--, --(N)--)",
        title_fr: "Bobines Ladder (--( )--, --(/)--, --[S]--, --[R]--, --(P)--, --(N)--)",
        keywords: &[
            "coil",
            "ld",
            "ladder",
            "normal coil",
            "negated",
            "set",
            "reset",
            "latch",
            "unlatch",
            "rising edge",
            "falling edge",
            "--( )--",
            "--(/)--",
            "--[S]--",
            "--[R]--",
            "--(P)--",
            "--(N)--",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::LdBranches,
        category: HelpCategory::LadderDiagram,
        title_en: "Rung Branches, Power Flow & Loop Rules",
        title_fr: "Branches de Rung, Flux d'Énergie & Boucles",
        keywords: &[
            "branch",
            "rung",
            "parallel",
            "or branch",
            "power rail",
            "dissolution",
            "wire",
            "combinational loop",
            "seal-in",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::LdCompareMath,
        category: HelpCategory::LadderDiagram,
        title_en: "Comparison & Math/Move Rung Blocks",
        title_fr: "Blocs de Comparaison & Calcul Math/Move sur Rung",
        keywords: &[
            "compare", "math", "move", "rung", "gt", "lt", "eq", "ge", "le", "ne", "add", "sub",
            "mul", "div",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::LdInlineFb,
        category: HelpCategory::LadderDiagram,
        title_en: "Inline Function Blocks in Ladder Rungs",
        title_fr: "Blocs Fonctionnels Intégrés en Rung Ladder",
        keywords: &[
            "inline fb",
            "function block",
            "ton",
            "ctu",
            "ladder",
            "rung",
            "enable_pin",
            "fb.q",
        ],
    },
    // 3. SFC / Grafcet
    HelpTopicMeta {
        id: HelpTopic::SfcSteps,
        category: HelpCategory::SfcGrafcet,
        title_en: "Steps & Macro Drill-Down ([[ 0 ]], [ 1 ], [[M1]])",
        title_fr: "Étapes & Sous-Grafcets Macro ([[ 0 ]], [ 1 ], [[M1]])",
        keywords: &[
            "step", "initial", "normal", "macro", "sfc", "grafcet", "state", "token", "sm_in",
            "sm_out", "drill-down", "[[ 0 ]]", "[ 1 ]",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::SfcActions,
        category: HelpCategory::SfcGrafcet,
        title_en: "Action Qualifiers (N, S, R, L, D, P, F, FZ)",
        title_fr: "Qualificateurs d'Action (N, S, R, L, D, P, F, FZ)",
        keywords: &[
            "action",
            "qualifier",
            "stored",
            "reset",
            "limited",
            "delayed",
            "pulse",
            "force",
            "fz",
            "N",
            "S",
            "R",
            "L",
            "D",
            "P",
            "F",
            "FZ",
            "duration",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::SfcDivergenceConvergence,
        category: HelpCategory::SfcGrafcet,
        title_en: "Divergences, Convergences & Topology Validation",
        title_fr: "Divergences, Convergences & Validation Topologique",
        keywords: &[
            "divergence",
            "convergence",
            "and",
            "or",
            "receptivity",
            "transition",
            "iec 60848",
            "rules",
            "alternation",
            "topology",
            "auto-sort",
            "===",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::SfcIntrospection,
        category: HelpCategory::SfcGrafcet,
        title_en: "Grafcet Introspection Symbols (X<i>.state, X<i>.t)",
        title_fr: "Symboles d'Introspection Grafcet (X<i>.state, X<i>.t)",
        keywords: &[
            "introspection",
            "x.state",
            "x.t",
            "step activity",
            "elapsed time",
            "cross-language",
            "receptivity",
        ],
    },
    // 4. Structured Text
    HelpTopicMeta {
        id: HelpTopic::StSyntax,
        category: HelpCategory::StructuredText,
        title_en: "ST Syntax, Units (PROGRAM/FUNCTION) & Operators",
        title_fr: "Syntaxe ST, Unités (PROGRAM/FUNCTION) & Opérateurs",
        keywords: &[
            "st",
            "structured text",
            "syntax",
            "operators",
            "program",
            "function",
            "var",
            "var_input",
            "var_output",
            "var_temp",
            "arithmetic",
            "bitwise",
            "relational",
            ":=",
            "MOD",
            "AND",
            "OR",
            "NOT",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::StControlFlow,
        category: HelpCategory::StructuredText,
        title_en: "Control Flow (IF, CASE, FOR, WHILE, REPEAT, EXIT)",
        title_fr: "Structures de Contrôle (IF, CASE, FOR, WHILE, REPEAT, EXIT)",
        keywords: &[
            "control flow",
            "if",
            "then",
            "else",
            "elsif",
            "case",
            "of",
            "for",
            "to",
            "by",
            "while",
            "repeat",
            "until",
            "exit",
            "continue",
            "return",
            "function",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::StMathFunctions,
        category: HelpCategory::StructuredText,
        title_en: "Math & Selection Functions (ABS, EXPT, LIMIT, SEL, MUX)",
        title_fr: "Fonctions Math & Sélection (ABS, EXPT, LIMIT, SEL, MUX)",
        keywords: &[
            "math",
            "functions",
            "abs",
            "sqrt",
            "sin",
            "cos",
            "tan",
            "exp",
            "expt",
            "ln",
            "log",
            "asin",
            "acos",
            "atan",
            "trunc",
            "round",
            "ceil",
            "floor",
            "min",
            "max",
            "limit",
            "sel",
            "mux",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::StStringBitConvert,
        category: HelpCategory::StructuredText,
        title_en: "Bit-Shift, String & Type Conversions (*_TO_*)",
        title_fr: "Décalage Binaire, Chaînes & Conversions (*_TO_*)",
        keywords: &[
            "bit",
            "shift",
            "rotate",
            "shl",
            "shr",
            "rol",
            "ror",
            "string",
            "len",
            "concat",
            "left",
            "right",
            "mid",
            "insert",
            "delete",
            "replace",
            "find",
            "convert",
            "int_to_real",
            "real_to_string",
        ],
    },
    // 5. Function Block Diagram
    HelpTopicMeta {
        id: HelpTopic::FbdStandardBlocks,
        category: HelpCategory::FunctionBlockDiagram,
        title_en: "Standard FBs (TON, CTUD, BLINK, HYSTERESIS, SCALE_LIN)",
        title_fr: "Blocs Standards (TON, CTUD, BLINK, HYSTERESIS, SCALE_LIN)",
        keywords: &[
            "fbd",
            "function block",
            "ton",
            "tof",
            "tp",
            "ctu",
            "ctd",
            "ctud",
            "blink",
            "hysteresis",
            "ramp_real",
            "scale_lin",
            "r_trig",
            "f_trig",
            "sr",
            "rs",
            "timer",
            "counter",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::FbdPidController,
        category: HelpCategory::FunctionBlockDiagram,
        title_en: "Correctors & PID Controllers (P, PI, PID_*)",
        title_fr: "Correcteurs & Régulateurs PID (P, PI, PID_*)",
        keywords: &[
            "pid",
            "pi",
            "p",
            "controller",
            "corrector",
            "closed loop",
            "parallel",
            "series",
            "mixed",
            "ideal",
            "kp",
            "ti",
            "td",
            "anti-windup",
            "out_min",
            "out_max",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::FbdLogicMath,
        category: HelpCategory::FunctionBlockDiagram,
        title_en: "FBD Logic, Comparison & Math Blocks",
        title_fr: "Blocs Logiques, Comparaisons & Calculs FBD",
        keywords: &[
            "fbd",
            "logic",
            "and",
            "or",
            "xor",
            "not",
            "add",
            "sub",
            "mul",
            "div",
            "gt",
            "lt",
            "eq",
            "math",
            "variadic",
            "topological",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::FbdCustomComposite,
        category: HelpCategory::FunctionBlockDiagram,
        title_en: "Custom ST Blocks & Composite Function Blocks",
        title_fr: "Blocs ST Personnalisés & Blocs Composites",
        keywords: &[
            "composite",
            "custom",
            "user fb",
            "custom fbd library",
            "custom_fbd_library.json",
            "encapsulation",
            "reusable",
            "st_code",
        ],
    },
    // 6. Memory & Addressing
    HelpTopicMeta {
        id: HelpTopic::MemDirectAddressing,
        category: HelpCategory::MemoryAddressing,
        title_en: "Direct Addressing (%I, %Q, %M, X/B/W/D/L)",
        title_fr: "Adressage Direct (%I, %Q, %M, X/B/W/D/L)",
        keywords: &[
            "addressing",
            "direct",
            "%i",
            "%q",
            "%m",
            "%ix",
            "%qx",
            "%mx",
            "%ib",
            "%qb",
            "%mb",
            "%iw",
            "%qw",
            "%mw",
            "%id",
            "%qd",
            "%md",
            "%il",
            "%ql",
            "%ml",
            "lword",
            "bit",
            "byte",
            "word",
            "dword",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::MemTagTable,
        category: HelpCategory::MemoryAddressing,
        title_en: "Symbolic Tag Table & All 17 IEC Data Types",
        title_fr: "Table des Variables & les 17 Types CEI",
        keywords: &[
            "tags",
            "variables",
            "symbols",
            "bool",
            "sint",
            "int",
            "dint",
            "lint",
            "usint",
            "uint",
            "udint",
            "ulint",
            "real",
            "lreal",
            "byte",
            "word",
            "dword",
            "lword",
            "time",
            "string",
            "iec types",
            "retain",
        ],
    },
    // 7. Simulation & Diagnostics
    HelpTopicMeta {
        id: HelpTopic::SimExecutionAndForces,
        category: HelpCategory::Simulation,
        title_en: "Scan Engine, Warm/Cold Restart, Speed & Forcing",
        title_fr: "Moteur de Scan, Reset Chaud/Froid, Vitesse & Forçage",
        keywords: &[
            "simulation",
            "run",
            "pause",
            "step",
            "warm",
            "cold",
            "restart",
            "online change",
            "speed",
            "forces",
            "force table",
            "unforce",
            "virtual clock",
            "[!]",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::SimAlarmsAndRetain,
        category: HelpCategory::Simulation,
        title_en: "ISA-18.2 Alarms & Retain Snapshots",
        title_fr: "Alarmes ISA-18.2 & Sauvegardes Rémanentes",
        keywords: &[
            "alarms",
            "isa 18.2",
            "isa-18.2",
            "journal",
            "soe",
            "unacknowledged",
            "acknowledged",
            "retain",
            "snapshots",
            "persistence",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::SimTrendPlotter,
        category: HelpCategory::Simulation,
        title_en: "Real-Time Trend Oscilloscope",
        title_fr: "Oscilloscope & Traceur de Tendances Temps Réel",
        keywords: &[
            "trend",
            "plotter",
            "oscilloscope",
            "waveform",
            "sp",
            "pv",
            "out",
            "err",
            "pid",
            "channels",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::SimBreakpointsAndTrace,
        category: HelpCategory::Simulation,
        title_en: "Commissioning Breakpoints & In-Scan Trace",
        title_fr: "Points d'Arrêt & Trace Synchrone In-Scan",
        keywords: &[
            "breakpoint",
            "breakpoints",
            "trace",
            "tracebuffer",
            "in-scan",
            "drain",
            "diagnostics",
            "debug",
            "scan #",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::SimHeadlessScenarios,
        category: HelpCategory::Simulation,
        title_en: "Automated Headless Scenarios (scenarios.toml)",
        title_fr: "Scénarios Automatisés Sans Écran (scenarios.toml)",
        keywords: &[
            "scenarios",
            "scenarios.toml",
            "headless",
            "asserts",
            "in_range",
            "expect",
            "stimulus",
            "ci",
        ],
    },
    // 8. Fieldbus & Communication
    HelpTopicMeta {
        id: HelpTopic::FieldbusTcpIot,
        category: HelpCategory::FieldbusProtocols,
        title_en: "Modbus TCP (5020), OPC UA & MQTT Telemetry",
        title_fr: "Modbus TCP (5020), OPC UA & Télémesure MQTT",
        keywords: &[
            "fieldbus",
            "modbus",
            "modbus tcp",
            "5020",
            "opc ua",
            "mqtt",
            "sparkplug",
            "telemetry",
            "holding registers",
            "coils",
            "address space",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::FieldbusModbusRtu,
        category: HelpCategory::FieldbusProtocols,
        title_en: "Modbus RTU Serial (RS-485 / RS-232)",
        title_fr: "Modbus RTU Série (RS-485 / RS-232)",
        keywords: &[
            "rtu",
            "serial",
            "rs485",
            "rs232",
            "baud rate",
            "crc",
            "parity",
            "t1.5",
            "t3.5",
            "modbus rtu",
            "master",
            "slave",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::FieldbusProfibusDp,
        category: HelpCategory::FieldbusProtocols,
        title_en: "PROFIBUS DP Virtual Master (DP-V0/V1 & GSD)",
        title_fr: "Maître Virtuel PROFIBUS DP (DP-V0/V1 & GSD)",
        keywords: &[
            "profibus",
            "dp",
            "dp-v0",
            "dp-v1",
            "gsd",
            "fdl",
            "fcs",
            "station",
            "126",
            "watchdog",
            "dropout",
            "diagnostics",
            "bus fault",
            "auto-discovery",
            "get_cfg",
            "com",
            "rs485",
            "auto-baud",
        ],
    },
    // 9. Hardware & Embedded HAL
    HelpTopicMeta {
        id: HelpTopic::HardwareRpiGpio,
        category: HelpCategory::HardwareEmbedded,
        title_en: "Raspberry Pi 40-Pin GPIO Header & HAL Drivers",
        title_fr: "GPIO 40 Broches Raspberry Pi & Pilotes HAL",
        keywords: &[
            "gpio",
            "raspberry pi",
            "rpi",
            "hardware",
            "hal",
            "sysfs",
            "mock",
            "40-pin",
            "pinout",
            "levels",
        ],
    },
    // 10. Digital Twin
    HelpTopicMeta {
        id: HelpTopic::DigitalTwinSimulation,
        category: HelpCategory::DigitalTwin,
        title_en: "Digital Twin 2D HMI/SCADA Mimic Canvas",
        title_fr: "Jumeau Numérique 2D — Synoptique IHM/SCADA",
        keywords: &[
            "digital twin",
            "twin",
            "digital_twin.json",
            "hmi",
            "scada",
            "tanks",
            "pumps",
            "valves",
            "pipes",
            "pushbutton",
            "switch",
            "led",
            "blink",
            "starter plant",
        ],
    },
    // 11. Tools, CLI & Studio
    HelpTopicMeta {
        id: HelpTopic::ToolsPlcOpenXml,
        category: HelpCategory::ProjectTools,
        title_en: "PLCopen TC6 XML Export & Import",
        title_fr: "Import & Export PLCopen TC6 XML",
        keywords: &[
            "plcopen",
            "tc6",
            "xml",
            "interoperability",
            "export",
            "import",
            "twincat",
            "codesys",
            "standard",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::StudioWorkspaceAndPanels,
        category: HelpCategory::ProjectTools,
        title_en: "Studio Workspace, Detachable Panels, Themes & Clipboard",
        title_fr: "Espace Studio, Panneaux Détachables, Thèmes & Presse-Papier",
        keywords: &[
            "workspace",
            "detach",
            "dock",
            "panels",
            "theme",
            "dark",
            "light",
            "language",
            "locale",
            "clipboard",
            "copy",
            "paste",
            "explorer",
            "rename",
            "reorder",
            "status bar",
            "profibus",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::CanvasShortcuts,
        category: HelpCategory::ProjectTools,
        title_en: "Studio Navigation & Verified Keyboard Shortcuts",
        title_fr: "Navigation Studio & Raccourcis Clavier Vérifiés",
        keywords: &[
            "shortcuts",
            "hotkeys",
            "keyboard",
            "f1",
            "ctrl+s",
            "ctrl+shift+s",
            "ctrl+o",
            "ctrl+z",
            "ctrl+y",
            "ctrl+c",
            "ctrl+v",
            "pan",
            "zoom",
            "marquee",
            "wiring",
            "escape",
            "esc",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::ToolsCliAndTui,
        category: HelpCategory::ProjectTools,
        title_en: "CLI Subcommands & Terminal UI (ferrite)",
        title_fr: "Sous-Commandes CLI & Interface Terminal (ferrite)",
        keywords: &[
            "cli",
            "tui",
            "ferrite",
            "ratatui",
            "new",
            "save",
            "add-pou",
            "check",
            "sim",
            "gui",
            "export-plcopen",
            "import-plcopen",
        ],
    },
    HelpTopicMeta {
        id: HelpTopic::ToolsInstallerAndPackaging,
        category: HelpCategory::ProjectTools,
        title_en: "Windows Installer & Packaging (FerritePLC-Installer)",
        title_fr: "Installeur Windows & Empaquetage (FerritePLC-Installer)",
        keywords: &[
            "installer",
            "windows",
            "uac",
            "ferriteplc_home",
            "path",
            "shortcut",
            "dry-run",
            "release",
        ],
    },
];

pub fn all_topics() -> &'static [HelpTopicMeta] {
    TOPIC_CATALOG
}

pub fn get_topic_meta(topic: HelpTopic) -> Option<&'static HelpTopicMeta> {
    TOPIC_CATALOG.iter().find(|t| t.id == topic)
}

pub fn filter_topics(query: &str) -> Vec<HelpTopic> {
    let clean = query.trim().to_lowercase();
    if clean.is_empty() {
        return TOPIC_CATALOG.iter().map(|t| t.id).collect();
    }
    TOPIC_CATALOG
        .iter()
        .filter(|t| {
            t.title_en.to_lowercase().contains(&clean)
                || t.title_fr.to_lowercase().contains(&clean)
                || t.keywords.iter().any(|k| k.to_lowercase().contains(&clean))
        })
        .map(|t| t.id)
        .collect()
}

pub fn view_help_window<'a>(
    app: &'a crate::app::FerriteStudioApp,
) -> Element<'a, crate::app::Message> {
    let lang = app.ui_lang;
    let selected = app.help_selected_topic;
    let query = &app.help_search_query;
    let matched_topics = filter_topics(query);

    let title_badge = row![
        container(
            text(crate::icons::icon_book())
                .size(16)
                .shaping(iced::widget::text::Shaping::Advanced)
        )
        .padding([2, 6]),
        column![
            text(lang.tr(
                "FerritePLC — Help & Industrial Reference Manual",
                "FerritePLC — Manuel d'Aide & Référence Industrielle"
            ))
            .size(14)
            .style(text_primary_style),
            text(lang.tr(
                "IEC 61131-3 & IEC 60848 Code-Verified Documentation",
                "Documentation Complète CEI 61131-3 & CEI 60848"
            ))
            .size(11)
            .style(text_muted_style),
        ]
        .spacing(1),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let search_input = container(
        text_input(
            lang.tr(
                "Search symbols, topics, rules (e.g. contact, ton, %mw, cli)...",
                "Rechercher symboles, règles, mots-clés (contact, ton, %mw, cli)...",
            ),
            query,
        )
        .on_input(crate::app::Message::HelpSearchChanged)
        .size(12)
        .padding([6, 10]),
    )
    .width(Length::Fixed(380.0));

    let close_btn = button(
        row![
            text(crate::icons::icon_close())
                .size(12)
                .shaping(iced::widget::text::Shaping::Advanced),
            text(lang.tr("Close", "Fermer")).size(12),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .on_press(crate::app::Message::CloseHelpWindow)
    .style(StudioTheme::ghost_button)
    .padding([5, 12]);

    let top_bar = container(
        row![
            title_badge,
            Space::with_width(Length::Fill),
            search_input,
            Space::with_width(Length::Fixed(12.0)),
            close_btn,
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([8, 16])
    .style(StudioTheme::header_container_style)
    .width(Length::Fill);

    let mut sidebar_col = column![].spacing(10);

    for &category in HelpCategory::all() {
        let category_topics: Vec<_> = TOPIC_CATALOG
            .iter()
            .filter(|t| t.category == category && matched_topics.contains(&t.id))
            .collect();

        if category_topics.is_empty() {
            continue;
        }

        let cat_header = container(
            text(category.title(lang))
                .size(11)
                .color(StudioTheme::ACCENT_CYAN),
        )
        .padding([4, 8]);

        let mut topics_col = column![cat_header].spacing(2);

        for topic_meta in category_topics {
            let is_active = topic_meta.id == selected;
            let topic_title = lang.tr(topic_meta.title_en, topic_meta.title_fr);

            let btn_style = if is_active {
                StudioTheme::primary_button
            } else {
                StudioTheme::ghost_button
            };

            let topic_btn = button(if is_active {
                text(topic_title).size(11.5).color(iced::Color::WHITE)
            } else {
                text(topic_title).size(11.5).style(text_secondary_style)
            })
            .width(Length::Fill)
            .on_press(crate::app::Message::SelectHelpTopic(topic_meta.id))
            .style(btn_style)
            .padding([5, 10]);

            topics_col = topics_col.push(topic_btn);
        }

        sidebar_col = sidebar_col.push(topics_col);
    }

    if matched_topics.is_empty() {
        sidebar_col = sidebar_col.push(
            container(
                column![
                    text(lang.tr(
                        "No matching topics found.",
                        "Aucun sujet correspondant trouvé.",
                    ))
                    .size(12)
                    .style(text_muted_style),
                    text(lang.tr(
                        "Try keywords like 'contact', 'sfc', 'pid', '%mw', 'cli'...",
                        "Essayez des mots-clés comme 'contact', 'sfc', 'pid', '%mw', 'cli'...",
                    ))
                    .size(11)
                    .style(text_muted_style),
                ]
                .spacing(4),
            )
            .padding([16, 8]),
        );
    }

    let sidebar = container(
        scrollable(sidebar_col)
            .height(Length::Fill)
            .width(Length::Fill),
    )
    .width(Length::Fixed(285.0))
    .height(Length::Fill)
    .padding([12, 8])
    .style(StudioTheme::sidebar_container_style);

    let topic_content = render_topic_content(selected, lang);
    let content_pane = container(
        scrollable(topic_content)
            .height(Length::Fill)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(20)
    .style(StudioTheme::canvas_container_style);

    let body = row![sidebar, content_pane]
        .spacing(1)
        .width(Length::Fill)
        .height(Length::Fill);

    column![top_bar, body]
        .spacing(0)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

pub fn render_topic_content<'a, Message: 'a>(
    topic: HelpTopic,
    lang: UiLanguage,
) -> Element<'a, Message> {
    match topic {
        HelpTopic::ArchScanLoop => arch::render_arch_scan_loop(lang),
        HelpTopic::ArchProjectFiles => arch::render_arch_project_files(lang),
        HelpTopic::ArchInterLang => arch::render_arch_inter_lang(lang),
        HelpTopic::LdContacts => languages_ld_sfc::render_ld_contacts(lang),
        HelpTopic::LdCoils => languages_ld_sfc::render_ld_coils(lang),
        HelpTopic::LdBranches => languages_ld_sfc::render_ld_branches(lang),
        HelpTopic::LdCompareMath => languages_ld_sfc::render_ld_compare_math(lang),
        HelpTopic::LdInlineFb => languages_ld_sfc::render_ld_inline_fb(lang),
        HelpTopic::SfcSteps => languages_ld_sfc::render_sfc_steps(lang),
        HelpTopic::SfcActions => languages_ld_sfc::render_sfc_actions(lang),
        HelpTopic::SfcDivergenceConvergence => languages_ld_sfc::render_sfc_div_conv(lang),
        HelpTopic::SfcIntrospection => languages_ld_sfc::render_sfc_introspection(lang),
        HelpTopic::StSyntax => languages_st_fbd::render_st_syntax(lang),
        HelpTopic::StControlFlow => languages_st_fbd::render_st_control_flow(lang),
        HelpTopic::StMathFunctions => languages_st_fbd::render_st_math(lang),
        HelpTopic::StStringBitConvert => languages_st_fbd::render_st_string_bit_convert(lang),
        HelpTopic::FbdStandardBlocks => languages_st_fbd::render_fbd_standard_blocks(lang),
        HelpTopic::FbdPidController => languages_st_fbd::render_fbd_pid(lang),
        HelpTopic::FbdLogicMath => languages_st_fbd::render_fbd_logic_math(lang),
        HelpTopic::FbdCustomComposite => languages_st_fbd::render_fbd_custom_composite(lang),
        HelpTopic::MemDirectAddressing => memory_sim::render_mem_direct(lang),
        HelpTopic::MemTagTable => memory_sim::render_mem_tags(lang),
        HelpTopic::SimExecutionAndForces => memory_sim::render_sim_exec_forces(lang),
        HelpTopic::SimAlarmsAndRetain => memory_sim::render_sim_alarms_retain(lang),
        HelpTopic::SimTrendPlotter => memory_sim::render_sim_trend_plotter(lang),
        HelpTopic::SimBreakpointsAndTrace => memory_sim::render_sim_breakpoints_trace(lang),
        HelpTopic::SimHeadlessScenarios => memory_sim::render_sim_scenarios(lang),
        HelpTopic::FieldbusTcpIot => fieldbus_hw_twin::render_fieldbus_tcp_iot(lang),
        HelpTopic::FieldbusModbusRtu => fieldbus_hw_twin::render_fieldbus_modbus_rtu(lang),
        HelpTopic::FieldbusProfibusDp => fieldbus_hw_twin::render_fieldbus_profibus_dp(lang),
        HelpTopic::HardwareRpiGpio => fieldbus_hw_twin::render_hardware_rpi(lang),
        HelpTopic::DigitalTwinSimulation => fieldbus_hw_twin::render_digital_twin(lang),
        HelpTopic::ToolsPlcOpenXml => tools_cli::render_tools_plcopen_xml(lang),
        HelpTopic::StudioWorkspaceAndPanels => tools_cli::render_studio_workspace(lang),
        HelpTopic::CanvasShortcuts => tools_cli::render_canvas_shortcuts(lang),
        HelpTopic::ToolsCliAndTui => tools_cli::render_tools_cli_tui(lang),
        HelpTopic::ToolsInstallerAndPackaging => tools_cli::render_tools_installer(lang),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn test_help_catalog_completeness() {
        let topics = all_topics();
        assert_eq!(topics.len(), 37);

        let mut seen = HashSet::new();
        for t in topics {
            assert!(
                seen.insert(t.id),
                "duplicate HelpTopic in TOPIC_CATALOG: {:?}",
                t.id
            );
            assert!(!t.title_en.is_empty());
            assert!(!t.title_fr.is_empty());
            assert!(!t.keywords.is_empty());
            assert!(get_topic_meta(t.id).is_some());
        }
    }

    #[test]
    fn test_new_and_updated_topics_searchable() {
        let queries = [
            ("rtu", HelpTopic::FieldbusModbusRtu),
            ("profibus", HelpTopic::FieldbusProfibusDp),
            ("gsd", HelpTopic::FieldbusProfibusDp),
            ("plcopen", HelpTopic::ToolsPlcOpenXml),
            ("compare", HelpTopic::LdCompareMath),
            ("composite", HelpTopic::FbdCustomComposite),
            ("oscilloscope", HelpTopic::SimTrendPlotter),
            ("breakpoint", HelpTopic::SimBreakpointsAndTrace),
            ("trace", HelpTopic::SimBreakpointsAndTrace),
            ("scenarios", HelpTopic::SimHeadlessScenarios),
            ("repeat", HelpTopic::StControlFlow),
            ("concat", HelpTopic::StStringBitConvert),
            ("shl", HelpTopic::StStringBitConvert),
            ("ctud", HelpTopic::FbdStandardBlocks),
            ("blink", HelpTopic::FbdStandardBlocks),
            ("cli", HelpTopic::ToolsCliAndTui),
            ("tui", HelpTopic::ToolsCliAndTui),
            ("installer", HelpTopic::ToolsInstallerAndPackaging),
            ("clipboard", HelpTopic::StudioWorkspaceAndPanels),
            ("detach", HelpTopic::StudioWorkspaceAndPanels),
            ("%ml", HelpTopic::MemDirectAddressing),
            ("fz", HelpTopic::SfcActions),
            ("warm", HelpTopic::SimExecutionAndForces),
        ];

        for (query, expected) in queries {
            let results = filter_topics(query);
            assert!(
                results.contains(&expected),
                "expected query '{query}' to match {expected:?}, got {results:?}"
            );
        }
    }

    #[test]
    fn test_help_filter_topics_by_query() {
        let ld_results = filter_topics("contact");
        assert!(ld_results.contains(&HelpTopic::LdContacts));

        let sfc_results = filter_topics("receptivity");
        assert!(
            sfc_results.contains(&HelpTopic::SfcDivergenceConvergence)
                || sfc_results.contains(&HelpTopic::SfcSteps)
                || sfc_results.contains(&HelpTopic::SfcIntrospection)
        );

        let mem_results = filter_topics("%MW");
        assert!(mem_results.contains(&HelpTopic::MemDirectAddressing));

        let empty_results = filter_topics("xyznonexistentterm123");
        assert!(empty_results.is_empty());
    }

    #[test]
    fn test_all_topics_render_without_panic() {
        let languages = [
            UiLanguage::En,
            UiLanguage::Fr,
            UiLanguage::De,
            UiLanguage::Es,
            UiLanguage::It,
        ];
        for topic_meta in all_topics() {
            for lang in languages {
                let _el: Element<'_, ()> = render_topic_content(topic_meta.id, lang);
            }
        }
    }

    #[test]
    fn test_st_manual_snippets_parse_cleanly() {
        for &(name, src) in languages_st_fbd::ALL_ST_PROGRAM_SNIPPETS {
            if let Err(err) = ferrite_lang_st::StProgram::parse(name, src) {
                panic!("manual ST program snippet '{name}' failed to parse: {err}");
            }
        }

        for &(name, src) in languages_st_fbd::ALL_ST_FUNCTION_SNIPPETS {
            if let Err(err) = ferrite_lang_st::StFunction::parse(src, name) {
                panic!("manual ST function snippet '{name}' failed to parse: {err}");
            }
        }
    }
}
