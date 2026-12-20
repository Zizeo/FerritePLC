//! EN 50170 / IEC 61158 PROFIBUS FDL frame encoding, decoding, and FCS checksum validation.

use crate::error::ProfibusError;

/// Start delimiter for fixed-length frames without data field (`SD1`).
pub const SD1: u8 = 0x10;
/// Start delimiter for variable-length frames (`SD2`).
pub const SD2: u8 = 0x68;
/// Start delimiter for fixed-length frames with 8-byte data field (`SD3`).
pub const SD3: u8 = 0xA2;
/// Start delimiter for token frames (`SD4`).
pub const SD4: u8 = 0xDC;
/// Single-character short acknowledgment (`SC`).
pub const SC: u8 = 0xE5;
/// End delimiter (`ED`).
pub const ED: u8 = 0x16;

/// Address extension flag indicating DSAP/SSAP bytes follow the FC byte.
pub const ADDR_EXT_FLAG: u8 = 0x80;

/// Standard PROFIBUS DP Service Access Points (SAPs).
pub const SAP_GET_CFG: u8 = 59;
pub const SAP_SLAVE_DIAG: u8 = 60;
pub const SAP_SET_PRM: u8 = 61;
pub const SAP_CHK_CFG: u8 = 62;
pub const SAP_DPV1_MSAC1: u8 = 51;

/// Common FDL Function Code values used by DP-V0/DP-V1 exchanges and discovery.
pub const FC_REQUEST_FDL_STATUS: u8 = 0x49;
pub const FC_RESPONSE_FDL_STATUS_OK: u8 = 0x00;
pub const FC_REQUEST_DATA_EXCHANGE: u8 = 0x6D;
pub const FC_RESPONSE_DATA_EXCHANGE: u8 = 0x08;
pub const FC_REQUEST_SRD_HIGH: u8 = 0x6C;
pub const FC_RESPONSE_OK: u8 = 0x08;

/// DP-V1 acyclic function codes inside the SAP 51 payload.
pub const DPV1_FN_READ: u8 = 0x5E;
pub const DPV1_FN_WRITE: u8 = 0x5F;
pub const DPV1_FN_ERR_MASK: u8 = 0x80;

/// Computes the 8-bit modulo-256 FDL Frame Check Sequence (FCS) over `bytes`.
pub fn compute_fcs(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |acc, &b| acc.wrapping_add(b))
}

/// PROFIBUS FDL frame representation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FdlFrame {
    /// Single-character short acknowledge (`0xE5`).
    ShortAck,
    /// Fixed-length frame with no data field (`SD1 DA SA FC FCS ED`).
    FixedNoData { da: u8, sa: u8, fc: u8 },
    /// Variable-length frame (`SD2 LE LEr SD2 DA SA FC [DSAP SSAP] DU... FCS ED`).
    Variable {
        da: u8,
        sa: u8,
        fc: u8,
        dsap: Option<u8>,
        ssap: Option<u8>,
        du: Vec<u8>,
    },
}

impl FdlFrame {
    /// Encodes the frame into wire bytes including length parity, FCS, and end delimiter.
    pub fn encode(&self) -> Result<Vec<u8>, ProfibusError> {
        match self {
            Self::ShortAck => Ok(vec![SC]),
            Self::FixedNoData { da, sa, fc } => {
                let da_b = *da & 0x7F;
                let sa_b = *sa & 0x7F;
                let fcs = compute_fcs(&[da_b, sa_b, *fc]);
                Ok(vec![SD1, da_b, sa_b, *fc, fcs, ED])
            }
            Self::Variable {
                da,
                sa,
                fc,
                dsap,
                ssap,
                du,
            } => {
                let has_sap = dsap.is_some() && ssap.is_some();
                if dsap.is_some() != ssap.is_some() {
                    return Err(ProfibusError::Transport(
                        "Variable frame must specify both DSAP and SSAP or neither".to_string(),
                    ));
                }
                let sap_len = if has_sap { 2 } else { 0 };
                let le_usize = 3 + sap_len + du.len();
                if le_usize > u8::MAX as usize {
                    return Err(ProfibusError::Transport(format!(
                        "FDL SD2 payload length {le_usize} exceeds 255 bytes"
                    )));
                }
                let le = le_usize as u8;
                let da_b = (*da & 0x7F) | if has_sap { ADDR_EXT_FLAG } else { 0 };
                let sa_b = (*sa & 0x7F) | if has_sap { ADDR_EXT_FLAG } else { 0 };

                let mut out = Vec::with_capacity(le_usize + 6);
                out.push(SD2);
                out.push(le);
                out.push(le);
                out.push(SD2);
                let fcs_start = out.len();
                out.push(da_b);
                out.push(sa_b);
                out.push(*fc);
                if let (Some(d), Some(s)) = (*dsap, *ssap) {
                    out.push(d);
                    out.push(s);
                }
                out.extend_from_slice(du);
                let fcs = compute_fcs(&out[fcs_start..]);
                out.push(fcs);
                out.push(ED);
                Ok(out)
            }
        }
    }

