//! Deterministic PROFIBUS DP-V0/DP-V1 master state machine and simulated virtual bus.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::config::{MIN_DP_DIAG_LEN, ProfibusMasterConfig, ProfibusSlaveConfig};
use crate::error::ProfibusError;
use crate::frame::{
    DPV1_FN_ERR_MASK, DPV1_FN_READ, DPV1_FN_WRITE, FC_REQUEST_DATA_EXCHANGE, FC_REQUEST_FDL_STATUS,
    FC_REQUEST_SRD_HIGH, FC_RESPONSE_DATA_EXCHANGE, FC_RESPONSE_FDL_STATUS_OK, FC_RESPONSE_OK,
    FdlFrame, SAP_CHK_CFG, SAP_DPV1_MSAC1, SAP_GET_CFG, SAP_SET_PRM, SAP_SLAVE_DIAG,
};
use crate::gsd::{GsdDevice, decode_dp_config_bytes};

/// High-level PROFIBUS DP master operating state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MasterState {
    Unconfigured,
    Offline,
    Clear,
    Operate,
    BusFault,
}

/// Root cause recorded when a slave enters [`SlaveState::Faulted`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BusFaultReason {
    GsdValidationFailed,
    ParameterizationRejected,
    ConfigurationMismatch,
    WatchdogTimeout,
    SlaveDropout,
    FrameCrcError,
    TransportError,
}

/// Per-slave connection lifecycle state (DP-V0 startup + supervision + recovery).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlaveState {
    Offline,
    GsdValidated,
    Parameterized,
    Configured,
    DataExchange,
    Faulted(BusFaultReason),
    Recovering,
}

impl SlaveState {
    pub fn is_ok(self) -> bool {
        matches!(self, Self::DataExchange)
    }

    pub fn is_faulted(self) -> bool {
        matches!(self, Self::Faulted(_))
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Offline => "Offline",
            Self::GsdValidated => "GSD Valid",
            Self::Parameterized => "Parameterized",
            Self::Configured => "Configured",
            Self::DataExchange => "DataExchange",
            Self::Faulted(BusFaultReason::GsdValidationFailed) => "Fault: GSD",
            Self::Faulted(BusFaultReason::ParameterizationRejected) => "Fault: Prm",
            Self::Faulted(BusFaultReason::ConfigurationMismatch) => "Fault: Cfg",
            Self::Faulted(BusFaultReason::WatchdogTimeout) => "Fault: Watchdog",
            Self::Faulted(BusFaultReason::SlaveDropout) => "Fault: Dropout",
            Self::Faulted(BusFaultReason::FrameCrcError) => "Fault: FCS/CRC",
            Self::Faulted(BusFaultReason::TransportError) => "Fault: Transport",
            Self::Recovering => "Recovering",
        }
    }
}

/// Standard 6-byte DP-V0 `Slave_Diag` header plus optional extended diagnostic bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DpDiagnostics {
    pub station_status_1: u8,
    pub station_status_2: u8,
    pub station_status_3: u8,
    pub master_addr: u8,
    pub ident_number: u16,
    pub ext_diag: Vec<u8>,
}

impl DpDiagnostics {
    pub fn has_station_non_existent(&self) -> bool {
        (self.station_status_1 & 0x01) != 0
    }

    pub fn has_cfg_fault(&self) -> bool {
        (self.station_status_1 & 0x04) != 0
    }

    pub fn has_ext_diag(&self) -> bool {
        (self.station_status_1 & 0x08) != 0
    }

    pub fn has_prm_fault(&self) -> bool {
        (self.station_status_1 & 0x20) != 0
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(MIN_DP_DIAG_LEN + self.ext_diag.len());
        let id = self.ident_number.to_be_bytes();
        out.push(self.station_status_1);
        out.push(self.station_status_2);
        out.push(self.station_status_3);
        out.push(self.master_addr);
        out.push(id[0]);
        out.push(id[1]);
        out.extend_from_slice(&self.ext_diag);
        out
    }

    pub fn decode(data: &[u8]) -> Result<Self, ProfibusError> {
        if data.len() < MIN_DP_DIAG_LEN {
            return Err(ProfibusError::FrameTooShort {
                got: data.len(),
                min: MIN_DP_DIAG_LEN,
            });
        }
        Ok(Self {
            station_status_1: data[0],
            station_status_2: data[1],
            station_status_3: data[2],
            master_addr: data[3],
            ident_number: u16::from_be_bytes([data[4], data[5]]),
            ext_diag: data[MIN_DP_DIAG_LEN..].to_vec(),
        })
    }
}

