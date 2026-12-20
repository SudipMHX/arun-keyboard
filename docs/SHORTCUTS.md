# অরুণ : ARUN — Keyboard Shortcuts & Controls

Complete reference for global hotkeys, candidate & next-word prediction navigation, voice typing shortcuts and spoken Bangla commands, the On-Screen Keyboard (Avro Mouse), the Floating Top Bar, and System Tray quick actions.

---

## 1. Global Hotkeys

These shortcuts work system-wide across Windows applications whenever ARUN is running.

| Action | Default Binding | Behavior |
| --- | --- | --- |
| **Toggle `বাংলা` / `English`** | `F12` | Switches active typing language between Bangla and English. Commits any in-progress composition first. |
| **Toggle `Unicode` / `Bijoy ANSI`** | `Shift+F12` | Switches live output encoding between modern Unicode Bangla and legacy Bijoy 2000 ANSI. Commits any active composition first. |
| **Voice Typing** | `Ctrl+Shift+V` | Activates or stops the Voice Pill overlay (requires **Enable Voice Typing** in Settings Studio). Supports **Push-to-Talk** (hold to speak, release to transcribe) or **Toggle** mode. |
| **On-Screen Keyboard (Avro Mouse)** | `Ctrl+Shift+K` | Shows or hides the non-activating visual Bangla On-Screen Keyboard overlay. |

### Customizing Global Hotkeys

Open **Settings Studio → Shortcuts** to rebind any of the four global actions:

- **Supported modifiers**: `Ctrl` (`Control`), `Shift`, `Alt` (`Menu`), `Win` (`Super` / `Meta`).
- **Supported primary keys**: `A–Z`, `0–9`, `F1–F24`, `Space`, `Tab`, `Enter`, `Esc`, `Backspace`, `Insert`, `Delete`, `Home`, `End`, `PageUp`, `PageDown`, `Up`, `Down`, `Left`, `Right`, `CapsLock`, `ScrollLock`, `Pause`, `PrintScreen`, and punctuation keys (`` ` ``, `;`, `=`, `,`, `-`, `.`, `/`, `[`, `\`, `]`, `'`).
- **Validation**: ARUN validates every binding against Win32 hotkey rules and prevents duplicate shortcuts across actions before saving. Click **Restore Defaults** to revert to `F12`, `Shift+F12`, `Ctrl+Shift+V`, and `Ctrl+Shift+K`.

---

## 2. Candidate Popup Navigation (Phonetic Composition Mode)

When typing in **Avro Phonetic** mode with **Show Candidate Preview Window** enabled (**Classic Preview**), the floating Candidate Popup appears near your caret with ranked Bangla candidates (numbered `1`–`8`) and any matching AutoCorrect/dictionary badges.

| Key / Action | Behavior |
| --- | --- |
| `Down` | Highlight the next phonetic candidate (wraps to top) and live-preview it in your target app. |
| `Up` | Highlight the previous phonetic candidate (wraps to bottom) and live-preview it. |
| `Tab` | Cycle forward through phonetic candidates (when **Tab Candidate Browsing** is enabled). |
| `Shift+Tab` | Cycle backward through phonetic candidates (when **Tab Candidate Browsing** is enabled). |
| `Space` / `Enter` | Commit the highlighted Bangla word, send `Space` / `Enter` to the target app, and show next-word predictions (if enabled). |
| `Esc` | Cancel/dismiss the active phonetic composition and close the popup without committing. |
| `Backspace` | Remove the last typed Romanized character from the composition buffer (updates candidates live; once the buffer is empty, passes `Backspace` to the app). |
| `Left` / `Right` / `Home` / `End` / `Delete` | Commit the active composition and forward the navigation/delete key to the target app. |
| **Click a candidate row** | Selects that candidate in-place without stealing focus from your app. |
| **Click outside ARUN overlays** | Commits the current composition and closes the popup. |

> **Tip:** In **Live Inline** mode (**Show Candidate Preview Window** turned off), ARUN still transliterates and inserts the top candidate inline as you type, without displaying the floating popup.

---

## 3. Next-Word Prediction Navigation

After you commit a Bangla word with `Space` or `Enter` (when **Next-Word Prediction** is enabled), ARUN displays up to **5** predicted next words (`Next word` pill with context indicator `word →`).

| Key / Action | Behavior |
| --- | --- |
| `1` – `5` (unmodified) | Immediately accept and insert prediction #1 through #5 (with a trailing space) and chain predictions for the next word. |
| `Down` / `Right` | Move selection forward to the next prediction (wraps around). |
| `Up` / `Left` | Move selection backward to the previous prediction (wraps around). |
| `Shift+Tab` | Move selection backward to the previous prediction (wraps around). |
| `Tab` or `Enter` | Accept and insert the currently highlighted prediction (with a trailing space) and chain next-word predictions. |
| `Esc` | Dismiss the prediction popup without inserting anything. |
| `Space` / `Backspace` | Dismiss the prediction popup and pass `Space` or `Backspace` to the target app. |
| **Type any letter** | Dismisses the prediction popup and begins composing your next word. |
| **Click a prediction row** | Accepts and inserts that prediction without stealing window focus. |

---

## 4. Voice Typing Shortcuts & Spoken Bangla Commands

### Capture Modes (`Ctrl+Shift+V`)

- **Push-to-Talk (default)**: Hold `Ctrl+Shift+V` while speaking. Release the keys to stop recording and flush/transcribe the utterance.
- **Toggle Mode**: Disable **Push-to-Talk** in **Settings Studio → Voice Typing**. Press `Ctrl+Shift+V` once to start listening; press `Ctrl+Shift+V` again (or click **Stop** on the Voice Pill) to stop and flush.
- **Voice Pill Controls**: When an error occurs (for example, a Web Speech network error), click **Retry** on the floating Voice Pill to start again, or **Dismiss (`X`)** to hide the banner.

### Spoken Bangla Punctuation Commands

When **Spoken Punctuation** is enabled in **Settings Studio → Voice Typing**, ARUN automatically converts these spoken Bangla command phrases into punctuation or line breaks without adding an unwanted space before punctuation marks:

| Speak | Output Symbol | Description |
| --- | --- | --- |
| `দাঁড়ি` (or `দাঁড়ি`) | `।` | Bangla Dari (sentence terminator) |
| `কমা` | `,` | Comma |
| `প্রশ্নবোধক` | `?` | Question mark |
| `নতুন লাইন` | New line (`\n`) | Inserts a line break |

---

## 5. On-Screen Keyboard (Avro Mouse) & Floating Top Bar

### On-Screen Keyboard (`Ctrl+Shift+K`)

The **অরুণ Avro Mouse** On-Screen Keyboard is non-activating (`WS_EX_NOACTIVATE`), so clicking keys types directly into whatever editor or browser currently has focus.

- **Header Controls**:
  - **`বাংলা / EN · BN/EN`**: Toggle typing language.
  - **Layout Switcher**: Switch between `Avro Phonetic`, the 5 built-in fixed layouts (`Probhat`, `National (Jatiya)`, `Munir Optima (uni)`, `Bornona`, `Avro Easy`), and any imported `.avrolayout` files.
  - **Close (`X`)**: Hide the On-Screen Keyboard.
- **কার (Kar) & ফলা (Fala) Quick-Bar**:
  - **কার**: One-click buttons for `া`, `ি`, `ী`, `ু`, `ূ`, `ৃ`, `ে`, `ৈ`, `ো`, `ৌ`.
  - **ফলা & Marks**: One-click buttons for `্য`, `্র`, `্ব`, `্ম`, `্ল`, `র্` (রেফ), `্` (হসন্ত), `ং`, `ঃ`, `ঁ`, `ৎ`, `৳`, and `।`.
- **Keyboard Matrix & Action Row**:
  - Click any key in the 47-key QWERTY matrix to inject the active layout's character.
  - Bottom action row includes **`Shift`** toggle, **`AltGr`** toggle, **`Tab`**, **`Space`**, **`Backspace`**, and **`Enter`**.

### Floating Top Bar

Enable or dock the **Floating Top Bar** from **Settings Studio → General** or the System Tray menu:

- **Drag Handle (`⋮⋮`)**: Drag the bar anywhere on screen (clamped cleanly to your monitor work area).
- **`বাংলা / EN`**: Toggle active typing language.
- **Layout Button**: Open the inline layout switcher strip.
- **Mic Button**: Start or stop Voice Typing.
- **Keyboard Button**: Show or hide the On-Screen Keyboard.
- **Anchor (Dock) Button**: Snap the bar to **Top Left**, **Top Center**, **Top Right**, or **Bottom Center**.
- **Gear Button**: Open/focus **Settings Studio**.
- **Minimize Button**: Hide the Floating Top Bar.

---

## 6. System Tray Quick Actions

- **Left-click or Double-click** the ARUN tray icon: Show and focus **Settings Studio**.
- **Right-click** the ARUN tray icon to open the context menu:
  - `● বাংলা Active` / `● English Active` — Live status indicator (non-clickable)
  - **Toggle `বাংলা` / `EN`** — Switch typing language
  - **Floating Top Bar** — Show or hide the Floating Top Bar
  - **On-Screen Keyboard (`Ctrl+Shift+K`)** — Toggle Avro Mouse OSK
  - **Voice Typing (`Ctrl+Shift+V`)** — Enable/toggle Voice Typing
  - **Settings Studio** — Open the main Settings Studio window
  - **Exit** — Unhook Windows keyboard/mouse hooks cleanly and quit ARUN
