# Requirements Document

## Introduction

This document specifies the requirements for the Chrome TTS Extension feature, which enables users to right-click selected text in Chrome and have it read aloud by the Piper TTS Reader desktop application. The system consists of a Chrome extension (Manifest V3) that communicates with a local HTTP server embedded in the Rust desktop application.

## Glossary

- **Extension**: The Chrome browser extension ("Read with Piper") that provides context menu integration and communicates with the Local_Server
- **Local_Server**: The HTTP server embedded in the Piper TTS Reader desktop application, bound to 127.0.0.1:7845
- **App**: The Piper TTS Reader desktop application that synthesizes and plays audio
- **Context_Menu**: The right-click menu entry ("Read with Piper") that appears when text is selected in Chrome
- **Badge**: The visual indicator on the extension icon showing current playback status
- **MAX_TEXT_LENGTH**: The maximum allowed text length of 100,000 characters
- **Piper_CLI**: The Piper text-to-speech command-line tool invoked as a subprocess for synthesis

## Requirements

### Requirement 1: Context Menu Registration

**User Story:** As a user, I want a "Read with Piper" option in my right-click menu when I select text, so that I can quickly send text to be read aloud.

#### Acceptance Criteria

1. WHEN the Extension is installed, THE Extension SHALL register a context menu item titled "Read with Piper"
2. WHILE one or more non-whitespace characters are selected on a web page, THE Context_Menu SHALL display the "Read with Piper" option in the right-click menu
3. IF no text is selected or the selection contains only whitespace characters, THEN THE Context_Menu SHALL not display the "Read with Piper" option
4. WHEN the user clicks the "Read with Piper" context menu item, THE Extension SHALL capture the selected text (up to 100,000 characters) and initiate the text-to-speech workflow with that text
5. IF the selected text exceeds 100,000 characters when the user clicks "Read with Piper", THEN THE Extension SHALL truncate the text to 100,000 characters and display a notification indicating the text was truncated

### Requirement 2: Text Submission to Local Server

**User Story:** As a user, I want selected text sent to my desktop app when I click "Read with Piper", so that I hear the text spoken aloud.

#### Acceptance Criteria

1. WHEN the user clicks "Read with Piper" from the Context_Menu with text selected, THE Extension SHALL send a POST request to http://127.0.0.1:7845/speak with a JSON body of the form `{"text": "<selected text>"}` within a timeout of 5 seconds
2. THE Extension SHALL set the Content-Type header to "application/json" for POST requests to the Local_Server
3. WHEN the Local_Server responds with status 200, THE Extension SHALL display a "Playing" badge text on the extension icon
4. IF the selected text is empty or contains only whitespace characters when the user clicks "Read with Piper", THEN THE Extension SHALL not send a request and SHALL display a notification indicating no text is selected
5. IF the POST request to the Local_Server fails due to connection refusal, network error, timeout (exceeding 5 seconds), or a non-200 response status, THEN THE Extension SHALL display a notification indicating that the local server is unreachable or returned an error, and SHALL not display the "Playing" badge

### Requirement 3: Speak Endpoint

**User Story:** As an extension developer, I want a /speak endpoint on the local server, so that the extension can submit text for playback.

#### Acceptance Criteria

1. WHEN the Local_Server receives a POST request to /speak with a valid JSON body containing a "text" field that is non-empty, not whitespace-only, and does not exceed MAX_TEXT_LENGTH characters, THE Local_Server SHALL stop any current playback, accept the new text for synthesis and playback, and respond with HTTP 200 and a JSON body {"status": "speaking"} before synthesis completes
2. IF the Local_Server receives a POST request to /speak with a "text" field that is empty or contains only whitespace characters, THEN THE Local_Server SHALL respond with HTTP 400 and a JSON body containing an "error" field describing the validation failure
3. IF the Local_Server receives a POST request to /speak with a "text" field exceeding MAX_TEXT_LENGTH characters, THEN THE Local_Server SHALL respond with HTTP 400 and a JSON body containing an "error" field indicating the text exceeds the maximum allowed length
4. IF the Local_Server receives a POST request to /speak without a valid JSON body or without Content-Type application/json header, THEN THE Local_Server SHALL respond with HTTP 400 and a JSON body containing an "error" field describing the parse or content-type failure
5. IF the Local_Server receives a request to /speak using an HTTP method other than POST, THEN THE Local_Server SHALL respond with HTTP 405 and a JSON body containing an "error" field indicating the method is not allowed

### Requirement 4: Status Endpoint

**User Story:** As an extension developer, I want a /status endpoint, so that the extension can check whether the app is running and what state it is in.

#### Acceptance Criteria

1. WHEN the Local_Server receives a GET request to /status, THE Local_Server SHALL respond with 200 and a JSON body containing a "status" field with value "idle", "playing", or "synthesizing", and an optional "voice" field with the current voice name
2. THE Local_Server SHALL reflect the actual current state of the App in the /status response

### Requirement 5: Stop Endpoint

**User Story:** As a user, I want to be able to stop playback from the extension, so that I can silence the audio without switching to the desktop app.

#### Acceptance Criteria

1. WHEN the Local_Server receives a POST request to /stop, THE Local_Server SHALL stop any active playback and respond with 200 and a JSON body {"status": "stopped"}
2. WHEN the Local_Server receives a POST request to /stop while no playback is active, THE Local_Server SHALL respond with 200 and a JSON body {"status": "stopped"}

### Requirement 6: Server Lifecycle

**User Story:** As a user, I want the HTTP server to start and stop automatically with the app, so that I do not need to manage it separately.

#### Acceptance Criteria

