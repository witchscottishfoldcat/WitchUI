#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use std::collections::BTreeMap;
use witchui::{
    layout::{Align, Flex, Grid, Insets, Track},
    widgets::*,
    *,
};
mod paint;

const ALL: [&str; 3] = ["全部任务", "待完成", "已完成"];
const PROJECT: [&str; 4] = ["产品设计", "工程研发", "内容运营", "个人计划"];
const COLORS: [u32; 4] = [0x7861d8, 0x3779ca, 0x13836e, 0xb96c28];
const TINT: [u32; 4] = [0xf2effe, 0xeaf3fe, 0xe5f7f0, 0xfff3e2];
const PRIORITY: [&str; 4] = ["所有优先级", "高优先级", "中优先级", "低优先级"];
const TITLES: [&str; 24] = [
    "整理新版设计规范与组件清单",
    "完成桌面端快捷键配置",
    "撰写本周产品更新日志",
    "规划周末阅读清单",
    "优化首次使用引导流程",
    "检查跨平台字体渲染",
    "准备社区分享素材",
    "安排下周学习计划",
    "更新工作台交互原型",
    "分析长文档滚动性能",
    "整理用户访谈反馈",
    "归档本月会议笔记",
    "复核浅色主题的对比度",
    "修复窗口缩放时的布局偏移",
    "制定下月内容日历",
    "整理常用工具与收藏",
    "设计移动端导航图标",
    "补充输入法回归用例",
    "准备产品演示稿",
    "安排周五小组复盘",
    "梳理空状态插画需求",
    "优化离线缓存策略",
    "校对帮助中心文档",
    "制定本季度目标",
];
const SEARCH: u32 = 1;
const ADD: u32 = 2;
const FILTER: u32 = 3;
const COMPACT: u32 = 4;
const CLEAR: u32 = 5;
const NAV: u32 = 10;
const NAME: u32 = 30;
const SAVE: u32 = 31;
const CANCEL: u32 = 32;
const DONE: u32 = 33;
const GROUP: u32 = 40;
const LEVEL: u32 = 50;
const ROWS: u32 = 60;

#[derive(Default)]
struct Task {
    name: String,
    project: usize,
    priority: usize,
}
#[derive(Default)]
struct Tasks {
    initial: usize,
    done: Vec<bool>,
    finished: usize,
    custom: BTreeMap<usize, Task>,
    rows: Vec<usize>,
}
impl Tasks {
    fn new(count: usize) -> Self {
        let done: Vec<_> = (0..count).map(|i| matches!(i % 11, 2 | 6 | 10)).collect();
        let finished = done.iter().filter(|v| **v).count();
        Self {
            initial: count,
            done,
            finished,
            rows: Vec::with_capacity(count),
            ..Default::default()
        }
    }
    fn task(&self, id: usize) -> (&str, usize, usize) {
        self.custom.get(&id).map_or(
            (
                TITLES[id % TITLES.len()],
                id % 4,
                [0, 1, 2, 1, 2, 0, 1][id % 7],
            ),
            |t| (&t.name, t.project, t.priority),
        )
    }
    fn filter(&mut self, query: &str, tab: usize, priority: usize) {
        let q = query.trim().to_lowercase();
        let number = q.trim_start_matches('#').parse::<usize>().ok();
        self.rows.clear();
        for id in (self.initial..self.done.len()).rev().chain(0..self.initial) {
            let (title, project, level) = self.task(id);
            if (tab == 1 && self.done[id])
                || (tab == 2 && !self.done[id])
                || (tab >= 3 && project != tab - 3)
                || (priority > 0 && level + 1 != priority)
            {
                continue;
            }
            if !q.is_empty()
                && number != Some(id + 1)
                && !title.contains(&q)
                && !PROJECT[project].contains(&q)
                && !(self.custom.contains_key(&id) && title.to_lowercase().contains(&q))
            {
                continue;
            }
            self.rows.push(id);
        }
    }
    fn set_done(&mut self, id: usize, on: bool) {
        if on != self.done[id] {
            self.done[id] = on;
            if on {
                self.finished += 1
            } else {
                self.finished -= 1
            }
        }
    }
}

