use crate::models::SpeedSettings;

/// Manages the speech rate setting and maps it to Piper's --length-scale CLI argument.
pub struct SpeedControl {
    length_scale: f32,
    adjustable: bool,
}

impl SpeedControl {
    pub fn new(length_scale: f32) -> Self {
        Self {
            length_scale: SpeedSettings::clamp(length_scale),
            adjustable: true,
        }
    }

    /// Get the current length_scale value (always in [0.5, 2.0]).
    pub fn get_length_scale(&self) -> f32 {
        self.length_scale
    }

    /// Set the length_scale value, clamping to [0.5, 2.0].
    pub fn set_length_scale(&mut self, value: f32) {
        self.length_scale = SpeedSettings::clamp(value);
    }

    /// Get a human-readable display label for the current speed.
    /// Shows the inverse of length_scale as a speed multiplier, e.g. "1.3x".
    pub fn get_display_label(&self) -> String {
        let multiplier = 1.0 / self.length_scale;
        format!("{:.1}x", multiplier)
    }

    /// Whether the speed slider should be interactive.
    pub fn is_adjustable(&self) -> bool {
        self.adjustable
    }

    /// Set whether the speed slider should be interactive (disabled during playback).
    pub fn set_adjustable(&mut self, adjustable: bool) {
        self.adjustable = adjustable;
    }
}

impl Default for SpeedControl {
    fn default() -> Self {
        Self::new(SpeedSettings::DEFAULT)
    }
}
