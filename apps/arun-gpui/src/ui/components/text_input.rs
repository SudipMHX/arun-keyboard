//! Native GPUI text input entity with full UTF-8/Bangla grapheme, IME, masking, and multiline support.

use std::ops::Range;

use gpui::{
    actions, div, fill, point, prelude::*, px, relative, size, App, Bounds, ClipboardItem, Context,
    CursorStyle, Element, ElementId, ElementInputHandler, EntityInputHandler, FocusHandle,
    Focusable, Font, FontFallbacks, FontStyle, FontWeight, GlobalElementId, KeyBinding, LayoutId,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point,
    ShapedLine, SharedString, Style, TextRun, UTF16Selection, UnderlineStyle, Window, WrappedLine,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::ui::components::card::ui_font_family;
use crate::ui::components::icons::vector_icon;
use crate::ui::themes::{ResolvedAppearance, DEFAULT_BANGLA_FONT_FALLBACKS};

actions!(
    arun_text_input,
    [
        Backspace,
        Delete,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        SelectHome,
        SelectEnd,
        InsertNewline,
        Paste,
        Cut,
        Copy,
    ]
);

/// Registers standard keyboard bindings for [`ArunTextInput`] on the GPUI [`App`].
///
/// Scoped to the `"ArunTextInput"` key context (and `"ArunTextInput && multiline"` for
/// `Enter`) so non-input controls remain unaffected when an input is not focused.
pub fn register_text_input_keybindings(cx: &mut App) {
    let ctx = Some("ArunTextInput");
    let multiline_ctx = Some("ArunTextInput && multiline");

    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, ctx),
        KeyBinding::new("delete", Delete, ctx),
        KeyBinding::new("left", Left, ctx),
        KeyBinding::new("right", Right, ctx),
        KeyBinding::new("shift-left", SelectLeft, ctx),
        KeyBinding::new("shift-right", SelectRight, ctx),
        KeyBinding::new("home", Home, ctx),
        KeyBinding::new("end", End, ctx),
        KeyBinding::new("shift-home", SelectHome, ctx),
        KeyBinding::new("shift-end", SelectEnd, ctx),
        KeyBinding::new("ctrl-a", SelectAll, ctx),
        KeyBinding::new("ctrl-c", Copy, ctx),
        KeyBinding::new("ctrl-x", Cut, ctx),
        KeyBinding::new("ctrl-v", Paste, ctx),
        KeyBinding::new("enter", InsertNewline, multiline_ctx),
    ]);

    #[cfg(target_os = "macos")]
    cx.bind_keys([
        KeyBinding::new("cmd-a", SelectAll, ctx),
        KeyBinding::new("cmd-c", Copy, ctx),
        KeyBinding::new("cmd-x", Cut, ctx),
        KeyBinding::new("cmd-v", Paste, ctx),
    ]);
}

/// Returns the previous extended Unicode grapheme cluster byte boundary before `offset`.
pub fn previous_grapheme_boundary(text: &str, offset: usize) -> usize {
    let clamped = offset.min(text.len());
    text.grapheme_indices(true)
        .rev()
        .find_map(|(idx, _)| (idx < clamped).then_some(idx))
        .unwrap_or(0)
}

/// Returns the next extended Unicode grapheme cluster byte boundary after `offset`.
pub fn next_grapheme_boundary(text: &str, offset: usize) -> usize {
    let clamped = offset.min(text.len());
    text.grapheme_indices(true)
        .find_map(|(idx, _)| (idx > clamped).then_some(idx))
        .unwrap_or(text.len())
}

/// Converts a UTF-16 code-unit offset into a valid UTF-8 byte offset inside `text`.
pub fn offset_from_utf16(text: &str, utf16_offset: usize) -> usize {
    let mut utf8_offset = 0;
    let mut utf16_count = 0;

    for ch in text.chars() {
        if utf16_count >= utf16_offset {
            break;
        }
        utf16_count += ch.len_utf16();
        utf8_offset += ch.len_utf8();
    }

    utf8_offset
}

/// Converts a UTF-8 byte offset inside `text` into a UTF-16 code-unit offset.
pub fn offset_to_utf16(text: &str, utf8_offset: usize) -> usize {
    let clamped = utf8_offset.min(text.len());
    let mut utf16_offset = 0;
    let mut utf8_count = 0;

    for ch in text.chars() {
        if utf8_count >= clamped {
            break;
        }
        utf8_count += ch.len_utf8();
        utf16_offset += ch.len_utf16();
    }

    utf16_offset
}

