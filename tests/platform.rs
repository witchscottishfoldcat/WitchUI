use witchui::{Ime, widgets::Input};
#[test]
fn clients_round_ranges_and_cancel_without_losing_committed_text() {
    let mut field = Input::default();
    field.set("A👩‍💻e\u{301}漢");
    field.ime(Ime {
        text: "かな",
        preedit: Some(1..2),
        replace: Some(2..3),
    });
    let state = field.text_state();
    assert_eq!(state.value, "Aかなe\u{301}漢");
    assert_eq!(state.marked, Some(1..3));
    assert_eq!(state.selected, 2..3);
    field.ime(Ime {
        text: "",
        preedit: Some(0..0),
        replace: None,
    });
    assert_eq!(field.value(), "A👩‍💻e\u{301}漢");
    field.ime(Ime {
        text: "日",
        preedit: Some(1..1),
        replace: None,
    });
    field.ime(Ime {
        text: "日本",
        preedit: None,
        replace: Some(1..2),
    });
    assert_eq!(field.value(), "A日本e\u{301}漢");
    field.ime(Ime {
        text: "🦀",
        preedit: None,
        replace: Some(3..3),
    });
    assert_eq!(field.value(), "A日本🦀e\u{301}漢");
    assert_eq!(field.text_state().selected, 5..5);
}
#[cfg(all(feature = "accessibility", feature = "view"))]
mod accessibility {
    use super::*;
    use witchui::{
        accesskit::{Action, ActionData, ActionRequest, NodeId, Role, TreeId, TreeUpdate},
        view::{Changes, Element, Model, Runtime},
        widgets::Button,
        *,
    };
    #[derive(Default)]
    struct Form {
        value: String,
        hidden: bool,
    }
    #[derive(Clone)]
    enum Msg {
        Text(String),
        Toggle,
    }
    impl Model for Form {
        type Msg = Msg;
        type Topic = ();
        fn view(&self) -> Element<Self> {
            Element::row([
                Element::bind((), |m: &Self, _| {
                    if m.hidden {
                        Element::space()
                    } else {
                        Element::input(&m.value, "标题", Msg::Text, None, None)
                    }
                }),
                Element::button("切换", Button::Primary, Msg::Toggle).fixed(90.),
            ])
        }
        fn update(&mut self, msg: Msg, c: &mut Changes<()>) {
            match msg {
                Msg::Text(t) => self.value = t,
                Msg::Toggle => {
                    self.hidden = !self.hidden;
                    c.invalidate(())
                }
            }
        }
    }
    fn find(t: &TreeUpdate, role: Role) -> NodeId {
        t.nodes.iter().find(|(_, n)| n.role() == role).unwrap().0
    }
    fn req(id: NodeId, action: Action, data: Option<ActionData>) -> ActionRequest {
        ActionRequest {
            action,
            target_node: id,
            target_tree: TreeId::ROOT,
            data,
        }
    }
    #[test]
    fn isolated_edit_matches_full_accessibility_snapshot() {
        let mut rt = Runtime::new(Form::default());
        let v = Viewport {
            width: 430.,
            height: 50.,
            scale: 2.,
        };
        rt.event(Event::Resize(v));
        let field = find(&rt.accessibility(v).unwrap(), Role::TextInput);
        rt.perform(req(field, Action::Focus, None));
        for e in [
            Event::Text("汉"),
            Event::Compose("かな"),
            Event::Text("仮名"),
            Event::Key {
                key: Key::Backspace,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ] {
            assert_eq!(rt.event(e), Update::Redraw);
            let partial = rt.accessibility_text_patch(v).expect("field-only update");
            let whole = rt.accessibility(v).unwrap();
            assert_eq!(partial.focus, whole.focus);
            assert!(partial.tree.is_none());
            assert_eq!(partial.nodes.len(), 2);
            for node in partial.nodes {
                assert!(whole.nodes.contains(&node))
            }
        }
        rt.dispatch(Msg::Toggle);
        assert!(rt.accessibility_text_patch(v).is_none());
    }
    #[test]
    fn scaling_preserves_focus_preedit_text_and_generation() {
        let mut rt = Runtime::new(Form::default());
        let mut v = Viewport {
            width: 430.,
            height: 50.,
            scale: 1.,
        };
        rt.event(Event::Resize(v));
        let t = rt.accessibility(v).unwrap();
        let input = find(&t, Role::TextInput);
        let button = find(&t, Role::Button);
        rt.perform(req(
            input,
            Action::SetValue,
            Some(ActionData::Value("🧑‍🎨A".into())),
        ));
        rt.ime(Ime {
            text: "你好",
            preedit: Some(1..1),
            replace: None,
        });
        for scale in [1., 1.25, 1.5, 2., 1.] {
            v.scale = scale;
            rt.event(Event::Resize(v));
            let t = rt.accessibility(v).unwrap();
            assert_eq!(t.focus, input);
            let r = t
                .nodes
                .iter()
                .find(|(i, _)| *i == button)
                .unwrap()
                .1
                .bounds()
                .unwrap();
            assert_eq!(r.x0, 340. * scale as f64);
            let field = &t.nodes.iter().find(|(i, _)| *i == input).unwrap().1;
            assert_eq!(field.text_selection().unwrap().focus.character_index, 3);
            assert_eq!(rt.text_state().unwrap().marked, Some(6..8));
        }
        rt.ime(Ime {
            text: "汉语",
            preedit: None,
            replace: None,
        });
        assert_eq!(rt.model().value, "🧑‍🎨A汉语");
        rt.perform(req(button, Action::Click, None));
        rt.perform(req(button, Action::Click, None));
        let t = rt.accessibility(v).unwrap();
        assert_ne!(find(&t, Role::TextInput), input);
        assert_eq!(
            rt.perform(req(
                input,
                Action::SetValue,
                Some(ActionData::Value("stale".into()))
            )),
            Update::Idle
        );
        assert_eq!(rt.model().value, "🧑‍🎨A汉语");
    }
}
