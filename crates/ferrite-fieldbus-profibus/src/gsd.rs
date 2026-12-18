//! Minimal EN 50170 / IEC 61158-subset PROFIBUS DP GSD (Device Station Description) parser.
//!
//! No external vendor GSD crate is used; this module parses standard text `.gsd` keywords
//! required to validate station `Ident_Number`, supported baud rates, diagnostic capacity,
//! and module-derived cyclic input/output byte sizes.

use crate::config::{MIN_DP_DIAG_LEN, ProfibusBaudRate, ProfibusSlaveConfig};
use crate::error::ProfibusError;

/// A single module entry declared between `Module = "..." 0x..` and `EndModule`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GsdModule {
    pub name: String,
    pub config_bytes: Vec<u8>,
    pub input_bytes: usize,
    pub output_bytes: usize,
}

/// Parsed PROFIBUS DP device description from a `.gsd` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GsdDevice {
    pub gsd_revision: u8,
    pub vendor_name: String,
    pub model_name: String,
    pub ident_number: u16,
    pub supported_bauds: Vec<ProfibusBaudRate>,
    pub max_diag_data_len: usize,
    pub max_input_len: usize,
    pub max_output_len: usize,
    pub max_data_len: usize,
    pub max_module: usize,
    pub fail_safe: bool,
    pub dpv1_slave: bool,
    pub modules: Vec<GsdModule>,
}

/// Decodes PROFIBUS DP configuration bytes (`Chk_Cfg`) into `(input_bytes, output_bytes)`.
///
/// Supports both compact format bytes (bits 5..4 != 00) and special format bytes (bits 5..4 == 00).
pub fn decode_dp_config_bytes(cfg: &[u8]) -> Result<(usize, usize), ProfibusError> {
    let mut total_in = 0usize;
    let mut total_out = 0usize;
    let mut i = 0usize;

    while i < cfg.len() {
        let b = cfg[i];
        let dir = (b >> 4) & 0x03;
        if dir == 0 {
            // Special format identifier (EN 50170 §4.2.2)
            let kind = (b >> 6) & 0x03;
            let manuf_len = (b & 0x0F) as usize;
            i += 1;
            match kind {
                0 => {
                    // Empty placeholder or manufacturer-specific bytes
                    if i.checked_add(manuf_len).is_none_or(|end| end > cfg.len()) {
                        return Err(ProfibusError::GsdValidation(
                            "Truncated special empty/manufacturer DP config bytes".to_string(),
                        ));
                    }
                    i += manuf_len;
                }
                1 => {
                    // 1 length byte for Inputs
                    let len_b = *cfg.get(i).ok_or_else(|| {
                        ProfibusError::GsdValidation(
                            "Missing input length byte in special DP config".to_string(),
                        )
                    })?;
                    i += 1;
                    total_in = total_in.saturating_add(decode_special_len_byte(len_b));
                    if i.checked_add(manuf_len).is_none_or(|end| end > cfg.len()) {
                        return Err(ProfibusError::GsdValidation(
                            "Truncated manufacturer bytes in special input config".to_string(),
                        ));
                    }
                    i += manuf_len;
                }
                2 => {
                    // 1 length byte for Outputs
                    let len_b = *cfg.get(i).ok_or_else(|| {
                        ProfibusError::GsdValidation(
                            "Missing output length byte in special DP config".to_string(),
                        )
                    })?;
                    i += 1;
                    total_out = total_out.saturating_add(decode_special_len_byte(len_b));
                    if i.checked_add(manuf_len).is_none_or(|end| end > cfg.len()) {
                        return Err(ProfibusError::GsdValidation(
                            "Truncated manufacturer bytes in special output config".to_string(),
                        ));
                    }
                    i += manuf_len;
                }
                _ => {
                    // 1 length byte for Outputs, followed by 1 length byte for Inputs
                    let out_b = *cfg.get(i).ok_or_else(|| {
                        ProfibusError::GsdValidation(
                            "Missing output length byte in special I/O config".to_string(),
                        )
                    })?;
                    let in_b = *cfg.get(i + 1).ok_or_else(|| {
                        ProfibusError::GsdValidation(
                            "Missing input length byte in special I/O config".to_string(),
                        )
                    })?;
                    i += 2;
                    total_out = total_out.saturating_add(decode_special_len_byte(out_b));
                    total_in = total_in.saturating_add(decode_special_len_byte(in_b));
                    if i.checked_add(manuf_len).is_none_or(|end| end > cfg.len()) {
                        return Err(ProfibusError::GsdValidation(
                            "Truncated manufacturer bytes in special I/O config".to_string(),
                        ));
                    }
                    i += manuf_len;
                }
            }
        } else {
            // Compact format byte:
            //   bit 6: 0 = Byte (x1), 1 = Word (x2)
            //   bits 5..4: 01 = Input, 10 = Output, 11 = Input+Output
            //   bits 3..0: length - 1 (1..=16)
            let width = if (b & 0x40) != 0 { 2usize } else { 1usize };
            let count = ((b & 0x0F) as usize) + 1;
            let byte_len = count.saturating_mul(width);
            if (dir & 0x01) != 0 {
                total_in = total_in.saturating_add(byte_len);
            }
            if (dir & 0x02) != 0 {
                total_out = total_out.saturating_add(byte_len);
            }
            i += 1;
        }
    }

    Ok((total_in, total_out))
}

