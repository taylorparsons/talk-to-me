# Design Document: Chrome TTS Extension

## Overview

This feature adds a Chrome browser extension that lets the user right-click on selected text and send it to the Piper TTS Reader desktop app for reading aloud. The extension adds a context menu item ("Read with Piper") that appears when text is selected, and communicates with the running desktop app via a local HTTP server embedded in the Rust binary.

The local HTTP server approach is chosen over alternatives (custom URL scheme, Chrome Native Messaging) because it requires no additional host registration, no Chrome-specific manifest plumbing beyond the extension itself, works immediately with the existing app architecture, and handles arbitrary text lengths without URL encoding limits.

## Architecture

```mermaid
graph TD
    Browser[Chrome Browser] -->|Right-click selected text| Ext[Chrome Extension]
    Ext -->|POST /speak| Server[Local HTTP Server :7845]
    Server -->|Sets text + triggers play| App[Piper TTS Reader App]
    App -->|Synthesizes via| Piper[Piper CLI]
    Piper -->|PCM audio| App
    App -->|Plays audio| Speaker[Audio Output]
```

### Approach Comparison

| Approach | Pros | Cons |
|----------|------|------|
| Custom URL scheme | Simple extension code | URL length limits (~2000 chars), requires LSInfo.plist registration, text encoding issues |
| Chrome Native Messaging | Official Chrome API | Requires native host manifest, separate host binary, complex setup |
| **Local HTTP server** | No length limits, simple CORS, works with fetch(), minimal setup | App must be running, port conflict possible |

**Decision: Local HTTP server** — simplest for personal macOS use, handles long text, and the embedded server starts automatically with the app.

## Sequence Diagrams

### Main Flow: User Selects Text and Triggers TTS

```mermaid
sequenceDiagram
    participant U as User
    participant C as Chrome Browser
    participant E as Chrome Extension
    participant S as HTTP Server (:7845)
    participant A as Piper TTS Reader

    U->>C: Select text on page
    U->>C: Right-click → "Read with Piper"
    C->>E: Context menu click event
    E->>S: POST http://127.0.0.1:7845/speak {text: "..."}
    S->>A: Update AppState with new text
    A->>A: Trigger on_play_clicked()
    S-->>E: 200 OK {status: "speaking"}
    A->>A: Synthesize + play audio
    E->>E: Show badge "Playing"
```

### Error Flow: App Not Running

```mermaid
sequenceDiagram
    participant U as User
    participant E as Chrome Extension
    participant S as HTTP Server (:7845)

    U->>E: Right-click → "Read with Piper"
    E->>S: POST http://127.0.0.1:7845/speak
    S-->>E: Connection refused (ECONNREFUSED)
    E->>E: Show notification "Piper TTS Reader is not running"
```

### Status Check Flow

```mermaid
sequenceDiagram
    participant E as Chrome Extension
    participant S as HTTP Server (:7845)

    E->>S: GET http://127.0.0.1:7845/status
    S-->>E: 200 OK {status: "idle"|"playing", voice: "..."}
    E->>E: Update extension icon/badge
```

## Components and Interfaces

### Component 1: Chrome Extension

**Purpose**: Adds a context menu entry for selected text and sends it to the local app.

**Structure**:
```
chrome-extension/
├── manifest.json       # Extension manifest (Manifest V3)
├── background.js       # Service worker: context menu + HTTP calls
├── icons/
│   ├── icon16.png
│   ├── icon48.png
│   └── icon128.png
└── README.md           # Install instructions
```

**Interface** (background.js responsibilities):
- Register context menu item on extension install
- Listen for context menu click events
- POST selected text to `http://127.0.0.1:7845/speak`
- Handle connection errors with user notifications
- Optionally poll `/status` to update badge

### Component 2: Local HTTP Server (Rust, embedded in app)

**Purpose**: Receives text from the Chrome extension and injects it into the app's state machine.

**Interface**:
```rust
/// HTTP endpoints served by the embedded server
trait TtsHttpServer {
    /// POST /speak - Accept text and start speaking
    /// Request body: { "text": "string" }
    /// Response: { "status": "speaking" } | { "error": "string" }
    fn speak(request: SpeakRequest) -> SpeakResponse;

    /// GET /status - Check app status
    /// Response: { "status": "idle"|"playing"|"synthesizing", "voice": "string" }
    fn status() -> StatusResponse;

    /// POST /stop - Stop current playback
    /// Response: { "status": "stopped" }
    fn stop() -> StopResponse;
}
```

**Responsibilities**:
- Bind to `127.0.0.1:7845` on app startup
- Accept only local connections (127.0.0.1)
- Handle CORS preflight for Chrome extension origin
- Thread-safe access to AppState via `Arc<Mutex<>>`
- Graceful shutdown when app closes

### Component 3: AppState Integration

**Purpose**: Bridge between HTTP server and existing playback logic.

