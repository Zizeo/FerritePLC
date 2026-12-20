use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use iced::widget::text_editor;
use iced::{Task, Theme, Vector};

use ferrite_core::{
    DirectAddress, IecType, LanguageKind, MemoryArea, ProcessImage, StandardFbKind,
};
use ferrite_fieldbus_modbus::ModbusTcpServer;
use ferrite_fieldbus_profibus::{
    DiscoveryReport, ProfibusBaudRate, ProfibusBusService, ProfibusIoBridge, SerialPortInfo,
    list_available_ports,
};
use ferrite_hal::{GpioHalConfig, HardwareDriver, create_hardware_driver};
use ferrite_ir::ValidationDiagnostic;
use ferrite_lang_fbd::FbdBlockKind;
use ferrite_lang_ld::{CoilKind, ContactKind, LdCompareOp, LdMathOp};
use ferrite_lang_sfc::{ActionQualifier, ConvergenceKind, DivergenceKind, StepKind};
use ferrite_project::{PouSource, Project};
use ferrite_runtime::PlcRuntime;

use crate::canvas_ld::{LdBranchPathSegment, LdDropTarget, LdElementKey};
use crate::digital_twin::{
    AccessMode, ButtonActionMode, ColorEditTarget, DigitalTwinWorkspace, ElementKind,
    SharedIoHandle, SharedIoState, TwinMode,
};
use crate::i18n::UiLanguage;
use crate::trend_plotter::TrendPlotter;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceTab {
    Pou(String),
    SymbolsAndConfig,
    DigitalTwin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveMenu {
    File,
    Plc,
    Panels,
    Options,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveSubmenu {
    Language,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BottomDockTab {
    #[default]
    Diagnostics,
    TrendPlotter,
    Alarms,
    Modbus,
    Profibus,
    Gpio,
    Trace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SimSpeed {
    Slow0_1x,
    #[default]
    Realtime1x,
    Fast2x,
    Fast5x,
    Fast10x,
    Max,
}

impl SimSpeed {
    pub const ALL: [SimSpeed; 6] = [
        SimSpeed::Slow0_1x,
        SimSpeed::Realtime1x,
        SimSpeed::Fast2x,
        SimSpeed::Fast5x,
        SimSpeed::Fast10x,
        SimSpeed::Max,
    ];

    pub fn batch_size(self) -> usize {
        match self {
            Self::Slow0_1x | Self::Realtime1x => 1,
            Self::Fast2x => 2,
            Self::Fast5x => 5,
            Self::Fast10x => 10,
            Self::Max => 50,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Slow0_1x => "0.1x",
            Self::Realtime1x => "1x",
            Self::Fast2x => "2x",
            Self::Fast5x => "5x",
            Self::Fast10x => "10x",
            Self::Max => "Max",
        }
    }
}

impl std::fmt::Display for SimSpeed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UiTheme {
    #[default]
    Dark,
    Light,
}

impl UiTheme {
    pub fn is_dark(self) -> bool {
        matches!(self, UiTheme::Dark)
    }
}

/// Mode / type of commissioning breakpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BreakpointMode {
    #[default]
    ScanCount,
    SymbolTrue,
    Pou,
}

/// Strongly typed Elm Architecture interaction messages.
#[derive(Debug, Clone)]
pub enum Message {
    None,
    // Navigation & Layout
    ToggleActiveMenu(Option<ActiveMenu>),
    MenuHover(ActiveMenu),
    ToggleSubmenu(Option<ActiveSubmenu>),
    SubmenuHover(Option<ActiveSubmenu>),
    SelectTab(WorkspaceTab),
    SelectBottomTab(BottomDockTab),
    ToggleLeftExplorer,
    ToggleRightIo,
    ToggleBottomDock,
    DetachLeftExplorer,
    DetachRightIo,
    DetachBottomDock,
    DockLeftExplorer,
    DockRightIo,
    DockBottomDock,
    WindowCloseRequested(iced::window::Id),
    ConfirmCloseSaveAndExit,
    ConfirmCloseDiscardAndExit,
    ConfirmCloseCancel,
    WindowCreated(iced::window::Id),
    SetLanguage(UiLanguage),
    SetTheme(UiTheme),

    // FBD Library
    OpenFbdLibraryWindow,
    CloseFbdLibraryWindow,
    FbdLibrarySearchChanged(String),
    ToggleCustomFbdBuilder,
    CustomFbdNameChanged(String),
    CustomFbdDescChanged(String),
    CustomFbdInputsChanged(String),
    CustomFbdOutputsChanged(String),
    CustomFbdStCodeChanged(String),
    CustomFbdStAction(iced::widget::text_editor::Action),
    SaveCustomFbdBlock,
    EditCustomFbdBlock(String),
    DeleteCustomFbdBlock(String),
    AddCustomFbdToCanvas(ferrite_lang_fbd::CompositeFbDef),

    // Clipboard
    CopySelection,
    PasteClipboard,
    ClipboardPasted(Option<String>),
    EscapePressed,

    // Help & Manual
    OpenHelpWindow,
    CloseHelpWindow,
    SelectHelpTopic(crate::help_window::HelpTopic),
    HelpSearchChanged(String),

    // Simulation controls
    ToggleRunSim,
    StepSimTick,
    SetSimSpeed(SimSpeed),
    ResetSim,
    ResetSimCold,
    ResetSimWarm,
    UnforceAllTags,
    AddBreakpoint(ferrite_runtime::Breakpoint),
    RemoveBreakpoint(usize),
    ClearAllBreakpoints,
    SetBpMode(BreakpointMode),
    SetBpInputVal(String),
    SetForceAnalogInput(String),
    ForceNumericTag(String, String),
    PlcTickTimer,
    RunScenarios,

    // Project & Files
    SaveProject,
    SavePou(String),
    SaveActivePouOrProject,
    SaveProjectAsDialog,
    OpenProjectFolderDialog,
    OpenProjectManifestDialog,
    ExportPlcopenXmlDialog,
    ImportPlcopenXmlDialog,
    LoadProjectFromPath(std::path::PathBuf),
    CheckProject,
    Undo,
    Redo,
    DeletePressed,
    AddPouClicked,
    NewPouNameChanged(String),
    NewPouLangSelected(LanguageKind),
    MovePouUp(String),
    MovePouDown(String),
    StartRenamePou(String),
    DeletePou(String),
    PouRenameInputChanged(String),
    ConfirmRenamePou,
    CancelRenamePou,
    OpenPouContextMenu(String),
    ClosePouContextMenu,
    PouDragStarted(String),
    PouDragHovered(String),
    PouDragDropped,
    PouDragCancelled,
    ConfirmClearPou(String),
    CancelClearPou,
    ExecuteClearPou(String),

    // Filtering & Tag Force
    PouFilterTextChanged(String),
    IoFilterTextChanged(String),
    IoFilterAreaSelected(Option<MemoryArea>),
    IoFilterSfcSelected,
    ToggleForceBool(String, DirectAddress),
    ForceValInputChanged(String, String),

    // Hardware GPIO & Modbus
    ToggleHalEnabled,
    MockGpioPinToggled(u32),
    ToggleModbusServer,
    ModbusPortChanged(String),
    TestModbusPing,

    // PROFIBUS DP (Virtual Bus)
    ToggleProfibusMaster,
    ProfibusToggleSlaveOnline(u8),
    ProfibusInjectFcsError(u8),
    ProfibusReadDiagnostics(u8),
    ProfibusRefreshPorts,
    ProfibusSelectTarget(ProfibusTarget),
    ProfibusSelectBaud(ProfibusBaudChoice),
    ProfibusStartScan,
    ProfibusAutoConnect,
    ProfibusUiPoll,

    // Alarms
    AcknowledgeAlarm(String),
    AcknowledgeAllAlarms,

    // Trend Plotter
    TrendTogglePause,
    TrendClear,
    TrendToggleChannel(String),
    TrendSetWindow(f64),

    // In-scan Synchronous Trace
    TraceTagsInputChanged(String),
    TraceCapacityInputChanged(String),
    TraceStart,
    TraceStop,
    TraceDrain,
    TraceClear,

    // Symbols & Config
    ScanCycleMsChanged(u64),
    WatchdogUsChanged(u64),
    AddGlobalTag,
    RemoveGlobalTag(usize),
    TagNameChanged(usize, String),
    TagTypeChanged(usize, IecType),
    TagAddressChanged(usize, String),
    TagInitialValueChanged(usize, String),
    TagCommentChanged(usize, String),
    AddFbInstance(StandardFbKind),
    RemoveFbInstance(usize),
    FbNameChanged(usize, String),
    FbKindChanged(usize, StandardFbKind),
    FbGainChanged(usize, f32),
    FbTiChanged(usize, f32),
    FbTdChanged(usize, f32),
    FbPtChanged(usize, u64),
    FbPvChanged(usize, i16),
    CommitSymbolBuffer(String),

    // Structured Text Editor
    StEditorAction(String, text_editor::Action),
    StJumpToLine(String, usize),

    // Ladder Diagram
    LdAddRung(String),
    LdRemoveRung(String, usize),
    LdRungNameChanged(String, usize, String),
    LdRungCommentChanged(String, usize, String),
    LdAddContact(String, usize),
    LdAddContactWithKind(String, usize, ContactKind),
    LdAddCompare(String, usize),
    LdAddMathMove(String, usize),
    LdCompareChanged(
        String,
        usize,
        Vec<LdBranchPathSegment>,
        usize,
        LdCompareOp,
        String,
        String,
    ),
    LdMathMoveChanged(
        String,
        usize,
        Vec<LdBranchPathSegment>,
        usize,
        LdMathOp,
        String,
        String,
        String,
    ),
    LdRemoveContact(String, usize, usize),
    LdContactSymbolChanged(String, usize, Vec<LdBranchPathSegment>, usize, String),
    LdContactKindChanged(String, usize, Vec<LdBranchPathSegment>, usize, ContactKind),
    LdAddCoil(String, usize),
    LdAddCoilWithKind(String, usize, CoilKind),
    LdRemoveCoil(String, usize, usize),
    LdCoilSymbolChanged(String, usize, usize, String),
    LdCoilKindChanged(String, usize, usize, CoilKind),
    LdSelectElement(String, Option<LdElementKey>),
    LdSelectElements(String, Vec<LdElementKey>),
    LdCanvasPanChanged(String, Vector),
    LdCanvasZoomChanged(String, f32, Vector),
    LdRequestDeleteSelected(String),
    LdMoveElements(String, Vec<LdElementKey>, LdDropTarget),
    LdAddParallelBranch(String, usize, Vec<LdBranchPathSegment>, Option<usize>),

    // Sequential Function Chart (SFC / Grafcet)
    SfcAddStep(String),
    SfcRemoveStep(String, usize),
    SfcStepNameChanged(String, usize, String),
    SfcStepKindChanged(String, usize, StepKind),
    SfcEnterMacro(String, String),
    SfcExitMacro(String),
    SfcAddAction(String, usize),
    SfcRemoveAction(String, usize, usize),
    SfcActionQualifierChanged(String, usize, usize, ActionQualifier),
    SfcActionDurationChanged(String, usize, usize, String),
    SfcActionTargetChanged(String, usize, usize, String),
    SfcAddTransition(String),
    SfcRemoveTransition(String, usize),
    SfcTransitionReceptivityChanged(String, usize, String),
    SfcTransitionFromChanged(String, usize, String),
    SfcTransitionToChanged(String, usize, String),
    SfcTransitionConvergenceChanged(String, usize, ConvergenceKind),
    SfcTransitionDivergenceChanged(String, usize, DivergenceKind),
    SfcAddAndDivergence(String),
    SfcAddAndConvergence(String),
    SfcAddOrDivergence(String),
    SfcAddOrConvergence(String),
    SfcSelectElement(String, Option<crate::canvas_sfc::SfcElementKey>),
    SfcSelectElements(String, Vec<crate::canvas_sfc::SfcElementKey>),
    SfcRequestDeleteSelected(String),
    SfcConfirmDeleteSelected,
    SfcCancelDeleteSelected,
    SfcDisconnectStepInput(String, String),
    SfcDisconnectStepOutput(String, String),
    SfcDisconnectTransitionInput(String, String),
    SfcDisconnectTransitionOutput(String, String),
    SfcDisconnectAll(String, crate::canvas_sfc::SfcElementKey),
    SfcMoveElement(String, crate::canvas_sfc::SfcElementKey, (i32, i32)),
    SfcConnectPorts {
        pou_name: String,
        source: crate::canvas_sfc::SfcPortSource,
        target: crate::canvas_sfc::SfcPortTarget,
    },
    SfcConnectSteps {
        pou_name: String,
        from_step: String,
        to_step: String,
    },
    SfcConnectTransitions {
        pou_name: String,
        from_trans: String,
        to_trans: String,
    },
    SfcAutoLayout(String),
    SfcValidate(String),
    ToggleForceTag(String),

    // Function Block Diagram (FBD)
    FbdAddBlock(String, FbdBlockKind, Option<[i32; 2]>),
    FbdRemoveBlock(String, String),
    FbdInputSourceChanged(String, String, String, String),
    FbdOutputTargetChanged(String, String, String, String),
    FbdChangeCorrectorKind(String, usize, StandardFbKind),
    FbdBlockIdChanged(String, String, String),
    FbdBlockSelected(String, Option<String>),
    FbdBlockMoved(String, String, [i32; 2]),
    FbdAddInputPin(String, String),
    FbdRemoveInputPin(String, String, String),
    FbdDisconnectInput(String, String, String),
    FbdDisconnectOutput(String, String, String),
    FbdChangeKind(String, String, FbdBlockKind),
    FbdInlineEditingChanged(bool),
    FbdViewportChanged(String, Vector, f32, iced::Size),

    // Digital Twin
    DigitalTwinToggleElement(u64),
    OpenDigitalTwinWindow,
    CloseDigitalTwinWindow,
    TwinSetMode(TwinMode),
    TwinSaveToProject,
    TwinResetStarter,
    TwinClearAll,
    TwinToggleSnapGrid,
    TwinSpawnElement(ElementKind),
    TwinCanvasMouseDown {
        pos: (f32, f32),
        right_button: bool,
    },
    TwinCanvasMouseMove((f32, f32)),
    TwinCanvasMouseUp,
    TwinContextAction {
        action: String,
        id: u64,
    },
    TwinCloseContextMenu,
    TwinOpenInspector(u64),
    TwinCloseInspector,
    TwinSetLabel(u64, String),
    TwinSetPositionX(u64, String),
    TwinSetPositionY(u64, String),
    TwinSetWidth(u64, String),
    TwinSetHeight(u64, String),
    TwinSetRotation(u64, f32),
    TwinSetButtonMode(u64, ButtonActionMode),
    TwinToggleBinding(u64, bool),
    TwinSetVariable(u64, String),
    TwinSetAccessMode(u64, AccessMode),
    TwinSelectColorTarget(ColorEditTarget),
    TwinPickColorSv(f32, f32),
    TwinPickColorHue(f32),
    TwinSetColorRgb(u8, u8, u8),
    TwinSetColorHex(String),
    TwinToggleBlink(u64, bool),
    TwinSetBlinkTrigger(u64, bool),
    TwinSetBlinkInterval(u64, u64),
    TwinRuntimePress(u64),
    TwinRuntimeRelease(u64),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ProfibusTarget {
    #[default]
    VirtualDemo,
    SerialPort(String),
}

impl std::fmt::Display for ProfibusTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::VirtualDemo => write!(f, "Virtual Demo Bus"),
            Self::SerialPort(name) => write!(f, "{name}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProfibusBaudChoice {
    #[default]
    AutoBaud,
    Fixed(ProfibusBaudRate),
}

impl ProfibusBaudChoice {
    pub const ALL: [ProfibusBaudChoice; 8] = [
        Self::AutoBaud,
        Self::Fixed(ProfibusBaudRate::B9600),
        Self::Fixed(ProfibusBaudRate::B19200),
        Self::Fixed(ProfibusBaudRate::B45450),
        Self::Fixed(ProfibusBaudRate::B93750),
        Self::Fixed(ProfibusBaudRate::B187500),
        Self::Fixed(ProfibusBaudRate::B500000),
        Self::Fixed(ProfibusBaudRate::B1500000),
    ];
}

impl std::fmt::Display for ProfibusBaudChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AutoBaud => write!(f, "Auto-Baud"),
            Self::Fixed(b) => write!(f, "{}", b.label()),
        }
    }
}

pub(crate) const MAX_HISTORY: usize = 100;
pub(crate) const HISTORY_COALESCE: Duration = Duration::from_millis(800);

pub struct FerriteStudioApp {
    pub project: Project,
    pub saved_pous: HashMap<String, PouSource>,
    pub saved_manifest: ferrite_project::ProjectManifest,
    pub saved_global_tags: ferrite_project::GlobalTagsFile,
    pub saved_fb_instances: ferrite_project::FbInstancesFile,
    pub digital_twin_load_failed: bool,
    pub runtime: Option<PlcRuntime>,
    pub diagnostics: Vec<ValidationDiagnostic>,
    pub active_tab: WorkspaceTab,
    pub sim_running: bool,
    pub sim_speed: SimSpeed,
    pub bp_mode: BreakpointMode,
    pub bp_input_val: String,
    pub force_analog_input: String,
    pub modified: bool,
    pub last_tick: Instant,
    pub status_banner: String,
    pub scenario_logs: Vec<String>,
    pub new_pou_name: String,
    pub new_pou_lang: LanguageKind,
    pub open_path_input: String,
    pub ui_lang: UiLanguage,
    pub ui_theme: UiTheme,
    pub show_left_explorer: bool,
    pub show_right_io: bool,
    pub show_bottom_dock: bool,
    pub detach_left_explorer: bool,
    pub detach_right_io: bool,
    pub detach_bottom_dock: bool,
    pub main_window_id: Option<iced::window::Id>,
    pub detached_left_id: Option<iced::window::Id>,
    pub detached_right_id: Option<iced::window::Id>,
    pub detached_bottom_id: Option<iced::window::Id>,
    pub fbd_library_window_id: Option<iced::window::Id>,
    pub fbd_library_search_query: String,
    pub custom_fbd_builder_open: bool,
    pub custom_fbd_name_input: String,
    pub custom_fbd_desc_input: String,
    pub custom_fbd_inputs_input: String,
    pub custom_fbd_outputs_input: String,
    pub custom_fbd_st_code_input: String,
    pub custom_fbd_st_content: iced::widget::text_editor::Content,
    pub custom_fbd_validation_error: Option<String>,
    pub custom_fbd_editing_name: Option<String>,
    pub global_custom_fbs: Vec<ferrite_lang_fbd::CompositeFbDef>,
    pub fbd_selected_block: Option<String>,
    pub fbd_inline_editing: bool,
    pub fbd_viewport: HashMap<String, (Vector, f32, iced::Size)>,
    pub help_window_id: Option<iced::window::Id>,
    pub digital_twin_window_id: Option<iced::window::Id>,
    pub twin_elapsed_ms: u64,
    pub help_selected_topic: crate::help_window::HelpTopic,
    pub help_search_query: String,
    pub show_close_confirm_modal: bool,
    pub allowed_to_close: bool,
    pub undo_stack: Vec<Project>,
    pub redo_stack: Vec<Project>,
    pub(crate) last_committed_project: Project,
    pub(crate) last_edit_time: Option<Instant>,
    pub(crate) st_coalesced_pou: Option<String>,
    pub modbus_server: Option<ModbusTcpServer>,
    pub modbus_port: u16,
    pub modbus_port_input: String,
    pub modbus_shared_pi: Arc<RwLock<ProcessImage>>,
    pub modbus_last_synced_pi: ProcessImage,
    pub modbus_last_test_result: Option<String>,
    pub profibus_service: Option<ProfibusBusService>,
    pub profibus_bridge: Option<ProfibusIoBridge>,
    pub profibus_last_log: Option<String>,
    pub profibus_ports: Vec<SerialPortInfo>,
    pub profibus_target: ProfibusTarget,
    pub profibus_baud_choice: ProfibusBaudChoice,
    pub profibus_scanning: bool,
    pub profibus_scan_rx: Option<std::sync::mpsc::Receiver<Result<DiscoveryReport, String>>>,
    pub profibus_discovery_report: Option<DiscoveryReport>,
    pub trend_plotter: TrendPlotter,
    pub bottom_dock_tab: BottomDockTab,
    pub trace_tags_input: String,
    pub trace_capacity_input: String,
    pub trace_active: bool,
    pub trace_drained_samples: Vec<ferrite_runtime::TraceSample>,
    pub hal_config: GpioHalConfig,
    pub hal_driver: Box<dyn HardwareDriver>,
    pub hal_enabled: bool,
    pub show_digital_twin_window: bool,
    pub shared_io: SharedIoHandle,
    pub digital_twin_workspace: DigitalTwinWorkspace,
    pub io_filter_text: String,
    pub io_filter_area: Option<MemoryArea>,
    pub io_filter_sfc: bool,
    pub pou_filter_text: String,
    pub renaming_pou: Option<(String, String)>,
    pub pou_context_menu: Option<String>,
    pub dragging_pou: Option<String>,
    pub drag_hover_pou: Option<String>,
    pub st_contents: HashMap<String, text_editor::Content>,
    pub confirm_clear_modal: Option<String>,
    pub sfc_selected: Option<(String, crate::canvas_sfc::SfcElementKey)>,
    pub sfc_selected_elements: Vec<crate::canvas_sfc::SfcElementKey>,
    pub sfc_drill_down_path: HashMap<String, Vec<String>>,
    pub sfc_delete_modal: Option<(String, Vec<crate::canvas_sfc::SfcElementKey>)>,
    pub ld_selected: Option<(String, LdElementKey)>,
    pub ld_selected_elements: Vec<LdElementKey>,
    pub ld_canvas_pan: HashMap<String, Vector>,
    pub ld_canvas_zoom: HashMap<String, f32>,
    pub active_menu: Option<ActiveMenu>,
    pub active_submenu: Option<ActiveSubmenu>,
}

pub fn handle_keyboard_shortcut(
    key: &iced::keyboard::Key,
    modifiers: iced::keyboard::Modifiers,
) -> Option<Message> {
    if modifiers.command() {
        match key {
            iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("s") => {
                if modifiers.shift() {
                    Some(Message::SaveProject)
                } else {
                    Some(Message::SaveActivePouOrProject)
                }
            }
            iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("o") => {
                Some(Message::OpenProjectFolderDialog)
            }
            iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("z") => {
                if modifiers.shift() {
                    Some(Message::Redo)
                } else {
                    Some(Message::Undo)
                }
            }
            iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("y") => Some(Message::Redo),
            iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("c") => {
                Some(Message::CopySelection)
            }
            iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("v") => {
                Some(Message::PasteClipboard)
            }
            _ => None,
        }
    } else {
        match key {
            iced::keyboard::Key::Named(iced::keyboard::key::Named::F1) => {
                Some(Message::OpenHelpWindow)
            }
            iced::keyboard::Key::Named(iced::keyboard::key::Named::Delete) => {
                Some(Message::DeletePressed)
            }
            iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape) => {
                Some(Message::EscapePressed)
            }
            _ => None,
        }
    }
}

