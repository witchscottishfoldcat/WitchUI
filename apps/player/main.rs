#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use std::time::Duration;
use witchui::{
    graphics::Image,
    motion::{self, Timeline, Transition, ease},
    widgets::*,
    *,
};
#[cfg(feature = "accessibility")]
mod access;
mod paint;
mod sleeve;
const ROW: f32 = 54.;
const TOP: f32 = 72.;
const HERO: f32 = 296.;
const COUNT: usize = 10000;
const SONGS: [(&str, &str, &str, u32); 12] = [
    ("Amber Horizon", "Mira Vale", "Sunset Studies", 246),
    ("A Quiet Orbit", "The Slow Hours", "Space Between", 218),
    ("Tidal Memory", "Elio West", "Coastal Lines", 303),
    ("Lake No. 7", "June Field", "Glass Water", 234),
    ("Paper Moons", "Nico Sol", "After Midnight", 191),
    ("Into the Pines", "Alma Reed", "Northern Trails", 242),
    ("Light Leak", "Yuna Grey", "Polaroid", 312),
    ("Velvet Rain", "Echo Theory", "Substance", 164),
    ("Rose Quartz", "Luma", "Minerals", 253),
    ("Sunday Transit", "Hugo Park", "Window Seat", 224),
    ("Signal Fire", "Mira Vale", "Sunset Studies", 201),
    ("Slow Bloom", "Kite & Co.", "Mercury", 328),
];
fn song(i: usize) -> (&'static str, &'static str, &'static str, u32) {
    SONGS[i % SONGS.len()]
}
fn time(secs: u32) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}
fn inside(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Prop {
    Cover,
    Page,
    Volume,
    Button,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Action {
    Play,
    Next,
    Prev,
    Seek,
    Knob,
    Mode,
    Track(usize),
    Player,
    Library,
    Reduce,
    Search,
    Clear,
    Like,
}
#[derive(Clone, Copy)]
struct Layout {
    screen: Rect,
    hero: Rect,
    art: Rect,
    wave: Rect,
    play: Rect,
    prev: Rect,
    next: Rect,
    knob: Rect,
    mode: Rect,
    like: Rect,
    header: Rect,
    search: Rect,
    queue: Rect,
    tabs: Rect,
    reduce: Rect,
}
fn circle_box(x: f32, y: f32, r: f32) -> Rect {
    Rect::new(x - r, y - r, 2. * r, 2. * r)
}
impl Layout {
    fn new(v: Viewport, page: f32) -> Self {
        let w = v.width;
        let y = TOP - (page * HERO).round();
        let x = 350.;
        let width = w - x - 36.;
        let cx = x + width * 0.42;
        let cy = y + 229.;
        let header = Rect::new(32., y + HERO, w - 64., 62.);
        let queue = Rect::new(
            32.,
            header.y + header.h,
            w - 64.,
            (v.height - header.y - header.h - 12.).max(0.),
        );
        Self {
            screen: Rect::new(0., 0., w, v.height),
            hero: Rect::new(0., y, w, HERO),
            art: Rect::new(36., y + 28., 236., 236.),
            wave: Rect::new(x, y + 101., width, 86.),
            play: circle_box(cx, cy, 29.),
            prev: circle_box(cx - 68., cy, 21.),
            next: circle_box(cx + 68., cy, 21.),
            knob: circle_box(w - 69., cy, 31.),
            mode: circle_box(x + 13., cy, 18.),
            like: circle_box(w - 55., y + 60., 20.),
            header,
            search: Rect::new(w - 261., header.y + 14., 228., 34.),
            queue,
            tabs: Rect::new((w - 194.) * 0.5, 18., 194., 36.),
            reduce: Rect::new(w - 164., 18., 132., 36.),
        }
    }
}
struct Player {
    rev: [u64; 7],
    size: Viewport,
    tracks: Timeline<Prop>,
    playing: bool,
    reduced: bool,
    system_reduced: bool,
    position: f64,
    id: usize,
    previous: usize,
    volume: f32,
    level: f32,
    page: f32,
    library: bool,
    turn: f32,
    pop: f32,
    repeat: bool,
    cover: Image,
    old: Option<Image>,
    liked: Vec<bool>,
    list: VirtualList,
    query: Input,
    filtered: Vec<usize>,
    editing: bool,
    hover: Option<Action>,
    held: Option<Action>,
    anchor: (Point, f32),
    dirty: Option<Rect>,
    hint: Option<ScrollHint>,
}
impl Player {
    fn new(play: bool) -> Self {
        Self {
            rev: [1; 7],
            size: Viewport::default(),
            tracks: Timeline::default(),
            playing: play,
            reduced: false,
            system_reduced: false,
            position: 78.,
            id: 0,
            previous: 0,
            volume: 0.68,
            level: 0.68,
            page: 0.,
            library: false,
            turn: 1.,
            pop: 1.,
            repeat: false,
            cover: sleeve::render(0),
            old: None,
            liked: vec![false; COUNT],
            list: VirtualList::default(),
            query: Input::default(),
            filtered: vec![],
            editing: false,
            hover: None,
            held: None,
            anchor: (Point::default(), 0.),
            dirty: None,
            hint: None,
        }
    }
    fn layout(&self) -> Layout {
        Layout::new(self.size, self.page)
    }
    fn planes(&self) -> [Rect; 7] {
        let l = self.layout();
        let x = l.wave.x;
        let y = l.hero.y;
        [
            Rect::new(l.art.x, l.art.y, 301., 236.),
            Rect::new(x, y + 14., l.wave.w + 6., 86.),
            l.wave,
            Rect::new(x - 8., y + 191., l.wave.w + 14., 78.),
            l.header,
            l.queue,
            Rect::new(0., 0., l.screen.w, TOP),
        ]
    }
    fn mark(&mut self, r: Rect) {
        for (index, b) in self.planes().into_iter().enumerate() {
            if inside(b, r) {
                self.rev[index] += 1
            }
        }

        self.dirty = Some(self.dirty.map_or(r, |a| motion::damage(a, r)))
    }
    fn all(&mut self) {
        self.rev.iter_mut().for_each(|r| *r += 1);
        self.dirty = Some(self.layout().screen)
    }
    fn quiet(&self) -> bool {
        self.reduced || self.system_reduced
    }
    fn count(&self) -> usize {
        if self.query.value().is_empty() {
            COUNT
        } else {
            self.filtered.len()
        }
    }
    fn item(&self, i: usize) -> usize {
        if self.query.value().is_empty() {
            i
        } else {
            self.filtered[i]
        }
    }
    fn filter(&mut self) {
        self.filtered.clear();
        let q = self.query.value().trim().to_lowercase();
        if !self.query.value().is_empty() {
            let hit = SONGS.map(|(name, artist, album, _)| {
                [name, artist, album]
                    .iter()
                    .any(|s| s.to_lowercase().contains(&q))
            });
            let num = q.parse::<usize>().ok();
            self.filtered
                .extend((0..COUNT).filter(|i| hit[i % SONGS.len()] || Some(i + 1) == num));
        }
        self.list.offset = 0.;
        self.mark(self.layout().header);
        self.mark(self.layout().queue);
    }
    fn set_page(&mut self, library: bool) {
        if self.library == library {
            return;
        }
        self.library = library;
        self.tracks.start(
            Prop::Page,
            self.page,
            Transition::ease(350, ease::cubic_in_out).to(f32::from(library)),
        );
        self.all()
    }
    fn change(&mut self, id: usize) {
        if id != self.id {
            self.previous = self.id;
            self.id = id;
            let outgoing = std::mem::replace(&mut self.cover, sleeve::render(id));
            self.old = Some(match self.old.take() {
                Some(old) => sleeve::snapshot(&old, &outgoing, self.turn),
                None => outgoing,
            });
            self.tracks.stop(Prop::Cover);
            self.turn = 0.;
            self.tracks.sequence(
                Prop::Cover,
                0.,
                Transition::ease(330, ease::cubic_in_out).to(0.94),
                [Transition::ease(150, ease::cubic_out).to(1.)],
            );
        }
        self.position = 0.;
        self.playing = true;
        self.all()
    }
    fn skip(&mut self, next: bool) {
        let n = self.count();
        let i = if n == 0 {
            (self.id + if next { 1 } else { COUNT - 1 }) % COUNT
        } else {
            let row = if self.query.value().is_empty() {
                Some(self.id)
            } else {
                self.filtered.iter().position(|&k| k == self.id)
            };
            self.item(row.map_or(0, |r| (r + if next { 1 } else { n - 1 }) % n))
        };
        self.change(i)
    }
    fn toggle(&mut self) {
        self.playing = !self.playing;
        self.tracks.sequence(
            Prop::Button,
            self.pop,
            Transition::ease(68, ease::quad_out).to(0.88),
            [Transition::spring(5., 0.58).to(1.)],
        );
        self.mark(inset(self.layout().play, -6.))
    }
    fn seek(&mut self, p: Point) {
        let r = self.layout().wave;
        self.position = ((p.x - r.x) / r.w).clamp(0., 1.) as f64 * song(self.id).3 as f64;
        self.mark(r)
    }
    fn set_volume(&mut self, to: f32) {
        self.level = to.clamp(0., 1.);
        self.tracks.start(
            Prop::Volume,
            self.volume,
            Transition::spring(6., 0.84).to(self.level),
        );
        self.mark(inset(self.layout().knob, -6.))
    }
    fn mark_target(&mut self, a: Action) {
        let l = self.layout();
        let r = match a {
            Action::Play => inset(l.play, -5.),
            Action::Prev => l.prev,
            Action::Next => l.next,
            Action::Mode => l.mode,
            Action::Like => l.like,
            Action::Track(k) => {
                let Some(i) = self
                    .list
                    .range(l.queue, self.count(), ROW)
                    .find(|&i| self.item(i) == k)
                else {
                    return;
                };
                let b = self.list.bounds(l.queue, i, ROW);
                let top = b.y.max(l.queue.y);
                let bottom = (b.y + b.h).min(l.queue.y + l.queue.h);
                Rect {
                    y: top,
                    h: bottom - top,
                    ..b
                }
            }
            _ => return,
        };
        self.mark(r)
    }
    fn target(&self, p: Point) -> Option<Action> {
        use Action::*;
        let l = self.layout();
        if l.tabs.contains(p) {
            return Some(if p.x < l.screen.w / 2. {
                Player
            } else {
                Library
            });
        }
        if l.reduce.contains(p) {
            return Some(Reduce);
        }
        if p.y < TOP {
            return None;
        }
        if l.search.contains(p) {
            return Some(
                if !self.query.value().is_empty() && p.x > l.search.x + l.search.w - 28. {
                    Clear
                } else {
                    Search
                },
            );
        }
        if let Some(i) = self.list.hit(l.queue, self.count(), ROW, p) {
            return Some(Track(self.item(i)));
        }
        [
            (l.play, Play),
            (l.next, Next),
            (l.prev, Prev),
            (l.knob, Knob),
            (l.wave, Seek),
            (l.mode, Mode),
            (l.like, Like),
        ]
        .into_iter()
        .find_map(|(r, a)| r.contains(p).then_some(a))
    }
    fn activate(&mut self, a: Action) {
        use Action::*;
        match a {
            Play => {
                self.toggle();
                return;
            }
            Prev => self.skip(false),
            Next => self.skip(true),
            Mode => self.repeat = !self.repeat,
            Like => self.liked[self.id] = !self.liked[self.id],
            Reduce => {
                self.reduced = !self.reduced;
                if self.quiet() {
                    self.sample(Duration::ZERO, true)
                }
            }
            Player | Library => self.set_page(a == Library),
            Track(id) => {
                if id == self.id {
                    self.toggle()
                } else {
                    self.change(id)
                }
                if self.library {
                    self.set_page(false)
                }
            }
            Clear => {
                self.query.set("");
                self.filter();
                self.editing = true
            }
            _ => return,
        }
        self.all()
    }
    fn sample(&mut self, dt: Duration, reduced: bool) {
        let mut tracks = std::mem::take(&mut self.tracks);
        tracks.advance(dt, reduced, |s| {
            let l = self.layout();
            match s.key {
                Prop::Cover => {
                    self.turn = s.value;
                    if s.finished {
                        self.old = None
                    }
                    self.mark(self.planes()[0])
                }
                Prop::Volume => {
                    self.volume = s.value.clamp(0., 1.);
                    self.mark(inset(l.knob, -6.))
                }
                Prop::Page => {
                    self.page = s.value;
                    self.list.clamp(self.layout().queue, self.count(), ROW);
                    self.all()
                }
                Prop::Button => {
                    self.pop = s.value;
                    self.mark(inset(l.play, -6.))
                }
            }
        });
        self.tracks = tracks;
    }
    fn route(&mut self, e: Event<'_>) {
        let l = self.layout();
        if let Event::Resize(v) = e {
            self.size = v;
            self.list.clamp(self.layout().queue, self.count(), ROW);
            self.all();
            return;
        }
        if let Event::Scroll { at, delta, .. } = e
            && l.knob.contains(at)
        {
            self.set_volume(self.level - delta.y * 0.004);
            return;
        }
        let prev = self.list.offset;
        if let Some(changed) = self.list.handle(e, l.queue, self.count(), ROW) {
            if changed {
                if !matches!(self.hover, Some(Action::Track(_)))
                    && self.held.is_none()
                    && self.tracks.is_empty()
                    && matches!(e, Event::Scroll { .. })
                {
                    self.hint = Some(ScrollHint {
                        content: Rect {
                            w: l.queue.w - 12.,
                            ..l.queue
                        },
                        delta: self.list.offset - prev,
                    });
                }
                self.hover = None;
                self.held = None;
                self.mark(l.queue)
            }
            return;
        }
        if let Event::Pointer { at, phase, .. } = e {
            let target = self.target(at);
            match phase {
                Pointer::Down => {
                    self.held = target;
                    self.anchor = (at, self.level);
                    if self.editing && target != Some(Action::Search) {
                        self.query.blur();
                        self.editing = false;
                        self.mark(l.search)
                    }
                    match target {
                        Some(Action::Seek) => self.seek(at),
                        Some(Action::Search) => self.editing = true,
                        _ => {}
                    }
                }
                Pointer::Drag => match self.held {
                    Some(Action::Seek) => self.seek(at),
                    Some(Action::Knob) => self.set_volume(
                        self.anchor.1 + (self.anchor.0.y - at.y + at.x - self.anchor.0.x) / 140.,
                    ),
                    _ => {}
                },
                Pointer::Up => {
                    if let Some(a) = self.held.take().filter(|a| Some(*a) == target) {
                        self.activate(a)
                    }
                }
                Pointer::Move | Pointer::Leave | Pointer::Cancel => {
                    if phase == Pointer::Cancel {
                        self.held = None
                    }
                    let next = if phase == Pointer::Move { target } else { None };
                    if next != self.hover {
                        if let Some(a) = self.hover {
                            self.mark_target(a)
                        }
                        if let Some(a) = next {
                            self.mark_target(a)
                        }
                        self.hover = next;
                    }
                }
            }
        }
        if self.editing {
            if matches!(
                e,
                Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    ..
                }
            ) {
                self.query.set("");
                self.filter();
                self.editing = false;
                self.query.blur();
                return;
            }
            match self.query.handle(e, field(l.search)) {
                Edit::Changed => self.filter(),
                Edit::Redraw => self.mark(l.search),
                Edit::Submit => {
                    self.editing = false;
                    self.query.blur();
                    if self.count() > 0 {
                        self.activate(Action::Track(self.item(0)))
                    }
                    self.all()
                }
                Edit::Pass => {}
            }
        } else if let Event::Key {
            key, pressed: true, ..
        } = e
        {
            match key {
                Key::Space | Key::Enter => self.toggle(),
                Key::Right => self.skip(true),
                Key::Left => self.skip(false),
                Key::Up => self.set_volume(self.level + 0.05),
                Key::Down => self.set_volume(self.level - 0.05),
                Key::Tab => self.set_page(!self.library),
                Key::Escape => self.set_page(false),
                _ => {}
            }
        }
    }
}
fn field(r: Rect) -> Rect {
    Rect {
        x: r.x + 20.,
        w: r.w - 47.,
        ..r
    }
}
impl App for Player {
    #[cfg(feature = "accessibility")]
    fn supports_accessibility(&self) -> bool {
        true
    }
    #[cfg(feature = "accessibility")]
    fn accessibility(&self, v: Viewport) -> Option<accesskit::TreeUpdate> {
        Some(self.tree(v))
    }
    #[cfg(feature = "accessibility")]
    fn perform(&mut self, r: accesskit::ActionRequest) -> Update {
        self.ax_action(r)
    }
    #[cfg(feature = "accessibility")]
    fn accessibility_revision(&self) -> u64 {
        (self.position as u64) << 16 | ((self.page * 100.).round() as u64) << 8 | self.id as u64
    }

    fn text_state(&self) -> Option<TextState<'_>> {
        self.editing.then(|| self.query.text_state())
    }
    fn ime(&mut self, edit: Ime<'_>) -> Update {
        if !self.editing {
            return Update::Idle;
        }
        self.dirty = None;
        self.hint = None;
        if self.query.ime(edit) == Edit::Changed {
            self.filter()
        } else {
            self.mark(self.layout().search)
        }
        Update::Redraw
    }
    fn retained_planes(&self) -> bool {
        true
    }
    fn coarse_clock(&self) -> bool {
        self.quiet() && self.tracks.is_empty()
    }
    fn wants_frame(&self) -> bool {
        (self.playing && self.page < 1. && self.held != Some(Action::Seek))
            || !self.tracks.is_empty()
    }
    fn advance(&mut self, dt: Duration, reduced: bool) -> Update {
        self.dirty = None;
        self.hint = None;
        self.system_reduced = reduced;
        self.sample(dt, self.quiet());
        if self.playing && self.page < 1. && self.held != Some(Action::Seek) {
            let old = self.position;
            self.position += dt.as_secs_f64();
            if self.position >= song(self.id).3 as f64 {
                if self.repeat {
                    self.position = 0.
                } else {
                    self.skip(true)
                }
            }
            if !self.quiet() || old.floor() != self.position.floor() {
                self.mark(self.layout().wave)
            }
        }
        if self.dirty.is_some() {
            Update::Redraw
        } else {
            Update::Idle
        }
    }
    fn event(&mut self, e: Event<'_>) -> Update {
        self.dirty = None;
        self.hint = None;
        self.route(e);
        if self.dirty.is_some() {
            Update::Redraw
        } else {
            Update::Idle
        }
    }
    fn damage(&self) -> Option<Rect> {
        self.dirty
    }
    fn scroll_hint(&self) -> Option<ScrollHint> {
        self.hint
    }
    fn prepare(&mut self, f: &Frame<'_>) {
        self.query
            .prepare(f, field(self.layout().search), self.editing, paint::theme())
    }
    fn draw(&mut self, f: &mut Frame<'_>) {
        self.paint(f)
    }
}
fn main() -> std::io::Result<()> {
    let play = std::env::args().any(|arg| arg == "--play");
    run_windows(
        Window::new("WitchUI 0.9  ·  Radio", 940., 664.).minimum(802., 558.),
        Limits::default(),
        move |id| Player::new(play && id.get() == 1),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> Player {
        let mut p = Player::new(false);
        p.event(Event::Resize(Viewport {
            width: 940.,
            height: 664.,
            scale: 1.,
        }));
        p
    }
    #[test]
    fn responsive_drag_preedit_and_playback() {
        let mut p = setup();
        for width in [802., 940., 1280.] {
            p.event(Event::Resize(Viewport {
                width,
                height: 558.,
                scale: 2.,
            }));
            let l = p.layout();
            let at = point(l.play.x + 28., l.play.y + 28.);
            assert_eq!(p.target(at), Some(Action::Play));
            p.seek(point(l.wave.x + l.wave.w * 0.5, l.wave.y));
            assert_eq!(p.position, 123.);
        }
        p.toggle();
        p.advance(Duration::from_millis(120), false);
        assert!((p.position - 123.12).abs() < 0.00001);
        p.set_volume(2.);
        p.advance(Duration::from_millis(40), false);
        p.set_volume(0.2);
        p.advance(Duration::from_secs(3), false);
        assert_eq!(p.volume, 0.2);
        p.editing = true;
        p.event(Event::Compose("中文"));
        assert_eq!(p.count(), COUNT);
        p.event(Event::Text("quiet"));
        assert_eq!(p.item(0), 1);
        p.event(Event::Text("中文"));
        assert_eq!(p.count(), 0);
    }
    #[test]
    fn interrupt_and_suspend() {
        let mut p = setup();
        p.change(1);
        p.set_page(true);
        p.advance(Duration::from_millis(130), false);
        let partial = p.page;
        assert!(partial > 0. && partial < 1.);
        p.set_page(false);
        assert_eq!(p.page, partial);
        p.advance(Duration::from_millis(25), false);
        assert!(p.page < partial);
        p.advance(Duration::from_millis(1), true);
        assert_eq!(p.page, 0.);
        assert_eq!(p.turn, 1.);
        assert!(p.old.is_none());
        assert!(p.coarse_clock());
        p.set_page(true);
        p.advance(Duration::from_millis(16), true);
        assert_eq!(p.page, 1.);
        assert!(!p.wants_frame());
        p.set_page(false);
        p.advance(Duration::from_secs(2), false);
        p.toggle();
        p.advance(Duration::from_secs(2), false);
        assert!(!p.wants_frame());
        assert!(p.tracks.is_empty());
    }
}
