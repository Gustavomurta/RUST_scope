mod acquisition;

use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::{Duration, Instant};

use chrono::{DateTime, Local};
use image::{ImageBuffer, Rgb};

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke};

const CH1_COLOR: Color32 = Color32::from_rgb(210, 150, 0); // yellow, tuned for a light background
const CH2_COLOR: Color32 = Color32::from_rgb(0, 125, 190); // blue/cyan, tuned for a light background

const PROGRAM_NAME: &str = "RUST_Scope";
const PROGRAM_VERSION: &str = "1.5.6";

// Simulated acquisition: keeps a full 1-second record per channel.
const SIM_SAMPLE_RATE_HZ: f32 = 200_000.0;
const CAPTURE_DURATION_S: f32 = 1.0;
const CAPTURE_SAMPLES: usize = (SIM_SAMPLE_RATE_HZ * CAPTURE_DURATION_S) as usize;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([900.0, 600.0])
            .with_title(PROGRAM_NAME),
        ..Default::default()
    };

    eframe::run_native(
        PROGRAM_NAME,
        options,
        Box::new(|_cc| Ok(Box::new(OscilloscopeApp::default()))),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RunState {
    Running,
    Stopped,
    Single,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TriggerSource {
    Ch1,
    Ch2,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TriggerSlope {
    Rising,
    Falling,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TriggerMode {
    Auto,
    Normal,
    Manual,
}

#[derive(Clone)]
enum TekControlCommand {
    Timebase(f64),
    ChannelScale(acquisition::tek_scope::Channel, f64),
    ChannelProbe(acquisition::tek_scope::Channel, f64),
    ChannelCoupling(acquisition::tek_scope::Channel, String),
    ChannelBandwidthLimit(acquisition::tek_scope::Channel, bool),
    ChannelInvert(acquisition::tek_scope::Channel, bool),
    ChannelPosition(acquisition::tek_scope::Channel, f64),
    TriggerSettings {
        source: acquisition::tek_scope::TriggerSource,
        slope: acquisition::tek_scope::TriggerSlope,
        mode: acquisition::tek_scope::TriggerMode,
        level_v: f64,
    },
    ForceTrigger,
}

struct OscilloscopeApp {
    run_state: RunState,
    ch1_enabled: bool,
    ch2_enabled: bool,
    ch1_volts_div: f32,
    ch2_volts_div: f32,
    // Probe attenuation factors reported by the TBS1062 (e.g. 1, 10, 100).
    ch1_probe_factor: f32,
    ch2_probe_factor: f32,
    ch1_coupling: String,
    ch2_coupling: String,
    ch1_bandwidth_limit: bool,
    ch2_bandwidth_limit: bool,
    ch1_invert: bool,
    ch2_invert: bool,
    // Independent vertical offset for each channel, in volts.
    ch1_offset_v: f32,
    ch2_offset_v: f32,
    drag_channel: Option<u8>,
    ch1_frequency_hz: f32,
    ch2_frequency_hz: f32,
    ch1_amplitude_v: f32,
    ch2_amplitude_v: f32,
    ch1_phase: f32,
    ch2_phase: f32,
    started_at: Instant,
    acquisition_time: DateTime<Local>,
    screenshot_status: String,
    screenshot_status_until: Option<std::time::Instant>,
    screenshot_path_pending: Option<std::path::PathBuf>,
    capture_file_status: String,
    capture_loaded: bool,
    ch1_samples: Vec<f32>,
    ch2_samples: Vec<f32>,
    // Center of the displayed time window, in seconds within the record.
    view_center_s: f32,
    timebase_ms_div: f32,
    trigger_source: TriggerSource,
    trigger_slope: TriggerSlope,
    trigger_mode: TriggerMode,
    trigger_level_v: f32,
    trigger_update_deadline: Option<Instant>,
    // Keep the trigger line visible while adjusting it and briefly
    // after releasing the control.
    trigger_level_line_until: Instant,
    // Specifically enables/disables the time-measurement cursors.
    // This is separate from show_measurements, which controls footer readings.
    time_cursors_enabled: bool,
    // True after the first acquired record establishes the initial A/B positions.
    time_cursors_initialized: bool,
    // Time positions of vertical cursors A and B, in seconds within the record.
    cursor_a_s: f32,
    cursor_b_s: f32,
    // Horizontal C/D cursors for amplitude measurements, in volts.
    amplitude_cursors_enabled: bool,
    amplitude_cursor_ch2: bool,
    cursor_c_v: f32,
    cursor_d_v: f32,
    drag_cursor: Option<u8>,
    dark_mode: bool,
    show_auto_measurements: bool,
    tek_mode: bool,
    tek_autostart_pending: bool,
    tek_channel: acquisition::tek_scope::Channel,
    tek_both_channels: bool,
    tek_rx: Option<Receiver<Result<Vec<acquisition::tek_scope::Waveform>, String>>>,
    tek_setup_rx: Option<Receiver<Result<acquisition::tek_scope::ScopeSetup, String>>>,
    tek_acquiring: bool,
    tek_continue: Option<Arc<AtomicBool>>,
    tek_control_tx: Option<Sender<TekControlCommand>>,
    ch1_sample_rate_hz: f32,
    ch2_sample_rate_hz: f32,
    record_duration_s: f32,
    acquisition_status: String,
    error_alert: Option<String>,
}

impl Default for OscilloscopeApp {
    fn default() -> Self {
        Self {
            run_state: RunState::Running,
            ch1_enabled: true,
            ch2_enabled: true,
            ch1_volts_div: 2.0,
            ch2_volts_div: 2.0,
            ch1_probe_factor: 1.0,
            ch2_probe_factor: 1.0,
            ch1_coupling: String::from("DC"),
            ch2_coupling: String::from("DC"),
            ch1_bandwidth_limit: false,
            ch2_bandwidth_limit: false,
            ch1_invert: false,
            ch2_invert: false,
            ch1_offset_v: 0.0,
            ch2_offset_v: 0.0,
            drag_channel: None,
            timebase_ms_div: 1.0,
            ch1_frequency_hz: 1_000.0,
            ch2_frequency_hz: 500.0,
            ch1_amplitude_v: 3.0,
            ch2_amplitude_v: 1.5,
            ch1_phase: 0.0,
            ch2_phase: 0.7,
            started_at: Instant::now(),
            acquisition_time: Local::now(),
            screenshot_status: String::new(),
            screenshot_status_until: None,
            screenshot_path_pending: None,
            capture_file_status: String::new(),
            capture_loaded: false,
            ch1_samples: Vec::new(),
            ch2_samples: Vec::new(),
            view_center_s: CAPTURE_DURATION_S * 0.5,
            trigger_source: TriggerSource::Ch1,
            trigger_slope: TriggerSlope::Rising,
            trigger_mode: TriggerMode::Auto,
            trigger_level_v: 0.0,
            trigger_update_deadline: None,
            trigger_level_line_until: Instant::now(),
            time_cursors_enabled: false,
            time_cursors_initialized: false,
            cursor_a_s: 0.499,
            cursor_b_s: 0.501,
            amplitude_cursors_enabled: false,
            amplitude_cursor_ch2: false,
            cursor_c_v: 1.0,
            cursor_d_v: -1.0,
            drag_cursor: None,
            dark_mode: false,
            show_auto_measurements: false,
            tek_mode: false,
            tek_autostart_pending: false,
            tek_channel: acquisition::tek_scope::Channel::Ch1,
            tek_both_channels: true,
            tek_rx: None,
            tek_setup_rx: None,
            tek_acquiring: false,
            tek_continue: None,
            tek_control_tx: None,
            ch1_sample_rate_hz: SIM_SAMPLE_RATE_HZ,
            ch2_sample_rate_hz: SIM_SAMPLE_RATE_HZ,
            record_duration_s: CAPTURE_DURATION_S,
            acquisition_status: String::from("Simulator ready"),
            error_alert: None,
        }
    }
}

fn connect_tbs_with_setup() -> Result<
    (
        acquisition::tek_scope::TekScope,
        acquisition::tek_scope::ScopeSetup,
    ),
    String,
> {
    let mut scope =
        acquisition::tek_scope::TekScope::connect().map_err(|error| error.to_string())?;
    match scope.read_setup() {
        Ok(setup) => Ok((scope, setup)),
        Err(first_error) => {
            // Release the claimed USB interface before opening a fresh session.
            drop(scope);
            thread::sleep(Duration::from_millis(300));
            let mut retry_scope = acquisition::tek_scope::TekScope::connect()
                .map_err(|reconnect_error| format!(
                    "Initial TBS1062 setup failed ({first_error}); USB reconnect failed ({reconnect_error})"
                ))?;
            match retry_scope.read_setup() {
                Ok(setup) => Ok((retry_scope, setup)),
                Err(retry_error) => Err(format!(
                    "Initial TBS1062 setup failed ({first_error}); retry also failed ({retry_error})"
                )),
            }
        }
    }
}

impl OscilloscopeApp {
    /// Starts TBS acquisition on a dedicated thread. In dual-channel mode, each cycle
    /// reads CH1 and CH2 sequentially and publishes the complete pair to the UI.
    fn start_tek_worker(&mut self, continuous: bool) {
        if self.tek_acquiring {
            self.acquisition_status =
                "A USB acquisition is already active; press STOP first".into();
            return;
        }
        if self.tek_setup_rx.is_some() {
            self.acquisition_status = "Please wait: reading the TBS1062 front-panel setup".into();
            return;
        }
        // A one-record buffer prevents acquisition from building an unbounded
        // backlog when the UI redraw rate is slower than the instrument.
        let (tx, rx) = mpsc::sync_channel(1);
        let (setup_tx, setup_rx) = mpsc::channel();
        let (control_tx, control_rx) = mpsc::channel::<TekControlCommand>();
        let keep_running = Arc::new(AtomicBool::new(true));
        let worker_flag = Arc::clone(&keep_running);
        let selected_channel = self.tek_channel;
        let both_channels = self.tek_both_channels;
        thread::spawn(move || {
            // Open one persistent WinUSB/USBTMC session for setup and acquisition.
            // This avoids opening the instrument once for setup and a second time
            // for the first waveform.
            let (mut scope, setup) = match connect_tbs_with_setup() {
                Ok(result) => result,
                Err(message) => {
                    let _ = setup_tx.send(Err(message.clone()));
                    let _ = tx.send(Err(message));
                    return;
                }
            };
            let _ = setup_tx.send(Ok(setup));
            let mut last_probe_poll = Instant::now();
            loop {
                if !worker_flag.load(Ordering::Relaxed) {
                    break;
                }
                while let Ok(command) = control_rx.try_recv() {
                    let result = match command {
                        TekControlCommand::Timebase(value) => scope
                            .set_timebase(value)
                            .map_err(|error| format!("TIMEBASE command failed: {error}")),
                        TekControlCommand::ChannelScale(channel, value) => scope
                            .set_channel_scale(channel, value)
                            .map_err(|error| {
                                format!("{:?} VOLTS/DIV command failed: {error}", channel)
                            })
                            .and_then(|()| {
                                scope
                                    .read_front_panel_setup()
                                    .map(|setup| {
                                        let _ = setup_tx.send(Ok(setup));
                                    })
                                    .map_err(|error| {
                                        format!("{:?} VOLTS/DIV readback failed: {error}", channel)
                                    })
                            }),
                        TekControlCommand::ChannelProbe(channel, value) => scope
                            .set_channel_probe_factor(channel, value)
                            .map_err(|error| {
                                format!("{:?} PROBE attenuation command failed: {error}", channel)
                            })
                            .and_then(|()| {
                                scope
                                    .read_front_panel_setup()
                                    .map(|setup| {
                                        let _ = setup_tx.send(Ok(setup));
                                    })
                                    .map_err(|error| {
                                        format!(
                                            "{:?} PROBE attenuation readback failed: {error}",
                                            channel
                                        )
                                    })
                            }),
                        TekControlCommand::ChannelCoupling(channel, value) => scope
                            .set_channel_coupling(channel, &value)
                            .map_err(|error| {
                                format!("{:?} COUPLING command failed: {error}", channel)
                            })
                            .and_then(|()| {
                                scope
                                    .read_front_panel_setup()
                                    .map(|setup| {
                                        let _ = setup_tx.send(Ok(setup));
                                    })
                                    .map_err(|error| {
                                        format!("{:?} COUPLING readback failed: {error}", channel)
                                    })
                            }),
                        TekControlCommand::ChannelBandwidthLimit(channel, enabled) => scope
                            .set_channel_bandwidth_limit(channel, enabled)
                            .map_err(|error| {
                                format!("{:?} BANDWIDTH LIMIT command failed: {error}", channel)
                            })
                            .and_then(|()| {
                                scope
                                    .read_front_panel_setup()
                                    .map(|setup| {
                                        let _ = setup_tx.send(Ok(setup));
                                    })
                                    .map_err(|error| {
                                        format!(
                                            "{:?} BANDWIDTH LIMIT readback failed: {error}",
                                            channel
                                        )
                                    })
                            }),
                        TekControlCommand::ChannelInvert(channel, enabled) => scope
                            .set_channel_invert(channel, enabled)
                            .map_err(|error| {
                                format!("{:?} INVERT command failed: {error}", channel)
                            })
                            .and_then(|()| {
                                scope
                                    .read_front_panel_setup()
                                    .map(|setup| {
                                        let _ = setup_tx.send(Ok(setup));
                                    })
                                    .map_err(|error| {
                                        format!("{:?} INVERT readback failed: {error}", channel)
                                    })
                            }),
                        TekControlCommand::ChannelPosition(channel, value) => scope
                            .set_channel_position(channel, value)
                            .map_err(|error| {
                                format!("{:?} POSITION command failed: {error}", channel)
                            })
                            .and_then(|()| {
                                scope
                                    .read_front_panel_setup()
                                    .map(|setup| {
                                        let _ = setup_tx.send(Ok(setup));
                                    })
                                    .map_err(|error| {
                                        format!("{:?} POSITION readback failed: {error}", channel)
                                    })
                            }),
                        TekControlCommand::TriggerSettings {
                            source,
                            slope,
                            mode,
                            level_v,
                        } => scope
                            .apply_trigger_settings(source, slope, mode, level_v)
                            .map_err(|error| format!("TRIGGER SETTINGS command failed: {error}"))
                            .and_then(|_| {
                                scope
                                    .cached_setup()
                                    .map(|setup| {
                                        let _ = setup_tx.send(Ok(setup));
                                    })
                                    .map_err(|error| {
                                        format!("TRIGGER SETTINGS cached setup failed: {error}")
                                    })
                            }),
                        TekControlCommand::ForceTrigger => scope
                            .force_trigger()
                            .map_err(|error| format!("FORCE TRIGGER command failed: {error}")),
                    };
                    if let Err(message) = result {
                        let _ = tx.send(Err(message));
                        return;
                    }
                }
                let records = if both_channels {
                    scope.acquire_pair()
                } else {
                    scope.acquire(selected_channel).map(|wave| vec![wave])
                };
                let records = match records {
                    Ok(records) => records,
                    Err(error) => {
                        let _ = tx.send(Err(error.to_string()));
                        break;
                    }
                };
                if records.is_empty() {
                    break;
                }
                // Poll probe attenuation on the same USBTMC session without invalidating WFMPre caches.
                if last_probe_poll.elapsed() >= Duration::from_secs(1) {
                    if let Ok(setup) = scope.read_front_panel_setup() {
                        let _ = setup_tx.send(Ok(setup));
                    }
                    last_probe_poll = Instant::now();
                }
                // Bounded channel supplies backpressure instead of accumulating
                // stale waveforms in memory. No artificial 200 ms delay is added.
                if tx.send(Ok(records)).is_err() || !continuous {
                    break;
                }
            }
        });
        self.tek_rx = Some(rx);
        self.tek_setup_rx = Some(setup_rx);
        self.tek_continue = Some(keep_running);
        self.tek_control_tx = Some(control_tx);
        self.tek_acquiring = true;
        self.run_state = if continuous {
            RunState::Running
        } else {
            RunState::Single
        };
        self.acquisition_status = if continuous {
            if both_channels {
                "Starting repeated CH1 + CH2 acquisition...".into()
            } else {
                "Starting repeated TBS1062 acquisition...".into()
            }
        } else {
            if both_channels {
                "Acquiring CH1 + CH2...".into()
            } else {
                "Acquiring one TBS1062 record...".into()
            }
        };
    }
}

impl eframe::App for OscilloscopeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Apply a fresh front-panel setup query initiated by enabling Tektronix mode.
        let setup_received = self.tek_setup_rx.as_ref().map(|rx| rx.try_recv());
        match setup_received {
            Some(Ok(Ok(setup))) => {
                // A loaded CSV owns the displayed setup. Ignore any delayed
                // front-panel response so it cannot overwrite the file values.
                if !self.capture_loaded {
                    let probe_changed = (self.ch1_probe_factor - setup.ch1_probe_factor as f32)
                        .abs()
                        > 0.001
                        || (self.ch2_probe_factor - setup.ch2_probe_factor as f32).abs() > 0.001;
                    self.timebase_ms_div = (setup.timebase_s_div * 1000.0) as f32;
                    self.ch1_probe_factor = setup.ch1_probe_factor as f32;
                    self.ch1_volts_div = setup.ch1_volts_per_div as f32;
                    self.ch1_offset_v = (setup.ch1_position_div * setup.ch1_volts_per_div) as f32;
                    self.ch2_probe_factor = setup.ch2_probe_factor as f32;
                    self.ch1_coupling = setup.ch1_coupling.clone();
                    self.ch2_coupling = setup.ch2_coupling.clone();
                    self.ch1_bandwidth_limit = setup.ch1_bandwidth_limit;
                    self.ch2_bandwidth_limit = setup.ch2_bandwidth_limit;
                    self.ch1_invert = setup.ch1_invert;
                    self.ch2_invert = setup.ch2_invert;
                    self.ch2_volts_div = setup.ch2_volts_per_div as f32;
                    self.ch2_offset_v = (setup.ch2_position_div * setup.ch2_volts_per_div) as f32;
                    self.trigger_source = match setup.trigger.source {
                        acquisition::tek_scope::TriggerSource::Ch1 => TriggerSource::Ch1,
                        acquisition::tek_scope::TriggerSource::Ch2 => TriggerSource::Ch2,
                    };
                    self.trigger_slope = match setup.trigger.slope {
                        acquisition::tek_scope::TriggerSlope::Rising => TriggerSlope::Rising,
                        acquisition::tek_scope::TriggerSlope::Falling => TriggerSlope::Falling,
                    };
                    self.trigger_mode = match setup.trigger.mode {
                        acquisition::tek_scope::TriggerMode::Auto => TriggerMode::Auto,
                        acquisition::tek_scope::TriggerMode::Normal => TriggerMode::Normal,
                    };
                    self.trigger_level_v = setup.trigger.level_v as f32;
                    if probe_changed {
                        self.acquisition_status = format!(
                            "Probe attenuation updated: CH1 {:.0}X | CH2 {:.0}X",
                            setup.ch1_probe_factor, setup.ch2_probe_factor,
                        );
                    }
                }
            }
            Some(Ok(Err(error))) => {
                self.acquisition_status = format!("Tektronix setup query failed: {error}");
                self.tek_setup_rx = None;
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.acquisition_status = "Tektronix setup query worker disconnected".into();
                self.tek_setup_rx = None;
                if self.tek_autostart_pending {
                    self.tek_autostart_pending = false;
                    self.start_tek_worker(true);
                }
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        // Consume at most one record per frame. In RUN mode, the worker keeps
        // sending records; in SINGLE mode, it sends exactly one record and exits.
        let received = self.tek_rx.as_ref().map(|rx| rx.try_recv());
        match received {
            Some(Ok(Ok(waves))) => {
                if !self.capture_loaded {
                    let previous_record_duration_s = self.record_duration_s;
                    let mut status_parts = Vec::new();
                    for wave in waves {
                        let sample_rate = (1.0 / wave.x_increment_s) as f32;
                        let point_count = wave.samples_v.len();
                        let channel = wave.channel;
                        let x_increment_s = wave.x_increment_s;
                        let (sample_min, sample_max) = wave
                            .samples_v
                            .iter()
                            .copied()
                            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), value| {
                                (lo.min(value), hi.max(value))
                            });
                        let timebase_ms_div = (wave.timebase_s_div * 1000.0) as f32;
                        let duration = point_count as f32 * x_increment_s as f32;
                        if timebase_ms_div.is_finite() && timebase_ms_div > 0.0 {
                            self.timebase_ms_div = timebase_ms_div;
                        }
                        match channel {
                            acquisition::tek_scope::Channel::Ch1 => {
                                self.ch1_probe_factor = wave.probe_factor as f32;
                                self.ch1_samples = wave.samples_v;
                                self.ch1_sample_rate_hz = sample_rate;
                                self.ch1_enabled = true;
                            }
                            acquisition::tek_scope::Channel::Ch2 => {
                                self.ch2_probe_factor = wave.probe_factor as f32;
                                self.ch2_samples = wave.samples_v;
                                self.ch2_sample_rate_hz = sample_rate;
                                self.ch2_enabled = true;
                            }
                        }
                        self.record_duration_s = duration;
                        status_parts.push(format!(
                            "{:?}: {} pts, {:.3} us/sample, min={:.3} V, max={:.3} V",
                            channel,
                            point_count,
                            x_increment_s * 1.0e6,
                            sample_min,
                            sample_max
                        ));
                    }
                    self.view_center_s = self.record_duration_s * 0.5;
                    if !self.time_cursors_initialized {
                        // Place A/B at quarter and three-quarter record positions once.
                        self.cursor_a_s = self.record_duration_s * 0.25;
                        self.cursor_b_s = self.record_duration_s * 0.75;
                        self.time_cursors_initialized = true;
                    } else if previous_record_duration_s > 0.0
                        && self.record_duration_s > 0.0
                        && (self.record_duration_s - previous_record_duration_s).abs()
                            > f32::EPSILON
                    {
                        // Preserve the user's relative cursor positions if record duration changes.
                        let duration_ratio = self.record_duration_s / previous_record_duration_s;
                        self.cursor_a_s *= duration_ratio;
                        self.cursor_b_s *= duration_ratio;
                    }
                    self.acquisition_time = Local::now();
                    self.acquisition_status = format!("TBS1062: {}", status_parts.join(" | "));
                }
            }
            Some(Ok(Err(error))) => {
                self.acquisition_status = format!("Acquisition error: {error}");
                self.error_alert = Some(error.clone());
                if let Some(flag) = &self.tek_continue {
                    flag.store(false, Ordering::Relaxed);
                }
                self.run_state = RunState::Stopped;
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.tek_rx = None;
                self.tek_continue = None;
                self.tek_control_tx = None;
                self.tek_acquiring = false;
                if self.tek_mode && self.tek_autostart_pending {
                    self.tek_autostart_pending = false;
                    self.start_tek_worker(true);
                } else if self.run_state == RunState::Running && self.tek_mode {
                    self.run_state = RunState::Stopped;
                }
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }
        if let Some(message) = self.error_alert.clone() {
            egui::Window::new("TBS1062 / USBTMC ERROR")
                .collapsible(false)
                .resizable(true)
                .default_width(480.0)
                .show(ctx, |ui| {
                    ui.colored_label(Color32::from_rgb(220, 70, 70), "The oscilloscope operation failed.");
                    ui.add_space(6.0);
                    ui.label(message.as_str());
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Close").clicked() {
                            self.error_alert = None;
                        }
                        if ui.button("Copy error").clicked() {
                            ui.ctx().copy_text(message.clone());
                        }
                    });
                    ui.weak("The acquisition was stopped to protect the USBTMC session. Check the instrument and try RUN again.");
                });
        }

        ctx.set_visuals(if self.dark_mode {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        });

        let (plot_bg_color, plot_grid_color, axis_text_color) = if self.dark_mode {
            (
                Color32::from_rgb(24, 27, 32),
                Color32::from_rgb(65, 70, 78),
                Color32::from_rgb(210, 215, 222),
            )
        } else {
            (
                Color32::from_rgb(250, 250, 250),
                Color32::from_rgb(205, 210, 215),
                Color32::from_rgb(75, 82, 90),
            )
        };

        // Receives the viewport image requested by the JPG button.
        let mut screenshot_image = None;
        ctx.input(|input| {
            for event in &input.raw.events {
                if let egui::Event::Screenshot { image, .. } = event {
                    screenshot_image = Some(image.clone());
                    break;
                }
            }
        });
        if let Some(image) = screenshot_image {
            if let Some(path) = self.screenshot_path_pending.take() {
                match save_viewport_jpg(&image, &path) {
                    Ok(path) => {
                        self.screenshot_status = format!(
                            "JPG saved: {}",
                            path.file_name()
                                .and_then(|name| name.to_str())
                                .unwrap_or("screenshot.jpg")
                        );
                    }
                    Err(error) => {
                        self.screenshot_status = format!("Error saving JPG: {error}");
                    }
                }
                self.screenshot_status_until =
                    Some(std::time::Instant::now() + std::time::Duration::from_secs(15));
            }
        }

        // SINGLE requests exactly one new acquisition in this update.
        let mut single_requested = false;

        egui::TopBottomPanel::top("toolbar")
            .exact_height(54.0)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.heading(format!("{}  v{}", PROGRAM_NAME, PROGRAM_VERSION));
                    ui.separator();

                    let tek_setup_pending = self.tek_mode && self.tek_setup_rx.is_some();
                    if ui
                        .add_enabled(!tek_setup_pending, egui::Button::new("RUN"))
                        .clicked()
                    {
                        self.capture_loaded = false;
                        self.started_at = Instant::now();
                        if self.tek_mode {
                            self.start_tek_worker(true);
                        } else {
                            self.run_state = RunState::Running;
                        }
                    }
                    if ui.button("STOP").clicked() {
                        self.run_state = RunState::Stopped;
                        if let Some(flag) = &self.tek_continue {
                            flag.store(false, Ordering::Relaxed);
                        }
                        self.acquisition_status = if self.tek_acquiring {
                            "Stopping after current USB transfer...".into()
                        } else {
                            "Acquisition stopped".into()
                        };
                    }
                    if ui
                        .add_enabled(!tek_setup_pending, egui::Button::new("SINGLE"))
                        .clicked()
                    {
                        self.capture_loaded = false;
                        self.started_at = Instant::now();
                        if self.tek_mode {
                            self.start_tek_worker(false);
                        } else {
                            self.run_state = RunState::Single;
                            single_requested = true;
                        }
                    }
                    ui.separator();
                    ui.label("SOURCE:");
                    ui.weak(if self.tek_mode {
                        "TEKTRONIX TBS1062"
                    } else {
                        "SIGNAL GENERATOR"
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(if self.dark_mode {
                                "LIGHT ☀"
                            } else {
                                "DARK ☾"
                            })
                            .clicked()
                        {
                            self.dark_mode = !self.dark_mode;
                        }
                        ui.separator();
                        ui.colored_label(CH2_COLOR, "CH2: BLUE");
                        ui.separator();
                        ui.colored_label(CH1_COLOR, "CH1: YELLOW");
                        ui.separator();
                        let status = match self.run_state {
                            RunState::Running => ("RUNNING", Color32::from_rgb(0, 125, 55)),
                            RunState::Stopped => ("STOPPED", Color32::from_rgb(190, 35, 35)),
                            RunState::Single => ("SINGLE", Color32::from_rgb(190, 125, 0)),
                        };
                        ui.colored_label(status.1, status.0);
                    });
                });
            });

        egui::SidePanel::right("controls")
            .resizable(true)
            .default_width(285.0)
            .width_range(260.0..=340.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading("ACQUISITION SOURCE");
                ui.separator();
                let mut selected_source = if self.tek_mode { 0_u8 } else { 1_u8 };
                let source_changed = ui.radio_value(&mut selected_source, 0, "Use Tektronix TBS1062").changed()
                    | ui.radio_value(&mut selected_source, 1, "Simulation").changed();
                if source_changed {
                    self.capture_loaded = false;
                    let use_tek = selected_source == 0;
                    if use_tek != self.tek_mode {
                        self.tek_mode = use_tek;
                        if use_tek {
                            self.ch1_enabled = true;
                            self.ch2_enabled = true;
                            self.tek_both_channels = true;
                            if self.tek_acquiring {
                                self.tek_autostart_pending = true;
                                if let Some(flag) = &self.tek_continue { flag.store(false, Ordering::Relaxed); }
                                self.acquisition_status = "Waiting for the previous USB acquisition to stop...".into();
                            } else {
                                self.tek_autostart_pending = false;
                                self.start_tek_worker(true);
                            }
                        } else {
                            self.tek_autostart_pending = false;
                            if let Some(flag) = &self.tek_continue { flag.store(false, Ordering::Relaxed); }
                            self.run_state = RunState::Running;
                            self.acquisition_status = "Simulation selected".into();
                        }
                    }
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.show_auto_measurements, false, "CHANNELS");
                    ui.selectable_value(&mut self.show_auto_measurements, true, "MEASUREMENTS");
                });
                ui.separator();

                if self.show_auto_measurements {
                    ui.heading("AUTOMATIC MEASUREMENTS");
                    ui.weak("Calculated from the currently displayed acquisition.");
                    ui.add_space(6.0);
                    let ch1 = measure_waveform_full(&self.ch1_samples, self.ch1_sample_rate_hz);
                    let ch2 = measure_waveform_full(&self.ch2_samples, self.ch2_sample_rate_hz);
                    ui.columns(2, |columns| {
                        draw_channel_measurements(&mut columns[0], "CH1", CH1_COLOR, ch1);
                        draw_channel_measurements(&mut columns[1], "CH2", CH2_COLOR, ch2);
                    });
                } else {
                ui.add_space(4.0);
                ui.heading("CHANNELS");
                ui.separator();

                const VERTICAL_SCALE_OPTIONS: &[f32] = &[
                    0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5,
                    1.0, 2.0, 5.0,
                ];
                let probe_options = [1.0_f32, 10.0, 100.0];

                // Compact single-column layout for each channel.
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.ch1_enabled, "");
                    ui.colored_label(CH1_COLOR, "CH1");
                });
                ui.horizontal(|ui| {
                    if self.tek_mode {
                        let mut index = VERTICAL_SCALE_OPTIONS.iter().position(|v| (*v - self.ch1_volts_div).abs() < 0.000001).unwrap_or(7);
                        egui::ComboBox::from_id_salt("tek_ch1_scale")
                            .selected_text(format!("{}/div", format_voltage_div(self.ch1_volts_div)))
                            .show_ui(ui, |ui| {
                                for (i, value) in VERTICAL_SCALE_OPTIONS.iter().enumerate() {
                                    ui.selectable_value(&mut index, i, format!("{}/div", format_voltage_div(*value)));
                                }
                            });
                        if (VERTICAL_SCALE_OPTIONS[index] - self.ch1_volts_div).abs() > 0.000001 {
                            self.ch1_volts_div = VERTICAL_SCALE_OPTIONS[index];
                            if let Some(control) = &self.tek_control_tx {
                                if control.send(TekControlCommand::ChannelScale(acquisition::tek_scope::Channel::Ch1, self.ch1_volts_div as f64)).is_ok() {
                                    self.acquisition_status = "Sending CH1 VOLTS/DIV to TBS1062; waiting for readback...".into();
                                } else { self.acquisition_status = "CH1 VOLTS/DIV command queue is unavailable.".into(); }
                            } else { self.acquisition_status = "TBS1062 control session is unavailable; press RUN.".into(); }
                        }
                    } else {
                        ui.add(egui::Slider::new(&mut self.ch1_volts_div, 0.1..=10.0).logarithmic(true).text("V/div"));
                    }
                });
                ui.horizontal(|ui| {
                    if self.tek_mode {
                        let mut position = if self.ch1_volts_div > 0.0 { self.ch1_offset_v / self.ch1_volts_div } else { 0.0 };
                        if ui.add(egui::Slider::new(&mut position, -4.0..=4.0).text("Position (div)")).changed() {
                            if let Some(control) = &self.tek_control_tx {
                                if control.send(TekControlCommand::ChannelPosition(acquisition::tek_scope::Channel::Ch1, position as f64)).is_ok() {
                                    self.acquisition_status = "CH1 POSITION sent; waiting for TBS1062 readback...".into();
                                } else { self.acquisition_status = "CH1 POSITION command queue is unavailable.".into(); }
                            } else { self.acquisition_status = "TBS1062 control session is unavailable; press RUN.".into(); }
                        }
                    } else {
                        ui.add(egui::Slider::new(&mut self.ch1_offset_v, -10.0..=10.0).text("Position (V)"));
                    }
                });
                if self.tek_mode {
                    ui.horizontal(|ui| {
                        let options = ["AC", "DC", "GND"];
                        let mut coupling = self.ch1_coupling.clone();
                        egui::ComboBox::from_id_salt("tek_ch1_coupling")
                            .selected_text(format!("Coupling: {coupling}"))
                            .show_ui(ui, |ui| { for value in options { ui.selectable_value(&mut coupling, value.to_string(), value); } });
                        if coupling != self.ch1_coupling {
                            if let Some(control) = &self.tek_control_tx {
                                if control.send(TekControlCommand::ChannelCoupling(acquisition::tek_scope::Channel::Ch1, coupling.clone())).is_ok() {
                                    self.ch1_coupling = coupling;
                                    self.acquisition_status = "Sending CH1 COUPLING to TBS1062; waiting for readback...".into();
                                } else { self.acquisition_status = "CH1 COUPLING command queue is unavailable.".into(); }
                            } else { self.acquisition_status = "TBS1062 control session is unavailable; press RUN.".into(); }
                        }
                    });
                    ui.horizontal(|ui| {
                        let mut index = probe_options.iter().position(|v| (*v - self.ch1_probe_factor).abs() < 0.01).unwrap_or(0);
                        egui::ComboBox::from_id_salt("ch1_probe_attenuation")
                            .selected_text(format!("Probe: {:.0}X", self.ch1_probe_factor))
                            .show_ui(ui, |ui| {
                                for (i, value) in probe_options.iter().enumerate() { ui.selectable_value(&mut index, i, format!("{value:.0}X")); }
                            });
                        let probe = probe_options[index];
                        if (probe - self.ch1_probe_factor).abs() > 0.01 {
                            self.ch1_probe_factor = probe;
                            if let Some(control) = &self.tek_control_tx {
                                if control.send(TekControlCommand::ChannelProbe(acquisition::tek_scope::Channel::Ch1, probe as f64)).is_ok() {
                                    self.acquisition_status = "Sending CH1 probe attenuation to TBS1062; waiting for readback...".into();
                                } else { self.acquisition_status = "CH1 PROBE command queue is unavailable.".into(); }
                            } else { self.acquisition_status = "TBS1062 control session is unavailable; press RUN.".into(); }
                        }
                    });
                    ui.horizontal(|ui| {
                        let mut invert = self.ch1_invert;
                        if ui.checkbox(&mut invert, "INVERT").changed() {
                            if let Some(control) = &self.tek_control_tx {
                                if control.send(TekControlCommand::ChannelInvert(acquisition::tek_scope::Channel::Ch1, invert)).is_ok() {
                                    self.ch1_invert = invert;
                                    self.acquisition_status = "Sending CH1 INVERT to TBS1062; waiting for readback...".into();
                                } else { self.acquisition_status = "CH1 INVERT command queue is unavailable.".into(); }
                            } else { self.acquisition_status = "TBS1062 control session is unavailable; press RUN.".into(); }
                        }
                        let mut bw = self.ch1_bandwidth_limit;
                        if ui.checkbox(&mut bw, "BW 20 MHz").changed() {
                            if let Some(control) = &self.tek_control_tx {
                                if control.send(TekControlCommand::ChannelBandwidthLimit(acquisition::tek_scope::Channel::Ch1, bw)).is_ok() {
                                    self.ch1_bandwidth_limit = bw;
                                    self.acquisition_status = "Sending CH1 20 MHz bandwidth limit to TBS1062; waiting for readback...".into();
                                } else { self.acquisition_status = "CH1 BANDWIDTH command queue is unavailable.".into(); }
                            } else { self.acquisition_status = "TBS1062 control session is unavailable; press RUN.".into(); }
                        }
                    });
                }

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.ch2_enabled, "");
                    ui.colored_label(CH2_COLOR, "CH2");
                });
                ui.horizontal(|ui| {
                    if self.tek_mode {
                        let mut index = VERTICAL_SCALE_OPTIONS.iter().position(|v| (*v - self.ch2_volts_div).abs() < 0.000001).unwrap_or(7);
                        egui::ComboBox::from_id_salt("tek_ch2_scale")
                            .selected_text(format!("{}/div", format_voltage_div(self.ch2_volts_div)))
                            .show_ui(ui, |ui| {
                                for (i, value) in VERTICAL_SCALE_OPTIONS.iter().enumerate() {
                                    ui.selectable_value(&mut index, i, format!("{}/div", format_voltage_div(*value)));
                                }
                            });
                        if (VERTICAL_SCALE_OPTIONS[index] - self.ch2_volts_div).abs() > 0.000001 {
                            self.ch2_volts_div = VERTICAL_SCALE_OPTIONS[index];
                            if let Some(control) = &self.tek_control_tx {
                                if control.send(TekControlCommand::ChannelScale(acquisition::tek_scope::Channel::Ch2, self.ch2_volts_div as f64)).is_ok() {
                                    self.acquisition_status = "Sending CH2 VOLTS/DIV to TBS1062; waiting for readback...".into();
                                } else { self.acquisition_status = "CH2 VOLTS/DIV command queue is unavailable.".into(); }
                            } else { self.acquisition_status = "TBS1062 control session is unavailable; press RUN.".into(); }
                        }
                    } else {
                        ui.add(egui::Slider::new(&mut self.ch2_volts_div, 0.1..=10.0).logarithmic(true).text("V/div"));
                    }
                });
                ui.horizontal(|ui| {
                    if self.tek_mode {
                        let mut position = if self.ch2_volts_div > 0.0 { self.ch2_offset_v / self.ch2_volts_div } else { 0.0 };
                        if ui.add(egui::Slider::new(&mut position, -4.0..=4.0).text("Position (div)")).changed() {
                            if let Some(control) = &self.tek_control_tx {
                                if control.send(TekControlCommand::ChannelPosition(acquisition::tek_scope::Channel::Ch2, position as f64)).is_ok() {
                                    self.acquisition_status = "CH2 POSITION sent; waiting for TBS1062 readback...".into();
                                } else { self.acquisition_status = "CH2 POSITION command queue is unavailable.".into(); }
                            } else { self.acquisition_status = "TBS1062 control session is unavailable; press RUN.".into(); }
                        }
                    } else {
                        ui.add(egui::Slider::new(&mut self.ch2_offset_v, -10.0..=10.0).text("Position (V)"));
                    }
                });
                if self.tek_mode {
                    ui.horizontal(|ui| {
                        let options = ["AC", "DC", "GND"];
                        let mut coupling = self.ch2_coupling.clone();
                        egui::ComboBox::from_id_salt("tek_ch2_coupling")
                            .selected_text(format!("Coupling: {coupling}"))
                            .show_ui(ui, |ui| { for value in options { ui.selectable_value(&mut coupling, value.to_string(), value); } });
                        if coupling != self.ch2_coupling {
                            if let Some(control) = &self.tek_control_tx {
                                if control.send(TekControlCommand::ChannelCoupling(acquisition::tek_scope::Channel::Ch2, coupling.clone())).is_ok() {
                                    self.ch2_coupling = coupling;
                                    self.acquisition_status = "Sending CH2 COUPLING to TBS1062; waiting for readback...".into();
                                } else { self.acquisition_status = "CH2 COUPLING command queue is unavailable.".into(); }
                            } else { self.acquisition_status = "TBS1062 control session is unavailable; press RUN.".into(); }
                        }
                    });
                    ui.horizontal(|ui| {
                        let mut index = probe_options.iter().position(|v| (*v - self.ch2_probe_factor).abs() < 0.01).unwrap_or(0);
                        egui::ComboBox::from_id_salt("ch2_probe_attenuation")
                            .selected_text(format!("Probe: {:.0}X", self.ch2_probe_factor))
                            .show_ui(ui, |ui| {
                                for (i, value) in probe_options.iter().enumerate() { ui.selectable_value(&mut index, i, format!("{value:.0}X")); }
                            });
                        let probe = probe_options[index];
                        if (probe - self.ch2_probe_factor).abs() > 0.01 {
                            self.ch2_probe_factor = probe;
                            if let Some(control) = &self.tek_control_tx {
                                if control.send(TekControlCommand::ChannelProbe(acquisition::tek_scope::Channel::Ch2, probe as f64)).is_ok() {
                                    self.acquisition_status = "Sending CH2 probe attenuation to TBS1062; waiting for readback...".into();
                                } else { self.acquisition_status = "CH2 PROBE command queue is unavailable.".into(); }
                            } else { self.acquisition_status = "TBS1062 control session is unavailable; press RUN.".into(); }
                        }
                    });
                    ui.horizontal(|ui| {
                        let mut invert = self.ch2_invert;
                        if ui.checkbox(&mut invert, "INVERT").changed() {
                            if let Some(control) = &self.tek_control_tx {
                                if control.send(TekControlCommand::ChannelInvert(acquisition::tek_scope::Channel::Ch2, invert)).is_ok() {
                                    self.ch2_invert = invert;
                                    self.acquisition_status = "Sending CH2 INVERT to TBS1062; waiting for readback...".into();
                                } else { self.acquisition_status = "CH2 INVERT command queue is unavailable.".into(); }
                            } else { self.acquisition_status = "TBS1062 control session is unavailable; press RUN.".into(); }
                        }
                        let mut bw = self.ch2_bandwidth_limit;
                        if ui.checkbox(&mut bw, "BW 20 MHz").changed() {
                            if let Some(control) = &self.tek_control_tx {
                                if control.send(TekControlCommand::ChannelBandwidthLimit(acquisition::tek_scope::Channel::Ch2, bw)).is_ok() {
                                    self.ch2_bandwidth_limit = bw;
                                    self.acquisition_status = "Sending CH2 20 MHz bandwidth limit to TBS1062; waiting for readback...".into();
                                } else { self.acquisition_status = "CH2 BANDWIDTH command queue is unavailable.".into(); }
                            } else { self.acquisition_status = "TBS1062 control session is unavailable; press RUN.".into(); }
                        }
                    });
                }

                if !self.tek_mode {
                    ui.add_space(16.0);
                    ui.heading("SIMULATION");
                    ui.separator();
                    ui.colored_label(CH1_COLOR, "CH1");
                    ui.add(egui::Slider::new(&mut self.ch1_amplitude_v, 0.1..=8.0).text("Amplitude (V)"));
                    ui.add(egui::Slider::new(&mut self.ch1_frequency_hz, 10.0..=10_000.0).logarithmic(true).text("Frequency (Hz)"));
                    ui.add_space(8.0);
                    ui.colored_label(CH2_COLOR, "CH2");
                    ui.add(egui::Slider::new(&mut self.ch2_amplitude_v, 0.1..=8.0).text("Amplitude (V)"));
                    ui.add(egui::Slider::new(&mut self.ch2_frequency_hz, 10.0..=10_000.0).logarithmic(true).text("Frequency (Hz)"));
                }

                ui.add_space(16.0);
                ui.heading("TIMEBASE");
                ui.separator();
                const TIMEBASE_OPTIONS_S: &[f32] = &[
                    5e-9, 10e-9, 25e-9, 50e-9, 100e-9, 250e-9, 500e-9,
                    1e-6, 2.5e-6, 5e-6, 10e-6, 25e-6, 50e-6, 100e-6, 250e-6, 500e-6,
                    1e-3, 2.5e-3, 5e-3, 10e-3, 25e-3, 50e-3, 100e-3, 250e-3, 500e-3,
                    1.0, 2.5, 5.0, 10.0, 25.0, 50.0,
                ];
                if self.capture_loaded {
                    // A loaded CSV owns its horizontal scale. Do not snap it
                    // to the nearest hardware/simulator preset.
                    ui.label(format!("{} /div", format_timebase(self.timebase_ms_div / 1000.0)));
                    ui.weak("Loaded capture: original file TIMEBASE");
                } else if self.tek_mode {
                    let mut selected = TIMEBASE_OPTIONS_S.iter().enumerate()
                        .min_by(|(_, a), (_, b)| (*a - self.timebase_ms_div / 1000.0).abs()
                            .total_cmp(&(*b - self.timebase_ms_div / 1000.0).abs()))
                        .map(|(i, _)| i).unwrap_or(16);
                    let previous = selected;
                    egui::ComboBox::from_id_salt("tek_timebase")
                        .selected_text(format!("{} /div", format_timebase(TIMEBASE_OPTIONS_S[selected])))
                        .show_ui(ui, |ui| {
                            for (index, seconds) in TIMEBASE_OPTIONS_S.iter().enumerate() {
                                ui.selectable_value(&mut selected, index, format!("{} /div", format_timebase(*seconds)));
                            }
                        });
                    if selected != previous {
                        let requested = TIMEBASE_OPTIONS_S[selected] as f64;
                        match &self.tek_control_tx {
                            Some(control) => {
                                if control.send(TekControlCommand::Timebase(requested)).is_ok() {
                                    self.acquisition_status = format!("Setting TBS1062 TIMEBASE to {} /div...", format_timebase(requested as f32));
                                } else {
                                    self.acquisition_status = "TIMEBASE command queue is unavailable; press RUN to reconnect.".into();
                                }
                            }
                            None => {
                                self.acquisition_status = "TBS1062 is stopped. Press RUN before changing the physical TIMEBASE.".into();
                            }
                        }
                    }
                    ui.weak("Changes the TBS1062 front-panel timebase via USBTMC/SCPI.");
                } else {
                    let mut selected = TIMEBASE_OPTIONS_S.iter().enumerate()
                        .min_by(|(_, a), (_, b)| (*a - self.timebase_ms_div / 1000.0).abs()
                            .total_cmp(&(*b - self.timebase_ms_div / 1000.0).abs()))
                        .map(|(i, _)| i).unwrap_or(16);
                    egui::ComboBox::from_id_salt("simulation_timebase")
                        .selected_text(format!("{} /div", format_timebase(TIMEBASE_OPTIONS_S[selected])))
                        .show_ui(ui, |ui| {
                            for (index, seconds) in TIMEBASE_OPTIONS_S.iter().enumerate() {
                                ui.selectable_value(&mut selected, index, format!("{} /div", format_timebase(*seconds)));
                            }
                        });
                    self.timebase_ms_div = TIMEBASE_OPTIONS_S[selected] * 1000.0;
                }

                ui.add_space(16.0);
                ui.heading("TRIGGER");
                ui.separator();

                let previous_trigger_source = self.trigger_source;
                let previous_trigger_mode = self.trigger_mode;
                let previous_trigger_slope = self.trigger_slope;
                ui.label("Source");
                egui::ComboBox::from_id_salt("trigger_source")
                    .selected_text(match self.trigger_source {
                        TriggerSource::Ch1 => "CH1",
                        TriggerSource::Ch2 => "CH2",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.trigger_source, TriggerSource::Ch1, "CH1");
                        ui.selectable_value(&mut self.trigger_source, TriggerSource::Ch2, "CH2");
                    });

                ui.label("Mode");
                egui::ComboBox::from_id_salt("trigger_mode")
                    .selected_text(match self.trigger_mode {
                        TriggerMode::Auto => "AUTO",
                        TriggerMode::Normal => "NORMAL",
                        TriggerMode::Manual => "MANUAL",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.trigger_mode, TriggerMode::Auto, "AUTO");
                        ui.selectable_value(&mut self.trigger_mode, TriggerMode::Normal, "NORMAL");
                        ui.selectable_value(&mut self.trigger_mode, TriggerMode::Manual, "MANUAL");
                    });

                ui.label("Slope");
                egui::ComboBox::from_id_salt("trigger_slope")
                    .selected_text(match self.trigger_slope {
                        TriggerSlope::Rising => "Rising edge",
                        TriggerSlope::Falling => "Falling edge",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.trigger_slope, TriggerSlope::Rising, "Rising edge");
                        ui.selectable_value(&mut self.trigger_slope, TriggerSlope::Falling, "Falling edge");
                    });

                let previous_trigger_level = self.trigger_level_v;
                let trigger_level_response = ui.add(
                    egui::Slider::new(&mut self.trigger_level_v, -8.0..=8.0)
                        .text("Level (V)"),
                );

                // Debounce all trigger controls together: wait 300 ms after the
                // most recent change, then send one consolidated configuration.
                let trigger_controls_changed =
                    self.trigger_source != previous_trigger_source
                    || self.trigger_mode != previous_trigger_mode
                    || self.trigger_slope != previous_trigger_slope
                    || (self.trigger_level_v - previous_trigger_level).abs() > 1.0e-6;
                if self.tek_mode && trigger_controls_changed {
                    self.trigger_update_deadline =
                        Some(Instant::now() + Duration::from_millis(300));
                }
                if trigger_level_response.dragged() || trigger_level_response.changed() {
                    self.trigger_level_line_until =
                        Instant::now() + Duration::from_millis(700);
                }
                if self.tek_mode
                    && self.trigger_update_deadline
                        .map(|deadline| Instant::now() >= deadline)
                        .unwrap_or(false)
                {
                    if let Some(tx) = &self.tek_control_tx {
                        let source = match self.trigger_source {
                            TriggerSource::Ch1 => acquisition::tek_scope::TriggerSource::Ch1,
                            TriggerSource::Ch2 => acquisition::tek_scope::TriggerSource::Ch2,
                        };
                        let slope = match self.trigger_slope {
                            TriggerSlope::Rising => acquisition::tek_scope::TriggerSlope::Rising,
                            TriggerSlope::Falling => acquisition::tek_scope::TriggerSlope::Falling,
                        };
                        let mode = match self.trigger_mode {
                            TriggerMode::Auto => acquisition::tek_scope::TriggerMode::Auto,
                            TriggerMode::Normal | TriggerMode::Manual => acquisition::tek_scope::TriggerMode::Normal,
                        };
                        if tx.send(TekControlCommand::TriggerSettings {
                            source, slope, mode, level_v: self.trigger_level_v as f64,
                        }).is_ok() {
                            self.acquisition_status = "Updating trigger settings; acquisition paused briefly...".into();
                        } else {
                            self.acquisition_status = "Trigger settings queue is unavailable.".into();
                        }
                    }
                    self.trigger_update_deadline = None;
                }

                if ui.button("FORCE TRIGGER").clicked() {
                    if self.tek_mode {
                        if let Some(tx) = &self.tek_control_tx {
                            let _ = tx.send(TekControlCommand::ForceTrigger);
                        }
                    } else {
                        self.run_state = RunState::Single;
                        self.started_at = Instant::now();
                        single_requested = true;
                    }
                }

                ui.add_space(16.0);
                ui.heading("MEASUREMENTS");
                ui.separator();
                ui.separator();
                ui.checkbox(
                    &mut self.time_cursors_enabled,
                    "Time measurements (A/B)",
                );
                if self.time_cursors_enabled {
                    ui.horizontal(|ui| {
                        ui.colored_label(Color32::from_rgb(170, 90, 230), "A");
                        ui.label(format!(
                            "tA = {:+.6} ms",
                            (self.cursor_a_s - self.record_duration_s * 0.5) * 1000.0
                        ));
                    });
                    ui.horizontal(|ui| {
                        ui.colored_label(Color32::from_rgb(80, 220, 140), "B");
                        ui.label(format!(
                            "tB = {:+.6} ms",
                            (self.cursor_b_s - self.record_duration_s * 0.5) * 1000.0
                        ));
                    });
                    let delta_t_s = (self.cursor_b_s - self.cursor_a_s).abs();
                    ui.label(format!("ΔT = {:.6} ms", delta_t_s * 1000.0));
                    if delta_t_s > 0.0 {
                        ui.label(format!("1/ΔT = {:.3} Hz", 1.0 / delta_t_s));
                    } else {
                        ui.label("1/ΔT = --");
                    }
                    ui.weak("Drag bars A and B on the plot.");
                }

                ui.add_space(10.0);
                ui.checkbox(
                    &mut self.amplitude_cursors_enabled,
                    "Amplitude measurements (C/D)",
                );
                if self.amplitude_cursors_enabled {
                    ui.horizontal(|ui| {
                        ui.label("Channel:");
                        egui::ComboBox::from_id_salt("amplitude_cursor_channel")
                            .selected_text(if self.amplitude_cursor_ch2 { "CH2" } else { "CH1" })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.amplitude_cursor_ch2, false, "CH1");
                                ui.selectable_value(&mut self.amplitude_cursor_ch2, true, "CH2");
                            });
                    });
                    let (volts_div, offset_v) = if self.amplitude_cursor_ch2 {
                        (self.ch2_volts_div, self.ch2_offset_v)
                    } else {
                        (self.ch1_volts_div, self.ch1_offset_v)
                    };
                    ui.horizontal(|ui| {
                        ui.colored_label(Color32::from_rgb(180, 143, 150), "C");
                        ui.label(format!("V_C = {:+.3} V", self.cursor_c_v));
                    });
                    ui.horizontal(|ui| {
                        ui.colored_label(Color32::from_rgb(185, 215, 72), "D");
                        ui.label(format!("V_D = {:+.3} V", self.cursor_d_v));
                    });
                    ui.label(format!("ΔV = {:.3} V", (self.cursor_d_v - self.cursor_c_v).abs()));
                    ui.weak(format!("Selected scale: {:.3} V/div", volts_div));
                    ui.weak(format!("Channel position: {:+.3} V", offset_v));
                    ui.weak("Drag bars C and D vertically.");
                }

                }
                ui.add_space(12.0);
                ui.heading("CAPTURE FILE");
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("SAVE CAPTURE").clicked() {
                        match save_capture_csv(self) {
                            Ok(path) => self.capture_file_status = format!("Saved: {}", path.file_name().and_then(|name| name.to_str()).unwrap_or("capture.csv")),
                            Err(error) => self.capture_file_status = format!("Save error: {error}"),
                        }
                    }
                    if ui.button("LOAD CAPTURE").clicked() {
                        match load_capture_csv() {
                            Ok(Some(capture)) => {
                                self.ch1_samples = capture.ch1;
                                self.ch2_samples = capture.ch2;
                                self.ch1_enabled = !self.ch1_samples.is_empty();
                                self.ch2_enabled = !self.ch2_samples.is_empty();
                                self.ch1_sample_rate_hz = capture.ch1_rate_hz;
                                self.ch2_sample_rate_hz = capture.ch2_rate_hz;
                                self.record_duration_s = capture.duration_s;
                                self.timebase_ms_div = capture.timebase_s_div * 1000.0;
                                self.ch1_volts_div = capture.ch1_volts_div;
                                self.ch2_volts_div = capture.ch2_volts_div;
                                self.ch1_probe_factor = capture.ch1_probe_factor;
                                self.ch2_probe_factor = capture.ch2_probe_factor;
                                self.ch1_offset_v = capture.ch1_offset_v;
                                self.ch2_offset_v = capture.ch2_offset_v;
                                self.view_center_s = self.record_duration_s * 0.5;
                                self.run_state = RunState::Stopped;
                                self.capture_loaded = true;
                                self.acquisition_time = Local::now();
                                self.capture_file_status = format!("Loaded: {}", capture.file_name);
                                self.acquisition_status = "Loaded CSV capture - acquisition held".into();
                                if let Some(flag) = &self.tek_continue { flag.store(false, Ordering::Relaxed); }
                            }
                            Ok(None) => {}
                            Err(error) => self.capture_file_status = format!("Load error: {error}"),
                        }
                    }
                });
                if !self.capture_file_status.is_empty() { ui.weak(&self.capture_file_status); }

                ui.add_space(12.0);
                ui.heading("SCREENSHOT");
                ui.separator();
                if self.screenshot_status_until.is_some_and(|until| std::time::Instant::now() >= until) {
                    self.screenshot_status.clear();
                    self.screenshot_status_until = None;
                }
                if !self.screenshot_status.is_empty() {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                }
                });
            });

        egui::TopBottomPanel::bottom("status")
            .exact_height(112.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("MEASUREMENTS");
                    ui.separator();
                    if self.tek_mode {
                        let (ch1_freq, ch1_vpp) =
                            measure_waveform(&self.ch1_samples, self.ch1_sample_rate_hz);
                        let (ch2_freq, ch2_vpp) =
                            measure_waveform(&self.ch2_samples, self.ch2_sample_rate_hz);
                        metric(
                            ui,
                            "CH1 FREQ",
                            ch1_freq
                                .map(|v| format!("{:.3} kHz", v / 1000.0))
                                .unwrap_or_else(|| "--".into()),
                        );
                        metric(
                            ui,
                            "CH1 Vpp",
                            ch1_vpp
                                .map(|v| format!("{:.3} V", v))
                                .unwrap_or_else(|| "--".into()),
                        );
                        metric(
                            ui,
                            "CH2 FREQ",
                            ch2_freq
                                .map(|v| format!("{:.3} kHz", v / 1000.0))
                                .unwrap_or_else(|| "--".into()),
                        );
                        metric(
                            ui,
                            "CH2 Vpp",
                            ch2_vpp
                                .map(|v| format!("{:.3} V", v))
                                .unwrap_or_else(|| "--".into()),
                        );
                    } else {
                        let ch1_vpp = 2.0 * self.ch1_amplitude_v;
                        let ch2_vpp = 2.0 * self.ch2_amplitude_v;
                        metric(
                            ui,
                            "CH1 FREQ",
                            format!("{:.3} kHz", self.ch1_frequency_hz / 1000.0),
                        );
                        metric(ui, "CH1 Vpp", format!("{:.2} V", ch1_vpp));
                        metric(
                            ui,
                            "CH2 FREQ",
                            format!("{:.3} kHz", self.ch2_frequency_hz / 1000.0),
                        );
                        metric(ui, "CH2 Vpp", format!("{:.2} V", ch2_vpp));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(
                            self.acquisition_time
                                .format("%d/%m/%Y  %H:%M:%S")
                                .to_string(),
                        );
                        ui.weak("ACQUISITION:");
                    });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    let (status_text, status_color) = match self.run_state {
                        RunState::Running => ("RUNNING", Color32::from_rgb(0, 125, 55)),
                        RunState::Stopped => (
                            "STOPPED - HOLDING LAST ACQUISITION",
                            Color32::from_rgb(190, 35, 35),
                        ),
                        RunState::Single => ("SINGLE ACQUISITION", Color32::from_rgb(190, 125, 0)),
                    };
                    ui.colored_label(status_color, status_text);
                    ui.separator();
                    ui.weak(if self.tek_mode {
                        "ACQUISITION: TBS1062"
                    } else {
                        "ACQUISITION: SIMULATED"
                    });
                    ui.separator();
                    let (timebase_value, timebase_unit) = if self.timebase_ms_div >= 1000.0 {
                        (self.timebase_ms_div / 1000.0, "s/div")
                    } else if self.timebase_ms_div >= 1.0 {
                        (self.timebase_ms_div, "ms/div")
                    } else {
                        (self.timebase_ms_div * 1000.0, "us/div")
                    };
                    ui.weak(format!("TIMEBASE: {:.3} {}", timebase_value, timebase_unit));
                    ui.separator();
                    if !self.tek_mode {
                        ui.weak("SIM: 200 kS/s, 1 s record/channel");
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("SAVE SCREENSHOT").clicked() {
                            let default_name =
                                format!("Rust_scope_{}.jpg", Local::now().format("%Y%m%d_%H%M%S"));
                            if let Some(path) = rfd::FileDialog::new()
                                .set_file_name(&default_name)
                                .add_filter("JPEG image", &["jpg", "jpeg"])
                                .save_file()
                            {
                                self.screenshot_path_pending = Some(path);
                                self.screenshot_status = "Capturing screenshot...".to_owned();
                                self.screenshot_status_until = Some(
                                    std::time::Instant::now() + std::time::Duration::from_secs(15),
                                );
                                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                                    Default::default(),
                                ));
                            }
                        }
                        if !self.screenshot_status.is_empty() {
                            ui.weak(&self.screenshot_status);
                        }
                    });
                });
                ui.label(&self.acquisition_status);
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(plot_bg_color).inner_margin(egui::Margin::same(10)))
            .show(ctx, |ui| {
                let available = ui.available_size();
                let (response, painter) = ui.allocate_painter(available, Sense::click_and_drag());

                // Reserve space for axis labels: 56 px on the left/right
                // and 25 px below the graticule for the horizontal scale.
                let plot_rect = Rect::from_min_max(
                    response.rect.min + egui::vec2(56.0, 8.0),
                    response.rect.max - egui::vec2(56.0, 82.0),
                );

                // Makes A/B and C/D easier to select: the hit area is larger
                // than the line width, and the pointer indicates the drag direction.
                if let Some(pointer) = response.hover_pos() {
                    if self.time_cursors_enabled {
                        let hover_span = (self.timebase_ms_div * 0.001 * 10.0)
                            .clamp(0.000_001, self.record_duration_s);
                        let hover_start = (self.view_center_s - hover_span * 0.5)
                            .clamp(0.0, (self.record_duration_s - hover_span).max(0.0));
                        let hover_x_a = plot_rect.left()
                            + ((self.cursor_a_s - hover_start) / hover_span) * plot_rect.width();
                        let hover_x_b = plot_rect.left()
                            + ((self.cursor_b_s - hover_start) / hover_span) * plot_rect.width();
                        if pointer.y >= plot_rect.top()
                            && pointer.y <= plot_rect.bottom()
                            && ((pointer.x - hover_x_a).abs() <= 18.0
                                || (pointer.x - hover_x_b).abs() <= 18.0)
                        {
                            ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                        }
                    }
                    if self.amplitude_cursors_enabled
                        && pointer.x >= plot_rect.left()
                        && pointer.x <= plot_rect.right()
                    {
                        let (volts_div, channel_position_v) = if self.amplitude_cursor_ch2 {
                            (self.ch2_volts_div, self.ch2_offset_v)
                        } else {
                            (self.ch1_volts_div, self.ch1_offset_v)
                        };
                        // Use the same channel POSITION reference as the rendered C/D lines.
                            let offset_v = channel_position_v;
                        let ppv = (plot_rect.height() / 8.0) / volts_div.max(0.001);
                        let y_c = plot_rect.center().y
                            - (self.cursor_c_v + offset_v) * ppv;
                        let y_d = plot_rect.center().y
                            - (self.cursor_d_v + offset_v) * ppv;
                        if (pointer.y - y_c).abs() <= 18.0
                            || (pointer.y - y_d).abs() <= 18.0
                        {
                            ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
                        }
                    }
                }

                // Time cursors A/B take priority over channel dragging.
                if response.drag_started() {
                    self.drag_cursor = None;
                    if self.time_cursors_enabled {
                    if let Some(pointer) = response.interact_pointer_pos() {
                        let time_span = (self.timebase_ms_div * 0.001 * 10.0)
                            .clamp(0.000_001, self.record_duration_s);
                        let time_start = (self.view_center_s - time_span * 0.5)
                            .clamp(0.0, (self.record_duration_s - time_span).max(0.0));
                        let x_a = plot_rect.left()
                            + ((self.cursor_a_s - time_start) / time_span) * plot_rect.width();
                        let x_b = plot_rect.left()
                            + ((self.cursor_b_s - time_start) / time_span) * plot_rect.width();

                        let da = (pointer.x - x_a).abs();
                        let db = (pointer.x - x_b).abs();
                        if da <= 18.0 && da <= db && pointer.y >= plot_rect.top()
                            && pointer.y <= plot_rect.bottom()
                        {
                            self.drag_cursor = Some(1);
                        } else if db <= 18.0 && pointer.y >= plot_rect.top()
                            && pointer.y <= plot_rect.bottom()
                        {
                            self.drag_cursor = Some(2);
                        }
                    }
                    }
                    // C/D cursors: horizontal lines for measuring voltage on the selected channel.
                    if self.drag_cursor.is_none() && self.amplitude_cursors_enabled {
                        if let Some(pointer) = response.interact_pointer_pos() {
                            let (volts_div, channel_position_v) = if self.amplitude_cursor_ch2 {
                                (self.ch2_volts_div, self.ch2_offset_v)
                            } else {
                                (self.ch1_volts_div, self.ch1_offset_v)
                            };
                            // Use the same channel POSITION reference as the rendered C/D lines.
                            let offset_v = channel_position_v;
                            let ppv = (plot_rect.height() / 8.0) / volts_div.max(0.001);
                            let y_c = plot_rect.center().y - (self.cursor_c_v + offset_v) * ppv;
                            let y_d = plot_rect.center().y - (self.cursor_d_v + offset_v) * ppv;
                            let dc = (pointer.y - y_c).abs();
                            let dd = (pointer.y - y_d).abs();
                            if pointer.x >= plot_rect.left()
                                && pointer.x <= plot_rect.right()
                                && dc <= 18.0
                                && dc <= dd
                            {
                                self.drag_cursor = Some(3);
                            } else if pointer.x >= plot_rect.left()
                                && pointer.x <= plot_rect.right()
                                && dd <= 18.0
                            {
                                self.drag_cursor = Some(4);
                            }
                        }
                    }
                    self.drag_channel = if self.drag_cursor.is_none() && !self.tek_mode {
                        if let Some(pointer) = response.interact_pointer_pos() {
                            nearest_channel(
                            pointer,
                            plot_rect,
                            &self.ch1_samples,
                            &self.ch2_samples,
                            self.ch1_enabled,
                            self.ch2_enabled,
                            self.ch1_sample_rate_hz,
                            self.ch1_volts_div,
                            self.ch2_volts_div,
                            self.ch1_offset_v,
                            self.ch2_offset_v,
                            self.view_center_s,
                            (self.timebase_ms_div * 0.001 * 10.0)
                                .clamp(0.000_001, self.record_duration_s),
                            )
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                }

                if response.dragged() {
                    if let Some(pointer) = response.interact_pointer_pos() {
                        let time_span = (self.timebase_ms_div * 0.001 * 10.0)
                            .clamp(0.000_001, self.record_duration_s);
                        let time_start = (self.view_center_s - time_span * 0.5)
                            .clamp(0.0, (self.record_duration_s - time_span).max(0.0));
                        let time_at_pointer = time_start
                            + ((pointer.x - plot_rect.left()) / plot_rect.width())
                                .clamp(0.0, 1.0) * time_span;
                        match self.drag_cursor {
                            Some(1) => self.cursor_a_s = time_at_pointer,
                            Some(2) => self.cursor_b_s = time_at_pointer,
                            _ => {}
                        }

                        if matches!(self.drag_cursor, Some(3) | Some(4)) {
                            let (volts_div, channel_position_v) = if self.amplitude_cursor_ch2 {
                                (self.ch2_volts_div, self.ch2_offset_v)
                            } else {
                                (self.ch1_volts_div, self.ch1_offset_v)
                            };
                            // Use the same channel POSITION reference as the rendered C/D lines.
                            let offset_v = channel_position_v;
                            let pixels_per_volt =
                                (plot_rect.height() / 8.0) / volts_div.max(0.001);
                            let cursor_voltage =
                                (plot_rect.center().y - pointer.y) / pixels_per_volt - offset_v;
                            match self.drag_cursor {
                                Some(3) => self.cursor_c_v = cursor_voltage.clamp(-20.0, 20.0),
                                Some(4) => self.cursor_d_v = cursor_voltage.clamp(-20.0, 20.0),
                                _ => {}
                            }
                        }
                    }

                    let delta_y = ctx.input(|input| input.pointer.delta().y);
                    let pixels_per_div = plot_rect.height() / 8.0;
                    if self.drag_cursor.is_none() {
                    match self.drag_channel {
                        Some(1) => {
                            let pixels_per_volt =
                                pixels_per_div / self.ch1_volts_div.max(0.001);
                            self.ch1_offset_v -= delta_y / pixels_per_volt;
                            self.ch1_offset_v = self.ch1_offset_v.clamp(-10.0, 10.0);
                        }
                        Some(2) => {
                            let pixels_per_volt =
                                pixels_per_div / self.ch2_volts_div.max(0.001);
                            self.ch2_offset_v -= delta_y / pixels_per_volt;
                            self.ch2_offset_v = self.ch2_offset_v.clamp(-10.0, 10.0);
                        }
                        _ => {}
                    }
                    }
                }

                if response.drag_stopped() {
                    self.drag_channel = None;
                    self.drag_cursor = None;
                }

                // Visible time window in the plot (10 horizontal divisions).
                let record_duration_s = self.record_duration_s;
                let visible_span_s =
                    (self.timebase_ms_div * 0.001 * 10.0).clamp(0.000_001, record_duration_s);

                // The mouse wheel changes the TIMEBASE even when acquisition is frozen.
                if response.hovered() && !self.tek_mode {
                    let wheel_delta = ctx.input(|input| input.raw_scroll_delta.y);
                    if wheel_delta.abs() > 0.0 {
                        let factor = 1.15_f32.powf(-wheel_delta / 40.0);
                        self.timebase_ms_div =
                            (self.timebase_ms_div * factor).clamp(0.01, 100.0);
                    }
                }

                // Horizontal dragging pans across the complete record:
                // dragging right shows earlier times;
                // dragging left shows later times.
                if response.dragged()
                    && self.drag_cursor.is_none()
                    && self.drag_channel.is_none()
                    && plot_rect.width() > 1.0
                {
                    let delta_x = ctx.input(|input| input.pointer.delta().x);
                    self.view_center_s -=
                        (delta_x / plot_rect.width()) * visible_span_s;
                }

                // Clamp the window so it never extends beyond the beginning/end
                // of the acquired record.
                let visible_span_s =
                    (self.timebase_ms_div * 0.001 * 10.0).clamp(0.000_001, record_duration_s);
                let half_span_s = visible_span_s * 0.5;
                self.view_center_s = self
                    .view_center_s
                    .clamp(half_span_s, record_duration_s - half_span_s);
                let view_start_s = self.view_center_s - half_span_s;

                draw_graticule(&painter, plot_rect, plot_bg_color, plot_grid_color);

                // Vertical cursors A and B appear only when time measurement is enabled.
                if self.time_cursors_enabled {
                let cursor_span = visible_span_s;
                let cursor_start = view_start_s;
                for (cursor_time, cursor_color, cursor_name) in [
                    (self.cursor_a_s, Color32::from_rgb(170, 90, 230), "A"),
                    (self.cursor_b_s, Color32::from_rgb(80, 220, 140), "B"),
                ] {
                    if cursor_time >= cursor_start
                        && cursor_time <= cursor_start + cursor_span
                    {
                        let fraction = (cursor_time - cursor_start) / cursor_span;
                        let x = plot_rect.left() + fraction * plot_rect.width();
                        painter.line_segment(
                            [
                                Pos2::new(x, plot_rect.top()),
                                Pos2::new(x, plot_rect.bottom()),
                            ],
                            Stroke::new(1.5_f32, cursor_color),
                        );
                        painter.rect_filled(
                            Rect::from_min_size(
                                Pos2::new(x - 9.0, plot_rect.top() + 3.0),
                                egui::vec2(18.0, 17.0),
                            ),
                            2.0,
                            cursor_color,
                        );
                        painter.text(
                            Pos2::new(x, plot_rect.top() + 11.5),
                            egui::Align2::CENTER_CENTER,
                            cursor_name,
                            egui::FontId::monospace(11.0),
                            Color32::BLACK,
                        );
                    }
                }
                }

                // Horizontal cursors C and D for amplitude measurement.
                // Values are referenced to the selected channel (CH1 or CH2).
                if self.amplitude_cursors_enabled {
                    let (volts_div, offset_v) = if self.amplitude_cursor_ch2 {
                        (self.ch2_volts_div, self.ch2_offset_v)
                    } else {
                        (self.ch1_volts_div, self.ch1_offset_v)
                    };
                    let pixels_per_volt =
                        (plot_rect.height() / 8.0) / volts_div.max(0.001);
                    for (cursor_voltage, cursor_color, cursor_name) in [
                        (self.cursor_c_v, Color32::from_rgb(180, 143, 150), "C"),                       
                        (self.cursor_d_v, Color32::from_rgb(185, 215, 72), "D"),
                    ] {
                        let y = plot_rect.center().y
                            - (cursor_voltage + offset_v) * pixels_per_volt;
                        if y >= plot_rect.top() && y <= plot_rect.bottom() {
                            painter.line_segment(
                                [
                                    Pos2::new(plot_rect.left(), y),
                                    Pos2::new(plot_rect.right(), y),
                                ],
                                Stroke::new(1.5_f32, cursor_color),
                            );
                            painter.rect_filled(
                                Rect::from_min_size(
                                    Pos2::new(plot_rect.left() + 3.0, y - 8.5),
                                    egui::vec2(18.0, 17.0),
                                ),
                                2.0,
                                cursor_color,
                            );
                            painter.text(
                                Pos2::new(plot_rect.left() + 12.0, y),
                                egui::Align2::CENTER_CENTER,
                                cursor_name,
                                egui::FontId::monospace(11.0),
                                Color32::BLACK,
                            );
                        }
                    }
                }

                // Horizontal trigger-level line, referenced to the selected channel.
                let (trigger_volts_div, trigger_offset) = match self.trigger_source {
                    TriggerSource::Ch1 => (self.ch1_volts_div, self.ch1_offset_v),
                    TriggerSource::Ch2 => (self.ch2_volts_div, self.ch2_offset_v),
                };
                // Trigger level is expressed relative to the selected channel's
                // zero reference. Include that channel's POSITION when mapping volts to screen Y.
                let trigger_y = plot_rect.center().y
                    - (self.trigger_level_v + trigger_offset)
                        * (plot_rect.height() / 8.0)
                        / trigger_volts_div.max(0.001);

                // Tektronix-style trigger markers: CH1 on the left, CH2 on the right.
                // Both triangles point inward toward the waveform area.
                if self.tek_mode
                    && trigger_y >= plot_rect.top()
                    && trigger_y <= plot_rect.bottom()
                {
                    let marker_color = match self.trigger_source {
                        TriggerSource::Ch1 => Color32::from_rgb(255, 230, 0),
                        TriggerSource::Ch2 => Color32::from_rgb(0, 210, 255),
                    };
                    let marker_points = match self.trigger_source {
                        TriggerSource::Ch1 => vec![
                            Pos2::new(plot_rect.left() + 1.0, trigger_y),
                            Pos2::new(plot_rect.left() - 13.0, trigger_y - 8.0),
                            Pos2::new(plot_rect.left() - 13.0, trigger_y + 8.0),
                        ],
                        TriggerSource::Ch2 => vec![
                            Pos2::new(plot_rect.right() - 1.0, trigger_y),
                            Pos2::new(plot_rect.right() + 13.0, trigger_y - 8.0),
                            Pos2::new(plot_rect.right() + 13.0, trigger_y + 8.0),
                        ],
                    };
                    painter.add(egui::Shape::convex_polygon(
                        marker_points,
                        marker_color,
                        Stroke::new(1.0_f32, marker_color),
                    ));
                }

                if Instant::now() < self.trigger_level_line_until
                    && trigger_y >= plot_rect.top()
                    && trigger_y <= plot_rect.bottom()
                {
                    painter.line_segment(
                        [
                            Pos2::new(plot_rect.left(), trigger_y),
                            Pos2::new(plot_rect.right(), trigger_y),
                        ],
                        Stroke::new(1.0_f32, Color32::from_rgb(255, 120, 80)),
                    );
                    painter.text(
                        Pos2::new(plot_rect.left() + 5.0, trigger_y - 14.0),
                        egui::Align2::LEFT_CENTER,
                        "TRIG",
                        egui::FontId::monospace(10.0),
                        Color32::from_rgb(255, 140, 100),
                    );
                }

                // Triggering is applied to the simulated acquisition:
                // - AUTO: updates continuously; if the level is not reached,
                //   it performs a free-running acquisition (not synchronized).
                // - NORMAL: updates only when a valid crossing is possible.
                // - MANUAL: acquires only when FORCE TRIGGER is pressed.
                // SINGLE acquires once and freezes the waveform.
                // Keep simulation phase calculations bounded. Using the total
                // elapsed runtime in f32 loses fractional precision over time,
                // which makes both sampled waveforms visibly jitter/serrate.
                let elapsed = self.started_at.elapsed().as_secs_f64();
                let trigger_is_ch1 = self.trigger_source == TriggerSource::Ch1;
                let source_enabled = if trigger_is_ch1 {
                    self.ch1_enabled
                } else {
                    self.ch2_enabled
                };
                let source_amplitude = if trigger_is_ch1 {
                    self.ch1_amplitude_v
                } else {
                    self.ch2_amplitude_v
                };
                let source_frequency = if trigger_is_ch1 {
                    self.ch1_frequency_hz
                } else {
                    self.ch2_frequency_hz
                };
                let source_elapsed_s = phase_time_within_period(elapsed, source_frequency);
                let ch1_elapsed_s = phase_time_within_period(elapsed, self.ch1_frequency_hz);
                let ch2_elapsed_s = phase_time_within_period(elapsed, self.ch2_frequency_hz);
                let rising = self.trigger_slope == TriggerSlope::Rising;
                let aligned_phase = if source_enabled {
                    trigger_aligned_phase(
                        source_amplitude,
                        source_frequency,
                        self.trigger_level_v,
                        rising,
                        source_elapsed_s,
                    )
                } else {
                    None
                };

                let force_capture = single_requested;
                let should_capture = !self.tek_mode && match self.run_state {
                    RunState::Running => match self.trigger_mode {
                        TriggerMode::Auto => true,
                        TriggerMode::Normal => aligned_phase.is_some(),
                        TriggerMode::Manual => false,
                    },
                    RunState::Stopped | RunState::Single => force_capture,
                };

                if should_capture {
                    self.acquisition_time = Local::now();

                    // In synchronized acquisition, the selected crossing is placed
                    // at the center of the graticule. Both channels share the same
                    // time reference, as on a two-channel oscilloscope.
                    let use_trigger = aligned_phase.is_some();
                    let ch1_phase = if use_trigger && trigger_is_ch1 {
                        aligned_phase.unwrap()
                    } else {
                        self.ch1_phase
                    };
                    let ch2_phase = if use_trigger && !trigger_is_ch1 {
                        aligned_phase.unwrap()
                    } else {
                        self.ch2_phase
                    };

                    // For FORCE TRIGGER, if the selected level cannot be
                    // reached, acquisition is forced without synchronization.
                    self.ch1_sample_rate_hz = SIM_SAMPLE_RATE_HZ;
                    self.ch2_sample_rate_hz = SIM_SAMPLE_RATE_HZ;
                    self.record_duration_s = CAPTURE_DURATION_S;
                    self.ch1_samples = capture_wave(
                        CAPTURE_SAMPLES,
                        SIM_SAMPLE_RATE_HZ,
                        self.ch1_amplitude_v,
                        self.ch1_frequency_hz,
                        ch1_phase,
                        ch1_elapsed_s,
                    );
                    self.ch2_samples = capture_wave(
                        CAPTURE_SAMPLES,
                        SIM_SAMPLE_RATE_HZ,
                        self.ch2_amplitude_v,
                        self.ch2_frequency_hz,
                        ch2_phase,
                        ch2_elapsed_s,
                    );
                    self.view_center_s = self.record_duration_s * 0.5;

                    if force_capture {
                        self.run_state = RunState::Single;
                    }
                }

                // Always draw the most recently acquired data, including in STOP and SINGLE.
                if self.ch1_enabled {
                    draw_captured_wave(
                        &painter, plot_rect, CH1_COLOR,
                        self.ch1_volts_div,
                        self.ch1_offset_v,
                        &self.ch1_samples,
                        self.ch1_sample_rate_hz,
                        view_start_s,
                        visible_span_s,
                    );
                }
                if self.ch2_enabled {
                    draw_captured_wave(
                        &painter, plot_rect, CH2_COLOR,
                        self.ch2_volts_div,
                        self.ch2_offset_v,
                        &self.ch2_samples,
                        self.ch2_sample_rate_hz,
                        view_start_s,
                        visible_span_s,
                    );
                }

                draw_axis_labels(
                    &painter,
                    plot_rect,
                    self.ch1_volts_div,
                    self.ch2_volts_div,
                    self.ch1_offset_v,
                    self.ch2_offset_v,
                    self.ch1_enabled,
                    self.ch2_enabled,
                    view_start_s,
                    visible_span_s,
                    self.record_duration_s,
                    axis_text_color,
                );

                // Printed setup strip is part of the viewport image and therefore
                // appears in every saved JPG. Values are those used for this capture.
                if self.tek_mode {
                    let strip_top = plot_rect.bottom() + 30.0;
                    let strip_rect = Rect::from_min_max(
                        Pos2::new(response.rect.left() + 8.0, strip_top),
                        Pos2::new(response.rect.right() - 8.0, response.rect.bottom() - 5.0),
                    );
                    painter.rect_filled(
                        strip_rect, 3.0,
                        if self.dark_mode { Color32::from_rgb(38, 42, 49) } else { Color32::from_rgb(232, 235, 239) },
                    );
                    let timebase = if self.timebase_ms_div >= 1000.0 {
                        format!("{:.4} s/div", self.timebase_ms_div / 1000.0)
                    } else if self.timebase_ms_div >= 1.0 {
                        format!("{:.4} ms/div", self.timebase_ms_div)
                    } else {
                        format!("{:.3} us/div", self.timebase_ms_div * 1000.0)
                    };
                    let line1 = format!(
                        "TEKTRONIX TBS1062   |   TIMEBASE: {}   |   CH1: {:.4} V/div  PROBE: {:.0}X  POS: {:+.3} div   |   CH2: {:.4} V/div  PROBE: {:.0}X  POS: {:+.3} div",
                        timebase, self.ch1_volts_div, self.ch1_probe_factor,
                        if self.ch1_volts_div > 0.0 { self.ch1_offset_v / self.ch1_volts_div } else { 0.0 },
                        self.ch2_volts_div, self.ch2_probe_factor,
                        if self.ch2_volts_div > 0.0 { self.ch2_offset_v / self.ch2_volts_div } else { 0.0 },
                    );
                    let line2 = format!(
                        "POINTS: CH1 {}  CH2 {}   |   SAMPLE RATE: CH1 {:.3} MS/s  CH2 {:.3} MS/s   |   ACQUIRED: {}",
                        self.ch1_samples.len(), self.ch2_samples.len(),
                        self.ch1_sample_rate_hz / 1_000_000.0,
                        self.ch2_sample_rate_hz / 1_000_000.0,
                        self.acquisition_time.format("%d/%m/%Y %H:%M:%S"),
                    );
                    let text_color = if self.dark_mode { Color32::from_rgb(225, 229, 235) } else { Color32::from_rgb(45, 50, 57) };
                    painter.text(
                        Pos2::new(strip_rect.left() + 9.0, strip_rect.top() + 13.0),
                        egui::Align2::LEFT_CENTER, line1,
                        egui::FontId::monospace(11.0), text_color,
                    );
                    painter.text(
                        Pos2::new(strip_rect.left() + 9.0, strip_rect.top() + 34.0),
                        egui::Align2::LEFT_CENTER, line2,
                        egui::FontId::monospace(10.0), text_color,
                    );
                }
            });

        if self.run_state == RunState::Running || self.tek_acquiring {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }
}

// Saves the complete oscilloscope window as a JPEG in the directory
// specified by the user.
fn format_voltage_div(value: f32) -> String {
    if value < 1.0 {
        format!("{:.0} mV", value * 1000.0)
    } else {
        format!("{value:.0} V")
    }
}

fn format_timebase(seconds: f32) -> String {
    if seconds < 1.0e-6 {
        format!("{:.0} ns", seconds * 1.0e9)
    } else if seconds < 1.0e-3 {
        let us = seconds * 1.0e6;
        if (us.fract()).abs() < 0.001 {
            format!("{:.0} us", us)
        } else {
            format!("{:.1} us", us)
        }
    } else if seconds < 1.0 {
        let ms = seconds * 1.0e3;
        if (ms.fract()).abs() < 0.001 {
            format!("{:.0} ms", ms)
        } else {
            format!("{:.1} ms", ms)
        }
    } else {
        if (seconds.fract()).abs() < 0.001 {
            format!("{:.0} s", seconds)
        } else {
            format!("{:.1} s", seconds)
        }
    }
}

fn save_viewport_jpg(
    image: &egui::ColorImage,
    path: &std::path::Path,
) -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let width = image.size[0] as u32;
    let height = image.size[1] as u32;

    let mut rgb_pixels = Vec::with_capacity((width * height * 3) as usize);
    for pixel in &image.pixels {
        rgb_pixels.push(pixel.r());
        rgb_pixels.push(pixel.g());
        rgb_pixels.push(pixel.b());
    }

    let rgb_image: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_raw(width, height, rgb_pixels)
        .ok_or("Could not convert captured image")?;

    rgb_image.save_with_format(path, image::ImageFormat::Jpeg)?;
    Ok(path.to_path_buf())
}

