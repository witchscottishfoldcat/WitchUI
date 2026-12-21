//! The supported application-facing imports for the 0.9 line.
//!
//! Optional modules add names without initializing the corresponding backends.
//! The raw native bridge and individual backend types are intentionally absent.
//!
//! ```no_run
//! use witchui::prelude::*;
//!
//! struct Hello;
//! impl App for Hello {
//!     fn event(&mut self, _: Event<'_>) -> Update { Update::Idle }
//!     fn draw(&mut self, frame: &mut Frame<'_>) {
//!         frame.label(Point { x: 24., y: 24. }, 300., "Hello", Text::new(18., 0x172033));
//!     }
//! }
//! # fn main() -> std::io::Result<()> {
//! run(Window::new("Hello", 480., 320.), Hello)
//! # }
//! ```
#[cfg(feature = "motion")]
pub use crate::motion::{Timeline, Transition, ease};
pub use crate::{
    App, Event, Frame, FrameInfo, Ime, Key, Limits, Modifiers, Point, Pointer, Rect, Text,
    TextState, Update, Viewport, Window, WindowId,
    layout::{Align, Flex, Insets, Justify, Track},
    run, run_windows,
    widgets::{Button, Theme},
};
#[cfg(feature = "view")]
pub use crate::{
    run_view,
    view::{Changes, Element, Model, Runtime},
};
