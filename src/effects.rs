//! The window that switches the user's effects on and off for one strip or bus.

use crate::controls::THUMB;
use crate::fx::{self, Effect, State, Type};
use crate::mixer::{BUSES, Connection, Line, Mixer};
use crate::mixer_page::{AddEffects, MixerPage};
use crate::settings::Settings;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, TitleBar};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Role, SharedString, Window, div, px, rgb};

pub struct Effects {
    line: Line,
    title: String,
    mixer: Entity<Mixer>,
    settings: Entity<Settings>,
    /// It knows the way to the Sound Fx page.
    page: Entity<MixerPage>,
    /// How much a bus plays of what the strips send. Empty for a strip.
    returns: Vec<(Type, Entity<SliderState>)>,
    error: Option<String>,
}

impl Effects {
    pub fn new(
        line: Line,
        title: String,
        mixer: Entity<Mixer>,
        settings: Entity<Settings>,
        page: Entity<MixerPage>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_in(&mixer, window, |this, _, window, cx| this.mixer_changed(window, cx)).detach();
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        let returns = match line {
            Line::Strip(_) => Vec::new(),
            Line::Bus(bus) => [Type::Reverb, Type::Delay].map(|kind| (kind, Self::slider(kind, bus, cx))).into(),
        };
        let mut this = Self { line, title, mixer, settings, page, returns, error: None };
        this.mixer_changed(window, cx);
        this
    }

