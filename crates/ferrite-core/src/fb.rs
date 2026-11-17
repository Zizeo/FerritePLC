use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::types::{IecType, IecValue};

/// Standard IEC 61131-3 Function Block kinds supported across FBD, LD, SFC, and ST.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StandardFbKind {
    /// On-Delay Timer (`IN: BOOL, PT: TIME -> Q: BOOL, ET: TIME`)
    Ton,
    /// Off-Delay Timer (`IN: BOOL, PT: TIME -> Q: BOOL, ET: TIME`)
    Tof,
    /// Pulse Timer (`IN: BOOL, PT: TIME -> Q: BOOL, ET: TIME`)
    Tp,
    /// Count Up (`CU: BOOL, R: BOOL, PV: INT -> Q: BOOL, CV: INT`)
    Ctu,
    /// Count Down (`CD: BOOL, LD: BOOL, PV: INT -> Q: BOOL, CV: INT`)
    Ctd,
    /// Rising Edge Detector (`CLK: BOOL -> Q: BOOL`)
    RTrig,
    /// Falling Edge Detector (`CLK: BOOL -> Q: BOOL`)
    FTrig,
    /// Set-Dominant Bistable (`S1: BOOL, R: BOOL -> Q1: BOOL`)
    Sr,
    /// Reset-Dominant Bistable (`S: BOOL, R1: BOOL -> Q1: BOOL`)
    Rs,
    /// Proportional Corrector: `OUT = Kp * (SP - PV)`
    P,
    /// Proportional-Integral Corrector: `OUT = Kp * (e + (1/Ti) * ∫e dt)`
    Pi,
    /// Parallel PID Corrector: `OUT = Kp * e + (1/Ti) * ∫e dt + Td * de/dt`
    PidParallel,
    /// Series (Interacting) PID Corrector: `C(s) = Kp * (1 + 1/(Ti*s)) * (1 + Td*s)`
    PidSeries,
    /// Mixed (Ideal / Standard ISA) PID Corrector: `OUT = Kp * (e + (1/Ti) * ∫e dt + Td * de/dt)`
    #[serde(alias = "PID")]
    PidMixed,
    /// Up/Down Counter (`CU: BOOL, CD: BOOL, R: BOOL, LD: BOOL, PV: INT -> QU: BOOL, QD: BOOL, CV: INT`)
    Ctud,
    /// Pulse Generator / Blinker (`ENABLE: BOOL, TIMELOW: TIME, TIMEHIGH: TIME -> OUT: BOOL`)
    Blink,
    /// Hysteresis / Schmitt Trigger (`IN: REAL, HIGH: REAL, LOW: REAL -> OUT: BOOL`)
    Hysteresis,
    /// Slew-Rate Limiter (`IN: REAL, ASCEND: REAL, DESCEND: REAL, RESET: BOOL -> OUT: REAL`)
    RampReal,
    /// Linear Analog Scaler (`IN: REAL, IN_MIN: REAL, IN_MAX: REAL, OUT_MIN: REAL, OUT_MAX: REAL -> OUT: REAL, ERR: BOOL`)
    ScaleLin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FbPin {
    En,
    In,
    R,
    Reset,
    Q,
    Q1,
    Qu,
    Qd,
    Sp,
    Pv,
    Err,
    Kp,
    Gain,
    Ti,
    Td,
    OutMin,
    OutMax,
    Out,
    Cv,
    Pt,
    Et,
    Cu,
    Cd,
    Ld,
    Clk,
    S,
    S1,
    R1,
    Enable,
    TimeLow,
    TimeHigh,
    High,
    Low,
    Ascend,
    Descend,
    InMin,
    InMax,
}

impl FbPin {
    fn parse(pin: &str) -> Option<Self> {
        match pin.len() {
            1 => match pin.as_bytes()[0].to_ascii_uppercase() {
                b'R' => Some(Self::R),
                b'Q' => Some(Self::Q),
                b'S' => Some(Self::S),
                _ => None,
            },
            2 => {
                if pin.eq_ignore_ascii_case("EN") {
                    Some(Self::En)
                } else if pin.eq_ignore_ascii_case("IN") {
                    Some(Self::In)
                } else if pin.eq_ignore_ascii_case("SP") {
                    Some(Self::Sp)
                } else if pin.eq_ignore_ascii_case("PV") {
                    Some(Self::Pv)
                } else if pin.eq_ignore_ascii_case("KP") {
                    Some(Self::Kp)
                } else if pin.eq_ignore_ascii_case("TI") {
                    Some(Self::Ti)
                } else if pin.eq_ignore_ascii_case("TD") {
                    Some(Self::Td)
                } else if pin.eq_ignore_ascii_case("CV") {
                    Some(Self::Cv)
                } else if pin.eq_ignore_ascii_case("PT") {
                    Some(Self::Pt)
                } else if pin.eq_ignore_ascii_case("ET") {
                    Some(Self::Et)
                } else if pin.eq_ignore_ascii_case("CU") {
                    Some(Self::Cu)
                } else if pin.eq_ignore_ascii_case("CD") {
                    Some(Self::Cd)
                } else if pin.eq_ignore_ascii_case("LD") {
                    Some(Self::Ld)
                } else if pin.eq_ignore_ascii_case("QU") {
                    Some(Self::Qu)
                } else if pin.eq_ignore_ascii_case("QD") {
                    Some(Self::Qd)
                } else if pin.eq_ignore_ascii_case("S1") {
                    Some(Self::S1)
                } else if pin.eq_ignore_ascii_case("Q1") {
                    Some(Self::Q1)
                } else if pin.eq_ignore_ascii_case("R1") {
                    Some(Self::R1)
                } else {
                    None
                }
            }
            3 => {
                if pin.eq_ignore_ascii_case("ERR") {
                    Some(Self::Err)
                } else if pin.eq_ignore_ascii_case("OUT") {
                    Some(Self::Out)
                } else if pin.eq_ignore_ascii_case("CLK") {
                    Some(Self::Clk)
                } else if pin.eq_ignore_ascii_case("LOW") {
                    Some(Self::Low)
                } else {
                    None
                }
            }
            4 => {
                if pin.eq_ignore_ascii_case("GAIN") {
                    Some(Self::Gain)
                } else if pin.eq_ignore_ascii_case("HIGH") {
                    Some(Self::High)
                } else {
                    None
                }
            }
            5 => {
                if pin.eq_ignore_ascii_case("RESET") {
                    Some(Self::Reset)
                } else {
                    None
                }
            }
            6 => {
                if pin.eq_ignore_ascii_case("ENABLE") {
                    Some(Self::Enable)
                } else if pin.eq_ignore_ascii_case("IN_MIN") {
                    Some(Self::InMin)
                } else if pin.eq_ignore_ascii_case("IN_MAX") {
                    Some(Self::InMax)
                } else if pin.eq_ignore_ascii_case("ASCEND") {
                    Some(Self::Ascend)
                } else {
                    None
                }
            }
            7 => {
                if pin.eq_ignore_ascii_case("OUT_MIN") {
                    Some(Self::OutMin)
                } else if pin.eq_ignore_ascii_case("OUT_MAX") {
                    Some(Self::OutMax)
                } else if pin.eq_ignore_ascii_case("TIMELOW") {
                    Some(Self::TimeLow)
                } else if pin.eq_ignore_ascii_case("DESCEND") {
                    Some(Self::Descend)
                } else {
                    None
                }
            }
            8 => {
                if pin.eq_ignore_ascii_case("TIMEHIGH") {
                    Some(Self::TimeHigh)
                } else {
                    None
                }
            }
            _ => None,
        }
    }
}

