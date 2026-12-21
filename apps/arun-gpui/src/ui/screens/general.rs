//! General & Startup Behavior screen plus Floating Overlays & Tray controls.

use arun_core::WindowKind;
use gpui::{
    div, prelude::*, px, Context, CursorStyle, Entity, FontWeight, Role, SharedString,
    Subscription, Window,
};

use crate::app_bridge::ArunStore;
use crate::ui::components::{
    arun_button, arun_card, arun_switch_row, section_header, BadgeTone, ButtonVariant,
};
use crate::ui::themes::{resolve_window_appearance, ResolvedAppearance};

const UI_MODE_OPTIONS: [(&str, &str, &str); 2] = [
    (
        "top-bar",
        "Floating Top Bar",
        "Show compact non-activating top bar when ARUN starts",
    ),
    (
        "tray",
        "System Tray Only",
        "Start quietly in the Windows notification tray",
    ),
];

const DOCK_POSITIONS: [(&str, &str); 4] = [
    ("top-left", "Top Left"),
    ("top-center", "Top Center"),
    ("top-right", "Top Right"),
    ("bottom-center", "Bottom Center"),
];

/// General settings screen controlling Windows startup, UI mode, updates, and desktop overlays.
pub struct GeneralScreen {
    store: Entity<ArunStore>,
    _subscription: Subscription,
    overlay_notice: Option<String>,
}

