use super::*;
use witchui::view::{Changes, Element, List, Modal, Model, Paint, Runtime};
type E = Element<Workspace>;
type Tx = Changes<Topic>;
const TABLE: usize = 100_001;
const QUERY: usize = 100_002;
const TITLE: usize = 100_003;

#[derive(Clone, Copy, Eq, PartialEq, Debug)]
enum Topic {
    Nav(usize),
    Heading,
    Rows,
    Item(usize),
    Density,
    Order,
    Progress,
    Project,
    Level,
    Done,
    Valid,
    Search,
    Filter,
}
#[derive(Clone)]
enum Msg {
    Tab(usize),
    Filter(usize),
    Query(String),
    Clear,
    First,
    Sort(usize),
    Compact,
    Toggle(usize),
    Create,
    Edit(usize),
    Name(String),
    Project(usize),
    Level(usize),
    Check,
    Save,
    Cancel,
}
#[derive(Default)]
struct Draft {
    editing: Option<usize>,
    task: Task,
    checked: bool,
}
#[derive(Default)]
struct Workspace {
    data: Tasks,
    tab: usize,
    filter: usize,
    query: String,
    order: Option<(usize, bool)>,
    compact: bool,
    draft: Option<Draft>,
}
fn title(i: usize) -> &'static str {
    if i < 3 { ALL[i] } else { PROJECT[i - 3] }
}
impl Workspace {
    fn new(count: usize) -> Self {
        let mut data = Tasks::new(count);
        data.filter("", 0, 0);
        Self {
            data,
            ..Default::default()
        }
    }
    fn draft(&self) -> &Draft {
        self.draft.as_ref().unwrap()
    }
    fn rebuild(&mut self, c: &mut Tx, reset: bool) {
        let n = self.data.rows.len();
        self.data.filter(&self.query, self.tab, self.filter);
        if let Some((col, reverse)) = self.order {
            let mut rows = std::mem::take(&mut self.data.rows);
            rows.sort_unstable_by(|&a, &b| {
                let x = self.data.task(a);
                let y = self.data.task(b);
                let cmp = match col {
                    0 => x.0.cmp(y.0),
                    1 => x.1.cmp(&y.1),
                    _ => x.2.cmp(&y.2),
                };
                (if reverse { cmp.reverse() } else { cmp }).then(a.cmp(&b))
            });
            self.data.rows = rows;
        }
        if n != self.data.rows.len() {
            c.invalidate(Topic::Heading)
        }
        if reset {
            c.reveal(TABLE, None)
        }
        c.invalidate(Topic::Rows);
    }
    fn counts(&self, c: &mut Tx) {
        c.invalidate(Topic::Nav(1));
        c.invalidate(Topic::Nav(2));
        c.invalidate(Topic::Progress)
    }
    fn tab(&mut self, i: usize, c: &mut Tx) {
        let prev = self.tab;
        if c.set(&mut self.tab, i, Topic::Heading) {
            c.invalidate(Topic::Nav(prev));
            c.invalidate(Topic::Nav(i))
        }
    }
    fn save(&mut self, c: &mut Tx) {
        if self.draft().task.name.trim().is_empty() {
            return;
        }
        let Draft {
            editing,
            mut task,
            checked,
        } = self.draft.take().unwrap();
        task.name = task.name.trim().into();
        let id = editing.unwrap_or(self.data.done.len());
        self.data.custom.insert(id, task);
        if editing.is_none() {
            self.data.done.push(false);
            c.invalidate(Topic::Nav(0))
        }
        self.data.set_done(id, checked);
        self.counts(c);
        self.rebuild(c, false);
        if !self.data.rows.contains(&id) {
            self.tab(0, c);
            c.set(&mut self.query, String::new(), Topic::Search);
            c.set(&mut self.filter, 0, Topic::Filter);
            self.rebuild(c, false)
        }
        c.invalidate(Topic::Item(id));
        c.reveal(TABLE, Some(id));
        c.dialog()
    }
}
impl Model for Workspace {
    type Msg = Msg;
    type Topic = Topic;
    fn update(&mut self, msg: Msg, c: &mut Tx) {
        use Msg::*;
        match msg {
            Tab(i) => {
                if self.tab != i {
                    self.tab(i, c);
                    self.rebuild(c, true)
                }
            }
            Filter(i) => {
                if c.set(&mut self.filter, i, Topic::Filter) {
                    self.rebuild(c, true)
                }
            }
            Query(q) => {
                if c.set(&mut self.query, q, Topic::Search) {
                    self.rebuild(c, true)
                }
            }
            Clear => {
                if c.set(&mut self.query, String::new(), Topic::Search) {
                    self.rebuild(c, true)
                }
                c.focus(QUERY)
            }
            First => {
                if let Some(&id) = self.data.rows.first() {
                    c.reveal(TABLE, Some(id));
                    c.focus(TABLE)
                }
            }
            Sort(i) => {
                self.order = match self.order {
                    Some((k, true)) if k == i => None,
                    Some((k, false)) if k == i => Some((i, true)),
                    _ => Some((i, false)),
                };
                c.invalidate(Topic::Order);
                self.rebuild(c, false)
            }
            Compact => {
                self.compact = !self.compact;
                c.invalidate(Topic::Density);
                c.invalidate(Topic::Rows)
            }
            Toggle(id) => {
                self.data.set_done(id, !self.data.done[id]);
                self.counts(c);
                c.invalidate(Topic::Item(id));
                if matches!(self.tab, 1 | 2) {
                    self.rebuild(c, false)
                }
            }
            Create => {
                self.draft = Some(Draft {
                    task: Task {
                        name: String::new(),
                        project: self.tab.saturating_sub(3),
                        priority: self.filter.checked_sub(1).unwrap_or(1),
                    },
                    checked: self.tab == 2,
                    ..Default::default()
                });
                c.dialog()
            }
            Edit(id) => {
                let (name, project, priority) = self.data.task(id);
                self.draft = Some(Draft {
                    editing: Some(id),
                    task: Task {
                        name: name.into(),
                        project,
                        priority,
                    },
                    checked: self.data.done[id],
                });
                c.dialog()
            }
            Name(name) => {
                let d = self.draft.as_mut().unwrap();
                if d.task.name.trim().is_empty() != name.trim().is_empty() {
                    c.invalidate(Topic::Valid)
                }
                d.task.name = name;
            }
            Project(i) => {
                c.set(
                    &mut self.draft.as_mut().unwrap().task.project,
                    i,
                    Topic::Project,
                );
            }
            Level(i) => {
                c.set(
                    &mut self.draft.as_mut().unwrap().task.priority,
                    i,
                    Topic::Level,
                );
            }
            Check => {
                let d = self.draft.as_mut().unwrap();
                d.checked = !d.checked;
                c.invalidate(Topic::Done)
            }
            Save => self.save(c),
            Cancel => {
                self.draft = None;
                c.dialog()
            }
        }
    }
    fn view(&self) -> E {
        let side = E::flow(
            Flex::column().padding(Insets::xy(12., 0.)),
            [
                E::space().fixed(23.),
                E::canvas(|_, f, p| paint::logo(f, p.bounds.x + 10., p.bounds.y, p.theme))
                    .fixed(32.),
                section("工作区").fixed(36.),
                nav(0),
                gap(5.),
                nav(1),
                gap(5.),
                nav(2),
                section("项目").fixed(58.),
                nav(3),
                gap(5.),
                nav(4),
                gap(5.),
                nav(5),
                gap(5.),
                nav(6),
                E::space(),
                E::flow(
                    Flex::row().padding(Insets::xy(8., 0.)),
                    [E::bind(Topic::Density, |m, _| {
                        let switch = E::switch("紧凑列表", m.compact, Msg::Compact);
                        #[cfg(feature = "motion")]
                        let switch = switch.transition(
                            |m, _| f32::from(m.compact),
                            motion::Transition::spring(4.6, 0.78),
                        );
                        switch
                    })],
                )
                .fixed(40.),
                gap(23.),
            ],
        )
        .background(0xf7f8fb)
        .fixed(202.)
        .below(880., Track::fixed(166.));
        let header = E::row([
            E::canvas(heading).watch(Topic::Heading),
            E::button("＋ 新建任务", Button::Primary, Msg::Create).fixed(116.),
        ])
        .fixed(38.);
        let bar = E::flow(
            Flex::row().gap(12.),
            [
                E::bind(Topic::Search, |m, _| {
                    E::row([
                        E::input(
                            &m.query,
                            "搜索任务、项目或编号",
                            Msg::Query,
                            Some(Msg::First),
                            Some(Msg::Clear),
                        )
                        .key(QUERY),
                        E::button("×", Button::Quiet, Msg::Clear)
                            .enabled(!m.query.is_empty())
                            .fixed(if m.query.is_empty() { 0. } else { 32. }),
                    ])
                }),
                E::bind(Topic::Filter, |m, _| {
                    E::dropdown(&PRIORITY, m.filter, Msg::Filter)
                })
                .fixed(144.),
            ],
        )
        .fixed(36.);
        let table = E::virtual_list(
            List {
                items: |m| &m.data.rows,
                row_height: |m| if m.compact { 39. } else { 57. },
                row: task_row,
                activate: Msg::Edit,
                toggle: Msg::Toggle,
                empty: "没有匹配的任务，请调整筛选条件或新建任务",
            },
            Topic::Rows,
        )
        .describe(|_, _| "任务列表")
        .key(TABLE);
        let main = E::flow(
            Flex::column().padding(Insets {
                left: 26.,
                right: 26.,
                top: 26.,
                bottom: 0.,
            }),
            [
                header,
                gap(20.),
                bar,
                gap(18.),
                E::flow(
                    Flex::row().padding(Insets {
                        right: 12.,
                        ..Insets::default()
                    }),
                    [columns(E::space(), sort(0), sort(1), sort(2), E::space())],
                )
                .fixed(33.),
                rule(),
                table,
                rule(),
                E::row([
                    E::list_status(TABLE, foot),
                    E::canvas(progress).watch(Topic::Progress).fixed(214.),
                ])
                .fixed(43.),
            ],
        );
        E::row([side, main])
    }
    fn dialog(&self) -> Option<Modal<Self>> {
        let draft = self.draft.as_ref()?;
        let edit = draft.editing.is_some();
        let caption = |s| E::label(s, Text::new(13., Theme::default().muted));
        let body = E::flow(
            Flex::column().padding(Insets::xy(26., 24.)),
            [
                E::label(
                    if edit { "编辑任务" } else { "新建任务" },
                    Text::new(21., Theme::default().ink).bold(),
                )
                .fixed(35.),
                caption("任务名称").fixed(34.),
                E::input(
                    &draft.task.name,
                    "输入任务名称",
                    Msg::Name,
                    Some(Msg::Save),
                    None,
                )
                .key(TITLE)
                .fixed(39.),
                caption("所属项目").fixed(39.),
                E::flow(
                    Flex::row().gap(6.),
                    std::array::from_fn::<_, 4, _>(|i| {
                        E::canvas(group)
                            .describe(|_, i| PROJECT[i])
                            .key(i)
                            .watch(Topic::Project)
                            .on_click(Msg::Project(i))
                    }),
                )
                .fixed(34.),
                caption("优先级").fixed(39.),
                E::flow(
                    Flex::row().gap(8.),
                    std::array::from_fn::<_, 3, _>(|i| {
                        E::canvas(level)
                            .describe(|_, i| PRIORITY[i + 1])
                            .key(i)
                            .watch(Topic::Level)
                            .on_click(Msg::Level(i))
                    }),
                )
                .fixed(34.),
                E::row([
                    E::bind(Topic::Done, |m, _| {
                        E::checkbox("标记为已完成", m.draft().checked, Msg::Check)
                    })
                    .fixed(132.),
                    E::space(),
                ]),
                E::flow(
                    Flex::row().gap(10.),
                    [
                        E::space(),
                        E::button("取消", Button::Secondary, Msg::Cancel).fixed(82.),
                        E::bind(Topic::Valid, |m, _| {
                            E::button(
                                if m.draft().editing.is_some() {
                                    "保存修改"
                                } else {
                                    "创建任务"
                                },
                                Button::Primary,
                                Msg::Save,
                            )
                            .enabled(!m.draft().task.name.trim().is_empty())
                        })
                        .fixed(96.),
                    ],
                )
                .fixed(38.),
            ],
        );
        Some(Modal {
            body,
            width: 468.,
            height: 400.,
            dismiss: Msg::Cancel,
        })
    }
}
fn gap(n: f32) -> E {
    E::space().fixed(n)
}
fn rule() -> E {
    gap(1.).background(0xeef0f4)
}
fn section(s: &'static str) -> E {
    E::row([
        gap(12.),
        E::label(s, Text::new(12., Theme::default().muted)),
    ])
}
fn nav(i: usize) -> E {
    let e = E::canvas(navigation);
    #[cfg(feature = "motion")]
    let e = e.transition(
        |m, k| f32::from(m.tab == k),
        motion::Transition::ease(210, motion::ease::cubic_out),
    );
    e.describe(|_, i| title(i))
        .key(i)
        .watch(Topic::Nav(i))
        .on_click(Msg::Tab(i))
        .fixed(37.)
}
fn sort(col: usize) -> E {
    E::canvas(sort_label)
        .describe(|_, i| ["任务名称", "所属项目", "优先级"][i])
        .key(col)
        .watch(Topic::Order)
        .on_click(Msg::Sort(col))
}
fn columns(check: E, name: E, project: E, priority: E, more: E) -> E {
    E::row([
        check.fixed(39.),
        name,
        project.fixed(126.).below(620., Track::fixed(96.)),
        priority.fixed(95.).below(620., Track::fixed(79.)),
        more.fixed(26.),
    ])
}
fn task_row(_: &Workspace, id: usize) -> E {
    let item =
        |paint: fn(&Workspace, &mut Frame<'_>, Paint)| E::canvas(paint).on_click(Msg::Edit(id));
    columns(
        E::bind(Topic::Item(id), |m, k| {
            E::checkbox("", m.data.done[k], Msg::Toggle(k)).describe(|m, id| m.data.task(id).0)
        })
        .key(id),
        item(name)
            .describe(|m, id| m.data.task(id).0)
            .watch(Topic::Item(id)),
        item(project).describe(|m, id| PROJECT[m.data.task(id).1]),
        item(priority).describe(|m, id| PRIORITY[m.data.task(id).2 + 1]),
        item(more).describe(|_, _| "编辑任务"),
    )
}
pub(super) fn run() -> std::io::Result<()> {
    run_windows(
        Window::new("WitchUI Desk 0.9 · 任务工作台", 1000., 704.).minimum(760., 545.),
        Limits::default(),
        |_| {
            let rt = Runtime::new(Workspace::new(10_000));
            #[cfg(feature = "vector")]
            let rt = rt.with_planes();
            rt
        },
    )
}
fn navigation(m: &Workspace, f: &mut Frame<'_>, p: Paint) {
    let (i, r, t) = (p.key, p.bounds, p.theme);
    let on = m.tab == i;
    let bg = if on {
        0xeaeaff
    } else if p.hot {
        0xeef0f5
    } else {
        0xf7f8fb
    };
    let ink = if on { t.accent } else { 0x4c5264 };
    #[cfg(feature = "motion")]
    let (bg, ink) = {
        let value = p.animated.unwrap_or(f32::from(on));
        (
            motion::color(if p.hot && !on { bg } else { 0xf7f8fb }, 0xeaeaff, value),
            motion::color(if on { 0x4c5264 } else { ink }, t.accent, value),
        )
    };
    f.fill(r, bg, 8.);
    paint::nav_icon(f, r.x + 19., r.y + 18., i, ink, bg);
    f.label(
        point(r.x + 38., r.y + 8.),
        88.,
        title(i),
        Text {
            size: 14.,
            color: ink,
            bold: on,
        },
    );
    if i < 3 && r.w > 150. {
        let count = [
            m.data.done.len(),
            m.data.done.len() - m.data.finished,
            m.data.finished,
        ][i]
            .to_string();
        let s = Text::new(12., if on { ink } else { 0x8b91a1 });
        let w = f.text_width(&count, s);
        f.label(point(r.x + r.w - w - 12., r.y + 9.), w + 3., &count, s)
    }
}
fn heading(m: &Workspace, f: &mut Frame<'_>, p: Paint) {
    let r = p.bounds;
    f.label(
        point(r.x, r.y + 1.),
        r.w,
        title(m.tab),
        Text::new(25., p.theme.ink).bold(),
    );
    let count = m.data.rows.len().to_string();
    let pill = Rect::new(
        r.x + 114.,
        r.y + 7.,
        (count.len() as f32 * 8. + 18.).max(31.),
        24.,
    );
    f.fill(pill, 0xf0f1f6, 12.);
    centered(f, pill, &count, Text::new(13., 0x636979).bold())
}
fn sort_label(m: &Workspace, f: &mut Frame<'_>, p: Paint) {
    let active = m.order.filter(|(k, _)| *k == p.key);
    let color = if active.is_some() || p.hot {
        p.theme.accent
    } else {
        p.theme.muted
    };
    let r = p.bounds;
    let text = ["任务名称", "所属项目", "优先级"][p.key];
    paint::words(f, r, text, 13., color);
    let x = r.x + if p.key == 2 { 46. } else { 59. };
    let y = r.y + r.h * 0.5;
    for down in [true, false] {
        if active.is_some_and(|(_, reverse)| reverse != down) {
            continue;
        }
        let dy = if down { 1. } else { -1. };
        for dx in [-3., 3.] {
            f.line(point(x + dx, y + dy), point(x, y + 4. * dy), 1.3, color)
        }
    }
}
fn name(m: &Workspace, f: &mut Frame<'_>, p: Paint) {
    let id = p.item.unwrap();
    let r = p.bounds;
    let title = m.data.task(id).0;
    let done = m.data.done[id];
    let s = Text::new(14., if done { 0x9298a6 } else { p.theme.ink });
    let y = r.y + r.h / 2. - if m.compact { 10. } else { 20. };
    let b = Rect::new(r.x, y, r.w - 13., 20.);
    label(f, b, title, s);
    if done {
        f.fill(
            Rect::new(r.x, y + 11., f.text_width(title, s).min(b.w), 1.),
            0xa1a7b3,
            0.,
        )
    }
    if !m.compact {
        f.label(
            point(r.x, y + 22.),
            117.,
            &format!("WU-{:05}", id + 1),
            Text::new(11., 0x9399a8),
        )
    }
}
fn project(m: &Workspace, f: &mut Frame<'_>, p: Paint) {
    let i = m.data.task(p.item.unwrap()).1;
    let x = p.bounds.x;
    let y = p.bounds.y + p.bounds.h * 0.5;
    f.fill(Rect::new(x, y - 11.5, 77., 23.), TINT[i], 6.);
    paint::dot(f, x + 10., y, 6., COLORS[i]);
    paint::words(
        f,
        Rect::new(x + 18., y - 11., 57., 22.),
        PROJECT[i],
        12.,
        COLORS[i],
    )
}
fn priority(m: &Workspace, f: &mut Frame<'_>, p: Paint) {
    paint::priority(
        f,
        p.bounds.x,
        p.bounds.y + p.bounds.h * 0.5,
        m.data.task(p.item.unwrap()).2,
    )
}
fn more(_: &Workspace, f: &mut Frame<'_>, p: Paint) {
    let x = p.bounds.x + 8.;
    let y = p.bounds.y + p.bounds.h * 0.5;
    for d in [-4., 4.] {
        f.line(point(x, y + d), point(x + 4., y), 1.5, 0xabb0bd)
    }
}
fn foot(m: &Workspace, f: &mut Frame<'_>, p: Paint) {
    let (start, end) = p.visible.unwrap_or_default();
    let info = if end == 0 {
        "0 项".into()
    } else {
        format!(
            "{} – {}  /  {} 项    ·    点击表头排序",
            start + 1,
            end,
            m.data.rows.len()
        )
    };
    paint::words(f, p.bounds, &info, 12., p.theme.muted)
}
fn progress(m: &Workspace, f: &mut Frame<'_>, p: Paint) {
    let rate = m.data.finished as f32 / m.data.done.len().max(1) as f32;
    let r = p.bounds;
    for (w, c) in [(100., p.theme.tint), (rate * 100., p.theme.accent)] {
        f.fill(Rect::new(r.x, r.y + 19., w, 5.), c, 2.5)
    }
    paint::words(
        f,
        Rect::new(r.x + 113., r.y, 101., r.h),
        &format!("总进度  {:.0}%", rate * 100.),
        12.,
        p.theme.muted,
    )
}
fn group(m: &Workspace, f: &mut Frame<'_>, p: Paint) {
    let i = p.key;
    let t = p.theme;
    let active = m.draft().task.project == i;
    panel(
        f,
        p.bounds,
        7.,
        if active { COLORS[i] } else { t.border },
        if active || p.hot { TINT[i] } else { t.surface },
    );
    centered(
        f,
        p.bounds,
        PROJECT[i],
        Text::new(13., if active { COLORS[i] } else { t.muted }),
    )
}
fn level(m: &Workspace, f: &mut Frame<'_>, p: Paint) {
    let i = p.key;
    let t = p.theme;
    let active = m.draft().task.priority == i;
    let r = p.bounds;
    panel(
        f,
        r,
        7.,
        if active { t.accent } else { t.border },
        if active || p.hot { t.tint } else { t.surface },
    );
    paint::priority(f, r.x + r.w * 0.5 - 18., r.y + 17., i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use witchui::view::NodeId;
    type Desk = Runtime<Workspace>;
    const V: Viewport = Viewport {
        width: 1000.,
        height: 704.,
        scale: 1.,
    };
    fn desk(n: usize) -> Desk {
        let mut d = Desk::new(Workspace::new(n));
        d.event(Event::Resize(V));
        d
    }
    fn table(d: &Desk) -> NodeId {
        let main = d.children(d.root())[1];
        *d.children(main)
            .iter()
            .find(|&&id| d.key(id) == Some(TABLE))
            .unwrap()
    }
    fn press(d: &mut Desk, key: Key) {
        d.event(Event::Key {
            key,
            pressed: true,
            modifiers: Modifiers::default(),
        });
    }
    fn tap(d: &mut Desk, x: f32, y: f32) {
        for phase in [Pointer::Down, Pointer::Up] {
            d.event(Event::Pointer {
                at: point(x, y),
                phase,
                modifiers: Modifiers::default(),
            });
        }
    }
    fn paint_regions(d: &mut Desk) {
        use witchui_core::raw::{Draw, Surface};
        unsafe extern "C" fn sink(_: *mut std::ffi::c_void, _: &mut Draw) {}
        // No-op test painter neither dereferences ctx nor retains borrowed strings.
        let surface = unsafe { Surface::new(std::ptr::null_mut(), sink, 0., 0.) };
        let mut caret = Rect::default();
        let regions = d.damage_regions().to_vec();
        assert!(!regions.is_empty());
        d.prepare(&Frame::new(&surface, V, &mut caret));
        for r in regions {
            d.draw(&mut Frame::new(&surface, V, &mut caret).with_dirty(r))
        }
    }
    #[test]
    fn precision_and_identity() {
        let mut d = desk(10_000);
        let list = table(&d);
        let first = d.children(list)[0];
        tap(&mut d, 247., 201.);
        assert!(d.model().data.done[0]);
        assert_eq!(d.selected(list), Some(0));
        assert!(d.damage_regions().len() > 1);
        paint_regions(&mut d);
        let s = d.stats();
        println!("toggle {s:?}");
        assert_eq!(
            (s.rebuilt, s.created, s.removed, s.laid_out, s.rows_painted),
            (1, 0, 0, 0, 1)
        );
        tap(&mut d, 873., 155.);
        assert_eq!(d.model().order, Some((2, false)));
        assert_eq!(d.children(list)[0], first);
        assert_eq!(d.selected(list), Some(0));
        println!("sort {:?}", d.stats());
        tap(&mut d, 873., 155.);
        assert!(d.bounds(first).is_none());
        assert_eq!(d.selected(list), Some(0));
        tap(&mut d, 873., 155.);
        assert_ne!(d.children(list)[0], first);
        assert_eq!(d.key(d.children(list)[0]), Some(0));
        assert_eq!(d.dispatch(Msg::Tab(0)), Update::Idle);
        assert_eq!(d.batch([Msg::Toggle(2), Msg::Toggle(2)]), Update::Redraw);
        assert_eq!(d.stats().rebuilt, 1);
    }
    #[test]
    fn composition_draft_and_filter() {
        let mut d = desk(10_000);
        tap(&mut d, 894., 43.);
        let focus = d.focus().unwrap();
        assert_eq!(d.key(focus), Some(TITLE));
        press(&mut d, Key::Enter);
        d.event(Event::Compose("ceshi"));
        assert_eq!(d.model().draft().task.name, "");
        d.event(Event::Text("测试"));
        assert_eq!(d.focus(), Some(focus));
        d.event(Event::Text("中文👩‍💻"));
        paint_regions(&mut d);
        let s = d.stats();
        println!("input {s:?}");
        assert_eq!((s.laid_out, s.rebuilt, s.rows_painted), (0, 0, 0));
        press(&mut d, Key::Backspace);
        assert_eq!(d.model().draft().task.name, "测试中文");
        press(&mut d, Key::Enter);
        assert_eq!(d.model().data.task(10000).0, "测试中文");
        tap(&mut d, 401., 103.);
        d.event(Event::Text("测试中文"));
        assert_eq!(d.model().data.rows, [10000]);
        press(&mut d, Key::Enter);
        assert_eq!(d.focus(), Some(table(&d)));
        press(&mut d, Key::Enter);
        d.event(Event::Text("取消这次修改"));
        press(&mut d, Key::Escape);
        assert_eq!(d.model().data.task(10000).0, "测试中文");
        assert_eq!(d.focus(), Some(table(&d)));
        tap(&mut d, 443., 198.);
        d.event(Event::Text("新的标题"));
        press(&mut d, Key::Enter);
        assert_eq!(d.model().data.task(10000).0, "新的标题");
        assert_eq!(d.model().query, "");
        assert_eq!(d.selected(table(&d)), Some(10000));
    }
    #[test]
    fn modal_lifetime_tab_and_keyboard() {
        let mut d = desk(10000);
        let start = d.stats().mounted;
        tap(&mut d, 378., 105.);
        let old = d.focus();
        for _ in 0..100 {
            d.dispatch(Msg::Create);
            let field = d.focus().unwrap();
            for _ in 0..10 {
                press(&mut d, Key::Tab);
                assert_ne!(d.focus(), old)
            }
            assert_eq!(d.focus(), Some(field));
            press(&mut d, Key::Escape);
            assert_eq!(d.focus(), old);
            assert_eq!(d.stats().mounted, start);
            assert!(d.bounds(field).is_none())
        }
        println!("cancel {:?}", d.stats());
        tap(&mut d, 900., 105.);
        press(&mut d, Key::Down);
        press(&mut d, Key::Enter);
        assert_eq!(d.model().filter, 1);
        assert!(
            d.model()
                .data
                .rows
                .iter()
                .all(|&i| d.model().data.task(i).2 == 0)
        );
        tap(&mut d, 65., 154.);
        let n = d.model().data.rows.len();
        tap(&mut d, 249., 202.);
        assert_eq!(d.model().data.rows.len(), n - 1);
        assert_eq!(d.selected(table(&d)), None);
        press(&mut d, Key::End);
        assert_eq!(d.selected(table(&d)).as_ref(), d.model().data.rows.last());
    }
    #[test]
    fn bounded_rows_both_sizes() {
        let mut counts = vec![];
        for size in [10_000, 100_000] {
            let mut d = desk(size);
            let first = d.stats();
            let mut peak = 0;
            for _ in 0..100 {
                for dy in [208., -208.] {
                    d.event(Event::Scroll {
                        at: point(501., 333.),
                        delta: point(0., dy),
                        modifiers: Modifiers::default(),
                    });
                    assert_eq!(d.scroll_hint().unwrap().delta, dy);
                    peak = peak.max(d.stats().rows);
                    assert!(d.stats().rows <= 10);
                }
                assert_eq!(d.stats().mounted, first.mounted);
            }
            tap(&mut d, 92., 658.);
            assert!(d.model().compact);
            assert!(d.stats().rows <= 14);
            counts.push((first.mounted, first.rows, peak, d.stats().mounted));
            println!(
                "dataset {size}, (nodes, rows, scroll peak rows, compact nodes) {:?}",
                counts.last().unwrap()
            );
        }
        assert_eq!(counts[0], counts[1]);
    }
}
