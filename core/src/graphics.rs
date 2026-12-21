//! Optional vector API. All coordinates are logical pixels, angles are radians.
//! Geometry is retained by the application. Native hosts consume command slices synchronously.
use crate::{Frame, Point, Rect, VectorFn};
use kurbo::{Affine, ParamCurveNearest, PathEl, Shape};
use std::{
    ffi::c_void,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform(Affine);
impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}
impl Transform {
    pub const IDENTITY: Self = Self(Affine::IDENTITY);
    pub fn translate(x: f32, y: f32) -> Self {
        Self(Affine::translate((x as f64, y as f64)))
    }
    pub fn scale(x: f32, y: f32) -> Self {
        Self(Affine::scale_non_uniform(x as f64, y as f64))
    }
    pub fn rotate(radians: f32) -> Self {
        Self(Affine::rotate(radians as f64))
    }
    /// Apply self first, followed by next.
    pub fn then(self, next: Self) -> Self {
        Self(next.0 * self.0)
    }
    pub fn map(self, p: Point) -> Point {
        point(self.0 * kp(p))
    }
    pub fn inverse(self) -> Option<Self> {
        let d = self.0.determinant();
        (d.is_finite() && d.abs() > 1e-12).then(|| Self(self.0.inverse()))
    }
    pub fn bounds(self, r: Rect) -> Rect {
        rect(self.0.transform_rect_bbox(kurbo::Rect::new(
            r.x as _,
            r.y as _,
            (r.x + r.w) as _,
            (r.y + r.h) as _,
        )))
    }
}
fn kp(p: Point) -> kurbo::Point {
    kurbo::Point::new(p.x as _, p.y as _)
}
fn point(p: kurbo::Point) -> Point {
    Point {
        x: p.x as _,
        y: p.y as _,
    }
}
fn rect(r: kurbo::Rect) -> Rect {
    Rect::new(r.x0 as _, r.y0 as _, r.width() as _, r.height() as _)
}
fn valid(p: Point) -> bool {
    p.x.is_finite() && p.y.is_finite()
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
struct Element {
    kind: u32,
    a: Point,
    b: Point,
    c: Point,
}
impl Element {
    fn kurbo(self) -> PathEl {
        match self.kind {
            0 => PathEl::MoveTo(kp(self.a)),
            1 => PathEl::LineTo(kp(self.a)),
            2 => PathEl::QuadTo(kp(self.a), kp(self.b)),
            3 => PathEl::CurveTo(kp(self.a), kp(self.b), kp(self.c)),
            _ => PathEl::ClosePath,
        }
    }
}
#[derive(Default)]
pub struct PathBuilder {
    elements: Vec<Element>,
}
impl PathBuilder {
    pub fn new() -> Self {
        Self::default()
    }
    fn add(&mut self, e: Element) -> &mut Self {
        assert!(
            valid(e.a) && valid(e.b) && valid(e.c),
            "non-finite path coordinate"
        );
        assert!(
            e.kind == 0 || self.elements.last().is_some_and(|s| s.kind != 4),
            "start a subpath with move_to"
        );
        self.elements.push(e);
        self
    }
    pub fn move_to(&mut self, p: Point) -> &mut Self {
        self.add(Element {
            kind: 0,
            a: p,
            ..Default::default()
        })
    }
    pub fn line_to(&mut self, p: Point) -> &mut Self {
        self.add(Element {
            kind: 1,
            a: p,
            ..Default::default()
        })
    }
    pub fn quad_to(&mut self, control: Point, end: Point) -> &mut Self {
        self.add(Element {
            kind: 2,
            a: control,
            b: end,
            ..Default::default()
        })
    }
    pub fn cubic_to(&mut self, a: Point, b: Point, end: Point) -> &mut Self {
        self.add(Element {
            kind: 3,
            a,
            b,
            c: end,
        })
    }
    pub fn close(&mut self) -> &mut Self {
        self.add(Element {
            kind: 4,
            ..Default::default()
        })
    }
    /// Starts a new elliptical arc. A full rotation is split into cubics.
    pub fn arc(&mut self, center: Point, rx: f32, ry: f32, start: f32, sweep: f32) -> &mut Self {
        assert!(
            valid(center)
                && rx > 0.
                && ry > 0.
                && rx.max(ry) <= 1e8
                && start.is_finite()
                && sweep.is_finite()
                && sweep.abs() <= std::f32::consts::TAU * 16.
        );
        self.move_to(Point {
            x: center.x + rx * start.cos(),
            y: center.y + ry * start.sin(),
        });
        if sweep != 0. {
            kurbo::Arc::new(
                kp(center),
                (rx as f64, ry as f64),
                start as _,
                sweep as _,
                0.,
            )
            .to_cubic_beziers(0.02, |a, b, c| {
                self.cubic_to(point(a), point(b), point(c));
            });
        }
        self
    }
    pub fn finish(self) -> Path {
        let mut bounds = kurbo::Rect::ZERO;
        if !self.elements.is_empty() {
            let bez: kurbo::BezPath = self.elements.iter().map(|e| e.kurbo()).collect();
            bounds = bez.bounding_box();
        }
        Path {
            elements: self.elements.into(),
            id: next_id(),
            bounds: rect(bounds),
        }
    }
}
fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}
/// Immutable, cheaply cloned path. Clones share the geometry and resource key.
#[derive(Clone, Debug)]
pub struct Path {
    elements: Arc<[Element]>,
    id: u64,
    bounds: Rect,
}
impl Path {
    pub fn bounds(&self) -> Rect {
        self.bounds
    }
    pub fn byte_len(&self) -> usize {
        std::mem::size_of_val(&*self.elements)
    }
    pub fn ellipse(r: Rect) -> Self {
        let mut b = PathBuilder::new();
        b.arc(
            Point {
                x: r.x + r.w / 2.,
                y: r.y + r.h / 2.,
            },
            r.w / 2.,
            r.h / 2.,
            0.,
            std::f32::consts::TAU,
        )
        .close();
        b.finish()
    }
    pub fn rectangle(r: Rect) -> Self {
        let mut b = PathBuilder::new();
        b.move_to(Point { x: r.x, y: r.y })
            .line_to(Point {
                x: r.x + r.w,
                y: r.y,
            })
            .line_to(Point {
                x: r.x + r.w,
                y: r.y + r.h,
            })
            .line_to(Point {
                x: r.x,
                y: r.y + r.h,
            })
            .close();
        b.finish()
    }
    /// Distance to the actual curve in screen units, including nonuniform scale.
    pub fn distance(&self, t: Transform, p: Point) -> f32 {
        if !valid(p) || t.inverse().is_none() {
            return f32::INFINITY;
        }
        kurbo::segments(self.elements.iter().map(|e| t.0 * e.kurbo()))
            .map(|s| s.nearest(kp(p), 0.01).distance_sq)
            .fold(f64::INFINITY, f64::min)
            .sqrt() as f32
    }
    pub fn contains(&self, t: Transform, p: Point, rule: FillRule) -> bool {
        let Some(inv) = t.inverse() else { return false };
        if !valid(p) {
            return false;
        }
        let mut bez = kurbo::BezPath::new();
        let mut active = false;
        for el in self.elements.iter() {
            if active && el.kind == 0 {
                bez.close_path();
            }
            active = el.kind != 4;
            bez.push(el.kurbo());
        }
        if active {
            bez.close_path()
        }
        let winding = bez.winding(kp(inv.map(p)));
        match rule {
            FillRule::NonZero => winding != 0,
            FillRule::EvenOdd => winding % 2 != 0,
        }
    }
}
#[repr(u32)]
#[derive(Clone, Copy, Debug, Default)]
pub enum FillRule {
    #[default]
    NonZero,
    EvenOdd,
}
#[repr(u32)]
#[derive(Clone, Copy, Debug, Default)]
pub enum Cap {
    #[default]
    Butt,
    Round,
    Square,
}
#[repr(u32)]
#[derive(Clone, Copy, Debug, Default)]
pub enum Join {
    #[default]
    Miter,
    Round,
    Bevel,
}
#[derive(Clone, Copy, Debug)]
pub struct Stroke<'a> {
    pub width: f32,
    pub cap: Cap,
    pub join: Join,
    pub dashes: &'a [f32],
    pub phase: f32,
    pub miter_limit: f32,
}
impl<'a> Stroke<'a> {
    pub fn new(width: f32) -> Self {
        Self {
            width,
            cap: Cap::Butt,
            join: Join::Miter,
            dashes: &[],
            phase: 0.,
            miter_limit: 4.,
        }
    }
    pub fn round(mut self) -> Self {
        self.cap = Cap::Round;
        self.join = Join::Round;
        self
    }
    pub fn dashed(mut self, pattern: &'a [f32], phase: f32) -> Self {
        self.dashes = pattern;
        self.phase = phase;
        self
    }
}
/// Unpremultiplied sRGB color packed as 0xRRGGBBAA.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Color(pub u32);
impl Color {
    pub const fn rgb(v: u32) -> Self {
        Self(v << 8 | 255)
    }
    pub const fn rgba(v: u32, a: u8) -> Self {
        Self(v << 8 | a as u32)
    }
}
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Stop {
    pub at: f32,
    pub color: Color,
}
impl Stop {
    pub const fn new(at: f32, color: Color) -> Self {
        Self { at, color }
    }
}
#[derive(Clone, Copy, Debug)]
pub enum Paint<'a> {
    Solid(Color),
    Linear {
        start: Point,
        end: Point,
        stops: &'a [Stop],
    },
    Radial {
        center: Point,
        radius: f32,
        stops: &'a [Stop],
    },
}
impl From<Color> for Paint<'_> {
    fn from(c: Color) -> Self {
        Self::Solid(c)
    }
}
impl From<u32> for Paint<'_> {
    fn from(c: u32) -> Self {
        Self::Solid(Color::rgb(c))
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DrawError {
    Unsupported,
    Invalid,
    Backend,
}
pub type Result<T = ()> = std::result::Result<T, DrawError>;
/// Checked immutable caller-decoded BGRA8 premultiplied pixels, top row first.
#[derive(Clone)]
pub struct Image {
    pixels: Arc<[u8]>,
    width: u32,
    height: u32,
    stride: u32,
    id: u64,
}
impl Image {
    pub fn bgra(width: u32, height: u32, stride: u32, bytes: Arc<[u8]>) -> Result<Self> {
        let n = (height as u64) * (stride as u64);
        if width == 0
            || height == 0
            || width > 16384
            || height > 16384
            || (stride as u64) < 4 * width as u64
            || n != bytes.len() as u64
            || n > 64 * 1024 * 1024
        {
            return Err(DrawError::Invalid);
        }
        Ok(Self {
            pixels: bytes,
            width,
            height,
            stride,
            id: next_id(),
        })
    }
    pub fn id(&self) -> u64 {
        self.id
    }
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
    pub fn stride(&self) -> u32 {
        self.stride
    }
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
    pub fn byte_len(&self) -> usize {
        self.pixels.len()
    }
}
#[repr(C)]
#[derive(Default)]
struct Command {
    op: u32,
    rule: u32,
    paint: u32,
    color: u32,
    id: u64,
    elems: *const Element,
    count: usize,
    stops: *const Stop,
    nstops: usize,
    a: Point,
    b: Point,
    radius: f32,
    width: f32,
    cap: u32,
    join: u32,
    miter: f32,
    phase: f32,
    dashes: *const f32,
    ndash: usize,
    matrix: [f32; 6],
    pixels: *const u8,
    pw: u32,
    ph: u32,
    stride: u32,
    dest: Rect,
}
const _: () = {
    assert!(std::mem::size_of::<Element>() == 28);
    assert!(std::mem::size_of::<Stop>() == 8);
    assert!(std::mem::size_of::<Command>() == 176);
};
impl Command {
    fn path(path: &Path, op: u32) -> Self {
        Self {
            op,
            id: path.id,
            elems: path.elements.as_ptr(),
            count: path.elements.len(),
            ..Default::default()
        }
    }
    fn brush(mut self, paint: Paint<'_>) -> Result<Self> {
        let stops = match paint {
            Paint::Solid(c) => {
                self.color = c.0;
                return Ok(self);
            }
            Paint::Linear { start, end, stops } if valid(start) && valid(end) && start != end => {
                self.paint = 1;
                self.a = start;
                self.b = end;
                stops
            }
            Paint::Radial {
                center,
                radius,
                stops,
            } if valid(center) && radius.is_finite() && radius > 0. => {
                self.paint = 2;
                self.a = center;
                self.radius = radius;
                stops
            }
            _ => return Err(DrawError::Invalid),
        };
        if !(2..=64).contains(&stops.len())
            || stops.iter().any(|s| !(0.0..=1.).contains(&s.at))
            || stops.windows(2).any(|p| p[0].at > p[1].at)
        {
            return Err(DrawError::Invalid);
        }
        self.stops = stops.as_ptr();
        self.nstops = stops.len();
        Ok(self)
    }
}
struct Restore(*mut c_void, VectorFn, u32);
impl Drop for Restore {
    fn drop(&mut self) {
        let cmd = Command {
            op: self.2,
            ..Default::default()
        };
        unsafe {
            (self.1)(self.0, std::ptr::from_ref(&cmd).cast());
        }
    }
}
impl Frame<'_> {
    /// # Safety
    /// Callback must implement native/vector.h for this surface and retain no borrowed pointers.
    pub unsafe fn with_vector(mut self, f: Option<VectorFn>) -> Self {
        self.painter = f;
        self
    }
    fn send_vector(&mut self, c: Command) -> Result {
        let send = self.painter.ok_or(DrawError::Unsupported)?;
        let status = unsafe { send(self.surface.ctx, std::ptr::from_ref(&c).cast()) };
        if status == 0 {
            Ok(())
        } else {
            Err(DrawError::Backend)
        }
    }
    pub fn fill_path<'a>(
        &mut self,
        path: &Path,
        paint: impl Into<Paint<'a>>,
        rule: FillRule,
    ) -> Result {
        if path.elements.is_empty() {
            return Ok(());
        }
        let mut c = Command::path(path, 1);
        c.rule = rule as u32;
        self.send_vector(c.brush(paint.into())?)
    }
    pub fn stroke_path<'a>(
        &mut self,
        path: &Path,
        paint: impl Into<Paint<'a>>,
        style: Stroke<'_>,
    ) -> Result {
        if path.elements.is_empty() {
            return Ok(());
        }
        if !style.width.is_finite()
            || style.width <= 0.
            || !style.miter_limit.is_finite()
            || style.miter_limit < 1.
            || !style.phase.is_finite()
            || style.dashes.len() > 64
            || !style.dashes.len().is_multiple_of(2)
            || style.dashes.iter().any(|n| !n.is_finite() || *n <= 0.)
        {
            return Err(DrawError::Invalid);
        }
        let mut c = Command::path(path, 2);
        c.width = style.width;
        c.miter = style.miter_limit;
        c.cap = style.cap as u32;
        c.join = style.join as u32;
        c.phase = style.phase;
        c.dashes = style.dashes.as_ptr();
        c.ndash = style.dashes.len();
        self.send_vector(c.brush(paint.into())?)
    }
    pub fn image(&mut self, img: &Image, dest: Rect) -> Result {
        self.send_image(img, dest, 7)
    }
    /// Repeat an immutable image in the current clip. Tile sets origin and tile dimensions.
    pub fn tile_image(&mut self, img: &Image, tile: Rect) -> Result {
        self.send_image(img, tile, 8)
    }
    fn send_image(&mut self, img: &Image, dest: Rect, op: u32) -> Result {
        if ![dest.x, dest.y, dest.w, dest.h]
            .iter()
            .all(|n| n.is_finite())
            || dest.w <= 0.
            || dest.h <= 0.
        {
            return Err(DrawError::Invalid);
        }
        self.send_vector(Command {
            op,
            id: img.id,
            pixels: img.pixels.as_ptr(),
            pw: img.width,
            ph: img.height,
            stride: img.stride,
            dest,
            ..Default::default()
        })
    }
    /// Top-level isolated paint in window coordinates. A nonzero version
    /// authorizes reuse when only position changes. Zero always repaints.
    /// The callback must have no externally observable side effects.
    pub fn plane(
        &mut self,
        bounds: Rect,
        version: u64,
        paint: impl FnOnce(&mut Self) -> Result,
    ) -> Result {
        self.scaled_plane(bounds, version, Point::default(), paint)
    }
    /// Like plane, with an optional backing size in logical points. Use for
    /// resolution-independent artwork. Never rasterized below destination size.
    pub fn scaled_plane(
        &mut self,
        bounds: Rect,
        version: u64,
        resolution: Point,
        paint: impl FnOnce(&mut Self) -> Result,
    ) -> Result {
        self.plane_impl(bounds, version, resolution, None, paint)
    }
    /// Cache the entire row but expose only its visible vertical slice.
    /// The immediate backend clips the same drawing in window coordinates.
    #[doc(hidden)]
    pub fn row_plane(
        &mut self,
        bounds: Rect,
        slice: Rect,
        version: u64,
        paint: impl FnOnce(&mut Self) -> Result,
    ) -> Result {
        if slice.w != bounds.w
            || slice.x != bounds.x
            || !slice.y.is_finite()
            || !slice.h.is_finite()
            || slice.y < bounds.y
            || slice.h <= 0.
            || slice.y + slice.h > bounds.y + bounds.h
        {
            return Err(DrawError::Invalid);
        }
        self.plane_impl(bounds, version, Point::default(), Some(slice), paint)
    }
    fn plane_impl(
        &mut self,
        bounds: Rect,
        version: u64,
        resolution: Point,
        slice: Option<Rect>,
        paint: impl FnOnce(&mut Self) -> Result,
    ) -> Result {
        #[cfg(not(target_os = "macos"))]
        let _ = version; // Immediate backends do not retain versioned surfaces.
        if !valid(resolution) {
            return Err(DrawError::Invalid);
        }
        if bounds.w <= 0. || bounds.h <= 0. {
            return Ok(());
        }
        if ![bounds.x, bounds.y, bounds.w, bounds.h]
            .iter()
            .all(|x| x.is_finite())
        {
            return Err(DrawError::Invalid);
        }
        #[cfg(target_os = "macos")]
        {
            let cmd = Command {
                op: 9,
                dest: bounds,
                id: version,
                a: resolution,
                b: slice.map_or(Point::default(), |r| Point { x: r.y, y: r.h }),
                ..Default::default()
            };
            let send = self.painter.ok_or(DrawError::Unsupported)?;
            match unsafe { send(self.surface.ctx, std::ptr::from_ref(&cmd).cast()) } {
                0 => {
                    let _restore = Restore(self.surface.ctx, send, 10);
                    return paint(self);
                }
                2 => return Ok(()),
                3 => {}
                _ => return Err(DrawError::Backend),
            }
        }
        let mut result = Ok(());
        self.clipped(slice.unwrap_or(bounds), |f| result = paint(f));
        result
    }
    /// An isolated bounded group. Composite the flattened result exactly once.
    pub fn opacity_group<T>(
        &mut self,
        rect: Rect,
        opacity: f32,
        paint: impl FnOnce(&mut Self) -> T,
    ) -> Result<T> {
        if ![rect.x, rect.y, rect.w, rect.h]
            .iter()
            .all(|n| n.is_finite())
            || rect.w <= 0.
            || rect.h <= 0.
            || !(0.0..=1.0).contains(&opacity)
            || rect.w * rect.h * self.viewport().scale.powi(2) > 4_194_304.
        {
            return Err(DrawError::Invalid);
        }
        self.send_vector(Command {
            op: 11,
            dest: rect,
            width: opacity,
            ..Default::default()
        })?;
        let _restore = Restore(self.surface.ctx, self.painter.unwrap(), 12);
        Ok(paint(self))
    }
    pub fn transformed<T>(&mut self, t: Transform, draw: impl FnOnce(&mut Self) -> T) -> Result<T> {
        let matrix = t.0.as_coeffs().map(|n| n as f32);
        if t.inverse().is_none() || !matrix.iter().all(|x| x.is_finite()) {
            return Err(DrawError::Invalid);
        }
        self.send_vector(Command {
            op: 3,
            matrix,
            ..Default::default()
        })?;
        let _restore = Restore(self.surface.ctx, self.painter.unwrap(), 4);
        Ok(draw(self))
    }
    pub fn clip_path<T>(
        &mut self,
        path: &Path,
        rule: FillRule,
        draw: impl FnOnce(&mut Self) -> T,
    ) -> Result<T> {
        if path.elements.is_empty() {
            return Err(DrawError::Invalid);
        }
        let mut c = Command::path(path, 5);
        c.rule = rule as u32;
        self.send_vector(c)?;
        let _restore = Restore(self.surface.ctx, self.painter.unwrap(), 6);
        Ok(draw(self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(x: f32, y: f32) -> Point {
        Point { x, y }
    }
    #[test]
    fn matrix_order_and_singular_hit() {
        let t = Transform::scale(2., 3.)
            .then(Transform::rotate(std::f32::consts::FRAC_PI_2))
            .then(Transform::translate(10., 20.));
        let a = t.map(p(2., 1.));
        assert!((a.x - 7.).abs() < 0.001 && (a.y - 24.).abs() < 0.001);
        let b = t.inverse().unwrap().map(a);
        assert!((b.x - 2.).abs() < 0.001);
        let path = Path::ellipse(Rect::new(0., 0., 10., 8.));
        assert!(path.contains(t, t.map(p(4., 4.)), FillRule::EvenOdd));
        assert!(!path.contains(Transform::scale(0., 1.), p(0., 1.), FillRule::NonZero));
    }
    #[test]
    fn winding_and_bounds() {
        let mut b = PathBuilder::new();
        for d in [0., 3.] {
            b.move_to(p(d, d))
                .line_to(p(10. - d, d))
                .line_to(p(10. - d, 10. - d))
                .line_to(p(d, 10. - d))
                .close();
        }
        let s = b.finish();
        assert!(s.contains(Transform::IDENTITY, p(5., 5.), FillRule::NonZero));
        assert!(!s.contains(Transform::IDENTITY, p(5., 5.), FillRule::EvenOdd));
        assert_eq!(s.bounds(), Rect::new(0., 0., 10., 10.));
    }
    #[test]
    fn distance_to_scaled_curves() {
        let mut b = PathBuilder::new();
        b.move_to(p(0., 0.)).quad_to(p(1., 2.), p(2., 0.)).cubic_to(
            p(2., 2.),
            p(4., 2.),
            p(4., 0.),
        );
        let path = b.finish();
        let t = Transform::scale(10., 5.);
        assert!(path.distance(t, p(10., 5.)) < 0.01);
        assert!(path.distance(t, p(30., 7.5)) < 0.01);
        assert!((path.distance(t, p(30., 12.5)) - 5.).abs() < 0.01);
    }
    #[test]
    fn image_sizes_checked() {
        assert!(Image::bgra(1, 1, 3, vec![0; 3].into()).is_err());
        assert!(Image::bgra(1, 2, u32::MAX, vec![1].into()).is_err());
        assert!(Image::bgra(1, 1, 4, vec![0; 4].into()).is_ok());
    }
    #[test]
    fn row_slice_validates_the_visible_bounds_and_balances_clips() {
        unsafe extern "C" fn paint(ctx: *mut c_void, draw: &mut crate::raw::Draw) {
            unsafe { &mut *ctx.cast::<Vec<i32>>() }.push(draw.op);
        }
        unsafe extern "C" fn fallback(_: *mut c_void, command: *const c_void) -> i32 {
            let request = unsafe { &*command.cast::<Command>() };
            assert_eq!(request.op, 9);
            assert_eq!(request.b, p(0., 37.));
            3
        }
        let mut calls = Vec::<i32>::new();
        let target = unsafe {
            crate::raw::Surface::new(std::ptr::from_mut(&mut calls).cast(), paint, 0., 0.)
        };
        let mut caret = Rect::default();
        let mut f = unsafe {
            Frame::new(&target, crate::Viewport::default(), &mut caret).with_vector(Some(fallback))
        };
        let row = Rect::new(0., -20., 500., 57.);
        for invalid in [
            Rect::new(1., 0., 500., 37.),
            Rect::new(0., -21., 500., 1.),
            Rect::new(0., 0., 500., 38.),
            Rect::new(0., f32::NAN, 500., 37.),
        ] {
            let result = f.row_plane(row, invalid, 1, |_| panic!("invalid row was drawn"));
            assert_eq!(result, Err(DrawError::Invalid));
        }
        f.row_plane(row, Rect::new(0., 0., 500., 37.), 1, |pass| {
            pass.fill(row, 0xff0000, 0.);
            Ok(())
        })
        .unwrap();
        assert_eq!(calls, [4, 1, 5]);
    }
    #[test]
    fn recording_backend_checks_scopes_and_bad_commands() {
        unsafe extern "C" fn record(ctx: *mut c_void, c: *const c_void) -> i32 {
            unsafe {
                (*ctx.cast::<Vec<u32>>()).push((*c.cast::<Command>()).op);
            }
            0
        }
        unsafe extern "C" fn noop(_: *mut c_void, _: &mut crate::raw::Draw) {}
        let mut ops = Vec::<u32>::new();
        let surface =
            unsafe { crate::raw::Surface::new(std::ptr::from_mut(&mut ops).cast(), noop, 0., 0.) };
        let mut caret = Rect::default();
        let mut f = unsafe {
            Frame::new(&surface, crate::Viewport::default(), &mut caret).with_vector(Some(record))
        };
        let path = Path::rectangle(Rect::new(1., 2., 3., 4.));
        let gradient = Paint::Linear {
            start: p(0., 0.),
            end: p(1., 1.),
            stops: &[],
        };
        assert_eq!(
            f.fill_path(&path, gradient, FillRule::NonZero),
            Err(DrawError::Invalid)
        );
        assert!(
            f.stroke_path(&path, 0, Stroke::new(1.).dashed(&[0., 1.], 0.))
                .is_err()
        );
        let result = f
            .transformed(Transform::translate(1., 3.), |f| {
                f.clip_path(&path, FillRule::EvenOdd, |f| {
                    f.fill_path(&path, 0xff0000, FillRule::NonZero).unwrap();
                    f.stroke_path(&path, 0, Stroke::new(2.)).unwrap();
                    42
                })
            })
            .unwrap()
            .unwrap();
        assert_eq!(result, 42);
        assert_eq!(ops, [3, 5, 1, 2, 6, 4]);
    }
}
