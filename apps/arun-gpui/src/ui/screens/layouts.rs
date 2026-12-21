//! Keyboard Layouts Gallery, 4-layer 47-key visual preview, .avrolayout importer, and fixed options.

use arun_core::{InputMethodMode, LayoutsConfig, WindowKind};
use arun_layouts::{KeyCode, LayoutDefinition};
use arun_runtime::services::{get_layout_definition, import_avrolayout_xml, list_layouts};
use arun_runtime::LayoutSummary;
use gpui::{
    div, prelude::*, px, Context, Entity, FontWeight, PathPromptOptions, SharedString,
    Subscription, Window,
};

use crate::app_bridge::ArunStore;
use crate::ui::components::{
    arun_button, arun_card, arun_keycap, arun_segmented_control, arun_switch_row, badge,
    section_header, ArunTextInput, BadgeTone, ButtonVariant, KeycapState,
};
use crate::ui::themes::{resolve_window_appearance, ResolvedAppearance};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyLayer {
    Normal,
    Shift,
    AltGr,
    ShiftAltGr,
}

impl KeyLayer {
    fn from_id(id: &str) -> Self {
        match id {
            "shift" => Self::Shift,
            "alt_gr" => Self::AltGr,
            "shift_alt_gr" => Self::ShiftAltGr,
            _ => Self::Normal,
        }
    }

    const fn as_id(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Shift => "shift",
            Self::AltGr => "alt_gr",
            Self::ShiftAltGr => "shift_alt_gr",
        }
    }

    const fn modifiers(self) -> (bool, bool) {
        match self {
            Self::Normal => (false, false),
            Self::Shift => (true, false),
            Self::AltGr => (false, true),
            Self::ShiftAltGr => (true, true),
        }
    }
}

/// Standard 47-key QWERTY main matrix matching `arun_layouts::KeyCode`.
const KEYBOARD_ROWS: [&[(KeyCode, &str)]; 4] = [
    &[
        (KeyCode::Oem3, "`"),
        (KeyCode::Digit1, "1"),
        (KeyCode::Digit2, "2"),
        (KeyCode::Digit3, "3"),
        (KeyCode::Digit4, "4"),
        (KeyCode::Digit5, "5"),
        (KeyCode::Digit6, "6"),
        (KeyCode::Digit7, "7"),
        (KeyCode::Digit8, "8"),
        (KeyCode::Digit9, "9"),
        (KeyCode::Digit0, "0"),
        (KeyCode::Minus, "-"),
        (KeyCode::Plus, "="),
    ],
    &[
        (KeyCode::Q, "Q"),
        (KeyCode::W, "W"),
        (KeyCode::E, "E"),
        (KeyCode::R, "R"),
        (KeyCode::T, "T"),
        (KeyCode::Y, "Y"),
        (KeyCode::U, "U"),
        (KeyCode::I, "I"),
        (KeyCode::O, "O"),
        (KeyCode::P, "P"),
        (KeyCode::Oem4, "["),
        (KeyCode::Oem6, "]"),
        (KeyCode::Oem5, "\\"),
    ],
    &[
        (KeyCode::A, "A"),
        (KeyCode::S, "S"),
        (KeyCode::D, "D"),
        (KeyCode::F, "F"),
        (KeyCode::G, "G"),
        (KeyCode::H, "H"),
        (KeyCode::J, "J"),
        (KeyCode::K, "K"),
        (KeyCode::L, "L"),
        (KeyCode::Oem1, ";"),
        (KeyCode::Oem7, "'"),
    ],
    &[
        (KeyCode::Z, "Z"),
        (KeyCode::X, "X"),
        (KeyCode::C, "C"),
        (KeyCode::V, "V"),
        (KeyCode::B, "B"),
        (KeyCode::N, "N"),
        (KeyCode::M, "M"),
        (KeyCode::Comma, ","),
        (KeyCode::Period, "."),
        (KeyCode::Oem2, "/"),
    ],
];

