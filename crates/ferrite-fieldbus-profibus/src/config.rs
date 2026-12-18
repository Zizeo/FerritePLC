//! Configuration schema for the PROFIBUS DP master and slave stations.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::error::ProfibusError;

/// Highest valid PROFIBUS station address (reserved for unaddressed commissioning).
pub const MAX_STATION_ADDRESS: u8 = 126;

/// Station address reserved for newly attached / unaddressed DP devices.
pub const RESERVED_UNADDRESSED_STATION: u8 = 126;

/// Minimum standard DP-V0 `Slave_Diag` response payload length in bytes.
pub const MIN_DP_DIAG_LEN: usize = 6;

/// Validated PROFIBUS station address (`0..=126`, with `126` reserved for unaddressed slaves).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct StationAddress(u8);

impl StationAddress {
    /// Creates an operational station address (`0..=125`). Rejects `126` (reserved) and `> 126`.
    pub fn new_operational(addr: u8) -> Result<Self, ProfibusError> {
        if addr > MAX_STATION_ADDRESS {
            return Err(ProfibusError::InvalidStationAddress(addr));
        }
        if addr == RESERVED_UNADDRESSED_STATION {
            return Err(ProfibusError::ReservedStationAddress(addr));
        }
        Ok(Self(addr))
    }

    /// Creates a raw station address allowing `126` for unaddressed commissioning frames.
    pub fn new_raw(addr: u8) -> Result<Self, ProfibusError> {
        if addr > MAX_STATION_ADDRESS {
            return Err(ProfibusError::InvalidStationAddress(addr));
        }
        Ok(Self(addr))
    }

    pub fn as_u8(self) -> u8 {
        self.0
    }
}

/// Standard PROFIBUS DP RS-485 baud rates (EN 50170 / IEC 61158).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ProfibusBaudRate {
    #[serde(rename = "9.6kbps")]
    B9600,
    #[serde(rename = "19.2kbps")]
    B19200,
    #[serde(rename = "45.45kbps")]
    B45450,
    #[serde(rename = "93.75kbps")]
    B93750,
    #[serde(rename = "187.5kbps")]
    B187500,
    #[serde(rename = "500kbps")]
    B500000,
    #[default]
    #[serde(rename = "1.5Mbps")]
    B1500000,
    #[serde(rename = "3Mbps")]
    B3000000,
    #[serde(rename = "6Mbps")]
    B6000000,
    #[serde(rename = "12Mbps")]
    B12000000,
}

impl ProfibusBaudRate {
    pub const ALL: [ProfibusBaudRate; 10] = [
        Self::B9600,
        Self::B19200,
        Self::B45450,
        Self::B93750,
        Self::B187500,
        Self::B500000,
        Self::B1500000,
        Self::B3000000,
        Self::B6000000,
        Self::B12000000,
    ];

    pub fn bps(self) -> u32 {
        match self {
            Self::B9600 => 9_600,
            Self::B19200 => 19_200,
            Self::B45450 => 45_450,
            Self::B93750 => 93_750,
            Self::B187500 => 187_500,
            Self::B500000 => 500_000,
            Self::B1500000 => 1_500_000,
            Self::B3000000 => 3_000_000,
            Self::B6000000 => 6_000_000,
            Self::B12000000 => 12_000_000,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::B9600 => "9.6 kbps",
            Self::B19200 => "19.2 kbps",
            Self::B45450 => "45.45 kbps",
            Self::B93750 => "93.75 kbps",
            Self::B187500 => "187.5 kbps",
            Self::B500000 => "500 kbps",
            Self::B1500000 => "1.5 Mbps",
            Self::B3000000 => "3 Mbps",
            Self::B6000000 => "6 Mbps",
            Self::B12000000 => "12 Mbps",
        }
    }

    pub fn gsd_key(self) -> &'static str {
        match self {
            Self::B9600 => "9.6_supp",
            Self::B19200 => "19.2_supp",
            Self::B45450 => "45.45_supp",
            Self::B93750 => "93.75_supp",
            Self::B187500 => "187.5_supp",
            Self::B500000 => "500_supp",
            Self::B1500000 => "1.5M_supp",
            Self::B3000000 => "3M_supp",
            Self::B6000000 => "6M_supp",
            Self::B12000000 => "12M_supp",
        }
    }
}

/// Byte-slice mapping into FerritePLC's `%I` (slave -> PLC) and `%Q` (PLC -> slave) ProcessImage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct IoSliceMapping {
    pub input_offset: usize,
    pub input_len: usize,
    pub output_offset: usize,
    pub output_len: usize,
}

