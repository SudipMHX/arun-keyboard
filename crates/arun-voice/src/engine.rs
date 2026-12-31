//! Live voice capture session orchestrating `cpal` audio capture, VAD,
//! speech-to-text transcription, spoken punctuation, and event emission.

use std::sync::mpsc;
use std::sync::{Arc, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use arun_core::{VoiceConfig, VoiceEvent, VoiceState};

use crate::audio::{AudioCaptureStream, TARGET_SAMPLE_RATE_HZ};
use crate::commands::apply_spoken_punctuation;
use crate::error::VoiceError;
use crate::provider::SttProvider;
use crate::vad::{frame_rms, VadConfig, VoiceActivityDetector};

const LEVEL_EMIT_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Debug)]
enum AudioWorkerMsg {
    Samples(Vec<f32>),
    Stop { flush: bool },
}

/// Active native microphone capture + VAD + STT transcription session.
///
/// Releases the underlying microphone stream immediately on [`Self::stop`],
/// [`Self::stop_and_flush`], or [`Drop`].
pub struct VoiceCaptureSession {
    stream: Option<AudioCaptureStream>,
    worker_tx: Option<mpsc::Sender<AudioWorkerMsg>>,
    worker_join: Option<JoinHandle<()>>,
    active_language: Arc<RwLock<String>>,
}

impl std::fmt::Debug for VoiceCaptureSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VoiceCaptureSession")
            .field("active", &self.stream.is_some())
            .finish()
    }
}

impl VoiceCaptureSession {
    /// Starts microphone capture and a background `"arun-voice-worker"` thread for VAD + STT.
    pub fn start(
        config: VoiceConfig,
        provider: Arc<dyn SttProvider>,
        api_key: Option<String>,
        event_tx: mpsc::Sender<VoiceEvent>,
    ) -> Result<Self, VoiceError> {
        if !config.enabled {
            return Err(VoiceError::Disabled);
        }

        let details = provider.details();
        if !details.requires_audio_capture {
            return Err(VoiceError::InvalidProvider(format!(
                "provider '{}' does not use native audio capture",
                provider.info().id
            )));
        }

        if !provider.is_available() {
            return Err(VoiceError::ProviderUnavailable(provider.info().id.clone()));
        }

        let (worker_tx, worker_rx) = mpsc::channel::<AudioWorkerMsg>();
        let worker_vad_cfg = VadConfig::from_voice_config(&config);
        let worker_provider = Arc::clone(&provider);
        let worker_event_tx = event_tx.clone();
        let active_language = Arc::new(RwLock::new(config.language.clone()));
        let worker_language = Arc::clone(&active_language);
        let worker_config = config.clone();

        let worker_join = thread::Builder::new()
            .name("arun-voice-worker".into())
            .spawn(move || {
                run_voice_worker(
                    worker_config,
                    worker_language,
                    worker_vad_cfg,
                    worker_provider,
                    api_key,
                    worker_rx,
                    worker_event_tx,
                );
            })
            .map_err(|e| {
                VoiceError::AudioCapture(format!("failed to spawn voice worker thread: {e}"))
            })?;

        let stream_tx = worker_tx.clone();
        let stream =
            match AudioCaptureStream::start(config.microphone_id.as_deref(), move |samples| {
                let _ = stream_tx.send(AudioWorkerMsg::Samples(samples.to_vec()));
            }) {
                Ok(stream) => stream,
                Err(err) => {
                    let _ = worker_tx.send(AudioWorkerMsg::Stop { flush: false });
                    let _ = worker_join.join();
                    return Err(err);
                }
            };

        Ok(Self {
            stream: Some(stream),
            worker_tx: Some(worker_tx),
            worker_join: Some(worker_join),
            active_language,
        })
    }

    /// Dynamically updates the recognition language tag for subsequent utterances (`"bn-BD"`, `"en-US"`).
    pub fn set_language(&self, language: &str) {
        let trimmed = language.trim();
        if trimmed.is_empty() {
            return;
        }
        let mut guard = self
            .active_language
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = trimmed.to_owned();
    }

    /// Immediately closes the microphone and stops the session without flushing pending audio.
    pub fn stop(&mut self) {
        self.shutdown(false);
    }

    /// Immediately closes the microphone, flushes any open VAD utterance to STT, and waits for completion.
    pub fn stop_and_flush(&mut self) {
        self.shutdown(true);
    }

