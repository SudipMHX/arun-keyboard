# অরুণ : ARUN — Architecture Before & After GPUI Migration

**Date:** 2026-12-21  
**Branch:** `feature/gpui-migration`

---

## 1. Before: Tauri 2 + WebView2 + React Architecture

```text
+-----------------------------------------------------------------------+
|  5 WebView2 Processes (HTML / CSS / JS / React 19 / Tailwind v4)      |
|   - main (Settings Studio)                                            |
|   - candidate / voice / topbar / osk (4 frameless WebView2 overlays)  |
|   - Web Speech API (webkitSpeechRecognition in voice WebView)         |
+-----------------------------------+-----------------------------------+
                                    | JSON IPC (47 commands + 6 events)
                                    v
+-----------------------------------------------------------------------+
|  apps/arun-desktop/src-tauri (Rust Host + Tauri 2 Runtime)            |
|   - AppState, ime_worker, voice_runtime, desktop_services, tray       |
|   - commands.rs, autostart.rs, cli.rs                                 |
+-----------------------------------+-----------------------------------+
                                    |
        +---------------------------+---------------------------+
        v                           v                           v
  crates/arun-hook           crates/arun-voice         crates/arun-{core,
  (WH_KEYBOARD_LL,           (cpal, VAD, Whisper,       phonetic,layouts,
   SendInput, Caret)          Sherpa, Cloud BYOK)       predict}
```

### Pain Points of Current Architecture
- **Memory Overhead**: Phase 7 measured ~43.4 MiB working set for the Rust host plus ~122.9 MiB working set for WebView2 (`~166 MiB` baseline, scaling higher with multiple visible overlays) — heavy for 2–4 GB RAM PCs.
- **IPC Serialization Tax**: Every candidate list, voice audio meter tick (`60 Hz`/`15 Hz`), and config change serializes through Tauri JSON IPC into JS/DOM.
- **Cross-Thread Coupling**: `ime_worker` calls synchronous Win32 `SetWindowPos` on WebView2 HWNDs while UI commands wait on `ime_worker` channels.
- **Dual Toolchain**: Requires Node 22, pnpm 9, Vite, TypeScript, and Rust MSVC.

---

## 2. After: Pure Rust + GPUI Native Architecture

```text
+-----------------------------------------------------------------------+
|  apps/arun-gpui (Pure Rust Native Desktop App — arun-desktop.exe)     |
|   - main.rs          CLI (--version/--autostart/--portable),          |
|                      single-instance mutex, GPUI Application boot     |
|   - platform/windows Single-instance IPC, HWND extraction,            |
|                      WS_EX_NOACTIVATE, DWM Mica/Acrylic (Win11+)      |
|   - tray.rs          Native tray-icon + muda menu                     |
|   - app_bridge.rs    Async RuntimeEvent -> GPUI Entity updates        |
|                      + non-blocking Win32 overlay move/show/hide      |
|   - ui/themes/       13-theme engine + per-window override resolver   |
|   - ui/components/   Switch, Slider, Button, Badge, Keycap, Cards     |
|   - ui/windows/      Main Studio, Candidate, TopBar, VoicePill, OSK   |
|   - ui/screens/      11 Settings Studio views (lazy-rendered)         |
+-----------------------------------+-----------------------------------+
                                    | Direct Rust calls + mpsc / AsyncApp
                                    v
+-----------------------------------------------------------------------+
|  crates/arun-runtime (Headless Rust Service & Orchestration Crate)    |
|   - paths.rs         %APPDATA% / %LOCALAPPDATA% + portable + assets   |
|   - events.rs        RuntimeEvent + OverlayCommand + RuntimeEventSink |
|   - state.rs         AppState (pure Rust, zero UI framework deps)     |
|   - ime_worker.rs    Dedicated IME thread + FIFO hook/control relay   |
|   - voice_runtime.rs Voice lifecycle + native STT + password guard    |
|   - services.rs      Layouts, phonetic preview, hotkeys, dicts, tools |
|   - autostart.rs     HKCU\...\Run\ARUN sync                           |
|   - cli.rs           LaunchFlags & portable marker detection          |
+-----------------------------------+-----------------------------------+
                                    |
        +---------------------------+---------------------------+
        v                           v                           v
  crates/arun-hook           crates/arun-voice         crates/arun-{core,
  (Dedicated Win32           (cpal WASAPI, VAD,         phonetic,layouts,
   hook thread, Caret,        LocalWhisper, Sherpa,     predict}
   SendInput, Window)         CloudWhisper, WinRT opt.)
```

