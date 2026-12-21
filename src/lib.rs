//! Native, event-driven desktop windows. Run from the application's main thread.
//!
//! Start with [the prelude](crate::prelude). Optional features may be selected
//! independently. A window owns its app, native resources and frame clock.
use std::time::{Duration, Instant};
pub mod prelude;

/// Version of the Rust facade selected by the application.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Private bridge compatibility number. Never pass an older native object file.
pub const HOST_ABI: u32 = 9;

/// Run one declarative window. Use [run_windows] with a factory returning
/// [view::Runtime] to customize cache limits or support multiple windows.
/// The native event loop must run on the main thread.
#[cfg(feature = "view")]
pub fn run_view<M: view::Model>(window: Window<'_>, model: M) -> io::Result<()> {
    run(window, view::Runtime::new(model))
}
#[cfg(feature = "accessibility")]
pub use witchui_core::accesskit;
pub use witchui_core::{FrameInfo, Ime, TextState};
#[cfg(feature = "accessibility")]
pub mod accessibility;
mod text_client;

use witchui_core::VectorFn;
#[cfg(feature = "vector")]
pub use witchui_core::graphics;
#[cfg(any(feature = "image-decode", feature = "svg", feature = "effects"))]
pub mod assets;
#[cfg(feature = "vector")]
pub mod document;
#[cfg(feature = "effects")]
pub mod effects;
pub mod layout;
#[cfg(feature = "motion")]
pub mod motion;
#[cfg(feature = "view")]
pub mod view;
pub mod widgets;
use std::{
    cell::RefCell,
    ffi::{CString, c_char, c_void},
    io,
};
use witchui_core::raw::{Painter, Surface};
pub use witchui_core::{
    App, Event, Frame, Heights, Key, Modifiers, Point, Pointer, Rect, ScrollHint, Text, Update,
    Viewport,
};

#[derive(Debug, Clone, Copy)]
pub struct Window<'a> {
    pub title: &'a str,
    pub width: f32,
    pub height: f32,
    pub min_width: f32,
    pub min_height: f32,
}
impl<'a> Window<'a> {
    pub const fn new(title: &'a str, width: f32, height: f32) -> Self {
        Self {
            title,
            width,
            height,
            min_width: 1.,
            min_height: 1.,
        }
    }
    pub const fn minimum(mut self, width: f32, height: f32) -> Self {
        self.min_width = width;
        self.min_height = height;
        self
    }
}

#[repr(C)]
struct Host {
    abi: u32,
    host_size: u32,
    state: *mut c_void,
    event: unsafe extern "C" fn(
        *mut c_void,
        i32,
        u32,
        u32,
        f32,
        f32,
        f32,
        f32,
        *const u8,
        usize,
    ) -> i32,
    draw: unsafe extern "C" fn(
        *mut c_void,
        *mut c_void,
        Painter,
        f32,
        f32,
        f32,
        *mut Rect,
        Rect,
        u64,
        Option<VectorFn>,
    ),
    regions: unsafe extern "C" fn(*mut c_void, *mut Rect, usize) -> usize,
    damage: unsafe extern "C" fn(*mut c_void) -> Rect,
    title: *const c_char,
    width: f32,
    height: f32,
    min_width: f32,
    min_height: f32,
    create: unsafe extern "C" fn(*mut c_void, u64) -> *mut c_void,
    destroy: unsafe extern "C" fn(*mut c_void),
    max_windows: u32,
    cache_bytes: usize,
    scroll: unsafe extern "C" fn(*mut c_void) -> ScrollHint,
    retained: unsafe extern "C" fn(*mut c_void) -> i32,
    text: text_client::Query,
    #[cfg(feature = "accessibility")]
    attach: unsafe extern "C" fn(*mut c_void, *mut c_void, u64),
}
unsafe extern "C" {
    fn wui_run(host: *const Host) -> i32;
    fn wui_post(cmd: i32, id: u64) -> i32;
}