impl StandardFbKind {
    pub const ALL: [Self; 19] = [
        Self::Ton,
        Self::Tof,
        Self::Tp,
        Self::Ctu,
        Self::Ctd,
        Self::Ctud,
        Self::RTrig,
        Self::FTrig,
        Self::Sr,
        Self::Rs,
        Self::Blink,
        Self::Hysteresis,
        Self::RampReal,
        Self::ScaleLin,
        Self::P,
        Self::Pi,
        Self::PidParallel,
        Self::PidSeries,
        Self::PidMixed,
    ];

    pub const CORRECTORS: [Self; 5] = [
        Self::P,
        Self::Pi,
        Self::PidParallel,
        Self::PidSeries,
        Self::PidMixed,
    ];

    pub fn is_corrector(self) -> bool {
        matches!(
            self,
            Self::P | Self::Pi | Self::PidParallel | Self::PidSeries | Self::PidMixed
        )
    }

    pub fn has_integral(self) -> bool {
        matches!(
            self,
            Self::Pi | Self::PidParallel | Self::PidSeries | Self::PidMixed
        )
    }

    pub fn has_derivative(self) -> bool {
        matches!(self, Self::PidParallel | Self::PidSeries | Self::PidMixed)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Ton => "TON",
            Self::Tof => "TOF",
            Self::Tp => "TP",
            Self::Ctu => "CTU",
            Self::Ctd => "CTD",
            Self::Ctud => "CTUD",
            Self::RTrig => "R_TRIG",
            Self::FTrig => "F_TRIG",
            Self::Sr => "SR",
            Self::Rs => "RS",
            Self::Blink => "BLINK",
            Self::Hysteresis => "HYSTERESIS",
            Self::RampReal => "RAMP_REAL",
            Self::ScaleLin => "SCALE_LIN",
            Self::P => "P",
            Self::Pi => "PI",
            Self::PidParallel => "PID_PARALLEL",
            Self::PidSeries => "PID_SERIES",
            Self::PidMixed => "PID_MIXED",
        }
    }

    pub fn formula_hint(self) -> &'static str {
        match self {
            Self::P => "u(t) = Kp · e(t)",
            Self::Pi => "u(t) = Kp · [ e(t) + (1/Ti)·∫e(t)dt ]",
            Self::PidParallel => "u(t) = Kp·e(t) + (1/Ti)·∫e(t)dt + Td·de(t)/dt",
            Self::PidSeries => "C(s) = Kp · (1 + 1/(Ti·s)) · (1 + Td·s)",
            Self::PidMixed => "u(t) = Kp · [ e(t) + (1/Ti)·∫e(t)dt + Td·de(t)/dt ]",
            Self::Hysteresis => "OUT = 1 if IN > HIGH; 0 if IN < LOW",
            Self::RampReal => "|d(OUT)/dt| <= ASCEND / DESCEND",
            Self::ScaleLin => "OUT = OUT_MIN + ((IN - IN_MIN)/(IN_MAX - IN_MIN))·(OUT_MAX - OUT_MIN)",
            _ => "",
        }
    }

    pub fn pin_type(self, pin: &str) -> Option<IecType> {
        let p = FbPin::parse(pin)?;
        if self.is_corrector() {
            return match p {
                FbPin::En | FbPin::In | FbPin::R | FbPin::Reset | FbPin::Q => Some(IecType::Bool),
                FbPin::Sp
                | FbPin::Pv
                | FbPin::Err
                | FbPin::Kp
                | FbPin::Gain
                | FbPin::Ti
                | FbPin::Td
                | FbPin::OutMin
                | FbPin::OutMax
                | FbPin::Out
                | FbPin::Cv => Some(IecType::Real),
                _ => None,
            };
        }
        match (self, p) {
            (Self::Ton | Self::Tof | Self::Tp, FbPin::In | FbPin::Q) => Some(IecType::Bool),
            (Self::Ton | Self::Tof | Self::Tp, FbPin::Pt | FbPin::Et) => Some(IecType::Time),
            (Self::Ctu, FbPin::Cu | FbPin::R | FbPin::Q) => Some(IecType::Bool),
            (Self::Ctu, FbPin::Pv | FbPin::Cv) => Some(IecType::Int),
            (Self::Ctd, FbPin::Cd | FbPin::Ld | FbPin::Q) => Some(IecType::Bool),
            (Self::Ctd, FbPin::Pv | FbPin::Cv) => Some(IecType::Int),
            (
                Self::Ctud,
                FbPin::Cu | FbPin::Cd | FbPin::R | FbPin::Ld | FbPin::Qu | FbPin::Qd | FbPin::Q,
            ) => Some(IecType::Bool),
            (Self::Ctud, FbPin::Pv | FbPin::Cv) => Some(IecType::Int),
            (Self::RTrig | Self::FTrig, FbPin::Clk | FbPin::In | FbPin::Q) => Some(IecType::Bool),
            (Self::Sr, FbPin::S1 | FbPin::S | FbPin::R | FbPin::Q1 | FbPin::Q) => {
                Some(IecType::Bool)
            }
            (Self::Rs, FbPin::S | FbPin::R1 | FbPin::R | FbPin::Q1 | FbPin::Q) => {
                Some(IecType::Bool)
            }
            (Self::Blink, FbPin::Enable | FbPin::In | FbPin::Out | FbPin::Q) => Some(IecType::Bool),
            (Self::Blink, FbPin::TimeLow | FbPin::TimeHigh | FbPin::Et) => Some(IecType::Time),
            (Self::Hysteresis, FbPin::In | FbPin::High | FbPin::Low) => Some(IecType::Real),
            (Self::Hysteresis, FbPin::Out | FbPin::Q) => Some(IecType::Bool),
            (Self::RampReal, FbPin::In | FbPin::Ascend | FbPin::Descend | FbPin::Out) => {
                Some(IecType::Real)
            }
            (Self::RampReal, FbPin::Reset | FbPin::R | FbPin::Q) => Some(IecType::Bool),
            (
                Self::ScaleLin,
                FbPin::In
                | FbPin::InMin
                | FbPin::InMax
                | FbPin::OutMin
                | FbPin::OutMax
                | FbPin::Out,
            ) => Some(IecType::Real),
            (Self::ScaleLin, FbPin::Err | FbPin::Q) => Some(IecType::Bool),
            _ => None,
        }
    }
}

