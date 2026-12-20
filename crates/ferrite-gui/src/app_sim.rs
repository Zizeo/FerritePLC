use std::ops::ControlFlow;

use iced::Task;

use ferrite_core::{IecType, IecValue, RuntimeError};
use ferrite_fieldbus_modbus::{ModbusRequest, ModbusResponse, ModbusTcpClient, ModbusTcpServer};
use ferrite_fieldbus_profibus::{
    AcyclicRequest, AcyclicResponse, DiscoveryOptions, ProfibusBusService, ProfibusMasterConfig,
    build_config_from_discovery, build_profibus_alarm_definitions, discover_demo_bus,
    discover_on_serial, list_available_ports, load_gsd_catalog_from_dir,
};
use ferrite_runtime::{PlcRuntime, ScanTelemetry};

use crate::app::{
    BottomDockTab, BreakpointMode, FerriteStudioApp, Message, ProfibusBaudChoice, ProfibusTarget,
};
use crate::digital_twin::{
    AccessMode, ActiveResize, BlinkConfig, ButtonActionMode, DigitalTwinWorkspace, ElementKind,
    ResizeHandle, TwinMode, VariableBinding, hex_to_rgb, hsv_to_rgb,
};

impl FerriteStudioApp {
    pub fn parse_breakpoint_input(&self) -> Option<ferrite_runtime::Breakpoint> {
        let val = self.bp_input_val.trim();
        if val.is_empty() {
            return None;
        }
        match self.bp_mode {
            BreakpointMode::ScanCount => val
                .parse::<u64>()
                .ok()
                .map(ferrite_runtime::Breakpoint::ScanCount),
            BreakpointMode::SymbolTrue => {
                Some(ferrite_runtime::Breakpoint::SymbolTrue(val.to_string()))
            }
            BreakpointMode::Pou => Some(ferrite_runtime::Breakpoint::Pou(ferrite_core::PouId(
                val.to_string(),
            ))),
        }
    }


    pub fn execute_plc_scan_tick(&mut self) -> Result<ScanTelemetry, RuntimeError> {
        self.execute_plc_scan_batch(1)
    }

    pub fn execute_plc_scan_batch(
        &mut self,
        batch_size: usize,
    ) -> Result<ScanTelemetry, RuntimeError> {
        self.sync_shared_io();

        let Some(rt) = &mut self.runtime else {
            return Err(RuntimeError::ExecutionError {
                pou: "system".into(),
                message: "Runtime not initialized".into(),
            });
        };

        if self.modbus_server.is_some() {
            let external_pi = {
                let pi_lock = self
                    .modbus_shared_pi
                    .read()
                    .unwrap_or_else(|e| e.into_inner());
                pi_lock.clone()
            };
            rt.process_image
                .merge_changed_from(&self.modbus_last_synced_pi, &external_pi);
        }

        if let Some(ref bridge) = self.profibus_bridge {
            let _ = bridge.sync_to_plc(&mut rt.process_image, Some(&mut rt.tags));
        }

        if self.hal_enabled
            && let Err(e) = self.hal_driver.read_inputs(&mut rt.process_image)
        {
            let msg = format!("HAL read_inputs error: {e}");
            self.sim_running = false;
            self.status_banner = msg.clone();
            return Err(RuntimeError::ExecutionError {
                pou: "hal".into(),
                message: msg,
            });
        }

        let count = batch_size.max(1);
        let mut scans_ran = 0u64;
        let mut latest_tel: Option<ScanTelemetry> = None;
        for _ in 0..count {
            let tel = rt.step_scan()?;
            self.trend_plotter.sample(rt);
            scans_ran = scans_ran.saturating_add(1);
            let hit_bp = tel.breakpoint_hit;
            latest_tel = Some(tel);
            if hit_bp {
                break;
            }
        }

        let tel = latest_tel.ok_or_else(|| RuntimeError::ExecutionError {
            pou: "system".into(),
            message: "No scans executed".into(),
        })?;

        let step_ms = self.project.manifest.scan_cycle_ms.max(20);
        self.twin_elapsed_ms = self
            .twin_elapsed_ms
            .wrapping_add(scans_ran.saturating_mul(step_ms));

        if let Some(ref bridge) = self.profibus_bridge {
            let _ = bridge.sync_to_plc(&mut rt.process_image, Some(&mut rt.tags));
        }

        if self.hal_enabled
            && let Err(e) = self.hal_driver.write_outputs(&rt.process_image)
        {
            let msg = format!("HAL write_outputs error: {e}");
            self.sim_running = false;
            self.status_banner = msg.clone();
            return Err(RuntimeError::ExecutionError {
                pou: "hal".into(),
                message: msg,
            });
        }

        if let Some(ref bridge) = self.profibus_bridge {
            let _ = bridge.sync_from_plc(&rt.process_image);
        }

        {
            let mut snap = self.shared_io.write().unwrap_or_else(|e| e.into_inner());
            for tag in rt.tags.tags() {
                if let Ok(v) = rt.read_value(&tag.name) {
                    snap.values.insert(tag.name.clone(), v);
                }
            }
        }

        if self.modbus_server.is_some() {
            let updated_pi = rt.process_image.clone();
            {
                let mut pi_lock = self
                    .modbus_shared_pi
                    .write()
                    .unwrap_or_else(|e| e.into_inner());
                *pi_lock = updated_pi.clone();
            }
            self.modbus_last_synced_pi = updated_pi;
        }

        Ok(tel)
    }

    pub fn sync_shared_io(&mut self) {
        let pending = if let Ok(mut lock) = self.shared_io.write() {
            lock.take_pending_writes()
        } else {
            Vec::new()
        };

        if let Some(rt) = &mut self.runtime {
            for (var_name, val) in pending {
                let _ = rt.force(&var_name, val);
            }
        }
    }

    pub fn configure_trace_tags(&mut self, tags: &[&str], capacity: usize) {
        if let Some(rt) = &mut self.runtime {
            let ids: Vec<ferrite_core::tag_table::TagId> =
                tags.iter().filter_map(|t| rt.tags.tag_id(t)).collect();
            rt.configure_trace(&ids, capacity);
            self.trace_active = !ids.is_empty() && capacity > 0;
        }
    }

    pub fn drain_trace_samples(&mut self) -> Vec<ferrite_runtime::TraceSample> {
        if let Some(rt) = &mut self.runtime {
            let drained = rt.drain_trace();
            self.trace_drained_samples.extend(drained.clone());
            drained
        } else {
            Vec::new()
        }
    }

    pub fn execute_all_scenarios(&mut self) {
        self.scenario_logs.clear();
        let mut rt = match PlcRuntime::from_project(&self.project) {
            Ok(r) => r,
            Err(e) => {
                self.scenario_logs
                    .push(format!("[ERROR] Runtime build failed: {e}"));
                return;
            }
        };

        for sc in &self.project.scenarios.scenarios {
            match rt.run_scenario(sc) {
                Ok(rep) => {
                    let pass_tag = self.ui_lang.tr("[PASS]", "[SUCCÈS]");
                    self.scenario_logs.push(format!(
                        "{pass_tag} Scenario '{}': verified ({} assertions, {} scans, max {}µs)",
                        sc.name,
                        rep.assertions_verified,
                        rep.scans_executed,
                        rep.max_scan_duration_us
                    ));
                }
                Err(e) => {
                    self.scenario_logs
                        .push(format!("[ERROR] Scenario '{}': {e}", sc.name));
                }
            }
        }
    }