#[derive(Clone, Copy, Default)]
struct WaveformMeasurements {
    frequency_hz: Option<f32>,
    vpp: Option<f32>,
    vmax_v: Option<f32>,
    vmin_v: Option<f32>,
    mean_v: Option<f32>,
    rms_v: Option<f32>,
    period_s: Option<f32>,
    duty_percent: Option<f32>,
    rise_time_s: Option<f32>,
    fall_time_s: Option<f32>,
}

fn measure_waveform_full(samples: &[f32], sample_rate_hz: f32) -> WaveformMeasurements {
    if samples.len() < 2
        || !sample_rate_hz.is_finite()
        || sample_rate_hz <= 0.0
        || samples.iter().any(|v| !v.is_finite())
    {
        return WaveformMeasurements::default();
    }

    let min_v = samples.iter().copied().fold(f32::INFINITY, f32::min);
    let max_v = samples.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let vpp = max_v - min_v;
    let mean = samples.iter().sum::<f32>() / samples.len() as f32;
    let rms = (samples.iter().map(|v| v * v).sum::<f32>() / samples.len() as f32).sqrt();
    if vpp <= f32::EPSILON {
        return WaveformMeasurements {
            vmax_v: Some(max_v),
            vmin_v: Some(min_v),
            mean_v: Some(mean),
            rms_v: Some(rms),
            vpp: Some(vpp),
            ..Default::default()
        };
    }

    let midpoint = min_v + vpp * 0.5;
    let low_10 = min_v + vpp * 0.1;
    let high_90 = min_v + vpp * 0.9;
    let mut rising_mid = Vec::new();
    let mut falling_mid = Vec::new();
    let mut rising_10 = Vec::new();
    let mut rising_90 = Vec::new();
    let mut falling_90 = Vec::new();
    let mut falling_10 = Vec::new();

    for i in 1..samples.len() {
        let a = samples[i - 1];
        let b = samples[i];
        let crossing = |level: f32| {
            let fraction = ((level - a) / (b - a)).clamp(0.0, 1.0);
            (i as f32 - 1.0 + fraction) / sample_rate_hz
        };
        if a <= midpoint && b > midpoint {
            rising_mid.push(crossing(midpoint));
        }
        if a >= midpoint && b < midpoint {
            falling_mid.push(crossing(midpoint));
        }
        if a <= low_10 && b > low_10 {
            rising_10.push(crossing(low_10));
        }
        if a <= high_90 && b > high_90 {
            rising_90.push(crossing(high_90));
        }
        if a >= high_90 && b < high_90 {
            falling_90.push(crossing(high_90));
        }
        if a >= low_10 && b < low_10 {
            falling_10.push(crossing(low_10));
        }
    }

    let periods: Vec<f32> = rising_mid
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|p| *p > 0.0)
        .collect();
    let period = if periods.is_empty() {
        None
    } else {
        Some(periods.iter().sum::<f32>() / periods.len() as f32)
    };

    // Measure high time between each rising and following falling midpoint crossing.
    let mut high_times = Vec::new();
    let mut fall_index = 0;
    for rise_time in &rising_mid {
        while fall_index < falling_mid.len() && falling_mid[fall_index] <= *rise_time {
            fall_index += 1;
        }
        if let Some(fall_time) = falling_mid.get(fall_index) {
            high_times.push(*fall_time - *rise_time);
            fall_index += 1;
        }
    }
    let duty_percent = period.and_then(|p| {
        if high_times.is_empty() {
            None
        } else {
            Some((high_times.iter().sum::<f32>() / high_times.len() as f32) * 100.0 / p)
        }
    });

    let mean_of = |values: &[f32]| -> Option<f32> {
        if values.is_empty() {
            None
        } else {
            Some(values.iter().sum::<f32>() / values.len() as f32)
        }
    };
    let rise_times: Vec<f32> = rising_10
        .iter()
        .zip(rising_90.iter())
        .map(|(a, b)| b - a)
        .filter(|v| *v >= 0.0)
        .collect();
    let fall_times: Vec<f32> = falling_90
        .iter()
        .zip(falling_10.iter())
        .map(|(a, b)| b - a)
        .filter(|v| *v >= 0.0)
        .collect();

    WaveformMeasurements {
        frequency_hz: period.map(|p| 1.0 / p),
        vpp: Some(vpp),
        vmax_v: Some(max_v),
        vmin_v: Some(min_v),
        mean_v: Some(mean),
        rms_v: Some(rms),
        period_s: period,
        duty_percent,
        rise_time_s: mean_of(&rise_times),
        fall_time_s: mean_of(&fall_times),
    }
}

