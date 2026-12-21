//! Interactive M2 layer inspector. All assets are local; imports stay in memory.
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use std::{io::Read, path::Path};
use witchui::{
    assets::{self, Budget, Error, ImageCache, Loader},
    effects::{self, Blend, Layer},
    graphics::{Color, Image},
    widgets::*,
    *,
};
mod paint;
const SAMPLE: &[u8] = include_bytes!("assets/valley.png");
const OPEN: u32 = 1;
const RESET: u32 = 2;
const ORIGINAL: u32 = 3;
const SHOW: u32 = 4;
const SHADOW: u32 = 5;
const UP: u32 = 6;
const DOWN: u32 = 7;
const FIT: u32 = 8;
const MASK: u32 = 9;
const ICON: u32 = 10;
const MIX: u32 = 20;
const SLIDER: u32 = 30;
const STICKER: u32 = 40;
const SIDE: f32 = 316.;
const TOP: f32 = 68.;
const MARKS: [&str; 5] = [
    r#"<circle cx="50" cy="50" r="43" stroke="currentColor" stroke-width="3" fill="none"/><path d="M50 3L58 41L86 50L58 59L50 97L42 59L14 50L42 41Z M27 27L45 37L37 45ZM73 27L63 45L55 37ZM73 73L55 63L63 55ZM27 73L37 55L45 63Z"/>"#,
    r#"<path d="M50 3L61 35L96 36L68 57L78 92L50 71L22 92L32 57L4 36L39 35Z"/>"#,
    r#"<path d="M4 83L33 27L43 45L59 12L97 83ZM44 64L60 53L72 62L59 33Z" fill-rule="evenodd"/>"#,
    r#"<path d="M76 14C35 25 54 53 32 58C21 60 14 53 9 47C11 70 31 91 59 89C81 87 94 69 96 47C83 58 78 58 72 53C60 42 57 27 76 14Z"/>"#,
    r#"<path d="M49 89C42 81 5 58 5 34C5 10 35 5 50 24C66 5 95 10 95 34C95 58 58 82 49 89Z"/>"#,
];
fn icon(i: usize, size: u32, tint: &str) -> Image {
    let src = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100" fill="{tint}" color="{tint}">{}</svg>"#,
        MARKS[i]
    );
    assets::svg(src.as_bytes(), size, size, Budget::default()).expect("embedded SVG")
}
fn read(path: &Path) -> assets::Result<Image> {
    let b = Budget::default();
    let f = std::fs::File::open(path).map_err(|_| Error::Io)?;
    if !f
        .metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= b.encoded as u64)
    {
        return Err(Error::Limit);
    }
    let mut bytes = vec![];
    f.take((b.encoded + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Io)?;
    if path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("svg"))
    {
        assets::svg(&bytes, 124, 124, b)
    } else {
        assets::decode(&bytes, 768, b)
    }
}
fn rounded(w: u32, h: u32, r: u32) -> Image {
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    let r = r as f32;
    for y in 0..h {
        for x in 0..w {
            let dx = (r - (x.min(w - 1 - x) as f32 + 0.5)).max(0.);
            let dy = (r - (y.min(h - 1 - y) as f32 + 0.5)).max(0.);
            let a = ((r + 0.5 - dx.hypot(dy)).clamp(0., 1.) * 255.) as u8;
            rgba.extend_from_slice(&[a; 4]);
        }
    }
    Image::bgra(w, h, w * 4, rgba.into()).unwrap()
}
fn p(x: f32, y: f32) -> Point {
    Point { x, y }
}
fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w, h)
}
fn center(a: Rect) -> Point {
    p(a.x + a.w / 2., a.y + a.h / 2.)
}