/// Acyclic DP-V0 diagnostics / DP-V1 parameter request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcyclicRequest {
    ReadDiagnostics {
        station: u8,
    },
    ReadParameter {
        station: u8,
        slot: u8,
        index: u8,
        length: u8,
    },
    WriteParameter {
        station: u8,
        slot: u8,
        index: u8,
        data: Vec<u8>,
    },
}

/// Acyclic DP-V0 / DP-V1 response returned by [`ProfibusDpMaster::execute_acyclic`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcyclicResponse {
    Diagnostics(DpDiagnostics),
    ParameterData {
        slot: u8,
        index: u8,
        data: Vec<u8>,
    },
    WriteAck {
        slot: u8,
        index: u8,
    },
}

/// Transport boundary separating the PROFIBUS DP state machine from physical or simulated media.
pub trait ProfibusTransport {
    /// Sends one encoded FDL request frame and returns the raw encoded FDL response frame.
    fn exchange_frame(&mut self, request: &[u8]) -> Result<Vec<u8>, ProfibusError>;
}

/// Snapshot of a single slave's runtime status and latest cyclic buffers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlaveRuntimeStatus {
    pub name: String,
    pub station_address: u8,
    pub state: SlaveState,
    pub input_offset: usize,
    pub output_offset: usize,
    pub input_data: Vec<u8>,
    pub output_data: Vec<u8>,
    pub last_ok_ms: u64,
    pub consecutive_errors: u32,
    pub fcs_errors: u64,
    pub dropouts: u64,
    pub last_diag: Option<DpDiagnostics>,
}

/// Summary returned after one deterministic [`ProfibusDpMaster::poll_cycle`] call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusCycleSummary {
    pub master_state: MasterState,
    pub active_slaves: usize,
    pub faulted_slaves: usize,
    pub frame_errors: u64,
    pub bus_fault: bool,
}

/// Simulated PROFIBUS DP slave station attached to [`SimulatedProfibusBus`].
#[derive(Debug, Clone)]
pub struct SimulatedDpSlave {
    pub station_address: u8,
    pub ident_number: u16,
    pub input_data: Vec<u8>,
    pub output_data: Vec<u8>,
    pub expected_cfg_bytes: Vec<u8>,
    pub online: bool,
    pub parameterized: bool,
    pub configured: bool,
    pub watchdog_ms: u64,
    pub master_addr: u8,
    pub cfg_fault: bool,
    pub prm_fault: bool,
    pub ext_diag: Vec<u8>,
    pub parameters: HashMap<(u8, u8), Vec<u8>>,
    pub corrupt_next_fcs: bool,
    pub drop_next_frames: u32,
    pub corrupt_io_len: Option<usize>,
}

impl SimulatedDpSlave {
    pub fn from_config(cfg: &ProfibusSlaveConfig, expected_cfg_bytes: Vec<u8>) -> Self {
        let mut parameters = HashMap::new();
        // Seed default readable DP-V1 parameters (slot 0, index 1 = device firmware tag)
        parameters.insert((0, 1), b"FERRITE-RIO-V1".to_vec());
        parameters.insert((0, 2), cfg.ident_number.to_be_bytes().to_vec());
        Self {
            station_address: cfg.station_address,
            ident_number: cfg.ident_number,
            input_data: vec![0u8; cfg.io_mapping.input_len],
            output_data: vec![0u8; cfg.io_mapping.output_len],
            expected_cfg_bytes,
            online: true,
            parameterized: false,
            configured: false,
            watchdog_ms: cfg.watchdog_ms,
            master_addr: 0,
            cfg_fault: false,
            prm_fault: false,
            ext_diag: Vec::new(),
            parameters,
            corrupt_next_fcs: false,
            drop_next_frames: 0,
            corrupt_io_len: None,
        }
    }

    fn build_diag(&self) -> DpDiagnostics {
        let mut st1 = 0u8;
        if !self.online {
            st1 |= 0x01;
        }
        if !self.configured {
            st1 |= 0x02;
        }
        if self.cfg_fault {
            st1 |= 0x04;
        }
        if !self.ext_diag.is_empty() {
            st1 |= 0x08;
        }
        if self.prm_fault {
            st1 |= 0x20;
        }
        DpDiagnostics {
            station_status_1: st1,
            station_status_2: 0x04 | if self.parameterized { 0x00 } else { 0x01 },
            station_status_3: 0x00,
            master_addr: self.master_addr,
            ident_number: self.ident_number,
            ext_diag: self.ext_diag.clone(),
        }
    }
}

/// Deterministic virtual PROFIBUS DP bus implementing [`ProfibusTransport`].
#[derive(Debug, Default)]
pub struct SimulatedProfibusBus {
    pub slaves: HashMap<u8, SimulatedDpSlave>,
    pub tx_frames: u64,
    pub rx_frames: u64,
}

