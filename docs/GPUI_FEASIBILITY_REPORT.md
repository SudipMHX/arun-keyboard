# অরুণ : ARUN — GPUI Feasibility Gate Report (Phase 2)

**Date:** 2026-12-21  
**Branch:** `feature/gpui-migration`  
**POC Crate:** `apps/arun-gpui` (`gpui = "0.3.0"`, `gpui_platform = "0.3.0"`)  
**Verdict:** **APPROVED — All Critical Windows & Bangla Requirements Satisfied**

---

## 1. Crate, API, Licensing & Ecosystem Verification

| Criterion | Finding (Verified on Host & `crates.io`) | Status |
|---|---|---|
| **GPUI Windows Support** | `gpui 0.3.0` + `gpui_platform 0.3.0` (`gpui_platform_windows 0.3.0`) use Win32 + Direct3D 11 (`gpui_renderer_d3d11`, `D3D_FEATURE_LEVEL_10_1` + `WARP` fallback) + DirectComposition + DirectWrite + `accesskit_windows 0.34.0`. | **PASS** |
| **Windows 10 / 11 Compatibility** | Direct3D 11 (`FL 10_1+`) and DirectWrite are built into Windows 10 and Windows 11 without requiring WebView2, DX12-only hardware, or Vulkan ICDs. | **PASS** |
| **Licensing Compatibility** | `gpui`, `gpui_platform`, and `gpui-component` are `Apache-2.0`; `tray-icon` / `muda` are `MIT OR Apache-2.0`. All are compatible with ARUN's `MPL-2.0` license. | **PASS** |
| **`gpui-component` Evaluation** | `gpui-component 1.0.0` aligns with `gpui = 0.3.0` (`gpui-pre` feature), but pulls heavy editor dependencies (`ropey`, `markdown`, `notify`, `lsp-types`, `core-text` stubs). For 2–4 GB RAM / low-end PCs, building lightweight native ARUN widgets directly on `gpui 0.3.0` keeps binary size and memory minimal. | **DECIDED: Pure `gpui 0.3.0`** |

---

## 2. Measured Live POC Benchmarks (`target\release\arun-gpui.exe`)

| Metric | Phase 7 Tauri + WebView2 Baseline | Phase 2 GPUI POC (`arun-gpui.exe`) | Delta |
|---|---:|---:|---:|
| **Release Binary Size** | `12,045,312` bytes (`11.49 MiB`) | `9,765,888` bytes (`9.31 MiB`) | **-19.0%** |
| **Main Window Startup** | — | `150 ms` internal boot / `1021 ms` cold launch to HWND ready | **Fast** |
| **Idle RAM (Main Window Open)** | `43.37 MiB` host + `122.89 MiB` WebView2 = **`166.26 MiB` WS** (`62.27 MiB` Private) | **`66.32 MiB` WS** (`45.57 MiB` Private) | **-60.1% WS (~100 MiB saved)** |
| **Idle RAM (Background Overlay / Tray)** | `~166 MiB` (WebView2 resident) | **`34.52 MiB` WS** (`20.50 MiB` Private) | **-79.2% WS (~131 MiB saved)** |
| **Idle CPU** | `0.00%` | **`0.00%`** | **Zero idle wakeups** |

---

## 3. Hard Technical Gates Verified Live

1. **DirectWrite Bangla Complex Script Shaping**:
   - Visually verified in `arun-gpui.exe` rendering `"আমি বাংলায় গান গাই · ক্ষ · জ্ঞ · ন্তু · ড় · র‌্যাংকিং"` and candidate rows `"1. আমি"`, `"2. আমাকে"`, `"3. আমাদের"`. All conjuncts, nuktas, and pre-base kars shaped crisply with Windows DirectWrite font fallback.
2. **Non-Activating Overlay (`WS_EX_NOACTIVATE`) & Focus Preservation**:
   - Extracted Win32 `HWND` via `raw_window_handle::HasWindowHandle` and applied `arun_hook::window::configure_non_activating_overlay(hwnd)`.
   - Verified with `notepad.exe` holding foreground focus (`HWND=1182484`):
     - `ExStyle = 0x08200188` (`WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST`)
     - `FgBefore == FgAfterShow == FgAfterClick == 1182484` (`FocusPreserved=True`)
     - Clicking row 3 (`3. আমাদের`) inside the GPUI overlay updated GPUI state and rendered the highlight **without stealing foreground focus**.
3. **Frameless Transparent Window Sizing Discovery & Resolution**:
   - Observed in initial POC run that `gpui_platform_windows` creates `show: false` windows at `CW_USEDEFAULT` (`1152×592`) and defers `WindowBounds` placement until GPUI's own `show`. Calling `position_overlay_no_activate` with `SWP_NOSIZE` therefore kept `CW_USEDEFAULT` dimensions.
   - **Resolution**: Added `arun_hook::window::set_overlay_bounds_no_activate(hwnd, x, y, width, height, show)` and confirmed exact `Rect=96,96,436,266 (W=340, H=170)` sizing; in Phase 3/4 `WindowManager`, apply `window.resize(...)` + `set_overlay_bounds_no_activate` asynchronously after `Window::new` finishes so GPUI's internal `viewport_size` stays 1:1 synchronized with the Win32 client rect.
4. **Quit Mode & Close-to-Tray Readiness**:
   - Verified `cx.set_quit_mode(QuitMode::Explicit)` and `window.on_window_should_close(...)` exist in `gpui 0.3.0`, allowing closing the Settings Studio window to hide to tray without terminating background hooks or `AppState`.
5. **Remaining Platform Considerations Carried Forward**:
   - Retire/migrate WebView2-dependent `"web-speech"` default in `arun-voice` (since `local-whisper`, `sherpa-onnx`, and `cloud-whisper` are 100% native Rust).
   - Keep `ime_worker` caret/hook threads decoupled from GPUI UI thread via async `RuntimeEvent` / `OverlayCommand` dispatch to avoid synchronous cross-thread `SetWindowPos` deadlocks.
   - Add a Win32 single-instance mutex (`CreateMutexW`) in `arun-gpui`.