fn decode_special_len_byte(b: u8) -> usize {
    let width = if (b & 0x40) != 0 { 2usize } else { 1usize };
    let count = ((b & 0x3F) as usize) + 1;
    count.saturating_mul(width)
}

fn strip_comment(line: &str) -> &str {
    let mut in_quotes = false;
    for (idx, ch) in line.char_indices() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ';' if !in_quotes => return &line[..idx],
            _ => {}
        }
    }
    line
}

fn parse_u64_gsd(raw: &str, line_no: usize) -> Result<u64, ProfibusError> {
    let trimmed = raw.trim();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        u64::from_str_radix(hex, 16).map_err(|e| ProfibusError::GsdParse {
            line: line_no,
            message: format!("invalid hex integer '{trimmed}': {e}"),
        })
    } else {
        trimmed.parse::<u64>().map_err(|e| ProfibusError::GsdParse {
            line: line_no,
            message: format!("invalid decimal integer '{trimmed}': {e}"),
        })
    }
}

fn parse_quoted_and_rest(raw: &str, line_no: usize) -> Result<(String, &str), ProfibusError> {
    let trimmed = raw.trim();
    let Some(after_open) = trimmed.strip_prefix('"') else {
        return Err(ProfibusError::GsdParse {
            line: line_no,
            message: format!("expected quoted string, got '{trimmed}'"),
        });
    };
    let Some(close_idx) = after_open.find('"') else {
        return Err(ProfibusError::GsdParse {
            line: line_no,
            message: format!("unterminated quoted string '{trimmed}'"),
        });
    };
    Ok((
        after_open[..close_idx].to_string(),
        after_open[close_idx + 1..].trim(),
    ))
}

