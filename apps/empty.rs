#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use witchui::*;
struct Empty;
impl App for Empty {
    fn event(&mut self, e: Event<'_>) -> Update {
        if matches!(
            e,
            Event::Key {
                key: Key::Escape,
                pressed: true,
                ..
            }
        ) {
            Update::Close
        } else {
            Update::Idle
        }
    }
    fn draw(&mut self, _: &mut Frame<'_>) {}
}
fn main() -> std::io::Result<()> {
    run(Window::new("WitchUI · Empty", 1000., 704.), Empty)
}