/// Builds a masked bullet display string (`•` per extended grapheme cluster) for secret inputs.
pub fn masked_display_string(text: &str) -> String {
    let count = text.graphemes(true).count();
    "•".repeat(count)
}

/// Maps a UTF-8 byte offset in real `text` to the corresponding byte offset in `masked_display_string(text)`.
pub fn content_offset_to_masked(text: &str, utf8_offset: usize) -> usize {
    let clamped = utf8_offset.min(text.len());
    let bullet_len = '•'.len_utf8();
    let count = text
        .grapheme_indices(true)
        .take_while(|(idx, _)| *idx < clamped)
        .count();
    count * bullet_len
}

/// Maps a byte offset inside `masked_display_string(text)` back to a grapheme boundary in `text`.
pub fn masked_offset_to_content(text: &str, masked_utf8_offset: usize) -> usize {
    let bullet_len = '•'.len_utf8();
    let grapheme_idx = (masked_utf8_offset + (bullet_len / 2)) / bullet_len;
    text.grapheme_indices(true)
        .nth(grapheme_idx)
        .map(|(idx, _)| idx)
        .unwrap_or(text.len())
}

/// Normalizes pasted or inserted text for single-line vs multiline inputs.
pub fn normalize_input_text(text: &str, multiline: bool) -> String {
    if multiline {
        text.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        text.replace("\r\n", " ").replace(['\r', '\n'], " ")
    }
}

struct WrappedSegment {
    byte_range: Range<usize>,
    line: WrappedLine,
    y_offset: Pixels,
    height: Pixels,
}

type OnChangeCallback = Box<dyn Fn(&str, &mut Window, &mut App)>;

/// Reusable, themed GPUI text input entity supporting Bangla graphemes, IME, masking, and multiline editing.
pub struct ArunTextInput {
    focus_handle: FocusHandle,
    content: String,
    placeholder: SharedString,
    masked: bool,
    multiline: bool,
    monospace: bool,
    leading_icon: Option<&'static [u8]>,
    appearance: ResolvedAppearance,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_single_line: Option<ShapedLine>,
    last_wrapped_lines: Vec<WrappedSegment>,
    last_bounds: Option<Bounds<Pixels>>,
    last_line_height: Pixels,
    is_selecting: bool,
    on_change: Option<OnChangeCallback>,
}

