//! Energy-based Voice Activity Detection (VAD) with adaptive noise floor,
//! silence hangover, maximum utterance safety cap, and Push-to-Talk flush.

use std::collections::VecDeque;

use arun_core::VoiceConfig;

use crate::audio::TARGET_SAMPLE_RATE_HZ;

/// Configuration parameters for [`VoiceActivityDetector`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VadConfig {
    /// Sample rate in Hz (typically `16_000`).
    pub sample_rate: u32,
    /// Trailing silence duration (ms) required to finalize an utterance.
    pub silence_timeout_ms: u32,
    /// Maximum utterance duration (ms) before forcing a safety split.
    pub max_utterance_ms: u32,
    /// Minimum frame RMS energy (`0.0..=1.0`) required for speech onset.
    pub min_speech_rms: f32,
    /// Multiplier over the adaptive noise floor for speech detection.
    pub speech_multiplier: f32,
    /// Exponential moving average smoothing factor for the adaptive noise floor.
    pub noise_alpha: f32,
    /// Pre-roll buffer duration (ms) retained before speech onset.
    pub pre_roll_ms: u32,
}

impl Default for VadConfig {
    fn default() -> Self {
        Self {
            sample_rate: TARGET_SAMPLE_RATE_HZ,
            silence_timeout_ms: 1_400,
            max_utterance_ms: 30_000,
            min_speech_rms: 0.0035,
            speech_multiplier: 2.4,
            noise_alpha: 0.03,
            pre_roll_ms: 360,
        }
    }
}

impl VadConfig {
    /// Derives [`VadConfig`] from [`arun_core::VoiceConfig`].
    pub fn from_voice_config(config: &VoiceConfig) -> Self {
        Self {
            silence_timeout_ms: config.silence_timeout_ms,
            max_utterance_ms: config.max_utterance_ms,
            ..Self::default()
        }
    }
}

/// Output produced by [`VoiceActivityDetector::push_frame`].
#[derive(Debug, Clone, PartialEq)]
pub struct VadStepResult {
    /// Frame RMS energy (`0.0..=1.0`).
    pub level: f32,
    /// Whether active speech energy was detected in this frame.
    pub speech_active: bool,
    /// Finalized utterance PCM samples (`16 kHz` mono) when hangover or max duration triggers.
    pub completed_utterance: Option<Vec<f32>>,
}

/// Computes normalized RMS energy (`0.0..=1.0`) for a slice of PCM `f32` samples.
pub fn frame_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }

    let mut sum_sq = 0.0f64;
    let mut count = 0usize;
    for &s in samples {
        if s.is_finite() {
            let clamped = f64::from(s.clamp(-1.0, 1.0));
            sum_sq += clamped * clamped;
            count += 1;
        }
    }
    if count == 0 {
        return 0.0;
    }

    ((sum_sq / (count as f64)).sqrt() as f32).clamp(0.0, 1.0)
}

/// Stateful Voice Activity Detector operating on 16 kHz mono `f32` frames.
#[derive(Debug)]
pub struct VoiceActivityDetector {
    config: VadConfig,
    noise_floor: f32,
    in_speech: bool,
    pre_roll: VecDeque<f32>,
    speech_buffer: Vec<f32>,
    silence_samples: usize,
}

impl VoiceActivityDetector {
    /// Creates a new [`VoiceActivityDetector`] with the given `config`.
    pub fn new(config: VadConfig) -> Self {
        Self {
            config,
            noise_floor: 0.002,
            in_speech: false,
            pre_roll: VecDeque::new(),
            speech_buffer: Vec::new(),
            silence_samples: 0,
        }
    }

    /// Returns the current adaptive noise floor estimate (`0.0..=1.0`).
    pub fn noise_floor(&self) -> f32 {
        self.noise_floor
    }

