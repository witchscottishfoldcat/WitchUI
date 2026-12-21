//! Window-independent UI primitives. Coordinates are logical pixels.
#[cfg(feature = "vector")]
pub mod graphics;
pub mod raw;
/// A logical frame can be painted in multiple disjoint passes.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameInfo {
    pub id: u64,
    pub elapsed: std::time::Duration,
}
pub type VectorFn = unsafe extern "C" fn(*mut std::ffi::c_void, *const std::ffi::c_void) -> i32;

/// Fenwick tree for incremental height corrections and offset lookup.
/// Positions are boundary indices 0..=len, row indices are 0..len.
/// Non-negative finite heights only. Zero denotes a collapsed item.
pub struct Heights {
    tree: Vec<f32>,
    values: Vec<f32>,
}
impl Heights {
    pub fn zeroed(len: usize) -> Self {
        Self {
            tree: vec![0.; len + 1],
            values: vec![0.; len],
        }
    }
    #[inline]
    pub fn hidden(&self, i: usize) -> bool {
        self.values[i] == 0.
    }
    #[inline]
    pub fn set(&mut self, i: usize, v: f32) {
        assert!(v.is_finite() && v >= 0.);
        let delta = v - self.values[i];
        if delta == 0. {
            return;
        }
        self.values[i] = v;
        let mut j = i + 1;
        while j < self.tree.len() {
            self.tree[j] += delta;
            j += j.isolate_lowest_one()
        }
    }
    #[inline]
    pub fn y(&self, mut i: usize) -> f32 {
        let mut s = 0.;
        while i > 0 {
            s += self.tree[i];
            i &= i - 1;
        }
        s
    }
    /// Returns zero for empty input. Caller must check the row count before indexing.
    #[inline]
    pub fn at(&self, y: f32) -> usize {
        let mut k = 0;
        let mut step = self.tree.len().next_power_of_two();
        let mut sum = 0.;
        while step > 0 {
            if k + step < self.tree.len() && sum + self.tree[k + step] <= y {
                sum += self.tree[k + step];
                k += step;
            }
            step /= 2
        }
        k.min(self.values.len().saturating_sub(1))
    }
}

impl Heights {
    pub fn total(&self) -> f32 {
        self.y(self.values.len())
    }

