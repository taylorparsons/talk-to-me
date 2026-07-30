# Implementation Plan: Chrome TTS Extension

## Overview

This plan implements a Chrome extension that sends selected text to the Piper TTS Reader desktop app via a local HTTP server embedded in the Rust binary. The implementation covers: adding the `tiny_http` dependency, building the HTTP server module with CORS and validation, integrating with AppState, wiring into the app lifecycle, and creating the Chrome extension files.

## Tasks

- [x] 1. Add dependency and create HTTP server module skeleton
  - [x] 1.1 Add tiny_http dependency to Cargo.toml
    - Add `tiny_http = "0.12"` to `[dependencies]` in Cargo.toml
    - _Requirements: 6.1_

  - [x] 1.2 Create `src/http_server.rs` module with request/response data models
    - Define `SpeakRequest`, `SpeakResponse`, `StatusResponse`, `ErrorResponse` structs with serde derives
    - Define `MAX_TEXT_LENGTH` constant (100,000)
    - Add `mod http_server;` to `main.rs`
    - _Requirements: 3.1, 9.1_

- [x] 2. Implement HTTP server core logic
  - [x] 2.1 Implement CORS validation and preflight handling
    - Write `validate_origin()` function that checks Origin header matches `chrome-extension://` scheme
    - Write `handle_preflight()` function returning 204 with CORS headers for OPTIONS requests
    - Reject requests with missing or non-chrome-extension:// Origin with 403 and empty body
    - Add `Access-Control-Allow-Origin` header set to requesting origin on valid requests
    - _Requirements: 8.2, 8.3, 8.4, 8.5, 8.6_

  - [x] 2.2 Implement POST /speak endpoint handler
    - Validate Content-Type is `application/json`, return 400 if not
    - Parse JSON body into `SpeakRequest`, return 400 on parse failure
    - Validate text is non-empty, non-whitespace-only, and ≤ MAX_TEXT_LENGTH characters
    - Strip null bytes (U+0000) from text before processing
    - Return 400 with descriptive error JSON for validation failures
    - Return 405 for non-POST methods on /speak
    - On valid request: lock AppState, call `speak_external_text()`, return 200 `{"status": "speaking"}`
    - _Requirements: 3.1, 3.2, 3.3, 3.4, 3.5, 9.1, 9.3, 9.4, 10.1, 10.2_

  - [x] 2.3 Implement GET /status endpoint handler
    - Lock AppState, read current status (Idle/Playing/Synthesizing)
    - Return 200 with JSON `{"status": "<state>", "voice": "<name>"}` reflecting actual app state
    - _Requirements: 4.1, 4.2_

  - [x] 2.4 Implement POST /stop endpoint handler
    - Lock AppState, call `on_stop_clicked()` to halt playback
    - Return 200 with JSON `{"status": "stopped"}` regardless of prior state
    - _Requirements: 5.1, 5.2_

  - [ ]* 2.5 Write property tests for CORS validation (Property 4)
    - **Property 4: CORS enforcement restricts origins**
    - Test that chrome-extension:// origins are accepted and others are rejected with 403
    - **Validates: Requirements 8.2, 8.3, 8.4, 8.5, 8.6**

  - [ ]* 2.6 Write property tests for input validation (Properties 2, 3)
    - **Property 2: Invalid requests produce appropriate error responses**
    - **Property 3: Whitespace-only text is rejected**
    - Test empty, whitespace-only, oversized, and malformed inputs all return 400
    - **Validates: Requirements 3.2, 3.3, 3.4, 9.1**

- [x] 3. Implement AppState integration
  - [x] 3.1 Add `speak_external_text` method to AppState
    - Stop any current playback (preemption)
    - Set `self.text` to the new text
    - Check that voices are available (return 503-worthy error if not)
    - Trigger synthesis and playback via existing `on_play_clicked()` logic
    - Return `Ok(())` on success or `Err(String)` with reason on failure
    - _Requirements: 3.1, 10.1, 10.2, 10.4_

  - [ ]* 3.2 Write unit tests for `speak_external_text`
    - Test state transitions: idle → speaking, playing → stop → speaking
    - Test error case when no voices available
    - **Validates: Requirements 3.1, 10.1, 10.2**

- [x] 4. Checkpoint - Core server logic
  - Ensure all tests pass, ask the user if questions arise.

