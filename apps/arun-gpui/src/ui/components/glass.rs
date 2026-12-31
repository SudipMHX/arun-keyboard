//! Reusable Liquid Glass UI primitives (`GlassPanel`, `GlassSidebar`, `GlassToolbar`,
//! `GlassButton`, and `GlassCard`).
//!
//! Surface wash ratios, translucent layered borders, and top-edge specular highlight
//! inspirations draw from MIT-licensed patterns in RustyFiles (`gelenmedya/rustyfiles`),
//! adapted to ARUN's zero-idle-redraw 13-theme GPUI architecture.

use gpui::{
    div, img, linear_color_stop, linear_gradient, point, prelude::*, px, App, BoxShadow,
    ClickEvent, CursorStyle, Div, ElementId, FontWeight, Hsla, IntoElement, MouseButton,
    ObjectFit, ParentElement, Pixels, Role, SharedString, Stateful, StyleRefinement, Styled,
    Window,
};

use crate::platform::{monitor_full_rect_for_window, window_screen_rect, WallpaperSnapshot};
use crate::ui::components::controls::{button_colors, ButtonVariant};
use crate::ui::themes::{BackdropMode, ResolvedAppearance};

/// Structural depth tier controlling shadow spread and inner specular intensity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GlassElevation {
    /// Subtle flush chrome (headers, compact toolbars).
    Toolbar,
    /// Primary structural rail or panel (sidebar, settings shell).
    Panel,
    /// Elevated content card inside panels.
    Card,
    /// Floating non-activating overlay (floating bar, candidate list, voice pill).
    Overlay,
    /// Interactive glass pill/button control.
    Button,
}

/// Computes multi-layered outer drop shadows and optional top-edge inner specular highlight.
///
/// Returns an empty vector when `shadow_intensity == 0` and specular highlights are disabled
/// so low-performance and flat/brutalist themes pay zero shadow overhead.
pub fn layered_glass_shadow(
    appearance: &ResolvedAppearance,
    elevation: GlassElevation,
) -> Vec<BoxShadow> {
    let mut shadows = Vec::with_capacity(3);
    let factor = f32::from(appearance.shadow_intensity.min(100)) / 100.0;

    if factor > 0.0 {
        let base_alpha = appearance.palette.shadow_color.a;
        let (ambient_y, ambient_blur, ambient_scale, contact_blur, contact_scale) = match elevation
        {
            GlassElevation::Toolbar => (2.0, 8.0, 0.35, 2.0, 0.20),
            GlassElevation::Panel => (4.0, 14.0, 0.50, 3.0, 0.24),
            GlassElevation::Card => (5.0, 18.0, 0.65, 4.0, 0.28),
            GlassElevation::Overlay => (8.0, 22.0, 0.80, 4.0, 0.34),
            GlassElevation::Button => (2.0, 6.0, 0.32, 1.5, 0.22),
        };

        let ambient_a = (base_alpha * (0.28 + 0.58 * factor) * ambient_scale).clamp(0.02, 0.44);
        shadows.push(BoxShadow {
            color: appearance.palette.shadow_color.alpha(ambient_a),
            offset: point(px(0.0), px((ambient_y * factor).max(1.0))),
            blur_radius: px((ambient_blur * factor).max(2.0)),
            spread_radius: px(0.0),
            inset: false,
        });

        if !appearance.low_performance_mode {
            let contact_a = (base_alpha * (0.24 + 0.46 * factor) * contact_scale).clamp(0.02, 0.30);
            shadows.push(BoxShadow {
                color: appearance.palette.shadow_color.alpha(contact_a),
                offset: point(px(0.0), px(1.0)),
                blur_radius: px((contact_blur * factor).max(1.0)),
                spread_radius: px(0.0),
                inset: false,
            });
        }
    }

    if !appearance.low_performance_mode
        && !appearance.no_transparency_mode
        && appearance.glass_specular.a > 0.01
    {
        let rim_strength = match elevation {
            GlassElevation::Button => 0.72,
            GlassElevation::Toolbar => 0.80,
            GlassElevation::Panel | GlassElevation::Card | GlassElevation::Overlay => 1.0,
        };
        shadows.push(BoxShadow {
            color: appearance
                .glass_specular
                .alpha((appearance.glass_specular.a * rim_strength).clamp(0.02, 0.95)),
            offset: point(px(0.0), px(1.0)),
            blur_radius: px(0.0),
            spread_radius: px(0.0),
            inset: true,
        });
    }

    shadows
}

