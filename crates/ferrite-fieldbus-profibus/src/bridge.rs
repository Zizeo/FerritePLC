//! Non-blocking PLC scan-boundary bridge (`ProfibusIoBridge`) and background bus service.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use ferrite_core::{
    AlarmCondition, AlarmDefinition, AlarmSeverity, IecValue, ProcessImage, TagTable,
};
use serde::{Deserialize, Serialize};

use crate::config::{ProfibusBaudRate, ProfibusMasterConfig};
use crate::discovery::{DiscoveryOptions, DiscoveryReport, build_config_from_discovery};
use crate::error::ProfibusError;
use crate::gsd::{DEFAULT_FERRITE_RIO_GSD, GsdDevice, parse_gsd};
use crate::master::{
    AcyclicRequest, AcyclicResponse, MasterState, ProfibusDpMaster, ProfibusTransport,
    SimulatedDpSlave, SimulatedProfibusBus, SlaveRuntimeStatus,
};
use crate::serial::SerialProfibusTransport;

/// Cheaply cloneable telemetry snapshot exposed to Studio UI and diagnostics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfibusTelemetrySnapshot {
    pub master_state: MasterState,
    pub baud_rate: ProfibusBaudRate,
    pub cycle_count: u64,
    pub frame_errors: u64,
    pub bus_fault: bool,
    pub active_slaves: usize,
    pub faulted_slaves: usize,
    pub slaves: Vec<SlaveRuntimeStatus>,
}

struct SharedProfibusImage {
    status_marker_offset: usize,
    status_tag_prefix: String,
    marker_scratch: Vec<u8>,
    slaves_in: Vec<(usize, Vec<u8>)>,
    slaves_out: Vec<(usize, usize, Vec<u8>)>,
    telemetry: ProfibusTelemetrySnapshot,
}

impl SharedProfibusImage {
    fn from_config(cfg: &ProfibusMasterConfig) -> Self {
        let mut slaves_in = Vec::with_capacity(cfg.slaves.len());
        let mut slaves_out = Vec::with_capacity(cfg.slaves.len());
        for s in &cfg.slaves {
            slaves_in.push((s.io_mapping.input_offset, vec![0u8; s.io_mapping.input_len]));
            slaves_out.push((
                s.station_address as usize,
                s.io_mapping.output_offset,
                vec![0u8; s.io_mapping.output_len],
            ));
        }
        let marker_scratch = vec![0u8; 2 + cfg.slaves.len()];
        Self {
            status_marker_offset: cfg.status_marker_offset,
            status_tag_prefix: cfg.status_tag_prefix.clone(),
            marker_scratch,
            slaves_in,
            slaves_out,
            telemetry: ProfibusTelemetrySnapshot {
                master_state: MasterState::Offline,
                baud_rate: cfg.baud_rate,
                cycle_count: 0,
                frame_errors: 0,
                bus_fault: false,
                active_slaves: 0,
                faulted_slaves: 0,
                slaves: Vec::new(),
            },
        }
    }
}

/// Non-blocking double-buffered bridge between a PROFIBUS master thread and the PLC scan loop.
///
/// Uses `try_read()` / `try_write()` exclusively so cyclic bus polling never stalls the
/// deterministic PLC scan cycle.
#[derive(Clone)]
pub struct ProfibusIoBridge {
    shared: Arc<RwLock<SharedProfibusImage>>,
    skipped_plc_reads: Arc<AtomicU64>,
    skipped_plc_writes: Arc<AtomicU64>,
}

