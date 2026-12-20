//! Categories 8, 9 & 10: Fieldbus, Hardware HAL, and 2D Digital Twin help topics.

use iced::Element;
use iced::widget::column;

use super::widgets::{
    Availability, callout_box, code_snippet, paragraph, section_title, symbol_card, table_card,
    topic_header,
};
use crate::i18n::UiLanguage;
use crate::theme::StudioTheme;

// ---------------------------------------------------------------------------
// 8. Fieldbus & Communication
// ---------------------------------------------------------------------------

pub(super) fn render_fieldbus_tcp_iot<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Modbus TCP, OPC UA & MQTT Telemetry",
                "Modbus TCP, OPC UA & Télémesure MQTT"
            ),
            &[Availability::StudioGui, Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "Modbus TCP is integrated directly in the Studio `Modbus TCP` bottom tab (default bind `127.0.0.1:5020`). OPC UA and MQTT are implemented in `ferrite-fieldbus-iot` (`Rust Library`, not yet wired to a Studio tab).",
            "Modbus TCP est intégré directement dans l'onglet Studio `Modbus TCP` (port `5020` par défaut sur `127.0.0.1`). OPC UA et MQTT sont implémentés dans `ferrite-fieldbus-iot` (`Bibliothèque Rust`, sans onglet GUI pour l'instant)."
        )),
        section_title(lang.tr("Modbus TCP Server (`Studio GUI` & `Rust Library`)", "Serveur Modbus TCP (`Studio GUI` & `Bibliothèque Rust`)")),
        paragraph(lang.tr(
            "Supports FC01, FC02, FC03, FC04, FC05, FC06, FC15, FC16, up to 64 concurrent clients, 60 s idle eviction, strict MBAP frame length checks, and atomic all-or-nothing multi-writes. Use `Test Ping` in the Studio tab to run a live FC02 loopback check.",
            "Supporte FC01, FC02, FC03, FC04, FC05, FC06, FC15, FC16, jusqu'à 64 clients simultanés, expiration 60 s, validation stricte MBAP et écritures multiples tout-ou-rien."
        )),
        table_card(
            &[
                lang.tr("Modbus Range (0-based)", "Plage Modbus (base 0)"),
                lang.tr("Function Codes", "Codes Fonction"),
                lang.tr("FerritePLC Address", "Adresse FerritePLC"),
                lang.tr("Access", "Accès"),
            ],
            &[
                &["00001-01000 (0..999)", "FC01, FC05, FC15", "%QX0.0 .. %QX124.7", lang.tr("Read / Write", "Lecture / Écriture")],
                &["01001-02000 (1000..1999)", "FC01, FC05, FC15", "%MX0.0 .. %MX124.7", lang.tr("Read / Write", "Lecture / Écriture")],
                &["10001-11000 (0..999)", "FC02", "%IX0.0 .. %IX124.7", lang.tr("Read Only", "Lecture Seule")],
                &["30001-30512 (0..511)", "FC04", "%IW0 .. %IW511", lang.tr("Read Only", "Lecture Seule")],
                &["40001-40512 (0..511)", "FC03, FC06, FC16", "%MW0 .. %MW511", lang.tr("Read / Write", "Lecture / Écriture")],
                &["41001-41512 (1000..1511)", "FC03, FC06, FC16", "%QW0 .. %QW511", lang.tr("Read / Write", "Lecture / Écriture")],
            ],
        ),
        section_title(lang.tr("OPC UA & MQTT (`Rust Library` — `ferrite-fieldbus-iot`)", "OPC UA & MQTT (`Bibliothèque Rust`)")),
        symbol_card(
            "OPC UA",
            "OPC UA Binary TCP Server (`opc.tcp://127.0.0.1:4840`)",
            lang.tr("Rust Library (`ferrite_fieldbus_iot::opcua`)", "Bibliothèque Rust (`ferrite_fieldbus_iot::opcua`)"),
            lang.tr(
                "Namespace `urn:ferrite-plc` exposes initial TagTable variables as `ns=2;s=<Tag_Name>` with live Browse, Read, and Write (`OpcUaWriteSink`). Currently supports `SecurityPolicy::None` + Anonymous authentication only (disabling `security_policy_none` is rejected at startup).",
                "L'espace de noms `urn:ferrite-plc` expose les variables initiales sous `ns=2;s=<Tag_Name>` avec Browse/Read/Write (`OpcUaWriteSink`). Supporte uniquement `SecurityPolicy::None` + Anonyme pour le moment.",
            ),
            "NodeId: ns=2;s=Tank_Temp",
        ),
        symbol_card(
            "MQTT",
            "MQTT JSON Telemetry Client (`rumqttc`)",
            lang.tr("Rust Library (`ferrite_fieldbus_iot::mqtt`)", "Bibliothèque Rust (`ferrite_fieldbus_iot::mqtt`)"),
            lang.tr(
                "Publishes retained Birth + Change-of-Value (COV) JSON telemetry at QoS 1 (with optional TLS). Supports Sparkplug B topic conventions (`spBv1.0/{group}/DBIRTH|DDATA/{node}/{device}`) or `ferrite/{group}/{device}/birth|telemetry`. Publish-only (no subscribe/write-back).",
                "Publie des instantanés JSON Birth (retained) et COV en QoS 1 (TLS optionnel), sur topics Sparkplug B (`spBv1.0/...`) ou `ferrite/{group}/{device}/...`. Publication uniquement.",
            ),
            "spBv1.0/PlantA/DDATA/Edge1/PLC1",
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_fieldbus_modbus_rtu<'a, Message: 'a>(
    lang: UiLanguage,
) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Modbus RTU Serial (RS-485 / RS-232)",
                "Modbus RTU Série (RS-485 / RS-232)"
            ),
            &[Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "Implemented in `ferrite-fieldbus-modbus::rtu` (`Rust Library`; not yet wired into a Studio GUI tab or CLI flag). Provides both `RtuMaster` and `RtuSlave` over OS serial ports (`serialport`) using the same 8 FCs and ProcessImage mapping as Modbus TCP.",
            "Implémenté dans `ferrite-fieldbus-modbus::rtu` (`Bibliothèque Rust` ; non câblé dans le Studio GUI ou CLI). Fournit `RtuMaster` et `RtuSlave` sur port série (`serialport`) avec les 8 mêmes codes fonctions."
        )),
        section_title(lang.tr("Serial Config, CRC-16 & Frame Timing", "Configuration Série, CRC-16 & Temporisation")),
        table_card(
            &[
                lang.tr("Parameter", "Paramètre"),
                lang.tr("Implementation Details", "Détails d'Implémentation"),
            ],
            &[
                &[lang.tr("SerialPortConfig", "SerialPortConfig"), lang.tr("Default 19200 baud, 8 data bits, None parity, 1 stop bit, None flow control, 1000 ms timeout (configurable 5-8 bits, None/Odd/Even, 1/2 stop, SW/HW flow).", "Défaut 19200 bauds, 8 bits, sans parité, 1 stop, sans contrôle de flux, timeout 1000 ms (configurable).")],
                &[lang.tr("CRC-16", "CRC-16"), lang.tr("Init 0xFFFF, polynomial 0xA001, little-endian `[crc_lo, crc_hi]` via 256-entry lookup table and bitwise reference.", "Init 0xFFFF, polynôme 0xA001, little-endian `[crc_lo, crc_hi]` par table 256 entrées et référence bit-à-bit.")],
                &[lang.tr("T3.5 & T1.5 Timing", "Silences T3.5 & T1.5"), lang.tr("`t3_5_duration` (min 1.75 ms) is enforced for inter-frame gaps in `RtuMaster` and `RtuSlave`; `t1_5_duration` helper is also provided.", "`t3_5_duration` (min 1.75 ms) gère les silences inter-trames dans `RtuMaster`/`RtuSlave` ; `t1_5_duration` est fourni en utilitaire.")],
                &[lang.tr("Broadcast (Addr 0)", "Diffusion (Adr 0)"), lang.tr("`RtuMaster` returns immediately without waiting for reply; `RtuSlave` updates `ProcessImage` silently.", "`RtuMaster` retourne immédiatement ; `RtuSlave` applique sur `ProcessImage` sans répondre.")],
            ],
        ),
        code_snippet(lang.tr(
            concat!(
                "+-------------+-------------------+----------------+----------------+\n",
                "| Slave Addr  | Function Code     | Data Field     | CRC-16 Check   |\n",
                "|  (1 Byte)   | (FC 01..16, 1 B)  | (0..252 Bytes) | (2 Bytes, L+H) |\n",
                "+-------------+-------------------+----------------+----------------+"
            ),
            concat!(
                "+---------------+---------------------+------------------+------------------+\n",
                "| Adr. Esclave  | Code Fonction       | Données          | Contrôle CRC-16  |\n",
                "|   (1 Octet)   |  (FC 01..16, 1 o)   | (0..252 Octets)  |   (2 o, L+H)     |\n",
                "+---------------+---------------------+------------------+------------------+"
            ),
        )),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_fieldbus_profibus_dp<'a, Message: 'a>(
    lang: UiLanguage,
) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "PROFIBUS DP Virtual Master (DP-V0 Cyclic & DP-V1 Acyclic)",
                "Maître Virtuel PROFIBUS DP (DP-V0 Cyclique & DP-V1 Acyclique)"
            ),
            &[Availability::StudioGui, Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "Implemented in `ferrite-fieldbus-profibus` as a deterministic simulated master + virtual bus with EN 50170 FDL framing, modulo-256 FCS validation, native `.gsd` parsing, and a non-blocking `ProfibusIoBridge` (`try_read`/`try_write`). No vendor PC card SDK or external GSD library is required.",
            "Implémenté dans `ferrite-fieldbus-profibus` comme maître simulé déterministe + bus virtuel avec trames FDL EN 50170, contrôle FCS modulo 256, parseur `.gsd` natif et pont non bloquant `ProfibusIoBridge` (`try_read`/`try_write`)."
        )),
        section_title(lang.tr("Station Lifecycle & Architecture", "Cycle de Vie des Stations & Architecture")),
        table_card(
            &[
                lang.tr("Aspect", "Paramètre"),
                lang.tr("Details", "Détails"),
            ],
            &[
                &[lang.tr("Addressing", "Adressage"), lang.tr("Operational addresses `0..=125`; address `126` is reserved for unaddressed commissioning. Master-slave and duplicate conflicts are rejected.", "Adresses opérationnelles `0..=125` ; `126` réservée à la mise en service. Les conflits d'adresses sont rejetés.")],
                &[lang.tr("Baud & GSD", "Vitesse & GSD"), lang.tr("Supports `9.6 kbps` to `12 Mbps`, validates `Ident_Number`, baud flags, `Max_Diag_Data_Len`, and module-derived input/output byte counts.", "Supporte `9.6 kbps` à `12 Mbps`, valide `Ident_Number`, débits, `Max_Diag_Data_Len` et tailles E/S issues des modules GSD.")],
                &[lang.tr("Lifecycle", "Cycle de Vie"), lang.tr("`Offline -> GsdValidated -> Parameterized (Set_Prm SAP 61) -> Configured (Chk_Cfg SAP 62) -> DataExchange -> Faulted -> Recovering`.", "`Offline -> GsdValidated -> Parameterized (Set_Prm) -> Configured (Chk_Cfg) -> DataExchange -> Faulted -> Recovering`.")],
                &[lang.tr("I/O & Quality Flags", "E/S & Qualité"), lang.tr("Demo maps Station 3 (`%IB16..17 / %QB16..17`) and Station 4 (`%IB18..21 / %QB18..19`), writing bus/slave quality bytes at `%MB100+` and optional `PB_*` tags/ISA-18.2 alarms.", "Démo : Station 3 (`%IB16..17 / %QB16..17`) et Station 4 (`%IB18..21 / %QB18..19`), état bus/esclaves sur `%MB100+` et tags/alarmes `PB_*`.")],
                &[lang.tr("Acyclic DP-V1", "Acyclique DP-V1"), lang.tr("`ReadDiagnostics` (SAP 60, 6-byte header + extended diag) and DP-V1 `ReadParameter`/`WriteParameter` (SAP 51).", "`ReadDiagnostics` (SAP 60) et `ReadParameter`/`WriteParameter` DP-V1 (SAP 51).")],
                &[lang.tr("Auto-Discovery", "Auto-Découverte"), lang.tr("Select `Virtual Demo Bus` or an auto-detected USB-RS485 `COM` port (`8E1` framing), pick `Auto-Baud` (`9.6k–187.5k`) or a fixed rate, click `Scan Bus` (`FDL_Status` Live List -> `Slave_Diag` Ident_Number -> `Get_Cfg` SAP 59 -> GSD match), then `Auto-Connect`. Station `126` is flagged and excluded from cyclic I/O.", "Choisissez `Bus Virtuel Démo` ou un port `COM` USB-RS485 (`8E1`), `Auto-Baud` (`9.6k–187.5k`) ou vitesse fixe, cliquez `Scanner Bus` (`FDL_Status` -> `Slave_Diag` -> `Get_Cfg` SAP 59 -> GSD), puis `Auto-Connexion`.")],
            ],
        ),
        callout_box(
            lang.tr("Studio Fault-Injection & Physical RS-485 Notes", "Injection de Défauts & Notes RS-485"),
            lang.tr(
                "On Virtual Demo Bus, use `Drop`/`Restore` and `FCS Err` to test fault propagation and automatic recovery (`Diag` works in both SIM and LIVE modes). Bare USB-RS485 adapters work best at 9.6–187.5 kbps and require powered Pin 6 (+5V VP) bus termination; dedicated vendor cards (Siemens/Softing/Hilscher) require a vendor SDK implementing `ProfibusTransport`.",
                "Sur le bus virtuel, utilisez `Drop`/`Restore` et `FCS Err` (`Diag` fonctionne en SIM et LIVE). Les adaptateurs USB-RS485 simples conviennent surtout à 9.6–187.5 kbps avec terminaison Pin 6 (+5V VP) alimentée."
            ),
            StudioTheme::ACCENT_CYAN,
        ),
    ]
    .spacing(12)
    .into()
}

