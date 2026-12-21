#![cfg(feature = "motion")]
use std::time::Duration;
use witchui::{Point, Rect, motion::*};
fn ms(v: u64) -> Duration {
    Duration::from_millis(v)
}
#[test]
fn redirect_cancel_and_generation() {
    for at in [0, 400, 990] {
        let mut t = Timeline::default();
        let first = t.start(1, 0., Transition::ease(1000, ease::linear).to(1.));
        t.advance(ms(at), false, |_| {});
        let before = t.sample(1).unwrap();
        assert!((before.value - at as f32 / 1000.).abs() < 0.0001);
        let second = t.start(1, 99., Transition::spring(4., 0.72).to(0.));
        assert!(!t.cancel(first));
        assert_eq!(before.value, t.sample(1).unwrap().value);
        assert_eq!(before.velocity, t.sample(1).unwrap().velocity);
        let mut finished = 0;
        t.advance(ms(120), false, |s| {
            assert!(s.value.is_finite());
            if s.finished {
                finished += 1
            }
        });
        t.advance(ms(60000), false, |s| {
            assert_eq!(s.ticket, second);
            assert!(s.finished);
            assert_eq!(s.value, 0.);
            finished += 1
        });
        assert_eq!(finished, 1);
        assert!(t.is_empty());
        let ticket = t.start(1, 0., Transition::ease(1000, ease::linear).to(1.));
        t.advance(ms(at), false, |_| {});
        assert!(t.cancel(ticket));
        t.advance(ms(1000), false, |_| panic!("cancelled callback"));
    }
}
#[test]
fn sequence_and_reduced_motion() {
    let mut t = Timeline::default();
    t.sequence(
        1,
        0.,
        Transition::ease(100, ease::linear).delayed(100).to(1.),
        [
            Transition::ease(200, ease::linear).to(3.),
            Transition::spring(4., 0.8).to(5.),
        ],
    );
    t.advance(ms(80), false, |s| assert_eq!(s.value, 0.));
    t.advance(ms(220), false, |s| assert_eq!(s.value, 2.));
    t.advance(Duration::ZERO, true, |s| {
        assert!(s.finished && s.value == 5.)
    });
    assert_eq!(t.len(), 0);
    t.start(2, 3., Transition::ease(0, ease::linear).to(4.));
    t.advance(Duration::ZERO, false, |s| assert_eq!(s.value, 4.));
    assert!(t.is_empty());
}
#[test]
fn clock_independent_at_60_and_120_hz() {
    for n in [1, 20, 100] {
        let sample = |hz: u32| {
            let mut t = Timeline::default();
            for key in 0..n {
                t.start(key, 0., Transition::spring(2., 0.56).to(1.));
            }
            let mut prev = Duration::ZERO;
            let mut mid = 0.;
            let mut finished = 0;
            for i in 1..=2 * hz {
                let now = Duration::from_secs_f64(i as f64 / hz as f64);
                t.advance(now - prev, false, |s| {
                    if i == hz / 2 {
                        mid += s.value
                    }
                    if s.finished {
                        finished += 1
                    }
                });
                prev = now;
            }
            assert_eq!(finished, n);
            assert!(t.is_empty());
            mid
        };
        let a = sample(60);
        let b = sample(120);
        assert!(a > 0.);
        assert_eq!(a, b);
    }
}
#[test]
fn transform_hit_and_union() {
    let a = Transform::default();
    let b = Transform {
        offset: Point { x: 60., y: 15. },
        scale: 2.,
        angle: 1.2,
        opacity: 0.,
    };
    let mid = a.between(b, 0.5);
    assert_eq!(mid.opacity, 0.5);
    let p = Point { x: 31., y: -5. };
    let back = mid.unmap(mid.map(p)).unwrap();
    assert!((back.x - p.x).abs() < 0.0001 && (back.y - p.y).abs() < 0.0001);
    assert_eq!(color(0xff0000, 0x00ff00, 0.5), 0x808000);
    assert_eq!(
        damage(Rect::new(1., 10., 100., 4.), Rect::new(2., 3., 1., 3.)),
        Rect::new(1., 3., 100., 11.)
    )
}
#[cfg(feature = "view")]
#[test]
fn node_lifetime_and_no_layout_during_animation() {
    use witchui::{App, Event, Update, Viewport, view::*};
    #[derive(Default)]
    struct M {
        on: bool,
        gone: bool,
    }
    impl Model for M {
        type Topic = bool;
        type Msg = bool;
        fn view(&self) -> Element<Self> {
            Element::bind(false, |m: &Self, _| {
                if m.gone {
                    Element::space()
                } else {
                    Element::canvas(|_, _, _| {}).watch(true).transition(
                        |m: &Self, _| f32::from(m.on),
                        Transition::ease(100, ease::linear),
                    )
                }
            })
        }
        fn update(&mut self, toggle: bool, c: &mut Changes<bool>) {
            if toggle {
                self.on = !self.on
            } else {
                self.gone = !self.gone
            }
            c.invalidate(toggle);
        }
    }
    let mut rt = Runtime::new(M::default());
    rt.event(Event::Resize(Viewport {
        width: 100.,
        height: 100.,
        scale: 1.,
    }));
    rt.dispatch(true);
    assert!(rt.wants_frame());
    assert_eq!(rt.advance(ms(40), false), Update::Redraw);
    assert_eq!(rt.stats().laid_out, 0);
    rt.dispatch(true);
    assert_eq!(rt.active_tracks(), 1);
    rt.dispatch(false);
    assert_eq!(rt.active_tracks(), 0);
    rt.dispatch(false);
    assert!(!rt.wants_frame());
    rt.dispatch(true);
    rt.advance(ms(5), true);
    assert!(!rt.wants_frame())
}