pub fn handle_key_event(event: iced::keyboard::Event) -> Option<Message> {
    if let iced::keyboard::Event::KeyPressed { key, modifiers, .. } = event {
        handle_keyboard_shortcut(&key, modifiers)
    } else {
        None
    }
}

impl FerriteStudioApp {
    pub fn new(initial_project: Project) -> Self {
        Self::with_language(
            initial_project,
            crate::settings::load_saved_language_or_os(),
        )
    }

    pub fn with_language(mut initial_project: Project, ui_lang: UiLanguage) -> Self {
        crate::init_system_and_emoji_fonts();
        for pou_src in initial_project.pous.values_mut() {
            if let PouSource::Sfc(sfc) = pou_src
                && (sfc.steps.iter().any(|s| s.grid_pos.is_none())
                    || sfc.transitions.iter().any(|t| t.grid_pos.is_none()))
            {
                sfc.assign_default_grid_positions();
            }
        }

        let first_pou = initial_project
            .manifest
            .pous
            .first()
            .map(|p| WorkspaceTab::Pou(p.name.clone()))
            .unwrap_or(WorkspaceTab::SymbolsAndConfig);

        let diagnostics = initial_project.check().unwrap_or_default();
        let runtime = PlcRuntime::from_project(&initial_project).ok();
        let open_path_input = initial_project.root_dir.display().to_string();

        let initial_pi = runtime
            .as_ref()
            .map(|rt| rt.process_image.clone())
            .unwrap_or_default();
        let modbus_last_synced_pi = initial_pi.clone();
        let modbus_shared_pi = Arc::new(RwLock::new(initial_pi));

        let hal_config = GpioHalConfig::default();
        let hal_driver = create_hardware_driver(hal_config.clone());

        let mut initial_shared_io = SharedIoState::new();
        if let Some(ref rt) = runtime {
            for tag in rt.tags.tags() {
                let val = if let Some(addr) = tag.address {
                    rt.process_image
                        .read(addr, tag.data_type)
                        .unwrap_or_else(|_| tag.current_value().clone())
                } else {
                    tag.current_value().clone()
                };
                initial_shared_io.values.insert(tag.name.clone(), val);
                initial_shared_io
                    .types
                    .insert(tag.name.clone(), tag.data_type);
            }
        }
        let shared_io = Arc::new(RwLock::new(initial_shared_io));
        let (digital_twin_workspace, digital_twin_load_failed, twin_err_msg) =
            match DigitalTwinWorkspace::load(&initial_project.root_dir) {
                Ok(ws) => (ws, false, None),
                Err(e) => (
                    DigitalTwinWorkspace::with_starter_plant(),
                    true,
                    Some(format!("Failed to load digital twin: {e}")),
                ),
            };

        // Initialize ST editor contents from project
        let mut st_contents = HashMap::new();
        for pou_meta in &initial_project.manifest.pous {
            if pou_meta.language == LanguageKind::St
                && let Some(PouSource::St(st_prog)) = initial_project.pous.get(&pou_meta.name)
            {
                st_contents.insert(
                    pou_meta.name.clone(),
                    text_editor::Content::with_text(&st_prog.source),
                );
            }
        }

        let status_banner = twin_err_msg.unwrap_or_else(|| {
            ui_lang
                .tr(
                    "Ready — Compiled all POUs into unified ProcessImage & TagTable.",
                    "Prêt — Tous les POU sont compilés dans la mémoire image et la table des symboles.",
                )
                .to_string()
        });

        let saved_pous = initial_project.pous.clone();
        let saved_manifest = initial_project.manifest.clone();
        let saved_global_tags = initial_project.global_tags.clone();
        let saved_fb_instances = initial_project.fb_instances.clone();
        Self {
            last_committed_project: initial_project.clone(),
            project: initial_project,
            saved_pous,
            saved_manifest,
            saved_global_tags,
            saved_fb_instances,
            digital_twin_load_failed,
            runtime,
            diagnostics,
            active_tab: first_pou,
            sim_running: false,
            sim_speed: SimSpeed::Realtime1x,
            bp_mode: BreakpointMode::ScanCount,
            bp_input_val: String::new(),
            force_analog_input: String::new(),
            modified: false,
            last_tick: Instant::now(),
            status_banner,
            scenario_logs: Vec::new(),
            new_pou_name: String::new(),
            new_pou_lang: LanguageKind::Ld,
            open_path_input,
            ui_lang,
            ui_theme: crate::settings::load_saved_theme_or_default(),
            show_left_explorer: true,
            show_right_io: true,
            show_bottom_dock: true,
            active_menu: None,
            active_submenu: None,
            detach_left_explorer: false,
            detach_right_io: false,
            detach_bottom_dock: false,
            main_window_id: None,
            detached_left_id: None,
            detached_right_id: None,
            detached_bottom_id: None,
            fbd_library_window_id: None,
            fbd_library_search_query: String::new(),
            custom_fbd_builder_open: false,
            custom_fbd_name_input: String::new(),
            custom_fbd_desc_input: String::new(),
            custom_fbd_inputs_input: "IN1, IN2".to_string(),
            custom_fbd_outputs_input: "OUT".to_string(),
            custom_fbd_st_code_input: "// Structured Text Logic\nOUT := IN1 AND IN2;".to_string(),
            custom_fbd_st_content: iced::widget::text_editor::Content::with_text(
                "// Structured Text Logic\nOUT := IN1 AND IN2;",
            ),
            custom_fbd_validation_error: None,
            custom_fbd_editing_name: None,
            global_custom_fbs: crate::custom_fbd_library::load_global_library().blocks,
            fbd_selected_block: None,
            fbd_inline_editing: false,
            fbd_viewport: HashMap::new(),
            help_window_id: None,
            digital_twin_window_id: None,
            twin_elapsed_ms: 0,
            help_selected_topic: crate::help_window::HelpTopic::ArchScanLoop,
            help_search_query: String::new(),
            show_close_confirm_modal: false,
            allowed_to_close: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            last_edit_time: None,
            st_coalesced_pou: None,
            modbus_server: None,
            modbus_port: 5020,
            modbus_port_input: "5020".to_string(),
            modbus_shared_pi,
            modbus_last_synced_pi,
            modbus_last_test_result: None,
            profibus_service: None,
            profibus_bridge: None,
            profibus_last_log: None,
            profibus_ports: list_available_ports(),
            profibus_target: ProfibusTarget::VirtualDemo,
            profibus_baud_choice: ProfibusBaudChoice::AutoBaud,
            profibus_scanning: false,
            profibus_scan_rx: None,
            profibus_discovery_report: None,
            trend_plotter: TrendPlotter::default(),
            bottom_dock_tab: BottomDockTab::Diagnostics,
            trace_tags_input: String::new(),
            trace_capacity_input: "100".to_string(),
            trace_active: false,
            trace_drained_samples: Vec::new(),
            hal_config,
            hal_driver,
            hal_enabled: false,
            show_digital_twin_window: false,
            shared_io,
            digital_twin_workspace,
            io_filter_text: String::new(),
            io_filter_area: None,
            io_filter_sfc: false,
            pou_filter_text: String::new(),
            renaming_pou: None,
            pou_context_menu: None,
            dragging_pou: None,
            drag_hover_pou: None,
            st_contents,
            confirm_clear_modal: None,
            sfc_selected: None,
            sfc_selected_elements: Vec::new(),
            sfc_drill_down_path: HashMap::new(),
            sfc_delete_modal: None,
            ld_selected: None,
            ld_selected_elements: Vec::new(),
            ld_canvas_pan: HashMap::new(),
            ld_canvas_zoom: HashMap::new(),
        }
    }

