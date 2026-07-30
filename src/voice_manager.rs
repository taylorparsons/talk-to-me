use crate::models::{Quality, VoiceInfo};
use serde::Deserialize;
use std::fs;
use std::path::Path;

/// JSON structure for Piper voice config files.
#[derive(Deserialize)]
struct VoiceConfig {
    #[serde(default)]
    dataset: Option<String>,
    #[serde(default)]
    language: Option<LanguageConfig>,
    #[serde(default)]
    quality: Option<String>,
}

#[derive(Deserialize)]
struct LanguageConfig {
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    name_english: Option<String>,
}

/// Discover available voice models from a directory.
///
/// Scans for `.onnx` files and looks for matching `.onnx.json` config files.
/// Returns an empty Vec if the directory doesn't exist or is unreadable.
pub fn discover_voices(models_dir: &Path) -> Vec<VoiceInfo> {
    let entries = match fs::read_dir(models_dir) {
        Ok(entries) => entries,
        Err(_) => return Vec::new(),
    };

    let mut voices = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("onnx") {
            continue;
        }

        // Look for matching config file: <name>.onnx.json
        let config_path = path.with_extension("onnx.json");
        if !config_path.exists() {
            continue;
        }

        // Try to parse the config JSON
        let config_contents = match fs::read_to_string(&config_path) {
            Ok(c) => c,
            Err(_) => continue,
        };

        let config: VoiceConfig = match serde_json::from_str(&config_contents) {
            Ok(c) => c,
            Err(_) => continue,
        };

        // Extract metadata
        let name = config
            .dataset
            .unwrap_or_else(|| {
                path.file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Unknown")
                    .to_string()
            });

        let language = config
            .language
            .and_then(|l| l.code.or(l.name_english))
            .unwrap_or_else(|| "unknown".to_string());

        let quality = match config.quality.as_deref() {
            Some("high") | Some("x_high") => Quality::High,
            Some("medium") => Quality::Medium,
            Some("low") | Some("x_low") => Quality::Low,
            _ => Quality::Medium,
        };

        voices.push(VoiceInfo {
            name,
            language,
            quality,
            model_path: path,
            config_path,
        });
    }

    voices.sort_by(|a, b| a.name.cmp(&b.name));
    voices
}

/// Get the default models directory path.
pub fn default_models_dir() -> std::path::PathBuf {
    let home = std::env::var("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from("/tmp"));
    home.join(".local").join("share").join("piper-reader").join("models")
}
