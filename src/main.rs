mod app_state;
mod audio_player;
mod gui;
mod models;
mod settings;
mod speed_control;
mod text_tracker;
mod tts_engine;
mod voice_manager;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([800.0, 600.0])
            .with_title("Piper TTS Reader"),
        ..Default::default()
    };

    eframe::run_native(
        "Piper TTS Reader",
        options,
        Box::new(|_cc| Ok(Box::new(gui::PiperReaderApp::default()))),
    )
}