1. WHEN the App starts, THE Local_Server SHALL bind to 127.0.0.1:7845 and begin accepting HTTP requests within 2 seconds of application launch
2. WHEN the App closes, THE Local_Server SHALL shut down gracefully within 5 seconds, completing any in-flight request before releasing the bound port
3. IF port 7845 is already in use when the App starts, THEN THE App SHALL log a warning indicating the port conflict and SHALL continue running without the Local_Server, disabling any functionality that depends on the Local_Server
4. IF the Local_Server encounters a fatal error after startup (e.g., the listening socket is closed by the OS), THEN THE App SHALL log a warning indicating the server is no longer available and SHALL continue running without the Local_Server
5. WHILE the Local_Server is running, THE Local_Server SHALL accept connections only from the loopback address (127.0.0.1) and SHALL reject connection attempts from non-loopback addresses

### Requirement 7: Error Handling in Extension

**User Story:** As a user, I want clear error notifications when something goes wrong, so that I know what to do to fix the problem.

#### Acceptance Criteria

1. IF the Extension cannot connect to the Local_Server within 5 seconds (connection refused or timeout), THEN THE Extension SHALL show a Chrome notification with the message "Piper TTS Reader is not running. Please start the app first."
2. IF the Local_Server responds with a 400 status and an error body indicating text too long, THEN THE Extension SHALL show a Chrome notification with the message "Selected text is too long. Please select less text (max 100,000 characters)."
3. IF the Local_Server responds with a 503 status indicating no voice models available, THEN THE Extension SHALL show a Chrome notification with the message "No voice models installed. Please add voice models to ~/.local/share/piper-reader/models/"
4. IF the Local_Server responds with any unexpected error status (not 200, 400, or 503), THEN THE Extension SHALL show a Chrome notification with the message "An error occurred while sending text to Piper TTS Reader."
5. WHEN an error notification is displayed, THE Extension SHALL clear any "Playing" badge from the extension icon

### Requirement 8: Security

**User Story:** As a user, I want the local server to be secure against external access, so that only my browser can control the app.

#### Acceptance Criteria

1. THE Local_Server SHALL bind exclusively to 127.0.0.1 on a single configured port, such that the operating system refuses TCP connections originating from any non-loopback network interface
2. THE Local_Server SHALL include an `Access-Control-Allow-Origin` header in every response, set to the requesting origin only when that origin matches the `chrome-extension://` scheme; for all other origins the header SHALL be omitted
3. WHEN the Local_Server receives a CORS preflight OPTIONS request from a chrome-extension:// origin, THE Local_Server SHALL respond with status 204, `Access-Control-Allow-Origin` set to the requesting origin, `Access-Control-Allow-Methods` listing the supported HTTP methods, and `Access-Control-Allow-Headers` listing the supported request headers
4. WHEN the Local_Server receives a request with an Origin header that does not match the chrome-extension:// scheme, THE Local_Server SHALL reject the request with a 403 response and an empty body
5. IF the Local_Server receives a request that contains no Origin header, THEN THE Local_Server SHALL reject the request with a 403 response and an empty body
6. WHEN the Local_Server receives a request on a valid chrome-extension:// origin, THE Local_Server SHALL process the request normally and include CORS headers in the response

### Requirement 9: Input Validation and Sanitization

**User Story:** As a developer, I want all input validated before processing, so that the app handles edge cases safely.

#### Acceptance Criteria

1. THE Local_Server SHALL validate that the "text" field in /speak requests is non-empty (at least one non-whitespace character) and does not exceed 100,000 characters in length
2. THE Local_Server SHALL invoke Piper_CLI directly as a subprocess (not via a shell) and pass text via the subprocess stdin pipe, so that shell metacharacters in the text are not interpreted
3. WHEN the "text" field contains multi-byte Unicode characters (such as emoji, CJK, or accented characters), control characters, newlines, or shell metacharacters, THE Local_Server SHALL pass the text to Piper_CLI without modification and synthesis SHALL proceed normally
4. IF the "text" field contains null bytes (U+0000), THEN THE Local_Server SHALL strip null bytes from the text before passing it to Piper_CLI via stdin

### Requirement 10: Playback Preemption

**User Story:** As a user, I want new text to replace whatever is currently being read, so that I do not have to manually stop playback before sending new text.

#### Acceptance Criteria

1. WHEN the Local_Server receives a /speak request while the App is currently playing audio, THE Local_Server SHALL stop the current playback within 100 milliseconds and then initiate synthesis and playback of the new text
2. WHEN playback is preempted, THE Local_Server SHALL respond with HTTP 200 and {"status": "speaking"} only after the current playback has been stopped and synthesis of the new text has started successfully
3. IF the new synthesis fails after the previous playback has been preempted, THEN THE Local_Server SHALL respond with HTTP 200 and {"status": "error"} and THE App SHALL transition to Error state with a message indicating the synthesis failure reason
4. IF the Local_Server receives a /speak request while the App is in Synthesizing state (not yet playing), THE Local_Server SHALL cancel the in-progress synthesis, terminate any running Piper_CLI subprocess within 100 milliseconds, and begin synthesis of the new text

### Requirement 11: Extension Manifest and Permissions

**User Story:** As a user, I want the extension to request only the minimum permissions needed, so that I can trust it is not accessing unnecessary data.

#### Acceptance Criteria

1. THE Extension SHALL use Manifest V3 format
2. THE Extension SHALL request only the "contextMenus" and "notifications" permissions
3. THE Extension SHALL declare host_permissions limited to "http://127.0.0.1:7845/*"
4. THE Extension SHALL use a service worker (background.js) as the background script
