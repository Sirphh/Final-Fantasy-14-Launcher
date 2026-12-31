use std::ops::Range;

use gpui::{prelude::*, *};
use zeroize::Zeroizing;

use crate::{theme::Palette, zoom::px};

pub struct Input {
    pub focus: FocusHandle,
    value: Zeroizing<String>,
    selection: Range<usize>,
    marked: Option<Range<usize>>,
    masked: bool,
    digits: bool,
    palette: &'static Palette,
}

impl Input {
    pub fn new(
        masked: bool,
        digits: bool,
        palette: &'static Palette,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            focus: cx.focus_handle().tab_index(0).tab_stop(true),
            value: Zeroizing::new(String::new()),
            selection: 0..0,
            marked: None,
            masked,
            digits,
            palette,
        }
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn take(&mut self) -> Zeroizing<String> {
        self.selection = 0..0;
        self.marked = None;
        std::mem::take(&mut self.value)
    }

    fn previous(&self, cursor: usize) -> usize {
        self.value[..cursor]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i)
    }

    fn next(&self, cursor: usize) -> usize {
        cursor
            + self.value[cursor..]
                .chars()
                .next()
                .map_or(0, char::len_utf8)
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        match (key.key.as_str(), key.modifiers.control) {
            ("a", true) => self.selection = 0..self.value.len(),
            ("v", true) => {
                if let Some(value) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let mut value = Zeroizing::new(value);
                    self.tidy(&mut value);
                    self.replace_text_in_range(None, &value, window, cx);
                }
            }
            ("home", false) => self.selection = 0..0,
            ("end", false) => self.selection = self.value.len()..self.value.len(),
            ("left", false) => {
                let cursor = if self.selection.is_empty() {
                    self.previous(self.selection.start)
                } else {
                    self.selection.start
                };
                self.selection = cursor..cursor;
            }
            ("right", false) => {
                let cursor = if self.selection.is_empty() {
                    self.next(self.selection.end)
                } else {
                    self.selection.end
                };
                self.selection = cursor..cursor;
            }
            ("backspace" | "delete", false) => {
                if self.selection.is_empty() && self.marked.is_none() {
                    self.selection = if key.key == "backspace" {
                        self.previous(self.selection.start)..self.selection.end
                    } else {
                        self.selection.start..self.next(self.selection.end)
                    };
                }
                self.replace_text_in_range(None, "", window, cx);
            }
            _ => return,
        }
        self.marked = None;
        cx.stop_propagation();
        cx.notify();
    }

    /// Copied text often ends with a line break, and some apps group the digits of a code.
    fn tidy(&self, text: &mut String) {
        if self.digits {
            text.retain(|letter| !letter.is_whitespace());
        } else {
            text.truncate(text.trim_end_matches(['\r', '\n']).len());
        }
    }

    fn to_utf16(&self, offset: usize) -> usize {
        self.value[..offset].encode_utf16().count()
    }

    fn from_utf16(text: &str, offset: usize) -> usize {
        let mut units = 0;
        for (index, ch) in text.char_indices() {
            units += ch.len_utf16();
            if units > offset {
                return index;
            }
        }
        text.len()
    }

    fn range_from_utf16(&self, range: Range<usize>) -> Range<usize> {
        Self::from_utf16(&self.value, range.start)..Self::from_utf16(&self.value, range.end)
    }

    fn to_range(&self, range: Range<usize>) -> Range<usize> {
        self.to_utf16(range.start)..self.to_utf16(range.end)
    }

    fn replace(&mut self, range: Option<Range<usize>>, new_text: &str) -> Option<Range<usize>> {
        let range = range
            .map(|range| self.range_from_utf16(range))
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.selection.clone());
        let len = self.value.len() - range.len() + new_text.len();
        if new_text.chars().any(char::is_control)
            || len > if self.digits { 6 } else { 512 }
            || (self.digits && !new_text.bytes().all(|b| b.is_ascii_digit()))
        {
            return None;
        }
        let mut value = Zeroizing::new(String::with_capacity(len));
        value.push_str(&self.value[..range.start]);
        value.push_str(new_text);
        value.push_str(&self.value[range.end..]);
        self.value = value;
        let end = range.start + new_text.len();
        self.selection = end..end;
        self.marked = None;
        Some(range.start..end)
    }

    pub fn display(&self, range: Range<usize>) -> String {
        if self.masked {
            "•".repeat(self.value[range].chars().count())
        } else {
            self.value[range].into()
        }
    }
}

impl EntityInputHandler for Input {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        if self.masked {
            return None;
        }
        let range = self.range_from_utf16(range);
        *actual = Some(self.to_range(range.clone()));
        Some(self.display(range))
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.to_range(self.selection.clone()),
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.clone().map(|range| self.to_range(range))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.marked = None;
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace(range, text);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selection: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(marked) = self.replace(range, text) {
            if let Some(selection) = selection {
                self.selection = marked.start + Self::from_utf16(text, selection.start)
                    ..marked.start + Self::from_utf16(text, selection.end);
            }
            self.marked = (!marked.is_empty()).then_some(marked);
            cx.notify();
        }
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

impl Render for Input {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let focus = self.focus.clone();
        let focused = focus.is_focused(window);
        let palette = self.palette;
        let root = div()
            .track_focus(&focus)
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.focus.focus(window);
                    cx.notify();
                }),
            )
            .relative()
            .flex()
            .items_center()
            .h(px(36.))
            .px_3()
            .w_full()
            .overflow_hidden()
            .whitespace_nowrap()
            .cursor(CursorStyle::IBeam)
            .border_1()
            .rounded(px(2.))
            .bg(rgb(palette.canvas))
            .text_color(rgb(palette.ink))
            .border_color(rgb(if focused { palette.focus } else { palette.rule }));
        root.child(div().child(self.display(0..self.selection.start)))
            .when(!self.selection.is_empty(), |root| {
                root.child(
                    div()
                        .bg(rgb(palette.primary_bottom))
                        .text_color(rgb(palette.primary_ink))
                        .child(self.display(self.selection.clone())),
                )
            })
            .when(focused && self.selection.is_empty(), |root| {
                root.child(div().w(px(1.)).h(px(16.)).bg(rgb(palette.focus)))
            })
            .child(div().child(self.display(self.selection.end..self.value.len())))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        window.handle_input(&focus, ElementInputHandler::new(bounds, entity), cx)
                    },
                )
                .absolute()
                .size_full(),
            )
    }
}
