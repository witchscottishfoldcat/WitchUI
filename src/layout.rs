//! Allocation-free, composable flex tracks and uniform grids, in logical units.
//! The same calculation can be used during hit testing and during painting.
use crate::Rect;

#[derive(PartialEq, Clone, Copy, Default, Debug)]
pub struct Insets {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}
impl Insets {
    pub const fn xy(x: f32, y: f32) -> Self {
        Self {
            left: x,
            right: x,
            top: y,
            bottom: y,
        }
    }
    pub fn apply(self, r: Rect) -> Rect {
        let dx = self.left.max(0.).min(r.w.max(0.));
        let dy = self.top.max(0.).min(r.h.max(0.));
        Rect::new(
            r.x + dx,
            r.y + dy,
            (r.w - dx - self.right.max(0.)).max(0.),
            (r.h - dy - self.bottom.max(0.)).max(0.),
        )
    }
}
#[derive(PartialEq, Clone, Copy, Debug, Default)]
pub enum Align {
    Start,
    Center,
    End,
    #[default]
    Stretch,
}
#[derive(PartialEq, Clone, Copy, Debug, Default)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    Between,
}

#[derive(PartialEq, Clone, Copy, Debug)]
pub struct Track {
    basis: f32,
    min: f32,
    max: f32,
    grow: f32,
    shrink: f32,
    cross: Option<f32>,
}
impl Track {
    pub fn fixed(size: f32) -> Self {
        let n = size.max(0.);
        Self {
            basis: n,
            min: n,
            max: n,
            grow: 0.,
            shrink: 0.,
            cross: None,
        }
    }
    pub fn flex(weight: f32) -> Self {
        Self::sized(0., weight, 1.)
    }
    pub fn sized(basis: f32, grow: f32, shrink: f32) -> Self {
        Self {
            basis: basis.max(0.),
            min: 0.,
            max: f32::INFINITY,
            grow: grow.max(0.),
            shrink: shrink.max(0.),
            cross: None,
        }
    }
    pub fn limits(mut self, min: f32, max: f32) -> Self {
        self.min = min.max(0.);
        self.max = max.max(self.min);
        self
    }
    pub fn cross(mut self, size: f32) -> Self {
        self.cross = Some(size.max(0.));
        self
    }
}
#[derive(PartialEq, Clone, Copy, Debug, Default)]
pub struct Flex {
    vertical: bool,
    gap: f32,
    padding: Insets,
    align: Align,
    justify: Justify,
}
impl Flex {
    pub fn row() -> Self {
        Self::default()
    }
    pub fn column() -> Self {
        Self {
            vertical: true,
            ..Self::default()
        }
    }
    pub fn gap(mut self, n: f32) -> Self {
        self.gap = n.max(0.);
        self
    }
    pub fn padding(mut self, insets: Insets) -> Self {
        self.padding = insets;
        self
    }
    pub fn align(mut self, a: Align) -> Self {
        self.align = a;
        self
    }
    pub fn justify(mut self, j: Justify) -> Self {
        self.justify = j;
        self
    }
    /// Tracks freeze at min or max and the remaining space is redistributed.
    /// If even minimums cannot fit, later tracks clip at the parent's edge.
    pub fn split<const N: usize>(self, bounds: Rect, tracks: [Track; N]) -> [Rect; N] {
        let r = self.padding.apply(bounds);
        let (main, cross) = if self.vertical {
            (r.h, r.w)
        } else {
            (r.w, r.h)
        };
        let gaps = N.saturating_sub(1) as f32;
        let available = (main - self.gap * gaps).max(0.);
        let mut sizes = tracks.map(|t| t.basis.clamp(t.min, t.max));
        for _ in 0..N {
            let free = available - sizes.iter().sum::<f32>();
            if free.abs() < 0.001 {
                break;
            }
            let weights: [f32; N] = std::array::from_fn(|i| {
                let t = tracks[i];
                if free > 0. && sizes[i] < t.max {
                    t.grow
                } else if free < 0. && sizes[i] > t.min {
                    t.shrink * t.basis
                } else {
                    0.
                }
            });
            let total = weights.iter().sum::<f32>();
            if total == 0. {
                break;
            }
            let mut limited = false;
            for i in 0..N {
                let requested = sizes[i] + free * weights[i] / total;
                sizes[i] = requested.clamp(tracks[i].min, tracks[i].max);
                limited |= sizes[i] != requested;
            }
            if !limited {
                break;
            }
        }
        let slack = (available - sizes.iter().sum::<f32>()).max(0.);
        let mut pos = match self.justify {
            Justify::Center => slack / 2.,
            Justify::End => slack,
            _ => 0.,
        };
        let gap = self.gap
            + if matches!(self.justify, Justify::Between) && N > 1 {
                slack / gaps
            } else {
                0.
            };
        std::array::from_fn(|i| {
            let n = sizes[i].min((main - pos).max(0.));
            let extent = tracks[i].cross.unwrap_or(cross).min(cross);
            let a = match self.align {
                Align::Center => (cross - extent) * 0.5,
                Align::End => cross - extent,
                _ => 0.,
            };
            let start = pos.min(main);
            pos += n + gap;
            if self.vertical {
                Rect::new(r.x + a, r.y + start, extent, n)
            } else {
                Rect::new(r.x + start, r.y + a, n, extent)
            }
        })
    }
}
#[derive(PartialEq, Clone, Copy, Debug)]
pub struct Grid {
    bounds: Rect,
    columns: usize,
    gap: f32,
    row_height: f32,
}
impl Grid {
    pub fn new(bounds: Rect, columns: usize, row_height: f32, gap: f32) -> Self {
        Self {
            bounds,
            columns: columns.max(1),
            gap: gap.max(0.),
            row_height: row_height.max(0.),
        }
    }
    pub fn adaptive(bounds: Rect, min_width: f32, row_height: f32, gap: f32) -> Self {
        let gap = gap.max(0.);
        let cols = ((bounds.w + gap) / (min_width.max(1.) + gap)).floor() as usize;
        Self::new(bounds, cols, row_height, gap)
    }
    pub fn columns(self) -> usize {
        self.columns
    }
    pub fn cell(self, index: usize) -> Rect {
        self.span(index, 1)
    }
    pub fn span(self, index: usize, span: usize) -> Rect {
        let r = self.bounds;
        let col = index % self.columns;
        let width = ((r.w - self.gap * (self.columns - 1) as f32) / self.columns as f32).max(0.);
        let x = (width + self.gap) * col as f32;
        let y = (self.row_height + self.gap) * (index / self.columns) as f32;
        let w =
            (span.max(1).min(self.columns - col) as f32 * (width + self.gap) - self.gap).max(0.);
        Rect::new(
            r.x + x.min(r.w),
            r.y + y.min(r.h),
            w.min((r.w - x).max(0.)),
            self.row_height.min((r.h - y).max(0.)),
        )
    }
}