    fn mixer_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Line::Bus(bus) = self.line {
            for (kind, slider) in &self.returns {
                let amount = self.mixer.read(cx).returns(*kind, bus);
                if (slider.read(cx).value().end() - amount).abs() > 0.01 {
                    slider.update(cx, |slider, cx| slider.set_value(amount, window, cx));
                }
            }
        }
        cx.notify();
    }

    fn slider(kind: Type, bus: usize, cx: &mut Context<Self>) -> Entity<SliderState> {
        let slider = cx.new(|_| SliderState::new().min(0.).max(10.).step(0.1));
        cx.subscribe(&slider, move |this, _, event: &SliderEvent, cx| {
            let (SliderEvent::Change(value) | SliderEvent::Release(value)) = event;
            // Without the rounding errors of the slider's steps.
            let amount = (value.end() * 10.).round() / 10.;
            let is_moving = matches!(event, SliderEvent::Change(_));
            this.change(cx, |settings, mixer| {
                // The settings file is written at the first and the last step only.
                if is_moving && settings.returns(kind).iter().any(|(one, _)| *one == bus) {
                    mixer.set_returns(kind, bus, amount);
                    return Ok(());
                }
                fx::choose_bus(settings, mixer, kind, bus, amount)
            });
        })
        .detach();
        slider
    }

    fn change(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Settings, &mut Mixer) -> Result<(), String>) {
        let result = self.settings.update(cx, |settings, cx| {
            cx.notify();
            self.mixer.update(cx, |mixer, cx| {
                cx.notify();
                change(settings, mixer)
            })
        });
        self.error = result.err();
        cx.notify();
    }

    /// The items of one type, each with its switch.
    fn items(&self, kind: Type, items: Vec<(usize, &String)>, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (settings, mixer, line) = (self.settings.read(cx), self.mixer.read(cx), self.line);
        let connected = mixer.connection() == Connection::Connected;
        let used = settings.used(line, kind);
        let state = fx::state(settings, mixer, line, kind);
        let rows = items.into_iter().map(|(i, name)| {
            let state = if used == Some(name) { state } else { State::Off };
            let (name, id) = (name.clone(), ("fx-switch", i));
            if state == State::Changed {
                let text = format!("{name}: changed in Voicemeeter");
                let again = cx.listener(move |this: &mut Self, _, _, cx| {
                    this.change(cx, |settings, mixer| fx::set_again(settings, mixer, line, kind));
                });
                let off = cx.listener(move |this: &mut Self, _, _, cx| {
                    this.change(cx, |settings, mixer| fx::switch_off(settings, mixer, line, kind));
                });
                let text = div()
                    .id(("fx-changed", i))
                    .role(Role::Status)
                    .aria_label(text)
                    .test_support()
                    .flex_1()
                    .min_w_0()
                    .child(name.clone())
                    .child(div().text_xs().text_color(cx.theme().warning).child("Changed in Voicemeeter"));
                let button = |id: &'static str, label: &'static str| {
                    let spoken = format!("{label}: {name}");
                    Button::new((id, i)).outline().small().label(label).accessibility_label(spoken)
                };
                let again = button("fx-again", "Set again").on_click(again);
                return div()
                    .h_flex()
                    .gap_2()
                    .child(text)
                    .child(again)
                    .child(button("fx-off", "Switch off").on_click(off));
            }
            let on = state == State::On;
            let word = match state {
                State::On => "On",
                State::Unknown => "Unknown",
                _ => "Off",
            };
            let label = div().flex_1().min_w_0().truncate().child(name.clone());
            let switch = Switch::new(id).checked(on).disabled(!connected).accessibility_label(name.clone()).on_click(
                cx.listener(move |this: &mut Self, on: &bool, _, cx| {
                    let on = *on;
                    this.change(cx, |settings, mixer| {
                        if on {
                            fx::switch_on(settings, mixer, line, &name)
                        } else {
                            fx::switch_off(settings, mixer, line, kind)
                        }
                    });
                }),
            );
            let word = div().flex_none().w(px(62.)).text_sm().text_color(cx.theme().muted_foreground).child(word);
            div().h_flex().gap_2().child(label).child(word).child(switch)
        });
        let rows: Vec<_> = rows.collect();
        let shared = kind.shared().is_some() && matches!(state, State::On | State::Changed);
        div()
            .v_flex()
            .gap_2()
            .child(div().font_semibold().child(kind.full_title()))
            .children(rows)
            .when(shared, |this| this.child(self.buses(kind, cx)))
    }

    /// Which buses play the shared reverb or delay.
    fn buses(&self, kind: Type, cx: &Context<Self>) -> impl IntoElement + use<> {
        let mixer = self.mixer.read(cx);
        let (what, first) = if kind == Type::Reverb { ("reverb", 0) } else { ("delay", 8) };
        let silent = !(0..8).any(|bus| mixer.returns(kind, bus) > 0.);
        let switches = (0..8).map(|bus| {
            let line = Line::Bus(bus);
            let on = mixer.returns(kind, bus) > 0.;
            let name = mixer.name(line);
            let label: SharedString =
                if name.is_empty() { BUSES[bus].into() } else { format!("{} {name}", BUSES[bus]).into() };
            let switch = Switch::new(("fx-bus", first + bus))
                .small()
                .checked(on)
                .label(label.clone())
                .accessibility_label(format!("{label} plays the {what}"))
                .on_change(cx.listener(move |this: &mut Self, on: &bool, _, cx| {
                    this.change(cx, |settings, mixer| {
                        fx::choose_bus(settings, mixer, kind, bus, if *on { 10. } else { 0. })
                    });
                }));
            div().w(px(112.)).overflow_hidden().child(switch)
        });
        let warning = silent.then(|| {
            let text = format!("No bus plays the {what} yet, so it cannot be heard. Choose at least one.");
            let warning = div().id(("fx-silent", first)).role(Role::Status).aria_label(text.clone()).test_support();
            warning.text_sm().text_color(cx.theme().warning).child(text)
        });
        let note = |text: String| div().text_xs().text_color(cx.theme().muted_foreground).child(text);
        div()
            .v_flex()
            .gap_2()
            .pl_3()
            .border_l_2()
            .border_color(cx.theme().border)
            .child(div().text_sm().child(format!("Which buses play the {what}?")))
            .child(div().flex().flex_wrap().gap_2().children(switches))
            .children(warning)
            .child(note(NOTE.replace("{}", what)))
            .when(kind == Type::Delay, |this| this.child(note(fx::DELAY_NOTE.into())))
    }

    /// How much a bus plays of the shared reverb and delay.
    fn returned(&self, bus: usize, cx: &Context<Self>) -> impl IntoElement + use<> {
        let mixer = self.mixer.read(cx);
        let connected = mixer.connection() == Connection::Connected;
        let grey = cx.theme().muted_foreground;
        let rows = self.returns.iter().enumerate().map(|(i, (kind, slider))| {
            let (title, amount) = (kind.title(), mixer.returns(*kind, bus));
            let shown = if connected { format!("{amount:.1}") } else { "-".into() };
            let slider = Slider::new(slider)
                .accessibility_label(format!("{title} played by this bus, {shown}"))
                .disabled(!connected)
                .text_color(rgb(THUMB));
            let slider = div().id(("fx-return", i)).test_support().flex_1().min_w(px(120.)).child(slider);
            let value = div().flex_none().w(px(40.)).text_right().text_sm().child(shown);
            let label = div().flex_none().w(px(80.)).child(title);
            let silent = (connected && !fx::is_sent(mixer, *kind)).then(|| {
                let text = format!("No strip has a {title} on, so there is nothing to hear yet.");
                let silent = div().id(("fx-unsent", i)).role(Role::Status).aria_label(text.clone()).test_support();
                silent.text_xs().text_color(grey).child(text)
            });
            let row = div().h_flex().gap_4().child(label).child(slider).child(value);
            div().v_flex().gap_1().child(row).children(silent)
        });
        let rows: Vec<_> = rows.collect();
        div()
            .v_flex()
            .gap_2()
            .child(div().font_semibold().child("Reverb and delay from the strips"))
            .child(div().text_xs().text_color(grey).child(RETURNED))
            .children(rows)
    }
}

