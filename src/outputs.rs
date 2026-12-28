//! The window in which the user chooses the device that A1-A5 play on, grouped as in Voicemeeter.
//! For A1 it also has the ASIO patch.

use crate::mixer::{Connection, DEVICE_BUSES, Line, Mixer};
use crate::remote::{Kind, Output};
use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, TitleBar};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, ElementId, Entity, Role, Window, div, px};
use std::collections::HashSet;

const KINDS: [(Kind, &str); 4] = [(Kind::Asio, "ASIO"), (Kind::Wdm, "WDM"), (Kind::Ks, "KS"), (Kind::Mme, "MME")];

pub struct Outputs {
    bus: usize,
    title: String,
    mixer: Entity<Mixer>,
    search: Entity<InputState>,
    /// The titles of the sections that are folded up.
    closed: HashSet<&'static str>,
}

impl Outputs {
    pub fn new(bus: usize, title: String, mixer: Entity<Mixer>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&mixer, |_, _, cx| cx.notify()).detach();
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search devices"));
        cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        Self { bus, title, mixer, search, closed: HashSet::new() }
    }

    /// One line of the list; `None` stands for no device.
    fn choice(&self, id: ElementId, device: Option<Output>, enabled: bool, cx: &Context<Self>) -> AnyElement {
        let selected = self.mixer.read(cx).is_selected(self.bus, device.as_ref());
        let name = device.as_ref().map_or("None".into(), |device| device.name.clone());
        let mark = Icon::new(IconName::Check).small().when(!selected, |mark| mark.invisible());
        Button::new(id)
            .ghost()
            .small()
            .w_full()
            .justify_start()
            .toggled(selected)
            .disabled(!enabled)
            .accessibility_label(name.clone())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.mixer.update(cx, |mixer, cx| {
                    mixer.set_device(this.bus, device.clone());
                    cx.notify();
                });
            }))
            .child(div().w_full().min_w_0().h_flex().gap_2().child(mark).child(div().min_w_0().truncate().child(name)))
            .into_any_element()
    }

    /// A title that folds its content up and down.
    fn section(
        &self,
        title: &'static str,
        note: Option<&'static str>,
        dim: bool,
        content: Vec<AnyElement>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let grey = cx.theme().muted_foreground;
        // What was found must be seen.
        let open = !self.closed.contains(title) || !self.search.read(cx).value().is_empty();
        let arrow = if open { IconName::ChevronDown } else { IconName::ChevronRight };
        let heading = Button::new(title)
            .ghost()
            .small()
            .w_full()
            .justify_start()
            .aria_expanded(open)
            .accessibility_label(title)
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.closed.remove(title) {
                    this.closed.insert(title);
                }
                cx.notify();
            }))
            .child(
                div()
                    .w_full()
                    .h_flex()
                    .gap_2()
                    .child(Icon::new(arrow).small())
                    .child(div().font_semibold().when(dim, |this| this.text_color(grey)).child(title))
                    .children(note.map(|note| div().text_xs().text_color(grey).child(note))),
            );
        div().v_flex().child(heading).when(open, |this| this.children(content)).into_any_element()
    }

    /// Which ASIO input each strip hears.
    fn patch(&self, enabled: bool, cx: &Context<Self>) -> AnyElement {
        let grey = cx.theme().muted_foreground;
        let rows = (0..DEVICE_BUSES).map(|strip| {
            let name = self.mixer.read(cx).name(Line::Strip(strip));
            let side = |side: usize, word: &str| {
                let channel = 2 * strip + side;
                let input = match self.mixer.read(cx).patch(channel) {
                    0 => "-".to_owned(),
                    input => input.to_string(),
                };
                Button::new(("patch", channel))
                    .outline()
                    .small()
                    .w(px(40.))
                    .disabled(!enabled)
                    .accessibility_label(format!("IN {} {word}, ASIO input {input}", strip + 1))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.mixer.update(cx, |mixer, cx| {
                            mixer.next_patch(channel);
                            cx.notify();
                        });
                    }))
                    .label(input)
            };
            div()
                .h_flex()
                .gap_2()
                .pl(px(32.))
                .pr_2()
                .py_0p5()
                .text_sm()
                .child(div().w(px(36.)).child(format!("IN {}", strip + 1)))
                .child(div().flex_1().min_w_0().truncate().text_color(grey).child(name))
                .child(side(0, "left"))
                .child(side(1, "right"))
                .into_any_element()
        });
        let help = "Left and right channel; click to change. Works for strips without an input device of their own.";
        div()
            .v_flex()
            .pb_2()
            .child(div().pl(px(32.)).pt_1().text_sm().font_semibold().child("ASIO inputs to strips"))
            .child(div().pl(px(32.)).pr_2().text_xs().text_color(grey).child(help))
            .children(rows)
            .into_any_element()
    }
}