/// Optional 1px luminous top-edge reflection line for liquid-glass containers.
pub fn glass_specular_sheen(appearance: &ResolvedAppearance) -> Option<Div> {
    if appearance.low_performance_mode
        || appearance.no_transparency_mode
        || appearance.border_radius_px == 0
        || appearance.glass_specular.a <= 0.01
    {
        return None;
    }

    let edge = appearance.glass_specular;
    let soft = edge.alpha((edge.a * 0.25).clamp(0.01, 0.35));
    let sheen = linear_gradient(
        90.0,
        linear_color_stop(Hsla::transparent_black(), 0.0),
        linear_color_stop(edge, 0.35),
    );
    let _ = soft;

    Some(
        div()
            .absolute()
            .top_0()
            .left(px(8.0))
            .right(px(8.0))
            .h(px(1.0))
            .bg(sheen),
    )
}

fn apply_glass_chrome(
    mut container: Div,
    bg: Hsla,
    radius: Pixels,
    elevation: GlassElevation,
    appearance: &ResolvedAppearance,
) -> Div {
    let border_color = if appearance.is_glass_backdrop {
        appearance.glass_border
    } else {
        appearance.palette.border
    };

    container = container
        .relative()
        .bg(bg)
        .text_color(appearance.palette.text_primary)
        .font_family(appearance.font_ui)
        .rounded(radius)
        .border_color(border_color);

    if appearance.border_width_px == 0 {
        container = container.border_0();
    } else {
        container = container.border(px(f32::from(appearance.border_width_px)));
    }

    let shadows = layered_glass_shadow(appearance, elevation);
    if !shadows.is_empty() {
        container = container.shadow(shadows);
    }

    if let Some(sheen) = glass_specular_sheen(appearance) {
        container = container.child(sheen);
    }

    container
}

/// Frosted translucent surface panel with soft borders, layered shadow, and subtle top reflection.
pub struct GlassPanel(Div);

impl GlassPanel {
    /// Creates a new [`GlassPanel`] styled for `appearance`.
    pub fn new(appearance: &ResolvedAppearance) -> Self {
        let base = div().flex().flex_col();
        Self(apply_glass_chrome(
            base,
            appearance.glass_panel_bg,
            px(appearance.radius_md_px()),
            GlassElevation::Panel,
            appearance,
        ))
    }
}

impl Styled for GlassPanel {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}

impl ParentElement for GlassPanel {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui::AnyElement>) {
        self.0.extend(elements);
    }
}

impl IntoElement for GlassPanel {
    type Element = Div;

    fn into_element(self) -> Self::Element {
        self.0
    }
}

/// Convenience constructor returning a themed [`GlassPanel`].
pub fn glass_panel(appearance: &ResolvedAppearance) -> GlassPanel {
    GlassPanel::new(appearance)
}

/// Frosted translucent vertical navigation sidebar container.
pub struct GlassSidebar(Div);

impl GlassSidebar {
    /// Creates a new [`GlassSidebar`] rail styled for `appearance`.
    pub fn new(appearance: &ResolvedAppearance) -> Self {
        let base = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .h_full()
            .p_3()
            .gap_2();
        Self(apply_glass_chrome(
            base,
            appearance.glass_sidebar_bg,
            px(appearance.radius_md_px()),
            GlassElevation::Panel,
            appearance,
        ))
    }
}

impl Styled for GlassSidebar {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}

impl ParentElement for GlassSidebar {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui::AnyElement>) {
        self.0.extend(elements);
    }
}

impl IntoElement for GlassSidebar {
    type Element = Div;

    fn into_element(self) -> Self::Element {
        self.0
    }
}

/// Convenience constructor returning a themed [`GlassSidebar`].
pub fn glass_sidebar(appearance: &ResolvedAppearance) -> GlassSidebar {
    GlassSidebar::new(appearance)
}

/// Frosted translucent horizontal toolbar / window header bar.
pub struct GlassToolbar(Div);

impl GlassToolbar {
    /// Creates a new [`GlassToolbar`] styled for `appearance`.
    pub fn new(appearance: &ResolvedAppearance) -> Self {
        let base = div().flex().items_center().justify_between().w_full();
        Self(apply_glass_chrome(
            base,
            appearance.glass_toolbar_bg,
            px(appearance.radius_md_px()),
            GlassElevation::Toolbar,
            appearance,
        ))
    }

