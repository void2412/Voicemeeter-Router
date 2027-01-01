//! The Hotkeys page: a line for each hotkey, changed in place and kept at once. What a hotkey does is in hotkeys.rs.
//! Texts: contracts/external-interfaces.md of spec 006.

use crate::fx_page::{note, place, status, words};
use crate::hotkeys::{Action, Hotkey, Target, notes};
use crate::keys::Key;
use crate::mixer::{Line, Mixer};
use crate::settings::Settings;
use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, KeyDownEvent, MouseButton, MouseDownEvent, Pixels,
    Role, ScrollHandle, Window, div, px,
};

const NOT_YET: &str = "There are no hotkeys yet.";
const CHOOSING: &str = "Press keys… (Esc: cancel)";
const MUTED: &str = "Muted from now on, except while you hold the keys.";
const HEADING: Pixels = px(150.);
const CELL: Pixels = px(86.);

/// The user begins or stops choosing keys.
pub struct Choosing(pub bool);

pub struct HotkeysPage {
    mixer: Entity<Mixer>,
    settings: Entity<Settings>,
    /// The hotkey whose grid of targets is open.
    open: Option<usize>,
    /// The hotkey whose keys were chosen last. Its field has the focus of `field`.
    chosen: Option<usize>,
    choosing: bool,
    field: FocusHandle,
    add_focus: FocusHandle,
    /// Why the last change failed.
    error: Option<String>,
    scroll: ScrollHandle,
}

impl EventEmitter<Choosing> for HotkeysPage {}

/// "Mic (Hardware In 1)", or "Mic in Stream (B2)" for a cell. With the place of the strip if its name is there twice.
fn name(target: Target, mixer: &Mixer) -> String {
    match target {
        Target::Line(line) => place(line, mixer),
        Target::Cell(strip, bus) => {
            let strip = Line::Strip(strip);
            let title = mixer.title(strip);
            let title = if mixer.others_named(strip, &title).is_empty() { title } else { place(strip, mixer) };
            format!("{title} in {}", place(Line::Bus(bus), mixer))
        }
    }
}

/// Its place in `Target::all`.
fn index(target: Target) -> usize {
    match target {
        Target::Line(line) => line.index(),
        Target::Cell(strip, bus) => 16 + 8 * strip + bus,
    }
}

