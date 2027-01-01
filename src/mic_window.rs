//! The window of one mic tray: what it is linked to, its state, its overlay, its looks and its sounds. Texts: contracts/external-interfaces.md of spec 007.

use crate::app::Shell;
use crate::fx_page::{note, status, words};
use crate::hotkeys::Target;
use crate::hotkeys_page::{grid, names, toggle};
use crate::mic_art::{self, Pictures};
use crate::mics::{self, Change, Look, Mic, SIZES, State};
use crate::mics_page::{CHOOSE, TITLE, mark, symbol};
use crate::mixer::Mixer;
use crate::properties;
use crate::settings::Settings;
use crate::sounds;
use crate::sources::Sources;
use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, TitleBar};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, FocusHandle, KeyDownEvent, Role, Task, WeakEntity, Window, WindowBounds, WindowOptions, div,
    px, size,
};
use std::path::{Path, PathBuf};

/// Below the grid, if a cell is chosen.
const CELL_NOTE: &str = "A cell can be live although its strip is muted.";

pub struct MicWindow {
    number: u16,
    shell: WeakEntity<Shell>,
    mixer: Entity<Mixer>,
    settings: Entity<Settings>,
    sources: Entity<Sources>,
    pictures: Entity<Pictures>,
    /// Of the sounds for live and for muted, and the pictures for them, if the user has chosen one.
    files: [Option<PathBuf>; 4],
    /// What is wrong with each of them.
    gone: [Option<&'static str>; 4],
    checking: Option<Task<()>>,
    /// Why the last change failed.
    error: Option<String>,
    focus: FocusHandle,
    /// Of "Mute" and "Unmute": only one of them is there.
    mute_focus: FocusHandle,
    /// Of the overlay, in percent.
    size: Entity<SliderState>,
    /// The user is moving it, so it does not follow the settings.
    sizing: bool,
}

/// Wide enough for the whole grid, if the screen is.
pub fn window_options(cx: &App) -> WindowOptions {
    let mut wanted = size(px(960.), px(1020.));
    if let Some(display) = cx.primary_display() {
        wanted = wanted.min(&(display.bounds().size - size(px(40.), px(80.))));
    }
    let window_bounds = Some(WindowBounds::centered(None, wanted, cx));
    WindowOptions { window_bounds, ..properties::window_options(TITLE, wanted.height, cx) }
}

impl MicWindow {
    pub fn new(
        number: u16,
        shell: WeakEntity<Shell>,
        (mixer, settings, sources, pictures): (Entity<Mixer>, Entity<Settings>, Entity<Sources>, Entity<Pictures>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&mixer, |_, _, cx| cx.notify()).detach();
        cx.observe(&sources, |_, _, cx| cx.notify()).detach();
        cx.observe(&pictures, |_, _, cx| cx.notify()).detach();
        // The user may have taken a file away.
        cx.observe_window_activation(window, |this, _, cx| this.check_files(true, cx)).detach();
        cx.observe_in(&settings, window, |this, _, window, cx| this.follow_settings(window, cx)).detach();
        // So that Tab and Escape work without a click.
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let mute_focus = cx.focus_handle().tab_stop(true);
        let size = cx.new(|_| SliderState::new().min(*SIZES.start() as f32).max(*SIZES.end() as f32).step(1.));
        cx.subscribe_in(&size, window, |this, _, event: &SliderEvent, window, cx| {
            this.sizing = matches!(event, SliderEvent::Change(_));
            // The settings file is written once, at the end.
            if let SliderEvent::Release(size) = event {
                let size = size.end() as u16;
                this.change(|mic| mic.size = size, cx);
                this.follow_settings(window, cx);
            }
            cx.notify();
        })
        .detach();
        let mut this = Self {
            number,
            shell,
            mixer,
            settings,
            sources,
            pictures,
            files: Default::default(),
            gone: [None; 4],
            checking: None,
            error: None,
            focus,
            mute_focus,
            size,
            sizing: false,
        };
        this.follow_settings(window, cx);
        this
    }

    /// Shows the mic tray with this number from now on.
    pub fn show(&mut self, number: u16, window: &mut Window, cx: &mut Context<Self>) {
        if self.number != number {
            (self.number, self.error, self.sizing) = (number, None, false);
        }
        self.follow_settings(window, cx);
    }

    /// Goes with its mic tray.
    fn follow_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.check_files(false, cx);
        let settings = self.settings.read(cx);
        match settings.mics.get(&self.number).map(|mic| mic.size as f32) {
            None => window.remove_window(),
            Some(size) if !self.sizing && self.size.read(cx).value().end() != size => {
                self.size.update(cx, |slider, cx| slider.set_value(size, window, cx));
            }
            Some(_) => (),
        }
        cx.notify();
    }

    /// Looks whether the chosen files can be used, in the background because sounds can be large. `again`: also if they are
    /// the same as before.
    fn check_files(&mut self, again: bool, cx: &mut Context<Self>) {
        let settings = self.settings.read(cx);
        let Some(mic) = settings.mics.get(&self.number) else { return };
        let folder = settings.folder().join(mics::FOLDER);
        let picture = |look: &Look| if let Look::Picture(file) = look { Some(folder.join(file)) } else { None };
        let sound = |file: &Option<String>| file.as_ref().map(|file| folder.join(file));
        let files = [sound(&mic.live_sound), sound(&mic.muted_sound), picture(&mic.live), picture(&mic.muted)];
        if files == self.files && !again {
            return;
        }
        for i in (0..files.len()).filter(|i| files[*i] != self.files[*i]) {
            self.gone[i] = None;
        }
        self.files = files.clone();
        let checked = cx.background_executor().spawn(async move {
            let sound: fn(&Path) -> bool = |file| sounds::check(file).is_ok();
            let picture: fn(&Path) -> bool = |file| mic_art::read_picture(file).is_ok();
            let mut usable = [sound, sound, picture, picture].into_iter();
            files.map(|file| {
                let (usable, file) = (usable.next()?, file?);
                if !file.is_file() { Some(MISSING) } else { (!usable(&file)).then_some(UNUSABLE) }
            })
        });
        self.checking = Some(cx.spawn(async move |this, cx| {
            let gone = checked.await;
            this.update(cx, |this, cx| {
                this.gone = gone;
                cx.notify();
            })
            .ok();
        }));
    }

