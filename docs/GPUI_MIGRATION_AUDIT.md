# অরুণ : ARUN — GPUI Migration Audit

**Date:** 2026-12-21  
**Branch:** `feature/gpui-migration` (branched from `main` @ `2dae125`)  
**Repository:** `D:\Projects\arun\arun-app`  
**Status:** Phase 1 Audit Complete — Ready for Phase 2 GPUI Feasibility Gate

---

## 1. Executive Summary

ARUN (`অরুণ : ARUN`) is currently a Tauri 2 + React 19 + TypeScript + Tailwind CSS v4 desktop application on Windows 10/11 (`x86_64-pc-windows-msvc`). Its core Bangla NLP, phonetic engine, fixed layouts, prediction engine, Windows keyboard/mouse hooks, caret tracker, and native audio/STT pipelines already live in six UI-independent Rust crates (`crates/arun-*`), while desktop orchestration (`AppState`, `ime_worker`, `voice_runtime`, `desktop_services`, `tray`, `autostart`, `cli`) resides in `apps/arun-desktop/src-tauri/src/`.

Migrating the UI from Tauri 2 + WebView2/React to **GPUI** (`gpui = "0.3.0"`, `gpui_platform = "0.3.0"`) eliminates the WebView2 runtime overhead (~123 MiB WebView2 working set observed in Phase 7 benchmarks alongside the ~43 MiB Rust host), removes Node/React build tooling, and delivers a 100% Rust native GPU-accelerated Windows UI while preserving all core Rust engines.

---

## 2. Current Stack & Entry Points

| Layer | Current Implementation | Location |
|---|---|---|
| **UI Framework** | Tauri 2 (`2.13.1`) + React `19.0.0` + TypeScript `5.7.3` + Tailwind CSS `4.0.0` + Vite `7.3.0` + `lucide-react` | `apps/arun-desktop/src/` & `apps/arun-desktop/package.json` |
| **Application Entry Point** | `main.rs` parses `LaunchFlags` (`--version`/`-V`, `--autostart`, `--portable`), then boots `arun_desktop_lib::run_with_flags` (`tauri::Builder`) | `apps/arun-desktop/src-tauri/src/main.rs`, `lib.rs` |
| **Frontend Entry Point** | `index.html` -> `src/main.tsx` -> routes `?window=candidate|voice|topbar|osk` or main Studio in `src/App.tsx` | `apps/arun-desktop/src/main.tsx`, `src/App.tsx` |
| **IPC Surface** | 47 `#[tauri::command]` handlers + 6 Tauri events (`arun://config-updated`, `arun://typing-status-changed`, `arun://candidates-updated`, `arun://hook-environment-changed`, `arun://voice-event`, `arun://voice-status-changed`) | `apps/arun-desktop/src-tauri/src/commands.rs`, `state.rs`, `voice_runtime.rs` |
| **Core Bangla & System Crates** | `arun-core`, `arun-phonetic`, `arun-layouts`, `arun-predict`, `arun-hook`, `arun-voice` | `crates/*` |

---

## 3. Git History & Working Tree Verification

- Starting branch prior to migration: `main` at `2dae125` (`chore(release): Phase 8 Installer and Release v0.1.0 checkpoint`), working tree completely clean (`nothing to commit`).
- Migration branch created: `feature/gpui-migration` from `main` (`2dae125`).
- Previous Phases 0–8 completed on `main` with `343` deterministic tests passing (`234` Rust workspace + `75` integration/regression + `34` Vitest) and `0` Clippy warnings.
- `D:\Projects\arun\Avro-Keyboard` remains strictly untouched and read-only.

---

## 4. Dependency Audit (Keep vs. Replace vs. Remove)

### Keep (Pure Rust Core & Platform)
- Core workspace dependencies: `anyhow 1.0`, `thiserror 2.0`, `serde 1.0`, `serde_json 1.0`, `tracing 0.1`, `tracing-subscriber 0.3`, `rusqlite 0.32 (bundled)`, `quick-xml 0.37`, `regex 1.11`, `cpal 0.15`, `ureq 2.12 (json)`, `windows 0.58`.
- All 6 workspace crates (`arun-core`, `arun-phonetic`, `arun-layouts`, `arun-predict`, `arun-hook`, `arun-voice`).