    /// Parses the currently input breakpoint string according to the active `bp_mode`.
    pub fn title(&self, window_id: iced::window::Id) -> String {
        if Some(window_id) == self.detached_left_id {
            return self
                .ui_lang
                .tr(
                    "FerritePLC — Project Explorer",
                    "FerritePLC — Explorateur de Projet",
                )
                .to_string();
        }
        if Some(window_id) == self.detached_right_id {
            return self
                .ui_lang
                .tr(
                    "FerritePLC — Virtual I/O Rack & Watch Table",
                    "FerritePLC — Baie E/S Virtuelle & Forçage",
                )
                .to_string();
        }
        if Some(window_id) == self.detached_bottom_id {
            return self
                .ui_lang
                .tr(
                    "FerritePLC — Diagnostics & Telemetry Dock",
                    "FerritePLC — Panneau Diagnostics & Télémétrie",
                )
                .to_string();
        }
        if Some(window_id) == self.fbd_library_window_id {
            return self
                .ui_lang
                .tr(
                    "FerritePLC — Function Block Library",
                    "FerritePLC — Bibliothèque de Blocs Fonctionnels",
                )
                .to_string();
        }
        if Some(window_id) == self.help_window_id {
            return self
                .ui_lang
                .tr(
                    "FerritePLC — Help & Industrial Reference Manual",
                    "FerritePLC — Manuel d'Aide & Référence Industrielle",
                )
                .to_string();
        }
        if Some(window_id) == self.digital_twin_window_id {
            let mode_str = match self.digital_twin_workspace.mode {
                TwinMode::Edit => self.ui_lang.tr("EDIT MODE", "MODE ÉDITION"),
                TwinMode::Runtime => self.ui_lang.tr("RUNTIME MODE", "MODE EXÉCUTION"),
            };
            return format!(
                "FerritePLC — {} [{}]",
                self.ui_lang.tr("2D Digital Twin", "Jumeau Numérique 2D"),
                mode_str
            );
        }
        if self.modified {
            format!("FerritePLC Studio — {} *", self.project.manifest.name)
        } else {
            format!("FerritePLC Studio — {}", self.project.manifest.name)
        }
    }

