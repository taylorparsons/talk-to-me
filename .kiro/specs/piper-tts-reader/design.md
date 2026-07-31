# Design Document: Piper TTS Reader

## Overview

Piper TTS Reader is a lightweight macOS desktop application built in Rust that provides a simple interface for text-to-speech using the Piper TTS engine. The app allows a user to paste text into a text area and have it read back using a selected Piper voice. It also accepts text from a companion Chrome extension via an embedded HTTP server. The design prioritizes low memory usage and simplicity, targeting single-user personal use on macOS.

The application shells out to the Piper CLI binary for speech synthesis using a **streaming architecture**: a single Piper process is spawned per play action, all sentences are fed via stdin, and raw PCM audio is read incrementally from stdout. Audio playback begins as soon as the first sentence's audio is available, providing low-latency feedback. The application shares state between the GUI thread and the HTTP server thread via `Arc<Mutex<AppState>>`.

Key user-facing features beyond basic TTS include a **read-along display** that highlights the currently-spoken sentence in real time, a **speed control slider** that adjusts speech rate via Piper's `--length-scale` parameter, and **Chrome extension integration** that allows reading selected text from any web page.

## Architecture

```mermaid
graph TD
    ChromeExt[Chrome Extension] -->|POST /speak| HTTPServer[HTTP Server - tiny_http]
    HTTPServer -->|speak_external_text| AppState[Application State - Arc<Mutex>]
    UI[GUI Layer - egui/eframe] -->|lock| AppState
    AppState --> VoiceManager[Voice Manager]
    AppState --> SpeedControl[Speed Control]
    AppState --> TextTracker[Text Position Tracker]
    AppState -->|spawns| SynthThread[Synthesis Thread]
    SynthThread --> PiperCLI[Piper CLI - single process]
    PiperCLI -->|raw PCM stdout| ReaderThread[Reader Thread]
    ReaderThread -->|mpsc channel| AppState
    AppState --> AudioPlayer[Audio Player - rodio]
    AudioPlayer -->|start_streaming + append_chunk| macOSAudio[macOS Audio Output]
    AudioPlayer -->|playback position| TextTracker
    TextTracker -->|highlighted span| UI
```

## Components and Interfaces

### Component 1: GUI Layer (egui/eframe)

**Purpose**: Provides the desktop window with a minimal UI for text input, voice selection, speed control, and follow-along reading display.

```rust
struct PiperReaderApp {
    state: Arc<Mutex<AppState>>,
}

impl App for PiperReaderApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame);
}
```

**Responsibilities**:
- Render a multi-line text area constrained to 50% of available panel height with a vertical ScrollArea wrapper
- Display a dropdown populated with available Piper voices
- Render a speed control slider (range 0.5–2.0, default 1.0) with label showing current multiplier
- Provide Play/Stop buttons for audio control
- Show status messages (idle, synthesizing, playing, error states)
- During playback, display the full text with the currently-spoken sentence highlighted
- Lock AppState via `Arc<Mutex<>>` each frame, call `state.update()` to poll streaming chunks
- Request continuous repaints during Playing and Synthesizing states

### Component 2: Voice Manager

**Purpose**: Discovers and manages available Piper voice models from the local filesystem.

```rust
fn discover_voices(models_dir: &Path) -> Vec<VoiceInfo>
fn default_models_dir() -> PathBuf  // ~/.local/share/piper-reader/models/
```

**Responsibilities**:
- Scan the models directory for `.onnx` model files and matching `.onnx.json` config files
- Parse voice metadata (name, language, quality) from config JSON
- Provide paths to model and config files for the TTS engine

### Component 3: TTS Engine (Streaming)

**Purpose**: Manages streaming interaction with the Piper CLI binary. Spawns a single Piper process per play action, feeds all sentences to stdin, and reads raw PCM incrementally from stdout.

```rust
fn synthesize_streaming(
    text: &str,
    voice: &VoiceInfo,
    length_scale: f32,
    chunk_tx: Sender<StreamingChunk>,
) -> Result<()>

fn is_piper_available(path: &Path) -> bool
fn get_piper_path() -> PathBuf
```

