# Design Document: Piper TTS Reader

## Overview

Piper TTS Reader is a lightweight macOS desktop application built in Rust that provides a simple interface for text-to-speech using the Piper TTS engine. The app allows a user to paste text into a text area and have it read back using a selected Piper voice. The design prioritizes low memory usage and simplicity, targeting single-user personal use on macOS.

The application shells out to the Piper CLI binary for speech synthesis rather than embedding the engine directly, keeping the app's memory footprint minimal. Audio playback is handled through macOS native audio APIs via the `rodio` crate. Voice models are stored on disk and discovered at startup to populate a voice selection dropdown.

Key user-facing features beyond basic TTS include a **read-along display** that highlights the currently-spoken sentence in real time, and a **speed control slider** that adjusts speech rate via Piper's `--length-scale` parameter (lower values = faster speech, higher = slower, 1.0 = default).

## Architecture

```mermaid
graph TD
    UI[GUI Layer - egui/eframe] --> AppState[Application State]
    AppState --> VoiceManager[Voice Manager]
    AppState --> TTSEngine[TTS Engine Interface]
    AppState --> TextTracker[Text Position Tracker]
    AppState --> SpeedControl[Speed Control]
    VoiceManager --> ModelDir[Voice Models Directory]
    SpeedControl -->|length_scale| TTSEngine
    TTSEngine --> PiperCLI[Piper CLI Binary]
    PiperCLI --> WAVOutput[WAV Audio Buffer]
    PiperCLI --> PhonemeData[Phoneme/Timing Data]
    PhonemeData --> TextTracker
    WAVOutput --> AudioPlayer[Audio Playback - rodio]
    AudioPlayer --> macOSAudio[macOS Audio Output]
    AudioPlayer -->|playback position| TextTracker
    TextTracker -->|highlighted span| UI
```

## Components and Interfaces

### Component 1: GUI Layer (egui/eframe)

**Purpose**: Provides the desktop window with a minimal UI for text input, voice selection, speed control, and follow-along reading display.

```rust
interface GuiLayer {
    render_text_input() -> &str
    render_voice_dropdown(voices: &[VoiceInfo]) -> Option<&VoiceInfo>
    render_speed_slider(current: f32) -> f32
    render_playback_controls() -> PlaybackAction
    render_reading_display(text: &str, highlight: Option<TextSpan>)
    show_status(message: &str)
}
```

**Responsibilities**:
- Render a multi-line text area for pasting text
- Display a dropdown populated with available Piper voices
- Render a speed control slider (range 0.5–2.0, default 1.0) with label showing current multiplier
- Provide Play/Stop buttons for audio control
- Show status messages (loading, speaking, error states)
- During playback, display the full text with the currently-spoken sentence highlighted
- Auto-scroll the reading display to keep the highlighted portion visible
- Disable speed slider during active playback (speed change requires re-synthesis)

### Component 2: Voice Manager

**Purpose**: Discovers and manages available Piper voice models from the local filesystem.

```rust
interface VoiceManager {
    discover_voices(models_dir: &Path) -> Vec<VoiceInfo>
    get_voice_config(voice: &VoiceInfo) -> PathBuf
    get_voice_model(voice: &VoiceInfo) -> PathBuf
}
```

**Responsibilities**:
- Scan the models directory for `.onnx` model files and matching `.json` config files
- Parse voice metadata (name, language, quality) from config JSON
- Provide paths to model and config files for the TTS engine

### Component 3: TTS Engine Interface

**Purpose**: Manages interaction with the Piper CLI binary to synthesize speech from text, including extracting timing data for text synchronization.

```rust
interface TTSEngine {
    synthesize(text: &str, voice: &VoiceInfo, length_scale: f32) -> Result<SynthesisResult, TTSError>
    synthesize_with_timing(text: &str, voice: &VoiceInfo, length_scale: f32) -> Result<SynthesisResult, TTSError>
    is_piper_available() -> bool
    get_piper_path() -> PathBuf
}
```

**Responsibilities**:
- Invoke the Piper CLI as a subprocess, piping text via stdin
- Pass `--length-scale <value>` argument to control speech rate
- Capture WAV audio output from Piper's stdout
- Extract phoneme/word timing data from Piper's JSON output mode for synchronization
- Handle errors (missing binary, invalid model, synthesis failure)
- Manage subprocess lifecycle to avoid orphaned processes

