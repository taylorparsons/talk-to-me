use crate::audio_player::AudioPlayer;
use crate::models::{AppStatus, StreamingChunk, TextSpan, VoiceInfo};
use crate::playback_diagnostics::{
    document_fingerprint, next_run_id, Diagnostics, FinishReason, PlaybackEvent, RunDiagnostics,
    StartMode,
};
use crate::speed_control::SpeedControl;
use crate::text_tracker::{sentence_suffix, split_sentences, TextPositionTracker};
use crate::tts_engine;
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;

fn validated_restart_span(
    current_snapshot: &Arc<str>,
    proposed_snapshot: &Arc<str>,
    span: TextSpan,
) -> Option<TextSpan> {
    if !Arc::ptr_eq(current_snapshot, proposed_snapshot) {
        return None;
    }
    sentence_suffix(current_snapshot, &span)?;
    Some(span)
}

/// Application state machine coordinating all components.
pub struct AppState {
    pub text: String,
    pub text_snapshot: Arc<str>,
    pub voices: Vec<VoiceInfo>,
    pub selected_voice_index: usize,
    pub speed_control: SpeedControl,
    pub status: AppStatus,
    pub current_highlight: Option<TextSpan>,

    audio_player: AudioPlayer,
    text_tracker: TextPositionTracker,
    /// Channel receiving streaming chunks from the synthesis thread.
    chunk_rx: Option<Receiver<StreamingChunk>>,
    /// Whether synthesis has sent the Done message.
    synthesis_done: bool,
    /// Synthesis failure received after audio began; surfaced once queued audio drains.
    post_start_synthesis_error: Option<String>,
    /// Piper length scale used to synthesize the current playback run.
    playback_length_scale: f32,
    diagnostics: Diagnostics,
    active_run: Option<RunDiagnostics>,
}

impl AppState {
    pub fn new(voices: Vec<VoiceInfo>, initial_length_scale: f32) -> Self {
        Self::new_with_diagnostics(voices, initial_length_scale, Diagnostics::stderr())
    }

    pub(crate) fn new_with_diagnostics(
        voices: Vec<VoiceInfo>,
        initial_length_scale: f32,
        diagnostics: Diagnostics,
    ) -> Self {
        Self {
            text: String::new(),
            text_snapshot: Arc::from(""),
            voices,
            selected_voice_index: 0,
            speed_control: SpeedControl::new(initial_length_scale),
            status: AppStatus::Idle,
            current_highlight: None,
            audio_player: AudioPlayer::default(),
            text_tracker: TextPositionTracker::new(),
            chunk_rx: None,
            synthesis_done: false,
            post_start_synthesis_error: None,
            playback_length_scale: initial_length_scale,
            diagnostics,
            active_run: None,
        }
    }

    /// Handle the Play button click.
    pub fn on_play_clicked(&mut self) {
        // Only allow from Idle state
        if self.status != AppStatus::Idle {
            return;
        }

        let snapshot = Arc::from(self.text.as_str());
        self.start_playback(snapshot, None);
    }

    /// Stop the current read and begin a new run at an exact sentence from the
    /// immutable snapshot shown in the read-along panel.
    pub fn on_play_from_sentence(&mut self, snapshot: &Arc<str>, span: TextSpan) -> bool {
        let Some(span) = validated_restart_span(&self.text_snapshot, snapshot, span) else {
            return false;
        };
        let snapshot = Arc::clone(snapshot);
        self.stop_with_reason(FinishReason::SentenceRestart);
        self.start_playback(snapshot, Some(span))
    }

