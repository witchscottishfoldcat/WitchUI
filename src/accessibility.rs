//! Window-local, lazily activated accessibility. Platform callbacks enqueue
//! requests; only the host thread touches a model or its generational keys.
use super::*;
use accesskit::{
    Action, ActionHandler, ActionRequest, ActivationHandler, Node, NodeId, Role, TextPosition,
    TextSelection, TreeId, TreeInfo, TreeUpdate,
};
#[cfg(target_os = "macos")]
use accesskit_macos::SubclassingAdapter as Adapter;
#[cfg(target_os = "windows")]
use accesskit_windows::SubclassingAdapter as Adapter;
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone)]
struct Sender {
    pending: Arc<Mutex<VecDeque<ActionRequest>>>,
    #[cfg(target_os = "macos")]
    serial: u64,
    #[cfg(target_os = "windows")]
    hwnd: usize,
}
impl Sender {
    fn post(&self) {
        #[cfg(target_os = "macos")]
        unsafe {
            wui_post(22, self.serial);
        }
        #[cfg(target_os = "windows")]
        unsafe {
            use windows::Win32::{
                Foundation::{HWND, LPARAM, WPARAM},
                UI::WindowsAndMessaging::{PostMessageW, WM_APP},
            };
            let _ = PostMessageW(
                Some(HWND(self.hwnd as *mut c_void)),
                WM_APP + 214,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}
impl ActivationHandler for Sender {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.post();
        None
    }
}
impl ActionHandler for Sender {
    fn do_action(&mut self, request: ActionRequest) {
        if let Ok(mut q) = self.pending.lock() {
            q.push_back(request)
        }
        self.post();
    }
}
pub(super) struct Bridge {
    adapter: Adapter,
    sender: Sender,
    pub(super) dirty: bool,
    viewport: Viewport,
    scheduled: bool,
    active: bool,
    single_edit: bool,
    previous: Vec<(NodeId, Node)>,
}
pub(super) unsafe extern "C" fn attach<A: App>(
    ptr: *mut c_void,
    native: *mut c_void,
    _serial: u64,
) {
    let cell = unsafe { &*ptr.cast::<RefCell<Session<A>>>() };
    let mut s = cell.borrow_mut();
    if !s.app.supports_accessibility() {
        return;
    }
    let sender = Sender {
        pending: Default::default(),
        #[cfg(target_os = "macos")]
        serial: _serial,
        #[cfg(target_os = "windows")]
        hwnd: native as usize,
    };
    // This hook runs on the UI thread before KVO / ShowWindow, and the
    // adapter is dropped together with the window's Session.
    #[cfg(target_os = "macos")]
    let adapter = unsafe { Adapter::new(native, sender.clone(), sender.clone()) };
    #[cfg(target_os = "windows")]
    let adapter = Adapter::new(
        windows::Win32::Foundation::HWND(native),
        sender.clone(),
        sender.clone(),
    );
    s.ax = Some(Bridge {
        adapter,
        sender,
        dirty: true,
        viewport: Viewport::default(),
        scheduled: false,
        active: false,
        single_edit: false,
        previous: Vec::new(),
    });
}
impl Bridge {
    pub(super) fn take(&self) -> Option<ActionRequest> {
        self.sender.pending.lock().ok()?.pop_front()
    }
    pub(super) fn focus(&mut self, _focused: bool) {
        #[cfg(target_os = "macos")]
        if let Some(e) = self.adapter.update_view_focus_state(_focused) {
            e.raise()
        }
    }
    /// Coalesce snapshots to a single UI-queue job, outside synchronous input
    /// and display callbacks. Activation requests always receive the latest tree.
    pub(super) fn presented(&mut self, v: Viewport) {
        if self.scheduled || self.viewport != v {
            self.single_edit = false;
        }
        self.viewport = v;
        if self.dirty && self.active && !self.scheduled {
            self.scheduled = true;
            self.sender.post();
        }
    }
    // Only a single isolated text edit is eligible for incremental emission.
    // A prior event still awaiting paint or delivery requires a full snapshot.
    pub(super) fn invalidate(&mut self, kind: i32) {
        self.single_edit = !self.dirty && !self.scheduled && matches!(kind, 10 | 12 | 13 | 21);
        self.dirty = true;
    }
    pub(super) fn update(&mut self, app: &impl App) {
        let patch = self.single_edit && self.active && self.scheduled;
        self.single_edit = false;
        self.active = true;
        self.scheduled = false;
        self.dirty = false;
        let v = self.viewport;
        if v.width <= 0. || v.height <= 0. {
            self.dirty = true;
            return;
        }
        #[cfg(feature = "telemetry")]
        let before = Instant::now();
        if let Some(e) = self.adapter.update_if_active(|| {
            if patch
                && !self.previous.is_empty()
                && let Some(update) = app.accessibility_text_patch(v)
                && update
                    .nodes
                    .iter()
                    .all(|(id, _)| self.previous.iter().any(|n| n.0 == *id))
            {
                for node in &update.nodes {
                    if let Some(last) = self.previous.iter_mut().find(|n| n.0 == node.0) {
                        last.clone_from(node)
                    }
                }
                return update;
            }
            let mut current = app.accessibility(v).unwrap_or_else(|| root(v, "WitchUI"));
            // A typing event normally changes only the input and its text run.
            // Keep at most the visible control set. A topology change sends
            // a full tree, so newly mounted generations cannot inherit state.
            if current.nodes.len() <= 256
                && current.nodes.len() == self.previous.len()
                && current
                    .nodes
                    .iter()
                    .zip(&self.previous)
                    .all(|(a, b)| a.0 == b.0)
            {
                let mut old = self.previous.iter_mut();
                current.nodes.retain(|node| {
                    let last = old.next().unwrap();
                    if node == last {
                        return false;
                    }
                    last.clone_from(node);
                    true
                });
            } else if current.nodes.len() <= 256 {
                self.previous.clone_from(&current.nodes)
            } else {
                self.previous.clear()
            }
            current
        }) {
            e.raise()
        }
        #[cfg(feature = "telemetry")]
        eprintln!("ACCESS,{}", before.elapsed().as_nanos());
    }
}
pub fn bounds(r: Rect, scale: f32) -> accesskit::Rect {
    let s = scale as f64;
    accesskit::Rect::new(
        r.x as f64 * s,
        r.y as f64 * s,
        (r.x + r.w) as f64 * s,
        (r.y + r.h) as f64 * s,
    )
}
pub const ROOT: NodeId = NodeId(0);
pub fn root(v: Viewport, title: &str) -> TreeUpdate {
    let mut window = Node::new(Role::Window);
    window.set_label(title);
    window.set_bounds(bounds(Rect::new(0., 0., v.width, v.height), v.scale));
    TreeUpdate {
        nodes: vec![(ROOT, window)],
        focus: ROOT,
        tree: Some(TreeInfo::new(ROOT)),
        tree_id: TreeId::ROOT,
    }
}
/// Native text offsets count UTF-16 units. AccessKit indexes whole characters.
pub fn text_run(parent: &mut Node, id: NodeId, state: TextState<'_>, r: accesskit::Rect) -> Node {
    parent.add_action(Action::SetTextSelection);
    parent.push_child(id);
    let mut run = Node::new(Role::TextRun);
    run.set_bounds(r);
    run.set_value(state.value.as_ref());
    let mut lengths = Vec::new();
    let mut units = 0;
    let mut start = 0;
    let mut end = 0;
    for g in state.value.graphemes(true) {
        // AccessKit has an 8-bit UTF-8 length per character. Split oversized
        // clusters only at scalar boundaries, never truncate visible text.
        let mut count = 0;
        for ch in g.chars() {
            if count + ch.len_utf8() > 255 {
                lengths.push(count as u8);
                count = 0
            }
            count += ch.len_utf8();
        }
        lengths.push(count as u8);
        units += g.encode_utf16().count();
        if units <= state.selected.start {
            start = lengths.len()
        }
        if units <= state.selected.end {
            end = lengths.len()
        }
    }
    run.set_character_lengths(lengths);
    let pos = |character_index| TextPosition {
        node: id,
        character_index,
    };
    parent.set_text_selection(TextSelection {
        anchor: pos(start),
        focus: pos(end),
    });
    run
}
