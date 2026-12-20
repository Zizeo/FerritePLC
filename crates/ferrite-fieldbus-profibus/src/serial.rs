//! OS serial RS-485 transport (`8E1` framing) and COM port enumeration for PROFIBUS DP.

use std::fmt;
use std::io::{ErrorKind, Read, Write};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serialport::{DataBits, FlowControl, Parity, SerialPortType, StopBits};

use crate::config::ProfibusBaudRate;
use crate::error::ProfibusError;
use crate::frame::{SC, SD1, SD2};
use crate::master::ProfibusTransport;

/// Metadata for an OS serial port discovered via `serialport::available_ports`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerialPortInfo {
    pub port_name: String,
    pub description: String,
    pub vid: Option<u16>,
    pub pid: Option<u16>,
    pub is_usb: bool,
}

impl fmt::Display for SerialPortInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.description.is_empty() {
            write!(f, "{}", self.port_name)
        } else {
            write!(f, "{} ({})", self.port_name, self.description)
        }
    }
}

/// Enumerates available OS serial ports, sorting USB-serial adapters first then by port name.
pub fn list_available_ports() -> Vec<SerialPortInfo> {
    let Ok(ports) = serialport::available_ports() else {
        return Vec::new();
    };
    let mut out: Vec<SerialPortInfo> = ports
        .into_iter()
        .map(|p| match p.port_type {
            SerialPortType::UsbPort(info) => {
                let mut parts = Vec::new();
                if let Some(m) = info.manufacturer.filter(|s| !s.trim().is_empty()) {
                    parts.push(m);
                }
                if let Some(prod) = info.product.filter(|s| !s.trim().is_empty()) {
                    parts.push(prod);
                }
                let description = if parts.is_empty() {
                    format!("USB {:04X}:{:04X}", info.vid, info.pid)
                } else {
                    parts.join(" ")
                };
                SerialPortInfo {
                    port_name: p.port_name,
                    description,
                    vid: Some(info.vid),
                    pid: Some(info.pid),
                    is_usb: true,
                }
            }
            SerialPortType::BluetoothPort => SerialPortInfo {
                port_name: p.port_name,
                description: "Bluetooth Serial".to_string(),
                vid: None,
                pid: None,
                is_usb: false,
            },
            SerialPortType::PciPort => SerialPortInfo {
                port_name: p.port_name,
                description: "PCI Serial".to_string(),
                vid: None,
                pid: None,
                is_usb: false,
            },
            SerialPortType::Unknown => SerialPortInfo {
                port_name: p.port_name,
                description: "Serial Port".to_string(),
                vid: None,
                pid: None,
                is_usb: false,
            },
        })
        .collect();

    out.sort_by(|a, b| {
        b.is_usb
            .cmp(&a.is_usb)
            .then_with(|| a.port_name.cmp(&b.port_name))
    });
    out
}

/// PROFIBUS RS-485 synchronization idle time `T_syn` (33 bit times, minimum 100 µs).
pub fn t_syn_duration(baud: ProfibusBaudRate) -> Duration {
    let bps = baud.bps() as u64;
    if bps == 0 {
        return Duration::from_millis(4);
    }
    let us = (33_000_000u64 / bps).max(100);
    Duration::from_micros(us)
}

/// PROFIBUS FDL transport over a serial RS-485 adapter configured for `8E1` framing.
pub struct SerialProfibusTransport<P: Read + Write = Box<dyn serialport::SerialPort>> {
    port: P,
    baud_rate: ProfibusBaudRate,
    t_syn: Duration,
    rx_delay_enabled: bool,
}

