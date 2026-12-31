//! Shared, reusable, zero-idle-redraw GPUI design system widgets for Arun.

pub mod card;
pub mod controls;
pub mod glass;
pub mod icons;
pub mod keycap;
pub mod text_input;

pub use card::{
    arun_card, badge, badge_colors, bangla_font, card_box_shadow, section_header, section_label,
    tabular_numerals, ui_font_family, BadgeTone,
};
pub use controls::{
    arun_button, arun_segmented_control, arun_slider_row, arun_switch_row, button_colors,
    clamp_slider_value, feedback_banner, slider_ratio, slider_value_from_ratio,
    slider_value_from_x, smooth_accent_row, smooth_action_row, smooth_row,
    smooth_row_interactive, smooth_segment_row, smooth_select_row, smooth_slider_row,
    ButtonVariant,
};
pub use glass::{
    glass_button, glass_card, glass_panel, glass_sidebar, glass_specular_sheen, glass_toolbar,
    layered_glass_shadow, overlay_backdrop_layer, overlay_backdrop_mode_switcher,
    overlay_surface_border_color, GlassButton, GlassCard, GlassElevation, GlassPanel, GlassSidebar,
    GlassToolbar,
};
pub use icons::{
    arun_logo_element, arun_logo_image, vector_icon, ICON_AVRO_MOUSE, ICON_CHECK,
    ICON_CHEVRON_DOWN, ICON_CHEVRON_RIGHT, ICON_CLOSE, ICON_COPY, ICON_LAYOUT, ICON_MIC,
    ICON_MIC_ACTIVE, ICON_MINIMIZE, ICON_NAV_ABOUT, ICON_NAV_APPEARANCE, ICON_NAV_DASHBOARD,
    ICON_NAV_DICTIONARY, ICON_NAV_GENERAL, ICON_NAV_LAYOUTS, ICON_NAV_PHONETIC,
    ICON_NAV_PREDICTION, ICON_NAV_SHORTCUTS, ICON_NAV_TOOLS, ICON_NAV_VOICE, ICON_REFRESH,
    ICON_SEARCH, ICON_SETTINGS, ICON_TRASH, ICON_TRAY,
};
pub use keycap::{
    arun_keycap, arun_keycap_button, format_keycap_output, keycap_colors, KeycapState,
};
pub use text_input::{
    content_offset_to_masked, masked_display_string, masked_offset_to_content,
    next_grapheme_boundary, normalize_input_text, offset_from_utf16, offset_to_utf16,
    previous_grapheme_boundary, register_text_input_keybindings, ArunTextInput,
};
