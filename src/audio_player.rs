use crate::models::AudioBuffer;
use anyhow::{Context, Result};
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink};
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Audio player that plays synthesized WAV audio through the system audio output.
/// Supports streaming: chunks can be appended sequentially and play without gaps.
pub struct AudioPlayer {
    _stream: Option<OutputStream>,
    stream_handle: Option<OutputStreamHandle>,
    sink: Option<Sink>,
    play_start: Option<Instant>,
    paused_at: Option<Instant>,
    paused_duration: Duration,
    playing: Arc<AtomicBool>,
}

impl AudioPlayer {
    pub fn new() -> Result<Self> {
        let (stream, stream_handle) =
            OutputStream::try_default().context("Failed to open audio output device")?;

        Ok(Self {
            _stream: Some(stream),
            stream_handle: Some(stream_handle),
            sink: None,
            play_start: None,
            paused_at: None,
            paused_duration: Duration::ZERO,
            playing: Arc::new(AtomicBool::new(false)),
        })
    }

    /// Start streaming playback — creates the sink and records the start time.
    /// Call this once before appending chunks.
    pub fn start_streaming(&mut self) -> Result<()> {
        // Stop any current playback first
        if let Some(sink) = self.sink.take() {
            sink.stop();
        }
        self.play_start = None;
        self.paused_at = None;
        self.paused_duration = Duration::ZERO;
        self.playing.store(false, Ordering::SeqCst);

        let stream_handle = self
            .stream_handle
            .as_ref()
            .context("Audio output not available")?;

        let sink = Sink::try_new(stream_handle).context("Failed to create audio sink")?;
        self.sink = Some(sink);
        self.play_start = Some(Instant::now());
        self.paused_at = None;
        self.paused_duration = Duration::ZERO;
        self.playing.store(true, Ordering::SeqCst);

        Ok(())
    }

    /// Append an audio chunk to the sink. The chunk is decoded from WAV and
    /// queued for sequential playback after any previously appended chunks.
    pub fn append_chunk(&mut self, audio: AudioBuffer) -> Result<()> {
        let sink = self
            .sink
            .as_ref()
            .context("No active sink — call start_streaming() first")?;

        let cursor = Cursor::new(audio.data);
        let source = Decoder::new(cursor).context("Failed to decode WAV audio chunk")?;
        sink.append(source);

        Ok(())
    }

    /// Stop playback immediately.
    pub fn stop(&mut self) {
        if let Some(sink) = self.sink.take() {
            sink.stop();
        }
        self.play_start = None;
        self.paused_at = None;
        self.paused_duration = Duration::ZERO;
        self.playing.store(false, Ordering::SeqCst);
    }

    /// Pause the active stream without discarding queued audio.
    pub fn pause(&mut self) {
        if let Some(sink) = &self.sink {
            if !sink.is_paused() {
                sink.pause();
                self.paused_at = Some(Instant::now());
            }
        }
    }

    /// Resume a previously paused stream from its current position.
    pub fn resume(&mut self) {
        if let Some(sink) = &self.sink {
            if sink.is_paused() {
                sink.play();
                if let Some(paused_at) = self.paused_at.take() {
                    self.paused_duration += paused_at.elapsed();
                }
            }
        }
    }

    /// Change the playback rate of current and queued audio.
    pub fn set_speed(&mut self, speed: f32) {
        if let Some(sink) = &self.sink {
            sink.set_speed(speed);
        }
    }

    /// Check if audio is currently playing (sink has queued audio and is not paused).
    pub fn is_playing(&self) -> bool {
        if let Some(sink) = &self.sink {
            if sink.empty() {
                return false;
            }
            return !sink.is_paused();
        }
        false
    }

    /// Check if the sink is empty (all queued audio has been played).
    pub fn is_done(&self) -> bool {
        match &self.sink {
            Some(sink) => sink.empty(),
            None => true,
        }
    }

    /// Get the current playback position as elapsed duration since streaming started.
    pub fn get_playback_position(&self) -> Duration {
        match self.play_start {
            Some(start) => {
                let end = self.paused_at.unwrap_or_else(Instant::now);
                end.duration_since(start)
                    .saturating_sub(self.paused_duration)
            }
            None => Duration::ZERO,
        }
    }
}

impl Default for AudioPlayer {
    fn default() -> Self {
        // Try to create with audio, fall back to a dummy player if no audio device
        Self::new().unwrap_or(Self {
            _stream: None,
            stream_handle: None,
            sink: None,
            play_start: None,
            paused_at: None,
            paused_duration: Duration::ZERO,
            playing: Arc::new(AtomicBool::new(false)),
        })
    }
}

// SAFETY: AudioPlayer is always accessed behind a Mutex, guaranteeing exclusive access.
// The non-Send types (OutputStream from cpal) are never concurrently accessed.
// This is required to share AppState between the GUI thread and the HTTP server thread.
unsafe impl Send for AudioPlayer {}
unsafe impl Sync for AudioPlayer {}