**Responsibilities**:
- Split text into sentences using punctuation-based rules
- Spawn ONE Piper CLI process with `--model`, `--config`, `--length-scale`, `--output-raw`
- Write all sentences to Piper's stdin (newline-separated) in a dedicated stdin thread
- Read raw PCM from stdout incrementally in a reader thread (8KB buffer)
- Estimate sentence boundaries using character-proportion-based byte thresholds
- Emit `StreamingChunk::SentenceReady` messages as byte thresholds are crossed
- Send `StreamingChunk::Done` when all PCM has been read
- Send `StreamingChunk::Error` on failure (timeout, no output, process crash)
- Use an activity-based timeout (60s of no data) rather than a hard synthesis timeout
- Build WAV headers around raw PCM chunks before sending to AudioPlayer

### Component 4: Audio Player (Streaming)

**Purpose**: Plays synthesized WAV audio through the system audio output using a streaming append model. Chunks are queued sequentially for gapless playback.

```rust
impl AudioPlayer {
    fn new() -> Result<Self>
    fn start_streaming(&mut self) -> Result<()>
    fn append_chunk(&mut self, audio: AudioBuffer) -> Result<()>
    fn stop(&mut self)
    fn is_playing(&self) -> bool
    fn is_done(&self) -> bool
    fn get_playback_position(&self) -> Duration
}
```

**Responsibilities**:
- `start_streaming()`: Create a new rodio Sink, record start time for position tracking
- `append_chunk()`: Decode WAV audio and append to the Sink for sequential playback
- `is_done()`: Check if Sink is empty (all queued audio has been played)
- Track elapsed time since streaming started for text synchronization
- Support immediate stop (drops Sink)
- Implements `Send + Sync` (unsafe) for sharing via `Arc<Mutex<>>` — safe because access is always exclusive through the Mutex

### Component 5: HTTP Server (tiny_http)

**Purpose**: Embedded local HTTP server that receives text from the Chrome extension and triggers TTS playback.

```rust
fn start_server(app_state: Arc<Mutex<AppState>>) -> Option<Arc<AtomicBool>>
```

**Endpoints**:
- `POST /speak` — Receives JSON `{"text": "..."}`, validates, calls `speak_external_text()`
- `GET /status` — Returns current app status and selected voice
- `POST /stop` — Stops any active playback

**Responsibilities**:
- Bind to `127.0.0.1:7845` (localhost only, not network accessible)
- Run on a dedicated background thread with 500ms recv timeout for shutdown polling
- Enforce CORS: only allow `chrome-extension://` origins (validate Origin header)
- Reject requests without valid Origin with 403 Forbidden
- Handle OPTIONS preflight requests with proper CORS headers
- Validate Content-Type (application/json), text non-empty, text length ≤ 100,000 chars
- Strip null bytes from input text
- Share AppState via `Arc<Mutex<>>` — same instance as the GUI thread
- Return shutdown flag (`Arc<AtomicBool>`) for graceful termination

### Component 6: Application State

**Purpose**: Coordinates the overall application state machine and orchestrates interactions between all components. Shared between GUI and HTTP server via `Arc<Mutex<AppState>>`.

```rust
struct AppState {
    text: String,
    voices: Vec<VoiceInfo>,
    selected_voice_index: usize,
    speed_control: SpeedControl,
    status: AppStatus,
    current_highlight: Option<TextSpan>,
    audio_player: AudioPlayer,
    text_tracker: TextPositionTracker,
    chunk_rx: Option<Receiver<StreamingChunk>>,
    synthesis_done: bool,
}

impl AppState {
    fn new(voices: Vec<VoiceInfo>, initial_length_scale: f32) -> Self
    fn on_play_clicked(&mut self)
    fn on_stop_clicked(&mut self)
    fn on_voice_selected(&mut self, index: usize)
    fn on_speed_changed(&mut self, length_scale: f32)
    fn dismiss_error(&mut self)
    fn update(&mut self)  // called each GUI frame
    fn speak_external_text(&mut self, text: String) -> Result<(), String>
}
```

