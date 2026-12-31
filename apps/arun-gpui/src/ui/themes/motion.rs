//! Smooth-inspired spring physics and animation timing profiles backed by GPUI springs.

use std::time::Duration;

use gpui::{ease_out_quint, Animation, SpringConfig};

/// User-facing character of spring motion across surfaces and controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MotionStyle {
    /// Underdamped springs with light bounce on interactive snaps and opens.
    #[default]
    Springy,
    /// Critically damped springs (`zeta >= 1.0`) with zero overshoot and zero bloom delay.
    Calm,
}

impl MotionStyle {
    /// Parses `"springy"` or `"calm"`, defaulting to [`MotionStyle::Springy`].
    pub fn from_str_lossy(value: &str) -> Self {
        if value.trim().eq_ignore_ascii_case("calm") {
            Self::Calm
        } else {
            Self::Springy
        }
    }

    /// Canonical lowercase identifier (`"springy"` or `"calm"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Springy => "springy",
            Self::Calm => "calm",
        }
    }
}

/// Overall tempo multiplier for spring stiffness and timed transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MotionSpeed {
    /// Slower, deliberate transitions (`0.72x`).
    Relaxed,
    /// Smooth default balance (`1.00x`).
    #[default]
    Normal,
    /// Crisp high-tempo response (`1.40x`).
    Snappy,
}

impl MotionSpeed {
    /// Parses `"relaxed"`, `"normal"`, or `"snappy"`, defaulting to [`MotionSpeed::Normal`].
    pub fn from_str_lossy(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "relaxed" => Self::Relaxed,
            "snappy" => Self::Snappy,
            _ => Self::Normal,
        }
    }

    /// Canonical lowercase identifier (`"relaxed"`, `"normal"`, or `"snappy"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Relaxed => "relaxed",
            Self::Normal => "normal",
            Self::Snappy => "snappy",
        }
    }

    /// Natural-frequency multiplier applied to Smooth springs and durations.
    pub const fn factor(self) -> f32 {
        match self {
            Self::Relaxed => 0.72,
            Self::Normal => 1.0,
            Self::Snappy => 1.4,
        }
    }
}

/// Natural frequency (`omega`, rad/s) and damping ratio (`zeta`) convertible to [`gpui::SpringConfig`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringSpec {
    /// Undamped angular frequency in rad/s.
    pub omega: f32,
    /// Damping ratio (`< 1.0` underdamped springy, `1.0` critical, `> 1.0` overdamped).
    pub zeta: f32,
}

impl SpringSpec {
    /// Creates a spring specification from `(omega, zeta)`.
    pub const fn new(omega: f32, zeta: f32) -> Self {
        Self { omega, zeta }
    }

    /// Converts `(omega, zeta)` to GPUI's `SpringConfig { stiffness, damping, mass: 1.0 }`.
    pub fn to_gpui_config(self) -> SpringConfig {
        let omega = self.omega.max(0.1);
        let zeta = self.zeta.max(0.1);
        SpringConfig::new(omega * omega, 2.0 * zeta * omega, 1.0)
    }

    const fn scaled(self, k: f32, calm: bool) -> Self {
        let zeta = if calm && self.zeta < 1.0 {
            1.0
        } else {
            self.zeta
        };
        Self {
            omega: self.omega * k,
            zeta,
        }
    }
}

/// Complete Smooth motion profile tuned for the user's speed, character, and reduced-motion settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionProfile {
    /// True when animations should resolve immediately (`reduced_motion`, `intensity == 0`, or OS setting).
    pub reduced: bool,
    /// Normalized user intensity `[0.0, 1.0]`.
    pub intensity: f32,
    /// Spring character (`Springy` vs `Calm`).
    pub style: MotionStyle,
    /// Tempo (`Relaxed`, `Normal`, `Snappy`).
    pub speed: MotionSpeed,
    /// Panel / drawer / sidebar selection glide (`omega = 15, zeta = 0.78`).
    pub panel: SpringSpec,
    /// Return / close settle (`omega = 19, zeta = 1.0`).
    pub retreat: SpringSpec,
    /// Pointer / pill / slider follow (`omega = 22, zeta = 0.82`).
    pub follow: SpringSpec,
    /// Switch toggle / button press micro-feedback (`omega = 32, zeta = 1.0`).
    pub feedback: SpringSpec,
    /// Tactile attention bounce (`omega = 25, zeta = 0.42`).
    pub bounce: SpringSpec,
    /// Tab / card content fade-in (`150ms` base).
    pub content_in: Duration,
    /// Tab / card content fade-out (`80ms` base).
    pub content_out: Duration,
    /// Context menu / dropdown pop-in (`140ms` base).
    pub popover: Duration,
    /// Radial light bloom settle (`420ms` base, `ZERO` when `Calm` or `reduced`).
    pub bloom: Duration,
}

