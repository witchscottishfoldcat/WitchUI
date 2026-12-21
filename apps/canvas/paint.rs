fn tag(value: impl std::hash::Hash) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut h);
    h.finish() | 1
}
use super::*;
use witchui::graphics::{Color, FillRule, Paint, Result, Stop, Stroke};
use witchui::widgets::{centered, label, panel};
const INK: u32 = 0x202239;
const SUB: u32 = 0x73778e;
const PURPLE: u32 = 0x6851e6;
const RULE: FillRule = FillRule::NonZero;
const PALETTE: [u32; 6] = [0x35225f, 0x6650bf, 0xa973dd, 0xf294a3, 0xffb76b, 0xffdd94];

fn line(f: &mut Frame<'_>, a: Point, b: Point, w: f32, c: u32) {
    f.line(a, b, w, c);
}
fn disk(f: &mut Frame<'_>, at: Point, r: f32, c: u32) {
    f.fill(Rect::new(at.x - r, at.y - r, 2. * r, 2. * r), c, r);
}
fn stop(x: f32, c: u32) -> Stop {
    Stop::new(x, Color::rgb(c))
}
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w, h)
}
fn path(build: impl FnOnce(&mut PathBuilder)) -> Path {
    let mut b = PathBuilder::new();
    build(&mut b);
    b.finish()
}
fn rounded(r: Rect, d: f32) -> Path {
    let x = r.x;
    let y = r.y;
    let u = x + r.w;
    let v = y + r.h;
    let t = d * 0.447715;
    path(|b| {
        b.move_to(p(x + d, y))
            .line_to(p(u - d, y))
            .cubic_to(p(u - t, y), p(u, y + t), p(u, y + d))
            .line_to(p(u, v - d))
            .cubic_to(p(u, v - t), p(u - t, v), p(u - d, v))
            .line_to(p(x + d, v))
            .cubic_to(p(x + t, v), p(x, v - t), p(x, v - d))
            .line_to(p(x, y + d))
            .cubic_to(p(x, y + t), p(x + t, y), p(x + d, y))
            .close();
    })
}
fn wave(s: &mut PathBuilder, n: usize) {
    let a = n as f32;
    s.move_to(p(-3., 37. + a * 1.4))
        .cubic_to(
            p(33., -2. + a * 5.4),
            p(55., 98. - a * 4.),
            p(92., 45. - a * 1.5),
        )
        .cubic_to(
            p(124., 7. - a * 0.9),
            p(133., 7. + a * 5.8),
            p(190., 46. + a * 1.9),
        );
}
pub(super) struct Art {
    waves: [Path; 2],
    contours: Path,
    sun: Path,
    halo: Path,
    masks: [Path; 4],
    hills: [Path; 4],
    stars: Path,
    birds: Path,
    grid: witchui::graphics::Image,
}
impl Art {
    pub(super) fn new() -> Self {
        let masks = [(182., 86.), (182., 86.), (178., 116.), (210., 144.)]
            .map(|(w, h)| rounded(rect(0., 0., w, h), 8.));
        Self {
            masks,
            waves: [
                path(|b| {
                    for i in 0..13 {
                        if i != 5 {
                            wave(b, i)
                        }
                    }
                }),
                path(|b| wave(b, 5)),
            ],
            contours: path(|b| {
                for i in 0..10 {
                    let a = i as f32;
                    b.move_to(p(-12., 21. + a * 6.)).cubic_to(
                        p(48., 99. + a * 5.),
                        p(104., -38. + a * 6.),
                        p(198., 36. + a * 6.),
                    );
                }
            }),
            sun: Path::ellipse(rect(119., 31., 41., 41.)),
            halo: Path::ellipse(rect(85., -3., 109., 109.)),
            hills: [
                path(|b| {
                    b.move_to(p(-4., 43.))
                        .cubic_to(p(40., 49.), p(48., 75.), p(96., 68.))
                        .cubic_to(p(154., 58.), p(180., 71.), p(216., 42.))
                        .line_to(p(216., 150.))
                        .line_to(p(-4., 150.))
                        .close();
                }),
                path(|b| {
                    b.move_to(p(-4., 76.))
                        .cubic_to(p(50., 103.), p(78., 34.), p(126., 81.))
                        .cubic_to(p(168., 113.), p(207., 61.), p(216., 74.))
                        .line_to(p(216., 150.))
                        .line_to(p(-4., 150.))
                        .close();
                }),
                path(|b| {
                    b.move_to(p(-4., 68.))
                        .cubic_to(p(27., 65.), p(65., 129.), p(114., 96.))
                        .cubic_to(p(154., 72.), p(182., 110.), p(216., 91.))
                        .line_to(p(216., 150.))
                        .line_to(p(-4., 150.))
                        .close();
                }),
                path(|b| {
                    b.move_to(p(-3., 119.))
                        .cubic_to(p(67., 134.), p(72., 89.), p(137., 116.))
                        .cubic_to(p(178., 135.), p(191., 97.), p(216., 93.))
                        .line_to(p(216., 149.))
                        .line_to(p(-3., 149.))
                        .close();
                }),
            ],
            stars: path(|b| {
                for (x, y) in [
                    (13., 20.),
                    (53., 13.),
                    (30., 39.),
                    (79., 27.),
                    (107., 14.),
                    (191., 24.),
                    (69., 41.),
                ] {
                    b.move_to(p(x - 1.6, y))
                        .line_to(p(x + 1.6, y))
                        .move_to(p(x, y - 1.6))
                        .line_to(p(x, y + 1.6));
                }
            }),
            birds: path(|b| {
                for (x, y, s) in [(66., 38., 4.5), (84., 44., 3.), (79., 30., 2.5)] {
                    b.move_to(p(x - s, y - 1.))
                        .quad_to(p(x - 1., y - 1.), p(x, y + 1.))
                        .quad_to(p(x + 1., y - 2.), p(x + s, y - 2.));
                }
            }),
            grid: {
                // 4x4 repeated dots at twice logical resolution. No full-window texture.
                const N: usize = 176;
                let mut bytes = Vec::with_capacity(N * N * 4);
                for y in 0..N {
                    for x in 0..N {
                        let d = (x as f32 % 44. - 21.5).hypot(y as f32 % 44. - 21.5);
                        let coverage = (2.65 - d).clamp(0., 1.);
                        for (base, diff) in [(252., 25.), (248., 36.), (247., 36.)] {
                            bytes.push((base - diff * coverage) as u8)
                        }
                        bytes.push(255);
                    }
                }
                witchui::graphics::Image::bgra(N as u32, N as u32, N as u32 * 4, bytes.into())
                    .unwrap()
            },
        }
    }
    fn tile(&self, f: &mut Frame<'_>, kind: Kind) -> Result {
        let index = match kind {
            Kind::Wave => 0,
            Kind::Colors => 1,
            Kind::Blend => 2,
            Kind::Output => 3,
            Kind::Custom => return Ok(()),
        };
        let mask = &self.masks[index];
        f.clip_path(mask, RULE, |f| -> Result {
            match kind {
                Kind::Wave => {
                    f.fill(rect(0., 0., 182., 86.), 0x201b50, 0.);
                    for (i, wave) in self.waves.iter().enumerate() {
                        let colors = [
                            stop(0., 0x6baafb),
                            stop(0.35, 0x907aff),
                            stop(0.72, 0xf79bfc),
                            stop(1., 0xb1a0ff),
                        ];
                        f.stroke_path(
                            wave,
                            Paint::Linear {
                                start: p(0., 0.),
                                end: p(182., 0.),
                                stops: &colors,
                            },
                            Stroke::new(if i == 1 { 2.1 } else { 0.95 }),
                        )?;
                    }
                }
                Kind::Colors => {
                    for (i, c) in PALETTE.iter().enumerate() {
                        f.fill(rect(i as f32 * 182. / 6., 0., 31., 86.), *c, 0.);
                    }
                }
                Kind::Blend => {
                    let colors = [
                        stop(0., 0xffdb92),
                        stop(0.34, 0xff9a83),
                        stop(0.68, 0xd276d4),
                        stop(1., 0x6849ce),
                    ];
                    f.fill_path(
                        mask,
                        Paint::Radial {
                            center: p(128., 97.),
                            radius: 139.,
                            stops: &colors,
                        },
                        RULE,
                    )?;
                    f.stroke_path(&self.contours, Color::rgba(0xffffff, 150), Stroke::new(1.1))?;
                }
                Kind::Output => {
                    let sky = [
                        stop(0., 0x6356ce),
                        stop(0.39, 0xde84c3),
                        stop(0.65, 0xffb365),
                        stop(1., 0xffd485),
                    ];
                    f.fill_path(
                        mask,
                        Paint::Linear {
                            start: p(0., -10.),
                            end: p(0., 106.),
                            stops: &sky,
                        },
                        RULE,
                    )?;
                    let glow = [
                        Stop::new(0., Color::rgba(0xffeea2, 245)),
                        Stop::new(1., Color::rgba(0xffbd88, 0)),
                    ];
                    f.fill_path(
                        &self.halo,
                        Paint::Radial {
                            center: p(139.5, 51.5),
                            radius: 54.5,
                            stops: &glow,
                        },
                        RULE,
                    )?;
                    f.fill_path(&self.sun, 0xffedb2, RULE)?;
                    f.stroke_path(
                        &self.stars,
                        Color::rgba(0xffffff, 178),
                        Stroke::new(0.9).round(),
                    )?;
                    f.stroke_path(&self.birds, 0x5e397c, Stroke::new(1.1).round())?;
                    for (i, h) in self.hills.iter().enumerate() {
                        let colors = [
                            stop(0., [0xce77b0, 0x8050c3, 0x53349e, 0x231e57][i]),
                            stop(1., [0xf7929e, 0xb263b1, 0x6546bd, 0x3b2c83][i]),
                        ];
                        f.fill_path(
                            h,
                            Paint::Linear {
                                start: p(22., 92.),
                                end: p(195., 50.),
                                stops: &colors,
                            },
                            RULE,
                        )?;
                    }
                }
                _ => {}
            }
            Ok(())
        })?
    }
}
fn glyph(f: &mut Frame<'_>, kind: Kind) {
    let c = match kind {
        Kind::Wave => PURPLE,
        Kind::Colors => 0xeb775a,
        Kind::Blend => 0xb24ea2,
        Kind::Output => 0x328179,
        _ => PURPLE,
    };
    let bg = match kind {
        Kind::Wave => 0xebe8ff,
        Kind::Colors => 0xffece5,
        Kind::Blend => 0xfbe7f6,
        Kind::Output => 0xdff6ef,
        _ => 0xebe8ff,
    };
    f.fill(rect(13., 12., 27., 27.), bg, 7.);
    match kind {
        Kind::Wave => {
            for (i, h) in [5., 12., 8., 15., 6.].iter().enumerate() {
                f.fill(rect(19.5 + 3. * i as f32, 25.5 - h / 2., 1.8, *h), c, 1.);
            }
        }
        Kind::Colors => {
            for (i, color) in [0xffad51, 0xf77759, 0xe46696].iter().enumerate() {
                f.fill(rect(19.5 + 5. * i as f32, 19., 4., 13.), *color, 1.8);
            }
        }
        Kind::Blend => {
            disk(f, p(24., 24.), 5.8, c);
            disk(f, p(29., 28.), 6.5, bg);
            disk(f, p(29., 28.), 5., c);
        }
        Kind::Output | Kind::Custom => {
            panel(f, rect(18.5, 19.5, 16., 11.), 2.5, c, bg);
            line(f, p(23., 33.), p(30., 33.), 1.4, c);
            line(f, p(23., 27.), p(25., 24.), 1.4, c);
            line(f, p(25., 24.), p(29., 27.), 1.4, c);
        }
    }
}
fn port(f: &mut Frame<'_>, q: Point, color: u32, z: f32) {
    let r = 6.3 * z.clamp(0.75, 1.25);
    disk(f, q, r + 2., 0xffffff);
    disk(f, q, r, color);
    disk(f, q, r * 0.54, 0xffffff)
}
impl Board {
    fn node_paint(&self, f: &mut Frame<'_>, n: &Node, index: usize) -> Result {
        let selected = self.graph.selected == Selected::Node(index);
        let t = self.transform();
        let b = t.bounds(n.bounds());
        if !overlap(pad(b, 16.), f.dirty()) || !overlap(pad(b, 16.), self.area()) {
            return Ok(());
        }
        let ports = self.mode == Mode::Wire || matches!(self.drag, Some(Drag::Wire(..)));
        let a = n.bounds();
        // Keep the overview sharp through 2x without re-rasterizing on
        // every wheel step. Larger or high-DPI cards use exact clipping.
        let tier = if self.z <= 1. { 1. } else { self.z.ceil() };
        let margin = if self.z >= 0.8 { 14. * self.z } else { 14. };
        let reusable = self.z >= 0.8
            && (a.w + 28.) * (a.h + 28.) * tier * tier * f.viewport().scale.powi(2) <= 300000.;
        let version = tag((
            1,
            index,
            n.kind,
            &n.title,
            if reusable {
                tier.to_bits()
            } else {
                self.z.to_bits()
            },
            selected,
            ports,
            self.graph.edges.iter().any(|e| e.dst == index),
            self.graph.edges.iter().any(|e| e.src == index),
        ));
        let resolution = if reusable {
            p((a.w + 28.) * tier, (a.h + 28.) * tier)
        } else {
            Point::default()
        };
        f.scaled_plane(pad(b, margin), version, resolution, |f| {
            for (dx, dy, extra, c) in [
                (0., 4., 3., 0xe9eaf2),
                (0., 3., 1.5, 0xe3e5ef),
                (0., 1., 1., 0xdfe1ed),
            ] {
                f.fill(
                    pad(
                        Rect {
                            x: b.x + dx,
                            y: b.y + dy,
                            ..b
                        },
                        extra,
                    ),
                    c,
                    14. * self.z + extra,
                );
            }
            if selected {
                f.fill(pad(b, 2.), PURPLE, 14. * self.z + 2.);
            }
            panel(
                f,
                b,
                14. * self.z,
                if selected { PURPLE } else { 0xdadce8 },
                0xffffff,
            );
            let width = n.bounds().w;
            f.transformed(
                Transform::scale(self.z, self.z).then(Transform::translate(b.x, b.y)),
                |f| -> Result {
                    glyph(f, n.kind);
                    label(
                        f,
                        rect(49., 8., width - 92., 34.),
                        &n.title,
                        Text::new(15., INK).bold(),
                    );
                    let x = width - 27.;
                    for i in 0..3 {
                        for j in 0..2 {
                            disk(f, p(x + j as f32 * 5., 20. + i as f32 * 5.), 1.3, 0xb4b7c8);
                        }
                    }
                    if n.kind == Kind::Custom {
                        f.fill(rect(13., 49., width - 26., 1.), 0xedecf5, 0.);
                        f.label(
                            p(15., 61.),
                            width - 30.,
                            "双击修改名称",
                            Text::new(13., SUB),
                        );
                    }
                    Ok(())
                },
            )??;
            let ports = self.mode == Mode::Wire || matches!(self.drag, Some(Drag::Wire(..)));
            if n.kind != Kind::Custom {
                f.transformed(
                    Transform::scale(self.z, self.z)
                        .then(Transform::translate(b.x + 12. * self.z, b.y + 55. * self.z)),
                    |f| self.art.tile(f, n.kind),
                )??;
            }
            for slot in 0..n.inputs() {
                if ports
                    || !matches!(n.kind, Kind::Wave | Kind::Colors)
                    || self
                        .graph
                        .edges
                        .iter()
                        .any(|e| e.dst == index && e.slot == slot)
                {
                    let c = if n.kind == Kind::Blend && slot == 1 {
                        0xf18c63
                    } else if n.kind == Kind::Output {
                        0x9c61db
                    } else {
                        PURPLE
                    };
                    port(f, self.screen(n.port(Port::In(slot))), c, self.z);
                }
            }
            if ports || n.kind != Kind::Output || self.graph.edges.iter().any(|e| e.src == index) {
                port(
                    f,
                    self.screen(n.port(Port::Out)),
                    match n.kind {
                        Kind::Colors => 0xf18c63,
                        Kind::Blend => 0x9c61db,
                        _ => PURPLE,
                    },
                    self.z,
                );
            }
            Ok(())
        })?;
        Ok(())
    }
    fn paper(&self, f: &mut Frame<'_>) -> Result {
        let t = self.transform();
        let gap = 22. * self.z * 2f32.powf(-self.z.log2().round());
        let size = 4. * gap;
        f.tile_image(
            &self.art.grid,
            rect(
                self.origin.x.rem_euclid(size) - gap / 2.,
                self.origin.y.rem_euclid(size) - gap / 2.,
                size,
                size,
            ),
        )?;
        for (i, e) in self.graph.edges.iter().enumerate() {
            let selected = self.graph.selected == Selected::Edge(i);
            if !overlap(pad(t.bounds(e.hull()), 15.), f.dirty()) {
                continue;
            }
            let stops = match self.graph.nodes[e.src].kind {
                Kind::Colors => [stop(0., 0xf09c61), stop(1., 0xf07a99)],
                Kind::Blend => [stop(0., 0xb868ce), stop(1., 0x7858d8)],
                _ => [stop(0., 0x8174f5), stop(1., 0x5845dc)],
            };
            let [a, _, _, d] = e.points;
            let version = tag((
                2,
                e.src,
                e.dst,
                selected,
                self.z.to_bits(),
                e.points.map(|q| (q.x.to_bits(), q.y.to_bits())),
                self.graph.nodes[e.src].kind,
            ));
            f.plane(pad(t.bounds(e.path.bounds()), 8.), version, |f| {
                f.transformed(t, |f| -> Result {
                    if selected {
                        f.stroke_path(
                            &e.path,
                            Color::rgba(PURPLE, 29),
                            Stroke::new(9. / self.z).round(),
                        )?;
                    }
                    let end = if dist(a, d) < 0.01 {
                        add(d, p(1., 0.))
                    } else {
                        d
                    };
                    f.stroke_path(
                        &e.path,
                        Paint::Linear {
                            start: a,
                            end,
                            stops: &stops,
                        },
                        Stroke::new(if selected { 3.5 } else { 2.8 } / self.z).round(),
                    )
                })??;
                Ok(())
            })?;
        }
        if let Some(Drag::Wire(i, end)) = self.drag {
            let start = self.screen(self.graph.nodes[i].port(Port::Out));
            let dest = self.screen(end);
            let path = cubic([start, add(start, p(80., 0.)), sub(dest, p(80., 0.)), dest]);
            f.plane(pad(path.bounds(), 8.), 0, |f| {
                f.stroke_path(&path, PURPLE, Stroke::new(2.5).dashed(&[7., 5.], 0.))?;
                disk(f, dest, 5., PURPLE);
                Ok(())
            })?;
        }
        for (i, node) in self.graph.nodes.iter().enumerate() {
            self.node_paint(f, node, i)?;
        }
        if let Selected::Edge(i) = self.graph.selected {
            let e = &self.graph.edges[i];
            for (from, to) in [(0, 1), (3, 2)] {
                let a = self.screen(e.points[from]);
                let b = self.screen(e.points[to]);
                let r = union(rect(a.x, a.y, 0., 0.), rect(b.x, b.y, 0., 0.));
                f.plane(
                    pad(r, 11.),
                    tag((
                        3,
                        (b.x - a.x).to_bits(),
                        (b.y - a.y).to_bits(),
                        self.z.to_bits(),
                    )),
                    |f| {
                        let guide = path(|g| {
                            g.move_to(a).line_to(b);
                        });
                        f.stroke_path(&guide, 0x8d83eb, Stroke::new(1.5).dashed(&[4., 4.], 0.))?;
                        port(f, a, PURPLE, self.z);
                        disk(f, b, 8., 0xffffff);
                        disk(f, b, 6.5, PURPLE);
                        disk(f, b, 4., 0xffffff);
                        Ok(())
                    },
                )?;
            }
        }
        Ok(())
    }
}
fn symbol(f: &mut Frame<'_>, a: Action, q: Point, c: u32) -> Result {
    let pt = |x: f32, y: f32| add(q, p(x, y));
    let l = |f: &mut Frame<'_>, x, y, u, v| line(f, pt(x, y), pt(u, v), 1.75, c);
    match a {
        Action::Mode(Mode::Select) => {
            let cursor = path(|b| {
                b.move_to(pt(-7., -10.))
                    .line_to(pt(9., 0.))
                    .line_to(pt(2., 1.5))
                    .line_to(pt(-3., 9.))
                    .close();
            });
            f.fill_path(&cursor, c, RULE)?;
        }
        Action::Mode(Mode::Hand) => {
            let hand = path(|b| {
                b.move_to(pt(-6., 1.))
                    .line_to(pt(-6., -6.))
                    .quad_to(pt(-4.5, -9.), pt(-3., -6.))
                    .line_to(pt(-3., -1.))
                    .line_to(pt(-3., -8.))
                    .quad_to(pt(-1., -11.), pt(1., -8.))
                    .line_to(pt(1., -2.))
                    .line_to(pt(1., -6.5))
                    .quad_to(pt(3., -9.), pt(4.5, -6.5))
                    .line_to(pt(4.5, -1.))
                    .line_to(pt(4.5, -4.))
                    .quad_to(pt(8., -7.), pt(8., -2.))
                    .line_to(pt(8., 3.))
                    .quad_to(pt(7., 10.), pt(0., 9.))
                    .quad_to(pt(-4., 9.), pt(-6., 5.))
                    .line_to(pt(-10., 0.))
                    .quad_to(pt(-10., -3.), pt(-6., 1.))
                    .close();
            });
            f.stroke_path(&hand, c, Stroke::new(1.4).round())?;
        }
        Action::Mode(Mode::Wire) => {
            f.stroke_path(
                &cubic([pt(-8., 6.), pt(-8., -7.), pt(8., 7.), pt(8., -6.)]),
                c,
                Stroke::new(1.9),
            )?;
            for a in [pt(-8., 6.), pt(8., -6.)] {
                disk(f, a, 3.2, c);
                disk(f, a, 1.6, 0xffffff);
            }
        }
        Action::Undo | Action::Redo => {
            let k = if a == Action::Undo { 1. } else { -1. };
            l(f, -4. * k, -8., -9. * k, -3.);
            l(f, -9. * k, -3., -4. * k, 2.);
            let bend = path(|b| {
                b.move_to(pt(-8. * k, -3.))
                    .line_to(pt(3. * k, -3.))
                    .cubic_to(pt(11. * k, -3.), pt(11. * k, 7.), pt(3. * k, 7.))
                    .line_to(pt(-k, 7.));
            });
            f.stroke_path(&bend, c, Stroke::new(1.7).round())?;
        }
        Action::Delete => {
            l(f, -8., -5., 8., -5.);
            l(f, -2., -8., 2., -8.);
            l(f, -6., -4., -5., 8.);
            l(f, 6., -4., 5., 8.);
            l(f, -5., 8., 5., 8.);
            for x in [-2., 2.] {
                l(f, x, -1., x, 4.)
            }
        }
        Action::Zoom(k) => {
            l(f, -6., 0., 6., 0.);
            if k > 0 {
                l(f, 0., -6., 0., 6.)
            }
        }
        Action::Fit => {
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    l(f, x * 7., y * 7., x * 2., y * 7.);
                    l(f, x * 7., y * 7., x * 7., y * 2.);
                }
            }
        }
        _ => {}
    }
    Ok(())
}
impl Board {
    pub(super) fn paint(&self, f: &mut Frame<'_>) {
        if self.draw_board(f).is_err() {
            f.label(
                p(22., 88.),
                410.,
                "绘制失败，请检查图形后端",
                Text::new(15., 0xbc3650),
            );
        }
    }
    fn draw_board(&self, f: &mut Frame<'_>) -> Result {
        let w = self.view.width;
        let h = self.view.height;
        let page = rect(0., 0., w, h);
        if self.editing.is_some() {
            let r = self.field();
            let d = f.dirty();
            let safe = pad(r, 5.);
            if safe.contains(p(d.x, d.y)) && safe.contains(p(d.x + d.w, d.y + d.h)) {
                f.fill(d, 0xffffff, 0.);
                self.name.paint(f, r, "请输入名称", true, Theme::default());
                return Ok(());
            }
        }
        f.fill(f.dirty(), 0xf7f8fc, 0.);
        if overlap(self.area(), f.dirty()) {
            let mut result = Ok(());
            f.clipped(self.area(), |f| result = self.paper(f));
            result?;
        }
        for (header, region) in [
            (true, rect(0., 0., w, TOP)),
            (false, rect(0., h - 62., w, 62.)),
        ] {
            let version = tag((
                4,
                header,
                self.mode,
                self.space,
                self.hot,
                self.enabled(Action::Undo),
                self.enabled(Action::Redo),
                self.enabled(Action::Delete),
                self.enabled(Action::Reset),
                matches!(self.drag, Some(Drag::Wire(..))),
                if header {
                    0
                } else {
                    (self.z * 100.).round() as u32
                },
            ));
            if overlap(region, f.dirty()) {
                f.plane(region, version, |f| self.chrome(f, header))?;
            }
        }
        if self.editing.is_some() {
            f.overlay(page, INK, 0.22);
            let field = self.field();
            f.plane(rect(field.x - 24., field.y - 62., 396., 162.), 0, |f| {
                panel(
                    f,
                    rect(field.x - 22., field.y - 60., 392., 158.),
                    14.,
                    0xdadceb,
                    0xffffff,
                );
                f.label(
                    p(field.x, field.y - 40.),
                    220.,
                    "节点名称",
                    Text::new(17., INK).bold(),
                );
                self.name
                    .paint(f, field, "请输入名称", true, Theme::default());
                f.label(
                    p(field.x, field.y + 54.),
                    295.,
                    "回车保存    ·    Esc 取消",
                    Text::new(13., SUB),
                );
                Ok(())
            })?;
        }
        Ok(())
    }
    fn chrome(&self, f: &mut Frame<'_>, header: bool) -> Result {
        let w = self.view.width;
        let h = self.view.height;
        let items = tools(w, h);
        let middle = items[0].1.x;
        if header {
            f.fill(rect(0., 0., w, TOP), 0xffffff, 0.);
            f.fill(rect(0., TOP - 1., w, 1.), 0xe0e2eb, 0.);
            f.fill(rect(22., 16., 34., 34.), PURPLE, 10.);
            let logo = [(29., 27.), (34., 40.), (39., 30.), (44., 40.), (49., 27.)];
            for two in logo.windows(2) {
                line(
                    f,
                    p(two[0].0, two[0].1),
                    p(two[1].0, two[1].1),
                    2.7,
                    0xffffff,
                );
            }
            disk(f, p(39., 24.5), 1.7, 0xd7d1ff);
            f.label(p(66., 19.), 92., "WitchUI", Text::new(20., INK).bold());
            f.fill(rect(157., 22., 1., 21.), 0xe0e1ed, 0.);
            f.label(p(175., 22.), 85., "曲线画布", Text::new(15., 0x56586f));
            f.fill(rect(middle - 4., 11., 154., 44.), 0xf3f4f9, 12.);
        }
        if !header {
            panel(f, rect(20., h - 58., 136., 38.), 10., 0xdedfec, 0xffffff);
            panel(f, rect(164., h - 58., 40., 38.), 10., 0xdedfec, 0xffffff);
            let hint = if self.space || self.mode == Mode::Hand {
                "拖动画布平移   ·   滚轮缩放   ·   V 返回选择"
            } else if self.mode == Mode::Wire || matches!(self.drag, Some(Drag::Wire(..))) {
                "从节点拖向另一个节点建立连接   ·   V 返回选择"
            } else {
                match self.graph.selected {
                    Selected::Edge(_) => "拖动控制柄调整曲线   ·   拖动空白处平移   ·   滚轮缩放",
                    Selected::Node(_) => "双击节点重命名   ·   从右侧圆点拖出连线   ·   删除键移除",
                    _ => "拖动节点   ·   点击连线编辑曲线   ·   F 适应画布",
                }
            };
            let info = rect(216., h - 55., w - 368., 32.);
            f.fill(info, 0xf7f8fc, 7.);
            centered(f, info, hint, Text::new(13., SUB));
        }
        for (a, r) in items {
            if (r.y < TOP) != header || !overlap(f.dirty(), pad(r, 3.)) {
                continue;
            }
            let active = matches!(a,Action::Mode(m) if m==if self.space{Mode::Hand}else{self.mode});
            let hot = self.hot == Some(a);
            let enabled = self.enabled(a);
            let color = if !enabled {
                0xb7baca
            } else if active || hot {
                PURPLE
            } else {
                0x565a70
            };
            let q = p(r.x + r.w / 2., r.y + 17.);
            if active {
                panel(f, r, 8., 0xdedfec, 0xffffff)
            } else if hot && enabled {
                f.fill(r, 0xebeafd, 8.);
            }
            match a {
                Action::Add => {
                    f.fill(r, if hot { 0x513ecd } else { PURPLE }, 9.);
                    line(
                        f,
                        p(q.x - 33., q.y + 1.),
                        p(q.x - 21., q.y + 1.),
                        1.8,
                        0xffffff,
                    );
                    line(
                        f,
                        p(q.x - 27., q.y - 5.),
                        p(q.x - 27., q.y + 7.),
                        1.8,
                        0xffffff,
                    );
                    f.label(
                        p(q.x - 13., q.y - 9.),
                        66.,
                        "新节点",
                        Text::new(14., 0xffffff).bold(),
                    );
                }
                Action::Actual => centered(
                    f,
                    r,
                    &format!("{:.0}%", self.z * 100.),
                    Text::new(13., INK).bold(),
                ),
                Action::Reset => {
                    panel(
                        f,
                        pad(r, 2.),
                        10.,
                        0xdedfec,
                        if hot && enabled { 0xf2f0ff } else { 0xffffff },
                    );
                    centered(f, r, "重置曲线", Text::new(14., color));
                }
                _ => symbol(f, a, q, color)?,
            }
        }
        Ok(())
    }
}