struct Studio {
    id: WindowId,
    view: Viewport,
    controls: Controls,
    load: Loader,
    loading: bool,
    importing_mark: bool,
    status: String,
    base: Image,
    mark: Image,
    icons: [Image; 5],
    preview: Image,
    mask: Image,
    shadow: Image,
    softened: Option<(u32, Image)>,
    cache: ImageCache<(u64, u32)>,
    index: usize,
    mode: usize,
    values: [u32; 3],
    show: bool,
    masked: bool,
    shade: bool,
    compare: bool,
    zoom: f32,
    pan: Point,
    anchor: Point,
    drag: Option<(Point, Point, bool)>,
    last_shadow: Option<(u64, u32)>,
    need_render: bool,
}
impl Studio {
    fn new(id: WindowId) -> Self {
        let img = assets::decode(SAMPLE, 576, Budget::default()).expect("sample");
        let mut s = Self {
            id,
            view: Viewport::default(),
            controls: Controls::default(),
            load: Loader::default(),
            loading: false,
            importing_mark: false,
            base: img.clone(),
            preview: img.clone(),
            mark: icon(0, 105, "#fffbda"),
            icons: std::array::from_fn(|i| icon(i, 52, "#5146ba")),
            shadow: img,
            mask: rounded(576, 384, 18),
            softened: None,
            cache: ImageCache::new(4, 2 * 1024 * 1024),
            index: 0,
            mode: 0,
            values: [94, 0, 6],
            show: true,
            masked: true,
            shade: true,
            compare: false,
            zoom: 1.,
            pan: p(0., 0.),
            anchor: p(0.21, 0.31),
            drag: None,
            last_shadow: None,
            need_render: true,

            status: "valley.png".into(),
        };
        s.changed();
        s
    }
    fn changed(&mut self) {
        self.compare = false;
        self.need_render = true;
    }
    fn import(&mut self, path: &str) {
        let file = Path::new(path).to_path_buf();
        self.importing_mark = file
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("svg"));
        self.status = file
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .chars()
            .take(34)
            .collect();
        self.loading = true;
        if self
            .load
            .submit(move || read(&file), self.id.notifier())
            .is_err()
        {
            self.loading = false;
            self.status = "无法启动解码任务".into();
        }
    }
    fn recalc(&mut self) -> assets::Result<()> {
        let budget = Budget::default();
        let (w, h) = (self.base.width(), self.base.height());
        let blur = self.values[1];
        let key = (self.base.id(), blur);
        if self.softened.as_ref().is_none_or(|(a, _)| *a != blur) {
            let img = if let Some(v) = self.cache.get(&key) {
                v
            } else {
                let v = effects::blur(&self.base, blur, budget)?;
                if blur > 0 {
                    self.cache.insert(key, v.clone());
                }
                v
            };
            self.softened = Some((blur, img));
        }
        let img = &self.softened.as_ref().unwrap().1;
        let (x, y) = self.mark_position();
        let blend = [Blend::Normal, Blend::Multiply, Blend::Screen][self.mode];
        let mut overlay = Layer::new(&self.mark)
            .at(x, y)
            .opacity((self.values[0] * 255 / 100) as u8)
            .blend(blend);
        if !self.show {
            overlay.opacity = 0
        }
        // Mask the entire flattened group so a mark cannot leak through a corner.
        self.preview = effects::compose_masked(
            w,
            h,
            &[Layer::new(img), overlay],
            self.masked.then_some(&self.mask),
            budget,
        )?;
        let radius = self.values[2];
        let shadow_key = (
            if self.masked {
                self.mask.id()
            } else {
                self.base.id()
            },
            radius,
        );
        if self.shade && self.last_shadow != Some(shadow_key) {
            self.shadow = effects::shadow(
                if self.masked { &self.mask } else { &self.base },
                radius,
                Color::rgba(0x181531, 100),
                budget,
            )?;
            self.last_shadow = Some(shadow_key)
        }

        Ok(())
    }
    fn mark_position(&self) -> (i32, i32) {
        (
            (self.anchor.x * self.base.width() as f32 - self.mark.width() as f32 / 2.).round()
                as i32,
            (self.anchor.y * self.base.height() as f32 - self.mark.height() as f32 / 2.).round()
                as i32,
        )
    }
    fn card(&self) -> Rect {
        let (w, h) = (self.base.width() as f32, self.base.height() as f32);
        let space = self.view.width - SIDE;
        let scale = ((space - 110.) / w)
            .min((self.view.height - 246.) / h)
            .min(1.35)
            * self.zoom;
        r(
            (space - w * scale) / 2. + self.pan.x,
            (self.view.height + TOP - 30. - h * scale) / 2. + self.pan.y,
            w * scale,
            h * scale,
        )
    }
    fn control(&self, id: u32) -> Rect {
        let w = self.view.width;
        let h = self.view.height;
        let x = w - SIDE + 24.;
        let width = SIDE - 48.;
        match id {
            OPEN => r(w - 154., 16., 130., 36.),
            RESET => r(w - 242., 16., 76., 36.),
            ORIGINAL => r(w - SIDE - 132., h - 58., 108., 36.),
            SHOW => r(x, 129., width, 34.),
            MASK => r(x, 170., width, 34.),
            SHADOW => r(x, 521., width, 34.),
            DOWN => r(24., h - 58., 34., 34.),
            UP => r(124., h - 58., 34., 34.),
            FIT => r(58., h - 58., 66., 34.),
            10..=14 => r(x + ((id - ICON) * 55) as f32, 253., 48., 48.),
            20..=22 => r(x + (id - MIX) as f32 * 90., 350., 86., 33.),
            30..=32 => r(x, [421., 488., 588.][(id - SLIDER) as usize], width, 26.),
            STICKER => self.card(),
            _ => Rect::default(),
        }
    }
    fn slider(&mut self, i: usize, x: f32) {
        let area = self.control(SLIDER + i as u32);
        let v = (((x - area.x) / area.w).clamp(0., 1.) * [100., 10., 12.][i]).round() as u32;
        if self.values[i] != v {
            self.values[i] = v;
            self.changed();
        }
    }
    fn zoom_by(&mut self, at: Point, factor: f32) {
        let before = center(self.card());
        let old = self.zoom;
        self.zoom = (self.zoom * factor).clamp(0.4, 2.2);
        let k = 1. - self.zoom / old;
        self.pan.x += (at.x - before.x) * k;
        self.pan.y += (at.y - before.y) * k;
    }
    fn click(&mut self, id: u32) {
        match id {
            OPEN => {
                self.id.pick_image();
            }
            RESET => {
                *self = Self::new(self.id);
            }
            ORIGINAL => self.compare = !self.compare,
            SHOW => {
                self.show = !self.show;
                self.changed()
            }
            MASK => {
                self.masked = !self.masked;
                self.changed()
            }
            SHADOW => {
                self.shade = !self.shade;
                self.changed()
            }
            FIT => {
                self.zoom = 1.;
                self.pan = p(0., 0.);
            }
            UP | DOWN => self.zoom_by(center(self.card()), if id == UP { 1.2 } else { 1. / 1.2 }),
            10..=14 => {
                self.index = (id - ICON) as usize;
                self.show = true;
                self.mark = icon(
                    self.index,
                    105,
                    ["#fffbda", "#ffad54", "#eceaff", "#8bddff", "#f36c80"][self.index],
                );
                self.changed()
            }
            20..=22 => {
                self.mode = (id - MIX) as usize;
                self.changed()
            }
            _ => {}
        }
    }
}
impl App for Studio {
    fn retained_planes(&self) -> bool {
        true
    }
    fn trim(&mut self) {
        self.cache.clear();
        self.softened = None;
    }
    fn event(&mut self, e: Event<'_>) -> Update {
        match e {
            Event::OpenFile(path) => {
                self.import(path);
                return Update::Redraw;
            }
            Event::Resize(v) => {
                self.view = v;
                return Update::Redraw;
            }
            Event::Scroll { at, delta, .. } if at.x < self.view.width - SIDE && at.y > TOP => {
                self.zoom_by(at, (-delta.y * 0.004).exp());
                return Update::Redraw;
            }
            Event::Magnify { at, factor } => {
                self.zoom_by(at, factor);
                return Update::Redraw;
            }
            Event::Focus(false)
            | Event::Pointer {
                phase: Pointer::Cancel,
                ..
            } => self.drag = None,
            Event::Key {
                key: Key::Escape,
                pressed: true,
                ..
            } => {
                self.load.cancel();
                if self.loading {
                    self.status = "已取消".into();
                }
                self.loading = false;
                self.drag = None;
                self.controls.pressed = None;
                return Update::Redraw;
            }
            _ => {}
        }
        let ids = [
            STICKER, OPEN, RESET, ORIGINAL, DOWN, FIT, UP, SHOW, MASK, 10, 11, 12, 13, 14, 20, 21,
            22, 30, 31, SHADOW, 32,
        ];
        let targets =
            ids.map(|id| Target::new(id, self.control(id)).enabled(id != 32 || self.shade));
        let reply = self.controls.handle(e, &targets);
        if let Event::Pointer { phase, at, .. } = e {
            if matches!(phase, Pointer::Down | Pointer::Drag) {
                if let Some(k @ 30..=32) = self.controls.pressed {
                    self.slider((k - 30) as usize, at.x);
                    return Update::Redraw;
                }
                if self.controls.pressed == Some(STICKER) {
                    let card = self.card();
                    let scale = card.w / self.base.width() as f32;
                    if phase == Pointer::Down {
                        let (x, y) = self.mark_position();
                        let badge = r(
                            card.x + x as f32 * scale,
                            card.y + y as f32 * scale,
                            self.mark.width() as f32 * scale,
                            self.mark.height() as f32 * scale,
                        );
                        let move_icon = badge.contains(at) && self.show && !self.compare;
                        self.drag = Some((
                            at,
                            if move_icon { self.anchor } else { self.pan },
                            move_icon,
                        ));
                    } else if let Some((start, old, move_icon)) = self.drag {
                        if !move_icon {
                            self.pan = p(
                                (old.x + at.x - start.x).clamp(-card.w / 2., card.w / 2.),
                                (old.y + at.y - start.y).clamp(-card.h / 2., card.h / 2.),
                            );
                        } else {
                            self.anchor = p(
                                (old.x + (at.x - start.x) / card.w).clamp(0., 1.),
                                (old.y + (at.y - start.y) / card.h).clamp(0., 1.),
                            );
                            self.changed()
                        }
                        return Update::Redraw;
                    }
                }
            } else if phase == Pointer::Up {
                self.drag = None
            }
        }
        if let Some(id) = reply.clicked {
            self.click(id)
        }
        if reply.redraw {
            Update::Redraw
        } else {
            Update::Idle
        }
    }
    fn prepare(&mut self, f: &Frame<'_>) {
        self.view = f.viewport();
        if let Some(result) = self.load.take() {
            self.loading = false;
            match result {
                Ok(image) => {
                    if self.importing_mark {
                        self.mark = image;
                        self.index = 5;
                        self.show = true;
                        self.anchor = p(0.5, 0.5);
                    } else {
                        self.mask = rounded(
                            image.width(),
                            image.height(),
                            18.min(image.width().min(image.height()) / 2),
                        );
                        self.base = image;
                        self.softened = None;
                        self.cache.clear();
                        self.pan = Point::default();
                        self.zoom = 1.;
                    }
                    self.changed()
                }
                Err(Error::Limit) => self.status = "图片过大，已保留原图".into(),
                Err(_) => self.status = "无法读取或格式不支持".into(),
            }
        }
        if self.need_render {
            self.need_render = false;
            if self.recalc().is_err() {
                self.status = "超出合成预算".into();
            }
        }
    }
    fn draw(&mut self, f: &mut Frame<'_>) {
        if let Err(e) = self.paint(f) {
            eprintln!("Drawing failed {e:?}")
        }
    }
}
fn main() -> std::io::Result<()> {
    run_windows(
        Window::new("WitchUI · 图层实验室", 1080., 722.).minimum(850., 670.),
        Limits::default(),
        Studio::new,
    )
}
