use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tiny_http::{Header, Request, Response, StatusCode};

use crate::app_state::AppState;
use crate::models::AppStatus;

/// Maximum allowed text length for /speak requests (100,000 characters).
pub const MAX_TEXT_LENGTH: usize = 100_000;

/// POST /speak request body.
#[derive(Deserialize)]
pub struct SpeakRequest {
    pub text: String,
}

/// POST /speak response body.
#[derive(Serialize)]
pub struct SpeakResponse {
    pub status: String,
}

/// GET /status response body.
#[derive(Serialize)]
pub struct StatusResponse {
    pub status: String,
    pub voice: Option<String>,
}

/// Error response body (any endpoint).
#[derive(Serialize)]
pub struct ErrorResponse {
    pub error: String,
}

/// Start the HTTP server on a background thread.
/// Binds to 127.0.0.1:7845. If the port is in use, logs a warning and returns None.
/// Returns the shutdown flag that can be set to true to stop the server.
pub fn start_server(app_state: Arc<Mutex<AppState>>) -> Option<Arc<AtomicBool>> {
    let server = match tiny_http::Server::http("127.0.0.1:7845") {
        Ok(s) => s,
        Err(e) => {
            eprintln!(
                "[HTTP Server] Warning: Could not bind to 127.0.0.1:7845 ({}). Server disabled.",
                e
            );
            return None;
        }
    };

    println!("[HTTP Server] Listening on http://127.0.0.1:7845");

    let shutdown = Arc::new(AtomicBool::new(false));
    let shutdown_clone = shutdown.clone();

    thread::spawn(move || {
        loop {
            // Check shutdown flag
            if shutdown_clone.load(Ordering::Relaxed) {
                break;
            }

            // Accept request with a short timeout so we can check shutdown periodically
            match server.recv_timeout(Duration::from_millis(500)) {
                Ok(Some(request)) => {
                    handle_request(request, &app_state);
                }
                Ok(None) => {
                    // Timeout, no request — loop back and check shutdown
                    continue;
                }
                Err(_) => {
                    // Server error — exit loop
                    eprintln!("[HTTP Server] Error accepting connection, shutting down");
                    break;
                }
            }
        }
        println!("[HTTP Server] Shut down");
    });

    Some(shutdown)
}

/// Route an incoming request to the appropriate handler.
fn handle_request(request: Request, app_state: &Arc<Mutex<AppState>>) {
    // Validate CORS origin
    let origin = match validate_origin(&request) {
        Some(o) => o,
        None => {
            reject_cors(request);
            return;
        }
    };

    // Handle OPTIONS preflight
    if request.method() == &tiny_http::Method::Options {
        handle_preflight(request, &origin);
        return;
    }

    // Route by URL path
    let url = request.url().to_string();
    match url.as_str() {
        "/speak" => handle_speak(request, app_state, &origin),
        "/status" => handle_status(request, app_state, &origin),
        "/stop" => handle_stop(request, app_state, &origin),
        _ => {
            // 404 Not Found
            respond_error_on(request, 404, "Not found", &origin);
        }
    }
}

/// Validates that the request has an Origin header matching the `chrome-extension://` scheme.
/// Returns `Some(origin)` if valid, `None` otherwise.
fn validate_origin(request: &Request) -> Option<String> {
    for header in request.headers() {
        if header.field.as_str().to_ascii_lowercase() == "origin" {
            let value = header.value.as_str();
            if value.starts_with("chrome-extension://") {
                return Some(value.to_string());
            } else {
                return None;
            }
        }
    }
    // No Origin header present
    None
}

/// Returns CORS headers for a validated chrome-extension origin.
fn cors_headers(origin: &str) -> Vec<Header> {
    vec![
        Header::from_bytes(
            "Access-Control-Allow-Origin",
            origin.as_bytes(),
        )
        .unwrap(),
        Header::from_bytes(
            "Access-Control-Allow-Methods",
            "GET, POST, OPTIONS",
        )
        .unwrap(),
        Header::from_bytes(
            "Access-Control-Allow-Headers",
            "Content-Type",
        )
        .unwrap(),
    ]
}

/// Handles a CORS preflight OPTIONS request by responding with 204 No Content
/// and the appropriate CORS headers.
fn handle_preflight(request: Request, origin: &str) {
    let headers = cors_headers(origin);
    let mut response = Response::empty(StatusCode(204));
    for header in headers {
        response.add_header(header);
    }
    let _ = request.respond(response);
}

/// Rejects a request that fails CORS validation with 403 Forbidden and an empty body.
fn reject_cors(request: Request) {
    let response = Response::empty(StatusCode(403));
    let _ = request.respond(response);
}