impl std::fmt::Display for StandardFbKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PidParallel => write!(f, "PID (Parallel)"),
            Self::PidSeries => write!(f, "PID (Series)"),
            Self::PidMixed => write!(f, "PID (Mixed / ISA)"),
            Self::Pi => write!(f, "PI"),
            Self::P => write!(f, "P"),
            other => write!(f, "{}", other.label()),
        }
    }
}

fn default_kp() -> f32 {
    2.0
}

fn default_ti_s() -> f32 {
    5.0
}

fn default_td_s() -> f32 {
    0.5
}

fn default_out_min() -> f32 {
    -1000.0
}

fn default_out_max() -> f32 {
    1000.0
}

fn default_time_half_ms() -> u64 {
    500
}

fn default_in_max() -> f32 {
    100.0
}

fn default_ramp_rate() -> f32 {
    10.0
}

/// Fixed, allocation-free state for a shared Function Block instance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FbInstance {
    pub name: String,
    pub kind: StandardFbKind,
    #[serde(default)]
    pub comment: String,
    // Boolean pins
    #[serde(default)]
    pub in_bool: bool,
    #[serde(default)]
    pub r_bool: bool,
    #[serde(default)]
    pub s_bool: bool,
    #[serde(default)]
    pub ld_bool: bool,
    #[serde(default)]
    pub cd_bool: bool,
    #[serde(default)]
    pub q: bool,
    #[serde(default)]
    pub qu: bool,
    #[serde(default)]
    pub qd: bool,
    // Timer / Blink pins (ms)
    #[serde(default)]
    pub pt_ms: u64,
    #[serde(default)]
    pub et_ms: u64,
    #[serde(default = "default_time_half_ms")]
    pub time_low_ms: u64,
    #[serde(default = "default_time_half_ms")]
    pub time_high_ms: u64,
    // Counter pins
    #[serde(default)]
    pub pv: i16,
    #[serde(default)]
    pub cv: i16,
    // Corrector (P / PI / PID Parallel / Series / Mixed) & Analog parameters & signals
    #[serde(default = "default_kp")]
    pub kp: f32,
    #[serde(default = "default_ti_s")]
    pub ti_s: f32,
    #[serde(default = "default_td_s")]
    pub td_s: f32,
    #[serde(default)]
    pub sp_real: f32,
    #[serde(default)]
    pub pv_real: f32,
    #[serde(default)]
    pub err_real: f32,
    #[serde(default)]
    pub out_real: f32,
    #[serde(default = "default_out_min")]
    pub out_min: f32,
    #[serde(default = "default_out_max")]
    pub out_max: f32,
    #[serde(default)]
    pub in_min: f32,
    #[serde(default = "default_in_max")]
    pub in_max: f32,
    #[serde(default = "default_ramp_rate")]
    pub ascend_rate: f32,
    #[serde(default = "default_ramp_rate")]
    pub descend_rate: f32,
    #[serde(default)]
    pub integral_accum: f32,
    #[serde(default)]
    pub prev_err: f32,
    #[serde(default)]
    pub has_prev_sample: bool,
    #[serde(default)]
    pub direct_err_mode: bool,
    // Internal edge/pulse memory
    #[serde(default)]
    pub prev_in: bool,
    #[serde(default)]
    pub prev_cd: bool,
    #[serde(default)]
    pub running: bool,
}