fn avro_phonetic_reference_output(
    code: KeyCode,
    shift: bool,
    alt_gr: bool,
) -> Option<&'static str> {
    if alt_gr {
        return None;
    }
    let (normal, shifted) = match code {
        KeyCode::Oem3 => ("`", "~"),
        KeyCode::Digit1 => ("১", "!"),
        KeyCode::Digit2 => ("২", "@"),
        KeyCode::Digit3 => ("৩", "#"),
        KeyCode::Digit4 => ("৪", "৳"),
        KeyCode::Digit5 => ("৫", "%"),
        KeyCode::Digit6 => ("৬", "^"),
        KeyCode::Digit7 => ("৭", "&"),
        KeyCode::Digit8 => ("৮", "*"),
        KeyCode::Digit9 => ("৯", "("),
        KeyCode::Digit0 => ("০", ")"),
        KeyCode::Minus => ("-", "_"),
        KeyCode::Plus => ("=", "+"),
        KeyCode::Q => ("ক", "ক"),
        KeyCode::W => ("ও", "ও"),
        KeyCode::E => ("ে", "এ"),
        KeyCode::R => ("র", "ড়"),
        KeyCode::T => ("ত", "ট"),
        KeyCode::Y => ("য়", "য"),
        KeyCode::U => ("ু", "উ"),
        KeyCode::I => ("ি", "ই"),
        KeyCode::O => ("ো", "ও"),
        KeyCode::P => ("প", "ফ"),
        KeyCode::Oem4 => ("[", "{"),
        KeyCode::Oem6 => ("]", "}"),
        KeyCode::Oem5 => ("\\", "|"),
        KeyCode::A => ("া", "আ"),
        KeyCode::S => ("স", "শ"),
        KeyCode::D => ("দ", "ড"),
        KeyCode::F => ("ফ", "ফ"),
        KeyCode::G => ("গ", "ঘ"),
        KeyCode::H => ("হ", "ঃ"),
        KeyCode::J => ("জ", "ঝ"),
        KeyCode::K => ("ক", "খ"),
        KeyCode::L => ("ল", "ল"),
        KeyCode::Oem1 => (";", ":"),
        KeyCode::Oem7 => ("'", "\""),
        KeyCode::Z => ("য", "জ"),
        KeyCode::X => ("ক্স", "ক্স"),
        KeyCode::C => ("চ", "ছ"),
        KeyCode::V => ("ভ", "ভ"),
        KeyCode::B => ("ব", "ভ"),
        KeyCode::N => ("ন", "ণ"),
        KeyCode::M => ("ম", "ম"),
        KeyCode::Comma => (",", "<"),
        KeyCode::Period => ("।", ">"),
        KeyCode::Oem2 => ("/", "?"),
        _ => return None,
    };
    Some(if shift { shifted } else { normal })
}

/// Keyboard Layouts Gallery, 4-layer 47-key inspector, `.avrolayout` importer, and fixed options.
pub struct LayoutsScreen {
    store: Entity<ArunStore>,
    _subscription: Subscription,
    layouts: Vec<LayoutSummary>,
    inspected_layout_id: String,
    layout_def: Option<LayoutDefinition>,
    active_layer: KeyLayer,
    filename_input: Entity<ArunTextInput>,
    xml_input: Entity<ArunTextInput>,
    import_status: Option<(bool, String)>,
}

impl LayoutsScreen {
    /// Creates a new [`LayoutsScreen`] bound to `store`.
    pub fn new(store: Entity<ArunStore>, cx: &mut Context<Self>) -> Self {
        let (appearance, layouts, active_id, layout_def) = {
            let snap = store.read(cx);
            let appearance = resolve_window_appearance(
                &snap.config.appearance,
                WindowKind::Main,
                snap.system_is_dark,
            );
            let layouts = list_layouts(&snap.state);
            let active_id = if snap.config.layouts.active_layout_id.trim().is_empty() {
                "avrophonetic".to_string()
            } else {
                snap.config.layouts.active_layout_id.clone()
            };
            let layout_def = get_layout_definition(&snap.state, &active_id).ok();
            (appearance, layouts, active_id, layout_def)
        };

        let filename_input = cx.new(|cx| {
            ArunTextInput::new("my_layout.avrolayout", appearance.clone(), cx)
                .with_monospace(true)
                .with_text("custom_layout.avrolayout")
        });

        let xml_input = cx.new(|cx| {
            ArunTextInput::new(
                "<Layout><LayoutName>My Layout</LayoutName>...</Layout>",
                appearance,
                cx,
            )
            .with_multiline(true)
            .with_monospace(true)
        });

        let subscription = cx.observe(&store, |this, store, cx| {
            let (appearance, layouts, active_id) = {
                let snap = store.read(cx);
                let appearance = resolve_window_appearance(
                    &snap.config.appearance,
                    WindowKind::Main,
                    snap.system_is_dark,
                );
                let layouts = list_layouts(&snap.state);
                let active_id = snap.config.layouts.active_layout_id.clone();
                (appearance, layouts, active_id)
            };
            this.layouts = layouts;
            if !active_id.is_empty() && this.inspected_layout_id != active_id {
                this.select_inspected_layout(active_id, cx);
            }
            this.filename_input.update(cx, |input, cx| {
                input.set_appearance(appearance.clone(), cx);
            });
            this.xml_input.update(cx, |input, cx| {
                input.set_appearance(appearance, cx);
            });
            cx.notify();
        });

        Self {
            store,
            _subscription: subscription,
            layouts,
            inspected_layout_id: active_id,
            layout_def,
            active_layer: KeyLayer::Normal,
            filename_input,
            xml_input,
            import_status: None,
        }
    }