### Component 4: Audio Player

**Purpose**: Plays synthesized WAV audio through the system audio output and reports current playback position.

```rust
interface AudioPlayer {
    play(audio: AudioBuffer) -> Result<(), PlaybackError>
    stop()
    is_playing() -> bool
    get_playback_position() -> Duration
}
```

**Responsibilities**:
- Decode WAV data from the TTS engine output
- Stream audio to macOS audio output via rodio
- Track and report current playback position (elapsed time) for text synchronization
- Support stopping playback mid-stream
- Clean up audio resources when done

### Component 5: Application State

**Purpose**: Coordinates the overall application state and orchestrates interactions between components.

```rust
interface AppState {
    on_play_clicked(text: &str, voice: &VoiceInfo)
    on_stop_clicked()
    on_voice_selected(voice: &VoiceInfo)
    on_speed_changed(length_scale: f32)
    get_status() -> AppStatus
    get_current_highlight() -> Option<TextSpan>
    get_speed() -> f32
}
```

**Responsibilities**:
- Hold current text content, selected voice, speed setting, and playback state
- Coordinate the synthesis-then-play pipeline
- Run TTS synthesis on a background thread to keep the UI responsive
- Manage state transitions (Idle → Synthesizing → Playing → Idle)
- Poll the text tracker each frame to update the highlighted span
- Pass current `length_scale` to the TTS engine during synthesis

### Component 6: Text Position Tracker

**Purpose**: Synchronizes audio playback position with text position to determine which sentence/word is currently being spoken.

```rust
interface TextPositionTracker {
    load_timing_data(segments: Vec<TimedSegment>)
    update(playback_position: Duration) -> Option<TextSpan>
    reset()
    get_current_segment_index() -> usize
}
```

**Responsibilities**:
- Store the sentence-to-timestamp mapping produced during synthesis
- Given the current audio playback position, determine which text segment is active
- Return the character range (TextSpan) of the active segment for highlighting
- Handle edge cases: before first segment, after last segment, paused state
- Support reset when playback stops or new text is loaded

### Component 7: Speed Control

**Purpose**: Manages the speech rate setting and maps it to Piper's `--length-scale` CLI argument.

```rust
interface SpeedControl {
    get_length_scale() -> f32
    set_length_scale(value: f32)
    get_display_label() -> String
    is_adjustable() -> bool
}
```

**Responsibilities**:
- Store the current length_scale value (default 1.0)
- Clamp values to the valid range (0.5–2.0)
- Provide a human-readable label (e.g., "1.0x", "0.7x (faster)", "1.5x (slower)")
- Report whether the slider should be interactive (disabled during playback)
- Persist the user's preferred speed setting across sessions (via simple config file)

## Data Models

### Model 1: VoiceInfo

```rust
struct VoiceInfo {
    name: String,           // Human-readable voice name (e.g., "Amy (English, Medium)")
    language: String,       // Language code (e.g., "en_US")
    quality: Quality,       // Low, Medium, High
    model_path: PathBuf,    // Path to .onnx model file
    config_path: PathBuf,   // Path to .json config file
}

enum Quality {
    Low,
    Medium,
    High,
}
```

**Validation Rules**:
- `model_path` must point to an existing `.onnx` file
- `config_path` must point to an existing `.json` file
- `name` must be non-empty

### Model 2: AppStatus

```rust
enum AppStatus {
    Idle,
    Synthesizing { progress_text: String },
    Playing { current_highlight: Option<TextSpan> },
    Error { message: String },
}
```

### Model 3: AudioBuffer

```rust
struct AudioBuffer {
    data: Vec<u8>,          // Raw WAV audio bytes
    sample_rate: u32,       // Sample rate from Piper output (typically 22050)
    channels: u16,          // Number of channels (mono = 1)
}
```

### Model 4: TextSpan

```rust
/// Represents a highlighted range in the source text (byte offsets).
struct TextSpan {
    start: usize,           // Start byte offset in the original text
    end: usize,             // End byte offset (exclusive) in the original text
}
```

### Model 5: TimedSegment

```rust
/// A segment of text with its corresponding audio timing.
struct TimedSegment {
    text: String,           // The sentence or clause text
    span: TextSpan,         // Position in the original input text
    start_time: Duration,   // Audio timestamp when this segment begins
    end_time: Duration,     // Audio timestamp when this segment ends
}
```