    /// Returns candidate rows intersecting a half-open viewport. Skip collapsed
    /// rows within the range using hidden(). Empty and out-of-view ranges are safe.
    pub fn visible(&self, top: f32, extent: f32) -> std::ops::Range<usize> {
        let end = top + extent;
        if extent <= 0. || end <= 0. || top >= self.total() || self.total() == 0. {
            return 0..0;
        }
        let first = self.at(top.max(0.));
        let last = self.at(end);
        first..last + usize::from(self.y(last) < end)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn contains(self, p: Point) -> bool {
        p.x >= self.x && p.x < self.x + self.w && p.y >= self.y && p.y < self.y + self.h
    }
}
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct Viewport {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
}
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Enter,
    Escape,
    Backspace,
    Delete,
    Tab,
    Space,
    Other(u32),
}
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub command: bool,
}
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum Pointer {
    Down,
    Drag,
    Up,
    Move,
    Leave,
    Cancel,
}
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum Event<'a> {
    Resize(Viewport),
    Magnify {
        at: Point,
        factor: f32,
    },
    Focus(bool),
    Pointer {
        phase: Pointer,
        at: Point,
        modifiers: Modifiers,
    },
    Scroll {
        at: Point,
        delta: Point,
        modifiers: Modifiers,
    },
    Key {
        key: Key,
        pressed: bool,
        modifiers: Modifiers,
    },
    /// Input method preedit text. Empty on cancellation.
    Compose(&'a str),
    /// Committed Unicode input, independent of physical keys.
    Text(&'a str),
    OpenFile(&'a str),
    Closing,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Update {
    #[default]
    Idle,
    Redraw,
    Close,
}

/// Logical text size and 0xRRGGBB color.
#[derive(Clone, Copy, Debug)]
pub struct Text {
    pub size: f32,
    pub color: u32,
    pub bold: bool,
}
impl Text {
    pub const fn new(size: f32, color: u32) -> Self {
        Self {
            size,
            color,
            bold: false,
        }
    }
    pub const fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
}
/// A synchronous, stack-borrowed drawing pass. No persistent widget objects.
pub struct Frame<'a> {
    surface: &'a raw::Surface,
    info: FrameInfo,
    #[cfg(feature = "vector")]
    painter: Option<VectorFn>,
    view: Viewport,
    dirty: Rect,
    caret: &'a mut Rect,
}
impl<'a> Frame<'a> {
    pub fn new(surface: &'a raw::Surface, view: Viewport, caret: &'a mut Rect) -> Self {
        Self {
            surface,
            info: FrameInfo::default(),
            #[cfg(feature = "vector")]
            painter: None,
            dirty: Rect::new(0., 0., view.width, view.height),
            view,
            caret,
        }
    }
    /// Actual repaint region supplied by the host, including merged invalidations.
    pub fn dirty(&self) -> Rect {
        self.dirty
    }
    /// A pass confined to a host-supplied clip or retained plane. The caller
    /// provides the physical clip; this only changes the logical damage hint.
    pub fn region(&mut self, dirty: Rect) -> Frame<'_> {
        Frame {
            surface: self.surface,
            info: self.info,
            view: self.view,
            dirty,
            caret: self.caret,
            #[cfg(feature = "vector")]
            painter: self.painter,
        }
    }
    pub fn with_dirty(mut self, dirty: Rect) -> Self {
        self.dirty = dirty;
        self
    }
    pub fn info(&self) -> FrameInfo {
        self.info
    }
    pub fn with_info(mut self, info: FrameInfo) -> Self {
        self.info = info;
        self
    }
    /// Borrow the synchronous drawing target for a custom document leaf.
    /// Raw calls must obey the lifetime and safety requirements of raw::Surface.
    pub fn surface(&self) -> &raw::Surface {
        self.surface
    }
    pub fn viewport(&self) -> Viewport {
        self.view
    }
    pub fn caret(&mut self, rect: Rect) {
        *self.caret = rect;
    }
    pub fn fill(&mut self, r: Rect, color: u32, radius: f32) {
        if r.w > 0. && r.h > 0. {
            self.surface.rect(
                r.x,
                r.y,
                r.w,
                r.h,
                color,
                radius.clamp(0., r.w.min(r.h) * 0.5),
            );
        }
    }
    pub fn label(&mut self, at: Point, width: f32, text: &str, style: Text) {
        if width > 0. && style.size > 0. && !text.is_empty() {
            self.surface.label(
                at.x,
                at.y,
                width,
                text,
                style.size,
                style.color,
                style.bold as u32,
            )
        }
    }
    pub fn text_width(&self, text: &str, style: Text) -> f32 {
        if text.is_empty() || style.size <= 0. {
            return 0.;
        }
        // SAFETY: text remains borrowed until the synchronous callback returns.
        unsafe {
            self.surface.send(raw::Draw {
                op: 7,
                w: 1e6,
                h: style.size + 6.,
                size: style.size,
                color: style.color,
                flags: style.bold as u32,
                text: text.as_ptr(),
                len: text.len(),
                head: -1,
                anchor: -1,
                ..Default::default()
            })
        }
        .cx
    }
    /// Draw a segment in logical coordinates.
    pub fn line(&mut self, a: Point, b: Point, width: f32, color: u32) {
        if width > 0. {
            unsafe {
                self.surface.send(raw::Draw {
                    op: 9,
                    x: a.x,
                    y: a.y,
                    w: b.x,
                    h: b.y,
                    size: width,
                    color,
                    ..Default::default()
                })
            };
        }
    }
    pub fn overlay(&mut self, r: Rect, color: u32, opacity: f32) {
        unsafe {
            self.surface.send(raw::Draw {
                op: 10,
                x: r.x,
                y: r.y,
                w: r.w,
                h: r.h,
                size: opacity.clamp(0., 1.),
                color,
                ..Default::default()
            })
        };
    }
    /// Map a single-line coordinate to a UTF-16 offset using native shaping.
    pub fn text_hit(&self, text: &str, style: Text, x: f32) -> usize {
        if x <= 0. || text.is_empty() {
            return 0;
        }
        let mut d = raw::Draw {
            op: 11,
            w: 1e6,
            h: style.size + 6.,
            size: style.size,
            color: style.color,
            flags: style.bold as u32,
            mx: x,
            my: 1.,
            text: text.as_ptr(),
            len: text.len(),
            head: -1,
            anchor: -1,
            ..Default::default()
        };
        unsafe { self.surface.invoke(&mut d) };
        d.hit.max(0) as usize
    }
    pub fn clipped(&mut self, r: Rect, draw: impl FnOnce(&mut Self)) {
        if r.w <= 0. || r.h <= 0. {
            return;
        }
        // No borrowed payload. Scopes stay balanced even if a client catches a panic.
        struct Clip<'b>(&'b raw::Surface);
        impl Drop for Clip<'_> {
            fn drop(&mut self) {
                unsafe {
                    self.0.send(raw::Draw {
                        op: 5,
                        ..Default::default()
                    })
                };
            }
        }
        unsafe {
            self.surface.send(raw::Draw {
                op: 4,
                x: r.x,
                y: r.y,
                w: r.w,
                h: r.h,
                ..Default::default()
            })
        };
        let _clip = Clip(self.surface);
        draw(self);
    }
}
/// A top-left subregion of damage() with unchanged, vertically translated
/// content. Positive delta moves pixels up. A host may decline reuse.
#[repr(C)]
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct ScrollHint {
    pub content: Rect,
    pub delta: f32,
}
#[cfg(feature = "accessibility")]
pub use accesskit;
/// Native text services use UTF-16 code units. Internal widget cursors remain UTF-8.
pub struct TextState<'a> {
    pub value: std::borrow::Cow<'a, str>,
    pub selected: std::ops::Range<usize>,
    pub marked: Option<std::ops::Range<usize>>,
}
pub struct Ime<'a> {
    pub text: &'a str,
    /// A range inside preedit text. None denotes a commit.
    pub preedit: Option<std::ops::Range<usize>>,
    pub replace: Option<std::ops::Range<usize>>,
}
impl<'a> Ime<'a> {
    pub fn event(&self) -> Event<'a> {
        if self.preedit.is_some() {
            Event::Compose(self.text)
        } else {
            Event::Text(self.text)
        }
    }
}
pub trait App {
    fn text_state(&self) -> Option<TextState<'_>> {
        None
    }
    fn ime(&mut self, edit: Ime<'_>) -> Update {
        self.event(edit.event())
    }
    #[cfg(feature = "accessibility")]
    #[doc(hidden)]
    fn accessibility_text_patch(&self, _v: Viewport) -> Option<accesskit::TreeUpdate> {
        None
    }
    #[cfg(feature = "accessibility")]
    fn accessibility_revision(&self) -> u64 {
        0
    }
    #[cfg(feature = "accessibility")]
    fn supports_accessibility(&self) -> bool {
        false
    }
    #[cfg(feature = "accessibility")]
    fn accessibility(&self, _viewport: Viewport) -> Option<accesskit::TreeUpdate> {
        None
    }
    #[cfg(feature = "accessibility")]
    fn perform(&mut self, _request: accesskit::ActionRequest) -> Update {
        Update::Idle
    }

    /// Request a window clock only while motion is active. Normal input never waits for it.
    #[cfg(feature = "motion")]
    fn wants_frame(&self) -> bool {
        false
    }
    /// While active, use second-level wakes for coarse progress under reduced motion.
    #[cfg(feature = "motion")]
    fn coarse_clock(&self) -> bool {
        false
    }
    /// Called once per wake, before redraw. Delta excludes hidden time by default.
    #[cfg(feature = "motion")]
    fn advance(&mut self, _delta: std::time::Duration, _reduced: bool) -> Update {
        Update::Idle
    }
    #[cfg(feature = "motion")]
    fn catch_up_when_shown(&self) -> bool {
        false
    }

    /// Release reconstructible resources on explicit trim or memory pressure.
    fn trim(&mut self) {}
    /// Opt in to root planes. All drawings must be inside Frame::plane
    /// except background fills, overlays and repeated images.
    fn retained_planes(&self) -> bool {
        false
    }
    /// Called once before the first paint of a frame. Use this read-only
    /// measuring context to resolve input and commit layout, not to paint.
    fn prepare(&mut self, _frame: &Frame<'_>) {}
    /// Opt-in only. The host can draw multiple disjoint subregions per event.
    /// Non-scroll events, layout changes, hover changes etc. must return None.
    fn scroll_hint(&self) -> Option<ScrollHint> {
        None
    }
    /// Optional damage hint after a Redraw response. None means full-window.
    /// Hosts may expand or ignore the hint. Always honor Frame::dirty in draw.
    fn damage(&self) -> Option<Rect> {
        None
    }
    /// Optional disjoint damage within damage(). Empty uses the bounding box.
    /// Hosts can coalesce regions and paint extra pixels at any time.
    fn damage_regions(&self) -> &[Rect] {
        &[]
    }
    fn event(&mut self, event: Event<'_>) -> Update;
    fn draw(&mut self, frame: &mut Frame<'_>);
}