    /// Creates a full-bleed top titlebar variant with bottom hairline border only.
    pub fn titlebar(appearance: &ResolvedAppearance) -> Self {
        let border_color = if appearance.is_glass_backdrop {
            appearance.glass_border
        } else {
            appearance.palette.border
        };
        let mut bar = div()
            .relative()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .h(px(36.0))
            .flex_shrink_0()
            .bg(appearance.glass_toolbar_bg)
            .text_color(appearance.palette.text_primary)
            .font_family(appearance.font_ui)
            .border_b_1()
            .border_color(border_color);

        if let Some(sheen) = glass_specular_sheen(appearance) {
            bar = bar.child(sheen);
        }

        Self(bar)
    }
}

impl Styled for GlassToolbar {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}

impl ParentElement for GlassToolbar {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui::AnyElement>) {
        self.0.extend(elements);
    }
}

impl IntoElement for GlassToolbar {
    type Element = Div;

    fn into_element(self) -> Self::Element {
        self.0
    }
}

/// Convenience constructor returning a themed [`GlassToolbar`].
pub fn glass_toolbar(appearance: &ResolvedAppearance) -> GlassToolbar {
    GlassToolbar::new(appearance)
}

/// Elevated translucent content card with layered glass reflection and shadow.
pub struct GlassCard(Div);

impl GlassCard {
    /// Creates a new [`GlassCard`] container styled for `appearance`.
    pub fn new(appearance: &ResolvedAppearance) -> Self {
        let base = div().flex().flex_col().p_5();
        Self(apply_glass_chrome(
            base,
            appearance.glass_card_bg,
            px(appearance.radius_md_px()),
            GlassElevation::Card,
            appearance,
        ))
    }
}

impl Styled for GlassCard {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}

impl ParentElement for GlassCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui::AnyElement>) {
        self.0.extend(elements);
    }
}

impl IntoElement for GlassCard {
    type Element = Div;

    fn into_element(self) -> Self::Element {
        self.0
    }
}

/// Convenience constructor returning a themed [`GlassCard`].
pub fn glass_card(appearance: &ResolvedAppearance) -> GlassCard {
    GlassCard::new(appearance)
}

/// Interactive translucent liquid-glass button with specular rim and accessible focus ring.
pub struct GlassButton(Stateful<Div>);

impl GlassButton {
    /// Builds a new [`GlassButton`] matching `variant`, `disabled`, and `appearance`.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        variant: ButtonVariant,
        disabled: bool,
        appearance: &ResolvedAppearance,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self(glass_button(
            id, label, variant, disabled, appearance, on_click,
        ))
    }
}

impl Styled for GlassButton {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}

impl ParentElement for GlassButton {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui::AnyElement>) {
        self.0.extend(elements);
    }
}

impl IntoElement for GlassButton {
    type Element = Stateful<Div>;

    fn into_element(self) -> Self::Element {
        self.0
    }
}

