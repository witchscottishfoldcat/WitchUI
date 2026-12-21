#![cfg_attr(
    all(target_os = "windows", not(feature = "telemetry")),
    windows_subsystem = "windows"
)]
use std::{collections::VecDeque, time::Instant};
use witchui::{
    graphics::{Path, PathBuilder, Transform},
    widgets::{Edit, Input, Theme},
    *,
};
mod paint;
const TOP: f32 = 66.;
const BOTTOM: f32 = 54.;
const MIN: f32 = 0.10;
const MAX: f32 = 6.;
fn p(x: f32, y: f32) -> Point {
    Point { x, y }
}
fn add(a: Point, b: Point) -> Point {
    p(a.x + b.x, a.y + b.y)
}
fn sub(a: Point, b: Point) -> Point {
    p(a.x - b.x, a.y - b.y)
}
fn mul(a: Point, k: f32) -> Point {
    p(a.x * k, a.y * k)
}
fn dist(a: Point, b: Point) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}
fn in_rect(r: Rect, a: Point, margin: f32) -> bool {
    a.x >= r.x - margin
        && a.y >= r.y - margin
        && a.x <= r.x + r.w + margin
        && a.y <= r.y + r.h + margin
}
fn union(a: Rect, b: Rect) -> Rect {
    let x = a.x.min(b.x);
    let y = a.y.min(b.y);
    Rect::new(
        x,
        y,
        (a.x + a.w).max(b.x + b.w) - x,
        (a.y + a.h).max(b.y + b.h) - y,
    )
}
fn pad(r: Rect, m: f32) -> Rect {
    Rect::new(r.x - m, r.y - m, r.w + 2. * m, r.h + 2. * m)
}
fn overlap(a: Rect, b: Rect) -> bool {
    a.x <= b.x + b.w && b.x <= a.x + a.w && a.y <= b.y + b.h && b.y <= a.y + a.h
}
fn cubic(points: [Point; 4]) -> Path {
    let [a, b, c, d] = points;
    let mut path = PathBuilder::new();
    path.move_to(a).cubic_to(b, c, d);
    path.finish()
}
#[derive(Clone, Copy, Debug, PartialEq, Hash)]
enum Kind {
    Wave,
    Colors,
    Blend,
    Output,
    Custom,
}
#[derive(Clone, Debug, PartialEq)]
struct Node {
    at: Point,
    kind: Kind,
    title: String,
}
impl Node {
    fn bounds(&self) -> Rect {
        let (w, h) = match self.kind {
            Kind::Output => (234., 214.),
            Kind::Blend => (202., 186.),
            Kind::Custom => (184., 98.),
            _ => (206., 156.),
        };
        Rect::new(self.at.x, self.at.y, w, h)
    }
    fn port(&self, side: Port) -> Point {
        let r = self.bounds();
        match side {
            Port::Out => p(r.x + r.w, r.y + r.h * 0.5),
            Port::In(i) => p(
                r.x,
                r.y + r.h
                    * if self.kind == Kind::Blend {
                        if i == 0 { 0.36 } else { 0.72 }
                    } else {
                        0.5
                    },
            ),
        }
    }
    fn inputs(&self) -> u8 {
        if self.kind == Kind::Blend { 2 } else { 1 }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Hash)]