**Responsibilities**:
- Hold current text content, selected voice, speed setting, and playback state
- `on_play_clicked()`: Validate text/voice/piper availability, spawn synthesis thread, create mpsc channel
- `speak_external_text()`: Stop current playback (preemption), set new text, trigger play — used by HTTP server
- `update()`: Called each frame — polls `chunk_rx` for StreamingChunk messages, transitions states
- On first `SentenceReady`: call `audio_player.start_streaming()`, transition Synthesizing → Playing
- On subsequent `SentenceReady`: call `audio_player.append_chunk()`, append segment to tracker
- On `Done`: mark `synthesis_done = true`, allow playback to finish naturally
- On `Error` during Synthesizing: transition to Error state
- During Playing: poll playback position, update text highlight via tracker
- When `is_done() && synthesis_done`: transition Playing → Idle
- Manage state transitions (Idle → Synthesizing → Playing → Idle)

### Component 7: Text Position Tracker

**Purpose**: Synchronizes audio playback position with text position to determine which sentence is currently being spoken. Supports incremental segment appending for streaming mode.

```rust
impl TextPositionTracker {
    fn new() -> Self
    fn load_timing_data(&mut self, segments: Vec<TimedSegment>)
    fn append_segment(&mut self, segment: TimedSegment)
    fn update(&mut self, position: Duration) -> Option<TextSpan>
    fn reset(&mut self)
    fn get_current_segment_index(&self) -> Option<usize>
}

fn split_sentences(text: &str) -> Vec<TextSpan>
fn estimate_timing(spans: &[TextSpan], text: &str, total_duration: Duration) -> Vec<TimedSegment>
```

**Responsibilities**:
- Store timed segments (appended incrementally as streaming chunks arrive)
- Binary search over sorted segments to find active segment for a given playback position
- Return the TextSpan of the active segment for GUI highlighting
- Handle edge cases: position before first segment, after last segment
- `split_sentences()`: Split text at punctuation boundaries (. ! ? \n), include delimiter in preceding sentence

### Component 8: Speed Control

**Purpose**: Manages the speech rate setting and maps it to Piper's `--length-scale` CLI argument.

```rust
impl SpeedControl {
    fn new(length_scale: f32) -> Self
    fn get_length_scale(&self) -> f32
    fn set_length_scale(&mut self, value: f32)
    fn get_display_label(&self) -> String
    fn is_adjustable(&self) -> bool
    fn set_adjustable(&mut self, adjustable: bool)
}
```

**Responsibilities**:
- Store the current length_scale value (default 1.0), clamped to [0.5, 2.0]
- Provide a human-readable label showing the inverse as a speed multiplier (e.g., "1.3x")
- Track whether the slider should be interactive (disabled during playback)
- Persist the user's preferred speed setting across sessions (via settings.json)

## Data Models

### Model 1: VoiceInfo

```rust
struct VoiceInfo {
    name: String,           // Human-readable voice name (e.g., "Amy (English, Medium)")
    language: String,       // Language code (e.g., "en_US")
    quality: Quality,       // Low, Medium, High
    model_path: PathBuf,    // Path to .onnx model file
    config_path: PathBuf,   // Path to .onnx.json config file
}

enum Quality { Low, Medium, High }
```

**Validation Rules**:
- `model_path` must point to an existing `.onnx` file
- `config_path` must point to an existing `.onnx.json` file
- `name` must be non-empty

### Model 2: AppStatus

```rust
enum AppStatus {
    Idle,
    Synthesizing { progress_text: String },
    Playing,
    Error { message: String },
}
```

### Model 3: StreamingChunk

```rust
enum StreamingChunk {
    /// A sentence has been synthesized — here's its audio and timing.
    SentenceReady { audio: AudioBuffer, segment: TimedSegment },
    /// All synthesis is complete.
    Done,
    /// An error occurred (non-fatal for already-played sentences).
    Error(String),
}
```

### Model 4: AudioBuffer

```rust
struct AudioBuffer {
    data: Vec<u8>,          // WAV audio bytes (with header)
    sample_rate: u32,       // Sample rate from Piper output (22050)
    channels: u16,          // Number of channels (mono = 1)
}
```

### Model 5: TextSpan

```rust
/// Represents a highlighted range in the source text (byte offsets).
struct TextSpan {
    start: usize,           // Start byte offset in the original text
    end: usize,             // End byte offset (exclusive) in the original text
}
```