impl SimulatedProfibusBus {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_slave(&mut self, slave: SimulatedDpSlave) {
        self.slaves.insert(slave.station_address, slave);
    }

    pub fn slave(&self, addr: u8) -> Option<&SimulatedDpSlave> {
        self.slaves.get(&addr)
    }

    pub fn slave_mut(&mut self, addr: u8) -> Option<&mut SimulatedDpSlave> {
        self.slaves.get_mut(&addr)
    }
}

impl ProfibusTransport for SimulatedProfibusBus {
    fn exchange_frame(&mut self, request: &[u8]) -> Result<Vec<u8>, ProfibusError> {
        self.tx_frames = self.tx_frames.saturating_add(1);
        let req = FdlFrame::decode(request)?;

        let (da, sa, fc, dsap, du) = match req {
            FdlFrame::Variable {
                da,
                sa,
                fc,
                dsap,
                du,
                ..
            } => (da, sa, fc, dsap, du),
            FdlFrame::FixedNoData { da, sa, fc } => (da, sa, fc, None, Vec::new()),
            FdlFrame::ShortAck => return Ok(vec![crate::frame::SC]),
        };

        let Some(slave) = self.slaves.get_mut(&da) else {
            return Err(ProfibusError::SlaveOffline(da));
        };
        if !slave.online {
            return Err(ProfibusError::SlaveOffline(da));
        }
        if slave.drop_next_frames > 0 {
            slave.drop_next_frames -= 1;
            return Err(ProfibusError::SlaveOffline(da));
        }

        let resp_frame = match dsap {
            None if fc == FC_REQUEST_FDL_STATUS => FdlFrame::FixedNoData {
                da: sa,
                sa: da,
                fc: FC_RESPONSE_FDL_STATUS_OK,
            },
            Some(SAP_GET_CFG) => FdlFrame::Variable {
                da: sa,
                sa: da,
                fc: FC_RESPONSE_OK,
                dsap: Some(SAP_GET_CFG),
                ssap: Some(SAP_GET_CFG),
                du: slave.expected_cfg_bytes.clone(),
            },
            Some(SAP_SET_PRM) => {
                // Set_Prm payload: [status, wd_fact1, wd_fact2, min_tsdr, ident_hi, ident_lo, group_ident, user_prm...]
                if du.len() < 7 {
                    slave.prm_fault = true;
                    return Err(ProfibusError::Transport(
                        "Set_Prm payload shorter than 7 bytes".to_string(),
                    ));
                }
                let ident = u16::from_be_bytes([du[4], du[5]]);
                if ident != slave.ident_number {
                    slave.prm_fault = true;
                    slave.parameterized = false;
                    return Err(ProfibusError::IdentMismatch {
                        station: da,
                        expected: slave.ident_number,
                        got: ident,
                    });
                }
                slave.prm_fault = false;
                slave.parameterized = true;
                slave.configured = false;
                slave.master_addr = sa;
                slave.watchdog_ms = (u64::from(du[1]) * u64::from(du[2]) * 10).max(10);
                FdlFrame::ShortAck
            }
            Some(SAP_CHK_CFG) => {
                if !slave.parameterized {
                    slave.cfg_fault = true;
                    return Err(ProfibusError::SlaveNotInDataExchange {
                        station: da,
                        state: "not parameterized".to_string(),
                    });
                }
                let (in_len, out_len) = decode_dp_config_bytes(&du)?;
                if du != slave.expected_cfg_bytes
                    || in_len != slave.input_data.len()
                    || out_len != slave.output_data.len()
                {
                    slave.cfg_fault = true;
                    slave.configured = false;
                    return Err(ProfibusError::ConfigLengthMismatch {
                        station: da,
                        expected_in: slave.input_data.len(),
                        expected_out: slave.output_data.len(),
                        actual_in: in_len,
                        actual_out: out_len,
                    });
                }
                slave.cfg_fault = false;
                slave.configured = true;
                FdlFrame::ShortAck
            }
            Some(SAP_SLAVE_DIAG) => FdlFrame::Variable {
                da: sa,
                sa: da,
                fc: FC_RESPONSE_OK,
                dsap: Some(SAP_SLAVE_DIAG),
                ssap: Some(SAP_SLAVE_DIAG),
                du: slave.build_diag().encode(),
            },
            Some(SAP_DPV1_MSAC1) => {
                if du.len() < 4 {
                    return Err(ProfibusError::Transport(
                        "DP-V1 acyclic payload shorter than 4 bytes".to_string(),
                    ));
                }
                let func = du[0];
                let slot = du[1];
                let index = du[2];
                let length = du[3] as usize;
                let resp_du = match func {
                    DPV1_FN_READ => {
                        if let Some(val) = slave.parameters.get(&(slot, index)) {
                            let take = length.min(val.len());
                            let mut payload = Vec::with_capacity(4 + take);
                            payload.push(DPV1_FN_READ);
                            payload.push(slot);
                            payload.push(index);
                            payload.push(take as u8);
                            payload.extend_from_slice(&val[..take]);
                            payload
                        } else {
                            // DP-V1 error response: [fn|0x80, error_decode=0x80, code1=0xB2 (invalid slot/index), code2=0x00]
                            vec![DPV1_FN_READ | DPV1_FN_ERR_MASK, 0x80, 0xB2, 0x00]
                        }
                    }
                    DPV1_FN_WRITE => {
                        if du.len() < 4 + length {
                            vec![DPV1_FN_WRITE | DPV1_FN_ERR_MASK, 0x80, 0xB1, 0x00]
                        } else {
                            slave
                                .parameters
                                .insert((slot, index), du[4..4 + length].to_vec());
                            vec![DPV1_FN_WRITE, slot, index, length as u8]
                        }
                    }
                    _ => vec![func | DPV1_FN_ERR_MASK, 0x80, 0xB0, 0x00],
                };
                FdlFrame::Variable {
                    da: sa,
                    sa: da,
                    fc: FC_RESPONSE_OK,
                    dsap: Some(SAP_DPV1_MSAC1),
                    ssap: Some(SAP_DPV1_MSAC1),
                    du: resp_du,
                }
            }
            None => {
                // Cyclic Data_Exchange
                if !slave.configured {
                    return Err(ProfibusError::SlaveNotInDataExchange {
                        station: da,
                        state: "not configured".to_string(),
                    });
                }
                if du.len() != slave.output_data.len() {
                    return Err(ProfibusError::ConfigLengthMismatch {
                        station: da,
                        expected_in: slave.input_data.len(),
                        expected_out: slave.output_data.len(),
                        actual_in: slave.input_data.len(),
                        actual_out: du.len(),
                    });
                }
                slave.output_data.copy_from_slice(&du);
                let resp_inputs = if let Some(fake_len) = slave.corrupt_io_len.take() {
                    vec![0xFF; fake_len]
                } else {
                    slave.input_data.clone()
                };
                FdlFrame::Variable {
                    da: sa,
                    sa: da,
                    fc: FC_RESPONSE_DATA_EXCHANGE,
                    dsap: None,
                    ssap: None,
                    du: resp_inputs,
                }
            }
            Some(other) => {
                return Err(ProfibusError::Transport(format!(
                    "Unsupported SAP {other} on simulated slave {da}"
                )));
            }
        };

        let mut encoded = resp_frame.encode()?;
        if slave.corrupt_next_fcs {
            slave.corrupt_next_fcs = false;
            if encoded.len() >= 2 {
                let fcs_idx = encoded.len() - 2;
                encoded[fcs_idx] ^= 0xFF;
            } else if let Some(b) = encoded.first_mut() {
                *b ^= 0xFF;
            }
        }
        self.rx_frames = self.rx_frames.saturating_add(1);
        Ok(encoded)
    }
}

