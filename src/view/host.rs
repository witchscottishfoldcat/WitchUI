use super::*;
use tree::{intersection, token};

impl<M: Model> Runtime<M> {
    fn scroll(&mut self, e: Event<'_>) -> bool {
        if !matches!(
            e,
            Event::Scroll { .. } | Event::Pointer { .. } | Event::Focus(false)
        ) {
            return false;
        }
        for i in 0..self.lists.len() {
            let id = self.lists[i];
            let n = &mut self.nodes[id];
            let r = n.rect;
            let Kind::List(spec, state) = &mut n.view.kind else {
                continue;
            };
            let previous = state.list.offset;
            let Some(changed) =
                state
                    .list
                    .handle(e, r, (spec.items)(&self.model).len(), state.height)
            else {
                continue;
            };
            if changed {
                #[cfg(feature = "motion")]
                let can_reuse = self.tracks.is_empty();
                #[cfg(not(feature = "motion"))]
                let can_reuse = true;
                if can_reuse && state.hot.is_none() && matches!(e, Event::Scroll { .. }) {
                    self.hint = Some(ScrollHint {
                        content: Rect { w: r.w - 12., ..r },
                        delta: state.list.offset - previous,
                    })
                }
                self.controls.pressed = None;
                self.controls.hot = None;
                self.sync_rows(id, None);
                self.refresh();
                self.mark(r);
                if self
                    .damage
                    .is_some_and(|d| d.x != r.x || d.w != r.w || d.y != r.y)
                {
                    self.hint = None
                }
            }
            return true;
        }
        false
    }
    pub(super) fn row_of(&self, mut id: NodeId) -> Option<(NodeId, usize)> {
        while let Some(p) = self.nodes[id].parent {
            if matches!(self.nodes[p].view.kind, Kind::List(..)) {
                return Some((p, self.key(id)?));
            }
            id = p;
        }
        None
    }
    fn row_state(&mut self, id: NodeId, key: Option<usize>, select: bool) {
        let n = &mut self.nodes[id];
        let Kind::List(_, s) = &mut n.view.kind else {
            return;
        };
        let slot = if select { &mut s.selected } else { &mut s.hot };
        if *slot == key {
            return;
        }
        let old = std::mem::replace(slot, key);
        for i in 0..n.children.len() {
            let child = self.nodes[id].children[i];
            let k = self.key(child);
            if k == old || k == key {
                self.mark(intersection(self.nodes[id].rect, self.nodes[child].rect))
            }
        }
    }
    fn navigate(&mut self, id: NodeId, key: Key) {
        let n = &mut self.nodes[id];
        let r = n.rect;
        let Kind::List(spec, s) = &mut n.view.kind else {
            return;
        };
        let items = (spec.items)(&self.model);
        if items.is_empty() {
            return;
        }
        let pos = s.selected.and_then(|k| items.iter().position(|&x| x == k));
        let i = pos.unwrap_or(s.start.min(items.len() - 1));
        let page = (r.h / s.height).floor().max(1.) as usize;
        let j = match key {
            Key::Home => 0,
            Key::End => items.len() - 1,
            Key::Down => (i + usize::from(pos.is_some())).min(items.len() - 1),
            Key::Up => i.saturating_sub(1),
            Key::PageDown => (i + page).min(items.len() - 1),
            Key::PageUp => i.saturating_sub(page),
            Key::Space | Key::Enter => {
                let k = items[i];
                let msg = if key == Key::Space {
                    (spec.toggle)(k)
                } else {
                    (spec.activate)(k)
                };
                self.row_state(id, Some(k), true);
                self.commit([msg]);
                return;
            }
            _ => return,
        };
        let k = items[j];
        let prev = s.list.offset;
        s.list.reveal(r, j, s.height);
        let moved = prev != s.list.offset;
        self.controls.focus = Some(token(id));
        self.row_state(id, Some(k), true);
        if moved {
            self.sync_rows(id, None);
            self.refresh();
            self.mark(r)
        }
    }
    pub(super) fn route(&mut self, e: Event<'_>) {
        if let Event::Resize(size) = e {
            self.resize(size);
            return;
        }
        if let Some(id) = self.menu {
            let n = &mut self.nodes[id];
            if let Kind::Menu(menu, items, msg) = &mut n.view.kind {
                let old = menu.highlighted();
                let event = menu.handle(e, n.rect, items.len());
                let invalidate = old != menu.highlighted() || !menu.open;
                if !menu.open {
                    self.menu = None
                }
                let msg = *msg;
                if invalidate {
                    self.mark(self.screen)
                }
                if let MenuEvent::Changed(i) = event {
                    self.commit([msg(i)])
                }
                return;
            }
        }
        if let Some(m) = &self.modal
            && Dialog::dismiss(e, self.nodes[m.root].rect)
        {
            self.commit([m.dismiss.clone()]);
            return;
        }
        if self.scroll(e) {
            return;
        }
        let before = self.controls;
        let reply = if matches!(
            e,
            Event::Key {
                key: Key::Tab,
                pressed: true,
                ..
            }
        ) {
            // A virtual list is a single tab stop. Navigation within it uses arrows.
            let targets: Vec<_> = self
                .targets
                .iter()
                .zip(&self.active)
                .filter_map(|(t, &id)| self.row_of(id).is_none().then_some(*t))
                .collect();
            self.controls.handle(e, &targets)
        } else {
            self.controls.handle(e, &self.targets)
        };
        let focus = self.focus();
        if before != self.controls {
            let after = self.controls;
            for (old, new, focus) in [
                (before.hot, after.hot, false),
                (before.pressed, after.pressed, false),
                (before.focus, after.focus, true),
            ] {
                if old == new && (!focus || before.keyboard == after.keyboard) {
                    continue;
                }
                for t in [old, new].into_iter().flatten() {
                    if let Some(id) = self.lookup(t) {
                        if let Some((list, k)) = self.row_of(id) {
                            if !focus
                                && before.hot != after.hot
                                && (before.hot == Some(t) || after.hot == Some(t))
                            {
                                self.row_state(list, (after.hot == Some(t)).then_some(k), false)
                            }
                        } else if !matches!(self.nodes[id].view.kind, Kind::List(..)) {
                            self.mark(inset(self.nodes[id].rect, -3.))
                        }
                    }
                }
            }
            if before.focus != self.controls.focus
                && let Some(old) = before.focus.and_then(|t| self.lookup(t))
                && let Kind::Field(input, ..) = &mut self.nodes[old].view.kind
            {
                input.blur()
            }
        }
        // Captured drags stay on the press target. Uncaptured moves follow hit testing.
        let recipient = match e {
            Event::Pointer {
                phase: Pointer::Move,
                ..
            } => self.controls.hot.and_then(|t| self.lookup(t)),
            Event::Pointer {
                phase: Pointer::Leave,
                ..
            } => before.hot.and_then(|t| self.lookup(t)),
            Event::Pointer {
                phase: Pointer::Up | Pointer::Drag | Pointer::Cancel,
                ..
            } => before.pressed.and_then(|t| self.lookup(t)),
            _ => focus,
        };
        if let Some(id) = recipient {
            let n = &mut self.nodes[id];
            let r = n.rect;
            if Some(id) == focus
                && let Kind::Field(input, _, change, submit, escape) = &mut n.view.kind
            {
                let message = if matches!(
                    e,
                    Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    }
                ) {
                    escape.clone()
                } else {
                    match input.handle(e, r) {
                        Edit::Changed => {
                            let msg = change(input.value().into());
                            self.mark(Rect::new(
                                r.x + 10.,
                                r.y + 1.,
                                (r.w - 20.).max(1.),
                                r.h - 2.,
                            ));
                            Some(msg)
                        }
                        Edit::Submit => submit.clone(),
                        Edit::Redraw => {
                            self.mark(Rect::new(
                                r.x + 10.,
                                r.y + 1.,
                                (r.w - 20.).max(1.),
                                r.h - 2.,
                            ));
                            None
                        }
                        Edit::Pass => None,
                    }
                };
                if let Some(msg) = message {
                    self.commit([msg])
                }
                return;
            }
            if let Kind::Canvas(_, Some(handler)) = n.view.kind
                && let Some(msg) = handler(&self.model, n.view.key.unwrap_or(0), r, e)
            {
                self.commit([msg]);
                return;
            }
        }
        if let Event::Key {
            key, pressed: true, ..
        } = e
            && let Some(id) = focus.or_else(|| self.lists.first().copied())
            && matches!(self.nodes[id].view.kind, Kind::List(..))
        {
            self.navigate(id, key);
            return;
        }
        if let Some(id) = reply.clicked.and_then(|t| self.lookup(t)) {
            if let Some((list, k)) = self.row_of(id) {
                self.row_state(list, Some(k), true);
                self.controls.focus = Some(token(list));
            }
            if let Kind::Menu(menu, ..) = &mut self.nodes[id].view.kind {
                menu.show();
                self.menu = Some(id);
                self.mark(self.screen)
            } else if let Some(msg) = self.nodes[id].view.click.clone() {
                self.commit([msg])
            }
        }
    }
}
fn overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y
}
impl<M: Model> Runtime<M> {
    fn paint_row(
        &self,
        child: NodeId,
        state: &tree::Scroll,
        f: &mut Frame<'_>,
        r: Rect,
        stats: &mut Stats,
    ) {
        let t = self.theme;
        let k = self.key(child);
        let active = state.selected == k;
        let hot = state.hot == k;
        if active || hot {
            f.fill(inset(r, 1.), if active { t.tint } else { t.hover }, 6.)
        }
        stats.rows_painted += 1;
        self.paint(child, f, Some((hot, active)), stats);
        f.fill(Rect::new(r.x, r.y + r.h - 1., r.w, 1.), 0xeef0f4, 0.);
    }
    fn paint(&self, id: NodeId, f: &mut Frame<'_>, row: Option<(bool, bool)>, stats: &mut Stats) {
        let n = &self.nodes[id];
        let v = &n.view;
        let r = n.rect;
        let t = self.theme;
        let c = &self.controls;
        let target = Target::new(token(id), r).enabled(v.enabled);
        let focused = c.focus == Some(target.id);
        let dirty = f.dirty();
        if !overlaps(if c.keyboard { inset(r, -3.) } else { r }, dirty) || r.w <= 0. || r.h <= 0. {
            return;
        }
        let (hot, selected) = row.unwrap_or((c.hot == Some(target.id), false));
        if let Some(color) = v.bg {
            f.fill(r, color, 0.)
        }
        stats.painted += 1;
        match &v.kind {
            Kind::Flow(..) | Kind::Bind(_) => {
                for &child in &n.children {
                    self.paint(child, f, row, stats)
                }
            }
            Kind::Space => {}
            Kind::Label(s, style) => label(f, r, s, *style),
            Kind::Button(style, s) => style.draw(f, target, s, c, t),
            Kind::Field(input, hint, ..) => {
                if intersection(inset(r, 1.), dirty) == dirty {
                    f.fill(dirty, t.surface, 0.);
                    input.paint_content(f, r, hint, focused, t)
                } else {
                    input.paint(f, r, hint, focused, t)
                }
            }
            Kind::Menu(menu, items, _) => menu.draw(f, target, items, c, t),
            Kind::Check(s, on) => {
                c.ring(f, target, t);
                Checkbox::draw(
                    f,
                    if s.is_empty() {
                        r
                    } else {
                        Rect { w: 19., ..r }
                    },
                    *on,
                    hot,
                    t,
                );
                if !s.is_empty() {
                    label(
                        f,
                        Rect {
                            x: r.x + 29.,
                            w: r.w - 29.,
                            ..r
                        },
                        s,
                        Text::new(14., t.ink),
                    )
                }
            }
            Kind::Switch(s, on) => {
                c.ring(f, target, t);
                label(f, r, s, Text::new(14., if hot { t.accent } else { t.ink }));
                #[cfg(feature = "motion")]
                if let Some(b) = &v.motion {
                    Switch::draw_progress(f, r, b.value, t);
                    return;
                }
                Switch::draw(f, r, *on, t)
            }
            Kind::Canvas(draw, _) | Kind::Status(_, draw) => {
                let visible = if let Kind::Status(key, _) = v.kind {
                    self.nodes.values().find_map(|list| {
                        if let Kind::List(_, s) = &list.view.kind
                            && list.view.key == Some(key)
                        {
                            Some((s.start, s.start + list.children.len()))
                        } else {
                            None
                        }
                    })
                } else {
                    None
                };
                c.ring(f, target, t);
                draw(
                    &self.model,
                    f,
                    Paint {
                        #[cfg(feature = "motion")]
                        animated: v.motion.as_ref().map(|b| b.value),
                        visible,
                        item: row.and_then(|_| self.row_of(id).map(|(_, k)| k)),
                        key: v.key.unwrap_or_default(),
                        bounds: r,
                        theme: t,
                        hot,
                        selected,
                        pressed: c.pressed == Some(target.id),
                        focused,
                    },
                )
            }
            Kind::List(spec, state) => {
                let count = (spec.items)(&self.model).len();
                if count == 0 {
                    centered(f, r, spec.empty, Text::new(16., t.muted))
                }
                state.list.draw(f, r, count, state.height, |f, i, r| {
                    let child = n.children[i - state.start];
                    self.paint_row(child, state, f, r, stats);
                })
            }
        }
    }
}
impl<M: Model> App for Runtime<M> {
    #[cfg(feature = "accessibility")]
    fn accessibility_text_patch(&self, v: Viewport) -> Option<accesskit::TreeUpdate> {
        self.text_patch(v)
    }
    #[cfg(feature = "accessibility")]
    fn supports_accessibility(&self) -> bool {
        true
    }
    #[cfg(feature = "accessibility")]
    fn accessibility(&self, v: Viewport) -> Option<accesskit::TreeUpdate> {
        Some(self.snapshot(v))
    }
    #[cfg(feature = "accessibility")]
    fn perform(&mut self, req: accesskit::ActionRequest) -> Update {
        self.action(req)
    }

