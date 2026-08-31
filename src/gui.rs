use crate::app_state::AppState;
use crate::models::{AppStatus, SpeedSettings, TextSpan};
use crate::settings::Settings;
use crate::text_tracker::split_sentences;
use eframe::App;
use egui::scroll_area::ScrollBarVisibility;
use egui::{Align, Align2, Color32, Key, RichText, ScrollArea, Sense, TextEdit};
use std::sync::{Arc, Mutex};

const MAX_TEXT_LENGTH: usize = 100_000;

/// Main application struct implementing eframe::App.
pub struct PiperReaderApp {
    state: Arc<Mutex<AppState>>,
    reader_view: ReaderViewState,
}

impl PiperReaderApp {
    pub fn new(state: Arc<Mutex<AppState>>) -> Self {
        Self {
            state,
            reader_view: ReaderViewState::default(),
        }
    }

    fn render_control_pocket(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let can_play = matches!(state.status, AppStatus::Idle);
        let can_stop = matches!(
            state.status,
            AppStatus::Playing | AppStatus::Paused | AppStatus::Synthesizing { .. }
        );
        let can_pause = state.status == AppStatus::Playing;
        let can_resume = state.status == AppStatus::Paused;

        if ui
            .add(
                egui::Button::new(if self.reader_view.controls_expanded {
                    "−"
                } else {
                    "+"
                })
                .min_size(egui::vec2(26.0, 26.0)),
            )
            .clicked()
        {
            self.reader_view.toggle_controls();
        }

        if self.reader_view.shows_compact_playback_controls() {
            let mut stop_button = egui::Button::new("").min_size(egui::vec2(26.0, 26.0));
            if stop_button_is_red(&state.status) {
                stop_button = stop_button.fill(Color32::RED);
            }
            if can_stop && ui.add(stop_button).on_hover_text("Stop").clicked() {
                state.on_stop_clicked();
                self.reader_view.reset_for_next_read();
            }

            if can_pause
                && ui
                    .add(egui::Button::new("Ⅱ").min_size(egui::vec2(26.0, 26.0)))
                    .on_hover_text("Pause")
                    .clicked()
            {
                state.on_pause_clicked();
                self.reader_view.controls_expanded = true;
            }
        }

        if !self.reader_view.controls_expanded {
            return;
        }

        ui.add_space(6.0);
        ui.group(|ui| {
            ui.set_width(190.0);
            ui.label("Voice");
            if state.voices.is_empty() {
                ui.colored_label(Color32::from_rgb(200, 100, 0), "No Piper voices available");
            } else {
                let selected_name = state
                    .voices
                    .get(state.selected_voice_index)
                    .map(|voice| voice.to_string())
                    .unwrap_or_else(|| "Select...".to_string());
                let mut new_index = state.selected_voice_index;
                egui::ComboBox::from_id_salt("voice_select")
                    .selected_text(selected_name)
                    .show_ui(ui, |ui| {
                        for (index, voice) in state.voices.iter().enumerate() {
                            ui.selectable_value(&mut new_index, index, voice.to_string());
                        }
                    });
                if new_index != state.selected_voice_index {
                    state.on_voice_selected(new_index);
                }
            }

            ui.add_space(8.0);
            ui.label("Speed");
            let mut length_scale = state.speed_control.get_length_scale();
            let slider =
                egui::Slider::new(&mut length_scale, SpeedSettings::MIN..=SpeedSettings::MAX)
                    .step_by(0.1_f64)
                    .custom_formatter(|value, _| format!("{:.1}x", 1.0 / value));
            let enabled = state.speed_control.is_adjustable();
            ui.add_enabled(enabled, slider);
            if (length_scale - state.speed_control.get_length_scale()).abs() > f32::EPSILON {
                state.on_speed_changed(length_scale);
                let _ = Settings { length_scale }.save();
            }
            ui.label(state.speed_control.get_display_label());

            ui.add_space(8.0);
            if ui
                .add_enabled(can_play, egui::Button::new("▶ Play"))
                .clicked()
            {
                state.on_play_clicked();
                self.reader_view.reset_for_next_read();
                self.reader_view.close_controls();
            }
            if ui
                .add_enabled(can_resume, egui::Button::new("▶ Resume"))
                .clicked()
            {
                state.on_resume_clicked();
                self.reader_view.close_controls();
            }

            match &state.status {
                AppStatus::Idle => {
                    ui.label("Ready");
                }
                AppStatus::Synthesizing { progress_text } => {
                    ui.spinner();
                    ui.label(progress_text);
                }
                AppStatus::Playing => {
                    ui.label(RichText::new("Playing...").color(Color32::GREEN));
                }
                AppStatus::Paused => {
                    ui.label("Paused");
                }
                AppStatus::Error { .. } => {
                    ui.label(RichText::new("Error").color(Color32::RED));
                }
            }
        });
    }