impl HotkeysPage {
    pub fn new(mixer: Entity<Mixer>, settings: Entity<Settings>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&mixer, |_, _, cx| cx.notify()).detach();
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        let field = cx.focus_handle().tab_stop(true);
        cx.on_focus_out(&field, window, |this, _, _, cx| this.stop(cx)).detach();
        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                this.stop(cx);
            }
        })
        .detach();
        Self {
            mixer,
            settings,
            open: None,
            chosen: None,
            choosing: false,
            field,
            add_focus: cx.focus_handle().tab_stop(true),
            error: None,
            scroll: ScrollHandle::new(),
        }
    }

    /// Ends choosing keys without a change.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.choosing) {
            cx.emit(Choosing(false));
            cx.notify();
        }
    }

    fn start(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.stop(cx);
        self.chosen = Some(i);
        self.choosing = true;
        self.field.focus(window, cx);
        cx.emit(Choosing(true));
        cx.notify();
    }

    /// The keys that the user has pressed together.
    pub fn choose(&mut self, keys: Vec<Key>, cx: &mut Context<Self>) {
        // They may come after a click elsewhere.
        if let Some(i) = self.chosen.filter(|_| self.choosing) {
            self.stop(cx);
            self.change(|hotkeys| hotkeys[i].keys = keys, cx);
        }
    }

    fn change(&mut self, change: impl FnOnce(&mut Vec<Hotkey>), cx: &mut Context<Self>) {
        let (saved, before, now) = self.settings.update(cx, |settings, cx| {
            cx.notify();
            let before = settings.hotkeys.len();
            let saved = settings.change(|settings| change(&mut settings.hotkeys));
            (saved, before, settings.hotkeys.len())
        });
        match &saved {
            Ok(()) if before != now => log::info!("hotkeys: {before} → {now}"),
            Ok(()) => (),
            Err(e) => log::error!("the hotkeys cannot be saved: {e}"),
        }
        self.error = saved.err();
        cx.notify();
    }

    fn add(&mut self, cx: &mut Context<Self>) {
        let new = Hotkey { action: Action::ToggleMute, keys: Vec::new(), apply_to: Vec::new() };
        self.change(|hotkeys| hotkeys.push(new), cx);
        self.scroll.scroll_to_bottom();
    }

    fn delete(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.stop(cx);
        self.change(|hotkeys| _ = hotkeys.remove(i), cx);
        if self.error.is_none() {
            self.chosen = None;
            self.open = self.open.filter(|open| *open != i).map(|open| open - (open > i) as usize);
            self.add_focus.focus(window, cx);
        }
    }

    fn set_action(&mut self, i: usize, action: Action, cx: &mut Context<Self>) {
        let change = |hotkeys: &mut Vec<Hotkey>| {
            hotkeys[i].action = action;
            if action.page().is_some() {
                hotkeys[i].apply_to.clear();
            }
        };
        self.change(change, cx);
    }

    fn toggle(&mut self, i: usize, target: Target, cx: &mut Context<Self>) {
        let change = |hotkeys: &mut Vec<Hotkey>| {
            let targets = &mut hotkeys[i].apply_to;
            match targets.iter().position(|other| *other == target) {
                Some(at) => _ = targets.remove(at),
                None => targets.push(target),
            }
        };
        self.change(change, cx);
    }

    fn head(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let add = Button::new("add-hotkey")
            .primary()
            .label("Add hotkey")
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
                    .child(div().text_lg().font_semibold().child("Hotkeys"))
                    .child(words("Hotkeys act in every program, also while this window is hidden.").text_sm())
                    .child(note("Hotkeys do not act while a program that runs as administrator is in front.", cx)),
            )
            .child(div().h_flex().child(add))
            .children(error.map(|error| status("hotkeys-error", error, cx.theme().danger)))
    }

    /// One hotkey, with everything that can be changed.
    fn line(&self, i: usize, hotkeys: &[Hotkey], cx: &Context<Self>) -> AnyElement {
        let (hotkey, number, mixer) = (&hotkeys[i], i + 1, self.mixer.read(cx));
        let mutes = hotkey.action.page().is_none();

        let (page, current) = (cx.entity(), hotkey.action);
        let action = Button::new(("hotkey-action", i))
            .outline()
            .label(current.title())
            .dropdown_caret(true)
            .accessibility_label(format!("Hotkey {number}, action: {}", current.title()))
            .dropdown_menu(move |menu, _, _| {
                Action::ALL.into_iter().fold(menu, |menu, action| {
                    let page = page.clone();
                    let choose = move |_: &_, _: &mut Window, cx: &mut App| {
                        page.update(cx, |page, cx| page.set_action(i, action, cx));
                    };
                    menu.item(PopupMenuItem::new(action.title()).checked(action == current).on_click(choose))
                })
            });

        let targets = hotkey.apply_to.iter().map(|target| name(*target, mixer)).collect::<Vec<_>>().join(", ");
        let is_open = self.open == Some(i) && mutes;
        let targets = if targets.is_empty() { "Choose what it applies to".to_owned() } else { targets };
        let targets = mutes.then(|| {
            Button::new(("hotkey-targets", i))
                .outline()
                .w_full()
                .justify_start()
                .accessibility_label(format!("Hotkey {number}, applies to: {targets}"))
                .toggled(is_open)
                .icon(if is_open { IconName::ChevronDown } else { IconName::ChevronRight })
                .child(div().flex_1().min_w_0().truncate().child(targets))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open = if this.open == Some(i) { None } else { Some(i) };
                    cx.notify();
                }))
        });
        let delete = Button::new(("hotkey-delete", i))
            .outline()
            .label("Delete")
            .accessibility_label(format!("Delete hotkey {number}"))
            .on_click(cx.listener(move |this, _, window, cx| this.delete(i, window, cx)));

        let talks = hotkey.action == Action::PushToTalk && hotkey.is_complete();
        let notes = notes(hotkeys, i).into_iter().chain(talks.then_some(MUTED)).collect::<Vec<_>>().join(" ");
        let notes = (!notes.is_empty()).then(|| {
            div()
                .id(("hotkey-notes", i))
                .role(Role::Status)
                .aria_label(notes.clone())
                .test_support()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(notes)
        });
        let row = div()
            .h_flex()
            .gap_2()
            .child(div().flex_none().w(px(190.)).child(action))
            .child(div().flex_none().w(px(210.)).child(self.keys(i, &hotkey.keys, cx)))
            .child(div().flex_1().min_w_0().children(targets))
            .child(div().flex_none().child(delete));
        div()
            .id(("hotkey", i))
            .role(Role::ListItem)
            .aria_label(format!("Hotkey {number}"))
            .test_support()
            .v_flex()
            .flex_none()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().secondary)
            .px_4()
            .py_3()
            .gap_2()
            .child(row)
            .children(notes)
            .when(is_open, |this| this.child(self.grid(i, hotkey, cx)))
            .into_any_element()
    }

    /// The button with the keys. While they are chosen, a field that keeps all keys to itself.
    fn keys(&self, i: usize, keys: &[Key], cx: &Context<Self>) -> AnyElement {
        let is_field = self.chosen == Some(i);
        if is_field && self.choosing {
            let key = |this: &mut Self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>| {
                if event.keystroke.key == "escape" {
                    this.stop(cx);
                }
                // Windows gets them otherwise: Alt+F4 would close the window.
                cx.stop_propagation();
            };
            // Other buttons of the mouse can be chosen, wherever it is.
            let click = |this: &mut Self, event: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>| {
                if matches!(event.button, MouseButton::Left | MouseButton::Right) {
                    this.stop(cx);
                }
            };
            return div()
                .id("hotkey-field")
                .role(Role::Label)
                .aria_label(CHOOSING)
                .test_support()
                .track_focus(&self.field)
                .on_key_down(cx.listener(key))
                .on_key_up(|_, _, cx| cx.stop_propagation())
                .on_mouse_down_out(cx.listener(click))
                .h_flex()
                .justify_center()
                .h_8()
                .w_full()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().warning)
                .text_sm()
                .child(CHOOSING)
                .into_any_element();
        }
        let text = keys.iter().map(|key| key.title()).collect::<Vec<_>>().join(" + ");
        let text = if text.is_empty() { "Choose keys".to_owned() } else { text };
        Button::new(("hotkey-keys", i))
            .outline()
            .w_full()
            .accessibility_label(format!("Hotkey {}, keys: {text}", i + 1))
            .label(text)
            .when(is_field, |this| this.track_focus(&self.field))
            .on_click(cx.listener(move |this, _, window, cx| this.start(i, window, cx)))
            .into_any_element()
    }

    /// Everything that can be muted, in the order of the Mixer page: strips and buses at the edges, cells between them.
    fn grid(&self, i: usize, hotkey: &Hotkey, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (settings, mixer) = (self.settings.read(cx), self.mixer.read(cx));
        let field = |target: Target| {
            let on = hotkey.apply_to.contains(&target);
            let button = Button::new(("hotkey-target", index(target))).small().w_full().toggled(on);
            let button = button.accessibility_label(name(target, mixer));
            // Not marked by its colour alone.
            let button = if on { button.primary().icon(IconName::Check) } else { button.outline() };
            button.on_click(cx.listener(move |this, _, _, cx| this.toggle(i, target, cx)))
        };
        let heading = |line: Line| {
            let title = mixer.title(line);
            let position = (title != line.position()).then(|| line.position());
            div()
                .v_flex()
                .gap_0p5()
                .child(field(Target::Line(line)).child(div().min_w_0().truncate().child(title)))
                .children(position.map(|text| div().text_xs().text_color(cx.theme().muted_foreground).child(text)))
        };
        let buses = settings.buses().map(|bus| div().flex_none().w(CELL).child(heading(Line::Bus(bus))));
        let strips = settings.strips().map(|strip| {
            let cells = settings.buses().map(|bus| div().flex_none().w(CELL).child(field(Target::Cell(strip, bus))));
            let heading = div().flex_none().w(HEADING).child(heading(Line::Strip(strip)));
            div().flex().items_start().gap_2().child(heading).children(cells)
        });
        div()
            .id("hotkey-grid")
            .role(Role::Group)
            .aria_label(format!("Hotkey {} applies to", i + 1))
            .test_support()
            .v_flex()
            .overflow_x_scroll()
            .pt_2()
            .gap_2()
            .child(div().flex().gap_2().child(div().flex_none().w(HEADING)).children(buses))
            .children(strips)
    }
}