fn default_slave_watchdog_ms() -> u64 {
    500
}

fn default_diag_max_len() -> usize {
    32
}

fn default_true() -> bool {
    true
}

/// Configuration for a single PROFIBUS DP slave station.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfibusSlaveConfig {
    pub name: String,
    pub station_address: u8,
    pub ident_number: u16,
    #[serde(default)]
    pub gsd_path: Option<String>,
    pub modules: Vec<String>,
    pub io_mapping: IoSliceMapping,
    #[serde(default = "default_slave_watchdog_ms")]
    pub watchdog_ms: u64,
    #[serde(default = "default_diag_max_len")]
    pub diag_max_len: usize,
    #[serde(default)]
    pub user_prm_data: Vec<u8>,
    #[serde(default)]
    pub dpv1_enabled: bool,
    #[serde(default = "default_true")]
    pub fail_safe_clear_inputs: bool,
}

fn default_master_address() -> u8 {
    1
}

fn default_cycle_period_ms() -> u64 {
    20
}

fn default_bus_watchdog_ms() -> u64 {
    1000
}

fn default_retry_limit() -> u8 {
    3
}

fn default_recovery_backoff_ms() -> u64 {
    500
}

fn default_status_marker_offset() -> usize {
    100
}

fn default_status_tag_prefix() -> String {
    "PB".to_string()
}

/// Top-level PROFIBUS DP master & bus configuration (TOML-serializable).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfibusMasterConfig {
    #[serde(default = "default_master_address")]
    pub master_address: u8,
    #[serde(default)]
    pub baud_rate: ProfibusBaudRate,
    #[serde(default = "default_cycle_period_ms")]
    pub cycle_period_ms: u64,
    #[serde(default = "default_bus_watchdog_ms")]
    pub bus_watchdog_ms: u64,
    #[serde(default = "default_retry_limit")]
    pub retry_limit: u8,
    #[serde(default = "default_recovery_backoff_ms")]
    pub recovery_backoff_ms: u64,
    #[serde(default = "default_status_marker_offset")]
    pub status_marker_offset: usize,
    #[serde(default = "default_status_tag_prefix")]
    pub status_tag_prefix: String,
    #[serde(default)]
    pub slaves: Vec<ProfibusSlaveConfig>,
}

impl ProfibusMasterConfig {
    pub fn from_toml_str(src: &str) -> Result<Self, ProfibusError> {
        toml::from_str(src).map_err(|e| ProfibusError::ConfigToml(e.to_string()))
    }

    pub fn to_toml_string(&self) -> Result<String, ProfibusError> {
        toml::to_string_pretty(self).map_err(|e| ProfibusError::ConfigToml(e.to_string()))
    }