    fn text_state(&self) -> Option<TextState<'_>> {
        match &self.nodes[self.focus()?].view.kind {
            Kind::Field(field, ..) => Some(field.text_state()),
            _ => None,
        }
    }
    fn ime(&mut self, edit: Ime<'_>) -> Update {
        if let Some(id) = self.focus()
            && matches!(self.nodes[id].view.kind, Kind::Field(..))
        {
            self.begin();
            let n = &mut self.nodes[id];
            let r = n.rect;
            if let Kind::Field(field, _, change, ..) = &mut n.view.kind {
                let msg =
                    (field.ime(edit) == Edit::Changed).then(|| change(field.value().to_owned()));
                self.mark(Rect::new(
                    r.x + 10.,
                    r.y + 1.,
                    (r.w - 20.).max(1.),
                    r.h - 2.,
                ));
                if let Some(msg) = msg {
                    self.commit([msg])
                }
            }
            self.result()
        } else {
            self.event(edit.event())
        }
    }

    #[cfg(feature = "motion")]
    fn wants_frame(&self) -> bool {
        !self.tracks.is_empty()
    }
    #[cfg(feature = "motion")]
    fn advance(&mut self, delta: std::time::Duration, reduced: bool) -> Update {
        self.begin();
        let mut tracks = std::mem::take(&mut self.tracks);
        tracks.advance(delta, reduced, |sample| {
            if let Some(n) = self.nodes.get_mut(sample.key)
                && let Some(b) = &mut n.view.motion
                && b.value != sample.value
            {
                b.value = sample.value;
                self.dirty(sample.key)
            }
        });
        self.tracks = tracks;
        self.result()
    }
    #[cfg(feature = "motion")]
    fn trim(&mut self) {
        self.tracks.trim()
    }

    fn damage_regions(&self) -> &[Rect] {
        if self.hint.is_some() {
            &[]
        } else {
            &self.pieces
        }
    }
    fn damage(&self) -> Option<Rect> {
        self.damage
    }
    fn scroll_hint(&self) -> Option<ScrollHint> {
        self.hint
    }
    fn event(&mut self, e: Event<'_>) -> Update {
        self.begin();
        self.route(e);
        self.result()
    }
    fn prepare(&mut self, f: &Frame<'_>) {
        let v = f.viewport();
        if v.width != self.screen.w || v.height != self.screen.h {
            self.resize(v)
        }
        self.stats.painted = 0;
        self.stats.rows_painted = 0;
        for &id in &self.fields {
            let n = &mut self.nodes[id];
            if let Kind::Field(input, ..) = &mut n.view.kind {
                input.prepare(
                    f,
                    n.rect,
                    self.controls.focus == Some(token(id)),
                    self.theme,
                )
            }
        }
    }
    #[cfg(feature = "vector")]
    fn retained_planes(&self) -> bool {
        self.planes.is_some()
    }
    fn draw(&mut self, f: &mut Frame<'_>) {
        #[cfg(feature = "vector")]
        if let Some(cache) = &mut self.planes
            && f.dirty() == self.screen
        {
            let screen = self.screen;
            // Opening a modal removes the background list from the focus
            // scope. Split at the panel instead of falling back to a single
            // viewport-sized image; validation changes touch only the center.
            // Integral boundaries avoid fractional seams when the window is odd.
            let r = if let Some(m) = &self.modal {
                let b = self.nodes[m.root].rect;
                let left = b.x.floor();
                let top = b.y.floor();
                intersection(
                    Rect::new(
                        left,
                        top,
                        (b.x + b.w).ceil() - left,
                        (b.y + b.h).ceil() - top,
                    ),
                    screen,
                )
            } else {
                self.lists
                    .first()
                    .map_or(screen, |id| intersection(self.nodes[*id].rect, screen))
            };
            let right = r.x + r.w;
            let bottom = r.y + r.h;
            let slices = [
                Rect::new(0., 0., r.x, screen.h),
                Rect::new(right, 0., screen.w - right, screen.h),
                Rect::new(r.x, 0., r.w, r.y),
                r,
                Rect::new(r.x, bottom, r.w, screen.h - bottom),
            ];
            for (i, rect) in slices.iter().enumerate() {
                if cache[i].0 != *rect {
                    cache[i] = (*rect, (cache[i].1 & !7).wrapping_add(8) + i as u64 + 1);
                }
            }
            for (i, (b, version)) in (*cache).into_iter().enumerate() {
                if i == 3 && self.paint_rows(f, b) {
                    continue;
                }
                if b.w > 0. && b.h > 0. {
                    let _ = f.plane(b, version, |f| {
                        f.fill(b, self.theme.surface, 0.);
                        self.paint_pass(&mut f.region(b));
                        Ok(())
                    });
                }
            }
            return;
        }
        self.paint_pass(f)
    }
}
impl<M: Model> Runtime<M> {
    /// Stable slots in painter order form a ring. A full row can move
    /// without rerasterization. Edge slices include the source offset in
    /// their cache key. Non-integral positions use the ordinary list plane.
    #[cfg(feature = "vector")]
    fn paint_rows(&mut self, f: &mut Frame<'_>, r: Rect) -> bool {
        use std::hash::{DefaultHasher, Hash, Hasher};
        if self.lists.len() != 1
            || self.modal.is_some()
            || self.menu.is_some()
            || r.w < 13.
            || r.h <= 0.
        {
            return false;
        }
        let id = self.lists[0];
        let n = &self.nodes[id];
        let Kind::List(spec, s) = &n.view.kind else {
            return false;
        };
        let cap = (r.h / s.height).ceil() as usize + 1;
        if cap > 48
            || n.rect != r
            || n.children.is_empty()
            || (spec.items)(&self.model).len() < cap
            || [s.list.offset, s.height, r.x, r.y, r.w, r.h]
                .iter()
                .any(|x| x.fract() != 0.)
        {
            return false;
        }
        let start = s.start;
        let mut bg = self.theme.surface;
        let mut ancestor = Some(id);
        while let Some(p) = ancestor {
            if let Some(color) = self.nodes[p].view.bg {
                bg = color;
                break;
            }
            ancestor = self.nodes[p].parent;
        }
        let mut stats = self.stats;
        let rail = Rect::new(r.x + r.w - 12., r.y, 12., r.h);
        for slot in 0..cap {
            let offset = (slot + cap - start % cap) % cap;
            if let Some(&child) = self.nodes[id].children.get(offset) {
                let whole = self.nodes[child].rect;
                let slice = intersection(r, whole);
                let mut hash = DefaultHasher::new();
                (child, self.row_epoch, whole.h.to_bits(), bg).hash(&mut hash);
                let stamp = hash.finish() | 1 << 63;
                let _ = f.row_plane(whole, slice, stamp, |f| {
                    f.fill(whole, bg, 0.);
                    self.paint_row(child, s, &mut f.region(whole), whole, &mut stats);
                    Ok(())
                });
            } else {
                // Keep the following slots at fixed indices even on exact row boundaries.
                let _ = f.plane(Rect::new(rail.x, rail.y, 1., 1.), u64::MAX, |_| Ok(()));
            }
        }
        self.stats = stats;
        let _ = f.plane(rail, 0, |f| {
            f.fill(rail, self.theme.surface, 0.);
            self.paint_pass(&mut f.region(rail));
            Ok(())
        });
        true
    }
    fn paint_pass(&mut self, f: &mut Frame<'_>) {
        let d = f.dirty();
        let mut stats = self.stats;
        // The native host already clears the damage. Do not traverse the
        // entire tree or paint dialog chrome for an opaque field interior.
        if self.menu.is_none()
            && self.theme.surface == 0xffffff
            && let Some(id) = self.focus()
            && let Kind::Field(input, hint, ..) = &self.nodes[id].view.kind
            && self.row_of(id).is_none()
            && intersection(inset(self.nodes[id].rect, 1.), d) == d
        {
            input.paint_content(f, self.nodes[id].rect, hint, true, self.theme);
            self.stats.painted += 1;
            return;
        }
        let opaque = self
            .modal
            .as_ref()
            .is_some_and(|m| intersection(inset(self.nodes[m.root].rect, 16.), d) == d);
        // Both native hosts clear dirty pixels to white, including scroll bands.
        if self.theme.surface != 0xffffff {
            f.fill(d, self.theme.surface, 0.);
        }
        if !opaque {
            self.paint(self.root, f, None, &mut stats)
        }
        if let Some(m) = &self.modal {
            if !opaque {
                self.dialog.draw(f, self.nodes[m.root].rect, self.theme)
            }
            self.paint(m.root, f, None, &mut stats)
        }
        if let Some(id) = self.menu {
            let n = &self.nodes[id];
            if let Kind::Menu(menu, items, _) = &n.view.kind {
                menu.popup_draw(f, n.rect, items, self.theme)
            }
        }
        self.stats = stats;
    }
}
