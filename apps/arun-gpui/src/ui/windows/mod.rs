//! GPUI multi-window lifecycle management for অরুণ : ARUN.
//!
//! Pre-creates the lightweight non-activating `Candidate` overlay for sub-5ms first-keystroke
//! readiness, and lazily opens `MainStudioWindow`, `TopBar`, `Voice`, and `OnScreenKeyboard`
//! on demand to keep idle RAM and D3D11 swapchain allocations minimal on 2–4 GB PCs.

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Arc;

use arun_core::WindowKind as ArunWindowKind;
use arun_runtime::{LaunchFlags, WindowHandles};
use gpui::{
    px, size, App, AppContext, AsyncApp, Bounds, Context, Entity, Render, Task, TitlebarOptions,
    WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowHandle, WindowKind,
    WindowOptions,
};

use crate::app_bridge::ArunStore;
use crate::platform::{
    apply_dwm_backdrop, apply_overlay_dwm_backdrop, configure_main_window_chrome_and_icon,
    extract_hwnd, hide_window, show_and_focus_window, DwmBackdropMode, MAIN_WINDOW_TITLE,
};
use crate::ui::screens::MainStudioView;
use crate::ui::themes::{
    resolve_window_appearance_with_look, BackdropMode, ResolvedAppearance,
};

pub mod candidate_window;
pub mod osk_window;
pub mod topbar_window;
pub mod voice_window;

pub use candidate_window::CandidateWindowView;
pub use osk_window::OskWindowView;
pub use topbar_window::TopBarWindowView;
pub use voice_window::VoicePillWindowView;

const CANDIDATE_LOGICAL_WIDTH: i32 = 340;
const CANDIDATE_LOGICAL_HEIGHT: i32 = 280;

const VOICE_LOGICAL_WIDTH: i32 = 360;
const VOICE_LOGICAL_HEIGHT: i32 = 112;

const TOPBAR_LOGICAL_WIDTH: i32 = 174;
const TOPBAR_LOGICAL_HEIGHT: i32 = 42;

const OSK_LOGICAL_WIDTH: i32 = 780;
const OSK_LOGICAL_HEIGHT: i32 = 320;

const MAIN_LOGICAL_WIDTH: f32 = 940.0;
const MAIN_LOGICAL_HEIGHT: f32 = 640.0;
const MAIN_MIN_WIDTH: f32 = 780.0;
const MAIN_MIN_HEIGHT: f32 = 520.0;

static MAIN_OPENING: AtomicBool = AtomicBool::new(false);
static TOPBAR_OPENING: AtomicBool = AtomicBool::new(false);
static VOICE_OPENING: AtomicBool = AtomicBool::new(false);
static OSK_OPENING: AtomicBool = AtomicBool::new(false);

