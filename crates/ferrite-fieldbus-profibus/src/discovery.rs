//! 4-stage PROFIBUS DP auto-discovery (`FDL_Status` Live List -> `Slave_Diag` -> `Get_Cfg` -> GSD match).

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config::{
    IoSliceMapping, ProfibusBaudRate, ProfibusMasterConfig, ProfibusSlaveConfig,
    RESERVED_UNADDRESSED_STATION,
};
use crate::error::ProfibusError;
use crate::frame::{
    FC_REQUEST_FDL_STATUS, FC_REQUEST_SRD_HIGH, FdlFrame, SAP_GET_CFG, SAP_SLAVE_DIAG,
};
use crate::gsd::{DEFAULT_FERRITE_RIO_GSD, GsdDevice, GsdModule, decode_dp_config_bytes, parse_gsd};
use crate::master::{DpDiagnostics, ProfibusTransport, SimulatedDpSlave, SimulatedProfibusBus};
use crate::serial::SerialProfibusTransport;

/// How a discovered station's cyclic I/O byte layout was determined.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConfigSource {
    GetCfg,
    GsdDefault,
    Unknown,
}

impl ConfigSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::GetCfg => "Get_Cfg (SAP 59)",
            Self::GsdDefault => "GSD Default",
            Self::Unknown => "Unknown",
        }
    }
}

/// Information collected from one responding PROFIBUS DP station during bus scan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredStation {
    pub station_address: u8,
    pub ident_number: Option<u16>,
    pub raw_cfg_bytes: Vec<u8>,
    pub input_bytes: usize,
    pub output_bytes: usize,
    pub is_unaddressed_126: bool,
    pub matched_gsd_model: Option<String>,
    pub cfg_source: ConfigSource,
    pub diag: Option<DpDiagnostics>,
}

/// Aggregated result of a PROFIBUS DP auto-discovery scan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveryReport {
    pub interface_label: String,
    pub baud_rate: ProfibusBaudRate,
    pub stations_probed: usize,
    pub stations: Vec<DiscoveredStation>,
    pub warnings: Vec<String>,
}

impl DiscoveryReport {
    /// Returns the number of discovered stations eligible for cyclic `DataExchange` (excluding `126`).
    pub fn operational_count(&self) -> usize {
        self.stations
            .iter()
            .filter(|s| !s.is_unaddressed_126)
            .count()
    }
}

/// Options controlling address range, baud-rate sweep, and auto-mapped I/O base offsets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveryOptions {
    pub master_address: u8,
    pub addr_start: u8,
    pub addr_end: u8,
    pub baud_candidates: Vec<ProfibusBaudRate>,
    pub probe_timeout_ms: u64,
    pub io_base_input_offset: usize,
    pub io_base_output_offset: usize,
    pub status_marker_offset: usize,
}

impl Default for DiscoveryOptions {
    fn default() -> Self {
        Self {
            master_address: 1,
            addr_start: 1,
            addr_end: 126,
            baud_candidates: vec![
                ProfibusBaudRate::B9600,
                ProfibusBaudRate::B19200,
                ProfibusBaudRate::B45450,
                ProfibusBaudRate::B93750,
                ProfibusBaudRate::B187500,
            ],
            probe_timeout_ms: 25,
            io_base_input_offset: 16,
            io_base_output_offset: 16,
            status_marker_offset: 100,
        }
    }
}

/// Loads all valid `*.gsd` files in `dir`, appending the built-in FerritePLC RIO GSD fallback.
pub fn load_gsd_catalog_from_dir(dir: &Path) -> Vec<GsdDevice> {
    let mut catalog = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let is_gsd = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("gsd"));
            if is_gsd
                && let Ok(text) = fs::read_to_string(&path)
                && let Ok(gsd) = parse_gsd(&text)
            {
                catalog.push(gsd);
            }
        }
    }
    if let Ok(demo) = parse_gsd(DEFAULT_FERRITE_RIO_GSD)
        && !catalog.iter().any(|g| g.ident_number == demo.ident_number)
    {
        catalog.push(demo);
    }
    catalog
}

