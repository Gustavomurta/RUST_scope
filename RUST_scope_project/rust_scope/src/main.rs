use std::time::{Duration, Instant};

use chrono::{DateTime, Local};
use image::{ImageBuffer, Rgb};

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke};

const CH1_COLOR: Color32 = Color32::from_rgb(210, 150, 0); // yellow, tuned for a light background
const CH2_COLOR: Color32 = Color32::from_rgb(0, 125, 190); // blue/cyan, tuned for a light background

const PROGRAM_NAME: &str = "RUST_Scope";
const PROGRAM_VERSION: &str = "1.1.0";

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

struct OscilloscopeApp {
    run_state: RunState,
    ch1_enabled: bool,
    ch2_enabled: bool,
    ch1_volts_div: f32,
    ch2_volts_div: f32,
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
    screenshot_directory: String,
    ch1_samples: Vec<f32>,
    ch2_samples: Vec<f32>,
    // Center of the displayed time window, in seconds within the record.
    view_center_s: f32,
    show_measurements: bool,
    timebase_ms_div: f32,
    trigger_source: TriggerSource,
    trigger_slope: TriggerSlope,
    trigger_mode: TriggerMode,
    trigger_level_v: f32,
    // Mantém a linha de trigger visível durante o ajuste e por um breve instante
    // após soltar o controle.
    trigger_level_line_until: Instant,
    // Habilita/desabilita especificamente os cursores de medição de tempo.
    // Separado de show_measurements, que controla as leituras do rodapé.
    time_cursors_enabled: bool,
    // Posição temporal dos cursores verticais A e B, em segundos no registro.
    cursor_a_s: f32,
    cursor_b_s: f32,
    // Cursores horizontais C/D para medição de amplitude, em volts.
    amplitude_cursors_enabled: bool,
    amplitude_cursor_ch2: bool,
    cursor_c_v: f32,
    cursor_d_v: f32,
    drag_cursor: Option<u8>,
    dark_mode: bool,
}

impl Default for OscilloscopeApp {
    fn default() -> Self {
        Self {
            run_state: RunState::Running,
            ch1_enabled: true,
            ch2_enabled: true,
            ch1_volts_div: 2.0,
            ch2_volts_div: 2.0,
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
            screenshot_directory: std::env::current_exe()
                .ok()
                .and_then(|path| path.parent().map(|parent| parent.to_path_buf()))
                .or_else(|| std::env::current_dir().ok())
                .unwrap_or_else(|| std::path::PathBuf::from("."))
                .display()
                .to_string(),
            ch1_samples: Vec::new(),
            ch2_samples: Vec::new(),
            view_center_s: CAPTURE_DURATION_S * 0.5,
            show_measurements: true,
            trigger_source: TriggerSource::Ch1,
            trigger_slope: TriggerSlope::Rising,
            trigger_mode: TriggerMode::Auto,
            trigger_level_v: 0.0,
            trigger_level_line_until: Instant::now(),
            time_cursors_enabled: false,
            cursor_a_s: 0.499,
            cursor_b_s: 0.501,
            amplitude_cursors_enabled: false,
            amplitude_cursor_ch2: false,
            cursor_c_v: 1.0,
            cursor_d_v: -1.0,
            drag_cursor: None,
            dark_mode: false,
        }
    }
}