### Model 6: TimedSegment

```rust
/// A segment of text with its corresponding audio timing.
struct TimedSegment {
    text: String,           // The sentence or clause text
    span: TextSpan,         // Position in the original input text
    start_time: Duration,   // Audio timestamp when this segment begins
    end_time: Duration,     // Audio timestamp when this segment ends
}
```

### Model 7: SpeedSettings

```rust
/// Speech rate configuration mapped to Piper's --length-scale parameter.
struct SpeedSettings {
    length_scale: f32,          // Current value (0.5–2.0, default 1.0)
}

impl SpeedSettings {
    const MIN: f32 = 0.5;      // Fastest (2x speed)
    const MAX: f32 = 2.0;      // Slowest (0.5x speed)
    const DEFAULT: f32 = 1.0;  // Normal speed

    fn display_speed_multiplier(&self) -> f32 { 1.0 / self.length_scale }
    fn clamp(value: f32) -> f32 { value.clamp(Self::MIN, Self::MAX) }
}
```

### Model 8: HTTP Request/Response Bodies

```rust
// POST /speak request
struct SpeakRequest { text: String }

// POST /speak response
struct SpeakResponse { status: String }  // "speaking" or "stopped"

// GET /status response
struct StatusResponse { status: String, voice: Option<String> }

// Error response (any endpoint)
struct ErrorResponse { error: String }
```

## Sequence Diagram: Streaming Text-to-Speech Flow

```mermaid
sequenceDiagram
    participant User
    participant GUI as GUI Layer
    participant State as AppState (Arc<Mutex>)
    participant SynthThread as Synthesis Thread
    participant Piper as Piper CLI (single process)
    participant StdinThread as Stdin Thread
    participant ReaderThread as Reader Thread
    participant Player as Audio Player
    participant Tracker as Text Tracker

    User->>GUI: Paste text, set speed, click Play
    GUI->>State: lock() → on_play_clicked()
    State->>State: Validate text/voice/piper, set Synthesizing
    State->>SynthThread: spawn(synthesize_streaming(text, voice, scale, tx))
    Note over State: chunk_rx = rx

    SynthThread->>Piper: spawn with --model, --length-scale, --output-raw
    SynthThread->>StdinThread: spawn (write sentences to stdin)
    SynthThread->>ReaderThread: spawn (read stdout PCM)

    StdinThread->>Piper: sentence1\nsentence2\n... (then close stdin)
    Piper->>ReaderThread: raw PCM bytes (incremental)

    ReaderThread->>SynthThread: PCM chunks via internal channel
    SynthThread->>SynthThread: Accumulate PCM, check byte thresholds
    SynthThread->>State: StreamingChunk::SentenceReady {audio, segment}

    Note over GUI,State: Next GUI frame...
    GUI->>State: lock() → update()
    State->>State: poll chunk_rx → got SentenceReady
    State->>Player: start_streaming() (first chunk only)
    State->>Player: append_chunk(audio)
    State->>Tracker: append_segment(segment)
    State->>State: Transition to Playing

    loop Every frame (~16ms)
        GUI->>State: lock() → update()
        State->>State: poll chunk_rx for more chunks
        State->>Player: append_chunk() (if new chunks)
        State->>Player: get_playback_position()
        Player-->>State: elapsed Duration
        State->>Tracker: update(position)
        Tracker-->>State: Option<TextSpan>
        State-->>GUI: render with highlighted span
    end

    SynthThread->>State: StreamingChunk::Done
    Note over State: synthesis_done = true
    Player-->>State: is_done() = true (Sink empty)
    State->>Tracker: reset()
    State->>State: Transition to Idle
```

## Sequence Diagram: Chrome Extension Integration

```mermaid
sequenceDiagram
    participant Ext as Chrome Extension
    participant HTTP as HTTP Server Thread
    participant State as AppState (Arc<Mutex>)
    participant Player as Audio Player

    Ext->>HTTP: POST /speak {"text": "..."} (Origin: chrome-extension://...)
    HTTP->>HTTP: Validate Origin (chrome-extension:// only)
    HTTP->>HTTP: Validate Content-Type, parse JSON
    HTTP->>HTTP: Validate text non-empty, ≤100K chars
    HTTP->>State: lock() → speak_external_text(text)
    State->>State: Stop current playback if active (preemption)
    State->>State: Set new text, call on_play_clicked()
    State-->>HTTP: Ok(())
    HTTP-->>Ext: 200 {"status": "speaking"}

    Note over State: Synthesis and playback proceed as in main flow
```

