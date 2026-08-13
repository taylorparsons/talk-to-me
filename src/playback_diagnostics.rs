use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

static LAST_RUN_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartMode {
    Beginning,
    SelectedSentence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureKind {
    StartFailed,
    Timeout,
    WavRead,
    WavDecode,
    WavDuration,
    NonzeroExit,
    WaitFailed,
    PartialOutput,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FinishReason {
    Completed,
    ManualStop,
    ExternalPreempt,
    SentenceRestart,
    SynthesisFailed,
    AudioQueueFailed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SynthesisOutcome {
    Success,
    Failed,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlaybackEvent {
    AppStarted {
        run_id: RunId,
        process_id: u32,
    },
    RunStarted {
        run_id: RunId,
        document_bytes: usize,
        document_chars: usize,
        fingerprint: u64,
        expected_segments: usize,
        voice: String,
        length_scale: f32,
        start_mode: StartMode,
    },
    PiperStarted {
        run_id: RunId,
        process_id: u32,
        expected_segments: usize,
    },
    SegmentReady {
        run_id: RunId,
        segment_index: usize,
        expected_segments: usize,
        span_start: usize,
        span_end: usize,
        wav_bytes: usize,
        duration_ms: u128,
        cumulative_ms: u128,
    },
    SegmentQueued {
        run_id: RunId,
        queued_segments: usize,
        span_start: usize,
        span_end: usize,
    },
    PiperFailed {
        run_id: RunId,
        kind: FailureKind,
        produced_segments: usize,
        expected_segments: usize,
        status_code: Option<i32>,
    },
    SynthesisFinished {
        run_id: RunId,
        produced_segments: usize,
        expected_segments: usize,
        outcome: SynthesisOutcome,
    },
    PlaybackPaused {
        run_id: RunId,
    },
    PlaybackResumed {
        run_id: RunId,
    },
    SpeedChanged {
        run_id: RunId,
        length_scale: f32,
        playback_rate: f32,
    },
    RunFinished {
        run_id: RunId,
        reason: FinishReason,
        produced_segments: usize,
        queued_segments: usize,
        expected_segments: usize,
    },
}

pub fn format_event_at(event: &PlaybackEvent, timestamp_ms: u128) -> String {
    let mut line = format!(
        "[playback] ts_ms={timestamp_ms} run_id={} event={}",
        event.run_id().0,
        event.name()
    );

    match event {
        PlaybackEvent::AppStarted { process_id, .. } => {
            line.push_str(&format!(" process_id={process_id}"));
        }
        PlaybackEvent::RunStarted {
            document_bytes,
            document_chars,
            fingerprint,
            expected_segments,
            voice,
            length_scale,
            start_mode,
            ..
        } => line.push_str(&format!(
            " document_bytes={document_bytes} document_chars={document_chars} \
             fingerprint={fingerprint:016x} expected_segments={expected_segments} voice={} \
             length_scale={length_scale:.3} start_mode={}",
            escape_value(voice),
            match start_mode {
                StartMode::Beginning => "beginning",
                StartMode::SelectedSentence => "selected_sentence",
            }
        )),
        PlaybackEvent::PiperStarted {
            process_id,
            expected_segments,
            ..
        } => line.push_str(&format!(
            " process_id={process_id} expected_segments={expected_segments}"
        )),
        PlaybackEvent::SegmentReady {
            segment_index,
            expected_segments,
            span_start,
            span_end,
            wav_bytes,
            duration_ms,
            cumulative_ms,
            ..
        } => line.push_str(&format!(
            " segment_index={segment_index} expected_segments={expected_segments} \
             span_start={span_start} span_end={span_end} wav_bytes={wav_bytes} \
             duration_ms={duration_ms} cumulative_ms={cumulative_ms}"
        )),
        PlaybackEvent::SegmentQueued {
            queued_segments,
            span_start,
            span_end,
            ..
        } => line.push_str(&format!(
            " queued_segments={queued_segments} span_start={span_start} span_end={span_end}"
        )),
        PlaybackEvent::PiperFailed {
            kind,
            produced_segments,
            expected_segments,
            status_code,
            ..
        } => {
            line.push_str(&format!(
                " kind={} produced_segments={produced_segments} expected_segments={expected_segments}",
                kind.as_str()
            ));
            if let Some(status_code) = status_code {
                line.push_str(&format!(" status_code={status_code}"));
            }
        }
        PlaybackEvent::SynthesisFinished {
            produced_segments,
            expected_segments,
            outcome,
            ..
        } => line.push_str(&format!(
            " produced_segments={produced_segments} expected_segments={expected_segments} outcome={}",
            outcome.as_str()
        )),
        PlaybackEvent::PlaybackPaused { .. } | PlaybackEvent::PlaybackResumed { .. } => {}
        PlaybackEvent::SpeedChanged {
            length_scale,
            playback_rate,
            ..
        } => line.push_str(&format!(
            " length_scale={length_scale:.3} playback_rate={playback_rate:.3}"
        )),
        PlaybackEvent::RunFinished {
            reason,
            produced_segments,
            queued_segments,
            expected_segments,
            ..
        } => line.push_str(&format!(
            " reason={} produced_segments={produced_segments} queued_segments={queued_segments} \
             expected_segments={expected_segments}",
            reason.as_str()
        )),
    }

    line
}

fn escape_value(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'(' | b')') {
            escaped.push(byte as char);
        } else {
            escaped.push_str(&format!("%{byte:02X}"));
        }
    }
    escaped
}

impl PlaybackEvent {
    pub fn run_id(&self) -> RunId {
        match self {
            PlaybackEvent::AppStarted { run_id, .. }
            | PlaybackEvent::RunStarted { run_id, .. }
            | PlaybackEvent::PiperStarted { run_id, .. }
            | PlaybackEvent::SegmentReady { run_id, .. }
            | PlaybackEvent::SegmentQueued { run_id, .. }
            | PlaybackEvent::PiperFailed { run_id, .. }
            | PlaybackEvent::SynthesisFinished { run_id, .. }
            | PlaybackEvent::PlaybackPaused { run_id }
            | PlaybackEvent::PlaybackResumed { run_id }
            | PlaybackEvent::SpeedChanged { run_id, .. }
            | PlaybackEvent::RunFinished { run_id, .. } => *run_id,
        }
    }

    fn name(&self) -> &'static str {
        match self {
            PlaybackEvent::AppStarted { .. } => "app_started",
            PlaybackEvent::RunStarted { .. } => "run_started",
            PlaybackEvent::PiperStarted { .. } => "piper_started",
            PlaybackEvent::SegmentReady { .. } => "segment_ready",
            PlaybackEvent::SegmentQueued { .. } => "segment_queued",
            PlaybackEvent::PiperFailed { .. } => "piper_failed",
            PlaybackEvent::SynthesisFinished { .. } => "synthesis_finished",
            PlaybackEvent::PlaybackPaused { .. } => "playback_paused",
            PlaybackEvent::PlaybackResumed { .. } => "playback_resumed",
            PlaybackEvent::SpeedChanged { .. } => "speed_changed",
            PlaybackEvent::RunFinished { .. } => "run_finished",
        }
    }
}

impl FailureKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            FailureKind::StartFailed => "start_failed",
            FailureKind::Timeout => "timeout",
            FailureKind::WavRead => "wav_read",
            FailureKind::WavDecode => "wav_decode",
            FailureKind::WavDuration => "wav_duration",
            FailureKind::NonzeroExit => "nonzero_exit",
            FailureKind::WaitFailed => "wait_failed",
            FailureKind::PartialOutput => "partial_output",
        }
    }
}

