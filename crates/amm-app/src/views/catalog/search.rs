//! A single-line native editor. GPUI passes platform composition ranges in
//! UTF-16 while Rust and shaped-line hit testing use byte offsets.
use super::*;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

pub(crate) struct Input {
    focus: FocusHandle,
    value: String,
    anchor: usize,
    caret: usize,
    marked: Option<Range<usize>>,
    layout: Option<(ShapedLine, Point<Pixels>)>,
}

pub(super) fn setup(s: &mut Store, cx: &mut Context<Store>) {
    if s.view.catalog.search.is_some() {
        return;
    }
    let value = s.app.catalog.browser.filter().search.clone();
    let input = cx.new(|cx| Input {
        focus: cx.focus_handle(),
        anchor: value.len(),
        caret: value.len(),
        value,
        marked: None,
        layout: None,
    });
    cx.observe(&input, |s, input, cx| {
        let value = input.read(cx).value.clone();
        if value != s.app.catalog.browser.filter().search {
            dispatch(s, Action::Search(value), cx);
        }
    })
    .detach();
    s.view.catalog.search = Some(input);
}
pub(super) fn clear(s: &Store, cx: &mut App) {
    if let Some(input) = &s.view.catalog.search {
        input.update(cx, |i, cx| {
            i.select_all();
            i.replace(None, "", cx);
        });
    }
}

fn from_utf16(s: &str, idx: usize) -> usize {
    let mut n = 0;
    for (i, c) in s.char_indices() {
        n += c.len_utf16();
        if n > idx {
            return i;
        }
    }
    s.len()
}

impl Input {
    pub(crate) fn new(value: String, cx: &mut Context<Self>) -> Self {
        let len = value.len();
        Self {
            focus: cx.focus_handle(),
            anchor: len,
            caret: len,
            value,
            marked: None,
            layout: None,
        }
    }
    pub(crate) fn value(&self) -> &str {
        &self.value
    }
    pub(crate) fn set_value(&mut self, value: String, cx: &mut Context<Self>) {
        let len = value.len();
        self.value = value;
        self.anchor = len;
        self.caret = len;
        self.marked = None;
        self.layout = None;
        cx.notify();
    }
    pub(crate) fn focus_handle(&self) -> &FocusHandle {
        &self.focus
    }
    fn selection(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }
    fn utf16(&self, r: Range<usize>) -> Range<usize> {
        self.value[..r.start].encode_utf16().count()..self.value[..r.end].encode_utf16().count()
    }
    fn bytes(&self, r: Range<usize>) -> Range<usize> {
        from_utf16(&self.value, r.start)..from_utf16(&self.value, r.end.max(r.start))
    }
    fn select_all(&mut self) {
        self.anchor = 0;
        self.caret = self.value.len();
    }
    fn replace(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        cx: &mut Context<Self>,
    ) -> Range<usize> {
        let r = range
            .map(|r| self.bytes(r))
            .or(self.marked.take())
            .unwrap_or_else(|| self.selection());
        let text = text.replace(['\r', '\n'], " ");
        self.value.replace_range(r.clone(), &text);
        self.anchor = r.start + text.len();
        self.caret = self.anchor;
        self.layout = None;
        cx.notify();
        r.start..self.caret
    }
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        let command = k.modifiers.platform || k.modifiers.control;
        if self.marked.is_some() && !command {
            return;
        }
        let prev = self.value[..self.caret]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(i, _)| i);
        let next = self.caret
            + self.value[self.caret..]
                .graphemes(true)
                .next()
                .map_or(0, str::len);
        match k.key.as_str() {
            "a" if command => self.select_all(),
            "c" | "x" if command => {
                if !self.selection().is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        self.value[self.selection()].to_string(),
                    ));
                    if k.key == "x" {
                        self.replace(None, "", cx);
                    }
                }
            }
            "v" if command => {
                if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    self.replace(None, &text, cx);
                }
            }
            "backspace" | "delete" => {
                if self.selection().is_empty() {
                    self.anchor = if k.key == "backspace" { prev } else { next };
                }
                self.replace(None, "", cx);
            }
            "left" | "right" | "home" | "end" => {
                self.caret = match k.key.as_str() {
                    "home" => 0,
                    "end" => self.value.len(),
                    "left" if command => 0,
                    "right" if command => self.value.len(),
                    "left" if self.anchor != self.caret && !k.modifiers.shift => {
                        self.selection().start
                    }
                    "right" if self.anchor != self.caret && !k.modifiers.shift => {
                        self.selection().end
                    }
                    "left" => prev,
                    _ => next,
                };
                if !k.modifiers.shift {
                    self.anchor = self.caret;
                }
            }
            "escape" | "enter" => window.focus_prev(),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify()
    }
    fn index(&self, x: Pixels) -> usize {
        self.layout
            .as_ref()
            .map_or(self.value.len(), |(line, origin)| {
                line.closest_index_for_x(x - origin.x).min(self.value.len())
            })
    }
}