impl FbInstance {
    /// Resets runtime state and accumulators of the Function Block instance to defaults.
    pub fn reset(&mut self) {
        self.in_bool = self.kind.is_corrector();
        self.r_bool = false;
        self.s_bool = false;
        self.ld_bool = false;
        self.cd_bool = false;
        self.q = false;
        self.qu = false;
        self.qd = false;
        self.et_ms = 0;
        self.cv = 0;
        self.err_real = 0.0;
        self.out_real = 0.0;
        self.integral_accum = 0.0;
        self.prev_err = 0.0;
        self.has_prev_sample = false;
        self.prev_in = false;
        self.prev_cd = false;
        self.running = false;
    }

    pub fn new(name: impl Into<String>, kind: StandardFbKind) -> Self {
        let (out_min, out_max) = match kind {
            StandardFbKind::Hysteresis => (20.0, 80.0),
            StandardFbKind::ScaleLin => (0.0, 100.0),
            _ => (default_out_min(), default_out_max()),
        };
        let mut inst = Self {
            name: name.into(),
            kind,
            comment: String::new(),
            in_bool: kind.is_corrector(),
            r_bool: false,
            s_bool: false,
            ld_bool: false,
            cd_bool: false,
            q: false,
            qu: false,
            qd: false,
            pt_ms: 1000,
            et_ms: 0,
            time_low_ms: default_time_half_ms(),
            time_high_ms: default_time_half_ms(),
            pv: 0,
            cv: 0,
            kp: default_kp(),
            ti_s: default_ti_s(),
            td_s: default_td_s(),
            sp_real: 0.0,
            pv_real: 0.0,
            err_real: 0.0,
            out_real: 0.0,
            out_min,
            out_max,
            in_min: 0.0,
            in_max: default_in_max(),
            ascend_rate: default_ramp_rate(),
            descend_rate: default_ramp_rate(),
            integral_accum: 0.0,
            prev_err: 0.0,
            has_prev_sample: false,
            direct_err_mode: false,
            prev_in: false,
            prev_cd: false,
            running: false,
        };
        if kind == StandardFbKind::FTrig {
            inst.prev_in = false;
        }
        inst
    }