    fn render_sentence_confirmation(&mut self, ctx: &egui::Context, state: &mut AppState) {
        let Some(proposal) = self.reader_view.proposed_sentence.clone() else {
            return;
        };

        if !Arc::ptr_eq(&state.text_snapshot, &proposal.snapshot) {
            self.reader_view.cancel_sentence_proposal();
            return;
        }

        let preview = proposal
            .snapshot
            .get(proposal.span.start..proposal.span.end)
            .unwrap_or("")
            .trim();
        let mut open = true;
        let mut action = None;
        egui::Window::new("Move playback?")
            .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label("Start reading from this sentence?");
                ui.add_space(8.0);
                ui.label(RichText::new(preview).italics());
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("Move here").clicked() {
                        action = Some(ProposalAction::MoveHere);
                    }
                    if ui.button("Keep reading").clicked() {
                        action = Some(ProposalAction::KeepReading);
                    }
                });
            });

        if !open || ctx.input(|input| input.key_pressed(Key::Escape)) {
            action = Some(ProposalAction::KeepReading);
        }

        match action {
            Some(ProposalAction::MoveHere) => {
                let restarted =
                    state.on_play_from_sentence(&proposal.snapshot, proposal.span.clone());
                self.reader_view.cancel_sentence_proposal();
                if restarted {
                    self.reader_view.reset_for_next_read();
                    self.reader_view.close_controls();
                }
            }
            Some(ProposalAction::KeepReading) => {
                self.reader_view.cancel_sentence_proposal();
            }
            None => {}
        }
    }
}

#[derive(Clone, Copy)]
enum ProposalAction {
    MoveHere,
    KeepReading,
}

impl App for PiperReaderApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let state_handle = Arc::clone(&self.state);
        let mut state = state_handle.lock().unwrap();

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

            ui.horizontal_top(|ui| {
                ui.vertical(|ui| self.render_control_pocket(ui, &mut state));
                ui.separator();

                let reader_size = ui.available_size();
                ui.allocate_ui_with_layout(
                    reader_size,
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.label("Text to read:");
                        let text_area_height = (ui.available_height() * 0.5).max(100.0);
                        let scroll_output = ScrollArea::vertical()
                            .max_height(text_area_height)
                            .show(ui, |ui| {
                                ui.add(
                                    TextEdit::multiline(&mut state.text)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("Paste or type text here..."),
                                )
                            });

                        if scroll_output.inner.changed() {
                            self.reader_view.on_text_changed();
                            if state.text.len() > MAX_TEXT_LENGTH {
                                state.text.truncate(MAX_TEXT_LENGTH);
                            }
                        }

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

                        let error_message = if let AppStatus::Error { message } = &state.status {
                            Some(message.clone())
                        } else {
                            None
                        };
                        if let Some(message) = error_message {
                            ui.group(|ui| {
                                ui.colored_label(Color32::RED, format!("Error: {}", message));
                                if ui.button("Dismiss").clicked() {
                                    state.dismiss_error();
                                }
                            });
                        }

                        if matches!(state.status, AppStatus::Playing | AppStatus::Paused)
                            || state.current_highlight.is_some()
                        {
                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.label("Read-along");
                                if !self.reader_view.follow_active
                                    && ui.button("Return to current").clicked()
                                {
                                    self.reader_view.resume_follow();
                                }
                            });

                            let snapshot: &str = &state.text_snapshot;
                            let highlight = state.current_highlight.clone();
                            let proposed_span = self
                                .reader_view
                                .proposed_sentence
                                .as_ref()
                                .map(|proposal| proposal.span.clone());
                            let should_follow =
                                self.reader_view.should_scroll_to_highlight(&highlight);
                            let output = ScrollArea::vertical()
                                .id_salt("read-along")
                                .scroll_bar_visibility(ScrollBarVisibility::AlwaysVisible)
                                .auto_shrink([false; 2])
                                .max_height(ui.available_height().max(120.0))
                                .show(ui, |ui| {
                                    let rendered = render_selectable_read_along(
                                        ui,
                                        snapshot,
                                        &highlight,
                                        &proposed_span,
                                    );
                                    if should_follow {
                                        if let Some(rect) = rendered.current_rect {
                                            ui.scroll_to_rect(rect, Some(Align::TOP));
                                        }
                                    }
                                    if let Some(span) = rendered.clicked_span {
                                        self.reader_view.propose_sentence(
                                            Arc::clone(&state.text_snapshot),
                                            span,
                                        );
                                    }
                                });

                            let pointer_over_reader = ui.rect_contains_pointer(output.inner_rect);
                            let vertical_scroll_delta =
                                ui.input(|input| input.smooth_scroll_delta.y);
                            let pointer_dragging =
                                ui.input(|input| input.pointer.is_decidedly_dragging());
                            if user_scrolled_read_along(
                                pointer_over_reader,
                                vertical_scroll_delta,
                                pointer_dragging,
                            ) {
                                self.reader_view.pause_follow();
                            }
                        }
                    },
                );
            });
        });

        self.render_sentence_confirmation(ctx, &mut state);
    }
}