    fn select_inspected_layout(&mut self, layout_id: String, cx: &mut Context<Self>) {
        let state = self.store.read(cx).state.clone();
        self.inspected_layout_id = layout_id;
        self.layout_def = get_layout_definition(&state, &self.inspected_layout_id).ok();
        cx.notify();
    }

    fn activate_layout(&mut self, layout: &LayoutSummary, cx: &mut Context<Self>) {
        let mode = if layout.is_phonetic || layout.id == "avrophonetic" {
            InputMethodMode::Phonetic
        } else {
            InputMethodMode::FixedLayout {
                id: layout.id.clone(),
            }
        };
        let layout_id = layout.id.clone();
        let layout_name = layout.name.clone();
        self.select_inspected_layout(layout_id, cx);
        self.store.update(cx, |s, cx| {
            s.set_input_mode(mode, cx);
            s.set_feedback(true, format!("Active layout set to {layout_name}."), cx);
        });
    }

    fn process_xml_import(
        &mut self,
        file_name: String,
        xml_content: String,
        clear_xml_on_success: bool,
        cx: &mut Context<Self>,
    ) {
        let state = self.store.read(cx).state.clone();
        match import_avrolayout_xml(&state, &file_name, &xml_content) {
            Ok(summary) => {
                self.layouts = list_layouts(&state);
                self.inspected_layout_id = summary.id.clone();
                self.layout_def = get_layout_definition(&state, &summary.id).ok();
                if clear_xml_on_success {
                    self.xml_input.update(cx, |input, cx| {
                        input.set_text(String::new(), cx);
                    });
                }
                let msg = format!("Imported layout \"{}\" ({}).", summary.name, summary.id);
                self.import_status = Some((true, msg.clone()));
                self.store.update(cx, |s, cx| {
                    s.sync_from_runtime(cx);
                    s.set_feedback(true, msg, cx);
                });
                cx.notify();
            }
            Err(err) => {
                self.import_status = Some((false, err));
                cx.notify();
            }
        }
    }

