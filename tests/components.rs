use witchui::{layout::*, widgets::*, *};

fn key(key: Key) -> Event<'static> {
    Event::Key {
        key,
        pressed: true,
        modifiers: Modifiers::default(),
    }
}
fn pointer(phase: Pointer, x: f32, y: f32) -> Event<'static> {
    Event::Pointer {
        phase,
        at: point(x, y),
        modifiers: Modifiers::default(),
    }
}
#[test]
fn flex_redistributes_when_a_track_hits_its_cap() {
    let r = Rect::new(0., 0., 530., 60.);
    let [a, b, c] = Flex::row()
        .padding(Insets::xy(5., 4.))
        .gap(10.)
        .align(Align::Center)
        .split(
            r,
            [
                Track::fixed(100.),
                Track::flex(1.).limits(0., 80.).cross(30.),
                Track::flex(2.),
            ],
        );
    assert_eq!(a, Rect::new(5., 4., 100., 52.));
    assert_eq!(b, Rect::new(115., 15., 80., 30.));
    assert_eq!(c, Rect::new(205., 4., 320., 52.));
}
#[test]
fn column_shrink_and_clipping() {
    let r = Rect::new(0., 0., 120., 140.);
    let [a, b] = Flex::column().split(
        r,
        [
            Track::sized(100., 0., 1.).limits(90., 150.),
            Track::sized(100., 0., 1.),
        ],
    );
    assert_eq!((a.h, b.h), (90., 50.));
    let [a, b] = Flex::column().gap(8.).split(r, [Track::fixed(160.); 2]);
    assert_eq!((a.h, b.h, b.y), (140., 0., 140.));
    let out: [Rect; 0] = Flex::row().split(r, []);
    assert!(out.is_empty());
}
#[test]
fn justify_and_grid() {
    let r = Rect::new(10., 20., 320., 120.);
    let [_a, b] = Flex::row()
        .justify(Justify::Between)
        .split(r, [Track::fixed(40.); 2]);
    assert_eq!(b.x, 290.);
    let g = Grid::adaptive(r, 100., 30., 10.);
    assert_eq!(g.columns(), 3);
    assert_eq!(g.span(1, 3), Rect::new(120., 20., 210., 30.));
    assert_eq!(g.cell(3), Rect::new(10., 60., 100., 30.));
    assert_eq!(g.cell(9).h, 0.);
}
#[test]
fn focus_wraps_and_skips_disabled() {
    let r = Rect::new(0., 0., 20., 20.);
    let targets = [
        Target::new(7, r),
        Target::new(9, r).enabled(false),
        Target::new(11, r),
    ];
    let mut c = Controls::default();
    for id in [7, 11, 7] {
        c.handle(key(Key::Tab), &targets);
        assert_eq!(c.focus, Some(id));
        assert_eq!(c.handle(key(Key::Enter), &targets).clicked, Some(id));
    }
    c.handle(
        Event::Key {
            key: Key::Tab,
            pressed: true,
            modifiers: Modifiers {
                shift: true,
                ..Default::default()
            },
        },
        &targets,
    );
    assert_eq!(c.focus, Some(11));
    c.handle(pointer(Pointer::Down, 1., 1.), &targets);
    assert_eq!(
        c.handle(pointer(Pointer::Up, 55., 1.), &targets).clicked,
        None
    );
    assert!(!c.handle(pointer(Pointer::Move, 55., 1.), &targets).redraw);
}
#[test]
fn unicode_preedit_selection_and_deletion() {
    let mut s = Input::default();
    let r = Rect::default();
    s.handle(Event::Compose("中"), r);
    assert_eq!(s.value(), "");
    s.handle(Event::Text("中👩‍💻e\u{301}"), r);
    s.handle(key(Key::Backspace), r);
    assert_eq!(s.value(), "中👩‍💻");
    s.handle(key(Key::Backspace), r);
    assert_eq!(s.value(), "中");
    s.handle(key(Key::Home), r);
    s.handle(Event::Text("a\n"), r);
    assert_eq!(s.value(), "a中");
    s.handle(
        Event::Key {
            key: Key::Right,
            pressed: true,
            modifiers: Modifiers {
                shift: true,
                ..Default::default()
            },
        },
        r,
    );
    assert_eq!(&s.value()[s.selection()], "中");
    s.handle(Event::Text("语"), r);
    assert_eq!(s.value(), "a语");
    assert_eq!(s.handle(key(Key::Enter), r), Edit::Submit);
}
#[test]
fn popup_selection_and_cancel() {
    let mut d = Dropdown::default();
    let r = Rect::new(0., 0., 120., 30.);
    d.show();
    d.handle(key(Key::Up), r, 3);
    assert_eq!(d.handle(key(Key::Enter), r, 3), MenuEvent::Changed(2));
    d.show();
    assert_eq!(
        d.handle(pointer(Pointer::Down, 130., 58.), r, 3),
        MenuEvent::Consumed
    );
    assert!(!d.open);
    assert_eq!(d.selected, 2);
}
#[test]
fn modal_restores_focus() {
    let mut c = Controls::default();
    c.focus(9);
    let mut d = Dialog::default();
    d.show(&mut c, 25);
    assert_eq!(c.focus, Some(25));
    assert!(Dialog::dismiss(key(Key::Escape), Rect::default()));
    d.close(&mut c);
    assert_eq!(c.focus, Some(9));
}
#[test]
fn virtual_rows_and_scrollbar() {
    let r = Rect::new(10., 50., 320., 400.);
    let mut list = VirtualList::default();
    assert_eq!(list.range(r, 10000, 40.), 0..10);
    list.handle(pointer(Pointer::Down, 326., 60.), r, 10000, 40.);
    list.handle(pointer(Pointer::Drag, 326., 550.), r, 10000, 40.);
    assert_eq!(list.range(r, 10000, 40.), 9990..10000);
    assert_eq!(list.hit(r, 10000, 40., point(31., 448.)), Some(9999));
    list.reveal(r, 123, 40.);
    assert_eq!(list.range(r, 10000, 40.).start, 123);
    list.clamp(r, 0, 40.);
    assert_eq!(list.offset, 0.);
}