impl GeneralScreen {
    /// Creates a new [`GeneralScreen`] bound to `store`.
    pub fn new(store: Entity<ArunStore>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&store, |_this, _store, cx| {
            cx.notify();
        });
        Self {
            store,
            _subscription: subscription,
            overlay_notice: None,
        }
    }

    fn render_startup_card(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let config = self.store.read(cx).config.clone();
        let p = &appearance.palette;

        let store_autostart = self.store.clone();
        let cfg_autostart = config.clone();
        let start_with_windows_row = arun_switch_row(
            "general-start-with-windows",
            "Start ARUN with Windows",
            "Launch অরুণ : ARUN automatically when you sign in to Windows",
            config.general.start_with_windows,
            false,
            appearance,
            move |checked, _, cx| {
                let mut next = cfg_autostart.clone();
                next.general.start_with_windows = checked;
                store_autostart.update(cx, |s, cx| {
                    if s.update_config(next, cx).is_ok() {
                        s.set_feedback(
                            true,
                            if checked {
                                "Enabled launch with Windows."
                            } else {
                                "Disabled launch with Windows."
                            },
                            cx,
                        );
                    }
                });
            },
        );

        let mut mode_cards = div().grid().grid_cols(2).gap_2p5();
        for (value, label, description) in UI_MODE_OPTIONS {
            let selected = config.general.default_ui_mode == value;
            let store_mode = self.store.clone();
            let cfg_mode = config.clone();
            let hover_bg = p.hover;
            let focus_ring = p.accent;

            let mut card = div()
                .id(SharedString::from(format!("general-ui-mode-{value}")))
                .role(Role::RadioButton)
                .aria_selected(selected)
                .aria_label(label)
                .focusable()
                .tab_stop(true)
                .cursor(CursorStyle::PointingHand)
                .flex()
                .flex_col()
                .gap_1()
                .rounded(px(appearance.radius_sm_px()))
                .border_1()
                .border_color(if selected { p.border_strong } else { p.border })
                .bg(if selected { p.accent_soft } else { p.solid })
                .p_3()
                .focus_visible(move |s| s.border_2().border_color(focus_ring))
                .on_click(move |_, _, cx| {
                    let mut next = cfg_mode.clone();
                    next.general.default_ui_mode = value.to_string();
                    store_mode.update(cx, |s, cx| {
                        if s.update_config(next, cx).is_ok() {
                            s.set_feedback(true, format!("Default UI mode set to {label}."), cx);
                        }
                    });
                })
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text_primary)
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(p.text_muted)
                        .child(description),
                );

            if !selected {
                card = card.hover(move |s| s.bg(hover_bg));
            }
            mode_cards = mode_cards.child(card);
        }

        let ui_mode_panel = div()
            .flex()
            .flex_col()
            .gap_2p5()
            .rounded(px(appearance.radius_md_px()))
            .border_1()
            .border_color(p.border)
            .bg(p.elevated)
            .p_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_primary)
                            .child("Default UI Mode"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("Choose whether ARUN shows the Floating Top Bar or runs tray-only at startup"),
                    ),
            )
            .child(mode_cards);

        let store_updates = self.store.clone();
        let cfg_updates = config.clone();
        let updates_row = arun_switch_row(
            "general-check-updates",
            "Check for Updates Automatically",
            "Notify when new releases of অরুণ : ARUN are published",
            config.general.check_updates,
            false,
            appearance,
            move |checked, _, cx| {
                let mut next = cfg_updates.clone();
                next.general.check_updates = checked;
                store_updates.update(cx, |s, cx| {
                    if s.update_config(next, cx).is_ok() {
                        s.set_feedback(
                            true,
                            if checked {
                                "Automatic update checks enabled."
                            } else {
                                "Automatic update checks disabled."
                            },
                            cx,
                        );
                    }
                });
            },
        );

        arun_card(appearance)
            .gap_4()
            .child(section_header(
                "General & Startup Behavior",
                "Configure Windows startup, default launch surface, and update checks",
                None,
                appearance,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(start_with_windows_row)
                    .child(ui_mode_panel)
                    .child(updates_row),
            )
    }

    fn render_overlays_card(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (topbar_visible, osk_visible) = {
            let snap = self.store.read(cx);
            (snap.topbar_visible, snap.osk_visible)
        };
        let p = &appearance.palette;

        let toggle_topbar_btn = arun_button(
            "general-toggle-topbar",
            if topbar_visible {
                "Hide Floating Top Bar"
            } else {
                "Toggle Floating Top Bar"
            },
            if topbar_visible {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            },
            false,
            appearance,
            cx.listener(|this, _, _, cx| {
                let next = this.store.update(cx, |s, cx| s.toggle_topbar(cx));
                this.overlay_notice = Some(if next {
                    "Floating Top Bar shown.".into()
                } else {
                    "Floating Top Bar hidden.".into()
                });
                cx.notify();
            }),
        );

        let toggle_osk_btn = arun_button(
            "general-toggle-osk",
            if osk_visible {
                "Hide On-Screen Keyboard"
            } else {
                "Toggle On-Screen Keyboard"
            },
            if osk_visible {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            },
            false,
            appearance,
            cx.listener(|this, _, _, cx| {
                let next = this.store.update(cx, |s, cx| s.toggle_osk(cx));
                this.overlay_notice = Some(if next {
                    "On-Screen Keyboard shown.".into()
                } else {
                    "On-Screen Keyboard hidden.".into()
                });
                cx.notify();
            }),
        );

        let hide_tray_btn = arun_button(
            "general-hide-to-tray",
            "Hide to Tray",
            ButtonVariant::Secondary,
            false,
            appearance,
            cx.listener(|this, _, _, cx| {
                this.store.read(cx).hide_main_window();
                this.overlay_notice = Some("Settings Studio minimized to system tray.".into());
                cx.notify();
            }),
        );

        let mut dock_row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .rounded(px(appearance.radius_md_px()))
            .border_1()
            .border_color(p.border)
            .bg(p.elevated)
            .px_3p5()
            .py_2p5()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text_secondary)
                    .child("Dock Top Bar:"),
            );

        for (dock_id, label) in DOCK_POSITIONS {
            dock_row = dock_row.child(arun_button(
                SharedString::from(format!("general-dock-{dock_id}")),
                label,
                ButtonVariant::Secondary,
                false,
                appearance,
                cx.listener(move |this, _, _, cx| {
                    this.store.update(cx, |s, cx| {
                        s.dock_topbar(dock_id, true, cx);
                    });
                    this.overlay_notice = Some(format!("Floating Top Bar docked to {dock_id}."));
                    cx.notify();
                }),
            ));
        }

        let badge_opt = self
            .overlay_notice
            .as_ref()
            .map(|msg| (SharedString::from(msg.clone()), BadgeTone::Accent));

        arun_card(appearance)
            .gap_4()
            .child(section_header(
                "Floating Overlays & Tray Controls",
                "Launch or dock non-activating desktop overlays without disturbing active apps",
                badge_opt,
                appearance,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(toggle_topbar_btn)
                    .child(toggle_osk_btn)
                    .child(hide_tray_btn),
            )
            .child(dock_row)
    }
}

impl Render for GeneralScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let appearance = {
            let snap = self.store.read(cx);
            resolve_window_appearance(
                &snap.config.appearance,
                WindowKind::Main,
                snap.system_is_dark,
            )
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .child(self.render_startup_card(&appearance, cx))
            .child(self.render_overlays_card(&appearance, cx))
    }
}