    pub fn toggle_modbus_server(&mut self) {
        if self.modbus_server.is_some() {
            self.modbus_server = None;
            self.modbus_last_test_result = Some(
                self.ui_lang
                    .tr("Modbus TCP Server stopped.", "Serveur Modbus TCP arrêté.")
                    .to_string(),
            );
        } else {
            if let Some(rt) = &self.runtime {
                let pi_snapshot = rt.process_image.clone();
                {
                    let mut pi = self
                        .modbus_shared_pi
                        .write()
                        .unwrap_or_else(|e| e.into_inner());
                    *pi = pi_snapshot.clone();
                }
                self.modbus_last_synced_pi = pi_snapshot;
            }
            let addr_str = format!("127.0.0.1:{}", self.modbus_port);
            if let Ok(addr) = addr_str.parse::<std::net::SocketAddr>() {
                match ModbusTcpServer::start(addr, self.modbus_shared_pi.clone()) {
                    Ok(srv) => {
                        self.modbus_server = Some(srv);
                        self.modbus_last_test_result = Some(format!(
                            "{} {addr}",
                            self.ui_lang.tr(
                                "Modbus TCP Server active on",
                                "Serveur Modbus TCP actif sur"
                            )
                        ));
                    }
                    Err(e) => {
                        self.modbus_last_test_result =
                            Some(format!("Failed to bind Modbus TCP server: {e}"));
                    }
                }
            } else {
                self.modbus_last_test_result = Some(format!("Invalid socket address: {addr_str}"));
            }
        }
    }

    pub fn test_modbus_ping(&mut self) {
        let addr_str = format!("127.0.0.1:{}", self.modbus_port);
        let Ok(addr) = addr_str.parse::<std::net::SocketAddr>() else {
            self.modbus_last_test_result = Some(format!("Invalid socket address: {addr_str}"));
            return;
        };

        let client = ModbusTcpClient::connect(addr);
        match client {
            Ok(mut c) => {
                let req = ModbusRequest::ReadDiscreteInputs {
                    address: 0,
                    count: 8,
                };
                match c.send_request(1, &req) {
                    Ok(ModbusResponse::ReadBits(bits)) => {
                        self.modbus_last_test_result = Some(format!(
                            "PING OK — Received {} inputs: {:?}",
                            bits.len(),
                            bits
                        ));
                    }
                    Ok(other) => {
                        self.modbus_last_test_result =
                            Some(format!("PING OK — Unexpected response: {:?}", other));
                    }
                    Err(e) => {
                        self.modbus_last_test_result =
                            Some(format!("PING FAILED — Error sending request: {e}"));
                    }
                }
            }
            Err(e) => {
                self.modbus_last_test_result = Some(format!("PING FAILED — Connection error: {e}"));
            }
        }
    }

    pub fn toggle_profibus_master(&mut self) {
        if self.profibus_service.is_some() {
            self.profibus_service = None;
            self.profibus_bridge = None;
            self.profibus_last_log = Some(
                self.ui_lang
                    .tr(
                        "PROFIBUS DP virtual master stopped.",
                        "Maître virtuel PROFIBUS DP arrêté.",
                    )
                    .to_string(),
            );
        } else {
            match ProfibusBusService::start_demo() {
                Ok((svc, bridge)) => {
                    if let Some(rt) = &mut self.runtime {
                        let demo_cfg = ProfibusMasterConfig::demo_default();
                        for def in build_profibus_alarm_definitions(&demo_cfg) {
                            if rt.tags.tag_id(&def.tag).is_some()
                                && !rt.alarms.iter().any(|a| a.definition.id == def.id)
                            {
                                rt.register_alarm_definition(def);
                            }
                        }
                    }
                    self.profibus_service = Some(svc);
                    self.profibus_bridge = Some(bridge);
                    self.profibus_last_log = Some(
                        self.ui_lang
                            .tr(
                                "PROFIBUS DP virtual master active (1.5 Mbps, Stations 3 & 4).",
                                "Maître virtuel PROFIBUS DP actif (1.5 Mbps, Stations 3 & 4).",
                            )
                            .to_string(),
                    );
                }
                Err(e) => {
                    self.profibus_last_log =
                        Some(format!("Failed to start PROFIBUS DP master: {e}"));
                }
            }
        }
    }

    pub fn profibus_toggle_slave_online(&mut self, station: u8) {
        let cur_online = self
            .profibus_bridge
            .as_ref()
            .and_then(|b| b.telemetry_snapshot())
            .and_then(|snap| {
                snap.slaves
                    .iter()
                    .find(|s| s.station_address == station)
                    .map(|s| !matches!(s.state, ferrite_fieldbus_profibus::SlaveState::Faulted(ferrite_fieldbus_profibus::BusFaultReason::SlaveDropout)))
            })
            .unwrap_or(true);
        let next_online = !cur_online;
        if let Some(ref svc) = self.profibus_service {
            svc.set_slave_online(station, next_online);
            self.profibus_last_log = Some(if next_online {
                format!("Station {station}: restored online (recovery scheduled).")
            } else {
                format!("Station {station}: dropped offline (fault injection).")
            });
        }
    }

    pub fn profibus_inject_fcs_error(&mut self, station: u8) {
        if let Some(ref svc) = self.profibus_service {
            svc.inject_fcs_error(station);
            self.profibus_last_log = Some(format!(
                "Station {station}: injected FCS checksum error on next frame."
            ));
        }
    }

    pub fn profibus_read_diagnostics(&mut self, station: u8) {
        if let Some(ref svc) = self.profibus_service {
            match svc.request_acyclic(
                AcyclicRequest::ReadDiagnostics { station },
                std::time::Duration::from_millis(500),
            ) {
                Ok(AcyclicResponse::Diagnostics(d)) => {
                    self.profibus_last_log = Some(format!(
                        "Diag Stn {station}: ST1=0x{:02X} ST2=0x{:02X} ST3=0x{:02X} Master={} Ident=0x{:04X} Ext={}B",
                        d.station_status_1,
                        d.station_status_2,
                        d.station_status_3,
                        d.master_addr,
                        d.ident_number,
                        d.ext_diag.len()
                    ));
                }
                Ok(other) => {
                    self.profibus_last_log =
                        Some(format!("Diag Stn {station}: unexpected response {other:?}"));
                }
                Err(e) => {
                    self.profibus_last_log = Some(format!("Diag Stn {station} failed: {e}"));
                }
            }
        }
    }

    fn profibus_discovery_options(&self) -> DiscoveryOptions {
        let mut opts = DiscoveryOptions::default();
        if let ProfibusBaudChoice::Fixed(b) = self.profibus_baud_choice {
            opts.baud_candidates = vec![b];
        }
        opts
    }

    pub fn profibus_start_scan(&mut self) {
        if self.profibus_scanning {
            return;
        }
        let target = self.profibus_target.clone();
        let opts = self.profibus_discovery_options();
        let gsd_dir = self.project.root_dir.join("fieldbus");
        let (tx, rx) = std::sync::mpsc::channel();
        self.profibus_scan_rx = Some(rx);
        self.profibus_scanning = true;
        self.profibus_last_log = Some(format!("Scanning {target} ({})...", self.profibus_baud_choice));

        let _ = std::thread::Builder::new()
            .name("ferrite-profibus-scan".to_string())
            .spawn(move || {
                let catalog = load_gsd_catalog_from_dir(&gsd_dir);
                let result = match target {
                    ProfibusTarget::VirtualDemo => {
                        discover_demo_bus(&opts, &catalog).map_err(|e| e.to_string())
                    }
                    ProfibusTarget::SerialPort(ref port_name) => {
                        discover_on_serial(port_name, &opts, &catalog).map_err(|e| e.to_string())
                    }
                };
                let _ = tx.send(result);
            });
    }

    pub fn profibus_poll_scan_result(&mut self) {
        let received = self
            .profibus_scan_rx
            .as_ref()
            .and_then(|rx| match rx.try_recv() {
                Ok(res) => Some(res),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    Some(Err("PROFIBUS scan thread terminated unexpectedly".to_string()))
                }
            });

