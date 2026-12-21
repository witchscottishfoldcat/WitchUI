//! Controlled widgets with stable IDs. Route events to the topmost layer only.
//! Keep state in the application, independent of the current layout.
use crate::{Event, Frame, Key, Point, Pointer, Rect, Text};
mod input;
pub use input::{Edit, Input, copy as copy_text, paste as paste_text};
mod list;
pub use list::VirtualList;

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub ink: u32,
    pub muted: u32,
    pub border: u32,
    pub surface: u32,
    pub hover: u32,
    pub accent: u32,
    pub pressed: u32,
    pub tint: u32,
}
impl Default for Theme {
    fn default() -> Self {
        Self {
            ink: 0x222735,
            muted: 0x737987,
            border: 0xe1e3e9,
            surface: 0xffffff,
            hover: 0xf5f6f9,
            accent: 0x5655d9,
            pressed: 0x4141bc,
            tint: 0xeeedff,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub id: u32,
    pub rect: Rect,
    pub enabled: bool,
}
impl Target {
    pub fn new(id: u32, rect: Rect) -> Self {
        Self {
            id,
            rect,
            enabled: true,
        }
    }
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
}
#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct Controls {
    pub focus: Option<u32>,
    pub hot: Option<u32>,
    pub pressed: Option<u32>,
    pub keyboard: bool,
}
#[derive(Default)]
pub struct Reply {
    pub clicked: Option<u32>,
    pub redraw: bool,
}
impl Controls {
    pub fn focus(&mut self, id: u32) {
        self.focus = Some(id);
        self.keyboard = true;
    }
    pub fn handle(&mut self, event: Event<'_>, targets: &[Target]) -> Reply {
        let prior = *self;
        let hit = |p| {
            targets
                .iter()
                .rev()
                .find(|t| t.enabled && t.rect.contains(p))
                .map(|t| t.id)
        };
        let mut clicked = None;
        if self
            .focus
            .is_some_and(|id| !targets.iter().any(|t| t.id == id && t.enabled))
        {
            self.focus = None;
        }
        match event {
            Event::Pointer { phase, at, .. } => match phase {
                Pointer::Down => {
                    self.keyboard = false;
                    self.hot = hit(at);
                    self.focus = self.hot;
                    self.pressed = self.hot
                }
                Pointer::Move | Pointer::Drag => self.hot = hit(at),
                Pointer::Up => {
                    self.hot = hit(at);
                    clicked = self.pressed.take().filter(|id| Some(*id) == self.hot);
                }
                Pointer::Leave => self.hot = None,
                Pointer::Cancel => {
                    self.hot = None;
                    self.pressed = None;
                }
            },
            Event::Focus(false) => {
                self.hot = None;
                self.pressed = None;
            }
            Event::Key {
                key: Key::Tab,
                pressed: true,
                modifiers,
            } => {
                self.keyboard = true;
                let n = targets.len();
                let mut index = targets
                    .iter()
                    .position(|t| self.focus == Some(t.id))
                    .unwrap_or(if modifiers.shift {
                        0
                    } else {
                        n.saturating_sub(1)
                    });
                for _ in 0..n {
                    index = if modifiers.shift {
                        (index + n - 1) % n
                    } else {
                        (index + 1) % n
                    };
                    if targets[index].enabled {
                        self.focus = Some(targets[index].id);
                        break;
                    }
                }
            }
            Event::Key {
                key: Key::Space | Key::Enter,
                pressed: true,
                ..
            } => clicked = self.focus,
            _ => {}
        }
        Reply {
            clicked,
            redraw: *self != prior || clicked.is_some(),
        }
    }
    pub fn ring(&self, f: &mut Frame<'_>, t: Target, theme: Theme) {
        if self.keyboard && self.focus == Some(t.id) && t.enabled {
            panel(f, inset(t.rect, -3.), 9., theme.accent, theme.surface);
        }
    }
}
pub fn inset(r: Rect, n: f32) -> Rect {
    Rect::new(
        r.x + n,
        r.y + n,
        (r.w - 2. * n).max(0.),
        (r.h - 2. * n).max(0.),
    )
}
pub fn point(x: f32, y: f32) -> Point {
    Point { x, y }
}
pub fn panel(f: &mut Frame<'_>, r: Rect, radius: f32, border: u32, bg: u32) {
    f.fill(r, border, radius);
    f.fill(inset(r, 1.), bg, (radius - 1.).max(0.));
}
pub fn label(f: &mut Frame<'_>, r: Rect, s: &str, style: Text) {
    let y = r.y + (r.h - style.size - 6.) / 2.;
    f.clipped(r, |f| f.label(point(r.x, y), 1e6, s, style));
}
pub fn centered(f: &mut Frame<'_>, r: Rect, s: &str, style: Text) {
    let x = ((r.w - f.text_width(s, style)) * 0.5).max(0.).round();
    label(f, Rect::new(r.x + x, r.y, r.w - x, r.h), s, style);
}
pub fn chevron(f: &mut Frame<'_>, p: Point, ink: u32) {
    f.line(point(p.x - 4., p.y - 2.), point(p.x, p.y + 2.), 1.6, ink);
    f.line(point(p.x, p.y + 2.), point(p.x + 4., p.y - 2.), 1.6, ink);
}
pub fn tick(f: &mut Frame<'_>, p: Point, ink: u32) {
    f.line(point(p.x - 4., p.y), point(p.x - 1., p.y + 3.), 1.8, ink);
    f.line(
        point(p.x - 1., p.y + 3.),
        point(p.x + 4.5, p.y - 3.),
        1.8,
        ink,
    );
}
#[derive(Clone, Copy, PartialEq)]
pub enum Button {
    Primary,
    Secondary,
    Quiet,
}
impl Button {
    pub fn draw(self, f: &mut Frame<'_>, t: Target, label: &str, c: &Controls, theme: Theme) {
        let r = t.rect;
        c.ring(f, t, theme);
        let hot = t.enabled && c.hot == Some(t.id);
        let down = hot && c.pressed == Some(t.id);
        let ink = if !t.enabled {
            theme.muted
        } else if self == Self::Primary {
            0xffffff
        } else {
            theme.ink
        };
        let bg = if !t.enabled {
            theme.hover
        } else if self == Self::Primary {
            if down {
                theme.pressed
            } else if hot {
                theme.accent.saturating_sub(0x080808)
            } else {
                theme.accent
            }
        } else if down {
            theme.tint
        } else if hot {
            theme.hover
        } else {
            theme.surface
        };
        if self == Self::Secondary {
            panel(f, r, 8., theme.border, bg)
        } else if self != Self::Quiet || hot {
            f.fill(r, bg, 8.);
        }
        centered(f, r, label, Text::new(14., ink).bold());
    }
}

pub struct Checkbox;
impl Checkbox {
    pub fn draw(f: &mut Frame<'_>, r: Rect, on: bool, hot: bool, theme: Theme) {
        let b = Rect::new(r.x + (r.w - 17.) / 2., r.y + (r.h - 17.) / 2., 17., 17.);
        if on {
            f.fill(b, theme.accent, 5.);
            tick(f, point(b.x + 8.5, b.y + 8.5), 0xffffff);
        } else {
            panel(
                f,
                b,
                5.,
                if hot { theme.accent } else { 0xbfc4d0 },
                if hot { theme.tint } else { theme.surface },
            )
        }
    }
}
pub struct Switch;
impl Switch {
    pub fn draw(f: &mut Frame<'_>, r: Rect, on: bool, theme: Theme) {
        Self::draw_progress(f, r, f32::from(on), theme)
    }
    pub fn draw_progress(f: &mut Frame<'_>, r: Rect, t: f32, theme: Theme) {
        let t = t.clamp(0., 1.);
        #[cfg(feature = "motion")]
        let color = crate::motion::color(0xc4c8d2, theme.accent, t);
        #[cfg(not(feature = "motion"))]
        let color = if t >= 0.5 { theme.accent } else { 0xc4c8d2 };
        let x = r.x + r.w - 36.;
        let y = r.y + (r.h - 20.) / 2.;
        f.fill(Rect::new(x, y, 36., 20.), color, 10.);
        f.fill(Rect::new(x + 2. + 16. * t, y + 2., 16., 16.), 0xffffff, 8.);
    }
}
#[derive(Default, Debug)]
pub struct Dropdown {
    pub selected: usize,
    pub open: bool,
    highlight: usize,
}
#[derive(PartialEq, Debug)]
pub enum MenuEvent {
    Pass,
    Consumed,
    Changed(usize),
}
impl Dropdown {
    pub fn highlighted(&self) -> usize {
        self.highlight
    }
    pub fn show(&mut self) {
        self.open = true;
        self.highlight = self.selected;
    }
    fn popup(r: Rect, n: usize) -> Rect {
        Rect::new(r.x, r.y + r.h + 6., r.w, 10. + n as f32 * 33.)
    }
    /// Call before dispatching to underlying widgets while open.
    pub fn handle(&mut self, e: Event<'_>, r: Rect, n: usize) -> MenuEvent {
        use MenuEvent::*;
        if !self.open {
            return Pass;
        }
        if n == 0 {
            self.open = false;
            return Consumed;
        }
        self.highlight = self.highlight.min(n - 1);
        let menu = Self::popup(r, n);
        match e {
            Event::Key {
                key: Key::Down,
                pressed: true,
                ..
            } => self.highlight = (self.highlight + 1) % n,
            Event::Key {
                key: Key::Up,
                pressed: true,
                ..
            } => self.highlight = (self.highlight + n - 1) % n,
            Event::Key {
                key: Key::Enter | Key::Space,
                pressed: true,
                ..
            } => {}
            Event::Key {
                key: Key::Escape | Key::Tab,
                pressed: true,
                ..
            }
            | Event::Focus(false) => self.open = false,
            Event::Pointer { phase, at, .. } => {
                let inside =
                    menu.contains(at) && at.y >= menu.y + 5. && at.y < menu.y + menu.h - 5.;
                if inside {
                    self.highlight = ((at.y - menu.y - 5.) / 33.) as usize;
                }
                if phase != Pointer::Down {
                    return Consumed;
                }
                if !inside {
                    self.open = false;
                    return Consumed;
                }
            }
            _ => return Consumed,
        }
        if matches!(
            e,
            Event::Pointer {
                phase: Pointer::Down,
                ..
            } | Event::Key {
                key: Key::Enter | Key::Space,
                pressed: true,
                ..
            }
        ) {
            self.open = false;
            self.selected = self.highlight;
            return Changed(self.selected);
        }
        Consumed
    }
    pub fn draw(&self, f: &mut Frame<'_>, t: Target, items: &[&str], c: &Controls, theme: Theme) {
        let r = t.rect;
        c.ring(f, t, theme);
        panel(
            f,
            r,
            8.,
            if self.open {
                theme.accent
            } else {
                theme.border
            },
            if c.hot == Some(t.id) {
                theme.hover
            } else {
                theme.surface
            },
        );
        label(
            f,
            Rect::new(r.x + 13., r.y, r.w - 39., r.h),
            items.get(self.selected).unwrap_or(&""),
            Text::new(14., theme.ink),
        );
        chevron(f, point(r.x + r.w - 17., r.y + r.h / 2.), theme.muted);
    }
    pub fn popup_draw(&self, f: &mut Frame<'_>, r: Rect, items: &[&str], theme: Theme) {
        if !self.open {
            return;
        }
        let m = Self::popup(r, items.len());
        panel(f, m, 9., theme.border, theme.surface);
        for (i, s) in items.iter().enumerate() {
            let row = Rect::new(m.x + 5., m.y + 5. + i as f32 * 33., m.w - 10., 33.);
            if self.highlight == i {
                f.fill(row, theme.tint, 6.);
            }
            label(
                f,
                Rect::new(row.x + 8., row.y, row.w - 26., row.h),
                s,
                Text::new(14., theme.ink),
            );
            if self.selected == i {
                tick(f, point(row.x + row.w - 12., row.y + 16.), theme.accent)
            }
        }
    }
}

/// Blocks background interaction and restores focus on dismissal.
#[derive(Default)]
pub struct Dialog {
    pub open: bool,
    restore: Option<u32>,
}
impl Dialog {
    #[cfg(feature = "view")]
    pub(crate) fn forget(&mut self, id: u32) {
        if self.restore == Some(id) {
            self.restore = None
        }
    }