fn draw_channel_measurements(
    ui: &mut egui::Ui,
    name: &str,
    color: Color32,
    m: WaveformMeasurements,
) {
    ui.group(|ui| {
        ui.set_min_width(105.0);
        ui.colored_label(color, name);
        ui.separator();
        let rows = [
            (
                "FREQ",
                m.frequency_hz.map(|v| format!("{:.3} kHz", v / 1000.0)),
            ),
            ("Vpp", m.vpp.map(|v| format!("{v:.3} V"))),
            ("Vmax", m.vmax_v.map(|v| format!("{v:+.3} V"))),
            ("Vmin", m.vmin_v.map(|v| format!("{v:+.3} V"))),
            ("Vmean", m.mean_v.map(|v| format!("{v:+.3} V"))),
            ("Vrms", m.rms_v.map(|v| format!("{v:.3} V"))),
            ("Period", m.period_s.map(format_time_value)),
            ("Duty", m.duty_percent.map(|v| format!("{v:.1} %"))),
            ("Rise", m.rise_time_s.map(format_time_value)),
            ("Fall", m.fall_time_s.map(format_time_value)),
        ];
        for (label, value) in rows {
            ui.horizontal(|ui| {
                ui.weak(label);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(value.unwrap_or_else(|| "--".into()));
                });
            });
        }
    });
}

