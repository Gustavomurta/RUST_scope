//! USBTMC acquisition driver for the Tektronix TBS1062.
//!
//! Rust port of the sequence validated by the Go program TBS1062_CURVE_V04.
//! USBTMC reads honor TransferSize and EOM and do not wait for optional padding.

use std::io::{Read, Write};
use std::time::{Duration, Instant};

/// Enable detailed USBTMC timing diagnostics with RUST_SCOPE_TRACE_TIMING=1.
fn timing_trace_enabled() -> bool {
    std::env::var_os("RUST_SCOPE_TRACE_TIMING").is_some_and(|value| value == "1")
}

use nusb::MaybeFuture;
use nusb::transfer::{Bulk, In, Out};

const VID: u16 = 0x0699;
const PID: u16 = 0x03B0;
const INTERFACE: u8 = 0;
const EP_IN: u8 = 0x85;
const EP_OUT: u8 = 0x06;
const USBTMC_HEADER: usize = 12;
const MAX_RESPONSE: usize = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Ch1,
    Ch2,
}

impl Channel {
    fn scpi_name(self) -> &'static str {
        match self {
            Self::Ch1 => "CH1",
            Self::Ch2 => "CH2",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerSource {
    Ch1,
    Ch2,
}

impl TriggerSource {
    fn scpi_name(self) -> &'static str {
        match self {
            Self::Ch1 => "CH1",
            Self::Ch2 => "CH2",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerSlope {
    Rising,
    Falling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerMode {
    Auto,
    Normal,
}

#[derive(Debug, Clone, Copy)]
pub struct TriggerSetup {
    pub source: TriggerSource,
    pub slope: TriggerSlope,
    pub mode: TriggerMode,
    pub level_v: f64,
}

fn parse_trigger_setup(tmc: &mut Tmc) -> Result<TriggerSetup, TekError> {
    let source_text = String::from_utf8_lossy(&tmc.query("TRIGGER:MAIN:EDGE:SOURCE?")?)
        .trim()
        .to_ascii_uppercase();
    let source = match source_text.as_str() {
        "CH1" => TriggerSource::Ch1,
        "CH2" => TriggerSource::Ch2,
        other => {
            return Err(TekError::Parse(format!(
                "unsupported trigger source: {other}"
            )));
        }
    };
    let slope_text = String::from_utf8_lossy(&tmc.query("TRIGGER:MAIN:EDGE:SLOPE?")?)
        .trim()
        .to_ascii_uppercase();
    let slope = match slope_text.as_str() {
        "RIS" | "RISE" | "RISING" => TriggerSlope::Rising,
        "FALL" | "FALLING" => TriggerSlope::Falling,
        other => {
            return Err(TekError::Parse(format!(
                "unsupported trigger slope: {other}"
            )));
        }
    };
    let mode_text = String::from_utf8_lossy(&tmc.query("TRIGGER:MAIN:MODE?")?)
        .trim()
        .to_ascii_uppercase();
    let mode = match mode_text.as_str() {
        "AUTO" => TriggerMode::Auto,
        "NORM" | "NORMAL" => TriggerMode::Normal,
        other => {
            return Err(TekError::Parse(format!(
                "unsupported trigger mode: {other}"
            )));
        }
    };
    let level_response = tmc.query("TRIGGER:MAIN:LEVEL?")?;
    let level_text = String::from_utf8_lossy(&level_response);
    let level_v = level_text.trim().parse::<f64>().map_err(|e| {
        TekError::Parse(format!(
            "TRIGGER:MAIN:LEVEL? returned {:?}: {e}",
            level_text.trim()
        ))
    })?;
    if !level_v.is_finite() {
        return Err(TekError::Parse(format!("invalid trigger level: {level_v}")));
    }
    Ok(TriggerSetup {
        source,
        slope,
        mode,
        level_v,
    })
}

#[derive(Debug, Clone)]
#[allow(dead_code)] // Calibration and preamble fields are intentionally retained for future use.
pub struct Waveform {
    /// Samples converted to volts.
    pub samples_v: Vec<f32>,
    /// Time interval between samples (seconds).
    pub x_increment_s: f64,
    /// Timestamp of the first sample (seconds).
    pub x_zero_s: f64,
    pub y_multiplier: f64,
    pub y_zero: f64,
    pub y_offset: f64,
    /// Vertical scale queried from the TBS front panel (V/div).
    pub volts_per_div: f64,
    /// Vertical position queried from the TBS front panel (divisions from center).
    pub position_div: f64,
    /// Main horizontal timebase queried from the oscilloscope (seconds/division).
    pub timebase_s_div: f64,
    /// Probe attenuation factor read from the TBS1062 front panel.
    pub probe_factor: f64,
    pub channel: Channel,
}

#[derive(Debug)]
pub enum TekError {
    Usb(String),
    Protocol(String),
    Parse(String),
}

impl std::fmt::Display for TekError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Usb(s) => write!(f, "USB: {s}"),
            Self::Protocol(s) => write!(f, "USBTMC: {s}"),
            Self::Parse(s) => write!(f, "Waveform data: {s}"),
        }
    }
}
impl std::error::Error for TekError {}

struct Tmc {
    reader: nusb::io::EndpointRead<Bulk>,
    writer: nusb::io::EndpointWrite<Bulk>,
    tag: u8,
}

impl Tmc {
    fn next_tag(&mut self) -> u8 {
        self.tag = self.tag.wrapping_add(1);
        if self.tag == 0 {
            self.tag = 1;
        }
        self.tag
    }

    fn send_scpi(&mut self, command: &str) -> Result<(), TekError> {
        let started = Instant::now();
        let payload = command.as_bytes();
        let tag = self.next_tag();
        let mut packet = vec![0u8; USBTMC_HEADER + payload.len()];
        packet[0] = 0x01;
        packet[1] = tag;
        packet[2] = !tag;
        packet[4..8].copy_from_slice(&(payload.len() as u32).to_le_bytes());
        packet[8] = 1; // EOM: fim da mensagem USBTMC OUT
        packet[USBTMC_HEADER..].copy_from_slice(payload);
        while packet.len() % 4 != 0 {
            packet.push(0);
        }
        self.writer
            .write_all(&packet)
            .map_err(|e| TekError::Usb(format!("sending {command:?}: {e}")))?;
        self.writer
            .flush()
            .map_err(|e| TekError::Usb(format!("flush USB OUT: {e}")))?;
        if timing_trace_enabled() {
            eprintln!(
                "[USBTMC timing] OUT {command:?}: {:.3} ms",
                started.elapsed().as_secs_f64() * 1000.0
            );
        }
        Ok(())
    }

    fn request_in(&mut self, max_bytes: u32) -> Result<u8, TekError> {
        let started = Instant::now();
        let tag = self.next_tag();
        let mut req = [0u8; USBTMC_HEADER];
        req[0] = 0x02;
        req[1] = tag;
        req[2] = !tag;
        req[4..8].copy_from_slice(&max_bytes.to_le_bytes());
        self.writer
            .write_all(&req)
            .map_err(|e| TekError::Usb(format!("REQUEST_DEV_DEP_MSG_IN: {e}")))?;
        self.writer
            .flush()
            .map_err(|e| TekError::Usb(format!("flush REQUEST: {e}")))?;
        if timing_trace_enabled() {
            eprintln!(
                "[USBTMC timing] REQUEST_DEV_DEP_MSG_IN: {:.3} ms",
                started.elapsed().as_secs_f64() * 1000.0
            );
        }
        Ok(tag)
    }

    fn read_message(&mut self, expected_tag: u8) -> Result<(Vec<u8>, bool), TekError> {
        let header_started = Instant::now();
        let mut header = [0u8; USBTMC_HEADER];
        self.reader
            .read_exact(&mut header)
            .map_err(|e| TekError::Usb(format!("reading USBTMC header: {e}")))?;
        if timing_trace_enabled() {
            eprintln!(
                "[USBTMC timing] USBTMC IN header: {:.3} ms",
                header_started.elapsed().as_secs_f64() * 1000.0
            );
        }
        if header[0] != 0x02 {
            return Err(TekError::Protocol(format!(
                "MsgID 0x{:02X}, expected 0x02",
                header[0]
            )));
        }
        if header[2] != !header[1] {
            return Err(TekError::Protocol("invalid bTagInverse".into()));
        }
        if header[1] != expected_tag {
            return Err(TekError::Protocol(format!(
                "bTag {}, expected {}",
                header[1], expected_tag
            )));
        }
        let size = u32::from_le_bytes(header[4..8].try_into().unwrap()) as usize;
        if size > MAX_RESPONSE {
            return Err(TekError::Protocol(format!(
                "TransferSize is too large: {size}"
            )));
        }
        let payload_started = Instant::now();
        let mut data = vec![0u8; size];
        self.reader
            .read_exact(&mut data)
            .map_err(|e| TekError::Usb(format!("incomplete USBTMC payload ({size} bytes): {e}")))?;
        if timing_trace_enabled() {
            eprintln!(
                "[USBTMC timing] USBTMC IN payload ({size} bytes): {:.3} ms",
                payload_started.elapsed().as_secs_f64() * 1000.0
            );
        }
        // Do not wait for a padding byte: the tested TBS1062 may not send one.
        Ok((data, header[8] & 1 != 0))
    }

    fn query(&mut self, command: &str) -> Result<Vec<u8>, TekError> {
        let started = Instant::now();
        self.send_scpi(command)?;
        let mut all = Vec::new();
        for _ in 0..65 {
            let tag = self.request_in(4096)?;
            let (part, eom) = self.read_message(tag)?;
            all.extend_from_slice(&part);
            if all.len() > MAX_RESPONSE {
                return Err(TekError::Protocol("response exceeded 1 MiB".into()));
            }
            if eom {
                if timing_trace_enabled() {
                    eprintln!(
                        "[USBTMC timing] QUERY {command:?}: {:.3} ms, {} response bytes",
                        started.elapsed().as_secs_f64() * 1000.0,
                        all.len()
                    );
                }
                return Ok(all);
            }
        }
        Err(TekError::Protocol(format!(
            "more than 65 fragments for {command:?}"
        )))
    }
}

/// Opens a USBTMC session. The same session is reused for repeated acquisitions.
fn open_tmc() -> Result<Tmc, TekError> {
    let info = nusb::list_devices()
        .wait()
        .map_err(|e| TekError::Usb(format!("listing devices: {e}")))?
        .find(|d| d.vendor_id() == VID && d.product_id() == PID)
        .ok_or_else(|| TekError::Usb("TBS1062 (VID 0699, PID 03B0) not found".into()))?;
    let device = info
        .open()
        .wait()
        .map_err(|e| TekError::Usb(format!("opening TBS1062: {e}")))?;
    let interface = device
        .claim_interface(INTERFACE)
        .wait()
        .map_err(|e| TekError::Usb(format!("claiming interface 0: {e}")))?;
    let writer = interface
        .endpoint::<Bulk, Out>(EP_OUT)
        .map_err(|e| TekError::Usb(format!("endpoint Bulk OUT 0x{EP_OUT:02X}: {e}")))?
        .writer(4096);
    let reader = interface
        .endpoint::<Bulk, In>(EP_IN)
        .map_err(|e| TekError::Usb(format!("endpoint Bulk IN 0x{EP_IN:02X}: {e}")))?
        .reader(4096)
        .with_read_timeout(Duration::from_secs(5));
    Ok(Tmc {
        reader,
        writer,
        tag: 0,
    })
}

fn parse_channel_settings(bytes: &[u8]) -> Result<(f64, f64, f64, String), TekError> {
    let text = String::from_utf8_lossy(bytes);
    let trimmed = text.trim();

    // With HEADER OFF and VERBOSE OFF, CHx? returns:
    // PROBE;CURRENTPROBE;SCALE;POSITION;COUPLING;BANDWIDTH;INVERT;YUNIT.
    // Example: 1.0E1;1.0E1;5.0E0;2.0E0;DC;OFF;OFF;"V"
    let fields: Vec<&str> = trimmed.split(';').map(str::trim).collect();
    let (probe_factor, scale, position, coupling) = if fields.len() >= 5
        && fields[0].parse::<f64>().is_ok()
        && fields[2].parse::<f64>().is_ok()
        && fields[3].parse::<f64>().is_ok()
    {
        (
            fields[0].parse::<f64>().unwrap(),
            fields[2].parse::<f64>().unwrap(),
            fields[3].parse::<f64>().unwrap(),
            fields[4].trim_matches('\"').to_ascii_uppercase(),
        )
    } else {
        // VERBOSE responses use named fields. Match complete field names so
        // PROBE does not accidentally match CURRENTPROBE.
        let get = |key: &str| -> Result<f64, TekError> {
            for field in trimmed.split(';') {
                let field = field.trim();
                let upper = field.to_ascii_uppercase();
                if upper == key
                    || upper.starts_with(&format!("{key} "))
                    || upper.starts_with(&format!("{key}="))
                    || upper.starts_with(&format!("{key}:"))
                {
                    let tail = field[key.len()..].trim_start();
                    let tail = tail
                        .strip_prefix('=')
                        .or_else(|| tail.strip_prefix(':'))
                        .unwrap_or(tail)
                        .trim_start();
                    let token: String = tail
                        .chars()
                        .take_while(|c| {
                            c.is_ascii_digit() || matches!(c, '.' | '+' | '-' | 'E' | 'e')
                        })
                        .collect();
                    return token
                        .parse::<f64>()
                        .map_err(|e| TekError::Parse(format!("{key}: {e}; response: {trimmed}")));
                }
            }
            Err(TekError::Parse(format!(
                "CHx? response is missing {key}: {trimmed}"
            )))
        };
        let coupling = trimmed
            .split(';')
            .find_map(|field| {
                let field = field.trim();
                let upper = field.to_ascii_uppercase();
                if upper == "COUPLING"
                    || upper.starts_with("COUPLING ")
                    || upper.starts_with("COUPLING=")
                    || upper.starts_with("COUPLING:")
                {
                    let tail = field[8..].trim_start();
                    let tail = tail
                        .strip_prefix('=')
                        .or_else(|| tail.strip_prefix(':'))
                        .unwrap_or(tail)
                        .trim();
                    Some(tail.trim_matches('"').to_ascii_uppercase())
                } else {
                    None
                }
            })
            .ok_or_else(|| {
                TekError::Parse(format!("CHx? response is missing COUPLING: {trimmed}"))
            })?;
        (get("PROBE")?, get("SCALE")?, get("POSITION")?, coupling)
    };

    if !probe_factor.is_finite()
        || probe_factor <= 0.0
        || !scale.is_finite()
        || scale <= 0.0
        || !position.is_finite()
    {
        return Err(TekError::Parse(format!(
            "invalid PROBE/SCALE/POSITION: {trimmed}"
        )));
    }
    if !matches!(coupling.as_str(), "AC" | "DC" | "GND") {
        return Err(TekError::Parse(format!(
            "invalid COUPLING value {coupling:?}: {trimmed}"
        )));
    }
    Ok((probe_factor, scale, position, coupling))
}

fn parse_scpi_number(bytes: &[u8], command: &str) -> Result<f64, TekError> {
    let text = String::from_utf8_lossy(bytes);
    let value = text.trim().parse::<f64>().map_err(|e| {
        TekError::Parse(format!(
            "{command} returned an invalid number: {e}; response: {}",
            text.trim()
        ))
    })?;
    if !value.is_finite() || value <= 0.0 {
        return Err(TekError::Parse(format!(
            "{command} returned an invalid value: {value}"
        )));
    }
    Ok(value)
}

fn acquire_on_session(
    tmc: &mut Tmc,
    channel: Channel,
    timebase_s_div: f64,
    volts_per_div: f64,
    position_div: f64,
    probe_factor: f64,
    cached_scale: Option<Scale>,
) -> Result<(Waveform, Scale), TekError> {
    let channel_started = Instant::now();
    let name = channel.scpi_name();
    tmc.send_scpi(&format!(
        "DATA:SOURCE {name};DATA:ENCdg SRI;DATA:WIDTH 1;DATA:START 1;DATA:STOP 2500"
    ))?;
    let scale = match cached_scale {
        Some(scale) => {
            if timing_trace_enabled() {
                eprintln!("[USBTMC timing] {:?} WFMPre? cache hit", channel);
            }
            scale
        }
        None => {
            let preamble = tmc.query("WFMPre?")?;
            parse_preamble(&preamble)?
        }
    };
    if timing_trace_enabled() {
        eprintln!(
            "[WFMPre] {:?}: points={} YMULT={:.9e} YZERO={:.9e} YOFF={:.6}",
            channel, scale.points, scale.y_multiplier, scale.y_zero, scale.y_offset
        );
    }
    let curve_started = Instant::now();
    let raw_response = tmc.query("CURVE?")?;
    let raw = parse_ieee_block(&raw_response)?;
    if timing_trace_enabled() {
        let (raw_min, raw_max) = raw
            .iter()
            .map(|&v| v as i8 as i16)
            .fold((i16::MAX, i16::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
        eprintln!(
            "[USBTMC timing] {:?} CURVE payload: {} samples, {:.3} ms; signed raw range={}..{}; channel total: {:.3} ms",
            channel,
            raw.len(),
            curve_started.elapsed().as_secs_f64() * 1000.0,
            raw_min,
            raw_max,
            channel_started.elapsed().as_secs_f64() * 1000.0
        );
    }
    if raw.len() != scale.points {
        return Err(TekError::Parse(format!(
            "preamble reports {} points, but CURVE? returned {}",
            scale.points,
            raw.len()
        )));
    }
    // TekScope's Wireshark trace uses SRI (signed integer), WIDTH 1.
    // Interpret each byte as an i8; treating it as u8 creates a 128-count
    // discontinuity at the sign boundary and produces false spikes/noise.
    let samples_v: Vec<f32> = raw
        .iter()
        .map(|&sample| {
            ((sample as i8 as f64 - scale.y_offset) * scale.y_multiplier + scale.y_zero) as f32
        })
        .collect();
    if timing_trace_enabled() {
        let (volts_min, volts_max) = samples_v
            .iter()
            .copied()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), v| {
                (lo.min(v), hi.max(v))
            });
        eprintln!(
            "[WAVEFORM] {:?}: volts range={:.6}..{:.6} V; front-panel scale={:.6} V/div position={:+.4} div",
            channel, volts_min, volts_max, volts_per_div, position_div
        );
    }
    let waveform = Waveform {
        samples_v,
        x_increment_s: scale.x_increment,
        x_zero_s: scale.x_zero,
        y_multiplier: scale.y_multiplier,
        y_zero: scale.y_zero,
        y_offset: scale.y_offset,
        volts_per_div,
        position_div,
        timebase_s_div,
        probe_factor,
        channel,
    };
    Ok((waveform, scale))
}

/// Persistent connection to the Tektronix TBS1062.
/// Keep this object alive during RUN to avoid reopening the USB device each cycle.
fn parse_bandwidth_limit(bytes: &[u8], command: &str) -> Result<bool, TekError> {
    let text = String::from_utf8_lossy(bytes);
    match text.trim().trim_matches('"').to_ascii_uppercase().as_str() {
        "ON" | "1" => Ok(true),
        "OFF" | "0" => Ok(false),
        other => Err(TekError::Parse(format!(
            "{command} returned unsupported value: {other}"
        ))),
    }
}

#[derive(Debug, Clone)]
pub struct ScopeSetup {
    pub timebase_s_div: f64,
    pub ch1_probe_factor: f64,
    pub ch1_volts_per_div: f64,
    pub ch1_position_div: f64,
    pub ch2_probe_factor: f64,
    pub ch2_volts_per_div: f64,
    pub ch2_position_div: f64,
    pub ch1_coupling: String,
    pub ch2_coupling: String,
    pub ch1_bandwidth_limit: bool,
    pub ch2_bandwidth_limit: bool,
    pub ch1_invert: bool,
    pub ch2_invert: bool,
    pub trigger: TriggerSetup,
}

pub struct TekScope {
    tmc: Tmc,
    setup_cache: Option<ScopeSetup>,
    ch1_scale_cache: Option<Scale>,
    ch2_scale_cache: Option<Scale>,
}

impl TekScope {
    /// Open the instrument once and apply session-wide SCPI formatting settings.
    pub fn connect() -> Result<Self, TekError> {
        let mut tmc = open_tmc()?;
        tmc.send_scpi("HEADER OFF;VERBOSE OFF")?;
        Ok(Self {
            tmc,
            setup_cache: None,
            ch1_scale_cache: None,
            ch2_scale_cache: None,
        })
    }

    /// Set a channel's probe attenuation and verify the instrument readback.
    pub fn set_channel_probe_factor(
        &mut self,
        channel: Channel,
        probe_factor: f64,
    ) -> Result<(), TekError> {
        if ![1.0, 10.0, 100.0].contains(&probe_factor) {
            return Err(TekError::Parse(format!(
                "unsupported probe attenuation: {probe_factor}X"
            )));
        }
        let name = channel.scpi_name();
        self.tmc
            .send_scpi(&format!("{name}:PROBE {probe_factor:.0}"))?;
        // Query the complete channel response: on some TBS firmware the
        // PROBE? response includes the command header, while CHx? is parsed
        // consistently by parse_channel_settings().
        let (actual, scale, position, coupling) =
            parse_channel_settings(&self.tmc.query(&format!("{name}?"))?)?;
        if (actual - probe_factor).abs() > 0.001 {
            return Err(TekError::Protocol(format!(
                "{name}:PROBE was not applied: requested {probe_factor:.0}X, instrument reports {actual:.0}X"
            )));
        }
        if let Some(setup) = self.setup_cache.as_mut() {
            match channel {
                Channel::Ch1 => {
                    setup.ch1_probe_factor = actual;
                    setup.ch1_volts_per_div = scale;
                    setup.ch1_position_div = position;
                    setup.ch1_coupling = coupling;
                }
                Channel::Ch2 => {
                    setup.ch2_probe_factor = actual;
                    setup.ch2_volts_per_div = scale;
                    setup.ch2_position_div = position;
                    setup.ch2_coupling = coupling;
                }
            }
        }
        match channel {
            Channel::Ch1 => self.ch1_scale_cache = None,
            Channel::Ch2 => self.ch2_scale_cache = None,
        }
        Ok(())
    }

    /// Set channel input coupling and verify the front-panel readback.
    pub fn set_channel_coupling(
        &mut self,
        channel: Channel,
        coupling: &str,
    ) -> Result<(), TekError> {
        let coupling = coupling.trim().to_ascii_uppercase();
        if !["AC", "DC", "GND"].contains(&coupling.as_str()) {
            return Err(TekError::Parse(format!(
                "unsupported channel coupling: {coupling}"
            )));
        }
        let name = channel.scpi_name();
        self.tmc.send_scpi(&format!("{name}:COUPLING {coupling}"))?;
        let (_, _, _, actual) = parse_channel_settings(&self.tmc.query(&format!("{name}?"))?)?;
        if actual != coupling {
            return Err(TekError::Protocol(format!(
                "{name}:COUPLING was not applied: requested {coupling}, instrument reports {actual}"
            )));
        }
        if let Some(setup) = self.setup_cache.as_mut() {
            match channel {
                Channel::Ch1 => setup.ch1_coupling = actual,
                Channel::Ch2 => setup.ch2_coupling = actual,
            }
        }
        Ok(())
    }

    /// Set the per-channel 20 MHz bandwidth limit and verify readback.
    pub fn set_channel_bandwidth_limit(
        &mut self,
        channel: Channel,
        enabled: bool,
    ) -> Result<(), TekError> {
        let name = channel.scpi_name();
        let requested = if enabled { "ON" } else { "OFF" };
        self.tmc
            .send_scpi(&format!("{name}:BANDWIDTH {requested}"))?;
        let actual = parse_bandwidth_limit(
            &self.tmc.query(&format!("{name}:BANDWIDTH?"))?,
            &format!("{name}:BANDWIDTH?"),
        )?;
        if actual != enabled {
            return Err(TekError::Protocol(format!(
                "{name}:BANDWIDTH was not applied: requested {requested}, instrument reports {}",
                if actual { "ON" } else { "OFF" }
            )));
        }
        if let Some(setup) = self.setup_cache.as_mut() {
            match channel {
                Channel::Ch1 => setup.ch1_bandwidth_limit = actual,
                Channel::Ch2 => setup.ch2_bandwidth_limit = actual,
            }
        }
        Ok(())
    }

    /// Set the channel inversion state and verify the instrument readback.
    pub fn set_channel_invert(&mut self, channel: Channel, enabled: bool) -> Result<(), TekError> {
        let name = channel.scpi_name();
        let requested = if enabled { "ON" } else { "OFF" };
        self.tmc.send_scpi(&format!("{name}:INVERT {requested}"))?;
        let actual = parse_bandwidth_limit(
            &self.tmc.query(&format!("{name}:INVERT?"))?,
            &format!("{name}:INVERT?"),
        )?;
        if actual != enabled {
            return Err(TekError::Protocol(format!(
                "{name}:INVERT was not applied: requested {requested}, instrument reports {}",
                if actual { "ON" } else { "OFF" }
            )));
        }
        if let Some(setup) = self.setup_cache.as_mut() {
            match channel {
                Channel::Ch1 => setup.ch1_invert = actual,
                Channel::Ch2 => setup.ch2_invert = actual,
            }
        }
        Ok(())
    }

    /// Set a channel's vertical scale and verify it by reading the instrument back.
    pub fn set_channel_scale(
        &mut self,
        channel: Channel,
        volts_per_division: f64,
    ) -> Result<(), TekError> {
        if !volts_per_division.is_finite() || volts_per_division <= 0.0 {
            return Err(TekError::Parse(format!(
                "invalid vertical scale: {volts_per_division}"
            )));
        }
        let name = channel.scpi_name();
        self.tmc
            .send_scpi(&format!("{name}:SCALE {volts_per_division:.6E}"))?;
        let actual = parse_scpi_number(
            &self.tmc.query(&format!("{name}:SCALE?"))?,
            &format!("{name}:SCALE?"),
        )?;
        let tolerance = (volts_per_division.abs() * 0.001).max(1.0e-6);
        if (actual - volts_per_division).abs() > tolerance {
            return Err(TekError::Protocol(format!(
                "{name}:SCALE was not applied: requested {volts_per_division:.6}, instrument reports {actual:.6}"
            )));
        }
        if let Some(setup) = self.setup_cache.as_mut() {
            match channel {
                Channel::Ch1 => setup.ch1_volts_per_div = actual,
                Channel::Ch2 => setup.ch2_volts_per_div = actual,
            }
        }
        match channel {
            Channel::Ch1 => self.ch1_scale_cache = None,
            Channel::Ch2 => self.ch2_scale_cache = None,
        }
        Ok(())
    }

    /// Set a channel's vertical position and verify it by reading the instrument back.
    pub fn set_channel_position(
        &mut self,
        channel: Channel,
        position_div: f64,
    ) -> Result<(), TekError> {
        if !position_div.is_finite() || !(-4.0..=4.0).contains(&position_div) {
            return Err(TekError::Parse(format!(
                "invalid vertical position: {position_div}"
            )));
        }
        let name = channel.scpi_name();
        self.tmc
            .send_scpi(&format!("{name}:POSITION {position_div:.6E}"))?;
        let response = self.tmc.query(&format!("{name}:POSITION?"))?;
        let text = String::from_utf8_lossy(&response);
        let actual = text.trim().parse::<f64>().map_err(|error| {
            TekError::Parse(format!(
                "{name}:POSITION? returned {:?}: {error}",
                text.trim()
            ))
        })?;
        // The TBS1062 reports POSITION with finite step resolution; allow half-step rounding.
        if !actual.is_finite() || (actual - position_div).abs() > 0.025 {
            return Err(TekError::Protocol(format!(
                "{name}:POSITION was not applied: requested {position_div:.3}, instrument reports {actual:.3}"
            )));
        }
        if let Some(setup) = self.setup_cache.as_mut() {
            match channel {
                Channel::Ch1 => setup.ch1_position_div = actual,
                Channel::Ch2 => setup.ch2_position_div = actual,
            }
        }
        // POSITION changes YOFF in WFMPre on the TBS1062. Force the next
        // acquisition to read a fresh preamble for this channel.
        match channel {
            Channel::Ch1 => self.ch1_scale_cache = None,
            Channel::Ch2 => self.ch2_scale_cache = None,
        }
        Ok(())
    }

    /// Apply all trigger controls as one transaction while acquisition is stopped.
    /// The instrument is restarted even when applying or reading back the settings fails.
    pub fn apply_trigger_settings(
        &mut self,
        source: TriggerSource,
        slope: TriggerSlope,
        mode: TriggerMode,
        level_v: f64,
    ) -> Result<TriggerSetup, TekError> {
        if !level_v.is_finite() {
            return Err(TekError::Parse(format!("invalid trigger level: {level_v}")));
        }

        self.tmc.send_scpi("ACQUIRE:STATE STOP")?;
        let source_name = source.scpi_name();
        let slope_name = match slope {
            TriggerSlope::Rising => "RISE",
            TriggerSlope::Falling => "FALL",
        };
        let mode_name = match mode {
            TriggerMode::Auto => "AUTO",
            TriggerMode::Normal => "NORMAL",
        };

        let apply_result = (|| {
            // Send each SCPI command as an independent absolute-path message.
            // This avoids relying on semicolon path continuation behavior in the TBS1062.
            self.tmc
                .send_scpi(&format!(":TRIGGER:MAIN:EDGE:SOURCE {source_name}"))?;
            self.tmc
                .send_scpi(&format!(":TRIGGER:MAIN:EDGE:SLOPE {slope_name}"))?;
            self.tmc
                .send_scpi(&format!(":TRIGGER:MAIN:MODE {mode_name}"))?;
            self.tmc
                .send_scpi(&format!(":TRIGGER:MAIN:LEVEL {level_v:.6E}"))?;
            let actual = parse_trigger_setup(&mut self.tmc)?;
            if actual.source != source || actual.slope != slope || actual.mode != mode {
                return Err(TekError::Protocol(format!(
                    "trigger readback mismatch: requested {:?}/{:?}/{:?}, instrument reports {:?}/{:?}/{:?}",
                    source, slope, mode, actual.source, actual.slope, actual.mode
                )));
            }
            if let Some(setup) = self.setup_cache.as_mut() {
                setup.trigger = actual;
            }
            Ok(actual)
        })();

        let restart_result = self.tmc.send_scpi("ACQUIRE:STATE RUN");
        match (apply_result, restart_result) {
            (Ok(actual), Ok(())) => Ok(actual),
            (Err(error), Ok(())) => Err(error),
            (Ok(_), Err(error)) => Err(error),
            (Err(error), Err(restart_error)) => Err(TekError::Protocol(format!(
                "trigger update failed: {error}; acquisition restart failed: {restart_error}"
            ))),
        }
    }

    /// Force the current trigger acquisition, equivalent to the front-panel FORCE button.
    pub fn force_trigger(&mut self) -> Result<(), TekError> {
        self.tmc.send_scpi("TRIGGER:FORCE")
    }

    /// Set the TBS1062 horizontal timebase in seconds per division.
    pub fn set_timebase(&mut self, seconds_per_division: f64) -> Result<(), TekError> {
        if !seconds_per_division.is_finite() || seconds_per_division <= 0.0 {
            return Err(TekError::Parse(format!(
                "invalid timebase: {seconds_per_division}"
            )));
        }
        self.tmc
            .send_scpi(&format!("HORIZONTAL:MAIN:SCALE {seconds_per_division:.9E}"))?;
        if let Some(setup) = self.setup_cache.as_mut() {
            setup.timebase_s_div = seconds_per_division;
        }
        self.ch1_scale_cache = None;
        self.ch2_scale_cache = None;
        Ok(())
    }

    /// Read the current front-panel setup without acquiring waveform data.
    /// Called as soon as the user enables the physical Tektronix source.
    pub fn read_setup(&mut self) -> Result<ScopeSetup, TekError> {
        let timebase_s_div = parse_scpi_number(
            &self.tmc.query("HORIZONTAL:MAIN:SCALE?")?,
            "HORIZONTAL:MAIN:SCALE?",
        )?;
        let (ch1_probe_factor, ch1_volts_per_div, ch1_position_div, ch1_coupling) =
            parse_channel_settings(&self.tmc.query("CH1?")?)?;
        let (ch2_probe_factor, ch2_volts_per_div, ch2_position_div, ch2_coupling) =
            parse_channel_settings(&self.tmc.query("CH2?")?)?;
        let ch1_bandwidth_limit =
            parse_bandwidth_limit(&self.tmc.query("CH1:BANDWIDTH?")?, "CH1:BANDWIDTH?")?;
        let ch2_bandwidth_limit =
            parse_bandwidth_limit(&self.tmc.query("CH2:BANDWIDTH?")?, "CH2:BANDWIDTH?")?;
        let ch1_invert = parse_bandwidth_limit(&self.tmc.query("CH1:INVERT?")?, "CH1:INVERT?")?;
        let ch2_invert = parse_bandwidth_limit(&self.tmc.query("CH2:INVERT?")?, "CH2:INVERT?")?;
        let trigger = parse_trigger_setup(&mut self.tmc)?;
        let setup = ScopeSetup {
            timebase_s_div,
            ch1_probe_factor,
            ch1_volts_per_div,
            ch1_position_div,
            ch2_probe_factor,
            ch2_volts_per_div,
            ch2_position_div,
            ch1_coupling,
            ch2_coupling,
            ch1_bandwidth_limit,
            ch2_bandwidth_limit,
            ch1_invert,
            ch2_invert,
            trigger,
        };
        self.setup_cache = Some(setup.clone());
        self.ch1_scale_cache = None;
        self.ch2_scale_cache = None;
        Ok(setup)
    }

    /// Poll the complete vertical front-panel setup for both channels.
    /// This keeps each displayed Y axis synchronized with external scope changes.
    pub fn read_front_panel_setup(&mut self) -> Result<ScopeSetup, TekError> {
        let (ch1_probe_factor, ch1_volts_per_div, ch1_position_div, ch1_coupling) =
            parse_channel_settings(&self.tmc.query("CH1?")?)?;
        let (ch2_probe_factor, ch2_volts_per_div, ch2_position_div, ch2_coupling) =
            parse_channel_settings(&self.tmc.query("CH2?")?)?;
        let ch1_bandwidth_limit =
            parse_bandwidth_limit(&self.tmc.query("CH1:BANDWIDTH?")?, "CH1:BANDWIDTH?")?;
        let ch2_bandwidth_limit =
            parse_bandwidth_limit(&self.tmc.query("CH2:BANDWIDTH?")?, "CH2:BANDWIDTH?")?;
        let ch1_invert = parse_bandwidth_limit(&self.tmc.query("CH1:INVERT?")?, "CH1:INVERT?")?;
        let ch2_invert = parse_bandwidth_limit(&self.tmc.query("CH2:INVERT?")?, "CH2:INVERT?")?;
        let trigger = parse_trigger_setup(&mut self.tmc)?;

        let setup = self
            .setup_cache
            .as_mut()
            .ok_or_else(|| TekError::Protocol("setup cache is not initialized".into()))?;

        let ch1_scale_changed = (setup.ch1_volts_per_div - ch1_volts_per_div).abs() > 1.0e-6;
        let ch2_scale_changed = (setup.ch2_volts_per_div - ch2_volts_per_div).abs() > 1.0e-6;
        let ch1_position_changed = (setup.ch1_position_div - ch1_position_div).abs() > 1.0e-6;
        let ch2_position_changed = (setup.ch2_position_div - ch2_position_div).abs() > 1.0e-6;

        setup.ch1_probe_factor = ch1_probe_factor;
        setup.ch1_volts_per_div = ch1_volts_per_div;
        setup.ch1_position_div = ch1_position_div;
        setup.ch2_probe_factor = ch2_probe_factor;
        setup.ch2_volts_per_div = ch2_volts_per_div;
        setup.ch2_position_div = ch2_position_div;
        setup.ch1_coupling = ch1_coupling;
        setup.ch2_coupling = ch2_coupling;
        setup.ch1_bandwidth_limit = ch1_bandwidth_limit;
        setup.ch2_bandwidth_limit = ch2_bandwidth_limit;
        setup.ch1_invert = ch1_invert;
        setup.ch2_invert = ch2_invert;
        setup.trigger = trigger;

        // VOLTS/DIV and POSITION can both change WFMPre values (especially
        // YOFF). Invalidate the per-channel preamble whenever either changes,
        // otherwise CURVE samples are converted with a stale vertical origin.
        if ch1_scale_changed || ch1_position_changed {
            self.ch1_scale_cache = None;
        }
        if ch2_scale_changed || ch2_position_changed {
            self.ch2_scale_cache = None;
        }

        Ok(setup.clone())
    }

    /// Return the most recently confirmed setup without issuing USBTMC queries.
    pub fn cached_setup(&self) -> Result<ScopeSetup, TekError> {
        self.setup_cache
            .clone()
            .ok_or_else(|| TekError::Protocol("setup cache is not initialized".into()))
    }

    /// Freeze one acquisition, read CH1 and CH2, then resume RUN.
    /// Both records belong to the same frozen instrument acquisition.
    pub fn acquire_pair(&mut self) -> Result<Vec<Waveform>, TekError> {
        let cycle_started = Instant::now();
        self.tmc.send_scpi("ACQUIRE:STATE STOP")?;
        let result = (|| {
            if self.setup_cache.is_none() {
                self.read_setup()?;
            }
            let setup = self.setup_cache.clone().expect("setup cache initialized");
            let (ch1, ch1_scale) = acquire_on_session(
                &mut self.tmc,
                Channel::Ch1,
                setup.timebase_s_div,
                setup.ch1_volts_per_div,
                setup.ch1_position_div,
                setup.ch1_probe_factor,
                self.ch1_scale_cache.clone(),
            )?;
            self.ch1_scale_cache = Some(ch1_scale);
            let (ch2, ch2_scale) = acquire_on_session(
                &mut self.tmc,
                Channel::Ch2,
                setup.timebase_s_div,
                setup.ch2_volts_per_div,
                setup.ch2_position_div,
                setup.ch2_probe_factor,
                self.ch2_scale_cache.clone(),
            )?;
            self.ch2_scale_cache = Some(ch2_scale);
            Ok(vec![ch1, ch2])
        })();
        // Always try to return the oscilloscope to RUN mode, even if a read fails.
        let resume = self.tmc.send_scpi("ACQUIRE:STATE RUN");
        if timing_trace_enabled() {
            let elapsed = cycle_started.elapsed().as_secs_f64();
            eprintln!(
                "[USBTMC timing] CH1+CH2 cycle: {:.3} ms ({:.3} pairs/s)",
                elapsed * 1000.0,
                if elapsed > 0.0 { 1.0 / elapsed } else { 0.0 }
            );
        }
        match (result, resume) {
            (Ok(pair), Ok(())) => Ok(pair),
            (Err(e), _) => Err(e),
            (Ok(_), Err(e)) => Err(e),
        }
    }

    /// Capture one channel without freezing acquisition.
    pub fn acquire(&mut self, channel: Channel) -> Result<Waveform, TekError> {
        if self.setup_cache.is_none() {
            self.read_setup()?;
        }
        let setup = self.setup_cache.clone().expect("setup cache initialized");
        let (volts_per_div, position_div, cached_scale) = match channel {
            Channel::Ch1 => (
                setup.ch1_volts_per_div,
                setup.ch1_position_div,
                self.ch1_scale_cache.clone(),
            ),
            Channel::Ch2 => (
                setup.ch2_volts_per_div,
                setup.ch2_position_div,
                self.ch2_scale_cache.clone(),
            ),
        };
        let (waveform, scale) = acquire_on_session(
            &mut self.tmc,
            channel,
            setup.timebase_s_div,
            volts_per_div,
            position_div,
            match channel {
                Channel::Ch1 => setup.ch1_probe_factor,
                Channel::Ch2 => setup.ch2_probe_factor,
            },
            cached_scale,
        )?;
        match channel {
            Channel::Ch1 => self.ch1_scale_cache = Some(scale),
            Channel::Ch2 => self.ch2_scale_cache = Some(scale),
        }
        Ok(waveform)
    }
}

/// Compatibility helper retained for callers that need a one-shot acquisition.
#[allow(dead_code)]
pub fn acquire_pair() -> Result<Vec<Waveform>, TekError> {
    TekScope::connect()?.acquire_pair()
}

/// Compatibility helper retained for callers that need a one-shot acquisition.
#[allow(dead_code)]
pub fn acquire(channel: Channel) -> Result<Waveform, TekError> {
    TekScope::connect()?.acquire(channel)
}

#[derive(Debug, Clone)]
struct Scale {
    points: usize,
    x_increment: f64,
    x_zero: f64,
    y_multiplier: f64,
    y_zero: f64,
    y_offset: f64,
}

fn parse_preamble(bytes: &[u8]) -> Result<Scale, TekError> {
    let text = String::from_utf8_lossy(bytes);
    let fields: Vec<&str> = text.trim().split(';').collect();
    if fields.len() < 15 {
        return Err(TekError::Parse(format!(
            "WFMPre? returned {} fields; expected at least 15",
            fields.len()
        )));
    }
    let number = |i: usize, name: &str| -> Result<f64, TekError> {
        fields[i]
            .trim()
            .parse::<f64>()
            .map_err(|e| TekError::Parse(format!("{name}: {e}")))
    };
    let points = fields[5]
        .trim()
        .parse::<usize>()
        .map_err(|e| TekError::Parse(format!("NR_PT: {e}")))?;
    if points == 0 || points > MAX_RESPONSE {
        return Err(TekError::Parse(format!("invalid point count: {points}")));
    }
    let scale = Scale {
        points,
        x_increment: number(8, "XINCR")?,
        x_zero: number(10, "XZERO")?,
        y_multiplier: number(12, "YMULT")?,
        y_zero: number(13, "YZERO")?,
        y_offset: number(14, "YOFF")?,
    };
    if !scale.x_increment.is_finite() || scale.x_increment <= 0.0 || !scale.y_multiplier.is_finite()
    {
        return Err(TekError::Parse("invalid time/vertical scale".into()));
    }
    Ok(scale)
}

fn parse_ieee_block(response: &[u8]) -> Result<&[u8], TekError> {
    let start = response
        .iter()
        .position(|&b| b == b'#')
        .ok_or_else(|| TekError::Parse("IEEE 488.2 binary block marker (#) not found".into()))?;
    if start + 2 > response.len() {
        return Err(TekError::Parse("incomplete IEEE header".into()));
    }
    let digits = (response[start + 1] as char).to_digit(10).unwrap_or(0) as usize;
    if digits == 0 || digits > 9 || start + 2 + digits > response.len() {
        return Err(TekError::Parse("invalid IEEE block digit count".into()));
    }
    let length_text = std::str::from_utf8(&response[start + 2..start + 2 + digits])
        .map_err(|e| TekError::Parse(format!("IEEE length field is not ASCII: {e}")))?;
    let length = length_text
        .parse::<usize>()
        .map_err(|e| TekError::Parse(format!("invalid IEEE length field: {e}")))?;
    let data_start = start + 2 + digits;
    let data_end = data_start
        .checked_add(length)
        .ok_or_else(|| TekError::Parse("IEEE block length overflow".into()))?;
    if data_end > response.len() {
        return Err(TekError::Parse(format!(
            "incomplete block: expected {length} bytes, available {}",
            response.len().saturating_sub(data_start)
        )));
    }
    Ok(&response[data_start..data_end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tbs_preamble() {
        let p =
            b"1;8;BIN;RP;MSB;2500;\"Ch1\";Y;1.0E-6;0;-1.25E-3;\"s\";8.0E-2;0.0E0;1.28E2;\"Volts\"";
        let s = parse_preamble(p).unwrap();
        assert_eq!(s.points, 2500);
        assert!((s.x_increment - 1e-6).abs() < 1e-15);
        assert!((s.y_multiplier - 0.08).abs() < 1e-12);
    }

    #[test]
    fn parses_channel_scale_and_position_verbose() {
        let (probe, scale, position, _coupling) = parse_channel_settings(
            b"PROBE 10;CURRENTPROBE 10;SCALE 2.0E0;POSITION 1.5E0;COUPLING DC",
        )
        .unwrap();
        assert!((probe - 10.0).abs() < 1e-12);
        assert!((scale - 2.0).abs() < 1e-12);
        assert!((position - 1.5).abs() < 1e-12);
    }

    #[test]
    fn parses_channel_settings_verbose_colon_syntax() {
        let (probe, scale, position, coupling) = parse_channel_settings(
            b"PROBE: 100;CURRENTPROBE: 100;SCALE: 5.0E-1;POSITION: -1.0E0;COUPLING: DC",
        )
        .unwrap();
        assert!((probe - 100.0).abs() < 1e-12);
        assert!((scale - 0.5).abs() < 1e-12);
        assert!((position + 1.0).abs() < 1e-12);
        assert_eq!(coupling, "DC");
    }

    #[test]
    fn parses_channel_query_compact_response() {
        let (probe, scale, position, coupling) =
            parse_channel_settings(b"1.0E1;1.0E1;5.0E0;2.0E0;DC;OFF;OFF;\"V\"").unwrap();
        assert!((probe - 10.0).abs() < 1e-12);
        assert!((scale - 5.0).abs() < 1e-12);
        assert!((position - 2.0).abs() < 1e-12);
        assert_eq!(coupling, "DC");
    }

    #[test]
    fn parses_horizontal_timebase_response() {
        let value = parse_scpi_number(b"5.0E-4\r\n", "HORIZONTAL:MAIN:SCALE?").unwrap();
        assert!((value - 5.0e-4).abs() < 1.0e-12);
    }

    #[test]
    fn signed_sri_byte_is_interpreted_as_twos_complement() {
        assert_eq!(0x80_u8 as i8, -128);
        assert_eq!(0xFF_u8 as i8, -1);
        assert_eq!(0x7F_u8 as i8, 127);
    }

    #[test]
    fn parses_ieee_block() {
        let b = b"#15abcde";
        assert_eq!(parse_ieee_block(b).unwrap(), b"abcde");
    }
}