impl Render for Outputs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let grey = cx.theme().muted_foreground;
        let mixer = self.mixer.read(cx);
        let connected = mixer.connection() == Connection::Connected;
        let search = self.search.read(cx).value().trim().to_lowercase();
        let mut sections = Vec::new();
        let mut found = false;
        for (kind, title) in KINDS {
            let allowed = Mixer::allows(self.bus, kind);
            let mut devices = self.mixer.read(cx).choices(kind);
            devices.retain(|device| device.name.to_lowercase().contains(&search));
            found |= !devices.is_empty();
            if devices.is_empty() && !search.is_empty() {
                continue;
            }
            let note = match (allowed, devices.is_empty()) {
                (false, _) => Some("Only A1 can use ASIO."),
                (true, true) => Some("No devices found."),
                (true, false) => None,
            };
            let enabled = connected && allowed;
            let mut lines = Vec::new();
            for (i, device) in devices.into_iter().enumerate() {
                let patched = allowed && kind == Kind::Asio && self.mixer.read(cx).is_selected(self.bus, Some(&device));
                lines.push(self.choice((title, i).into(), Some(device), enabled, cx));
                if patched {
                    lines.push(self.patch(connected, cx));
                }
            }
            sections.push(self.section(title, note, !allowed, lines, cx));
        }
        let nothing = (!found && !search.is_empty()).then(|| {
            let text = "No device has this in its name.";
            div().id("nothing").role(Role::Status).aria_label(text).test_support().px_2().text_color(grey).child(text)
        });
        div()
            .v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(TitleBar::new().child(self.title.clone()))
            .child(div().flex_none().px_4().pt_4().child(
                Input::new(&self.search).id("search").cleanable(true).prefix(Icon::new(IconName::Search).small()),
            ))
            .child(
                div()
                    .id("devices")
                    .role(Role::Group)
                    .aria_label("Output devices")
                    .test_support()
                    .v_flex()
                    .flex_1()
                    .min_h_0()
                    .p_4()
                    .gap_3()
                    .overflow_y_scroll()
                    .children((!connected).then_some("Voicemeeter is not running."))
                    .child(self.choice("no-device".into(), None, connected, cx))
                    .children(sections)
                    .children(nothing),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{advance, open, press_on};
    use crate::remote::fake::Fake;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AnyWindowHandle, App, TestAppContext};
    use std::sync::Arc;

    fn act<R>(cx: &mut TestAppContext, window: AnyWindowHandle, action: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let result = cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            action(window, cx)
        });
        cx.run_until_parked();
        result.unwrap()
    }

    fn right_click(
        cx: &mut TestAppContext,
        main: AnyWindowHandle,
        id: impl Into<ElementId>,
    ) -> Option<AnyWindowHandle> {
        let before = cx.windows();
        act(cx, main, |w, cx| w.right_click(id, cx));
        advance(cx, 100);
        cx.windows().into_iter().find(|window| !before.contains(window))
    }

    #[gpui_kit::test]
    fn a_right_click_on_the_device_offers_what_the_bus_can_use(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::potato());
        let device = |kind, name: &str| Output { name: name.into(), kind };
        fake.state().outputs = vec![
            device(Kind::Wdm, "Speakers"),
            device(Kind::Ks, "Speakers"),
            device(Kind::Mme, "Speakers"),
            device(Kind::Asio, "Interface"),
        ];
        let main = open(cx, fake.clone(), 1900., 1000.);
        advance(cx, 300);
        let run = |cx: &mut TestAppContext| {
            for _ in 0..5 {
                fake.tick(20);
                advance(cx, 20);
            }
        };
        for (bus, name) in ["A1", "A2", "A5"].into_iter().zip([0usize, 1, 4]).map(|(name, bus)| (bus, name)) {
            let window = right_click(cx, main, ("device", bus)).expect(name);
            for (section, parameter) in [("WDM", "wdm"), ("KS", "ks"), ("MME", "mme"), ("ASIO", "asio")] {
                act(cx, window, |w, cx| w.click((section, 0usize), cx));
                run(cx);
                let shown = act(cx, main, |w, _| w.find(("device", bus)).label().unwrap().to_owned());
                if (section, bus > 0) == ("ASIO", true) {
                    assert_eq!(fake.take_writes(), [""; 0], "{name}");
                    assert!(shown.ends_with("Speakers"), "{shown}");
                } else {
                    let device = if section == "ASIO" { "Interface" } else { "Speakers" };
                    assert_eq!(fake.take_writes(), [format!("Bus[{bus}].device.{parameter}={device}")]);
                    assert!(shown.ends_with(device), "{shown}");
                }
            }
            act(cx, window, |w, cx| w.click("no-device", cx));
            run(cx);
            assert_eq!(fake.take_writes(), [format!("Bus[{bus}].device.wdm=")]);
        }
    }

    fn window_of_a1(cx: &mut TestAppContext, fake: &Arc<Fake>) -> AnyWindowHandle {
        let device = |kind, name: &str| Output { name: name.into(), kind };
        fake.state().outputs = vec![
            device(Kind::Wdm, "Speakers"),
            device(Kind::Wdm, "Headphones"),
            device(Kind::Ks, "Speakers"),
            device(Kind::Asio, "Interface"),
        ];
        let main = open(cx, fake.clone(), 1900., 1000.);
        advance(cx, 300);
        right_click(cx, main, ("device", 0usize)).unwrap()
    }

    #[gpui_kit::test]
    fn sections_fold_and_the_search_finds_names_in_all_of_them(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::potato());
        let window = window_of_a1(cx, &fake);
        let shown = |cx: &mut TestAppContext| {
            act(cx, window, |w, _| {
                let sections = ["WDM", "KS", "MME", "ASIO"];
                sections.map(|section| (0..5usize).map_while(|i| w.try_find((section, i))).count())
            })
        };
        assert_eq!(shown(cx), [2, 1, 0, 1]);
        act(cx, window, |w, cx| w.click("WDM", cx));
        assert_eq!(shown(cx), [0, 1, 0, 1]);
        // A search also opens folded sections, and leaves out those without a match.
        act(cx, window, |w, cx| {
            w.click("search", cx);
            w.input("speak", cx);
        });
        assert_eq!(shown(cx), [1, 1, 0, 0]);
        act(cx, window, |w, cx| {
            assert!(w.try_find("ASIO").is_none() && w.try_find("nothing").is_none());
            w.input("xyz", cx);
        });
        assert_eq!(shown(cx), [0; 4]);
        act(cx, window, |w, cx| {
            assert!(w.try_find("nothing").is_some());
            w.press("ctrl-a", cx);
            w.press("backspace", cx);
        });
        assert_eq!(shown(cx), [0, 1, 0, 1]);
        act(cx, window, |w, cx| w.click("WDM", cx));
        assert_eq!(shown(cx), [2, 1, 0, 1]);
        assert_eq!(fake.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn asio_inputs_are_patched_only_while_a1_plays_on_asio(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::potato());
        fake.put_text("Bus[0].device.name", "Speakers");
        fake.put("Bus[0].device.type", Kind::Wdm as u8 as f32);
        fake.put("patch.asio[0]", 1.0);
        let window = window_of_a1(cx, &fake);
        act(cx, window, |w, _| assert!(w.try_find(("patch", 0usize)).is_none()));
        fake.put_text("Bus[0].device.name", "Interface");
        fake.put("Bus[0].device.type", Kind::Asio as u8 as f32);
        advance(cx, 100);
        act(cx, window, |w, _| {
            assert_eq!(w.find(("patch", 0usize)).label(), Some("IN 1 left, ASIO input 1"));
            assert_eq!(w.find(("patch", 9usize)).label(), Some("IN 5 right, ASIO input -"));
            assert!(w.try_find(("patch", 10usize)).is_none());
            // Between the chosen device and the next section.
            let top = |id: ElementId| w.find(id).bounds().top();
            let places = [top(("ASIO", 0usize).into()), top(("patch", 0usize).into()), top("WDM".into())];
            assert!(places.is_sorted(), "{places:?}");
        });
        for input in ["1", "2", "0"] {
            act(cx, window, |w, cx| w.click(("patch", 3usize), cx));
            for _ in 0..3 {
                advance(cx, 20);
                fake.tick(20);
            }
            assert_eq!(fake.take_writes(), [format!("patch.asio[3]={input}")]);
        }
        // A change made in Voicemeeter.
        fake.put("patch.asio[3]", 2.0);
        advance(cx, 100);
        act(cx, window, |w, _| assert_eq!(w.find(("patch", 3usize)).label(), Some("IN 2 right, ASIO input 2")));
        assert_eq!(fake.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn the_window_can_be_used_with_the_keyboard(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::potato());
        fake.put_text("Bus[3].device.name", "Old");
        let main = open(cx, fake.clone(), 1900., 1000.);
        advance(cx, 300);
        let before = cx.windows();
        act(cx, main, |w, cx| press_on(w, ("device", 3usize), "enter", cx));
        advance(cx, 100);
        let window = cx.windows().into_iter().find(|window| !before.contains(window)).unwrap();
        act(cx, window, |w, cx| press_on(w, "no-device", "enter", cx));
        advance(cx, 100);
        assert_eq!(fake.take_writes(), ["Bus[3].device.wdm="]);
    }

    #[gpui_kit::test]
    fn only_the_name_and_the_device_react_to_a_right_click(cx: &mut TestAppContext) {
        let main = open(cx, Arc::new(Fake::potato()), 1900., 1000.);
        advance(cx, 300);
        for line in [0usize, 8] {
            assert!(right_click(cx, main, ("mute", line)).is_none());
            assert!(right_click(cx, main, ("effects", line)).is_none());
            assert!(right_click(cx, main, ("heading-format", line)).is_none());
            assert!(right_click(cx, main, ("name", line)).is_some());
        }
        act(cx, main, |w, _| assert!(w.try_find(("device", 5usize)).is_none(), "B1 has no device"));
    }
}
