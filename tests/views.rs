#![cfg(feature = "view")]
use witchui::{layout::Track, view::*, widgets::Button, *};
#[derive(Default)]
struct Panel {
    flip: bool,
    width: u32,
    clicks: usize,
    text: String,
    replace: bool,
}
#[derive(Clone)]
enum Action {
    Flip,
    Swap,
    Set(u32),
    Click,
    Text(String),
}
#[derive(Copy, Clone, Eq, PartialEq)]
enum Change {
    Buttons,
    Plot,
}
impl Model for Panel {
    type Msg = Action;
    type Topic = Change;
    fn update(&mut self, msg: Action, c: &mut Changes<Change>) {
        match msg {
            Action::Flip => {
                self.flip = !self.flip;
                c.invalidate(Change::Buttons)
            }
            Action::Swap => {
                self.replace = !self.replace;
                c.invalidate(Change::Buttons)
            }
            Action::Set(w) => {
                c.set(&mut self.width, w, Change::Plot);
            }
            Action::Text(s) => {
                c.set(&mut self.text, s, Change::Plot);
            }
            Action::Click => {
                self.clicks += 1;
                c.invalidate(Change::Plot)
            }
        }
    }
    fn view(&self) -> Element<Self> {
        Element::row([
            Element::canvas(|_, _, _| {})
                .key(9)
                .measure(|p: &Self, _, _| Track::fixed(p.width as f32))
                .watch(Change::Plot)
                .describe(|p, _| &p.text)
                .on_event(|_, _, _, e| match e {
                    Event::Text(s) => Some(Action::Text(s.to_owned())),
                    Event::Pointer {
                        phase: Pointer::Drag,
                        ..
                    } => Some(Action::Click),
                    _ => None,
                }),
            Element::bind(Change::Buttons, |p: &Self, _| {
                let a = if p.replace {
                    Element::checkbox("A", true, Action::Click)
                } else {
                    Element::button("A", Button::Primary, Action::Click)
                };
                let mut pair = [
                    a.key(1),
                    Element::button("B", Button::Quiet, Action::Click).key(2),
                ];
                if p.flip {
                    pair.reverse()
                }
                Element::row(pair)
            }),
        ])
    }
}
fn setup() -> Runtime<Panel> {
    let mut d = Runtime::new(Panel {
        width: 80,
        ..Default::default()
    });
    d.event(Event::Resize(Viewport {
        width: 500.,
        height: 200.,
        scale: 1.,
    }));
    d
}
fn mouse(phase: Pointer, x: f32) -> Event<'static> {
    Event::Pointer {
        phase,
        at: Point { x, y: 50. },
        modifiers: Modifiers::default(),
    }
}
#[test]
fn keyed_move_preserves_focus_replacement_invalidates_generation() {
    let mut d = setup();
    d.event(mouse(Pointer::Down, 120.));
    let a = d.focus().unwrap();
    assert_eq!(d.key(a), Some(1));
    d.dispatch(Action::Flip);
    assert_eq!(d.focus(), Some(a));
    assert_eq!(d.bounds(a).unwrap().x, 290.);
    d.event(mouse(Pointer::Up, 120.));
    assert_eq!(d.model().clicks, 0);
    d.dispatch(Action::Swap);
    assert_eq!(d.focus(), None);
    assert!(d.bounds(a).is_none() && d.semantics(a).is_none());
    d.event(mouse(Pointer::Down, 350.));
    let b = d.focus().unwrap();
    assert_ne!(a, b);
    assert_eq!(d.semantics(b).unwrap().checked, Some(true));
    d.event(mouse(Pointer::Cancel, 350.));
    d.event(mouse(Pointer::Up, 350.));
    assert_eq!(d.model().clicks, 0)
}
#[test]
fn capture_input_and_measurement_are_local() {
    let mut d = setup();
    d.event(mouse(Pointer::Down, 20.));
    let id = d.focus().unwrap();
    d.event(mouse(Pointer::Drag, 410.));
    assert_eq!(d.model().clicks, 1);
    d.event(mouse(Pointer::Up, 410.));
    d.event(Event::Text("绘图"));
    assert_eq!(d.semantics(id).unwrap().name, "绘图");
    assert_eq!(d.stats().laid_out, 0);
    assert_eq!(d.stats().measured, 1);
    assert_eq!(d.dispatch(Action::Set(80)), Update::Idle);
    d.batch([Action::Set(40), Action::Set(90)]);
    assert_eq!(d.stats().invalidated, 1);
    assert_eq!(d.bounds(id).unwrap().w, 90.);
    assert!(d.stats().laid_out > 0);
}

fn resize<M: Model>(rt: &mut Runtime<M>, width: f32) {
    rt.event(Event::Resize(Viewport {
        width,
        height: 300.,
        scale: 1.,
    }));
}

#[test]
fn scroll_reuses_only_the_overlap_and_preserves_keys_after_reorder() {
    struct Rows(Vec<usize>);
    impl Model for Rows {
        type Topic = usize;
        type Msg = usize;
        fn view(&self) -> Element<Self> {
            Element::virtual_list(
                List {
                    items: |m: &Self| &m.0,
                    row_height: |_| 30.,
                    row: |_, key| Element::label(key.to_string(), Text::new(14., 0)).watch(key),
                    activate: |i| i,
                    toggle: |i| i,
                    empty: "",
                },
                0,
            )
        }
        fn update(&mut self, topic: usize, c: &mut Changes<usize>) {
            if topic == 0 {
                self.0.swap(0, 1);
            }
            c.invalidate(topic);
        }
    }
    let mut r = Runtime::new(Rows((1..=100).collect()));
    resize(&mut r, 300.);
    let list = r.root();
    let mut offset = 0;
    // Fractional rows at either end, both directions and disjoint jumps.
    for target in [1, 61, 60, 30, 752, 2700, 2699, 2455, 0] {
        let old: Vec<_> = r.children(list).iter().map(|&id| (id, r.key(id))).collect();
        r.event(Event::Scroll {
            at: Point { x: 10., y: 10. },
            delta: Point {
                x: 0.,
                y: (target - offset) as f32,
            },
            modifiers: Modifiers::default(),
        });
        offset = target;
        let expected = offset as usize / 30..(offset as usize + 300).div_ceil(30);
        let visible = r.children(list);
        assert_eq!(visible.len(), expected.len());
        for (i, &child) in expected.zip(visible) {
            assert_eq!(r.key(child), Some(i + 1));
            assert_eq!(r.bounds(child).unwrap().y, i as f32 * 30. - offset as f32);
        }
        for (child, key) in old {
            let retained = visible.iter().copied().find(|&id| r.key(id) == key);
            assert_eq!(retained, r.key(child).map(|_| child));
        }
        let first_key = r.key(visible[0]).unwrap();
        assert_eq!(r.dispatch(first_key), Update::Redraw);
    }
    let first = r.children(list)[0];
    r.dispatch(0);
    assert_eq!(r.children(list)[1], first);
    assert_eq!(r.dispatch(100), Update::Idle);
}
