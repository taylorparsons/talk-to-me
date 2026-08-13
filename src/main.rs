use std::sync::{Arc, Mutex};

mod app_state;
mod audio_player;
mod failure_forensics;
mod gui;
mod http_server;
mod models;
mod playback_diagnostics;
mod settings;
mod speed_control;
mod text_tracker;
mod tts_engine;
mod voice_manager;

fn main() -> eframe::Result<()> {
    let diagnostics = playback_diagnostics::Diagnostics::stderr();
    diagnostics.record(&playback_diagnostics::PlaybackEvent::AppStarted {
        run_id: playback_diagnostics::next_run_id(),
        process_id: std::process::id(),
    });

    // Load settings and discover voices
    let settings = settings::Settings::load();
    let models_dir = voice_manager::default_models_dir();
    let voices = voice_manager::discover_voices(&models_dir);

    // Create shared AppState
    let app_state = Arc::new(Mutex::new(app_state::AppState::new_with_diagnostics(
        voices,
        settings.length_scale,
        diagnostics,
    )));

    // Start HTTP server (runs on background thread)
    let _shutdown = http_server::start_server(app_state.clone());

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([800.0, 600.0])
            .with_title("Piper TTS Reader"),
        ..Default::default()
    };

    let app_state_for_gui = app_state.clone();
    eframe::run_native(
        "Piper TTS Reader",
        options,
        Box::new(move |_cc| Ok(Box::new(gui::PiperReaderApp::new(app_state_for_gui)))),
    )
}