    /// Returns the current speech onset RMS threshold.
    pub fn speech_threshold(&self) -> f32 {
        (self.noise_floor * self.config.speech_multiplier).max(self.config.min_speech_rms)
    }

    /// Returns `true` if an utterance is currently open (speech started, awaiting end/flush).
    pub fn in_speech(&self) -> bool {
        self.in_speech
    }

    /// Feeds a 16 kHz mono `f32` audio frame into the VAD.
    pub fn push_frame(&mut self, samples: &[f32]) -> VadStepResult {
        if samples.is_empty() {
            return VadStepResult {
                level: 0.0,
                speech_active: false,
                completed_utterance: None,
            };
        }

        let level = frame_rms(samples);
        let onset_threshold = self.speech_threshold();
        let sustain_threshold = (onset_threshold * 0.60).max(self.config.min_speech_rms * 0.65);
        let speech_frame = if self.in_speech {
            level >= sustain_threshold
        } else {
            level >= onset_threshold
        };

        if !self.in_speech {
            if speech_frame {
                self.in_speech = true;
                self.silence_samples = 0;
                self.speech_buffer
                    .reserve(self.pre_roll.len() + samples.len());
                self.speech_buffer.extend(self.pre_roll.drain(..));
                self.speech_buffer.extend_from_slice(samples);
            } else {
                let alpha = self.config.noise_alpha.clamp(0.001, 0.5);
                self.noise_floor =
                    (self.noise_floor * (1.0 - alpha) + level * alpha).clamp(0.0008, 0.04);
                self.push_pre_roll(samples);
            }
        } else {
            self.speech_buffer.extend_from_slice(samples);
            if speech_frame {
                self.silence_samples = 0;
            } else {
                self.silence_samples = self.silence_samples.saturating_add(samples.len());
            }
        }

        if self.in_speech {
            let max_samples = ms_to_samples(self.config.sample_rate, self.config.max_utterance_ms);
            let hangover_samples =
                ms_to_samples(self.config.sample_rate, self.config.silence_timeout_ms);

            if self.speech_buffer.len() >= max_samples
                || (hangover_samples > 0 && self.silence_samples >= hangover_samples)
            {
                let utterance = std::mem::take(&mut self.speech_buffer);
                self.in_speech = false;
                self.silence_samples = 0;
                self.pre_roll.clear();
                return VadStepResult {
                    level,
                    speech_active: false,
                    completed_utterance: Some(utterance),
                };
            }
        }

        VadStepResult {
            level,
            speech_active: speech_frame,
            completed_utterance: None,
        }
    }

    /// Flushes any buffered speech utterance immediately (used on Push-to-Talk release / Stop).
    pub fn flush(&mut self) -> Option<Vec<f32>> {
        self.pre_roll.clear();
        self.silence_samples = 0;
        if self.in_speech && !self.speech_buffer.is_empty() {
            self.in_speech = false;
            Some(std::mem::take(&mut self.speech_buffer))
        } else {
            self.in_speech = false;
            self.speech_buffer.clear();
            None
        }
    }

    /// Resets all buffered audio and state back to idle.
    pub fn reset(&mut self) {
        self.in_speech = false;
        self.silence_samples = 0;
        self.pre_roll.clear();
        self.speech_buffer.clear();
    }

    fn push_pre_roll(&mut self, samples: &[f32]) {
        let cap = ms_to_samples(self.config.sample_rate, self.config.pre_roll_ms);
        if cap == 0 {
            self.pre_roll.clear();
            return;
        }
        for &s in samples {
            if self.pre_roll.len() >= cap {
                self.pre_roll.pop_front();
            }
            self.pre_roll.push_back(s);
        }
    }
}

impl Default for VoiceActivityDetector {
    fn default() -> Self {
        Self::new(VadConfig::default())
    }
}

fn ms_to_samples(sample_rate: u32, ms: u32) -> usize {
    ((u64::from(sample_rate) * u64::from(ms)) / 1000) as usize
}