impl ArunTextInput {
    /// Creates a new single-line [`ArunTextInput`] with the given placeholder and resolved theme appearance.
    pub fn new(
        placeholder: impl Into<SharedString>,
        appearance: ResolvedAppearance,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            focus_handle: cx.focus_handle().tab_stop(true),
            content: String::new(),
            placeholder: placeholder.into(),
            masked: false,
            multiline: false,
            monospace: false,
            leading_icon: None,
            appearance,
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_single_line: None,
            last_wrapped_lines: Vec::new(),
            last_bounds: None,
            last_line_height: px(20.0),
            is_selecting: false,
            on_change: None,
        }
    }

    /// Configures masked `•` bullet rendering (for RAM-only API keys or secrets).
    pub fn with_masked(mut self, masked: bool) -> Self {
        self.masked = masked;
        self
    }

    /// Configures tall multiline textarea mode (for `.avrolayout` XML, Bijoy, or Spell Check).
    pub fn with_multiline(mut self, multiline: bool) -> Self {
        self.multiline = multiline;
        if !multiline {
            self.content = normalize_input_text(&self.content, false);
        }
        self
    }

    /// Configures monospace typography (recommended for XML payloads or API keys).
    pub fn with_monospace(mut self, monospace: bool) -> Self {
        self.monospace = monospace;
        self
    }

    /// Configures an optional leading SVG icon (e.g. search magnifying glass).
    pub fn with_leading_icon(mut self, svg_bytes: &'static [u8]) -> Self {
        self.leading_icon = Some(svg_bytes);
        self
    }

    /// Seeds initial text content without triggering `on_change`.
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        let normalized = normalize_input_text(&text.into(), self.multiline);
        let len = normalized.len();
        self.content = normalized;
        self.selected_range = len..len;
        self
    }

    /// Registers a callback invoked whenever user edits modify the input text.
    pub fn with_on_change(
        mut self,
        on_change: impl Fn(&str, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Box::new(on_change));
        self
    }

    /// Returns the current unmasked text stored in memory.
    pub fn text(&self) -> &str {
        &self.content
    }

    /// Programmatically replaces the text content and moves the cursor to the end.
    ///
    /// Does not invoke `on_change` so parent state synchronization never causes feedback loops.
    /// Only triggers a redraw if the normalized text actually changed.
    pub fn set_text(&mut self, text: String, cx: &mut Context<Self>) {
        let normalized = normalize_input_text(&text, self.multiline);
        if self.content == normalized && self.marked_range.is_none() {
            return;
        }
        let len = normalized.len();
        self.content = normalized;
        self.selected_range = len..len;
        self.selection_reversed = false;
        self.marked_range = None;
        self.last_single_line = None;
        self.last_wrapped_lines.clear();
        cx.notify();
    }

    /// Updates the placeholder text.
    pub fn set_placeholder(
        &mut self,
        placeholder: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        let next = placeholder.into();
        if self.placeholder != next {
            self.placeholder = next;
            cx.notify();
        }
    }

    /// Updates masked `•` display mode at runtime.
    pub fn set_masked(&mut self, masked: bool, cx: &mut Context<Self>) {
        if self.masked != masked {
            self.masked = masked;
            cx.notify();
        }
    }

    /// Updates theme styling tokens when the parent window appearance changes.
    ///
    /// Skips notification when `appearance` is unchanged to keep idle redraws at zero.
    pub fn set_appearance(&mut self, appearance: ResolvedAppearance, cx: &mut Context<Self>) {
        if self.appearance != appearance {
            self.appearance = appearance;
            cx.notify();
        }
    }

    /// Replaces the `on_change` callback.
    pub fn set_on_change(&mut self, on_change: impl Fn(&str, &mut Window, &mut App) + 'static) {
        self.on_change = Some(Box::new(on_change));
    }

    fn emit_change(&self, window: &mut Window, cx: &mut App) {
        if let Some(cb) = self.on_change.as_ref() {
            cb(&self.content, window, cx);
        }
    }

    fn input_font(&self) -> Font {
        let family = if self.monospace {
            SharedString::from(self.appearance.font_mono)
        } else {
            SharedString::from(self.appearance.bangla_font.clone())
        };

        let mut fallbacks: Vec<String> =
            Vec::with_capacity(DEFAULT_BANGLA_FONT_FALLBACKS.len() + 2);
        let ui_font = ui_font_family(&self.appearance);
        if !ui_font.eq_ignore_ascii_case(&family) {
            fallbacks.push(ui_font.to_string());
        }
        for fb in DEFAULT_BANGLA_FONT_FALLBACKS {
            if !fb.eq_ignore_ascii_case(&family) {
                fallbacks.push(fb.to_string());
            }
        }

        Font {
            family,
            features: Default::default(),
            fallbacks: Some(FontFallbacks::from_fonts(fallbacks)),
            weight: FontWeight::NORMAL,
            style: FontStyle::Normal,
        }
    }

    fn display_text_and_ranges(&self) -> (SharedString, Range<usize>, usize, Option<Range<usize>>) {
        if self.masked {
            let masked = masked_display_string(&self.content);
            let sel = content_offset_to_masked(&self.content, self.selected_range.start)
                ..content_offset_to_masked(&self.content, self.selected_range.end);
            let cursor = content_offset_to_masked(&self.content, self.cursor_offset());
            let marked = self.marked_range.as_ref().map(|r| {
                content_offset_to_masked(&self.content, r.start)
                    ..content_offset_to_masked(&self.content, r.end)
            });
            (SharedString::from(masked), sel, cursor, marked)
        } else {
            (
                SharedString::from(self.content.clone()),
                self.selected_range.clone(),
                self.cursor_offset(),
                self.marked_range.clone(),
            )
        }
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(
                previous_grapheme_boundary(&self.content, self.cursor_offset()),
                window,
                cx,
            );
        } else {
            self.move_to(self.selected_range.start, window, cx);
        }
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(
                next_grapheme_boundary(&self.content, self.selected_range.end),
                window,
                cx,
            );
        } else {
            self.move_to(self.selected_range.end, window, cx);
        }
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(
            previous_grapheme_boundary(&self.content, self.cursor_offset()),
            window,
            cx,
        );
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(
            next_grapheme_boundary(&self.content, self.cursor_offset()),
            window,
            cx,
        );
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
        self.select_to(self.content.len(), window, cx);
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), window, cx);
    }

    fn select_home(&mut self, _: &SelectHome, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(0, window, cx);
    }

    fn select_end(&mut self, _: &SelectEnd, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.content.len(), window, cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let prev = previous_grapheme_boundary(&self.content, self.cursor_offset());
            if self.cursor_offset() == prev {
                return;
            }
            self.select_to(prev, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let next = next_grapheme_boundary(&self.content, self.cursor_offset());
            if self.cursor_offset() == next {
                return;
            }
            self.select_to(next, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn insert_newline(&mut self, _: &InsertNewline, window: &mut Window, cx: &mut Context<Self>) {
        if self.multiline {
            self.replace_text_in_range(None, "\n", window, cx);
        }
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            let normalized = normalize_input_text(&text, self.multiline);
            self.replace_text_in_range(None, &normalized, window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if self.masked || self.selected_range.is_empty() {
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(
            self.content[self.selected_range.clone()].to_string(),
        ));
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            return;
        }
        if !self.masked {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.is_selecting = true;
        window.focus(&self.focus_handle, cx);
        window.request_virtual_keyboard();

        let idx = self.index_for_mouse_position(event.position);
        if event.modifiers.shift {
            self.select_to(idx, window, cx);
        } else {
            self.move_to(idx, window, cx);
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _window: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_selecting {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        }
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        let clamped = offset.min(self.content.len());
        self.selected_range = clamped..clamped;
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        let clamped = offset.min(self.content.len());
        if self.selection_reversed {
            self.selected_range.start = clamped;
        } else {
            self.selected_range.end = clamped;
        }
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        if self.content.is_empty() {
            return 0;
        }

        let Some(bounds) = self.last_bounds.as_ref() else {
            return 0;
        };

        if position.y < bounds.top() {
            return 0;
        }
        if position.y > bounds.bottom() {
            return self.content.len();
        }

        if self.multiline && !self.last_wrapped_lines.is_empty() {
            let rel_y = (position.y - bounds.top()).max(px(0.0));
            let rel_x = (position.x - bounds.left()).max(px(0.0));
            let seg = self
                .last_wrapped_lines
                .iter()
                .find(|s| rel_y < s.y_offset + s.height)
                .or_else(|| self.last_wrapped_lines.last());
            let Some(seg) = seg else {
                return self.content.len();
            };
            let local_y = (rel_y - seg.y_offset).max(px(0.0));
            let local_idx = match seg
                .line
                .closest_index_for_position(point(rel_x, local_y), self.last_line_height)
            {
                Ok(idx) | Err(idx) => idx,
            };
            let display_idx = seg.byte_range.start + local_idx;
            return if self.masked {
                masked_offset_to_content(&self.content, display_idx)
            } else {
                display_idx.min(self.content.len())
            };
        }

        let Some(line) = self.last_single_line.as_ref() else {
            return 0;
        };
        let display_idx = line.closest_index_for_x((position.x - bounds.left()).max(px(0.0)));
        if self.masked {
            masked_offset_to_content(&self.content, display_idx)
        } else {
            display_idx.min(self.content.len())
        }
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        offset_to_utf16(&self.content, range.start)..offset_to_utf16(&self.content, range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        offset_from_utf16(&self.content, range_utf16.start)
            ..offset_from_utf16(&self.content, range_utf16.end)
    }
}

impl EntityInputHandler for ArunTextInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_range = self.range_from_utf16(&range_utf16);
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|r| self.range_from_utf16(r))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        let sanitized = normalize_input_text(new_text, self.multiline);
        let mut updated = String::with_capacity(self.content.len() - range.len() + sanitized.len());
        updated.push_str(&self.content[..range.start]);
        updated.push_str(&sanitized);
        updated.push_str(&self.content[range.end..]);

        self.content = updated;
        let next_cursor = range.start + sanitized.len();
        self.selected_range = next_cursor..next_cursor;
        self.selection_reversed = false;
        self.marked_range = None;

        window.notify_text_input_changed(&self.focus_handle);
        self.emit_change(window, cx);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|r| self.range_from_utf16(r))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        let sanitized = normalize_input_text(new_text, self.multiline);
        let mut updated = String::with_capacity(self.content.len() - range.len() + sanitized.len());
        updated.push_str(&self.content[..range.start]);
        updated.push_str(&sanitized);
        updated.push_str(&self.content[range.end..]);
        self.content = updated;

        if !sanitized.is_empty() {
            self.marked_range = Some(range.start..range.start + sanitized.len());
        } else {
            self.marked_range = None;
        }

        let insertion_start_utf16 = offset_to_utf16(&self.content, range.start);
        let inserted_length_utf16 = sanitized.encode_utf16().count();
        self.selected_range = new_selected_range_utf16
            .map(|selected| {
                self.range_from_utf16(
                    &(insertion_start_utf16 + selected.start.min(inserted_length_utf16)
                        ..insertion_start_utf16 + selected.end.min(inserted_length_utf16)),
                )
            })
            .unwrap_or_else(|| range.start + sanitized.len()..range.start + sanitized.len());
        self.selection_reversed = false;

        window.notify_text_input_changed(&self.focus_handle);
        self.emit_change(window, cx);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.range_from_utf16(&range_utf16);
        let (start_idx, end_idx) = if self.masked {
            (
                content_offset_to_masked(&self.content, range.start),
                content_offset_to_masked(&self.content, range.end),
            )
        } else {
            (range.start, range.end)
        };

        if self.multiline && !self.last_wrapped_lines.is_empty() {
            let seg = self
                .last_wrapped_lines
                .iter()
                .find(|s| start_idx >= s.byte_range.start && start_idx <= s.byte_range.end)?;
            let local_start = start_idx - seg.byte_range.start;
            let local_end = end_idx.min(seg.byte_range.end) - seg.byte_range.start;
            let p1 = seg
                .line
                .position_for_index(local_start, self.last_line_height)
                .unwrap_or(point(px(0.0), px(0.0)));
            let p2 = seg
                .line
                .position_for_index(local_end, self.last_line_height)
                .unwrap_or(p1);
            return Some(Bounds::from_corners(
                point(bounds.left() + p1.x, bounds.top() + seg.y_offset + p1.y),
                point(
                    bounds.left() + p2.x,
                    bounds.top() + seg.y_offset + p2.y + self.last_line_height,
                ),
            ));
        }

        let last_line = self.last_single_line.as_ref()?;
        Some(Bounds::from_corners(
            point(
                bounds.left() + last_line.x_for_index(start_idx),
                bounds.top(),
            ),
            point(
                bounds.left() + last_line.x_for_index(end_idx),
                bounds.bottom(),
            ),
        ))
    }

    fn selection_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range_utf16, bounds, window, cx)
            .into_iter()
            .collect()
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let bounds = self.last_bounds?;
        if !bounds.contains(&point) {
            return None;
        }
        let content_idx = self.index_for_mouse_position(point);
        Some(offset_to_utf16(&self.content, content_idx))
    }
}