fn format_time_value(seconds: f32) -> String {
    if seconds >= 1.0 {
        format!("{seconds:.3} s")
    } else if seconds >= 0.001 {
        format!("{:.3} ms", seconds * 1000.0)
    } else {
        format!("{:.3} us", seconds * 1_000_000.0)
    }
}

// Basic measurements calculated from the acquired voltage samples.
// Frequency is estimated from rising crossings of the waveform midpoint.
fn measure_waveform(samples: &[f32], sample_rate_hz: f32) -> (Option<f32>, Option<f32>) {
    if samples.len() < 2 || !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return (None, None);
    }
    let min_v = samples.iter().copied().fold(f32::INFINITY, f32::min);
    let max_v = samples.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    if !min_v.is_finite() || !max_v.is_finite() || max_v < min_v {
        return (None, None);
    }
    let vpp = max_v - min_v;
    if vpp <= f32::EPSILON {
        return (None, Some(vpp));
    }
    let midpoint = (min_v + max_v) * 0.5;
    let mut crossings = Vec::new();
    for i in 1..samples.len() {
        let a = samples[i - 1];
        let b = samples[i];
        if a <= midpoint && b > midpoint {
            let fraction = if (b - a).abs() > f32::EPSILON {
                (midpoint - a) / (b - a)
            } else {
                0.0
            };
            crossings.push((i as f32 - 1.0 + fraction) / sample_rate_hz);
        }
    }
    let frequency = if crossings.len() >= 2 {
        let periods: Vec<f32> = crossings
            .windows(2)
            .map(|w| w[1] - w[0])
            .filter(|p| *p > 0.0)
            .collect();
        if periods.is_empty() {
            None
        } else {
            let mean_period = periods.iter().sum::<f32>() / periods.len() as f32;
            (mean_period > 0.0).then_some(1.0 / mean_period)
        }
    } else {
        None
    };
    (frequency, Some(vpp))
}

