use super::theme::{BORDER, DisplayPrefs, GOLD, INK, MUTED, PANEL, rgb, with_palette};
use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, ElementInputHandler, EntityInputHandler,
    FocusHandle, KeyDownEvent, MouseButton, Pixels, Point, Role, SharedString, TextAlign, TextRun,
    UTF16Selection, Window, canvas, div, fill, point, prelude::*, px, size,
};
use std::ops::Range;

pub struct NameInput {
    pub text: String,
    pub focus: FocusHandle,
    selection: Range<usize>,
    marked: Option<Range<usize>>,
    id: &'static str,
    title: SharedString,
    placeholder: SharedString,
    limit: usize,
}

impl NameInput {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self::field(
            "name-field",
            "Hero name",
            "What will the legends call you?",
            20,
            cx,
        )
    }
    pub fn field(
        id: &'static str,
        title: impl Into<SharedString>,
        placeholder: impl Into<SharedString>,
        limit: usize,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            text: String::new(),
            focus: cx.focus_handle().tab_stop(true),
            selection: 0..0,
            marked: None,
            id,
            title: title.into(),
            placeholder: placeholder.into(),
            limit,
        }
    }
    pub fn set(&mut self, text: String, cx: &mut Context<Self>) {
        self.selection = text.len()..text.len();
        self.text = text;
        self.marked = None;
        cx.notify();
    }
    fn utf16(&self, i: usize) -> usize {
        self.text[..i].encode_utf16().count()
    }
    fn byte(&self, target: usize) -> usize {
        let mut at = 0;
        for (byte, ch) in self.text.char_indices() {
            if at >= target {
                return byte;
            }
            at += ch.len_utf16();
        }
        self.text.len()
    }
    fn replace(&mut self, range: Range<usize>, inserted: &str) -> Range<usize> {
        let limit = self.limit
            - (self.text[..range.start].encode_utf16().count()
                + self.text[range.end..].encode_utf16().count())
            .min(self.limit);
        let filtered: String = inserted
            .chars()
            .filter(|c| !c.is_control())
            .scan(0, |used, ch| {
                *used += ch.len_utf16();
                (*used <= limit).then_some(ch)
            })
            .collect();
        let end = range.start + filtered.len();
        self.text.replace_range(range.clone(), &filtered);
        self.selection = end..end;
        range.start..end
    }
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        let cursor = self.selection.end;
        let prev = self.text[..self.selection.start]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i);
        let next = cursor + self.text[cursor..].chars().next().map_or(0, char::len_utf8);
        match (
            key.modifiers.control || key.modifiers.platform,
            key.key.as_str(),
        ) {
            (true, "a") => self.selection = 0..self.text.len(),
            (true, "v") => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.replace(self.selection.clone(), &text);
                }
            }
            (true, "c" | "x") => {
                if !self.selection.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        self.text[self.selection.clone()].into(),
                    ));
                    if key.key == "x" {
                        self.replace(self.selection.clone(), "");
                    }
                }
            }
            (false, "backspace") => {
                self.replace(
                    if self.selection.is_empty() {
                        prev..cursor
                    } else {
                        self.selection.clone()
                    },
                    "",
                );
            }
            (false, "delete") => {
                self.replace(
                    if self.selection.is_empty() {
                        cursor..next
                    } else {
                        self.selection.clone()
                    },
                    "",
                );
            }
            (false, "left") => {
                self.selection = if key.modifiers.shift {
                    prev..cursor
                } else {
                    prev..prev
                }
            }
            (false, "right") => {
                self.selection = if key.modifiers.shift {
                    self.selection.start..next
                } else {
                    next..next
                }
            }
            (false, "home") => self.selection = if key.modifiers.shift { 0..cursor } else { 0..0 },
            (false, "end") => {
                self.selection = if key.modifiers.shift {
                    self.selection.start..self.text.len()
                } else {
                    self.text.len()..self.text.len()
                }
            }
            _ => return,
        }
        self.marked = None;
        window.notify_text_input_changed(&self.focus);
        cx.stop_propagation();
        cx.notify();
    }
}