struct Layout {
    screen: Rect,
    side: Rect,
    title: Rect,
    search: Rect,
    filter: Rect,
    add: Rect,
    toggle: Rect,
    head: Rect,
    list: Rect,
    footer: Rect,
    nav: [Rect; 7],
    clear: Rect,
}
impl Layout {
    fn new(v: Viewport) -> Self {
        let screen = Rect::new(0., 0., v.width, v.height);
        let [side, area] = Flex::row().split(
            screen,
            [
                Track::fixed(if v.width < 880. { 166. } else { 202. }),
                Track::flex(1.),
            ],
        );
        let [header, _, bar, _, head, list, footer] = Flex::column()
            .padding(Insets {
                top: 26.,
                left: 26.,
                right: 26.,
                ..Default::default()
            })
            .split(
                area,
                [
                    Track::fixed(38.),
                    Track::fixed(20.),
                    Track::fixed(36.),
                    Track::fixed(18.),
                    Track::fixed(34.),
                    Track::flex(1.),
                    Track::fixed(44.),
                ],
            );
        let [title, add] = Flex::row()
            .gap(12.)
            .split(header, [Track::flex(1.), Track::fixed(116.)]);
        let [search, filter] = Flex::row()
            .gap(12.)
            .split(bar, [Track::flex(1.), Track::fixed(144.)]);
        let nav = std::array::from_fn(|i| {
            Rect::new(
                12.,
                91. + i as f32 * 42. + if i >= 3 { 53. } else { 0. },
                side.w - 24.,
                37.,
            )
        });
        let toggle = Rect::new(20., v.height - 63., side.w - 40., 40.);
        let clear = Rect::new(search.x + search.w - 33., search.y + 3., 30., 30.);
        Self {
            screen,
            side,
            title,
            search,
            filter,
            add,
            toggle,
            head,
            list,
            footer,
            nav,
            clear,
        }
    }
    fn columns(&self, r: Rect) -> [Rect; 5] {
        Flex::row().align(Align::Center).split(
            r,
            [
                Track::fixed(39.),
                Track::flex(1.),
                Track::fixed(if r.w < 620. { 96. } else { 126. }),
                Track::fixed(if r.w < 620. { 79. } else { 95. }),
                Track::fixed(26.),
            ],
        )
    }
    fn targets(&self, clear: bool) -> [Target; 13] {
        std::array::from_fn(|i| match i {
            0 => Target::new(SEARCH, self.search),
            1 => Target::new(CLEAR, self.clear).enabled(clear),
            2 => Target::new(FILTER, self.filter),
            3 => Target::new(ADD, self.add),
            4 => Target::new(ROWS, self.list),
            5 => Target::new(COMPACT, self.toggle),
            _ => Target::new(NAV + (i - 6) as u32, self.nav[i - 6]),
        })
    }
}
struct Form {
    bounds: Rect,
    input: Rect,
    groups: [Rect; 4],
    priority: [Rect; 3],
    done: Rect,
    save: Rect,
    cancel: Rect,
}
impl Form {
    fn new(screen: Rect) -> Self {
        let bounds = Dialog::bounds(screen, 468., 400.);
        let [_, input, _, groups, _, priority, done, actions] =
            Flex::column().padding(Insets::xy(26., 24.)).split(
                bounds,
                [
                    Track::fixed(69.),
                    Track::fixed(39.),
                    Track::fixed(39.),
                    Track::fixed(34.),
                    Track::fixed(39.),
                    Track::fixed(34.),
                    Track::flex(1.),
                    Track::fixed(38.),
                ],
            );
        let grid = Grid::new(groups, 4, 34., 6.);
        let groups = std::array::from_fn(|i| grid.cell(i));
        let priority = Flex::row().gap(8.).split(priority, [Track::flex(1.); 3]);
        let [_, cancel, save] = Flex::row().gap(10.).split(
            actions,
            [Track::flex(1.), Track::fixed(82.), Track::fixed(96.)],
        );
        Self {
            bounds,
            input,
            groups,
            priority,
            done: Rect::new(done.x, done.y, 130., done.h),
            save,
            cancel,
        }
    }
    fn targets(&self, valid: bool) -> [Target; 11] {
        std::array::from_fn(|i| match i {
            0 => Target::new(NAME, self.input),
            1..=4 => Target::new(GROUP + (i - 1) as u32, self.groups[i - 1]),
            5..=7 => Target::new(LEVEL + (i - 5) as u32, self.priority[i - 5]),
            8 => Target::new(DONE, self.done),
            9 => Target::new(CANCEL, self.cancel),
            _ => Target::new(SAVE, self.save).enabled(valid),
        })
    }
}
#[derive(Default)]
struct Desk {
    dirty: Option<Rect>,
    motion: Option<ScrollHint>,
    size: Viewport,
    controls: Controls,
    search: Input,
    filter: Dropdown,
    dialog: Dialog,
    name: Input,
    project: usize,
    level: usize,
    checked: bool,
    editing: Option<usize>,
    compact: bool,
    tab: usize,
    data: Tasks,
    list: VirtualList,
    selected: Option<usize>,
    hover: Option<usize>,
    down: Option<(usize, bool)>,
}
impl Desk {
    fn new() -> Self {
        let mut app = Self {
            data: Tasks::new(10000),
            ..Default::default()
        };
        app.rebuild();
        app
    }
    fn row(&self) -> f32 {
        if self.compact { 39. } else { 57. }
    }
    fn rebuild(&mut self) {
        self.data
            .filter(self.search.value(), self.tab, self.filter.selected);
        self.selected = None;
        self.hover = None;
        self.down = None;
        self.list.clamp(
            Layout::new(self.size).list,
            self.data.rows.len(),
            self.row(),
        );
    }
    fn reset(&mut self) {
        self.list.offset = 0.;
        self.rebuild()
    }
    fn toggle(&mut self, i: usize) {
        if let Some(&id) = self.data.rows.get(i) {
            self.data.set_done(id, !self.data.done[id]);
            if self.tab == 1 || self.tab == 2 {
                self.rebuild()
            }
        }
    }
    fn open(&mut self, id: Option<usize>) {
        self.editing = id;
        if let Some(i) = id {
            let (t, p, l) = self.data.task(i);
            let t = t.to_owned();
            self.name.set(&t);
            self.name.select_all();
            self.project = p;
            self.level = l;
            self.checked = self.data.done[i];
        } else {
            self.name.set("");
            self.project = self.tab.saturating_sub(3);
            self.level = self.filter.selected.checked_sub(1).unwrap_or(1);
            self.checked = self.tab == 2;
        }
        self.search.blur();
        self.hover = None;
        self.down = None;
        self.dialog.show(&mut self.controls, NAME);
    }
    fn save(&mut self) {
        let t = self.name.value().trim();
        if t.is_empty() {
            return;
        }
        let id = self.editing.unwrap_or(self.data.done.len());
        self.data.custom.insert(
            id,
            Task {
                name: t.into(),
                project: self.project,
                priority: self.level,
            },
        );
        if id == self.data.done.len() {
            self.data.done.push(false)
        }
        self.data.set_done(id, self.checked);
        self.dialog.close(&mut self.controls);
        self.rebuild();
        if !self.data.rows.contains(&id) {
            self.tab = 0;
            self.search.set("");
            self.filter.selected = 0;
            self.reset()
        }
        self.selected = self.data.rows.iter().position(|&v| v == id);
        if let Some(i) = self.selected {
            self.list.reveal(Layout::new(self.size).list, i, self.row());
        }
    }
    fn modal(&mut self, e: Event<'_>, area: Rect) -> Update {
        let m = Form::new(area);
        if Dialog::dismiss(e, m.bounds) {
            self.dialog.close(&mut self.controls);
            return Update::Redraw;
        }
        let response = self
            .controls
            .handle(e, &m.targets(!self.name.value().trim().is_empty()));
        if self.controls.focus == Some(NAME) {
            let empty = self.name.value().trim().is_empty();
            match self.name.handle(e, m.input) {
                Edit::Submit => {
                    self.save();
                    return Update::Redraw;
                }
                Edit::Pass => {}
                _ => {
                    if empty == self.name.value().trim().is_empty() && !response.redraw {
                        self.dirty = Some(inset(m.input, -1.));
                    }
                    return Update::Redraw;
                }
            }
        } else {
            self.name.blur()
        }
        match response.clicked {
            Some(SAVE) => self.save(),
            Some(CANCEL) => self.dialog.close(&mut self.controls),
            Some(DONE) => self.checked = !self.checked,
            Some(k @ 40..=43) => self.project = (k - GROUP) as usize,
            Some(k @ 50..=52) => self.level = (k - LEVEL) as usize,
            _ => {}
        }
        if response.redraw {
            Update::Redraw
        } else {
            Update::Idle
        }
    }
    fn navigate(&mut self, key: Key, l: &Layout) -> bool {
        if self.data.rows.is_empty() {
            return false;
        }
        let first = self
            .list
            .range(l.list, self.data.rows.len(), self.row())
            .start;
        let i = self.selected.unwrap_or(first);
        let step = (l.list.h / self.row()) as usize;
        let next = match key {
            Key::Home => 0,
            Key::End => self.data.rows.len() - 1,
            Key::PageUp => i.saturating_sub(step),
            Key::PageDown => i + step,
            Key::Up => i.saturating_sub(1),
            Key::Down => i + 1,
            Key::Space => {
                self.toggle(i);
                return true;
            }
            Key::Enter => {
                self.open(Some(self.data.rows[i]));
                return true;
            }
            _ => return false,
        }
        .min(self.data.rows.len() - 1);
        self.controls.focus = Some(ROWS);
        self.selected = Some(next);
        self.list.reveal(l.list, next, self.row());
        true
    }
}
impl App for Desk {
    fn prepare(&mut self, f: &Frame<'_>) {
        self.size = f.viewport();
        let l = Layout::new(self.size);
        let t = Theme::default();
        let r = l.search;
        self.search.prepare(
            f,
            Rect::new(r.x + 24., r.y + 1., r.w - 55., r.h - 2.),
            self.controls.focus == Some(SEARCH),
            t,
        );
        if self.dialog.open {
            self.name.prepare(
                f,
                Form::new(l.screen).input,
                self.controls.focus == Some(NAME),
                t,
            );
        }
    }
    fn scroll_hint(&self) -> Option<ScrollHint> {
        self.motion
    }
    fn damage(&self) -> Option<Rect> {
        self.dirty
    }
    fn event(&mut self, e: Event<'_>) -> Update {
        self.dirty = None;
        self.motion = None;
        if let Event::Resize(v) = e {
            self.size = v;
            self.list
                .clamp(Layout::new(v).list, self.data.rows.len(), self.row());
            return Update::Redraw;
        }
        let l = Layout::new(self.size);
        if self.dialog.open {
            return self.modal(e, l.screen);
        }
        if self.filter.open {
            let prev = self.filter.highlighted();
            let event = self.filter.handle(e, l.filter, PRIORITY.len());
            if matches!(event, MenuEvent::Changed(_)) {
                self.reset();
            }
            return if prev != self.filter.highlighted() || !self.filter.open {
                Update::Redraw
            } else {
                Update::Idle
            };
        }
        let previous = self.list.offset;
        if let Some(changed) = self
            .list
            .handle(e, l.list, self.data.rows.len(), self.row())
        {
            if changed && self.hover.is_none() && matches!(e, Event::Scroll { .. }) {
                self.motion = Some(ScrollHint {
                    content: Rect {
                        w: l.list.w - 12.,
                        ..l.list
                    },
                    delta: self.list.offset - previous,
                });
            }
            self.hover = None;
            self.down = None;
            return if changed {
                self.dirty = Some(Rect::new(
                    l.list.x,
                    l.list.y,
                    l.list.w,
                    l.list.h + l.footer.h,
                ));
                Update::Redraw
            } else {
                Update::Idle
            };
        }
        let response = self
            .controls
            .handle(e, &l.targets(!self.search.value().is_empty()));
        if self.controls.focus == Some(SEARCH) {
            let field = Rect::new(l.search.x + 24., l.search.y, l.search.w - 55., l.search.h);
            if matches!(
                e,
                Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    ..
                }
            ) {
                self.search.set("");
                self.controls.focus = None;
                self.reset();
                return Update::Redraw;
            }
            match self.search.handle(e, field) {
                Edit::Changed => {
                    self.reset();
                    return Update::Redraw;
                }
                Edit::Redraw => return Update::Redraw,
                Edit::Submit => {
                    if !self.data.rows.is_empty() {
                        self.selected = Some(0);
                        self.controls.focus = Some(ROWS);
                        self.list.offset = 0.;
                    }
                    return Update::Redraw;
                }
                Edit::Pass => {}
            }
        } else {
            self.search.blur();
        }
        let mut changed = response.redraw;
        if let Event::Pointer { phase, at, .. } = e {
            let hit = self.list.hit(l.list, self.data.rows.len(), self.row(), at);
            let hover = if matches!(phase, Pointer::Leave | Pointer::Cancel) {
                None
            } else {
                hit
            };
            changed |= hover != self.hover;
            self.hover = hover;
            let target = hit.map(|i| (i, at.x < l.list.x + 39.));
            match phase {
                Pointer::Down => self.down = target,
                Pointer::Up => {
                    if let Some((i, check)) = self.down.take().filter(|v| Some(*v) == target) {
                        self.selected = Some(i);
                        if check {
                            self.toggle(i)
                        } else {
                            self.open(Some(self.data.rows[i]))
                        }
                        return Update::Redraw;
                    }
                }
                Pointer::Cancel => self.down = None,
                _ => {}
            }
        }
        if let Event::Key {
            key, pressed: true, ..
        } = e
            && matches!(self.controls.focus, None | Some(ROWS))
            && self.navigate(key, &l)
        {
            return Update::Redraw;
        }
        match response.clicked {
            Some(ADD) => self.open(None),
            Some(FILTER) => self.filter.show(),
            Some(COMPACT) => {
                let pos = self.list.offset / self.row();
                self.compact = !self.compact;
                self.list.offset = pos * self.row();
                self.list.clamp(l.list, self.data.rows.len(), self.row());
            }
            Some(CLEAR) => {
                self.controls.focus(SEARCH);
                self.search.set("");
                self.reset()
            }
            Some(k @ 10..=16) => {
                self.tab = (k - NAV) as usize;
                self.reset()
            }
            _ => {}
        }
        if changed {
            Update::Redraw
        } else {
            Update::Idle
        }
    }
    fn draw(&mut self, f: &mut Frame<'_>) {
        self.paint(f)
    }
}
#[cfg(feature = "view")]
mod declarative;
fn main() -> std::io::Result<()> {
    #[cfg(feature = "view")]
    if !std::env::args().any(|s| s == "--classic") {
        return declarative::run();
    }

    run_windows(
        Window::new("WitchUI · 任务工作台", 1000., 704.).minimum(760., 545.),
        Limits::default(),
        |_| Desk::new(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn desk() -> Desk {
        let mut d = Desk::new();
        d.event(Event::Resize(Viewport {
            width: 1000.,
            height: 704.,
            scale: 1.,
        }));
        d
    }
    fn press(d: &mut Desk, key: Key) {
        d.event(Event::Key {
            key,
            pressed: true,
            modifiers: Modifiers::default(),
        });
    }
    fn click(d: &mut Desk, x: f32, y: f32) {
        for phase in [Pointer::Down, Pointer::Up] {
            d.event(Event::Pointer {
                phase,
                at: point(x, y),
                modifiers: Modifiers::default(),
            });
        }
    }
    #[test]
    fn hints_only_for_unchanged_scroll_content() {
        let mut d = desk();
        let at = point(355., 290.);
        let e = Event::Scroll {
            at,
            delta: point(0., 64.),
            modifiers: Modifiers::default(),
        };
        assert_eq!(d.event(e), Update::Redraw);
        let hint = d.scroll_hint().unwrap();
        assert_eq!(hint.delta, 64.);
        assert_eq!(hint.content.w + 12., d.damage().unwrap().w);
        d.event(Event::Pointer {
            phase: Pointer::Move,
            at,
            modifiers: Modifiers::default(),
        });
        assert_eq!(d.scroll_hint(), None);
        d.event(e);
        assert_eq!(d.scroll_hint(), None);
        d.event(Event::Resize(Viewport {
            width: 850.,
            height: 570.,
            scale: 2.,
        }));
        assert_eq!(d.scroll_hint(), None);
    }
    #[test]
    fn edit_in_modal_and_search() {
        let mut d = desk();
        click(&mut d, 908., 43.);
        assert!(d.dialog.open);
        press(&mut d, Key::Enter);
        assert!(d.dialog.open);
        d.event(Event::Text("第一项"));
        d.event(Event::Text("任务"));
        assert!(d.damage().is_some());
        press(&mut d, Key::Enter);
        assert_eq!(d.data.rows.len(), 10001);
        assert_eq!(d.data.task(d.data.rows[0]).0, "第一项任务");
        click(&mut d, 420., 101.);
        d.event(Event::Text("第一项"));
        assert_eq!(d.data.rows, [10000]);
        click(&mut d, 333., 198.);
        d.event(Event::Text("取消修改"));
        press(&mut d, Key::Escape);
        assert_eq!(d.data.task(10000).0, "第一项任务");
        click(&mut d, 333., 198.);
        d.event(Event::Text("新的标题"));
        press(&mut d, Key::Enter);
        assert_eq!(d.data.task(10000).0, "新的标题");
        assert_eq!(d.data.rows[d.selected.unwrap()], 10000);
    }
    #[test]
    fn priority_filter_and_checkbox() {
        let mut d = desk();
        click(&mut d, 896., 104.);
        press(&mut d, Key::Down);
        press(&mut d, Key::Enter);
        assert_eq!(d.filter.selected, 1);
        assert!(d.data.rows.iter().all(|i| d.data.task(*i).2 == 0));
        click(&mut d, 73., 150.);
        assert_eq!(d.tab, 1);
        let count = d.data.rows.len();
        let old = d.data.rows[0];
        click(&mut d, 246., 199.);
        assert!(d.data.done[old]);
        assert_eq!(d.data.rows.len(), count - 1);
    }
    #[test]
    fn all_widths_keep_dialog_and_rows_accessible() {
        for width in [760., 879., 880., 1000., 1800.] {
            let l = Layout::new(Viewport {
                width,
                height: 545.,
                scale: 1.,
            });
            let m = Form::new(l.screen);
            assert!(m.save.y + m.save.h < 545.);
            assert!(l.columns(l.list)[1].w >= 180.);
            assert!(l.nav[6].y + l.nav[6].h < l.toggle.y);
        }
    }
}