fn metric(ui: &mut egui::Ui, name: &str, value: String) {
    ui.vertical(|ui| {
        ui.weak(name);
        ui.heading(value);
    });
    ui.add_space(20.0);
}

fn draw_graticule(painter: &egui::Painter, rect: Rect, background: Color32, grid: Color32) {
    painter.rect_filled(rect, 2.0, background);
    let stroke = Stroke::new(1.0_f32, grid);

    for i in 0..=10 {
        let x = rect.left() + rect.width() * i as f32 / 10.0;
        painter.line_segment(
            [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
            stroke,
        );
    }
    for i in 0..=8 {
        let y = rect.top() + rect.height() * i as f32 / 8.0;
        painter.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            stroke,
        );
    }

    let center = rect.center();
    painter.line_segment(
        [
            Pos2::new(center.x, rect.top()),
            Pos2::new(center.x, rect.bottom()),
        ],
        Stroke::new(1.5_f32, Color32::from_gray(95)),
    );
    painter.line_segment(
        [
            Pos2::new(rect.left(), center.y),
            Pos2::new(rect.right(), center.y),
        ],
        Stroke::new(1.5_f32, Color32::from_gray(95)),
    );
}

// Reduce elapsed runtime to the current signal period before using f32
// sample-time arithmetic. This prevents long-running simulation phase drift.
fn phase_time_within_period(elapsed_s: f64, frequency_hz: f32) -> f32 {
    if !elapsed_s.is_finite() || !frequency_hz.is_finite() || frequency_hz <= 0.0 {
        return 0.0;
    }
    let period_s = 1.0 / frequency_hz as f64;
    elapsed_s.rem_euclid(period_s) as f32
}