struct ArunTextElement {
    input: gpui::Entity<ArunTextInput>,
}

struct TextPrepaintState {
    single_line: Option<ShapedLine>,
    wrapped_segments: Vec<WrappedSegment>,
    cursor: Option<PaintQuad>,
    selections: Vec<PaintQuad>,
    line_height: Pixels,
    is_placeholder: bool,
}

fn build_text_runs(
    display_len: usize,
    font: Font,
    color: gpui::Hsla,
    marked_range: Option<&Range<usize>>,
) -> Vec<TextRun> {
    let base = TextRun {
        len: display_len,
        font,
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };

    let Some(marked) = marked_range else {
        return vec![base];
    };

    let start = marked.start.min(display_len);
    let end = marked.end.min(display_len).max(start);

    vec![
        TextRun {
            len: start,
            ..base.clone()
        },
        TextRun {
            len: end - start,
            underline: Some(UnderlineStyle {
                color: Some(base.color),
                thickness: px(1.0),
                wavy: false,
            }),
            ..base.clone()
        },
        TextRun {
            len: display_len - end,
            ..base
        },
    ]
    .into_iter()
    .filter(|run| run.len > 0)
    .collect()
}

impl Element for ArunTextElement {
    type RequestLayoutState = ();
    type PrepaintState = TextPrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let input = self.input.read(cx);
        let line_height = window.line_height();
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        if input.multiline {
            let line_count = input.content.split('\n').count().max(4);
            style.size.height = (line_height * line_count as f32).into();
        } else {
            style.size.height = line_height.into();
        }
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let is_placeholder = input.content.is_empty();
        let (content_display, selected_range, cursor_idx, marked_range) =
            input.display_text_and_ranges();
        let style = window.text_style();
        let line_height = window.line_height();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let font = input.input_font();

