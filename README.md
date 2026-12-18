# FerritePLC

**FerritePLC** is a deterministic, high-performance Programmable Logic Controller (PLC) runtime, compiler, simulator, and graphical IDE written in Rust (2024 Edition).

It supports four industrial programming paradigms defined by **IEC 61131-3** and **IEC 60848**, with seamless **inter-language communication** over a unified symbol table and shared process image.

> **AI-Assisted Development Notice:** This project is developed with the assistance of AI coding agents (Google Antigravity) paired with human direction, architectural review, and verification loops.

---

## Features & Supported Languages

1. **Ladder Diagram (LD)**
   - Rung-based boolean power-flow logic with series/nested parallel branches and automatic branch dissolution in the Studio editor.
   - Contacts: Normally Open (`NO`), Normally Closed (`NC`), Rising Edge (`P`), Falling Edge (`N`).
   - Coils: Normal (`( )`), Negated (`(/)`), Set/Latch (`(S)`), Reset/Unlatch (`(R)`), Rising Edge (`(P)`), Falling Edge (`(N)`).
   - Inline rung Comparison (`EQ`, `NE`, `GT`, `GE`, `LT`, `LE`), Math/Move (`MOVE`, `ADD`, `SUB`, `MUL`, `DIV`), and runtime `InlineFb` support.
   - Drag-and-drop contact/coil reordering, marquee multi-select, and bottom inspector editing.
2. **Grafcet / Sequential Function Chart (SFC — IEC 60848)**
   - Steps: `Initial`, `Normal`, and `Macro` (with compile-time `macro_sfc` expansion and Studio drill-down breadcrumbs).
   - Directed links with single transitions, OR divergences/convergences, simultaneous AND divergences/convergences, and live topology validation.
   - Step-associated actions with 8 qualifiers (`N`, `S`, `R`, `L`, `D`, `P`, plus force qualifiers `F` and `FZ`).
   - Direct on-canvas editing of step names, actions, qualifiers, and transition receptivities, plus port-drag auto-insertion and `Auto-Sort Layout`.
3. **Structured Text (ST)**
   - High-level imperative PLC language supporting `PROGRAM`/`END_PROGRAM`, bare statement lists, user `FUNCTION`/`END_FUNCTION`, and `VAR`/`VAR_INPUT`/`VAR_OUTPUT`/`VAR_TEMP`.
   - Control flow: `IF/THEN/ELSIF/ELSE/END_IF`, `CASE` (integer labels), `FOR/TO/BY/DO`, `WHILE/DO`, `REPEAT/UNTIL`, `EXIT`, `CONTINUE`, `RETURN`.
   - Arithmetic, bitwise (`AND`/`OR`/`XOR`/`NOT`), comparison, standard FB invocations, and 116 built-in standard functions (16 math, 5 selection, 4 bit-shift/rotate, 9 string, 82 `*_TO_*` conversions).
4. **Function Block Diagram (FBD)**
   - Signal-flow block networks with topological sorting, combinational wire-loop detection, Bezier wiring, and direct on-canvas inline editing.
   - 14 elementary blocks (`AND`, `OR`, `XOR`, `NOT`, `ADD`, `SUB`, `MUL`, `DIV`, `EQ`, `NE`, `GT`, `GE`, `LT`, `LE`) and 19 Standard FBs: Timers (`TON`, `TOF`, `TP`), Oscillator (`BLINK`), Counters (`CTU`, `CTD`, `CTUD`), Edge Triggers (`R_TRIG`, `F_TRIG`), Bistables (`SR`, `RS`), Analog (`HYSTERESIS`, `RAMP_REAL`, `SCALE_LIN`), and 5 Correctors (`P`, `PI`, `PID_PARALLEL`, `PID_SERIES`, `PID_MIXED`).
   - Custom ST Function Blocks authored in the Function Block Library window (`custom_fbd_library.json`).

---

## How FerritePLC Works

### 1. Unified Symbol Table & Shared Process Image
All four PLC languages read from and write to a single deterministic memory space (`ProcessImage` + `TagTable`) during each scan cycle:
- **Inputs (`%I`)**: Discrete and analog inputs (`%IX0.0`, `%IB0`, `%IW0`, `%ID0`, `%IL0`).
- **Outputs (`%Q`)**: Discrete and analog outputs (`%QX0.0`, `%QB0`, `%QW0`, `%QD0`, `%QL0`).
- **Internal Markers (`%M`)**: Shared bit/byte/word/dword/lword memory (`%MX0.0`, `%MW10`, `%ML0`).
- **Symbolic Tags (`TagTable`)**: Strongly typed named variables across all 17 elementary IEC types (`BOOL`, `SINT`, `INT`, `DINT`, `LINT`, `USINT`, `UINT`, `UDINT`, `ULINT`, `REAL`, `LREAL`, `TIME` in ms, `BYTE`, `WORD`, `DWORD`, `LWORD`, `STRING`) optionally mapped to direct `%I`/`%Q`/`%M` addresses.
- **Shared Function Block Instances**: Named instances (`TON`, `CTU`, `PID_MIXED`, etc.) accessible across all POUs.
- **Grafcet Introspection Symbols**: Every Grafcet step `i` automatically exposes `X<i>.state` (`BOOL`, read-only outside the SFC engine) and `X<i>.t` (`TIME` in ms, active elapsed duration) to the global symbol table.