// Calculates the phase required for the trigger-source signal to cross
// the selected level exactly at the horizontal center of the screen.
fn trigger_aligned_phase(
    amplitude_v: f32,
    frequency_hz: f32,
    trigger_level_v: f32,
    rising: bool,
    elapsed_s: f32,
) -> Option<f32> {
    if amplitude_v.abs() < 0.000_001 || trigger_level_v.abs() > amplitude_v.abs() {
        return None;
    }

    let ratio = (trigger_level_v / amplitude_v).clamp(-1.0, 1.0);
    let base_angle = ratio.asin();
    let crossing_angle = if rising {
        base_angle
    } else {
        std::f32::consts::PI - base_angle
    };

    let center_time_s = CAPTURE_DURATION_S * 0.5;
    let omega = std::f32::consts::TAU * frequency_hz;
    Some(crossing_angle - omega * (center_time_s + elapsed_s))
}

// Simulates an acquisition and stores all samples in volts.
// The sample rate is fixed; TIMEBASE only selects how much of the
// stored record is displayed on screen.
fn capture_wave(
    sample_count: usize,
    sample_rate_hz: f32,
    amplitude_v: f32,
    frequency_hz: f32,
    phase: f32,
    elapsed_s: f32,
) -> Vec<f32> {
    let mut samples = Vec::with_capacity(sample_count);

    for index in 0..sample_count {
        let t = index as f32 / sample_rate_hz;
        let angle = std::f32::consts::TAU * frequency_hz * (t + elapsed_s) + phase;
        samples.push(amplitude_v * angle.sin());
    }

    samples
}