        let (display_text, text_color) = if is_placeholder {
            (
                input.placeholder.clone(),
                input.appearance.palette.text_muted,
            )
        } else {
            (content_display, input.appearance.palette.text_primary)
        };

        let runs = if is_placeholder {
            build_text_runs(display_text.len(), font, text_color, None)
        } else {
            build_text_runs(display_text.len(), font, text_color, marked_range.as_ref())
        };

        let accent = input.appearance.palette.accent;
        let selection_bg = accent.alpha(0.24);

        if input.multiline {
            let wrap_width = Some(bounds.size.width.max(px(40.0)));
            let shaped_lines = window
                .text_system()
                .shape_text(display_text, font_size, &runs, wrap_width, None)
                .unwrap_or_default();

            let mut segments = Vec::with_capacity(shaped_lines.len());
            let mut byte_cursor = 0usize;
            let mut y_offset = px(0.0);

            for line in shaped_lines {
                let len = line.text.len();
                let height = line.size(line_height).height.max(line_height);
                segments.push(WrappedSegment {
                    byte_range: byte_cursor..(byte_cursor + len),
                    line,
                    y_offset,
                    height,
                });
                byte_cursor += len + 1;
                y_offset += height;
            }

            let mut cursor_quad = None;
            let mut selection_quads = Vec::new();

            if selected_range.is_empty() {
                let pos = if is_placeholder || segments.is_empty() {
                    point(px(0.0), px(0.0))
                } else if let Some(seg) = segments
                    .iter()
                    .find(|s| cursor_idx >= s.byte_range.start && cursor_idx <= s.byte_range.end)
                    .or_else(|| segments.last())
                {
                    let local_idx = cursor_idx.saturating_sub(seg.byte_range.start);
                    let local_pos = seg
                        .line
                        .position_for_index(local_idx, line_height)
                        .unwrap_or(point(px(0.0), px(0.0)));
                    point(local_pos.x, seg.y_offset + local_pos.y)
                } else {
                    point(px(0.0), px(0.0))
                };

                cursor_quad = Some(fill(
                    Bounds::new(
                        point(bounds.left() + pos.x, bounds.top() + pos.y),
                        size(px(2.0), line_height),
                    ),
                    accent,
                ));
            } else if !is_placeholder {
                for seg in &segments {
                    if selected_range.end <= seg.byte_range.start
                        || selected_range.start >= seg.byte_range.end
                    {
                        continue;
                    }
                    let local_start =
                        selected_range.start.max(seg.byte_range.start) - seg.byte_range.start;
                    let local_end =
                        selected_range.end.min(seg.byte_range.end) - seg.byte_range.start;
                    let p_start = seg
                        .line
                        .position_for_index(local_start, line_height)
                        .unwrap_or(point(px(0.0), px(0.0)));
                    let p_end = seg
                        .line
                        .position_for_index(local_end, line_height)
                        .unwrap_or(point(seg.line.width(), p_start.y));

                    if (p_start.y - p_end.y).abs() < px(1.0) {
                        selection_quads.push(fill(
                            Bounds::from_corners(
                                point(
                                    bounds.left() + p_start.x,
                                    bounds.top() + seg.y_offset + p_start.y,
                                ),
                                point(
                                    bounds.left() + p_end.x.max(p_start.x + px(4.0)),
                                    bounds.top() + seg.y_offset + p_start.y + line_height,
                                ),
                            ),
                            selection_bg,
                        ));
                    } else {
                        // Multi-row wrapped selection inside a single logical paragraph
                        selection_quads.push(fill(
                            Bounds::from_corners(
                                point(
                                    bounds.left() + p_start.x,
                                    bounds.top() + seg.y_offset + p_start.y,
                                ),
                                point(
                                    bounds.right(),
                                    bounds.top() + seg.y_offset + p_start.y + line_height,
                                ),
                            ),
                            selection_bg,
                        ));
                        let mut mid_y = p_start.y + line_height;
                        while mid_y + px(1.0) < p_end.y {
                            selection_quads.push(fill(
                                Bounds::from_corners(
                                    point(bounds.left(), bounds.top() + seg.y_offset + mid_y),
                                    point(
                                        bounds.right(),
                                        bounds.top() + seg.y_offset + mid_y + line_height,
                                    ),
                                ),
                                selection_bg,
                            ));
                            mid_y += line_height;
                        }
                        selection_quads.push(fill(
                            Bounds::from_corners(
                                point(bounds.left(), bounds.top() + seg.y_offset + p_end.y),
                                point(
                                    bounds.left() + p_end.x,
                                    bounds.top() + seg.y_offset + p_end.y + line_height,
                                ),
                            ),
                            selection_bg,
                        ));
                    }
                }
            }

            return TextPrepaintState {
                single_line: None,
                wrapped_segments: segments,
                cursor: cursor_quad,
                selections: selection_quads,
                line_height,
                is_placeholder,
            };
        }