**Interface**:
```rust
impl AppState {
    /// Called by the HTTP server when text arrives from the extension.
    /// Stops any current playback, sets new text, and starts playing.
    pub fn speak_external_text(&mut self, text: String) -> Result<(), String>;
}
```

**Responsibilities**:
- Stop current playback if active
- Set new text content
- Trigger synthesis and playback
- Return error if voices not available

## Data Models

### HTTP Request/Response Models

```rust
/// POST /speak request body
#[derive(Deserialize)]
struct SpeakRequest {
    text: String,
}

/// POST /speak response
#[derive(Serialize)]
struct SpeakResponse {
    status: String, // "speaking" | "queued"
}

/// GET /status response
#[derive(Serialize)]
struct StatusResponse {
    status: String,       // "idle" | "playing" | "synthesizing"
    voice: Option<String>, // current voice name
}

/// Error response (any endpoint)
#[derive(Serialize)]
struct ErrorResponse {
    error: String,
}
```

**Validation Rules**:
- `text` must be non-empty and ≤ 100,000 characters (matches existing MAX_TEXT_LENGTH)
- Requests must originate from 127.0.0.1
- Content-Type must be `application/json` for POST requests

### Chrome Extension Manifest (Manifest V3)

```json
{
  "manifest_version": 3,
  "name": "Read with Piper",
  "version": "1.0",
  "description": "Send selected text to Piper TTS Reader",
  "permissions": ["contextMenus", "notifications"],
  "host_permissions": ["http://127.0.0.1:7845/*"],
  "background": {
    "service_worker": "background.js"
  },
  "icons": {
    "16": "icons/icon16.png",
    "48": "icons/icon48.png",
    "128": "icons/icon128.png"
  }
}
```

## Error Handling

### Error Scenario 1: App Not Running

**Condition**: Chrome extension sends request but the desktop app is not running (connection refused)
**Response**: Extension shows a Chrome notification: "Piper TTS Reader is not running. Please start the app first."
**Recovery**: User starts the app; next request works normally

### Error Scenario 2: Text Too Long

**Condition**: Selected text exceeds 100,000 character limit
**Response**: Server returns 400 with `{"error": "Text exceeds maximum length of 100,000 characters"}`
**Recovery**: Extension shows notification suggesting user select less text

### Error Scenario 3: No Voice Available

**Condition**: App has no voice models installed
**Response**: Server returns 503 with `{"error": "No voice models available"}`
**Recovery**: Extension shows notification directing user to install voice models

### Error Scenario 4: Port Already In Use

**Condition**: Another process occupies port 7845 when app starts
**Response**: App logs a warning and continues without the HTTP server (GUI still works)
**Recovery**: User closes conflicting process and restarts the app

### Error Scenario 5: Playback Already Active

**Condition**: Extension sends new text while app is already speaking
**Response**: Server stops current playback, starts new text, returns `{"status": "speaking"}`
**Recovery**: Automatic — new text preempts old playback

## Testing Strategy

### Unit Testing Approach

- Test `SpeakRequest` deserialization and validation (empty text, oversized text, valid text)
- Test `AppState::speak_external_text` state transitions
- Test CORS header generation
- Mock HTTP server responses for extension background script tests

### Integration Testing Approach

- Start the app, send HTTP requests to `/speak` and `/status`, verify responses
- Test that sending text via HTTP produces the same behavior as typing text in the GUI and clicking Play
- Test concurrent requests (rapid repeated sends)
- Test connection from Chrome extension in developer mode

### Manual Testing

- Install extension in Chrome developer mode
- Select text on various websites, right-click, verify playback starts
- Test with special characters, Unicode, very long selections
- Test error notifications when app is not running

## Security Considerations

- **Local-only binding**: Server binds to `127.0.0.1`, never `0.0.0.0` — not accessible from network
- **No authentication needed**: Since it's local-only on a personal machine, no API key required
- **CORS restricted**: Only allow requests from Chrome extension origins (`chrome-extension://...`)
- **Input sanitization**: Text is passed directly to Piper stdin (same as GUI path), which handles it safely
- **No command injection**: Text is never interpolated into shell commands; it's written to Piper's stdin pipe

## Performance Considerations

- HTTP server runs on a separate thread with minimal overhead (~1 thread, idle when not receiving)
- Request handling is near-instant — only sets text and triggers playback
- No polling from the extension side needed (fire-and-forget for `/speak`)
- Server uses a lightweight HTTP library (tiny_http or the std-based approach) to avoid bloating the binary

## Dependencies

### Rust (new dependencies for the desktop app)

| Crate | Purpose | Notes |
|-------|---------|-------|
| `tiny_http` | Minimal HTTP server | ~50KB, no async runtime needed, fits the sync architecture |
| `serde_json` | JSON parsing (already a dependency) | Already in Cargo.toml |

### Chrome Extension