impl MotionProfile {
    /// Builds a Smooth motion profile from `style`, `speed`, normalized `intensity`, and `reduced`.
    pub fn build(style: MotionStyle, speed: MotionSpeed, intensity: u8, reduced: bool) -> Self {
        let calm = style == MotionStyle::Calm;
        let k = speed.factor();
        let inv_k = if reduced { 0.0 } else { 1.0 / k };

        let scale_ms = |base_ms: f32| -> Duration {
            if reduced {
                Duration::ZERO
            } else {
                Duration::from_millis((base_ms * inv_k).round().max(1.0) as u64)
            }
        };

        Self {
            reduced,
            intensity: if reduced {
                0.0
            } else {
                (f32::from(intensity.min(100)) / 100.0).clamp(0.0, 1.0)
            },
            style,
            speed,
            panel: SpringSpec::new(15.0, 0.78).scaled(k, calm),
            retreat: SpringSpec::new(19.0, 1.0).scaled(k, calm),
            follow: SpringSpec::new(22.0, 0.82).scaled(k, calm),
            feedback: SpringSpec::new(32.0, 1.0).scaled(k, calm),
            bounce: SpringSpec::new(25.0, 0.42).scaled(k, calm),
            content_in: scale_ms(150.0),
            content_out: scale_ms(80.0),
            popover: scale_ms(140.0),
            bloom: if calm || reduced {
                Duration::ZERO
            } else {
                scale_ms(420.0)
            },
        }
    }

    /// Creates a Smooth ease-out quint [`gpui::Animation`] for tab or surface entry.
    pub fn content_in_animation(&self) -> Animation {
        let duration = if self.reduced {
            Duration::from_millis(1)
        } else {
            self.content_in
        };
        Animation::new(duration).with_easing(ease_out_quint())
    }

    /// Creates a Smooth ease-out quint [`gpui::Animation`] for popover / menu entry.
    pub fn popover_animation(&self) -> Animation {
        let duration = if self.reduced {
            Duration::from_millis(1)
        } else {
            self.popover
        };
        Animation::new(duration).with_easing(ease_out_quint())
    }

    /// Returns a 0..=1 multiplier for pop-in entry animations (`0.94 -> 1.0` scale feel).
    pub fn fast_ms(&self) -> u16 {
        if self.reduced {
            0
        } else {
            self.popover.as_millis().min(u16::MAX as u128) as u16
        }
    }

    /// Returns standard content transition duration in milliseconds.
    pub fn normal_ms(&self) -> u16 {
        if self.reduced {
            0
        } else {
            self.content_in.as_millis().min(u16::MAX as u128) as u16
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calm_clamps_underdamped_springs_and_zeroes_bloom() {
        let springy = MotionProfile::build(MotionStyle::Springy, MotionSpeed::Normal, 80, false);
        assert!(springy.panel.zeta < 1.0);
        assert!(springy.bounce.zeta < 1.0);
        assert_eq!(springy.bloom, Duration::from_millis(420));

        let calm = MotionProfile::build(MotionStyle::Calm, MotionSpeed::Normal, 80, false);
        assert!(calm.panel.zeta >= 1.0);
        assert!(calm.follow.zeta >= 1.0);
        assert!(calm.bounce.zeta >= 1.0);
        assert_eq!(calm.bloom, Duration::ZERO);
    }

    #[test]
    fn speed_scales_frequency_and_durations_inversely() {
        let relaxed = MotionProfile::build(MotionStyle::Springy, MotionSpeed::Relaxed, 100, false);
        let normal = MotionProfile::build(MotionStyle::Springy, MotionSpeed::Normal, 100, false);
        let snappy = MotionProfile::build(MotionStyle::Springy, MotionSpeed::Snappy, 100, false);

        assert!(relaxed.panel.omega < normal.panel.omega);
        assert!(snappy.panel.omega > normal.panel.omega);
        assert!(relaxed.content_in > normal.content_in);
        assert!(snappy.content_in < normal.content_in);

        let cfg = normal.feedback.to_gpui_config();
        assert!((cfg.stiffness - 1024.0).abs() < 0.01);
        assert!((cfg.damping - 64.0).abs() < 0.01);
        assert!((cfg.mass - 1.0).abs() < 1e-6);
    }

    #[test]
    fn reduced_motion_collapses_durations() {
        let reduced = MotionProfile::build(MotionStyle::Springy, MotionSpeed::Snappy, 100, true);
        assert!(reduced.reduced);
        assert_eq!(reduced.fast_ms(), 0);
        assert_eq!(reduced.normal_ms(), 0);
        assert_eq!(reduced.content_in, Duration::ZERO);
        assert_eq!(reduced.bloom, Duration::ZERO);
    }
}