// ---------------------------------------------------------------------------
// 9. Hardware & Embedded HAL
// ---------------------------------------------------------------------------

pub(super) fn render_hardware_rpi<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Raspberry Pi 40-Pin GPIO Header & HAL Drivers",
                "Connecteur GPIO 40 Broches Raspberry Pi & Pilotes HAL"
            ),
            &[Availability::StudioGui, Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "FerritePLC's Hardware Abstraction Layer (`ferrite-hal`) maps `%IX` and `%QX` addresses to GPIO pins via `HardwareDriver` (`read_inputs` / `write_outputs`). Enable it in the Studio Bottom Dock `GPIO / HAL` tab.",
            "La couche HAL (`ferrite-hal`) relie `%IX` et `%QX` aux broches GPIO via `HardwareDriver`. Activez-la dans l'onglet `GPIO / HAL` du dock inférieur."
        )),
        section_title(lang.tr("HAL Drivers & Default 6-Pin Mapping", "Pilotes HAL & Brochage par Défaut")),
        table_card(
            &[
                lang.tr("Driver / Pin", "Pilote / Broche"),
                lang.tr("Details", "Détails"),
            ],
            &[
                &["MockGpioDriver", lang.tr("Cross-platform default in Studio (`GpioHalConfig::default()`). Click any mapped Input pin in the 40-pin visualizer to toggle its logic state.", "Pilote par défaut multiplateforme. Cliquez sur une broche d'entrée mappée dans le diagramme pour basculer son état.")],
                &["LinuxSysfsGpioDriver", lang.tr("Linux `/sys/class/gpio` driver with pre-opened file handles (rejects internal `pull != None` configs since sysfs cannot set pull resistors).", "Pilote Linux `/sys/class/gpio` avec descripteurs pré-ouverts (rejette les résistances pull internes non gérées par sysfs).")],
                &["FaultedDriver", lang.tr("Returned if hardware init fails instead of silently falling back to Mock; any HAL error pauses the PLC scan and shows a banner.", "Retourné en cas d'échec matériel pour éviter tout repli silencieux ; met le cycle en pause avec bannière d'erreur.")],
                &["Default Mapping", lang.tr("Inputs: BCM 17 (Pin 11 -> %IX0.0), BCM 27 (Pin 13 -> %IX0.1, active_low), BCM 22 (Pin 15 -> %IX0.2). Outputs: BCM 23/24/25 (Pins 16/18/22 -> %QX0.0..2).", "Entrées : BCM 17/27/22 -> %IX0.0..2. Sorties : BCM 23/24/25 -> %QX0.0..2.")],
            ],
        ),
        section_title(lang.tr("40-Pin Header Pinout", "Schéma du Connecteur 40 Broches")),
        code_snippet(concat!(
            "               3.3V DC (1)  (2)  5V DC\n",
            "    (GPIO 2 / I2C SDA) (3)  (4)  5V DC\n",
            "    (GPIO 3 / I2C SCL) (5)  (6)  Ground\n",
            "              (GPIO 4) (7)  (8)  (GPIO 14 / UART TX)\n",
            "                Ground (9)  (10) (GPIO 15 / UART RX)\n",
            "             (GPIO 17) (11) (12) (GPIO 18 / PWM0)\n",
            "             (GPIO 27) (13) (14) Ground\n",
            "             (GPIO 22) (15) (16) (GPIO 23)\n",
            "               3.3V DC (17) (18) (GPIO 24)\n",
            "   (GPIO 10 / SPI MOSI)(19) (20) Ground\n",
            "   (GPIO 9  / SPI MISO)(21) (22) (GPIO 25)\n",
            "   (GPIO 11 / SPI SCLK)(23) (24) (GPIO 8 / SPI CE0)\n",
            "                Ground (25) (26) (GPIO 7 / SPI CE1)\n",
            "           (ID_SD I2C) (27) (28) (ID_SC I2C)\n",
            "              (GPIO 5) (29) (30) Ground\n",
            "              (GPIO 6) (31) (32) (GPIO 12 / PWM0)\n",
            "             (GPIO 13) (33) (34) Ground\n",
            "             (GPIO 19) (35) (36) (GPIO 16)\n",
            "             (GPIO 26) (37) (38) (GPIO 20)\n",
            "                Ground (39) (40) (GPIO 21)"
        )),
        callout_box(
            lang.tr("Studio Visualizer Color Coding", "Code Couleur du Visualiseur Studio"),
            lang.tr(
                "Pins are colored by role: Amber = 3.3V, Red = 5V, Slate Gray = GND, Cyan = Mapped Input (clickable button in Mock mode), Emerald = Mapped Output, Light Gray = Unmapped GPIO. Live logic levels show `●` (HIGH) or `○` (LOW).",
                "Couleurs par rôle : Ambre = 3.3V, Rouge = 5V, Gris ardoise = GND, Cyan = Entrée mappée (cliquable en Mock), Émeraude = Sortie mappée, Gris clair = GPIO non mappé. L'état logique est indiqué par `●` (HAUT) ou `○` (BAS)."
            ),
            StudioTheme::ACCENT_EMERALD,
        ),
    ]
    .spacing(12)
    .into()
}