    /// Validates addressing (`0..=125`, rejecting reserved `126`), duplicates, timing, and
    /// non-overlapping `%I`/`%Q`/`%M` slices against `process_image_bytes`.
    pub fn validate(&self, process_image_bytes: usize) -> Result<(), ProfibusError> {
        let master_addr = StationAddress::new_operational(self.master_address)?.as_u8();

        if self.cycle_period_ms == 0 {
            return Err(ProfibusError::GsdValidation(
                "cycle_period_ms must be > 0".to_string(),
            ));
        }
        if self.bus_watchdog_ms == 0 {
            return Err(ProfibusError::GsdValidation(
                "bus_watchdog_ms must be > 0".to_string(),
            ));
        }

        let mut seen_addrs: HashMap<u8, &str> = HashMap::new();
        let mut input_ranges: Vec<(usize, usize, &str)> = Vec::new();
        let mut output_ranges: Vec<(usize, usize, &str)> = Vec::new();

        for slave in &self.slaves {
            let addr = StationAddress::new_operational(slave.station_address)?.as_u8();
            if addr == master_addr {
                return Err(ProfibusError::AddressConflict {
                    address: addr,
                    detail: format!("slave '{}' shares address with master", slave.name),
                });
            }
            if let Some(prev) = seen_addrs.insert(addr, slave.name.as_str()) {
                return Err(ProfibusError::AddressConflict {
                    address: addr,
                    detail: format!("duplicate slave address shared by '{prev}' and '{}'", slave.name),
                });
            }
            if slave.watchdog_ms == 0 {
                return Err(ProfibusError::GsdValidation(format!(
                    "slave '{}' watchdog_ms must be > 0",
                    slave.name
                )));
            }
            if slave.diag_max_len < MIN_DP_DIAG_LEN {
                return Err(ProfibusError::GsdValidation(format!(
                    "slave '{}' diag_max_len must be >= {MIN_DP_DIAG_LEN}",
                    slave.name
                )));
            }

            let m = slave.io_mapping;
            let in_end = m.input_offset.checked_add(m.input_len).ok_or(
                ProfibusError::IoMappingOutOfBounds {
                    area: "%I",
                    offset: m.input_offset,
                    len: m.input_len,
                    capacity: process_image_bytes,
                },
            )?;
            if in_end > process_image_bytes {
                return Err(ProfibusError::IoMappingOutOfBounds {
                    area: "%I",
                    offset: m.input_offset,
                    len: m.input_len,
                    capacity: process_image_bytes,
                });
            }
            let out_end = m.output_offset.checked_add(m.output_len).ok_or(
                ProfibusError::IoMappingOutOfBounds {
                    area: "%Q",
                    offset: m.output_offset,
                    len: m.output_len,
                    capacity: process_image_bytes,
                },
            )?;
            if out_end > process_image_bytes {
                return Err(ProfibusError::IoMappingOutOfBounds {
                    area: "%Q",
                    offset: m.output_offset,
                    len: m.output_len,
                    capacity: process_image_bytes,
                });
            }

            if m.input_len > 0 {
                for &(s, e, other) in &input_ranges {
                    if m.input_offset < e && s < in_end {
                        return Err(ProfibusError::IoMappingOverlap {
                            area: "%I",
                            first: other.to_string(),
                            second: slave.name.clone(),
                        });
                    }
                }
                input_ranges.push((m.input_offset, in_end, slave.name.as_str()));
            }
            if m.output_len > 0 {
                for &(s, e, other) in &output_ranges {
                    if m.output_offset < e && s < out_end {
                        return Err(ProfibusError::IoMappingOverlap {
                            area: "%Q",
                            first: other.to_string(),
                            second: slave.name.clone(),
                        });
                    }
                }
                output_ranges.push((m.output_offset, out_end, slave.name.as_str()));
            }
        }

        let status_len = 2usize.saturating_add(self.slaves.len());
        let status_end = self
            .status_marker_offset
            .checked_add(status_len)
            .ok_or(ProfibusError::IoMappingOutOfBounds {
                area: "%M",
                offset: self.status_marker_offset,
                len: status_len,
                capacity: process_image_bytes,
            })?;
        if status_end > process_image_bytes {
            return Err(ProfibusError::IoMappingOutOfBounds {
                area: "%M",
                offset: self.status_marker_offset,
                len: status_len,
                capacity: process_image_bytes,
            });
        }

        Ok(())
    }

    /// Returns a built-in 2-slave virtual PROFIBUS DP configuration for Studio demos and tests.
    pub fn demo_default() -> Self {
        Self {
            master_address: 1,
            baud_rate: ProfibusBaudRate::B1500000,
            cycle_period_ms: 20,
            bus_watchdog_ms: 1000,
            retry_limit: 3,
            recovery_backoff_ms: 500,
            status_marker_offset: 100,
            status_tag_prefix: "PB".to_string(),
            slaves: vec![
                ProfibusSlaveConfig {
                    name: "RIO_Rack_3".to_string(),
                    station_address: 3,
                    ident_number: 0x4650,
                    gsd_path: Some("fieldbus/ferrite_rio.gsd".to_string()),
                    modules: vec!["2B IN / 2B OUT".to_string()],
                    io_mapping: IoSliceMapping {
                        input_offset: 16,
                        input_len: 2,
                        output_offset: 16,
                        output_len: 2,
                    },
                    watchdog_ms: 500,
                    diag_max_len: 32,
                    user_prm_data: vec![0x00, 0x01],
                    dpv1_enabled: true,
                    fail_safe_clear_inputs: true,
                },
                ProfibusSlaveConfig {
                    name: "Valve_Island_4".to_string(),
                    station_address: 4,
                    ident_number: 0x4650,
                    gsd_path: Some("fieldbus/ferrite_rio.gsd".to_string()),
                    modules: vec!["4B IN".to_string(), "2B OUT".to_string()],
                    io_mapping: IoSliceMapping {
                        input_offset: 18,
                        input_len: 4,
                        output_offset: 18,
                        output_len: 2,
                    },
                    watchdog_ms: 500,
                    diag_max_len: 32,
                    user_prm_data: vec![0x00, 0x02],
                    dpv1_enabled: true,
                    fail_safe_clear_inputs: true,
                },
            ],
        }
    }
}