/// Opens initial ARUN windows (`Candidate`, plus `Main` unless `--autostart`, plus `TopBar`
/// if `default_ui_mode == "top-bar"`), configures non-activating Win32 overlays, and starts
/// live Win32 keyboard/mouse hooks.
pub fn open_all_windows(store: Entity<ArunStore>, flags: LaunchFlags, cx: &mut App) {
    let (handles, want_topbar) = {
        let s = store.read(cx);
        (
            Arc::clone(&s.handles),
            s.config.general.default_ui_mode == "top-bar",
        )
    };

    let candidate_store = store.clone();
    let candidate_task = open_overlay_window(
        CANDIDATE_LOGICAL_WIDTH,
        CANDIDATE_LOGICAL_HEIGHT,
        Arc::clone(&handles),
        |h| &h.candidate,
        move |cx| CandidateWindowView::new(candidate_store, cx),
        cx,
    );

    let topbar_task = if want_topbar {
        TOPBAR_OPENING.store(true, Ordering::Release);
        let topbar_store = store.clone();
        Some(open_overlay_window(
            TOPBAR_LOGICAL_WIDTH,
            TOPBAR_LOGICAL_HEIGHT,
            Arc::clone(&handles),
            |h| &h.topbar,
            move |cx| TopBarWindowView::new(topbar_store, cx),
            cx,
        ))
    } else {
        None
    };

    let main_task = if !flags.autostart {
        MAIN_OPENING.store(true, Ordering::Release);
        Some(open_main_studio_window(
            store.clone(),
            true,
            Arc::clone(&handles),
            cx,
        ))
    } else {
        None
    };

    cx.spawn(async move |cx: &mut AsyncApp| {
        if candidate_task.await.is_ok() {
            sync_overlay_physical_size(
                handles.candidate.load(Ordering::Acquire),
                CANDIDATE_LOGICAL_WIDTH,
                CANDIDATE_LOGICAL_HEIGHT,
            );
        } else {
            tracing::error!("failed to open candidate overlay window");
        }

        if let Some(task) = topbar_task {
            match task.await {
                Ok(_) => {
                    sync_overlay_physical_size(
                        handles.topbar.load(Ordering::Acquire),
                        TOPBAR_LOGICAL_WIDTH,
                        TOPBAR_LOGICAL_HEIGHT,
                    );
                }
                Err(err) => tracing::error!(error = %err, "failed to open topbar overlay window"),
            }
            TOPBAR_OPENING.store(false, Ordering::Release);
        }

        if let Some(task) = main_task {
            if let Err(err) = task.await {
                tracing::error!(error = %err, "failed to open MainStudioWindow");
            }
            MAIN_OPENING.store(false, Ordering::Release);
        }

        cx.update(|cx| {
            let state = store.read(cx).state.clone();
            let sink = state.event_sink();
            if let Err(err) = state.start_live_hooks(handles, sink) {
                tracing::error!(error = %err, "failed to start live Win32 keyboard hooks");
            }
        });
    })
    .detach();
}

/// Shows and focuses `MainStudioWindow`, lazily opening it if deferred during `--autostart`.
pub fn ensure_main_window_and_focus(store: &Entity<ArunStore>, cx: &mut App) {
    let handles = store.read(cx).handles.clone();
    let existing = handles.main.load(Ordering::Acquire);
    if existing != 0 {
        show_and_focus_window(existing);
        return;
    }

    if MAIN_OPENING
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }

    let task = open_main_studio_window(store.clone(), true, Arc::clone(&handles), cx);
    let store_ref = store.clone();
    cx.spawn(async move |cx: &mut AsyncApp| {
        match task.await {
            Ok(_) => {
                let hwnd = handles.main.load(Ordering::Acquire);
                if hwnd != 0 {
                    cx.update(|cx| {
                        store_ref.read(cx).state.register_arun_hwnd(hwnd);
                    });
                    show_and_focus_window(hwnd);
                }
            }
            Err(err) => tracing::error!(error = %err, "failed to lazily open MainStudioWindow"),
        }
        MAIN_OPENING.store(false, Ordering::Release);
    })
    .detach();
}

/// Target physical screen geometry and visibility for [`ensure_overlay_and_position`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub show: bool,
}

