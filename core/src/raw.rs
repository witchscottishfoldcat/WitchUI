//! Synchronous ABI for custom renderers. The host borrows data until each call returns.
use std::ffi::c_void;
#[repr(C)]
#[derive(Clone, Copy, Hash)]
pub struct Style {
    pub a: u32,
    pub b: u32,
    pub flags: u32,
    pub color: u32,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Draw {
    pub op: i32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub size: f32,
    pub color: u32,
    pub flags: u32,
    pub text: *const u8,
    pub len: usize,
    pub styles: *const Style,
    pub count: usize,
    pub anchor: i32,
    pub head: i32,
    pub mx: f32,
    pub my: f32,
    pub hit: i32,
    pub height: f32,
    pub cx: f32,
    pub cy: f32,
}
pub type Painter = unsafe extern "C" fn(*mut c_void, &mut Draw);
pub struct Surface {
    pub(crate) ctx: *mut c_void,
    paint: Painter,
    pub x: f32,
    pub y: f32,
}
impl Surface {
    /// # Safety
    /// The host keeps ctx alive through the last use of the surface. Its painter
    /// must not retain borrowed frame data or re-enter the caller.
    pub unsafe fn new(ctx: *mut c_void, paint: Painter, x: f32, y: f32) -> Self {
        Self { ctx, paint, x, y }
    }
    /// # Safety
    /// d must point to valid bytes and style runs for the specified operation.
    pub unsafe fn invoke(&self, d: &mut Draw) {
        unsafe { (self.paint)(self.ctx, d) }
    }
    /// # Safety
    /// Same data lifetime and sizes as [Surface::invoke].
    #[inline]
    pub unsafe fn send(&self, mut d: Draw) -> Draw {
        d.mx = self.x;
        d.my = self.y;
        d.hit = -1;
        unsafe { self.invoke(&mut d) };
        d
    }
    #[inline]
    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32, color: u32, r: f32) {
        unsafe {
            self.send(Draw {
                op: 1,
                x,
                y,
                w,
                h,
                color,
                size: r,
                ..Default::default()
            })
        };
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "matches the flat native text command"
    )]
    #[inline]
    pub fn label(&self, x: f32, y: f32, w: f32, s: &str, size: f32, color: u32, flags: u32) {
        unsafe {
            self.send(Draw {
                op: 2,
                x,
                y,
                w,
                h: size + 6.,
                text: s.as_ptr(),
                len: s.len(),
                size,
                color,
                flags,
                anchor: -1,
                head: -1,
                ..Default::default()
            })
        };
    }
    #[inline]
    pub fn inside(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        self.x >= x && self.x < x + w && self.y >= y && self.y < y + h
    }
}
