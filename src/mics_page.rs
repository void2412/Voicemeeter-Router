//! The Mic Tray page: a line for each mic tray, with its state. They are changed in a window of their own, mic_window.rs.
//! Texts: contracts/external-interfaces.md of spec 007.

use crate::fx_page::{status, words};
use crate::hotkeys_page::names;
use crate::mic_art::{self, Chosen, Pictures, Rgb};
use crate::mics::{Mic, State};
use crate::mixer::Mixer;
use crate::settings::Settings;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Image, ImageFormat, Role, ScrollHandle, Window, div,
    img, px,
};
use std::sync::Arc;

pub const TITLE: &str = "Mic Tray";
const ABOUT: &str = "Each has an icon beside the clock. A click on it mutes or unmutes. New icons may be behind the arrow there; drag them out to see them always.";
const NOT_YET: &str = "There are no mic trays yet.";
pub const CHOOSE: &str = "Choose what it applies to";

/// The user wants to change the mic tray with this number.
pub struct Edit(pub u16);

pub struct MicsPage {
    mixer: Entity<Mixer>,
    settings: Entity<Settings>,
    pictures: Entity<Pictures>,
    add_focus: FocusHandle,
    /// Why the last change failed.
    error: Option<String>,
    scroll: ScrollHandle,
}

impl EventEmitter<Edit> for MicsPage {}

/// The symbol or the picture, as it is in the tray.
pub fn mark(mic: &Mic, state: State, pictures: &Pictures, window: &Window, cx: &App) -> AnyElement {
    symbol(state, mic_art::colour_of(mic, state), pictures.of(mic, state).as_ref(), window, cx)
}

pub fn symbol(state: State, colour: Rgb, picture: Option<&Chosen>, window: &Window, cx: &App) -> AnyElement {
    let size = px(24.);
    let side = f32::from(size) * window.scale_factor();
    match mic_art::mark(state, colour, picture, side.round() as u32).encode_png() {
        Ok(png) => {
            let picture = Arc::new(Image::from_bytes(ImageFormat::Png, png));
            img(picture).flex_none().size(size).into_any_element()
        }
        Err(e) => div().text_color(cx.theme().danger).child(e.to_string()).into_any_element(),
    }
}

impl MicsPage {
    pub fn new(
        mixer: Entity<Mixer>,
        settings: Entity<Settings>,
        pictures: Entity<Pictures>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&pictures, |_, _, cx| cx.notify()).detach();
        cx.observe(&mixer, |_, _, cx| cx.notify()).detach();
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        let add_focus = cx.focus_handle().tab_stop(true);
        Self { mixer, settings, pictures, add_focus, error: None, scroll: ScrollHandle::new() }
    }

    fn change(&mut self, change: impl FnOnce(&mut Settings), cx: &mut Context<Self>) {
        let (saved, before, now) = self.settings.update(cx, |settings, cx| {
            cx.notify();
            let before = settings.mics.len();
            (settings.change(change), before, settings.mics.len())
        });
        match &saved {
            Ok(()) if before != now => log::info!("mic trays: {before} → {now}"),
            Ok(()) => (),
            Err(e) => log::error!("the mic trays cannot be saved: {e}"),
        }
        self.error = saved.err();
        cx.notify();
    }

    fn add(&mut self, cx: &mut Context<Self>) {
        let mut number = None;
        self.change(|settings| number = settings.add_mic(), cx);
        if self.error.is_some() {
            return;
        }
        match number {
            Some(number) => {
                self.scroll.scroll_to_bottom();
                cx.emit(Edit(number));
            }
            None => self.error = Some("there is no number left for it until the application is started again".into()),
        }
    }

    fn delete(&mut self, number: u16, window: &mut Window, cx: &mut Context<Self>) {
        self.change(|settings| _ = settings.mics.remove(&number), cx);
        if self.error.is_none() {
            self.add_focus.focus(window, cx);
        }
    }

    fn head(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let add = Button::new("add-mic")
            .primary()
            .label("Add mic tray")
            .track_focus(&self.add_focus)
            .on_click(cx.listener(|this, _, _, cx| this.add(cx)));
        let error = self.error.as_ref().map(|reason| format!("It cannot be saved: {reason}"));
        div()
            .v_flex()
            .flex_none()
            .p_4()
            .pb_2()
            .gap_4()
            .child(
                div()
                    .v_flex()
                    .gap_1()
                    .child(div().text_lg().font_semibold().child(TITLE))
                    .child(words(ABOUT).text_sm()),
            )
            .child(div().h_flex().child(add))
            .children(error.map(|error| status("mics-error", error, cx.theme().danger)))
    }

    fn line(&self, number: u16, mic: &Mic, window: &Window, cx: &Context<Self>) -> AnyElement {
        let mixer = self.mixer.read(cx);
        // Otherwise it has no icon in the tray either.
        let state = mic.is_used().then(|| mic.state(mixer));
        let linked = !mic.apply_to.is_empty();
        let names = if linked { names(&mic.apply_to, mixer) } else { CHOOSE.into() };
        let word = if mic.off { Some("Off") } else { state.map(State::word) };
        let label = format!("Mic tray {number}: {names}{}", word.map(|word| format!(", {word}")).unwrap_or_default());
        let button = |id, text: &'static str| {
            Button::new((id, number as usize))
                .outline()
                .label(text)
                .accessibility_label(format!("{text} mic tray {number}: {names}"))
        };
        let edit = button("mic-edit", "Edit").on_click(cx.listener(move |_, _, _, cx| cx.emit(Edit(number))));
        let delete = button("mic-delete", "Delete")
            .on_click(cx.listener(move |this, _, window, cx| this.delete(number, window, cx)));
        let on = Switch::new(("mic-on", number as usize)).checked(!mic.off);
        let on = on.accessibility_label(format!("Use mic tray {number}: {names}")).on_click(cx.listener(
            move |this, on: &bool, _, cx| {
                this.change(|settings| _ = settings.mics.get_mut(&number).map(|mic| mic.off = !*on), cx);
            },
        ));
        let icon = state.map(|state| mark(mic, state, self.pictures.read(cx), window, cx));
        div()
            .id(("mic", number as usize))
            .role(Role::ListItem)
            .aria_label(label)
            .test_support()
            .h_flex()
            .flex_none()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().secondary)
            .px_4()
            .py_3()
            .gap_3()
            .child(div().flex_none().size(px(24.)).children(icon))
            .child(div().flex_1().min_w_0().truncate().child(names))
            .child(div().flex_none().w(px(80.)).children(word))
            .child(div().flex_none().child(on))
            .child(div().flex_none().child(edit))
            .child(div().flex_none().child(delete))
            .into_any_element()
    }
}