impl FinishReason {
    fn as_str(self) -> &'static str {
        match self {
            FinishReason::Completed => "completed",
            FinishReason::ManualStop => "manual_stop",
            FinishReason::ExternalPreempt => "external_preempt",
            FinishReason::SentenceRestart => "sentence_restart",
            FinishReason::SynthesisFailed => "synthesis_failed",
            FinishReason::AudioQueueFailed => "audio_queue_failed",
        }
    }
}

impl SynthesisOutcome {
    fn as_str(self) -> &'static str {
        match self {
            SynthesisOutcome::Success => "success",
            SynthesisOutcome::Failed => "failed",
        }
    }
}

pub trait DiagnosticSink: Send + Sync {
    fn record(&self, event: &PlaybackEvent);
}

struct StderrSink;

impl DiagnosticSink for StderrSink {
    fn record(&self, event: &PlaybackEvent) {
        eprintln!("{}", format_event_at(event, timestamp_ms()));
    }
}

#[derive(Clone)]
pub struct Diagnostics {
    sink: Arc<dyn DiagnosticSink>,
}

impl Diagnostics {
    pub fn new(sink: Arc<dyn DiagnosticSink>) -> Self {
        Self { sink }
    }

    pub fn stderr() -> Self {
        Self::new(Arc::new(StderrSink))
    }

