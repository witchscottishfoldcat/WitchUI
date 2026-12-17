use super::*;
/// Fixed-height virtual rows. Only scroll and thumb state are retained.
/// For variable rows, use Heights::visible and the same clipping primitives.
#[derive(Default, Debug)]
pub struct VirtualList {
    pub offset: f32,
    grab: Option<f32>,
}
impl VirtualList {
    pub fn limit(r: Rect, count: usize, row: f32) -> f32 {
        (row * count as f32 - r.h).max(0.)
    }
    pub fn clamp(&mut self, r: Rect, count: usize, row: f32) {
        self.offset = self.offset.clamp(0., Self::limit(r, count, row))
    }
    pub fn range(&self, r: Rect, n: usize, row: f32) -> std::ops::Range<usize> {
        if r.h <= 0. || row <= 0. {
            return 0..0;
        }
        ((self.offset / row) as usize).min(n)..(((self.offset + r.h) / row).ceil() as usize).min(n)
    }
    pub fn bounds(&self, r: Rect, i: usize, row: f32) -> Rect {
        Rect::new(r.x, r.y + i as f32 * row - self.offset, r.w - 12., row)
    }
    pub fn hit(&self, r: Rect, n: usize, row: f32, p: Point) -> Option<usize> {
        if !r.contains(p) || p.x >= r.x + r.w - 12. || row <= 0. {
            return None;
        }
        let i = ((p.y - r.y + self.offset) / row) as usize;
        (i < n).then_some(i)
    }
    pub fn reveal(&mut self, r: Rect, i: usize, row: f32) {
        let y = i as f32 * row;
        self.offset = self.offset.clamp((y + row - r.h).max(0.).min(y), y);
    }
    fn thumb(&self, r: Rect, n: usize, row: f32) -> Rect {
        let limit = Self::limit(r, n, row);
        let h = (r.h * r.h / (r.h + limit).max(1.)).max(26.).min(r.h);
        Rect::new(
            r.x + r.w - 9.,
            r.y + self.offset * (r.h - h) / limit.max(1.),
            5.,
            h,
        )
    }
    pub fn handle(&mut self, e: Event<'_>, r: Rect, n: usize, row: f32) -> Option<bool> {
        let old = self.offset;
        let thumb = self.thumb(r, n, row);
        let limit = Self::limit(r, n, row);
        match e {
            Event::Scroll { at, delta, .. } if r.contains(at) => self.offset += delta.y,
            Event::Pointer { phase, at, .. }
                if (phase == Pointer::Down && r.contains(at) && at.x >= r.x + r.w - 12.)
                    || (phase == Pointer::Drag && self.grab.is_some()) =>
            {
                let grab =
                    *self
                        .grab
                        .get_or_insert(if (thumb.y..thumb.y + thumb.h).contains(&at.y) {
                            at.y - thumb.y
                        } else {
                            thumb.h / 2.
                        });
                self.offset = (at.y - r.y - grab) * limit / (r.h - thumb.h).max(1.);
            }
            Event::Pointer {
                phase: Pointer::Up | Pointer::Cancel,
                ..
            }
            | Event::Focus(false)
                if self.grab.is_some() =>
            {
                self.grab = None
            }
            _ => return None,
        }
        self.clamp(r, n, row);
        Some(old != self.offset)
    }
    pub fn draw(
        &self,
        f: &mut Frame<'_>,
        r: Rect,
        n: usize,
        row: f32,
        mut paint: impl FnMut(&mut Frame<'_>, usize, Rect),
    ) {
        let dirty = f.dirty();
        let top = (dirty.y - r.y).max(0.);
        let bottom = (dirty.y + dirty.h - r.y).min(r.h);
        if row > 0. && bottom > top && dirty.x < r.x + r.w - 12. && dirty.x + dirty.w > r.x {
            let start = (((self.offset + top) / row).floor() as usize).min(n);
            let end = (((self.offset + bottom) / row).ceil() as usize).min(n);
            f.clipped(r, |f| {
                for i in start..end {
                    paint(f, i, self.bounds(r, i, row));
                }
            });
        }
        if Self::limit(r, n, row) > 0. {
            f.fill(self.thumb(r, n, row), 0xcdd1dc, 3.);
        }
    }
}
