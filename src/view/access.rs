use super::*;
use crate::accessibility::{bounds, root, text_run};
use accesskit::{self as ax, Action, ActionData, ActionRequest, Node, Role as AR, TreeUpdate};
use tree::{intersection, token};
fn key(id: NodeId) -> ax::NodeId {
    ax::NodeId(id.data().as_ffi())
}
// SlotMap's live generations are odd. Reserve the paired even generation for text.
fn run(id: NodeId) -> ax::NodeId {
    ax::NodeId(key(id).0 ^ (1 << 32))
}
impl<M: Model> Runtime<M> {
    pub(super) fn text_patch(&self, v: Viewport) -> Option<TreeUpdate> {
        let id = self.focus()?;
        let n = &self.nodes[id];
        let dirty = self.damage?;
        if !matches!(n.view.kind, Kind::Field(..))
            || self.stats.invalidated != 0
            || self.stats.laid_out != 0
            || self.stats.rebuilt != 0
            || self.stats.created != 0
            || self.stats.removed != 0
            || self.menu.is_some()
            || self.row_of(id).is_some()
            || intersection(dirty, n.rect) != dirty
        {
            return None;
        }
        let mut update = root(v, "WitchUI");
        self.append(&mut update, 0, id, self.screen, v.scale);
        update.tree = None;
        update.nodes.remove(0);
        (update.focus == key(id) && update.nodes.len() == 2).then_some(update)
    }
    pub(super) fn snapshot(&self, v: Viewport) -> TreeUpdate {
        let mut update = root(v, "WitchUI");
        let id = self.modal.as_ref().map_or(self.root, |m| m.root);
        self.append(&mut update, 0, id, self.screen, v.scale);
        update
    }
    fn append(&self, out: &mut TreeUpdate, parent: usize, id: NodeId, clip: Rect, scale: f32) {
        let n = &self.nodes[id];
        let r = intersection(n.rect, clip);
        if r.w <= 0. || r.h <= 0. {
            return;
        }
        let sem = self.semantics(id).unwrap();
        let list_parent = n.parent.and_then(|p| {
            let node = &self.nodes[p];
            if let Kind::List(_, s) = &node.view.kind {
                Some((node, s))
            } else {
                None
            }
        });
        let role = if list_parent.is_some() {
            AR::ListItem
        } else if self.modal.as_ref().is_some_and(|m| m.root == id) {
            AR::Dialog
        } else {
            match sem.role {
                Role::Label => AR::Label,
                Role::Checkbox => AR::CheckBox,
                Role::Switch => AR::Switch,
                Role::Button => AR::Button,
                Role::TextField => AR::TextInput,
                Role::ComboBox => AR::ComboBox,
                Role::List => AR::List,
                Role::Canvas | Role::Group if sem.name.is_empty() => {
                    for &child in &n.children {
                        self.append(out, parent, child, r, scale)
                    }
                    return;
                }
                _ => AR::Group,
            }
        };
        let mut node = Node::new(role);
        let b = bounds(r, scale);
        node.set_bounds(b);
        if !sem.name.is_empty() {
            node.set_label(sem.name)
        }
        if !sem.enabled {
            node.set_disabled()
        }
        if let Some(value) = sem.checked {
            node.set_toggled(value.into())
        }
        if let Some((list, s)) = list_parent {
            let pos = list.children.iter().position(|&c| c == id).unwrap();
            node.set_position_in_set(s.start + pos);
            node.set_selected(s.selected == n.view.key)
        }
        if sem.enabled && self.active.contains(&id) {
            node.add_action(Action::Focus)
        }
        if sem.enabled && n.view.click.is_some() {
            node.add_action(Action::Click)
        }
        match &n.view.kind {
            Kind::Field(input, ..) => {
                node.add_action(Action::SetValue);
                let text = text_run(&mut node, run(id), input.text_state(), b);
                out.nodes.push((run(id), text));
            }
            Kind::Menu(d, items, _) => {
                node.set_value(items[d.selected]);
                node.set_expanded(d.open);
                node.add_action(Action::Click);
                node.add_action(Action::Increment);
                node.add_action(Action::Decrement)
            }
            Kind::List(spec, state) => {
                let len = (spec.items)(&self.model).len();
                node.set_size_of_set(len);
                let limit = VirtualList::limit(n.rect, len, state.height);
                node.set_scroll_y_min(0.);
                node.set_scroll_y_max((limit * scale) as f64);
                node.set_scroll_y((state.list.offset * scale) as f64);
                if state.list.offset > 0. {
                    node.add_action(Action::ScrollUp)
                }
                if state.list.offset < limit {
                    node.add_action(Action::ScrollDown)
                }
            }
            _ => {}
        }
        if sem.focused {
            out.focus = key(id)
        }
        out.nodes[parent].1.push_child(key(id));
        let index = out.nodes.len();
        out.nodes.push((key(id), node));
        for &child in &n.children {
            self.append(out, index, child, r, scale)
        }
    }
    pub(super) fn action(&mut self, req: ActionRequest) -> Update {
        self.begin();
        if req.target_tree != ax::TreeId::ROOT {
            return Update::Idle;
        }
        let Some(id) = self
            .active
            .iter()
            .copied()
            .find(|&i| key(i) == req.target_node)
        else {
            return Update::Idle;
        };
        if let Some(menu) = self.menu.take()
            && let Kind::Menu(d, ..) = &mut self.nodes[menu].view.kind
        {
            d.open = false;
            self.mark(self.screen)
        }
        if let Some(old) = self.focus()
            && old != id
        {
            if let Kind::Field(field, ..) = &mut self.nodes[old].view.kind {
                field.blur()
            }
            self.dirty(old)
        }
        self.controls.focus(token(id));
        self.dirty(id);
        let n = &mut self.nodes[id];
        let r = n.rect;
        match (req.action, req.data, &mut n.view.kind) {
            (Action::SetValue, Some(ActionData::Value(s)), Kind::Field(field, _, change, ..)) => {
                field.set(&s);
                let msg = change(field.value().to_owned());
                self.commit([msg])
            }
            (
                Action::SetTextSelection,
                Some(ActionData::SetTextSelection(sel)),
                Kind::Field(field, ..),
            ) if sel.anchor.node == run(id) && sel.focus.node == run(id) => {
                field.select_chars(sel.anchor.character_index, sel.focus.character_index)
            }
            (Action::ScrollDown | Action::ScrollUp, _, Kind::List(..)) => {
                let direction = if req.action == Action::ScrollDown {
                    1.
                } else {
                    -1.
                };
                self.route(Event::Scroll {
                    at: point(r.x + 1., r.y + 1.),
                    delta: point(0., direction * r.h),
                    modifiers: Modifiers::default(),
                });
                self.hint = None
            }
            (Action::Increment | Action::Decrement, _, Kind::Menu(d, items, change)) => {
                let next = if req.action == Action::Increment {
                    (d.selected + 1).min(items.len() - 1)
                } else {
                    d.selected.saturating_sub(1)
                };
                d.selected = next;
                let msg = change(next);
                self.commit([msg])
            }
            (Action::Click, _, _) => self.route(Event::Key {
                key: Key::Enter,
                pressed: true,
                modifiers: Modifiers::default(),
            }),
            _ => {}
        }
        self.result()
    }
}