    pub fn read_pin(&self, pin: &str) -> Result<IecValue, CoreError> {
        let Some(p) = FbPin::parse(pin) else {
            return Err(CoreError::UnknownFbPin {
                instance: self.name.clone(),
                pin: pin.to_string(),
            });
        };
        if self.kind.is_corrector() {
            return match p {
                FbPin::En | FbPin::In => Ok(IecValue::Bool(self.in_bool)),
                FbPin::R | FbPin::Reset => Ok(IecValue::Bool(self.r_bool)),
                FbPin::Q => Ok(IecValue::Bool(self.q)),
                FbPin::Sp => Ok(IecValue::Real(self.sp_real)),
                FbPin::Pv => Ok(IecValue::Real(self.pv_real)),
                FbPin::Err => Ok(IecValue::Real(self.err_real)),
                FbPin::Kp | FbPin::Gain => Ok(IecValue::Real(self.kp)),
                FbPin::Ti => Ok(IecValue::Real(self.ti_s)),
                FbPin::Td => Ok(IecValue::Real(self.td_s)),
                FbPin::OutMin => Ok(IecValue::Real(self.out_min)),
                FbPin::OutMax => Ok(IecValue::Real(self.out_max)),
                FbPin::Out | FbPin::Cv => Ok(IecValue::Real(self.out_real)),
                _ => Err(CoreError::UnknownFbPin {
                    instance: self.name.clone(),
                    pin: pin.to_string(),
                }),
            };
        }
        match (self.kind, p) {
            (StandardFbKind::Ton | StandardFbKind::Tof | StandardFbKind::Tp, FbPin::In) => {
                Ok(IecValue::Bool(self.in_bool))
            }
            (StandardFbKind::Ton | StandardFbKind::Tof | StandardFbKind::Tp, FbPin::Pt) => {
                Ok(IecValue::Time(self.pt_ms))
            }
            (StandardFbKind::Ton | StandardFbKind::Tof | StandardFbKind::Tp, FbPin::Q) => {
                Ok(IecValue::Bool(self.q))
            }
            (StandardFbKind::Ton | StandardFbKind::Tof | StandardFbKind::Tp, FbPin::Et) => {
                Ok(IecValue::Time(self.et_ms))
            }
            (StandardFbKind::Ctu, FbPin::Cu) => Ok(IecValue::Bool(self.in_bool)),
            (StandardFbKind::Ctu, FbPin::R) => Ok(IecValue::Bool(self.r_bool)),
            (StandardFbKind::Ctu, FbPin::Pv) => Ok(IecValue::Int(self.pv)),
            (StandardFbKind::Ctu, FbPin::Cv) => Ok(IecValue::Int(self.cv)),
            (StandardFbKind::Ctu, FbPin::Q) => Ok(IecValue::Bool(self.q)),
            (StandardFbKind::Ctd, FbPin::Cd) => Ok(IecValue::Bool(self.in_bool)),
            (StandardFbKind::Ctd, FbPin::Ld) => Ok(IecValue::Bool(self.ld_bool)),
            (StandardFbKind::Ctd, FbPin::Pv) => Ok(IecValue::Int(self.pv)),
            (StandardFbKind::Ctd, FbPin::Cv) => Ok(IecValue::Int(self.cv)),
            (StandardFbKind::Ctd, FbPin::Q) => Ok(IecValue::Bool(self.q)),
            (StandardFbKind::Ctud, FbPin::Cu) => Ok(IecValue::Bool(self.in_bool)),
            (StandardFbKind::Ctud, FbPin::Cd) => Ok(IecValue::Bool(self.cd_bool)),
            (StandardFbKind::Ctud, FbPin::R) => Ok(IecValue::Bool(self.r_bool)),
            (StandardFbKind::Ctud, FbPin::Ld) => Ok(IecValue::Bool(self.ld_bool)),
            (StandardFbKind::Ctud, FbPin::Pv) => Ok(IecValue::Int(self.pv)),
            (StandardFbKind::Ctud, FbPin::Cv) => Ok(IecValue::Int(self.cv)),
            (StandardFbKind::Ctud, FbPin::Qu | FbPin::Q) => Ok(IecValue::Bool(self.qu)),
            (StandardFbKind::Ctud, FbPin::Qd) => Ok(IecValue::Bool(self.qd)),
            (StandardFbKind::RTrig | StandardFbKind::FTrig, FbPin::Clk | FbPin::In) => {
                Ok(IecValue::Bool(self.in_bool))
            }
            (StandardFbKind::RTrig | StandardFbKind::FTrig, FbPin::Q) => Ok(IecValue::Bool(self.q)),
            (StandardFbKind::Sr, FbPin::S1 | FbPin::S) => Ok(IecValue::Bool(self.s_bool)),
            (StandardFbKind::Sr, FbPin::R) => Ok(IecValue::Bool(self.r_bool)),
            (StandardFbKind::Sr, FbPin::Q1 | FbPin::Q) => Ok(IecValue::Bool(self.q)),
            (StandardFbKind::Rs, FbPin::S) => Ok(IecValue::Bool(self.s_bool)),
            (StandardFbKind::Rs, FbPin::R1 | FbPin::R) => Ok(IecValue::Bool(self.r_bool)),
            (StandardFbKind::Rs, FbPin::Q1 | FbPin::Q) => Ok(IecValue::Bool(self.q)),
            (StandardFbKind::Blink, FbPin::Enable | FbPin::In) => Ok(IecValue::Bool(self.in_bool)),
            (StandardFbKind::Blink, FbPin::TimeLow) => Ok(IecValue::Time(self.time_low_ms)),
            (StandardFbKind::Blink, FbPin::TimeHigh) => Ok(IecValue::Time(self.time_high_ms)),
            (StandardFbKind::Blink, FbPin::Et) => Ok(IecValue::Time(self.et_ms)),
            (StandardFbKind::Blink, FbPin::Out | FbPin::Q) => Ok(IecValue::Bool(self.q)),
            (StandardFbKind::Hysteresis, FbPin::In) => Ok(IecValue::Real(self.pv_real)),
            (StandardFbKind::Hysteresis, FbPin::High) => Ok(IecValue::Real(self.out_max)),
            (StandardFbKind::Hysteresis, FbPin::Low) => Ok(IecValue::Real(self.out_min)),
            (StandardFbKind::Hysteresis, FbPin::Out | FbPin::Q) => Ok(IecValue::Bool(self.q)),
            (StandardFbKind::RampReal, FbPin::In) => Ok(IecValue::Real(self.sp_real)),
            (StandardFbKind::RampReal, FbPin::Ascend) => Ok(IecValue::Real(self.ascend_rate)),
            (StandardFbKind::RampReal, FbPin::Descend) => Ok(IecValue::Real(self.descend_rate)),
            (StandardFbKind::RampReal, FbPin::Reset | FbPin::R) => Ok(IecValue::Bool(self.r_bool)),
            (StandardFbKind::RampReal, FbPin::Out) => Ok(IecValue::Real(self.out_real)),
            (StandardFbKind::RampReal, FbPin::Q) => Ok(IecValue::Bool(self.q)),
            (StandardFbKind::ScaleLin, FbPin::In) => Ok(IecValue::Real(self.pv_real)),
            (StandardFbKind::ScaleLin, FbPin::InMin) => Ok(IecValue::Real(self.in_min)),
            (StandardFbKind::ScaleLin, FbPin::InMax) => Ok(IecValue::Real(self.in_max)),
            (StandardFbKind::ScaleLin, FbPin::OutMin) => Ok(IecValue::Real(self.out_min)),
            (StandardFbKind::ScaleLin, FbPin::OutMax) => Ok(IecValue::Real(self.out_max)),
            (StandardFbKind::ScaleLin, FbPin::Out) => Ok(IecValue::Real(self.out_real)),
            (StandardFbKind::ScaleLin, FbPin::Err | FbPin::Q) => Ok(IecValue::Bool(self.q)),
            _ => Err(CoreError::UnknownFbPin {
                instance: self.name.clone(),
                pin: pin.to_string(),
            }),
        }
    }

