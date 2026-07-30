use crate::audio_player::AudioPlayer;
use crate::models::{AppStatus, StreamingChunk, TextSpan, VoiceInfo};
use crate::speed_control::SpeedControl;
use crate::text_tracker::TextPositionTracker;
use crate::tts_engine;
use std::sync::mpsc::{self, Receiver};
use std::thread;

/// Application state machine coordinating all components.
pub struct AppState {
    pub text: String,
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
}

impl AppState {
    pub fn new(voices: Vec<VoiceInfo>, initial_length_scale: f32) -> Self {
        Self {
            text: String::new(),
            voices,
            selected_voice_index: 0,
            speed_control: SpeedControl::new(initial_length_scale),
            status: AppStatus::Idle,
            current_highlight: None,
            audio_player: AudioPlayer::default(),
            text_tracker: TextPositionTracker::new(),
            chunk_rx: None,
            synthesis_done: false,
        }
    }

    /// Handle the Play button click.
    pub fn on_play_clicked(&mut self) {
        // Only allow from Idle state
        if self.status != AppStatus::Idle {
            return;
        }

        // Validate text
        if self.text.trim().is_empty() {
            self.status = AppStatus::Error {
                message: "No text available for synthesis. Please enter some text.".to_string(),
            };
            return;
        }

        // Check Piper availability
        let piper_path = tts_engine::get_piper_path();
        if !tts_engine::is_piper_available(&piper_path) {
            self.status = AppStatus::Error {
                message: "Piper CLI binary not found or not executable. Please install Piper or configure its path.".to_string(),
            };
            return;
        }

        // Get voice
        let voice = match self.voices.get(self.selected_voice_index) {
            Some(v) => v.clone(),
            None => {
                self.status = AppStatus::Error {
                    message: "No voice selected. Please select a voice.".to_string(),
                };
                return;
            }
        };

        // Transition to Synthesizing
        self.status = AppStatus::Synthesizing {
            progress_text: "Synthesizing speech...".to_string(),
        };
        self.speed_control.set_adjustable(false);
        self.synthesis_done = false;

        // Create channel for streaming chunks
        let text = self.text.clone();
        let length_scale = self.speed_control.get_length_scale();
        let (tx, rx) = mpsc::channel();
        self.chunk_rx = Some(rx);

        // Spawn background synthesis thread — sends chunks as each sentence completes
        thread::spawn(move || {
            let _ = tts_engine::synthesize_streaming(&text, &voice, length_scale, tx);
        });
    }

    /// Handle the Stop button click.
    pub fn on_stop_clicked(&mut self) {
        self.audio_player.stop();
        self.text_tracker.reset();
        self.current_highlight = None;
        self.status = AppStatus::Idle;
        self.speed_control.set_adjustable(true);
        self.chunk_rx = None;
        self.synthesis_done = false;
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
    }

    /// Dismiss an error and return to Idle.
    pub fn dismiss_error(&mut self) {
        if matches!(self.status, AppStatus::Error { .. }) {
            self.status = AppStatus::Idle;
            self.speed_control.set_adjustable(true);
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
                    self.status = AppStatus::Idle;
                    self.speed_control.set_adjustable(true);
                    self.chunk_rx = None;
                }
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
        if matches!(self.status, AppStatus::Playing | AppStatus::Synthesizing { .. }) {
            self.on_stop_clicked();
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
                        return;
                    }

                    // Add segment to tracker
                    self.text_tracker.append_segment(segment);
                }
                StreamingChunk::Done => {
                    self.synthesis_done = true;
                    // If we never got any chunks (still synthesizing), go idle
                    if matches!(self.status, AppStatus::Synthesizing { .. }) {
                        self.status = AppStatus::Idle;
                        self.speed_control.set_adjustable(true);
                        self.chunk_rx = None;
                    }
                }
                StreamingChunk::Error(e) => {
                    // If still synthesizing (no audio started), treat as fatal
                    if matches!(self.status, AppStatus::Synthesizing { .. }) {
                        self.status = AppStatus::Error { message: e };
                        self.speed_control.set_adjustable(true);
                        self.chunk_rx = None;
                        return;
                    }
                    // If already playing, continue — audio already queued keeps playing
                }
            }
        }
    }
}
