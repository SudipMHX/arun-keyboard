# অরুণ : ARUN — Next-Generation Bangla Keyboard

**Bangla Typing, Reimagined.**

অরুণ : ARUN is a lightweight, privacy-first Bangla Keyboard and Input Suite for **Windows 10 and Windows 11**, built purely with **Rust**, **GPUI** (`gpui 0.3.0`, Direct3D 11 / DirectWrite), and native Windows APIs (`WH_KEYBOARD_LL`, `WH_MOUSE_LL`, `SetWinEventHook`, `SendInput`, and UIA/MSAA caret tracking) — with zero browser or WebView runtime overhead.

---

## Key Features

- **Avro-Compatible Phonetic Engine (`avrophonetic`)**
  - Real-time English-to-Bangla transliteration with 3 ranking modes (`Char + Dictionary`, `Dictionary Focus`, and `Only Phonetic`).
  - Built-in **AutoCorrect** (`autodict.dct` + custom user rules), **Personal Bangla Dictionary**, candidate selection memory, Jo + Nukta (`য়`) toggle, Pipe-to-Dari (`|` → `।`), and Smart Typographic Quotes.
  - Supports **Classic Preview** (floating candidate popup near your text caret) and **Live Inline** composition, plus a live Phonetic Tester in Settings Studio.
- **5 Built-In Fixed Layouts + Custom `.avrolayout` Import**
  - Includes **Probhat**, **National (Jatiya)**, **Munir Optima (uni)**, **Bornona**, and **Avro Easy**.
  - Import custom Avro v5 `.avrolayout` XML files (hardened against XXE/`<!DOCTYPE>` and path traversal) with interactive 4-layer keymap previews (`Normal`, `Shift`, `AltGr`, `Shift + AltGr`).
  - Configurable **Full Old-Style Typing**, **Old-Style Reph**, **Automatic Vowel Formatting**, **Fix Chandrabindu Position**, and **Bangla Digits on Numpad**.
- **Next-Word Prediction (100% Offline)**
  - Local unigram, bigram, and trigram prediction engine backed by SQLite (`learning.db`), offering up to 5 next-word suggestions after committing a word.
  - Full user control: view live learned word/N-gram counts and memory footprint, **Pause Learning**, **Clear Learned History**, or exclude sensitive apps (`keepassxc.exe`, `1password.exe`, `bitwarden.exe`, etc.).
- **Voice Typing (Native STT Providers)**
  - **Local Whisper** (`local-whisper`, default): 100% offline transcription via `whisper.cpp` (`whisper-cli.exe` + `ggml-*.bin`).
  - **Sherpa-ONNX** (`sherpa-onnx`): 100% offline transcription via `sherpa-onnx-offline.exe` + ONNX model bundles.
  - **Cloud Whisper API (BYOK)** (`cloud-whisper`): Bring-your-own OpenAI-compatible `/audio/transcriptions` endpoint over HTTPS (or local loopback HTTP); API keys stay strictly in RAM and are never written to disk.
  - *(Legacy `web-speech` configs from pre-GPUI releases remain valid on load and prompt inside Voice Settings to switch to a native provider, since WebView2 has been retired.)*
  - Supports **Push-to-Talk** or **Toggle** capture, `bn-BD` / `en-US` languages, Voice Activity Detection (VAD) silence & max-utterance timeouts, and spoken Bangla punctuation commands (`দাঁড়ি`, `কমা`, `প্রশ্নবোধক`, `নতুন লাইন`).
- **Unicode ↔ Bijoy 2000**
  - Toggle live output encoding anywhere between **Unicode** and **Bijoy ANSI** (`Shift+F12`).
  - Includes a bidirectional **Unicode ↔ Bijoy 2000 Converter** in **Settings Studio → Tools**.
- **Bangla Spell Checker**
  - Offline spell checking powered by the bundled Bangla word dictionary (`Database.db3`) and your Personal Dictionary, returning up to 10 ranked correction suggestions per misspelled word with one-click replacement and dictionary additions.