fn send_and_decode<T: ProfibusTransport>(
    transport: &mut T,
    frame: &FdlFrame,
) -> Result<FdlFrame, ProfibusError> {
    let wire = frame.encode()?;
    let resp = transport.exchange_frame(&wire)?;
    FdlFrame::decode(&resp)
}

/// Runs the 4-stage auto-discovery sweep over an arbitrary [`ProfibusTransport`].
pub fn discover_on_transport<T: ProfibusTransport>(
    transport: &mut T,
    interface_label: &str,
    baud_rate: ProfibusBaudRate,
    opts: &DiscoveryOptions,
    gsd_catalog: &[GsdDevice],
) -> DiscoveryReport {
    let mut stations = Vec::new();
    let mut warnings = Vec::new();
    let mut stations_probed = 0usize;
    let end = opts.addr_end.min(RESERVED_UNADDRESSED_STATION);

    for addr in opts.addr_start..=end {
        if addr == opts.master_address {
            continue;
        }
        stations_probed = stations_probed.saturating_add(1);

        // Stage 1: FDL_Status Live List probe
        let probe = FdlFrame::FixedNoData {
            da: addr,
            sa: opts.master_address,
            fc: FC_REQUEST_FDL_STATUS,
        };
        if send_and_decode(transport, &probe).is_err() {
            continue;
        }

        // Stage 2: Slave_Diag (SAP 60) -> Ident_Number & diagnostics
        let diag_req = FdlFrame::Variable {
            da: addr,
            sa: opts.master_address,
            fc: FC_REQUEST_SRD_HIGH,
            dsap: Some(SAP_SLAVE_DIAG),
            ssap: Some(SAP_SLAVE_DIAG),
            du: Vec::new(),
        };
        let diag = match send_and_decode(transport, &diag_req) {
            Ok(FdlFrame::Variable { du, .. }) => DpDiagnostics::decode(&du).ok(),
            _ => None,
        };
        let ident_number = diag.as_ref().map(|d| d.ident_number);

        // Stage 3: Get_Cfg (SAP 59) -> raw Chk_Cfg bytes & I/O sizes
        let cfg_req = FdlFrame::Variable {
            da: addr,
            sa: opts.master_address,
            fc: FC_REQUEST_SRD_HIGH,
            dsap: Some(SAP_GET_CFG),
            ssap: Some(SAP_GET_CFG),
            du: Vec::new(),
        };
        let mut raw_cfg_bytes = Vec::new();
        let mut input_bytes = 0usize;
        let mut output_bytes = 0usize;
        let mut cfg_source = ConfigSource::Unknown;

        if let Ok(FdlFrame::Variable { du, .. }) = send_and_decode(transport, &cfg_req)
            && !du.is_empty()
        {
            raw_cfg_bytes = du;
            if let Ok((in_b, out_b)) = decode_dp_config_bytes(&raw_cfg_bytes) {
                input_bytes = in_b;
                output_bytes = out_b;
                cfg_source = ConfigSource::GetCfg;
            }
        }

        // Stage 4: Match Ident_Number against local GSD catalog
        let matched_gsd = ident_number
            .and_then(|id| gsd_catalog.iter().find(|g| g.ident_number == id));
        let matched_gsd_model = matched_gsd.map(|g| {
            if g.vendor_name.is_empty() {
                g.model_name.clone()
            } else {
                format!("{} {}", g.vendor_name, g.model_name)
            }
        });
        if cfg_source == ConfigSource::Unknown
            && let Some(gsd) = matched_gsd
            && let Some(first_mod) = gsd.modules.first()
        {
            raw_cfg_bytes = first_mod.config_bytes.clone();
            input_bytes = first_mod.input_bytes;
            output_bytes = first_mod.output_bytes;
            cfg_source = ConfigSource::GsdDefault;
        }

        let is_unaddressed_126 = addr == RESERVED_UNADDRESSED_STATION;
        if is_unaddressed_126 {
            warnings.push(
                "Detected unaddressed station 126 (excluded from cyclic DataExchange; assign an operational address 0..=125 first)."
                    .to_string(),
            );
        }

        stations.push(DiscoveredStation {
            station_address: addr,
            ident_number,
            raw_cfg_bytes,
            input_bytes,
            output_bytes,
            is_unaddressed_126,
            matched_gsd_model,
            cfg_source,
            diag,
        });
    }

    DiscoveryReport {
        interface_label: interface_label.to_string(),
        baud_rate,
        stations_probed,
        stations,
        warnings,
    }
}