### 2. Inter-Language Execution Contract
Every compiled Program Organization Unit (POU)—whether `.ld.json`, `.sfc.json`, `.st`, or `.fbd.json`—implements the common `ExecutablePou` trait:

```rust
pub trait ExecutablePou {
    fn id(&self) -> PouId;
    fn kind(&self) -> LanguageKind;
    fn execute(&mut self, ctx: &mut ScanContext) -> Result<(), RuntimeError>;
}
```

This allows any language to drive or inspect another within the same deterministic scan:
- **Ladder -> Grafcet**: A Ladder safety rung writes `Permissive_OK`, which a Grafcet transition evaluates in its receptivity (`Permissive_OK AND Sensor_1`).
- **Grafcet -> Structured Text / FBD**: An active Grafcet step `X2` drives a boolean via an `N` action (or executes inline ST once via `P`/`S`/`R`), enabling an ST calculation or FBD timer.
- **FBD -> Ladder**: An FBD comparator block outputs `High_Temp_Alarm`, opening an `NC` contact in a Ladder emergency stop rung.

### 3. Deterministic 4-Phase Scan Cycle
`ferrite-runtime` executes each PLC scan cycle in four atomic phases:
1. **Input Scan**: Advance `scan_count` and `virtual_time_ms`, latch hardware/simulated inputs and active forces into the `ProcessImage` input buffer, and sync non-forced `%I` tag bindings.
2. **Task & POU Execution**: Run scheduled tasks sequentially in ascending priority order (`Continuous`, `Cyclic`, `Event`). Grafcet POUs follow IEC 60848 evolution rules (evaluate receptivities -> simultaneously clear active steps -> simultaneously activate target steps -> evaluate step actions).
3. **Output Scan**: Commit the `ProcessImage` output buffer (with output forces) for HAL GPIO, Modbus TCP, and Digital Twin consumers.
4. **Diagnostics & Watchdog**: Record scan duration (`us`), check per-task and global watchdogs, sample `TraceBuffer`, evaluate ISA-18.2 alarms, and check commissioning breakpoints.

---

## Workspace Architecture

```text
FerritePLC/
├── Cargo.toml                        # Rust 2024 workspace manifest (16 crates)
├── crates/
│   ├── ferrite-core/                 # 17 IEC data types, TagTable, ProcessImage, ScanContext, 19 standard FBs, ISA-18.2 alarms
│   ├── ferrite-ir/                   # Common IR, 116 standard functions, user functions, PouGraph, symbol resolver
│   ├── ferrite-lang-ld/              # Ladder Diagram AST, validator, and compiler
│   ├── ferrite-lang-sfc/             # Grafcet (SFC) AST, IEC 60848 solver, topology validator, 8 action qualifiers
│   ├── ferrite-lang-st/              # Structured Text lexer (`logos`), parser, validator, and compiler
│   ├── ferrite-lang-fbd/             # Function Block Diagram graph, topological sorter, loop detector, composites
│   ├── ferrite-fieldbus-modbus/      # Modbus TCP server/client + Modbus RTU serial master/slave
│   ├── ferrite-fieldbus-profibus/    # Simulated PROFIBUS DP-V0/V1 master, GSD parser, FDL/FCS framing & non-blocking bridge
│   ├── ferrite-fieldbus-iot/         # OPC UA binary TCP server + MQTT JSON telemetry client (`rumqttc`)
│   ├── ferrite-hal/                  # HardwareDriver trait, MockGpioDriver, LinuxSysfsGpioDriver, 40-pin RPi map
│   ├── ferrite-project/              # Project manifest (.fplc), atomic file I/O, PLCopen TC6 XML, scenarios
│   ├── ferrite-runtime/              # Deterministic scan loop, virtual clock, Warm/Cold/Online restart, trace, breakpoints
│   ├── ferrite-twin/                 # 2D Digital Twin data model and atomic workspace persistence
│   ├── ferrite-gui/                  # Native desktop IDE & simulator (`iced 0.13`) with multi-window panels
│   ├── ferrite-cli/                  # CLI (`clap`) & terminal simulator (`ratatui`)
│   └── ferrite-installer/            # Self-contained Windows UAC installer (`FerritePLC-Installer.exe`)
└── examples/                         # Multi-language sample projects (`my_automation_plant`, `complex_batch_plant`)
```

---

## Project On-Disk Format

