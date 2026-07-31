use crate::app_state::AppState;
use crate::models::{AppStatus, SpeedSettings, TextSpan};
use crate::settings::Settings;
use eframe::App;
use egui::{Color32, RichText, ScrollArea, TextEdit};
use std::sync::{Arc, Mutex};

const MAX_TEXT_LENGTH: usize = 100_000;

/// Main application struct implementing eframe::App.
pub struct PiperReaderApp {
    state: Arc<Mutex<AppState>>,
}

impl PiperReaderApp {
    pub fn new(state: Arc<Mutex<AppState>>) -> Self {
        Self { state }
    }
}

impl App for PiperReaderApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut state = self.state.lock().unwrap();

        // Poll state each frame
        state.update();

        // Request repaint during active states
        if matches!(
            state.status,
            AppStatus::Playing | AppStatus::Synthesizing { .. }
        ) {
            ctx.request_repaint();
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Piper TTS Reader");
            ui.add_space(8.0);

            // Text input area — fixed to 50% of panel height with inner scroll
            ui.label("Text to read:");
            let available_height = ui.available_height();
            let text_area_height = (available_height * 0.5).max(100.0); // 50% of remaining space, min 100px

            let mut text = state.text.clone();
            let mut text_changed = false;

            ScrollArea::vertical()
                .max_height(text_area_height)
                .show(ui, |ui| {
                    let response = ui.add(
                        TextEdit::multiline(&mut text)
                            .desired_width(f32::INFINITY)
                            .hint_text("Paste or type text here..."),
                    );
                    if response.changed() {
                        text_changed = true;
                    }
                });

            if text_changed {
                if text.len() > MAX_TEXT_LENGTH {
                    text.truncate(MAX_TEXT_LENGTH);
                }
                state.text = text;
            }

            // Character count
            ui.horizontal(|ui| {
                ui.label(format!(
                    "{} / {} characters",
                    state.text.len(),
                    MAX_TEXT_LENGTH
                ));
                if state.text.len() >= MAX_TEXT_LENGTH {
                    ui.colored_label(Color32::RED, "Maximum length reached");
                }
            });

            ui.add_space(12.0);

            // Controls row: Voice selection
            ui.horizontal(|ui| {
                ui.label("Voice:");
                if state.voices.is_empty() {
                    ui.label(
                        RichText::new("No voices available. Place .onnx + .onnx.json files in ~/.local/share/piper-reader/models/")
                            .color(Color32::from_rgb(200, 100, 0)),
                    );
                } else {
                    let selected_name = state
                        .voices
                        .get(state.selected_voice_index)
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "Select...".to_string());

                    let mut new_index = state.selected_voice_index;
                    egui::ComboBox::from_id_salt("voice_select")
                        .selected_text(&selected_name)
                        .show_ui(ui, |ui| {
                            for (i, voice) in state.voices.iter().enumerate() {
                                let label = voice.to_string();
                                ui.selectable_value(&mut new_index, i, &label);
                            }
                        });
                    if new_index != state.selected_voice_index {
                        state.on_voice_selected(new_index);
                    }
                }
            });

            ui.add_space(8.0);

            // Speed control
            ui.horizontal(|ui| {
                ui.label("Speed:");
                let mut length_scale = state.speed_control.get_length_scale();
                let slider = egui::Slider::new(
                    &mut length_scale,
                    SpeedSettings::MIN..=SpeedSettings::MAX,
                )
                .step_by(0.1_f64)
                .custom_formatter(|val, _| {
                    let multiplier = 1.0 / val;
                    format!("{:.1}x", multiplier)
                });

                let enabled = state.speed_control.is_adjustable();
                ui.add_enabled(enabled, slider);

                if (length_scale - state.speed_control.get_length_scale()).abs() > f32::EPSILON {
                    state.on_speed_changed(length_scale);
                    // Persist the new speed setting
                    let settings = Settings { length_scale };
                    let _ = settings.save();
                }

                ui.label(state.speed_control.get_display_label());
            });

            ui.add_space(12.0);

            // Play/Stop buttons and status
            ui.horizontal(|ui| {
                let can_play = matches!(state.status, AppStatus::Idle);
                let can_stop = matches!(
                    state.status,
                    AppStatus::Playing | AppStatus::Synthesizing { .. }
                );

                if ui.add_enabled(can_play, egui::Button::new("▶ Play")).clicked() {
                    state.on_play_clicked();
                }

                if ui
                    .add_enabled(can_stop, egui::Button::new("⏹ Stop"))
                    .clicked()
                {
                    state.on_stop_clicked();
                }

                // Status display
                ui.add_space(16.0);
                match &state.status {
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
            let error_message = if let AppStatus::Error { message } = &state.status {
                Some(message.clone())
            } else {
                None
            };
            if let Some(msg) = error_message {
                ui.group(|ui| {
                    ui.colored_label(Color32::RED, format!("Error: {}", msg));
                    if ui.button("Dismiss").clicked() {
                        state.dismiss_error();
                    }
                });
                ui.add_space(8.0);
            }

            // Read-along display
            if matches!(state.status, AppStatus::Playing)
                || state.current_highlight.is_some()
            {
                ui.separator();
                ui.label("Read-along:");
                let text = state.text.clone();
                let highlight = state.current_highlight.clone();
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
