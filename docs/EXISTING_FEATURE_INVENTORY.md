# অরুণ : ARUN — Existing Feature Inventory

**Date:** 2026-12-21  
**Source Inspected:** `D:\Projects\arun\arun-app` (`main` @ `2dae125`)

Every feature, window, screen, component, theme, hotkey, and background integration verified in the existing application is listed below as the parity contract for the GPUI migration.

---

## 1. Windows & Surfaces (5 Windows)

| Window | Default Size | Flags & Behavior |
|---|---|---|
| **Main Settings Studio (`main`)** | `1024 × 680` (min `820 × 540`) | Resizable desktop window. Hidden at launch if `--autostart`. Closing (`X`) hides to system tray instead of quitting. |
| **Candidate Popup (`candidate`)** | `340 × 280` | Frameless, transparent, always-on-top, skip-taskbar, `WS_EX_NOACTIVATE`, `WM_MOUSEACTIVATE -> MA_NOACTIVATE`. Positioned dynamically at caret (3-tier UIA -> MSAA -> `GetGUIThreadInfo`) clamped to active monitor work area. |
| **Voice Pill (`voice`)** | `360 × 112` | Frameless, transparent, always-on-top, skip-taskbar, non-activating. Positioned bottom-center of active monitor work area. |
| **Floating Top Bar (`topbar`)** | `560 × 56` | Frameless, transparent, always-on-top, skip-taskbar, non-activating. Draggable + dockable (`top-left`, `top-center`, `top-right`, `bottom-center`). Auto-shown on boot if `default_ui_mode == "top-bar"`. |
| **On-Screen Keyboard (`osk`)** | `780 × 320` | Frameless, transparent, always-on-top, skip-taskbar, non-activating (Avro Mouse). |

---

## 2. Settings Studio Navigation & 11 Screens

Persistent shell: left sidebar (`Settings Studio`, 11 navigation items, footer showing active theme name + `অরুণ : ARUN Desktop`), persistent top `StudioHeader` (brand mark, host badge, version/platform subtitle, `Input Mode` selector, `বাংলা / EN` toggle button), and dismissible status/error feedback banner.

1. **`dashboard` — Dashboard**
   - `ReadinessGrid`: conditional UIPI elevated-app warning banner; **System Readiness** (Keyboard Hook status, Voice Pipeline status, Focused Target process, Caret & Elevation mode); **Live Typing Status** (Active Method, Preview Mode, Output Encoding, Platform & Voice state).
   - `QuickSettingsCard`: Floating Top Bar toggle, On-Screen Keyboard toggle, Reset Defaults; Output Encoding (`Unicode` / `Bijoy ANSI`), Phonetic Preview Mode (`Classic Preview` / `Live Inline`), Show Phonetic Preview Window switch, Low Performance Mode switch, Pause Local Word Learning switch, Color Mode (`System` / `Light` / `Dark`); Prediction Memory & Privacy footer (`memory_bytes`, word/bigram/trigram counts, shortcut to Prediction tab, Clear Learned History).
2. **`general` — General**
   - Startup & Behavior: `Start ARUN with Windows` (`HKCU\...\Run\ARUN`), `Default UI Mode` (`Floating Top Bar` vs `System Tray Only`), `Check for Updates Automatically`.
   - Floating Overlays & Tray Controls: Show/Hide Floating Top Bar, Show/Hide On-Screen Keyboard, Hide to Tray, Dock Top Bar (`Top Left`, `Top Center`, `Top Right`, `Bottom Center`).
3. **`phonetic` — Phonetic Typing**
   - `Phonetic Mode` (`Char + Dictionary`, `Dictionary Focus`, `Only Phonetic`).
   - 7 switches: `Show Candidate Preview Window`, `Tab Candidate Browsing`, `Remember Selected Candidates`, `Enable AutoCorrect`, `Enable Jo + Nukta (য়) Mapping`, `Convert Pipe (|) to Dari (।)`, `Smart Typographic Quotes`.
   - Live Phonetic Tester: 4 quick chips (`ami`, `arun`, `bangla`, `bangladesh`), input box, live candidate chips with source badges.
