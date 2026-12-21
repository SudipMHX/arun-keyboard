# অরুণ : ARUN — Incremental GPUI Migration Plan

**Date:** 2026-12-21  
**Branch:** `feature/gpui-migration`

---

## 1. Guiding Principles

1. **Zero Big-Bang Rewrite**: Extract `crates/arun-runtime` first while keeping the workspace green at every commit.
2. **GPUI Feasibility Gate First**: Prove Windows 10/11 rendering, Bangla DirectWrite shaping, non-activating `WS_EX_NOACTIVATE` overlays, Direct3D 11 / WARP fallback, and low RAM/CPU in a runnable GPUI POC before porting all 11 screens.
3. **Low-End Hardware First**: Target 2–4 GB RAM / dual-core Windows 10/11 machines — zero idle timers, zero continuous background shaders/animations, drop/skip unnecessary heavy component dependencies, and keep background tray RAM well below the ~166 MiB Tauri+WebView2 baseline.
4. **Git Discipline**: Commit cleanly on `feature/gpui-migration` after each verified phase.

---

## 2. Phased Migration Roadmap

### Phase 1 — Audit & Architecture *(Current — Complete)*
- Produce `docs/GPUI_MIGRATION_AUDIT.md`, `docs/EXISTING_FEATURE_INVENTORY.md`, `docs/ARCHITECTURE_BEFORE_AFTER.md`, and `docs/GPUI_MIGRATION_PLAN.md`.
- Commit: `docs: add GPUI migration audit and architecture plan`.

### Phase 2 — GPUI Feasibility Gate & POC (`apps/arun-gpui` minimal spike)
Verify all hard Windows/Bangla requirements in a real runnable `apps/arun-gpui` binary before committing to full UI porting:
- **Build & API Check**: Compile `gpui = "0.3.0"` + `gpui_platform = "0.3.0"` (and evaluate `gpui-component` footprint vs lean custom GPUI primitives).
- **DirectWrite Bangla Shaping**: Render conjuncts, pre-base kars, and nuktas (`আমি বাংলায় গান গাই`, `ক্ষ`, `জ্ঞ`, `ন্তু`, `ড়`) via `Nirmala UI` / `Kalpurush` / `Noto Sans Bengali`.
- **Non-Activating Overlay Gate**: Open a frameless transparent GPUI window, extract `HWND` via `raw-window-handle`, apply `configure_non_activating_overlay(hwnd)`, show/hide/move it while Notepad/VS Code holds focus, and verify clicking a GPUI button inside the overlay fires the Rust click handler **without stealing foreground focus** (`GetForegroundWindow()` stays on Notepad).
- **DPI, Accessibility & Low-End GPU Check**: Test DPI scaling, `WindowVisibility` / close-to-hide behavior, and measure startup time + idle RAM/CPU (plus test software/WARP adapter compatibility notes).
- **Decision Gate**: Document results in `docs/GPUI_FEASIBILITY_REPORT.md` (or update audit) before Phase 3.

### Phase 3 — Decouple `crates/arun-runtime` + GPUI Application Shell & Navigation
- Extract pure-Rust `crates/arun-runtime` (`paths.rs`, `events.rs`, `state.rs`, `ime_worker.rs`, `voice_runtime.rs`, `services.rs`, `autostart.rs`, `cli.rs`) with `RuntimeEvent` + `OverlayAction` channels (zero `tauri` imports).
- Update `tests/Cargo.toml` and `benchmarks/Cargo.toml` to depend on `arun-runtime`, keeping all existing 300+ backend tests green.
- Build `apps/arun-gpui` main shell: `Application` lifecycle, single-instance Win32 mutex, `StudioHeader`, 11-item `SidebarNav`, lazy screen router, and close-to-tray behavior.