        let single = window
            .text_system()
            .shape_line(display_text, font_size, &runs, None);
        let cursor_x = if is_placeholder {
            px(0.0)
        } else {
            single.x_for_index(cursor_idx)
        };

        let (selections, cursor) = if selected_range.is_empty() || is_placeholder {
            (
                Vec::new(),
                Some(fill(
                    Bounds::new(
                        point(bounds.left() + cursor_x, bounds.top()),
                        size(px(2.0), line_height),
                    ),
                    accent,
                )),
            )
        } else {
            (
                vec![fill(
                    Bounds::from_corners(
                        point(
                            bounds.left() + single.x_for_index(selected_range.start),
                            bounds.top(),
                        ),
                        point(
                            bounds.left() + single.x_for_index(selected_range.end),
                            bounds.top() + line_height,
                        ),
                    ),
                    selection_bg,
                )],
                None,
            )
        };

        TextPrepaintState {
            single_line: Some(single),
            wrapped_segments: Vec::new(),
            cursor,
            selections,
            line_height,
            is_placeholder,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );

        for selection in prepaint.selections.drain(..) {
            window.paint_quad(selection);
        }

        if let Some(line) = prepaint.single_line.take() {
            let _ = line.paint(
                bounds.origin,
                prepaint.line_height,
                gpui::TextAlign::Left,
                None,
                window,
                cx,
            );
            self.input.update(cx, |input, _cx| {
                input.last_single_line = if prepaint.is_placeholder {
                    None
                } else {
                    Some(line)
                };
                input.last_wrapped_lines.clear();
                input.last_bounds = Some(bounds);
                input.last_line_height = prepaint.line_height;
            });
        } else {
            let segments = std::mem::take(&mut prepaint.wrapped_segments);
            for seg in &segments {
                let _ = seg.line.paint(
                    point(bounds.left(), bounds.top() + seg.y_offset),
                    prepaint.line_height,
                    gpui::TextAlign::Left,
                    Some(bounds),
                    window,
                    cx,
                );
            }
            self.input.update(cx, |input, _cx| {
                input.last_single_line = None;
                input.last_wrapped_lines = if prepaint.is_placeholder {
                    Vec::new()
                } else {
                    segments
                };
                input.last_bounds = Some(bounds);
                input.last_line_height = prepaint.line_height;
            });
        }

