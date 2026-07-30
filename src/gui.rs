use crate::app_state::AppState;
use crate::models::{AppStatus, SpeedSettings, TextSpan};
use crate::settings::Settings;
use crate::voice_manager;
use eframe::App;
use egui::{Color32, RichText, ScrollArea, TextEdit};

const MAX_TEXT_LENGTH: usize = 100_000;

/// Main application struct implementing eframe::App.
pub struct PiperReaderApp {
    state: AppState,
}

impl Default for PiperReaderApp {
    fn default() -> Self {
        // Load settings
        let settings = Settings::load();

        // Discover voices
        let models_dir = voice_manager::default_models_dir();
        let voices = voice_manager::discover_voices(&models_dir);

        let state = AppState::new(voices, settings.length_scale);

        Self { state }
    }
}

impl App for PiperReaderApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Poll state each frame
        self.state.update();

        // Request repaint during active states
        if matches!(
            self.state.status,
            AppStatus::Playing | AppStatus::Synthesizing { .. }
        ) {
            ctx.request_repaint();
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Piper TTS Reader");
            ui.add_space(8.0);

            // Text input area
            ui.label("Text to read:");
            let mut text = self.state.text.clone();
            let response = ui.add(
                TextEdit::multiline(&mut text)
                    .desired_rows(8)
                    .desired_width(f32::INFINITY)
                    .hint_text("Paste or type text here..."),
            );
            if response.changed() {
                // Enforce max length
                if text.len() > MAX_TEXT_LENGTH {
                    text.truncate(MAX_TEXT_LENGTH);
                }
                self.state.text = text;
            }

            // Character count
            ui.horizontal(|ui| {
                ui.label(format!(
                    "{} / {} characters",
                    self.state.text.len(),
                    MAX_TEXT_LENGTH
                ));
                if self.state.text.len() >= MAX_TEXT_LENGTH {
                    ui.colored_label(Color32::RED, "Maximum length reached");
                }
            });

            ui.add_space(12.0);

            // Controls row: Voice selection
            ui.horizontal(|ui| {
                ui.label("Voice:");
                if self.state.voices.is_empty() {
                    ui.label(
                        RichText::new("No voices available. Place .onnx + .onnx.json files in ~/.local/share/piper-reader/models/")
                            .color(Color32::from_rgb(200, 100, 0)),
                    );
                } else {
                    let selected_name = self
                        .state
                        .voices
                        .get(self.state.selected_voice_index)
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "Select...".to_string());

                    let mut new_index = self.state.selected_voice_index;
                    egui::ComboBox::from_id_salt("voice_select")
                        .selected_text(&selected_name)
                        .show_ui(ui, |ui| {
                            for (i, voice) in self.state.voices.iter().enumerate() {
                                let label = voice.to_string();
                                ui.selectable_value(&mut new_index, i, &label);
                            }
                        });
                    if new_index != self.state.selected_voice_index {
                        self.state.on_voice_selected(new_index);
                    }
                }
            });

            ui.add_space(8.0);

            // Speed control
            ui.horizontal(|ui| {
                ui.label("Speed:");
                let mut length_scale = self.state.speed_control.get_length_scale();
                let slider = egui::Slider::new(
                    &mut length_scale,
                    SpeedSettings::MIN..=SpeedSettings::MAX,
                )
                .step_by(0.1_f64)
                .custom_formatter(|val, _| {
                    let multiplier = 1.0 / val;
                    format!("{:.1}x", multiplier)
                });

                let enabled = self.state.speed_control.is_adjustable();
                ui.add_enabled(enabled, slider);

                if (length_scale - self.state.speed_control.get_length_scale()).abs() > f32::EPSILON
                {
                    self.state.on_speed_changed(length_scale);
                    // Persist the new speed setting
                    let settings = Settings { length_scale };
                    let _ = settings.save();
                }

                ui.label(self.state.speed_control.get_display_label());
            });

            ui.add_space(12.0);

            // Play/Stop buttons and status
            ui.horizontal(|ui| {
                let can_play = matches!(self.state.status, AppStatus::Idle);
                let can_stop = matches!(
                    self.state.status,
                    AppStatus::Playing | AppStatus::Synthesizing { .. }
                );

                if ui.add_enabled(can_play, egui::Button::new("▶ Play")).clicked() {
                    self.state.on_play_clicked();
                }

                if ui
                    .add_enabled(can_stop, egui::Button::new("⏹ Stop"))
                    .clicked()
                {
                    self.state.on_stop_clicked();
                }

                // Status display
                ui.add_space(16.0);
                match &self.state.status {
                    AppStatus::Idle => {
                        ui.label("Ready");
                    }
                    AppStatus::Synthesizing { progress_text } => {
                        ui.spinner();
                        ui.label(progress_text.clone());
                    }
                    AppStatus::Playing => {
                        ui.label(RichText::new("Playing...").color(Color32::GREEN));
                    }
                    AppStatus::Error { .. } => {
                        ui.label(RichText::new("Error").color(Color32::RED));
                    }
                }
            });

            ui.add_space(12.0);

            // Error display with dismiss button
            let error_message = if let AppStatus::Error { message } = &self.state.status {
                Some(message.clone())
            } else {
                None
            };
            if let Some(msg) = error_message {
                ui.group(|ui| {
                    ui.colored_label(Color32::RED, format!("Error: {}", msg));
                    if ui.button("Dismiss").clicked() {
                        self.state.dismiss_error();
                    }
                });
                ui.add_space(8.0);
            }

            // Read-along display
            if matches!(self.state.status, AppStatus::Playing)
                || self.state.current_highlight.is_some()
            {
                ui.separator();
                ui.label("Read-along:");
                let text = self.state.text.clone();
                let highlight = self.state.current_highlight.clone();
                render_highlighted_text(ui, &text, &highlight);
            }
        });
    }
}

/// Render text with the specified span highlighted.
fn render_highlighted_text(ui: &mut egui::Ui, text: &str, highlight: &Option<TextSpan>) {
    ScrollArea::vertical()
        .max_height(200.0)
        .auto_shrink([false; 2])
        .show(ui, |ui| match highlight {
            Some(span) => {
                let before = &text[..span.start.min(text.len())];
                let highlighted = &text[span.start.min(text.len())..span.end.min(text.len())];
                let after = &text[span.end.min(text.len())..];

                ui.horizontal_wrapped(|ui| {
                    if !before.is_empty() {
                        ui.label(before);
                    }
                    if !highlighted.is_empty() {
                        ui.label(
                            RichText::new(highlighted)
                                .background_color(Color32::from_rgb(255, 255, 100))
                                .strong(),
                        );
                    }
                    if !after.is_empty() {
                        ui.label(after);
                    }
                });
            }
            None => {
                ui.label(text);
            }
        });
}