/// Constructs an interactive frosted [`Stateful<Div>`] button with soft border, top rim reflection,
/// and smooth hover/pressed transitions.
pub fn glass_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    variant: ButtonVariant,
    disabled: bool,
    appearance: &ResolvedAppearance,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let label = label.into();
    let (base_bg, fg, base_border, base_hover, base_active) = button_colors(variant, appearance);

    let (bg, border, hover_bg, active_bg) = if appearance.is_glass_backdrop {
        match variant {
            ButtonVariant::Secondary => (
                appearance.glass_card_bg,
                appearance.glass_border,
                if appearance.is_dark {
                    appearance.glass_card_bg.alpha(0.76)
                } else {
                    appearance.glass_specular.alpha(0.85)
                },
                appearance.palette.elevated,
            ),
            ButtonVariant::Ghost => (
                Hsla::transparent_black(),
                Hsla::transparent_black(),
                appearance.palette.hover,
                appearance.glass_panel_bg,
            ),
            ButtonVariant::Primary => (
                base_bg.alpha(0.92),
                appearance.glass_specular.alpha(0.32),
                base_hover,
                base_active,
            ),
            ButtonVariant::Danger => (base_bg, base_border, base_hover, base_active),
        }
    } else {
        (base_bg, base_border, base_hover, base_active)
    };

    let border_w = f32::from(appearance.border_width_px.max(1));
    let focus_ring_color = appearance.palette.accent;
    let strong_border = appearance.palette.border_strong;

    let mut btn = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .flex()
        .items_center()
        .justify_center()
        .gap_1p5()
        .px_3p5()
        .py_1p5()
        .rounded(px(appearance.radius_sm_px()))
        .border(px(border_w))
        .border_color(border)
        .bg(bg)
        .text_color(fg)
        .font_family(appearance.font_ui)
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .child(label);

    if !matches!(variant, ButtonVariant::Ghost) {
        let shadows = layered_glass_shadow(appearance, GlassElevation::Button);
        if !shadows.is_empty() {
            btn = btn.shadow(shadows);
        }
    }

    if disabled {
        btn = btn.opacity(0.55).cursor(CursorStyle::OperationNotAllowed);
    } else {
        btn = btn
            .focusable()
            .tab_stop(true)
            .cursor_pointer()
            .hover(move |s| {
                let s = s.bg(hover_bg);
                if matches!(variant, ButtonVariant::Secondary) {
                    s.border_color(strong_border)
                } else {
                    s
                }
            })
            .active(move |s| s.bg(active_bg))
            .focus_visible(move |s| s.border_2().border_color(focus_ring_color))
            .on_click(move |event, window, cx| on_click(event, window, cx));
    }

    btn
}

/// Returns the rounded border stroke color for floating overlay surfaces (`TopBar`, `OSK`, etc.).
pub fn overlay_surface_border_color(appearance: &ResolvedAppearance) -> Hsla {
    appearance
        .smooth
        .edge
        .unwrap_or_else(|| appearance.smooth.rim_top.alpha(0.38))
}

/// Builds the positioned backdrop layer (`Wallpaper`, `Live` frosted glass, or `Solid`) wrapped
/// inside `.absolute().inset_0().rounded(radius).overflow_hidden()` so parent outer shadows never clip.
pub fn overlay_backdrop_layer(
    appearance: &ResolvedAppearance,
    radius: Pixels,
    wallpaper: Option<&WallpaperSnapshot>,
    hwnd: isize,
    dpi_scale: f32,
    container_offset: (f32, f32),
    live_veil_scale: f32,
) -> Div {
    let mut layer = div()
        .absolute()
        .inset_0()
        .rounded(radius)
        .overflow_hidden();

    let s = &appearance.smooth;
    if appearance.backdrop_mode == BackdropMode::Wallpaper
        && !appearance.low_performance_mode
        && !appearance.no_transparency_mode
    {
        layer = layer.bg(s.solid);
        if let Some(wp) = wallpaper {
            let scale_dpi = dpi_scale.max(0.5);
            let wp_img = if let (Some((wl, wt, _, _)), Some((ml, mt, mr, mb))) = (
                window_screen_rect(hwnd),
                monitor_full_rect_for_window(hwnd),
            ) {
                let mon_w = (mr - ml).max(1) as f32;
                let mon_h = (mb - mt).max(1) as f32;
                let img_w = wp.width.max(1) as f32;
                let img_h = wp.height.max(1) as f32;
                let scale = (mon_w / img_w).max(mon_h / img_h);
                let disp_pw = img_w * scale;
                let disp_ph = img_h * scale;
                let disp_px = ml as f32 + (mon_w - disp_pw) * 0.5;
                let disp_py = mt as f32 + (mon_h - disp_ph) * 0.5;
                img(wp.render_image.clone())
                    .absolute()
                    .left(px((disp_px - wl as f32) / scale_dpi - container_offset.0))
                    .top(px((disp_py - wt as f32) / scale_dpi - container_offset.1))
                    .w(px(disp_pw / scale_dpi))
                    .h(px(disp_ph / scale_dpi))
            } else {
                img(wp.render_image.clone())
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Cover)
            };
            layer = layer.child(wp_img);
        }
        return layer.child(
            div().absolute().inset_0().bg(linear_gradient(
                180.0,
                linear_color_stop(s.tint_top, 0.0),
                linear_color_stop(s.tint_bottom, 1.0),
            )),
        );
    }

    if appearance.backdrop_mode == BackdropMode::Live
        && !appearance.low_performance_mode
        && !appearance.no_transparency_mode
    {
        let top = s.tint_top.alpha((s.tint_top.a * live_veil_scale).clamp(0.24, 0.88));
        let bot = s
            .tint_bottom
            .alpha((s.tint_bottom.a * live_veil_scale).clamp(0.28, 0.90));
        return layer.bg(linear_gradient(
            180.0,
            linear_color_stop(top, 0.0),
            linear_color_stop(bot, 1.0),
        ));
    }

    layer.bg(s.solid)
}