- **13-Theme Appearance Studio**
  - Choose from **13 built-in design languages**: *ARUN Sunrise Glass* (`liquid-glass`, default), *Windows Fluent / Mica*, *Glassmorphism*, *Material 3 Expressive*, *Minimalist / Swiss*, *Aurora / Gradient*, *Neumorphism*, *Cyberpunk*, *macOS-inspired*, *Windows 11 Light*, *Windows 11 Dark*, *Brutalist*, and *Retro Pixel*.
  - Customize `system`/`light`/`dark` color modes, accent colors, safe ambient backgrounds, window opacity, backdrop blur, corner radius, shadow/animation intensity, Bangla font families (*Kalpurush*, *Noto Sans Bengali*, *Hind Siliguri*, *Nirmala UI*, *SolaimanLipi*, *Nikosh*, *Siyam Rupali*), accessibility modes (*Low Performance*, *No Transparency*, *Reduced Motion*), per-window overrides, and JSON theme preset Export/Import.
- **Privacy-First Architecture**
  - Zero telemetry and zero keystroke or typed-text logging.
  - Automatic **password-field suppression** (`ES_PASSWORD` + UIA `CurrentIsPassword`) blocks local learning, predictions, candidate saving, On-Screen Keyboard injection, and Voice Typing injection inside password inputs.
  - Non-activating floating overlays (`Candidate Popup`, `Voice Pill`, `Floating Top Bar`, `On-Screen Keyboard`) never steal focus from your active application.

---

## Installation

### Option 1: Windows Installer (NSIS — Recommended)