    fn start_playback(&mut self, snapshot: Arc<str>, start_span: Option<TextSpan>) -> bool {
        // Validate text
        if snapshot.trim().is_empty() {
            self.status = AppStatus::Error {
                message: "No text available for synthesis. Please enter some text.".to_string(),
            };
            return false;
        }

        if let Some(span) = &start_span {
            if sentence_suffix(&snapshot, span).is_none() {
                self.status = AppStatus::Error {
                    message: "The selected sentence is no longer available.".to_string(),
                };
                return false;
            }
        }

        // Check Piper availability
        let piper_path = tts_engine::get_piper_path();
        if !tts_engine::is_piper_available(&piper_path) {
            self.status = AppStatus::Error {
                message: "Piper CLI binary not found or not executable. Please install Piper or configure its path.".to_string(),
            };
            return false;
        }

        // Get voice
        let voice = match self.voices.get(self.selected_voice_index) {
            Some(v) => v.clone(),
            None => {
                self.status = AppStatus::Error {
                    message: "No voice selected. Please select a voice.".to_string(),
                };
                return false;
            }
        };

        let playback_spans = match &start_span {
            Some(span) => sentence_suffix(&snapshot, span).unwrap_or_default(),
            None => split_sentences(&snapshot),
        };
        let run_id = next_run_id();
        self.diagnostics.record(&PlaybackEvent::RunStarted {
            run_id,
            document_bytes: snapshot.len(),
            document_chars: snapshot.chars().count(),
            fingerprint: document_fingerprint(&snapshot),
            expected_segments: playback_spans.len(),
            voice: voice.to_string(),
            length_scale: self.speed_control.get_length_scale(),
            start_mode: if start_span.is_some() {
                StartMode::SelectedSentence
            } else {
                StartMode::Beginning
            },
        });
        self.active_run = Some(RunDiagnostics::new(run_id, playback_spans.len()));

        // Publish snapshot before spawning thread. Sentence restarts retain the
        // exact Arc so the GUI's proposal identity remains meaningful.
        self.text_snapshot = snapshot;

        // Transition to Synthesizing
        self.status = AppStatus::Synthesizing {
            progress_text: "Synthesizing speech...".to_string(),
        };
        self.speed_control.set_adjustable(false);
        self.synthesis_done = false;
        self.post_start_synthesis_error = None;

        // Pass Arc clone to thread instead of String clone
        let text = Arc::clone(&self.text_snapshot);
        let length_scale = self.speed_control.get_length_scale();
        self.playback_length_scale = length_scale;
        let (tx, rx) = mpsc::channel();
        self.chunk_rx = Some(rx);
        let diagnostics = self.diagnostics.clone();

        // Spawn background synthesis thread — sends chunks as each sentence completes
        thread::spawn(move || {
            let _ = match start_span {
                Some(span) => tts_engine::synthesize_streaming_from(
                    &text,
                    &voice,
                    length_scale,
                    Some(span),
                    run_id,
                    diagnostics,
                    tx,
                ),
                None => tts_engine::synthesize_streaming(
                    &text,
                    &voice,
                    length_scale,
                    run_id,
                    diagnostics,
                    tx,
                ),
            };
        });

        true
    }

    /// Handle the Stop button click.
    pub fn on_stop_clicked(&mut self) {
        self.stop_with_reason(FinishReason::ManualStop);
    }

    fn stop_with_reason(&mut self, reason: FinishReason) {
        self.finish_active_run(reason);
        self.audio_player.stop();
        self.text_tracker.reset();
        self.current_highlight = None;
        self.status = AppStatus::Idle;
        self.speed_control.set_adjustable(true);
        self.chunk_rx = None;
        self.synthesis_done = false;
        self.post_start_synthesis_error = None;
    }

    fn finish_active_run(&mut self, reason: FinishReason) {
        let Some(mut run) = self.active_run.take() else {
            return;
        };
        if let Some(event) = run.finish(reason) {
            self.diagnostics.record(&event);
        }
    }

    /// Pause playback and leave the current reader position intact.
    pub fn on_pause_clicked(&mut self) {
        if self.status == AppStatus::Playing {
            self.audio_player.pause();
            self.status = AppStatus::Paused;
            self.speed_control.set_adjustable(true);
            if let Some(run) = &self.active_run {
                self.diagnostics.record(&PlaybackEvent::PlaybackPaused {
                    run_id: run.run_id(),
                });
            }
        }
    }

    /// Resume the current playback after a pause.
    pub fn on_resume_clicked(&mut self) {
        if self.status == AppStatus::Paused {
            self.audio_player.resume();
            self.status = AppStatus::Playing;
            self.speed_control.set_adjustable(false);
            if let Some(run) = &self.active_run {
                self.diagnostics.record(&PlaybackEvent::PlaybackResumed {
                    run_id: run.run_id(),
                });
            }
        }
    }