## Sequence Diagram: Voice Discovery

```mermaid
sequenceDiagram
    participant App as Application Startup
    participant VM as Voice Manager
    participant FS as Filesystem

    App->>VM: discover_voices(models_dir)
    VM->>FS: Read ~/.local/share/piper-reader/models/
    FS-->>VM: List of files
    VM->>VM: Filter for .onnx files with matching .onnx.json
    VM->>FS: Read matching .onnx.json configs
    FS-->>VM: Config JSON content
    VM->>VM: Parse voice metadata (name, language, quality)
    VM-->>App: Vec<VoiceInfo>
```

## Synchronization Strategy: Streaming Audio-to-Text Mapping

The follow-along feature requires mapping the current audio playback position to the corresponding text in the UI. This is achieved through a **streaming character-proportion-based** approach using a single Piper process.

### How Streaming Synthesis Works

1. **Pre-processing**: The TTS engine splits input text into sentences using punctuation-based rules (`. ! ? \n` boundaries). Each sentence's byte offset in the original text is recorded as a `TextSpan`.

2. **Single Piper process**: ONE Piper process is spawned with `--output-raw --length-scale <value>`. All sentences are written to stdin (newline-separated) by a dedicated stdin thread. This avoids the 10-20s model load penalty that would occur with per-sentence spawning.

3. **Incremental PCM reading**: A reader thread reads raw PCM from stdout in 8KB buffer increments and sends data to the main synthesis thread via an internal mpsc channel.

4. **Character-proportion thresholding**: Sentence boundaries in the PCM stream are estimated using character counts:
   - Each sentence's byte threshold = cumulative character count × estimated bytes-per-character
   - Estimated bytes-per-char = 3528 × length_scale (derived from 22050 Hz × 2 bytes/sample ÷ ~12.5 chars/sec speaking rate)
   - Thresholds are aligned to sample boundaries (2-byte alignment for 16-bit mono)

5. **Chunk emission**: As accumulated PCM crosses each sentence's threshold, the audio for that sentence is wrapped in a WAV header and emitted as `StreamingChunk::SentenceReady` with its corresponding `TimedSegment`.

6. **Final sentence**: When Piper closes stdout (EOF), all remaining PCM is distributed proportionally across any remaining unemitted sentences.

### How Timing Data Is Produced

Since audio is read incrementally (not all at once), timing is calculated from actual byte counts as PCM accumulates:

- **Chunk duration** = chunk_bytes / (sample_rate × bytes_per_sample)
- **Segment start_time** = cumulative duration of all prior segments
- **Segment end_time** = start_time + current chunk duration

This produces contiguous, non-overlapping TimedSegments that cover the full audio duration.

### How Speed Affects Synchronization

The `--length-scale` parameter is applied at synthesis time, meaning:
- The audio PCM data is inherently at the requested speed
- The byte-per-character estimate scales with `length_scale` (more bytes for slower speech)
- The `TextPositionTracker` does not need to know about speed — it simply maps playback position to segments using the timestamps it was given
- Changing speed requires re-synthesis (the slider is disabled during playback)

### How Highlighting Works at Runtime

