//! Exercise the real event loop on the main thread, without synthetic OS input.
use std::cell::Cell;
use witchui::prelude::*;

struct Probe<'a> {
    id: WindowId,
    rendered: &'a Cell<bool>,
    closing: &'a Cell<bool>,
}
impl App for Probe<'_> {
    fn event(&mut self, event: Event<'_>) -> Update {
        match event {
            Event::Closing => {
                self.closing.set(true);
                Update::Idle
            }
            Event::Resize(_) => Update::Redraw,
            _ => Update::Idle,
        }
    }

    fn draw(&mut self, f: &mut Frame<'_>) {
        let v = f.viewport();
        assert!(v.width > 0. && v.height > 0. && v.scale.is_finite() && v.scale > 0.);
        f.fill(f.dirty(), 0xffffff, 0.);
        let style = Text::new(15., 0x222735);
        assert!(f.text_width("WitchUI", style) > 0.);
        f.label(
            Point { x: 16., y: 16. },
            v.width - 32.,
            "WitchUI · 你好",
            style,
        );
        if !self.rendered.replace(true) {
            // This only posts a request. Destruction must occur after the pass.
            assert!(self.id.close());
        }
    }
}

fn main() -> std::io::Result<()> {
    let rendered = Cell::new(false);
    let closing = Cell::new(false);
    run_windows(
        Window::new("WitchUI smoke", 280., 130.),
        Limits::default(),
        |id| Probe {
            id,
            rendered: &rendered,
            closing: &closing,
        },
    )?;
    assert!(rendered.get() && closing.get());
    println!("OK {} native render and close", std::env::consts::OS);
    Ok(())
}