impl SerialProfibusTransport<Box<dyn serialport::SerialPort>> {
    /// Opens an OS serial port (`COMx` / `/dev/ttyUSB*`) with PROFIBUS `8E1` framing.
    pub fn open(
        port_name: &str,
        baud_rate: ProfibusBaudRate,
        timeout_ms: u64,
    ) -> Result<Self, ProfibusError> {
        let port = serialport::new(port_name, baud_rate.bps())
            .data_bits(DataBits::Eight)
            .parity(Parity::Even)
            .stop_bits(StopBits::One)
            .flow_control(FlowControl::None)
            .timeout(Duration::from_millis(timeout_ms.max(5)))
            .open()
            .map_err(|e| {
                ProfibusError::Transport(format!(
                    "Failed to open serial port '{port_name}' at {}: {e}",
                    baud_rate.label()
                ))
            })?;

        Ok(Self {
            port,
            baud_rate,
            t_syn: t_syn_duration(baud_rate),
            rx_delay_enabled: true,
        })
    }
}

impl<P: Read + Write> SerialProfibusTransport<P> {
    /// Wraps an arbitrary `Read + Write` stream (used for deterministic mock serial tests).
    pub fn from_stream(port: P, baud_rate: ProfibusBaudRate) -> Self {
        Self {
            port,
            baud_rate,
            t_syn: Duration::ZERO,
            rx_delay_enabled: false,
        }
    }

    pub fn baud_rate(&self) -> ProfibusBaudRate {
        self.baud_rate
    }

    fn read_exact_or_offline(&mut self, buf: &mut [u8], dest: u8) -> Result<(), ProfibusError> {
        let mut offset = 0usize;
        while offset < buf.len() {
            match self.port.read(&mut buf[offset..]) {
                Ok(0) => return Err(ProfibusError::SlaveOffline(dest)),
                Ok(n) => offset += n,
                Err(e)
                    if matches!(
                        e.kind(),
                        ErrorKind::TimedOut | ErrorKind::WouldBlock
                    ) =>
                {
                    return Err(ProfibusError::SlaveOffline(dest));
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => {
                    return Err(ProfibusError::Transport(format!("Serial read error: {e}")));
                }
            }
        }
        Ok(())
    }
}

fn extract_dest_addr(request: &[u8]) -> u8 {
    match request.first().copied() {
        Some(SD1) if request.len() >= 2 => request[1] & 0x7F,
        Some(SD2) if request.len() >= 5 => request[4] & 0x7F,
        _ => 0,
    }
}

impl<P: Read + Write> ProfibusTransport for SerialProfibusTransport<P> {
    fn exchange_frame(&mut self, request: &[u8]) -> Result<Vec<u8>, ProfibusError> {
        let dest = extract_dest_addr(request);
        if self.rx_delay_enabled && !self.t_syn.is_zero() {
            thread::sleep(self.t_syn.min(Duration::from_millis(5)));
        }

        self.port
            .write_all(request)
            .map_err(|e| ProfibusError::Transport(format!("Serial write error: {e}")))?;
        self.port
            .flush()
            .map_err(|e| ProfibusError::Transport(format!("Serial flush error: {e}")))?;

        let mut first = [0u8; 1];
        self.read_exact_or_offline(&mut first, dest)?;

        match first[0] {
            SC => Ok(vec![SC]),
            SD1 => {
                let mut frame = vec![SD1, 0, 0, 0, 0, 0];
                self.read_exact_or_offline(&mut frame[1..], dest)?;
                Ok(frame)
            }
            SD2 => {
                let mut hdr = [0u8; 3];
                self.read_exact_or_offline(&mut hdr, dest)?;
                let le = hdr[0];
                let ler = hdr[1];
                if le != ler {
                    return Err(ProfibusError::LengthMismatch { le, ler });
                }
                if hdr[2] != SD2 {
                    return Err(ProfibusError::InvalidDelimiter(hdr[2]));
                }
                if le < 3 {
                    return Err(ProfibusError::FrameTooShort {
                        got: le as usize,
                        min: 3,
                    });
                }
                let rem_len = (le as usize) + 2; // payload (LE) + FCS + ED
                let mut frame = Vec::with_capacity(4 + rem_len);
                frame.push(SD2);
                frame.extend_from_slice(&hdr);
                frame.resize(4 + rem_len, 0);
                self.read_exact_or_offline(&mut frame[4..], dest)?;
                Ok(frame)
            }
            other => Err(ProfibusError::InvalidDelimiter(other)),
        }
    }
}