#[test]
fn list_draws_only_damaged_rows() {
    use std::ffi::c_void;
    use witchui_core::raw::{Draw, Surface};
    unsafe extern "C" fn no_op(_ctx: *mut c_void, _d: &mut Draw) {}
    let surface = unsafe { Surface::new(std::ptr::null_mut(), no_op, 0., 0.) };
    let mut caret = Rect::default();
    let r = Rect::new(0., 60., 800., 500.);
    let mut f = Frame::new(
        &surface,
        Viewport {
            width: 800.,
            height: 600.,
            scale: 1.,
        },
        &mut caret,
    )
    .with_dirty(Rect::new(0., 110., 788., 50.));
    let mut list = VirtualList::default();
    list.offset = 100.;
    let mut seen = Vec::new();
    list.draw(&mut f, r, 10000, 50., |_, i, _| seen.push(i));
    assert_eq!(seen, [3]);
    let mut rail = f.with_dirty(Rect::new(788., 60., 12., 500.));
    list.draw(&mut rail, r, 10000, 50., |_, _, _| {
        panic!("rail cannot redraw rows")
    });
}

#[test]
fn window_configuration_checked_before_launch() {
    struct Dummy;
    impl App for Dummy {
        fn draw(&mut self, _: &mut Frame<'_>) {}
        fn event(&mut self, _: Event<'_>) -> Update {
            Update::Idle
        }
    }
    for limit in [0, 129] {
        assert!(
            run_windows(
                Window::new("test", 300., 200.),
                Limits {
                    windows: limit,
                    text_bytes: 0
                },
                |_| Dummy
            )
            .is_err()
        );
    }
    assert!(!new_window());
    assert!(!trim_caches());
}