struct Session<A> {
    #[cfg(feature = "accessibility")]
    ax: Option<accessibility::Bridge>,
    app: A,
    start: Instant,
    stamp: Option<FrameInfo>,
    #[cfg(feature = "motion")]
    last_tick: Option<Instant>,
}
impl<A: App> Session<A> {
    fn new(app: A) -> Self {
        Self {
            app,
            start: Instant::now(),
            stamp: None,
            #[cfg(feature = "accessibility")]
            ax: None,
            #[cfg(feature = "motion")]
            last_tick: None,
        }
    }
    fn response(&mut self, update: Update) -> i32 {
        let code = match update {
            Update::Idle => 0,
            Update::Redraw => 1,
            Update::Close => 2,
        };
        #[cfg(feature = "motion")]
        {
            if self.app.wants_frame() && update != Update::Close {
                self.last_tick.get_or_insert_with(Instant::now);
                return code | 4 | if self.app.coarse_clock() { 8 } else { 0 };
            }
            self.last_tick = None;
        }
        code
    }
    #[cfg(feature = "motion")]
    fn pulse(&mut self, now: Instant, reduced: bool) -> i32 {
        if !self.app.wants_frame() {
            self.last_tick = None;
            return 0;
        }
        let dt = self
            .last_tick
            .replace(now)
            .map_or(Duration::ZERO, |t| now.saturating_duration_since(t));
        #[cfg(feature = "accessibility")]
        let previous = self.app.accessibility_revision();
        let update = self.app.advance(dt, reduced);
        #[cfg(feature = "accessibility")]
        if previous != self.app.accessibility_revision()
            && let Some(ax) = &mut self.ax
        {
            ax.dirty = true
        }
        self.response(update)
    }
    fn pass(&mut self, frame: Frame<'_>, id: u64) {
        let elapsed = self.start.elapsed();
        self.pass_at(frame, id, elapsed);
    }
    fn pass_at(&mut self, frame: Frame<'_>, id: u64, elapsed: Duration) {
        let first = self.stamp.is_none_or(|s| s.id != id);
        if first {
            self.stamp = Some(FrameInfo { id, elapsed });
        }
        let mut f = frame.with_info(self.stamp.unwrap());
        #[cfg(feature = "telemetry")]
        let begin = Instant::now();
        if first {
            self.app.prepare(&f);
        }
        #[cfg(feature = "telemetry")]
        let prepared = begin.elapsed();
        self.app.draw(&mut f);
        #[cfg(feature = "accessibility")]
        if first && let Some(ax) = &mut self.ax {
            ax.presented(f.viewport());
        }
        #[cfg(feature = "telemetry")]
        eprintln!(
            "PASS,{id},{first},{},{},{}",
            prepared.as_nanos(),
            begin.elapsed().saturating_sub(prepared).as_nanos(),
            f.dirty().w * f.dirty().h
        );
    }
}
fn key(code: u32) -> Key {
    use Key::*;
    match code {
        1 => Left,
        2 => Right,
        3 => Up,
        4 => Down,
        5 => Home,
        6 => End,
        7 => PageUp,
        8 => PageDown,
        9 => Enter,
        10 => Escape,
        11 => Backspace,
        12 => Delete,
        13 => Tab,
        14 => Space,
        n => Other(n.saturating_sub(256)),
    }
}