FerritePLC projects are human-readable, Git-friendly directories managed via a `FerriteProject.fplc` manifest:

```text
my_automation_plant/
├── FerriteProject.fplc        # Main project manifest (TOML): schema_version, scan cycle, watchdog, tasks, POUs
├── symbols/
│   ├── global_tags.toml       # Global variables, %I/%Q/%M mappings, initial values, retain flags, comments
│   └── fb_instances.toml      # Shared Function Block instances (e.g., Mix_Timer: TON, PID_Loop: PID_MIXED)
├── pous/
│   ├── main_safety.ld.json    # Ladder Diagram POU
│   ├── batch_seq.sfc.json     # Grafcet sequence POU
│   ├── math_pid.st            # Structured Text POU (UTF-8 text)
│   └── pump_ctrl.fbd.json     # Function Block Diagram POU
└── sim/
    ├── scenarios.toml         # Automated stimulus/assertion sequences for headless simulation
    └── digital_twin.json      # 2D Digital Twin HMI/SCADA mimic layout
```

---

## Getting Started

### Prerequisites
- Rust toolchain supporting **Rust 2024 Edition** (`cargo`, `rustc`).

### Building Release Binaries
```bash
cargo build --release -p ferrite-gui        # target/release/FerritePLC.exe
cargo build --release -p ferrite-installer  # embeds it: FerritePLC-Installer.exe
```
A bare `cargo build --release` builds all three binaries (`ferrite`, `FerritePLC`,
`FerritePLC-Installer`), but Cargo does not order two independent binaries, so the
installer may be linked before `FerritePLC.exe` exists. Use
`pwsh -File scripts/build-release.ps1` (`-Zip` for a packaged archive) to get a
self-contained installer, or run `cargo build --release` twice.

Both `FerritePLC-Installer.exe` and the installed `FerritePLC.exe` request administrator
rights (UAC). The installer places the application in `C:\Program Files\FerritePLC`,
sets `FERRITEPLC_HOME`, appends that directory to the system `Path`, and creates a
desktop shortcut. See
[`docs/release-workflow.md`](docs/release-workflow.md#windows-installer-artifact).

### Launching the Graphical Studio (`FerritePLC`)
Launch the desktop IDE & live PLC simulator:

```bash
cargo run -p ferrite-gui
# Or open a specific project via CLI (optional locale: en | fr | de | es | it):
cargo run -p ferrite-cli -- gui -p examples/my_automation_plant -l en
```

Inside **FerritePLC Studio**:
- Edit **Ladder**, **Grafcet (SFC)**, **Structured Text (ST)**, and **Function Block Diagram (FBD)** POUs directly on the interactive canvas, and open the **Help & Reference Manual (`F1`)** for full symbol and language docs.
- Detach side panels (**Project Explorer**, **Memory & I/O Rack**, **Bottom Diagnostics Dock**) into independent native OS windows (`Panels` menu or detach icon), and re-dock them anytime.
- Use **2D Digital Twin** (`Panels -> Digital Twin 2D`), **Trend Oscilloscope**, **ISA-18.2 Alarms**, **Modbus TCP** (default `127.0.0.1:5020`), **PROFIBUS DP** (virtual master with GSD & fault injection; see `examples/my_automation_plant/fieldbus/`), **GPIO / HAL**, **Commissioning Breakpoints**, and **In-Scan Trace**.
- Switch between **Dark / Light** themes and **5 UI languages** (`EN`, `FR`, `DE`, `ES`, `IT`).
- Run live continuous scans (`Run`), single-step scans (`Step`), `Warm`/`Cold` restarts, or force tags in real time.

### Using the CLI (`ferrite-cli`)

```bash
# Scaffold a new FerritePLC project
cargo run -p ferrite-cli -- new my_automation_plant

# Add a new POU (ld | sfc | st | fbd)
cargo run -p ferrite-cli -- add-pou pump_logic --lang ld -p my_automation_plant

# Atomically re-save/normalize a project
cargo run -p ferrite-cli -- save -p my_automation_plant

# Validate syntax, cross-language symbols, and combinational loops
cargo run -p ferrite-cli -- check -p examples/my_automation_plant

# Run headless simulation scenarios (supports --format json)
cargo run -p ferrite-cli -- sim --headless -p examples/my_automation_plant

# Run interactive terminal UI (TUI) simulator
cargo run -p ferrite-cli -- sim -p examples/my_automation_plant

# Export or import PLCopen TC6 XML
cargo run -p ferrite-cli -- export-plcopen -p examples/my_automation_plant -o export.xml
cargo run -p ferrite-cli -- import-plcopen -i export.xml -t imported_project
```

### Running Checks & Tests

```bash
cargo check --workspace --all-targets
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

---

## License

This project is licensed under the **MIT OR Apache-2.0** license (see `Cargo.toml`).

```text
MIT License

Copyright (c) 2026 FerritePLC Contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
