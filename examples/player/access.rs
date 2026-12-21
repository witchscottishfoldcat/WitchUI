use super::*;
use ax::Action as A;
use witchui::accesskit::{self as ax, ActionData, Node, NodeId, Role};
fn append(t: &mut ax::TreeUpdate, id: u64, n: Node) {
    t.nodes[0].1.push_child(NodeId(id));
    t.nodes.push((NodeId(id), n))
}
impl Player {
    pub(super) fn tree(&self, v: Viewport) -> ax::TreeUpdate {
        let l = self.layout();
        let mut tree = accessibility::root(v, "Witch Radio");
        let box_of = |r| accessibility::bounds(r, v.scale);
        for (id, r, title) in [
            (1, l.play, if self.playing { "暂停" } else { "播放" }),
            (2, l.prev, "上一首"),
            (3, l.next, "下一首"),
            (4, l.mode, "单曲循环"),
            (5, l.like, "收藏"),
            (6, Rect { w: 97., ..l.tabs }, "正在播放"),
            (
                7,
                Rect {
                    x: l.tabs.x + 97.,
                    w: 97.,
                    ..l.tabs
                },
                "全部曲目",
            ),
            (8, l.reduce, "减少动态效果"),
        ] {
            if id <= 5 && self.library {
                continue;
            }
            let checked = match id {
                4 => Some(self.repeat),
                5 => Some(self.liked[self.id]),
                8 => Some(self.quiet()),
                _ => None,
            };
            let mut n = Node::new(if checked.is_some() {
                Role::Switch
            } else {
                Role::Button
            });
            if let Some(on) = checked {
                n.set_toggled(on.into())
            }
            n.set_label(title);
            n.set_bounds(box_of(r));
            n.add_action(A::Click);
            append(&mut tree, id, n)
        }
        if !self.library {
            for (id, r, title, value, max, step) in [
                (9, l.knob, "音量", self.level as f64 * 100., 100., 5.),
                (
                    10,
                    l.wave,
                    "播放进度（秒）",
                    self.position,
                    song(self.id).3 as f64,
                    5.,
                ),
            ] {
                let mut n = Node::new(Role::Slider);
                n.set_label(title);
                n.set_bounds(box_of(r));
                n.set_numeric_value(value);
                n.set_min_numeric_value(0.);
                n.set_max_numeric_value(max);
                n.set_numeric_value_step(step);
                for a in [A::Increment, A::Decrement, A::SetValue] {
                    n.add_action(a)
                }
                append(&mut tree, id, n);
            }
            let mut title = Node::new(Role::Label);
            let s = song(self.id);
            title.set_value(format!("{} · {}", s.0, s.1));
            title.set_bounds(box_of(Rect::new(l.wave.x, l.hero.y + 14., l.wave.w, 84.)));
            append(&mut tree, 14, title);
        }
        let mut field = Node::new(Role::TextInput);
        field.set_label("搜索曲目、艺人或编号");
        let b = box_of(l.search);
        field.set_bounds(b);
        field.add_action(A::Focus);
        field.add_action(A::SetValue);
        let run = accessibility::text_run(&mut field, NodeId(12), self.query.text_state(), b);
        append(&mut tree, 11, field);
        tree.nodes.push((NodeId(12), run));
        if self.editing {
            tree.focus = NodeId(11)
        }
        let mut queue = Node::new(Role::List);
        queue.set_label("曲目列表");
        queue.set_bounds(box_of(l.queue));
        queue.set_size_of_set(self.count());
        queue.add_action(A::ScrollUp);
        queue.add_action(A::ScrollDown);
        for i in self.list.range(l.queue, self.count(), ROW) {
            let id = self.item(i);
            let s = song(id);
            let mut row = Node::new(Role::ListItem);
            row.set_label(format!("{} · {} · {}", s.0, s.1, s.2));
            row.set_position_in_set(i);
            row.set_selected(self.id == id);
            row.add_action(A::Click);
            let r = self.list.bounds(l.queue, i, ROW);
            let y = r.y.max(l.queue.y);
            row.set_bounds(box_of(Rect {
                y,
                h: (r.y + r.h).min(l.queue.y + l.queue.h) - y,
                ..r
            }));
            let key = NodeId(id as u64 + 100);
            queue.push_child(key);
            tree.nodes.push((key, row))
        }
        append(&mut tree, 13, queue);
        tree
    }
    pub(super) fn ax_action(&mut self, req: ax::ActionRequest) -> Update {
        if req.target_tree != ax::TreeId::ROOT {
            return Update::Idle;
        }
        self.hint = None;
        self.dirty = None;
        let id = req.target_node.0;
        match (id, req.action, req.data) {
            (1..=8, A::Click, _) if !self.library || id > 5 => self.activate(
                [
                    Action::Play,
                    Action::Prev,
                    Action::Next,
                    Action::Mode,
                    Action::Like,
                    Action::Player,
                    Action::Library,
                    Action::Reduce,
                ][id as usize - 1],
            ),
            (9 | 10, A::Increment | A::Decrement | A::SetValue, data) if !self.library => {
                let old = if id == 9 {
                    self.level as f64 * 100.
                } else {
                    self.position
                };
                let value = match data {
                    Some(ActionData::NumericValue(n)) if n.is_finite() => n,
                    _ if req.action == A::Increment => old + 5.,
                    _ if req.action == A::Decrement => old - 5.,
                    _ => return Update::Idle,
                };
                if id == 9 {
                    self.set_volume(value as f32 / 100.)
                } else {
                    self.position = value.clamp(0., song(self.id).3 as f64)
                }
            }
            (11, A::Focus, _) => self.editing = true,
            (11, A::SetValue, Some(ActionData::Value(value))) => {
                self.query.set(&value);
                self.editing = true;
                self.filter()
            }
            (11, A::SetTextSelection, Some(ActionData::SetTextSelection(s)))
                if s.anchor.node == NodeId(12) && s.focus.node == NodeId(12) =>
            {
                self.editing = true;
                self.query
                    .select_chars(s.anchor.character_index, s.focus.character_index)
            }
            (13, A::ScrollUp | A::ScrollDown, _) => {
                let r = self.layout().queue;
                self.list.offset += if req.action == A::ScrollUp { -r.h } else { r.h };
                self.list.clamp(r, self.count(), ROW)
            }
            (100.., A::Click, _) => {
                let k = (id - 100) as usize;
                if !self
                    .list
                    .range(self.layout().queue, self.count(), ROW)
                    .any(|i| self.item(i) == k)
                {
                    return Update::Idle;
                }
                self.activate(Action::Track(k))
            }
            _ => return Update::Idle,
        }
        self.all();
        Update::Redraw
    }
}
