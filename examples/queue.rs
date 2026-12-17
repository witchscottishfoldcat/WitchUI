//! 10,000 variable height rows. Only visible rows are formatted.
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use std::fmt::Write;
use witchui::*;

const N: usize = 10_000;
const HEADER: f32 = 108.;
const JOBS: [&str; 6] = [
    "同步设计资源",
    "导出项目周报",
    "生成预览图",
    "整理收件箱",
    "归档项目文件",
    "检查同步状态",
];
const BLUE: u32 = 0x2459cf;
const INK: u32 = 0x1d2b45;
const SUB: u32 = 0x637491;

struct Queue {
    view: Viewport,
    offsets: Heights,
    scroll: f32,
    selected: usize,
    done: Vec<bool>,
    caption: String,
    query: String,
    marked: String,
    editing: bool,
    drag: Option<f32>,
}
impl Queue {
    fn new() -> Self {
        let mut offsets = Heights::zeroed(N);
        for i in 0..N {
            offsets.set(i, if i % 4 == 0 { 60. } else { 48. });
        }
        Self {
            view: Viewport::default(),
            offsets,
            scroll: 0.,
            selected: 0,
            done: (0..N).map(|i| i % 3 != 0).collect(),
            caption: String::with_capacity(80),
            query: String::with_capacity(5),
            marked: String::new(),
            editing: false,
            drag: None,
        }
    }
    fn extent(&self) -> f32 {
        (self.view.height - HEADER).max(0.)
    }
    fn limit(&self) -> f32 {
        (self.offsets.total() - self.extent()).max(0.)
    }
    fn move_to(&mut self, offset: f32) {
        self.scroll = offset.clamp(0., self.limit());
    }
    fn select(&mut self, i: usize) {
        self.selected = i.min(N - 1);
        let top = self.offsets.y(self.selected);
        let end = self.offsets.y(self.selected + 1);
        if top < self.scroll {
            self.move_to(top)
        } else if end > self.scroll + self.extent() {
            self.move_to(end - self.extent());
        }
    }
    fn field(&self) -> Rect {
        Rect::new(self.view.width - 238., 24., 122., 36.)
    }
    fn jump(&self) -> Rect {
        Rect::new(self.view.width - 104., 24., 78., 36.)
    }
    fn thumb(&self) -> Rect {
        let height = (self.extent().powi(2) / self.offsets.total())
            .max(28.)
            .min(self.extent());
        let y = HEADER + (self.extent() - height) * self.scroll / self.limit().max(1.);
        Rect::new(self.view.width - 9., y, 5., height)
    }
    fn slide(&mut self, y: f32, grab: f32) {
        self.move_to((y - HEADER - grab) * self.limit() / (self.extent() - self.thumb().h).max(1.))
    }
    fn go(&mut self) {
        let target = self
            .query
            .parse::<usize>()
            .unwrap_or(if self.scroll == 0. { N } else { 1 });
        self.select(target.saturating_sub(1));
        self.query.clear();
        self.marked.clear();
        self.editing = false;
    }
    fn pointer(&mut self, at: Point) {
        if self.jump().contains(at) {
            self.go();
            return;
        }
        self.editing = self.field().contains(at);
        if self.editing || at.y < HEADER {
            return;
        }
        if at.x >= self.view.width - 14. {
            let b = self.thumb();
            let grab = if (b.y..b.y + b.h).contains(&at.y) {
                at.y - b.y
            } else {
                b.h / 2.
            };
            self.drag = Some(grab);
            self.slide(at.y, grab);
        } else {
            self.selected = self.offsets.at(self.scroll + at.y - HEADER);
            if at.x >= self.view.width - 121. {
                self.done[self.selected] ^= true;
            }
        }
    }
    fn row(&mut self, f: &mut Frame<'_>, i: usize) {
        let w = self.view.width;
        let y = HEADER + self.offsets.y(i) - self.scroll;
        let height = self.offsets.y(i + 1) - self.offsets.y(i);
        let mid = y + height / 2.;
        let selected = self.selected == i;
        if selected {
            f.fill(Rect::new(14., y + 2., w - 30., height - 4.), 0xeef4ff, 8.);
            f.fill(Rect::new(14., mid - 12., 3., 24.), BLUE, 2.);
        }
        self.caption.clear();
        write!(self.caption, "#{:05}", i + 1).unwrap();
        f.label(
            Point {
                x: 30.,
                y: mid - 10.,
            },
            80.,
            &self.caption,
            Text::new(13., if selected { BLUE } else { SUB }),
        );
        f.label(
            Point {
                x: 118.,
                y: mid - 11.,
            },
            w - 260.,
            JOBS[i % 6],
            Text::new(15., INK),
        );
        let (bg, fg, name) = if self.done[i] {
            (0xe6f6ef, 0x117554, "已完成")
        } else {
            (0xfff2da, 0x966015, "待处理")
        };
        f.fill(Rect::new(w - 115., mid - 13., 82., 26.), bg, 13.);
        f.fill(Rect::new(w - 103., mid - 3., 6., 6.), fg, 3.);
        f.label(
            Point {
                x: w - 89.,
                y: mid - 10.,
            },
            55.,
            name,
            Text::new(13., fg),
        );
    }
}
impl App for Queue {
    fn event(&mut self, e: Event<'_>) -> Update {
        match e {
            Event::Resize(v) => {
                self.view = v;
                self.move_to(self.scroll)
            }
            Event::Scroll { delta, .. } => {
                let old = self.scroll;
                self.move_to(old + delta.y);
                if old == self.scroll {
                    return Update::Idle;
                }
            }
            Event::Pointer {
                phase: Pointer::Down,
                at,
                ..
            } => self.pointer(at),
            Event::Pointer {
                phase: Pointer::Drag,
                at,
                ..
            } if self.drag.is_some() => self.slide(at.y, self.drag.unwrap()),
            Event::Pointer {
                phase: Pointer::Up | Pointer::Cancel,
                ..
            } => {
                self.drag = None;
                return Update::Idle;
            }
            Event::Focus(false) => {
                self.editing = false;
                self.marked.clear();
                self.drag = None;
            }
            Event::Compose(s) if self.editing => {
                self.marked.clear();
                self.marked.extend(s.chars().take(5));
            }
            Event::Text(s) => {
                self.marked.clear();
                if !self.editing && !s.chars().any(|c| c.is_ascii_digit()) {
                    return Update::Idle;
                }
                self.editing = true;
                self.query.extend(
                    s.chars()
                        .filter(char::is_ascii_digit)
                        .take(5 - self.query.len()),
                );
            }
            Event::Key {
                key, pressed: true, ..
            } => match key {
                Key::Down => self.select(self.selected + 1),
                Key::Up => self.select(self.selected.saturating_sub(1)),
                Key::Home => self.select(0),
                Key::End => self.select(N - 1),
                Key::PageUp => self.move_to(self.scroll - self.extent()),
                Key::PageDown => self.move_to(self.scroll + self.extent()),
                Key::Enter if self.editing => self.go(),
                Key::Enter | Key::Space if !self.editing => self.done[self.selected] ^= true,
                Key::Tab => self.editing = !self.editing,
                Key::Escape => {
                    self.editing = false;
                    self.query.clear();
                    self.marked.clear();
                }
                Key::Backspace if self.editing => {
                    self.query.pop();
                }
                _ => return Update::Idle,
            },
            _ => return Update::Idle,
        }
        Update::Redraw
    }
    fn draw(&mut self, f: &mut Frame<'_>) {
        self.view = f.viewport();
        let w = self.view.width;
        f.fill(Rect::new(0., 0., w, self.view.height), 0xffffff, 0.);
        f.label(
            Point { x: 26., y: 20. },
            w - 330.,
            "任务队列",
            Text::new(24., INK).bold(),
        );
        f.label(
            Point { x: 27., y: 53. },
            w - 290.,
            "10,000 项任务",
            Text::new(13., SUB),
        );
        let field = self.field();
        f.fill(field, if self.editing { BLUE } else { 0xd8e0ec }, 8.);
        f.fill(Rect::new(field.x + 1., 25., 120., 34.), 0xffffff, 7.);
        let style = Text::new(14., INK);
        self.caption.clear();
        self.caption.push_str(&self.query);
        self.caption.push_str(&self.marked);
        let x = field.x + 11.;
        if self.caption.is_empty() && !self.editing {
            f.label(Point { x, y: 32. }, 105., "输入编号", Text::new(14., SUB));
        } else {
            f.label(Point { x, y: 32. }, 106., &self.caption, style);
        }
        if self.editing {
            let caret = Rect::new(x + f.text_width(&self.caption, style), 33., 1.5, 18.);
            f.fill(caret, BLUE, 0.);
            f.caret(caret);
        }
        let jump = self.jump();
        f.fill(jump, BLUE, 8.);
        f.label(
            Point {
                x: jump.x + 24.,
                y: 32.,
            },
            52.,
            if !self.query.is_empty() {
                "跳转"
            } else if self.scroll == 0. {
                "末尾"
            } else {
                "开头"
            },
            Text::new(14., 0xffffff).bold(),
        );
        f.fill(Rect::new(0., 80., w, 28.), 0xf6f8fb, 0.);
        for (x, s) in [(30., "编号"), (118., "任务名称"), (w - 87., "状态")] {
            f.label(Point { x, y: 85. }, 88., s, Text::new(12., SUB));
        }
        f.clipped(Rect::new(0., HEADER, w, self.extent()), |f| {
            for i in self.offsets.visible(self.scroll, self.extent()) {
                self.row(f, i);
            }
        });
        f.fill(self.thumb(), 0xbecada, 3.);
    }
}
fn main() -> std::io::Result<()> {
    run(
        Window::new("WitchUI · 任务队列", 640., 660.).minimum(460., 300.),
        Queue::new(),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    fn queue() -> Queue {
        let mut q = Queue::new();
        q.event(Event::Resize(Viewport {
            width: 640.,
            height: 660.,
            scale: 1.,
        }));
        q
    }
    #[test]
    fn end_and_home() {
        let mut q = queue();
        q.go();
        assert_eq!(q.selected, N - 1);
        assert_eq!(q.scroll, q.limit());
        q.go();
        assert_eq!(q.selected, 0);
        assert_eq!(q.scroll, 0.);
    }
    #[test]
    fn input_and_toggle() {
        let mut q = queue();
        q.pointer(Point { x: 410., y: 30. });
        q.event(Event::Compose("一"));
        assert!(q.query.is_empty());
        q.event(Event::Text("10000"));
        assert!(q.marked.is_empty());
        q.go();
        assert_eq!(q.selected, N - 1);
        let old = q.done[N - 1];
        q.pointer(Point { x: 555., y: 655. });
        assert_eq!(q.done[N - 1], !old);
    }
    #[test]
    fn virtualization_and_drag() {
        let mut q = queue();
        for i in 0..=200 {
            q.move_to(q.limit() * i as f32 / 200.);
            assert!((10..=13).contains(&q.offsets.visible(q.scroll, q.extent()).len()));
        }
        q.pointer(Point { x: 635., y: 112. });
        q.slide(659., q.drag.unwrap());
        assert_eq!(q.scroll, q.limit());
        q.event(Event::Pointer {
            phase: Pointer::Cancel,
            at: Point::default(),
            modifiers: Modifiers::default(),
        });
        assert!(q.drag.is_none());
    }
}
