//! Opt-in retained views. A window owns one model and one mounted tree.
//! Declare static structure once. A binding replaces only its subscribed subtree.
//! Use paint-only subscriptions for canvas leaves reading model data directly.
use crate::{
    layout::{Flex, Track},
    widgets::*,
    *,
};
use slotmap::{Key as SlotKey, SlotMap};
#[cfg(feature = "accessibility")]
mod access;
mod host;
mod tree;
pub use tree::Runtime;

slotmap::new_key_type! { pub struct NodeId; }
/// The window and NodeId together identify a semantic element.
/// This is the logical tree, independent of any OS accessibility adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Group,
    Label,
    Button,
    Checkbox,
    Switch,
    TextField,
    ComboBox,
    List,
    Canvas,
}
#[derive(Debug)]
pub struct Semantics<'a> {
    pub role: Role,
    pub name: &'a str,
    pub enabled: bool,
    pub focused: bool,
    pub checked: Option<bool>,
    pub selection: Option<std::ops::Range<usize>>,
}
type Measure<M> = fn(&M, usize, Rect) -> Track;
type Description<M> = fn(&M, usize) -> &str;

pub trait Model: Sized + 'static {
    type Msg: Clone;
    type Topic: Copy + Eq;
    fn view(&self) -> Element<Self>;
    fn dialog(&self) -> Option<Modal<Self>> {
        None
    }
    fn update(&mut self, msg: Self::Msg, changes: &mut Changes<Self::Topic>);
}
pub struct Modal<M: Model> {
    pub width: f32,
    pub height: f32,
    pub dismiss: M::Msg,
    pub body: Element<M>,
}
/// One transaction per event or batch. Topics have window-local scope.
pub struct Changes<T> {
    topics: Vec<T>,
    overlay: bool,
    focus: Option<usize>,
    scroll: Option<(usize, Option<usize>)>,
}
impl<T: Eq> Changes<T> {
    pub fn invalidate(&mut self, topic: T) {
        if !self.topics.contains(&topic) {
            self.topics.push(topic)
        }
    }
    pub fn set<V: PartialEq>(&mut self, dest: &mut V, value: V, topic: T) -> bool {
        if *dest == value {
            return false;
        }
        *dest = value;
        self.invalidate(topic);
        true
    }
    pub fn dialog(&mut self) {
        self.overlay = true
    }
    /// Focus a uniquely keyed control in the active focus scope.
    pub fn focus(&mut self, key: usize) {
        self.focus = Some(key)
    }
    /// Reveal a business key, or reset the list to the start.
    pub fn reveal(&mut self, list: usize, item: Option<usize>) {
        self.scroll = Some((list, item))
    }
}
impl<T> Default for Changes<T> {
    fn default() -> Self {
        Self {
            topics: Vec::new(),
            overlay: false,
            focus: None,
            scroll: None,
        }
    }
}
#[derive(Default, Clone, Copy, Debug)]
pub struct Stats {
    pub mounted: usize,
    pub rows: usize,
    pub created: usize,
    pub removed: usize,
    pub rebuilt: usize,
    pub measured: usize,
    pub laid_out: usize,
    pub invalidated: usize,
    pub painted: usize,
    pub rows_painted: usize,
}
/// Resolved canvas state. Coordinates and clipping are supplied by the host.
#[derive(Clone, Copy)]
pub struct Paint {
    /// Last presented transition value for this leaf.
    #[cfg(feature = "motion")]
    pub animated: Option<f32>,
    pub visible: Option<(usize, usize)>,
    pub item: Option<usize>,
    pub bounds: Rect,
    pub theme: Theme,
    pub key: usize,
    pub hot: bool,
    pub pressed: bool,
    pub focused: bool,
    pub selected: bool,
}
type Draw<M> = fn(&M, &mut Frame<'_>, Paint);
type Handler<M> = fn(&M, usize, Rect, Event<'_>) -> Option<<M as Model>::Msg>;
type Builder<M> = fn(&M, usize) -> Element<M>;
type Split<M> = fn(Flex, Rect, &[NodeId], &SlotMap<NodeId, tree::Node<M>>) -> Vec<Rect>;
/// Business keys must be unique in the data source. Only visible rows are built.
pub struct List<M: Model> {
    pub items: fn(&M) -> &[usize],
    pub row_height: fn(&M) -> f32,
    pub row: Builder<M>,
    pub activate: fn(usize) -> M::Msg,
    pub toggle: fn(usize) -> M::Msg,
    pub empty: &'static str,
}
enum Kind<M: Model> {
    Flow(Flex, Split<M>),
    Space,
    Label(String, Text),
    Button(Button, &'static str),
    Check(&'static str, bool),
    Switch(&'static str, bool),
    Field(
        Box<Input>,
        &'static str,
        fn(String) -> M::Msg,
        Option<M::Msg>,
        Option<M::Msg>,
    ),
    Menu(Dropdown, &'static [&'static str], fn(usize) -> M::Msg),
    Status(usize, Draw<M>),
    Canvas(Draw<M>, Option<Handler<M>>),
    List(List<M>, tree::Scroll),
    Bind(Builder<M>),
}
#[cfg(feature = "motion")]
struct Binding<M> {
    target: fn(&M, usize) -> f32,
    transition: motion::Transition,
    value: f32,
    goal: f32,
}
pub struct Element<M: Model> {
    #[cfg(feature = "motion")]
    motion: Option<Box<Binding<M>>>,
    key: Option<usize>,
    track: Track,
    narrow: Option<(f32, Track)>,
    kind: Kind<M>,
    click: Option<M::Msg>,
    children: Vec<Self>,
    topic: Option<M::Topic>,
    enabled: bool,
    bg: Option<u32>,
    measure: Option<Measure<M>>,
    description: Option<Description<M>>,
}
impl<M: Model> Element<M> {
    fn new(kind: Kind<M>) -> Self {
        Self {
            #[cfg(feature = "motion")]
            motion: None,
            key: None,
            narrow: None,
            track: Track::flex(1.),
            kind,
            click: None,
            children: Vec::new(),
            topic: None,
            enabled: true,
            bg: None,
            measure: None,
            description: None,
        }
    }
    /// Attach an interruptible scalar to the leaf. Use watch() to declare
    /// the dependency, or rebuild inside bind(). Read Paint::animated in a canvas.
    #[cfg(feature = "motion")]
    pub fn transition(
        mut self,
        target: fn(&M, usize) -> f32,
        transition: motion::Transition,
    ) -> Self {
        self.motion = Some(Box::new(Binding {
            target,
            transition,
            value: 0.,
            goal: 0.,
        }));
        self
    }
    pub fn key(mut self, key: usize) -> Self {
        self.key = Some(key);
        self
    }
    pub fn track(mut self, t: Track) -> Self {
        self.track = t;
        self
    }
    pub fn below(mut self, width: f32, t: Track) -> Self {
        self.narrow = Some((width, t));
        self
    }
    pub fn fixed(self, n: f32) -> Self {
        self.track(Track::fixed(n))
    }
    /// Resolve this child's track against its parent flow. Attach a topic with
    /// watch to recompute on data changes. Equal tracks skip layout.
    pub fn measure(mut self, f: Measure<M>) -> Self {
        self.measure = Some(f);
        self
    }
    pub fn describe(mut self, f: Description<M>) -> Self {
        self.description = Some(f);
        self
    }
    pub fn background(mut self, color: u32) -> Self {
        self.bg = Some(color);
        self
    }
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
    pub fn on_click(mut self, msg: M::Msg) -> Self {
        self.click = Some(msg);
        self
    }
    pub fn on_event(mut self, handler: Handler<M>) -> Self {
        let Kind::Canvas(_, h) = &mut self.kind else {
            panic!("on_event requires a canvas")
        };
        *h = Some(handler);
        self
    }
    pub fn watch(mut self, topic: M::Topic) -> Self {
        self.topic = Some(topic);
        self
    }
    pub fn flow<const N: usize>(flex: Flex, children: [Self; N]) -> Self {
        let mut e = Self::new(Kind::Flow(flex, |layout, r, ids, nodes| {
            let tracks: [Track; N] = std::array::from_fn(|i| {
                let v = &nodes[ids[i]].view;
                v.narrow
                    .filter(|(limit, _)| r.w < *limit)
                    .map_or(v.track, |(_, t)| t)
            });
            layout.split(r, tracks).into()
        }));
        e.children = children.into();
        e
    }
    pub fn row<const N: usize>(children: [Self; N]) -> Self {
        Self::flow(Flex::row(), children)
    }
    pub fn column<const N: usize>(children: [Self; N]) -> Self {
        Self::flow(Flex::column(), children)
    }
    pub fn space() -> Self {
        Self::new(Kind::Space)
    }
    pub fn label(s: impl Into<String>, text: Text) -> Self {
        Self::new(Kind::Label(s.into(), text))
    }
    pub fn button(label: &'static str, style: Button, msg: M::Msg) -> Self {
        Self::new(Kind::Button(style, label)).on_click(msg)
    }
    pub fn checkbox(label: &'static str, on: bool, msg: M::Msg) -> Self {
        Self::new(Kind::Check(label, on)).on_click(msg)
    }
    pub fn switch(label: &'static str, on: bool, msg: M::Msg) -> Self {
        Self::new(Kind::Switch(label, on)).on_click(msg)
    }
    pub fn input(
        text: &str,
        hint: &'static str,
        change: fn(String) -> M::Msg,
        submit: Option<M::Msg>,
        escape: Option<M::Msg>,
    ) -> Self {
        let mut i = Box::<Input>::default();
        i.set(text);
        i.select_all();
        Self::new(Kind::Field(i, hint, change, submit, escape))
    }
    pub fn dropdown(
        items: &'static [&'static str],
        selected: usize,
        change: fn(usize) -> M::Msg,
    ) -> Self {
        assert!(selected < items.len());
        let mut menu = Dropdown::default();
        menu.selected = selected;
        Self::new(Kind::Menu(menu, items, change))
    }
    /// Paint a status leaf when the list's visible range changes.
    pub fn list_status(key: usize, paint: Draw<M>) -> Self {
        Self::new(Kind::Status(key, paint))
    }
    pub fn canvas(paint: Draw<M>) -> Self {
        Self::new(Kind::Canvas(paint, None))
    }
    pub fn virtual_list(list: List<M>, topic: M::Topic) -> Self {
        Self::new(Kind::List(list, Default::default())).watch(topic)
    }
    pub fn bind(topic: M::Topic, build: Builder<M>) -> Self {
        Self::new(Kind::Bind(build)).watch(topic)
    }
}