struct ManagedSlave {
    config: ProfibusSlaveConfig,
    cfg_bytes: Vec<u8>,
    state: SlaveState,
    input_data: Vec<u8>,
    output_data: Vec<u8>,
    last_ok_ms: u64,
    next_retry_ms: u64,
    consecutive_errors: u32,
    fcs_errors: u64,
    dropouts: u64,
    last_diag: Option<DpDiagnostics>,
}

/// Deterministic PROFIBUS DP-V0/DP-V1 master driven explicitly by `poll_cycle(now_ms)`.
pub struct ProfibusDpMaster<T: ProfibusTransport> {
    config: ProfibusMasterConfig,
    transport: T,
    master_state: MasterState,
    slaves: Vec<ManagedSlave>,
    cycle_count: u64,
    frame_errors: u64,
}

impl<T: ProfibusTransport> ProfibusDpMaster<T> {
    /// Validates the master config and every slave's GSD file, compiles `Chk_Cfg` payloads,
    /// and transitions all slaves from `Offline` to `GsdValidated`.
    pub fn new(
        config: ProfibusMasterConfig,
        gsd_devices: &HashMap<u8, GsdDevice>,
        transport: T,
        process_image_bytes: usize,
    ) -> Result<Self, ProfibusError> {
        config.validate(process_image_bytes)?;
        let mut slaves = Vec::with_capacity(config.slaves.len());

        for scfg in &config.slaves {
            let Some(gsd) = gsd_devices.get(&scfg.station_address) else {
                return Err(ProfibusError::GsdValidation(format!(
                    "Missing GSD description for slave '{}' (station {})",
                    scfg.name, scfg.station_address
                )));
            };
            let cfg_bytes = gsd.validate_slave_config(scfg, config.baud_rate)?;
            slaves.push(ManagedSlave {
                config: scfg.clone(),
                cfg_bytes,
                state: SlaveState::GsdValidated,
                input_data: vec![0u8; scfg.io_mapping.input_len],
                output_data: vec![0u8; scfg.io_mapping.output_len],
                last_ok_ms: 0,
                next_retry_ms: 0,
                consecutive_errors: 0,
                fcs_errors: 0,
                dropouts: 0,
                last_diag: None,
            });
        }

        Ok(Self {
            config,
            transport,
            master_state: MasterState::Clear,
            slaves,
            cycle_count: 0,
            frame_errors: 0,
        })
    }

