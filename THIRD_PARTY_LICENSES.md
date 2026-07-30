# Third-Party Licenses

This project uses the following third-party software:

## Piper TTS

- **Project**: https://github.com/rhasspy/piper
- **License**: MIT License
- **Copyright**: Copyright (c) 2023 Michael Hansen
- **Usage**: This application invokes the Piper CLI binary as an external subprocess for text-to-speech synthesis. Piper is not bundled with this software — it must be installed separately.

## Piper Voice Models

- **Project**: https://huggingface.co/rhasspy/piper-voices
- **License**: Various (see individual model cards on Hugging Face for specific licenses)
- **Usage**: Voice model files (.onnx + .onnx.json) are downloaded separately by the user and stored locally.

## Rust Crate Dependencies

| Crate | License | URL |
|-------|---------|-----|
| eframe / egui | MIT / Apache-2.0 | https://github.com/emilk/egui |
| rodio | MIT / Apache-2.0 | https://github.com/RustAudio/rodio |
| tiny_http | MIT / Apache-2.0 | https://github.com/tiny-http/tiny-http |
| serde / serde_json | MIT / Apache-2.0 | https://github.com/serde-rs/serde |
| anyhow | MIT / Apache-2.0 | https://github.com/dtolnay/anyhow |