impl EntityInputHandler for Input {
    fn text_for_range(
        &mut self,
        r: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let r = self.bytes(r);
        *actual = Some(self.utf16(r.clone()));
        Some(self.value[r].to_owned())
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.utf16(self.selection()),
            reversed: self.anchor > self.caret,
        })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.clone().map(|r| self.utf16(r))
    }
    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        cx.notify()
    }
    fn replace_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace(r, text, cx);
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        text: &str,
        selection: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let inserted = self.replace(r, text, cx);
        if let Some(sel) = selection {
            self.anchor = inserted.start + from_utf16(text, sel.start);
            self.caret = inserted.start + from_utf16(text, sel.end);
        }
        self.marked = (!inserted.is_empty()).then_some(inserted);
    }
    fn bounds_for_range(
        &mut self,
        r: Range<usize>,
        b: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let r = self.bytes(r);
        let (line, origin) = self.layout.as_ref()?;
        Some(Bounds::from_corners(
            point(origin.x + line.x_for_index(r.start), b.top()),
            point(origin.x + line.x_for_index(r.end), b.bottom()),
        ))
    }
    fn character_index_for_point(
        &mut self,
        p: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.value[..self.index(p.x)].encode_utf16().count())
    }
}

pub(super) fn render(s: &Store, w: &Window, cx: &Context<Store>) -> Stateful<Div> {
    let input = s.view.catalog.search.clone().unwrap();
    let focus = input.read(cx).focus.clone();
    let focused = focus.is_focused(w);
    let click = input.clone();
    let key = input.clone();
    let placeholder = s.t("catalog.search");
    let field = div().h(u(21.)).flex_1().min_w_0().overflow_hidden().child(
        canvas(
            |_, _, _| (),
            move |b, _, w, cx| {
                let editor = input.read(cx);
                let display: SharedString = if editor.value.is_empty() {
                    placeholder.clone().into()
                } else {
                    editor.value.clone().into()
                };
                let style = w.text_style();
                let mut run = style.to_run(display.len());
                if editor.value.is_empty() {
                    run.color = rgb(MUTED).into();
                }
                let line = w.text_system().shape_line(
                    display,
                    style.font_size.to_pixels(w.rem_size()),
                    &[run],
                    None,
                );
                let mut origin = b.origin;
                let caret = line.x_for_index(editor.caret);
                origin.x -= (caret - b.size.width + px(2.)).max(px(0.));
                if focused {
                    w.handle_input(
                        &editor.focus,
                        ElementInputHandler::new(b, input.clone()),
                        cx,
                    );
                    let sel = editor.selection();
                    let left = origin.x + line.x_for_index(sel.start);
                    let right = origin.x + line.x_for_index(sel.end);
                    w.paint_quad(fill(
                        Bounds::new(
                            point(left, origin.y),
                            size((right - left).max(px(1.)), b.size.height),
                        ),
                        if sel.is_empty() {
                            rgba(0xffffffff)
                        } else {
                            rgba(0x7ccf0055)
                        },
                    ));
                }
                let _ = line.paint(origin, b.size.height, w, cx);
                input.update(cx, |i, _| i.layout = Some((line, origin)));
            },
        )
        .size_full(),
    );
    row()
        .id("catalog-search")
        .track_focus(&focus)
        .cursor_text()
        .h(u(40.))
        .min_w_0()
        .flex_1()
        .gap(u(8.))
        .px(u(12.))
        .border_1()
        .border_color(if focused { rgb(RING) } else { rgba(INPUT) })
        .rounded(u(10.))
        .text_size(u(13.))
        .child(icon("search", 18., MUTED))
        .child(field)
        .on_mouse_down(MouseButton::Left, move |event, w, cx| {
            w.focus(&focus);
            click.update(cx, |i, cx| {
                i.caret = i.index(event.position.x);
                i.anchor = i.caret;
                if event.click_count > 1 {
                    i.select_all()
                }
                cx.notify()
            });
            w.refresh();
        })
        .on_key_down(move |event, w, cx| {
            key.update(cx, |i, cx| i.key(event, w, cx));
            w.refresh();
        })
        .when(!s.app.catalog.browser.filter().search.is_empty(), |e| {
            e.child(
                icon_button(
                    "clear-search",
                    "close",
                    s.t("manager.clearSearch"),
                    true,
                    cx.listener(|s, _, _, cx| clear(s, cx)),
                )
                .size(u(20.)),
            )
        })
}

