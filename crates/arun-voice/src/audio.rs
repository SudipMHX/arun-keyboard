//! Cross-platform audio input enumeration, 16 kHz mono resampling, WAV encoding, and RAII capture.

use std::collections::HashSet;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};
use serde::{Deserialize, Serialize};

use crate::error::VoiceError;

/// Target sample rate expected by ARUN speech-to-text engines (16 kHz).
pub const TARGET_SAMPLE_RATE_HZ: u32 = 16_000;

/// Metadata describing an audio input (microphone) device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    /// Device identifier (`name` or disambiguated identifier).
    pub id: String,
    /// Human-readable device name.
    pub name: String,
    /// Whether this is currently the system default input device.
    pub is_default: bool,
    /// Default sample rate in Hz.
    pub sample_rate: u32,
    /// Default input channel count.
    pub channels: u16,
}

/// Enumerates available audio input devices via `cpal::default_host()`.
///
/// Never panics if the host has no audio hardware or no default microphone.
pub fn list_audio_input_devices() -> Result<Vec<AudioDeviceInfo>, VoiceError> {
    let host = cpal::default_host();
    let default_name = host.default_input_device().and_then(|d| d.name().ok());

    let devices = match host.input_devices() {
        Ok(devs) => devs,
        Err(err) => {
            tracing::warn!(error = %err, "unable to enumerate audio input devices");
            return Err(VoiceError::AudioCapture(err.to_string()));
        }
    };

    let mut out = Vec::new();
    let mut seen_ids = HashSet::new();
    let mut default_marked = false;

    for (idx, device) in devices.enumerate() {
        let name = device
            .name()
            .unwrap_or_else(|_| format!("Microphone {}", idx + 1));

        let id = if seen_ids.insert(name.clone()) {
            name.clone()
        } else {
            let unique = format!("{name} ({idx})");
            seen_ids.insert(unique.clone());
            unique
        };

        let is_default = if !default_marked {
            let matches = default_name.as_deref() == Some(name.as_str());
            if matches {
                default_marked = true;
            }
            matches
        } else {
            false
        };

        let (sample_rate, channels) = match device.default_input_config() {
            Ok(cfg) => (cfg.sample_rate().0, cfg.channels()),
            Err(_) => (TARGET_SAMPLE_RATE_HZ, 1),
        };

        out.push(AudioDeviceInfo {
            id,
            name,
            is_default,
            sample_rate,
            channels,
        });
    }

    Ok(out)
}