---

## 3. Target Module Mapping

| Responsibility | Existing Location | Target Location |
|---|---|---|
| Core Bangla, Bijoy, Config, Errors, Logging | `crates/arun-core` | `crates/arun-core` *(preserved)* |
| Phonetic Engine, AutoCorrect, Personal Dict | `crates/arun-phonetic` | `crates/arun-phonetic` *(preserved)* |
| Fixed Layouts & `.avrolayout` XML Parser | `crates/arun-layouts` | `crates/arun-layouts` *(preserved)* |
| Dictionary, SpellCheck, N-Gram, SQLite Store | `crates/arun-predict` | `crates/arun-predict` *(preserved)* |
| Windows Hooks, Caret, SendInput, Overlay Win32 | `crates/arun-hook` | `crates/arun-hook` *(preserved + DWM helper)* |
| Native Audio, VAD, STT Providers | `crates/arun-voice` | `crates/arun-voice` *(preserved; `web-speech` retired/replaced)* |
| Runtime State, Workers, Services, Autostart, CLI | `apps/arun-desktop/src-tauri/src/` | `crates/arun-runtime/src/` *(decoupled from Tauri)* |
| Tray & Context Menu | `apps/arun-desktop/src-tauri/src/tray.rs` | `apps/arun-gpui/src/tray.rs` (`tray-icon` + `muda`) |
| 5 Windows, 11 Screens, Components, 13 Themes | `apps/arun-desktop/src/` (React/CSS) | `apps/arun-gpui/src/ui/` (GPUI Rust views) |
| Integration Tests & Benchmarks | `tests/`, `benchmarks/` (linked `arun-desktop`) | `tests/`, `benchmarks/` (link `arun-runtime` + `arun-gpui` tests) |
| NSIS + Portable Packaging | `scripts/build-release.ps1` + Tauri CLI | `scripts/build-release.ps1` + `makensis.exe` + `nsis/hooks.nsh` |

---

## 4. Concurrency & Window Lifecycle Model (After Migration)

1. **`arun-win32-hook` Thread** *(highest responsiveness priority)*:
   - Runs `WH_KEYBOARD_LL`, `WH_MOUSE_LL`, and `SetWinEventHook` on its own Win32 message pump.
   - Zero locks, zero allocations, zero COM, zero GPUI access. Communicates strictly via `HookFilterState` atomics and `mpsc::Sender<HookInputEvent>`.
2. **`arun-ime-worker` Thread**:
   - Processes keystrokes, dictionary searches, N-gram updates, UIA/MSAA caret queries (COM STA), and batched `SendInput`.
   - Emits `RuntimeEvent` (candidate state, typing status, hook environment, overlay reposition/show/hide) through a non-blocking `RuntimeEventSink` -> GPUI `AsyncApp` wakeup.
   - **Never** performs blocking synchronous `SendMessage`/`SetWindowPos` into GPUI's `WndProc` while GPUI could be waiting on `ime_worker`.
3. **GPUI Main Thread (Direct3D 11 + Win32 Message Loop)**:
   - Owns the 5 GPUI windows, `tray-icon` + `muda`, and native file/clipboard dialogs.
   - Sleeps completely at `0%` CPU when idle (event-driven redraws only on `RuntimeEvent` or user mouse/keyboard interaction inside an ARUN window).
   - Closing `"main"` hides the window via `ShowWindow(SW_HIDE)` without shutting down `arun-ime-worker` or `arun-win32-hook`.
4. **Voice Capture / STT Worker Threads**:
   - `cpal` capture and STT transcription run on-demand only while Voice Typing is active, emitting `VoiceEvent`s into GPUI via `RuntimeEventSink`.