    pub fn theme(&self, _window_id: iced::window::Id) -> Theme {
        match self.ui_theme {
            UiTheme::Dark => Theme::Dark,
            UiTheme::Light => Theme::Light,
        }
    }

    pub fn subscription(&self) -> iced::Subscription<Message> {
        let close_sub = iced::window::close_requests().map(Message::WindowCloseRequested);
        let tick_sub = if self.sim_running {
            let scan_ms = self.project.manifest.scan_cycle_ms;
            let period = match self.sim_speed {
                SimSpeed::Slow0_1x => Duration::from_millis((scan_ms * 10).max(50)),
                SimSpeed::Realtime1x | SimSpeed::Fast2x | SimSpeed::Fast5x | SimSpeed::Fast10x => {
                    Duration::from_millis(scan_ms.max(5))
                }
                SimSpeed::Max => Duration::from_millis(10),
            };
            iced::time::every(period).map(|_| Message::PlcTickTimer)
        } else {
            iced::Subscription::none()
        };
        let key_sub = iced::keyboard::on_key_press(|key, modifiers| {
            handle_keyboard_shortcut(&key, modifiers)
        });
        let pb_sub = if self.profibus_scan_rx.is_some() || self.profibus_service.is_some() {
            iced::time::every(Duration::from_millis(80)).map(|_| Message::ProfibusUiPoll)
        } else {
            iced::Subscription::none()
        };
        iced::Subscription::batch([close_sub, tick_sub, key_sub, pb_sub])
    }


