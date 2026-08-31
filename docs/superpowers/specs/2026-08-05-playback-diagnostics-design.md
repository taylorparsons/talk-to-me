# Persistent Playback Diagnostics Design

## Goal

Make the next early playback termination diagnosable after it happens and after the app is relaunched, without persisting the document being read.

## Privacy contract

Diagnostics are metadata-only. They may include a run identifier, timestamps, document byte and character counts, a non-plaintext fingerprint, sentence offsets, expected and completed segment counts, WAV byte counts and durations, playback speed, process status, and categorized failure codes. They must not contain document text, sentence previews, excerpts, or arbitrary Piper stderr that could echo input.

The existing LaunchAgent routes stderr to `/tmp/piper-reader.err`; the app will continue using that deployed path. Relaunching must append a new startup and playback trace without deleting earlier evidence.

## Architecture

Add a focused `playback_diagnostics` module with three responsibilities:

1. Allocate a monotonic run identifier for each playback start.
2. Format one-line, machine-searchable diagnostic events with a Unix-millisecond timestamp, run identifier, event name, and explicitly supplied metadata fields.
3. Emit the formatted line to stderr.

`AppState` owns the active run identifier because it decides when playback begins, pauses, resumes, is preempted, is manually stopped, or completes. It passes the identifier into the synthesis entry point. `tts_engine` records the Piper boundary: process start, each successfully decoded segment, categorized failure, and synthesis completion. `AppState` records successful audio queueing, observed synthesis errors even after audio has begun, and the final playback outcome.

No logging occurs in the per-frame rendering path. Segment events occur once per synthesized sentence; state events occur only on transitions.

## Event model

Every event begins with `[playback]` and includes `ts_ms`, `run_id`, and `event`. Values are single-line and control characters are escaped.

Required events are:

- `run_started`: document byte/character counts, fingerprint, expected segments, selected voice, synthesis length scale, and whether playback starts at the beginning or a selected sentence.
- `piper_started`: child process identifier and expected segment count.
- `segment_ready`: one-based segment index, expected count, full-document byte offsets, WAV byte count, segment duration, and cumulative synthesized duration.
- `segment_queued`: one-based queued count and segment offsets.
- `piper_failed`: a bounded failure category such as `timeout`, `wav_read`, `wav_decode`, `nonzero_exit`, `wait_failed`, or `partial_output`, plus non-text metadata relevant to that category.
- `synthesis_finished`: produced and expected segment counts and success/failure outcome.
- `playback_paused`, `playback_resumed`, and `speed_changed`: state-transition metadata.
- `run_finished`: one final reason such as `completed`, `manual_stop`, `external_preempt`, `sentence_restart`, `synthesis_failed`, or `audio_queue_failed`, with produced and queued counts.

A run must produce at most one `run_finished` event. A post-start synthesis error remains non-destructive to already queued audio, preserving current playback behavior, but it is retained as the pending final reason so the eventual `run_finished` event explains the early end.

## Failure handling

Logging must never panic or alter playback behavior. Formatting uses owned or borrowed metadata only; stderr write failures are ignored. Arbitrary error strings and document content are not accepted by the diagnostics API. Call sites choose a fixed failure category and numeric/status metadata.

When a playback run is replaced, the old run is finalized before its state is cleared. A confirmed sentence restart uses `sentence_restart`; extension preemption uses `external_preempt`; the Stop button uses `manual_stop`.

## Testing

Unit tests will establish the diagnostics contract before production integration:

- formatted events contain required common fields and supplied metadata;
- control characters cannot create additional log lines;
- document text is absent because the formatter accepts only typed metadata, counts, offsets, enums, and fingerprints;
- final-outcome bookkeeping emits one final outcome and retains a post-start synthesis failure until queued audio drains.

Existing playback, synchronization, pause/resume, sentence-selection, and HTTP tests must continue passing. The release build must succeed. Deployment verification must confirm that the installed binary matches the release build, the LaunchAgent is relaunched, `/status` responds, and a controlled short playback appends a complete trace to `/tmp/piper-reader.err` without including the spoken sample.
