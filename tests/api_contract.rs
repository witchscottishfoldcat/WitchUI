//! Compile the frozen 0.9 entry points from the perspective of a downstream crate.
use witchui::prelude::*;

struct Shell;
impl App for Shell {
    fn event(&mut self, event: Event<'_>) -> Update {
        match event {
            Event::Resize(_) | Event::Text(_) | Event::Compose(_) => Update::Redraw,
            Event::Closing => Update::Close,
            _ => Update::Idle,
        }
    }
    fn draw(&mut self, f: &mut Frame<'_>) {
        let _: FrameInfo = f.info();
        let v: Viewport = f.viewport();
        f.fill(f.dirty(), 0xffffff, 0.);
        f.clipped(Rect::new(0., 0., v.width, v.height), |f| {
            f.label(Point::default(), 100., "WitchUI", Text::new(16., 0));
        });
    }
}
#[test]
fn facade_and_window_contract() {
    assert_eq!(witchui::VERSION, env!("CARGO_PKG_VERSION"));
    assert_eq!(witchui::HOST_ABI, 9);
    let _: fn(Window<'_>, Shell) -> std::io::Result<()> = run;
    type Open = fn(Window<'_>, Limits, fn(WindowId) -> Shell) -> std::io::Result<()>;
    let _: Open = run_windows;
    let window = Window::new("Example", 200., 100.).minimum(300., 50.);
    assert_eq!(
        run(window, Shell).unwrap_err().kind(),
        std::io::ErrorKind::InvalidInput
    );
    let [a, b] = Flex::row().gap(12.).split(
        Rect::new(0., 0., 100., 60.),
        [Track::fixed(24.), Track::flex(1.)],
    );
    assert_eq!(a.w + b.w, 88.);
}
#[cfg(feature = "view")]
#[test]
fn declarative_contract() {
    struct Page(bool);
    impl Model for Page {
        type Msg = bool;
        type Topic = ();
        fn view(&self) -> Element<Self> {
            Element::column([Element::bind((), |m: &Self, _| {
                Element::checkbox("Active", m.0, !m.0)
            })
            .key(42)])
        }
        fn update(&mut self, msg: bool, c: &mut Changes<()>) {
            c.set(&mut self.0, msg, ());
        }
    }
    let _: fn(Window<'_>, Page) -> std::io::Result<()> = run_view;
    let mut rt = Runtime::new(Page(false));
    rt.event(Event::Resize(Viewport {
        width: 240.,
        height: 120.,
        scale: 1.,
    }));
    let child = rt.children(rt.root())[0];
    assert_eq!(rt.dispatch(true), Update::Redraw);
    assert_eq!(rt.batch([true, true]), Update::Idle);
    assert_eq!(rt.key(child), Some(42));
}
#[cfg(feature = "motion")]
#[test]
fn timeline_contract() {
    let mut t = Timeline::default();
    let ticket = t.start(3, 0., Transition::ease(500, ease::linear).to(10.));
    t.advance(std::time::Duration::from_millis(250), false, |s| {
        assert_eq!(s.value, 5.)
    });
    assert!(t.cancel(ticket));
}
