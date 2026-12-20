//! Phase 5 Voice Typing runtime orchestration, non-activating Voice Pill positioning,
//! and safe text injection bridge for অরুণ : ARUN.

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{mpsc, Arc, Mutex, RwLock};
use std::thread::{self, JoinHandle};

use arun_core::{ArunConfig, TextEditDelta, TypingLanguage, VoiceEvent, VoiceState};
use arun_voice::{
    apply_spoken_punctuation, is_loopback_http_url, list_audio_input_devices,
    validate_cloud_endpoint, AudioDeviceInfo, CloudWhisperProvider, LocalWhisperProvider,
    SherpaOnnxProvider, SttProvider, VoiceCaptureSession, VoiceController, WebSpeechBridgeProvider,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::ime_worker::encode_output;
use crate::state::{
    AppState, CandidatePopupState, EVENT_CANDIDATES_UPDATED, EVENT_TYPING_STATUS_CHANGED,
};

/// Event emitted for raw [`VoiceEvent`] stream updates (state, level, interim/final transcript, error).
pub const EVENT_VOICE_EVENT: &str = "arun://voice-event";

/// Event emitted whenever [`VoicePillState`] changes.
pub const EVENT_VOICE_STATUS_CHANGED: &str = "arun://voice-status-changed";

const VOICE_LOGICAL_WIDTH: i32 = 360;
const VOICE_LOGICAL_HEIGHT: i32 = 112;
const VOICE_BOTTOM_MARGIN: i32 = 24;

/// Serializable summary of an [`SttProvider`] combining capability & readiness metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceProviderSummary {
    pub id: String,
    pub name: String,
    pub is_offline: bool,
    pub supports_bangla: bool,
    pub supports_english: bool,
    pub available: bool,
    pub license: String,
    pub privacy_note: String,
    pub limitations: String,
    pub requires_audio_capture: bool,
    pub requires_api_key: bool,
    pub model_ready: bool,
}

/// Live UI snapshot for the floating Voice Pill overlay and Voice settings panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoicePillState {
    pub state: VoiceState,
    pub visible: bool,
    pub provider_id: String,
    pub provider_name: String,
    pub language: String,
    pub push_to_talk: bool,
    pub spoken_punctuation: bool,
    pub level: f32,
    pub speech_active: bool,
    pub interim_text: String,
    pub final_text: String,
    pub error_message: Option<String>,
    pub has_api_key: bool,
}

impl VoicePillState {
    fn from_config(config: &ArunConfig, provider_name: String, has_api_key: bool) -> Self {
        Self {
            state: VoiceState::Idle,
            visible: false,
            provider_id: config.voice.provider.clone(),
            provider_name,
            language: config.voice.language.clone(),
            push_to_talk: config.voice.push_to_talk,
            spoken_punctuation: config.voice.spoken_punctuation,
            level: 0.0,
            speech_active: false,
            interim_text: String::new(),
            final_text: String::new(),
            error_message: None,
            has_api_key,
        }
    }
}

/// Decision produced by [`decide_voice_hotkey`] for `Ctrl+Shift+V` key-down / key-up events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceHotkeyDecision {
    Start,
    StopAndFlush,
    NoOp,
}

/// Pure Push-to-Talk vs Toggle state machine for `HotkeyAction::VoiceTyping`.
pub fn decide_voice_hotkey(
    push_to_talk: bool,
    key_down: bool,
    current_state: VoiceState,
) -> VoiceHotkeyDecision {
    if push_to_talk {
        if key_down {
            match current_state {
                VoiceState::Idle | VoiceState::Error => VoiceHotkeyDecision::Start,
                VoiceState::Listening | VoiceState::Processing => VoiceHotkeyDecision::NoOp,
            }
        } else {
            match current_state {
                VoiceState::Listening | VoiceState::Processing => VoiceHotkeyDecision::StopAndFlush,
                VoiceState::Idle | VoiceState::Error => VoiceHotkeyDecision::NoOp,
            }
        }
    } else if key_down {
        match current_state {
            VoiceState::Idle | VoiceState::Error => VoiceHotkeyDecision::Start,
            VoiceState::Listening | VoiceState::Processing => VoiceHotkeyDecision::StopAndFlush,
        }
    } else {
        VoiceHotkeyDecision::NoOp
    }
}