/// Builds the 2-slave demo `SimulatedProfibusBus` (Stations 3 & 4) and runs auto-discovery on it.
pub fn discover_demo_bus(
    opts: &DiscoveryOptions,
    gsd_catalog: &[GsdDevice],
) -> Result<DiscoveryReport, ProfibusError> {
    let demo_cfg = ProfibusMasterConfig::demo_default();
    let gsd = parse_gsd(DEFAULT_FERRITE_RIO_GSD)?;
    let mut bus = SimulatedProfibusBus::new();

    for s in &demo_cfg.slaves {
        let cfg_bytes = gsd.validate_slave_config(s, demo_cfg.baud_rate)?;
        let mut sim = SimulatedDpSlave::from_config(s, cfg_bytes);
        for (idx, b) in sim.input_data.iter_mut().enumerate() {
            *b = if s.station_address == 3 {
                0x10u8.wrapping_add(idx as u8)
            } else {
                0xA0u8.wrapping_add(idx as u8)
            };
        }
        bus.insert_slave(sim);
    }

    let baud = opts
        .baud_candidates
        .first()
        .copied()
        .unwrap_or(demo_cfg.baud_rate);
    Ok(discover_on_transport(
        &mut bus,
        "Virtual Demo Bus",
        baud,
        opts,
        gsd_catalog,
    ))
}

/// Sweeps `opts.baud_candidates` on an OS serial port, stopping at the first baud with responses.
pub fn discover_on_serial(
    port_name: &str,
    opts: &DiscoveryOptions,
    gsd_catalog: &[GsdDevice],
) -> Result<DiscoveryReport, ProfibusError> {
    let candidates: &[ProfibusBaudRate] = if opts.baud_candidates.is_empty() {
        &[ProfibusBaudRate::B19200]
    } else {
        &opts.baud_candidates
    };

    let mut last_report: Option<DiscoveryReport> = None;
    for &baud in candidates {
        let mut transport =
            SerialProfibusTransport::open(port_name, baud, opts.probe_timeout_ms)?;
        let report = discover_on_transport(&mut transport, port_name, baud, opts, gsd_catalog);
        if !report.stations.is_empty() {
            return Ok(report);
        }
        last_report = Some(report);
    }

    last_report.ok_or_else(|| {
        ProfibusError::Transport(format!("No baud rate candidates configured for '{port_name}'"))
    })
}