    pub fn write_pin(&mut self, pin: &str, val: &IecValue) -> Result<(), CoreError> {
        let Some(p) = FbPin::parse(pin) else {
            return Err(CoreError::UnknownFbPin {
                instance: self.name.clone(),
                pin: pin.to_string(),
            });
        };
        if self.kind.is_corrector() {
            match p {
                FbPin::En | FbPin::In => {
                    self.in_bool = val.as_bool()?;
                }
                FbPin::R | FbPin::Reset => {
                    self.r_bool = val.as_bool()?;
                }
                FbPin::Q => {
                    self.q = val.as_bool()?;
                }
                FbPin::Sp => {
                    self.sp_real = val.as_real()?;
                    self.direct_err_mode = false;
                }
                FbPin::Pv => {
                    self.pv_real = val.as_real()?;
                    self.direct_err_mode = false;
                }
                FbPin::Err => {
                    self.err_real = val.as_real()?;
                    self.direct_err_mode = true;
                }
                FbPin::Kp | FbPin::Gain => {
                    self.kp = val.as_real()?;
                }
                FbPin::Ti => {
                    self.ti_s = match val {
                        IecValue::Time(ms) => (*ms as f32) / 1000.0,
                        other => other.as_real()?,
                    };
                }
                FbPin::Td => {
                    self.td_s = match val {
                        IecValue::Time(ms) => (*ms as f32) / 1000.0,
                        other => other.as_real()?,
                    };
                }
                FbPin::OutMin => {
                    self.out_min = val.as_real()?;
                }
                FbPin::OutMax => {
                    self.out_max = val.as_real()?;
                }
                FbPin::Out | FbPin::Cv => {
                    self.out_real = val.as_real()?;
                }
                _ => {
                    return Err(CoreError::UnknownFbPin {
                        instance: self.name.clone(),
                        pin: pin.to_string(),
                    });
                }
            }
            return Ok(());
        }
        match (self.kind, p) {
            (StandardFbKind::Ton | StandardFbKind::Tof | StandardFbKind::Tp, FbPin::In) => {
                self.in_bool = val.as_bool()?;
            }
            (StandardFbKind::Ton | StandardFbKind::Tof | StandardFbKind::Tp, FbPin::Pt) => {
                self.pt_ms = val.as_time_ms()?;
            }
            (StandardFbKind::Ton | StandardFbKind::Tof | StandardFbKind::Tp, FbPin::Q) => {
                self.q = val.as_bool()?;
            }
            (StandardFbKind::Ton | StandardFbKind::Tof | StandardFbKind::Tp, FbPin::Et) => {
                self.et_ms = val.as_time_ms()?;
            }
            (StandardFbKind::Ctu, FbPin::Cu) => {
                self.in_bool = val.as_bool()?;
            }
            (StandardFbKind::Ctu, FbPin::R) => {
                self.r_bool = val.as_bool()?;
            }
            (StandardFbKind::Ctu, FbPin::Pv) => {
                self.pv = val.as_int()?;
            }
            (StandardFbKind::Ctu, FbPin::Cv) => {
                self.cv = val.as_int()?;
            }
            (StandardFbKind::Ctu, FbPin::Q) => {
                self.q = val.as_bool()?;
            }
            (StandardFbKind::Ctd, FbPin::Cd) => {
                self.in_bool = val.as_bool()?;
            }
            (StandardFbKind::Ctd, FbPin::Ld) => {
                self.ld_bool = val.as_bool()?;
            }
            (StandardFbKind::Ctd, FbPin::Pv) => {
                self.pv = val.as_int()?;
            }
            (StandardFbKind::Ctd, FbPin::Cv) => {
                self.cv = val.as_int()?;
            }
            (StandardFbKind::Ctd, FbPin::Q) => {
                self.q = val.as_bool()?;
            }
            (StandardFbKind::Ctud, FbPin::Cu) => {
                self.in_bool = val.as_bool()?;
            }
            (StandardFbKind::Ctud, FbPin::Cd) => {
                self.cd_bool = val.as_bool()?;
            }
            (StandardFbKind::Ctud, FbPin::R) => {
                self.r_bool = val.as_bool()?;
            }
            (StandardFbKind::Ctud, FbPin::Ld) => {
                self.ld_bool = val.as_bool()?;
            }
            (StandardFbKind::Ctud, FbPin::Pv) => {
                self.pv = val.as_int()?;
            }
            (StandardFbKind::Ctud, FbPin::Cv) => {
                self.cv = val.as_int()?;
            }
            (StandardFbKind::Ctud, FbPin::Qu | FbPin::Q) => {
                self.qu = val.as_bool()?;
                self.q = self.qu;
            }
            (StandardFbKind::Ctud, FbPin::Qd) => {
                self.qd = val.as_bool()?;
            }
            (StandardFbKind::RTrig | StandardFbKind::FTrig, FbPin::Clk | FbPin::In) => {
                self.in_bool = val.as_bool()?;
            }
            (StandardFbKind::RTrig | StandardFbKind::FTrig, FbPin::Q) => {
                self.q = val.as_bool()?;
            }
            (StandardFbKind::Sr, FbPin::S1 | FbPin::S) => {
                self.s_bool = val.as_bool()?;
            }
            (StandardFbKind::Sr, FbPin::R) => {
                self.r_bool = val.as_bool()?;
            }
            (StandardFbKind::Sr, FbPin::Q1 | FbPin::Q) => {
                self.q = val.as_bool()?;
            }
            (StandardFbKind::Rs, FbPin::S) => {
                self.s_bool = val.as_bool()?;
            }
            (StandardFbKind::Rs, FbPin::R1 | FbPin::R) => {
                self.r_bool = val.as_bool()?;
            }
            (StandardFbKind::Rs, FbPin::Q1 | FbPin::Q) => {
                self.q = val.as_bool()?;
            }
            (StandardFbKind::Blink, FbPin::Enable | FbPin::In) => {
                self.in_bool = val.as_bool()?;
            }
            (StandardFbKind::Blink, FbPin::TimeLow) => {
                self.time_low_ms = val.as_time_ms()?;
            }
            (StandardFbKind::Blink, FbPin::TimeHigh) => {
                self.time_high_ms = val.as_time_ms()?;
            }
            (StandardFbKind::Blink, FbPin::Et) => {
                self.et_ms = val.as_time_ms()?;
            }
            (StandardFbKind::Blink, FbPin::Out | FbPin::Q) => {
                self.q = val.as_bool()?;
            }
            (StandardFbKind::Hysteresis, FbPin::In) => {
                self.pv_real = val.as_real()?;
            }
            (StandardFbKind::Hysteresis, FbPin::High) => {
                self.out_max = val.as_real()?;
            }
            (StandardFbKind::Hysteresis, FbPin::Low) => {
                self.out_min = val.as_real()?;
            }
            (StandardFbKind::Hysteresis, FbPin::Out | FbPin::Q) => {
                self.q = val.as_bool()?;
            }
            (StandardFbKind::RampReal, FbPin::In) => {
                self.sp_real = val.as_real()?;
            }
            (StandardFbKind::RampReal, FbPin::Ascend) => {
                self.ascend_rate = val.as_real()?;
            }
            (StandardFbKind::RampReal, FbPin::Descend) => {
                self.descend_rate = val.as_real()?;
            }
            (StandardFbKind::RampReal, FbPin::Reset | FbPin::R) => {
                self.r_bool = val.as_bool()?;
            }
            (StandardFbKind::RampReal, FbPin::Out) => {
                self.out_real = val.as_real()?;
            }
            (StandardFbKind::RampReal, FbPin::Q) => {
                self.q = val.as_bool()?;
            }
            (StandardFbKind::ScaleLin, FbPin::In) => {
                self.pv_real = val.as_real()?;
            }
            (StandardFbKind::ScaleLin, FbPin::InMin) => {
                self.in_min = val.as_real()?;
            }
            (StandardFbKind::ScaleLin, FbPin::InMax) => {
                self.in_max = val.as_real()?;
            }
            (StandardFbKind::ScaleLin, FbPin::OutMin) => {
                self.out_min = val.as_real()?;
            }
            (StandardFbKind::ScaleLin, FbPin::OutMax) => {
                self.out_max = val.as_real()?;
            }
            (StandardFbKind::ScaleLin, FbPin::Out) => {
                self.out_real = val.as_real()?;
            }
            (StandardFbKind::ScaleLin, FbPin::Err | FbPin::Q) => {
                self.q = val.as_bool()?;
            }
            _ => {
                return Err(CoreError::UnknownFbPin {
                    instance: self.name.clone(),
                    pin: pin.to_string(),
                });
            }
        }
        Ok(())
    }

