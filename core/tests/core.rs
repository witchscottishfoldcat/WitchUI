use std::ffi::c_void;
use witchui_core::raw::{Draw, Surface};
use witchui_core::*;
#[test]
fn empty_and_collapsed_ranges() {
    let h = Heights::zeroed(0);
    assert!(h.visible(0., 25.).is_empty());
    let mut h = Heights::zeroed(5);
    assert!(h.visible(0., 25.).is_empty());
    h.set(1, 10.);
    h.set(3, 20.);
    assert_eq!(h.visible(10., 20.), 3..4);
    assert_eq!(h.at(10.), 3);
    assert_eq!(h.visible(-4., 8.), 1..2);
    assert!(h.visible(30., 5.).is_empty());
    assert!(h.visible(0., 0.).is_empty());
}
#[test]
fn variable_height_corrections() {
    let mut heights = Heights::zeroed(10000);
    for i in 0..10000 {
        heights.set(i, 50.);
    }
    heights.set(9998, 13.);
    assert_eq!(heights.total(), 499963.);
    assert_eq!(heights.visible(499900., 13.), 9998..9999);
    assert_eq!(heights.visible(499913., 120.), 9999..10000);
    assert_eq!(heights.visible(0., 50.), 0..1);
}
#[test]
fn neighbouring_hits() {
    let p = Point { x: 5., y: 5. };
    assert!(!Rect::new(0., 0., 5., 10.).contains(p));
    assert!(Rect::new(5., 0., 5., 10.).contains(p));
}
#[test]
fn protocol_and_scope() {
    unsafe extern "C" fn record(raw: *mut c_void, d: &mut Draw) {
        let ops = unsafe { &mut *raw.cast::<Vec<i32>>() };
        ops.push(d.op);
        if d.op == 7 {
            d.cx = 18.;
        }
    }
    let mut ops = Vec::<i32>::new();
    let s = unsafe { Surface::new(std::ptr::from_mut(&mut ops).cast(), record, 0., 0.) };
    let mut caret = Rect::default();
    let mut f = Frame::new(&s, Viewport::default(), &mut caret);
    let style = Text::new(14., 0x111111);
    let r = Rect::new(0., 2., 24., 20.);
    assert_eq!(f.text_width("界", style), 18.);
    f.clipped(r, |f| {
        f.fill(r, 0xffffff, 2.);
        f.label(Point::default(), 24., "界", style);
    });
    f.caret(r);
    assert_eq!(caret, r);
    assert_eq!(ops, [7, 4, 1, 2, 5]);
}
