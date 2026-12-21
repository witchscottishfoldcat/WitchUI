use super::*;
use std::fmt::Write;

pub(super) fn line(f: &mut Frame<'_>, x: f32, y: f32, w: f32) {
    f.fill(Rect::new(x, y, w, 1.), 0xeef0f4, 0.)
}
pub(super) fn dot(f: &mut Frame<'_>, x: f32, y: f32, d: f32, c: u32) {
    f.fill(Rect::new(x - d / 2., y - d / 2., d, d), c, d / 2.);
}
pub(super) fn words(f: &mut Frame<'_>, r: Rect, s: &str, size: f32, c: u32) {
    f.label(
        point(r.x, r.y + (r.h - size - 6.) * 0.5),
        r.w,
        s,
        Text::new(size, c),
    );
}
pub(super) fn logo(f: &mut Frame<'_>, x: f32, y: f32, t: Theme) {
    f.fill(Rect::new(x, y, 32., 32.), t.accent, 9.);
    let path = [(6., 10.), (11., 23.), (16., 12.), (21., 23.), (26., 10.)];
    for p in path.windows(2) {
        f.line(
            point(x + p[0].0, y + p[0].1),
            point(x + p[1].0, y + p[1].1),
            2.9,
            0xffffff,
        );
    }
    dot(f, x + 16., y + 7., 3.4, 0xc4c7ff);
    f.label(
        point(x + 42., y + 2.),
        104.,
        "WitchUI",
        Text::new(21., t.ink).bold(),
    );
}
pub(super) fn nav_icon(f: &mut Frame<'_>, x: f32, y: f32, i: usize, c: u32, bg: u32) {
    match i {
        0 => {
            for dy in [-5., 0., 5.] {
                dot(f, x - 6., y + dy, 2.6, c);
                f.fill(Rect::new(x - 2., y + dy - 0.8, 10., 1.6), c, 0.8);
            }
        }
        1 | 2 => {
            dot(f, x, y, 16., c);
            dot(f, x, y, 13., bg);
            if i == 2 {
                tick(f, point(x, y), c)
            } else {
                f.line(point(x, y - 4.), point(x, y), 1.5, c);
                f.line(point(x, y), point(x + 3., y + 1.), 1.5, c);
            }
        }
        _ => f.fill(Rect::new(x - 5., y - 5., 10., 10.), COLORS[i - 3], 3.),
    }
}
pub(super) fn priority(f: &mut Frame<'_>, x: f32, y: f32, level: usize) {
    let ink = [0xe56552, 0xd89132, 0x658cca][level];
    for j in 0..3 {
        let h = 5. + 4. * j as f32;
        f.fill(
            Rect::new(x + 5. * j as f32, y + 6. - h, 3., h),
            if j < 3 - level { ink } else { 0xe2e5ec },
            1.,
        );
    }
    words(
        f,
        Rect::new(x + 21., y - 11., 45., 22.),
        ["高", "中", "低"][level],
        13.,
        0x575c6e,
    )
}
impl Desk {
    fn sidebar(&self, f: &mut Frame<'_>, l: &Layout, t: Theme) {
        let s = l.side;
        f.fill(s, 0xf7f8fb, 0.);
        f.fill(Rect::new(s.w - 1., 0., 1., s.h), 0xe9ebf0, 0.);
        logo(f, 22., 23., t);
        for (section, y) in [("工作区", 61.), ("项目", 240.)] {
            words(f, Rect::new(24., y, 100., 24.), section, 12., t.muted);
        }
        for (i, r) in l.nav.iter().copied().enumerate() {
            let id = NAV + i as u32;
            let active = self.tab == i;
            let hot = self.controls.hot == Some(id);
            let bg = if active {
                0xeaeaff
            } else if hot {
                0xeef0f5
            } else {
                0xf7f8fb
            };
            let ink = if active { t.accent } else { 0x4c5264 };
            self.controls.ring(f, Target::new(id, r), t);
            f.fill(r, bg, 8.);
            nav_icon(f, r.x + 19., r.y + 18., i, ink, bg);
            let title = if i < 3 { ALL[i] } else { PROJECT[i - 3] };
            f.label(
                point(r.x + 38., r.y + 8.),
                88.,
                title,
                Text {
                    size: 14.,
                    color: ink,
                    bold: active,
                },
            );
            if i < 3 && s.w > 180. {
                let n = [
                    self.data.done.len(),
                    self.data.done.len() - self.data.finished,
                    self.data.finished,
                ][i];
                let value = n.to_string();
                let style = Text::new(12., if active { t.accent } else { 0x8b91a1 });
                let w = f.text_width(&value, style);
                f.label(point(r.x + r.w - 12. - w, r.y + 9.), w + 4., &value, style);
            }
        }
        let r = l.toggle;
        line(f, r.x, r.y - 11., r.w);
        self.controls.ring(f, Target::new(COMPACT, r), t);
        words(
            f,
            r,
            "紧凑列表",
            14.,
            if self.controls.hot == Some(COMPACT) {
                t.accent
            } else {
                0x51586b
            },
        );
        Switch::draw(f, r, self.compact, t);
    }
    pub(super) fn paint(&self, f: &mut Frame<'_>) {
        let t = Theme::default();
        let l = Layout::new(self.size);
        let c = &self.controls;
        let dirty = f.dirty();
        if self.dialog.open {
            let m = Form::new(l.screen);
            let safe = inset(m.input, -4.);
            if dirty.x >= safe.x
                && dirty.y >= safe.y
                && dirty.x + dirty.w <= safe.x + safe.w
                && dirty.y + dirty.h <= safe.y + safe.h
            {
                f.fill(dirty, t.surface, 0.);
                self.name
                    .paint(f, m.input, "输入任务名称", c.focus == Some(NAME), t);
                return;
            }
        }
        f.fill(dirty, t.surface, 0.);
        if dirty.y < l.list.y || dirty.x < l.list.x || self.dialog.open || self.filter.open {
            self.sidebar(f, &l, t);
            let title = if self.tab < 3 {
                ALL[self.tab]
            } else {
                PROJECT[self.tab - 3]
            };
            f.label(
                point(l.title.x, l.title.y + 1.),
                l.title.w,
                title,
                Text::new(25., t.ink).bold(),
            );
            let count = self.data.rows.len().to_string();
            let pill = Rect::new(
                l.title.x + 114.,
                l.title.y + 7.,
                (count.len() as f32 * 8. + 18.).max(31.),
                24.,
            );
            f.fill(pill, 0xf0f1f6, 12.);
            centered(f, pill, &count, Text::new(13., 0x636979).bold());
            Button::Primary.draw(f, Target::new(ADD, l.add), "＋ 新建任务", c, t);
            let r = l.search;
            panel(
                f,
                r,
                8.,
                if c.focus == Some(SEARCH) {
                    t.accent
                } else {
                    t.border
                },
                t.surface,
            );
            dot(f, r.x + 17., r.y + 16.5, 13., 0x888fa1);
            dot(f, r.x + 17., r.y + 16.5, 10., 0xffffff);
            f.line(
                point(r.x + 21., r.y + 21.),
                point(r.x + 25., r.y + 25.),
                1.7,
                0x888fa1,
            );
            let field = Rect::new(r.x + 24., r.y + 1., r.w - 55., r.h - 2.);
            self.search
                .paint_content(f, field, "搜索任务、项目或编号", c.focus == Some(SEARCH), t);
            if !self.search.value().is_empty() {
                Button::Quiet.draw(f, Target::new(CLEAR, l.clear), "×", c, t);
            }
            self.filter
                .draw(f, Target::new(FILTER, l.filter), &PRIORITY, c, t);
            let [_, title, project, level, _] = l.columns(Rect {
                w: l.head.w - 12.,
                ..l.head
            });
            for (rect, text) in [
                (title, "任务名称"),
                (project, "所属项目"),
                (level, "优先级"),
            ] {
                words(f, rect, text, 13., t.muted);
            }
            line(f, l.head.x, l.list.y - 1., l.head.w);
        }
        if self.data.rows.is_empty() {
            let r = Rect::new(l.list.x, l.list.y + l.list.h / 2. - 36., l.list.w, 32.);
            centered(f, r, "没有匹配的任务", Text::new(17., t.ink).bold());
            centered(
                f,
                Rect { y: r.y + 32., ..r },
                "调整筛选条件，或新建一项任务",
                Text::new(14., t.muted),
            );
        }
        let mut code = String::with_capacity(14);
        self.list
            .draw(f, l.list, self.data.rows.len(), self.row(), |f, i, r| {
                let id = self.data.rows[i];
                let (title, group, lev) = self.data.task(id);
                let done = self.data.done[id];
                let active = self.selected == Some(i);
                let hot = self.hover == Some(i);
                if active || hot {
                    f.fill(inset(r, 1.), if active { 0xf1f2ff } else { t.hover }, 6.);
                }
                let [check, name, project, level, more] = l.columns(r);
                let mid = r.y + r.h / 2.;
                Checkbox::draw(f, check, done, hot, t);
                let text = Text::new(14., if done { 0x9298a6 } else { t.ink });
                let y = if self.compact { mid - 10. } else { mid - 20. };
                let text_box = Rect::new(name.x, y, name.w - 13., 20.);
                label(f, text_box, title, text);
                if done {
                    f.fill(
                        Rect::new(
                            name.x,
                            y + 11.,
                            f.text_width(title, text).min(text_box.w),
                            1.,
                        ),
                        0xa1a7b3,
                        0.,
                    );
                }
                if !self.compact {
                    code.clear();
                    write!(code, "WU-{:05}", id + 1).unwrap();
                    f.label(
                        point(name.x, mid + 2.),
                        117.,
                        &code,
                        Text::new(11., 0x9399a8),
                    );
                }
                let x = project.x;
                f.fill(Rect::new(x, mid - 11.5, 77., 23.), TINT[group], 6.);
                dot(f, x + 10., mid, 6., COLORS[group]);
                words(
                    f,
                    Rect::new(x + 18., mid - 11., 57., 22.),
                    PROJECT[group],
                    12.,
                    COLORS[group],
                );
                priority(f, level.x, mid, lev);
                let x = more.x + 8.;
                f.line(point(x, mid - 4.), point(x + 4., mid), 1.5, 0xabb0bd);
                f.line(point(x + 4., mid), point(x, mid + 4.), 1.5, 0xabb0bd);
                line(f, r.x, r.y + r.h - 1., r.w);
            });
        if dirty.y + dirty.h <= l.footer.y && !self.filter.open && !self.dialog.open {
            return;
        }
        let r = l.footer;
        line(f, r.x, r.y, r.w);
        let range = self.list.range(l.list, self.data.rows.len(), self.row());
        let info = if range.is_empty() {
            String::from("0 项")
        } else {
            format!(
                "{} – {}  /  {} 项",
                range.start + 1,
                range.end,
                self.data.rows.len()
            )
        };
        words(f, r, &info, 12., t.muted);
        let percent = self.data.finished as f32 / self.data.done.len() as f32;
        let x = r.x + r.w - 214.;
        f.fill(Rect::new(x, r.y + 20., 100., 5.), t.tint, 2.5);
        f.fill(Rect::new(x, r.y + 20., 100. * percent, 5.), t.accent, 2.5);
        words(
            f,
            Rect::new(x + 113., r.y, 104., r.h),
            &format!("总进度  {:.0}%", percent * 100.),
            12.,
            t.muted,
        );
        self.filter.popup_draw(f, l.filter, &PRIORITY, t);
        if self.dialog.open {
            self.paint_form(f, Form::new(l.screen), t);
        }
    }
    fn paint_form(&self, f: &mut Frame<'_>, m: Form, t: Theme) {
        let c = &self.controls;
        self.dialog.draw(f, m.bounds, t);
        let x = m.input.x;
        f.label(
            point(x, m.bounds.y + 20.),
            230.,
            if self.editing.is_some() {
                "编辑任务"
            } else {
                "新建任务"
            },
            Text::new(21., t.ink).bold(),
        );
        for (y, s) in [
            (m.input.y, "任务名称"),
            (m.groups[0].y, "所属项目"),
            (m.priority[0].y, "优先级"),
        ] {
            f.label(point(x, y - 25.), 132., s, Text::new(13., t.muted));
        }
        self.name
            .paint(f, m.input, "输入任务名称", c.focus == Some(NAME), t);
        for (i, r) in m.groups.iter().enumerate() {
            let id = GROUP + i as u32;
            let selected = i == self.project;
            c.ring(f, Target::new(id, *r), t);
            let ink = if selected { COLORS[i] } else { t.muted };
            panel(
                f,
                *r,
                7.,
                if selected { ink } else { t.border },
                if selected || c.hot == Some(id) {
                    TINT[i]
                } else {
                    t.surface
                },
            );
            centered(f, *r, PROJECT[i], Text::new(13., ink));
        }
        for (i, r) in m.priority.iter().enumerate() {
            let id = LEVEL + i as u32;
            let selected = i == self.level;
            c.ring(f, Target::new(id, *r), t);
            panel(
                f,
                *r,
                7.,
                if selected { t.accent } else { t.border },
                if selected || c.hot == Some(id) {
                    t.tint
                } else {
                    t.surface
                },
            );
            priority(f, r.x + r.w / 2. - 18., r.y + 17., i);
        }
        c.ring(f, Target::new(DONE, m.done), t);
        Checkbox::draw(
            f,
            Rect { w: 19., ..m.done },
            self.checked,
            c.hot == Some(DONE),
            t,
        );
        words(
            f,
            Rect {
                x: x + 30.,
                ..m.done
            },
            "标记为已完成",
            14.,
            t.ink,
        );
        Button::Secondary.draw(f, Target::new(CANCEL, m.cancel), "取消", c, t);
        Button::Primary.draw(
            f,
            Target::new(SAVE, m.save).enabled(!self.name.value().trim().is_empty()),
            if self.editing.is_some() {
                "保存修改"
            } else {
                "创建任务"
            },
            c,
            t,
        );
    }
}