### Phase 4 — Shared GPUI Design System & Reusable Components
- Build clean, lightweight, keyboard-accessible GPUI primitives in `apps/arun-gpui/src/ui/components/`:
  - `Button`, `Switch`, `SegmentedControl` / `RadioGroup`, `Slider` (drag + step), `TextInput` (including masked password mode for API keys and Bangla/ASCII input), `Select` / `Dropdown`, `Badge`, `Card`, `ScrollList`, `ConfirmDialog` (optional safety confirmation for destructive resets), and `Keycap` matrix.
- Ensure every component respects reduced motion, low-performance mode, and zero idle redraws.

### Phase 5 — Migrate All Screens & Floating Overlays
- **Floating Overlays (`ui/windows/`)**:
  - `CandidatePopup` (Composition + Prediction modes, AutoCorrect/Elevated/Caret-fallback badges, keyboard & mouse selection)
  - `FloatingTopBar` (drag, dock presets, language toggle, inline layout switcher, voice/OSK/settings/hide triggers)
  - `VoicePill` (5-bar live audio meter, interim/final transcript, Stop/Retry/Dismiss)
  - `OnScreenKeyboard` (Avro Mouse 47-key layout-aware matrix, Shift/AltGr, Kar & Fala quick-bar)
- **Settings Studio Screens (`ui/screens/`)** — migrate all 11 tabs 1:1:
  - `Dashboard`, `General`, `Phonetic Typing`, `Keyboard Layouts` (+ native file picker for `.avrolayout`), `Next-Word Prediction`, `Voice Typing` (native providers + graceful `"web-speech"` migration/notice), `Appearance Studio`, `Shortcuts`, `Dictionary`, `Tools` (Unicode↔Bijoy + Spell Checker), `About ARUN`.

### Phase 6 — Windows Integration, System Tray & Focus Polish
- Integrate `tray-icon` + `muda` menu (`● বাংলা Active` / `● English Active`, Toggle, TopBar, OSK, Voice, Settings Studio, Exit) bridged event-driven into GPUI.
- Complete single-instance focus restoration, `--autostart` silent boot, `--portable` (`arun.portable`) path parity, native clipboard & Win32 file open/save dialogs, and async `OverlayCommand` dispatch preventing `SetWindowPos` deadlocks with `ime_worker`.

### Phase 7 — 13-Theme Engine & Visual Polish
- Port all 13 design languages from `themes/registry.ts` + `themes.css` into `apps/arun-gpui/src/ui/themes/` with `resolve_window_appearance(config, WindowKind)` per-window overrides.
- Support Light/Dark/System detection (`WM_SETTINGCHANGE` / Win32 dark-mode query), accent colors, safe custom background canvases, corner radius, shadow/transparency controls, optional Windows 11 Mica/Acrylic (`DwmSetWindowAttribute` with Win10 fallback), Bangla font selection, Low Performance / No Transparency / Reduced Motion modes, and JSON preset Export/Import.

### Phase 8 — Low-End Performance Optimization & Measurement
- Eliminate idle repaints (verify `0.00%` idle CPU), minimize overlay surface VRAM when hidden, avoid per-frame allocations, and lazy-instantiate non-visible Studio screens.
- Run `benchmarks/` (`IME single-keystroke < 5 ms`, `NextWordPredictor < 2 MiB`) and measure live startup time + RAM working set/private bytes for `arun-gpui` vs the Tauri+WebView2 baseline (`~166 MiB`).

### Phase 9 — Retire Tauri/React, Regression Testing & Release Packaging
- Remove `apps/arun-desktop` (Tauri/React/Node), update workspace `Cargo.toml`, `.github/workflows/ci.yml`, and `scripts/build-release.ps1` (direct `cargo build --release` + `makensis.exe` with `nsis/hooks.nsh` + Portable ZIP + `SHA256SUMS.txt`).
- Add GPUI regression tests, verify NSIS clean install/upgrade/uninstall & Portable ZIP, update `README.md`, `SHORTCUTS.md`, `TROUBLESHOOTING.md`, `TEST_REPORT.md`, `SECURITY_REPORT.md`, and `BENCHMARK_REPORT.md`.