/// Converts a [`DiscoveryReport`] into a validated [`ProfibusMasterConfig`] + GSD map.
///
/// Unaddressed station `126` entries are excluded. If an unknown station has valid `Get_Cfg`
/// bytes without a matching `.gsd` file, a synthetic [`GsdDevice`] is created automatically.
pub fn build_config_from_discovery(
    report: &DiscoveryReport,
    opts: &DiscoveryOptions,
    gsd_catalog: &[GsdDevice],
) -> Result<(ProfibusMasterConfig, HashMap<u8, GsdDevice>), ProfibusError> {
    let operational: Vec<&DiscoveredStation> = report
        .stations
        .iter()
        .filter(|s| !s.is_unaddressed_126)
        .collect();

    if operational.is_empty() {
        return Err(ProfibusError::GsdValidation(
            "No operational PROFIBUS DP stations discovered (station 126 is excluded)".to_string(),
        ));
    }

    let mut slaves = Vec::with_capacity(operational.len());
    let mut gsd_map = HashMap::new();
    let mut next_in = opts.io_base_input_offset;
    let mut next_out = opts.io_base_output_offset;

    for st in operational {
        let ident = st.ident_number.unwrap_or(0x0000);
        let matched = st
            .ident_number
            .and_then(|id| gsd_catalog.iter().find(|g| g.ident_number == id));

        let (gsd, module_names) = if !st.raw_cfg_bytes.is_empty() {
            // Prefer exact module sequence match inside matched GSD if possible; otherwise synthesize
            if let Some(g) = matched
                && let Some(exact_mod) = g
                    .modules
                    .iter()
                    .find(|m| m.config_bytes == st.raw_cfg_bytes)
            {
                let mut dev = g.clone();
                if !dev.supported_bauds.contains(&report.baud_rate) {
                    dev.supported_bauds.push(report.baud_rate);
                }
                (dev, vec![exact_mod.name.clone()])
            } else {
                let mod_name = format!("AutoCfg_{}B_{}B", st.input_bytes, st.output_bytes);
                let synthetic = GsdDevice {
                    gsd_revision: 3,
                    vendor_name: matched
                        .map(|g| g.vendor_name.clone())
                        .unwrap_or_else(|| "Auto-Discovered".to_string()),
                    model_name: matched
                        .map(|g| g.model_name.clone())
                        .unwrap_or_else(|| format!("DP-0x{ident:04X}")),
                    ident_number: ident,
                    supported_bauds: vec![report.baud_rate],
                    max_diag_data_len: matched.map(|g| g.max_diag_data_len).unwrap_or(64),
                    max_input_len: st.input_bytes.max(64),
                    max_output_len: st.output_bytes.max(64),
                    max_data_len: (st.input_bytes + st.output_bytes).max(128),
                    max_module: 16,
                    fail_safe: true,
                    dpv1_slave: matched.is_some_and(|g| g.dpv1_slave),
                    modules: vec![GsdModule {
                        name: mod_name.clone(),
                        config_bytes: st.raw_cfg_bytes.clone(),
                        input_bytes: st.input_bytes,
                        output_bytes: st.output_bytes,
                    }],
                };
                (synthetic, vec![mod_name])
            }
        } else if let Some(g) = matched
            && let Some(first_mod) = g.modules.first()
        {
            let mut dev = g.clone();
            if !dev.supported_bauds.contains(&report.baud_rate) {
                dev.supported_bauds.push(report.baud_rate);
            }
            (dev, vec![first_mod.name.clone()])
        } else {
            return Err(ProfibusError::GsdValidation(format!(
                "Station {} (Ident 0x{ident:04X}) returned no Get_Cfg bytes and matched no local GSD file",
                st.station_address
            )));
        };

        let in_len = st.input_bytes;
        let out_len = st.output_bytes;
        let io_mapping = IoSliceMapping {
            input_offset: next_in,
            input_len: in_len,
            output_offset: next_out,
            output_len: out_len,
        };
        next_in = next_in.saturating_add(in_len);
        next_out = next_out.saturating_add(out_len);

        let name = if let Some(ref model) = st.matched_gsd_model {
            let short: String = model
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .take(18)
                .collect();
            format!("{short}_{}", st.station_address)
        } else {
            format!("DP_Station_{}", st.station_address)
        };

        let slave_cfg = ProfibusSlaveConfig {
            name,
            station_address: st.station_address,
            ident_number: ident,
            gsd_path: None,
            modules: module_names,
            io_mapping,
            watchdog_ms: 500,
            diag_max_len: 32.min(gsd.max_diag_data_len),
            user_prm_data: Vec::new(),
            dpv1_enabled: gsd.dpv1_slave,
            fail_safe_clear_inputs: true,
        };

        gsd_map.insert(st.station_address, gsd);
        slaves.push(slave_cfg);
    }

    let config = ProfibusMasterConfig {
        master_address: opts.master_address,
        baud_rate: report.baud_rate,
        cycle_period_ms: 20,
        bus_watchdog_ms: 1000,
        retry_limit: 3,
        recovery_backoff_ms: 500,
        status_marker_offset: opts.status_marker_offset,
        status_tag_prefix: "PB".to_string(),
        slaves,
    };

    config.validate(1024)?;
    Ok((config, gsd_map))
}
