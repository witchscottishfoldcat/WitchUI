//! Native, event-driven desktop windows. Run from the application's main thread.
pub mod layout;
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
    draw: unsafe extern "C" fn(*mut c_void, *mut c_void, Painter, f32, f32, f32, *mut Rect, Rect),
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
}
unsafe extern "C" {
    fn wui_run(host: *const Host) -> i32;
    fn wui_post(cmd: i32, id: u64) -> i32;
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
    let cell = unsafe { &*state.cast::<RefCell<A>>() };
    let Ok(mut app) = cell.try_borrow_mut() else {
        return 0;
    };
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
        12 | 13 => {
            let data = if len == 0 {
                &[]
            } else {
                unsafe { std::slice::from_raw_parts(bytes, len) }
            };
            let Ok(s) = std::str::from_utf8(data) else {
                return 0;
            };
            if kind == 12 {
                Event::Compose(s)
            } else {
                Event::Text(s)
            }
        }
        14 => Event::Closing,
        _ => return 0,
    };
    match app.event(event) {
        Update::Idle => 0,
        Update::Redraw => 1,
        Update::Close => 2,
    }
}
unsafe extern "C" fn scroll<A: App>(state: *mut c_void) -> ScrollHint {
    let cell = unsafe { &*state.cast::<RefCell<A>>() };
    cell.try_borrow()
        .ok()
        .and_then(|a| a.scroll_hint())
        .unwrap_or_default()
}
unsafe extern "C" fn damage<A: App>(state: *mut c_void) -> Rect {
    let cell = unsafe { &*state.cast::<RefCell<A>>() };
    cell.try_borrow()
        .ok()
        .and_then(|a| a.damage())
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
) {
    let cell = unsafe { &*state.cast::<RefCell<A>>() };
    let Ok(mut app) = cell.try_borrow_mut() else {
        return;
    };
    let surface = unsafe { Surface::new(ctx, paint, 0., 0.) };
    let view = Viewport {
        width,
        height,
        scale,
    };
    app.draw(&mut Frame::new(&surface, view, unsafe { &mut *caret }).with_dirty(dirty));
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
    Box::into_raw(Box::new(RefCell::new(make(WindowId(id))))).cast()
}
unsafe extern "C" fn destroy<A: App>(p: *mut c_void) {
    drop(unsafe { Box::from_raw(p.cast::<RefCell<A>>()) });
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
        state: std::ptr::from_ref(&make).cast_mut().cast(),
        create: create::<A, F>,
        destroy: destroy::<A>,
        max_windows: limits.windows,
        cache_bytes: limits.text_bytes,
        scroll: scroll::<A>,
        event: dispatch::<A>,
        draw: render::<A>,
        damage: damage::<A>,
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
        let mut state = RefCell::new(Sink::default());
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
        assert_eq!(sink.0[0], "Compose(\"你好🌱\")");
        assert_eq!(sink.0[1], "Text(\"你好🌱\")");
        assert!(sink.0[2].contains("Enter") && sink.0[2].contains("alt: true"));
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
    fn make<A: App, F: Fn(WindowId) -> A>(factory: &F, n: u64) -> *mut RefCell<A> {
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
            assert_eq!((*b).borrow().0.get(), 2);
            destroy::<Owned<'_>>(b.cast());
        }
        assert_eq!(dropped.get(), 2);
    }
}