struct ReadAlongRender {
    current_rect: Option<egui::Rect>,
    clicked_span: Option<TextSpan>,
}

/// Render the full snapshot as clickable sentence spans while keeping the
/// current spoken sentence and proposed destination visually distinct.
fn render_selectable_read_along(
    ui: &mut egui::Ui,
    text: &str,
    highlight: &Option<TextSpan>,
    proposed: &Option<TextSpan>,
) -> ReadAlongRender {
    let spans = split_sentences(text);
    let mut current_rect = None;
    let mut clicked_span = None;
    let mut cursor = 0;

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;

        for span in spans {
            if cursor < span.start {
                ui.label(&text[cursor..span.start]);
            }

            let is_current = highlight.as_ref() == Some(&span);
            let is_proposed = proposed.as_ref() == Some(&span);
            let mut sentence = RichText::new(&text[span.start..span.end]);
            if is_current {
                sentence = sentence
                    .background_color(Color32::from_rgb(255, 255, 100))
                    .strong();
            }
            if is_proposed {
                sentence = sentence.color(Color32::from_rgb(25, 85, 170)).underline();
                if !is_current {
                    sentence = sentence.background_color(Color32::from_rgb(210, 230, 255));
                }
            }

            let response = ui
                .add(egui::Label::new(sentence).sense(Sense::click()))
                .on_hover_text("Start reading here");
            if is_current {
                current_rect = Some(response.rect);
            }
            if response.clicked() {
                clicked_span = Some(span.clone());
            }
            cursor = span.end;
        }

        if cursor < text.len() {
            ui.label(&text[cursor..]);
        }
    });

    ReadAlongRender {
        current_rect,
        clicked_span,
    }
}

#[derive(Clone)]
struct SentenceProposal {
    snapshot: Arc<str>,
    span: TextSpan,
}

struct ReaderViewState {
    controls_expanded: bool,
    follow_active: bool,
    last_highlight: Option<TextSpan>,
    pending_follow: bool,
    proposed_sentence: Option<SentenceProposal>,
}

impl Default for ReaderViewState {
    fn default() -> Self {
        Self {
            controls_expanded: false,
            follow_active: true,
            last_highlight: None,
            pending_follow: false,
            proposed_sentence: None,
        }
    }
}

impl ReaderViewState {
    fn toggle_controls(&mut self) {
        self.controls_expanded = !self.controls_expanded;
    }

    fn close_controls(&mut self) {
        self.controls_expanded = false;
    }

    fn on_text_changed(&mut self) {
        self.controls_expanded = true;
        self.cancel_sentence_proposal();
    }

    fn shows_compact_playback_controls(&self) -> bool {
        !self.controls_expanded
    }