const RETURNED: &str = "How much this bus plays of the reverb and delay that are on for Hardware In 1-5. It plays those of \
                        all these strips together, also of strips that are not sent to it. 0 is off.";

const NOTE: &str = "This choice counts for all strips: a chosen bus plays the {} of every strip that uses it, also of \
                    strips that are not sent to that bus. When the last one is switched off, the buses go back to what \
                    they were, and your choice returns with the next one.";

impl Render for Effects {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let grey = cx.theme().muted_foreground;
        let word = if matches!(self.line, Line::Strip(_)) { "strip" } else { "bus" };
        let settings = self.settings.read(cx);
        let mut all: Vec<_> = settings.effects.keys().collect();
        all.sort_by_cached_key(|name| name.to_lowercase());
        let of = |kind: Type| {
            // One that is on stays in sight while it is edited.
            let shown = |name: &str, effect: &Effect| {
                effect.kind == kind && (effect.fits(self.line) || settings.used(self.line, kind) == Some(name))
            };
            let items = all.iter().enumerate().filter(|(_, name)| shown(name, &settings.effects[**name]));
            items.map(|(i, name)| (i, *name)).collect::<Vec<_>>()
        };
        let types = Type::ALL.into_iter().filter(|kind| kind.fits(self.line)).map(|kind| (kind, of(kind)));
        let (with, without): (Vec<_>, Vec<_>) = types.partition(|(_, items)| !items.is_empty());
        let has_items = !with.is_empty();
        let with: Vec<_> =
            with.into_iter().map(|(kind, items)| self.items(kind, items, cx).into_any_element()).collect();
        let without = without.into_iter().enumerate().map(|(i, (kind, _))| {
            let name = kind.full_title();
            div()
                .id(("effect", i))
                .role(Role::ListItem)
                .aria_label(format!("{name}. {}", kind.explanation()))
                .test_support()
                .child(name)
                .child(div().text_xs().text_color(grey).child(kind.explanation()))
        });
        let without: Vec<_> = without.collect();
        let more = if has_items { "Other effects" } else { "Effects" };
        let more =
            (!without.is_empty()).then(|| div().font_semibold().child(format!("{more} this {word} can have")).pt_2());
        let status = |id: &'static str, text: String, cx: &App| {
            div()
                .id(id)
                .role(Role::Status)
                .aria_label(text.clone())
                .test_support()
                .text_sm()
                .text_color(cx.theme().danger)
                .child(text)
        };
        let offline = (has_items && self.mixer.read(cx).connection() != Connection::Connected)
            .then(|| status("fx-offline", format!("{} Effects cannot be switched.", fx::NOT_RUNNING), cx));
        let returned = match self.line {
            Line::Strip(_) => None,
            Line::Bus(bus) => Some(self.returned(bus, cx)),
        };
        let error = self.error.clone().map(|error| status("fx-window-error", error, cx));
        let add = cx.listener(|this: &mut Self, _, _, cx| this.page.update(cx, |_, cx| cx.emit(AddEffects)));
        div()
            .v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(TitleBar::new().child(self.title.clone()))
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .min_h_0()
                    .p_4()
                    .gap_3()
                    .children(offline)
                    .children(error)
                    .child(
                        div()
                            .id("effects")
                            .role(Role::List)
                            .v_flex()
                            .flex_1()
                            .min_h_0()
                            .gap_3()
                            .overflow_y_scroll()
                            .children(with)
                            .children(returned)
                            .children(more)
                            .children(without),
                    )
                    .child(Button::new("add-effects").primary().label("Add effects").on_click(add)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Page;
    use crate::app::tests::{advance, open_with, press_on, shell};
    use crate::device_names::fake::Fake as FakeDevices;
    use crate::fx::tests::examples;
    use crate::remote::fake::Fake;
    use gpui_kit::component::WindowExt as _;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AnyWindowHandle, TestAppContext};
    use std::path::PathBuf;
    use std::sync::Arc;

    pub struct Rig {
        pub fake: Arc<Fake>,
        pub main: AnyWindowHandle,
        path: PathBuf,
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            _ = std::fs::remove_file(&self.path);
        }
    }

    impl Rig {
        /// With one item of each of these types, named after it.
        fn new(cx: &mut TestAppContext, name: &str, kinds: &[Type]) -> Self {
            let path = std::env::temp_dir().join(format!("vmr-window-{name}-{}.toml", std::process::id()));
            _ = std::fs::remove_file(&path);
            let mut settings = Settings::load(&path).unwrap();
            let items = examples().into_iter().take(12).filter(|effect| kinds.contains(&effect.kind));
            let items = items.map(|effect| (effect.kind.key().to_owned(), effect));
            settings.change(|s| s.effects.extend(items)).unwrap();
            let fake = Arc::new(Fake::potato());
            let devices = Arc::new(FakeDevices::new(|_| String::new()));
            let main = open_with(cx, fake.clone(), devices, settings, 1900., 1000.);
            Self { fake, main, path }
        }

        fn open(&self, cx: &mut TestAppContext, line: Line) -> AnyWindowHandle {
            let before = cx.windows();
            act(self, cx, self.main, |w, cx| w.click(("effects", line.index()), cx));
            cx.windows().into_iter().find(|window| !before.contains(window)).unwrap()
        }

        /// Voicemeeter works on as well.
        fn wait(&self, cx: &mut TestAppContext, ms: u64) {
            for _ in 0..ms / 20 {
                self.fake.tick(20);
                advance(cx, 20);
            }
        }

        /// The number of an item in the window, by its name.
        fn index(&self, cx: &mut TestAppContext, name: &str) -> usize {
            let settings = shell(cx, self.main).read_with(cx, |shell, _| shell.settings.clone());
            settings.read_with(cx, |settings, _| settings.effects.keys().position(|key| key == name).unwrap())
        }
    }

    fn act<R>(
        rig: &Rig,
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        action: impl FnOnce(&mut Window, &mut App) -> R,
    ) -> R {
        let result = cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            action(window, cx)
        });
        rig.wait(cx, 40);
        result.unwrap()
    }

    fn checked(rig: &Rig, cx: &mut TestAppContext, window: AnyWindowHandle, i: usize) -> Option<bool> {
        act(rig, cx, window, |w, _| w.find(("fx-switch", i)).checked())
    }

    #[gpui_kit::test]
    fn the_button_opens_one_window_with_what_fits(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "fits", &Type::ALL);
        for line in Line::all() {
            let window = rig.open(cx, line);
            let before = cx.windows().len();
            act(&rig, cx, rig.main, |w, cx| w.click(("effects", line.index()), cx));
            assert_eq!(cx.windows().len(), before, "{line:?}");
            let shown =
                act(&rig, cx, window, |w, _| (0..20usize).filter(|i| w.try_find(("fx-switch", *i)).is_some()).count());
            let expected = match line {
                Line::Strip(0..=4) => 10,
                Line::Strip(6) => 3,
                _ => 2,
            };
            assert_eq!(shown, expected, "{line:?}");
        }
        assert_eq!(rig.fake.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn kinds_without_an_item_are_explained_until_there_is_one(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "explained", &[]);
        let settings = shell(cx, rig.main).read_with(cx, |shell, _| shell.settings.clone());
        let window = rig.open(cx, Line::Bus(0));
        let explained = |cx: &mut TestAppContext| {
            act(&rig, cx, window, |w, _| {
                let found = (0..20usize).map_while(|i| w.try_find(("effect", i)));
                found.map(|effect| effect.label().unwrap().to_owned()).collect::<Vec<_>>()
            })
        };
        assert_eq!(explained(cx).len(), 2);
        assert!(explained(cx)[1].starts_with("Limiter. Stops sound"));
        let add = |name: &str, effect: Effect, cx: &mut TestAppContext| {
            settings.update(cx, |settings, cx| {
                settings.change(|s| _ = s.effects.insert(name.into(), effect)).unwrap();
                cx.notify();
            });
        };
        // Saved meanwhile. One that is too low for a bus is not offered.
        add("Low", Effect { values: vec![-30.], ..Effect::new(Type::Limiter) }, cx);
        assert_eq!(explained(cx).len(), 2);
        add("Soft", Effect::new(Type::Limiter), cx);
        assert_eq!(explained(cx).len(), 1);
        assert_eq!(act(&rig, cx, window, |w, _| w.find(("fx-switch", 1usize)).label().unwrap().to_owned()), "Soft");
        settings.update(cx, |settings, cx| {
            settings.change(|s| s.rename_effect("Soft", "Softer")).unwrap();
            cx.notify();
        });
        assert_eq!(act(&rig, cx, window, |w, _| w.find(("fx-switch", 1usize)).label().unwrap().to_owned()), "Softer");
    }

    #[gpui_kit::test]
    fn add_effects_shows_the_page_in_the_main_window(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "add", &[]);
        let window = rig.open(cx, Line::Strip(5));
        let shown = |cx: &mut TestAppContext| act(&rig, cx, rig.main, |w, _| w.try_find("fx-page").is_some());
        for keyboard in [false, true] {
            shell(cx, rig.main).update(cx, |shell, cx| shell.go(Page::Mixer, cx));
            assert!(!shown(cx));
            act(&rig, cx, window, |w, cx| {
                if keyboard { press_on(w, "add-effects", "enter", cx) } else { w.click("add-effects", cx) }
            });
            assert!(shown(cx));
            assert!(act(&rig, cx, rig.main, |w, _| w.is_window_active()));
        }
    }

    #[gpui_kit::test]
    fn items_are_switched_on_and_off(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "switch", &[Type::Limiter, Type::NoiseGate]);
        let settings = shell(cx, rig.main).read_with(cx, |shell, _| shell.settings.clone());
        settings.update(cx, |settings, _| {
            let effect = Effect { values: vec![-3.], ..Effect::new(Type::Limiter) };
            settings.change(|s| _ = s.effects.insert("other".into(), effect)).unwrap();
        });
        let line = Line::Strip(1);
        let window = rig.open(cx, line);
        let [limiter, other, gate] = ["limiter", "other", "noise-gate"].map(|name| rig.index(cx, name));
        let limit = || rig.fake.number("Strip[1].Limit");
        act(&rig, cx, window, |w, cx| w.click(("fx-switch", limiter), cx));
        assert_eq!((limit(), checked(&rig, cx, window, limiter)), (-12., Some(true)));
        // One of the same kind replaces it, one of another kind does not. With the keyboard.
        act(&rig, cx, window, |w, cx| press_on(w, ("fx-switch", other), "space", cx));
        act(&rig, cx, window, |w, cx| press_on(w, ("fx-switch", gate), "space", cx));
        rig.wait(cx, 500);
        assert_eq!(limit(), -3.);
        assert_eq!([limiter, other, gate].map(|i| checked(&rig, cx, window, i)), [Some(false), Some(true), Some(true)]);

        // The buttons of the strip on both pages.
        let button = |cx: &mut TestAppContext, line: Line| {
            act(&rig, cx, rig.main, |w, _| w.find(("effects", line.index())).label().unwrap().to_owned())
        };
        assert_eq!(button(cx, line), "Strip 2, sound effects. On: noise-gate, other");
        assert_eq!(button(cx, Line::Strip(0)), "Strip 1, sound effects");
        rig.fake.put("Strip[1].Limit", -4.);
        rig.wait(cx, 40);
        let expected = "Strip 2, sound effects. On: noise-gate. Changed in Voicemeeter: other";
        assert_eq!(button(cx, line), expected);
        shell(cx, rig.main).update(cx, |shell, cx| shell.go(Page::AudioFlow, cx));
        assert_eq!(button(cx, line), expected);

        // Changed in Voicemeeter: set again, then left alone.
        act(&rig, cx, window, |w, cx| {
            assert_eq!(w.find(("fx-changed", other)).label(), Some("other: changed in Voicemeeter"));
            assert!(w.try_find(("fx-switch", other)).is_none());
            w.click(("fx-again", other), cx);
        });
        assert_eq!((limit(), checked(&rig, cx, window, other)), (-3., Some(true)));
        rig.fake.put("Strip[1].Limit", -4.);
        rig.wait(cx, 40);
        act(&rig, cx, window, |w, cx| w.click(("fx-off", other), cx));
        assert_eq!((limit(), checked(&rig, cx, window, other)), (-4., Some(false)));
        act(&rig, cx, window, |w, cx| w.click(("fx-switch", gate), cx));
        assert_eq!(checked(&rig, cx, window, gate), Some(false));
        rig.wait(cx, 500);
        assert_eq!(rig.fake.number("Strip[1].Gate"), 0.);
        assert_eq!(settings.read_with(cx, |settings, _| settings.uses().count()), 0);
    }

    #[gpui_kit::test]
    fn nothing_can_be_switched_without_voicemeeter(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "offline", &[Type::Limiter]);
        let window = rig.open(cx, Line::Bus(3));
        let limiter = rig.index(cx, "limiter");
        act(&rig, cx, window, |w, cx| w.click(("fx-switch", limiter), cx));
        rig.fake.state().online = false;
        rig.wait(cx, 100);
        rig.fake.take_writes();
        act(&rig, cx, window, |w, cx| {
            assert!(w.find("fx-offline").label().unwrap().contains("not running"));
            assert_eq!(w.find(("fx-switch", limiter)).disabled(), Some(true));
            w.click(("fx-switch", limiter), cx);
        });
        rig.fake.state().online = true;
        rig.fake.state().dirty = true;
        rig.wait(cx, 100);
        assert_eq!(checked(&rig, cx, window, limiter), Some(true));
        assert!(act(&rig, cx, window, |w, _| w.try_find("fx-offline").is_none()));
        assert_eq!(rig.fake.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn an_error_names_the_item_and_the_place(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "error", &[Type::Limiter]);
        let window = rig.open(cx, Line::Bus(3));
        let limiter = rig.index(cx, "limiter");
        rig.fake.state().refuse.insert("Bus[3].Limit".into());
        act(&rig, cx, window, |w, cx| w.click(("fx-switch", limiter), cx));
        rig.wait(cx, 200);
        let shown = cx.update_window(rig.main, |_, window, cx| window.notifications(cx).len()).unwrap();
        assert_eq!(shown, 1);
        assert!(act(&rig, cx, window, |w, _| w.try_find(("fx-changed", limiter)).is_some()));
    }

    #[gpui_kit::test]
    fn the_buses_of_a_reverb_are_chosen_below_it(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "buses", &[Type::Reverb, Type::Delay]);
        let [reverb, delay] = ["reverb", "delay"].map(|name| rig.index(cx, name));
        let windows = [0, 4].map(|strip| rig.open(cx, Line::Strip(strip)));
        let there = |cx: &mut TestAppContext, window, id: &'static str, i: usize| {
            act(&rig, cx, window, |w, _| w.try_find((id, i)).is_some())
        };
        assert!(!there(cx, windows[0], "fx-bus", 0));
        for window in windows {
            act(&rig, cx, window, |w, cx| w.click(("fx-switch", reverb), cx));
            assert!(there(cx, window, "fx-bus", 7) && there(cx, window, "fx-silent", 0));
        }
        act(&rig, cx, windows[0], |w, cx| w.click(("fx-switch", delay), cx));
        assert!(there(cx, windows[0], "fx-bus", 15) && there(cx, windows[0], "fx-silent", 8));
        assert!(!there(cx, windows[1], "fx-bus", 15));
        rig.wait(cx, 500);
        // None was chosen automatically.
        assert!((0..8).all(|bus| rig.fake.number(&format!("Bus[{bus}].ReturnReverb")) == 0.));
        act(&rig, cx, windows[0], |w, cx| w.click(("fx-bus", 2usize), cx));
        rig.wait(cx, 500);
        assert_eq!(rig.fake.number("Bus[2].ReturnReverb"), 10.);
        for window in windows {
            assert_eq!(act(&rig, cx, window, |w, _| w.find(("fx-bus", 2usize)).checked()), Some(true));
            assert!(!there(cx, window, "fx-silent", 0));
        }
        // It ends with the last reverb.
        for window in windows {
            act(&rig, cx, window, |w, cx| w.click(("fx-switch", reverb), cx));
            assert!(!there(cx, window, "fx-bus", 2));
        }
        rig.wait(cx, 800);
        assert_eq!((rig.fake.number("Bus[2].ReturnReverb"), rig.fake.number("Fx.Reverb.On")), (0., 0.));
    }

    #[gpui_kit::test]
    fn a_bus_has_sliders_for_the_reverb_and_delay_it_plays(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "returned", &[Type::Reverb]);
        let reverb = rig.index(cx, "reverb");
        let settings = shell(cx, rig.main).read_with(cx, |shell, _| shell.settings.clone());
        let [strip, bus] = [Line::Strip(0), Line::Bus(1)].map(|line| rig.open(cx, line));
        let there = |cx: &mut TestAppContext, window, id: &'static str, i: usize| {
            act(&rig, cx, window, |w, _| w.try_find((id, i)).is_some())
        };
        let number = |name: &str| rig.fake.number(name);
        assert!(!there(cx, strip, "fx-return", 0));
        assert!(there(cx, bus, "fx-unsent", 0) && there(cx, bus, "fx-unsent", 1));
        // The middle, without a reverb: as with the knob in Voicemeeter, it stays.
        act(&rig, cx, bus, |w, cx| w.click(("fx-return", 1usize), cx));
        rig.wait(cx, 500);
        let middle = number("Bus[1].ReturnDelay");
        assert!((4. ..6.).contains(&middle), "{middle}");
        assert!(settings.read_with(cx, |settings, _| settings.returns(Type::Delay).is_empty()));

        act(&rig, cx, strip, |w, cx| w.click(("fx-switch", reverb), cx));
        rig.wait(cx, 500);
        assert!(!there(cx, bus, "fx-unsent", 0) && there(cx, bus, "fx-unsent", 1));
        act(&rig, cx, bus, |w, cx| {
            let at = w.find(("fx-return", 0usize)).bounds();
            w.drag(at.center(), at.right_center(), cx);
        });
        rig.wait(cx, 500);
        assert_eq!(number("Bus[1].ReturnReverb"), 10.);
        assert_eq!(settings.read_with(cx, |settings, _| settings.returns(Type::Reverb)[0].1.amount), 10.);
        assert_eq!(act(&rig, cx, strip, |w, _| w.find(("fx-bus", 1usize)).checked()), Some(true));
        // Changed in Voicemeeter: the slider follows without writing.
        rig.fake.take_writes();
        rig.fake.put("Bus[1].ReturnReverb", 3.);
        rig.wait(cx, 100);
        act(&rig, cx, bus, |_, _| ());
        assert_eq!(rig.fake.take_writes(), [""; 0]);
        act(&rig, cx, strip, |w, cx| w.click(("fx-switch", reverb), cx));
        rig.wait(cx, 800);
        assert_eq!((number("Bus[1].ReturnReverb"), number("Bus[1].ReturnDelay")), (3., middle));

        rig.fake.state().online = false;
        rig.wait(cx, 100);
        act(&rig, cx, bus, |w, cx| w.click(("fx-return", 0usize), cx));
        rig.fake.state().online = true;
        rig.fake.state().dirty = true;
        rig.wait(cx, 100);
        assert_eq!(rig.fake.take_writes().iter().filter(|write| write.contains("Return")).count(), 0);
    }
}