### Remove (Tauri, WebView2, Node/React)
- Rust: `tauri` (`2`, `tray-icon`), `tauri-build` (`2`), `apps/arun-desktop/src-tauri/build.rs`, `tauri.conf.json`, `capabilities/default.json`, `capabilities/overlays.json`, `gen/schemas/*`.
- Frontend/Node: `apps/arun-desktop/src/*`, `package.json`, `pnpm-lock.yaml`, `vite.config.ts`, `vitest.config.ts`, `tsconfig.json`, `@tauri-apps/*`, `react`, `react-dom`, `lucide-react`, `tailwindcss`, `vite`, `vitest`, `jsdom`, `@testing-library/*`.
- CI/Packaging Tauri coupling: `.github/workflows/ci.yml` (`frontend` job + `pnpm` setup) and `pnpm exec tauri build` in `scripts/build-release.ps1`.

### Add (GPUI Native UI & Windows Tray)
- `gpui = "0.3.0"` & `gpui_platform = "0.3.0"` (`Apache-2.0`, pulls `gpui_platform_windows = "=0.3.0"`, Direct3D 11 renderer, DirectWrite text system, `accesskit_windows`, `windows@0.62`, `raw-window-handle@0.6`).
- `tray-icon = "0.28.0"` + `muda` (`MIT OR Apache-2.0`, zero Tauri runtime dependency; uses the main Win32 message loop).
- `raw-window-handle = "0.6"` (to extract Win32 `HWND` from GPUI `Window` for `WS_EX_NOACTIVATE` overlay configuration and DWM styling).
- Lightweight standard-path resolution (`SHGetKnownFolderPath` via `windows` or `dirs`) replacing `tauri::App::path().app_config_dir()` / `app_data_dir()` while preserving `%APPDATA%\app.arun.keyboard\` compatibility.
- *Optional/Evaluated in Phase 2*: `gpui-component = "1.0.0"` (`Apache-2.0`) — must be checked against low-end dependency/compile-time budget (`ropey`, `markdown`, `notify`, `lsp-types`, `syntect` features) vs building focused native ARUN GPUI components directly on `gpui 0.3.0`.

---

## 5. Tauri Couplings Requiring Decoupling

Currently `apps/arun-desktop/src-tauri/src/` mixes domain runtime orchestration with Tauri types, and `tests/Cargo.toml` + `benchmarks/Cargo.toml` both link `arun_desktop_lib`:

1. **`state.rs` (`AppState`)**: Imports `tauri::AppHandle` only for `start_live_hooks(&self, app_handle: AppHandle)`.
2. **`ime_worker.rs`**: `ImeCompositionState` and `ImeOutputAction` are already pure Rust; `LiveImeRuntime` / `run_ime_worker_loop` use `AppHandle` for `get_webview_window`, `resource_dir`, `emit(...)`, and `tray::update_tray_tooltip`.
3. **`voice_runtime.rs`**: Uses `Option<&AppHandle>` for `get_webview_window("voice")` and `emit(EVENT_VOICE_*)`.
4. **`desktop_services.rs`**: Layout management, phonetic preview, hotkey validation, autocorrect/personal dict CRUD, Unicode↔Bijoy, spell-checking, diagnostics, and theme preset export/import are pure Rust; only overlay show/hide/move/dock helpers take `&AppHandle`.
5. **`commands.rs`**: 47 Tauri IPC wrappers + `ensure_main_window` checks — obsolete once UI runs in-process with Rust via GPUI.
6. **`tray.rs`**: Uses `tauri::tray` + `tauri::menu` + `AppHandle::exit(0)` — to be replaced with `tray-icon` + `muda` + event channel into GPUI.

---

## 6. Identified Existing Bugs, Gaps & Migration Risks

1. **CRITICAL — `web-speech` Voice Provider Depends on WebView2 (`src/lib/webSpeech.ts`)**:
   - `VoiceConfig::default().provider` is `"web-speech"`, which runs browser `window.SpeechRecognition` / `webkitSpeechRecognition` inside the hidden `VoicePill` WebView2 window and forwards results via `submit_voice_transcript`.
   - Removing WebView2 removes `webkitSpeechRecognition`. Meanwhile, `local-whisper`, `sherpa-onnx`, and `cloud-whisper` in `arun-voice` are 100% native Rust (`cpal` + VAD + `ureq`).
   - **Plan**: Update default/fallback or provide clear native onboarding (and evaluate native Windows `SpeechRecognition` feasibility, noting Windows WinRT built-in speech lacks `bn-BD` language packs). Also cleanly migrate existing `"web-speech"` `config.json` files without failing `ArunConfig::validate()`.
2. **HIGH — Cross-Thread `SetWindowPos` Deadlock Risk in GPUI**:
   - Currently `ime_worker` calls synchronous `SetWindowPos` on `candidate_hwnd` cross-thread while GPUI/UI threads may call `sync_channel` (`select_candidate`, `commit_candidate`). Calling synchronous `SetWindowPos` cross-thread into GPUI's `WndProc` while GPUI's main thread blocks on `ime_worker` can deadlock.
   - **Plan**: Dispatch window position/visibility updates asynchronously via a GPUI window command channel (`cx.spawn` / `AsyncApp`) or `SWP_ASYNCWINDOWPOS`, and avoid blocking GPUI UI thread on synchronous `ime_worker` roundtrips.
3. **HIGH — Non-Activating GPUI Overlays (`WS_EX_NOACTIVATE`)**:
   - GPUI windows must not steal focus from Notepad/Word/Chrome/VS Code when `candidate`, `voice`, `topbar`, or `osk` appear or receive clicks.
   - **Plan**: Extract `HWND` from GPUI `Window` via `HasWindowHandle`, apply `arun_hook::window::configure_non_activating_overlay(hwnd)` (`WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST` + `WM_MOUSEACTIVATE -> MA_NOACTIVATE`), register all 5 HWNDs in `HookFilterState::arun_hwnds`, and verify GPUI mouse click dispatch works on non-focused windows.
4. **HIGH — Bangla DirectWrite Shaping & Low-End GPU Fallback**:
   - Must verify in Phase 2 Feasibility Gate that GPUI `0.3.0` (`gpui_platform_windows` Direct3D 11 + DirectWrite) properly shapes Bangla conjuncts (`ক্ষ`, `জ্ঞ`, `ন্তু`), pre-base kars (`ি`, `ে`, `ৈ`), and ZWJ/ZWNJ via font fallback (`Nirmala UI` / `Kalpurush` / `Noto Sans Bengali`), and handles software/WARP fallback on weak/older Windows 10 GPUs without panicking.
5. **MEDIUM — Missing Single-Instance Lock**:
   - `arun-desktop` currently lacks a Win32 single-instance mutex (`CreateMutexW`), allowing a second launch to conflict on `WH_KEYBOARD_LL` and `learning.db`. Adding a session-scoped `CreateMutexW` + focus-existing-window notification is straightforward and prevents hook conflicts.
6. **MEDIUM — Per-Window Theme Overrides (`window_overrides`) Only Existed in React**:
   - `AppearanceConfig.window_overrides` is persisted in Rust, but `resolveWindowAppearance` lived in `apps/arun-desktop/src/lib/appearance.ts`. Must be ported to Rust (`arun-gpui`) so all 5 GPUI windows obey per-window overrides.
7. **MEDIUM — TopBar & OSK Visibility State Desync**:
   - React tracked `topbarVisible` and `oskVisible` in stale local `useState(false)` instead of observing backend state. In GPUI, emit explicit overlay visibility updates from `AppState` / `WindowManager`.
8. **LOW — Unimplemented `check_updates` Setting & Minor UI Gaps**:
   - `GeneralConfig.check_updates` toggles in UI with no backend update checker; `NUMPAD_KEYS` are defined in `keyboardLayout.ts` without UI rendering; `CandidatePopup` suggestion chips in Composition mode are non-clickable spans; `SidebarNavItem.ready` is unused; destructive actions (`Reset Defaults`, `Clear Learned History`) lack confirmation prompts; `start_with_windows` sync in `lib.rs`/`commands.rs` should also respect the new GPUI binary path.
9. **LOW — Packaging & Release Script Coupling**:
   - `scripts/build-release.ps1` and `tests/integration/phase8_release.rs` currently invoke `pnpm exec tauri build` and assert against `tauri.conf.json`. Update during Phase 9 to build the GPUI binary + NSIS (`makensis.exe` + `nsis/hooks.nsh`) + Portable ZIP directly.