/// Reusable single-line native IME text field backed by [Input].
pub(crate) fn render_field(
    id: impl Into<ElementId>,
    input: Entity<Input>,
    placeholder: String,
    w: &Window,
    cx: &Context<Store>,
) -> Stateful<Div> {
    let focus = input.read(cx).focus.clone();
    let focused = focus.is_focused(w);
    let click = input.clone();
    let key = input.clone();
    let field = div().h(u(21.)).flex_1().min_w_0().overflow_hidden().child(
        canvas(
            |_, _, _| (),
            move |b, _, w, cx| {
                let editor = input.read(cx);
                let display: SharedString = if editor.value.is_empty() {
                    placeholder.clone().into()
                } else {
                    editor.value.clone().into()
                };
                let style = w.text_style();
                let mut run = style.to_run(display.len());
                if editor.value.is_empty() {
                    run.color = rgb(MUTED).into();
                }
                let line = w.text_system().shape_line(
                    display,
                    style.font_size.to_pixels(w.rem_size()),
                    &[run],
                    None,
                );
                let mut origin = b.origin;
                let caret = line.x_for_index(editor.caret);
                origin.x -= (caret - b.size.width + px(2.)).max(px(0.));
                if focused {
                    w.handle_input(
                        &editor.focus,
                        ElementInputHandler::new(b, input.clone()),
                        cx,
                    );
                    let sel = editor.selection();
                    let left = origin.x + line.x_for_index(sel.start);
                    let right = origin.x + line.x_for_index(sel.end);
                    w.paint_quad(fill(
                        Bounds::new(
                            point(left, origin.y),
                            size((right - left).max(px(1.)), b.size.height),
                        ),
                        if sel.is_empty() {
                            rgba(0xffffffff)
                        } else {
                            rgba(0x7ccf0055)
                        },
                    ));
                }
                let _ = line.paint(origin, b.size.height, w, cx);
                input.update(cx, |i, _| i.layout = Some((line, origin)));
            },
        )
        .size_full(),
    );
    row()
        .id(id)
        .track_focus(&focus)
        .cursor_text()
        .h(u(40.))
        .min_w_0()
        .flex_1()
        .px(u(12.))
        .bg(rgb(SIDEBAR))
        .border_1()
        .border_color(if focused { rgb(RING) } else { rgba(INPUT) })
        .rounded(u(10.))
        .text_size(u(13.5))
        .child(field)
        .on_mouse_down(MouseButton::Left, move |event, w, cx| {
            w.focus(&focus);
            click.update(cx, |i, cx| {
                i.caret = i.index(event.position.x);
                i.anchor = i.caret;
                if event.click_count > 1 {
                    i.select_all()
                }
                cx.notify()
            });
            w.refresh();
        })
        .on_key_down(move |event, w, cx| {
            key.update(cx, |i, cx| i.key(event, w, cx));
            w.refresh();
        })
}

#[cfg(test)]
mod tests {
    use super::from_utf16;
    #[test]
    fn ime_offsets_are_character_boundaries() {
        let s = "가😀나";
        assert_eq!(from_utf16(s, 1), 3);
        assert_eq!(from_utf16(s, 2), 3);
        assert_eq!(from_utf16(s, 3), 7);
        assert_eq!(from_utf16(s, 100), s.len());
    }
}