- No external dependencies — uses built-in Chrome APIs (`chrome.contextMenus`, `fetch`, `chrome.notifications`)
- Manifest V3 (current Chrome standard)

## Installation & Setup

### Extension Installation (Developer Mode)

1. Build the updated Rust app (includes HTTP server)
2. Open Chrome → `chrome://extensions/`
3. Enable "Developer mode"
4. Click "Load unpacked" → select the `chrome-extension/` directory
5. The "Read with Piper" context menu item appears when text is selected

### Automated Setup (optional enhancement)

A script (`install-extension.sh`) could:
- Build the Rust binary
- Print instructions for loading the extension in Chrome (cannot be automated due to Chrome security)
- Verify the app starts and the HTTP server is reachable on port 7845


## Correctness Properties

*A property is a characteristic or behavior that should hold true across all valid executions of a system — essentially, a formal statement about what the system should do. Properties serve as the bridge between human-readable specifications and machine-verifiable correctness guarantees.*

### Property 1: Valid speak requests produce correct response

*For any* non-empty, non-whitespace-only text string of length ≤ 100,000 characters, sending a POST request to /speak with a valid JSON body containing that text and a valid chrome-extension:// Origin header SHALL result in a 200 response with body {"status": "speaking"}.

**Validates: Requirements 3.1, 9.1**

### Property 2: Invalid requests produce appropriate error responses

*For any* request to /speak that has an empty "text" field, a whitespace-only "text" field, a "text" field exceeding 100,000 characters, an invalid JSON body, or a missing Content-Type application/json header, the Local_Server SHALL respond with HTTP 400 and a JSON body containing an "error" field.

**Validates: Requirements 3.2, 3.3, 3.4**

### Property 3: Whitespace-only text is rejected

*For any* string composed entirely of whitespace characters (spaces, tabs, newlines), both the Extension and the Local_Server SHALL reject it: the Extension SHALL not send a request and SHALL display a notification; the Local_Server SHALL respond with HTTP 400 if such text reaches it.

**Validates: Requirements 2.4, 3.2**

### Property 4: CORS enforcement restricts origins

*For any* HTTP request to the Local_Server: if the Origin header matches the chrome-extension:// scheme, the response SHALL include Access-Control-Allow-Origin set to that origin and the request SHALL be processed normally; if the Origin header does not match the chrome-extension:// scheme or is absent, the Local_Server SHALL reject the request with HTTP 403 and an empty body. For preflight OPTIONS requests from a valid chrome-extension:// origin, the Local_Server SHALL respond with status 204 and include Access-Control-Allow-Origin, Access-Control-Allow-Methods, and Access-Control-Allow-Headers headers.

**Validates: Requirements 8.2, 8.3, 8.4, 8.5, 8.6**

### Property 5: Status endpoint reflects actual app state

*For any* app state (idle, playing, or synthesizing), a GET request to /status SHALL return HTTP 200 with a JSON body where the "status" field matches the actual current app state, is one of the allowed values {"idle", "playing", "synthesizing"}, and optionally includes a "voice" field with the current voice name.

**Validates: Requirements 4.1, 4.2**

### Property 6: Stop endpoint halts playback

*For any* app state (idle or playing), a POST request to /stop SHALL return HTTP 200 with body {"status": "stopped"} and the app SHALL not be playing audio afterward.

**Validates: Requirements 5.1, 5.2**

### Property 7: Playback preemption

*For any* pair of valid text strings (A, B), if A is currently being played or synthesized and a /speak request with B is received, the Local_Server SHALL stop the current playback or cancel the in-progress synthesis within 100 milliseconds, begin synthesis and playback of B, and respond with HTTP 200 and {"status": "speaking"} only after the previous operation has been stopped and the new synthesis has started.

**Validates: Requirements 10.1, 10.2, 10.4**

### Property 8: Text preservation through pipeline

*For any* text string selected by the user in Chrome (up to 100,000 characters), the Extension SHALL construct a POST request to http://127.0.0.1:7845/speak with a JSON body {"text": <selected_text>} where the text field is identical to the selected text. The Local_Server SHALL pass that text to Piper_CLI via stdin without modification, including multi-byte Unicode characters, control characters, newlines, and shell metacharacters (which SHALL not be interpreted because Piper_CLI is invoked directly as a subprocess, not via a shell).

**Validates: Requirements 1.4, 2.1, 2.2, 9.2, 9.3**

### Property 9: Error notifications clear badge

*For any* error scenario in the Extension (connection refused, timeout, non-200 response), when an error notification is displayed, the Extension SHALL clear any "Playing" badge from the extension icon.

**Validates: Requirements 7.5, 2.5**

### Property 10: Unexpected error status produces generic notification

*For any* HTTP response status from the Local_Server that is not 200, 400, or 503, the Extension SHALL show a Chrome notification with the message "An error occurred while sending text to Piper TTS Reader."

**Validates: Requirements 7.4**