        if focus_handle.is_focused(window) {
            if let Some(cursor) = prepaint.cursor.take() {
                window.paint_quad(cursor);
            }
        }
    }
}

impl Render for ArunTextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_focused = self.focus_handle.is_focused(window);
        let p = &self.appearance.palette;
        let smooth = &self.appearance.smooth;
        let radius = if self.appearance.border_radius_px == 0 {
            0.0
        } else if self.multiline {
            self.appearance.radius_capsule_px()
        } else {
            10.0
        };
        let border_w = f32::from(self.appearance.border_width_px.max(1));
        let key_ctx = if self.multiline {
            "ArunTextInput multiline"
        } else {
            "ArunTextInput"
        };

        let mut container = div()
            .flex()
            .w_full()
            .gap_2()
            .key_context(key_ctx)
            .track_focus(&self.focus_handle(cx))
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::select_home))
            .on_action(cx.listener(Self::select_end))
            .on_action(cx.listener(Self::insert_newline))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .rounded(px(radius))
            .bg(if smooth.edge.is_some() {
                p.solid
            } else if is_focused {
                smooth.card_hover
            } else {
                smooth.well
            })
            .text_color(smooth.text)
            .text_xs()
            .line_height(px(20.0))
            .px_3()
            .py_1p5();

        if is_focused {
            container = container
                .border(px(1.5))
                .border_color(smooth.accent);
        } else if let Some(edge) = smooth.edge {
            container = container.border(px(border_w)).border_color(edge);
        } else {
            container = container.border(px(1.0)).border_color(smooth.line);
        }

        if self.multiline {
            container = container
                .items_start()
                .min_h(px(96.0))
                .max_h(px(220.0))
                .overflow_hidden()
                .py_2();
        } else {
            container = container.items_center().min_h(px(34.0)).overflow_hidden();
        }

        if let Some(icon) = self.leading_icon {
            container = container.child(vector_icon(icon, 14.0, smooth.dim));
        }

        container.child(
            div()
                .min_w_0()
                .flex_1()
                .child(ArunTextElement { input: cx.entity() }),
        )
    }
}