// ─── Endpoint Handlers ───────────────────────────────────────────────────────

/// Handles POST /speak requests.
/// Validates input, calls speak_external_text on AppState, returns appropriate response.
pub fn handle_speak(mut request: Request, app_state: &Arc<Mutex<AppState>>, origin: &str) {
    // Check method is POST
    if *request.method() != tiny_http::Method::Post {
        let error = ErrorResponse {
            error: "Method not allowed. Use POST.".to_string(),
        };
        respond_json_on(request, 405, &error, origin);
        return;
    }

    // Check Content-Type header includes application/json
    let has_json_content_type = request.headers().iter().any(|h| {
        h.field.as_str().to_ascii_lowercase() == "content-type"
            && h.value.as_str().to_ascii_lowercase().contains("application/json")
    });
    if !has_json_content_type {
        let error = ErrorResponse {
            error: "Content-Type must be application/json".to_string(),
        };
        respond_json_on(request, 400, &error, origin);
        return;
    }

    // Read and parse body
    let mut body = String::new();
    if request.as_reader().read_to_string(&mut body).is_err() {
        let error = ErrorResponse {
            error: "Failed to read request body".to_string(),
        };
        respond_json_on(request, 400, &error, origin);
        return;
    }

    let speak_req: SpeakRequest = match serde_json::from_str(&body) {
        Ok(r) => r,
        Err(_) => {
            let error = ErrorResponse {
                error: "Invalid JSON body".to_string(),
            };
            respond_json_on(request, 400, &error, origin);
            return;
        }
    };

    // Validate text: non-empty, non-whitespace-only
    let text = speak_req.text;
    if text.trim().is_empty() {
        let error = ErrorResponse {
            error: "Text field is empty or contains only whitespace".to_string(),
        };
        respond_json_on(request, 400, &error, origin);
        return;
    }

    // Validate text length
    if text.len() > MAX_TEXT_LENGTH {
        let error = ErrorResponse {
            error: "Text exceeds maximum length of 100,000 characters".to_string(),
        };
        respond_json_on(request, 400, &error, origin);
        return;
    }

    // Strip null bytes (U+0000) before processing
    let text = text.replace('\0', "");

    // Lock AppState and call speak_external_text
    let mut state = app_state.lock().unwrap();
    match state.speak_external_text(text) {
        Ok(()) => {
            let resp = SpeakResponse {
                status: "speaking".to_string(),
            };
            drop(state);
            respond_json_on(request, 200, &resp, origin);
        }
        Err(e) => {
            drop(state);
            // No voices available → 503
            if e.contains("No voice") {
                respond_error_on(request, 503, &e, origin);
            } else {
                respond_error_on(request, 500, &e, origin);
            }
        }
    }
}

/// Handles GET /status requests.
/// Returns current app state and selected voice.
pub fn handle_status(request: Request, app_state: &Arc<Mutex<AppState>>, origin: &str) {
    let state = app_state.lock().unwrap();
    let status_str = match &state.status {
        AppStatus::Idle => "idle",
        AppStatus::Playing => "playing",
        AppStatus::Paused => "paused",
        AppStatus::Synthesizing { .. } => "synthesizing",
        AppStatus::Error { .. } => "idle", // report as idle for extension purposes
    };
    let voice = state
        .voices
        .get(state.selected_voice_index)
        .map(|v| v.to_string());
    drop(state);

    let resp = StatusResponse {
        status: status_str.to_string(),
        voice,
    };
    respond_json_on(request, 200, &resp, origin);
}

/// Handles POST /stop requests.
/// Stops any active playback and returns confirmation.
pub fn handle_stop(request: Request, app_state: &Arc<Mutex<AppState>>, origin: &str) {
    let mut state = app_state.lock().unwrap();
    state.on_stop_clicked();
    drop(state);

    let resp = SpeakResponse {
        status: "stopped".to_string(),
    };
    respond_json_on(request, 200, &resp, origin);
}

// ─── Response Helpers ────────────────────────────────────────────────────────

/// Send a JSON response with CORS headers.
fn respond_json_on<T: Serialize>(request: Request, status: u16, body: &T, origin: &str) {
    let json = serde_json::to_string(body).unwrap_or_default();
    let mut response = Response::from_string(json).with_status_code(StatusCode(status));
    for h in cors_headers(origin) {
        response.add_header(h);
    }
    response.add_header(Header::from_bytes("Content-Type", "application/json").unwrap());
    let _ = request.respond(response);
}

/// Send an error JSON response with CORS headers.
fn respond_error_on(request: Request, status: u16, message: &str, origin: &str) {
    let error = ErrorResponse {
        error: message.to_string(),
    };
    respond_json_on(request, status, &error, origin);
}