impl Render for MicsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mics = &self.settings.read(cx).mics;
        let lines: Vec<_> = mics.iter().map(|(number, mic)| self.line(*number, mic, window, cx)).collect();
        let empty = lines.is_empty().then(|| status("mics-empty", NOT_YET.into(), cx.theme().muted_foreground));
        let list = div()
            .id("mics-list")
            .role(Role::List)
            .aria_label("Mic trays")
            .v_flex()
            .flex_1()
            .min_h_0()
            .px_4()
            .pb_4()
            .gap_3()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .children(lines)
            .children(empty);
        div().id("mics-page").test_support().v_flex().size_full().child(self.head(cx)).child(list)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::app::tests::{WithTray, advance, press_on, take_log};
    use crate::hotkeys::Target;
    use crate::mixer::Line;
    use crate::tray::Event;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{ElementId, TestAppContext};
    use std::collections::BTreeMap;

    const MIC: Target = Target::Line(Line::Strip(0));
    const IN_B2: Target = Target::Cell(0, 6);

    pub fn mic(apply_to: &[Target]) -> Mic {
        Mic { apply_to: apply_to.into(), ..Default::default() }
    }

    /// The page with these mic trays, from number 1 on.
    fn open(cx: &mut TestAppContext, name: &str, mics: &[&[Target]]) -> WithTray {
        let app = WithTray::new(cx, &format!("mics-{name}"), false, |s| {
            s.tray_notice_shown = true;
            s.mics = (1..).zip(mics.iter().map(|apply_to| mic(apply_to))).collect();
        });
        app.fake.put_text("Strip[0].Label", "Mic");
        app.fake.put_text("Bus[6].Label", "Stream");
        app.click(cx, TITLE);
        app
    }

    fn label(app: &WithTray, cx: &mut TestAppContext, id: impl Into<ElementId>) -> String {
        app.act(cx, |_, window, _| window.find(id).label().unwrap_or_default().to_owned())
    }

    fn saved(app: &WithTray) -> BTreeMap<u16, Mic> {
        Settings::load(&app.path).unwrap().mics
    }

    #[gpui_kit::test]
    fn a_mic_tray_is_added_and_deleted(cx: &mut TestAppContext) {
        for keyboard in [false, true] {
            let app = open(cx, "new", &[]);
            let press = |cx: &mut TestAppContext, id: ElementId| {
                if !keyboard {
                    return app.click(cx, id);
                }
                cx.update_window(app.window, |_, window, cx| press_on(window, id, "enter", cx)).unwrap();
                advance(cx, 100);
            };
            assert_eq!(label(&app, cx, "mics-empty"), NOT_YET);
            press(cx, "add-mic".into());
            assert!(!app.finds(cx, "mics-empty"));
            assert_eq!(saved(&app), [(1, Mic::default())].into());
            assert_eq!(label(&app, cx, ("mic", 1usize)), "Mic tray 1: Choose what it applies to");
            assert_eq!(label(&app, cx, ("mic-edit", 1usize)), "Edit mic tray 1: Choose what it applies to");
            assert_eq!(label(&app, cx, ("mic-delete", 1usize)), "Delete mic tray 1: Choose what it applies to");
            press(cx, "add-mic".into());
            press(cx, ("mic-delete", 1usize).into());
            assert_eq!(saved(&app), [(2, Mic::default())].into());
            assert!(!app.finds(cx, ("mic", 1usize)));
            // Otherwise the focus would be nowhere.
            assert!(app.act(cx, |_, window, _| window.find("add-mic").focused() == Some(true)));
        }
    }

    #[gpui_kit::test]
    fn the_switch_is_not_logged_as_added_or_deleted(cx: &mut TestAppContext) {
        let app = open(cx, "switch-log", &[&[MIC]]);
        let counts = |app: &WithTray, cx: &mut TestAppContext, id: ElementId| {
            take_log();
            app.click(cx, id);
            take_log().into_iter().filter(|line| line.starts_with("mic trays: ")).collect::<Vec<_>>()
        };
        assert_eq!(counts(&app, cx, "add-mic".into()), ["mic trays: 1 → 2"]);
        for off in [true, false] {
            assert_eq!(counts(&app, cx, ("mic-on", 1usize).into()), [""; 0], "off: {off}");
            assert_eq!(saved(&app)[&1].off, off);
        }
        assert_eq!(counts(&app, cx, ("mic-delete", 2usize).into()), ["mic trays: 2 → 1"]);
    }

    #[gpui_kit::test]
    fn a_line_follows_voicemeeter(cx: &mut TestAppContext) {
        let app = open(cx, "follows", &[&[MIC, IN_B2], &[]]);
        let line = |state| format!("Mic tray 1: Mic (Hardware In 1), Mic in Stream (B2), {state}");
        app.fake.put("Strip[0].Mute", 1.);
        app.fake.put("Strip[0].B2", 0.);
        advance(cx, 40);
        assert_eq!(label(&app, cx, ("mic", 1usize)), line("Muted"));
        app.fake.put("Strip[0].B2", 1.);
        advance(cx, 40);
        assert_eq!(label(&app, cx, ("mic", 1usize)), line("Live"));
        app.fake.state().online = false;
        advance(cx, 100);
        assert_eq!(label(&app, cx, ("mic", 1usize)), line("Unknown"));
        assert_eq!(label(&app, cx, ("mic", 2usize)), "Mic tray 2: Choose what it applies to");
    }

    #[gpui_kit::test]
    fn a_change_that_cannot_be_saved_is_told(cx: &mut TestAppContext) {
        let app = open(cx, "refused", &[&[MIC]]);
        // A folder where the file belongs.
        std::fs::remove_file(&app.path).unwrap();
        std::fs::create_dir(&app.path).unwrap();
        let kept = |cx: &mut TestAppContext| {
            app.shell.read_with(cx, |shell, cx| shell.settings.read(cx).mics.clone()).unwrap()
        };
        for id in [("mic-delete", 1usize).into(), ElementId::from("add-mic")] {
            app.click(cx, id);
            assert!(label(&app, cx, "mics-error").starts_with("It cannot be saved: "));
            assert_eq!(kept(cx), [(1, mic(&[MIC]))].into());
        }
        std::fs::remove_dir(&app.path).unwrap();
        app.click(cx, "add-mic");
        assert!(!app.finds(cx, "mics-error"));
        assert_eq!(kept(cx).len(), 2);
    }

    #[gpui_kit::test]
    fn the_menu_of_an_icon_opens_the_page(cx: &mut TestAppContext) {
        let app = open(cx, "menu", &[&[MIC]]);
        app.click(cx, "Mixer");
        assert!(!app.finds(cx, "mics-page"));
        assert!(!app.close(cx));
        app.act(cx, |shell, window, cx| shell.tray_event(Event::MicPage, window, cx));
        assert!(app.finds(cx, "mics-page"));
        // The Sound Fx page asks first.
        app.leave_unsaved(cx);
        app.act(cx, |shell, window, cx| shell.tray_event(Event::MicPage, window, cx));
        advance(cx, 300);
        assert!(!app.finds(cx, "mics-page"));
    }

    #[gpui_kit::test]
    fn many_mic_trays_can_be_scrolled(cx: &mut TestAppContext) {
        let app = open(cx, "many", &[&[MIC] as &[_]; 40]);
        app.click(cx, "add-mic");
        let bottoms = app.act(cx, |_, window, _| {
            [("mic", 41usize).into(), ElementId::from("mics-page")].map(|id| window.find(id).bounds().bottom())
        });
        assert!(bottoms[0] <= bottoms[1], "the new one cannot be seen: {bottoms:?}");
    }
}