impl EntityInputHandler for NameInput {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let (a, b) = (self.byte(range.start), self.byte(range.end));
        *actual = Some(self.utf16(a)..self.utf16(b));
        Some(self.text[a..b].into())
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.utf16(self.selection.start)..self.utf16(self.selection.end),
            reversed: false,
        })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked
            .as_ref()
            .map(|r| self.utf16(r.start)..self.utf16(r.end))
    }
    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        cx.notify();
    }
    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range
            .map(|r| self.byte(r.start)..self.byte(r.end))
            .or_else(|| self.marked.take())
            .unwrap_or_else(|| self.selection.clone());
        self.replace(range, text);
        self.marked = None;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range
            .map(|r| self.byte(r.start)..self.byte(r.end))
            .or_else(|| self.marked.take())
            .unwrap_or_else(|| self.selection.clone());
        let marked = self.replace(range, text);
        if let Some(selected) = selected {
            let a = self.utf16(marked.start);
            self.selection = self.byte(a + selected.start).min(marked.end)
                ..self.byte(a + selected.end).min(marked.end);
        }
        self.marked = (!marked.is_empty()).then_some(marked);
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }
    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(bounds)
    }
    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

impl Render for NameInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let prefs = DisplayPrefs::get(cx);
        let font_size = window.rem_size();
        let line_height = font_size * (22. / 16.);
        let appearance = window.appearance();
        with_palette(prefs, appearance, || {
            let view = cx.entity();
            let focus = self.focus.clone();
            let text: SharedString = if self.text.is_empty() {
                self.placeholder.clone()
            } else {
                self.text.clone().into()
            };
            let empty = self.text.is_empty();
            let selection = self.selection.clone();
            div()
                .id(self.id)
                .role(Role::TextInput)
                .aria_label(self.title.clone())
                .track_focus(&self.focus)
                .key_context("AetheriaTextInput")
                .tab_index(0)
                .cursor(CursorStyle::IBeam)
                .on_key_down(cx.listener(Self::key))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|input, _, window, cx| {
                        window.focus(&input.focus, cx);
                        input.selection = input.text.len()..input.text.len();
                        cx.notify();
                    }),
                )
                .p_2()
                .bg(rgb(PANEL))
                .text_color(rgb(INK))
                .border_1()
                .border_color(rgb(BORDER))
                .focus_visible(|s| s.border_color(rgb(GOLD)))
                .rounded_md()
                .child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, window, cx: &mut App| {
                            with_palette(prefs, appearance, || {
                                window.handle_input(
                                    &focus,
                                    ElementInputHandler::new(bounds, view.clone()),
                                    cx,
                                );
                                let font = window.text_style().font();
                                let runs = [TextRun {
                                    len: text.len(),
                                    font,
                                    color: rgb(if empty { MUTED } else { INK }).into(),
                                    background_color: None,
                                    underline: None,
                                    strikethrough: None,
                                }];
                                let line = window.text_system().shape_line(
                                    text.clone(),
                                    font_size,
                                    &runs,
                                    None,
                                );
                                if focus.is_focused(window) {
                                    let x = line.x_for_index(selection.start);
                                    let width = if selection.is_empty() {
                                        px(1.)
                                    } else {
                                        line.x_for_index(selection.end) - x
                                    };
                                    window.paint_quad(fill(
                                        Bounds::new(
                                            point(bounds.left() + x, bounds.top()),
                                            size(width, line_height),
                                        ),
                                        rgb(if selection.is_empty() { GOLD } else { 0x584133 }),
                                    ));
                                }
                                let _ = line.paint(
                                    bounds.origin,
                                    line_height,
                                    TextAlign::Left,
                                    None,
                                    window,
                                    cx,
                                );
                            })
                        },
                    )
                    .h(line_height)
                    .w_full(),
                )
        })
    }
}