/// Result of processing a finalized voice transcript before Win32 `SendInput` injection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceInjectionOutcome {
    pub punctuated_unicode: String,
    pub encoded_output: String,
    pub delta: TextEditDelta,
    pub committed_popup: Option<CandidatePopupState>,
}

/// Runtime state for ARUN Phase 5 Voice Typing.
pub struct VoiceRuntime {
    cloud_provider: Arc<CloudWhisperProvider>,
    /// Runtime-only API key stored strictly in RAM; never written to config.json or logs.
    api_key: Mutex<Option<String>>,
    pill_state: RwLock<VoicePillState>,
    active_session: Mutex<Option<VoiceCaptureSession>>,
    relay_join: Mutex<Option<JoinHandle<()>>>,
    voice_hwnd: AtomicIsize,
}

impl VoiceRuntime {
    /// Initializes [`VoiceRuntime`] and registers all 4 STT providers on `controller`.
    ///
    /// Safe for unit tests: never opens microphone hardware or starts threads during initialization.
    pub fn initialize(
        controller: &mut VoiceController,
        config: &ArunConfig,
    ) -> Result<Self, String> {
        let web_speech = Arc::new(WebSpeechBridgeProvider::new());
        let local_whisper = Arc::new(LocalWhisperProvider::default());
        let sherpa_onnx = Arc::new(SherpaOnnxProvider::default());
        let cloud_provider = Arc::new(CloudWhisperProvider::new(
            config.voice.cloud_endpoint.clone(),
            config.voice.cloud_model.clone(),
        ));

        controller
            .register_provider(web_speech)
            .map_err(|e| e.to_string())?;
        controller
            .register_provider(local_whisper)
            .map_err(|e| e.to_string())?;
        controller
            .register_provider(sherpa_onnx)
            .map_err(|e| e.to_string())?;
        controller
            .register_provider(Arc::clone(&cloud_provider) as Arc<dyn SttProvider>)
            .map_err(|e| e.to_string())?;

        let provider_name = controller
            .active_provider_info()
            .map(|info| info.name.clone())
            .unwrap_or_else(|| config.voice.provider.clone());

        Ok(Self {
            cloud_provider,
            api_key: Mutex::new(None),
            pill_state: RwLock::new(VoicePillState::from_config(config, provider_name, false)),
            active_session: Mutex::new(None),
            relay_join: Mutex::new(None),
            voice_hwnd: AtomicIsize::new(0),
        })
    }

    /// Registers the `"voice"` overlay HWND for non-activating show/hide/positioning.
    pub fn set_voice_hwnd(&self, hwnd: isize) {
        self.voice_hwnd.store(hwnd, Ordering::Release);
    }

    /// Returns the registered `"voice"` overlay HWND (`0` if headless/unset).
    pub fn voice_hwnd(&self) -> isize {
        self.voice_hwnd.load(Ordering::Acquire)
    }

    /// Updates cloud endpoint/model and pill metadata after `ArunConfig` changes.
    pub fn sync_config(&self, controller: &VoiceController, config: &ArunConfig) {
        self.cloud_provider.update_settings(
            config.voice.cloud_endpoint.clone(),
            config.voice.cloud_model.clone(),
        );
        let provider_name = controller
            .active_provider_info()
            .map(|info| info.name.clone())
            .unwrap_or_else(|| config.voice.provider.clone());

        let mut pill = self
            .pill_state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        pill.provider_id = config.voice.provider.clone();
        pill.provider_name = provider_name;
        pill.language = config.voice.language.clone();
        pill.push_to_talk = config.voice.push_to_talk;
        pill.spoken_punctuation = config.voice.spoken_punctuation;
        if !config.voice.enabled {
            pill.state = VoiceState::Idle;
            pill.visible = false;
            pill.speech_active = false;
            pill.level = 0.0;
        }
    }