    pub fn config(&self) -> &ProfibusMasterConfig {
        &self.config
    }

    pub fn master_state(&self) -> MasterState {
        self.master_state
    }

    pub fn cycle_count(&self) -> u64 {
        self.cycle_count
    }

    pub fn frame_errors(&self) -> u64 {
        self.frame_errors
    }

    pub fn transport_mut(&mut self) -> &mut T {
        &mut self.transport
    }

    /// Switches between `Clear` (outputs forced to 0) and `Operate` (live PLC outputs sent).
    pub fn set_operate(&mut self, operate: bool) {
        if operate {
            self.master_state = MasterState::Operate;
        } else {
            self.master_state = MasterState::Clear;
        }
    }

    pub fn slave_inputs(&self, station: u8) -> Option<&[u8]> {
        self.slaves
            .iter()
            .find(|s| s.config.station_address == station)
            .map(|s| s.input_data.as_slice())
    }

    pub fn set_slave_outputs(&mut self, station: u8, data: &[u8]) -> Result<(), ProfibusError> {
        let Some(slave) = self
            .slaves
            .iter_mut()
            .find(|s| s.config.station_address == station)
        else {
            return Err(ProfibusError::SlaveOffline(station));
        };
        if data.len() != slave.output_data.len() {
            return Err(ProfibusError::ConfigLengthMismatch {
                station,
                expected_in: slave.input_data.len(),
                expected_out: slave.output_data.len(),
                actual_in: slave.input_data.len(),
                actual_out: data.len(),
            });
        }
        slave.output_data.copy_from_slice(data);
        Ok(())
    }

    pub fn slave_statuses(&self) -> Vec<SlaveRuntimeStatus> {
        self.slaves
            .iter()
            .map(|s| SlaveRuntimeStatus {
                name: s.config.name.clone(),
                station_address: s.config.station_address,
                state: s.state,
                input_offset: s.config.io_mapping.input_offset,
                output_offset: s.config.io_mapping.output_offset,
                input_data: s.input_data.clone(),
                output_data: s.output_data.clone(),
                last_ok_ms: s.last_ok_ms,
                consecutive_errors: s.consecutive_errors,
                fcs_errors: s.fcs_errors,
                dropouts: s.dropouts,
                last_diag: s.last_diag.clone(),
            })
            .collect()
    }

