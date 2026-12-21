use super::*;
use witchui::graphics::Result;
#[allow(
    clippy::too_many_arguments,
    reason = "flat label geometry and text style for the inspector"
)]
fn text(f: &mut Frame<'_>, x: f32, y: f32, w: f32, title: &str, size: f32, color: u32, bold: bool) {
    label(f, r(x, y, w, size + 7.), title, Text { size, color, bold });
}
fn bar(f: &mut Frame<'_>, x: f32, y: f32, w: f32) {
    f.fill(r(x, y, w, 1.), 0xe9e9f0, 0.);
}
impl Studio {
    pub(super) fn paint(&self, f: &mut Frame<'_>) -> Result {
        let (w, h) = (self.view.width, self.view.height);
        let left = w - SIDE;
        f.fill(r(0., 0., w, h), 0xf2f3f8, 0.);
        let card = self.card();
        let img = if self.compare {
            &self.base
        } else {
            &self.preview
        };
        let scale = card.w / self.base.width() as f32;
        let pad = self.values[2] as f32 * 3. * scale;
        let shadow = r(
            card.x - pad,
            card.y - pad + 10.,
            card.w + 2. * pad,
            card.h + 2. * pad,
        );
        let visible = r(0., TOP, left, h - TOP - 83.);
        let mut result = Ok(());
        f.clipped(visible, |f| {
            result = (|| {
                if !self.compare && self.shade {
                    let s = shadow;
                    f.plane(s, self.shadow.id(), |f| f.image(&self.shadow, s))?;
                }
                f.plane(card, img.id(), |f| f.image(img, card))?;
                Ok(())
            })()
        });
        result?;
        f.plane(r(0., h - 83., left, 83.), 0, |f| self.footer(f))?;
        f.plane(r(left, TOP, SIDE, h - TOP), 0, |f| self.inspector(f))?;
        f.plane(r(0., 0., w, TOP), 0, |f| self.header(f))
    }
    fn header(&self, f: &mut Frame<'_>) -> Result {
        let t = Theme::default();
        let w = self.view.width;
        f.fill(r(0., 0., w, TOP), t.surface, 0.);
        bar(f, 0., TOP - 1., w);
        f.fill(r(22., 17., 34., 34.), t.accent, 10.);
        let pts = [
            p(29., 28.),
            p(34., 41.),
            p(39., 31.),
            p(44., 41.),
            p(49., 28.),
        ];
        for pair in pts.windows(2) {
            f.line(pair[0], pair[1], 2.7, 0xffffff);
        }
        f.fill(r(37.4, 24., 3.2, 3.2), 0xd7d1ff, 1.6);
        text(f, 66., 20., 89., "WitchUI", 20., t.ink, true);
        f.fill(r(157., 23., 1., 21.), t.border, 0.);
        text(f, 175., 23., 105., "图层实验室", 15., 0x53576c, false);
        text(
            f,
            297.,
            24.,
            w - 562.,
            if self.loading {
                "正在载入…"
            } else {
                &self.status
            },
            13.,
            t.muted,
            false,
        );
        Button::Secondary.draw(
            f,
            Target::new(RESET, self.control(RESET)),
            "还原",
            &self.controls,
            t,
        );
        Button::Primary.draw(
            f,
            Target::new(OPEN, self.control(OPEN)),
            "导入图片 / SVG",
            &self.controls,
            t,
        );
        Ok(())
    }
    fn inspector(&self, f: &mut Frame<'_>) -> Result {
        let t = Theme::default();
        let w = self.view.width;
        let h = self.view.height;
        let x = w - SIDE + 24.;
        let width = SIDE - 48.;
        f.fill(r(w - SIDE, TOP, SIDE, h - TOP), t.surface, 0.);
        f.fill(r(w - SIDE, TOP, 1., h - TOP), t.border, 0.);
        text(f, x, 89., 150., "合成设置", 18., t.ink, true);
        for (id, s, on) in [
            (SHOW, "SVG 图案", self.show),
            (MASK, "圆角蒙版", self.masked),
            (SHADOW, "柔和投影", self.shade),
        ] {
            let b = self.control(id);
            self.controls.ring(f, Target::new(id, b), t);
            label(
                f,
                b,
                s,
                Text::new(
                    14.,
                    if self.controls.hot == Some(id) {
                        t.accent
                    } else {
                        t.ink
                    },
                ),
            );
            Switch::draw(f, b, on, t);
        }
        bar(f, x, 213., width);
        text(f, x, 224., width, "矢量图标", 14., t.ink, true);
        for (i, icon) in self.icons.iter().enumerate() {
            let id = ICON + i as u32;
            let a = self.control(id);
            let on = self.index == i && self.show;
            self.controls.ring(f, Target::new(id, a), t);
            panel(
                f,
                a,
                9.,
                if on { t.accent } else { t.border },
                if on {
                    t.tint
                } else if self.controls.hot == Some(id) {
                    t.hover
                } else {
                    t.surface
                },
            );
            let target = inset(a, 10.);
            f.opacity_group(target, if self.show { 1. } else { 0.45 }, |f| {
                f.image(icon, target)
            })??;
        }
        text(f, x, 321., width, "混合模式", 14., t.ink, true);
        for (i, s) in ["正常", "正片叠底", "滤色"].iter().enumerate() {
            let id = MIX + i as u32;
            let a = self.control(id);
            let on = self.mode == i;
            self.controls.ring(f, Target::new(id, a), t);
            panel(
                f,
                a,
                7.,
                if on { t.accent } else { t.border },
                if on {
                    t.tint
                } else if self.controls.hot == Some(id) {
                    t.hover
                } else {
                    t.surface
                },
            );
            centered(f, a, s, Text::new(13., if on { t.accent } else { t.ink }));
        }
        for i in 0..3 {
            let id = SLIDER + i as u32;
            let b = self.control(id);
            let disabled = i == 2 && !self.shade;
            let fg = if disabled { 0xbec2cd } else { t.accent };
            let color = if disabled { 0xbec2cd } else { t.ink };
            text(
                f,
                x,
                b.y - 25.,
                170.,
                ["图案不透明度", "底图模糊", "阴影半径"][i],
                14.,
                color,
                false,
            );
            let value = format!("{}{}", self.values[i], if i == 0 { "%" } else { " px" });
            let style = Text::new(13., color);
            f.label(
                p(x + width - f.text_width(&value, style), b.y - 24.),
                84.,
                &value,
                style,
            );
            let length = b.w * self.values[i] as f32 / [100., 10., 12.][i];
            let y = b.y + b.h / 2.;
            f.fill(r(b.x, y - 2., b.w, 4.), 0xe9e9f2, 2.);
            f.fill(r(b.x, y - 2., length, 4.), fg, 2.);
            let hot = self.controls.hot == Some(id) || self.controls.pressed == Some(id);
            let radius = if hot { 8. } else { 7. };
            f.fill(
                r(x + length - radius, y - radius, radius * 2., radius * 2.),
                fg,
                radius,
            );
            f.fill(r(x + length - 4., y - 4., 8., 8.), t.surface, 4.);
        }
        bar(f, x, 518., width);
        bar(f, x, h - 48., width);
        text(
            f,
            x,
            h - 36.,
            width,
            &format!(
                "{} × {} px     ·     本地预览",
                self.base.width(),
                self.base.height()
            ),
            12.,
            t.muted,
            false,
        );
        Ok(())
    }
    fn footer(&self, f: &mut Frame<'_>) -> Result {
        let t = Theme::default();
        let h = self.view.height;
        let left = self.view.width - SIDE;
        f.fill(r(0., h - 83., left, 83.), 0xf2f3f8, 0.);
        panel(f, r(22., h - 60., 138., 38.), 9., t.border, 0xffffff);
        for (id, txt) in [
            (UP, "＋".into()),
            (DOWN, "−".into()),
            (FIT, format!("{:.0}%", self.zoom * 100.)),
        ] {
            let b = self.control(id);
            self.controls.ring(f, Target::new(id, b), t);
            centered(
                f,
                b,
                &txt,
                Text::new(
                    if id == FIT { 13. } else { 18. },
                    if self.controls.hot == Some(id) {
                        t.accent
                    } else {
                        t.ink
                    },
                )
                .bold(),
            );
        }
        centered(
            f,
            r(171., h - 58., left - 308., 34.),
            if self.compare {
                "当前显示原图"
            } else {
                "拖动图案或底图   ·   滚轮缩放"
            },
            Text::new(13., t.muted),
        );
        Button::Secondary.draw(
            f,
            Target::new(ORIGINAL, self.control(ORIGINAL)),
            if self.compare {
                "返回合成"
            } else {
                "查看原图"
            },
            &self.controls,
            t,
        );
        Ok(())
    }
}