enum Port {
    In(u8),
    Out,
}
#[derive(Clone, Debug)]
struct Edge {
    src: usize,
    dst: usize,
    slot: u8,
    offset: [Point; 2],
    points: [Point; 4],
    path: Path,
}
impl Edge {
    fn new(nodes: &[Node], src: usize, dst: usize, slot: u8) -> Self {
        let a = nodes[src].port(Port::Out);
        let d = nodes[dst].port(Port::In(slot));
        let arm = ((d.x - a.x).abs() * 0.55).clamp(56., 190.);
        let offset = [p(arm, 0.), p(-arm, 0.)];
        let points = [a, add(a, offset[0]), add(d, offset[1]), d];
        Self {
            src,
            dst,
            slot,
            offset,
            points,
            path: cubic(points),
        }
    }
    fn refresh(&mut self, nodes: &[Node]) {
        let a = nodes[self.src].port(Port::Out);
        let d = nodes[self.dst].port(Port::In(self.slot));
        self.points = [a, add(a, self.offset[0]), add(d, self.offset[1]), d];
        self.path = cubic(self.points);
    }
    fn hull(&self) -> Rect {
        let mut r = self.path.bounds();
        for a in self.points {
            r = union(r, Rect::new(a.x, a.y, 0., 0.))
        }
        r
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Selected {
    #[default]
    None,
    Node(usize),
    Edge(usize),
}
#[derive(Clone, Default)]
struct Graph {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    selected: Selected,
}
impl Graph {
    fn sample() -> Self {
        let nodes = [
            (62., 81., Kind::Wave, "波形曲线"),
            (62., 357., Kind::Colors, "渐变色板"),
            (465., 204., Kind::Blend, "图层混合"),
            (806., 190., Kind::Output, "输出预览"),
        ]
        .into_iter()
        .map(|(x, y, kind, title)| Node {
            at: p(x, y),
            kind,
            title: title.into(),
        })
        .collect::<Vec<_>>();
        let edges = vec![
            Edge::new(&nodes, 0, 2, 0),
            Edge::new(&nodes, 1, 2, 1),
            Edge::new(&nodes, 2, 3, 0),
        ];
        Self {
            nodes,
            edges,
            selected: Selected::Edge(0),
        }
    }
    fn stress() -> Self {
        let mut g = Self::default();
        for i in 0..1000 {
            g.nodes.push(Node {
                at: p(42. + (i % 40) as f32 * 262., 100. + (i / 40) as f32 * 170.),
                kind: Kind::Custom,
                title: format!("节点 {}", i + 1),
            });
        }
        for i in 0..1000 {
            for to in [
                if i % 40 == 39 { i - 1 } else { i + 1 },
                if i >= 960 { i - 40 } else { i + 40 },
            ] {
                g.edges.push(Edge::new(&g.nodes, i, to, 0));
            }
        }
        g
    }
    fn bounds(&self) -> Rect {
        let a = self.nodes.iter().map(Node::bounds);
        let b = self.edges.iter().map(Edge::hull);
        a.chain(b)
            .reduce(union)
            .unwrap_or(Rect::new(0., 0., 1100., 594.))
    }
    fn remove(&mut self) {
        match self.selected {
            Selected::Node(i) => {
                self.nodes.remove(i);
                self.edges.retain(|e| e.src != i && e.dst != i);
                for e in &mut self.edges {
                    if e.src > i {
                        e.src -= 1
                    }
                    if e.dst > i {
                        e.dst -= 1
                    }
                }
            }
            Selected::Edge(i) => {
                self.edges.remove(i);
            }
            _ => {}
        }
        self.selected = Selected::None;
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Hash)]
enum Mode {
    Select,
    Hand,
    Wire,
}
#[derive(Clone, Copy, Debug, PartialEq, Hash)]
enum Action {
    Mode(Mode),
    Add,
    Undo,
    Redo,
    Delete,
    Reset,
    Zoom(i8),
    Fit,
    Actual,
}
fn tools(w: f32, h: f32) -> [(Action, Rect); 12] {
    use Action::*;
    let x = (w * 0.5 - 75.).round().clamp(256., (w - 438.).max(256.));
    let y = h - 56.;
    [
        (Mode(crate::Mode::Select), Rect::new(x, 15., 46., 36.)),
        (Mode(crate::Mode::Hand), Rect::new(x + 50., 15., 46., 36.)),
        (Mode(crate::Mode::Wire), Rect::new(x + 100., 15., 46., 36.)),
        (Undo, Rect::new(w - 264., 15., 36., 36.)),
        (Redo, Rect::new(w - 226., 15., 36., 36.)),
        (Delete, Rect::new(w - 182., 15., 36., 36.)),
        (Add, Rect::new(w - 127., 15., 106., 36.)),
        (Zoom(-1), Rect::new(22., y, 34., 34.)),
        (Actual, Rect::new(56., y, 64., 34.)),
        (Zoom(1), Rect::new(120., y, 34., 34.)),
        (Fit, Rect::new(166., y, 36., 34.)),
        (Reset, Rect::new(w - 138., y, 116., 34.)),
    ]
}
#[derive(Clone, Copy, Debug)]
enum Drag {
    Pan { start: Point, origin: Point },
    Node(usize, Point),
    Handle(usize, usize, Point),
    Bend(usize, Point, [Point; 2]),
    Wire(usize, Point),
    Button(Action),
}
// A gesture records one previous coordinate pair. Structural changes retain a
// snapshot because removing a node may also delete multiple connections.
enum Change {
    Move(usize, Point),
    Bend(usize, [Point; 2]),
    Topology(Graph),
}
impl Change {
    fn swap(self, graph: &mut Graph) -> Self {
        match self {
            Self::Topology(other) => Self::Topology(std::mem::replace(graph, other)),
            Self::Move(index, old) => {
                let next = std::mem::replace(&mut graph.nodes[index].at, old);
                for e in &mut graph.edges {
                    if e.src == index || e.dst == index {
                        e.refresh(&graph.nodes);
                    }
                }
                graph.selected = Selected::Node(index);
                Self::Move(index, next)
            }
            Self::Bend(index, old) => {
                let e = &mut graph.edges[index];
                let next = std::mem::replace(&mut e.offset, old);
                e.refresh(&graph.nodes);
                graph.selected = Selected::Edge(index);
                Self::Bend(index, next)
            }
        }
    }
}
struct Board {
    graph: Graph,
    view: Viewport,
    origin: Point,
    z: f32,
    mode: Mode,
    drag: Option<Drag>,
    before: Option<Change>,
    undo: VecDeque<Change>,
    redo: Vec<Change>,
    space: bool,
    hot: Option<Action>,
    dirty: Option<Rect>,
    last_click: Option<(usize, Instant)>,
    name: Input,
    editing: Option<usize>,
    art: paint::Art,
    serial: usize,
}
impl Board {
    fn new() -> Self {
        Self {
            graph: Graph::sample(),
            view: Viewport::default(),
            origin: Point::default(),
            z: 1.,
            mode: Mode::Select,
            drag: None,
            before: None,
            undo: VecDeque::new(),
            redo: vec![],
            space: false,
            hot: None,
            dirty: None,
            last_click: None,
            name: Input::default(),
            editing: None,
            art: paint::Art::new(),
            serial: 0,
        }
    }
    fn area(&self) -> Rect {
        Rect::new(0., TOP, self.view.width, self.view.height - TOP)
    }
    fn center(&self) -> Point {
        p(
            self.view.width * 0.5,
            (self.view.height + TOP - BOTTOM) * 0.5,
        )
    }
    fn transform(&self) -> Transform {
        Transform::scale(self.z, self.z).then(Transform::translate(self.origin.x, self.origin.y))
    }
    fn world(&self, screen: Point) -> Point {
        mul(sub(screen, self.origin), self.z.recip())
    }
    fn screen(&self, world: Point) -> Point {
        add(mul(world, self.z), self.origin)
    }
    fn zoom(&mut self, at: Point, factor: f32) {
        let world = self.world(at);
        self.z = (self.z * factor).clamp(MIN, MAX);
        self.origin = sub(at, mul(world, self.z));
    }
    fn fit(&mut self) {
        let b = self.graph.bounds();
        self.z = ((self.view.width - 96.) / b.w)
            .min((self.view.height - TOP - BOTTOM - 82.) / b.h)
            .clamp(MIN, 1.);
        self.origin = sub(
            self.center(),
            p((b.x + b.w * 0.5) * self.z, (b.y + b.h * 0.5) * self.z),
        );
    }
    fn button(&self, at: Point) -> Option<Action> {
        tools(self.view.width, self.view.height)
            .into_iter()
            .find(|(_, r)| r.contains(at))
            .map(|(a, _)| a)
    }
    fn node(&self, q: Point) -> Option<usize> {
        self.graph
            .nodes
            .iter()
            .rposition(|n| n.bounds().contains(q))
    }
    fn hit_edge(&self, at: Point) -> Option<usize> {
        let t = self.transform();
        self.graph
            .edges
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, e)| in_rect(t.bounds(e.path.bounds()), at, 9.))
            .map(|(i, e)| (i, e.path.distance(t, at)))
            .filter(|(_, d)| *d <= 8.)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|e| e.0)
    }
    fn begin(&mut self) {
        if self.before.is_none() {
            self.before = Some(match self.drag {
                Some(Drag::Node(i, _)) => Change::Move(i, self.graph.nodes[i].at),
                Some(Drag::Handle(i, ..) | Drag::Bend(i, ..)) => {
                    Change::Bend(i, self.graph.edges[i].offset)
                }
                _ => Change::Topology(self.graph.clone()),
            })
        }
    }
    fn commit(&mut self) {
        if let Some(old) = self.before.take() {
            if self.undo.len() >= 64 {
                self.undo.pop_front();
            }
            self.undo.push_back(old);
            self.redo.clear();
        }
    }
    fn cancel(&mut self) {
        if let Some(old) = self.before.take() {
            old.swap(&mut self.graph);
        }
        if let Some(Drag::Pan { origin, .. }) = self.drag {
            self.origin = origin;
        }
        self.drag = None;
        self.last_click = None;
    }
    fn enabled(&self, a: Action) -> bool {
        match a {
            Action::Undo => !self.undo.is_empty(),
            Action::Redo => !self.redo.is_empty(),
            Action::Delete => self.graph.selected != Selected::None,
            Action::Reset => matches!(self.graph.selected, Selected::Edge(_)),
            _ => true,
        }
    }
    fn action(&mut self, a: Action) {
        if !self.enabled(a) {
            return;
        }
        self.last_click = None;
        match a {
            Action::Mode(m) => self.mode = m,
            Action::Undo => {
                if let Some(old) = self.undo.pop_back() {
                    self.redo.push(old.swap(&mut self.graph))
                }
            }
            Action::Redo => {
                if let Some(new) = self.redo.pop() {
                    self.undo.push_back(new.swap(&mut self.graph))
                }
            }
            Action::Delete => {
                self.begin();
                self.graph.remove();
                self.commit();
            }
            Action::Add => {
                self.begin();
                self.serial += 1;
                let mut at = sub(self.world(self.center()), p(92., 49.));
                let center = at;
                for offset in [0., -170., 170., -300., 300.] {
                    let q = add(center, p(0., offset));
                    let area = Rect::new(q.x, q.y, 184., 98.);
                    if self.screen(q).y < TOP + 8.
                        || self.screen(add(q, p(184., 98.))).y > self.view.height - BOTTOM - 10.
                    {
                        continue;
                    }
                    if !self
                        .graph
                        .nodes
                        .iter()
                        .any(|n| overlap(pad(n.bounds(), 14.), area))
                    {
                        at = q;
                        break;
                    }
                    at = add(at, p(22., 22.));
                }
                let i = self.graph.nodes.len();
                self.graph.nodes.push(Node {
                    at,
                    kind: Kind::Custom,
                    title: format!("节点 {}", self.serial),
                });
                self.graph.selected = Selected::Node(i);
                self.mode = Mode::Select;
                self.commit()
            }
            Action::Reset => {
                if let Selected::Edge(i) = self.graph.selected {
                    self.begin();
                    let e = &self.graph.edges[i];
                    self.graph.edges[i] = Edge::new(&self.graph.nodes, e.src, e.dst, e.slot);
                    self.commit();
                }
            }
            Action::Zoom(d) => self.zoom(self.center(), if d > 0 { 1.2 } else { 1. / 1.2 }),
            Action::Actual => self.zoom(self.center(), 1. / self.z),
            Action::Fit => self.fit(),
        }
    }
    fn start_name(&mut self, i: usize) {
        self.name.set(&self.graph.nodes[i].title);
        self.space = false;
        self.name.select_all();
        self.editing = Some(i);
        self.last_click = None;
        self.drag = None;
    }
    fn field(&self) -> Rect {
        Rect::new(
            self.view.width / 2. - 174.,
            self.view.height / 2. - 8.,
            348.,
            40.,
        )
    }
    fn finish_name(&mut self, save: bool) {
        if let Some(i) = self.editing.take()
            && save
            && !self.name.value().trim().is_empty()
        {
            self.begin();
            self.graph.nodes[i].title = self.name.value().trim().chars().take(48).collect();
            self.commit();
        }
        self.name.blur();
    }
    fn down(&mut self, at: Point) {
        if let Some(a) = self.button(at) {
            self.drag = Some(Drag::Button(a));
            return;
        }
        if !self.area().contains(at) {
            return;
        }
        if self.space || self.mode == Mode::Hand {
            self.drag = Some(Drag::Pan {
                start: at,
                origin: self.origin,
            });
            return;
        }
        let q = self.world(at);
        if let Selected::Edge(i) = self.graph.selected
            && self.mode == Mode::Select
        {
            for h in 0..2 {
                let target = self.graph.edges[i].points[h + 1];
                if dist(at, self.screen(target)) < 12. {
                    self.drag = Some(Drag::Handle(i, h, sub(target, q)));
                    return;
                }
            }
        }
        let node = self.node(q);
        let port = self
            .graph
            .nodes
            .iter()
            .rposition(|n| dist(at, self.screen(n.port(Port::Out))) <= 11.);
        if let Some(i) = port.or(node.filter(|_| self.mode == Mode::Wire)) {
            self.graph.selected = Selected::Node(i);
            self.drag = Some(Drag::Wire(i, q));
            return;
        }
        if let Some(i) = node {
            self.graph.selected = Selected::Node(i);
            if self
                .last_click
                .is_some_and(|(k, t)| k == i && t.elapsed().as_millis() < 420)
            {
                self.start_name(i);
                return;
            }
            self.last_click = Some((i, Instant::now()));
            self.drag = Some(Drag::Node(i, sub(self.graph.nodes[i].at, q)));
            return;
        }
        self.last_click = None;
        if let Some(i) = self.hit_edge(at) {
            self.graph.selected = Selected::Edge(i);
            self.drag = Some(Drag::Bend(i, q, self.graph.edges[i].offset));
        } else {
            self.graph.selected = Selected::None;
            self.drag = Some(Drag::Pan {
                start: at,
                origin: self.origin,
            });
        }
    }
    fn motion(&mut self, at: Point) {
        let q = self.world(at);
        let t = self.transform();
        let Some(drag) = self.drag else { return };
        let dirty = match drag {
            Drag::Pan { start, origin } => {
                self.origin = add(origin, sub(at, start));
                self.area()
            }
            Drag::Node(i, offset) => {
                self.last_click = None;
                self.begin();
                let n = &mut self.graph.nodes[i];
                let b = n.bounds();
                n.at = add(q, offset);
                let mut b = union(b, n.bounds());
                for e in &mut self.graph.edges {
                    if e.src == i || e.dst == i {
                        b = union(b, e.hull());
                        e.refresh(&self.graph.nodes);
                        b = union(b, e.hull());
                    }
                }
                pad(t.bounds(b), 26.)
            }
            Drag::Handle(i, h, offset) => {
                self.begin();
                let e = &mut self.graph.edges[i];
                let b = e.hull();
                e.offset[h] = sub(add(q, offset), e.points[3 * h]);
                e.refresh(&self.graph.nodes);
                pad(t.bounds(union(b, e.hull())), 18.)
            }
            Drag::Bend(i, start, original) => {
                self.begin();
                let e = &mut self.graph.edges[i];
                let b = e.hull();
                let delta = mul(sub(q, start), 4. / 3.);
                e.offset = original.map(|v| add(v, delta));
                e.refresh(&self.graph.nodes);
                pad(t.bounds(union(b, e.hull())), 18.)
            }
            Drag::Wire(i, _) => {
                self.drag = Some(Drag::Wire(i, q));
                self.area()
            }
            Drag::Button(_) => return,
        };
        self.dirty = Some(dirty);
    }
    fn up(&mut self, at: Point) {
        let drag = self.drag.take();
        if let Some(Drag::Button(a)) = drag {
            if self.button(at) == Some(a) {
                self.action(a)
            }
        } else if let Some(Drag::Wire(src, _)) = drag {
            let q = self.world(at);
            if let Some(dst) = self
                .graph
                .nodes
                .iter()
                .rposition(|n| in_rect(n.bounds(), q, 9. / self.z))
                && dst != src
            {
                let n = &self.graph.nodes[dst];
                let slot = u8::from(n.inputs() == 2 && q.y > n.bounds().y + n.bounds().h / 2.);
                let i = if let Some(i) = self
                    .graph
                    .edges
                    .iter()
                    .position(|e| e.src == src && e.dst == dst && e.slot == slot)
                {
                    i
                } else {
                    self.begin();
                    self.graph
                        .edges
                        .push(Edge::new(&self.graph.nodes, src, dst, slot));
                    self.graph.edges.len() - 1
                };
                self.graph.selected = Selected::Edge(i);
                self.mode = Mode::Select;
            }
        }
        self.commit();
    }
}
impl App for Board {
    fn retained_planes(&self) -> bool {
        self.graph.nodes.len() < 100
    }
    fn prepare(&mut self, f: &Frame<'_>) {
        if self.editing.is_some() {
            self.name.prepare(f, self.field(), true, Theme::default());
        }
    }
    fn damage(&self) -> Option<Rect> {
        self.dirty
    }
    fn event(&mut self, e: Event<'_>) -> Update {
        self.dirty = None;
        if let Event::Resize(v) = e {
            let old = self.center();
            let first = self.view.width == 0.;
            self.view = v;
            if first && self.graph.nodes.len() == 1000 {
                self.origin = p(0., TOP);
            } else if first {
                self.fit()
            } else {
                self.origin = add(self.origin, sub(self.center(), old))
            }
            return Update::Redraw;
        }
        if self.editing.is_some() {
            let r = self.field();
            match e {
                Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    ..
                } => self.finish_name(false),
                Event::Pointer {
                    phase: Pointer::Down,
                    at,
                    ..
                } if !r.contains(at) => self.finish_name(true),
                _ => match self.name.handle(e, r) {
                    Edit::Submit => self.finish_name(true),
                    Edit::Pass => return Update::Idle,
                    _ => self.dirty = Some(Rect::new(r.x + 8., r.y + 7., r.w - 16., r.h - 14.)),
                },
            }
            return Update::Redraw;
        }
        match e {
            Event::Pointer { phase, at, .. } => match phase {
                Pointer::Down => self.down(at),
                Pointer::Drag if self.drag.is_some() => self.motion(at),
                Pointer::Up if self.drag.is_some() => self.up(at),
                Pointer::Cancel => {
                    if self.drag.is_none() {
                        return Update::Idle;
                    }
                    self.cancel();
                }
                Pointer::Move | Pointer::Leave => {
                    let next = if phase == Pointer::Leave {
                        None
                    } else {
                        self.button(at)
                    };
                    if self.hot == next {
                        return Update::Idle;
                    }
                    self.hot = next;
                }
                _ => return Update::Idle,
            },
            Event::Scroll {
                at,
                delta,
                modifiers,
            } if self.drag.is_none() => {
                if modifiers.shift || self.space {
                    self.origin = sub(self.origin, delta)
                } else if delta.y != 0. {
                    let old = self.z;
                    self.zoom(at, (-delta.y * 0.006).clamp(-1., 1.).exp());
                    if self.z == old {
                        return Update::Idle;
                    }
                } else if delta.x != 0. {
                    self.origin.x -= delta.x
                } else {
                    return Update::Idle;
                }
            }
            Event::Magnify { at, factor } if self.drag.is_none() => self.zoom(at, factor),
            Event::Focus(false) => {
                self.cancel();
                self.space = false;
                self.hot = None;
            }
            Event::Key {
                key: Key::Space,
                pressed,
                ..
            } => {
                if self.space == pressed {
                    return Update::Idle;
                }
                self.space = pressed
            }
            Event::Key {
                key: Key::Escape,
                pressed: true,
                ..
            } => {
                if self.drag.is_some() {
                    self.cancel()
                } else {
                    self.graph.selected = Selected::None;
                    self.mode = Mode::Select
                }
            }
            Event::Key {
                key,
                pressed: true,
                modifiers: m,
            } if self.drag.is_none() => {
                #[cfg(target_os = "macos")]
                let (z, y, plus, minus, zero, f, v, h, c) = (6, 16, 24, 27, 29, 3, 9, 4, 8);
                #[cfg(not(target_os = "macos"))]
                let (z, y, plus, minus, zero, f, v, h, c) = (90, 89, 187, 189, 48, 70, 86, 72, 67);
                let action = match key {
                    Key::Delete | Key::Backspace => Action::Delete,
                    Key::Enter => {
                        if let Selected::Node(i) = self.graph.selected {
                            self.start_name(i)
                        }
                        return Update::Redraw;
                    }
                    Key::Home => Action::Fit,
                    Key::Other(k) if k == z && (m.control || m.command) => {
                        if m.shift {
                            Action::Redo
                        } else {
                            Action::Undo
                        }
                    }
                    Key::Other(k) if k == y && (m.control || m.command) => Action::Redo,
                    Key::Other(k) if k == plus => Action::Zoom(1),
                    Key::Other(k) if k == minus => Action::Zoom(-1),
                    Key::Other(k) if k == zero => Action::Actual,
                    Key::Other(k) if k == f => Action::Fit,
                    Key::Other(k) if k == v => Action::Mode(Mode::Select),
                    Key::Other(k) if k == h => Action::Mode(Mode::Hand),
                    Key::Other(k) if k == c => Action::Mode(Mode::Wire),
                    _ => return Update::Idle,
                };
                self.action(action)
            }
            _ => return Update::Idle,
        }
        Update::Redraw
    }
    fn draw(&mut self, f: &mut Frame<'_>) {
        self.paint(f)
    }
}
fn main() -> std::io::Result<()> {
    let stress = std::env::args().any(|s| s == "--stress");
    run_windows(
        Window::new("WitchUI · 曲线画布", 1120., 740.).minimum(750., 500.),
        Limits::default(),
        |_| {
            let mut b = Board::new();
            if stress {
                b.graph = Graph::stress()
            }
            b
        },
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    fn board() -> Board {
        let mut b = Board::new();
        b.event(Event::Resize(Viewport {
            width: 1120.,
            height: 740.,
            scale: 1.,
        }));
        b
    }
    #[test]
    fn zoom_anchor_limits_and_hit() {
        let mut b = board();
        let a = p(375.5, 294.5);
        assert_eq!(b.hit_edge(a), Some(0));
        let q = b.world(a);
        for k in [1.8, 20., 0.0001, 3., 2.] {
            b.zoom(a, k);
            assert!(dist(b.world(a), q) < 0.002);
            assert_eq!(b.hit_edge(a), Some(0));
            assert!((MIN..=MAX).contains(&b.z));
        }
    }
    #[test]
    fn drag_is_one_transaction_and_moves_attached_port() {
        let mut b = board();
        let start = b.graph.nodes[0].at;
        b.down(p(156., 200.));
        for i in 1..=40 {
            b.motion(p(156. + i as f32, 200.))
        }
        b.up(p(196., 200.));
        assert_eq!(b.graph.edges[0].points[0], b.graph.nodes[0].port(Port::Out));
        assert_eq!(b.undo.len(), 1);
        b.action(Action::Undo);
        assert_eq!(b.graph.nodes[0].at, start);
        b.action(Action::Redo);
        assert_eq!(b.graph.nodes[0].at.x, start.x + 40.);
    }
    #[test]
    fn handle_edit_cancel_reset_and_history() {
        let mut b = board();
        let old = b.graph.edges[0].points;
        let from = b.screen(old[1]);
        let end = add(from, p(35., -57.));
        b.down(from);
        b.motion(end);
        b.cancel();
        assert_eq!(b.graph.edges[0].points, old);
        b.down(from);
        b.motion(end);
        b.up(end);
        assert!(dist(b.screen(b.graph.edges[0].points[1]), end) < 0.001);
        b.action(Action::Reset);
        assert_eq!(b.graph.edges[0].points, old);
        b.action(Action::Undo);
        assert_ne!(b.graph.edges[0].points, old);
        b.action(Action::Undo);
        assert_eq!(b.graph.edges[0].points, old);
    }
    #[test]
    fn wire_remove_and_restore_node() {
        let mut b = board();
        b.action(Action::Add);
        let n = b.graph.nodes.last().unwrap().clone();
        assert!(!overlap(n.bounds(), b.graph.nodes[2].bounds()));
        let port = b.screen(n.port(Port::Out));
        b.down(port);
        b.motion(p(920., 397.));
        b.up(p(920., 397.));
        assert_eq!(b.graph.edges.len(), 4);
        b.graph.selected = Selected::Node(2);
        b.action(Action::Delete);
        assert_eq!(b.graph.edges.len(), 1);
        assert!(b.graph.edges.iter().all(|e| e.dst < 4 && e.src < 4));
        b.action(Action::Undo);
        assert_eq!(b.graph.edges.len(), 4);
    }
    #[test]
    fn panning_zooming_and_restore_do_not_change_graph() {
        let mut b = board();
        let origin = b.origin;
        b.down(p(339., 582.));
        b.motion(p(420., 582.));
        b.up(p(420., 582.));
        assert_eq!(b.origin.x, origin.x + 81.);
        b.action(Action::Fit);
        assert_eq!(b.origin, origin);
        assert!(b.undo.is_empty());
    }
    #[test]
    fn stress_visible_scene_1000_nodes_2000_curves() {
        let mut b = board();
        b.graph = Graph::default();
        for i in 0..1000 {
            b.graph.nodes.push(Node {
                kind: Kind::Custom,
                at: p((i % 40) as f32 * 245., (i / 40) as f32 * 144.),
                title: format!("N{i}"),
            });
        }
        for src in 0..1000 {
            for dst in [(src + 1) % 1000, (src + 40) % 1000] {
                b.graph.edges.push(Edge::new(&b.graph.nodes, src, dst, 0));
            }
        }
        assert_eq!(b.graph.edges.len(), 2000);
        let t = b.transform();
        let visible = b
            .graph
            .edges
            .iter()
            .filter(|e| overlap(t.bounds(e.hull()), b.area()))
            .count();
        assert!(visible > 0 && visible < 200);
        let old = b.graph.nodes[1].at;
        b.down(b.screen(add(old, p(45., 25.))));
        b.motion(b.screen(add(old, p(67., 25.))));
        assert_eq!(
            b.graph.edges[0].points[3],
            b.graph.nodes[1].port(Port::In(0))
        );
        b.cancel();
        assert_eq!(b.graph.nodes[1].at, old);
    }
}
