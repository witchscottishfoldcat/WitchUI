#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use witchui::prelude::*;

const FIELD: usize = 1;
#[derive(Default)]
struct Notes {
    draft: String,
    last: String,
}
#[derive(Clone)]
enum Msg {
    Edit(String),
    Save,
}
#[derive(Clone, Copy, Eq, PartialEq)]
enum Topic {
    Draft,
    Last,
}
impl Model for Notes {
    type Msg = Msg;
    type Topic = Topic;
    fn view(&self) -> Element<Self> {
        type E = Element<Notes>;
        E::flow(
            Flex::column().gap(14.).padding(Insets::xy(28., 28.)),
            [
                E::label("随手记", Text::new(26., 0x222735).bold()).fixed(38.),
                E::flow(
                    Flex::row().gap(12.),
                    [
                        E::bind(Topic::Draft, |m, _| {
                            E::input(&m.draft, "记录一个想法", Msg::Edit, Some(Msg::Save), None)
                                .key(FIELD)
                        }),
                        E::bind(Topic::Draft, |m, _| {
                            E::button("记录", Button::Primary, Msg::Save)
                                .enabled(!m.draft.trim().is_empty())
                        })
                        .fixed(90.),
                    ],
                )
                .fixed(40.),
                E::label("最近一条 · 关窗后清空", Text::new(13., 0x737987)).fixed(25.),
                E::bind(Topic::Last, |m, _| {
                    E::label(
                        if m.last.is_empty() {
                            "暂无记录"
                        } else {
                            &m.last
                        },
                        Text::new(17., 0x16594f),
                    )
                })
                .fixed(32.),
            ],
        )
    }
    fn update(&mut self, msg: Msg, c: &mut Changes<Topic>) {
        match msg {
            Msg::Edit(value) => {
                c.set(&mut self.draft, value, Topic::Draft);
            }
            Msg::Save if !self.draft.trim().is_empty() => {
                c.set(&mut self.last, self.draft.trim().to_owned(), Topic::Last);
                c.set(&mut self.draft, String::new(), Topic::Draft);
                c.focus(FIELD)
            }
            Msg::Save => {}
        }
    }
}
fn main() -> std::io::Result<()> {
    run_view(
        Window::new("WitchUI · 随手记", 540., 268.).minimum(360., 245.),
        Notes::default(),
    )
}
#[test]
fn composition_and_submit() {
    let mut rt = Runtime::new(Notes::default());
    rt.event(Event::Resize(Viewport {
        width: 540.,
        height: 268.,
        scale: 1.5,
    }));
    for phase in [Pointer::Down, Pointer::Up] {
        rt.event(Event::Pointer {
            phase,
            at: Point { x: 60., y: 100. },
            modifiers: Modifiers::default(),
        });
    }
    rt.event(Event::Compose("ni"));
    assert!(rt.model().draft.is_empty());
    rt.event(Event::Text("你好🌱"));
    rt.dispatch(Msg::Save);
    assert_eq!(rt.model().last, "你好🌱");
    assert!(rt.model().draft.is_empty());
    assert_eq!(rt.key(rt.focus().unwrap()), Some(FIELD));
}