    pub fn update(&mut self, message: Message) -> Task<Message> {
        match &message {
            Message::SaveProject
            | Message::SavePou(_)
            | Message::SaveActivePouOrProject
            | Message::SaveProjectAsDialog
            | Message::OpenProjectFolderDialog
            | Message::OpenProjectManifestDialog
            | Message::ExportPlcopenXmlDialog
            | Message::ImportPlcopenXmlDialog
            | Message::CheckProject
            | Message::RunScenarios
            | Message::ToggleRunSim
            | Message::StepSimTick
            | Message::ResetSim
            | Message::ResetSimWarm
            | Message::ResetSimCold
            | Message::ToggleLeftExplorer
            | Message::ToggleRightIo
            | Message::ToggleBottomDock
            | Message::DockLeftExplorer
            | Message::DetachLeftExplorer
            | Message::DockRightIo
            | Message::DetachRightIo
            | Message::DockBottomDock
            | Message::DetachBottomDock
            | Message::SetLanguage(_)
            | Message::SetTheme(_)
            | Message::OpenHelpWindow
            | Message::CloseHelpWindow
            | Message::OpenDigitalTwinWindow
            | Message::CloseDigitalTwinWindow
            | Message::OpenFbdLibraryWindow
            | Message::CloseFbdLibraryWindow
            | Message::SelectTab(_) => {
                self.active_menu = None;

                self.pou_context_menu = None;
                self.active_submenu = None;
            }
            _ => {}
        }

        match self.try_update_project(message) {
            std::ops::ControlFlow::Break(task) => task,
            std::ops::ControlFlow::Continue(msg) => match self.try_update_sim(msg) {
                std::ops::ControlFlow::Break(task) => task,
                std::ops::ControlFlow::Continue(msg) => self.update_editors(msg),
            },
        }
    }