/// Downmixes interleaved `channels` samples to mono and linearly resamples from `src_rate` to 16 kHz.
pub fn resample_mono_16khz(samples: &[f32], src_rate: u32, channels: u16) -> Vec<f32> {
    if samples.is_empty() || src_rate == 0 || channels == 0 {
        return Vec::new();
    }

    let ch = usize::from(channels);
    let frame_count = samples.len() / ch;
    if frame_count == 0 {
        return Vec::new();
    }

    let mut invert_right = false;
    if ch == 2 && frame_count >= 16 {
        let n = frame_count as f64;
        let (mut sum_l, mut sum_r) = (0.0f64, 0.0f64);
        for frame in samples.as_chunks::<2>().0 {
            let l = if frame[0].is_finite() {
                f64::from(frame[0].clamp(-1.0, 1.0))
            } else {
                0.0
            };
            let r = if frame[1].is_finite() {
                f64::from(frame[1].clamp(-1.0, 1.0))
            } else {
                0.0
            };
            sum_l += l;
            sum_r += r;
        }
        let mean_l = sum_l / n;
        let mean_r = sum_r / n;
        let (mut var_l, mut var_r, mut cov) = (0.0f64, 0.0f64, 0.0f64);
        for frame in samples.as_chunks::<2>().0 {
            let l = if frame[0].is_finite() {
                f64::from(frame[0].clamp(-1.0, 1.0))
            } else {
                0.0
            } - mean_l;
            let r = if frame[1].is_finite() {
                f64::from(frame[1].clamp(-1.0, 1.0))
            } else {
                0.0
            } - mean_r;
            var_l += l * l;
            var_r += r * r;
            cov += l * r;
        }
        var_l /= n;
        var_r /= n;
        cov /= n;
        invert_right = var_l > 1e-6 && var_r > 1e-6 && cov < -0.80 * (var_l * var_r).sqrt();
    }

    let mut mono = Vec::with_capacity(frame_count);
    let inv_ch = 1.0f32 / (ch as f32);

    if ch == 2 && invert_right {
        // Rescue dual-microphone stereo arrays wired with inverted polarity (R approx -L).
        for frame in samples.as_chunks::<2>().0 {
            let l = if frame[0].is_finite() {
                frame[0].clamp(-1.0, 1.0)
            } else {
                0.0
            };
            let r = if frame[1].is_finite() {
                frame[1].clamp(-1.0, 1.0)
            } else {
                0.0
            };
            mono.push(((l - r) * 0.5).clamp(-1.0, 1.0));
        }
    } else {
        for frame in samples.chunks_exact(ch) {
            let mut sum = 0.0f32;
            for &s in frame {
                sum += if s.is_finite() {
                    s.clamp(-1.0, 1.0)
                } else {
                    0.0
                };
            }
            mono.push((sum * inv_ch).clamp(-1.0, 1.0));
        }
    }

    if src_rate == TARGET_SAMPLE_RATE_HZ {
        return mono;
    }

    let out_len = ((mono.len() as f64) * f64::from(TARGET_SAMPLE_RATE_HZ) / f64::from(src_rate))
        .round() as usize;
    if out_len == 0 {
        return Vec::new();
    }

    let ratio = f64::from(src_rate) / f64::from(TARGET_SAMPLE_RATE_HZ);
    let last_idx = mono.len() - 1;
    let mut resampled = Vec::with_capacity(out_len);

    if ratio > 1.25 {
        // Box-window low-pass decimation prevents high-frequency consonant aliasing when
        // downsampling 44.1 kHz / 48 kHz Windows microphone streams to 16 kHz Whisper input.
        let half_win = ratio * 0.5;
        for i in 0..out_len {
            let center = (i as f64) * ratio;
            let start = ((center - half_win).floor().max(0.0) as usize).min(last_idx);
            let end = ((center + half_win).ceil().min(last_idx as f64) as usize).max(start);
            let mut sum = 0.0f32;
            let count = (end - start + 1) as f32;
            for &sample in &mono[start..=end] {
                sum += sample;
            }
            resampled.push((sum / count).clamp(-1.0, 1.0));
        }
    } else {
        for i in 0..out_len {
            let src_pos = (i as f64) * ratio;
            let idx0 = (src_pos.floor() as usize).min(last_idx);
            let idx1 = (idx0 + 1).min(last_idx);
            let frac = (src_pos - (idx0 as f64)) as f32;
            let sample = mono[idx0] + (mono[idx1] - mono[idx0]) * frac;
            resampled.push(sample.clamp(-1.0, 1.0));
        }
    }

    resampled
}

