# অরুণ : ARUN — Troubleshooting Guide

Solutions for common Windows permission, caret tracking, voice recognition, Bangla font encoding, configuration recovery, and installation issues.

---

## Table of Contents

1. [Typing in Administrator / Elevated Apps (Windows UIPI)](#1-typing-in-administrator--elevated-apps-windows-uipi)
2. [Caret Tracking Fallback in Browsers, Electron, and Office](#2-caret-tracking-fallback-in-browsers-electron-and-office)
3. [Voice Typing: Offline Models & WebView2 Web Speech Behavior](#3-voice-typing-offline-models--webview2-web-speech-behavior)
4. [Unicode vs. Bijoy 2000 Font Encoding](#4-unicode-vs-bijoy-2000-font-encoding)
5. [Resetting or Recovering Quarantined Corrupt Settings & Learning DB](#5-resetting-or-recovering-quarantined-corrupt-settings--learning-db)
6. [Portable Mode (`arun.portable`) & Data Locations](#6-portable-mode-arunportable--data-locations)
7. [Windows SmartScreen / Windows Defender Notes](#7-windows-smartscreen--windows-defender-notes)
8. [Clean Uninstallation](#8-clean-uninstallation)

---

## 1. Typing in Administrator / Elevated Apps (Windows UIPI)

### Symptom
Keystrokes pass through as English (or Bangla characters do not appear) when typing inside an elevated/Administrator window such as **Administrator Command Prompt**, **Administrator PowerShell**, **Task Manager**, **Registry Editor**, or an elevated IDE/installer. ARUN displays an **`Elevated app`** badge in the Candidate Popup and an alert banner on the **Dashboard**.

### Cause
Windows **User Interface Privilege Isolation (UIPI)** blocks standard-privilege desktop applications from injecting simulated input (`SendInput`) or opening process handles (`ERROR_ACCESS_DENIED`) for higher-privilege (Administrator) windows.

### Solution
- **Recommended**: Run your editor, browser, or terminal at standard user privilege so ARUN can inject Bangla normally without elevated permissions.
- **If you must type in an elevated app**: Exit ARUN from the system tray (**Exit**), right-click **ARUN** and choose **Run as administrator** so both processes share the same integrity level. (Remember to restart ARUN normally afterward if you don't need elevation.)

---

## 2. Caret Tracking Fallback in Browsers, Electron, and Office

### Symptom
The Candidate Popup displays a **`Caret fallback`** badge and appears near the bottom-left edge of the application window instead of right under your text cursor.

### Cause
ARUN resolves the physical caret position using a 3-tier Windows strategy:
1. **UI Automation** (`IUIAutomationTextPattern2::GetCaretRange` / `IUIAutomationTextPattern::GetSelection`)
2. **MSAA** (`AccessibleObjectFromWindow(OBJID_CARET)` → `IAccessible::accLocation`)
3. **Win32 `GetGUIThreadInfo`** (`rcCaret` + `ClientToScreen`)

Certain custom-rendered Electron apps, canvas-based editors, remote desktop/VM windows, or specific browser/Office views do not expose an active caret rectangle through any of those three Windows APIs. When no caret is reported, ARUN safely places the Candidate Popup at a DPI-aware fallback position inside the target window's work area (`left + 24, bottom - 48`).

### Solution
- **Verify accessibility isn't disabled**: In Chromium/Electron apps, avoid launch flags like `--disable-renderer-accessibility`.
- **Switch to Live Inline mode (optional)**: If you prefer typing without a floating candidate popup in apps that don't report caret coordinates, open **Settings Studio → Phonetic Typing** and turn off **Show Candidate Preview Window**.

---

## 3. Voice Typing: Offline Models & WebView2 Web Speech Behavior

### A. `web-speech` (Browser Web Speech API) Errors
- **`network` or `service-not-allowed` error**: `web-speech` relies on the WebView2 `SpeechRecognition` API, which requires internet access and depends on OS/browser cloud speech service availability in your region. On some Windows WebView2 configurations, `SpeechRecognition` returns a `network` error even when online.
  - **Fix**: Switch **Voice Typing → Speech-to-Text Provider** to an offline provider (**Local Whisper** or **Sherpa-ONNX**) or **Cloud Whisper (BYOK)**.
- **`not-allowed` error**: Microphone access is blocked.
  - **Fix**: Open **Windows Settings → Privacy & security → Microphone**, enable **Microphone access** and **Let desktop apps access your microphone**, then click **Retry** on the Voice Pill.
- **`no-speech` / `audio-capture` error**: Check that your microphone is connected and selected in **Settings Studio → Voice Typing → Microphone**.

### B. `local-whisper` (Offline `whisper.cpp`) Missing Model or Binary
ARUN searches **`%LOCALAPPDATA%\arun\models\whisper\`** (and `...\whisper\bin\` for the executable). Both of the following are required:
1. Executable: `whisper-cli.exe` (or `main.exe`)
2. Model file: a `ggml-*.bin` model file (e.g., `ggml-base.bin` or `ggml-small.bin`)

If either file is missing, **Settings Studio → Voice Typing** reports which file is missing under the **Local Whisper** provider card.

### C. `sherpa-onnx` (Offline Sherpa-ONNX) Missing Model or Binary
ARUN searches **`%LOCALAPPDATA%\arun\models\sherpa-onnx\`** (and `...\sherpa-onnx\bin\` for the executable). You need:
1. Executable: `sherpa-onnx-offline.exe`
2. Model bundle (either directly inside `sherpa-onnx\` or inside a direct subfolder such as `sherpa-onnx\my-model\`):
   - `tokens.txt` **plus**
   - Whisper ONNX (`*encoder*.onnx` + `*decoder*.onnx`), Transducer ONNX (`*encoder*.onnx` + `*decoder*.onnx` + `*joiner*.onnx`), or a single NeMo CTC / Paraformer `.onnx` model file.

### D. `cloud-whisper` (BYOK OpenAI-Compatible API)
- Remote endpoints **must** use **`https://`** (plain `http://` is permitted only for local loopback servers: `http://localhost`, `http://127.0.0.1`, or `http://[::1]`).
- Your API key is held **strictly in RAM** and is never saved to `config.json` or logs. You must re-enter it after restarting ARUN (unless using a local loopback server without auth).

### E. Voice Injection Blocked in Password Fields
For privacy, ARUN intentionally refuses to inject recognized voice text when focus is inside a password field (`ES_PASSWORD` or UIA `IsPassword`). Focus a normal text field and try again.

---

## 4. Unicode vs. Bijoy 2000 Font Encoding

### Symptom
Typed Bangla appears as garbled Latin characters (such as `Avwg evsjvq...`) or boxes/broken vowel signs.

### Cause & Fix
- **For modern Windows apps, browsers, Word/Office, emails, and Unicode fonts** (*Kalpurush*, *Noto Sans Bengali*, *Nirmala UI*, *SolaimanLipi*):
  - Make sure ARUN is in **Unicode** mode. Press **`Shift+F12`** to toggle between `Unicode` and `Bijoy ANSI`.
- **For legacy DTP applications using Bijoy ANSI fonts** (such as *SutonnyMJ*):
  - Press **`Shift+F12`** to switch live output to **Bijoy ANSI**.
  - When using a Fixed Layout in Bijoy ANSI mode, check **Full Old-Style Typing** and **Old-Style Reph** under **Settings Studio → Keyboard Layouts** if your workflow expects pre-base kar buffering.
- **Converting existing text**:
  - Open **Settings Studio → Tools → Unicode ↔ Bijoy 2000 Converter**, paste your text, click **Swap** to choose `Unicode → Bijoy ANSI` or `Bijoy ANSI → Unicode`, and click **Convert Now**.

---

## 5. Resetting or Recovering Quarantined Corrupt Settings & Learning DB

### Automatic Quarantine on Startup
If `config.json`, `personal_dict.txt`, or `learning.db` (including its `-wal` / `-shm` SQLite sidecar files) becomes corrupted or fails validation, ARUN will **not** crash or silently overwrite your file. At startup, ARUN automatically:
1. Renames the broken file to `<filename>.corrupt.<epoch_seconds>` (for example, `config.json.corrupt.1766260583`) in the same folder.
2. Falls back cleanly to defaults / a fresh database so you can keep typing.

### Default Storage Paths on Windows
You can always inspect your exact live paths in **Settings Studio → About ARUN → Diagnostics & Local Storage Paths**:

- **Config file**: `%APPDATA%\app.arun.keyboard\config.json`
- **Custom `.avrolayout` files**: `%APPDATA%\app.arun.keyboard\layouts\`
- **Custom AutoCorrect entries**: `%APPDATA%\app.arun.keyboard\autocorrect_custom.dct`
- **Learning SQLite database**: `%APPDATA%\app.arun.keyboard\learning.db`
- **Personal Bangla dictionary**: `%APPDATA%\app.arun.keyboard\personal_dict.txt`
- **Offline voice models**: `%LOCALAPPDATA%\arun\models\`

### Resetting Manually or via UI
- **In the UI**:
  - **Next-Word Prediction → Clear Learned History**: wipes all learned unigrams, bigrams, and trigrams in `learning.db`.
  - **Shortcuts → Restore Defaults**: resets global hotkeys to `F12`, `Shift+F12`, `Ctrl+Shift+V`, `Ctrl+Shift+K`.
  - **Appearance Studio → Reset to Defaults**: restores default application configuration.
- **Manual file reset**:
  1. Right-click the ARUN tray icon and select **Exit**.
  2. Delete (or back up) `%APPDATA%\app.arun.keyboard\config.json` and/or `learning.db`.
  3. Relaunch ARUN; clean default files will be created automatically.

---

## 6. Portable Mode (`arun.portable`) & Data Locations

- **Running the Portable ZIP**: Extract the entire portable ZIP archive (keeping `arun-desktop.exe` next to its `assets/` directory and the `arun.portable` marker file) and run `arun-desktop.exe`. No NSIS installer or Windows **Installed apps** entry is created.
- **Portable Storage Behavior**: When `arun.portable` exists next to `arun-desktop.exe` (or when launched with `--portable`), ARUN stores its configuration (`config.json`, custom layouts, custom AutoCorrect) in `.\data\config\` and its learning database (`learning.db`) and `personal_dict.txt` in `.\data\` alongside the executable instead of `%APPDATA%\app.arun.keyboard\`.
- **Standard Installed Storage**: Without `arun.portable` or `--portable`, ARUN stores user configuration and data in `%APPDATA%\app.arun.keyboard\` (and optional offline voice models in `%LOCALAPPDATA%\arun\models\`).
- **Command-Line Flags**:
  - `arun-desktop.exe --version` (or `-V`): prints `অরুণ : ARUN <version>` and exits.
  - `arun-desktop.exe --portable`: forces portable `.\data\` storage for that session.
  - `arun-desktop.exe --autostart`: starts silently in the Windows system tray (used automatically when **Start ARUN with Windows** is enabled).
- **Verifying Active Paths**: Always check **Settings Studio → About ARUN → Diagnostics & Local Storage Paths** to see the exact file paths in use on your machine before backing up or removing user data on a shared PC.

---

## 7. Windows SmartScreen / Windows Defender Notes

- **Windows SmartScreen ("Windows protected your PC")**: Unsigned open-source Windows executables may trigger a SmartScreen warning on initial download until reputation builds.
  - Verify the download came from the official release channel (or build directly from source following [README.md](../README.md#building-from-source)).
  - Click **More info** → **Run anyway** if you trust the binary.
- **Antivirus / Windows Defender Hook Warnings**: ARUN uses standard user-mode Windows hooks (`WH_KEYBOARD_LL`, `WH_MOUSE_LL`) and `SendInput` to transliterate Bangla across apps—never kernel drivers, never network exfiltration, and never keystroke logging. If a third-party security suite flags hook activity, add an exclusion for the ARUN install folder or run a local source build.

---

## 8. Clean Uninstallation

1. **Exit ARUN first**: Right-click the ARUN icon in the Windows system tray and click **Exit** so the background process and keyboard hooks shut down cleanly.
2. **Uninstall the application** (for NSIS installs):
   - Open **Windows Settings → Apps → Installed apps**, find **ARUN**, and click **Uninstall** (or run the uninstaller in your install directory).
   - The uninstaller automatically removes the `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` `"ARUN"` startup registry value if **Start ARUN with Windows** was enabled.
   - *(For Portable ZIP users: simply delete the extracted portable folder after exiting ARUN.)*
3. **Optionally remove local user data & models**:
   - Delete `%APPDATA%\app.arun.keyboard\` to remove `config.json`, `learning.db`, `personal_dict.txt`, custom `.avrolayout` files, and custom AutoCorrect entries.
   - Delete `%LOCALAPPDATA%\arun\models\` to remove downloaded Whisper or Sherpa-ONNX voice models.