    /// Executes one deterministic PROFIBUS DP bus poll cycle at virtual timestamp `now_ms`.
    pub fn poll_cycle(&mut self, now_ms: u64) -> BusCycleSummary {
        self.cycle_count = self.cycle_count.saturating_add(1);
        let master_addr = self.config.master_address;
        let retry_limit = self.config.retry_limit.max(1) as u32;
        let recovery_backoff_ms = self.config.recovery_backoff_ms;
        let is_operate = matches!(self.master_state, MasterState::Operate | MasterState::BusFault);

        for slave in &mut self.slaves {
            let da = slave.config.station_address;
            match slave.state {
                SlaveState::Offline => {}
                SlaveState::Faulted(_) => {
                    if now_ms >= slave.next_retry_ms {
                        slave.state = SlaveState::Recovering;
                    }
                }
                SlaveState::GsdValidated | SlaveState::Recovering => {
                    if now_ms < slave.next_retry_ms {
                        continue;
                    }
                    let (wd1, wd2) = encode_watchdog_factors(slave.config.watchdog_ms);
                    let id = slave.config.ident_number.to_be_bytes();
                    let mut prm = vec![0x88, wd1, wd2, 0x0B, id[0], id[1], 0x00];
                    prm.extend_from_slice(&slave.config.user_prm_data);
                    let frame = FdlFrame::Variable {
                        da,
                        sa: master_addr,
                        fc: FC_REQUEST_SRD_HIGH,
                        dsap: Some(SAP_SET_PRM),
                        ssap: Some(SAP_SET_PRM),
                        du: prm,
                    };
                    match send_and_decode(&mut self.transport, &frame) {
                        Ok(FdlFrame::ShortAck) => {
                            slave.state = SlaveState::Parameterized;
                            slave.last_ok_ms = now_ms;
                        }
                        Ok(_) => {
                            Self::mark_fault(
                                slave,
                                BusFaultReason::ParameterizationRejected,
                                now_ms,
                                recovery_backoff_ms,
                                &mut self.frame_errors,
                            );
                        }
                        Err(err) => {
                            let reason = classify_error(&err, BusFaultReason::ParameterizationRejected);
                            Self::mark_fault(
                                slave,
                                reason,
                                now_ms,
                                recovery_backoff_ms,
                                &mut self.frame_errors,
                            );
                        }
                    }
                }
                SlaveState::Parameterized => {
                    let frame = FdlFrame::Variable {
                        da,
                        sa: master_addr,
                        fc: FC_REQUEST_SRD_HIGH,
                        dsap: Some(SAP_CHK_CFG),
                        ssap: Some(SAP_CHK_CFG),
                        du: slave.cfg_bytes.clone(),
                    };
                    match send_and_decode(&mut self.transport, &frame) {
                        Ok(FdlFrame::ShortAck) => {
                            slave.state = SlaveState::Configured;
                            slave.last_ok_ms = now_ms;
                        }
                        Ok(_) => {
                            Self::mark_fault(
                                slave,
                                BusFaultReason::ConfigurationMismatch,
                                now_ms,
                                recovery_backoff_ms,
                                &mut self.frame_errors,
                            );
                        }
                        Err(err) => {
                            let reason = classify_error(&err, BusFaultReason::ConfigurationMismatch);
                            Self::mark_fault(
                                slave,
                                reason,
                                now_ms,
                                recovery_backoff_ms,
                                &mut self.frame_errors,
                            );
                        }
                    }
                }
                SlaveState::Configured => {
                    let frame = FdlFrame::Variable {
                        da,
                        sa: master_addr,
                        fc: FC_REQUEST_SRD_HIGH,
                        dsap: Some(SAP_SLAVE_DIAG),
                        ssap: Some(SAP_SLAVE_DIAG),
                        du: Vec::new(),
                    };
                    match send_and_decode(&mut self.transport, &frame) {
                        Ok(FdlFrame::Variable { du, .. }) => match DpDiagnostics::decode(&du) {
                            Ok(diag) => {
                                let cfg_bad = diag.has_cfg_fault();
                                let prm_bad = diag.has_prm_fault();
                                slave.last_diag = Some(diag);
                                if cfg_bad || prm_bad {
                                    Self::mark_fault(
                                        slave,
                                        if cfg_bad {
                                            BusFaultReason::ConfigurationMismatch
                                        } else {
                                            BusFaultReason::ParameterizationRejected
                                        },
                                        now_ms,
                                        recovery_backoff_ms,
                                        &mut self.frame_errors,
                                    );
                                } else {
                                    slave.state = SlaveState::DataExchange;
                                    slave.consecutive_errors = 0;
                                    slave.last_ok_ms = now_ms;
                                }
                            }
                            Err(_) => {
                                Self::mark_fault(
                                    slave,
                                    BusFaultReason::FrameCrcError,
                                    now_ms,
                                    recovery_backoff_ms,
                                    &mut self.frame_errors,
                                );
                            }
                        },
                        Ok(_) => {
                            Self::mark_fault(
                                slave,
                                BusFaultReason::TransportError,
                                now_ms,
                                recovery_backoff_ms,
                                &mut self.frame_errors,
                            );
                        }
                        Err(err) => {
                            let reason = classify_error(&err, BusFaultReason::TransportError);
                            Self::mark_fault(
                                slave,
                                reason,
                                now_ms,
                                recovery_backoff_ms,
                                &mut self.frame_errors,
                            );
                        }
                    }
                }
                SlaveState::DataExchange => {
                    let elapsed = now_ms.saturating_sub(slave.last_ok_ms);
                    if elapsed >= slave.config.watchdog_ms {
                        Self::mark_fault(
                            slave,
                            BusFaultReason::WatchdogTimeout,
                            now_ms,
                            recovery_backoff_ms,
                            &mut self.frame_errors,
                        );
                        continue;
                    }

                    let out_payload = if is_operate {
                        slave.output_data.clone()
                    } else {
                        vec![0u8; slave.output_data.len()]
                    };
                    let frame = FdlFrame::Variable {
                        da,
                        sa: master_addr,
                        fc: FC_REQUEST_DATA_EXCHANGE,
                        dsap: None,
                        ssap: None,
                        du: out_payload,
                    };
                    match send_and_decode(&mut self.transport, &frame) {
                        Ok(FdlFrame::Variable { du, .. }) => {
                            if du.len() != slave.input_data.len() {
                                slave.consecutive_errors =
                                    slave.consecutive_errors.saturating_add(1);
                                self.frame_errors = self.frame_errors.saturating_add(1);
                                if slave.consecutive_errors >= retry_limit {
                                    Self::mark_fault(
                                        slave,
                                        BusFaultReason::ConfigurationMismatch,
                                        now_ms,
                                        recovery_backoff_ms,
                                        &mut self.frame_errors,
                                    );
                                }
                            } else {
                                slave.input_data.copy_from_slice(&du);
                                slave.consecutive_errors = 0;
                                slave.last_ok_ms = now_ms;
                            }
                        }
                        Ok(_) => {
                            slave.consecutive_errors = slave.consecutive_errors.saturating_add(1);
                            self.frame_errors = self.frame_errors.saturating_add(1);
                            if slave.consecutive_errors >= retry_limit {
                                Self::mark_fault(
                                    slave,
                                    BusFaultReason::TransportError,
                                    now_ms,
                                    recovery_backoff_ms,
                                    &mut self.frame_errors,
                                );
                            }
                        }
                        Err(err) => {
                            slave.consecutive_errors = slave.consecutive_errors.saturating_add(1);
                            self.frame_errors = self.frame_errors.saturating_add(1);
                            let reason = classify_error(&err, BusFaultReason::TransportError);
                            if matches!(reason, BusFaultReason::FrameCrcError) {
                                slave.fcs_errors = slave.fcs_errors.saturating_add(1);
                            }
                            if slave.consecutive_errors >= retry_limit
                                || matches!(reason, BusFaultReason::SlaveDropout)
                            {
                                Self::mark_fault(
                                    slave,
                                    reason,
                                    now_ms,
                                    recovery_backoff_ms,
                                    &mut self.frame_errors,
                                );
                            }
                        }
                    }
                }
            }
        }

        let active_slaves = self.slaves.iter().filter(|s| s.state.is_ok()).count();
        let faulted_slaves = self.slaves.iter().filter(|s| s.state.is_faulted()).count();
        if faulted_slaves > 0 && is_operate {
            self.master_state = MasterState::BusFault;
        } else if faulted_slaves == 0 && matches!(self.master_state, MasterState::BusFault) {
            self.master_state = MasterState::Operate;
        }

        BusCycleSummary {
            master_state: self.master_state,
            active_slaves,
            faulted_slaves,
            frame_errors: self.frame_errors,
            bus_fault: faulted_slaves > 0,
        }
    }