// ---------------------------------------------------------------------------
// 10. Digital Twin
// ---------------------------------------------------------------------------

pub(super) fn render_digital_twin<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Digital Twin 2D HMI/SCADA Mimic Canvas",
                "Jumeau Numérique 2D — Synoptique IHM/SCADA"
            ),
            &[Availability::StudioGui],
            lang,
        ),
        paragraph(lang.tr(
            "Open the standalone 2D Digital Twin window (1240x820) from `Panels -> Digital Twin 2D` or the Explorer button. It acts as a live interactive 2D HMI/SCADA mimic synchronized with `SharedIoSnapshot` (`sim/digital_twin.json`): process dynamics (such as tank level or temperature math) are computed by your PLC POUs (e.g. `math_pid.st`).",
            "Ouvrez la fenêtre autonome Jumeau Numérique 2D (1240x820) via `Panneaux -> Digital Twin 2D` ou l'Explorateur. Ce synoptique IHM/SCADA s'anime selon `SharedIoSnapshot` (`sim/digital_twin.json`) : les lois physiques du procédé sont calculées par vos POUs automate (ex. `math_pid.st`)."
        )),
        section_title(lang.tr("All 15 Component Variants", "Les 15 Variantes de Composants")),
        table_card(
            &[
                lang.tr("Kind", "Type"),
                lang.tr("Runtime Visual & HMI Behavior", "Rendu & Comportement IHM"),
            ],
            &[
                &["Tank", lang.tr("Displays percentage fill level (`0..100%` or `80%` if bool active) and `<label> (<pct>%)`.", "Affiche le remplissage (`0..100 %` ou `80 %` sur booléen) et `<label> (<pct>%)`.")],
                &["Actuator (Motor / Pump / Mixer)", lang.tr("Animates spinning radial blades (`ElectricMotor`, `CentrifugalPump`) or oscillating agitator blade (`AgitatorMixer`) when TRUE.", "Anime des pales tournantes (`ElectricMotor`, `CentrifugalPump`) ou oscillantes (`AgitatorMixer`) lorsque VRAI.")],
                &["Valve & Pipe", lang.tr("`Valve` shows open/closed bowtie state; `Pipe` animates flowing dashes when energized.", "`Valve` change d'état ouvert/fermé ; `Pipe` anime des tirets d'écoulement lorsque actif.")],
                &["PushButton / Switch", lang.tr("In `Runtime Mode`, `ReadWrite` PushButtons support `Toggle` (click) or `Momentary` (hold/release) and Switches toggle boolean tags via `rt.force(...)`.", "En `Runtime Mode`, les PushButtons `ReadWrite` gèrent `Toggle` ou `Momentary` et les Switch basculent via `rt.force(...)`.")],
                &["IndicatorLed", lang.tr("Illuminated lamp with outer glow ring when active and optional blinking (`100..2000 ms`).", "Voyant avec halo lumineux à l'état actif et clignotement configurable (`100..2000 ms`).")],
                &["BasicShape (6)", lang.tr("`Line`, `Square`, `Rectangle`, `Circle`, `Triangle`, `RoundedRect` (Note: `RoundedRect` is in the model/renderer, omitted from the 14-button spawn bar).", "`Line`, `Square`, `Rectangle`, `Circle`, `Triangle`, `RoundedRect` (`RoundedRect` est présent dans le modèle mais absent de la barre d'ajout).")],
            ],
        ),
        callout_box(
            lang.tr("Edit Mode vs. Runtime Mode & Inspector", "Mode Édition vs. Mode Runtime & Inspecteur"),
            lang.tr(
                "Switching to `Runtime Mode` starts the PLC simulation; returning to `Edit Mode` releases any held momentary button and pauses the PLC. In Edit Mode: use the 14 spawn buttons or `Starter Plant` preset, toggle `Snap: ON/OFF` (10 px grid / 15° rotation), drag corner resize handles or top rotation handle, right-click for `Parameters...` / `Rotate ±90°` / `Duplicate` / Z-order / `Delete`, and use the 340 px Inspector for tag bindings (`Read-Only`/`Read-Write`), blinking, and HSV/Hex/RGB color picking.",
                "Passer en `Runtime Mode` démarre l'automate ; revenir en `Edit Mode` relâche les boutons fugitifs et met en pause. En Édition : 14 boutons d'ajout, `Starter Plant`, `Snap: ON/OFF` (10 px / 15°), poignées de redimensionnement et rotation, menu clic droit et Inspecteur 340 px (liaison tag, clignotement, sélecteur HSV/Hex/RVB)."
            ),
            StudioTheme::ACCENT_CYAN,
        ),
    ]
    .spacing(12)
    .into()
}