impl Render for HotkeysPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hotkeys = &self.settings.read(cx).hotkeys;
        let lines: Vec<_> = (0..hotkeys.len()).map(|i| self.line(i, hotkeys, cx)).collect();
        let empty = lines.is_empty().then(|| status("hotkeys-empty", NOT_YET.into(), cx.theme().muted_foreground));
        let list = div()
            .id("hotkeys-list")
            .role(Role::List)
            .aria_label("Hotkeys")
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
        div().id("hotkeys-page").test_support().v_flex().size_full().child(self.head(cx)).child(list)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::app::tests::{WithTray, advance, press_on};
    use crate::hotkeys::tests::hotkey;
    use Action::*;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{ElementId, TestAppContext, VisualTestContext};

    const MIC: Target = Target::Line(Line::Strip(0));
    const STREAM: Target = Target::Line(Line::Bus(6));
    const IN_B2: Target = Target::Cell(0, 6);

    pub fn examples() -> Vec<Hotkey> {
        vec![
            hotkey(ToggleMute, ["Ctrl", "Shift", "M"], &[MIC, STREAM]),
            hotkey(PushToTalk, ["Mouse 4"], &[IN_B2]),
            hotkey(PushToMute, ["V"], &[MIC, IN_B2]),
            hotkey(OpenMixer, ["F13"], &[]),
            hotkey(OpenAudioFlow, ["F13"], &[]),
            hotkey(ToggleMute, [], &[]),
        ]
    }

    impl HotkeysPage {
        pub fn preview(&mut self, cx: &mut Context<Self>) {
            self.open = Some(1);
            cx.notify();
        }
    }

    /// The page with these hotkeys.
    fn open(cx: &mut TestAppContext, name: &str, hotkeys: Vec<Hotkey>) -> WithTray {
        let app = WithTray::new(cx, &format!("page-{name}"), false, |s| s.hotkeys = hotkeys);
        app.fake.put_text("Strip[0].Label", "Mic");
        app.fake.put_text("Bus[6].Label", "Stream");
        app.click(cx, "Hotkeys");
        app.fake.take_writes();
        app.keys.take();
        app
    }

    fn label(app: &WithTray, cx: &mut TestAppContext, id: impl Into<ElementId>) -> String {
        app.act(cx, |_, window, _| window.find(id).label().unwrap_or_default().to_owned())
    }

    fn press_key(app: &WithTray, cx: &mut TestAppContext, id: impl Into<ElementId>, key: &str) {
        cx.update_window(app.window, |_, window, cx| press_on(window, id, key, cx)).unwrap();
        advance(cx, 100);
    }

    fn type_key(app: &WithTray, cx: &mut TestAppContext, key: &str) {
        cx.update_window(app.window, |_, window, cx| window.press(key, cx)).unwrap();
        advance(cx, 100);
    }

    fn saved(app: &WithTray) -> Vec<Hotkey> {
        Settings::load(&app.path).unwrap().hotkeys
    }

    #[gpui_kit::test]
    fn a_hotkey_is_made_on_the_page(cx: &mut TestAppContext) {
        for keyboard in [false, true] {
            let app = open(cx, "new", Vec::new());
            let press = |cx: &mut TestAppContext, id: ElementId| {
                if keyboard { press_key(&app, cx, id, "enter") } else { app.click(cx, id) }
            };
            assert_eq!(label(&app, cx, "hotkeys-empty"), NOT_YET);
            press(cx, "add-hotkey".into());
            assert!(!app.finds(cx, "hotkeys-empty"));
            assert_eq!(saved(&app), [hotkey(ToggleMute, [], &[])]);
            assert_eq!(label(&app, cx, ("hotkey-keys", 0usize)), "Hotkey 1, keys: Choose keys");
            press(cx, ("hotkey-keys", 0usize).into());
            assert_eq!(
                (app.keys.take(), label(&app, cx, "hotkey-field")),
                (vec!["choose true".into()], CHOOSING.into())
            );
            app.choose(cx, &["Ctrl", "M"]);
            advance(cx, 40);
            assert_eq!(app.keys.take(), ["choose false"]);
            assert_eq!(label(&app, cx, ("hotkey-keys", 0usize)), "Hotkey 1, keys: Ctrl + M");
            let id = ("hotkey-targets", 0usize);
            assert_eq!(label(&app, cx, id), "Hotkey 1, applies to: Choose what it applies to");
            press(cx, id.into());
            for target in [MIC, IN_B2] {
                press(cx, ("hotkey-target", index(target)).into());
            }
            assert_eq!(label(&app, cx, id), "Hotkey 1, applies to: Mic (Hardware In 1), Mic in Stream (B2)");
            assert_eq!(app.keys.take(), ["watch [Ctrl, M]", "watch [Ctrl, M]"]);
            press(cx, ("hotkey-target", index(MIC)).into());
            assert_eq!(saved(&app), [hotkey(ToggleMute, ["Ctrl", "M"], &[IN_B2])]);
            press(cx, id.into());
            assert!(!app.finds(cx, "hotkey-grid"));
            // It works at once.
            app.fake.take_writes();
            app.fake.put("Strip[0].B2", 1.);
            advance(cx, 40);
            app.press(cx, "Ctrl");
            app.press(cx, "M");
            assert_eq!(app.fake.take_writes(), ["Strip[0].B2=0"]);
        }
    }

    #[gpui_kit::test]
    fn choosing_keeps_all_keys_to_itself(cx: &mut TestAppContext) {
        let list = vec![hotkey(PushToTalk, ["F13"], &[MIC]), hotkey(ToggleMute, ["Space"], &[STREAM])];
        let app = open(cx, "keys", list.clone());
        app.press(cx, "F13");
        app.fake.tick(20);
        advance(cx, 40);
        assert_eq!(app.fake.take_writes(), ["Strip[0].Mute=0"]);
        let start = |cx: &mut TestAppContext| {
            app.click(cx, ("hotkey-keys", 0usize));
            assert!(app.finds(cx, "hotkey-field"));
        };
        start(cx);
        assert_eq!(app.fake.take_writes(), ["Strip[0].Mute=1"], "it stays open while keys are chosen");
        app.release(cx, "F13");
        for key in ["space", "enter", "a", "delete", "ctrl-a", "f13"] {
            type_key(&app, cx, key);
            assert!(app.finds(cx, "hotkey-field"), "{key} ends it");
        }
        let to_windows = |cx: &mut TestAppContext| {
            app.act(cx, |_, window, cx| {
                let keystroke = gpui_kit::Keystroke::parse("alt-f4").unwrap();
                let event = KeyDownEvent { keystroke, is_held: false, prefer_character_input: false };
                window.dispatch_event(gpui_kit::PlatformInput::KeyDown(event), cx).propagate
            })
        };
        assert!(!to_windows(cx));
        app.press(cx, "Space");
        app.release(cx, "Space");
        assert_eq!((app.fake.take_writes(), saved(&app)), (vec![], list.clone()));
        type_key(&app, cx, "escape");
        assert!(!app.finds(cx, "hotkey-field"));
        assert!(to_windows(cx));
        // The focus stays, so Enter begins again.
        type_key(&app, cx, "enter");
        assert!(app.finds(cx, "hotkey-field"));

        // Everything that ends it leaves the keys as they were, also if the thread has found some meanwhile.
        type End = fn(&WithTray, &mut TestAppContext);
        let ends: [(&str, End); 6] = [
            ("escape", |app, cx| type_key(app, cx, "escape")),
            ("tab", |app, cx| type_key(app, cx, "tab")),
            ("a click elsewhere", |app, cx| app.click(cx, ("hotkey-notes", 0usize))),
            ("another button", |app, cx| app.click(cx, ("hotkey-targets", 1usize))),
            ("another window", |app, cx| VisualTestContext::from_window(app.window, cx).deactivate_window()),
            ("another page", |app, cx| app.click(cx, "Mixer")),
        ];
        type_key(&app, cx, "escape");
        for (name, end) in ends {
            app.keys.take();
            start(cx);
            end(&app, cx);
            assert_eq!(app.keys.take(), ["choose true", "choose false"], "{name}");
            app.choose(cx, &["Ctrl"]);
            assert_eq!(saved(&app), list, "{name}");
            app.act(cx, |_, window, _| window.activate_window());
        }
        app.press(cx, "Space");
        assert_eq!(app.fake.take_writes(), ["Bus[6].Mute=1"], "hotkeys act again");
    }

    #[gpui_kit::test]
    fn cells_on_strips_with_the_same_name_are_distinguishable(cx: &mut TestAppContext) {
        let app = open(cx, "same-name", vec![hotkey(PushToTalk, ["F13"], &[IN_B2])]);
        app.fake.put_text("Strip[1].Label", "Mic");
        advance(cx, 40);
        app.click(cx, ("hotkey-targets", 0usize));
        let cells = [0, 1].map(|strip| label(&app, cx, ("hotkey-target", index(Target::Cell(strip, 6)))));
        assert_ne!(cells[0], cells[1]);
    }

    #[gpui_kit::test]
    fn everything_can_be_chosen_with_its_name(cx: &mut TestAppContext) {
        let app = open(cx, "grid", vec![hotkey(ToggleMute, ["F13"], &[STREAM])]);
        app.act(cx, |shell, _, cx| {
            let order = |s: &mut Settings| {
                s.relocate(Line::Strip(7), 0);
                s.relocate(Line::Bus(6), 0);
            };
            shell.settings.update(cx, |settings, _| settings.change(order)).unwrap();
        });
        app.click(cx, ("hotkey-targets", 0usize));
        for target in Target::all() {
            let label = label(&app, cx, ("hotkey-target", index(target)));
            let position = match target {
                Target::Line(line) => line.position(),
                Target::Cell(_, bus) => Line::Bus(bus).position(),
            };
            assert!(label.contains(position), "{target}: {label}");
        }
        assert_eq!(label(&app, cx, ("hotkey-target", index(Target::Cell(1, 0)))), "Hardware In 2 in A1");
        let (place, on) = app.act(cx, |_, window, _| {
            let find = |target| window.find(("hotkey-target", index(target)));
            let place = |target| find(target).bounds().origin;
            let (last, first) = (place(Target::Line(Line::Strip(7))), place(MIC));
            let (stream, a1) = (place(STREAM), place(Target::Line(Line::Bus(0))));
            ((last.y < first.y, stream.x < a1.x), [STREAM, MIC].map(|target| find(target).checked()))
        });
        assert_eq!((place, on), ((true, true), [Some(true), Some(false)]));
    }

    #[gpui_kit::test]
    fn every_part_of_a_line_can_be_changed(cx: &mut TestAppContext) {
        let list = vec![hotkey(ToggleMute, ["F13"], &[MIC]), hotkey(PushToMute, ["F14"], &[STREAM])];
        let app = open(cx, "edit", list);
        // The menu opens at the action it has.
        press_key(&app, cx, ("hotkey-action", 0usize), "enter");
        for key in ["down", "down", "enter"] {
            type_key(&app, cx, key);
        }
        assert_eq!(saved(&app)[0], hotkey(PushToTalk, ["F13"], &[MIC]));
        assert_eq!(app.fake.take_writes(), ["Strip[0].Mute=1"]);
        assert_eq!(label(&app, cx, ("hotkey-notes", 0usize)), MUTED);
        let set = |cx: &mut TestAppContext, action| {
            app.act(cx, |shell, _, cx| shell.hotkeys_page.update(cx, |page, cx| page.set_action(0, action, cx)));
        };
        app.click(cx, ("hotkey-targets", 0usize));
        set(cx, OpenMixer);
        assert_eq!(saved(&app)[0], hotkey(OpenMixer, ["F13"], &[]));
        assert!(!app.finds(cx, ("hotkey-targets", 0usize)) && !app.finds(cx, "hotkey-grid"));
        set(cx, ToggleMute);
        assert_eq!(saved(&app)[0], hotkey(ToggleMute, ["F13"], &[]));
        app.keys.take();
        // Only this line goes, and its keys do nothing any more.
        app.click(cx, ("hotkey-targets", 1usize));
        app.click(cx, ("hotkey-delete", 0usize));
        assert_eq!(saved(&app), [hotkey(PushToMute, ["F14"], &[STREAM])]);
        assert!(app.finds(cx, "hotkey-grid"), "the other line stays open");
        assert!(!app.finds(cx, ("hotkey", 1usize)));
        app.click(cx, ("hotkey-delete", 0usize));
        assert_eq!((saved(&app), app.keys.take()), (vec![], vec!["watch []".into()]));
        assert!(app.finds(cx, "hotkeys-empty"));
        app.fake.take_writes();
        app.press(cx, "F14");
        assert_eq!(app.fake.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn lines_say_what_is_unexpected(cx: &mut TestAppContext) {
        let app = open(cx, "notes", examples());
        for (i, expected) in
            [None, Some(MUTED), Some("Also acts while you write."), Some("Same keys as another hotkey."), None, None]
                .into_iter()
                .enumerate()
                .filter(|(i, _)| *i != 4)
        {
            let shown = app.finds(cx, ("hotkey-notes", i)).then(|| label(&app, cx, ("hotkey-notes", i)));
            assert_eq!(shown.as_deref(), expected, "{i}");
        }
        assert_eq!(label(&app, cx, ("hotkey-targets", 1usize)), "Hotkey 2, applies to: Mic in Stream (B2)");
        app.fake.put_text("Strip[0].Label", "Voice");
        advance(cx, 60);
        assert_eq!(label(&app, cx, ("hotkey-targets", 1usize)), "Hotkey 2, applies to: Voice in Stream (B2)");
    }

    #[gpui_kit::test]
    fn a_change_that_cannot_be_saved_is_told(cx: &mut TestAppContext) {
        let list = vec![hotkey(ToggleMute, ["F13"], &[MIC])];
        let app = open(cx, "refused", list.clone());
        // A folder where the file belongs.
        std::fs::remove_file(&app.path).unwrap();
        std::fs::create_dir(&app.path).unwrap();
        let kept = |cx: &mut TestAppContext| {
            app.shell.read_with(cx, |shell, cx| shell.settings.read(cx).hotkeys.clone()).unwrap()
        };
        for id in [("hotkey-delete", 0usize).into(), ElementId::from("add-hotkey")] {
            app.click(cx, id);
            assert!(label(&app, cx, "hotkeys-error").starts_with("It cannot be saved: "));
            assert_eq!(kept(cx), list);
        }
        std::fs::remove_dir(&app.path).unwrap();
        app.press(cx, "F13");
        assert_eq!(app.fake.take_writes(), ["Strip[0].Mute=1"]);
        app.click(cx, "add-hotkey");
        assert!(!app.finds(cx, "hotkeys-error"));
        assert_eq!(kept(cx).len(), 2);
    }

    #[gpui_kit::test]
    fn many_hotkeys_can_be_scrolled(cx: &mut TestAppContext) {
        let app = open(cx, "many", (0..30).map(|_| hotkey(ToggleMute, ["F13"], &[MIC])).collect());
        let bottom = |cx: &mut TestAppContext, i: usize| {
            app.act(cx, |_, window, _| window.find(("hotkey", i)).bounds().bottom())
        };
        assert!(bottom(cx, 29) > px(900.));
        app.click(cx, "add-hotkey");
        advance(cx, 100);
        assert!(bottom(cx, 30) <= px(900.), "the new one is out of sight");
    }
}