    fn pause_follow(&mut self) {
        self.follow_active = false;
    }

    fn resume_follow(&mut self) {
        self.follow_active = true;
        self.pending_follow = true;
    }

    fn reset_for_next_read(&mut self) {
        self.follow_active = true;
        self.last_highlight = None;
        self.pending_follow = false;
        self.cancel_sentence_proposal();
    }

    fn propose_sentence(&mut self, snapshot: Arc<str>, span: TextSpan) {
        self.proposed_sentence = Some(SentenceProposal { snapshot, span });
    }

    fn cancel_sentence_proposal(&mut self) {
        self.proposed_sentence = None;
    }

    fn should_scroll_to_highlight(&mut self, highlight: &Option<TextSpan>) -> bool {
        let highlight_changed = self.last_highlight != *highlight;
        self.last_highlight = highlight.clone();
        let should_scroll =
            self.follow_active && highlight.is_some() && (highlight_changed || self.pending_follow);
        self.pending_follow = false;
        should_scroll
    }
}

fn user_scrolled_read_along(
    pointer_over_reader: bool,
    vertical_scroll_delta: f32,
    pointer_dragging: bool,
) -> bool {
    pointer_over_reader && (vertical_scroll_delta != 0.0 || pointer_dragging)
}

fn stop_button_is_red(status: &AppStatus) -> bool {
    *status == AppStatus::Playing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reader_controls_start_collapsed_and_toggle_open() {
        let mut view = ReaderViewState::default();

        assert!(!view.controls_expanded);
        view.toggle_controls();
        assert!(view.controls_expanded);
        view.close_controls();
        assert!(!view.controls_expanded);
    }

    #[test]
    fn entering_new_text_opens_the_control_pocket() {
        let mut view = ReaderViewState::default();

        view.on_text_changed();

        assert!(view.controls_expanded);
    }

    #[test]
    fn stop_uses_red_treatment_only_while_playing() {
        assert!(stop_button_is_red(&AppStatus::Playing));
        assert!(!stop_button_is_red(&AppStatus::Paused));
        assert!(!stop_button_is_red(&AppStatus::Idle));
    }

    #[test]
    fn compact_playback_controls_hide_when_the_pocket_opens() {
        let mut view = ReaderViewState::default();

        assert!(view.shows_compact_playback_controls());
        view.toggle_controls();
        assert!(!view.shows_compact_playback_controls());
    }

    #[test]
    fn proposing_a_sentence_preserves_follow_state_until_confirmation() {
        let mut view = ReaderViewState::default();
        view.pause_follow();
        let snapshot: Arc<str> = Arc::from("First. Second.");
        let span = TextSpan { start: 6, end: 14 };

        view.propose_sentence(Arc::clone(&snapshot), span.clone());

        assert!(!view.follow_active);
        assert_eq!(
            view.proposed_sentence
                .as_ref()
                .map(|proposal| &proposal.span),
            Some(&span)
        );
    }

    #[test]
    fn cancelling_a_sentence_proposal_clears_only_the_proposal() {
        let mut view = ReaderViewState::default();
        let snapshot: Arc<str> = Arc::from("First. Second.");
        view.propose_sentence(snapshot, TextSpan { start: 6, end: 14 });

        view.cancel_sentence_proposal();

        assert!(view.proposed_sentence.is_none());
        assert!(view.follow_active);
    }

    #[test]
    fn manual_read_ahead_pauses_follow_until_the_user_returns() {
        let mut view = ReaderViewState::default();
        let first_sentence = Some(TextSpan { start: 0, end: 5 });
        let next_sentence = Some(TextSpan { start: 6, end: 10 });

        assert!(view.should_scroll_to_highlight(&first_sentence));
        view.pause_follow();
        assert!(!view.should_scroll_to_highlight(&next_sentence));
        view.resume_follow();
        assert!(view.should_scroll_to_highlight(&next_sentence));
    }

    #[test]
    fn reader_scroll_input_is_only_manual_when_pointer_is_inside_reader() {
        assert!(user_scrolled_read_along(true, 1.0, false));
        assert!(user_scrolled_read_along(true, 0.0, true));
        assert!(!user_scrolled_read_along(false, 1.0, true));
    }
}
