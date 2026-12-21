use super::*;
use std::f32::consts::PI;
const BG: u32 = 0x17191b;
const CARD: u32 = 0x222528;
const WHITE: u32 = 0xf5f0e8;
const DIM: u32 = 0xa1a4a6;
const FAINT: u32 = 0x363a3d;
const ORANGE: u32 = 0xff8754;
pub fn theme() -> Theme {
    Theme {
        ink: WHITE,
        surface: BG,
        accent: ORANGE,
        muted: DIM,
        ..Default::default()
    }
}
fn text(f: &mut Frame<'_>, x: f32, y: f32, s: &str, size: f32, color: u32, bold: bool) {
    f.label(point(x, y), 1000., s, Text { size, color, bold })
}
fn center(f: &mut Frame<'_>, r: Rect, s: &str, size: f32, color: u32) {
    centered(f, r, s, Text::new(size, color).bold())
}
fn dot(f: &mut Frame<'_>, x: f32, y: f32, r: f32, color: u32) {
    f.fill(circle_box(x, y, r), color, r)
}
fn mid(r: Rect) -> Point {
    point(r.x + r.w * 0.5, r.y + r.h * 0.5)
}
fn triangle(f: &mut Frame<'_>, p: Point, size: f32, dir: f32, color: u32) {
    for i in 0..=16 {
        let k = i as f32 / 16.;
        let x = p.x + (k - 0.42) * size * dir;
        let h = size * (1. - k) * 0.58;
        f.line(point(x, p.y - h), point(x, p.y + h), size / 13., color)
    }
}
fn bar(f: &mut Frame<'_>, x: f32, y: f32, w: f32, h: f32, c: u32) {
    f.fill(Rect::new(x, y - h / 2., w, h), c, w / 2.)
}
fn polar(p: Point, a: f32, r: f32) -> Point {
    point(p.x + r * a.cos(), p.y + r * a.sin())
}
impl Player {
    fn top(&self, f: &mut Frame<'_>, l: Layout) {
        f.fill(Rect::new(0., 0., l.screen.w, TOP), BG, 0.);
        for (i, h) in [10., 22., 30., 18., 9.].into_iter().enumerate() {
            bar(f, 34. + i as f32 * 6., 36., 3.5, h, ORANGE)
        }
        text(f, 74., 23., "Witch Radio", 19., WHITE, true);
        f.fill(l.tabs, CARD, 18.);
        let pill = Rect::new(l.tabs.x + 3. + 94. * self.page, 21., 94., 30.);
        f.fill(pill, 0x414448, 15.);
        for i in 0..2 {
            let r = Rect {
                x: l.tabs.x + 3. + 94. * i as f32,
                ..pill
            };
            center(
                f,
                r,
                ["正在播放", "全部曲目"][i],
                13.,
                if self.library == (i == 1) { WHITE } else { DIM },
            )
        }
        let r = l.reduce;
        text(f, r.x + 6., 26., "减少动态效果", 13., DIM, false);
        f.fill(
            Rect::new(r.x + 96., 27., 34., 18.),
            if self.quiet() { ORANGE } else { 0x46494c },
            9.,
        );
        dot(
            f,
            r.x + if self.quiet() { 121. } else { 105. },
            36.,
            7.,
            WHITE,
        );
        f.fill(Rect::new(32., TOP - 1., l.screen.w - 64., 1.), FAINT, 0.);
    }
    fn cover(&self, f: &mut Frame<'_>, r: Rect) {
        let (x, y) = (
            r.x + r.w * 0.75 + 13. * (PI * self.turn).sin(),
            r.y + r.h * 0.5,
        );
        dot(f, x, y, 115., 0x08090a);
        for i in 0..28 {
            dot(
                f,
                x,
                y,
                113. - i as f32 * 2.7,
                if i % 2 == 0 { 0x242628 } else { 0x101114 },
            )
        }
        dot(f, x, y, 38., ORANGE);
        dot(f, x, y, 5., BG);
        let tf = motion::Transform {
            offset: point(x, y),
            angle: self.turn * PI * 2.,
            ..Default::default()
        };
        for i in 0..4 {
            let a = PI * (0.14 + i as f32 * 0.48);
            f.line(
                tf.map(point(46. * a.cos(), 46. * a.sin())),
                tf.map(point(109. * a.cos(), 109. * a.sin())),
                1.,
                0x494a49,
            )
        }
        let draw = |f: &mut Frame<'_>, img: &Image, x: f32, id: usize| {
            let _ = f.image(img, Rect { x, ..r });
            text(f, x + 15., r.y + 11., "W / R", 11., 0xfff2da, true);
            text(
                f,
                x + r.w - 49.,
                r.y + 11.,
                &format!("N° {:02}", id % 99 + 1),
                10.,
                0xfff2da,
                true,
            );
        };
        f.clipped(r, |f| {
            if let Some(old) = &self.old {
                let split = (r.w * self.turn).round();
                draw(f, old, r.x - split, self.previous);
                draw(f, &self.cover, r.x + r.w - split, self.id);
            } else {
                draw(f, &self.cover, r.x, self.id)
            }
        });
    }
    fn wave(&self, f: &mut Frame<'_>, r: Rect) {
        let duration = song(self.id).3;
        let ratio = self.position as f32 / duration as f32;
        let marker = r.x + r.w * ratio;
        let n = (r.w / 5.) as usize;
        for i in 0..n {
            let x = r.x + 5. * i as f32;
            let z = (i + 17 * self.id) as f32;
            let base = (z * 0.174).sin().abs() * 0.55
                + (z * 0.71).sin().abs() * 0.32
                + (z * 0.048).cos().abs() * 0.13;
            let pulse = if self.quiet() {
                1.
            } else {
                0.85 + 0.15 * (self.position as f32 * 4. + z * 0.47).sin()
            };
            let h = 4. + (base * base * 52. * pulse).round();
            let ink = if x < marker { ORANGE } else { 0x54595c };
            f.fill(Rect::new(x, r.y + 31. - (h * 0.5).round(), 3., h), ink, 0.)
        }
        f.fill(
            Rect::new(marker.clamp(r.x, r.x + r.w - 2.), r.y + 2., 2., 58.),
            WHITE,
            1.,
        );
        text(
            f,
            r.x,
            r.y + 64.,
            &time(self.position as u32),
            12.,
            ORANGE,
            true,
        );
        text(
            f,
            r.x + r.w - 31.,
            r.y + 64.,
            &time(duration),
            12.,
            DIM,
            false,
        );
    }
    fn controls(&self, f: &mut Frame<'_>, l: Layout) {
        let hot = |a| if self.hover == Some(a) { ORANGE } else { WHITE };
        let p = mid(l.play);
        dot(
            f,
            p.x,
            p.y,
            29. * self.pop,
            if self.hover == Some(Action::Play) {
                0xffa277
            } else {
                ORANGE
            },
        );
        if self.playing {
            for x in [-7., 2.] {
                bar(f, p.x + x, p.y, 5., 19., BG)
            }
        } else {
            triangle(f, point(p.x + 1., p.y), 17., 1., BG)
        }
        for (r, d, a) in [(l.prev, -1., Action::Prev), (l.next, 1., Action::Next)] {
            let p = mid(r);
            triangle(f, p, 14., d, hot(a));
            bar(f, p.x + 9. * d - 1.5, p.y, 3., 16., hot(a))
        }
        let p = mid(l.mode);
        let c = if self.repeat || self.hover == Some(Action::Mode) {
            ORANGE
        } else {
            DIM
        };
        for d in [-1., 1.] {
            let y = p.y - d * 6.;
            f.line(point(p.x - 9. * d, y), point(p.x + 9. * d, y), 2., c);
            f.line(point(p.x - 9. * d, y), point(p.x - 9. * d, p.y), 2., c);
            for a in [-3., 3.] {
                f.line(point(p.x + 9. * d, y), point(p.x + 6. * d, y + a), 2., c)
            }
        }
        if self.repeat {
            dot(f, p.x, p.y, 1.8, c)
        }
        let p = mid(l.knob);
        let angle = |v: f32| PI * (0.75 + 1.5 * v);
        for i in 0..=30 {
            let v = i as f32 / 30.;
            let a = angle(v);
            f.line(
                polar(p, a, 26.),
                polar(p, a, 30.),
                1.7,
                if v <= self.volume { ORANGE } else { 0x55595d },
            )
        }
        dot(f, p.x, p.y, 22., 0x4a4e51);
        dot(f, p.x, p.y + 1., 21., 0x2c3033);
        let a = angle(self.volume);
        f.line(polar(p, a, 11.), polar(p, a, 18.), 2.6, ORANGE);
        center(
            f,
            circle_box(p.x, p.y + 1., 12.),
            &format!("{:.0}", self.volume * 100.),
            11.,
            WHITE,
        )
    }
    fn queue(&self, f: &mut Frame<'_>, l: Layout, d: Rect) {
        if inside(l.header, d) {
            let r = l.header;
            f.fill(Rect::new(r.x, r.y, r.w, 1.), FAINT, 0.);
            text(
                f,
                r.x,
                r.y + 20.,
                if self.library {
                    "全部曲目"
                } else {
                    "播放队列"
                },
                16.,
                WHITE,
                true,
            );
            let badge = Rect::new(r.x + 80., r.y + 21., 55., 21.);
            f.fill(badge, FAINT, 10.);
            center(f, badge, &self.count().to_string(), 11., DIM);
            let r = l.search;
            panel(f, r, 17., if self.editing { ORANGE } else { FAINT }, CARD);
            dot(f, r.x + 16., r.y + 15., 6., DIM);
            dot(f, r.x + 16., r.y + 15., 4.5, CARD);
            f.line(
                point(r.x + 20., r.y + 19.),
                point(r.x + 24., r.y + 23.),
                1.6,
                DIM,
            );
            self.query
                .paint_content(f, field(r), "搜索曲目、艺人或编号", self.editing, theme());
            if !self.query.value().is_empty() {
                text(f, r.x + r.w - 21., r.y + 5., "×", 16., WHITE, false)
            }
        }
        if !inside(d, l.queue) {
            return;
        }
        if self.count() == 0 {
            center(f, l.queue, "没有匹配的曲目", 15., DIM)
        }
        self.list.draw(f, l.queue, self.count(), ROW, |f, i, r| {
            let k = self.item(i);
            let (name, artist, album, length) = song(k);
            let y = r.y + ROW / 2.;
            let x = r.x;
            let active = k == self.id;
            if active || self.hover == Some(Action::Track(k)) {
                f.fill(
                    Rect { h: r.h - 2., ..r },
                    if active { 0x332923 } else { CARD },
                    9.,
                )
            }
            if active {
                for (j, h) in [8., 16., 11., 6.].into_iter().enumerate() {
                    bar(f, x + 18. + j as f32 * 4., y, 2.5, h, ORANGE)
                }
            } else {
                center(
                    f,
                    Rect { x, w: 52., ..r },
                    &format!("{:02}", k + 1),
                    12.,
                    DIM,
                )
            }
            let [sky, haze, sun, mid, near] = sleeve::PALETTES[k % 4];
            f.fill(Rect::new(x + 55., y - 17., 34., 34.), sky, 5.);
            dot(f, x + 74., y - 4., 9., haze);
            dot(f, x + 74., y - 4., 7., sun);
            for j in 0..17 {
                let h = 10. + (j as f32 * 0.46 + k as f32).sin() * 4.;
                f.fill(
                    Rect::new(x + 55. + j as f32 * 2., y + 12. - h, 2., h),
                    mid,
                    0.,
                );
            }
            f.fill(Rect::new(x + 55., y + 9., 34., 8.), near, 4.);
            text(
                f,
                x + 104.,
                y - 11.,
                name,
                14.,
                if active { ORANGE } else { WHITE },
                true,
            );
            text(f, x + r.w * 0.426, y - 10., artist, 13., DIM, false);
            text(f, x + r.w * 0.66, y - 10., album, 13., DIM, false);
            text(f, x + r.w - 56., y - 10., &time(length), 13., DIM, false);
            if self.liked[k] {
                text(f, x + r.w - 90., y - 11., "♥", 14., ORANGE, false)
            }
        });
    }
    pub(super) fn paint(&self, f: &mut Frame<'_>) {
        let l = self.layout();
        let dirty = f.dirty();
        f.fill(dirty, BG, 0.);
        for (i, d) in self.planes().into_iter().enumerate() {
            if !inside(d, dirty) {
                continue;
            }
            let stamp = (self.rev[i] << 4) | (i + 1) as u64;
            let _ = f.plane(d, stamp, |f| {
                if i == 6 {
                    self.top(f, l);
                    return Ok(());
                }
                if i >= 4 {
                    self.queue(f, l, d);
                    return Ok(());
                }
                if inside(l.hero, d) && self.page < 1. {
                    let r = l.art;
                    if i == 0 {
                        self.cover(f, r)
                    }
                    let (name, artist, album, _) = song(self.id);
                    if i == 1 {
                        let x = l.wave.x;
                        let y = l.hero.y;
                        text(f, x, y + 21., name, 31., WHITE, true);
                        text(
                            f,
                            x,
                            y + 67.,
                            &format!("{artist}   /   {album}"),
                            14.,
                            DIM,
                            false,
                        );
                        center(
                            f,
                            l.like,
                            if self.liked[self.id] { "♥" } else { "♡" },
                            24.,
                            if self.liked[self.id] || self.hover == Some(Action::Like) {
                                ORANGE
                            } else {
                                DIM
                            },
                        );
                    }
                    if i == 2 {
                        self.wave(f, l.wave)
                    }
                    if i == 3 {
                        self.controls(f, l)
                    }
                }
                Ok(())
            });
        }
    }
}