    /// Executes an acyclic DP-V0 `Slave_Diag` or DP-V1 parameter read/write request.
    pub fn execute_acyclic(
        &mut self,
        req: AcyclicRequest,
    ) -> Result<AcyclicResponse, ProfibusError> {
        let master_addr = self.config.master_address;
        match req {
            AcyclicRequest::ReadDiagnostics { station } => {
                let frame = FdlFrame::Variable {
                    da: station,
                    sa: master_addr,
                    fc: FC_REQUEST_SRD_HIGH,
                    dsap: Some(SAP_SLAVE_DIAG),
                    ssap: Some(SAP_SLAVE_DIAG),
                    du: Vec::new(),
                };
                let resp = send_and_decode(&mut self.transport, &frame)?;
                match resp {
                    FdlFrame::Variable { du, .. } => {
                        let diag = DpDiagnostics::decode(&du)?;
                        if let Some(s) = self
                            .slaves
                            .iter_mut()
                            .find(|s| s.config.station_address == station)
                        {
                            s.last_diag = Some(diag.clone());
                        }
                        Ok(AcyclicResponse::Diagnostics(diag))
                    }
                    _ => Err(ProfibusError::Transport(
                        "Unexpected FDL response to Slave_Diag".to_string(),
                    )),
                }
            }
            AcyclicRequest::ReadParameter {
                station,
                slot,
                index,
                length,
            } => {
                self.ensure_dpv1_slave(station)?;
                let frame = FdlFrame::Variable {
                    da: station,
                    sa: master_addr,
                    fc: FC_REQUEST_SRD_HIGH,
                    dsap: Some(SAP_DPV1_MSAC1),
                    ssap: Some(SAP_DPV1_MSAC1),
                    du: vec![DPV1_FN_READ, slot, index, length],
                };
                let resp = send_and_decode(&mut self.transport, &frame)?;
                match resp {
                    FdlFrame::Variable { du, .. } if du.len() >= 4 => {
                        if (du[0] & DPV1_FN_ERR_MASK) != 0 {
                            return Err(ProfibusError::AcyclicFault {
                                station,
                                error_decode: du[1],
                                error_code_1: du[2],
                                error_code_2: du[3],
                            });
                        }
                        Ok(AcyclicResponse::ParameterData {
                            slot: du[1],
                            index: du[2],
                            data: du[4..].to_vec(),
                        })
                    }
                    _ => Err(ProfibusError::Transport(
                        "Invalid DP-V1 read response".to_string(),
                    )),
                }
            }
            AcyclicRequest::WriteParameter {
                station,
                slot,
                index,
                data,
            } => {
                self.ensure_dpv1_slave(station)?;
                if data.len() > u8::MAX as usize {
                    return Err(ProfibusError::Transport(
                        "DP-V1 write payload exceeds 255 bytes".to_string(),
                    ));
                }
                let mut du = Vec::with_capacity(4 + data.len());
                du.push(DPV1_FN_WRITE);
                du.push(slot);
                du.push(index);
                du.push(data.len() as u8);
                du.extend_from_slice(&data);
                let frame = FdlFrame::Variable {
                    da: station,
                    sa: master_addr,
                    fc: FC_REQUEST_SRD_HIGH,
                    dsap: Some(SAP_DPV1_MSAC1),
                    ssap: Some(SAP_DPV1_MSAC1),
                    du,
                };
                let resp = send_and_decode(&mut self.transport, &frame)?;
                match resp {
                    FdlFrame::Variable { du, .. } if du.len() >= 4 => {
                        if (du[0] & DPV1_FN_ERR_MASK) != 0 {
                            return Err(ProfibusError::AcyclicFault {
                                station,
                                error_decode: du[1],
                                error_code_1: du[2],
                                error_code_2: du[3],
                            });
                        }
                        Ok(AcyclicResponse::WriteAck {
                            slot: du[1],
                            index: du[2],
                        })
                    }
                    _ => Err(ProfibusError::Transport(
                        "Invalid DP-V1 write response".to_string(),
                    )),
                }
            }
        }
    }