/// Compact 3-segment switcher (`Live | Wallpaper | Solid`) for floating overlays.
pub fn overlay_backdrop_mode_switcher(
    id_prefix: &'static str,
    active_mode: BackdropMode,
    appearance: &ResolvedAppearance,
    on_select: impl Fn(&'static str, &mut Window, &mut App) + Clone + 'static,
) -> Div {
    let s = &appearance.smooth;
    let hover_bg = s.card_hover;
    let text_color = s.text;
    let current = active_mode.as_str();

    let mut row = div()
        .flex()
        .items_center()
        .gap_0p5()
        .p_0p5()
        .rounded(px(appearance.radius_sm_px()))
        .bg(s.well)
        .border_1()
        .border_color(s.line);

    for (idx, (val, label)) in [
        ("live", "Live"),
        ("wallpaper", "Wallpaper"),
        ("solid", "Solid"),
    ]
    .into_iter()
    .enumerate()
    {
        let selected = current == val;
        let handler = on_select.clone();
        row = row.child(
            div()
                .id((id_prefix, idx))
                .role(Role::RadioButton)
                .aria_selected(selected)
                .flex()
                .items_center()
                .justify_center()
                .flex_1()
                .h(px(21.0))
                .px_1p5()
                .rounded(px((appearance.radius_sm_px() - 2.0).max(2.0)))
                .bg(if selected {
                    s.accent_fill
                } else {
                    Hsla::transparent_black()
                })
                .text_color(if selected { s.on_accent } else { s.dim })
                .text_size(px(10.5))
                .font_weight(if selected {
                    FontWeight::BOLD
                } else {
                    FontWeight::MEDIUM
                })
                .whitespace_nowrap()
                .cursor(CursorStyle::PointingHand)
                .when(!selected, |d| {
                    d.hover(move |st| st.bg(hover_bg).text_color(text_color))
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| handler(val, window, cx))
                .child(label),
        );
    }

    row
}

#[cfg(test)]
mod tests {
    use arun_core::{AppearanceConfig, WindowKind};

    use super::*;
    use crate::ui::themes::resolve_window_appearance;

    #[test]
    fn glass_shadows_disable_cleanly_in_low_performance_and_flat_modes() {
        let low_perf = AppearanceConfig {
            low_performance_mode: true,
            shadow_intensity: 0,
            ..Default::default()
        };
        let resolved_lp = resolve_window_appearance(&low_perf, WindowKind::Main, true);
        assert!(layered_glass_shadow(&resolved_lp, GlassElevation::Card).is_empty());
        assert!(glass_specular_sheen(&resolved_lp).is_none());

        let dark_glass = AppearanceConfig {
            active_theme: "glassmorphism".into(),
            color_mode: "dark".into(),
            shadow_intensity: 60,
            ..Default::default()
        };
        let resolved_dg = resolve_window_appearance(&dark_glass, WindowKind::Main, true);
        assert!(resolved_dg.is_glass_backdrop);
        let shadows = layered_glass_shadow(&resolved_dg, GlassElevation::Card);
        assert_eq!(shadows.len(), 3);
        assert!(!shadows[0].inset);
        assert!(!shadows[1].inset);
        assert!(shadows[2].inset);
        assert!(glass_specular_sheen(&resolved_dg).is_some());
    }

    #[test]
    fn dark_and_light_glass_washes_remain_translucent_only_when_blur_enabled() {
        for mode in ["dark", "light"] {
            let cfg = AppearanceConfig {
                active_theme: "liquid-glass".into(),
                color_mode: mode.into(),
                blur_enabled: true,
                transparency: 220,
                ..Default::default()
            };
            let main = resolve_window_appearance(&cfg, WindowKind::Main, mode == "dark");
            assert!(main.is_glass_backdrop);
            assert!(main.window_wash.a < 0.75);
            assert!(main.glass_card_bg.a < 0.90);
            assert!(main.glass_sidebar_bg.a < 0.75);
            assert!(main.glass_toolbar_bg.a < 0.75);
        }
    }
}
