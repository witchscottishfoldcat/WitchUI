use super::*;
#[repr(C)]
pub(super) struct NativeEdit {
    bytes: *const u8,
    len: usize,
    preedit: i64,
    selection_length: i64,
    replacement: i64,
    replacement_length: i64,
}
impl NativeEdit {
    pub(super) unsafe fn decode(&self) -> Option<Ime<'_>> {
        let text = if self.len == 0 {
            ""
        } else {
            if self.bytes.is_null() {
                return None;
            }
            std::str::from_utf8(unsafe { std::slice::from_raw_parts(self.bytes, self.len) }).ok()?
        };
        let range =
            |at: i64, n: i64| (at >= 0).then(|| at as usize..at.saturating_add(n.max(0)) as usize);
        Some(Ime {
            text,
            preedit: range(self.preedit, self.selection_length),
            replace: range(self.replacement, self.replacement_length),
        })
    }
}
#[repr(C)]
pub(super) struct Selection {
    selected: i64,
    length: i64,
    marked: i64,
    marked_length: i64,
}
type CopyText = unsafe extern "C" fn(*mut c_void, *const u8, usize);
pub(super) type Query =
    unsafe extern "C" fn(*mut c_void, *mut Selection, *mut c_void, Option<CopyText>) -> i32;
pub(super) unsafe extern "C" fn query<A: App>(
    state: *mut c_void,
    out: *mut Selection,
    ctx: *mut c_void,
    copy: Option<CopyText>,
) -> i32 {
    let cell = unsafe { &*state.cast::<RefCell<Session<A>>>() };
    let Ok(app) = cell.try_borrow() else { return 0 };
    let Some(s) = app.app.text_state() else {
        return 0;
    };
    let (marked, marked_length) = s
        .marked
        .map_or((-1, 0), |r| (r.start as i64, r.len() as i64));
    unsafe {
        out.write(Selection {
            selected: s.selected.start as i64,
            length: s.selected.len() as i64,
            marked,
            marked_length,
        })
    };
    if let Some(receive) = copy {
        unsafe { receive(ctx, s.value.as_ptr(), s.value.len()) }
    }
    1
}