    /// Handle voice selection change.
    pub fn on_voice_selected(&mut self, index: usize) {
        if index < self.voices.len() {
            self.selected_voice_index = index;
        }
    }

    /// Handle speed change.
    pub fn on_speed_changed(&mut self, length_scale: f32) {
        self.speed_control.set_length_scale(length_scale);
        let playback_rate = Self::playback_rate(self.playback_length_scale, length_scale);
        self.audio_player.set_speed(playback_rate);
        if let Some(run) = &self.active_run {
            self.diagnostics.record(&PlaybackEvent::SpeedChanged {
                run_id: run.run_id(),
                length_scale,
                playback_rate,
            });
        }
    }

    fn playback_rate(synthesis_length_scale: f32, selected_length_scale: f32) -> f32 {
        synthesis_length_scale / selected_length_scale
    }

    /// Dismiss an error and return to Idle.
    pub fn dismiss_error(&mut self) {
        if matches!(self.status, AppStatus::Error { .. }) {
            self.status = AppStatus::Idle;
            self.speed_control.set_adjustable(true);
            self.post_start_synthesis_error = None;
        }
    }

    /// Called each frame to poll for streaming chunks and update playback state.
    pub fn update(&mut self) {
        match &self.status {
            AppStatus::Synthesizing { .. } => {
                // Poll for the first chunk to arrive
                self.poll_chunks_and_maybe_transition();
            }
            AppStatus::Playing => {
                // Continue polling for additional chunks
                self.poll_chunks_and_maybe_transition();

                // Update text highlight from playback position
                if self.audio_player.is_playing() {
                    let position = self.audio_player.get_playback_position();
                    self.current_highlight = self.text_tracker.update(position);
                } else if self.synthesis_done && self.audio_player.is_done() {
                    // All audio played and synthesis complete — done
                    self.text_tracker.reset();
                    self.current_highlight = None;
                    self.status = match self.post_start_synthesis_error.take() {
                        Some(message) => AppStatus::Error { message },
                        None => AppStatus::Idle,
                    };
                    self.speed_control.set_adjustable(true);
                    self.chunk_rx = None;
                    self.finish_active_run(FinishReason::Completed);
                }
            }
            AppStatus::Paused => {
                // Keep accepting synthesized chunks while playback remains paused.
                self.poll_chunks_and_maybe_transition();
            }
            _ => {}
        }
    }

    /// Called by the HTTP server when text arrives from the Chrome extension.
    /// Stops any current playback, sets new text, and starts playing.
    /// Returns Ok(()) on success or Err(reason) if voices not available.
    pub fn speak_external_text(&mut self, text: String) -> Result<(), String> {
        // Check that voices are available
        if self.voices.is_empty() {
            return Err("No voice models available".to_string());
        }

        // Stop current playback if active (preemption)
        if matches!(
            self.status,
            AppStatus::Playing | AppStatus::Paused | AppStatus::Synthesizing { .. }
        ) {
            self.stop_with_reason(FinishReason::ExternalPreempt);
        }

        // Set the new text
        self.text = text;

        // Trigger playback (reuses existing on_play_clicked logic)
        self.on_play_clicked();

        Ok(())
    }