unsafe extern "C" fn dispatch<A: App>(
    state: *mut c_void,
    kind: i32,
    code: u32,
    bits: u32,
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
    bytes: *const u8,
    len: usize,
) -> i32 {
    // The native loop runs synchronously on the calling thread. A nested OS
    // callback cannot acquire a second mutable borrow of the application.
    let cell = unsafe { &*state.cast::<RefCell<Session<A>>>() };
    let Ok(mut app) = cell.try_borrow_mut() else {
        return 0;
    };
    #[cfg(feature = "motion")]
    match kind {
        18 => return app.pulse(Instant::now(), code != 0),
        19 => {
            if !app.app.catch_up_when_shown() {
                app.last_tick = None;
            }
            return 0;
        }
        20 => {
            if !app.app.catch_up_when_shown() {
                app.last_tick = None;
            }
            return app.response(Update::Idle);
        }
        _ => {}
    }
    #[cfg(feature = "accessibility")]
    if let Some(ax) = &mut app.ax {
        if kind == 2 {
            ax.focus(code != 0)
        }
        if kind != 6 && kind != 22 {
            ax.invalidate(kind)
        }
        if kind == 22 {
            if let Some(action) = ax.take() {
                ax.invalidate(22);
                let update = app.app.perform(action);
                return app.response(update);
            }
            let session = &mut *app;
            if let Some(ax) = &mut session.ax {
                ax.update(&session.app)
            }
            return app.response(Update::Idle);
        }
    }
    if kind == 21 {
        if bytes.is_null() || len != std::mem::size_of::<text_client::NativeEdit>() {
            return 0;
        }
        let native = unsafe { &*bytes.cast::<text_client::NativeEdit>() };
        let Some(edit) = (unsafe { native.decode() }) else {
            return 0;
        };
        let result = app.app.ime(edit);
        return app.response(result);
    }
    if kind == 17 {
        app.app.trim();
        return 0;
    }
    let modifiers = Modifiers {
        shift: bits & 1 != 0,
        control: bits & 2 != 0,
        alt: bits & 4 != 0,
        command: bits & 8 != 0,
    };
    let at = Point { x, y };
    let event = match kind {
        1 => Event::Resize(Viewport {
            width: x,
            height: y,
            scale: dx,
        }),
        2 => Event::Focus(code != 0),
        3..=8 => Event::Pointer {
            phase: match kind {
                3 => Pointer::Down,
                4 => Pointer::Drag,
                5 => Pointer::Up,
                6 => Pointer::Move,
                7 => Pointer::Leave,
                _ => Pointer::Cancel,
            },
            at,
            modifiers,
        },
        9 => Event::Scroll {
            at,
            delta: Point { x: dx, y: dy },
            modifiers,
        },
        10 | 11 => Event::Key {
            key: key(code),
            pressed: kind == 10,
            modifiers,
        },
        12 | 13 | 16 => {
            let data = if len == 0 {
                &[]
            } else {
                unsafe { std::slice::from_raw_parts(bytes, len) }
            };
            let Ok(s) = std::str::from_utf8(data) else {
                return 0;
            };
            if kind == 16 {
                Event::OpenFile(s)
            } else if kind == 12 {
                Event::Compose(s)
            } else {
                Event::Text(s)
            }
        }
        14 => Event::Closing,
        15 => Event::Magnify { at, factor: dx },
        _ => return 0,
    };
    #[cfg(feature = "telemetry")]
    let event_start = Instant::now();
    let outcome = app.app.event(event);
    #[cfg(feature = "telemetry")]
    eprintln!(
        "EVENT,{kind},{},{}",
        app.stamp.map_or(0, |s| s.id),
        event_start.elapsed().as_nanos()
    );
    app.response(outcome)
}
unsafe extern "C" fn retained<A: App>(state: *mut c_void) -> i32 {
    let cell = unsafe { &*state.cast::<RefCell<Session<A>>>() };
    i32::from(cell.borrow().app.retained_planes())
}
unsafe extern "C" fn scroll<A: App>(state: *mut c_void) -> ScrollHint {
    let cell = unsafe { &*state.cast::<RefCell<Session<A>>>() };
    cell.try_borrow()
        .ok()
        .and_then(|a| a.app.scroll_hint())
        .unwrap_or_default()
}
unsafe extern "C" fn regions<A: App>(state: *mut c_void, out: *mut Rect, capacity: usize) -> usize {
    let cell = unsafe { &*state.cast::<RefCell<Session<A>>>() };
    let Ok(a) = cell.try_borrow() else { return 0 };
    let regions = a.app.damage_regions();
    if regions.len() < 2 || regions.len() > capacity {
        return 0;
    }
    // Both hosts provide a call-local buffer of capacity WuiRect entries.
    unsafe { std::ptr::copy_nonoverlapping(regions.as_ptr(), out, regions.len()) }
    regions.len()
}
unsafe extern "C" fn damage<A: App>(state: *mut c_void) -> Rect {
    let cell = unsafe { &*state.cast::<RefCell<Session<A>>>() };
    cell.try_borrow()
        .ok()
        .and_then(|a| a.app.damage())
        .unwrap_or_default()
}
unsafe extern "C" fn render<A: App>(
    state: *mut c_void,
    ctx: *mut c_void,
    paint: Painter,
    width: f32,
    height: f32,
    scale: f32,
    caret: *mut Rect,
    dirty: Rect,
    id: u64,
    _vector: Option<VectorFn>,
) {
    let cell = unsafe { &*state.cast::<RefCell<Session<A>>>() };
    let Ok(mut app) = cell.try_borrow_mut() else {
        return;
    };
    let surface = unsafe { Surface::new(ctx, paint, 0., 0.) };
    let view = Viewport {
        width,
        height,
        scale,
    };
    let frame = Frame::new(&surface, view, unsafe { &mut *caret }).with_dirty(dirty);
    #[cfg(feature = "vector")]
    let frame = unsafe { frame.with_vector(_vector) };
    app.pass(frame, id);
}

