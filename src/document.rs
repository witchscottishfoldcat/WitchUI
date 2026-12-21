//! A single document leaf for custom editors using WitchUI's synchronous Draw
//! protocol. Measurement is synchronous. The visible display list owns every
//! temporary payload so repaint passes never edit the document.
use crate::{Frame, Rect};
use std::{
    ffi::c_void,
    hash::{DefaultHasher, Hash, Hasher},
};
use witchui_core::raw::{Draw, Painter, Style, Surface};

struct Command {
    draw: Draw,
    text: Vec<u8>,
    styles: Vec<Style>,
    image: bool,
    bottom: f32,
    fingerprint: u64,
}
impl Command {
    unsafe fn new(d: &Draw) -> Self {
        let mut draw = *d;
        let image = d.op == 3;
        let len = if image {
            d.len * d.flags as usize * 4
        } else {
            d.len
        };
        let text = if d.text.is_null() || len == 0 {
            vec![]
        } else {
            unsafe { std::slice::from_raw_parts(d.text, len) }.to_owned()
        };
        let styles = if d.count == 0 {
            vec![]
        } else {
            unsafe { std::slice::from_raw_parts(d.styles, d.count) }.to_owned()
        };
        draw.text = std::ptr::null();
        draw.styles = std::ptr::null();
        let mut h = DefaultHasher::new();
        (
            d.op,
            d.x.to_bits(),
            d.w.to_bits(),
            d.h.to_bits(),
            d.size.to_bits(),
            d.color,
            d.flags,
            d.len,
            d.anchor,
            d.head,
        )
            .hash(&mut h);
        text.hash(&mut h);
        styles.hash(&mut h);
        let height = if d.op == 2 { d.height.max(d.h) } else { d.h };
        Self {
            draw,
            text,
            styles,
            image,
            bottom: d.y + height + 2.,
            fingerprint: h.finish(),
        }
    }
    fn overlaps(&self, r: Rect) -> bool {
        matches!(self.draw.op, 4 | 5) || self.bottom > r.y && self.draw.y - 2. < r.y + r.h
    }
    fn replay(&self, f: &Frame<'_>, fallback: Option<&'static [u8]>) {
        let mut d = self.draw;
        if self.image && self.text.is_empty() {
            if let Some(bytes) = fallback {
                d.text = bytes.as_ptr()
            } else {
                return;
            }
        } else {
            d.text = self.text.as_ptr()
        }
        d.styles = self.styles.as_ptr();
        // All borrowed payloads are backed by this command or static data.
        unsafe { f.surface().invoke(&mut d) }
    }
}
struct Pass<'a> {
    surface: &'a Surface,
    record: Option<&'a mut Vec<Command>>,
    fallback: Option<(u32, u32)>,
}
unsafe extern "C" fn receive(ctx: *mut c_void, d: &mut Draw) {
    let p = unsafe { &mut *ctx.cast::<Pass<'_>>() };
    if d.op == 2 {
        d.op = 11;
        unsafe { p.surface.invoke(d) }
        d.op = 2;
    } else if matches!(d.op, 6 | 7) {
        unsafe { p.surface.invoke(d) }
        return;
    } else if d.op == 3 && d.text.is_null() {
        let Some((w, h)) = p.fallback else { return };
        d.len = w as usize;
        d.flags = h;
    }
    if let Some(commands) = &mut p.record {
        commands.push(unsafe { Command::new(d) })
    }
}
#[derive(Default)]
pub struct DocumentLeaf {
    commands: Vec<Command>,
    fallback: Option<(&'static [u8], u32, u32)>,
}
impl DocumentLeaf {
    pub fn with_image(bytes: &'static [u8], width: u32, height: u32) -> Self {
        assert_eq!(
            Some(bytes.len()),
            (width as usize)
                .checked_mul(height as usize)
                .and_then(|n| n.checked_mul(4))
        );
        Self {
            commands: Vec::new(),
            fallback: Some((bytes, width, height)),
        }
    }
    /// # Safety
    /// The callback may invoke the painter only synchronously, with valid raw
    /// text, style and BGRA slices and balanced clipping. Never save ctx.
    pub unsafe fn pass<T>(
        &mut self,
        f: &Frame<'_>,
        record: bool,
        run: impl FnOnce(*mut c_void, Painter) -> T,
    ) -> T {
        if record {
            self.commands.clear()
        }
        let mut p = Pass {
            surface: f.surface(),
            record: record.then_some(&mut self.commands),
            fallback: self.fallback.map(|(_, w, h)| (w, h)),
        };
        run(std::ptr::from_mut(&mut p).cast(), receive)
    }
    pub fn trim(&mut self) {
        self.commands.clear();
        self.commands.shrink_to_fit()
    }
    /// Keep independent, bounded horizontal slices. A caret edit doesn't
    /// invalidate unrelated slices. Absolute row motion is relative to each tile.
    pub fn paint(&self, f: &mut Frame<'_>, focused: bool) {
        let v = f.viewport();
        let dirty = f.dirty();
        let mut y = 0.;
        while y < v.height {
            let h = (v.height - y).min(112.);
            let r = Rect::new(0., y, v.width, h);
            y += h;
            if r.y >= dirty.y + dirty.h || y <= dirty.y {
                continue;
            }
            let mut hash = DefaultHasher::new();
            focused.hash(&mut hash);
            for c in self.commands.iter().filter(|c| c.overlaps(r)) {
                c.fingerprint.hash(&mut hash);
                (c.draw.y - r.y).to_bits().hash(&mut hash);
            }
            let _ = f.plane(r, hash.finish().max(1), |f| {
                f.fill(r, 0xffffff, 0.);
                for c in self.commands.iter().filter(|c| c.overlaps(r)) {
                    c.replay(f, self.fallback.map(|(bytes, _, _)| bytes))
                }
                Ok(())
            });
        }
    }
}