impl ProfibusIoBridge {
    pub fn new(config: &ProfibusMasterConfig) -> Self {
        Self {
            shared: Arc::new(RwLock::new(SharedProfibusImage::from_config(config))),
            skipped_plc_reads: Arc::new(AtomicU64::new(0)),
            skipped_plc_writes: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Pre-scan (non-blocking): copies slave inputs into `ProcessImage::hw_inputs` (`%I`),
    /// writes bus/slave quality bytes into `%M`, and updates optional matching status tags.
    ///
    /// Returns `false` if the shared lock was momentarily held by the bus thread.
    pub fn sync_to_plc(&self, pi: &mut ProcessImage, tags: Option<&mut TagTable>) -> bool {
        let Ok(guard) = self.shared.try_read() else {
            self.skipped_plc_reads.fetch_add(1, Ordering::Relaxed);
            return false;
        };

        for (offset, data) in &guard.slaves_in {
            let _ = pi.write_hw_input_bytes(*offset, data);
        }
        let _ = pi.write_marker_bytes(guard.status_marker_offset, &guard.marker_scratch);

        if let Some(tag_table) = tags {
            let prefix = &guard.status_tag_prefix;
            let bus_fault_name = format!("{prefix}_Bus_Fault");
            if tag_table.tag_id(&bus_fault_name).is_some() {
                let _ = tag_table
                    .set_tag_value(&bus_fault_name, IecValue::Bool(guard.telemetry.bus_fault));
            }
            let bus_ok_name = format!("{prefix}_Bus_OK");
            if tag_table.tag_id(&bus_ok_name).is_some() {
                let _ = tag_table.set_tag_value(
                    &bus_ok_name,
                    IecValue::Bool(!guard.telemetry.bus_fault && guard.telemetry.active_slaves > 0),
                );
            }
            let active_name = format!("{prefix}_Active_Slaves");
            if tag_table.tag_id(&active_name).is_some() {
                let _ = tag_table.set_tag_value(
                    &active_name,
                    IecValue::Int(guard.telemetry.active_slaves.min(i16::MAX as usize) as i16),
                );
            }
            for s in &guard.telemetry.slaves {
                let ok_name = format!("{prefix}_Slave_{}_OK", s.station_address);
                if tag_table.tag_id(&ok_name).is_some() {
                    let _ = tag_table.set_tag_value(&ok_name, IecValue::Bool(s.state.is_ok()));
                }
                let fault_name = format!("{prefix}_Slave_{}_Fault", s.station_address);
                if tag_table.tag_id(&fault_name).is_some() {
                    let _ =
                        tag_table.set_tag_value(&fault_name, IecValue::Bool(s.state.is_faulted()));
                }
            }
        }

        true
    }

    /// Post-scan (non-blocking): copies committed `%Q` (`hw_outputs`) slices into the bridge.
    ///
    /// Returns `false` if the shared lock was momentarily held by the bus thread.
    pub fn sync_from_plc(&self, pi: &ProcessImage) -> bool {
        let Ok(mut guard) = self.shared.try_write() else {
            self.skipped_plc_writes.fetch_add(1, Ordering::Relaxed);
            return false;
        };
        for (_addr, offset, buf) in &mut guard.slaves_out {
            let _ = pi.read_hw_output_bytes(*offset, buf);
        }
        true
    }

    /// Pushes master cycle outputs/inputs and status bytes from a [`ProfibusDpMaster`] into the bridge.
    pub fn publish_from_master<T: ProfibusTransport>(&self, master: &mut ProfibusDpMaster<T>) {
        if let Ok(mut guard) = self.shared.write() {
            for (addr, _offset, out_buf) in &guard.slaves_out {
                let _ = master.set_slave_outputs(*addr as u8, out_buf);
            }
            let statuses = master.slave_statuses();
            for (idx, s) in statuses.iter().enumerate() {
                if let Some((_off, dst)) = guard.slaves_in.get_mut(idx) {
                    let copy_len = dst.len().min(s.input_data.len());
                    dst[..copy_len].copy_from_slice(&s.input_data[..copy_len]);
                }
            }
            let active_slaves = statuses.iter().filter(|s| s.state.is_ok()).count();
            let faulted_slaves = statuses.iter().filter(|s| s.state.is_faulted()).count();
            let bus_fault = faulted_slaves > 0;
            let diag_pending = statuses
                .iter()
                .any(|s| s.last_diag.as_ref().is_some_and(|d| d.has_ext_diag()));

            // %MB<status_marker_offset>:
            //   byte 0: bit 0 = bus_ok, bit 1 = bus_fault, bit 2 = any_slave_fault, bit 3 = diag_pending
            //   byte 1: active slave count (saturating u8)
            //   byte 2+i: per-slave quality (bit 0 = DataExchange OK, bit 1 = Faulted, bit 2 = ExtDiag)
            let mut b0 = 0u8;
            if !bus_fault && active_slaves > 0 {
                b0 |= 0x01;
            }
            if bus_fault {
                b0 |= 0x02 | 0x04;
            }
            if diag_pending {
                b0 |= 0x08;
            }
            if guard.marker_scratch.len() >= 2 {
                guard.marker_scratch[0] = b0;
                guard.marker_scratch[1] = active_slaves.min(u8::MAX as usize) as u8;
            }
            for (idx, s) in statuses.iter().enumerate() {
                if let Some(slot) = guard.marker_scratch.get_mut(2 + idx) {
                    let mut sb = 0u8;
                    if s.state.is_ok() {
                        sb |= 0x01;
                    }
                    if s.state.is_faulted() {
                        sb |= 0x02;
                    }
                    if s.last_diag.as_ref().is_some_and(|d| d.has_ext_diag()) {
                        sb |= 0x04;
                    }
                    *slot = sb;
                }
            }

            guard.telemetry = ProfibusTelemetrySnapshot {
                master_state: master.master_state(),
                baud_rate: master.config().baud_rate,
                cycle_count: master.cycle_count(),
                frame_errors: master.frame_errors(),
                bus_fault,
                active_slaves,
                faulted_slaves,
                slaves: statuses,
            };
        }
    }

    /// Returns the latest telemetry snapshot without blocking on contention.
    pub fn telemetry_snapshot(&self) -> Option<ProfibusTelemetrySnapshot> {
        self.shared.try_read().ok().map(|g| g.telemetry.clone())
    }

    pub fn skipped_plc_reads(&self) -> u64 {
        self.skipped_plc_reads.load(Ordering::Relaxed)
    }

    pub fn skipped_plc_writes(&self) -> u64 {
        self.skipped_plc_writes.load(Ordering::Relaxed)
    }
}

/// Builds standard ISA-18.2 alarm definitions bound to PROFIBUS DP status tags.
///
/// Register these with `PlcRuntime::register_alarm_definition` when the corresponding tags exist
/// in the project `TagTable`.
pub fn build_profibus_alarm_definitions(config: &ProfibusMasterConfig) -> Vec<AlarmDefinition> {
    let prefix = &config.status_tag_prefix;
    let mut defs = vec![AlarmDefinition {
        id: format!("{prefix}_BUS_FAULT"),
        tag: format!("{prefix}_Bus_Fault"),
        condition: AlarmCondition::Digital {
            trigger_value: true,
        },
        severity: AlarmSeverity::Critical,
        message: "PROFIBUS DP bus fault detected".to_string(),
    }];
    for s in &config.slaves {
        defs.push(AlarmDefinition {
            id: format!("{prefix}_SLAVE_{}_FAULT", s.station_address),
            tag: format!("{prefix}_Slave_{}_Fault", s.station_address),
            condition: AlarmCondition::Digital {
                trigger_value: true,
            },
            severity: AlarmSeverity::Major,
            message: format!(
                "PROFIBUS DP station {} ({}) faulted",
                s.station_address, s.name
            ),
        });
    }
    defs
}

enum BusCommand {
    SetOperate(bool),
    SetSlaveOnline(u8, bool),
    InjectFcsError(u8),
    SetSlaveInputBytes(u8, Vec<u8>),
    Acyclic(
        AcyclicRequest,
        mpsc::Sender<Result<AcyclicResponse, ProfibusError>>,
    ),
}

/// Background OS thread runner hosting a PROFIBUS DP master (simulated or live serial RS-485).
pub struct ProfibusBusService {
    stop_flag: Arc<AtomicBool>,
    cmd_tx: mpsc::Sender<BusCommand>,
    simulated: bool,
    worker: Option<JoinHandle<()>>,
}

impl ProfibusBusService {
    /// Returns `true` when backed by `SimulatedProfibusBus` (fault-injection controls enabled).
    pub fn is_simulated(&self) -> bool {
        self.simulated
    }

    /// Starts the built-in 2-slave virtual PROFIBUS DP bus (Station 3 Remote I/O + Station 4 Valve Island).
    pub fn start_demo() -> Result<(Self, ProfibusIoBridge), ProfibusError> {
        let config = ProfibusMasterConfig::demo_default();
        let gsd = parse_gsd(DEFAULT_FERRITE_RIO_GSD)?;
        let mut gsd_map = HashMap::new();
        let mut bus = SimulatedProfibusBus::new();

        for s in &config.slaves {
            let cfg_bytes = gsd.validate_slave_config(s, config.baud_rate)?;
            let mut sim_slave = SimulatedDpSlave::from_config(s, cfg_bytes);
            // Seed recognizable initial input pattern for live inspection
            for (idx, b) in sim_slave.input_data.iter_mut().enumerate() {
                *b = if s.station_address == 3 {
                    0x10u8.wrapping_add(idx as u8)
                } else {
                    0xA0u8.wrapping_add(idx as u8)
                };
            }
            bus.insert_slave(sim_slave);
            gsd_map.insert(s.station_address, gsd.clone());
        }

        Self::start_simulated(config, &gsd_map, bus, 1024)
    }

    /// Starts a simulated virtual bus configured directly from an auto-discovery report.
    pub fn start_from_discovery_demo(
        report: &DiscoveryReport,
        opts: &DiscoveryOptions,
        gsd_catalog: &[GsdDevice],
    ) -> Result<(Self, ProfibusIoBridge), ProfibusError> {
        let (config, gsd_map) = build_config_from_discovery(report, opts, gsd_catalog)?;
        let mut bus = SimulatedProfibusBus::new();
        for s in &config.slaves {
            let Some(gsd) = gsd_map.get(&s.station_address) else {
                continue;
            };
            let cfg_bytes = gsd.validate_slave_config(s, config.baud_rate)?;
            let mut sim_slave = SimulatedDpSlave::from_config(s, cfg_bytes);
            for (idx, b) in sim_slave.input_data.iter_mut().enumerate() {
                *b = if s.station_address == 3 {
                    0x10u8.wrapping_add(idx as u8)
                } else {
                    0xA0u8.wrapping_add(idx as u8)
                };
            }
            bus.insert_slave(sim_slave);
        }
        Self::start_simulated(config, &gsd_map, bus, 1024)
    }

    /// Starts a live PROFIBUS DP master over an OS RS-485 serial port (`8E1`).
    pub fn start_serial(
        port_name: &str,
        config: ProfibusMasterConfig,
        gsd_devices: &HashMap<u8, GsdDevice>,
        process_image_bytes: usize,
    ) -> Result<(Self, ProfibusIoBridge), ProfibusError> {
        let cycle_ms = config.cycle_period_ms.max(5);
        let transport = SerialProfibusTransport::open(port_name, config.baud_rate, 50)?;
        let mut master =
            ProfibusDpMaster::new(config.clone(), gsd_devices, transport, process_image_bytes)?;
        master.set_operate(true);

        let bridge = ProfibusIoBridge::new(&config);
        let bridge_thread = bridge.clone();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_thread = stop_flag.clone();
        let (cmd_tx, cmd_rx) = mpsc::channel::<BusCommand>();

        let worker = thread::Builder::new()
            .name("ferrite-profibus-serial".to_string())
            .spawn(move || {
                let start = Instant::now();
                let period = Duration::from_millis(cycle_ms);
                while !stop_thread.load(Ordering::Relaxed) {
                    while let Ok(cmd) = cmd_rx.try_recv() {
                        match cmd {
                            BusCommand::SetOperate(op) => master.set_operate(op),
                            BusCommand::Acyclic(req, reply) => {
                                let res = master.execute_acyclic(req);
                                let _ = reply.send(res);
                            }
                            // Fault injection is intentionally ignored on physical hardware.
                            BusCommand::SetSlaveOnline(_, _)
                            | BusCommand::InjectFcsError(_)
                            | BusCommand::SetSlaveInputBytes(_, _) => {}
                        }
                    }

                    let now_ms = start.elapsed().as_millis() as u64;
                    master.poll_cycle(now_ms);
                    bridge_thread.publish_from_master(&mut master);
                    thread::sleep(period);
                }
            })
            .map_err(|e| {
                ProfibusError::Transport(format!("Failed to spawn PROFIBUS serial thread: {e}"))
            })?;

        Ok((
            Self {
                stop_flag,
                cmd_tx,
                simulated: false,
                worker: Some(worker),
            },
            bridge,
        ))
    }

    /// Starts a background thread running `ProfibusDpMaster<SimulatedProfibusBus>`.
    pub fn start_simulated(
        config: ProfibusMasterConfig,
        gsd_devices: &HashMap<u8, GsdDevice>,
        bus: SimulatedProfibusBus,
        process_image_bytes: usize,
    ) -> Result<(Self, ProfibusIoBridge), ProfibusError> {
        let cycle_ms = config.cycle_period_ms.max(5);
        let mut master = ProfibusDpMaster::new(config.clone(), gsd_devices, bus, process_image_bytes)?;
        master.set_operate(true);

        let bridge = ProfibusIoBridge::new(&config);
        let bridge_thread = bridge.clone();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_thread = stop_flag.clone();
        let (cmd_tx, cmd_rx) = mpsc::channel::<BusCommand>();

        let worker = thread::Builder::new()
            .name("ferrite-profibus-dp".to_string())
            .spawn(move || {
                let start = Instant::now();
                let period = Duration::from_millis(cycle_ms);
                while !stop_thread.load(Ordering::Relaxed) {
                    while let Ok(cmd) = cmd_rx.try_recv() {
                        match cmd {
                            BusCommand::SetOperate(op) => master.set_operate(op),
                            BusCommand::SetSlaveOnline(addr, online) => {
                                if let Some(s) = master.transport_mut().slave_mut(addr) {
                                    s.online = online;
                                    if !online {
                                        s.parameterized = false;
                                        s.configured = false;
                                    }
                                }
                            }
                            BusCommand::InjectFcsError(addr) => {
                                if let Some(s) = master.transport_mut().slave_mut(addr) {
                                    s.corrupt_next_fcs = true;
                                }
                            }
                            BusCommand::SetSlaveInputBytes(addr, data) => {
                                if let Some(s) = master.transport_mut().slave_mut(addr) {
                                    let n = s.input_data.len().min(data.len());
                                    s.input_data[..n].copy_from_slice(&data[..n]);
                                }
                            }
                            BusCommand::Acyclic(req, reply) => {
                                let res = master.execute_acyclic(req);
                                let _ = reply.send(res);
                            }
                        }
                    }

                    let now_ms = start.elapsed().as_millis() as u64;
                    master.poll_cycle(now_ms);
                    bridge_thread.publish_from_master(&mut master);
                    thread::sleep(period);
                }
            })
            .map_err(|e| ProfibusError::Transport(format!("Failed to spawn PROFIBUS thread: {e}")))?;

        Ok((
            Self {
                stop_flag,
                cmd_tx,
                simulated: true,
                worker: Some(worker),
            },
            bridge,
        ))
    }

    pub fn set_operate(&self, operate: bool) {
        let _ = self.cmd_tx.send(BusCommand::SetOperate(operate));
    }

    pub fn set_slave_online(&self, station: u8, online: bool) {
        let _ = self.cmd_tx.send(BusCommand::SetSlaveOnline(station, online));
    }

    pub fn inject_fcs_error(&self, station: u8) {
        let _ = self.cmd_tx.send(BusCommand::InjectFcsError(station));
    }

    pub fn set_slave_input_bytes(&self, station: u8, data: Vec<u8>) {
        let _ = self
            .cmd_tx
            .send(BusCommand::SetSlaveInputBytes(station, data));
    }

    pub fn request_acyclic(
        &self,
        req: AcyclicRequest,
        timeout: Duration,
    ) -> Result<AcyclicResponse, ProfibusError> {
        let (tx, rx) = mpsc::channel();
        self.cmd_tx
            .send(BusCommand::Acyclic(req, tx))
            .map_err(|_| ProfibusError::Transport("PROFIBUS worker stopped".to_string()))?;
        rx.recv_timeout(timeout)
            .map_err(|_| ProfibusError::Transport("PROFIBUS acyclic request timed out".to_string()))?
    }
}

impl Drop for ProfibusBusService {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}