/// Stable within one event loop. IDs are not reused when a window closes.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub struct WindowId(u64);
impl WindowId {
    pub fn get(self) -> u64 {
        self.0
    }
    pub fn focus(self) -> bool {
        post(2, self.0)
    }
    pub fn close(self) -> bool {
        post(3, self.0)
    }
    /// A thread-safe, non-owning completion signal. Create on the UI thread.
    #[cfg(feature = "studio")]
    pub fn notifier(self) -> impl Fn() + Send + Sync + 'static {
        unsafe extern "C" {
            fn wui_loop_token() -> u64;
            fn wui_notify(token: u64, id: u64);
        }
        let token = unsafe { wui_loop_token() };
        move || unsafe { wui_notify(token, self.0) }
    }
    #[cfg(feature = "studio")]
    pub fn pick_image(self) -> bool {
        post(6, self.0)
    }
    pub fn redraw(self) -> bool {
        post(4, self.0)
    }
}
fn post(cmd: i32, id: u64) -> bool {
    unsafe { wui_post(cmd, id) != 0 }
}
/// Requests are asynchronous, on the event-loop thread. The return value
/// indicates acceptance, not that the native action has already completed.
pub fn new_window() -> bool {
    post(1, 0)
}
pub fn trim_caches() -> bool {
    post(5, 0)
}

/// Limits apply to managed windows and cache admission, not OS resident memory.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub windows: u32,
    /// Aggregate estimated bytes for cached text layouts. Zero disables retention.
    pub text_bytes: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            windows: 8,
            text_bytes: 192 * 1024,
        }
    }
}

