use super::*;
use std::ffi::c_void;
use unicode_segmentation::UnicodeSegmentation;
unsafe extern "C" {
    fn wui_copy_text(bytes: *const u8, len: usize) -> i32;
    fn wui_paste_text(
        ctx: *mut c_void,
        receive: unsafe extern "C" fn(*mut c_void, *const u8, usize),
    );
}
pub fn paste() -> String {
    unsafe extern "C" fn receive(p: *mut c_void, s: *const u8, n: usize) {
        let text = unsafe { std::slice::from_raw_parts(s, n) };
        if let Ok(t) = std::str::from_utf8(text) {
            unsafe { &mut *p.cast::<String>() }.push_str(t);
        }
    }
    let mut value = String::new();
    unsafe { wui_paste_text(std::ptr::from_mut(&mut value).cast(), receive) };
    value
}

#[derive(Debug, PartialEq, Eq)]
pub enum Edit {
    Pass,
    Redraw,
    Changed,
    Submit,
}
/// Byte offsets stay on grapheme boundaries. Native hit tests use UTF-16.
/// Pointer positions are resolved in the next synchronous drawing pass.
#[derive(Default, Debug)]
pub struct Input {
    value: String,
    caret: usize,
    anchor: usize,
    marked: String,
    mark_selection: std::ops::Range<usize>,
    offset: f32,
    advance: f32,
    pending: Option<(f32, bool)>,
    drag: bool,
    display: String,
}
impl Input {
    /// Clamp native UTF-16 requests to whole graphemes. Carets round down;
    /// nonempty replacements include both touched graphemes.
    fn bytes(text: &str, r: std::ops::Range<usize>) -> std::ops::Range<usize> {
        let mut units = 0;
        let mut start = None;
        for (i, g) in text.grapheme_indices(true) {
            let end = units + g.encode_utf16().count();
            if r.start < end && start.is_none() {
                start = Some(i);
                if r.is_empty() {
                    return i..i;
                }
            }
            if r.end <= end
                && let Some(a) = start
            {
                return a..i + g.len();
            }
            units = end;
        }
        start.unwrap_or(text.len())..text.len()
    }
    pub fn text_state(&self) -> crate::TextState<'_> {
        let r = self.selection();
        let at = self.value[..r.start].encode_utf16().count();
        if self.marked.is_empty() {
            return crate::TextState {
                value: std::borrow::Cow::Borrowed(&self.value),
                selected: at..at + self.value[r].encode_utf16().count(),
                marked: None,
            };
        }
        let mut s = self.value.clone();
        s.replace_range(r, &self.marked);
        let a = at
            + self.marked[..self.mark_selection.start]
                .encode_utf16()
                .count();
        let b = at
            + self.marked[..self.mark_selection.end]
                .encode_utf16()
                .count();
        crate::TextState {
            value: s.into(),
            selected: a..b,
            marked: Some(at..at + self.marked.encode_utf16().count()),
        }
    }
    pub fn ime(&mut self, edit: crate::Ime<'_>) -> Edit {
        if let Some(mut r) = edit.replace.clone() {
            if !self.marked.is_empty() {
                let state = self.text_state();
                let mark = state.marked.unwrap();
                let replaced = self.value[self.selection()].encode_utf16().count();
                let map = |index: usize, right: bool| {
                    if index < mark.start {
                        index
                    } else if index >= mark.end {
                        index - mark.len() + replaced
                    } else {
                        mark.start + if right { replaced } else { 0 }
                    }
                };
                r = map(r.start, false)..map(r.end, true);
            }
            let b = Self::bytes(&self.value, r);
            self.anchor = b.start;
            self.caret = b.end;
        }
        self.pending = None;
        self.marked.clear();
        if let Some(sel) = edit.preedit {
            self.marked.push_str(edit.text);
            self.mark_selection = Self::bytes(edit.text, sel);
            Edit::Redraw
        } else if edit.text.is_empty() && !self.selection().is_empty() && edit.replace.is_none() {
            Edit::Redraw
        } else if edit.text.is_empty() {
            self.replace("")
        } else {
            self.insert(edit.text)
        }
    }
    #[cfg(feature = "accessibility")]
    pub fn select_chars(&mut self, anchor: usize, head: usize) {
        self.blur();
        let cursor = |n| {
            self.value
                .grapheme_indices(true)
                .nth(n)
                .map_or(self.value.len(), |(i, _)| i)
        };
        self.anchor = cursor(anchor);
        self.caret = cursor(head)
    }
    pub fn value(&self) -> &str {
        &self.value
    }
    pub fn set(&mut self, s: &str) {
        self.value.clear();
        self.value.extend(s.chars().filter(|c| !c.is_control()));
        self.caret = self.value.len();
        self.anchor = self.caret;
        self.offset = 0.;
        self.blur();
    }
    pub fn blur(&mut self) {
        self.marked.clear();
        self.pending = None;
        self.drag = false;
    }
    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.caret = self.value.len();
    }
    pub fn selection(&self) -> std::ops::Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }
    fn previous(&self) -> usize {
        self.value[..self.caret]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(i, _)| i)
    }
    fn next(&self) -> usize {
        self.caret
            + self.value[self.caret..]
                .graphemes(true)
                .next()
                .map_or(0, str::len)
    }
    fn replace(&mut self, s: &str) -> Edit {
        let range = self.selection();
        let pos = range.start + s.len();
        self.value.replace_range(range, s);
        self.marked.clear();
        self.caret = if pos == self.value.len() {
            pos
        } else {
            self.value
                .grapheme_indices(true)
                .map(|(i, _)| i)
                .find(|&i| i >= pos)
                .unwrap_or(self.value.len())
        };
        self.anchor = self.caret;
        Edit::Changed
    }
    fn insert(&mut self, s: &str) -> Edit {
        if s.is_empty() {
            return Edit::Redraw;
        }
        if s.chars().any(char::is_control) {
            let filtered: String = s.chars().filter(|c| !c.is_control()).collect();
            if filtered.is_empty() {
                return Edit::Redraw;
            }
            return self.replace(&filtered);
        }
        self.replace(s)
    }
    pub fn handle(&mut self, e: Event<'_>, r: Rect) -> Edit {
        match e {
            Event::Pointer {
                phase: Pointer::Down,
                at,
                modifiers,
            } if r.contains(at) => {
                self.drag = true;
                self.pending = Some((at.x - r.x - 11. + self.offset, modifiers.shift));
                Edit::Redraw
            }
            Event::Pointer {
                phase: Pointer::Drag,
                at,
                ..
            } if self.drag => {
                self.pending = Some((at.x - r.x - 11. + self.offset, true));
                Edit::Redraw
            }
            Event::Pointer {
                phase: Pointer::Cancel | Pointer::Up,
                ..
            } => {
                self.drag = false;
                Edit::Pass
            }
            Event::Focus(false) => {
                self.blur();
                Edit::Redraw
            }
            Event::Text(s) => self.insert(s),
            Event::Compose(s) => {
                self.marked.clear();
                self.marked.push_str(s);
                self.mark_selection = s.len()..s.len();
                Edit::Redraw
            }
            Event::Key {
                key,
                pressed: true,
                modifiers: m,
            } => {
                if let Key::Other(code) = key
                    && (m.command || m.control)
                {
                    #[cfg(target_os = "macos")]
                    let keys = [0, 8, 7, 9];
                    #[cfg(not(target_os = "macos"))]
                    let keys = [65, 67, 88, 86];
                    if code == keys[0] {
                        self.select_all();
                        return Edit::Redraw;
                    }
                    if code == keys[3] {
                        return self.insert(&paste());
                    }
                    if code == keys[1] || code == keys[2] {
                        let s = &self.value[self.selection()];
                        if !s.is_empty()
                            && unsafe { wui_copy_text(s.as_ptr(), s.len()) } != 0
                            && code == keys[2]
                        {
                            return self.replace("");
                        }
                        return Edit::Redraw;
                    }
                }
                let r = self.selection();
                match key {
                    Key::Enter => return Edit::Submit,
                    Key::Backspace | Key::Delete => {
                        if r.is_empty() {
                            self.anchor = if key == Key::Backspace {
                                self.previous()
                            } else {
                                self.next()
                            };
                        }
                        if self.selection().is_empty() {
                            return Edit::Redraw;
                        }
                        return self.replace("");
                    }
                    Key::Left => {
                        self.caret = if m.command {
                            0
                        } else if !m.shift && !r.is_empty() {
                            r.start
                        } else {
                            self.previous()
                        }
                    }
                    Key::Right => {
                        self.caret = if m.command {
                            self.value.len()
                        } else if !m.shift && !r.is_empty() {
                            r.end
                        } else {
                            self.next()
                        }
                    }
                    Key::Home => self.caret = 0,
                    Key::End => self.caret = self.value.len(),
                    _ => return Edit::Pass,
                }
                if !m.shift {
                    self.anchor = self.caret
                }
                Edit::Redraw
            }
            _ => Edit::Pass,
        }
    }
    /// Compatibility entry points for applications using the 0.3 API.
    pub fn draw(&mut self, f: &mut Frame<'_>, r: Rect, hint: &str, focused: bool, theme: Theme) {
        self.prepare(f, r, focused, theme);
        self.paint(f, r, hint, focused, theme)
    }
    pub fn draw_content(
        &mut self,
        f: &mut Frame<'_>,
        r: Rect,
        hint: &str,
        focused: bool,
        theme: Theme,
    ) {
        self.prepare(f, r, focused, theme);
        self.paint_content(f, r, hint, focused, theme)
    }
    pub fn paint(&self, f: &mut Frame<'_>, r: Rect, hint: &str, focused: bool, theme: Theme) {
        panel(
            f,
            r,
            8.,
            if focused { theme.accent } else { theme.border },
            theme.surface,
        );
        self.paint_content(f, r, hint, focused, theme);
    }
    /// Resolve native hit tests, preedit and horizontal scrolling once per frame.
    pub fn prepare(&mut self, f: &Frame<'_>, r: Rect, focused: bool, theme: Theme) {
        let style = Text::new(14., theme.ink);
        let inner = Rect::new(r.x + 11., r.y, (r.w - 22.).max(1.), r.h);
        if !focused {
            self.blur();
            self.offset = 0.;
        }
        if let Some((x, extend)) = self.pending.take() {
            let hit = f.text_hit(&self.value, style, x);
            let mut units = 0;
            self.caret = self.value.len();
            for (i, g) in self.value.grapheme_indices(true) {
                units += g.encode_utf16().count();
                if units > hit {
                    self.caret = i;
                    break;
                }
            }
            if !extend {
                self.anchor = self.caret
            }
        }
        let sel = self.selection();
        let composing = !self.marked.is_empty();
        let (text, end) = if composing {
            self.display.clear();
            self.display.push_str(&self.value[..sel.start]);
            self.display.push_str(&self.marked);
            self.display.push_str(&self.value[sel.end..]);
            (&self.display, sel.start + self.mark_selection.end)
        } else {
            (&self.value, self.caret)
        };
        let advance = if focused {
            f.text_width(&text[..end], style)
        } else {
            0.
        };
        if focused {
            self.offset = self
                .offset
                .clamp((advance - inner.w + 2.).max(0.).min(advance), advance);
        }
        self.advance = advance;
    }
    pub fn paint_content(
        &self,
        f: &mut Frame<'_>,
        r: Rect,
        hint: &str,
        focused: bool,
        theme: Theme,
    ) {
        let style = Text::new(14., theme.ink);
        let inner = Rect::new(r.x + 11., r.y, (r.w - 22.).max(1.), r.h);
        let sel = self.selection();
        let composing = !self.marked.is_empty();
        let text = if composing {
            &self.display
        } else {
            &self.value
        };
        let advance = self.advance;
        let x = inner.x - self.offset;
        let y = r.y + (r.h - 20.) * 0.5;
        f.clipped(inner, |f| {
            if focused && (!sel.is_empty() || composing) {
                let start = x + f.text_width(&text[..sel.start], style);
                if composing {
                    f.fill(
                        Rect::new(start, y + 19., f.text_width(&self.marked, style), 1.),
                        theme.accent,
                        0.,
                    )
                } else {
                    f.fill(
                        Rect::new(start, y, f.text_width(&text[sel], style), 20.),
                        0xdde4ff,
                        2.,
                    )
                }
            }
            if text.is_empty() {
                f.label(point(x, y), 1e6, hint, Text::new(14., 0x9196a4))
            } else {
                f.label(point(x, y), 1e6, text, style)
            }
            if focused {
                let caret = Rect::new(x + advance, y + 1., 1.5, 18.);
                f.fill(caret, theme.accent, 0.);
                f.caret(caret);
            }
        });
    }
}

pub fn copy(text: &str) -> bool {
    !text.is_empty() && unsafe { wui_copy_text(text.as_ptr(), text.len()) != 0 }
}