    /// Resets internal integral/derivative memory of a P/PI/PID corrector.
    pub fn reset_corrector(&mut self) {
        self.integral_accum = 0.0;
        self.prev_err = 0.0;
        self.has_prev_sample = false;
        self.out_real = 0.0;
        self.q = false;
    }

    /// Evaluates the Function Block state machine for a scan step of `dt_ms` milliseconds.
    /// Performs zero heap allocations.
    pub fn evaluate(&mut self, dt_ms: u64) {
        match self.kind {
            StandardFbKind::Ton => {
                if !self.in_bool {
                    self.et_ms = 0;
                    self.q = false;
                } else {
                    self.et_ms = (self.et_ms.saturating_add(dt_ms)).min(self.pt_ms);
                    self.q = self.et_ms >= self.pt_ms;
                }
                self.prev_in = self.in_bool;
            }
            StandardFbKind::Tof => {
                if self.in_bool {
                    self.et_ms = 0;
                    self.q = true;
                    self.running = false;
                } else {
                    if self.prev_in {
                        self.running = true;
                    }
                    if self.running {
                        self.et_ms = (self.et_ms.saturating_add(dt_ms)).min(self.pt_ms);
                        if self.et_ms >= self.pt_ms {
                            self.q = false;
                            self.running = false;
                        } else {
                            self.q = true;
                        }
                    } else {
                        self.q = false;
                    }
                }
                self.prev_in = self.in_bool;
            }
            StandardFbKind::Tp => {
                if !self.running {
                    if self.in_bool && !self.prev_in {
                        self.running = true;
                        self.et_ms = 0;
                        self.q = self.pt_ms > 0;
                    } else {
                        self.q = false;
                        if !self.in_bool {
                            self.et_ms = 0;
                        }
                    }
                } else {
                    self.et_ms = (self.et_ms.saturating_add(dt_ms)).min(self.pt_ms);
                    if self.et_ms >= self.pt_ms {
                        self.q = false;
                        self.running = false;
                        if !self.in_bool {
                            self.et_ms = 0;
                        }
                    } else {
                        self.q = true;
                    }
                }
                self.prev_in = self.in_bool;
            }
            StandardFbKind::Ctu => {
                if self.r_bool {
                    self.cv = 0;
                } else if self.in_bool && !self.prev_in {
                    self.cv = self.cv.saturating_add(1);
                }
                self.q = self.cv >= self.pv;
                self.prev_in = self.in_bool;
            }
            StandardFbKind::Ctd => {
                if self.ld_bool {
                    self.cv = self.pv;
                } else if self.in_bool && !self.prev_in {
                    self.cv = self.cv.saturating_sub(1);
                }
                self.q = self.cv <= 0;
                self.prev_in = self.in_bool;
            }
            StandardFbKind::Ctud => {
                if self.r_bool {
                    self.cv = 0;
                } else if self.ld_bool {
                    self.cv = self.pv;
                } else {
                    if self.in_bool && !self.prev_in {
                        self.cv = self.cv.saturating_add(1);
                    }
                    if self.cd_bool && !self.prev_cd {
                        self.cv = self.cv.saturating_sub(1);
                    }
                }
                self.qu = self.cv >= self.pv;
                self.qd = self.cv <= 0;
                self.q = self.qu;
                self.prev_in = self.in_bool;
                self.prev_cd = self.cd_bool;
            }
            StandardFbKind::RTrig => {
                self.q = self.in_bool && !self.prev_in;
                self.prev_in = self.in_bool;
            }
            StandardFbKind::FTrig => {
                self.q = !self.in_bool && self.prev_in;
                self.prev_in = self.in_bool;
            }
            StandardFbKind::Sr => {
                // Set-dominant: Q1 := S1 OR (NOT R AND Q1)
                self.q = self.s_bool || (!self.r_bool && self.q);
            }
            StandardFbKind::Rs => {
                // Reset-dominant: Q1 := NOT R1 AND (S OR Q1)
                self.q = !self.r_bool && (self.s_bool || self.q);
            }
            StandardFbKind::Blink => {
                if !self.in_bool {
                    self.q = false;
                    self.et_ms = 0;
                    self.running = false;
                } else {
                    if !self.running {
                        self.running = true;
                        self.q = true;
                        self.et_ms = 0;
                    }
                    self.et_ms = self.et_ms.saturating_add(dt_ms);
                    let phase_limit = if self.q {
                        self.time_high_ms.max(1)
                    } else {
                        self.time_low_ms.max(1)
                    };
                    if self.et_ms >= phase_limit {
                        self.et_ms = self.et_ms.saturating_sub(phase_limit);
                        self.q = !self.q;
                    }
                }
                self.prev_in = self.in_bool;
            }
            StandardFbKind::Hysteresis => {
                if self.pv_real > self.out_max {
                    self.q = true;
                } else if self.pv_real < self.out_min {
                    self.q = false;
                }
            }
            StandardFbKind::RampReal => {
                if self.r_bool {
                    self.out_real = self.sp_real;
                    self.q = true;
                } else {
                    let dt_s = (dt_ms as f32) / 1000.0;
                    let diff = self.sp_real - self.out_real;
                    if diff > 0.0 {
                        let max_step = self.ascend_rate.abs() * dt_s;
                        self.out_real = (self.out_real + max_step).min(self.sp_real);
                    } else if diff < 0.0 {
                        let max_step = self.descend_rate.abs() * dt_s;
                        self.out_real = (self.out_real - max_step).max(self.sp_real);
                    }
                    self.q = (self.sp_real - self.out_real).abs() <= 1e-5;
                }
            }
            StandardFbKind::ScaleLin => {
                let span_in = self.in_max - self.in_min;
                if span_in.abs() < 1e-9 {
                    self.q = true;
                    self.out_real = self.out_min;
                } else {
                    let (in_lo, in_hi) = if self.in_min <= self.in_max {
                        (self.in_min, self.in_max)
                    } else {
                        (self.in_max, self.in_min)
                    };
                    self.q = self.pv_real < in_lo || self.pv_real > in_hi;
                    let ratio = ((self.pv_real - self.in_min) / span_in).clamp(0.0, 1.0);
                    self.out_real = self.out_min + ratio * (self.out_max - self.out_min);
                }
            }
            StandardFbKind::P
            | StandardFbKind::Pi
            | StandardFbKind::PidParallel
            | StandardFbKind::PidSeries
            | StandardFbKind::PidMixed => {
                if self.r_bool || !self.in_bool {
                    self.reset_corrector();
                    return;
                }

                if !self.direct_err_mode {
                    self.err_real = self.sp_real - self.pv_real;
                }
                let e = self.err_real;
                let dt_s = (dt_ms as f32) / 1000.0;

                // Derivative of error de/dt
                let de_dt = if self.has_prev_sample && dt_s > 1e-6 {
                    (e - self.prev_err) / dt_s
                } else {
                    0.0
                };

                // Update integral accumulator ∫e(t)dt with anti-windup clamping
                if self.kind.has_integral() && self.ti_s > 1e-6 && dt_s > 0.0 {
                    self.integral_accum += e * dt_s;
                    let max_span = (self.out_max - self.out_min).abs().max(1.0);
                    let max_int = max_span * self.ti_s / self.kp.abs().max(1e-3);
                    self.integral_accum = self.integral_accum.clamp(-max_int, max_int);
                }

                let i_over_ti = if self.kind.has_integral() && self.ti_s > 1e-6 {
                    self.integral_accum / self.ti_s
                } else {
                    0.0
                };
                let td_de_dt = if self.kind.has_derivative() && self.td_s > 0.0 {
                    self.td_s * de_dt
                } else {
                    0.0
                };

                let raw_out = match self.kind {
                    StandardFbKind::P => self.kp * e,
                    StandardFbKind::Pi => self.kp * (e + i_over_ti),
                    StandardFbKind::PidParallel => self.kp * e + i_over_ti + td_de_dt,
                    StandardFbKind::PidMixed => self.kp * (e + i_over_ti + td_de_dt),
                    StandardFbKind::PidSeries => {
                        // C(s) = Kp * (1 + 1/(Ti*s)) * (1 + Td*s)
                        // u(t) = Kp * [ (1 + Td/Ti)*e(t) + (1/Ti)*∫e(t)dt + Td*de(t)/dt ]
                        let series_p_factor = if self.ti_s > 1e-6 {
                            1.0 + (self.td_s.max(0.0) / self.ti_s)
                        } else {
                            1.0
                        };
                        self.kp * (series_p_factor * e + i_over_ti + td_de_dt)
                    }
                    _ => 0.0,
                };

                let (lo, hi) = if self.out_min <= self.out_max {
                    (self.out_min, self.out_max)
                } else {
                    (self.out_max, self.out_min)
                };
                self.out_real = raw_out.clamp(lo, hi);
                self.prev_err = e;
                self.has_prev_sample = true;
                self.q = true;
            }
        }
    }
}
