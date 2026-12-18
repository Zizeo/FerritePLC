//! Error types for the PROFIBUS DP master, GSD parser, FDL framing, and I/O bridge.

use thiserror::Error;

/// Errors produced by PROFIBUS DP configuration, GSD parsing, framing, and lifecycle operations.
#[derive(Debug, Error)]
pub enum ProfibusError {
    #[error("Invalid PROFIBUS station address {0} (must be 0..=126)")]
    InvalidStationAddress(u8),

    #[error("PROFIBUS station address {0} is reserved for unaddressed commissioning")]
    ReservedStationAddress(u8),

    #[error("PROFIBUS address conflict on station {address}: {detail}")]
    AddressConflict { address: u8, detail: String },

    #[error("GSD parse error at line {line}: {message}")]
    GsdParse { line: usize, message: String },

    #[error("GSD validation failed: {0}")]
    GsdValidation(String),

    #[error("PROFIBUS {area} I/O mapping overlap between '{first}' and '{second}'")]
    IoMappingOverlap {
        area: &'static str,
        first: String,
        second: String,
    },

    #[error("PROFIBUS {area} I/O mapping {offset}..+{len} exceeds ProcessImage capacity {capacity}")]
    IoMappingOutOfBounds {
        area: &'static str,
        offset: usize,
        len: usize,
        capacity: usize,
    },

    #[error("FDL frame too short ({got} bytes, minimum {min})")]
    FrameTooShort { got: usize, min: usize },

    #[error("Invalid FDL start/end delimiter: 0x{0:02X}")]
    InvalidDelimiter(u8),

    #[error("FDL SD2 length mismatch: LE={le}, LEr={ler}")]
    LengthMismatch { le: u8, ler: u8 },

    #[error("FDL FCS checksum mismatch: expected 0x{expected:02X}, got 0x{got:02X}")]
    FcsMismatch { expected: u8, got: u8 },

    #[error("Station {station} Ident_Number mismatch: expected 0x{expected:04X}, got 0x{got:04X}")]
    IdentMismatch {
        station: u8,
        expected: u16,
        got: u16,
    },

    #[error(
        "Station {station} configuration length mismatch: expected {expected_in}B IN / {expected_out}B OUT, got {actual_in}B IN / {actual_out}B OUT"
    )]
    ConfigLengthMismatch {
        station: u8,
        expected_in: usize,
        expected_out: usize,
        actual_in: usize,
        actual_out: usize,
    },

    #[error("Station {station} watchdog timeout ({elapsed_ms} ms >= {limit_ms} ms)")]
    WatchdogTimeout {
        station: u8,
        elapsed_ms: u64,
        limit_ms: u64,
    },

    #[error("Station {0} is offline / non-existent")]
    SlaveOffline(u8),

    #[error("Station {station} is not in DataExchange (state: {state})")]
    SlaveNotInDataExchange { station: u8, state: String },

    #[error(
        "DP-V1 acyclic fault on station {station}: decode=0x{error_decode:02X}, code1=0x{error_code_1:02X}, code2=0x{error_code_2:02X}"
    )]
    AcyclicFault {
        station: u8,
        error_decode: u8,
        error_code_1: u8,
        error_code_2: u8,
    },

    #[error("PROFIBUS transport error: {0}")]
    Transport(String),

    #[error("PROFIBUS config TOML error: {0}")]
    ConfigToml(String),

    #[error("Core ProcessImage error: {0}")]
    Core(#[from] ferrite_core::CoreError),
}