4. **`layouts` — Keyboard Layouts**
   - Layout gallery: Avro Phonetic + 5 built-in fixed layouts (`Probhat`, `National (Jatiya)`, `Munir Optima (uni)`, `Bornona`, `Avro Easy`) + user-imported `.avrolayout` custom layouts with Activate / Preview actions.
   - Interactive 4-layer Keymap Preview (`Normal`, `Shift`, `AltGr`, `Shift + AltGr`) over 47-key QWERTY visual matrix.
   - Import `.avrolayout` XML (hardened parser: 10 MiB limit, depth/node caps, XXE/DTD rejection, path traversal protection).
   - 5 Fixed Layout Behavior switches: `Full Old-Style Typing`, `Old-Style Reph`, `Automatic Vowel Formatting`, `Fix Chandrabindu Position`, `Bangla Digits on Numpad`.
5. **`prediction` — Next-Word Prediction**
   - Status pill (`Disabled` / `Learning Paused` / `Active (Local SQLite)`), `Clear Learned History`, 4 live metrics (`Learned Words`, `Bigrams`, `Trigrams`, `Memory Footprint`).
   - 3 switches (`Enable Next-Word Prediction`, `Learn from My Typing Locally`, `Pause Local Learning`), `Max Suggestions` (`1`–`5`).
   - Excluded Sensitive Apps editor (custom process name input + quick-add `keepassxc.exe`, `1password.exe`, `bitwarden.exe` + removable chips).
6. **`voice` — Voice Typing**
   - Voice Typing Studio: state badge, Start/Stop/Toggle buttons, `Enable Voice Typing` switch, Live Audio Meter (`0–100%` + `Speech Active`), Transcript Preview, conditional error banner (`Retry` / `Dismiss`).
   - STT Provider selector (`local-whisper`, `sherpa-onnx`, `cloud-whisper`, plus legacy `web-speech` WebView2 bridge requiring migration/replacement) with readiness, offline/online, language, license, privacy note, and limitations.
   - Microphone selector + Refresh, Recognition Language (`bn-BD` / `en-US`), Activation Mode (`Push-to-Talk` / `Toggle`), Spoken Punctuation switch + 4-command reference (`দাঁড়ি → ।`, `কমা → ,`, `প্রশ্নবোধক → ?`, `নতুন লাইন → \n`).
   - VAD Timing (`Silence Timeout 500–10000 ms`, `Max Utterance 3000–120000 ms`), Cloud Whisper BYOK (`Endpoint URL`, `Model Name`, RAM-only API Key input/clear).
7. **`appearance` — Appearance Studio**
   - Preset JSON Export & Import (`schema_version == 1`, CSS/bounds validation) + Restore Defaults.
   - Category-filtered 13-Theme Gallery (`All`, `Glass & Modern`, `OS Native`, `Editorial & Expressive`, `Retro & Avant-Garde`) with visual mini-previews.
   - Color Mode (`System`/`Light`/`Dark`), Accent Color (6 presets + custom hex/picker), Custom Background Canvas (6 presets + custom `#RRGGBB`).
   - 5 surface/motion sliders (`Surface Opacity` 120–255, `Blur Intensity` 0–32 px, `Corner Radius` 0–32 px, `Shadow Intensity` 0–100%, `Animation Intensity` 0–100%), Bangla Display Font selector (`Kalpurush`, `Noto Sans Bengali`, `Hind Siliguri`, `Nirmala UI`, `SolaimanLipi`, `Nikosh`, `Siyam Rupali`) + Bangla sample, and 4 switches (`Backdrop Glass Blur`, `Low Performance Mode`, `No Transparency Mode`, `Reduced Motion`).
   - Independent Per-Window Overrides for all 5 windows (`Main`, `TopBar`, `Candidate`, `Voice`, `OnScreenKeyboard`): theme, color mode, accent hex, opacity, radius, shadow, blur, plus Clear Override.
8. **`shortcuts` — Shortcuts**
   - Rebindable global hotkeys for `toggle_language` (`F12`), `toggle_output_encoding` (`Shift+F12`), `voice_typing` (`Ctrl+Shift+V`), `on_screen_keyboard` (`Ctrl+Shift+K`) with conflict/Win32 validation and `Restore Defaults`.
9. **`dictionary` — Dictionary**
   - AutoCorrect dictionary search (`limit=50`), add/update, edit, delete (`autocorrect_custom.dct` + `autodict.dct`).
   - Personal Bangla dictionary add/list/delete (`personal_dict.txt`, synced with `NextWordPredictor` & `CustomDictionary`).