impl Focusable for ArunTextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bangla_grapheme_boundaries_never_split_conjuncts_or_kars() {
        // "অরুণ" -> অ (3), রু (র + ু = 6), ণ (3) => total 12 bytes, 3 extended grapheme clusters
        let text = "অরুণ";
        assert_eq!(text.len(), 12);

        let b1 = next_grapheme_boundary(text, 0);
        assert_eq!(&text[..b1], "অ");
        let b2 = next_grapheme_boundary(text, b1);
        assert_eq!(&text[b1..b2], "রু");
        let b3 = next_grapheme_boundary(text, b2);
        assert_eq!(&text[b2..b3], "ণ");
        assert_eq!(b3, text.len());

        assert_eq!(previous_grapheme_boundary(text, b3), b2);
        assert_eq!(previous_grapheme_boundary(text, b2), b1);
        assert_eq!(previous_grapheme_boundary(text, b1), 0);
        assert_eq!(previous_grapheme_boundary(text, 0), 0);

        // Conjunct "ক্ষ" (ক + ্ + ষ = 9 bytes) is treated as a single grapheme cluster
        let conjunct = "ক্ষ";
        assert_eq!(next_grapheme_boundary(conjunct, 0), conjunct.len());
        assert_eq!(previous_grapheme_boundary(conjunct, conjunct.len()), 0);
    }

    #[test]
    fn utf16_roundtrip_handles_ascii_bangla_and_emoji_surrogates() {
        let sample = "aঅরুণ😀z";
        for (byte_idx, _) in sample.char_indices() {
            let utf16 = offset_to_utf16(sample, byte_idx);
            let roundtrip = offset_from_utf16(sample, utf16);
            assert_eq!(roundtrip, byte_idx);
        }
        let end_utf16 = offset_to_utf16(sample, sample.len());
        assert_eq!(end_utf16, sample.encode_utf16().count());
        assert_eq!(offset_from_utf16(sample, end_utf16), sample.len());
    }

    #[test]
    fn masked_display_string_and_offset_mapping_stay_grapheme_aligned() {
        let secret = "sk-অরুণ-1";
        // Graphemes: s, k, -, অ, রু, ণ, -, 1 => 8 graphemes
        let masked = masked_display_string(secret);
        assert_eq!(masked, "••••••••");
        assert_eq!(masked.chars().count(), 8);

        let bullet_len = '•'.len_utf8();
        assert_eq!(content_offset_to_masked(secret, 0), 0);
        assert_eq!(content_offset_to_masked(secret, 3), 3 * bullet_len);
        assert_eq!(
            content_offset_to_masked(secret, secret.len()),
            8 * bullet_len
        );

        let ru_start = 3 + "অ".len();
        let masked_ru = content_offset_to_masked(secret, ru_start);
        assert_eq!(masked_ru, 4 * bullet_len);
        assert_eq!(masked_offset_to_content(secret, masked_ru), ru_start);
        assert_eq!(
            masked_offset_to_content(secret, 8 * bullet_len),
            secret.len()
        );
    }

    #[test]
    fn normalize_input_text_preserves_or_flattens_newlines_by_mode() {
        assert_eq!(normalize_input_text("a\r\nb\nc", false), "a b c");
        assert_eq!(normalize_input_text("a\r\nb\nc", true), "a\nb\nc");
    }
}