    pub fn show(&mut self, c: &mut Controls, first: u32) {
        self.restore = c.focus;
        self.open = true;
        *c = Controls::default();
        c.focus(first);
    }
    pub fn close(&mut self, c: &mut Controls) {
        self.open = false;
        *c = Controls {
            focus: self.restore.take(),
            ..Default::default()
        };
    }
    pub fn bounds(area: Rect, width: f32, height: f32) -> Rect {
        let w = width.min((area.w - 24.).max(0.));
        let h = height.min((area.h - 24.).max(0.));
        Rect::new(
            area.x + (area.w - w) * 0.5,
            area.y + (area.h - h) * 0.5,
            w,
            h,
        )
    }
    pub fn dismiss(e: Event<'_>, r: Rect) -> bool {
        matches!(
            e,
            Event::Key {
                key: Key::Escape,
                pressed: true,
                ..
            }
        ) || matches!(e,Event::Pointer{phase:Pointer::Down,at,..} if !r.contains(at))
    }
    pub fn draw(&self, f: &mut Frame<'_>, r: Rect, theme: Theme) {
        if self.open {
            let v = f.viewport();
            f.overlay(Rect::new(0., 0., v.width, v.height), 0x171b33, 0.29);
            panel(f, r, 16., theme.border, theme.surface)
        }
    }
}
