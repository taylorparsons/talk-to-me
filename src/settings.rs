use crate::models::SpeedSettings;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// Persisted application settings.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub length_scale: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            length_scale: SpeedSettings::DEFAULT,
        }
    }
}

impl Settings {
    /// Get the path to the settings file.
    pub fn config_path() -> PathBuf {
        let home = dirs_fallback_home();
        home.join(".config")
            .join("piper-reader")
            .join("settings.json")
    }

    /// Save settings to the config file, creating parent directories if needed.
    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        fs::write(&path, json)?;
        Ok(())
    }

    /// Load settings from the config file. Returns default if missing or invalid.
    pub fn load() -> Self {
        let path = Self::config_path();
        match fs::read_to_string(&path) {
            Ok(contents) => match serde_json::from_str::<Settings>(&contents) {
                Ok(settings) => {
                    // Validate the loaded value
                    Settings {
                        length_scale: SpeedSettings::clamp(settings.length_scale),
                    }
                }
                Err(_) => Settings::default(),
            },
            Err(_) => Settings::default(),
        }
    }
}

/// Get the user's home directory.
fn dirs_fallback_home() -> PathBuf {
    std::env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/tmp"))
}