impl eframe::App for OscilloscopeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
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
            match save_viewport_jpg(&image, &self.screenshot_directory) {
                Ok(path) => {
                    self.screenshot_status = format!("JPG saved: {}", path.display());
                }
                Err(error) => {
                    self.screenshot_status = format!("Error saving JPG: {error}");
                }
            }
            self.screenshot_status_until =
                Some(std::time::Instant::now() + std::time::Duration::from_secs(15));
        }

        // SINGLE requests exactly one new acquisition in this update.
        let mut single_requested = false;

        egui::TopBottomPanel::top("toolbar")
            .exact_height(54.0)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.heading(format!("{}  v{}", PROGRAM_NAME, PROGRAM_VERSION));
                    ui.separator();

                    if ui.button("RUN").clicked() {
                        self.run_state = RunState::Running;
                        self.started_at = Instant::now();
                    }
                    if ui.button("STOP").clicked() {
                        self.run_state = RunState::Stopped;
                    }
                    if ui.button("SINGLE").clicked() {
                        self.run_state = RunState::Single;
                        self.started_at = Instant::now();
                        single_requested = true;
                    }
                    ui.separator();
                    ui.label("SOURCE:");
                    ui.weak("SIGNAL GENERATOR (Stage 1)");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(if self.dark_mode { "LIGHT ☀" } else { "DARK ☾" }).clicked() {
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
            .default_width(330.0)
            .width_range(280.0..=460.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading("CHANNELS");
                ui.separator();

                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.ch1_enabled, "");
                    ui.colored_label(CH1_COLOR, "CH1");
                });
                ui.add(egui::Slider::new(&mut self.ch1_volts_div, 0.1..=10.0)
                    .logarithmic(true)
                    .text("V/div"));
                ui.add(egui::Slider::new(&mut self.ch1_offset_v, -10.0..=10.0)
                    .text("Position (V)"));
                ui.add(egui::Slider::new(&mut self.ch1_amplitude_v, 0.1..=8.0)
                    .text("Amplitude (V)"));
                ui.add(egui::Slider::new(&mut self.ch1_frequency_hz, 10.0..=10_000.0)
                    .logarithmic(true)
                    .text("Frequency (Hz)"));

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.ch2_enabled, "");
                    ui.colored_label(CH2_COLOR, "CH2");
                });
                ui.add(egui::Slider::new(&mut self.ch2_volts_div, 0.1..=10.0)
                    .logarithmic(true)
                    .text("V/div"));
                ui.add(egui::Slider::new(&mut self.ch2_offset_v, -10.0..=10.0)
                    .text("Position (V)"));
                ui.add(egui::Slider::new(&mut self.ch2_amplitude_v, 0.1..=8.0)
                    .text("Amplitude (V)"));
                ui.add(egui::Slider::new(&mut self.ch2_frequency_hz, 10.0..=10_000.0)
                    .logarithmic(true)
                    .text("Frequency (Hz)"));

                ui.add_space(16.0);
                ui.heading("TIMEBASE");
                ui.separator();
                ui.add(egui::Slider::new(&mut self.timebase_ms_div, 0.01..=100.0)
                    .logarithmic(true)
                    .text("ms/div"));

                ui.add_space(16.0);
                ui.heading("TRIGGER");
                ui.separator();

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

                let trigger_level_response = ui.add(
                    egui::Slider::new(&mut self.trigger_level_v, -8.0..=8.0)
                        .text("Level (V)"),
                );
                if trigger_level_response.dragged() || trigger_level_response.changed() {
                    // Continua mostrando a linha enquanto o usuário arrasta.
                    // Após soltar, ela desaparece depois de 700 ms.
                    self.trigger_level_line_until =
                        Instant::now() + Duration::from_millis(700);
                }

                if ui.button("FORCE TRIGGER").clicked() {
                    self.run_state = RunState::Single;
                    self.started_at = Instant::now();
                    single_requested = true;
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
                            (self.cursor_a_s - CAPTURE_DURATION_S * 0.5) * 1000.0
                        ));
                    });
                    ui.horizontal(|ui| {
                        ui.colored_label(Color32::from_rgb(80, 220, 140), "B");
                        ui.label(format!(
                            "tB = {:+.6} ms",
                            (self.cursor_b_s - CAPTURE_DURATION_S * 0.5) * 1000.0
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

                ui.add_space(16.0);
                ui.heading("DISPLAY");
                ui.separator();
                ui.checkbox(&mut self.show_measurements, "Show measurements");

                ui.add_space(12.0);
                ui.heading("SCREENSHOT");
                ui.separator();
                ui.label("Destination folder:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.screenshot_directory)
                        .desired_width(f32::INFINITY),
                );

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
                    if self.show_measurements {
                        let ch1_vpp = 2.0 * self.ch1_amplitude_v;
                        let ch2_vpp = 2.0 * self.ch2_amplitude_v;
                        metric(ui, "CH1 FREQ", format!("{:.3} kHz", self.ch1_frequency_hz / 1000.0));
                        metric(ui, "CH1 Vpp", format!("{:.2} V", ch1_vpp));
                        metric(ui, "CH2 FREQ", format!("{:.3} kHz", self.ch2_frequency_hz / 1000.0));
                        metric(ui, "CH2 Vpp", format!("{:.2} V", ch2_vpp));
                    } else {
                        ui.weak("Measurements hidden");
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(
                            self.acquisition_time.format("%d/%m/%Y  %H:%M:%S").to_string()
                        );
                        ui.weak("ACQUISITION:");
                    });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    let (status_text, status_color) = match self.run_state {
                        RunState::Running => ("RUNNING", Color32::from_rgb(0, 125, 55)),
                        RunState::Stopped => ("STOPPED - HOLDING LAST ACQUISITION", Color32::from_rgb(190, 35, 35)),
                        RunState::Single => ("SINGLE ACQUISITION", Color32::from_rgb(190, 125, 0)),
                    };
                    ui.colored_label(status_color, status_text);
                    ui.separator();
                    ui.weak("ACQUISITION: SIMULATED");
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
                    ui.weak("SIM: 200 kS/s, 1 s record/channel");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("SAVE SCREENSHOT").clicked() {
                            self.screenshot_status = "Capturing screenshot...".to_owned();
                            self.screenshot_status_until = Some(
                                std::time::Instant::now() + std::time::Duration::from_secs(15)
                            );
                            ctx.send_viewport_cmd(
                                egui::ViewportCommand::Screenshot(Default::default())
                            );
                        }
                        if !self.screenshot_status.is_empty() {
                            ui.weak(&self.screenshot_status);
                        }
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(plot_bg_color).inner_margin(egui::Margin::same(10)))
            .show(ctx, |ui| {
                let available = ui.available_size();
                let (response, painter) = ui.allocate_painter(available, Sense::click_and_drag());

                // Reserva espaço para os números dos eixos: 56 px à esquerda/direita
                // e 25 px abaixo da grade para a escala horizontal.
                let plot_rect = Rect::from_min_max(
                    response.rect.min + egui::vec2(56.0, 8.0),
                    response.rect.max - egui::vec2(56.0, 25.0),
                );

                // Facilita a seleção de A/B e C/D: a área sensível é maior
                // que a espessura das linhas e o ponteiro indica o sentido do arraste.
                if let Some(pointer) = response.hover_pos() {
                    if self.time_cursors_enabled {
                        let hover_span = (self.timebase_ms_div * 0.001 * 10.0)
                            .clamp(0.000_001, CAPTURE_DURATION_S);
                        let hover_start = (self.view_center_s - hover_span * 0.5)
                            .clamp(0.0, (CAPTURE_DURATION_S - hover_span).max(0.0));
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
                        let (volts_div, offset_v) = if self.amplitude_cursor_ch2 {
                            (self.ch2_volts_div, self.ch2_offset_v)
                        } else {
                            (self.ch1_volts_div, self.ch1_offset_v)
                        };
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

                // Os cursores temporais A/B têm prioridade sobre o arraste dos canais.
                if response.drag_started() {
                    self.drag_cursor = None;
                    if self.time_cursors_enabled {
                    if let Some(pointer) = response.interact_pointer_pos() {
                        let time_span = (self.timebase_ms_div * 0.001 * 10.0)
                            .clamp(0.000_001, CAPTURE_DURATION_S);
                        let time_start = (self.view_center_s - time_span * 0.5)
                            .clamp(0.0, (CAPTURE_DURATION_S - time_span).max(0.0));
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
                    // Cursores C/D: linhas horizontais para medir tensão no canal escolhido.
                    if self.drag_cursor.is_none() && self.amplitude_cursors_enabled {
                        if let Some(pointer) = response.interact_pointer_pos() {
                            let (volts_div, offset_v) = if self.amplitude_cursor_ch2 {
                                (self.ch2_volts_div, self.ch2_offset_v)
                            } else {
                                (self.ch1_volts_div, self.ch1_offset_v)
                            };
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
                    self.drag_channel = if self.drag_cursor.is_none() {
                        if let Some(pointer) = response.interact_pointer_pos() {
                            nearest_channel(
                            pointer,
                            plot_rect,
                            &self.ch1_samples,
                            &self.ch2_samples,
                            self.ch1_enabled,
                            self.ch2_enabled,
                            SIM_SAMPLE_RATE_HZ,
                            self.ch1_volts_div,
                            self.ch2_volts_div,
                            self.ch1_offset_v,
                            self.ch2_offset_v,
                            self.view_center_s,
                            (self.timebase_ms_div * 0.001 * 10.0)
                                .clamp(0.000_001, CAPTURE_DURATION_S),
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
                            .clamp(0.000_001, CAPTURE_DURATION_S);
                        let time_start = (self.view_center_s - time_span * 0.5)
                            .clamp(0.0, (CAPTURE_DURATION_S - time_span).max(0.0));
                        let time_at_pointer = time_start
                            + ((pointer.x - plot_rect.left()) / plot_rect.width())
                                .clamp(0.0, 1.0) * time_span;
                        match self.drag_cursor {
                            Some(1) => self.cursor_a_s = time_at_pointer,
                            Some(2) => self.cursor_b_s = time_at_pointer,
                            _ => {}
                        }

                        if matches!(self.drag_cursor, Some(3) | Some(4)) {
                            let (volts_div, offset_v) = if self.amplitude_cursor_ch2 {
                                (self.ch2_volts_div, self.ch2_offset_v)
                            } else {
                                (self.ch1_volts_div, self.ch1_offset_v)
                            };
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

                // Janela de tempo visível no gráfico (10 divisões horizontais).
                let record_duration_s = CAPTURE_DURATION_S;
                let visible_span_s =
                    (self.timebase_ms_div * 0.001 * 10.0).clamp(0.000_001, record_duration_s);

                // A roda altera o TIMEBASE mesmo com a captura congelada.
                if response.hovered() {
                    let wheel_delta = ctx.input(|input| input.raw_scroll_delta.y);
                    if wheel_delta.abs() > 0.0 {
                        let factor = 1.15_f32.powf(-wheel_delta / 40.0);
                        self.timebase_ms_div =
                            (self.timebase_ms_div * factor).clamp(0.01, 100.0);
                    }
                }

                // Arrastar horizontalmente percorre o registro completo:
                // arrastar para a direita mostra tempos anteriores;
                // arrastar para a esquerda mostra tempos posteriores.
                if response.dragged()
                    && self.drag_cursor.is_none()
                    && self.drag_channel.is_none()
                    && plot_rect.width() > 1.0
                {
                    let delta_x = ctx.input(|input| input.pointer.delta().x);
                    self.view_center_s -=
                        (delta_x / plot_rect.width()) * visible_span_s;
                }

                // Limita a janela para que ela nunca ultrapasse o início/fim
                // do registro adquirido.
                let visible_span_s =
                    (self.timebase_ms_div * 0.001 * 10.0).clamp(0.000_001, record_duration_s);
                let half_span_s = visible_span_s * 0.5;
                self.view_center_s = self
                    .view_center_s
                    .clamp(half_span_s, record_duration_s - half_span_s);
                let view_start_s = self.view_center_s - half_span_s;

                draw_graticule(&painter, plot_rect, plot_bg_color, plot_grid_color);

                // Cursores verticais A e B: só aparecem quando a medição de tempo está ativa.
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

                // Cursores horizontais C e D para medição de amplitude.
                // Os valores são referenciados ao canal selecionado (CH1 ou CH2).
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

                // Linha horizontal do nível de trigger, referenciada ao canal escolhido.
                let (trigger_volts_div, trigger_offset) = match self.trigger_source {
                    TriggerSource::Ch1 => (self.ch1_volts_div, self.ch1_offset_v),
                    TriggerSource::Ch2 => (self.ch2_volts_div, self.ch2_offset_v),
                };
                let trigger_y = plot_rect.center().y
                    - (self.trigger_level_v + trigger_offset)
                        * (plot_rect.height() / 8.0)
                        / trigger_volts_div.max(0.001);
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

                // O trigger é aplicado à aquisição simulada:
                // - AUTO: atualiza continuamente; se o nível não for atingido,
                //   faz aquisição livre (sem sincronismo).
                // - NORMAL: atualiza somente se houver cruzamento possível.
                // - MANUAL: só adquire ao pressionar FORCE TRIGGER.
                // SINGLE adquire uma vez e congela a forma de onda.
                let elapsed = self.started_at.elapsed().as_secs_f32();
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
                let rising = self.trigger_slope == TriggerSlope::Rising;
                let aligned_phase = if source_enabled {
                    trigger_aligned_phase(
                        source_amplitude,
                        source_frequency,
                        self.trigger_level_v,
                        rising,
                        elapsed,
                    )
                } else {
                    None
                };

                let force_capture = single_requested;
                let should_capture = match self.run_state {
                    RunState::Running => match self.trigger_mode {
                        TriggerMode::Auto => true,
                        TriggerMode::Normal => aligned_phase.is_some(),
                        TriggerMode::Manual => false,
                    },
                    RunState::Stopped | RunState::Single => force_capture,
                };

                if should_capture {
                    self.acquisition_time = Local::now();

                    // Na aquisição sincronizada, o cruzamento selecionado fica
                    // no centro da grade. Os dois canais compartilham a mesma
                    // referência temporal, como em um osciloscópio de dois canais.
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

                    // Para FORCE TRIGGER, se o nível escolhido não puder ser
                    // atingido, a aquisição é forçada sem sincronismo.
                    self.ch1_samples = capture_wave(
                        CAPTURE_SAMPLES,
                        SIM_SAMPLE_RATE_HZ,
                        self.ch1_amplitude_v,
                        self.ch1_frequency_hz,
                        ch1_phase,
                        elapsed,
                    );
                    self.ch2_samples = capture_wave(
                        CAPTURE_SAMPLES,
                        SIM_SAMPLE_RATE_HZ,
                        self.ch2_amplitude_v,
                        self.ch2_frequency_hz,
                        ch2_phase,
                        elapsed,
                    );
                    self.view_center_s = CAPTURE_DURATION_S * 0.5;

                    if force_capture {
                        self.run_state = RunState::Single;
                    }
                }

                // Desenha sempre os últimos dados adquiridos, inclusive em STOP e SINGLE.
                if self.ch1_enabled {
                    draw_captured_wave(
                        &painter, plot_rect, CH1_COLOR,
                        self.ch1_volts_div,
                        self.ch1_offset_v,
                        &self.ch1_samples,
                        SIM_SAMPLE_RATE_HZ,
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
                        SIM_SAMPLE_RATE_HZ,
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
                    axis_text_color,
                );
            });

        if self.run_state == RunState::Running {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }
}


// Salva a imagem completa da janela do osciloscópio em JPEG, no diretório
// no diretório informado pelo usuário.
fn save_viewport_jpg(
    image: &egui::ColorImage,
    destination_directory: &str,
) -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let width = image.size[0] as u32;
    let height = image.size[1] as u32;

    let mut rgb_pixels = Vec::with_capacity((width * height * 3) as usize);
    for pixel in &image.pixels {
        rgb_pixels.push(pixel.r());
        rgb_pixels.push(pixel.g());
        rgb_pixels.push(pixel.b());
    }

    let rgb_image: ImageBuffer<Rgb<u8>, Vec<u8>> =
        ImageBuffer::from_raw(width, height, rgb_pixels)
            .ok_or("Could not convert captured image")?;

    let filename = format!(
        "rust_scope_{}.jpg",
        Local::now().format("%Y%m%d_%H%M%S")
    );
    let directory = std::path::Path::new(destination_directory.trim());
    if destination_directory.trim().is_empty() {
        return Err("Enter the screenshot destination folder".into());
    }
    let path = directory.join(filename);
    rgb_image.save_with_format(&path, image::ImageFormat::Jpeg)?;

    Ok(path)
}

fn metric(ui: &mut egui::Ui, name: &str, value: String) {
    ui.vertical(|ui| {
        ui.weak(name);
        ui.heading(value);
    });
    ui.add_space(20.0);
}

fn draw_graticule(
    painter: &egui::Painter,
    rect: Rect,
    background: Color32,
    grid: Color32,
) {
    painter.rect_filled(rect, 2.0, background);
    let stroke = Stroke::new(1.0_f32, grid);

    for i in 0..=10 {
        let x = rect.left() + rect.width() * i as f32 / 10.0;
        painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], stroke);
    }
    for i in 0..=8 {
        let y = rect.top() + rect.height() * i as f32 / 8.0;
        painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], stroke);
    }

    let center = rect.center();
    painter.line_segment(
        [Pos2::new(center.x, rect.top()), Pos2::new(center.x, rect.bottom())],
        Stroke::new(1.5_f32, Color32::from_gray(95)),
    );
    painter.line_segment(
        [Pos2::new(rect.left(), center.y), Pos2::new(rect.right(), center.y)],
        Stroke::new(1.5_f32, Color32::from_gray(95)),
    );
}

// Calcula a fase necessária para que o sinal da fonte de trigger cruze
// o nível selecionado exatamente no centro horizontal da tela.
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

// Simula uma aquisição e guarda todas as amostras em volts.
// A taxa de amostragem é fixa; o TIMEBASE apenas seleciona quanto do
// registro armazenado será mostrado na tela.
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

// Desenha somente o trecho visível do registro armazenado.
// A redução min/max por pixel preserva picos quando há muitas amostras
// para cada pixel horizontal.
fn draw_captured_wave(
    painter: &egui::Painter,
    rect: Rect,
    color: Color32,
    volts_div: f32,
    offset_v: f32,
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
    let pixels_per_volt = (rect.height() / 8.0) / volts_div.max(0.001);
    let center_y = rect.center().y;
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
        let y_min = center_y - (max_v + offset_v) * pixels_per_volt;
        let y_max = center_y - (min_v + offset_v) * pixels_per_volt;
        let current = Pos2::new(
            x,
            center_y - (representative_v + offset_v) * pixels_per_volt,
        );

        painter.line_segment([Pos2::new(x, y_min), Pos2::new(x, y_max)], stroke);
        if let Some(prev) = previous {
            painter.line_segment([prev, current], stroke);
        }
        previous = Some(current);
    }
}

// Retorna o canal cujo traço está mais próximo do cursor no ponto x.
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
    color: Color32,
) {
    let font = egui::FontId::monospace(11.0);

    // Escolhe automaticamente a unidade da escala X conforme a janela visível.
    let (time_scale, time_unit) = if visible_time_span_s >= 1.0 {
        (1.0, "s")
    } else if visible_time_span_s >= 0.001 {
        (1_000.0, "ms")
    } else {
        (1_000_000.0, "us")
    };

    // Escala horizontal: acompanha o deslocamento dentro do registro.
    // O instante zero corresponde ao centro temporal da aquisição.
    let capture_origin_s = CAPTURE_DURATION_S * 0.5;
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

    // Escala vertical: cada canal escolhe V ou mV de forma independente.
    if ch1_enabled {
        let (voltage_scale, voltage_unit) = if ch1_volts_div < 1.0 {
            (1_000.0, "mV")
        } else {
            (1.0, "V")
        };

        for i in 0..=8 {
            let y = rect.top() + rect.height() * i as f32 / 8.0;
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