    fn ensure_dpv1_slave(&self, station: u8) -> Result<(), ProfibusError> {
        let Some(slave) = self
            .slaves
            .iter()
            .find(|s| s.config.station_address == station)
        else {
            return Err(ProfibusError::SlaveOffline(station));
        };
        if !slave.config.dpv1_enabled {
            return Err(ProfibusError::GsdValidation(format!(
                "DP-V1 acyclic services disabled for station {station}"
            )));
        }
        Ok(())
    }

    fn mark_fault(
        slave: &mut ManagedSlave,
        reason: BusFaultReason,
        now_ms: u64,
        recovery_backoff_ms: u64,
        frame_errors: &mut u64,
    ) {
        if !matches!(slave.state, SlaveState::Faulted(_)) {
            if matches!(reason, BusFaultReason::SlaveDropout) {
                slave.dropouts = slave.dropouts.saturating_add(1);
            }
            if matches!(reason, BusFaultReason::FrameCrcError) {
                slave.fcs_errors = slave.fcs_errors.saturating_add(1);
            }
            *frame_errors = frame_errors.saturating_add(1);
        }
        slave.state = SlaveState::Faulted(reason);
        slave.next_retry_ms = now_ms.saturating_add(recovery_backoff_ms);
        if slave.config.fail_safe_clear_inputs {
            slave.input_data.fill(0);
        }
    }
}

fn encode_watchdog_factors(watchdog_ms: u64) -> (u8, u8) {
    let units = (watchdog_ms / 10).clamp(1, (u8::MAX as u64) * 10);
    let f2 = units.clamp(1, 10) as u8;
    let f1 = (units / u64::from(f2)).clamp(1, u8::MAX as u64) as u8;
    (f1, f2)
}

fn send_and_decode<T: ProfibusTransport>(
    transport: &mut T,
    frame: &FdlFrame,
) -> Result<FdlFrame, ProfibusError> {
    let wire = frame.encode()?;
    let resp = transport.exchange_frame(&wire)?;
    FdlFrame::decode(&resp)
}

fn classify_error(err: &ProfibusError, default: BusFaultReason) -> BusFaultReason {
    match err {
        ProfibusError::SlaveOffline(_) => BusFaultReason::SlaveDropout,
        ProfibusError::FcsMismatch { .. }
        | ProfibusError::InvalidDelimiter(_)
        | ProfibusError::LengthMismatch { .. }
        | ProfibusError::FrameTooShort { .. } => BusFaultReason::FrameCrcError,
        ProfibusError::IdentMismatch { .. } => BusFaultReason::ParameterizationRejected,
        ProfibusError::ConfigLengthMismatch { .. } => BusFaultReason::ConfigurationMismatch,
        ProfibusError::WatchdogTimeout { .. } => BusFaultReason::WatchdogTimeout,
        _ => default,
    }
}
