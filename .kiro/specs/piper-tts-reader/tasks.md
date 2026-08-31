# Implementation Plan: Piper TTS Reader

## Overview

This plan implements a Rust macOS desktop application using eframe/egui for GUI, rodio for audio playback, and Piper CLI as a subprocess for TTS synthesis. The implementation proceeds from core data models and utilities outward through each component, wiring everything together into the final application.

## Tasks

- [x] 1. Set up project structure and core data models
  - [x] 1.1 Initialize Cargo project and define dependencies
    - Create `Cargo.toml` with dependencies: `eframe`, `egui`, `rodio`, `serde`, `serde_json`, `anyhow`, `proptest` (dev)
    - Create `src/main.rs` with a minimal eframe app skeleton that opens a window
    - Create module files: `src/models.rs`, `src/voice_manager.rs`, `src/tts_engine.rs`, `src/audio_player.rs`, `src/text_tracker.rs`, `src/speed_control.rs`, `src/app_state.rs`, `src/gui.rs`
    - _Requirements: 8.2_

  - [x] 1.2 Implement core data models and enums
    - In `src/models.rs`, define: `VoiceInfo`, `Quality`, `AppStatus`, `AudioBuffer`, `TextSpan`, `TimedSegment`, `SynthesisResult`, `SpeedSettings`
    - Implement `SpeedSettings` with `MIN`, `MAX`, `DEFAULT` constants, `clamp()`, and `display_speed_multiplier()` methods
    - Implement `Default` trait for `SpeedSettings` returning `length_scale = 1.0`
    - Derive `Clone`, `Debug`, `Serialize`, `Deserialize` where appropriate
    - _Requirements: 7.1, 7.5_

  - [ ]* 1.3 Write property tests for SpeedSettings and data models
    - **Property 8: Length_Scale clamping invariant**
    - **Property 7: Speed multiplier display correctness**
    - **Validates: Requirements 7.2, 7.5**

- [x] 2. Implement Speed Control and configuration persistence
  - [x] 2.1 Implement SpeedControl component
    - In `src/speed_control.rs`, implement `SpeedControl` struct with `get_length_scale()`, `set_length_scale()`, `get_display_label()`, `is_adjustable()` methods
    - Implement clamping logic so any input is constrained to [0.5, 2.0]
    - Implement display label formatting as `"{multiplier:.1}x"` where multiplier = 1.0 / length_scale
    - Add `set_adjustable(bool)` to control whether the slider is interactive (disabled during playback)
    - _Requirements: 7.1, 7.2, 7.3, 7.4, 7.5_

  - [x] 2.2 Implement settings persistence (load/save config file)
    - Define a `Settings` struct with `length_scale: f32` field, derive `Serialize`/`Deserialize`
    - Implement `save()` to write JSON to `~/.config/piper-reader/settings.json`, creating parent directories if needed
    - Implement `load()` to read and parse the config file; return `SpeedSettings::DEFAULT` if missing or invalid
    - _Requirements: 7.6, 7.7_

  - [ ]* 2.3 Write property test for speed setting persistence round-trip
    - **Property 9: Speed setting persistence round-trip**
    - **Validates: Requirement 7.6**

- [x] 3. Implement Voice Manager
  - [x] 3.1 Implement voice discovery from filesystem
    - In `src/voice_manager.rs`, implement `discover_voices(models_dir: &Path) -> Vec<VoiceInfo>`
    - Scan directory for `.onnx` files, look for matching `.onnx.json` config files (same stem + `.onnx.json`)
    - Parse JSON config to extract name, language, quality fields
    - Skip entries with missing or unparseable `.json` files
    - Return empty `Vec` if directory doesn't exist or is unreadable
    - _Requirements: 2.1, 2.2, 2.3, 2.5, 2.6_

  - [ ]* 3.2 Write property test for voice model pairing correctness
    - **Property 2: Voice model pairing correctness**
    - **Validates: Requirements 2.2, 2.6**