/// Encodes mono 16 kHz `f32` samples into a standard 44-byte RIFF/WAVE PCM16 buffer.
pub fn encode_wav_pcm16_16khz(samples: &[f32]) -> Vec<u8> {
    let data_bytes = samples.len().saturating_mul(2);
    let chunk_size = 36u32.saturating_add(data_bytes as u32);
    let data_size = data_bytes as u32;

    let mut buf = Vec::with_capacity(44 + data_bytes);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&chunk_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes()); // Subchunk1Size (PCM)
    buf.extend_from_slice(&1u16.to_le_bytes()); // AudioFormat = 1 (PCM)
    buf.extend_from_slice(&1u16.to_le_bytes()); // NumChannels = 1 (Mono)
    buf.extend_from_slice(&TARGET_SAMPLE_RATE_HZ.to_le_bytes()); // SampleRate = 16000
    buf.extend_from_slice(&(TARGET_SAMPLE_RATE_HZ * 2).to_le_bytes()); // ByteRate = 32000
    buf.extend_from_slice(&2u16.to_le_bytes()); // BlockAlign = 2
    buf.extend_from_slice(&16u16.to_le_bytes()); // BitsPerSample = 16
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_size.to_le_bytes());

    for &s in samples {
        let clamped = if s.is_finite() {
            s.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let pcm = if clamped >= 1.0 {
            i16::MAX
        } else if clamped <= -1.0 {
            i16::MIN
        } else {
            (clamped * 32_767.0).round() as i16
        };
        buf.extend_from_slice(&pcm.to_le_bytes());
    }

    buf
}

/// RAII wrapper around an active `cpal` input stream.
///
/// Built on demand when voice capture begins and closed immediately on [`Self::stop`] or [`Drop`]
/// so the microphone is never left open when idle.
pub struct AudioCaptureStream {
    device_name: String,
    sample_rate: u32,
    channels: u16,
    stop_tx: Option<mpsc::Sender<()>>,
    join: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for AudioCaptureStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudioCaptureStream")
            .field("device_name", &self.device_name)
            .field("sample_rate", &self.sample_rate)
            .field("channels", &self.channels)
            .field("active", &self.stop_tx.is_some())
            .finish()
    }
}

impl AudioCaptureStream {
    /// Opens the requested (or system default) microphone and streams 16 kHz mono `f32` frames.
    pub fn start<F>(device_id: Option<&str>, mut on_samples: F) -> Result<Self, VoiceError>
    where
        F: FnMut(&[f32]) + Send + 'static,
    {
        let requested_id = device_id
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_owned);

        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<(String, u32, u16), VoiceError>>(1);
        let (stop_tx, stop_rx) = mpsc::channel::<()>();