    pub fn handle_key_event(event: iced::keyboard::Event) -> Option<Message> {
        handle_key_event(event)
    }

    #[cfg(test)]
    pub fn new_test_app() -> Self {
        static TEST_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let seq = TEST_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let temp_dir = std::env::temp_dir().join(format!(
            "ferrite_test_help_{}_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos(),
            seq
        ));
        let proj = crate::resolve_or_scaffold_project(Some(&temp_dir))
            .unwrap_or_else(|_| panic!("Failed to scaffold test project"));
        Self::new(proj)
    }

}

pub use crate::app_views::menu_dropdown_x_offset;

#[cfg(test)]
mod fbd_editing_tests {
    use super::*;
    use ferrite_lang_fbd::{FbdBlock, FbdInputSource};

    fn val(expr: &str) -> FbdInputSource {
        FbdInputSource::Value {
            expr: expr.to_string(),
        }
    }

    /// Builds a test app with a fresh FBD POU containing no blocks yet.
    fn fbd_edit_app() -> Result<(FerriteStudioApp, String), Box<dyn std::error::Error>> {
        let mut app = FerriteStudioApp::new_test_app();
        let pou = "fbd_edit_tests".to_string();
        app.project.add_pou(&pou, LanguageKind::Fbd)?;
        Ok((app, pou))
    }

    fn push_block(
        fbd: &mut ferrite_lang_fbd::FbdProgram,
        id: &str,
        kind: FbdBlockKind,
        inputs: HashMap<String, FbdInputSource>,
    ) {
        fbd.blocks.push(FbdBlock {
            id: id.to_string(),
            kind,
            inputs,
            outputs: HashMap::new(),
            grid_pos: None,
        });
    }

    #[test]
    fn test_fbd_duplicate_block_id_is_refused() -> Result<(), Box<dyn std::error::Error>> {
        let (mut app, pou) = fbd_edit_app()?;
        {
            let Some(PouSource::Fbd(fbd)) = app.project.pous.get_mut(&pou) else {
                panic!("Expected FBD POU");
            };
            let mut ins = HashMap::new();
            ins.insert("IN1".to_string(), val("TRUE"));
            ins.insert("IN2".to_string(), val("TRUE"));
            push_block(fbd, "B1", FbdBlockKind::And, ins.clone());
            push_block(fbd, "B2", FbdBlockKind::And, ins);
        }

        // Renaming B1 onto B2's existing id must be a no-op.
        let _ = app.update(Message::FbdBlockIdChanged(
            pou.clone(),
            "B1".to_string(),
            "B2".to_string(),
        ));

        let Some(PouSource::Fbd(fbd)) = app.project.pous.get(&pou) else {
            panic!("Expected FBD POU");
        };
        let ids: Vec<&str> = fbd.blocks.iter().map(|b| b.id.as_str()).collect();
        assert_eq!(ids, vec!["B1", "B2"], "both block ids must be unchanged");
        Ok(())
    }

    #[test]
    fn test_fbd_remove_input_pin_rewrites_inbound_links() -> Result<(), Box<dyn std::error::Error>>
    {
        let (mut app, pou) = fbd_edit_app()?;
        {
            let Some(PouSource::Fbd(fbd)) = app.project.pous.get_mut(&pou) else {
                panic!("Expected FBD POU");
            };
            let mut ins_a: HashMap<String, FbdInputSource> = HashMap::new();
            for pin in ["IN1", "IN2", "IN3"] {
                ins_a.insert(pin.to_string(), val("TRUE"));
            }
            push_block(fbd, "A", FbdBlockKind::And, ins_a);

            let mut ins_c: HashMap<String, FbdInputSource> = HashMap::new();
            ins_c.insert("IN1".to_string(), val("TRUE"));
            ins_c.insert(
                "IN2".to_string(),
                FbdInputSource::Link {
                    from_block: "A".to_string(),
                    from_pin: "IN3".to_string(),
                },
            );
            push_block(fbd, "C", FbdBlockKind::And, ins_c);
        }

        let _ = app.update(Message::FbdRemoveInputPin(
            pou.clone(),
            "A".to_string(),
            "IN3".to_string(),
        ));

        let Some(PouSource::Fbd(fbd)) = app.project.pous.get(&pou) else {
            panic!("Expected FBD POU");
        };
        let Some(a) = fbd.blocks.iter().find(|b| b.id == "A") else {
            panic!("Expected block A");
        };
        assert!(!a.inputs.contains_key("IN3"), "IN3 must be removed from A");

        let Some(c) = fbd.blocks.iter().find(|b| b.id == "C") else {
            panic!("Expected block C");
        };
        assert_eq!(
            c.inputs["IN2"],
            FbdInputSource::Value {
                expr: "0".to_string()
            },
            "inbound link pointing at the removed pin must be rewritten to Value 0"
        );

        let tags = ferrite_core::TagTable::new();
        assert!(fbd.compile(&tags).is_ok(), "program must still compile");
        Ok(())
    }