- [x] 4. Implement sentence splitting and timing data generation
  - [x] 4.1 Implement sentence splitter
    - Create `src/text_tracker.rs` with a `split_sentences(text: &str) -> Vec<TextSpan>` function
    - Split at punctuation boundaries (`.`, `!`, `?`, `\n`), including the delimiter in the preceding sentence
    - Exclude empty segments from consecutive delimiters or leading/trailing whitespace
    - Return byte-offset spans for each sentence in the original text
    - _Requirements: 10.1, 10.6_

  - [ ]* 4.2 Write property test for sentence splitting and text reconstruction
    - **Property 11: Sentence splitting and text reconstruction**
    - **Validates: Requirements 10.1, 10.6**

  - [x] 4.3 Implement fallback timing estimation
    - In `src/text_tracker.rs`, implement `estimate_timing(spans: &[TextSpan], text: &str, total_duration: Duration) -> Vec<TimedSegment>`
    - Assign each sentence a duration proportional to its character count relative to total character count
    - Ensure first segment starts at zero, segments are contiguous, and last segment ends at total_duration
    - _Requirements: 6.5, 10.2, 10.3_

  - [ ]* 4.4 Write property tests for timing data
    - **Property 6: Fallback timing estimation proportionality**
    - **Property 12: TimedSegment structural integrity**
    - **Validates: Requirements 6.5, 10.2, 10.3**

- [x] 5. Implement Text Position Tracker (lookup logic)
  - [x] 5.1 Implement TextPositionTracker with binary search lookup
    - In `src/text_tracker.rs`, implement `TextPositionTracker` struct with `load_timing_data()`, `update(position: Duration) -> Option<TextSpan>`, `reset()`, `get_current_segment_index()` methods
    - Use binary search over the sorted `TimedSegment` list to find the segment where `start_time <= position < end_time`
    - Return `None` if position is before first segment's start or at/after last segment's end
    - _Requirements: 6.1, 6.4, 10.4, 10.5_

  - [ ]* 5.2 Write property test for playback position to segment lookup
    - **Property 5: Playback position to segment lookup correctness**
    - **Validates: Requirements 6.1, 6.4, 10.4, 10.5**

- [x] 6. Checkpoint - Core utilities validated
  - Ensure all tests pass, ask the user if questions arise.

- [x] 7. Implement TTS Engine
  - [x] 7.1 Implement Piper CLI availability check and subprocess invocation
    - In `src/tts_engine.rs`, implement `is_piper_available(path: &Path) -> bool` to check binary existence and execute permission
    - Implement `get_piper_path() -> PathBuf` to locate the Piper binary (check common paths or config)
    - Implement `synthesize_with_timing(text: &str, voice: &VoiceInfo, length_scale: f32) -> Result<SynthesisResult>` which:
      - Validates text is non-empty/non-whitespace, rejects otherwise
      - Splits text into sentences using the sentence splitter
      - Spawns Piper CLI with `--model`, `--config`, `--length-scale`, `--output-raw` arguments
      - Pipes text via stdin, captures WAV from stdout and stderr for errors
      - Assembles individual sentence audio into a combined `AudioBuffer`
      - Builds `TimedSegment` list from cumulative durations (or falls back to estimation)
      - Handles timeout (60s), non-zero exit codes, and missing binary errors
    - _Requirements: 1.3, 4.1, 4.2, 4.3, 4.5, 4.6, 4.7, 9.1, 9.2, 9.3_

  - [ ]* 7.2 Write property test for whitespace-only input rejection
    - **Property 1: Whitespace-only input rejection**
    - **Validates: Requirement 1.3**

  - [ ]* 7.3 Write property test for CLI invocation argument correctness
    - **Property 3: CLI invocation argument correctness**
    - **Validates: Requirements 3.2, 4.1, 4.2, 4.3**

  - [ ]* 7.4 Write property test for synthesis result completeness
    - **Property 4: Synthesis result completeness**
    - **Validates: Requirements 4.5, 10.6**

  - [ ]* 7.5 Write property test for error propagation with stderr truncation
    - **Property 13: Error propagation with stderr truncation**
    - **Validates: Requirements 4.6, 8.5, 9.2**

- [x] 8. Implement Audio Player
  - [x] 8.1 Implement audio playback with rodio
    - In `src/audio_player.rs`, implement `AudioPlayer` struct wrapping rodio's `OutputStream` and `Sink`
    - Implement `play(audio: AudioBuffer) -> Result<()>` to decode WAV data and begin streaming
    - Implement `stop()` to halt playback immediately
    - Implement `is_playing() -> bool` to report playback state
    - Implement `get_playback_position() -> Duration` using `Instant::now()` offset from play start time
    - Handle errors: unavailable audio device, invalid WAV data
    - _Requirements: 5.1, 5.2, 5.3, 5.4, 5.5, 5.6_