    fn change(&mut self, change: impl FnOnce(&mut Mic), cx: &mut Context<Self>) {
        let number = self.number;
        let saved = self.settings.update(cx, |settings, cx| {
            cx.notify();
            mics::change(settings, number, change)
        });
        if let Err(e) = &saved {
            log::error!("mic tray {number} cannot be saved: {e}");
        }
        self.error = saved.err().map(|reason| format!("It cannot be saved: {reason}"));
        cx.notify();
    }

    /// Returns whether it is the window of this mic tray, which shows the problem then.
    pub fn tell(&mut self, number: u16, problem: &str, cx: &mut Context<Self>) -> bool {
        if self.number == number {
            self.error = Some(problem.into());
            cx.notify();
        }
        self.number == number
    }

    /// Lets the shell do something for this mic tray.
    fn ask(&mut self, cx: &mut Context<Self>, act: impl FnOnce(&mut Shell, u16, &mut Context<Shell>)) {
        let number = self.number;
        self.error = None;
        self.shell.update(cx, |shell, cx| act(shell, number, cx)).ok();
        cx.notify();
    }

    fn heading(&self, mic: &Mic, window: &Window, cx: &Context<Self>) -> impl IntoElement + use<> {
        let mixer = self.mixer.read(cx);
        let state = mic.state(mixer);
        let names = if mic.apply_to.is_empty() { "Not linked yet".into() } else { names(&mic.apply_to, mixer) };
        let mute = state != State::Muted;
        // Two ids, so that a press on one never ends as a click on the other.
        let (id, text) = if mute { ("mic-mute", "Mute") } else { ("mic-unmute", "Unmute") };
        let stamp = self.shell.upgrade().and_then(|shell| shell.read(cx).mic_stamp(self.number));
        let (shell, number) = (self.shell.clone(), self.number);
        let button = Button::new(id)
            .primary()
            .label(text)
            .track_focus(&self.mute_focus)
            .disabled(state == State::Unknown || stamp.is_none())
            .on_click(move |_, _, cx| {
                let Some(stamp) = stamp else { return };
                let change = Change::Mute(mute, stamp);
                shell.update(cx, |shell, cx| shell.change_mic(number, change, "in its window", cx)).ok();
            });
        let on = cx.listener(|this, on: &bool, _, cx| this.change(|mic| mic.off = !*on, cx));
        div()
            .h_flex()
            .gap_3()
            .child(mark(mic, state, self.pictures.read(cx), window, cx))
            .child(
                div()
                    .id("mic-heading")
                    .role(Role::Status)
                    .aria_label(format!("{names}, {}", state.word()))
                    .test_support()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_semibold().child(names))
                    .child(div().text_sm().child(state.word())),
            )
            .child(Switch::new("mic-on").label("Use this mic tray").checked(!mic.off).on_click(on))
            .child(div().flex_none().child(button))
    }

    fn links(&self, mic: &Mic, cx: &Context<Self>) -> impl IntoElement + use<> {
        let this = cx.entity();
        let change = move |target: Target, _: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| this.change(|mic| toggle(&mut mic.apply_to, target), cx));
        };
        let on = (self.settings.read(cx), self.mixer.read(cx));
        let has_cell = mic.apply_to.iter().any(|target| matches!(target, Target::Cell(..)));
        div()
            .v_flex()
            .gap_2()
            .child(div().font_semibold().child("Applies to"))
            .child(grid("Applies to".into(), &mic.apply_to, on, change, cx))
            .when(has_cell, |this| this.child(note(CELL_NOTE, cx)))
            .when(mic.apply_to.is_empty(), |this| this.child(words(CHOOSE).text_sm().text_color(cx.theme().warning)))
    }

    fn overlay(&self, mic: &Mic, cx: &Context<Self>) -> impl IntoElement + use<> {
        let size = format!("{}%", self.size.read(cx).value().end());
        let slider = Slider::new(&self.size).accessibility_label(format!("Size, {size}"));
        let show = cx.listener(|this, on: &bool, _, cx| this.change(|mic| mic.overlay = *on, cx));
        let bring = cx.listener(|this, _, _, cx| {
            this.ask(cx, |shell, number, cx| shell.change_mic(number, Change::Bring, "", cx));
        });
        let reset = cx.listener(|this, _, _, cx| this.change(|mic| mic.place = None, cx));
        let slider = div()
            .h_flex()
            .gap_2()
            .child("Size")
            .child(div().id("mic-size").test_support().w(px(200.)).child(slider))
            .child(div().w(px(44.)).text_right().child(size));
        div().v_flex().gap_2().child(div().font_semibold().child("Overlay")).child(
            div()
                .h_flex()
                .flex_wrap()
                .gap_x_6()
                .gap_y_2()
                .text_sm()
                .child(Switch::new("mic-overlay").label("Show overlay").checked(mic.overlay).on_click(show))
                .child(slider)
                .child(
                    Button::new("mic-bring")
                        .small()
                        .label("Bring overlay here")
                        .disabled(!mic.is_used())
                        .on_click(bring),
                )
                .child(
                    Button::new("mic-reset")
                        .small()
                        .label("Reset overlay position")
                        .disabled(!mic.overlay)
                        .on_click(reset),
                ),
        )
    }
}

