//! General & Startup Behavior screen plus Floating Overlays & Tray controls.

use gpui::{
    div, prelude::*, Context, Entity, Subscription, Window,
};

use crate::app_bridge::ArunStore;
use crate::ui::components::{
    arun_button, arun_switch_row, section_label, smooth_action_row, smooth_row,
    smooth_segment_row, ButtonVariant,
};
use crate::ui::screens::{main_window_appearance, update_status_summary};
use crate::ui::themes::ResolvedAppearance;

const UI_MODE_OPTIONS: [(&str, &str); 2] =
    [("top-bar", "Floating bar"), ("tray", "Tray only")];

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

    fn render_basics_section(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let config = self.store.read(cx).config.clone();

        let store_mode = self.store.clone();
        let cfg_mode = config.clone();
        let ui_mode_row = smooth_segment_row(
            "general-ui-mode",
            "Default interface",
            "Choose whether ARUN shows the floating bar or starts quietly in the tray",
            &UI_MODE_OPTIONS,
            &config.general.default_ui_mode,
            false,
            appearance,
            move |value, _, cx| {
                let mut next = cfg_mode.clone();
                next.general.default_ui_mode = value.to_string();
                let label = if value == "top-bar" {
                    "Floating bar"
                } else {
                    "Tray only"
                };
                store_mode.update(cx, |s, cx| {
                    if s.update_config(next, cx).is_ok() {
                        s.set_feedback(true, format!("Default UI mode set to {label}."), cx);
                    }
                });
            },
        );

        let store_updates = self.store.clone();
        let cfg_updates = config.clone();
        let updates_row = arun_switch_row(
            "general-check-updates",
            "Check for updates automatically",
            "Notify when a new release of ARUN is published",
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

        let (update_desc, update_btn_label, update_busy, update_available) = {
            let status = &self.store.read(cx).update_status;
            update_status_summary(status)
        };
        let store_check_upd = self.store.clone();
        let check_updates_now_row = smooth_action_row(
            "general-check-updates-now",
            "Check for updates now",
            update_desc,
            update_btn_label,
            if update_available {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            },
            update_busy,
            appearance,
            move |_, _, cx| {
                store_check_upd.update(cx, |s, cx| {
                    if update_available {
                        s.open_update_prompt(cx);
                    } else {
                        s.check_for_updates_now(cx);
                    }
                });
            },
        );

        let store_autostart = self.store.clone();
        let cfg_autostart = config.clone();
        let autostart_row = arun_switch_row(
            "general-start-with-windows",
            "Start with Windows",
            "Launch ARUN automatically when you sign in",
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

        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(section_label("Basics", appearance))
            .child(ui_mode_row)
            .child(updates_row)
            .child(check_updates_now_row)
            .child(section_label("Windows", appearance))
            .child(autostart_row)
    }

    fn render_overlays_section(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (topbar_visible, osk_visible) = {
            let snap = self.store.read(cx);
            (snap.topbar_visible, snap.osk_visible)
        };

        let v_topbar = cx.entity();
        let topbar_switch = arun_switch_row(
            "general-toggle-topbar",
            "Floating top bar",
            "Quick language switcher and microphone pill overlay",
            topbar_visible,
            false,
            appearance,
            move |_, _, cx| {
                v_topbar.update(cx, |this, cx| {
                    let next = this.store.update(cx, |s, cx| s.toggle_topbar(cx));
                    this.overlay_notice = Some(if next {
                        "Floating Top Bar shown.".into()
                    } else {
                        "Floating Top Bar hidden.".into()
                    });
                    cx.notify();
                });
            },
        );

        let v_osk = cx.entity();
        let osk_switch = arun_switch_row(
            "general-toggle-osk",
            "On-screen keyboard",
            "Interactive Bangla layout viewer without stealing app focus",
            osk_visible,
            false,
            appearance,
            move |_, _, cx| {
                v_osk.update(cx, |this, cx| {
                    let next = this.store.update(cx, |s, cx| s.toggle_osk(cx));
                    this.overlay_notice = Some(if next {
                        "On-Screen Keyboard shown.".into()
                    } else {
                        "On-Screen Keyboard hidden.".into()
                    });
                    cx.notify();
                });
            },
        );

        let mut dock_strip = div().flex().flex_wrap().items_center().gap_1p5();
        for (dock_id, label) in DOCK_POSITIONS {
            dock_strip = dock_strip.child(arun_button(
                gpui::SharedString::from(format!("general-dock-{dock_id}")),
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

        let dock_row = smooth_row(
            "Dock top bar",
            self.overlay_notice
                .clone()
                .unwrap_or_else(|| "Snap the floating bar to a screen edge".into()),
            dock_strip,
            appearance,
        );

        let hide_tray_row = smooth_action_row(
            "general-hide-to-tray",
            "Hide settings window",
            "Minimize Settings Studio cleanly to the Windows notification tray",
            "Hide to tray",
            ButtonVariant::Secondary,
            false,
            appearance,
            cx.listener(|this, _, _, cx| {
                this.store.read(cx).hide_main_window();
                this.overlay_notice = Some("Settings Studio minimized to system tray.".into());
                cx.notify();
            }),
        );

        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(section_label("Floating overlays", appearance))
            .child(topbar_switch)
            .child(osk_switch)
            .child(dock_row)
            .child(hide_tray_row)
    }
}

impl Render for GeneralScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let appearance = main_window_appearance(self.store.read(cx));

        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(self.render_basics_section(&appearance, cx))
            .child(self.render_overlays_section(&appearance, cx))
    }
}