/// Parses a PROFIBUS DP `.gsd` text document into a validated [`GsdDevice`].
pub fn parse_gsd(src: &str) -> Result<GsdDevice, ProfibusError> {
    let mut saw_header = false;
    let mut gsd_revision = 1u8;
    let mut vendor_name = String::new();
    let mut model_name = String::new();
    let mut ident_number: Option<u16> = None;
    let mut supported_bauds = Vec::new();
    let mut max_diag_data_len = 6usize;
    let mut max_input_len = 0usize;
    let mut max_output_len = 0usize;
    let mut max_data_len = 0usize;
    let mut max_module = 1usize;
    let mut fail_safe = false;
    let mut dpv1_slave = false;
    let mut modules = Vec::new();
    let mut in_module = false;

    for (idx, raw_line) in src.lines().enumerate() {
        let line_no = idx + 1;
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line.eq_ignore_ascii_case("#Profibus_DP") {
            saw_header = true;
            continue;
        }
        if line.eq_ignore_ascii_case("EndModule") {
            in_module = false;
            continue;
        }
        let Some((key_raw, val_raw)) = line.split_once('=') else {
            if in_module {
                continue;
            }
            return Err(ProfibusError::GsdParse {
                line: line_no,
                message: format!("expected 'Key = Value', got '{line}'"),
            });
        };
        let key = key_raw.trim();
        let val = val_raw.trim();

        if key.eq_ignore_ascii_case("Module") {
            let (name, rest) = parse_quoted_and_rest(val, line_no)?;
            let mut config_bytes = Vec::new();
            for part in rest.split(',') {
                let token = part.trim();
                if token.is_empty() {
                    continue;
                }
                let byte_val = parse_u64_gsd(token, line_no)?;
                if byte_val > u8::MAX as u64 {
                    return Err(ProfibusError::GsdParse {
                        line: line_no,
                        message: format!("module config byte 0x{byte_val:X} exceeds 0xFF"),
                    });
                }
                config_bytes.push(byte_val as u8);
            }
            if config_bytes.is_empty() {
                return Err(ProfibusError::GsdParse {
                    line: line_no,
                    message: format!("module '{name}' must define at least one config byte"),
                });
            }
            let (input_bytes, output_bytes) = decode_dp_config_bytes(&config_bytes)?;
            modules.push(GsdModule {
                name,
                config_bytes,
                input_bytes,
                output_bytes,
            });
            in_module = true;
            continue;
        }

        if in_module {
            // Optional module-scoped lines (e.g. Module_Reference, Ext_Module_Prm_Data_Len)
            continue;
        }

        if let Some(&baud) = ProfibusBaudRate::ALL
            .iter()
            .find(|b| b.gsd_key().eq_ignore_ascii_case(key))
        {
            if parse_u64_gsd(val, line_no)? != 0 && !supported_bauds.contains(&baud) {
                supported_bauds.push(baud);
            }
            continue;
        }

        if key.eq_ignore_ascii_case("GSD_Revision") {
            gsd_revision = parse_u64_gsd(val, line_no)?.min(u8::MAX as u64) as u8;
        } else if key.eq_ignore_ascii_case("Vendor_Name") {
            let (s, _) = parse_quoted_and_rest(val, line_no)?;
            vendor_name = s;
        } else if key.eq_ignore_ascii_case("Model_Name") {
            let (s, _) = parse_quoted_and_rest(val, line_no)?;
            model_name = s;
        } else if key.eq_ignore_ascii_case("Ident_Number") {
            let n = parse_u64_gsd(val, line_no)?;
            if n > u16::MAX as u64 {
                return Err(ProfibusError::GsdParse {
                    line: line_no,
                    message: format!("Ident_Number 0x{n:X} exceeds 0xFFFF"),
                });
            }
            ident_number = Some(n as u16);
        } else if key.eq_ignore_ascii_case("Max_Diag_Data_Len") {
            max_diag_data_len = parse_u64_gsd(val, line_no)? as usize;
        } else if key.eq_ignore_ascii_case("Max_Input_Len") {
            max_input_len = parse_u64_gsd(val, line_no)? as usize;
        } else if key.eq_ignore_ascii_case("Max_Output_Len") {
            max_output_len = parse_u64_gsd(val, line_no)? as usize;
        } else if key.eq_ignore_ascii_case("Max_Data_Len") {
            max_data_len = parse_u64_gsd(val, line_no)? as usize;
        } else if key.eq_ignore_ascii_case("Max_Module") {
            max_module = parse_u64_gsd(val, line_no)? as usize;
        } else if key.eq_ignore_ascii_case("Fail_Safe") {
            fail_safe = parse_u64_gsd(val, line_no)? != 0;
        } else if key.eq_ignore_ascii_case("DPV1_Slave") {
            dpv1_slave = parse_u64_gsd(val, line_no)? != 0;
        }
    }

    if !saw_header {
        return Err(ProfibusError::GsdValidation(
            "Missing required '#Profibus_DP' header".to_string(),
        ));
    }
    let ident_number = ident_number.ok_or_else(|| {
        ProfibusError::GsdValidation("Missing required 'Ident_Number' entry".to_string())
    })?;
    if max_diag_data_len < MIN_DP_DIAG_LEN {
        return Err(ProfibusError::GsdValidation(format!(
            "Max_Diag_Data_Len ({max_diag_data_len}) must be >= {MIN_DP_DIAG_LEN}"
        )));
    }
    if supported_bauds.is_empty() {
        return Err(ProfibusError::GsdValidation(
            "GSD must declare at least one supported baud rate (*_supp = 1)".to_string(),
        ));
    }
    if modules.is_empty() {
        return Err(ProfibusError::GsdValidation(
            "GSD must declare at least one Module entry".to_string(),
        ));
    }
    if max_data_len == 0 {
        max_data_len = max_input_len.saturating_add(max_output_len);
    }

    Ok(GsdDevice {
        gsd_revision,
        vendor_name,
        model_name,
        ident_number,
        supported_bauds,
        max_diag_data_len,
        max_input_len,
        max_output_len,
        max_data_len,
        max_module,
        fail_safe,
        dpv1_slave,
        modules,
    })
}