/// Lazily opens and positions `TopBar`, `Voice`, or `OnScreenKeyboard` when first shown.
pub fn ensure_overlay_and_position(
    kind: ArunWindowKind,
    store: &Entity<ArunStore>,
    bounds: OverlayBounds,
    cx: &mut App,
) {
    let OverlayBounds {
        x,
        y,
        width,
        height,
        show,
    } = bounds;
    let handles = store.read(cx).handles.clone();
    let (slot_fn, guard, logical_w, logical_h): (
        fn(&WindowHandles) -> &AtomicIsize,
        &'static AtomicBool,
        i32,
        i32,
    ) = match kind {
        ArunWindowKind::TopBar => (
            |h| &h.topbar,
            &TOPBAR_OPENING,
            TOPBAR_LOGICAL_WIDTH,
            TOPBAR_LOGICAL_HEIGHT,
        ),
        ArunWindowKind::Voice => (
            |h| &h.voice,
            &VOICE_OPENING,
            VOICE_LOGICAL_WIDTH,
            VOICE_LOGICAL_HEIGHT,
        ),
        ArunWindowKind::OnScreenKeyboard => (
            |h| &h.osk,
            &OSK_OPENING,
            OSK_LOGICAL_WIDTH,
            OSK_LOGICAL_HEIGHT,
        ),
        ArunWindowKind::Candidate | ArunWindowKind::Main => return,
    };

    let hwnd = slot_fn(&handles).load(Ordering::Acquire);
    if hwnd != 0 {
        set_overlay_bounds(hwnd, x, y, width, height, show);
        return;
    }

    if !show
        || guard
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
    {
        return;
    }

    let store_for_view = store.clone();
    let store_for_reg = store.clone();
    let handles_for_task = Arc::clone(&handles);

    cx.spawn(async move |cx: &mut AsyncApp| {
        let opened_hwnd = match kind {
            ArunWindowKind::TopBar => {
                let task = cx.update(|cx| {
                    open_overlay_window(
                        logical_w,
                        logical_h,
                        Arc::clone(&handles_for_task),
                        |h| &h.topbar,
                        move |cx| TopBarWindowView::new(store_for_view, cx),
                        cx,
                    )
                });
                if task.await.is_ok() {
                    let h = handles_for_task.topbar.load(Ordering::Acquire);
                    cx.update(|cx| {
                        let st = &store_for_reg.read(cx).state;
                        st.topbar_hwnd.store(h, Ordering::Release);
                        st.register_arun_hwnd(h);
                    });
                    h
                } else {
                    0
                }
            }
            ArunWindowKind::Voice => {
                let task = cx.update(|cx| {
                    open_overlay_window(
                        logical_w,
                        logical_h,
                        Arc::clone(&handles_for_task),
                        |h| &h.voice,
                        move |cx| VoicePillWindowView::new(store_for_view, cx),
                        cx,
                    )
                });
                if task.await.is_ok() {
                    let h = handles_for_task.voice.load(Ordering::Acquire);
                    cx.update(|cx| {
                        let st = &store_for_reg.read(cx).state;
                        st.voice_runtime.set_voice_hwnd(h);
                        st.register_arun_hwnd(h);
                    });
                    h
                } else {
                    0
                }
            }
            ArunWindowKind::OnScreenKeyboard => {
                let store_for_dwm = store_for_reg.clone();
                let task = cx.update(|cx| {
                    open_overlay_window_with_setup(
                        logical_w,
                        logical_h,
                        Arc::clone(&handles_for_task),
                        |h| &h.osk,
                        move |cx| OskWindowView::new(store_for_view, cx),
                        move |hwnd, window, cx| {
                            sync_osk_backdrop_on_hwnd(hwnd, store_for_dwm.read(cx));
                            let store_obs = store_for_dwm.clone();
                            window
                                .observe(&store_for_dwm, cx, move |observed_store, window, cx| {
                                    sync_osk_backdrop_on_hwnd(
                                        extract_hwnd(window),
                                        observed_store.read(cx),
                                    );
                                })
                                .detach();
                            let _ = store_obs;
                        },
                        cx,
                    )
                });
                if task.await.is_ok() {
                    let h = handles_for_task.osk.load(Ordering::Acquire);
                    cx.update(|cx| {
                        let st = &store_for_reg.read(cx).state;
                        st.osk_hwnd.store(h, Ordering::Release);
                        st.register_arun_hwnd(h);
                    });
                    h
                } else {
                    0
                }
            }
            ArunWindowKind::Candidate | ArunWindowKind::Main => 0,
        };

        if opened_hwnd != 0 {
            let (pw, ph) = physical_size_for_hwnd(opened_hwnd, logical_w, logical_h, width, height);
            set_overlay_bounds(opened_hwnd, x, y, pw, ph, true);
        }
        guard.store(false, Ordering::Release);
    })
    .detach();
}

fn open_overlay_window<V: Render + 'static>(
    logical_width: i32,
    logical_height: i32,
    handles: Arc<WindowHandles>,
    slot: fn(&WindowHandles) -> &AtomicIsize,
    build_view: impl FnOnce(&mut Context<V>) -> V + 'static,
    cx: &mut App,
) -> Task<anyhow::Result<WindowHandle<V>>> {
    open_overlay_window_with_setup(
        logical_width,
        logical_height,
        handles,
        slot,
        build_view,
        |_hwnd, _window, _cx| {},
        cx,
    )
}

