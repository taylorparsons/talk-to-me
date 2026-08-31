use crate::models::AudioBuffer;
use anyhow::{Context, Result};
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// Audio player that plays synthesized WAV audio through the system audio output.
/// Supports streaming: chunks can be appended sequentially and play without gaps.
pub struct AudioPlayer {
    _stream: Option<OutputStream>,
    stream_handle: Option<OutputStreamHandle>,
    sink: Option<Sink>,
    chunk_end_positions: Vec<Duration>,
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
            chunk_end_positions: Vec::new(),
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
        self.chunk_end_positions.clear();
        self.playing.store(false, Ordering::SeqCst);

        let stream_handle = self
            .stream_handle
            .as_ref()
            .context("Audio output not available")?;

        let sink = Sink::try_new(stream_handle).context("Failed to create audio sink")?;
        self.sink = Some(sink);
        self.chunk_end_positions.clear();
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
        let duration = source
            .total_duration()
            .context("WAV audio chunk did not report its duration")?;
        let prior_end = self
            .chunk_end_positions
            .last()
            .copied()
            .unwrap_or(Duration::ZERO);
        self.chunk_end_positions.push(prior_end + duration);
        sink.append(source);

        Ok(())
    }

    /// Stop playback immediately.
    pub fn stop(&mut self) {
        if let Some(sink) = self.sink.take() {
            sink.stop();
        }
        self.chunk_end_positions.clear();
        self.playing.store(false, Ordering::SeqCst);
    }

    /// Pause the active stream without discarding queued audio.
    pub fn pause(&mut self) {
        if let Some(sink) = &self.sink {
            if !sink.is_paused() {
                sink.pause();
            }
        }
    }

    /// Resume a previously paused stream from its current position.
    pub fn resume(&mut self) {
        if let Some(sink) = &self.sink {
            if sink.is_paused() {
                sink.play();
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

    /// Get the current media position reported by the sink, accumulated across WAV chunks.
    pub fn get_playback_position(&self) -> Duration {
        let Some(sink) = &self.sink else {
            return Duration::ZERO;
        };

        // `Sink::get_pos` is relative to the source currently playing. Pair it
        // with the queue length to add durations of already-consumed chunks.
        // Retry once if a source boundary is crossed between the two reads.
        for _ in 0..2 {
            let remaining_before = sink.len();
            // Rodio reports output-clock time for the current source. Convert
            // it back to the source-media timeline used by TimedSegment.
            let position_in_chunk = sink.get_pos().mul_f32(sink.speed());
            let remaining_after = sink.len();
            if remaining_before == remaining_after {
                let completed = self
                    .chunk_end_positions
                    .len()
                    .saturating_sub(remaining_after);
                let completed_duration = completed
                    .checked_sub(1)
                    .and_then(|index| self.chunk_end_positions.get(index))
                    .copied()
                    .unwrap_or(Duration::ZERO);
                return completed_duration + position_in_chunk;
            }
        }

        Duration::ZERO
    }
}

impl Default for AudioPlayer {
    fn default() -> Self {
        // Try to create with audio, fall back to a dummy player if no audio device
        Self::new().unwrap_or(Self {
            _stream: None,
            stream_handle: None,
            sink: None,
            chunk_end_positions: Vec::new(),
            playing: Arc::new(AtomicBool::new(false)),
        })
    }
}

// SAFETY: AudioPlayer is always accessed behind a Mutex, guaranteeing exclusive access.
// The non-Send types (OutputStream from cpal) are never concurrently accessed.
// This is required to share AppState between the GUI thread and the HTTP server thread.
unsafe impl Send for AudioPlayer {}
unsafe impl Sync for AudioPlayer {}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::buffer::SamplesBuffer;

    #[test]
    fn playback_position_comes_from_audio_consumed_by_the_sink() {
        let (sink, mut output) = Sink::new_idle();
        sink.append(SamplesBuffer::new(1, 1_000, vec![0.0_f32; 2_000]));

        let player = AudioPlayer {
            _stream: None,
            stream_handle: None,
            sink: Some(sink),
            chunk_end_positions: vec![Duration::from_secs(2)],
            playing: Arc::new(AtomicBool::new(true)),
        };

        for _ in 0..1_000 {
            let _ = output.next();
        }

        let position = player.get_playback_position();
        assert!(position >= Duration::from_millis(900));
        assert!(position <= Duration::from_millis(1_100));
    }

    #[test]
    fn playback_position_tracks_media_after_a_paused_speed_change() {
        let (sink, mut output) = Sink::new_idle();
        sink.append(SamplesBuffer::new(1, 1_000, vec![0.0_f32; 5_000]));

        let mut player = AudioPlayer {
            _stream: None,
            stream_handle: None,
            sink: Some(sink),
            chunk_end_positions: vec![Duration::from_secs(5)],
            playing: Arc::new(AtomicBool::new(true)),
        };

        for _ in 0..1_000 {
            let _ = output.next();
        }
        player.pause();
        player.set_speed(2.0);
        player.resume();
        // At 2x, the output device consumes 2,000 source samples per wall second.
        for _ in 0..2_000 {
            let _ = output.next();
        }

        let position = player.get_playback_position();
        assert!(
            position >= Duration::from_millis(2_800),
            "position was {position:?}"
        );
        assert!(
            position <= Duration::from_millis(3_200),
            "position was {position:?}"
        );
    }
}
