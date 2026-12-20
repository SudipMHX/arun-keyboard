# অরুণ : ARUN — Phase 7 Independent Security Audit Checklist

This checklist tracks all security, privacy, and supply-chain verification gates executed during **Phase 7** on branch `feature/phase7-qa-audit`.

## 1. Input Validation & Parser Hardening
- [x] `.avrolayout` XML parser enforces 10 MiB size cap (`MAX_LAYOUT_XML_BYTES`) and rejects `<!DOCTYPE` / `<!ENTITY` (case-insensitive) outside CDATA (`crates/arun-layouts/src/xml.rs`).
- [x] Layout import enforces `sanitize_layout_id` (`[a-z0-9_-]`), rejects path separators (`/` / `\`), `..`, `:`, NUL bytes, and protects built-in layout IDs from overwrite (`apps/arun-desktop/src-tauri/src/desktop_services.rs`).
- [x] `ThemePresetPackage` import enforces 128 KiB limit, `schema_version == 1`, strict deserialization (no silent fallback on malformed fields), hex color validation, safe background presets, safe font names, and integer bounds (`apps/arun-desktop/src-tauri/src/desktop_services.rs`, `crates/arun-core/src/config.rs`).
- [x] `ArunConfig::validate()` enforces bounds on `max_suggestions`, `voice.silence_timeout_ms`, `voice.max_utterance_ms`, and `AppearanceConfig` (`crates/arun-core/src/config.rs`).

## 2. Database & Persistence Safety
- [x] All `LearningStore` SQLite queries use parameterized bindings (`params![...]`) — SQL injection payloads cannot alter schema (`crates/arun-predict/src/store.rs`).
- [x] `Database.db3` opens read-only (`OpenFlags::SQLITE_OPEN_READ_ONLY`) (`crates/arun-predict/src/dictionary.rs`).
- [x] Atomic temp-file + `sync_all()` + rename persistence for `config.json`, `personal_dict.txt`, `CustomDictionary`, and `.avrolayout` / `autocorrect_custom.dct` (`crates/arun-core/src/config.rs`, `crates/arun-phonetic/src/personal_dict.rs`, `apps/arun-desktop/src-tauri/src/desktop_services.rs`).

## 3. Privacy, Secret Hygiene & Network Security
- [x] Password-field suppression (`ES_PASSWORD` + UIA `CurrentIsPassword`) blocks local learning, predictions, candidate saving, OSK injection, and voice transcript injection (`crates/arun-hook/src/caret.rs`, `crates/arun-predict/src/privacy.rs`, `apps/arun-desktop/src-tauri/src/ime_worker.rs`, `apps/arun-desktop/src-tauri/src/voice_runtime.rs`).
- [x] `excluded_apps` case-insensitive + whitespace-normalized matching suppresses learning and predictions (`crates/arun-predict/src/privacy.rs`).
- [x] `learning_paused` and `clear_learned_history` immediately halt SQLite writes / wipe all learned unigrams, bigrams, and trigrams.
- [x] Cloud Whisper API key stays strictly in RAM (`VoiceRuntime::api_key`), never written to `config.json` or logs, and remote endpoints enforce `https://` (`crates/arun-voice/src/providers.rs`, `apps/arun-desktop/src-tauri/src/voice_runtime.rs`).
- [x] Zero hardcoded API keys, tokens, or private keys in repository.
- [x] Zero keystroke or typed-content logging anywhere in `crates/arun-hook` or `ime_worker.rs`.

## 4. Tauri 2 IPC, CSP, Frontend & Supply Chain
- [x] Strict CSP in `apps/arun-desktop/src-tauri/tauri.conf.json`: `default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: asset:; font-src 'self' data:`.
- [x] All 4 floating overlays (`candidate`, `voice`, `topbar`, `osk`) configured with `focusable: false`, `decorations: false`, `alwaysOnTop: true`, `skipTaskbar: true`, `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST`, and `WM_MOUSEACTIVATE -> MA_NOACTIVATE`.
- [x] Zero `eval()`, `new Function()`, `innerHTML`, `dangerouslySetInnerHTML`, or `backdrop-filter` on floating overlays.
- [x] `Cargo.lock` pins all dependencies strictly to `crates.io-index` (no git/unpinned deps).
- [ ] **Open Findings (See Security Report to Lead Architect):**
  - **HIGH (Packaging/Functional):** `tauri.conf.json` omits `bundle.resources` for `assets/dictionaries/Database.db3` and `autodict.dct`.
  - **MEDIUM (Least Privilege):** `capabilities/default.json` grants `core:default` to all 5 windows uniformly, and `commands.rs` does not restrict privileged commands (`update_config`, `set_voice_api_key`, `import_theme_preset`, etc.) to `main` window only.
  - **MEDIUM (DevDependencies Audit):** `pnpm audit` reports 5 advisories (2 critical in `tinypool@1.1.1`, 3 moderate in `vitest@3.2.7` / `@vitest/mocker@3.2.7`); `pnpm audit --prod` reports 0 vulnerabilities.
  - **LOW/MEDIUM (Input & Crash Resilience):** `AppState::initialize` fails fatally on corrupted `config.json` / `learning.db` instead of recovering; `check_spelling` lacks input length cap on single huge words; `ArunConfig::validate` does not validate `cloud_endpoint` HTTPS or `default_ui_mode`/`phonetic.mode` enums on save.