        if let Some(res) = received {
            self.profibus_scan_rx = None;
            self.profibus_scanning = false;
            match res {
                Ok(report) => {
                    let op = report.operational_count();
                    let total = report.stations.len();
                    let baud_lbl = report.baud_rate.label();
                    self.profibus_last_log = Some(format!(
                        "Scan complete on {}: found {total} station(s) ({op} operational) at {baud_lbl}.",
                        report.interface_label
                    ));
                    self.profibus_discovery_report = Some(report);
                }
                Err(err) => {
                    self.profibus_last_log = Some(format!("PROFIBUS scan failed: {err}"));
                }
            }
        }
    }

    pub fn profibus_auto_connect(&mut self) {
        let Some(ref report) = self.profibus_discovery_report else {
            self.profibus_last_log = Some("Run 'Scan Bus' first to discover stations.".to_string());
            return;
        };
        let opts = self.profibus_discovery_options();
        let catalog = load_gsd_catalog_from_dir(&self.project.root_dir.join("fieldbus"));

        let started = match &self.profibus_target {
            ProfibusTarget::VirtualDemo => {
                ProfibusBusService::start_from_discovery_demo(report, &opts, &catalog)
                    .map(|(s, b)| (s, b, report.baud_rate, report.operational_count()))
            }
            ProfibusTarget::SerialPort(port_name) => {
                build_config_from_discovery(report, &opts, &catalog).and_then(|(cfg, gsd_map)| {
                    let count = cfg.slaves.len();
                    let baud = cfg.baud_rate;
                    ProfibusBusService::start_serial(port_name, cfg, &gsd_map, 1024)
                        .map(|(s, b)| (s, b, baud, count))
                })
            }
        };

        match started {
            Ok((svc, bridge, baud, count)) => {
                if let Some(rt) = &mut self.runtime
                    && let Ok((cfg, _)) = build_config_from_discovery(report, &opts, &catalog)
                {
                    for def in build_profibus_alarm_definitions(&cfg) {
                        if rt.tags.tag_id(&def.tag).is_some()
                            && !rt.alarms.iter().any(|a| a.definition.id == def.id)
                        {
                            rt.register_alarm_definition(def);
                        }
                    }
                }
                self.profibus_service = Some(svc);
                self.profibus_bridge = Some(bridge);
                self.profibus_last_log = Some(format!(
                    "Auto-connected {count} station(s) on {} at {}.",
                    self.profibus_target,
                    baud.label()
                ));
            }
            Err(e) => {
                self.profibus_last_log = Some(format!("Auto-connect failed: {e}"));
            }
        }
    }

    pub fn write_twin_bool_variable(&mut self, var_id: &str, value: bool) {
        let next_val = IecValue::Bool(value);
        if let Ok(mut lock) = self.shared_io.write() {
            lock.request_write(var_id, next_val.clone());
            lock.values.insert(var_id.to_string(), next_val.clone());
        }
        if let Some(rt) = &mut self.runtime {
            let _ = rt.force(var_id, next_val);
        }
    }

    pub fn release_twin_momentary_button(&mut self, id: u64) {
        if self.digital_twin_workspace.active_momentary_id == Some(id) {
            self.digital_twin_workspace.active_momentary_id = None;
        }
        if let Some(elem) = self
            .digital_twin_workspace
            .elements
            .iter()
            .find(|e| e.id == id)
            .cloned()
            && matches!(elem.element_type, ElementKind::PushButton)
            && elem.button_mode == ButtonActionMode::Momentary
            && let Some(ref binding) = elem.binding
            && binding.access_mode == AccessMode::ReadWrite
        {
            self.write_twin_bool_variable(&binding.variable_id, false);
        }
    }

    pub(crate) fn try_update_sim(
        &mut self,
        message: Message,
    ) -> ControlFlow<Task<Message>, Message> {
        let task = match message {
            Message::ToggleRunSim => {
                self.sim_running = !self.sim_running;
                if !self.sim_running
                    && let Some(held_id) = self.digital_twin_workspace.active_momentary_id.take()
                {
                    self.release_twin_momentary_button(held_id);
                }
                Task::none()
            }
            Message::StepSimTick => {
                if let Err(e) = self.execute_plc_scan_tick() {
                    self.sim_running = false;
                    self.status_banner = format!("Runtime error: {e}");
                }
                Task::none()
            }
            Message::ResetSim => {
                self.sim_running = false;
                if let Some(held_id) = self.digital_twin_workspace.active_momentary_id.take() {
                    self.release_twin_momentary_button(held_id);
                }
                self.runtime = None;
                self.recompile_runtime();
                self.trend_plotter.clear_all();
                Task::none()
            }
            Message::ResetSimWarm => {
                self.sim_running = false;
                if let Some(held_id) = self.digital_twin_workspace.active_momentary_id.take() {
                    self.release_twin_momentary_button(held_id);
                }
                let mut hal_err: Option<String> = None;
                if let Some(rt) = &mut self.runtime {
                    let _ = rt.warm_restart();
                    if let Some(ref bridge) = self.profibus_bridge {
            let _ = bridge.sync_to_plc(&mut rt.process_image, Some(&mut rt.tags));
        }

        if self.hal_enabled
                        && let Err(e) = self.hal_driver.write_outputs(&rt.process_image)
                    {
                        hal_err = Some(format!("HAL write_outputs error: {e}"));
                    }
                    {
                        let mut snap = self.shared_io.write().unwrap_or_else(|e| e.into_inner());
                        for tag in rt.tags.tags() {
                            if let Ok(v) = rt.read_value(&tag.name) {
                                snap.values.insert(tag.name.clone(), v);
                            }
                        }
                    }
                    if self.modbus_server.is_some() {
                        let pi_snapshot = rt.process_image.clone();
                        let mut pi_lock = self
                            .modbus_shared_pi
                            .write()
                            .unwrap_or_else(|e| e.into_inner());
                        *pi_lock = pi_snapshot.clone();
                        self.modbus_last_synced_pi = pi_snapshot;
                    }
                } else {
                    self.recompile_runtime();
                }
                self.trend_plotter.clear_all();
                self.status_banner = hal_err.unwrap_or_else(|| {
                    self.ui_lang
                        .tr(
                            "Warm restart performed (simulation paused, retain memory preserved).",
                            "Redémarrage à chaud effectué (simulation en pause, mémoire rémanente conservée).",
                        )
                        .to_string()
                });
                Task::none()
            }
            Message::ResetSimCold => {
                self.sim_running = false;
                if let Some(held_id) = self.digital_twin_workspace.active_momentary_id.take() {
                    self.release_twin_momentary_button(held_id);
                }
                let mut hal_err: Option<String> = None;
                if let Some(rt) = &mut self.runtime {
                    let _ = rt.cold_restart();
                    if let Some(ref bridge) = self.profibus_bridge {
            let _ = bridge.sync_to_plc(&mut rt.process_image, Some(&mut rt.tags));
        }

        if self.hal_enabled
                        && let Err(e) = self.hal_driver.write_outputs(&rt.process_image)
                    {
                        hal_err = Some(format!("HAL write_outputs error: {e}"));
                    }
                    {
                        let mut snap = self.shared_io.write().unwrap_or_else(|e| e.into_inner());
                        for tag in rt.tags.tags() {
                            if let Ok(v) = rt.read_value(&tag.name) {
                                snap.values.insert(tag.name.clone(), v);
                            }
                        }
                    }
                    if self.modbus_server.is_some() {
                        let pi_snapshot = rt.process_image.clone();
                        let mut pi_lock = self
                            .modbus_shared_pi
                            .write()
                            .unwrap_or_else(|e| e.into_inner());
                        *pi_lock = pi_snapshot.clone();
                        self.modbus_last_synced_pi = pi_snapshot;
                    }
                } else {
                    self.recompile_runtime();
                }
                self.trend_plotter.clear_all();
                self.status_banner = hal_err.unwrap_or_else(|| {
                    self.ui_lang
                        .tr(
                            "Cold restart performed (memory wiped).",
                            "Redémarrage à froid effectué (mémoire effacée).",
                        )
                        .to_string()
                });
                Task::none()
            }
            Message::UnforceAllTags => {
                if let Some(rt) = &mut self.runtime {
                    let _ = rt.unforce_all();
                    self.status_banner = self
                        .ui_lang
                        .tr("All forces cleared.", "Tous les forçages ont été annulés.")
                        .to_string();
                }
                Task::none()
            }
            Message::AddBreakpoint(bp) => {
                if let Some(rt) = &mut self.runtime {
                    rt.breakpoints.push(bp);
                    self.bp_input_val.clear();
                    self.status_banner = self
                        .ui_lang
                        .tr("Breakpoint added.", "Point d'arrêt ajouté.")
                        .to_string();
                }
                Task::none()
            }
            Message::RemoveBreakpoint(idx) => {
                if let Some(rt) = &mut self.runtime
                    && idx < rt.breakpoints.len()
                {
                    rt.breakpoints.remove(idx);
                    self.status_banner = self
                        .ui_lang
                        .tr("Breakpoint removed.", "Point d'arrêt supprimé.")
                        .to_string();
                }
                Task::none()
            }
            Message::ClearAllBreakpoints => {
                if let Some(rt) = &mut self.runtime {
                    rt.breakpoints.clear();
                    self.status_banner = self
                        .ui_lang
                        .tr(
                            "All breakpoints cleared.",
                            "Tous les points d'arrêt ont été effacés.",
                        )
                        .to_string();
                }
                Task::none()
            }
            Message::SetBpMode(mode) => {
                self.bp_mode = mode;
                Task::none()
            }
            Message::SetBpInputVal(v) => {
                self.bp_input_val = v;
                Task::none()
            }
            Message::SetForceAnalogInput(v) => {
                self.force_analog_input = v;
                Task::none()
            }
            Message::ForceNumericTag(name, val_str) => {
                if let Some(rt) = &mut self.runtime
                    && let Some(tag) = rt.tags.get_tag(&name)
                {
                    let parsed_val =
                        IecValue::parse_literal(val_str.trim(), Some(tag.data_type)).ok();
                    if let Some(val) = parsed_val {
                        let _ = rt.force(&name, val);
                        self.status_banner =
                            format!("Forced tag '{}' to '{}'", name, val_str.trim());
                    } else {
                        self.status_banner = format!("Invalid numerical format for tag '{}'", name);
                    }
                }
                Task::none()
            }
            Message::PlcTickTimer => {
                match self.execute_plc_scan_batch(self.sim_speed.batch_size()) {
                    Ok(tel) => {
                        if tel.breakpoint_hit {
                            self.sim_running = false;
                            let bp_info = match &tel.hit_breakpoint {
                                Some(ferrite_runtime::Breakpoint::ScanCount(n)) => {
                                    format!("Scan count #{n} reached")
                                }
                                Some(ferrite_runtime::Breakpoint::SymbolTrue(s)) => {
                                    format!("Symbol '{s}' is TRUE")
                                }
                                Some(ferrite_runtime::Breakpoint::Pou(id)) => {
                                    format!("POU '{id}' invoked")
                                }
                                None => "Condition satisfied".to_string(),
                            };
                            self.status_banner = format!(
                                "[!] Breakpoint hit at scan #{} (virtual time {}ms): {}",
                                tel.scan_count, tel.virtual_time_ms, bp_info
                            );
                            self.bottom_dock_tab = BottomDockTab::Diagnostics;
                        }
                    }
                    Err(e) => {
                        self.sim_running = false;
                        self.status_banner = format!("Runtime error: {e}");
                    }
                }
                Task::none()
            }
            Message::SetSimSpeed(speed) => {
                self.sim_speed = speed;
                Task::none()
            }
            Message::RunScenarios => {
                self.execute_all_scenarios();
                self.bottom_dock_tab = BottomDockTab::Diagnostics;
                Task::none()
            }
            Message::IoFilterTextChanged(txt) => {
                self.io_filter_text = txt;
                Task::none()
            }
            Message::IoFilterAreaSelected(area) => {
                self.io_filter_sfc = false;
                self.io_filter_area = area;
                Task::none()
            }
            Message::IoFilterSfcSelected => {
                self.io_filter_sfc = true;
                self.io_filter_area = None;
                Task::none()
            }
            Message::ToggleForceBool(tag_name, addr) => {
                if let Some(rt) = &mut self.runtime {
                    let cur = rt
                        .process_image
                        .read(addr, IecType::Bool)
                        .unwrap_or(IecValue::Bool(false));
                    let next = match cur {
                        IecValue::Bool(b) => IecValue::Bool(!b),
                        _ => IecValue::Bool(true),
                    };
                    let _ = rt.force(&tag_name, next);
                }
                Task::none()
            }
            Message::ForceValInputChanged(tag_name, val_str) => {
                if let Some(rt) = &mut self.runtime
                    && let Ok(parsed) = IecValue::parse_literal(&val_str, None)
                {
                    let _ = rt.force(&tag_name, parsed);
                }
                Task::none()
            }
            Message::ToggleHalEnabled => {
                self.hal_enabled = !self.hal_enabled;
                Task::none()
            }
            Message::MockGpioPinToggled(bcm) => {
                let cur = self
                    .hal_driver
                    .pin_levels()
                    .get(&bcm)
                    .copied()
                    .unwrap_or(false);
                let _ = self.hal_driver.set_mock_input(bcm, !cur);
                Task::none()
            }
            Message::ToggleModbusServer => {
                self.toggle_modbus_server();
                Task::none()
            }
            Message::ModbusPortChanged(p_str) => {
                self.modbus_port_input = p_str.clone();
                if let Ok(p) = p_str.trim().parse::<u16>() {
                    self.modbus_port = p;
                }
                Task::none()
            }
            Message::TestModbusPing => {
                self.test_modbus_ping();
                Task::none()
            }
            Message::ToggleProfibusMaster => {
                self.toggle_profibus_master();
                Task::none()
            }
            Message::ProfibusToggleSlaveOnline(station) => {
                self.profibus_toggle_slave_online(station);
                Task::none()
            }
            Message::ProfibusInjectFcsError(station) => {
                self.profibus_inject_fcs_error(station);
                Task::none()
            }
            Message::ProfibusReadDiagnostics(station) => {
                self.profibus_read_diagnostics(station);
                Task::none()
            }
            Message::ProfibusRefreshPorts => {
                self.profibus_ports = list_available_ports();
                self.profibus_last_log = Some(format!(
                    "Detected {} serial port(s).",
                    self.profibus_ports.len()
                ));
                Task::none()
            }
            Message::ProfibusSelectTarget(target) => {
                self.profibus_target = target;
                Task::none()
            }
            Message::ProfibusSelectBaud(choice) => {
                self.profibus_baud_choice = choice;
                Task::none()
            }
            Message::ProfibusStartScan => {
                self.profibus_start_scan();
                Task::none()
            }
            Message::ProfibusAutoConnect => {
                self.profibus_auto_connect();
                Task::none()
            }
            Message::ProfibusUiPoll => {
                self.profibus_poll_scan_result();
                Task::none()
            }
            Message::AcknowledgeAlarm(id) => {
                if let Some(rt) = &mut self.runtime {
                    rt.acknowledge_alarm(&id);
                }
                Task::none()
            }
            Message::AcknowledgeAllAlarms => {
                if let Some(rt) = &mut self.runtime {
                    rt.acknowledge_all_alarms();
                }
                Task::none()
            }
            Message::TrendTogglePause => {
                self.trend_plotter.toggle_pause();
                Task::none()
            }
            Message::TrendClear => {
                self.trend_plotter.clear_all();
                Task::none()
            }
            Message::TrendToggleChannel(ch) => {
                if let Some(c) = self.trend_plotter.channels.get_mut(&ch) {
                    c.enabled = !c.enabled;
                }
                Task::none()
            }
            Message::TrendSetWindow(secs) => {
                self.trend_plotter.time_window_s = secs.clamp(5.0, 300.0);
                Task::none()
            }
            Message::TraceTagsInputChanged(s) => {
                self.trace_tags_input = s;
                Task::none()
            }
            Message::TraceCapacityInputChanged(s) => {
                self.trace_capacity_input = s;
                Task::none()
            }
            Message::TraceStart => {
                let cap = self
                    .trace_capacity_input
                    .trim()
                    .parse::<usize>()
                    .unwrap_or(100);
                if let Some(rt) = &mut self.runtime {
                    let tag_names: Vec<&str> = self
                        .trace_tags_input
                        .split([',', ' ', ';'])
                        .map(|s| s.trim())
                        .filter(|s| !s.is_empty())
                        .collect();
                    let tag_ids: Vec<ferrite_core::tag_table::TagId> = tag_names
                        .iter()
                        .filter_map(|name| rt.tags.tag_id(name))
                        .collect();
                    if !tag_ids.is_empty() {
                        rt.configure_trace(&tag_ids, cap);
                        self.trace_active = true;
                        self.status_banner = format!(
                            "In-scan trace started ({} tags, capacity {})",
                            tag_ids.len(),
                            cap
                        );
                    } else {
                        self.status_banner =
                            "No matching tag names found for in-scan trace".to_string();
                    }
                }
                Task::none()
            }
            Message::TraceStop => {
                if let Some(rt) = &mut self.runtime {
                    rt.configure_trace(&[], 0);
                }
                self.trace_active = false;
                self.status_banner = "In-scan trace stopped".to_string();
                Task::none()
            }
            Message::TraceDrain => {
                if let Some(rt) = &mut self.runtime {
                    let drained = rt.drain_trace();
                    let count = drained.len();
                    self.trace_drained_samples.extend(drained);
                    if self.trace_drained_samples.len() > 500 {
                        let excess = self.trace_drained_samples.len() - 500;
                        self.trace_drained_samples.drain(0..excess);
                    }
                    self.status_banner = format!("Drained {count} in-scan trace samples");
                }
                Task::none()
            }
            Message::TraceClear => {
                self.trace_drained_samples.clear();
                if let Some(rt) = &mut self.runtime {
                    let _ = rt.drain_trace();
                }
                self.status_banner = "In-scan trace buffer cleared".to_string();
                Task::none()
            }
            Message::ToggleForceTag(tag_name) => {
                if let Some(rt) = &mut self.runtime
                    && let Some(tag) = rt.tags.get_tag(&tag_name)
                {
                    if tag.forced.is_some() && tag.data_type != IecType::Bool {
                        let _ = rt.unforce(&tag_name);
                        self.status_banner = format!("Unforced '{}'", tag_name);
                    } else {
                        match tag.data_type {
                            IecType::Bool => {
                                let cur = rt
                                    .read_value(&tag_name)
                                    .ok()
                                    .and_then(|v| v.as_bool().ok())
                                    .unwrap_or(false);
                                let next = IecValue::Bool(!cur);
                                let _ = rt.force(&tag_name, next);
                            }
                            _ => {
                                if !self.force_analog_input.trim().is_empty() {
                                    let val_str = self.force_analog_input.clone();
                                    let parsed_val = IecValue::parse_literal(
                                        val_str.trim(),
                                        Some(tag.data_type),
                                    )
                                    .ok();
                                    if let Some(val) = parsed_val {
                                        let _ = rt.force(&tag_name, val);
                                        self.status_banner = format!(
                                            "Forced tag '{}' to '{}'",
                                            tag_name,
                                            val_str.trim()
                                        );
                                    } else {
                                        self.status_banner =
                                            format!("Invalid numeric value for '{}'", tag_name);
                                    }
                                } else {
                                    let cur = rt
                                        .read_value(&tag_name)
                                        .unwrap_or_else(|_| tag.initial_value.clone());
                                    let _ = rt.force(&tag_name, cur);
                                    self.status_banner =
                                        format!("Forced tag '{}' to current value", tag_name);
                                }
                            }
                        }
                    }
                }
                Task::none()
            }
            Message::DigitalTwinToggleElement(id) => self.update(Message::TwinRuntimePress(id)),
            Message::OpenDigitalTwinWindow => {
                if self.digital_twin_window_id.is_none() {
                    let (id, open_task) = iced::window::open(iced::window::Settings {
                        size: iced::Size::new(1240.0, 820.0),
                        min_size: Some(iced::Size::new(820.0, 560.0)),
                        exit_on_close_request: false,
                        icon: crate::app_window_icon(),
                        ..Default::default()
                    });
                    self.digital_twin_window_id = Some(id);
                    self.show_digital_twin_window = true;
                    open_task.map(|_| Message::None)
                } else {
                    Task::none()
                }
            }
            Message::CloseDigitalTwinWindow => {
                if let Some(held_id) = self.digital_twin_workspace.active_momentary_id.take() {
                    self.release_twin_momentary_button(held_id);
                }
                self.show_digital_twin_window = false;
                if let Some(id) = self.digital_twin_window_id.take() {
                    iced::window::close(id)
                } else {
                    Task::none()
                }
            }
            Message::TwinSetMode(mode) => {
                self.digital_twin_workspace.mode = mode;
                match mode {
                    TwinMode::Runtime => {
                        self.digital_twin_workspace.selected_id = None;
                        self.digital_twin_workspace.drag_target_id = None;
                        self.digital_twin_workspace.drag_start_mouse = None;
                        self.digital_twin_workspace.active_resize = None;
                        self.digital_twin_workspace.active_rotate_id = None;
                        self.digital_twin_workspace.context_menu = None;
                        self.digital_twin_workspace.inspector_open_for = None;
                        if self.runtime.is_none() {
                            self.recompile_runtime();
                        }
                        self.sim_running = self.runtime.is_some();
                    }
                    TwinMode::Edit => {
                        if let Some(held_id) =
                            self.digital_twin_workspace.active_momentary_id.take()
                        {
                            self.release_twin_momentary_button(held_id);
                        }
                        self.sim_running = false;
                    }
                }
                Task::none()
            }
            Message::TwinSaveToProject => {
                let root = self.project.root_dir.clone();
                match self.digital_twin_workspace.save_to_project(&root) {
                    Ok(()) => {
                        self.status_banner = self
                            .ui_lang
                            .tr(
                                "Digital Twin layout saved to sim/digital_twin.json.",
                                "Schéma du Jumeau Numérique enregistré dans sim/digital_twin.json.",
                            )
                            .to_string();
                    }
                    Err(e) => {
                        self.status_banner = format!("Failed to save Digital Twin: {e}");
                    }
                }
                Task::none()
            }
            Message::TwinResetStarter => {
                if self.digital_twin_workspace.mode == TwinMode::Edit {
                    self.digital_twin_workspace = DigitalTwinWorkspace::with_starter_plant();
                    self.modified = true;
                }
                Task::none()
            }
            Message::TwinClearAll => {
                if self.digital_twin_workspace.mode == TwinMode::Edit {
                    self.digital_twin_workspace.elements.clear();
                    self.digital_twin_workspace.selected_id = None;
                    self.digital_twin_workspace.context_menu = None;
                    self.digital_twin_workspace.inspector_open_for = None;
                    self.modified = true;
                }
                Task::none()
            }
            Message::TwinToggleSnapGrid => {
                self.digital_twin_workspace.snap_to_grid =
                    !self.digital_twin_workspace.snap_to_grid;
                Task::none()
            }
            Message::TwinSpawnElement(kind) => {
                if self.digital_twin_workspace.mode == TwinMode::Edit {
                    let offset = (self.digital_twin_workspace.elements.len() % 8) as f32 * 24.0;
                    self.digital_twin_workspace
                        .spawn_element_at(kind, Some((160.0 + offset, 140.0 + offset)));
                    self.digital_twin_workspace
                        .sync_color_picker_from_selected();
                    self.modified = true;
                }
                Task::none()
            }
            Message::TwinCanvasMouseDown {
                pos: (mx, my),
                right_button,
            } => {
                if self.digital_twin_workspace.mode == TwinMode::Runtime {
                    if !right_button {
                        let mut indices: Vec<usize> =
                            (0..self.digital_twin_workspace.elements.len()).collect();
                        indices.sort_by_key(|&idx| {
                            std::cmp::Reverse(self.digital_twin_workspace.elements[idx].z_index)
                        });
                        for idx in indices {
                            if self.digital_twin_workspace.elements[idx].contains_point(mx, my) {
                                let id = self.digital_twin_workspace.elements[idx].id;
                                return ControlFlow::Break(self.update(Message::TwinRuntimePress(id)));
                            }
                        }
                    }
                    return ControlFlow::Break(Task::none());
                }

                // Edit Mode
                let mut indices: Vec<usize> =
                    (0..self.digital_twin_workspace.elements.len()).collect();
                indices.sort_by_key(|&idx| {
                    std::cmp::Reverse(self.digital_twin_workspace.elements[idx].z_index)
                });

                if right_button {
                    for idx in indices {
                        if self.digital_twin_workspace.elements[idx].contains_point(mx, my) {
                            let id = self.digital_twin_workspace.elements[idx].id;
                            self.digital_twin_workspace.selected_id = Some(id);
                            if self.digital_twin_workspace.inspector_open_for.is_some() {
                                self.digital_twin_workspace.inspector_open_for = Some(id);
                            }
                            self.digital_twin_workspace.context_menu = Some(((mx, my).into(), id));
                            self.digital_twin_workspace
                                .sync_color_picker_from_selected();
                            return ControlFlow::Break(Task::none());
                        }
                    }
                    self.digital_twin_workspace.context_menu = None;
                    return ControlFlow::Break(Task::none());
                }

                // Left click in Edit Mode
                self.digital_twin_workspace.context_menu = None;

                // First check rotation & resize handles of currently selected element
                if let Some(sel_id) = self.digital_twin_workspace.selected_id
                    && let Some(elem) = self
                        .digital_twin_workspace
                        .elements
                        .iter()
                        .find(|e| e.id == sel_id)
                {
                    if elem.hit_test_rotation_handle(mx, my, 10.0) {
                        self.digital_twin_workspace.active_rotate_id = Some(sel_id);
                        return ControlFlow::Break(Task::none());
                    }
                    let (cx, cy) = elem.center();
                    let hw = elem.size.0 * 0.5;
                    let hh = elem.size.1 * 0.5;
                    let rad = elem.rotation.to_radians();
                    let cos_r = rad.cos();
                    let sin_r = rad.sin();
                    let corners = [
                        (ResizeHandle::TopLeft, -hw, -hh),
                        (ResizeHandle::TopRight, hw, -hh),
                        (ResizeHandle::BottomLeft, -hw, hh),
                        (ResizeHandle::BottomRight, hw, hh),
                    ];
                    for (handle, lx, ly) in corners {
                        let hx = cx + lx * cos_r - ly * sin_r;
                        let hy = cy + lx * sin_r + ly * cos_r;
                        let dx = mx - hx;
                        let dy = my - hy;
                        if dx * dx + dy * dy <= 100.0 {
                            self.digital_twin_workspace.active_resize = Some(ActiveResize {
                                elem_id: sel_id,
                                handle,
                                start_pos: elem.position,
                                start_size: elem.size,
                                start_mouse: (mx, my).into(),
                            });
                            return ControlFlow::Break(Task::none());
                        }
                    }
                }

                // Hit-test elements from top z-index to bottom
                for idx in indices {
                    if self.digital_twin_workspace.elements[idx].contains_point(mx, my) {
                        let elem = &self.digital_twin_workspace.elements[idx];
                        let id = elem.id;
                        let pos = elem.position;
                        self.digital_twin_workspace.selected_id = Some(id);
                        if self.digital_twin_workspace.inspector_open_for.is_some() {
                            self.digital_twin_workspace.inspector_open_for = Some(id);
                        }
                        self.digital_twin_workspace.drag_target_id = Some(id);
                        self.digital_twin_workspace.drag_start_mouse = Some((mx, my).into());
                        self.digital_twin_workspace.drag_start_elem_pos = pos;
                        self.digital_twin_workspace
                            .sync_color_picker_from_selected();
                        return ControlFlow::Break(Task::none());
                    }
                }

                self.digital_twin_workspace.selected_id = None;
                Task::none()
            }
            Message::TwinCanvasMouseMove((mx, my)) => {
                if self.digital_twin_workspace.mode != TwinMode::Edit {
                    return ControlFlow::Break(Task::none());
                }

                let snap = self.digital_twin_workspace.snap_to_grid;
                let grid_size = self.digital_twin_workspace.grid_size.max(1.0);

                if let Some(rot_id) = self.digital_twin_workspace.active_rotate_id {
                    if let Some(elem) = self
                        .digital_twin_workspace
                        .elements
                        .iter_mut()
                        .find(|e| e.id == rot_id)
                    {
                        let (cx, cy) = elem.center();
                        let angle_deg = (my - cy).atan2(mx - cx).to_degrees() + 90.0;
                        let normalized = angle_deg.rem_euclid(360.0);
                        elem.rotation = if snap {
                            ((normalized / 15.0).round() * 15.0).rem_euclid(360.0)
                        } else {
                            normalized
                        };
                        self.modified = true;
                    }
                } else if let Some(resize) = self.digital_twin_workspace.active_resize {
                    if let Some(elem) = self
                        .digital_twin_workspace
                        .elements
                        .iter_mut()
                        .find(|e| e.id == resize.elem_id)
                    {
                        let dx = mx - resize.start_mouse.x;
                        let dy = my - resize.start_mouse.y;
                        let rad = -elem.rotation.to_radians();
                        let ldx = dx * rad.cos() - dy * rad.sin();
                        let ldy = dx * rad.sin() + dy * rad.cos();
                        let min_h = if matches!(
                            elem.element_type,
                            ElementKind::BasicShape(ferrite_twin::ShapeType::Line)
                                | ElementKind::Pipe
                        ) {
                            4.0
                        } else {
                            16.0
                        };
                        let mut new_x = resize.start_pos.0;
                        let mut new_y = resize.start_pos.1;
                        let (mut new_w, mut new_h) = match resize.handle {
                            ResizeHandle::BottomRight => (
                                (resize.start_size.0 + ldx).max(16.0),
                                (resize.start_size.1 + ldy).max(min_h),
                            ),
                            ResizeHandle::TopRight => {
                                let w = (resize.start_size.0 + ldx).max(16.0);
                                let h = (resize.start_size.1 - ldy).max(min_h);
                                new_y = resize.start_pos.1 + (resize.start_size.1 - h);
                                (w, h)
                            }
                            ResizeHandle::BottomLeft => {
                                let w = (resize.start_size.0 - ldx).max(16.0);
                                let h = (resize.start_size.1 + ldy).max(min_h);
                                new_x = resize.start_pos.0 + (resize.start_size.0 - w);
                                (w, h)
                            }
                            ResizeHandle::TopLeft => {
                                let w = (resize.start_size.0 - ldx).max(16.0);
                                let h = (resize.start_size.1 - ldy).max(min_h);
                                new_x = resize.start_pos.0 + (resize.start_size.0 - w);
                                new_y = resize.start_pos.1 + (resize.start_size.1 - h);
                                (w, h)
                            }
                        };
                        if matches!(
                            elem.element_type,
                            ElementKind::BasicShape(
                                ferrite_twin::ShapeType::Square | ferrite_twin::ShapeType::Circle
                            )
                        ) {
                            let side = new_w.max(new_h);
                            new_w = side;
                            new_h = side;
                        }
                        elem.position = (new_x.max(0.0), new_y.max(0.0));
                        elem.size = (new_w, new_h);
                        self.modified = true;
                    }
                } else if let (Some(drag_id), Some(start_mouse)) = (
                    self.digital_twin_workspace.drag_target_id,
                    self.digital_twin_workspace.drag_start_mouse,
                ) {
                    let start_pos = self.digital_twin_workspace.drag_start_elem_pos;
                    if let Some(elem) = self
                        .digital_twin_workspace
                        .elements
                        .iter_mut()
                        .find(|e| e.id == drag_id)
                    {
                        let mut nx = (start_pos.0 + (mx - start_mouse.x)).max(0.0);
                        let mut ny = (start_pos.1 + (my - start_mouse.y)).max(0.0);
                        if snap {
                            nx = (nx / grid_size).round() * grid_size;
                            ny = (ny / grid_size).round() * grid_size;
                        }
                        elem.position = (nx, ny);
                        self.modified = true;
                    }
                }
                Task::none()
            }
            Message::TwinCanvasMouseUp => {
                if self.digital_twin_workspace.mode == TwinMode::Runtime {
                    if let Some(held_id) = self.digital_twin_workspace.active_momentary_id.take() {
                        self.release_twin_momentary_button(held_id);
                    }
                } else {
                    self.digital_twin_workspace.drag_target_id = None;
                    self.digital_twin_workspace.drag_start_mouse = None;
                    self.digital_twin_workspace.active_resize = None;
                    self.digital_twin_workspace.active_rotate_id = None;
                }
                Task::none()
            }
            Message::TwinContextAction { action, id } => {
                if self.digital_twin_workspace.mode != TwinMode::Edit {
                    return ControlFlow::Break(Task::none());
                }
                self.digital_twin_workspace.context_menu = None;
                match action.as_str() {
                    "parameters" => {
                        self.digital_twin_workspace.selected_id = Some(id);
                        self.digital_twin_workspace.inspector_open_for = Some(id);
                        self.digital_twin_workspace
                            .sync_color_picker_from_selected();
                    }
                    "duplicate" => {
                        if let Some(orig) = self
                            .digital_twin_workspace
                            .elements
                            .iter()
                            .find(|e| e.id == id)
                            .cloned()
                        {
                            let max_existing = self
                                .digital_twin_workspace
                                .elements
                                .iter()
                                .map(|e| e.id)
                                .max()
                                .unwrap_or(0);
                            if self.digital_twin_workspace.next_id <= max_existing {
                                self.digital_twin_workspace.next_id = max_existing;
                            }
                            self.digital_twin_workspace.next_id =
                                self.digital_twin_workspace.next_id.saturating_add(1);
                            let new_id = self.digital_twin_workspace.next_id;
                            let mut dup = orig;
                            dup.id = new_id;
                            dup.label = format!("{} (Copy)", dup.label);
                            dup.position = (dup.position.0 + 24.0, dup.position.1 + 24.0);
                            dup.z_index = self.digital_twin_workspace.elements.len();
                            self.digital_twin_workspace.elements.push(dup);
                            self.digital_twin_workspace.selected_id = Some(new_id);
                            if self.digital_twin_workspace.inspector_open_for.is_some() {
                                self.digital_twin_workspace.inspector_open_for = Some(new_id);
                            }
                            self.digital_twin_workspace
                                .sync_color_picker_from_selected();
                            self.modified = true;
                        }
                    }
                    "rotate" | "rotate_cw" => {
                        if let Some(elem) = self
                            .digital_twin_workspace
                            .elements
                            .iter_mut()
                            .find(|e| e.id == id)
                        {
                            elem.rotation = (elem.rotation + 90.0).rem_euclid(360.0);
                            self.modified = true;
                        }
                    }
                    "rotate_ccw" => {
                        if let Some(elem) = self
                            .digital_twin_workspace
                            .elements
                            .iter_mut()
                            .find(|e| e.id == id)
                        {
                            elem.rotation = (elem.rotation - 90.0).rem_euclid(360.0);
                            self.modified = true;
                        }
                    }
                    "front" | "bring_front" => {
                        let max_z = self
                            .digital_twin_workspace
                            .elements
                            .iter()
                            .map(|e| e.z_index)
                            .max()
                            .unwrap_or(0);
                        if let Some(pos) = self
                            .digital_twin_workspace
                            .elements
                            .iter()
                            .position(|e| e.id == id)
                        {
                            let mut elem = self.digital_twin_workspace.elements.remove(pos);
                            elem.z_index = max_z + 1;
                            self.digital_twin_workspace.elements.push(elem);
                            self.modified = true;
                        }
                    }
                    "back" | "send_back" => {
                        for e in &mut self.digital_twin_workspace.elements {
                            e.z_index += 1;
                        }
                        if let Some(pos) = self
                            .digital_twin_workspace
                            .elements
                            .iter()
                            .position(|e| e.id == id)
                        {
                            let mut elem = self.digital_twin_workspace.elements.remove(pos);
                            elem.z_index = 0;
                            self.digital_twin_workspace.elements.insert(0, elem);
                            self.modified = true;
                        }
                    }
                    "delete" => {
                        self.digital_twin_workspace.elements.retain(|e| e.id != id);
                        if self.digital_twin_workspace.selected_id == Some(id) {
                            self.digital_twin_workspace.selected_id = None;
                        }
                        if self.digital_twin_workspace.inspector_open_for == Some(id) {
                            self.digital_twin_workspace.inspector_open_for = None;
                        }
                        self.modified = true;
                    }
                    _ => {}
                }
                Task::none()
            }
            Message::TwinCloseContextMenu => {
                self.digital_twin_workspace.context_menu = None;
                Task::none()
            }
            Message::TwinOpenInspector(id) => {
                self.digital_twin_workspace.selected_id = Some(id);
                self.digital_twin_workspace.inspector_open_for = Some(id);
                self.digital_twin_workspace.context_menu = None;
                self.digital_twin_workspace
                    .sync_color_picker_from_selected();
                Task::none()
            }
            Message::TwinCloseInspector => {
                self.digital_twin_workspace.inspector_open_for = None;
                Task::none()
            }
            Message::TwinSetLabel(id, label) => {
                if let Some(elem) = self
                    .digital_twin_workspace
                    .elements
                    .iter_mut()
                    .find(|e| e.id == id)
                {
                    elem.label = label;
                    self.modified = true;
                }
                Task::none()
            }
            Message::TwinSetPositionX(id, val_str) => {
                if let Ok(v) = val_str.trim().parse::<f32>()
                    && let Some(elem) = self
                        .digital_twin_workspace
                        .elements
                        .iter_mut()
                        .find(|e| e.id == id)
                {
                    elem.position.0 = v.max(0.0);
                    self.modified = true;
                }
                Task::none()
            }
            Message::TwinSetPositionY(id, val_str) => {
                if let Ok(v) = val_str.trim().parse::<f32>()
                    && let Some(elem) = self
                        .digital_twin_workspace
                        .elements
                        .iter_mut()
                        .find(|e| e.id == id)
                {
                    elem.position.1 = v.max(0.0);
                    self.modified = true;
                }
                Task::none()
            }
            Message::TwinSetWidth(id, val_str) => {
                if let Ok(v) = val_str.trim().parse::<f32>()
                    && let Some(elem) = self
                        .digital_twin_workspace
                        .elements
                        .iter_mut()
                        .find(|e| e.id == id)
                {
                    let clamped = v.max(8.0);
                    elem.size.0 = clamped;
                    if matches!(
                        elem.element_type,
                        ElementKind::BasicShape(
                            ferrite_twin::ShapeType::Square | ferrite_twin::ShapeType::Circle
                        )
                    ) {
                        elem.size.1 = clamped;
                    }
                    self.modified = true;
                }
                Task::none()
            }
            Message::TwinSetHeight(id, val_str) => {
                if let Ok(v) = val_str.trim().parse::<f32>()
                    && let Some(elem) = self
                        .digital_twin_workspace
                        .elements
                        .iter_mut()
                        .find(|e| e.id == id)
                {
                    let clamped = v.max(4.0);
                    elem.size.1 = clamped;
                    if matches!(
                        elem.element_type,
                        ElementKind::BasicShape(
                            ferrite_twin::ShapeType::Square | ferrite_twin::ShapeType::Circle
                        )
                    ) {
                        elem.size.0 = clamped;
                    }
                    self.modified = true;
                }
                Task::none()
            }
            Message::TwinSetRotation(id, deg) => {
                if let Some(elem) = self
                    .digital_twin_workspace
                    .elements
                    .iter_mut()
                    .find(|e| e.id == id)
                {
                    elem.rotation = deg.rem_euclid(360.0);
                    self.modified = true;
                }
                Task::none()
            }
            Message::TwinSetButtonMode(id, mode) => {
                if let Some(elem) = self
                    .digital_twin_workspace
                    .elements
                    .iter_mut()
                    .find(|e| e.id == id)
                {
                    elem.button_mode = mode;
                    self.modified = true;
                }
                Task::none()
            }
            Message::TwinToggleBinding(id, enabled) => {
                let default_var = self
                    .project
                    .global_tags
                    .tags
                    .first()
                    .map(|t| t.name.clone())
                    .unwrap_or_else(|| "%IX0.0".to_string());
                if let Some(elem) = self
                    .digital_twin_workspace
                    .elements
                    .iter_mut()
                    .find(|e| e.id == id)
                {
                    if enabled {
                        if elem.binding.is_none() {
                            let default_access = match elem.element_type {
                                ElementKind::PushButton | ElementKind::Switch => {
                                    AccessMode::ReadWrite
                                }
                                _ => AccessMode::ReadOnly,
                            };
                            elem.binding = Some(VariableBinding {
                                variable_id: default_var,
                                access_mode: default_access,
                                active_color: [16, 185, 129, 255],
                                inactive_color: elem.base_color,
                                blink: None,
                            });
                        }
                    } else {
                        elem.binding = None;
                    }
                    self.modified = true;
                }
                self.digital_twin_workspace
                    .sync_color_picker_from_selected();
                Task::none()
            }
            Message::TwinSetVariable(id, var_id) => {
                if let Some(elem) = self
                    .digital_twin_workspace
                    .elements
                    .iter_mut()
                    .find(|e| e.id == id)
                    && let Some(ref mut binding) = elem.binding
                {
                    binding.variable_id = var_id;
                    self.modified = true;
                }
                Task::none()
            }
            Message::TwinSetAccessMode(id, access_mode) => {
                if let Some(elem) = self
                    .digital_twin_workspace
                    .elements
                    .iter_mut()
                    .find(|e| e.id == id)
                    && let Some(ref mut binding) = elem.binding
                {
                    binding.access_mode = access_mode;
                    self.modified = true;
                }
                Task::none()
            }
            Message::TwinSelectColorTarget(target) => {
                self.digital_twin_workspace.active_color_target = target;
                self.digital_twin_workspace
                    .sync_color_picker_from_selected();
                Task::none()
            }
            Message::TwinPickColorSv(s, v) => {
                self.digital_twin_workspace.hsv_state.1 = s.clamp(0.0, 1.0);
                self.digital_twin_workspace.hsv_state.2 = v.clamp(0.0, 1.0);
                let (h, s, v) = self.digital_twin_workspace.hsv_state;
                let rgba = hsv_to_rgb(h, s, v, 255);
                self.digital_twin_workspace
                    .apply_color_to_selected_keep_hsv(rgba);
                self.modified = true;
                Task::none()
            }
            Message::TwinPickColorHue(h) => {
                self.digital_twin_workspace.hsv_state.0 = h.clamp(0.0, 360.0);
                let (h, s, v) = self.digital_twin_workspace.hsv_state;
                let rgba = hsv_to_rgb(h, s, v, 255);
                self.digital_twin_workspace
                    .apply_color_to_selected_keep_hsv(rgba);
                self.modified = true;
                Task::none()
            }
            Message::TwinSetColorRgb(r, g, b) => {
                self.digital_twin_workspace
                    .apply_color_to_selected([r, g, b, 255]);
                self.modified = true;
                Task::none()
            }
            Message::TwinSetColorHex(hex_str) => {
                self.digital_twin_workspace.hex_input = hex_str.clone();
                if let Some(rgba) = hex_to_rgb(&hex_str, 255) {
                    self.digital_twin_workspace.apply_color_to_selected(rgba);
                    self.modified = true;
                }
                Task::none()
            }
            Message::TwinToggleBlink(id, enabled) => {
                if let Some(elem) = self
                    .digital_twin_workspace
                    .elements
                    .iter_mut()
                    .find(|e| e.id == id)
                    && let Some(ref mut binding) = elem.binding
                {
                    if enabled {
                        if let Some(ref mut bl) = binding.blink {
                            bl.enabled = true;
                        } else {
                            binding.blink = Some(BlinkConfig {
                                enabled: true,
                                trigger_state: true,
                                interval_ms: 500,
                            });
                        }
                    } else if let Some(ref mut bl) = binding.blink {
                        bl.enabled = false;
                    }
                    self.modified = true;
                }
                Task::none()
            }
            Message::TwinSetBlinkTrigger(id, trigger_state) => {
                if let Some(elem) = self
                    .digital_twin_workspace
                    .elements
                    .iter_mut()
                    .find(|e| e.id == id)
                    && let Some(ref mut binding) = elem.binding
                    && let Some(ref mut bl) = binding.blink
                {
                    bl.trigger_state = trigger_state;
                    self.modified = true;
                }
                Task::none()
            }
            Message::TwinSetBlinkInterval(id, interval_ms) => {
                if let Some(elem) = self
                    .digital_twin_workspace
                    .elements
                    .iter_mut()
                    .find(|e| e.id == id)
                    && let Some(ref mut binding) = elem.binding
                    && let Some(ref mut bl) = binding.blink
                {
                    bl.interval_ms = interval_ms.max(50);
                    self.modified = true;
                }
                Task::none()
            }
            Message::TwinRuntimePress(id) => {
                if self.digital_twin_workspace.mode != TwinMode::Runtime {
                    return ControlFlow::Break(Task::none());
                }
                if let Some(elem) = self
                    .digital_twin_workspace
                    .elements
                    .iter()
                    .find(|e| e.id == id)
                    .cloned()
                    && let Some(ref binding) = elem.binding
                    && binding.access_mode == AccessMode::ReadWrite
                {
                    if matches!(elem.element_type, ElementKind::PushButton)
                        && elem.button_mode == ButtonActionMode::Momentary
                    {
                        self.digital_twin_workspace.active_momentary_id = Some(id);
                        self.write_twin_bool_variable(&binding.variable_id, true);
                    } else {
                        let cur_val = if let Ok(lock) = self.shared_io.read() {
                            lock.values
                                .get(&binding.variable_id)
                                .and_then(|v| v.as_bool().ok())
                                .unwrap_or(false)
                        } else {
                            false
                        };
                        self.write_twin_bool_variable(&binding.variable_id, !cur_val);
                    }
                }
                Task::none()
            }
            Message::TwinRuntimeRelease(id) => {
                self.release_twin_momentary_button(id);
                Task::none()
            }
            other => return ControlFlow::Continue(other),
        };
        ControlFlow::Break(task)
    }
}