unsafe extern "C" fn create<A: App, F: Fn(WindowId) -> A>(
    factory: *mut c_void,
    id: u64,
) -> *mut c_void {
    let make = unsafe { &*factory.cast::<F>() };
    Box::into_raw(Box::new(RefCell::new(Session::new(make(WindowId(id)))))).cast()
}
unsafe extern "C" fn destroy<A: App>(p: *mut c_void) {
    drop(unsafe { Box::from_raw(p.cast::<RefCell<Session<A>>>()) });
}
/// The single-window entry point retains support for borrowed app state.
pub fn run<A: App>(window: Window<'_>, app: A) -> io::Result<()> {
    let slot = RefCell::new(Some(app));
    run_windows(
        window,
        Limits {
            windows: 1,
            ..Default::default()
        },
        move |_| slot.borrow_mut().take().expect("single window"),
    )
}
/// Launch one native window. The factory creates independent state for each
/// new window on the UI thread. Capture Rc for data intentionally shared.
pub fn run_windows<A: App, F: Fn(WindowId) -> A>(
    window: Window<'_>,
    limits: Limits,
    make: F,
) -> io::Result<()> {
    if !(1..=128).contains(&limits.windows) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "window limit must be 1..=128",
        ));
    }
    let Window {
        title,
        width,
        height,
        min_width,
        min_height,
    } = window;
    if [width, height, min_width, min_height]
        .iter()
        .any(|v| !v.is_finite() || *v < 1. || *v > 32768.)
        || width < min_width
        || height < min_height
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid window dimensions",
        ));
    }
    let title = CString::new(title)?;

    let host = Host {
        abi: HOST_ABI,
        host_size: std::mem::size_of::<Host>() as u32,
        state: std::ptr::from_ref(&make).cast_mut().cast(),
        create: create::<A, F>,
        destroy: destroy::<A>,
        max_windows: limits.windows,
        cache_bytes: limits.text_bytes,
        scroll: scroll::<A>,
        retained: retained::<A>,
        text: text_client::query::<A>,
        #[cfg(feature = "accessibility")]
        attach: accessibility::attach::<A>,
        event: dispatch::<A>,
        draw: render::<A>,
        damage: damage::<A>,
        regions: regions::<A>,
        title: title.as_ptr(),
        width,
        height,
        min_width,
        min_height,
    };
    // Native code borrows this table, state, and title only until wui_run returns.
    let rc = unsafe { wui_run(&host) };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::other(format!("window host error {rc}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Sink(Vec<String>);
    impl App for Sink {
        fn draw(&mut self, _: &mut Frame<'_>) {}
        fn event(&mut self, e: Event<'_>) -> Update {
            self.0.push(format!("{e:?}"));
            if matches!(e, Event::Closing) {
                Update::Close
            } else {
                Update::Redraw
            }
        }
    }
    #[test]
    fn utf8_and_dispatch() {
        let mut state = RefCell::new(Session::new(Sink::default()));
        let ptr = std::ptr::from_mut(&mut state).cast();
        let text = "你好🌱";
        let send = |kind| unsafe {
            dispatch::<Sink>(ptr, kind, 9, 5, 1., 2., 3., 0., text.as_ptr(), text.len())
        };
        assert_eq!(send(12), 1);
        assert_eq!(send(13), 1);
        assert_eq!(send(10), 1);
        assert_eq!(send(14), 2);
        let sink = state.borrow();
        assert_eq!(sink.app.0[0], "Compose(\"你好🌱\")");
        assert_eq!(sink.app.0[1], "Text(\"你好🌱\")");
        assert!(sink.app.0[2].contains("Enter") && sink.app.0[2].contains("alt: true"));
        assert_eq!(send(13), 0);
    }
    #[test]
    fn reject_invalid_windows() {
        assert!(run(Window::new("x", 0., 20.), Sink::default()).is_err());
        assert!(run(Window::new("x\0y", 100., 20.), Sink::default()).is_err());
    }
}

#[cfg(test)]
mod lifecycle {
    use super::*;
    use std::cell::Cell;
    struct Owned<'a>(WindowId, &'a Cell<usize>);
    impl Drop for Owned<'_> {
        fn drop(&mut self) {
            self.1.set(self.1.get() + 1)
        }
    }
    impl App for Owned<'_> {
        fn draw(&mut self, _: &mut Frame<'_>) {}
        fn event(&mut self, _: Event<'_>) -> Update {
            Update::Idle
        }
    }
    fn make<A: App, F: Fn(WindowId) -> A>(factory: &F, n: u64) -> *mut RefCell<Session<A>> {
        unsafe { create::<A, F>(std::ptr::from_ref(factory).cast_mut().cast(), n).cast() }
    }
    #[test]
    fn independent_states_drop_once() {
        let dropped = Cell::new(0);
        let factory = |id| Owned(id, &dropped);
        let a = make(&factory, 1);
        let b = make(&factory, 2);
        assert_ne!(a, b);
        unsafe {
            destroy::<Owned<'_>>(a.cast());
            assert_eq!(dropped.get(), 1);
            assert_eq!((*b).borrow().app.0.get(), 2);
            destroy::<Owned<'_>>(b.cast());
        }
        assert_eq!(dropped.get(), 2);
    }
}

#[cfg(test)]
mod frame_tests {
    use super::*;
    use witchui_core::raw::Draw;
    #[derive(Default)]
    struct Probe {
        updates: usize,
        seen: Vec<FrameInfo>,
    }
    impl App for Probe {
        fn prepare(&mut self, _: &Frame<'_>) {
            self.updates += 1
        }
        fn event(&mut self, _: Event<'_>) -> Update {
            Update::Idle
        }
        fn draw(&mut self, f: &mut Frame<'_>) {
            self.seen.push(f.info())
        }
    }
    #[test]
    fn virtual_clock_is_sampled_once_for_three_regions() {
        unsafe extern "C" fn noop(_: *mut c_void, _: &mut Draw) {}
        let s = unsafe { Surface::new(std::ptr::null_mut(), noop, 0., 0.) };
        let mut a = Session::new(Probe::default());
        let mut caret = Rect::default();
        for (i, seq) in [1, 1, 1, 2].into_iter().enumerate() {
            let f = Frame::new(&s, Viewport::default(), &mut caret).with_dirty(Rect::new(
                i as f32 * 10.,
                0.,
                10.,
                10.,
            ));
            a.pass_at(f, seq, Duration::from_millis(40 + i as u64));
        }
        assert_eq!(a.app.updates, 2);
        assert_eq!(
            a.app.seen[0..3],
            [FrameInfo {
                id: 1,
                elapsed: Duration::from_millis(40)
            }; 3]
        );
        assert_eq!(a.app.seen[3].elapsed, Duration::from_millis(43));
    }
}
