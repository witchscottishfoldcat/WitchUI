#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use std::time::Duration;
use witchui::{motion, prelude::*};
#[derive(Default)]
struct Orbit {
    tracks: Timeline<()>,
    t: f32,
    forward: bool,
}
impl App for Orbit {
    fn event(&mut self, e: Event<'_>) -> Update {
        match e {
            Event::Pointer {
                phase: Pointer::Down,
                ..
            }
            | Event::Key {
                key: Key::Space,
                pressed: true,
                ..
            } => {
                self.forward = !self.forward;
                self.tracks.start(
                    (),
                    self.t,
                    Transition::spring(1.9, 0.64).to(f32::from(self.forward)),
                );
                Update::Redraw
            }
            Event::Resize(_) => Update::Redraw,
            _ => Update::Idle,
        }
    }
    fn wants_frame(&self) -> bool {
        !self.tracks.is_empty()
    }
    fn advance(&mut self, dt: Duration, reduced: bool) -> Update {
        self.tracks.advance(dt, reduced, |s| self.t = s.value);
        Update::Redraw
    }
    fn draw(&mut self, f: &mut Frame<'_>) {
        let v = f.viewport();
        let center = Point {
            x: v.width / 2.,
            y: v.height / 2. - 12.,
        };
        let radius = (center.y - 40.).min(center.x - 38.);
        f.fill(f.dirty(), 0x101827, 0.);
        for i in 0..60 {
            let a = i as f32 * std::f32::consts::TAU / 60.;
            let r = if i % 5 == 0 { 2. } else { 1. };
            f.fill(
                Rect::new(
                    center.x + radius * a.cos() - r,
                    center.y + radius * a.sin() - r,
                    2. * r,
                    2. * r,
                ),
                0x7990ac,
                r,
            );
        }
        let azimuth = self.t * std::f32::consts::PI;
        f.fill(
            Rect::new(center.x - 26., center.y - 26., 52., 52.),
            0xffce84,
            26.,
        );
        f.fill(
            Rect::new(
                center.x + radius * azimuth.cos() - 10.,
                center.y + radius * azimuth.sin() - 10.,
                20.,
                20.,
            ),
            motion::color(0x71e4cf, 0xa5abff, self.t),
            10.,
        );
        witchui::widgets::centered(
            f,
            Rect::new(0., v.height - 54., v.width, 36.),
            "点击或按空格改变轨道方向",
            Text::new(14., 0xe3ebfb),
        );
    }
}
fn main() -> std::io::Result<()> {
    run(
        Window::new("WitchUI · 轨道", 460., 380.).minimum(270., 280.),
        Orbit::default(),
    )
}
#[test]
fn reverse_and_finish() {
    let mut app = Orbit::default();
    let e = Event::Key {
        key: Key::Space,
        pressed: true,
        modifiers: Modifiers::default(),
    };
    app.event(e);
    app.advance(Duration::from_millis(80), false);
    assert!(app.t > 0.);
    app.event(e);
    app.advance(Duration::from_millis(10), true);
    assert_eq!(app.t, 0.);
    assert!(!app.wants_frame())
}