### Model 6: SynthesisResult

```rust
/// Combined output from synthesis: audio data plus timing information.
struct SynthesisResult {
    audio: AudioBuffer,
    segments: Vec<TimedSegment>,  // Ordered sentence segments with timing
}
```

### Model 7: SpeedSettings

```rust
/// Speech rate configuration mapped to Piper's --length-scale parameter.
/// length_scale < 1.0 = faster speech, > 1.0 = slower speech, 1.0 = default.
struct SpeedSettings {
    length_scale: f32,          // Current value (0.5–2.0, default 1.0)
}

impl SpeedSettings {
    const MIN: f32 = 0.5;      // Fastest (2x speed)
    const MAX: f32 = 2.0;      // Slowest (0.5x speed)
    const DEFAULT: f32 = 1.0;  // Normal speed

    /// Returns the effective speech rate as a user-friendly multiplier.
    /// length_scale 0.5 → "2.0x speed", length_scale 2.0 → "0.5x speed"
    fn display_speed_multiplier(&self) -> f32 {
        1.0 / self.length_scale
    }

    fn clamp(value: f32) -> f32 {
        value.clamp(Self::MIN, Self::MAX)
    }
}
```

**Validation Rules**:
- `length_scale` must be in the range [0.5, 2.0]
- Values outside the range are clamped to the nearest boundary
- The UI slider maps linearly across this range

## Sequence Diagram: Text-to-Speech Flow with Follow-Along

```mermaid
sequenceDiagram
    participant User
    participant GUI as GUI Layer
    participant State as App State
    participant Speed as Speed Control
    participant TTS as TTS Engine
    participant Piper as Piper CLI
    participant Tracker as Text Position Tracker
    participant Player as Audio Player

    User->>GUI: Paste text, set speed, click Play
    GUI->>State: on_play_clicked(text, voice)
    State->>State: Set status = Synthesizing
    State->>Speed: get_length_scale()
    Speed-->>State: length_scale (e.g., 0.8)
    State->>TTS: synthesize_with_timing(text, voice, length_scale) [background thread]
    TTS->>TTS: Split text into sentences
    TTS->>Piper: spawn with --model, --length-scale <value>, --output-raw
    TTS->>Piper: pipe text to stdin
    Piper-->>TTS: WAV audio + phoneme timing JSON via stdout
    TTS->>TTS: Map phoneme timing back to sentence boundaries
    TTS-->>State: SynthesisResult { audio, segments }
    State->>Tracker: load_timing_data(segments)
    State->>Player: play(audio_buffer)
    State->>State: Set status = Playing, disable speed slider

    loop Every frame (~16ms)
        State->>Player: get_playback_position()
        Player-->>State: current_time: Duration
        State->>Tracker: update(current_time)
        Tracker-->>State: Option<TextSpan>
        State-->>GUI: render with highlighted span
        GUI-->>User: Text displayed with active sentence highlighted
    end

    Player-->>State: Playback complete
    State->>Tracker: reset()
    State->>State: Set status = Idle, re-enable speed slider
```

## Sequence Diagram: Voice Discovery

```mermaid
sequenceDiagram
    participant App as Application Startup
    participant VM as Voice Manager
    participant FS as Filesystem

    App->>VM: discover_voices(models_dir)
    VM->>FS: Read directory listing
    FS-->>VM: List of files
    VM->>VM: Filter for .onnx files
    VM->>FS: Read matching .json configs
    FS-->>VM: Config JSON content
    VM->>VM: Parse voice metadata
    VM-->>App: Vec<VoiceInfo>
```

## Synchronization Strategy: Audio-to-Text Mapping

The follow-along feature requires mapping the current audio playback position to the corresponding text in the UI. This is achieved through a sentence-level synchronization approach:

### How Timing Data Is Produced

1. **Pre-processing**: Before calling Piper, the TTS engine splits the input text into sentences using punctuation-based rules (`.`, `!`, `?`, and newline boundaries). Each sentence's byte offset in the original text is recorded.

2. **Piper invocation with speed**: Piper is invoked with `--output-raw --length-scale <value>` flags, processing one sentence at a time. The `--length-scale` value directly affects the duration of the produced audio — lower values produce shorter (faster) audio, higher values produce longer (slower) audio.