- [x] 9. Implement Application State Machine
  - [x] 9.1 Implement AppState with state transitions and background synthesis
    - In `src/app_state.rs`, implement `AppState` struct holding current text, selected voice, speed control, playback state, and text tracker
    - Implement state enum matching `AppStatus` (Idle, Synthesizing, Playing, Error)
    - Implement `on_play_clicked()`: validate text non-empty, check Piper available, transition to Synthesizing, spawn background thread for synthesis
    - Implement `on_stop_clicked()`: stop audio player, reset tracker, transition to Idle
    - Implement `on_voice_selected()`, `on_speed_changed()`
    - Implement `update()` method called each frame: poll audio player position, update text tracker, detect playback completion
    - Implement `dismiss_error()` to transition Error→Idle
    - Enforce valid state transitions only (Idle→Synthesizing, Synthesizing→Playing, Synthesizing→Error, Playing→Idle, Playing→Error, Error→Idle)
    - _Requirements: 8.1, 8.2, 8.3, 8.4, 8.5, 8.6, 8.7, 1.3, 5.3, 5.4_

  - [ ]* 9.2 Write property test for state machine validity invariant
    - **Property 10: State machine validity invariant**
    - **Validates: Requirement 8.1**

- [x] 10. Implement GUI Layer
  - [x] 10.1 Implement egui-based GUI with all controls
    - In `src/gui.rs`, implement the eframe `App` trait for the main application struct
    - Render multi-line text area (max 100,000 characters) with input length enforcement
    - Render voice dropdown populated from `VoiceManager` results, with default selection of first voice
    - Render speed slider (0.5–2.0 range, step 0.1) with multiplier label, disabled during playback
    - Render Play/Stop buttons based on current state
    - Render status display showing current `AppStatus`
    - Render read-along display: scrollable text area with highlighted `TextSpan` using background color
    - Auto-scroll to keep highlighted sentence visible
    - Show error messages with dismiss button in Error state
    - Show "no voices available" message when voice list is empty
    - _Requirements: 1.1, 1.2, 1.3, 1.4, 2.3, 2.4, 3.1, 3.2, 3.3, 6.2, 6.3, 6.6, 7.1, 7.2, 7.3, 7.4, 8.7, 9.1_

- [x] 11. Checkpoint - All components implemented
  - Ensure all tests pass, ask the user if questions arise.

- [x] 12. Integration and wiring
  - [x] 12.1 Wire all components together in main.rs
    - In `src/main.rs`, initialize eframe with native options (window title, size)
    - On startup: load settings, discover voices, check Piper availability
    - Create `AppState` with all components wired together
    - Connect GUI events to `AppState` methods
    - Implement the frame update loop: call `app_state.update()` each frame to poll playback and update highlights
    - Handle graceful shutdown (stop any in-progress synthesis/playback)
    - _Requirements: 2.1, 7.6, 7.7, 8.2, 9.3_

  - [ ]* 12.2 Write integration tests for end-to-end synthesis flow
    - Test: valid text + voice → SynthesisResult with non-empty audio and correct timing segments
    - Test: empty/whitespace text → rejection without Piper invocation
    - Test: speed setting persists across save/load cycle
    - Test: state transitions follow valid paths through a full play cycle
    - _Requirements: 1.3, 4.5, 7.6, 8.1_

- [x] 13. Final checkpoint - Ensure all tests pass
  - Ensure all tests pass, ask the user if questions arise.

## Notes

- Tasks marked with `*` are optional and can be skipped for faster MVP
- Each task references specific requirements for traceability
- Checkpoints ensure incremental validation
- Property tests validate universal correctness properties from the design document
- Unit tests validate specific examples and edge cases
- The Piper CLI binary must be installed separately for integration tests to pass
- All code uses Rust with the crates specified in the design (eframe, egui, rodio, serde, serde_json, anyhow, proptest)

## Task Dependency Graph

```json
{
  "waves": [
    { "id": 0, "tasks": ["1.1"] },
    { "id": 1, "tasks": ["1.2"] },
    { "id": 2, "tasks": ["1.3", "2.1", "3.1", "4.1"] },
    { "id": 3, "tasks": ["2.2", "3.2", "4.2", "4.3"] },
    { "id": 4, "tasks": ["2.3", "4.4", "5.1"] },
    { "id": 5, "tasks": ["5.2", "7.1", "8.1"] },
    { "id": 6, "tasks": ["7.2", "7.3", "7.4", "7.5", "9.1"] },
    { "id": 7, "tasks": ["9.2", "10.1"] },
    { "id": 8, "tasks": ["12.1"] },
    { "id": 9, "tasks": ["12.2"] }
  ]
}
```
