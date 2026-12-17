#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use witchui::*;
struct Counter(u32);
impl App for Counter {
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
                self.0 += 1;
                Update::Redraw
            }
            Event::Key {
                key: Key::Escape,
                pressed: true,
                ..
            } => Update::Close,
            _ => Update::Idle,
        }
    }
    fn draw(&mut self, frame: &mut Frame<'_>) {
        let v = frame.viewport();
        frame.fill(Rect::new(0., 0., v.width, v.height), 0xf5f7fb, 0.);
        frame.label(
            Point { x: 28., y: 30. },
            v.width - 56.,
            "Click anywhere or press Space",
            Text::new(15., 0x43526b),
        );
        frame.label(
            Point { x: 28., y: 68. },
            v.width - 56.,
            &self.0.to_string(),
            Text::new(42., 0x2059cb).bold(),
        );
    }
}
fn main() -> std::io::Result<()> {
    run(
        Window::new("WitchUI · Counter", 360., 170.).minimum(300., 160.),
        Counter(0),
    )
}