impl GsdDevice {
    /// Validates a slave configuration against this GSD and compiles its `Chk_Cfg` byte sequence.
    pub fn validate_slave_config(
        &self,
        slave: &ProfibusSlaveConfig,
        baud_rate: ProfibusBaudRate,
    ) -> Result<Vec<u8>, ProfibusError> {
        if slave.ident_number != self.ident_number {
            return Err(ProfibusError::IdentMismatch {
                station: slave.station_address,
                expected: self.ident_number,
                got: slave.ident_number,
            });
        }
        if !self.supported_bauds.contains(&baud_rate) {
            return Err(ProfibusError::GsdValidation(format!(
                "Slave '{}' (Ident 0x{:04X}) does not support baud rate {}",
                slave.name,
                self.ident_number,
                baud_rate.label()
            )));
        }
        if slave.modules.is_empty() {
            return Err(ProfibusError::GsdValidation(format!(
                "Slave '{}' must select at least one GSD module",
                slave.name
            )));
        }
        if slave.modules.len() > self.max_module {
            return Err(ProfibusError::GsdValidation(format!(
                "Slave '{}' selects {} modules, exceeding GSD Max_Module={}",
                slave.name,
                slave.modules.len(),
                self.max_module
            )));
        }
        if slave.diag_max_len > self.max_diag_data_len {
            return Err(ProfibusError::GsdValidation(format!(
                "Slave '{}' diag_max_len={} exceeds GSD Max_Diag_Data_Len={}",
                slave.name, slave.diag_max_len, self.max_diag_data_len
            )));
        }
        if slave.dpv1_enabled && !self.dpv1_slave {
            return Err(ProfibusError::GsdValidation(format!(
                "Slave '{}' enables DP-V1, but GSD has DPV1_Slave = 0",
                slave.name
            )));
        }

        let mut cfg_bytes = Vec::new();
        let mut total_in = 0usize;
        let mut total_out = 0usize;

        for mod_name in &slave.modules {
            let Some(m) = self
                .modules
                .iter()
                .find(|entry| entry.name.eq_ignore_ascii_case(mod_name))
            else {
                return Err(ProfibusError::GsdValidation(format!(
                    "Slave '{}' references unknown GSD module '{mod_name}'",
                    slave.name
                )));
            };
            cfg_bytes.extend_from_slice(&m.config_bytes);
            total_in = total_in.saturating_add(m.input_bytes);
            total_out = total_out.saturating_add(m.output_bytes);
        }

        if self.max_input_len > 0 && total_in > self.max_input_len {
            return Err(ProfibusError::GsdValidation(format!(
                "Slave '{}' input size {total_in}B exceeds GSD Max_Input_Len={}B",
                slave.name, self.max_input_len
            )));
        }
        if self.max_output_len > 0 && total_out > self.max_output_len {
            return Err(ProfibusError::GsdValidation(format!(
                "Slave '{}' output size {total_out}B exceeds GSD Max_Output_Len={}B",
                slave.name, self.max_output_len
            )));
        }
        if self.max_data_len > 0 && total_in.saturating_add(total_out) > self.max_data_len {
            return Err(ProfibusError::GsdValidation(format!(
                "Slave '{}' total I/O {}B exceeds GSD Max_Data_Len={}B",
                slave.name,
                total_in.saturating_add(total_out),
                self.max_data_len
            )));
        }
        if slave.io_mapping.input_len != total_in || slave.io_mapping.output_len != total_out {
            return Err(ProfibusError::ConfigLengthMismatch {
                station: slave.station_address,
                expected_in: total_in,
                expected_out: total_out,
                actual_in: slave.io_mapping.input_len,
                actual_out: slave.io_mapping.output_len,
            });
        }

        Ok(cfg_bytes)
    }
}

/// Built-in reference GSD used by the Studio demo virtual bus and unit tests.
pub const DEFAULT_FERRITE_RIO_GSD: &str = r#"; FerritePLC Virtual Remote I/O GSD (EN 50170 subset)
#Profibus_DP
GSD_Revision        = 3
Vendor_Name         = "FerritePLC"
Model_Name          = "Virtual RIO-DP"
Ident_Number        = 0x4650
9.6_supp            = 1
19.2_supp           = 1
45.45_supp          = 1
93.75_supp          = 1
187.5_supp          = 1
500_supp            = 1
1.5M_supp           = 1
3M_supp             = 1
6M_supp             = 1
12M_supp            = 1
Max_Diag_Data_Len   = 64
Max_Input_Len       = 64
Max_Output_Len      = 64
Max_Data_Len        = 128
Max_Module          = 8
Fail_Safe           = 1
DPV1_Slave          = 1

Module = "2B IN / 2B OUT" 0x31
EndModule

Module = "4B IN" 0x13
EndModule

Module = "2B OUT" 0x21
EndModule

Module = "4B IN / 4B OUT" 0x33
EndModule
"#;