    /// Stores or clears the runtime-only Cloud Whisper API key in RAM.
    pub fn set_api_key(&self, key: Option<String>) -> VoicePillState {
        let normalized = key.map(|k| k.trim().to_owned()).filter(|k| !k.is_empty());
        let has_key = normalized.is_some();
        {
            let mut guard = self
                .api_key
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *guard = normalized;
        }
        let mut pill = self
            .pill_state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        pill.has_api_key = has_key;
        pill.clone()
    }

    /// Reads a clone of the in-memory API key (never persisted or logged).
    pub fn api_key(&self) -> Option<String> {
        self.api_key
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Returns a snapshot of [`VoicePillState`].
    pub fn get_status(&self) -> VoicePillState {
        self.pill_state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn stop_active_capture(&self, flush: bool) {
        let session = self
            .active_session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(mut session) = session {
            if flush {
                session.stop_and_flush();
            } else {
                session.stop();
            }
        }
        let join = self
            .relay_join
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(join) = join {
            let _ = join.join();
        }
    }
}

impl Drop for VoiceRuntime {
    fn drop(&mut self) {
        self.stop_active_capture(false);
    }
}

/// Enumerates connected audio input devices via `arun_voice`.
pub fn list_voice_microphones() -> Result<Vec<AudioDeviceInfo>, String> {
    list_audio_input_devices().map_err(|e| e.to_string())
}

/// Lists all registered STT providers with availability, licensing, and privacy metadata.
pub fn list_voice_providers(state: &AppState) -> Vec<VoiceProviderSummary> {
    let voice = state
        .voice
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    voice
        .provider_summaries()
        .into_iter()
        .map(|(info, available, details)| VoiceProviderSummary {
            id: info.id.clone(),
            name: info.name.clone(),
            is_offline: info.is_offline,
            supports_bangla: info.supports_bangla,
            supports_english: info.supports_english,
            available,
            license: details.license,
            privacy_note: details.privacy_note,
            limitations: details.limitations,
            requires_audio_capture: details.requires_audio_capture,
            requires_api_key: details.requires_api_key,
            model_ready: details.model_ready,
        })
        .collect()
}

/// Starts voice typing using the configured STT provider.
///
/// For `"web-speech"`, transitions to `Listening` and shows the non-activating Voice Pill so the
/// WebView2 SpeechRecognition bridge can stream transcripts. For native audio providers, opens
/// `VoiceCaptureSession` (`cpal` + VAD + STT).
pub fn start_voice_typing(
    state: &AppState,
    app: Option<&AppHandle>,
) -> Result<VoicePillState, String> {
    let config = state.get_config();
    let api_key = state.voice_runtime.api_key();

    // Pre-validate Cloud Whisper credentials before opening microphone hardware.
    if config.voice.enabled && config.voice.provider == "cloud-whisper" {
        let endpoint =
            validate_cloud_endpoint(&config.voice.cloud_endpoint).map_err(|e| e.to_string())?;
        if !is_loopback_http_url(&endpoint) && api_key.is_none() {
            let msg = "API key is required for remote Cloud Whisper transcription".to_owned();
            return Err(record_voice_error_state(state, app, msg));
        }
    }

    let provider = {
        let mut voice = state
            .voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if voice.state() == VoiceState::Error {
            voice.reset();
        }
        voice.start_listening().map_err(|e| e.to_string())?;
        voice
            .active_provider()
            .ok_or_else(|| format!("STT provider '{}' is not registered", config.voice.provider))?
    };

    let requires_capture = provider.details().requires_audio_capture;
    if requires_capture {
        let (event_tx, event_rx) = mpsc::channel::<VoiceEvent>();
        let session =
            match VoiceCaptureSession::start(config.voice.clone(), provider, api_key, event_tx) {
                Ok(session) => session,
                Err(err) => {
                    let mut voice = state
                        .voice
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    voice.reset();
                    return Err(record_voice_error_state(state, app, err.to_string()));
                }
            };

        {
            let mut active = state
                .voice_runtime
                .active_session
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *active = Some(session);
        }

        if let Some(app_handle) = app.cloned() {
            let join = thread::Builder::new()
                .name("arun-voice-event-relay".into())
                .spawn(move || {
                    while let Ok(ev) = event_rx.recv() {
                        handle_live_voice_event(&app_handle, ev);
                    }
                })
                .map_err(|e| format!("failed to spawn voice event relay: {e}"))?;
            let mut relay = state
                .voice_runtime
                .relay_join
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *relay = Some(join);
        }
    }

    update_typing_voice_state(state, app, VoiceState::Listening);
    let pill = {
        let mut pill = state
            .voice_runtime
            .pill_state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        pill.state = VoiceState::Listening;
        pill.visible = true;
        pill.provider_id = config.voice.provider.clone();
        pill.language = config.voice.language.clone();
        pill.push_to_talk = config.voice.push_to_talk;
        pill.spoken_punctuation = config.voice.spoken_punctuation;
        pill.level = 0.0;
        pill.speech_active = false;
        pill.interim_text.clear();
        pill.error_message = None;
        pill.clone()
    };

    if let Some(app_handle) = app {
        show_voice_pill_no_activate(state, app_handle);
        let _ = app_handle.emit(
            EVENT_VOICE_EVENT,
            &VoiceEvent::StateChanged {
                state: VoiceState::Listening,
            },
        );
        let _ = app_handle.emit(EVENT_VOICE_STATUS_CHANGED, &pill);
    }

    Ok(pill)
}

/// Stops voice typing, immediately closing the microphone and flushing any pending Push-to-Talk audio.
pub fn stop_voice_typing(
    state: &AppState,
    app: Option<&AppHandle>,
) -> Result<VoicePillState, String> {
    state.voice_runtime.stop_active_capture(true);

    {
        let mut voice = state
            .voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        voice.reset();
    }

    update_typing_voice_state(state, app, VoiceState::Idle);
    let pill = {
        let mut pill = state
            .voice_runtime
            .pill_state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        pill.state = VoiceState::Idle;
        pill.visible = false;
        pill.level = 0.0;
        pill.speech_active = false;
        pill.interim_text.clear();
        pill.clone()
    };

    if let Some(app_handle) = app {
        hide_voice_pill(state);
        let _ = app_handle.emit(
            EVENT_VOICE_EVENT,
            &VoiceEvent::StateChanged {
                state: VoiceState::Idle,
            },
        );
        let _ = app_handle.emit(EVENT_VOICE_STATUS_CHANGED, &pill);
    }

    Ok(pill)
}

/// Toggles voice typing between active capture and idle.
pub fn toggle_voice_typing(
    state: &AppState,
    app: Option<&AppHandle>,
) -> Result<VoicePillState, String> {
    let current = {
        state
            .voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .state()
    };
    match current {
        VoiceState::Listening | VoiceState::Processing => stop_voice_typing(state, app),
        VoiceState::Idle | VoiceState::Error => start_voice_typing(state, app),
    }
}

/// Submits an interim or finalized transcript from the Web Speech API bridge (or tests).
pub fn submit_voice_transcript(
    state: &AppState,
    app: Option<&AppHandle>,
    text: String,
    is_final: bool,
) -> Result<VoicePillState, String> {
    if !is_final {
        let pill = {
            let mut pill = state
                .voice_runtime
                .pill_state
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            pill.interim_text = text.clone();
            pill.clone()
        };
        if let Some(app_handle) = app {
            let _ = app_handle.emit(EVENT_VOICE_EVENT, &VoiceEvent::TranscriptInterim { text });
            let _ = app_handle.emit(EVENT_VOICE_STATUS_CHANGED, &pill);
        }
        return Ok(pill);
    }

    let outcome = match process_final_voice_transcript(state, &text) {
        Ok(outcome) => outcome,
        Err(err_msg) => {
            return Err(record_voice_error_state(state, app, err_msg));
        }
    };

    if let Some(popup) = &outcome.committed_popup {
        *state
            .candidate_state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = popup.clone();
        state.sync_live_filter(&state.get_config(), &state.get_typing_status());
        if let Some(app_handle) = app {
            let _ = app_handle.emit(EVENT_CANDIDATES_UPDATED, popup);
        }
    }

    if app.is_some() && (!outcome.delta.insert.is_empty() || outcome.delta.backspaces > 0) {
        #[cfg(windows)]
        if let Err(err) = arun_hook::injector::apply_text_delta(&outcome.delta) {
            tracing::warn!(error = %err, "voice SendInput text injection failed");
        }
    }

    let pill = {
        let mut pill = state
            .voice_runtime
            .pill_state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        pill.interim_text.clear();
        pill.final_text = outcome.punctuated_unicode.clone();
        pill.error_message = None;
        pill.clone()
    };

    if let Some(app_handle) = app {
        let _ = app_handle.emit(
            EVENT_VOICE_EVENT,
            &VoiceEvent::TranscriptFinal {
                text: outcome.punctuated_unicode,
            },
        );
        let _ = app_handle.emit(EVENT_VOICE_STATUS_CHANGED, &pill);
    }

    Ok(pill)
}

/// Reports a recoverable voice recognition error (e.g., WebView2 `SpeechRecognition` `network` error).
pub fn report_voice_error(
    state: &AppState,
    app: Option<&AppHandle>,
    message: String,
) -> VoicePillState {
    let _ = record_voice_error_state(state, app, message);
    state.voice_runtime.get_status()
}

/// Dismisses any visible voice error banner and resets the voice engine back to `Idle`.
pub fn dismiss_voice_error(state: &AppState, app: Option<&AppHandle>) -> VoicePillState {
    state.voice_runtime.stop_active_capture(false);
    {
        let mut voice = state
            .voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        voice.reset();
    }
    update_typing_voice_state(state, app, VoiceState::Idle);
    let pill = {
        let mut pill = state
            .voice_runtime
            .pill_state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        pill.state = VoiceState::Idle;
        pill.visible = false;
        pill.error_message = None;
        pill.level = 0.0;
        pill.speech_active = false;
        pill.interim_text.clear();
        pill.clone()
    };
    if let Some(app_handle) = app {
        hide_voice_pill(state);
        let _ = app_handle.emit(
            EVENT_VOICE_EVENT,
            &VoiceEvent::StateChanged {
                state: VoiceState::Idle,
            },
        );
        let _ = app_handle.emit(EVENT_VOICE_STATUS_CHANGED, &pill);
    }
    pill
}

/// Processes a finalized transcript through spoken punctuation, password-field guard, active
/// composition commit, output encoding (`Unicode` or `BijoyAnsi`), and local learning.
pub fn process_final_voice_transcript(
    state: &AppState,
    raw_text: &str,
) -> Result<VoiceInjectionOutcome, String> {
    let config = state.get_config();
    let status = state.get_typing_status();

    let punctuated = apply_spoken_punctuation(raw_text, config.voice.spoken_punctuation);

    #[cfg(windows)]
    let live_password_field = {
        let fg = arun_hook::caret::foreground_window_hwnd();
        if fg != 0 {
            arun_hook::caret::foreground_app_info(fg).is_password_field
        } else {
            false
        }
    };
    #[cfg(not(windows))]
    let live_password_field = false;

    let mut ime = state
        .ime_composition
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if ime.is_password_field || live_password_field {
        return Err("Voice text injection is blocked in password fields for your privacy.".into());
    }

    let mut phonetic = state
        .phonetic
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut layout = state
        .layout_engine
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let learning = state
        .learning_store
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut predictor = state
        .predictor
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    // Commit any active keyboard composition cleanly before injecting voice text.
    let had_composition = ime.is_composing(&phonetic, &layout, &status.input_mode)
        || !ime.candidates.is_empty()
        || !ime.predictions.is_empty();
    let committed_popup = if had_composition {
        ime.process_commit_candidate(
            &mut phonetic,
            &mut layout,
            &learning,
            &status,
            &config,
            &mut predictor,
        );
        ime.dismiss_predictions();
        Some(ime.snapshot_popup(&phonetic, &status))
    } else {
        None
    };

    // Record recognized Bangla words locally if learning is permitted.
    for token in punctuated.split_whitespace() {
        let trimmed = token.trim_start_matches(['"', '\'', '(', '[', '—', '-']);
        let clean = trimmed.trim_end_matches([',', ';', ':', '"', '\'', ')', ']']);
        let core_word = clean.trim_end_matches(['।', '?', '!', '.']);
        if !core_word.is_empty()
            && core_word
                .chars()
                .any(|ch| ('\u{0980}'..='\u{09FF}').contains(&ch))
        {
            ime.record_committed_word(clean, &learning, &config, &mut predictor);
        }
    }

    let encoded = encode_output(&punctuated, status.output_encoding);
    let delta = TextEditDelta {
        backspaces: 0,
        insert: encoded.clone(),
    };

    Ok(VoiceInjectionOutcome {
        punctuated_unicode: punctuated,
        encoded_output: encoded,
        delta,
        committed_popup,
    })
}

/// Handles `HotkeyAction::VoiceTyping` (`Ctrl+Shift+V`) from the live IME worker thread.
pub fn handle_voice_hotkey(app_handle: &AppHandle, state: &AppState, key_down: bool) {
    let config = state.get_config();
    if !config.voice.enabled {
        return;
    }

    let current_state = {
        state
            .voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .state()
    };

    match decide_voice_hotkey(config.voice.push_to_talk, key_down, current_state) {
        VoiceHotkeyDecision::Start => {
            let _ = start_voice_typing(state, Some(app_handle));
        }
        VoiceHotkeyDecision::StopAndFlush => {
            let _ = stop_voice_typing(state, Some(app_handle));
        }
        VoiceHotkeyDecision::NoOp => {}
    }
}

/// Handles `"Voice Typing"` click from the system tray menu.
pub fn handle_tray_voice_typing(app_handle: &AppHandle, state: &AppState) {
    let mut cfg = state.get_config();
    if !cfg.voice.enabled {
        cfg.voice.enabled = true;
        if let Ok(updated) = state.update_config(cfg) {
            let _ = app_handle.emit(crate::state::EVENT_CONFIG_UPDATED, &updated);
        }
    }
    let _ = toggle_voice_typing(state, Some(app_handle));
}

fn handle_live_voice_event(app_handle: &AppHandle, event: VoiceEvent) {
    let state = app_handle.state::<AppState>();
    match event {
        VoiceEvent::StateChanged { state: next_state } => {
            {
                let mut voice = state
                    .voice
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                voice.set_state(next_state);
            }
            update_typing_voice_state(&state, Some(app_handle), next_state);
            let pill = {
                let mut pill = state
                    .voice_runtime
                    .pill_state
                    .write()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                pill.state = next_state;
                if next_state == VoiceState::Idle && pill.error_message.is_none() {
                    pill.visible = false;
                    pill.level = 0.0;
                    pill.speech_active = false;
                }
                pill.clone()
            };
            if pill.visible {
                show_voice_pill_no_activate(&state, app_handle);
            } else {
                hide_voice_pill(&state);
            }
            let _ = app_handle.emit(
                EVENT_VOICE_EVENT,
                &VoiceEvent::StateChanged { state: next_state },
            );
            let _ = app_handle.emit(EVENT_VOICE_STATUS_CHANGED, &pill);
        }
        VoiceEvent::AudioLevel {
            level,
            speech_active,
        } => {
            let pill = {
                let mut pill = state
                    .voice_runtime
                    .pill_state
                    .write()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                pill.level = level;
                pill.speech_active = speech_active;
                pill.clone()
            };
            let _ = app_handle.emit(
                EVENT_VOICE_EVENT,
                &VoiceEvent::AudioLevel {
                    level,
                    speech_active,
                },
            );
            let _ = app_handle.emit(EVENT_VOICE_STATUS_CHANGED, &pill);
        }
        VoiceEvent::TranscriptInterim { text } => {
            let _ = submit_voice_transcript(&state, Some(app_handle), text, false);
        }
        VoiceEvent::TranscriptFinal { text } => {
            let _ = submit_voice_transcript(&state, Some(app_handle), text, true);
        }
        VoiceEvent::Error { message } => {
            let _ = record_voice_error_state(&state, Some(app_handle), message);
        }
    }
}

fn record_voice_error_state(state: &AppState, app: Option<&AppHandle>, message: String) -> String {
    state.voice_runtime.stop_active_capture(false);
    {
        let mut voice = state
            .voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        voice.set_state(VoiceState::Error);
    }
    update_typing_voice_state(state, app, VoiceState::Error);
    let pill = {
        let mut pill = state
            .voice_runtime
            .pill_state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        pill.state = VoiceState::Error;
        pill.visible = true;
        pill.level = 0.0;
        pill.speech_active = false;
        pill.error_message = Some(message.clone());
        pill.clone()
    };
    if let Some(app_handle) = app {
        show_voice_pill_no_activate(state, app_handle);
        let _ = app_handle.emit(
            EVENT_VOICE_EVENT,
            &VoiceEvent::Error {
                message: message.clone(),
            },
        );
        let _ = app_handle.emit(EVENT_VOICE_STATUS_CHANGED, &pill);
    }
    message
}

fn update_typing_voice_state(state: &AppState, app: Option<&AppHandle>, voice_state: VoiceState) {
    let status = {
        let mut status = state
            .typing_status
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        status.voice_state = voice_state;
        status.clone()
    };
    if let Some(app_handle) = app {
        let _ = app_handle.emit(EVENT_TYPING_STATUS_CHANGED, &status);
    }
}

fn show_voice_pill_no_activate(state: &AppState, app_handle: &AppHandle) {
    #[cfg(windows)]
    {
        let hwnd = {
            let stored = state.voice_runtime.voice_hwnd();
            if stored != 0 {
                stored
            } else if let Some(win) = app_handle.get_webview_window("voice") {
                win.hwnd().map(|h| h.0 as isize).unwrap_or(0)
            } else {
                0
            }
        };
        if hwnd == 0 {
            return;
        }

        let fg = arun_hook::caret::foreground_window_hwnd();
        let dpi = arun_hook::caret::window_dpi(if fg != 0 { fg } else { hwnd });
        let (phys_w, phys_h) = arun_hook::CaretPosition::logical_size_to_physical(
            VOICE_LOGICAL_WIDTH,
            VOICE_LOGICAL_HEIGHT,
            dpi,
        );
        let scale = arun_hook::CaretPosition::scale_factor_for_dpi(dpi);
        let margin = ((f64::from(VOICE_BOTTOM_MARGIN)) * scale).round() as i32;

        let work_area = arun_hook::caret::resolve_caret_and_work_area(fg)
            .fallback_rect
            .and_then(|(l, t, r, b)| {
                arun_hook::monitor_work_area_for_point((l + r) / 2, (t + b) / 2)
            })
            .or_else(|| arun_hook::monitor_work_area_for_point(0, 0))
            .unwrap_or((0, 0, 1920, 1040));

        let (wa_left, wa_top, wa_right, wa_bottom) = work_area;
        let max_x = (wa_right - phys_w).max(wa_left);
        let max_y = (wa_bottom - phys_h).max(wa_top);
        let x = (wa_left + ((wa_right - wa_left - phys_w) / 2)).clamp(wa_left, max_x);
        let y = (wa_bottom - phys_h - margin).clamp(wa_top, max_y);

        arun_hook::window::position_overlay_no_activate(hwnd, x, y, true);
    }
    #[cfg(not(windows))]
    {
        let _ = (state, app_handle);
    }
}

fn hide_voice_pill(state: &AppState) {
    #[cfg(windows)]
    {
        let hwnd = state.voice_runtime.voice_hwnd();
        if hwnd != 0 {
            arun_hook::window::hide_overlay(hwnd);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = state;
    }
}

/// Helper used by `update_config` when `voice.enabled` is turned off while listening.
pub fn stop_capture_if_disabled(state: &AppState) {
    if !state.get_config().voice.enabled {
        state.voice_runtime.stop_active_capture(false);
    }
}

/// Ensures English mode typing status doesn't break anything (re-exported check helper if needed).
#[allow(dead_code)]
fn _language_unused_check(_lang: TypingLanguage) {}