- [x] 5. Wire HTTP server into application lifecycle
  - [x] 5.1 Implement server start/stop lifecycle in `http_server.rs`
    - Write `start_server(app_state: Arc<Mutex<AppState>>)` function that:
      - Binds `tiny_http::Server` to `127.0.0.1:7845`
      - On bind failure (port in use), logs warning and returns without panic
      - Spawns a thread that loops accepting requests and dispatching to handlers
    - Write shutdown mechanism using an `Arc<AtomicBool>` flag checked each loop iteration
    - Server should complete in-flight request before stopping
    - _Requirements: 6.1, 6.2, 6.3, 6.4, 6.5, 8.1_

  - [x] 5.2 Integrate server startup into `main.rs`
    - Wrap `AppState` in `Arc<Mutex<>>` and share between GUI and HTTP server
    - Start HTTP server thread before `eframe::run_native()`
    - Set shutdown flag when the eframe app closes
    - Adjust `PiperReaderApp` to use the shared `Arc<Mutex<AppState>>` for GUI updates
    - _Requirements: 6.1, 6.2_

  - [ ]* 5.3 Write integration tests for server lifecycle
    - Test that server binds and responds to requests
    - Test graceful shutdown completes in-flight requests
    - Test port-conflict scenario logs warning and app continues
    - **Validates: Requirements 6.1, 6.2, 6.3**

- [x] 6. Checkpoint - Server integration
  - Ensure all tests pass, ask the user if questions arise.

- [x] 7. Create Chrome extension
  - [x] 7.1 Create extension manifest and directory structure
    - Create `chrome-extension/` directory in project root
    - Write `manifest.json` with Manifest V3, permissions `["contextMenus", "notifications"]`, host_permissions `["http://127.0.0.1:7845/*"]`, service_worker `background.js`
    - Create placeholder icon PNGs (16x16, 48x48, 128x128) in `chrome-extension/icons/`
    - _Requirements: 11.1, 11.2, 11.3, 11.4_

  - [x] 7.2 Implement background.js service worker
    - Register context menu item "Read with Piper" on `chrome.runtime.onInstalled` with `contexts: ["selection"]`
    - On context menu click: capture `selectionText`, validate non-empty/non-whitespace
    - Truncate text to 100,000 chars if needed, show notification about truncation
    - POST to `http://127.0.0.1:7845/speak` with JSON body and 5-second timeout (AbortController)
    - On 200 response: set badge text "▶" (Playing)
    - On connection refused/timeout: show notification "Piper TTS Reader is not running. Please start the app first."
    - On 400 (text too long): show notification "Selected text is too long. Please select less text (max 100,000 characters)."
    - On 503 (no voice): show notification "No voice models installed. Please add voice models to ~/.local/share/piper-reader/models/"
    - On other errors: show notification "An error occurred while sending text to Piper TTS Reader."
    - On any error: clear badge
    - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5, 2.1, 2.2, 2.3, 2.4, 2.5, 7.1, 7.2, 7.3, 7.4, 7.5_

- [x] 8. Final wiring and documentation
  - [x] 8.1 Add 503 response for no-voice-available in /speak handler
    - In the /speak handler, if `speak_external_text` returns an error indicating no voices, respond with 503 and appropriate error JSON
    - _Requirements: 7.3_

  - [x] 8.2 Update README.md with Chrome extension installation instructions
    - Add a section explaining how to load the extension in Chrome developer mode
    - Document the requirement that the desktop app must be running
    - List the extension's permissions and what they're used for
    - _Requirements: 11.1_

- [-] 9. Final checkpoint
  - Ensure all tests pass, ask the user if questions arise.

## Notes

- Tasks marked with `*` are optional and can be skipped for faster MVP
- Each task references specific requirements for traceability
- Checkpoints ensure incremental validation
- Property tests validate universal correctness properties from the design document
- The Chrome extension uses only built-in Chrome APIs (no npm/bundler needed)
- The Rust HTTP server uses `tiny_http` which requires no async runtime, fitting the existing synchronous architecture
- AppState sharing between GUI thread and HTTP server thread requires wrapping in `Arc<Mutex<>>`

## Task Dependency Graph

```json
{
  "waves": [
    { "id": 0, "tasks": ["1.1"] },
    { "id": 1, "tasks": ["1.2", "7.1"] },
    { "id": 2, "tasks": ["2.1", "3.1"] },
    { "id": 3, "tasks": ["2.2", "2.3", "2.4", "3.2"] },
    { "id": 4, "tasks": ["2.5", "2.6", "5.1", "7.2"] },
    { "id": 5, "tasks": ["5.2", "8.1"] },
    { "id": 6, "tasks": ["5.3", "8.2"] }
  ]
}
```
