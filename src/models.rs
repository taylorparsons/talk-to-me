use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

/// Quality level of a voice model.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quality {
    Low,
    Medium,
    High,
}

impl std::fmt::Display for Quality {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Quality::Low => write!(f, "Low"),
            Quality::Medium => write!(f, "Medium"),
            Quality::High => write!(f, "High"),
        }
    }
}

/// Information about a discovered voice model.
#[derive(Clone, Debug)]
pub struct VoiceInfo {
    pub name: String,
    pub language: String,
    pub quality: Quality,
    pub model_path: PathBuf,
    pub config_path: PathBuf,
}

impl std::fmt::Display for VoiceInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({}, {})", self.name, self.language, self.quality)
    }
}

/// Application status enum for state machine.
#[derive(Clone, Debug, PartialEq)]
pub enum AppStatus {
    Idle,
    Synthesizing { progress_text: String },
    Playing,
    Paused,
    Error { message: String },
}

/// A byte-offset range identifying a segment of the input text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextSpan {
    pub start: usize,
    pub end: usize,
}

/// A segment of text with its corresponding audio timing.
#[derive(Clone, Debug)]
pub struct TimedSegment {
    pub text: String,
    pub span: TextSpan,
    pub start_time: Duration,
    pub end_time: Duration,
}

/// Raw audio buffer from synthesis.
#[derive(Clone, Debug)]
pub struct AudioBuffer {
    pub data: Vec<u8>,
    pub sample_rate: u32,
    pub channels: u16,
}

/// Combined output from synthesis: audio data plus timing information.
#[derive(Clone, Debug)]
pub struct SynthesisResult {
    pub audio: AudioBuffer,
    pub segments: Vec<TimedSegment>,
}

/// Streaming chunk sent from the synthesis thread as each sentence is synthesized.
pub enum StreamingChunk {
    /// A sentence has been synthesized — here's its audio and timing.
    SentenceReady {
        audio: AudioBuffer,
        segment: TimedSegment,
    },
    /// All synthesis is complete.
    Done,
    /// An error occurred (non-fatal for already-played sentences).
    Error(String),
}

/// Speech rate configuration mapped to Piper's --length-scale parameter.
/// length_scale < 1.0 = faster speech, > 1.0 = slower speech, 1.0 = default.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpeedSettings {
    pub length_scale: f32,
}

impl SpeedSettings {
    pub const MIN: f32 = 0.5;
    pub const MAX: f32 = 2.0;
    pub const DEFAULT: f32 = 1.0;

    /// Returns the effective speech rate as a user-friendly multiplier.
    /// length_scale 0.5 → 2.0, length_scale 2.0 → 0.5
    pub fn display_speed_multiplier(&self) -> f32 {
        1.0 / self.length_scale
    }

    /// Clamp a value to the valid [MIN, MAX] range.
    pub fn clamp(value: f32) -> f32 {
        value.clamp(Self::MIN, Self::MAX)
    }
}

impl Default for SpeedSettings {
    fn default() -> Self {
        Self {
            length_scale: Self::DEFAULT,
        }
    }
}