impl MicWindow {
    /// The look for muted, or for live.
    fn look(
        &self,
        muted: bool,
        title: &'static str,
        mic: &Mic,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let (i, present) = (muted as usize, mic.look(muted));
        let state = if muted { State::Muted } else { State::Live };
        let button = |id: &'static str, n: usize, text: &str, chosen: bool| {
            let button = Button::new((id, n)).small().toggled(chosen);
            // As in the grid.
            let button = if chosen { button.primary().icon(IconName::Check) } else { button };
            button.accessibility_label(format!("{title}: {text}"))
        };
        let colours = Look::COLOURS.into_iter().enumerate().map(|(n, (look, name))| {
            let drawn = symbol(state, mic_art::colour(&look).unwrap_or(mic_art::GREY), None, window, cx);
            let (name, chosen) = (mics::title(name), look == *present);
            let choose = cx.listener(move |this, _, _, cx| this.change(|mic| *mic.look_mut(muted) = look.clone(), cx));
            button("mic-colour", 6 * i + n, &name, chosen).tooltip(name).child(drawn).on_click(choose)
        });
        let ask = |change: fn(bool) -> Change| {
            cx.listener(move |this: &mut Self, _, _, cx| {
                this.ask(cx, |shell, number, cx| shell.change_mic(number, change(muted), "", cx));
            })
        };
        // What was chosen there.
        let drawn = |chosen: bool| chosen.then(|| mark(mic, state, self.pictures.read(cx), window, cx));
        let (own, picture) = (matches!(present, Look::Own(_)), matches!(present, Look::Picture(_)));
        let own = button("mic-own-colour", i, "Own colour…", own).children(drawn(own)).child("Own colour…");
        let picture = button("mic-picture", i, "Picture…", picture).children(drawn(picture)).child("Picture…");
        let row = div()
            .h_flex()
            .flex_wrap()
            .gap_2()
            .text_sm()
            .child(div().w(px(104.)).child(title))
            .children(colours)
            .child(own.on_click(ask(Change::AskColour)))
            .child(picture.on_click(ask(Change::AskPicture)));
        let gone = self.gone[2 + i].map(|text| file_gone(2 + i, text, cx));
        div().v_flex().gap_1().child(row).children(gone)
    }

    fn sounds(&self, mic: &Mic, cx: &Context<Self>) -> impl IntoElement + use<> {
        let play = cx.listener(|this, on: &bool, _, cx| this.change(|mic| mic.sounds = *on, cx));
        let devices = self.sources.read(cx).outputs();
        let (this, choices) = (cx.entity(), mic.outputs(&devices));
        let missing = mic.missing_output(&devices).map(|device| &device.name);
        let missing = missing.map(|name| format!("{name} is not connected, so nothing is played."));
        let choices: Vec<_> = choices.into_iter().map(|(at, text)| (mic.plays_on(at.as_ref()), at, text)).collect();
        let present = choices.iter().find(|(chosen, ..)| *chosen).map(|(.., text)| text.clone()).unwrap_or_default();
        let output = Button::new("mic-output")
            .outline()
            .small()
            .dropdown_caret(true)
            .accessibility_label(format!("Output of the sounds: {present}"))
            .label(present)
            .dropdown_menu(move |menu, _, _| {
                choices.iter().cloned().fold(menu, |menu, (chosen, output, text)| {
                    let this = this.clone();
                    let choose = move |_: &_, _: &mut Window, cx: &mut App| {
                        this.update(cx, |this, cx| this.change(|mic| mic.output = output.clone(), cx));
                    };
                    menu.item(PopupMenuItem::new(text).checked(chosen).on_click(choose))
                })
            });
        let row = || div().h_flex().flex_wrap().gap_x_6().gap_y_2().text_sm();
        div()
            .v_flex()
            .gap_2()
            .child(div().font_semibold().child("Sounds"))
            .child(
                row()
                    .child(Switch::new("mic-sounds").label("Play sounds").checked(mic.sounds).on_click(play))
                    .child(div().h_flex().gap_2().child("Output of the sounds").child(output)),
            )
            .children(missing.map(|text| status("mic-output-missing", text, cx.theme().warning)))
            .child(self.sound(true, "Mute sound", &mic.muted_sound, cx))
            .child(self.sound(false, "Unmute sound", &mic.live_sound, cx))
    }

    /// The sound for muted, or for live.
    fn sound(
        &self,
        muted: bool,
        title: &'static str,
        file: &Option<String>,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let i = muted as usize;
        let choose = cx.listener(move |this, _, _, cx| {
            this.ask(cx, |shell, number, cx| shell.choose_sound(number, muted, cx));
        });
        let built_in = cx.listener(move |this, _, _, cx| this.change(|mic| *mic.sound_mut(muted) = None, cx));
        let test = cx.listener(move |this, _, _, cx| {
            this.ask(cx, |shell, number, cx| shell.change_mic(number, Change::Test(muted), "", cx));
        });
        let button = |id: &'static str, text: &'static str| {
            Button::new((id, i)).small().label(text).accessibility_label(format!("{title}: {text}"))
        };
        let word = if file.is_some() { "Own file" } else { "Built-in" };
        let word = div()
            .id(("mic-sound", i))
            .role(Role::Label)
            .aria_label(format!("{title}: {word}"))
            .test_support()
            .w(px(72.))
            .child(word);
        let row = div()
            .h_flex()
            .gap_3()
            .text_sm()
            .child(div().w(px(104.)).child(title))
            .child(word)
            .child(button("mic-sound-choose", "Choose…").on_click(choose))
            .child(button("mic-sound-built-in", "Built-in").disabled(file.is_none()).on_click(built_in))
            .child(button("mic-sound-test", "Test").on_click(test));
        let gone = self.gone[i].map(|text| file_gone(i, text, cx));
        div().v_flex().gap_1().child(row).children(gone)
    }
}

const MISSING: &str = "The file is missing, so the built-in one is used.";
const UNUSABLE: &str = "The file cannot be used, so the built-in one is used.";

/// Below a chosen file, which is the one with this place in `gone`.
fn file_gone(i: usize, text: &'static str, cx: &App) -> impl IntoElement + use<> {
    let this = div().id(("mic-gone", i)).role(Role::Label).aria_label(text).aria_value(text).test_support();
    this.text_sm().text_color(cx.theme().warning).child(text)
}