    fn open_file_picker(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Select .avrolayout XML file".into()),
        });

        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("custom_layout.avrolayout")
                .to_string();

            match std::fs::read_to_string(&path) {
                Ok(content) => {
                    let _ = this.update(cx, |screen, cx| {
                        screen.filename_input.update(cx, |input, cx| {
                            input.set_text(file_name.clone(), cx);
                        });
                        screen.xml_input.update(cx, |input, cx| {
                            input.set_text(content.clone(), cx);
                        });
                        screen.process_xml_import(file_name, content, true, cx);
                    });
                }
                Err(err) => {
                    let _ = this.update(cx, |screen, cx| {
                        screen.import_status = Some((false, format!("Failed to read file: {err}")));
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn update_layout_option(
        store: &Entity<ArunStore>,
        cx: &mut gpui::App,
        label: &'static str,
        mutate: impl FnOnce(&mut LayoutsConfig),
    ) {
        store.update(cx, |s, cx| {
            let mut next = s.config.clone();
            mutate(&mut next.layouts);
            if s.update_config(next, cx).is_ok() {
                s.set_feedback(true, label, cx);
            }
        });
    }

    fn render_gallery(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active_layout_id = {
            let snap = self.store.read(cx);
            match &snap.typing_status.input_mode {
                InputMethodMode::Phonetic => "avrophonetic".to_string(),
                InputMethodMode::FixedLayout { id } => id.clone(),
            }
        };
        let p = &appearance.palette;

        let mut grid = div().grid().grid_cols(3).gap_3();
        for (idx, layout) in self.layouts.iter().enumerate() {
            let is_active = active_layout_id == layout.id;
            let is_inspected = self.inspected_layout_id == layout.id;
            let kind_badge = if layout.is_phonetic {
                "Phonetic"
            } else if layout.is_builtin {
                "Built-in"
            } else {
                "Custom"
            };
            let description = if !layout.comment.trim().is_empty() {
                layout.comment.clone()
            } else if !layout.developer.trim().is_empty() {
                format!("By {}", layout.developer)
            } else {
                "By ARUN".to_string()
            };

            let layout_for_activate = layout.clone();
            let layout_id_for_preview = layout.id.clone();

            grid = grid.child(
                div()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .gap_3()
                    .rounded(px(appearance.radius_md_px()))
                    .border_1()
                    .border_color(if is_active || is_inspected {
                        p.border_strong
                    } else {
                        p.border
                    })
                    .bg(if is_active { p.accent_soft } else { p.elevated })
                    .p_3p5()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text_primary)
                                            .child(SharedString::from(layout.name.clone())),
                                    )
                                    .child(badge(kind_badge, BadgeTone::Neutral, appearance)),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .child(SharedString::from(description)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().child(arun_button(
                                ("layout-activate", idx),
                                if is_active { "Active" } else { "Activate" },
                                if is_active {
                                    ButtonVariant::Primary
                                } else {
                                    ButtonVariant::Secondary
                                },
                                is_active,
                                appearance,
                                cx.listener(move |this, _, _, cx| {
                                    this.activate_layout(&layout_for_activate, cx);
                                }),
                            )))
                            .child(arun_button(
                                ("layout-preview", idx),
                                "Preview",
                                ButtonVariant::Ghost,
                                false,
                                appearance,
                                cx.listener(move |this, _, _, cx| {
                                    this.select_inspected_layout(layout_id_for_preview.clone(), cx);
                                }),
                            )),
                    ),
            );
        }

        arun_card(appearance)
            .gap_4()
            .child(section_header(
                "Keyboard Layouts Gallery",
                "Switch active Bangla input method or inspect keymaps across built-in & imported layouts",
                None,
                appearance,
            ))
            .child(grid)
    }

    fn render_keymap_preview(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = &appearance.palette;
        let (shift, alt_gr) = self.active_layer.modifiers();
        let is_phonetic = self.inspected_layout_id == "avrophonetic";
        let layout_title = self
            .layout_def
            .as_ref()
            .map(|d| d.metadata.name.as_str())
            .filter(|n| !n.trim().is_empty())
            .unwrap_or(self.inspected_layout_id.as_str());

        let layer_control = arun_segmented_control(
            "layout-layer",
            &[
                ("normal", "Normal"),
                ("shift", "Shift"),
                ("alt_gr", "AltGr"),
                ("shift_alt_gr", "Shift + AltGr"),
            ],
            self.active_layer.as_id(),
            false,
            appearance,
            cx.listener(|this, val, _, cx| {
                this.active_layer = KeyLayer::from_id(val);
                cx.notify();
            }),
        );

        let mut matrix = div()
            .flex()
            .flex_col()
            .gap_1p5()
            .rounded(px(appearance.radius_md_px()))
            .border_1()
            .border_color(p.border)
            .bg(p.elevated)
            .p_3();

        for row in KEYBOARD_ROWS {
            let mut row_div = div().flex().items_center().justify_center().gap_1();
            for (code, legend) in row {
                let output = if is_phonetic {
                    avro_phonetic_reference_output(*code, shift, alt_gr)
                } else {
                    self.layout_def
                        .as_ref()
                        .and_then(|def| def.keys.get(code))
                        .and_then(|slot| slot.resolve(shift, alt_gr))
                };
                row_div = row_div.child(arun_keycap(
                    *legend,
                    output,
                    KeycapState {
                        compact: true,
                        ..Default::default()
                    },
                    appearance,
                ));
            }
            matrix = matrix.child(row_div);
        }

        arun_card(appearance)
            .gap_3p5()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div().flex_1().min_w(px(220.0)).child(section_header(
                            format!("Keymap Preview — {layout_title}"),
                            "Switch modifier layers to inspect Normal, Shift, AltGr, and Shift + AltGr Bangla outputs",
                            None,
                            appearance,
                        )),
                    )
                    .child(layer_control),
            )
            .child(matrix)
    }

    fn render_bottom_row(
        &self,
        appearance: &ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let layouts_cfg = self.store.read(cx).config.layouts.clone();
        let p = &appearance.palette;

        let choose_btn = arun_button(
            "layout-choose-file",
            "Choose File",
            ButtonVariant::Secondary,
            false,
            appearance,
            cx.listener(|this, _, _, cx| {
                this.open_file_picker(cx);
            }),
        );

        let import_btn = arun_button(
            "layout-import-xml",
            "Import Layout XML",
            ButtonVariant::Primary,
            false,
            appearance,
            cx.listener(|this, _, _, cx| {
                let file_name = this.filename_input.read(cx).text().trim().to_string();
                let xml = this.xml_input.read(cx).text().to_string();
                if xml.trim().is_empty() {
                    this.import_status = Some((
                        false,
                        "Paste .avrolayout XML content or select a file first.".into(),
                    ));
                    cx.notify();
                    return;
                }
                let effective_name = if file_name.is_empty() {
                    "custom_layout.avrolayout".to_string()
                } else {
                    file_name
                };
                this.process_xml_import(effective_name, xml, true, cx);
            }),
        );

        let mut importer_card = arun_card(appearance)
            .gap_3()
            .child(section_header(
                "Import .avrolayout XML",
                "Import custom Avro v5 layout XML files safely",
                None,
                appearance,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(choose_btn)
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("Select a .avrolayout / .xml file or paste XML below"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_secondary)
                            .child("Layout File Name"),
                    )
                    .child(self.filename_input.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_secondary)
                            .child("XML Payload"),
                    )
                    .child(self.xml_input.clone()),
            )
            .child(div().flex().child(import_btn));

        if let Some((ok, msg)) = &self.import_status {
            importer_card = importer_card.child(
                div()
                    .rounded(px(appearance.radius_sm_px()))
                    .border_1()
                    .border_color(if *ok {
                        p.success.alpha(0.35)
                    } else {
                        p.danger.alpha(0.35)
                    })
                    .bg(if *ok { p.success_bg } else { p.danger_bg })
                    .px_3()
                    .py_2()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if *ok { p.success } else { p.danger })
                    .child(SharedString::from(msg.clone())),
            );
        }

        let switches: [(&str, &str, &str, bool, &str); 5] = [
            (
                "layout-full-old-style",
                "Full Old-Style Typing",
                "Buffer pre-base Kars (ি, ে, ৈ) before consonant entry",
                layouts_cfg.full_old_style,
                "Full old-style typing updated.",
            ),
            (
                "layout-old-style-reph",
                "Old-Style Reph",
                "Automatically reorder Reph (র্) after consonant clusters",
                layouts_cfg.old_style_reph,
                "Old-style Reph preference updated.",
            ),
            (
                "layout-vowel-formatting",
                "Automatic Vowel Formatting",
                "Normalize independent vowels and Kars automatically",
                layouts_cfg.vowel_formatting,
                "Vowel formatting preference updated.",
            ),
            (
                "layout-fix-chandrabindu",
                "Fix Chandrabindu Position",
                "Move Chandrabindu (ঁ) after vowel Kar signs",
                layouts_cfg.fix_chandrabindu,
                "Chandrabindu positioning updated.",
            ),
            (
                "layout-numpad-bangla",
                "Bangla Digits on Numpad",
                "Type ০–৯ when pressing numeric keypad keys",
                layouts_cfg.numpad_bangla,
                "Numpad Bangla digits preference updated.",
            ),
        ];

        let mut options_card = arun_card(appearance).gap_3().child(section_header(
            "Fixed Layout Behavior",
            "Configure Kar ordering, Reph placement, and numpad numerals",
            None,
            appearance,
        ));

        for (idx, (id, label, desc, checked, feedback_msg)) in switches.into_iter().enumerate() {
            let store = self.store.clone();
            options_card = options_card.child(arun_switch_row(
                id,
                label,
                desc,
                checked,
                false,
                appearance,
                move |next_val, _, cx| {
                    Self::update_layout_option(&store, cx, feedback_msg, |cfg| match idx {
                        0 => cfg.full_old_style = next_val,
                        1 => cfg.old_style_reph = next_val,
                        2 => cfg.vowel_formatting = next_val,
                        3 => cfg.fix_chandrabindu = next_val,
                        _ => cfg.numpad_bangla = next_val,
                    });
                },
            ));
        }

        div()
            .grid()
            .grid_cols(2)
            .gap_4()
            .child(importer_card)
            .child(options_card)
    }
}

impl Render for LayoutsScreen {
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
            .child(self.render_gallery(&appearance, cx))
            .child(self.render_keymap_preview(&appearance, cx))
            .child(self.render_bottom_row(&appearance, cx))
    }
}
