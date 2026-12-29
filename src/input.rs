use crate::win_pen::{self, PenSnapshot};
use egui::{Event, TouchPhase};

/// Tracks stylus pressure from both `egui::Event::Touch { force }` and the native
/// Win32 `WM_POINTER*` hook (`win_pen`), plus stylus eraser / barrel flags.
pub struct InputTracker {
    pub current_pressure: f32,
    pub last_raw_force: Option<f32>,
    pub has_seen_force: bool,
    pub active_touch: bool,
    pub touch_count: u64,
    pub pointer_count: u64,
    pub last_phase: &'static str,
    pub last_device_id: String,
    pub pressure_sensitivity: bool,
    pub min_pressure: f32,
    pub pressure_multiplier: f32,
    pub debug_overlay: bool,
    pub recent_forces: Vec<f32>,
    pub win_pen: PenSnapshot,
}

impl Default for InputTracker {
    fn default() -> Self {
        Self {
            current_pressure: 1.0,
            last_raw_force: None,
            has_seen_force: false,
            active_touch: false,
            touch_count: 0,
            pointer_count: 0,
            last_phase: "idle",
            last_device_id: "-".to_string(),
            pressure_sensitivity: true,
            min_pressure: 0.05,
            pressure_multiplier: 1.0,
            debug_overlay: false,
            recent_forces: Vec::with_capacity(64),
            win_pen: PenSnapshot::default(),
        }
    }
}

impl InputTracker {
    pub fn sync_win_pen(&mut self) {
        self.win_pen = win_pen::snapshot();
        if self.win_pen.has_pressure && self.win_pen.in_range && self.win_pen.raw_pressure > 0 {
            let f = (self.win_pen.raw_pressure as f32 / 1024.0).clamp(0.0, 1.0);
            self.has_seen_force = true;
            self.last_raw_force = Some(f);
            self.current_pressure = (f * self.pressure_multiplier).clamp(self.min_pressure, 1.5);
        }
    }

    pub fn is_stylus_eraser(&self) -> bool {
        self.win_pen.is_eraser
    }

    pub fn process_events(&mut self, events: &[Event]) {
        for ev in events {
            match ev {
                Event::Touch {
                    device_id,
                    phase,
                    force,
                    ..
                } => {
                    self.touch_count += 1;
                    self.last_device_id = format!("{device_id:?}");
                    self.last_phase = match phase {
                        TouchPhase::Start => {
                            self.active_touch = true;
                            "Start"
                        }
                        TouchPhase::Move => {
                            self.active_touch = true;
                            "Move"
                        }
                        TouchPhase::End => {
                            self.active_touch = false;
                            "End"
                        }
                        TouchPhase::Cancel => {
                            self.active_touch = false;
                            "Cancel"
                        }
                    };
                    self.last_raw_force = *force;
                    if let Some(f) = *force {
                        self.has_seen_force = true;
                        let clamped = (f * self.pressure_multiplier).clamp(self.min_pressure, 1.5);
                        self.current_pressure = clamped;
                        if self.recent_forces.len() >= 64 {
                            self.recent_forces.remove(0);
                        }
                        self.recent_forces.push(f);
                    }
                }
                Event::PointerMoved(_) => {
                    self.pointer_count += 1;
                    if !self.active_touch && !self.has_seen_force {
                        self.current_pressure = 1.0;
                    }
                }
                Event::PointerButton {
                    pressed: false, ..
                } => {
                    if !self.active_touch {
                        self.last_phase = "Up";
                    }
                }
                _ => {}
            }
        }
    }

    pub fn effective_pressure(&self) -> f64 {
        if !self.pressure_sensitivity || self.last_raw_force.is_none() {
            1.0
        } else {
            self.current_pressure as f64
        }
    }

    pub fn draw_debug_overlay(&self, ctx: &egui::Context) {
        if !self.debug_overlay {
            return;
        }
        egui::Window::new("Debug pressione tavoletta")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-12.0, 126.0))
            .show(ctx, |ui| {
                ui.monospace(format!(
                    "WM_POINTER hook: {} | eventi penna: {}",
                    if self.win_pen.hooked { "OK" } else { "OFF" },
                    self.win_pen.wm_pointer_events
                ));
                ui.monospace(format!(
                    "penFlags: 0x{:04X} | GOMMA PENNA: {} | barrel: {}",
                    self.win_pen.pen_flags,
                    if self.win_pen.is_eraser { "SI" } else { "no" },
                    if self.win_pen.is_barrel { "SI" } else { "no" }
                ));
                ui.monospace(format!(
                    "raw_pressure (0..1024): {} | in_range: {}",
                    if self.win_pen.has_pressure {
                        self.win_pen.raw_pressure.to_string()
                    } else {
                        "-".to_string()
                    },
                    self.win_pen.in_range
                ));
                let dev_name = win_pen::device_name();
                ui.monospace(format!(
                    "dispositivo penna: {}",
                    if dev_name.is_empty() { "-" } else { &dev_name }
                ));
                ui.separator();
                ui.monospace(format!(
                    "force grezzo: {}",
                    self.last_raw_force
                        .map(|f| format!("{f:.3}"))
                        .unwrap_or_else(|| "None".to_string())
                ));
                ui.monospace(format!(
                    "pressione eff.: {:.3}",
                    self.effective_pressure()
                ));
                ui.monospace(format!(
                    "touch attivi: {} ({})",
                    self.active_touch, self.last_phase
                ));
                ui.monospace(format!(
                    "eventi Touch: {} | Pointer: {}",
                    self.touch_count, self.pointer_count
                ));
                ui.monospace(format!("device: {}", self.last_device_id));
                let bar = egui::ProgressBar::new(self.current_pressure.clamp(0.0, 1.0))
                    .text(format!("{:.0}%", self.current_pressure * 100.0));
                ui.add(bar);
                if !self.has_seen_force {
                    ui.small("Nota: nessun evento force ricevuto.\nCon UGEE/Wacom attiva 'Windows Ink' nel driver.");
                }
            });
    }
}