1. Download the `ARUN` Windows `.exe` installer from the Releases page.
2. Run the installer (installs in per-user mode without requiring Administrator privileges).
3. Launch **অরুণ : ARUN** from the Start Menu. If Windows SmartScreen appears, see [Troubleshooting](docs/TROUBLESHOOTING.md#windows-smartscreen--windows-defender-notes).

### Option 2: Portable ZIP

1. Download and extract the portable `.zip` release archive to a folder of your choice, keeping `arun-desktop.exe` together with its bundled `assets/` directory and `arun.portable` marker file.
2. Run `arun-desktop.exe` directly — no installation or Start Menu registration is required, and settings/learning data stay in `.\data\` inside the extracted folder.
3. See [Troubleshooting](docs/TROUBLESHOOTING.md#6-portable-mode-arunportable--data-locations) for CLI flags (`--version`, `--portable`, `--autostart`) and data path details.

---

## Quick Start

1. **Start typing Bangla immediately**: When ARUN launches, `বাংলা` mode is active with **Avro Phonetic** selected. Type `ami banglay gan gai` in Notepad, a browser, or Word to see live Bangla composition (`আমি বাংলায় গান গাই`).
2. **Switch between Bangla and English**: Press **`F12`** (or click **`বাংলা / EN`** on the Floating Top Bar, Settings Studio header, or System Tray menu).
3. **Pick candidates & next-word predictions**:
   - While typing a word, press **`Up` / `Down`** or **`Tab`** to cycle phonetic candidates, and **`Space`** or **`Enter`** to commit.
   - After committing a word, press **`1`–`5`**, **`Tab`**, or **`Enter`** to accept a predicted next word.
4. **Switch keyboard layouts**: Open the layout picker in the **Floating Top Bar**, **Settings Studio → Keyboard Layouts**, or the **On-Screen Keyboard** (`Ctrl+Shift+K`).
5. **Try Voice Typing**: Enable Voice Typing in **Settings Studio → Voice Typing**, choose a provider (`Local Whisper`, `Sherpa-ONNX`, or `Cloud Whisper`), and press/hold **`Ctrl+Shift+V`**.
6. **Minimize to Tray**: Closing the Settings Studio window hides it quietly to the Windows system tray so ARUN keeps running in the background. Right-click the tray icon for quick actions or **Exit**.

---

## Keyboard Shortcuts Summary

| Action | Default Shortcut | Notes |
| --- | --- | --- |
| Toggle `বাংলা` / `English` | `F12` | Global hotkey; customizable |
| Toggle `Unicode` / `Bijoy ANSI` | `Shift+F12` | Global hotkey; customizable |
| Voice Typing (Push-to-Talk / Toggle) | `Ctrl+Shift+V` | Hold or tap depending on Voice settings |
| On-Screen Keyboard (Avro Mouse) | `Ctrl+Shift+K` | Global hotkey; customizable |
| Cycle Phonetic Candidates | `Up` / `Down` / `Tab` | While composing a word |
| Commit Candidate / Dismiss Popup | `Space` or `Enter` / `Esc` | While composing a word |
| Accept Next-Word Prediction | `1`–`5`, `Tab`, or `Enter` | When prediction strip is active |

For full keyboard, mouse, spoken voice command, and tray controls, see **[docs/SHORTCUTS.md](docs/SHORTCUTS.md)**.  
For elevated apps, caret fallback, offline voice setup, encoding issues, and recovery steps, see **[docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md)**.

---

## Building from Source

### Prerequisites (Windows)

- **Windows 10 / 11** (`x86_64-pc-windows-msvc`)
- **Rust toolchain** (stable; see `rust-toolchain.toml`) with `cargo`, `clippy`, and `rustfmt`
- **Visual Studio C++ Build Tools (MSVC)** and Windows 10/11 SDK
- **NSIS 3.x** (`makensis.exe`, optional — required only when building the Windows installer via `scripts/build-release.ps1`)

### Commands

```powershell
# 1. Verify formatting, compilation, and lints across the Rust + GPUI workspace
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings

# 2. Run all unit tests (workspace) + integration/security regression suites
cargo test --workspace
cargo test --manifest-path tests/Cargo.toml

# 3. Run release-mode IME / prediction / memory benchmarks
cargo run --manifest-path benchmarks/Cargo.toml --release

# 4. Run the native GPUI app or build release installer + Portable ZIP
cargo run -p arun-gpui --bin arun-desktop
powershell -ExecutionPolicy Bypass -File scripts/build-release.ps1
```

---

## Project Structure

```text
arun-app/
├── apps/
│   └── arun-gpui/             # Native Rust GPUI 0.3 desktop UI (Settings Studio, 13-theme engine, 4 floating overlays, tray)
├── assets/
│   ├── dictionaries/          # Bundled Bangla word DB (Database.db3) & AutoCorrect (autodict.dct)
│   ├── fonts/                 # Font assets
│   ├── icons/                 # Application icons (.ico, .png, .svg)
│   ├── layouts/               # Bundled .avrolayout XML presets (Probhat, National, Munir Optima, Bornona, Avro Easy)
│   └── models/                # Placeholder directory for offline voice models
├── benchmarks/                # Release performance & memory benchmark harness
├── crates/
│   ├── arun-core/             # Bangla Unicode utilities, text diffing, config schema, Unicode ↔ Bijoy 2000
│   ├── arun-phonetic/         # Avro-compatible phonetic transliteration, autocorrect, personal dictionary
│   ├── arun-layouts/          # Fixed keyboard layouts (.avrolayout XML parser, Modern & Old-style engines)
│   ├── arun-predict/          # Dictionary lookup, spell checker, N-gram + SQLite next-word prediction
│   ├── arun-hook/             # Non-blocking Win32 keyboard/mouse/event hooks, 3-tier caret resolver, SendInput
│   ├── arun-voice/            # Native audio capture (cpal), VAD, spoken punctuation, pluggable STT providers
│   └── arun-runtime/          # UI-agnostic orchestration, IME worker, voice runtime, services, CLI/autostart
├── docs/                      # User & architecture docs (SHORTCUTS.md, TROUBLESHOOTING.md, GPUI migration reports)
├── packaging/
│   └── nsis/                  # Standalone per-user NSIS installer & uninstall hooks
├── security/                  # Security & privacy verification checklists
└── tests/                     # Cross-crate integration and security regression test suites
```

---

## Licenses & Attribution

- **অরুণ : ARUN Source Code**: Licensed under the **Mozilla Public License 2.0 (MPL-2.0)**. See [LICENSE.txt](LICENSE.txt).
- **Bundled Bangla Dictionaries (`assets/dictionaries/`)**: Licensed under **MPL-2.0** (see [assets/dictionaries/LICENSE.txt](assets/dictionaries/LICENSE.txt)). Adapted from OmicronLab Avro Keyboard dictionary resources (`Database.db3`, `autodict.dct`).
- **Bundled Keyboard Layouts (`assets/layouts/`)**: Licensed under **MPL-2.0** (see [assets/layouts/LICENSE.txt](assets/layouts/LICENSE.txt)). Adapted from OmicronLab Avro Keyboard layouts:
  - *National (Jatiya)* — Bangladesh Computer Council (BCC)
  - *Probhat* — Shabab Mustafa
  - *Munir Optima (uni)* — Shabab Mustafa
  - *Bornona* — The Safeworks (Unicode redesign by OmicronLab)
  - *Avro Easy* — OmicronLab
- **Fonts**: Open Bangla typographic families (*Kalpurush*, *Noto Sans Bengali*, etc.) under **SIL Open Font License 1.0 / 1.1 (OFL)** where applicable.
- **Optional Third-Party Voice Backends** (user-provided): *whisper.cpp* (MIT), *Sherpa-ONNX* (Apache-2.0).