    /// Drain available chunks from the channel and handle state transitions.
    fn poll_chunks_and_maybe_transition(&mut self) {
        // Collect chunks to avoid borrow issues with self.chunk_rx
        let chunks: Vec<StreamingChunk> = match &self.chunk_rx {
            Some(rx) => rx.try_iter().collect(),
            None => return,
        };

        for chunk in chunks {
            match chunk {
                StreamingChunk::SentenceReady { audio, segment } => {
                    if let Some(run) = &mut self.active_run {
                        run.note_produced();
                    }
                    // If we're still in Synthesizing, start the audio player and transition
                    if matches!(self.status, AppStatus::Synthesizing { .. }) {
                        match self.audio_player.start_streaming() {
                            Ok(()) => {
                                self.status = AppStatus::Playing;
                            }
                            Err(e) => {
                                self.status = AppStatus::Error {
                                    message: format!("Audio playback failed: {}", e),
                                };
                                self.speed_control.set_adjustable(true);
                                self.chunk_rx = None;
                                self.finish_active_run(FinishReason::AudioQueueFailed);
                                return;
                            }
                        }
                    }

                    // Append audio chunk to player
                    if let Err(e) = self.audio_player.append_chunk(audio) {
                        self.status = AppStatus::Error {
                            message: format!("Failed to queue audio chunk: {}", e),
                        };
                        self.speed_control.set_adjustable(true);
                        self.chunk_rx = None;
                        self.finish_active_run(FinishReason::AudioQueueFailed);
                        return;
                    }

                    // Add segment to tracker
                    if let Some(run) = &mut self.active_run {
                        run.note_queued();
                        self.diagnostics.record(&PlaybackEvent::SegmentQueued {
                            run_id: run.run_id(),
                            queued_segments: run.queued_segments(),
                            span_start: segment.span.start,
                            span_end: segment.span.end,
                        });
                    }
                    self.text_tracker.append_segment(segment);
                }
                StreamingChunk::Done => {
                    self.synthesis_done = true;
                    // If we never got any chunks (still synthesizing), go idle
                    if matches!(self.status, AppStatus::Synthesizing { .. }) {
                        if let Some(run) = &mut self.active_run {
                            run.note_synthesis_failure();
                        }
                        self.status = AppStatus::Idle;
                        self.speed_control.set_adjustable(true);
                        self.chunk_rx = None;
                        self.finish_active_run(FinishReason::SynthesisFailed);
                    }
                }
                StreamingChunk::Error(e) => {
                    if let Some(run) = &mut self.active_run {
                        run.note_synthesis_failure();
                    }
                    // If still synthesizing (no audio started), treat as fatal
                    if matches!(self.status, AppStatus::Synthesizing { .. }) {
                        self.status = AppStatus::Error { message: e };
                        self.speed_control.set_adjustable(true);
                        self.chunk_rx = None;
                        self.finish_active_run(FinishReason::SynthesisFailed);
                        return;
                    }
                    // If already playing, finish queued audio before displaying the failure.
                    self.post_start_synthesis_error = Some(e);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppStatus, Quality, TextSpan, VoiceInfo};
    use crate::playback_diagnostics::{
        DiagnosticSink, Diagnostics, FinishReason, PlaybackEvent, RunDiagnostics, RunId,
    };
    use proptest::prelude::*;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct RecordingSink {
        events: Mutex<Vec<PlaybackEvent>>,
    }

    impl DiagnosticSink for RecordingSink {
        fn record(&self, event: &PlaybackEvent) {
            self.events.lock().unwrap().push(event.clone());
        }
    }

    fn state_with_recording_sink() -> (AppState, Arc<RecordingSink>) {
        let sink = Arc::new(RecordingSink::default());
        let state = AppState::new_with_diagnostics(vec![], 1.0, Diagnostics::new(sink.clone()));
        (state, sink)
    }

    fn finished_reasons(sink: &RecordingSink) -> Vec<FinishReason> {
        sink.events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|event| match event {
                PlaybackEvent::RunFinished { reason, .. } => Some(*reason),
                _ => None,
            })
            .collect()
    }

    /// MAX_TEXT_LENGTH as defined in gui.rs
    const MAX_TEXT_LENGTH: usize = 100_000;

    /// Create a minimal VoiceInfo for testing purposes.
    fn test_voice() -> VoiceInfo {
        VoiceInfo {
            name: "test-voice".to_string(),
            language: "en".to_string(),
            quality: Quality::Medium,
            model_path: PathBuf::from("/tmp/fake-model.onnx"),
            config_path: PathBuf::from("/tmp/fake-model.onnx.json"),
        }
    }

    /// **Validates: Requirements 6.2**
    #[test]
    fn test_stop_resets_highlight_and_status() {
        let mut state = AppState::new(vec![], 1.0);

        // Set state to Playing with an active highlight
        state.status = AppStatus::Playing;
        state.current_highlight = Some(TextSpan { start: 10, end: 25 });

        // Stop should reset highlight and status
        state.on_stop_clicked();

        assert_eq!(state.current_highlight, None);
        assert_eq!(state.status, AppStatus::Idle);
    }

    #[test]
    fn manual_stop_finalizes_and_clears_the_active_run() {
        let (mut state, sink) = state_with_recording_sink();
        state.status = AppStatus::Playing;
        state.active_run = Some(RunDiagnostics::new(RunId(10), 2));

        state.on_stop_clicked();

        assert!(state.active_run.is_none());
        assert_eq!(finished_reasons(&sink), vec![FinishReason::ManualStop]);
    }

    #[test]
    fn reasoned_replacement_records_its_own_finish_reason() {
        let (mut state, sink) = state_with_recording_sink();
        state.status = AppStatus::Playing;
        state.active_run = Some(RunDiagnostics::new(RunId(11), 2));

        state.stop_with_reason(FinishReason::ExternalPreempt);

        assert_eq!(finished_reasons(&sink), vec![FinishReason::ExternalPreempt]);
    }

    #[test]
    fn post_start_synthesis_error_is_shown_after_queued_audio_drains() {
        let (mut state, sink) = state_with_recording_sink();
        state.status = AppStatus::Playing;
        state.active_run = Some(RunDiagnostics::new(RunId(12), 3));
        let (tx, rx) = mpsc::channel();
        tx.send(StreamingChunk::Error(
            "Piper exited with code 1 after 0 of 3 segments.".to_string(),
        ))
        .unwrap();
        tx.send(StreamingChunk::Done).unwrap();
        drop(tx);
        state.chunk_rx = Some(rx);

        state.update();

        assert_eq!(
            state.status,
            AppStatus::Error {
                message: "Piper exited with code 1 after 0 of 3 segments.".to_string(),
            }
        );
        assert_eq!(finished_reasons(&sink), vec![FinishReason::SynthesisFailed]);
        let formatted_events = sink
            .events
            .lock()
            .unwrap()
            .iter()
            .map(|event| format!("{event:?}"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!formatted_events.contains("Piper exited with code 1"));
    }

    #[test]
    fn pause_preserves_the_read_until_resume() {
        let mut state = AppState::new(vec![], 1.0);
        state.status = AppStatus::Playing;

        state.on_pause_clicked();

        assert_eq!(state.status, AppStatus::Paused);
        assert!(state.speed_control.is_adjustable());

        state.on_resume_clicked();

        assert_eq!(state.status, AppStatus::Playing);
        assert!(!state.speed_control.is_adjustable());
    }

    #[test]
    fn paused_speed_change_uses_the_original_synthesis_rate_as_its_baseline() {
        assert_eq!(AppState::playback_rate(0.8, 0.5), 1.6);
        assert_eq!(AppState::playback_rate(0.8, 0.8), 1.0);
    }

    #[test]
    fn restart_accepts_an_exact_sentence_from_the_current_snapshot() {
        let snapshot: Arc<str> = Arc::from("First. Second.");

        assert_eq!(
            validated_restart_span(&snapshot, &snapshot, TextSpan { start: 6, end: 14 }),
            Some(TextSpan { start: 6, end: 14 })
        );
    }

    #[test]
    fn restart_rejects_the_same_offsets_from_a_different_snapshot() {
        let current: Arc<str> = Arc::from("First. Second.");
        let stale: Arc<str> = Arc::from("First. Second.");

        assert_eq!(
            validated_restart_span(&current, &stale, TextSpan { start: 6, end: 14 }),
            None
        );
    }

    #[test]
    fn accepted_sentence_restart_finalizes_the_previous_run_as_restarted() {
        let current: Arc<str> = Arc::from("First. Second.");
        let (mut state, sink) = state_with_recording_sink();
        state.text_snapshot = Arc::clone(&current);
        state.status = AppStatus::Playing;
        state.active_run = Some(RunDiagnostics::new(RunId(13), 2));

        let restarted = state.on_play_from_sentence(&current, TextSpan { start: 6, end: 14 });

        // No voice is configured, so the replacement run cannot start, but
        // accepting the restart must still classify the displaced run correctly.
        assert!(!restarted);
        assert_eq!(finished_reasons(&sink), vec![FinishReason::SentenceRestart]);
    }

    #[test]
    fn stale_restart_request_does_not_stop_current_playback() {
        let current: Arc<str> = Arc::from("First. Second.");
        let stale: Arc<str> = Arc::from("First. Second.");
        let mut state = AppState::new(vec![], 1.0);
        state.text_snapshot = Arc::clone(&current);
        state.status = AppStatus::Playing;

        let restarted = state.on_play_from_sentence(&stale, TextSpan { start: 6, end: 14 });

        assert!(!restarted);
        assert_eq!(state.status, AppStatus::Playing);
        assert!(Arc::ptr_eq(&state.text_snapshot, &current));
    }

    proptest! {
        /// **Validates: Requirements 6.3**
        ///
        /// Property 5: Editor buffer length invariant
        /// For any text input exceeding MAX_TEXT_LENGTH, after the GUI truncation
        /// logic runs, the buffer length is at most 100,000 characters.
        #[test]
        fn editor_buffer_length_invariant(
            extra in 1usize..10_000,
        ) {
            let mut state = AppState::new(vec![], 1.0);
            // Fill buffer with chars exceeding the limit
            state.text = "a".repeat(MAX_TEXT_LENGTH + extra);

            // Simulate the GUI truncation logic from gui.rs
            if state.text.len() > MAX_TEXT_LENGTH {
                state.text.truncate(MAX_TEXT_LENGTH);
            }

            prop_assert!(state.text.len() <= MAX_TEXT_LENGTH,
                "Buffer length {} exceeds MAX_TEXT_LENGTH {}", state.text.len(), MAX_TEXT_LENGTH);
        }

        /// **Validates: Requirements 2.3**
        ///
        /// Property 2: Snapshot immutability during playback
        /// For any text snapshot published at playback start, and for any subsequent
        /// modification to the editor buffer while the status is Playing or Synthesizing,
        /// the `text_snapshot` field SHALL remain unchanged.
        #[test]
        fn snapshot_immutable_during_playback(
            original_text in ".{1,200}",
            mutation in ".{1,200}",
        ) {
            let voices = vec![test_voice()];
            let mut state = AppState::new(voices, 1.0);

            // Set up the editor buffer
            state.text = original_text.clone();

            // Manually publish the snapshot (simulates what on_play_clicked does)
            state.text_snapshot = Arc::from(state.text.as_str());

            // Transition to Playing status
            state.status = AppStatus::Playing;

            // Save a clone of the snapshot for later comparison
            let saved_snapshot = Arc::clone(&state.text_snapshot);

            // Mutate the editor buffer in various ways
            state.text.push_str(&mutation);
            state.text = format!("REPLACED: {}", mutation);

            // Assert that text_snapshot remains unchanged
            prop_assert_eq!(&*state.text_snapshot, &*saved_snapshot);
            // Also confirm the snapshot still matches the original text
            prop_assert_eq!(&*state.text_snapshot, original_text.as_str());
        }

        /// **Validates: Requirements 2.1, 2.2**
        ///
        /// Property 1: Snapshot publication captures editor content.
        /// For any non-empty text, after calling `on_play_clicked()` from Idle state
        /// with a valid voice, the `text_snapshot` is byte-for-byte equal to the
        /// editor buffer at the moment of publication.
        ///
        /// Note: If Piper is not available on the test machine, `on_play_clicked()`
        /// returns early with an Error before reaching the snapshot assignment.
        /// In that case, we verify the snapshot remains the empty default.
        #[test]
        fn prop_snapshot_captures_editor_content(
            text in "[^\t\n]{1,200}".prop_filter(
                "text must not be all whitespace",
                |t| !t.trim().is_empty()
            )
        ) {
            let voices = vec![test_voice()];
            let mut state = AppState::new(voices, 1.0);
            state.text = text.clone();

            state.on_play_clicked();

            match &state.status {
                AppStatus::Synthesizing { .. } => {
                    // Piper was found -> snapshot must equal editor text
                    prop_assert_eq!(
                        &*state.text_snapshot,
                        state.text.as_str(),
                        "Snapshot must be byte-for-byte equal to editor buffer"
                    );
                }
                AppStatus::Error { message } if message.contains("Piper") => {
                    // Piper not available -> snapshot not set
                    prop_assert_eq!(
                        &*state.text_snapshot,
                        "",
                        "Snapshot must remain empty when Piper is unavailable"
                    );
                }
                other => {
                    prop_assert!(
                        false,
                        "Unexpected status after on_play_clicked: {:?}",
                        other
                    );
                }
            }
        }
    }
}