    #[test]
    fn test_fbd_input_edit_recompiles_with_running_runtime()
    -> Result<(), Box<dyn std::error::Error>> {
        let (mut app, pou) = fbd_edit_app()?;
        {
            let Some(PouSource::Fbd(fbd)) = app.project.pous.get_mut(&pou) else {
                panic!("Expected FBD POU");
            };
            let mut ins = HashMap::new();
            ins.insert("IN1".to_string(), val("TRUE"));
            ins.insert("IN2".to_string(), val("TRUE"));
            push_block(fbd, "A", FbdBlockKind::And, ins);
        }

        // Start the runtime so the edit goes through the online recompile path.
        app.runtime = Some(PlcRuntime::from_project(&app.project)?);

        let _ = app.update(Message::FbdInputSourceChanged(
            pou.clone(),
            "A".to_string(),
            "IN1".to_string(),
            "FALSE".to_string(),
        ));

        let Some(PouSource::Fbd(fbd)) = app.project.pous.get(&pou) else {
            panic!("Expected FBD POU");
        };
        assert_eq!(fbd.blocks[0].inputs["IN1"], val("FALSE"));

        assert!(app.runtime.is_some(), "runtime must stay installed");
        assert!(
            !app.status_banner.contains("Compilation error"),
            "fresh compiled program must install cleanly, banner: {}",
            app.status_banner
        );
        Ok(())
    }

    #[test]
    fn test_fbd_kind_change_preserves_variadic_pins() -> Result<(), Box<dyn std::error::Error>> {
        let (mut app, pou) = fbd_edit_app()?;
        {
            let Some(PouSource::Fbd(fbd)) = app.project.pous.get_mut(&pou) else {
                panic!("Expected FBD POU");
            };
            let mut ins = HashMap::new();
            ins.insert("IN1".to_string(), val("TRUE"));
            ins.insert("IN2".to_string(), val("FALSE"));
            ins.insert("IN3".to_string(), val("TRUE"));
            push_block(fbd, "A", FbdBlockKind::And, ins);
        }

        let _ = app.update(Message::FbdChangeKind(
            pou.clone(),
            "A".to_string(),
            FbdBlockKind::Or,
        ));

        let Some(PouSource::Fbd(fbd)) = app.project.pous.get(&pou) else {
            panic!("Expected FBD POU");
        };
        let Some(blk) = fbd.blocks.iter().find(|b| b.id == "A") else {
            panic!("Expected block A");
        };
        assert_eq!(blk.kind, FbdBlockKind::Or);
        assert_eq!(blk.inputs.len(), 3);
        assert_eq!(blk.inputs["IN2"], val("FALSE"));
        assert_eq!(blk.inputs["IN3"], val("TRUE"));
        Ok(())
    }

    #[test]
    fn test_fbd_kind_change_to_ton_registers_instance_and_renames()
    -> Result<(), Box<dyn std::error::Error>> {
        let (mut app, pou) = fbd_edit_app()?;
        {
            let Some(PouSource::Fbd(fbd)) = app.project.pous.get_mut(&pou) else {
                panic!("Expected FBD POU");
            };
            let mut ins = HashMap::new();
            ins.insert("IN1".to_string(), val("TRUE"));
            ins.insert("IN2".to_string(), val("TRUE"));
            push_block(fbd, "Gate_1", FbdBlockKind::And, ins);
        }

        let _ = app.update(Message::FbdChangeKind(
            pou.clone(),
            "Gate_1".to_string(),
            FbdBlockKind::StandardFb {
                instance: "TON_1".to_string(),
                fb_type: Some(StandardFbKind::Ton),
            },
        ));

        let Some(PouSource::Fbd(fbd)) = app.project.pous.get(&pou) else {
            panic!("Expected FBD POU");
        };
        assert_eq!(fbd.blocks[0].id, "TON_1");
        assert!(fbd.blocks[0].inputs.contains_key("IN"));
        assert!(fbd.blocks[0].inputs.contains_key("PT"));
        assert!(
            app.project
                .fb_instances
                .instances
                .iter()
                .any(|fb| fb.name == "TON_1" && fb.kind == StandardFbKind::Ton),
            "TON_1 must be registered in project.fb_instances"
        );
        Ok(())
    }

    #[test]
    fn test_fbd_kind_change_keeps_inbound_links_on_shared_pins()
    -> Result<(), Box<dyn std::error::Error>> {
        let (mut app, pou) = fbd_edit_app()?;
        {
            let Some(PouSource::Fbd(fbd)) = app.project.pous.get_mut(&pou) else {
                panic!("Expected FBD POU");
            };
            let mut ins_a = HashMap::new();
            ins_a.insert("IN1".to_string(), val("TRUE"));
            ins_a.insert("IN2".to_string(), val("TRUE"));
            push_block(fbd, "A", FbdBlockKind::And, ins_a);

            let mut ins_c = HashMap::new();
            ins_c.insert("IN1".to_string(), val("TRUE"));
            ins_c.insert(
                "IN2".to_string(),
                FbdInputSource::Link {
                    from_block: "A".to_string(),
                    from_pin: "IN1".to_string(),
                },
            );
            push_block(fbd, "C", FbdBlockKind::And, ins_c);
        }

        let _ = app.update(Message::FbdChangeKind(
            pou.clone(),
            "A".to_string(),
            FbdBlockKind::Or,
        ));

        let Some(PouSource::Fbd(fbd)) = app.project.pous.get(&pou) else {
            panic!("Expected FBD POU");
        };
        assert_eq!(
            fbd.blocks[1].inputs["IN2"],
            FbdInputSource::Link {
                from_block: "A".to_string(),
                from_pin: "IN1".to_string(),
            }
        );
        let tags = ferrite_core::TagTable::new();
        assert!(fbd.compile(&tags).is_ok());
        Ok(())
    }

    #[test]
    fn test_fbd_paste_offsets_grid_pos() -> Result<(), Box<dyn std::error::Error>> {
        let (mut app, pou) = fbd_edit_app()?;
        app.active_tab = WorkspaceTab::Pou(pou.clone());

        let mut blk1 = FbdBlock {
            id: "P1".to_string(),
            kind: FbdBlockKind::And,
            inputs: [
                ("IN1".to_string(), val("TRUE")),
                ("IN2".to_string(), val("TRUE")),
            ]
            .into_iter()
            .collect(),
            outputs: HashMap::new(),
            grid_pos: Some([100, 120]),
        };
        let mut blk2 = blk1.clone();
        blk2.id = "P2".to_string();
        blk2.grid_pos = Some([320, 120]);
        blk1.grid_pos = Some([100, 120]);

        let payload =
            crate::clipboard::serialize_clipboard(crate::clipboard::FerriteClipboardData::Fbd {
                blocks: vec![blk1, blk2],
            })?;
        let _ = app.update(Message::ClipboardPasted(Some(payload)));

        let Some(PouSource::Fbd(fbd)) = app.project.pous.get(&pou) else {
            panic!("Expected FBD POU");
        };
        assert_eq!(fbd.blocks.len(), 2);
        assert_eq!(fbd.blocks[0].grid_pos, Some([140, 160]));
        assert_eq!(fbd.blocks[1].grid_pos, Some([360, 160]));
        Ok(())
    }