1. **Playback position polling**: Each frame (~60fps via egui's repaint loop), the app queries `AudioPlayer::get_playback_position()` which returns the elapsed `Duration` since `start_streaming()` was called (tracked via `Instant::now()`).

2. **Binary search lookup**: The `TextPositionTracker::update(position)` performs a binary search over the sorted `TimedSegment` list to find the segment where `start_time <= position < end_time`.

3. **Span delivery**: The matching segment's `TextSpan` (byte range) is returned to the GUI layer.

4. **Rendering**: The GUI renders the full text in a scrollable read-only area. Text before the span is rendered in normal style, the span itself is rendered with a yellow highlight background, and text after is normal.

### Activity-Based Timeout

Instead of a hard synthesis timeout, the system uses an activity-based approach:
- If no PCM data arrives from Piper for 60 seconds, assume the process is stuck (likely model loading failure)
- Kill the Piper process, emit any buffered audio as partial chunks, then send an Error chunk
- This accommodates slow initial model loads while still detecting genuine failures

```mermaid
graph LR
    A[Sentence char counts] --> B[Cumulative chars × bytes_per_char × length_scale]
    B --> C[Byte thresholds per sentence]
    C --> D[Emit chunk when PCM crosses threshold]
    D --> E[WAV header + PCM → StreamingChunk::SentenceReady]
```

## Speed Control: UI and CLI Mapping

### UI Layout

The speed slider is placed in the controls area between the voice dropdown and the Play/Stop buttons. It consists of:

1. **Label**: "Speed" text with the current multiplier displayed (e.g., "Speed: 1.3x")
2. **Slider**: A horizontal slider mapped to Piper's `--length-scale` range [0.5, 2.0]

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

The slider operates on the `length_scale` value directly (0.5 to 2.0) with 0.1 step increments. The label displays the inverse as a speed multiplier for user clarity.

### Interaction Constraints

- **During playback**: The speed slider is **disabled** (grayed out). Changing speed requires stopping and re-synthesizing because `--length-scale` is a synthesis-time parameter.
- **Before playback**: The slider is fully interactive. Changes take effect on the next Play action.
- **Persistence**: The last-used speed value is saved to `~/.config/piper-reader/settings.json` and restored on app launch.

### CLI Invocation

```bash
echo "Hello world." | piper \
    --model /path/to/voice.onnx \
    --config /path/to/voice.onnx.json \
    --length-scale 0.8 \
    --output-raw
```

## Error Handling

### Error Scenario 1: Piper Binary Not Found

**Condition**: The Piper CLI binary is not found at the expected path or is not executable.
**Response**: Display an error message in the UI directing the user to install Piper or configure the path.
**Recovery**: User installs Piper; app checks again on next Play action.

### Error Scenario 2: No Voice Models Found

**Condition**: The models directory is empty or contains no valid `.onnx` + `.onnx.json` pairs.
**Response**: Display a message indicating no voices are available and where to download them.
**Recovery**: User downloads voice models to the models directory; app can rescan.

### Error Scenario 3: Synthesis Timeout (Activity-Based)

**Condition**: No PCM data received from Piper for 60 seconds (likely stuck loading model).
**Response**: Kill Piper process, emit any buffered audio, show error suggesting a smaller/faster model.
**Recovery**: Return to Idle state; user can retry with a different voice.

### Error Scenario 4: Piper Produces No Output

**Condition**: Piper process exits but stdout contained zero bytes.
**Response**: Show error message with truncated stderr output (up to 2048 chars) for diagnostics.
**Recovery**: Return to Idle state; user can retry or select a different voice.

### Error Scenario 5: Audio Playback Failure

**Condition**: System audio device is unavailable or WAV decoding fails on append.
**Response**: Display error about audio output and suggest checking system sound settings.
**Recovery**: Return to Idle state; user resolves system audio issue and retries.

### Error Scenario 6: Invalid Speed Value

**Condition**: Speed setting is somehow set outside valid range.
**Response**: Clamp to nearest valid boundary (0.5 or 2.0).
**Recovery**: Automatic — synthesis proceeds with the clamped value.

### Error Scenario 7: HTTP Server Port In Use

**Condition**: Port 7845 is already bound by another process.
**Response**: Log a warning to stderr; server is disabled for this session.
**Recovery**: App continues to function via GUI only; Chrome extension won't work until port is freed.

### Error Scenario 8: HTTP Request Validation Failure

**Condition**: Missing/invalid Origin, bad JSON, empty text, text too long (>100K chars).
**Response**: Return appropriate HTTP error (400, 403, 405) with JSON error body.
**Recovery**: Chrome extension can retry with valid request.

## Testing Strategy

### Unit Testing Approach

- Test voice discovery with mock filesystem (temp directories with test model files)
- Test sentence splitting with various punctuation patterns and edge cases
- Test WAV header construction with known PCM data
- Test application state transitions (Idle → Synthesizing → Playing → Idle)
- Test error state handling for each error scenario
- Test SpeedSettings clamping: values below 0.5 clamp to 0.5, above 2.0 clamp to 2.0
- Test speed display label generation (length_scale → multiplier string)
- Test that speed slider is disabled during Playing state and enabled during Idle
- Test HTTP request validation (CORS, content-type, text length, empty text)
- Test streaming chunk processing in AppState.update()
- Test TextPositionTracker with incrementally appended segments

### Property-Based Testing Approach

**Property Test Library**: proptest (Rust)

- For any non-empty text input, synthesize_streaming should either produce valid StreamingChunks or a well-formed error
- Voice discovery should produce consistent results for the same directory contents
- State machine transitions should always return to Idle after completion or error
- For any length_scale in [0.5, 2.0], synthesis should complete without error
- Text position tracker should return None for positions outside all segments and a valid TextSpan for positions within any segment
- For any text, split_sentences should produce spans that don't overlap and whose concatenation reconstructs the original (excluding dropped whitespace)

### Integration Testing Approach

- End-to-end test with actual Piper binary and a small voice model
- Verify streaming produces valid WAV chunks that rodio can decode
- Test with large text inputs to verify memory usage stays bounded
- Test HTTP server endpoints with valid and invalid requests
- Test Chrome extension CORS enforcement (reject non-chrome-extension origins)

## Performance Considerations

- **Memory**: The app spawns Piper as a subprocess rather than embedding the ONNX runtime, keeping base memory low. Audio chunks are streamed incrementally — only one sentence's worth of WAV data is in flight at a time (plus what's queued in the rodio Sink).
- **Startup latency**: Voice discovery is a fast filesystem scan (typically < 100ms). HTTP server binds immediately.
- **First-audio latency**: With streaming, the first sentence's audio begins playing as soon as Piper produces enough PCM to cross the first byte threshold. For short sentences, this can be 1-2 seconds vs. waiting for full synthesis of all text.
- **Single process advantage**: Model loads once per play action. Subsequent sentences synthesize quickly since the model is already in memory.
- **UI responsiveness**: TTS synthesis runs on a background thread; the GUI only locks AppState briefly each frame to poll the chunk channel and update state.
- **Streaming audio**: rodio's Sink handles gapless playback of sequentially appended sources, so no silence gaps between sentences.

