//! Premultiplied BGRA8 in sRGB. Effects are explicit, reusable resources,
//! never automatically recomputed during painting or camera movement.
use crate::{
    assets::{Budget, Error, Result},
    graphics::{Color, Image},
};

#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub enum Blend {
    #[default]
    Normal,
    Multiply,
    Screen,
}
#[derive(Clone, Copy)]
pub struct Layer<'a> {
    pub image: &'a Image,
    pub x: i32,
    pub y: i32,
    pub opacity: u8,
    pub blend: Blend,
    pub mask: Option<&'a Image>,
}
impl<'a> Layer<'a> {
    pub fn new(image: &'a Image) -> Self {
        Self {
            image,
            x: 0,
            y: 0,
            opacity: 255,
            blend: Blend::Normal,
            mask: None,
        }
    }
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.x = x;
        self.y = y;
        self
    }
    pub fn opacity(mut self, a: u8) -> Self {
        self.opacity = a;
        self
    }
    pub fn blend(mut self, mode: Blend) -> Self {
        self.blend = mode;
        self
    }
    pub fn mask(mut self, m: &'a Image) -> Self {
        self.mask = Some(m);
        self
    }
}

fn mul(a: u32, b: u32) -> u32 {
    (a * b + 127) / 255
}
fn image(w: u32, h: u32, v: Vec<u8>) -> Result<Image> {
    Image::bgra(w, h, w * 4, v.into()).map_err(|_| Error::Invalid)
}
/// Composite from back to front. A mask is aligned to the unshifted source.
/// Pass the resulting image as a Layer to isolate a whole group's opacity.
pub fn compose(w: u32, h: u32, layers: &[Layer<'_>], budget: Budget) -> Result<Image> {
    compose_masked(w, h, layers, None, budget)
}
/// Apply a final alpha mask in place, after flattening. This avoids allocating
/// a second complete intermediate for a rounded card or clipped group.
pub fn compose_masked(
    w: u32,
    h: u32,
    layers: &[Layer<'_>],
    mask: Option<&Image>,
    budget: Budget,
) -> Result<Image> {
    let n = budget.bytes(w, h)?;
    if let Some(m) = mask
        && (m.width() != w || m.height() != h)
    {
        return Err(Error::Invalid);
    }
    let mut out = vec![0u8; n];
    for (index, layer) in layers.iter().enumerate() {
        let im = layer.image;
        if let Some(m) = layer.mask
            && (m.width() != im.width() || m.height() != im.height())
        {
            return Err(Error::Invalid);
        }
        if layer.opacity == 0 {
            continue;
        }
        let x0 = layer.x.clamp(0, w as i32) as usize;
        let y0 = layer.y.clamp(0, h as i32) as usize;
        let x1 = layer.x.saturating_add(im.width() as i32).clamp(0, w as i32) as usize;
        let y1 = layer
            .y
            .saturating_add(im.height() as i32)
            .clamp(0, h as i32) as usize;
        if x1 <= x0 || y1 <= y0 {
            continue;
        }
        if index == 0
            && layer.mask.is_none()
            && layer.opacity == 255
            && layer.x == 0
            && layer.y == 0
            && im.width() == w
            && im.height() == h
            && im.stride() == w * 4
        {
            out.copy_from_slice(im.pixels());
            continue;
        }
        for y in y0..y1 {
            let sy = (y as i32 - layer.y) as usize;
            for x in x0..x1 {
                let sx = (x as i32 - layer.x) as usize;
                let pos = sy * im.stride() as usize + sx * 4;
                let src = &im.pixels()[pos..pos + 4];
                let dst = &mut out[(y * w as usize + x) * 4..][..4];
                let coverage = mul(
                    layer.opacity as u32,
                    layer.mask.map_or(255, |m| {
                        m.pixels()[sy * m.stride() as usize + sx * 4 + 3] as u32
                    }),
                );
                let sa = mul(src[3] as u32, coverage);
                if sa == 0 {
                    continue;
                }
                let da = dst[3] as u32;
                let alpha = sa + mul(da, 255 - sa);
                for k in 0..3 {
                    let a = mul(src[k] as u32, coverage).min(sa);
                    let b = dst[k] as u32;
                    let v = match layer.blend {
                        Blend::Normal => a + mul(b, 255 - sa),
                        Blend::Multiply => (a * b + a * (255 - da) + b * (255 - sa) + 127) / 255,
                        Blend::Screen => a + b - mul(a, b),
                    };
                    dst[k] = v.min(alpha) as u8;
                }
                dst[3] = alpha as u8;
            }
        }
    }
    if let Some(m) = mask {
        for (row, source) in out
            .chunks_exact_mut(w as usize * 4)
            .zip(m.pixels().chunks_exact(m.stride() as usize))
        {
            for (pixel, a) in row
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(source.iter().skip(3).step_by(4))
            {
                if *a == 255 {
                    continue;
                }
                for c in pixel {
                    *c = mul(*c as u32, *a as u32) as u8;
                }
            }
        }
    }
    image(w, h, out)
}

/// Sliding box filter, two dimensions, three passes. Extend at image edges.
/// Each tile has a halo of three radii, so changing the scratch budget does
/// not change the result. Output storage has a separate pixel budget.
fn sweep(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize, vertical: bool) {
    let (lines, len, stride, step) = if vertical {
        (w, h, 4, w * 4)
    } else {
        (h, w, w * 4, 4)
    };
    let count = (2 * r + 1) as u32;
    for line in 0..lines {
        let base = line * stride;
        let mut sum = [0u32; 4];
        for (k, s) in sum.iter_mut().enumerate() {
            *s = src[base + k] as u32 * (r + 1) as u32;
        }
        for i in 1..=r {
            let j = base + i.min(len - 1) * step;
            for k in 0..4 {
                sum[k] += src[j + k] as u32;
            }
        }
        for i in 0..len {
            let j = base + i * step;
            let old = base + i.saturating_sub(r) * step;
            let next = base + (i + r + 1).min(len - 1) * step;
            for k in 0..4 {
                dst[j + k] = ((sum[k] + count / 2) / count) as u8;
                sum[k] = sum[k] + src[next + k] as u32 - src[old + k] as u32;
            }
        }
    }
}
pub fn blur(input: &Image, radius: u32, budget: Budget) -> Result<Image> {
    let n = budget.bytes(input.width(), input.height())?;
    if radius == 0 {
        return Ok(input.clone());
    }
    if radius > 64 {
        return Err(Error::Limit);
    }
    let (w, h, r) = (
        input.width() as usize,
        input.height() as usize,
        radius as usize,
    );
    let halo = 3 * r;
    let side = (budget.scratch / 8).isqrt().min(1024);
    let tile = if w <= side && h <= side {
        side
    } else {
        side.saturating_sub(halo * 2)
    };
    if tile == 0 || (tile < 8 && tile < w.max(h)) {
        return Err(Error::Limit);
    }
    let len = w.min(side) * h.min(side) * 4;
    let mut a = vec![0; len];
    let mut b = vec![0; len];
    let mut out = vec![0; n];
    for y in (0..h).step_by(tile) {
        for x in (0..w).step_by(tile) {
            let (x0, y0) = (x.saturating_sub(halo), y.saturating_sub(halo));
            let (x1, y1) = ((x + tile + halo).min(w), (y + tile + halo).min(h));
            let (tw, th) = (x1 - x0, y1 - y0);
            for row in y0..y1 {
                let i = row * input.stride() as usize + x0 * 4;
                let j = (row - y0) * tw * 4;
                a[j..j + tw * 4].copy_from_slice(&input.pixels()[i..i + tw * 4]);
            }
            for _ in 0..3 {
                sweep(&a, &mut b, tw, th, r, false);
                sweep(&b, &mut a, tw, th, r, true);
            }
            let width = (w - x).min(tile) * 4;
            for row in y..(y + tile).min(h) {
                let i = ((row - y0) * tw + x - x0) * 4;
                let j = (row * w + x) * 4;
                out[j..j + width].copy_from_slice(&a[i..i + width]);
            }
        }
    }
    image(input.width(), input.height(), out)
}

/// Returns a tinted shadow only. Position it at (dx - 3r, dy - 3r)
/// underneath the original. The transparent padding preserves the soft edge.
pub fn shadow(input: &Image, radius: u32, color: Color, budget: Budget) -> Result<Image> {
    if radius > 64 {
        return Err(Error::Limit);
    }
    let pad = radius * 3;
    let (w, h) = (input.width() + 2 * pad, input.height() + 2 * pad);
    let mut out = vec![0u8; budget.bytes(w, h)?];
    let [red, green, blue, a] = color.0.to_be_bytes();
    for y in 0..input.height() {
        for x in 0..input.width() {
            let offset = (y * input.stride() + x * 4) as usize;
            let alpha = mul(input.pixels()[offset + 3] as u32, a as u32);
            let j = (((y + pad) * w + x + pad) * 4) as usize;
            for (k, c) in [blue, green, red].into_iter().enumerate() {
                out[j + k] = mul(c as u32, alpha) as u8;
            }
            out[j + 3] = alpha as u8;
        }
    }
    blur(&image(w, h, out)?, radius, budget)
}
