//! GPUI multi-window lifecycle management for অরুণ : ARUN.
//!
//! Opens the 4 non-activating transparent floating overlay windows (`Candidate`, `Voice`,
//! `TopBar`, `OnScreenKeyboard`) and the main `Settings Studio` window, extracts and registers
//! all Win32 `HWND`s into [`WindowHandles`], wires close-to-tray, applies DWM backdrop
//! styling, and starts live Win32 keyboard/mouse hooks.

use std::sync::atomic::{AtomicIsize, Ordering};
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
    apply_dwm_backdrop, extract_hwnd, hide_window, DwmBackdropMode, MAIN_WINDOW_TITLE,
};
use crate::ui::screens::MainStudioView;
use crate::ui::themes::{resolve_window_appearance, ResolvedAppearance};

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

const TOPBAR_LOGICAL_WIDTH: i32 = 560;
const TOPBAR_LOGICAL_HEIGHT: i32 = 56;

const OSK_LOGICAL_WIDTH: i32 = 780;
const OSK_LOGICAL_HEIGHT: i32 = 320;

const MAIN_LOGICAL_WIDTH: f32 = 1024.0;
const MAIN_LOGICAL_HEIGHT: f32 = 680.0;
const MAIN_MIN_WIDTH: f32 = 820.0;
const MAIN_MIN_HEIGHT: f32 = 540.0;

/// Opens all 5 ARUN desktop windows, populates [`WindowHandles`], configures non-activating
/// Win32 overlays, wires close-to-tray on `MainStudioWindow`, and starts live Win32 hooks.
pub fn open_all_windows(store: Entity<ArunStore>, flags: LaunchFlags, cx: &mut App) {
    let handles = store.read(cx).handles.clone();

    let candidate_store = store.clone();
    let candidate_task = open_overlay_window(
        CANDIDATE_LOGICAL_WIDTH,
        CANDIDATE_LOGICAL_HEIGHT,
        Arc::clone(&handles),
        |h| &h.candidate,
        move |cx| CandidateWindowView::new(candidate_store, cx),
        cx,
    );

    let voice_store = store.clone();
    let voice_task = open_overlay_window(
        VOICE_LOGICAL_WIDTH,
        VOICE_LOGICAL_HEIGHT,
        Arc::clone(&handles),
        |h| &h.voice,
        move |cx| VoicePillWindowView::new(voice_store, cx),
        cx,
    );

    let topbar_store = store.clone();
    let topbar_task = open_overlay_window(
        TOPBAR_LOGICAL_WIDTH,
        TOPBAR_LOGICAL_HEIGHT,
        Arc::clone(&handles),
        |h| &h.topbar,
        move |cx| TopBarWindowView::new(topbar_store, cx),
        cx,
    );

    let osk_store = store.clone();
    let osk_task = open_overlay_window(
        OSK_LOGICAL_WIDTH,
        OSK_LOGICAL_HEIGHT,
        Arc::clone(&handles),
        |h| &h.osk,
        move |cx| OskWindowView::new(osk_store, cx),
        cx,
    );

    let main_task = open_main_studio_window(store.clone(), flags, Arc::clone(&handles), cx);

    cx.spawn(async move |cx: &mut AsyncApp| {
        if let Err(err) = candidate_task.await {
            tracing::error!(error = %err, "failed to open candidate overlay window");
        }
        if let Err(err) = voice_task.await {
            tracing::error!(error = %err, "failed to open voice overlay window");
        }
        if let Err(err) = topbar_task.await {
            tracing::error!(error = %err, "failed to open topbar overlay window");
        }
        if let Err(err) = osk_task.await {
            tracing::error!(error = %err, "failed to open osk overlay window");
        }
        if let Err(err) = main_task.await {
            tracing::error!(error = %err, "failed to open MainStudioWindow");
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

fn open_overlay_window<V: Render + 'static>(
    logical_width: i32,
    logical_height: i32,
    handles: Arc<WindowHandles>,
    slot: fn(&WindowHandles) -> &AtomicIsize,
    build_view: impl FnOnce(&mut Context<V>) -> V + 'static,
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
            configure_overlay_hwnd(hwnd, logical_width, logical_height);
            cx.new(build_view)
        },
    )
}

fn open_main_studio_window(
    store: Entity<ArunStore>,
    flags: LaunchFlags,
    handles: Arc<WindowHandles>,
    cx: &mut App,
) -> Task<anyhow::Result<WindowHandle<MainStudioView>>> {
    let bounds = Bounds::centered(
        None,
        size(px(MAIN_LOGICAL_WIDTH), px(MAIN_LOGICAL_HEIGHT)),
        cx,
    );
    let show_main = !flags.autostart;

    let store_for_view = store.clone();
    let store_for_dwm = store.clone();

    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(MAIN_WINDOW_TITLE.into()),
                ..Default::default()
            }),
            focus: show_main,
            show: show_main,
            kind: WindowKind::Normal,
            is_movable: true,
            is_resizable: true,
            is_minimizable: true,
            window_background: WindowBackgroundAppearance::Opaque,
            window_min_size: Some(size(px(MAIN_MIN_WIDTH), px(MAIN_MIN_HEIGHT))),
            ..Default::default()
        },
        move |window, cx| {
            let hwnd = extract_hwnd(window);
            handles.main.store(hwnd, Ordering::Release);

            let appearance = {
                let s = store.read(cx);
                resolve_window_appearance(
                    &s.config.appearance,
                    ArunWindowKind::Main,
                    s.system_is_dark,
                )
            };
            apply_dwm_backdrop(
                hwnd,
                appearance.is_dark,
                dwm_backdrop_for_appearance(&appearance),
            );

            window
                .observe(&store_for_dwm, cx, move |observed_store, window, cx| {
                    let s = observed_store.read(cx);
                    let next_appearance = resolve_window_appearance(
                        &s.config.appearance,
                        ArunWindowKind::Main,
                        s.system_is_dark,
                    );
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
    if !appearance.blur_enabled
        || appearance.low_performance_mode
        || appearance.no_transparency_mode
    {
        return DwmBackdropMode::None;
    }

    match appearance.theme_id {
        "windows-fluent" | "windows-11-light" | "windows-11-dark" => DwmBackdropMode::Mica,
        "liquid-glass" | "glassmorphism" | "macos-inspired" => DwmBackdropMode::Acrylic,
        _ => DwmBackdropMode::None,
    }
}

#[cfg(windows)]
fn configure_overlay_hwnd(hwnd: isize, logical_width: i32, logical_height: i32) {
    if hwnd == 0 {
        return;
    }

    if let Err(err) = arun_hook::window::configure_non_activating_overlay(hwnd) {
        tracing::warn!(error = %err, hwnd, "failed to configure non-activating overlay");
    }

    let dpi = arun_hook::caret::window_dpi(hwnd);
    let (pw, ph) =
        arun_hook::CaretPosition::logical_size_to_physical(logical_width, logical_height, dpi);
    arun_hook::window::set_overlay_bounds_no_activate(hwnd, 0, 0, pw, ph, false);
    arun_hook::window::hide_overlay(hwnd);
}

#[cfg(not(windows))]
fn configure_overlay_hwnd(_hwnd: isize, _logical_width: i32, _logical_height: i32) {}