impl Render for MicWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let close = |event: &KeyDownEvent, window: &mut Window, _: &mut App| {
            if event.keystroke.key == "escape" {
                window.remove_window();
            }
        };
        // It is gone just before the window closes.
        let parts = self.settings.read(cx).mics.get(&self.number).map(|mic| {
            let parts = div().v_flex().gap_6().child(self.heading(mic, window, cx));
            let looks = [("Live icon", false), ("Muted icon", true)];
            let looks = looks.map(|(title, muted)| self.look(muted, title, mic, window, cx));
            let looks = div().v_flex().gap_2().child(div().font_semibold().child("Look")).children(looks);
            parts.child(self.links(mic, cx)).child(self.overlay(mic, cx)).child(looks).child(self.sounds(mic, cx))
        });
        div()
            .v_flex()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(close)
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(TitleBar::new().child(TITLE))
            .children(
                self.error
                    .clone()
                    .map(|error| div().px_4().pt_4().child(status("mic-error", error, cx.theme().danger))),
            )
            .child(div().id("content").v_flex().flex_1().min_h_0().overflow_y_scroll().p_4().children(parts))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::app::tests::{WithTray, advance, press_on};
    use crate::hotkeys::Target;
    use crate::hotkeys_page::index;
    use crate::mics::{Mic, tests::Folder};
    use crate::mics_page::{self, CHOOSE, Edit, tests::mic};
    use crate::mixer::Line;
    use crate::overlay::Placed;
    use crate::settings::Settings;
    use gpui_kit::component::Root;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AnyWindowHandle, App, ElementId, TestAppContext, Window};
    use std::collections::BTreeMap;

    const MIC: Target = Target::Line(Line::Strip(0));
    const GAME: Target = Target::Line(Line::Strip(1));
    const IN_A1: Target = Target::Cell(0, 0);

    impl WithTray {
        /// The window of a mic tray, if it is open. These tests open no other small window.
        pub fn mic_window(&self, cx: &TestAppContext) -> Option<AnyWindowHandle> {
            let mut others: Vec<_> = cx.windows().into_iter().filter(|other| *other != self.window).collect();
            assert!(others.len() <= 1, "there is one window at a time");
            others.pop()
        }

        /// Does something there, and lets Voicemeeter answer.
        #[track_caller]
        pub fn in_mic_window<R>(&self, cx: &mut TestAppContext, act: impl FnOnce(&mut Window, &mut App) -> R) -> R {
            let window = self.mic_window(cx).expect("there is no window of a mic tray");
            let act = |window: &mut Window, cx: &mut App| {
                window.render_frame(cx);
                act(window, cx)
            };
            let result = cx.update_window(window, |_, window, cx| act(window, cx)).unwrap();
            for _ in 0..5 {
                self.fake.tick(20);
                advance(cx, 20);
            }
            result
        }

        /// Opens it from the page.
        pub fn edit_mic(&self, cx: &mut TestAppContext, number: usize) {
            self.click(cx, mics_page::TITLE);
            self.click(cx, ("mic-edit", number));
        }
    }

    /// The page with these mic trays, from number 1 on.
    fn open(cx: &mut TestAppContext, name: &str, mics: &[&[Target]]) -> WithTray {
        let app = WithTray::new(cx, &format!("mic-window-{name}"), false, |s| {
            s.tray_notice_shown = true;
            s.mics = (1..).zip(mics.iter().map(|apply_to| mic(apply_to))).collect();
        });
        app.fake.put_text("Strip[0].Label", "Mic");
        app.click(cx, mics_page::TITLE);
        app
    }

    fn saved(app: &WithTray) -> BTreeMap<u16, Mic> {
        Settings::load(&app.path).unwrap().mics
    }

    fn field(target: Target) -> ElementId {
        ("hotkey-target", index(target)).into()
    }

    /// A click on one of the grid.
    fn link(app: &WithTray, cx: &mut TestAppContext, target: Target) {
        app.in_mic_window(cx, |window, cx| window.click(field(target), cx));
    }

    /// Which of `MIC`, `GAME` and `IN_A1` are chosen in the grid.
    fn chosen(app: &WithTray, cx: &mut TestAppContext) -> [bool; 3] {
        app.in_mic_window(cx, |window, _| {
            [MIC, GAME, IN_A1].map(|target| window.find(field(target)).checked().unwrap())
        })
    }

    fn says(app: &WithTray, cx: &mut TestAppContext, text: &'static str) -> bool {
        app.in_mic_window(cx, |window, _| window.try_find(text).is_some())
    }

    fn heading(app: &WithTray, cx: &mut TestAppContext) -> String {
        app.in_mic_window(cx, |window, _| window.find("mic-heading").label().unwrap_or_default().to_owned())
    }

    /// Whether "Mute" and "Unmute" can be pressed. `None`: it is not there.
    fn buttons(app: &WithTray, cx: &mut TestAppContext) -> [Option<bool>; 2] {
        app.in_mic_window(cx, |window, _| {
            [("mic-mute", "Mute"), ("mic-unmute", "Unmute")].map(|(id, text)| {
                let button = window.try_find(id)?;
                assert_eq!(button.label(), Some(text));
                Some(button.disabled() != Some(true))
            })
        })
    }

    #[gpui_kit::test]
    fn add_and_edit_open_the_window(cx: &mut TestAppContext) {
        let app = open(cx, "open", &[&[GAME]]);
        assert_eq!(app.mic_window(cx), None);
        app.click(cx, "add-mic");
        assert!(says(&app, cx, CHOOSE), "it does not ask what it is for");
        assert_eq!(chosen(&app, cx), [false; 3]);
        link(&app, cx, MIC);
        assert_eq!(saved(&app), [(1, mic(&[GAME])), (2, mic(&[MIC]))].into());

        app.in_mic_window(cx, |window, _| window.remove_window());
        assert_eq!(app.mic_window(cx), None);
        app.click(cx, ("mic-edit", 1usize));
        assert_eq!(heading(&app, cx), "Hardware In 2, Live");
        assert_eq!(chosen(&app, cx), [false, true, false]);
    }

    #[gpui_kit::test]
    fn another_one_is_shown_in_the_same_window(cx: &mut TestAppContext) {
        let app = open(cx, "another", &[&[MIC], &[GAME]]);
        app.click(cx, ("mic-edit", 1usize));
        let window = app.mic_window(cx);
        assert_eq!(heading(&app, cx), "Mic (Hardware In 1), Live");
        app.click(cx, ("mic-edit", 2usize));
        assert_eq!(app.mic_window(cx), window);
        assert_eq!(heading(&app, cx), "Hardware In 2, Live");
        assert_eq!(chosen(&app, cx), [false, true, false]);
        link(&app, cx, IN_A1);
        app.in_mic_window(cx, |window, cx| window.click("mic-mute", cx));
        assert_eq!(saved(&app), [(1, mic(&[MIC])), (2, mic(&[GAME, IN_A1]))].into());
        assert_eq!(["Strip[0].Mute", "Strip[1].Mute"].map(|mute| app.fake.number(mute)), [0., 1.]);

        // The one that is open already comes to the front.
        for number in [2usize, 1] {
            cx.update_window(app.window, |_, window, _| window.activate_window()).unwrap();
            app.click(cx, ("mic-edit", number));
            assert_eq!((app.mic_window(cx), cx.update(|cx| cx.active_window())), (window, window));
        }
        // Twice while Windows is still making it: the last one counts.
        app.in_mic_window(cx, |window, _| window.remove_window());
        app.act(cx, |shell, _, cx| {
            shell.mics_page.update(cx, |_, cx| {
                cx.emit(Edit(1));
                cx.emit(Edit(2));
            })
        });
        advance(cx, 100);
        assert!(heading(&app, cx).starts_with("Hardware In 2, "));
    }

    #[gpui_kit::test]
    fn links_work_at_once(cx: &mut TestAppContext) {
        let app = open(cx, "links", &[&[]]);
        let line = |cx: &mut TestAppContext| {
            app.act(cx, |_, window, _| window.find(("mic", 1usize)).label().unwrap_or_default().to_owned())
        };
        app.click(cx, ("mic-edit", 1usize));
        link(&app, cx, MIC);
        link(&app, cx, IN_A1);
        assert_eq!(saved(&app)[&1].apply_to, [MIC, IN_A1]);
        assert_eq!(chosen(&app, cx), [true, false, true]);
        assert_eq!(heading(&app, cx), "Mic (Hardware In 1), Mic in A1, Live");
        assert_eq!(line(cx), "Mic tray 1: Mic (Hardware In 1), Mic in A1, Live");
        assert!(!says(&app, cx, CHOOSE));
        link(&app, cx, MIC);
        assert_eq!(saved(&app)[&1].apply_to, [IN_A1]);
        link(&app, cx, IN_A1);
        assert_eq!(saved(&app)[&1].apply_to, []);
        assert_eq!(chosen(&app, cx), [false; 3]);
        assert!(says(&app, cx, CHOOSE));
        // A link mutes and unmutes nothing.
        assert_eq!(app.fake.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn the_heading_follows_voicemeeter(cx: &mut TestAppContext) {
        let app = open(cx, "heading", &[&[MIC], &[]]);
        app.click(cx, ("mic-edit", 1usize));
        assert_eq!(buttons(&app, cx), [Some(true), None]);
        app.fake.put("Strip[0].Mute", 1.);
        app.fake.put_text("Strip[0].Label", "Voice");
        advance(cx, 40);
        assert_eq!(heading(&app, cx), "Voice (Hardware In 1), Muted");
        assert_eq!(buttons(&app, cx), [None, Some(true)]);
        // Without being drawn by this test.
        app.fake.put("Strip[0].Mute", 0.);
        advance(cx, 40);
        let window = app.mic_window(cx).unwrap();
        let label = cx.update_window(window, |_, window, _| window.find("mic-heading").label().map(str::to_owned));
        assert_eq!(label.unwrap().as_deref(), Some("Voice (Hardware In 1), Live"));
        app.fake.put("Strip[0].Mute", 1.);
        advance(cx, 40);
        // Only asked for.
        app.fake.state().ignore.insert("Strip[0].Mute".into());
        app.in_mic_window(cx, |window, cx| window.click("mic-unmute", cx));
        assert_eq!(heading(&app, cx), "Voice (Hardware In 1), Muted");
        app.fake.state().online = false;
        advance(cx, 100);
        assert!(heading(&app, cx).ends_with(", Unknown"));
        assert_eq!(buttons(&app, cx), [Some(false), None]);
        // Without links there is nothing to mute.
        app.fake.state().online = true;
        app.click(cx, ("mic-edit", 2usize));
        assert!(!buttons(&app, cx).contains(&Some(true)));
    }

    #[gpui_kit::test]
    fn a_cell_has_a_note(cx: &mut TestAppContext) {
        let app = open(cx, "note", &[&[MIC]]);
        app.click(cx, ("mic-edit", 1usize));
        assert!(!says(&app, cx, CELL_NOTE));
        link(&app, cx, IN_A1);
        assert!(says(&app, cx, CELL_NOTE));
        link(&app, cx, IN_A1);
        assert!(!says(&app, cx, CELL_NOTE));
    }

    #[gpui_kit::test]
    fn a_link_that_cannot_be_saved_is_told(cx: &mut TestAppContext) {
        let app = open(cx, "refused", &[&[MIC]]);
        app.click(cx, ("mic-edit", 1usize));
        // A folder where the file belongs.
        std::fs::remove_file(&app.path).unwrap();
        std::fs::create_dir(&app.path).unwrap();
        let error = |cx: &mut TestAppContext| {
            app.in_mic_window(cx, |window, _| Some(window.try_find("mic-error")?.label()?.to_owned()))
        };
        for target in [GAME, MIC] {
            link(&app, cx, target);
            let error = error(cx);
            assert!(error.as_ref().is_some_and(|error| error.starts_with("It cannot be saved: ")), "{error:?}");
            assert_eq!(chosen(&app, cx), [true, false, false]);
        }
        std::fs::remove_dir(&app.path).unwrap();
        link(&app, cx, GAME);
        assert_eq!((error(cx), chosen(&app, cx)), (None, [true, true, false]));
    }

    #[gpui_kit::test]
    fn it_closes_with_its_mic_tray_and_with_the_main_window(cx: &mut TestAppContext) {
        let app = open(cx, "closes", &[&[MIC], &[GAME], &[]]);
        app.click(cx, ("mic-edit", 1usize));
        app.click(cx, ("mic-delete", 2usize));
        assert_eq!(heading(&app, cx), "Mic (Hardware In 1), Live", "another one was deleted");
        app.click(cx, ("mic-delete", 1usize));
        assert_eq!(app.mic_window(cx), None);
        assert_eq!(app.fake.take_writes(), [""; 0], "what it was linked to stays as it is");

        app.click(cx, ("mic-edit", 3usize));
        assert!(app.mic_window(cx).is_some());
        assert!(!app.close(cx));
        assert_eq!(app.mic_window(cx), None);
        // And can be opened again.
        app.open(cx);
        app.click(cx, ("mic-edit", 3usize));
        assert!(says(&app, cx, CHOOSE));
    }

    /// What the window shows of the overlay: whether it is on, its size, and whether its place can be reset.
    fn overlay(app: &WithTray, cx: &mut TestAppContext) -> (bool, f32, bool) {
        let size = |cx: &mut App, window: &mut Window| {
            let view = window.root::<Root>().unwrap().unwrap().read(cx).view().clone();
            let view = view.downcast::<MicWindow>().unwrap();
            view.read(cx).size.read(cx).value().end()
        };
        app.in_mic_window(cx, |window, cx| {
            let [on, reset] = ["mic-overlay", "mic-reset"].map(|id| window.find(id));
            (on.checked().unwrap(), size(cx, window), reset.disabled() != Some(true))
        })
    }

    #[gpui_kit::test]
    fn the_overlay_is_set_in_the_window_and_in_the_menu(cx: &mut TestAppContext) {
        let app = open(cx, "overlay", &[&[MIC], &[GAME]]);
        let other = saved(&app)[&2].clone();
        app.click(cx, ("mic-edit", 1usize));
        assert_eq!(overlay(&app, cx), (true, 100., true));
        // From left to right, below each other if there is no room.
        let places = app.in_mic_window(cx, |window, _| {
            ["mic-overlay", "mic-size", "mic-bring", "mic-reset"].map(|id| window.find(id).bounds().origin)
        });
        assert!(
            places.is_sorted_by_key(|place| (place.y.round(), place.x)) || places.is_sorted_by_key(|place| place.x)
        );
        app.in_mic_window(cx, |window, cx| {
            let at = window.find("mic-size").bounds();
            window.drag(at.center(), at.right_center(), cx);
        });
        assert_eq!(overlay(&app, cx), (true, 300., true));
        app.in_mic_window(cx, |window, cx| window.click("mic-overlay", cx));
        assert_eq!(overlay(&app, cx), (false, 300., false));
        let mine = saved(&app)[&1].clone();
        assert_eq!(mine, Mic { overlay: false, size: 300, ..mic(&[MIC]) });
        assert_eq!(app.tray.menus.borrow().mics[&1], mine);
        app.in_mic_window(cx, |window, cx| window.click("mic-bring", cx));
        assert_eq!(app.overlays.brought.take().len(), 1);

        // From the menu, and by dragging.
        app.act(cx, |shell, _, cx| shell.change_mic(1, Change::Size(75), "", cx));
        assert_eq!(overlay(&app, cx), (false, 75., false));
        let placed = Placed { number: 1, size: 82, place: (-5, 7) };
        app.act(cx, |shell, window, cx| shell.placed(placed, window, cx));
        assert_eq!(overlay(&app, cx), (true, 82., true));
        app.in_mic_window(cx, |window, cx| window.click("mic-reset", cx));
        assert_eq!(saved(&app), [(1, Mic { size: 82, ..mic(&[MIC]) }), (2, other)].into());
        app.click(cx, ("mic-edit", 2usize));
        assert_eq!(overlay(&app, cx), (true, 100., true));
        assert!(!says(&app, cx, "Hotkey"), "that is on its own page");

        // With the keyboard.
        app.in_mic_window(cx, |window, cx| press_on(window, "mic-overlay", "space", cx));
        assert_eq!(overlay(&app, cx), (false, 100., false));
        // To "Size".
        app.in_mic_window(cx, |window, cx| window.press("tab", cx));
        app.in_mic_window(cx, |window, cx| window.press("right", cx));
        assert_eq!(saved(&app)[&2].size, 101);
    }

    #[gpui_kit::test]
    fn a_size_that_cannot_be_saved_goes_back(cx: &mut TestAppContext) {
        let app = open(cx, "size-refused", &[&[MIC]]);
        app.click(cx, ("mic-edit", 1usize));
        std::fs::remove_file(&app.path).unwrap();
        std::fs::create_dir(&app.path).unwrap();
        app.in_mic_window(cx, |window, cx| window.click("mic-size", cx));
        assert_eq!(overlay(&app, cx), (true, 100., true));
        let told = app.in_mic_window(cx, |window, _| window.try_find("mic-error").is_some());
        std::fs::remove_dir(&app.path).unwrap();
        assert!(told);
    }

    #[gpui_kit::test]
    fn the_keyboard_is_enough(cx: &mut TestAppContext) {
        let app = open(cx, "keyboard", &[&[]]);
        app.click(cx, ("mic-edit", 1usize));
        app.in_mic_window(cx, |window, cx| press_on(window, field(MIC), "space", cx));
        assert_eq!(saved(&app)[&1].apply_to, [MIC]);
        app.in_mic_window(cx, |window, cx| press_on(window, "mic-mute", "enter", cx));
        assert_eq!(app.fake.number("Strip[0].Mute"), 1.);
        // Otherwise the focus would be nowhere.
        assert_eq!(app.in_mic_window(cx, |window, _| window.find("mic-unmute").focused()), Some(true));
        app.in_mic_window(cx, |window, cx| window.press("enter", cx));
        assert_eq!(app.fake.number("Strip[0].Mute"), 0.);
    }

    /// A short WAV file.
    fn wav() -> Vec<u8> {
        let head = b"RIFF\x28\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x40\x1f\0\0\x01\0\x08\0data\x04\0\0\0";
        [head.as_slice(), &[128; 4]].concat()
    }

    /// Each test has a folder of its own: here the settings of all tests would share one.
    fn open_in_folder(cx: &mut TestAppContext, name: &str) -> (WithTray, Folder) {
        let folder = Folder::new(name);
        let app = WithTray::at(cx, folder.beside("settings.toml"), false, |s| {
            s.tray_notice_shown = true;
            s.mics = [(1, mic(&[MIC])), (2, mic(&[GAME]))].into();
        });
        app.click(cx, mics_page::TITLE);
        app.click(cx, ("mic-edit", 1usize));
        (app, folder)
    }

    fn answer(app: &WithTray, cx: &mut TestAppContext, file: Option<std::path::PathBuf>) {
        cx.simulate_path_prompt_response(|_| file.map(|file| vec![file]));
        for _ in 0..3 {
            app.fake.tick(20);
            advance(cx, 20);
        }
    }

    fn error(app: &WithTray, cx: &mut TestAppContext) -> Option<String> {
        app.in_mic_window(cx, |window, _| Some(window.try_find("mic-error")?.label()?.to_owned()))
    }

    /// What is played for live and for muted.
    fn sounds(app: &WithTray, cx: &mut TestAppContext) -> [String; 2] {
        app.in_mic_window(cx, |window, _| {
            [0usize, 1].map(|i| window.find(("mic-sound", i)).label().unwrap().to_owned())
        })
    }

    #[gpui_kit::test]
    fn the_sounds_are_set_in_the_window_and_in_the_menu(cx: &mut TestAppContext) {
        let app = open(cx, "sounds", &[&[MIC], &[GAME]]);
        app.click(cx, ("mic-edit", 1usize));
        app.connect_outputs(cx, &["Headphones", "Speakers"]);
        let on =
            |cx: &mut TestAppContext| app.in_mic_window(cx, |window, _| window.find("mic-sounds").checked().unwrap());
        let output = |cx: &mut TestAppContext| {
            app.in_mic_window(cx, |window, _| {
                let missing = window.try_find("mic-output-missing").and_then(|text| text.label().map(str::to_owned));
                (window.find("mic-output").label().unwrap().to_owned(), missing)
            })
        };
        assert!(on(cx));
        app.in_mic_window(cx, |window, cx| window.click("mic-sounds", cx));
        assert!(!on(cx) && !app.tray.menus.borrow().mics[&1].sounds && app.tray.menus.borrow().mics[&2].sounds);
        app.act(cx, |shell, _, cx| shell.change_mic(1, Change::Sounds(true), "", cx));
        assert!(on(cx));
        assert_eq!(output(cx), ("Output of the sounds: Windows volume mixer".into(), None));
        // With the keyboard: the second device.
        app.in_mic_window(cx, |window, cx| press_on(window, "mic-output", "enter", cx));
        for key in ["down", "down", "enter"] {
            app.in_mic_window(cx, |window, cx| window.press(key, cx));
        }
        assert_eq!(output(cx), ("Output of the sounds: Speakers".into(), None));
        assert_eq!(app.tray.menus.borrow().mics[&1].output.as_ref().unwrap().id, "id of Speakers");
        app.connect_outputs(cx, &["Headphones"]);
        let missing = "Speakers is not connected, so nothing is played.";
        assert_eq!(output(cx), ("Output of the sounds: Speakers (not connected)".into(), Some(missing.into())));
        app.connect_outputs(cx, &["Headphones", "Speakers"]);
        assert_eq!(output(cx).1, None);
        app.act(cx, |shell, _, cx| shell.change_mic(1, Change::Output(None), "", cx));
        assert_eq!(output(cx).0, "Output of the sounds: Windows volume mixer");
        // "Test" mutes nothing.
        app.heard();
        for i in [1usize, 0] {
            app.in_mic_window(cx, |window, cx| window.click(("mic-sound-test", i), cx));
        }
        assert_eq!(app.heard(), [(vec![1], true), (vec![1], false)]);
        assert_eq!(app.fake.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn own_sounds_are_chosen_in_the_window(cx: &mut TestAppContext) {
        let (app, folder) = open_in_folder(cx, "window-sounds");
        let from = folder.beside("beep.wav");
        std::fs::write(&from, wav()).unwrap();
        let choose = |cx: &mut TestAppContext, i: usize| {
            app.in_mic_window(cx, |window, cx| window.click(("mic-sound-choose", i), cx));
        };
        assert_eq!(sounds(&app, cx), ["Unmute sound: Built-in", "Mute sound: Built-in"]);
        // The dialog is closed without a choice.
        choose(cx, 1);
        answer(&app, cx, None);
        assert_eq!((app.mic(cx, 1), error(&app, cx)), (mic(&[MIC]), None));
        choose(cx, 1);
        answer(&app, cx, Some(from.clone()));
        let muted = Mic { muted_sound: Some("sound-1.wav".into()), ..mic(&[MIC]) };
        assert_eq!((app.mic(cx, 1), app.mic(cx, 2)), (muted.clone(), mic(&[GAME])));
        assert_eq!(sounds(&app, cx), ["Unmute sound: Built-in", "Mute sound: Own file"]);
        std::fs::remove_file(&from).unwrap();
        app.in_mic_window(cx, |window, cx| window.click(("mic-sound-test", 1usize), cx));
        assert_eq!(app.sounds.0.take()[0].file.as_deref(), Some("sound-1.wav"));
        // One that cannot be used.
        std::fs::write(&from, "no sound").unwrap();
        choose(cx, 1);
        answer(&app, cx, Some(from.clone()));
        assert_eq!(error(&app, cx).as_deref(), Some("It cannot be used: it is not a WAV file"));
        assert_eq!(app.mic(cx, 1), muted);
        // Another mic tray is in the window when the user answers.
        std::fs::write(&from, wav()).unwrap();
        choose(cx, 0);
        assert_eq!(error(&app, cx), None);
        app.click(cx, ("mic-edit", 2usize));
        answer(&app, cx, Some(from.clone()));
        assert_eq!(app.mic(cx, 1).live_sound.as_deref(), Some("sound-2.wav"));
        assert_eq!(app.mic(cx, 2), mic(&[GAME]));
        app.click(cx, ("mic-edit", 1usize));
        assert!(!app.in_mic_window(cx, |window, _| window.try_find(("mic-gone", 1usize)).is_some()));
        std::fs::remove_file(folder.mic_trays().join("sound-1.wav")).unwrap();
        app.click(cx, ("mic-edit", 2usize));
        app.click(cx, ("mic-edit", 1usize));
        assert!(app.in_mic_window(cx, |window, _| window.try_find(("mic-gone", 1usize)).is_some()));
        app.in_mic_window(cx, |window, cx| window.click(("mic-sound-built-in", 1usize), cx));
        assert_eq!(sounds(&app, cx), ["Unmute sound: Own file", "Mute sound: Built-in"]);
        assert!(!app.in_mic_window(cx, |window, _| window.try_find(("mic-gone", 1usize)).is_some()));

        // Deleted while the dialog is open, and the window gone with it.
        choose(cx, 1);
        app.click(cx, ("mic-delete", 1usize));
        answer(&app, cx, Some(from.clone()));
        assert_eq!(app.act(cx, |shell, _, cx| shell.settings.read(cx).mics.clone()), [(2, mic(&[GAME]))].into());
        // Without a window the problem is a notification.
        app.act(cx, |shell, _, cx| shell.choose_sound(2, true, cx));
        std::fs::write(&from, "no sound").unwrap();
        app.tray.take();
        answer(&app, cx, Some(from));
        assert_eq!(app.tray.take(), ["It cannot be used: it is not a WAV file"]);
    }

    /// What is chosen for live and for muted: the names of the buttons.
    fn looks(app: &WithTray, cx: &mut TestAppContext) -> [Vec<String>; 2] {
        app.in_mic_window(cx, |window, _| {
            [0usize, 1].map(|i| {
                let colours = (0..6).map(|n| ("mic-colour", 6 * i + n));
                let all = colours.chain([("mic-own-colour", i), ("mic-picture", i)]).map(|id| window.find(id));
                let chosen = all.filter(|button| button.checked() == Some(true));
                chosen.map(|button| button.label().unwrap().to_owned()).collect()
            })
        })
    }

    #[gpui_kit::test]
    fn the_looks_are_set_in_the_window(cx: &mut TestAppContext) {
        let (app, folder) = open_in_folder(cx, "window-looks");
        app.act(cx, |shell, _, _| shell.use_colours(|present| (present != [1, 2, 3]).then_some([1, 2, 3])));
        assert_eq!(looks(&app, cx), [["Live icon: Green"], ["Muted icon: Yellow"]]);
        // Red for muted, with the keyboard.
        app.in_mic_window(cx, |window, cx| press_on(window, ("mic-colour", 11usize), "enter", cx));
        assert_eq!(looks(&app, cx), [["Live icon: Green"], ["Muted icon: Red"]]);
        app.in_mic_window(cx, |window, cx| window.click(("mic-colour", 2usize), cx));
        assert_eq!(app.mic(cx, 1), Mic { live: Look::White, muted: Look::Red, ..mic(&[MIC]) });
        // The dialog begins with the present colour. The second time the user closes it.
        for _ in 0..2 {
            app.in_mic_window(cx, |window, cx| window.click(("mic-own-colour", 0usize), cx));
            advance(cx, 20);
            assert_eq!(app.mic(cx, 1).live, Look::Own([1, 2, 3]));
        }
        assert_eq!(looks(&app, cx), [["Live icon: Own colour…"], ["Muted icon: Red"]]);

        let from = folder.beside("photo.png");
        let choose = |cx: &mut TestAppContext, i: usize| {
            app.in_mic_window(cx, |window, cx| window.click(("mic-picture", i), cx));
        };
        choose(cx, 1);
        answer(&app, cx, None);
        assert_eq!((app.mic(cx, 1).muted, error(&app, cx)), (Look::Red, None));
        std::fs::write(&from, "no picture").unwrap();
        choose(cx, 1);
        answer(&app, cx, Some(from.clone()));
        assert_eq!(error(&app, cx).as_deref(), Some("It cannot be used: it is not a PNG, ICO, JPEG or BMP file"));
        assert_eq!(app.mic(cx, 1).muted, Look::Red);
        image::RgbaImage::new(9, 9).save(&from).unwrap();
        choose(cx, 1);
        answer(&app, cx, Some(from.clone()));
        assert_eq!((app.mic(cx, 1).muted, error(&app, cx)), (Look::Picture("picture-1.png".into()), None));
        assert_eq!(looks(&app, cx), [["Live icon: Own colour…"], ["Muted icon: Picture…"]]);
        assert_eq!(app.mic(cx, 2), mic(&[GAME]), "only this one");

        // The user takes the copy away.
        let gone = |cx: &mut TestAppContext| {
            app.click(cx, ("mic-edit", 2usize));
            app.click(cx, ("mic-edit", 1usize));
            app.in_mic_window(cx, |window, _| [2usize, 3].map(|i| window.try_find(("mic-gone", i)).is_some()))
        };
        assert_eq!(gone(cx), [false, false]);
        std::fs::remove_file(folder.mic_trays().join("picture-1.png")).unwrap();
        assert_eq!(gone(cx), [false, true]);
    }

    /// The window of a mic tray with own sounds and pictures for both states. Each file there has this content, if any.
    fn open_with_files(cx: &mut TestAppContext, name: &str, content: Option<&str>) -> (WithTray, Folder) {
        let folder = Folder::new(name);
        let file = |file: &str| {
            if let Some(content) = content {
                std::fs::create_dir_all(folder.mic_trays()).unwrap();
                std::fs::write(folder.mic_trays().join(file), content).unwrap();
            }
            file.to_owned()
        };
        let mic = Mic {
            live_sound: Some(file("sound-1.wav")),
            muted_sound: Some(file("sound-2.wav")),
            live: Look::Picture(file("picture-1.png")),
            muted: Look::Picture(file("picture-2.png")),
            ..mic(&[MIC])
        };
        let app = WithTray::at(cx, folder.beside("settings.toml"), false, |s| {
            s.tray_notice_shown = true;
            s.mics = [(1, mic)].into();
        });
        app.edit_mic(cx, 1);
        (app, folder)
    }

    #[gpui_kit::test]
    fn a_file_that_cannot_be_used_later_is_told(cx: &mut TestAppContext) {
        // They are there, but the built-in sounds and the first colours are used instead.
        let (app, _folder) = open_with_files(cx, "window-damaged", Some("damaged"));
        let told =
            app.in_mic_window(cx, |window, _| [0usize, 1, 2, 3].map(|i| window.try_find(("mic-gone", i)).is_some()));
        assert_eq!(told, [true; 4], "the sounds for live and muted, the pictures for live and muted");
    }

    #[gpui_kit::test]
    fn only_what_is_chosen_now_is_told(cx: &mut TestAppContext) {
        let (app, _folder) = open_with_files(cx, "window-last", Some("damaged"));
        let told = |cx: &mut TestAppContext| {
            app.in_mic_window(cx, |window, _| {
                [0usize, 1, 2, 3].map(|i| Some(window.try_find(("mic-gone", i))?.label()?.to_owned()))
            })
        };
        let unusable = Some(UNUSABLE.to_owned());
        let (missing, damaged) = (Look::Picture("gone.png".into()), Look::Picture("picture-1.png".into()));
        // The first file is still looked at when the second is chosen.
        for (looks, expected) in [
            ([&missing, &damaged], unusable.clone()),
            ([&damaged, &missing], Some(MISSING.to_owned())),
            ([&damaged, &Mic::default().live], None),
        ] {
            for look in looks {
                let change = Change::Look(false, look.clone());
                app.shell.update(cx, |shell, cx| shell.change_mic(1, change, "", cx)).unwrap();
            }
            advance(cx, 20);
            assert_eq!(told(cx), [unusable.clone(), unusable.clone(), expected, unusable.clone()], "{looks:?}");
        }
        app.click(cx, "add-mic");
        assert_eq!(told(cx), [None, None, None, None], "another mic tray");
    }

    #[gpui_kit::test]
    fn a_screen_reader_says_that_a_file_is_missing(cx: &mut TestAppContext) {
        let (app, _folder) = open_with_files(cx, "window-read-out", None);
        let said = app.in_mic_window(cx, |window, _| {
            [0usize, 1, 2, 3].map(|i| window.find(("mic-gone", i)).label().map(str::to_owned))
        });
        assert_eq!(said, [(); 4].map(|()| Some("The file is missing, so the built-in one is used.".to_owned())));
    }

    #[gpui_kit::test]
    fn a_mic_tray_is_switched_off_and_on_in_its_window(cx: &mut TestAppContext) {
        let app = open(cx, "window-off", &[&[MIC]]);
        app.click(cx, ("mic-edit", 1usize));
        let seen = |cx: &mut TestAppContext| {
            app.in_mic_window(cx, |window, _| {
                (window.find("mic-on").checked().unwrap(), !window.find("mic-bring").disabled().unwrap_or(false))
            })
        };
        assert_eq!(seen(cx), (true, true));
        app.act(cx, |shell, _, cx| shell.change_mic(1, Change::Off, "", cx));
        assert_eq!(seen(cx), (false, false));
        app.in_mic_window(cx, |window, cx| window.click("mic-on", cx));
        assert_eq!((seen(cx), app.mic(cx, 1)), ((true, true), mic(&[MIC])));
    }
}