fn open_overlay_window_with_setup<V: Render + 'static>(
    logical_width: i32,
    logical_height: i32,
    handles: Arc<WindowHandles>,
    slot: fn(&WindowHandles) -> &AtomicIsize,
    build_view: impl FnOnce(&mut Context<V>) -> V + 'static,
    setup_window: impl FnOnce(isize, &mut gpui::Window, &mut App) + 'static,
    cx: &mut App,
) -> Task<anyhow::Result<WindowHandle<V>>> {
    let bounds = Bounds {
        origin: gpui::point(px(0.0), px(0.0)),
        size: size(px(logical_width as f32), px(logical_height as f32)),
    };

    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            focus: false,
            show: false,
            kind: WindowKind::PopUp,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            window_background: WindowBackgroundAppearance::Transparent,
            window_decorations: Some(WindowDecorations::Client),
            ..Default::default()
        },
        move |window, cx| {
            let hwnd = extract_hwnd(window);
            slot(&handles).store(hwnd, Ordering::Release);
            configure_overlay_hwnd(hwnd);
            setup_window(hwnd, window, cx);
            cx.new(build_view)
        },
    )
}

/// Returns whether the Avro Mouse On-Screen Keyboard currently qualifies for OS Acrylic blur.
pub(crate) fn should_osk_use_acrylic(store: &ArunStore, appearance: &ResolvedAppearance) -> bool {
    let osk_blur = store
        .config
        .appearance
        .window_overrides
        .get(&ArunWindowKind::OnScreenKeyboard)
        .and_then(|o| o.blur_enabled)
        .unwrap_or(store.config.appearance.blur_enabled);
    appearance.backdrop_mode == BackdropMode::Live
        && osk_blur
        && !appearance.low_performance_mode
        && !appearance.no_transparency_mode
        && !appearance.high_contrast
        && appearance.border_radius_px > 0
}

fn sync_osk_backdrop_on_hwnd(hwnd: isize, store: &ArunStore) {
    let appearance = resolve_window_appearance_with_look(
        &store.config.appearance,
        ArunWindowKind::OnScreenKeyboard,
        &store.system_look,
        store.wallpaper.as_ref().and_then(|w| w.dominant_rgb),
    );
    let enable_acrylic = should_osk_use_acrylic(store, &appearance);
    apply_overlay_dwm_backdrop(hwnd, appearance.is_dark, enable_acrylic);
}

fn open_main_studio_window(
    store: Entity<ArunStore>,
    show_main: bool,
    handles: Arc<WindowHandles>,
    cx: &mut App,
) -> Task<anyhow::Result<WindowHandle<MainStudioView>>> {
    let bounds = Bounds::centered(
        None,
        size(px(MAIN_LOGICAL_WIDTH), px(MAIN_LOGICAL_HEIGHT)),
        cx,
    );

    let (initial_appearance, store_for_view, store_for_dwm) = {
        let s = store.read(cx);
        let resolved = resolve_window_appearance_with_look(
            &s.config.appearance,
            ArunWindowKind::Main,
            &s.system_look,
            s.wallpaper.as_ref().and_then(|w| w.dominant_rgb),
        );
        (resolved, store.clone(), store.clone())
    };
    let initial_bg = gpui_window_background_for_appearance(&initial_appearance);

    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(MAIN_WINDOW_TITLE.into()),
                appears_transparent: true,
                ..Default::default()
            }),
            focus: show_main,
            show: show_main,
            kind: WindowKind::Normal,
            is_movable: true,
            is_resizable: true,
            is_minimizable: true,
            window_background: initial_bg,
            window_min_size: Some(size(px(MAIN_MIN_WIDTH), px(MAIN_MIN_HEIGHT))),
            ..Default::default()
        },
        move |window, cx| {
            let hwnd = extract_hwnd(window);
            handles.main.store(hwnd, Ordering::Release);

            let appearance = {
                let s = store.read(cx);
                resolve_window_appearance_with_look(
                    &s.config.appearance,
                    ArunWindowKind::Main,
                    &s.system_look,
                    s.wallpaper.as_ref().and_then(|w| w.dominant_rgb),
                )
            };
            window.set_background_appearance(gpui_window_background_for_appearance(&appearance));
            configure_main_window_chrome_and_icon(hwnd);
            apply_dwm_backdrop(
                hwnd,
                appearance.is_dark,
                dwm_backdrop_for_appearance(&appearance),
            );

            window
                .observe(&store_for_dwm, cx, move |observed_store, window, cx| {
                    let s = observed_store.read(cx);
                    let next_appearance = resolve_window_appearance_with_look(
                        &s.config.appearance,
                        ArunWindowKind::Main,
                        &s.system_look,
                        s.wallpaper.as_ref().and_then(|w| w.dominant_rgb),
                    );
                    window.set_background_appearance(gpui_window_background_for_appearance(
                        &next_appearance,
                    ));
                    apply_dwm_backdrop(
                        extract_hwnd(window),
                        next_appearance.is_dark,
                        dwm_backdrop_for_appearance(&next_appearance),
                    );
                })
                .detach();

            window.on_window_should_close(cx, |window, _cx| {
                hide_window(extract_hwnd(window));
                false
            });

            cx.new(|cx| MainStudioView::new(store_for_view, cx))
        },
    )
}