    #[test]
    fn test_fbd_delete_pressed_respects_inline_editing_flag()
    -> Result<(), Box<dyn std::error::Error>> {
        let (mut app, pou) = fbd_edit_app()?;
        app.active_tab = WorkspaceTab::Pou(pou.clone());
        {
            let Some(PouSource::Fbd(fbd)) = app.project.pous.get_mut(&pou) else {
                panic!("Expected FBD POU");
            };
            let mut ins = HashMap::new();
            ins.insert("IN1".to_string(), val("TRUE"));
            ins.insert("IN2".to_string(), val("TRUE"));
            push_block(fbd, "B1", FbdBlockKind::And, ins);
        }
        app.fbd_selected_block = Some("B1".to_string());
        app.fbd_inline_editing = true;

        // While inline editing is active, DeletePressed must NOT remove the block.
        let _ = app.update(Message::DeletePressed);
        let Some(PouSource::Fbd(fbd)) = app.project.pous.get(&pou) else {
            panic!("Expected FBD POU");
        };
        assert_eq!(fbd.blocks.len(), 1);

        // Once inline editing closes, DeletePressed deletes the block once.
        let _ = app.update(Message::FbdInlineEditingChanged(false));
        let _ = app.update(Message::DeletePressed);
        let Some(PouSource::Fbd(fbd)) = app.project.pous.get(&pou) else {
            panic!("Expected FBD POU");
        };
        assert!(fbd.blocks.is_empty());
        Ok(())
    }

    #[test]
    fn test_fbd_mirrored_viewport_places_new_block_near_center()
    -> Result<(), Box<dyn std::error::Error>> {
        let (mut app, pou) = fbd_edit_app()?;
        let _ = app.update(Message::FbdViewportChanged(
            pou.clone(),
            Vector::new(-400.0, -300.0),
            1.0,
            iced::Size::new(1000.0, 600.0),
        ));
        let pos = app.fbd_next_block_position(&pou);
        let _ = app.update(Message::FbdAddBlock(pou.clone(), FbdBlockKind::And, None));
        let Some(PouSource::Fbd(fbd)) = app.project.pous.get(&pou) else {
            panic!("Expected FBD POU");
        };
        assert_eq!(fbd.blocks[0].grid_pos, Some(pos));
        // Mirrored world center is (900, 600); placed top-left should be near that center.
        assert!(pos[0] >= 700 && pos[0] <= 1000);
        assert!(pos[1] >= 500 && pos[1] <= 700);
        Ok(())
    }
}

#[cfg(test)]
mod gui_polish_tests {
    use super::*;
    use crate::theme::StudioTheme;

    #[test]
    fn test_theme_light_mode_styles_and_disabled_buttons() {
        let light_gutter = StudioTheme::gutter_style(&Theme::Light);
        let dark_gutter = StudioTheme::gutter_style(&Theme::Dark);
        assert_ne!(light_gutter.background, dark_gutter.background);

        let light_pill = StudioTheme::subtle_pill_style(&Theme::Light);
        let dark_pill = StudioTheme::subtle_pill_style(&Theme::Dark);
        assert_ne!(light_pill.background, dark_pill.background);

        let active_ghost = StudioTheme::ghost_button(&Theme::Dark, iced::widget::button::Status::Active);
        let disabled_ghost = StudioTheme::ghost_button(&Theme::Dark, iced::widget::button::Status::Disabled);
        assert!(disabled_ghost.text_color.a < active_ghost.text_color.a);
    }

    #[test]
    fn test_escape_closes_overlays_and_delete_is_guarded() {
        let mut app = FerriteStudioApp::new_test_app();
        let esc = handle_keyboard_shortcut(
            &iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
            iced::keyboard::Modifiers::empty(),
        );
        assert!(matches!(esc, Some(Message::EscapePressed)));

        // Escape dismisses open menu first
        app.active_menu = Some(ActiveMenu::File);
        app.active_submenu = Some(ActiveSubmenu::Language);
        let _ = app.update(Message::EscapePressed);
        assert!(app.active_menu.is_none());
        assert!(app.active_submenu.is_none());

        // Escape dismisses close confirmation modal
        app.show_close_confirm_modal = true;
        let _ = app.update(Message::EscapePressed);
        assert!(!app.show_close_confirm_modal);

        // Escape cancels POU rename
        app.renaming_pou = Some(("main_safety".to_string(), "renamed".to_string()));
        let _ = app.update(Message::EscapePressed);
        assert!(app.renaming_pou.is_none());

        // DeletePressed is ignored while confirm_clear_modal is open
        let initial_pous = app.project.pous.len();
        app.confirm_clear_modal = Some("main_safety".to_string());
        app.fbd_selected_block = Some("B1".to_string());
        let _ = app.update(Message::DeletePressed);
        assert_eq!(app.project.pous.len(), initial_pous);
        assert!(app.confirm_clear_modal.is_some());
    }

    #[test]
    fn test_dirty_title_add_pou_feedback_and_st_source_sync() {
        let mut app = FerriteStudioApp::new_test_app();
        let main_id = iced::window::Id::unique();
        app.main_window_id = Some(main_id);

        assert!(!app.title(main_id).ends_with(" *"));
        app.modified = true;
        assert!(app.title(main_id).ends_with(" *"));

        // Invalid POU name surfaces an error in status_banner
        app.new_pou_name = "../bad_name".to_string();
        app.new_pou_lang = LanguageKind::St;
        let _ = app.update(Message::AddPouClicked);
        assert!(app.status_banner.contains("failed"));

        // Valid ST POU syncs st_contents with the actual scaffolded ST source
        app.new_pou_name = "polish_st_pou".to_string();
        app.new_pou_lang = LanguageKind::St;
        let _ = app.update(Message::AddPouClicked);
        let project_src = match app.project.pous.get("polish_st_pou") {
            Some(PouSource::St(st)) => st.source.clone(),
            _ => String::new(),
        };
        let editor_src = app
            .st_contents
            .get("polish_st_pou")
            .map(|c| c.text())
            .unwrap_or_default();
        assert!(!project_src.is_empty());
        assert_eq!(editor_src, project_src);
        assert!(app.status_banner.contains("polish_st_pou"));
    }

    #[test]
    fn test_modbus_port_input_and_trend_window() {
        let mut app = FerriteStudioApp::new_test_app();
        assert_eq!(app.modbus_port_input, "5020");
        let _ = app.update(Message::ModbusPortChanged(String::new()));
        assert_eq!(app.modbus_port_input, "");
        assert_eq!(app.modbus_port, 5020);
        let _ = app.update(Message::ModbusPortChanged("502".to_string()));
        assert_eq!(app.modbus_port_input, "502");
        assert_eq!(app.modbus_port, 502);

        let _ = app.update(Message::TrendSetWindow(10.0));
        assert!((app.trend_plotter.time_window_s - 10.0).abs() < f64::EPSILON);
    }
}