    /// Decodes and strictly validates an FDL frame from wire bytes.
    pub fn decode(buf: &[u8]) -> Result<Self, ProfibusError> {
        let Some(&first) = buf.first() else {
            return Err(ProfibusError::FrameTooShort { got: 0, min: 1 });
        };

        match first {
            SC => {
                if buf.len() != 1 {
                    return Err(ProfibusError::InvalidDelimiter(buf[1]));
                }
                Ok(Self::ShortAck)
            }
            SD1 => {
                if buf.len() < 6 {
                    return Err(ProfibusError::FrameTooShort {
                        got: buf.len(),
                        min: 6,
                    });
                }
                if buf[5] != ED {
                    return Err(ProfibusError::InvalidDelimiter(buf[5]));
                }
                let expected = compute_fcs(&buf[1..4]);
                let got = buf[4];
                if expected != got {
                    return Err(ProfibusError::FcsMismatch { expected, got });
                }
                Ok(Self::FixedNoData {
                    da: buf[1] & 0x7F,
                    sa: buf[2] & 0x7F,
                    fc: buf[3],
                })
            }
            SD2 => {
                if buf.len() < 9 {
                    return Err(ProfibusError::FrameTooShort {
                        got: buf.len(),
                        min: 9,
                    });
                }
                let le = buf[1];
                let ler = buf[2];
                if le != ler {
                    return Err(ProfibusError::LengthMismatch { le, ler });
                }
                if buf[3] != SD2 {
                    return Err(ProfibusError::InvalidDelimiter(buf[3]));
                }
                if le < 3 {
                    return Err(ProfibusError::FrameTooShort {
                        got: le as usize,
                        min: 3,
                    });
                }
                let expected_total = (le as usize) + 6;
                if buf.len() < expected_total {
                    return Err(ProfibusError::FrameTooShort {
                        got: buf.len(),
                        min: expected_total,
                    });
                }
                let end_idx = expected_total - 1;
                if buf[end_idx] != ED {
                    return Err(ProfibusError::InvalidDelimiter(buf[end_idx]));
                }
                let fcs_idx = end_idx - 1;
                let expected = compute_fcs(&buf[4..fcs_idx]);
                let got = buf[fcs_idx];
                if expected != got {
                    return Err(ProfibusError::FcsMismatch { expected, got });
                }

                let raw_da = buf[4];
                let raw_sa = buf[5];
                let fc = buf[6];
                let has_sap = (raw_da & ADDR_EXT_FLAG) != 0 && (raw_sa & ADDR_EXT_FLAG) != 0;

                let (dsap, ssap, du_start) = if has_sap {
                    if (le as usize) < 5 {
                        return Err(ProfibusError::FrameTooShort {
                            got: le as usize,
                            min: 5,
                        });
                    }
                    (Some(buf[7]), Some(buf[8]), 9)
                } else {
                    (None, None, 7)
                };

                Ok(Self::Variable {
                    da: raw_da & 0x7F,
                    sa: raw_sa & 0x7F,
                    fc,
                    dsap,
                    ssap,
                    du: buf[du_start..fcs_idx].to_vec(),
                })
            }
            other => Err(ProfibusError::InvalidDelimiter(other)),
        }
    }
}
