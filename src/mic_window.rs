//! The window of one mic tray: what it is linked to, and its state. Texts: contracts/external-interfaces.md of spec 007.

use crate::app::Shell;
use crate::fx_page::{note, status, words};
use crate::hotkeys::Target;
use crate::hotkeys_page::{grid, names, toggle};
use crate::mic_art;
use crate::mics::{Change, Mic, State};
use crate::mics_page::{CHOOSE, TITLE, symbol};
use crate::mixer::Mixer;
use crate::properties;
use crate::settings::Settings;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, StyledExt as _, TitleBar};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, FocusHandle, KeyDownEvent, Role, WeakEntity, Window, WindowBounds, WindowOptions, div, px,
    size,
};

/// Below the grid, if a cell is chosen.
const CELL_NOTE: &str = "A cell can be live although its strip is muted.";

pub struct MicWindow {
    number: u16,
    shell: WeakEntity<Shell>,
    mixer: Entity<Mixer>,
    settings: Entity<Settings>,
    /// Why the last change failed.
    error: Option<String>,
    focus: FocusHandle,
    /// Of "Mute" and "Unmute": only one of them is there.
    mute_focus: FocusHandle,
}

/// Wide enough for the whole grid, if the screen is.
pub fn window_options(cx: &App) -> WindowOptions {
    let mut wanted = size(px(960.), px(640.));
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
        (mixer, settings): (Entity<Mixer>, Entity<Settings>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&mixer, |_, _, cx| cx.notify()).detach();
        cx.observe_in(&settings, window, |this, _, window, cx| this.follow_settings(window, cx)).detach();
        // So that Tab and Escape work without a click.
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let mute_focus = cx.focus_handle().tab_stop(true);
        Self { number, shell, mixer, settings, error: None, focus, mute_focus }
    }

    /// Shows the mic tray with this number from now on.
    pub fn show(&mut self, number: u16, window: &mut Window, cx: &mut Context<Self>) {
        if self.number != number {
            (self.number, self.error) = (number, None);
        }
        self.follow_settings(window, cx);
    }

    /// Goes with its mic tray.
    fn follow_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.settings.read(cx).mics.contains_key(&self.number) {
            window.remove_window();
        }
        cx.notify();
    }

    fn change(&mut self, change: impl FnOnce(&mut Mic), cx: &mut Context<Self>) {
        let number = self.number;
        let saved = self.settings.update(cx, |settings, cx| {
            cx.notify();
            settings.change(|settings| _ = settings.mics.get_mut(&number).map(change))
        });
        if let Err(e) = &saved {
            log::error!("mic tray {number} cannot be saved: {e}");
        }
        self.error = saved.err();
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
        div()
            .h_flex()
            .gap_3()
            .child(symbol(state, mic_art::colour_of(mic, state), window, cx))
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
}

impl Render for MicWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let close = |event: &KeyDownEvent, window: &mut Window, _: &mut App| {
            if event.keystroke.key == "escape" {
                window.remove_window();
            }
        };
        // It is gone just before the window closes.
        let parts = self
            .settings
            .read(cx)
            .mics
            .get(&self.number)
            .map(|mic| div().v_flex().gap_6().child(self.heading(mic, window, cx)).child(self.links(mic, cx)));
        let error = self.error.as_ref().map(|reason| format!("It cannot be saved: {reason}"));
        div()
            .v_flex()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(close)
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(TitleBar::new().child(TITLE))
            .children(error.map(|error| div().px_4().pt_4().child(status("mic-error", error, cx.theme().danger))))
            .child(div().id("content").v_flex().flex_1().min_h_0().overflow_y_scroll().p_4().children(parts))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::app::tests::{WithTray, advance, press_on};
    use crate::hotkeys::Target;
    use crate::hotkeys_page::index;
    use crate::mics::Mic;
    use crate::mics_page::{self, CHOOSE, Edit, tests::mic};
    use crate::mixer::Line;
    use crate::settings::Settings;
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
}