3. **Timestamp accumulation**: As each sentence is synthesized, its start time is the cumulative duration of all prior sentences. Its end time is start + duration of the current sentence's audio. Because `--length-scale` is applied during synthesis, the timing data automatically reflects the chosen speed — no post-hoc adjustment is needed.

4. **Result assembly**: The individual WAV chunks are concatenated into a single AudioBuffer, and the `Vec<TimedSegment>` stores the cumulative timing for each sentence. These timings are already speed-adjusted because Piper produced the audio at the requested rate.

### How Speed Affects Synchronization

The `--length-scale` parameter is applied at synthesis time, meaning:
- The audio WAV data is inherently at the requested speed
- The timing data extracted from Piper's output is already at the correct speed
- The `TextPositionTracker` does not need to know about speed — it simply maps playback position to segments using the timestamps it was given
- Changing speed requires re-synthesis (the slider is disabled during playback)

### How Highlighting Works at Runtime

1. **Playback position polling**: Each frame (~60fps via egui's repaint loop), the app queries `AudioPlayer::get_playback_position()` which returns the elapsed `Duration` since playback started (tracked via `Instant::now()` at play start).

2. **Binary search lookup**: The `TextPositionTracker::update(position)` performs a binary search over the sorted `TimedSegment` list to find the segment where `start_time <= position < end_time`.

3. **Span delivery**: The matching segment's `TextSpan` (character range) is returned to the GUI layer.

4. **Rendering**: The GUI renders the full text in a scrollable read-only area. Text before the span is rendered in normal style, the span itself is rendered with a highlight background color, and text after is normal. The view auto-scrolls to keep the highlighted sentence visible.

### Fallback When Timing Is Unavailable

If Piper's JSON output mode is not available or fails, the system falls back to a duration-estimation approach:
- Estimate sentence duration proportionally based on character count relative to total audio length.
- Since the audio is already at the user's requested speed, this proportional estimation remains valid regardless of `length_scale`.
- This is less accurate but provides a reasonable approximation for the follow-along display.

```mermaid
graph LR
    A[Total audio duration at current speed] --> B[Divide by total character count]
    B --> C[Per-character duration estimate]
    C --> D[Sentence start = sum of prior sentence chars × per-char duration]
```

## Speed Control: UI and CLI Mapping

### UI Layout

The speed slider is placed in the controls area between the voice dropdown and the Play/Stop buttons. It consists of:

1. **Label**: "Speed" text with the current multiplier displayed (e.g., "Speed: 1.3x")
2. **Slider**: A horizontal slider mapped to Piper's `--length-scale` range
3. **Preset buttons** (optional): Quick-select buttons for common values (0.5x, 1.0x, 1.5x)

### Slider-to-CLI Mapping

The UI presents speed as an intuitive multiplier (higher = faster), but Piper's `--length-scale` is inverted (lower = faster). The mapping is:

| UI Display | Effective Speed | Piper `--length-scale` |
|-----------|-----------------|----------------------|
| 2.0x      | Twice as fast   | 0.5                  |
| 1.5x      | 50% faster      | 0.67                 |
| 1.0x      | Normal          | 1.0                  |
| 0.75x     | 25% slower      | 1.33                 |
| 0.5x      | Half speed      | 2.0                  |

The conversion formula: `length_scale = 1.0 / ui_speed_multiplier`

The slider operates on the `length_scale` value directly (0.5 to 2.0) but the label displays the inverse as a speed multiplier for user clarity.

### Interaction Constraints

- **During playback**: The speed slider is **disabled** (grayed out). Changing speed requires stopping and re-synthesizing because `--length-scale` is a synthesis-time parameter, not a playback-time parameter.
- **Before playback**: The slider is fully interactive. Changes take effect on the next Play action.
- **Persistence**: The last-used speed value is saved to a simple config file (`~/.config/piper-reader/settings.json`) and restored on app launch.

### CLI Invocation Example

```bash
echo "Hello world." | piper \
    --model /path/to/voice.onnx \
    --config /path/to/voice.json \
    --length-scale 0.8 \
    --output-raw
```

## Error Handling

### Error Scenario 1: Piper Binary Not Found

**Condition**: The Piper CLI binary is not found at the expected path or is not executable.
**Response**: Display an error message in the UI directing the user to install Piper or configure the path.
**Recovery**: User installs Piper; app checks again on next Play action.

### Error Scenario 2: No Voice Models Found

**Condition**: The models directory is empty or contains no valid `.onnx` + `.json` pairs.
**Response**: Display a message indicating no voices are available and where to download them.
**Recovery**: User downloads voice models to the models directory; app can rescan.

### Error Scenario 3: Synthesis Failure

**Condition**: Piper process exits with non-zero status or produces no output.
**Response**: Show error message with Piper's stderr output for diagnostics.
**Recovery**: Return to Idle state; user can retry or select a different voice.

### Error Scenario 4: Audio Playback Failure

**Condition**: System audio device is unavailable or audio decoding fails.
**Response**: Display error about audio output and suggest checking system sound settings.
**Recovery**: Return to Idle state; user resolves system audio issue and retries.

### Error Scenario 5: Invalid Speed Value

**Condition**: Speed setting is somehow set outside valid range (programmatic error or corrupted config).
**Response**: Clamp to nearest valid boundary (0.5 or 2.0) and log a warning.
**Recovery**: Automatic — synthesis proceeds with the clamped value.

## Testing Strategy

### Unit Testing Approach

- Test voice discovery with mock filesystem (temp directories with test model files)
- Test WAV parsing and AudioBuffer construction with known-good WAV samples
- Test application state transitions (Idle → Synthesizing → Playing → Idle)
- Test error state handling for each error scenario
- Test SpeedSettings clamping: values below 0.5 clamp to 0.5, above 2.0 clamp to 2.0
- Test speed display label generation (length_scale → multiplier string)
- Test that speed slider is disabled during Playing state and enabled during Idle

### Property-Based Testing Approach

**Property Test Library**: proptest (Rust)

- For any non-empty text input, synthesize should either produce a valid AudioBuffer or a well-formed error
- Voice discovery should produce consistent results for the same directory contents
- State machine transitions should always return to Idle after completion or error
- For any length_scale in [0.5, 2.0], synthesis should complete without error (audio duration scales proportionally)
- Text position tracker should return None for positions outside all segments and a valid TextSpan for positions within any segment

### Integration Testing Approach

- End-to-end test with actual Piper binary and a small voice model
- Verify audio output is valid WAV format with correct sample rate
- Test with large text inputs to verify memory usage stays bounded
- Test synthesis at different speed settings (0.5, 1.0, 2.0) and verify audio duration scales correctly
- Test that timing segments from synthesis at non-default speed correctly map to playback position

## Performance Considerations

- **Memory**: The app spawns Piper as a subprocess rather than embedding the ONNX runtime, keeping base memory under 50MB. Audio buffers are streamed and released after playback.
- **Startup**: Voice discovery is a fast filesystem scan (typically < 100ms for a handful of models).
- **Synthesis latency**: Dependent on Piper performance and text length. For typical paragraphs (< 1000 words), expect 1-3 seconds synthesis time.
- **UI responsiveness**: TTS synthesis runs on a background thread; the UI remains responsive during processing.
- **Large text handling**: For very long texts, consider chunking into sentences and streaming playback as chunks complete.

## Security Considerations

- The app is for personal local use only; no network access required.
- Piper CLI is invoked as a subprocess with controlled arguments; text is piped via stdin to avoid shell injection.
- Voice models are loaded from a user-controlled local directory only.
- No sensitive data is stored or transmitted.

## Dependencies

| Crate | Purpose |
|-------|---------|
| `eframe` / `egui` | Native GUI framework (immediate mode, low overhead) |
| `rodio` | Audio playback on macOS |
| `serde` / `serde_json` | Parse Piper voice config JSON files |
| `anyhow` | Error handling |
| `std::process::Command` | Spawn Piper CLI subprocess |

**External**:
- Piper TTS CLI binary (installed separately, e.g., via Homebrew or manual download)
- Piper voice model files (`.onnx` + `.json` pairs downloaded from Piper releases)

## Correctness Properties

*A property is a characteristic or behavior that should hold true across all valid executions of a system — essentially, a formal statement about what the system should do. Properties serve as the bridge between human-readable specifications and machine-verifiable correctness guarantees.*

### Property 1: Whitespace-only input rejection

*For any* string composed entirely of whitespace characters (including the empty string), the Application SHALL reject it as invalid input for synthesis and not invoke Piper_CLI.

**Validates: Requirement 1.3**

### Property 2: Voice model pairing correctness

*For any* directory containing a mix of `.onnx` files, `.json` files, unparseable `.json` files, and unrelated files, the Voice_Manager SHALL return exactly those voices where both a `.onnx` model file and a parseable matching `.json` config file exist (sharing the same filename stem), and no others.

**Validates: Requirements 2.2, 2.6**

### Property 3: CLI invocation argument correctness

*For any* valid text input (1 to 100,000 characters), selected Voice_Model, and Length_Scale value in [0.5, 2.0], the TTS_Engine SHALL construct a Piper CLI invocation that includes the correct model path, config path, and `--length-scale` value as arguments, and deliver the text via stdin.

**Validates: Requirements 3.2, 4.1, 4.2, 4.3**

### Property 4: Synthesis result completeness

*For any* non-empty text input (at least 1 non-whitespace character, maximum 100,000 characters) and valid Voice_Model, a successful synthesis SHALL produce a SynthesisResult where the audio data is a non-empty byte buffer with sample rate and channel count, and the timing segments collectively span the entire input text without gaps or overlaps in byte offsets.

**Validates: Requirements 4.5, 10.6**

### Property 5: Playback position to segment lookup correctness

*For any* sorted list of TimedSegments with contiguous timing (no gaps/overlaps) and any query position, the Text_Tracker SHALL return the segment whose start_time <= position < end_time, or None if the position falls before the first segment's start_time or at/after the last segment's end_time.

**Validates: Requirements 6.1, 6.4, 10.4, 10.5**

### Property 6: Fallback timing estimation proportionality

*For any* text composed of multiple sentences and a given total audio duration, the fallback timing estimator SHALL assign each sentence a duration proportional to its character count relative to the total character count, and the sum of all estimated segment durations SHALL equal the total audio duration.

**Validates: Requirement 6.5**

### Property 7: Speed multiplier display correctness

*For any* Length_Scale value in [0.5, 2.0], the displayed speed multiplier label SHALL show the value 1.0 / length_scale formatted to one decimal place (e.g., "2.0x" for 0.5, "1.0x" for 1.0, "0.5x" for 2.0).

**Validates: Requirement 7.2**

### Property 8: Length_Scale clamping invariant

*For any* f32 input value, the Speed_Control clamping function SHALL produce an output in the range [0.5, 2.0]. Values below 0.5 map to 0.5, values above 2.0 map to 2.0, and values within range are unchanged.

**Validates: Requirement 7.5**

### Property 9: Speed setting persistence round-trip

*For any* valid speed value in [0.5, 2.0], saving the value to the configuration file and then loading it back SHALL produce an equivalent value.

**Validates: Requirement 7.6**

### Property 10: State machine validity invariant

*For any* sequence of user actions and system events, the Application SHALL be in exactly one of the four valid states (Idle, Synthesizing, Playing, Error) at all times, and transitions SHALL only follow valid paths: Idle→Synthesizing, Synthesizing→Playing, Synthesizing→Error, Playing→Idle, Playing→Error, Error→Idle.

**Validates: Requirement 8.1**

### Property 11: Sentence splitting and text reconstruction

*For any* text containing punctuation characters (period, exclamation mark, question mark, newline), the sentence splitter SHALL produce segments where the delimiting punctuation is included in the preceding sentence, empty segments from consecutive delimiters or leading/trailing whitespace are excluded, and concatenating the text of all resulting segments in order reconstructs the original input text.

**Validates: Requirements 10.1, 10.6**

### Property 12: TimedSegment structural integrity

*For any* list of sentences with individual audio durations, the generated TimedSegment list SHALL be ordered by start_time, the first segment's start_time SHALL equal zero, each subsequent segment's start_time SHALL equal the previous segment's end_time (no gaps), and the last segment's end_time SHALL equal the total audio duration (full coverage, no overlaps).

**Validates: Requirements 10.2, 10.3**

### Property 13: Error propagation with stderr truncation

*For any* Piper CLI failure with non-zero exit code and non-empty stderr output, the Application SHALL transition to Error state and the displayed error message SHALL contain up to 2048 characters of the stderr content.

**Validates: Requirements 4.6, 8.5, 9.2**