fn dwm_backdrop_for_appearance(appearance: &ResolvedAppearance) -> DwmBackdropMode {
    if appearance.backdrop_mode != BackdropMode::Live
        || !appearance.blur_enabled
        || appearance.low_performance_mode
        || appearance.no_transparency_mode
    {
        return DwmBackdropMode::None;
    }

    DwmBackdropMode::Acrylic
}

fn gpui_window_background_for_appearance(
    appearance: &ResolvedAppearance,
) -> WindowBackgroundAppearance {
    match dwm_backdrop_for_appearance(appearance) {
        DwmBackdropMode::None => WindowBackgroundAppearance::Opaque,
        DwmBackdropMode::Mica => WindowBackgroundAppearance::MicaBackdrop,
        DwmBackdropMode::Tabbed => WindowBackgroundAppearance::MicaAltBackdrop,
        DwmBackdropMode::Acrylic => WindowBackgroundAppearance::Transparent,
    }
}

fn physical_size_for_hwnd(
    hwnd: isize,
    logical_width: i32,
    logical_height: i32,
    fallback_w: i32,
    fallback_h: i32,
) -> (i32, i32) {
    #[cfg(windows)]
    {
        let dpi = arun_hook::caret::window_dpi(hwnd);
        if dpi > 0 {
            return arun_hook::CaretPosition::logical_size_to_physical(
                logical_width,
                logical_height,
                dpi,
            );
        }
        (fallback_w, fallback_h)
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, logical_width, logical_height);
        (fallback_w, fallback_h)
    }
}

fn set_overlay_bounds(hwnd: isize, x: i32, y: i32, width: i32, height: i32, show: bool) {
    #[cfg(windows)]
    arun_hook::window::set_overlay_bounds_no_activate(hwnd, x, y, width, height, show);
    #[cfg(not(windows))]
    let _ = (hwnd, x, y, width, height, show);
}

#[cfg(windows)]
fn sync_overlay_physical_size(hwnd: isize, logical_width: i32, logical_height: i32) {
    if hwnd == 0 {
        return;
    }
    let dpi = arun_hook::caret::window_dpi(hwnd);
    let (pw, ph) =
        arun_hook::CaretPosition::logical_size_to_physical(logical_width, logical_height, dpi);
    arun_hook::window::set_overlay_bounds_no_activate(hwnd, 0, 0, pw, ph, false);
}

#[cfg(not(windows))]
fn sync_overlay_physical_size(_hwnd: isize, _logical_width: i32, _logical_height: i32) {}

#[cfg(windows)]
fn configure_overlay_hwnd(hwnd: isize) {
    if hwnd == 0 {
        return;
    }

    if let Err(err) = arun_hook::window::configure_non_activating_overlay(hwnd) {
        tracing::warn!(error = %err, hwnd, "failed to configure non-activating overlay");
    }

    arun_hook::window::hide_overlay(hwnd);
}

#[cfg(not(windows))]
fn configure_overlay_hwnd(_hwnd: isize) {}