// Draws only the visible portion of the stored record.
// Per-pixel min/max reduction preserves peaks when many samples
// map to each horizontal pixel.
fn draw_captured_wave(
    painter: &egui::Painter,
    rect: Rect,
    color: Color32,
    volts_div: f32,
    position_v: f32,
    samples: &[f32],
    sample_rate_hz: f32,
    view_start_s: f32,
    visible_time_span_s: f32,
) {
    if samples.is_empty() || sample_rate_hz <= 0.0 {
        return;
    }

    let pixels = rect.width().max(1.0) as usize;
    let record_duration_s = samples.len() as f32 / sample_rate_hz;
    let visible_span = visible_time_span_s.clamp(0.000_001, record_duration_s);
    let view_start_s = view_start_s.clamp(0.0, (record_duration_s - visible_span).max(0.0));
    // WFMPre converts ADC samples to volts; POSITION is a separate
    // display translation. Positive POSITION moves the trace upward.
    let pixels_per_div = rect.height() / 8.0;
    let volts_per_div = volts_div.max(0.001);
    let center_y = rect.center().y;
    let volts_to_screen_y =
        |volts: f32| center_y - ((volts + position_v) / volts_per_div) * pixels_per_div;
    let stroke = Stroke::new(1.5_f32, color);
    let mut previous: Option<Pos2> = None;

    for px in 0..pixels {
        let fraction0 = px as f32 / pixels as f32;
        let fraction1 = (px + 1) as f32 / pixels as f32;
        let t0 = view_start_s + fraction0 * visible_span;
        let t1 = view_start_s + fraction1 * visible_span;

        let mut i0 = (t0 * sample_rate_hz).floor() as usize;
        let mut i1 = (t1 * sample_rate_hz).ceil() as usize;
        i0 = i0.min(samples.len());
        i1 = i1.min(samples.len());

        if i1 <= i0 {
            continue;
        }

        let slice = &samples[i0..i1];
        let min_v = slice.iter().copied().fold(f32::INFINITY, f32::min);
        let max_v = slice.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let representative_v = (min_v + max_v) * 0.5;

        let x = rect.left() + (px as f32 + 0.5) / pixels as f32 * rect.width();
        let y_min = volts_to_screen_y(max_v);
        let y_max = volts_to_screen_y(min_v);
        let current = Pos2::new(x, volts_to_screen_y(representative_v));

        painter.line_segment([Pos2::new(x, y_min), Pos2::new(x, y_max)], stroke);
        if let Some(prev) = previous {
            painter.line_segment([prev, current], stroke);
        }
        previous = Some(current);
    }
}