    pub fn record(&self, event: &PlaybackEvent) {
        self.sink.record(event);
    }
}

pub fn next_run_id() -> RunId {
    let time_based = timestamp_ms().min(u64::MAX as u128 / 1_000) as u64 * 1_000;
    loop {
        let previous = LAST_RUN_ID.load(Ordering::Relaxed);
        let next = time_based.max(previous.saturating_add(1));
        if LAST_RUN_ID
            .compare_exchange_weak(previous, next, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
        {
            return RunId(next);
        }
    }
}

pub fn document_fingerprint(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

fn timestamp_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

pub struct RunDiagnostics {
    run_id: RunId,
    expected_segments: usize,
    produced_segments: usize,
    queued_segments: usize,
    synthesis_failed: bool,
    finished: bool,
}

impl RunDiagnostics {
    pub fn new(run_id: RunId, expected_segments: usize) -> Self {
        Self {
            run_id,
            expected_segments,
            produced_segments: 0,
            queued_segments: 0,
            synthesis_failed: false,
            finished: false,
        }
    }

    pub fn run_id(&self) -> RunId {
        self.run_id
    }

    pub fn note_produced(&mut self) {
        self.produced_segments += 1;
    }

    pub fn note_queued(&mut self) {
        self.queued_segments += 1;
    }

    pub fn queued_segments(&self) -> usize {
        self.queued_segments
    }

    pub fn note_synthesis_failure(&mut self) {
        self.synthesis_failed = true;
    }

    pub fn finish(&mut self, requested_reason: FinishReason) -> Option<PlaybackEvent> {
        if self.finished {
            return None;
        }
        self.finished = true;
        let reason = if requested_reason == FinishReason::Completed && self.synthesis_failed {
            FinishReason::SynthesisFailed
        } else {
            requested_reason
        };
        Some(PlaybackEvent::RunFinished {
            run_id: self.run_id,
            reason,
            produced_segments: self.produced_segments,
            queued_segments: self.queued_segments,
            expected_segments: self.expected_segments,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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

    #[test]
    fn run_started_is_one_metadata_only_line() {
        let event = PlaybackEvent::RunStarted {
            run_id: RunId(42),
            document_bytes: 321,
            document_chars: 300,
            fingerprint: 0x0123_abcd,
            expected_segments: 7,
            voice: "Amy\nprivate\tvoice".to_string(),
            length_scale: 0.9,
            start_mode: StartMode::Beginning,
        };

        let line = format_event_at(&event, 123);

        assert!(line.starts_with("[playback] ts_ms=123 run_id=42 event=run_started "));
        assert!(line.contains("document_bytes=321"));
        assert!(line.contains("document_chars=300"));
        assert!(line.contains("fingerprint=000000000123abcd"));
        assert!(line.contains("expected_segments=7"));
        assert!(line.contains("voice=Amy%0Aprivate%09voice"));
        assert!(line.contains("length_scale=0.900"));
        assert!(line.contains("start_mode=beginning"));
        assert!(!line.contains('\n'));
        assert!(!line.contains('\t'));
        assert!(!line.contains("private sample that must never be logged"));
    }

    #[test]
    fn diagnostics_records_the_typed_event_in_the_configured_sink() {
        let sink = Arc::new(RecordingSink::default());
        let diagnostics = Diagnostics::new(sink.clone());
        let event = PlaybackEvent::AppStarted {
            run_id: RunId(99),
            process_id: 1234,
        };

        diagnostics.record(&event);

        assert_eq!(sink.events.lock().unwrap().as_slice(), &[event]);
    }

    #[test]
    fn synthesis_failure_becomes_the_single_natural_finish_reason() {
        let mut run = RunDiagnostics::new(RunId(7), 3);
        run.note_produced();
        run.note_queued();
        run.note_synthesis_failure();

        let first = run.finish(FinishReason::Completed);
        let second = run.finish(FinishReason::Completed);

        assert_eq!(
            first,
            Some(PlaybackEvent::RunFinished {
                run_id: RunId(7),
                reason: FinishReason::SynthesisFailed,
                produced_segments: 1,
                queued_segments: 1,
                expected_segments: 3,
            })
        );
        assert_eq!(second, None);
    }

    #[test]
    fn document_fingerprint_is_stable_without_containing_the_document() {
        let first = document_fingerprint("private sample");
        let same = document_fingerprint("private sample");
        let different = document_fingerprint("another sample");

        assert_eq!(first, same);
        assert_ne!(first, different);
        assert!(!format!("{first:016x}").contains("private sample"));
    }
}
