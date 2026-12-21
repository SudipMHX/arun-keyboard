#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

use arun_hook::caret::window_dpi;
use arun_hook::types::CaretPosition;
use arun_hook::window::{
    configure_non_activating_overlay, hide_overlay, position_overlay_no_activate,
    set_overlay_bounds_no_activate,
};
use gpui::{
    div, hsla, px, rgb, size, App, AppContext, Bounds, Context, FocusHandle, Focusable,
    InteractiveElement, IntoElement, KeyDownEvent, ParentElement, QuitMode, Render, SharedString,
    StatefulInteractiveElement, Styled, TaskExt, TitlebarOptions, Window,
    WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowKind, WindowOptions,
};
use gpui_platform::application;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

struct PocMainView {
    focus_handle: FocusHandle,
    click_count: usize,
    last_key: SharedString,
    overlay_hwnd: Arc<AtomicIsize>,
    overlay_visible: bool,
    boot_ms: u128,
}

impl Focusable for PocMainView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for PocMainView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hwnd_val = self.overlay_hwnd.load(Ordering::Relaxed);
        div()
            .id("poc-main-root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _w, cx| {
                this.last_key = format!("{:?}", ev.keystroke.key).into();
                cx.notify();
            }))
            .flex()
            .flex_col()
            .size_full()
            .gap_4()
            .p_6()
            .bg(rgb(0xfffbf7))
            .text_color(rgb(0x1c1917))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child("অরুণ : ARUN — GPUI Feasibility POC"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(0x78716c))
                            .child(format!("Startup: {} ms", self.boot_ms)),
                    ),
            )
            .child(
                div()
                    .p_4()
                    .rounded_xl()
                    .border_1()
                    .border_color(hsla(0.07, 0.2, 0.5, 0.25))
                    .bg(rgb(0xf8f3ec))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child("Bangla DirectWrite Shaping Verification:")
                    .child(
                        div()
                            .text_lg()
                            .child("আমি বাংলায় গান গাই · ক্ষ · জ্ঞ · ন্তু · ড় · র‌্যাংকিং"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(
                        div()
                            .id("poc-toggle-overlay")
                            .px_4()
                            .py_2()
                            .rounded_lg()
                            .bg(rgb(0xff6b35))
                            .text_color(rgb(0xffffff))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _ev, _w, cx| {
                                this.click_count += 1;
                                this.overlay_visible = !this.overlay_visible;
                                let hwnd = this.overlay_hwnd.load(Ordering::Relaxed);
                                if hwnd != 0 {
                                    if this.overlay_visible {
                                        position_overlay_no_activate(hwnd, 160, 160, true);
                                    } else {
                                        hide_overlay(hwnd);
                                    }
                                }
                                cx.notify();
                            }))
                            .child(if self.overlay_visible {
                                "Hide Non-Activating Overlay"
                            } else {
                                "Show Non-Activating Overlay"
                            }),
                    )
                    .child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded_lg()
                            .bg(rgb(0xf3efe8))
                            .child(format!(
                                "Clicks: {} · Last Key: {} · Overlay HWND: 0x{:X}",
                                self.click_count, self.last_key, hwnd_val
                            )),
                    ),
            )
    }
}

struct PocOverlayView {
    selected: usize,
}

impl Render for PocOverlayView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = ["আমি", "আমাকে", "আমাদের"];
        div()
            .id("poc-overlay")
            .flex()
            .flex_col()
            .size_full()
            .p_2()
            .gap_1()
            .rounded_xl()
            .border_1()
            .border_color(rgb(0xff6b35))
            .bg(hsla(0.08, 0.5, 0.98, 0.96))
            .text_color(rgb(0x1c1917))
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(0x78716c))
                    .child("ami (Non-Activating GPUI Overlay)"),
            )
            .children(items.iter().enumerate().map(|(idx, word)| {
                let is_sel = idx == self.selected;
                div()
                    .id(("cand", idx))
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .bg(if is_sel { rgb(0xff6b35) } else { rgb(0xffffff) })
                    .text_color(if is_sel { rgb(0xffffff) } else { rgb(0x1c1917) })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                        this.selected = idx;
                        cx.notify();
                    }))
                    .child(format!("{}. {}", idx + 1, word))
            }))
    }
}

fn extract_hwnd(window: &Window) -> isize {
    match HasWindowHandle::window_handle(window) {
        Ok(handle) => match handle.as_raw() {
            RawWindowHandle::Win32(win32) => win32.hwnd.get(),
            _ => 0,
        },
        Err(_) => 0,
    }
}

fn main() {
    let start = Instant::now();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let show_overlay_on_boot = args.iter().any(|a| a == "--poc-show-overlay");
    let headless_probe = args.iter().any(|a| a == "--poc-probe");

    application().run(move |cx: &mut App| {
        cx.set_quit_mode(QuitMode::Explicit);

        let overlay_hwnd = Arc::new(AtomicIsize::new(0));
        let overlay_hwnd_for_overlay = Arc::clone(&overlay_hwnd);
        let overlay_hwnd_for_main = Arc::clone(&overlay_hwnd);

        let overlay_bounds = Bounds {
            origin: gpui::point(px(120.0), px(120.0)),
            size: size(px(300.0), px(160.0)),
        };

        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(overlay_bounds)),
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
                overlay_hwnd_for_overlay.store(hwnd, Ordering::Relaxed);
                if hwnd != 0 {
                    let _ = configure_non_activating_overlay(hwnd);
                    let dpi = window_dpi(hwnd);
                    let (pw, ph) = CaretPosition::logical_size_to_physical(340, 170, dpi);
                    set_overlay_bounds_no_activate(hwnd, 120, 120, pw, ph, show_overlay_on_boot);
                    if !show_overlay_on_boot {
                        hide_overlay(hwnd);
                    }
                }
                cx.new(|_cx| PocOverlayView { selected: 0 })
            },
        )
        .detach_and_log_err(cx);

        let boot_ms = start.elapsed().as_millis();
        let main_bounds = Bounds::centered(None, size(px(760.0), px(420.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(main_bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("অরুণ : ARUN — GPUI POC".into()),
                    ..Default::default()
                }),
                focus: !headless_probe,
                show: !headless_probe,
                kind: WindowKind::Normal,
                ..Default::default()
            },
            move |window, cx| {
                window.on_window_should_close(cx, |_w, cx| {
                    cx.quit();
                    true
                });
                cx.new(|cx| PocMainView {
                    focus_handle: cx.focus_handle(),
                    click_count: 0,
                    last_key: "(none)".into(),
                    overlay_hwnd: overlay_hwnd_for_main,
                    overlay_visible: show_overlay_on_boot,
                    boot_ms,
                })
            },
        )
        .detach_and_log_err(cx);
    });
}