## Security Considerations

- **Localhost only**: The HTTP server binds exclusively to `127.0.0.1:7845` — not accessible from other machines on the network.
- **CORS restriction**: Only requests with `Origin: chrome-extension://...` are accepted. All other origins receive 403 Forbidden. This prevents arbitrary web pages from triggering TTS.
- **No authentication**: The server requires no auth tokens. This is acceptable for personal local use — only local processes and the user's own Chrome extension can reach it.
- **Input sanitization**: Null bytes (U+0000) are stripped from text before processing. Text length is capped at 100,000 characters.
- **Piper CLI invocation**: Text is piped via stdin (not shell arguments) to avoid shell injection. Model paths are constructed from validated filesystem entries.
- **No network egress**: The app makes no outbound network connections. Voice models are loaded from a user-controlled local directory only.
- **No sensitive data**: No credentials, tokens, or personal data are stored or transmitted.

## Dependencies

| Crate | Purpose |
|-------|---------|
| `eframe` / `egui` | Native GUI framework (immediate mode, low overhead) |
| `rodio` | Audio playback on macOS (WAV decoding, Sink for streaming) |
| `serde` / `serde_json` | Parse voice config JSON, HTTP request/response bodies |
| `anyhow` | Error handling with context |
| `tiny_http` | Embedded HTTP server (lightweight, no async runtime needed) |
| `std::process::Command` | Spawn Piper CLI subprocess |
| `std::sync::mpsc` | Channel for streaming chunks between synthesis thread and AppState |
| `std::sync::{Arc, Mutex}` | Shared state between GUI thread and HTTP server thread |

**External**:
- Piper TTS CLI binary (installed separately, e.g., via Homebrew or manual download)
- Piper voice model files (`.onnx` + `.onnx.json` pairs downloaded from Piper releases)
- Chrome extension (companion, communicates via localhost HTTP)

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
