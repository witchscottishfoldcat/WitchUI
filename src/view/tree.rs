use super::*;
use std::mem::{discriminant, take};

#[cfg(feature = "vector")]
pub(super) const MAX_ROW_PLANES: usize = 48;

#[derive(Default)]
pub(super) struct Scroll {
    pub list: VirtualList,
    pub height: f32,
    pub start: usize,
    pub selected: Option<usize>,
    pub hot: Option<usize>,
}
pub(super) struct Node<M: Model> {
    pub view: Element<M>,
    pub children: Vec<NodeId>,
    pub rect: Rect,
    pub parent: Option<NodeId>,
    #[cfg(feature = "vector")]
    pub(super) row_revision: u32,
}
pub(super) struct Overlay<M: Model> {
    pub root: NodeId,
    pub width: f32,
    pub height: f32,
    pub dismiss: M::Msg,
}
pub struct Runtime<M: Model> {
    #[cfg(feature = "vector")]
    pub(super) planes: Option<[(Rect, u64); 5]>,
    #[cfg(feature = "vector")]
    pub(super) row_epoch: u64,
    #[cfg(feature = "vector")]
    pub(super) scrolled_rows: u8,
    #[cfg(feature = "motion")]
    pub(super) tracks: motion::Timeline<NodeId>,
    pub(super) model: M,
    pub(super) nodes: SlotMap<NodeId, Node<M>>,
    pub(super) root: NodeId,
    pub(super) modal: Option<Overlay<M>>,
    pub(super) dialog: Dialog,
    pub(super) targets: Vec<Target>,
    pub(super) active: Vec<NodeId>,
    pub(super) controls: Controls,
    pub(super) screen: Rect,
    pub(super) damage: Option<Rect>,
    pub(super) hint: Option<ScrollHint>,
    pub(super) menu: Option<NodeId>,
    pub(super) stats: Stats,
    pub(super) theme: Theme,
    pub(super) lists: Vec<NodeId>,
    pub(super) fields: Vec<NodeId>,
    pub(super) statuses: Vec<NodeId>,
    pub(super) retarget: bool,
    pub(super) pieces: Vec<Rect>,
}
pub(super) fn token(id: NodeId) -> u32 {
    id.data().as_ffi() as u32
}
pub(super) fn intersection(a: Rect, b: Rect) -> Rect {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    Rect::new(
        x,
        y,
        ((a.x + a.w).min(b.x + b.w) - x).max(0.),
        ((a.y + a.h).min(b.y + b.h) - y).max(0.),
    )
}
impl<M: Model> Runtime<M> {
    pub fn new(model: M) -> Self {
        let mut rt = Self {
            #[cfg(feature = "vector")]
            planes: None,
            #[cfg(feature = "vector")]
            row_epoch: 0,
            #[cfg(feature = "vector")]
            scrolled_rows: 0,
            #[cfg(feature = "motion")]
            tracks: motion::Timeline::default(),
            model,
            nodes: SlotMap::with_key(),
            root: NodeId::null(),
            modal: None,
            dialog: Dialog::default(),
            targets: vec![],
            active: vec![],
            controls: Controls::default(),
            screen: Rect::default(),
            damage: None,
            hint: None,
            menu: None,
            stats: Stats::default(),
            theme: Theme::default(),
            lists: vec![],
            fields: vec![],
            statuses: vec![],
            retarget: true,
            pieces: vec![],
        };
        rt.root = rt.mount(None, None, rt.model.view()).0;
        rt.overlay();
        rt
    }
    /// Reuse the four regions surrounding a virtual list independently.
    /// On immediate hosts the normal damage path stays in effect.
    #[cfg(feature = "vector")]
    pub fn with_planes(mut self) -> Self {
        if cfg!(target_os = "macos") {
            self.planes = Some([(Rect::default(), 0); 5]);
        }
        self
    }
    pub fn with_theme(mut self, t: Theme) -> Self {
        self.theme = t;
        self
    }
    pub fn model(&self) -> &M {
        &self.model
    }
    pub fn stats(&self) -> Stats {
        Stats {
            mounted: self.nodes.len(),
            rows: self
                .nodes
                .values()
                .filter(|n| matches!(n.view.kind, Kind::List(..)))
                .map(|n| n.children.len())
                .sum(),
            ..self.stats
        }
    }
    pub fn bounds(&self, id: NodeId) -> Option<Rect> {
        self.nodes.get(id).map(|n| n.rect)
    }
    pub fn root(&self) -> NodeId {
        self.root
    }
    pub fn children(&self, id: NodeId) -> &[NodeId] {
        self.nodes.get(id).map_or(&[], |n| &n.children)
    }
    pub fn key(&self, id: NodeId) -> Option<usize> {
        self.nodes.get(id)?.view.key
    }
    pub fn semantics(&self, id: NodeId) -> Option<Semantics<'_>> {
        let n = self.nodes.get(id)?;
        let mut checked = None;
        let mut selection = None;
        let (role, default) = match &n.view.kind {
            Kind::Label(s, _) => (Role::Label, s.as_str()),
            Kind::Button(_, s) => (Role::Button, *s),
            Kind::Check(s, on) => {
                checked = Some(*on);
                (Role::Checkbox, *s)
            }
            Kind::Switch(s, on) => {
                checked = Some(*on);
                (Role::Switch, *s)
            }
            Kind::Field(input, hint, ..) => {
                selection = Some(input.selection());
                (Role::TextField, *hint)
            }
            Kind::Menu(dropdown, items, _) => (Role::ComboBox, items[dropdown.selected]),
            Kind::List(..) => (Role::List, ""),
            Kind::Canvas(..) if n.view.click.is_some() => (Role::Button, ""),
            Kind::Canvas(..) => (Role::Canvas, ""),
            _ => (Role::Group, ""),
        };
        let name = n.view.description.map_or(default, |f| {
            f(
                &self.model,
                n.view
                    .key
                    .or_else(|| self.row_of(id).map(|(_, k)| k))
                    .unwrap_or_default(),
            )
        });
        let mut cur = Some(id);
        let mut enabled = true;
        while let Some(p) = cur {
            enabled &= self.nodes[p].view.enabled;
            cur = self.nodes[p].parent
        }
        Some(Semantics {
            role,
            name,
            enabled,
            focused: self.focus() == Some(id),
            checked,
            selection,
        })
    }
    pub fn selected(&self, id: NodeId) -> Option<usize> {
        if let Kind::List(_, s) = &self.nodes.get(id)?.view.kind {
            s.selected
        } else {
            None
        }
    }
    pub fn focus(&self) -> Option<NodeId> {
        self.lookup(self.controls.focus?)
    }
    pub(super) fn lookup(&self, t: u32) -> Option<NodeId> {
        self.active.iter().copied().find(|id| token(*id) == t)
    }
    pub(super) fn mark(&mut self, r: Rect) {
        self.mark_region(r, true)
    }
    #[cfg(feature = "vector")]
    fn invalidate_rows(&mut self, r: Rect) {
        // Revisions belong to mounted rows, not viewport positions. Multiple
        // invalidations can precede a paint, including a scroll in between.
        if r != self.screen
            && self.modal.is_none()
            && self.menu.is_none()
            && let [list] = self.lists.as_slice()
            && let Some(n) = self.nodes.get(*list)
            && r != n.rect
            && n.children.len() <= MAX_ROW_PLANES
        {
            for i in 0..n.children.len() {
                let child = self.nodes[*list].children[i];
                let row = &mut self.nodes[child];
                // A clipped edge row can still have a full backing image.
                let hit = intersection(r, row.rect);
                if hit.w > 0. && hit.h > 0. {
                    row.row_revision = row.row_revision.wrapping_add(1);
                    if row.row_revision == 0 {
                        self.row_epoch = self.row_epoch.wrapping_add(1);
                    }
                }
            }
            return;
        }
        self.row_epoch = self.row_epoch.wrapping_add(1);
    }
    pub(super) fn mark_region(&mut self, r: Rect, invalidate_rows: bool) {
        #[cfg(not(feature = "vector"))]
        let _ = invalidate_rows;
        if r.w <= 0. || r.h <= 0. {
            return;
        }
        #[cfg(feature = "vector")]
        if self.planes.is_some() && invalidate_rows && self.hint.is_none() {
            self.invalidate_rows(r);
        }
        #[cfg(feature = "vector")]
        if let Some(planes) = &mut self.planes {
            for (b, stamp) in planes {
                let hit = intersection(r, *b);
                if hit.w > 0. && hit.h > 0. {
                    *stamp = stamp.wrapping_add(8);
                }
            }
        }
        let union = |a: Rect, r: Rect| {
            let x = r.x.min(a.x);
            let y = r.y.min(a.y);
            Rect::new(
                x,
                y,
                (a.x + a.w).max(r.x + r.w) - x,
                (a.y + a.h).max(r.y + r.h) - y,
            )
        };
        let mut i = 0;
        let mut part = r;
        while i < self.pieces.len() {
            let b = intersection(part, self.pieces[i]);
            if b.w > 0. && b.h > 0. {
                part = union(part, self.pieces.swap_remove(i));
                i = 0
            } else {
                i += 1
            }
        }
        self.pieces.push(part);
        self.damage = Some(self.damage.map_or(r, |a| union(a, r)));
        if self.pieces.len() > 8 {
            self.pieces.clear();
            self.pieces.push(self.damage.unwrap())
        }
    }
    pub(super) fn dirty(&mut self, id: NodeId) {
        let r = self.nodes[id].rect;
        self.stats.invalidated += 1;
        self.mark(
            if self.controls.keyboard && self.controls.focus == Some(token(id)) {
                inset(r, -3.)
            } else {
                r
            },
        )
    }
    #[cfg(feature = "motion")]
    pub fn active_tracks(&self) -> usize {
        self.tracks.len()
    }
    #[cfg(feature = "motion")]
    fn retarget_motion(&mut self, id: NodeId) {
        let view = &mut self.nodes[id].view;
        if let Some(b) = &mut view.motion {
            let goal = (b.target)(&self.model, view.key.unwrap_or_default());
            if goal != b.goal {
                self.tracks.start(id, b.value, b.transition.to(goal));
                b.goal = goal;
            }
        }
    }
    fn remove(&mut self, id: NodeId) {
        #[cfg(feature = "motion")]
        self.tracks.stop(id);
        let node = self.nodes.remove(id).unwrap();
        for child in node.children {
            self.remove(child)
        }
        if self.menu == Some(id) {
            self.menu = None;
            self.mark(self.screen)
        }
        for entry in [
            &mut self.controls.hot,
            &mut self.controls.pressed,
            &mut self.controls.focus,
        ] {
            if *entry == Some(token(id)) {
                *entry = None
            }
        }
        self.dialog.forget(token(id));
        self.stats.removed += 1;
        self.retarget = true;
    }
    // Match only inside this parent. Replacing a widget kind drops its generation.
    fn mount(
        &mut self,
        parent: Option<NodeId>,
        old: Option<NodeId>,
        mut v: Element<M>,
    ) -> (NodeId, bool) {
        #[cfg(feature = "motion")]
        if let Some(b) = &mut v.motion {
            b.value = (b.target)(&self.model, v.key.unwrap_or_default());
            b.goal = b.value;
        }
        let specs = take(&mut v.children);
        let mut layout = false;
        let keep = old.filter(|&id| {
            let prior = &self.nodes[id].view;
            prior.key == v.key && discriminant(&prior.kind) == discriminant(&v.kind)
        });
        let id = if let Some(id) = keep {
            let n = &mut self.nodes[id];
            layout |= v.track != n.view.track
                || v.narrow != n.view.narrow
                || v.measure.is_some()
                || n.view.measure.is_some();
            match (&mut n.view.kind, &mut v.kind) {
                (Kind::Field(prev, ..), Kind::Field(next, ..)) if prev.value() == next.value() => {
                    std::mem::swap(prev, next)
                }
                (Kind::Flow(a, _), Kind::Flow(b, _)) => layout |= a != b,
                (Kind::List(_, a), Kind::List(_, b)) => {
                    std::mem::swap(a, b);
                    layout = true
                }
                (Kind::Menu(a, _, _), Kind::Menu(b, _, _)) if a.open => {
                    a.selected = b.selected;
                    std::mem::swap(a, b)
                }
                _ => {}
            }
            self.retarget |= n.view.enabled != v.enabled
                || n.view.click.is_some() != v.click.is_some()
                || matches!(v.kind, Kind::Canvas(..));
            #[cfg(feature = "motion")]
            match (&n.view.motion, &mut v.motion) {
                (Some(a), Some(b)) => {
                    b.value = a.value;
                    b.goal = a.goal
                }
                (Some(_), None) => {
                    self.tracks.stop(id);
                }
                _ => {}
            }
            n.view = v;
            #[cfg(feature = "motion")]
            self.retarget_motion(id);
            id
        } else {
            if let Some(id) = old {
                self.remove(id)
            }
            layout = true;
            self.stats.created += 1;
            self.retarget = true;
            self.nodes.insert(Node {
                view: v,
                children: vec![],
                rect: Rect::default(),
                parent,
                #[cfg(feature = "vector")]
                row_revision: 0,
            })
        };
        if matches!(self.nodes[id].view.kind, Kind::List(..)) {
            return (id, layout);
        }
        if let Kind::Bind(build) = self.nodes[id].view.kind {
            layout |= self.bind(id, build);
        } else if !specs.is_empty() || !self.nodes[id].children.is_empty() {
            let mut previous = take(&mut self.nodes[id].children);
            let mut next = Vec::with_capacity(specs.len());
            for (i, child) in specs.into_iter().enumerate() {
                let key = child.key;
                debug_assert!(
                    key.is_none() || !next.iter().any(|&n| self.key(n) == key),
                    "duplicate sibling key"
                );
                let pos = if key.is_some() {
                    previous.iter().position(|&n| self.key(n) == key)
                } else {
                    previous
                        .get(i)
                        .filter(|&&n| !n.is_null() && self.key(n).is_none())
                        .map(|_| i)
                };
                let prior = pos.map(|j| std::mem::replace(&mut previous[j], NodeId::null()));
                let (child, changed) = self.mount(Some(id), prior, child);
                layout |= changed || pos != Some(i);
                next.push(child);
            }
            for n in previous {
                if !n.is_null() {
                    self.remove(n);
                    layout = true
                }
            }
            self.nodes[id].children = next;
        }
        (id, layout)
    }
    fn bind(&mut self, id: NodeId, build: Builder<M>) -> bool {
        self.stats.rebuilt += 1;
        let spec = build(&self.model, self.key(id).unwrap_or(0));
        let old = self.nodes[id].children.pop();
        let (child, layout) = self.mount(Some(id), old, spec);
        self.nodes[id].children.push(child);
        layout
    }
    fn measure(&mut self, id: NodeId, r: Rect) -> bool {
        let v = &mut self.nodes[id].view;
        let Some(measure) = v.measure else {
            return false;
        };
        self.stats.measured += 1;
        let t = measure(&self.model, v.key.unwrap_or_default(), r);
        let changed = t != v.track;
        v.track = t;
        changed
    }
    pub(super) fn layout(&mut self, id: NodeId, r: Rect) {
        self.stats.laid_out += 1;
        self.nodes[id].rect = r;
        let n = &self.nodes[id];
        match &n.view.kind {
            Kind::Flow(f, split) => {
                let (split, flex) = (*split, *f);
                for i in 0..n.children.len() {
                    self.measure(self.nodes[id].children[i], r);
                }
                let rects = split(flex, r, &self.nodes[id].children, &self.nodes);
                for (i, r) in rects.into_iter().enumerate() {
                    self.layout(self.nodes[id].children[i], r)
                }
            }
            Kind::Bind(_) => self.layout(n.children[0], r),
            Kind::List(..) => self.sync_rows(id, None),
            _ => {}
        }
        self.retarget = true;
    }
    fn translate(&mut self, id: NodeId, dy: f32) {
        self.nodes[id].rect.y += dy;
        for i in 0..self.nodes[id].children.len() {
            self.translate(self.nodes[id].children[i], dy)
        }
    }
    pub(super) fn sync_rows(&mut self, id: NodeId, reveal: Option<Option<usize>>) {
        let n = &mut self.nodes[id];
        let r = n.rect;
        let Kind::List(ref spec, ref mut state) = n.view.kind else {
            return;
        };
        let items = (spec.items)(&self.model);
        let row = spec.row;
        let h = (spec.row_height)(&self.model).max(1.);
        if state.height != h {
            state.list.offset *= h / state.height.max(1.);
            state.height = h
        }
        if let Some(key) = reveal {
            state.selected = key;
            if let Some(i) = key.and_then(|k| items.iter().position(|&x| x == k)) {
                state.list.reveal(r, i, h)
            } else {
                state.selected = None;
                state.list.offset = 0.
            }
        }
        state.list.clamp(r, items.len(), h);
        let range = state.list.range(r, items.len(), h);
        // Only a pure scroll can reuse the status when the visible range
        // stays put. A model transaction may also change totals or labels.
        let old_start = state.start;
        let same_range =
            self.hint.is_some() && range.start == old_start && range.len() == n.children.len();
        #[cfg(feature = "vector")]
        if self.planes.is_some() && self.hint.is_some() {
            let crossed = state.start.abs_diff(range.start).min(u8::MAX as usize);
            self.scrolled_rows = self.scrolled_rows.saturating_add(crossed as u8);
        }
        state.start = range.start;
        state.hot = None;
        let offset = state.list.offset;
        // A small wheel step often leaves the same rows mounted. The scroll
        // hint is set only by the input route, never by layout or model edits.
        if same_range {
            let start = range.start;
            for i in 0..range.len() {
                let child = self.nodes[id].children[i];
                let y = r.y + (start + i) as f32 * h - offset;
                self.translate(child, y - self.nodes[child].rect.y);
            }
            self.retarget = true;
            return;
        }
        let key = n.view.key;
        let items = spec.items;
        let mut prev = take(&mut n.children);
        // A pure scroll preserves item order. Keep the shared interval, free
        // outgoing nodes before mounting replacements, and reuse the buffer.
        // Model edits (including sort/filter) still reconcile by business key.
        let mut next = if self.hint.is_some() {
            let end = range.end.saturating_sub(old_start).min(prev.len());
            let start = range.start.saturating_sub(old_start).min(end);
            for child in prev.drain(end..) {
                self.remove(child);
            }
            for child in prev.drain(..start) {
                self.remove(child);
            }
            let incoming = range.len() - prev.len();
            prev.reserve_exact(incoming);
            prev.resize(range.len(), NodeId::null());
            prev.rotate_right(old_start.saturating_sub(range.start).min(incoming));
            take(&mut prev)
        } else {
            vec![NodeId::null(); range.len()]
        };
        for (pos, i) in range.enumerate() {
            let key = items(&self.model)[i];
            debug_assert!(
                !next[..pos].iter().any(|&n| self.key(n) == Some(key)),
                "duplicate row key"
            );
            let old = if next[pos].is_null() {
                prev.iter()
                    .position(|&n| self.key(n) == Some(key))
                    .map(|p| prev.swap_remove(p))
            } else {
                debug_assert_eq!(self.key(next[pos]), Some(key));
                Some(next[pos])
            };
            let child =
                old.unwrap_or_else(|| self.mount(Some(id), None, row(&self.model, key).key(key)).0);
            let rect = Rect::new(r.x, r.y + i as f32 * h - offset, (r.w - 12.).max(0.), h);
            let was = self.nodes[child].rect;
            if old.is_some() && was.x == rect.x && was.w == rect.w && was.h == rect.h {
                self.translate(child, rect.y - was.y)
            } else {
                self.layout(child, rect)
            }
            next[pos] = child;
        }
        for n in prev {
            self.remove(n)
        }
        self.nodes[id].children = next;
        self.retarget = true;
        for i in 0..self.statuses.len() {
            if let Some(node) = self.nodes.get(self.statuses[i])
                && let Kind::Status(k, _) = node.view.kind
                && Some(k) == key
            {
                self.mark(node.rect)
            }
        }
    }
    fn overlay(&mut self) {
        let dialog = self.model.dialog();
        if self.modal.is_none() && dialog.is_none() {
            self.refresh();
            return;
        }
        let old = self.modal.take();
        if let Some(m) = dialog {
            let opening = old.is_none();
            let restore = self.controls.focus;
            let root = self.mount(None, old.map(|o| o.root), m.body).0;
            self.modal = Some(Overlay {
                root,
                width: m.width,
                height: m.height,
                dismiss: m.dismiss,
            });
            self.layout(root, Dialog::bounds(self.screen, m.width, m.height));
            self.refresh();
            if opening {
                self.controls.focus = restore;
                if let Some(t) = self.targets.iter().find(|t| t.enabled) {
                    self.dialog.show(&mut self.controls, t.id)
                } else {
                    self.dialog.show(&mut self.controls, 0);
                    self.controls.focus = None
                }
            }
        } else if let Some(m) = old {
            self.remove(m.root);
            self.dialog.close(&mut self.controls);
            self.refresh();
        }
        self.mark(self.screen)
    }
    pub(super) fn refresh(&mut self) {
        if !self.retarget {
            return;
        }
        self.targets.clear();
        self.active.clear();
        self.lists.clear();
        self.fields.clear();
        self.statuses.clear();
        self.collect(
            self.modal.as_ref().map_or(self.root, |m| m.root),
            self.screen,
        );
        self.retarget = false;
        for slot in [
            &mut self.controls.focus,
            &mut self.controls.hot,
            &mut self.controls.pressed,
        ] {
            if slot.is_some_and(|s| !self.targets.iter().any(|t| t.enabled && t.id == s)) {
                *slot = None
            }
        }
    }
    fn collect(&mut self, id: NodeId, clip: Rect) {
        let n = &self.nodes[id];
        let v = &n.view;
        let clip = intersection(clip, n.rect);
        if !v.enabled {
            return;
        }
        if matches!(v.kind, Kind::Status(..)) {
            self.statuses.push(id)
        }
        if matches!(v.kind, Kind::List(..)) {
            self.lists.push(id)
        }
        if matches!(v.kind, Kind::Field(..)) {
            self.fields.push(id)
        }
        if v.click.is_some()
            || matches!(
                v.kind,
                Kind::List(..) | Kind::Field(..) | Kind::Menu(..) | Kind::Canvas(_, Some(_))
            )
        {
            self.active.push(id);
            self.targets.push(Target::new(token(id), clip));
        }
        for i in 0..n.children.len() {
            self.collect(self.nodes[id].children[i], clip)
        }
    }
    pub(super) fn resize(&mut self, v: Viewport) {
        // prepare() can observe a new viewport before another event arrives.
        // A pending scroll hint belongs to the old geometry.
        self.hint = None;
        self.screen = Rect::new(0., 0., v.width, v.height);
        self.layout(self.root, self.screen);
        if let Some(m) = &self.modal {
            self.layout(m.root, Dialog::bounds(self.screen, m.width, m.height))
        }
        self.refresh();
        self.mark(self.screen)
    }
    pub(super) fn begin(&mut self) {
        self.pieces.clear();
        self.damage = None;
        self.hint = None;
        self.stats = Stats::default()
    }
    pub(super) fn result(&self) -> Update {
        if self.damage.is_some() {
            Update::Redraw
        } else {
            Update::Idle
        }
    }
    pub fn dispatch(&mut self, msg: M::Msg) -> Update {
        self.batch([msg])
    }
    pub fn batch(&mut self, msgs: impl IntoIterator<Item = M::Msg>) -> Update {
        self.begin();
        self.commit(msgs);
        self.result()
    }
    pub(super) fn commit(&mut self, msgs: impl IntoIterator<Item = M::Msg>) {
        let mut c = Changes::default();
        for msg in msgs {
            self.model.update(msg, &mut c)
        }
        if !c.topics.is_empty() || c.scroll.is_some() {
            let affected: Vec<_> = self
                .nodes
                .iter()
                .filter_map(|(id, n)| {
                    (n.view.topic.is_some_and(|t| c.topics.contains(&t))
                        || (matches!(n.view.kind, Kind::List(..))
                            && c.scroll.is_some_and(|(k, _)| Some(k) == n.view.key)))
                    .then_some(id)
                })
                .collect();
            for id in affected {
                let Some(n) = self.nodes.get(id) else {
                    continue;
                };
                if n.view.topic.is_none_or(|t| !c.topics.contains(&t))
                    && !matches!(n.view.kind, Kind::List(..))
                {
                    continue;
                }
                let damage = if n.view.measure.is_some()
                    && let Some(parent) = n.parent
                    && matches!(self.nodes[parent].view.kind, Kind::Flow(..))
                    && self.measure(id, self.nodes[parent].rect)
                {
                    self.layout(parent, self.nodes[parent].rect);
                    parent
                } else {
                    id
                };
                match self.nodes[id].view.kind {
                    Kind::Bind(build) => {
                        if self.bind(id, build) {
                            self.layout(id, self.nodes[id].rect)
                        }
                    }
                    Kind::List(..) => {
                        self.sync_rows(
                            id,
                            c.scroll
                                .filter(|(k, _)| Some(*k) == self.nodes[id].view.key)
                                .map(|(_, v)| v),
                        );
                        if let Kind::List(spec, state) = &mut self.nodes[id].view.kind
                            && state
                                .selected
                                .is_some_and(|k| !(spec.items)(&self.model).contains(&k))
                        {
                            state.selected = None
                        }
                    }
                    _ => {}
                }
                #[cfg(feature = "motion")]
                self.retarget_motion(id);
                self.dirty(damage)
            }
        }
        if c.overlay {
            self.overlay()
        }
        self.refresh();
        if let Some(key) = c.focus
            && let Some(&id) = self.active.iter().find(|&&id| self.key(id) == Some(key))
        {
            if let Some(old) = self.focus() {
                self.dirty(old)
            }
            self.controls.focus(token(id));
            self.dirty(id)
        }
    }
}
