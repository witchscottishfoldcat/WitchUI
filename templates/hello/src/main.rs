#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use witchui::prelude::*;

struct Swatches {
    index: usize,
}
const PALETTE: [(&str, u32); 4] = [
    ("海松绿", 0x16594f),
    ("靛蓝", 0x3d4696),
    ("赤陶", 0xa64b38),
    ("墨灰", 0x283238),
];
impl App for Swatches {
    fn event(&mut self, event: Event<'_>) -> Update {
        match event {
            Event::Pointer {
                phase: Pointer::Down,
                ..
            }
            | Event::Key {
                key: Key::Space,
                pressed: true,
                ..
            } => {
                self.index = (self.index + 1) % PALETTE.len();
                Update::Redraw
            }
            Event::Resize(_) => Update::Redraw,
            _ => Update::Idle,
        }
    }
    fn draw(&mut self, f: &mut Frame<'_>) {
        let v = f.viewport();
        let (name, c) = PALETTE[self.index];
        f.fill(f.dirty(), 0xf6f4ee, 0.);
        let swatch = Rect::new(24., 24., v.width - 48., v.height - 90.);
        f.fill(swatch, c, 18.);
        f.label(
            Point { x: 48., y: 48. },
            swatch.w - 48.,
            name,
            Text::new(30., 0xffffff).bold(),
        );
        f.label(
            Point {
                x: 48.,
                y: swatch.h - 34.,
            },
            swatch.w - 48.,
            &format!("#{c:06X}"),
            Text::new(18., 0xffffff),
        );
        f.label(
            Point {
                x: 26.,
                y: v.height - 45.,
            },
            v.width - 52.,
            "点击或按空格切换颜色",
            Text::new(14., 0x475153),
        );
    }
}
fn main() -> std::io::Result<()> {
    run(
        Window::new("WitchUI · 色卡", 480., 330.).minimum(270., 250.),
        Swatches { index: 0 },
    )
}
#[test]
fn discrete_events_only() {
    let mut app = Swatches { index: 0 };
    for pressed in [true, false] {
        app.event(Event::Key {
            key: Key::Space,
            pressed,
            modifiers: Modifiers::default(),
        });
    }
    assert_eq!(app.index, 1)
}