        let join = thread::Builder::new()
            .name("arun-audio-capture".into())
            .spawn(move || {
                let host = cpal::default_host();
                let device = match select_input_device(&host, requested_id.as_deref()) {
                    Ok(dev) => dev,
                    Err(err) => {
                        let _ = ready_tx.send(Err(err));
                        return;
                    }
                };

                let device_name = device.name().unwrap_or_else(|_| "Microphone".into());
                let supported_cfg = match device.default_input_config() {
                    Ok(cfg) => cfg,
                    Err(err) => {
                        let _ = ready_tx.send(Err(VoiceError::AudioCapture(format!(
                            "failed to query input config for '{device_name}': {err}"
                        ))));
                        return;
                    }
                };

                let sample_format = supported_cfg.sample_format();
                let stream_cfg: StreamConfig = supported_cfg.into();
                let src_rate = stream_cfg.sample_rate.0;
                let channels = stream_cfg.channels;

                let err_cb = |err| {
                    tracing::warn!(error = %err, "cpal input stream error");
                };

                let stream_res = match sample_format {
                    SampleFormat::F32 => device.build_input_stream(
                        &stream_cfg,
                        move |data: &[f32], _| {
                            let mono = resample_mono_16khz(data, src_rate, channels);
                            if !mono.is_empty() {
                                on_samples(&mono);
                            }
                        },
                        err_cb,
                        None,
                    ),
                    SampleFormat::I16 => device.build_input_stream(
                        &stream_cfg,
                        move |data: &[i16], _| {
                            let floats: Vec<f32> =
                                data.iter().map(|&s| f32::from(s) / 32_768.0).collect();
                            let mono = resample_mono_16khz(&floats, src_rate, channels);
                            if !mono.is_empty() {
                                on_samples(&mono);
                            }
                        },
                        err_cb,
                        None,
                    ),
                    SampleFormat::U16 => device.build_input_stream(
                        &stream_cfg,
                        move |data: &[u16], _| {
                            let floats: Vec<f32> = data
                                .iter()
                                .map(|&s| (f32::from(s) - 32_768.0) / 32_768.0)
                                .collect();
                            let mono = resample_mono_16khz(&floats, src_rate, channels);
                            if !mono.is_empty() {
                                on_samples(&mono);
                            }
                        },
                        err_cb,
                        None,
                    ),
                    SampleFormat::I32 => device.build_input_stream(
                        &stream_cfg,
                        move |data: &[i32], _| {
                            let floats: Vec<f32> =
                                data.iter().map(|&s| (s as f32) / 2_147_483_648.0).collect();
                            let mono = resample_mono_16khz(&floats, src_rate, channels);
                            if !mono.is_empty() {
                                on_samples(&mono);
                            }
                        },
                        err_cb,
                        None,
                    ),
                    other => {
                        let _ = ready_tx.send(Err(VoiceError::AudioCapture(format!(
                            "unsupported audio sample format: {other:?}"
                        ))));
                        return;
                    }
                };

                let stream = match stream_res {
                    Ok(s) => s,
                    Err(err) => {
                        let _ = ready_tx.send(Err(VoiceError::AudioCapture(format!(
                            "failed to open audio input stream: {err}"
                        ))));
                        return;
                    }
                };

                if let Err(err) = stream.play() {
                    let _ = ready_tx.send(Err(VoiceError::AudioCapture(format!(
                        "failed to start audio input stream: {err}"
                    ))));
                    return;
                }

                let _ = ready_tx.send(Ok((device_name, src_rate, channels)));
                // Park until stop signal or drop; zero polling.
                let _ = stop_rx.recv();
                drop(stream);
            })
            .map_err(|e| {
                VoiceError::AudioCapture(format!("failed to spawn capture thread: {e}"))
            })?;

        match ready_rx.recv() {
            Ok(Ok((device_name, sample_rate, channels))) => Ok(Self {
                device_name,
                sample_rate,
                channels,
                stop_tx: Some(stop_tx),
                join: Some(join),
            }),
            Ok(Err(err)) => {
                let _ = join.join();
                Err(err)
            }
            Err(_) => {
                let _ = join.join();
                Err(VoiceError::AudioCapture(
                    "audio capture thread terminated unexpectedly".into(),
                ))
            }
        }
    }

    /// Returns the opened microphone device name.
    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    /// Returns the native capture sample rate before resampling to 16 kHz.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Returns the native capture channel count before mono downmix.
    pub fn channels(&self) -> u16 {
        self.channels
    }

    /// Immediately stops capture and releases the underlying microphone stream.
    pub fn stop(&mut self) {
        if let Some(tx) = self.stop_tx.take() {
            let _ = tx.send(());
        }
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for AudioCaptureStream {
    fn drop(&mut self) {
        self.stop();
    }
}

fn select_input_device(
    host: &cpal::Host,
    requested_id: Option<&str>,
) -> Result<cpal::Device, VoiceError> {
    if let Some(target_id) = requested_id {
        let mut seen = HashSet::new();
        if let Ok(devices) = host.input_devices() {
            for (idx, device) in devices.enumerate() {
                let name = device
                    .name()
                    .unwrap_or_else(|_| format!("Microphone {}", idx + 1));
                let id = if seen.insert(name.clone()) {
                    name.clone()
                } else {
                    let unique = format!("{name} ({idx})");
                    seen.insert(unique.clone());
                    unique
                };
                if id == target_id || name == target_id {
                    return Ok(device);
                }
            }
        }
        return Err(VoiceError::AudioCapture(format!(
            "selected microphone '{target_id}' is not connected"
        )));
    }

    host.default_input_device().ok_or_else(|| {
        VoiceError::AudioCapture("no default audio input device is available".into())
    })
}