    fn shutdown(&mut self, flush: bool) {
        // Release microphone hardware immediately before waiting on transcription.
        if let Some(mut stream) = self.stream.take() {
            stream.stop();
        }
        if let Some(tx) = self.worker_tx.take() {
            let _ = tx.send(AudioWorkerMsg::Stop { flush });
        }
        if let Some(join) = self.worker_join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for VoiceCaptureSession {
    fn drop(&mut self) {
        self.shutdown(false);
    }
}

fn run_voice_worker(
    config: VoiceConfig,
    active_language: Arc<RwLock<String>>,
    vad_cfg: VadConfig,
    provider: Arc<dyn SttProvider>,
    api_key: Option<String>,
    rx: mpsc::Receiver<AudioWorkerMsg>,
    event_tx: mpsc::Sender<VoiceEvent>,
) {
    let mut vad = VoiceActivityDetector::new(vad_cfg);
    let max_fallback_samples =
        ((u64::from(TARGET_SAMPLE_RATE_HZ) * u64::from(config.max_utterance_ms)) / 1000).max(3_200)
            as usize;
    let mut fallback_pcm: Vec<f32> = Vec::new();
    let mut last_level_emit = Instant::now() - LEVEL_EMIT_INTERVAL;
    let mut prev_speech_active = false;

    let _ = event_tx.send(VoiceEvent::StateChanged {
        state: VoiceState::Listening,
    });

    while let Ok(msg) = rx.recv() {
        match msg {
            AudioWorkerMsg::Samples(samples) => {
                fallback_pcm.extend_from_slice(&samples);
                if fallback_pcm.len() > max_fallback_samples {
                    let excess = fallback_pcm.len() - max_fallback_samples;
                    fallback_pcm.drain(..excess);
                }

                let step = vad.push_frame(&samples);
                let now = Instant::now();
                if step.speech_active != prev_speech_active
                    || now.duration_since(last_level_emit) >= LEVEL_EMIT_INTERVAL
                {
                    let _ = event_tx.send(VoiceEvent::AudioLevel {
                        level: step.level,
                        speech_active: step.speech_active,
                    });
                    prev_speech_active = step.speech_active;
                    last_level_emit = now;
                }

                if let Some(utterance) = step.completed_utterance {
                    fallback_pcm.clear();
                    let lang = active_language
                        .read()
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .clone();
                    transcribe_utterance(
                        &provider,
                        &utterance,
                        &lang,
                        config.spoken_punctuation,
                        api_key.as_deref(),
                        &event_tx,
                    );
                    let _ = event_tx.send(VoiceEvent::StateChanged {
                        state: VoiceState::Listening,
                    });
                }
            }
            AudioWorkerMsg::Stop { flush } => {
                if flush {
                    if let Some(utterance) = vad.flush() {
                        fallback_pcm.clear();
                        let lang = active_language
                            .read()
                            .unwrap_or_else(|poisoned| poisoned.into_inner())
                            .clone();
                        transcribe_utterance(
                            &provider,
                            &utterance,
                            &lang,
                            config.spoken_punctuation,
                            api_key.as_deref(),
                            &event_tx,
                        );
                    } else if fallback_pcm.len() >= 3_200 && frame_rms(&fallback_pcm) >= 0.0012 {
                        let lang = active_language
                            .read()
                            .unwrap_or_else(|poisoned| poisoned.into_inner())
                            .clone();
                        transcribe_utterance(
                            &provider,
                            &fallback_pcm,
                            &lang,
                            config.spoken_punctuation,
                            api_key.as_deref(),
                            &event_tx,
                        );
                    }
                }
                break;
            }
        }
    }

    let _ = event_tx.send(VoiceEvent::StateChanged {
        state: VoiceState::Idle,
    });
}

fn transcribe_utterance(
    provider: &Arc<dyn SttProvider>,
    pcm_16khz: &[f32],
    language: &str,
    spoken_punctuation: bool,
    api_key: Option<&str>,
    event_tx: &mpsc::Sender<VoiceEvent>,
) {
    if pcm_16khz.is_empty() {
        return;
    }

    let _ = event_tx.send(VoiceEvent::StateChanged {
        state: VoiceState::Processing,
    });

    match provider.transcribe_pcm_16khz(pcm_16khz, language, api_key) {
        Ok(raw_text) => {
            let punctuated = apply_spoken_punctuation(&raw_text, spoken_punctuation);
            if !punctuated.trim().is_empty() {
                let _ = event_tx.send(VoiceEvent::TranscriptFinal { text: punctuated });
            }
        }
        Err(err) => {
            let _ = event_tx.send(VoiceEvent::Error {
                message: err.to_string(),
            });
        }
    }
}