10. **`tools` — Tools**
    - Bidirectional `Unicode ↔ Bijoy 2000` converter with Swap, Copy, and Convert actions.
    - Offline Bangla Spell Checker (`Database.db3` + Personal Dictionary) with misspelled token cards, up to 10 correction chips (click to replace in-place), and `Add to Personal Dictionary`.
11. **`about` — About ARUN**
    - Version & platform badge, local storage & diagnostic paths (`config_path`, `learning_db_path`, `personal_dict_path`, `layouts_dir`, `models_dir`, `dictionary_word_count`), Keyboard Shortcuts Cheat Sheet, and MPL-2.0 / OFL attributions.

---

## 3. Floating Overlay Features

- **Candidate Popup**:
  - `Composition` mode: raw Romanized buffer, up to 8 candidates, source badge (`AutoCorrect`, `Dictionary`, `Phonetic`, `Memory`), `Elevated app` / `Caret fallback` badges, `Up`/`Down`/`Tab`/`Shift+Tab`/`Space`/`Enter`/`Esc`/click selection.
  - `Prediction` mode: `Next word` badge + `context_word →`, up to 5 predictions, `1`–`5`/`Up`/`Down`/`Left`/`Right`/`Tab`/`Enter`/`Esc`/click selection & chaining.
- **Floating Top Bar**: Drag handle, `অরুণ` mark, `বাংলা / EN` toggle, inline layout switcher, voice toggle, OSK toggle, dock menu (`Top Left`, `Top Center`, `Top Right`, `Bottom Center`), open Settings Studio, hide bar.
- **Voice Pill**: 5-bar live audio meter, status (`Listening`, `Processing`, `Error`), active provider & language tags, transcript preview, Stop, Retry, Dismiss.
- **On-Screen Keyboard (Avro Mouse)**: `বাংলা / EN` toggle, layout dropdown, close, 10 Bangla Kar quick buttons, 13 Fala & symbol quick buttons, 47-key layout-aware matrix, `Shift`, `AltGr`, `Tab`, `Space`, `Backspace`, `Enter` (all password-field guarded).

---

## 4. All 13 Built-In Themes

| # | ID | Display Name | Category |
|---|---|---|---|
| 1 | `liquid-glass` | ARUN Sunrise Glass *(default)* | Glass & Modern |
| 2 | `windows-fluent` | Windows Fluent / Mica | OS Native |
| 3 | `glassmorphism` | Glassmorphism | Glass & Modern |
| 4 | `material-expressive` | Material 3 Expressive | Editorial & Expressive |
| 5 | `minimalist-swiss` | Minimalist / Swiss | Editorial & Expressive |
| 6 | `aurora-gradient` | Aurora / Gradient | Glass & Modern |
| 7 | `neumorphism` | Neumorphism | Editorial & Expressive |
| 8 | `cyberpunk` | Cyberpunk | Retro & Avant-Garde |
| 9 | `macos-inspired` | macOS-inspired | OS Native |
| 10 | `windows-11-light` | Windows 11 Light | OS Native |
| 11 | `windows-11-dark` | Windows 11 Dark | OS Native |
| 12 | `brutalist` | Brutalist | Retro & Avant-Garde |
| 13 | `retro-pixel` | Retro Pixel | Retro & Avant-Garde |

---

## 5. System Services, Privacy & Packaging

- **System Tray**: Live `● বাংলা Active` / `● English Active` indicator, tooltip, Toggle language, Floating Top Bar, On-Screen Keyboard, Voice Typing, Settings Studio, Exit.
- **Windows Integration**: Dedicated `arun-win32-hook` thread (`WH_KEYBOARD_LL`, `WH_MOUSE_LL`, `SetWinEventHook`), lock-free `HookFilterState`, batched atomic `SendInput` (`ARUN_INJECTED_TAG`), password-field & `excluded_apps` privacy suppression, corrupt-file `.corrupt.*` quarantine recovery, `HKCU\...\Run\ARUN` autostart, `--version`/`--autostart`/`--portable` (`arun.portable`), NSIS per-user installer + uninstaller (`hooks.nsh`), and Portable ZIP.