// Returns the channel whose trace is closest to the cursor at x.
fn nearest_channel(
    pointer: Pos2,
    rect: Rect,
    ch1: &[f32],
    ch2: &[f32],
    ch1_enabled: bool,
    ch2_enabled: bool,
    sample_rate_hz: f32,
    ch1_volts_div: f32,
    ch2_volts_div: f32,
    ch1_offset_v: f32,
    ch2_offset_v: f32,
    view_center_s: f32,
    visible_span_s: f32,
) -> Option<u8> {
    if !rect.contains(pointer) || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return None;
    }

    let visible_span = visible_span_s.clamp(0.000_001, CAPTURE_DURATION_S);
    let start = (view_center_s - visible_span * 0.5)
        .clamp(0.0, (CAPTURE_DURATION_S - visible_span).max(0.0));
    let fraction = ((pointer.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
    let sample_index = ((start + fraction * visible_span) * sample_rate_hz) as usize;
    let center_y = rect.center().y;
    let pixels_per_div = rect.height() / 8.0;

    let distance_for = |samples: &[f32], volts_div: f32, offset_v: f32| -> Option<f32> {
        let sample = *samples.get(sample_index.min(samples.len().saturating_sub(1)))?;
        let y = center_y - (sample + offset_v) * (pixels_per_div / volts_div.max(0.001));
        Some((pointer.y - y).abs())
    };

    let d1 = if ch1_enabled {
        distance_for(ch1, ch1_volts_div, ch1_offset_v)
    } else {
        None
    };
    let d2 = if ch2_enabled {
        distance_for(ch2, ch2_volts_div, ch2_offset_v)
    } else {
        None
    };

    match (d1, d2) {
        (Some(a), Some(b)) if a <= b && a < 40.0 => Some(1),
        (Some(_), Some(b)) if b < 40.0 => Some(2),
        (Some(a), None) if a < 40.0 => Some(1),
        (None, Some(b)) if b < 40.0 => Some(2),
        _ => None,
    }
}

fn draw_axis_labels(
    painter: &egui::Painter,
    rect: Rect,
    ch1_volts_div: f32,
    ch2_volts_div: f32,
    ch1_offset_v: f32,
    ch2_offset_v: f32,
    ch1_enabled: bool,
    ch2_enabled: bool,
    view_start_s: f32,
    visible_time_span_s: f32,
    record_duration_s: f32,
    color: Color32,
) {
    let font = egui::FontId::monospace(11.0);

    // Automatically selects the X-axis unit based on the visible window.
    let (time_scale, time_unit) = if visible_time_span_s >= 1.0 {
        (1.0, "s")
    } else if visible_time_span_s >= 0.001 {
        (1_000.0, "ms")
    } else {
        (1_000_000.0, "us")
    };

    // Horizontal scale: follows the offset within the record.
    // Time zero corresponds to the temporal center of the acquisition.
    let capture_origin_s = record_duration_s * 0.5;
    for i in 0..=10 {
        let fraction = i as f32 / 10.0;
        let x = rect.left() + rect.width() * fraction;
        let time_value =
            (view_start_s + fraction * visible_time_span_s - capture_origin_s) * time_scale;
        painter.text(
            Pos2::new(x, rect.bottom() + 5.0),
            egui::Align2::CENTER_TOP,
            format!("{:+.2} {}", time_value, time_unit),
            font.clone(),
            color,
        );
    }

    // Vertical scale: each channel independently selects V or mV.
    if ch1_enabled {
        let (voltage_scale, voltage_unit) = if ch1_volts_div < 1.0 {
            (1_000.0, "mV")
        } else {
            (1.0, "V")
        };

        for i in 0..=8 {
            let y = rect.top() + rect.height() * i as f32 / 8.0;
            // Axis labels describe the voltage at each screen division.
            // Convert screen division to the channel's actual voltage, accounting for POSITION.
            let volts = (4.0 - i as f32) * ch1_volts_div - ch1_offset_v;
            painter.text(
                Pos2::new(rect.left() - 7.0, y),
                egui::Align2::RIGHT_CENTER,
                format!("{:+.2} {}", volts * voltage_scale, voltage_unit),
                font.clone(),
                CH1_COLOR,
            );
        }
        painter.text(
            Pos2::new(rect.left() - 7.0, rect.top() - 7.0),
            egui::Align2::RIGHT_BOTTOM,
            format!("CH1 ({})", voltage_unit),
            font.clone(),
            CH1_COLOR,
        );
    }

    if ch2_enabled {
        let (voltage_scale, voltage_unit) = if ch2_volts_div < 1.0 {
            (1_000.0, "mV")
        } else {
            (1.0, "V")
        };

        for i in 0..=8 {
            let y = rect.top() + rect.height() * i as f32 / 8.0;
            // CH2 has its own independent zero reference and vertical position.
            let volts = (4.0 - i as f32) * ch2_volts_div - ch2_offset_v;
            painter.text(
                Pos2::new(rect.right() + 7.0, y),
                egui::Align2::LEFT_CENTER,
                format!("{:+.2} {}", volts * voltage_scale, voltage_unit),
                font.clone(),
                CH2_COLOR,
            );
        }
        painter.text(
            Pos2::new(rect.right() + 7.0, rect.top() - 7.0),
            egui::Align2::LEFT_BOTTOM,
            format!("CH2 ({})", voltage_unit),
            font.clone(),
            CH2_COLOR,
        );
    }
}

struct LoadedCapture {
    file_name: String,
    ch1: Vec<f32>,
    ch2: Vec<f32>,
    ch1_rate_hz: f32,
    ch2_rate_hz: f32,
    duration_s: f32,
    timebase_s_div: f32,
    ch1_volts_div: f32,
    ch2_volts_div: f32,
    ch1_probe_factor: f32,
    ch2_probe_factor: f32,
    ch1_offset_v: f32,
    ch2_offset_v: f32,
}

fn save_capture_csv(
    app: &OscilloscopeApp,
) -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    use std::io::Write;
    if app.ch1_samples.is_empty() && app.ch2_samples.is_empty() {
        return Err("There is no waveform capture to save".into());
    }
    // Use one local timestamp for both the filename and CSV metadata.
    // This keeps them identical even if the Save As dialog remains open.
    let saved_at = Local::now();
    let default_name = format!(
        "TBS1062_datalog_data_{}.csv",
        saved_at.format("%Y%m%d_%H%M%S")
    );
    let Some(path) = rfd::FileDialog::new()
        .set_file_name(&default_name)
        .add_filter("CSV waveform", &["csv"])
        .save_file()
    else {
        return Err("Save cancelled".into());
    };
    let count = app.ch1_samples.len().max(app.ch2_samples.len());
    let rate = if !app.ch1_samples.is_empty() {
        app.ch1_sample_rate_hz
    } else {
        app.ch2_sample_rate_hz
    };
    if !rate.is_finite() || rate <= 0.0 {
        return Err("Invalid sample rate".into());
    }
    let dt = 1.0 / rate;
    let timebase = (app.timebase_ms_div / 1000.0).max(1.0e-12);
    let mut file = std::fs::File::create(&path)?;
    let mut metadata = vec![
        "TEKTRONIX".to_string(),
        "Model,TBS1062".to_string(),
        "Model of Origin,TBS1062".to_string(),
        format!("Date Saved,{}", saved_at.format("%d/%m/%Y")),
        format!("Time Saved,{}", saved_at.format("%H:%M:%S")),
        "Data Start Row,34".to_string(),
        "Waveform Type,ANALOG".to_string(),
        "Point Format,Y".to_string(),
        "Horizontal Units,s".to_string(),
        format!("Horizontal Scale,{:.12E}", timebase),
        "Horizontal Delay,0".to_string(),
        format!("Sample Interval,{:.12E}", dt),
        format!("Record Length,{}", count),
        format!("Zero Index,{}", count / 2),
        "Timestamp,timestamp not available".to_string(),
        "Gating,0.0% to 100.0%".to_string(),
        format!("Probe Attenuation CH1,{}X", app.ch1_probe_factor),
        format!("Probe Attenuation CH2,{}X", app.ch2_probe_factor),
        "Vertical Units,Volts".to_string(),
        format!("Vertical Scale CH1,{:.9}", app.ch1_volts_div),
        format!("Vertical Scale CH2,{:.9}", app.ch2_volts_div),
        format!("Vertical Position CH1,{:.9}", app.ch1_offset_v),
        format!("Vertical Position CH2,{:.9}", app.ch2_offset_v),
    ];
    while metadata.len() < 32 {
        metadata.push(String::new());
    }
    for line in metadata {
        writeln!(file, "{line}")?;
    }
    writeln!(file, "TIME,CH1,CH2")?;
    for i in 0..count {
        let t = (i as f64 - count as f64 * 0.5) * dt as f64;
        let a = app
            .ch1_samples
            .get(i)
            .map(|v| format!("{v:.9E}"))
            .unwrap_or_default();
        let b = app
            .ch2_samples
            .get(i)
            .map(|v| format!("{v:.9E}"))
            .unwrap_or_default();
        writeln!(file, "{t:.12E},{a},{b}")?;
    }
    Ok(path)
}

fn load_capture_csv() -> Result<Option<LoadedCapture>, Box<dyn std::error::Error>> {
    let Some(path) = rfd::FileDialog::new()
        .add_filter("CSV waveform", &["csv"])
        .pick_file()
    else {
        return Ok(None);
    };
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("capture.csv")
        .to_owned();
    let content = std::fs::read_to_string(&path)?;
    let mut ch1_col = None;
    let mut ch2_col = None;
    let mut ch1 = Vec::new();
    let mut ch2 = Vec::new();
    let mut times = Vec::new();
    let mut timebase = 0.005_f32;
    let mut vdiv1 = 2.0_f32;
    let mut vdiv2 = 2.0_f32;
    let mut probe1 = 1.0_f32;
    let mut probe2 = 1.0_f32;
    // TekScope exports a single global Probe Attenuation field. Its
    // waveform values are normalized here to the probe-tip voltage.
    // RUST_scope exports per-channel fields and already stores volts, so
    // those files must not be scaled a second time.
    let mut tek_scope_probe_factor: Option<f32> = None;
    let mut offset1 = 0.0_f32;
    let mut offset2 = 0.0_f32;
    let mut in_data = false;

    for line in content.lines() {
        let line = line.trim().trim_start_matches('\u{feff}');
        let upper = line.to_ascii_uppercase();
        let value = line.split(',').nth(1).unwrap_or("").trim();
        if upper.starts_with("HORIZONTAL SCALE,") {
            if let Ok(v) = value.parse() {
                timebase = v;
            }
        } else if upper.starts_with("VERTICAL SCALE CH1,") {
            if let Ok(v) = value.parse() {
                vdiv1 = v;
            }
        } else if upper.starts_with("VERTICAL SCALE CH2,") {
            if let Ok(v) = value.parse() {
                vdiv2 = v;
            }
        } else if upper.starts_with("VERTICAL SCALE,") {
            if let Ok(v) = value.parse() {
                vdiv1 = v;
                vdiv2 = v;
            }
        } else if upper.starts_with("PROBE ATTENUATION CH1,") {
            if let Ok(v) = value.trim_end_matches('X').parse() {
                probe1 = v;
            }
        } else if upper.starts_with("PROBE ATTENUATION CH2,") {
            if let Ok(v) = value
                .trim()
                .trim_matches('"')
                .trim_end_matches('X')
                .parse::<f32>()
            {
                if v.is_finite() && v > 0.0 {
                    probe2 = v;
                }
            }
        } else if upper.starts_with("PROBE ATTENUATION,") {
            // Original TekScope CSV uses the singular global field
            // (for example: Probe Attenuation,10X or 100X).
            if let Ok(v) = value
                .trim()
                .trim_matches('"')
                .trim_end_matches('X')
                .parse::<f32>()
            {
                if v.is_finite() && v > 0.0 {
                    tek_scope_probe_factor = Some(v);
                    probe1 = v;
                    probe2 = v;
                }
            }
        } else if upper.starts_with("VERTICAL POSITION CH1,") {
            if let Ok(v) = value.parse() {
                offset1 = v;
            }
        } else if upper.starts_with("VERTICAL POSITION CH2,") {
            if let Ok(v) = value.parse() {
                offset2 = v;
            }
        }
        let fields: Vec<&str> = line.split(',').map(str::trim).collect();
        if fields
            .first()
            .is_some_and(|v| v.eq_ignore_ascii_case("TIME"))
        {
            ch1_col = fields.iter().position(|v| v.eq_ignore_ascii_case("CH1"));
            ch2_col = fields.iter().position(|v| v.eq_ignore_ascii_case("CH2"));
            in_data = true;
            continue;
        }
        if !in_data {
            continue;
        }
        let Some(t) = fields.first().and_then(|v| v.parse::<f64>().ok()) else {
            continue;
        };
        times.push(t);
        if let Some(col) = ch1_col {
            if let Some(mut v) = fields.get(col).and_then(|v| v.parse::<f32>().ok()) {
                if let Some(factor) = tek_scope_probe_factor {
                    v /= factor;
                }
                ch1.push(v);
            }
        }
        if let Some(col) = ch2_col {
            if let Some(mut v) = fields.get(col).and_then(|v| v.parse::<f32>().ok()) {
                if let Some(factor) = tek_scope_probe_factor {
                    v /= factor;
                }
                ch2.push(v);
            }
        }
    }
    if times.len() < 2 || (ch1.is_empty() && ch2.is_empty()) {
        return Err(
            "CSV waveform table not found. Expected a TIME column and CH1 and/or CH2.".into(),
        );
    }
    let dt = (times[1] - times[0]).abs();
    if !dt.is_finite() || dt <= 0.0 {
        return Err("Invalid sample interval in CSV".into());
    }
    let rate = (1.0 / dt) as f32;
    let count = ch1.len().max(ch2.len());
    Ok(Some(LoadedCapture {
        file_name,
        ch1,
        ch2,
        ch1_rate_hz: rate,
        ch2_rate_hz: rate,
        duration_s: count as f32 / rate,
        timebase_s_div: timebase,
        ch1_volts_div: vdiv1,
        ch2_volts_div: vdiv2,
        ch1_probe_factor: probe1,
        ch2_probe_factor: probe2,
        ch1_offset_v: offset1,
        ch2_offset_v: offset2,
    }))
}

#[cfg(test)]
mod automatic_measurement_tests {
    use super::*;

    fn square_wave(
        sample_rate: f32,
        frequency: f32,
        amplitude: f32,
        duty: f32,
        count: usize,
    ) -> Vec<f32> {
        (0..count)
            .map(|i| {
                let phase = (i as f32 / sample_rate * frequency).fract();
                if phase < duty { amplitude } else { -amplitude }
            })
            .collect()
    }

    #[test]
    fn measures_square_wave_frequency_rms_and_duty() {
        let rate = 100_000.0;
        let samples = square_wave(rate, 1_000.0, 2.0, 0.25, 20_000);
        let m = measure_waveform_full(&samples, rate);
        assert!((m.frequency_hz.unwrap() - 1_000.0).abs() < 2.0);
        assert!((m.rms_v.unwrap() - 2.0).abs() < 0.02);
        assert!((m.duty_percent.unwrap() - 25.0).abs() < 1.0);
        assert!((m.vpp.unwrap() - 4.0).abs() < 0.001);
    }

    #[test]
    fn measures_sine_wave_against_theoretical_values() {
        let rate = 100_000.0;
        let frequency = 1_000.0;
        let amplitude = 2.0;
        let samples: Vec<f32> = (0..20_000)
            .map(|i| {
                let phase = std::f32::consts::TAU * frequency * i as f32 / rate;
                amplitude * phase.sin()
            })
            .collect();

        let m = measure_waveform_full(&samples, rate);
        assert!((m.frequency_hz.unwrap() - frequency).abs() < 1.0);
        assert!((m.vpp.unwrap() - 2.0 * amplitude).abs() < 0.01);
        assert!((m.rms_v.unwrap() - amplitude / 2.0_f32.sqrt()).abs() < 0.01);
        assert!(m.duty_percent.unwrap() > 49.0 && m.duty_percent.unwrap() < 51.0);
    }

    #[test]
    fn measures_triangle_wave_against_theoretical_values() {
        let rate = 100_000.0;
        let frequency = 1_000.0;
        let amplitude = 2.0;
        let samples: Vec<f32> = (0..20_000)
            .map(|i| {
                let phase = (i as f32 * frequency / rate).fract();
                let triangle = if phase < 0.5 {
                    -1.0 + 4.0 * phase
                } else {
                    3.0 - 4.0 * phase
                };
                amplitude * triangle
            })
            .collect();

        let m = measure_waveform_full(&samples, rate);
        assert!((m.frequency_hz.unwrap() - frequency).abs() < 1.0);
        assert!((m.vpp.unwrap() - 2.0 * amplitude).abs() < 0.01);
        assert!((m.rms_v.unwrap() - amplitude / 3.0_f32.sqrt()).abs() < 0.01);
        assert!(m.duty_percent.unwrap() > 49.0 && m.duty_percent.unwrap() < 51.0);
    }

    #[test]
    fn rejects_invalid_samples_and_sample_rate() {
        assert!(
            measure_waveform_full(&[1.0, 2.0], 0.0)
                .frequency_hz
                .is_none()
        );
        assert!(
            measure_waveform_full(&[1.0, f32::NAN], 1_000.0)
                .vpp
                .is_none()
        );
    }
}
