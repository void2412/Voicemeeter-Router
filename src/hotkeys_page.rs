//! The Hotkeys page: a line for each hotkey, changed in place and kept at once. What a hotkey does is in hotkeys.rs.
//! Texts: contracts/external-interfaces.md of spec 006.

use crate::administrator::{Account, Administrator, Part, Permission};
use crate::fx_page::{note, place, status, words};
use crate::hotkeys::{Action, Hotkey, Target, notes};
use crate::keys::Key;
use crate::mixer::{Line, Mixer};
use crate::settings::Settings;
use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, KeyDownEvent, MouseButton, MouseDownEvent, Pixels,
    Role, ScrollHandle, Task, Window, div, px,
};
use std::sync::Arc;
use std::time::Duration;

const NOT_YET: &str = "There are no hotkeys yet.";
const CHOOSING: &str = "Press keys… (Esc: cancel)";
const MUTED: &str = "Muted from now on, except while you hold the keys.";
const NOT_OVER: &str = "Hotkeys do not act while a program that runs as administrator is in front.";
const OFF: &str = "Off: hotkeys do not act while such a program is in front. Windows asks for your permission.";
const ON: &str = "Only a small part that watches the keys has administrator rights. Other programs of yours could ask it for keys, too.";
const OVER: &str = "Also over programs that run as administrator";
/// For the second process to report.
const PATIENCE: Duration = Duration::from_secs(10);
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
    /// `None` if Windows does not report keys.
    permission: Option<Arc<dyn Permission>>,
    account: Account,
    /// Windows' permission window is open.
    asking: bool,
    /// Whether the task is there.
    allowed: bool,
    part: Part,
    /// Asks Windows whether the task is there.
    reading: Option<Task<()>>,
    /// Starts the second process, and waits for its report.
    starting: Option<Task<()>>,
    /// Why it was not switched on or off, or not started.
    refused: Option<String>,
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

pub fn names(targets: &[Target], mixer: &Mixer) -> String {
    targets.iter().map(|target| name(*target, mixer)).collect::<Vec<_>>().join(", ")
}

/// Its place in `Target::all`.
pub fn index(target: Target) -> usize {
    match target {
        Target::Line(line) => line.index(),
        Target::Cell(strip, bus) => 16 + 8 * strip + bus,
    }
}

impl HotkeysPage {
    pub fn new(mixer: Entity<Mixer>, settings: Entity<Settings>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&mixer, |_, _, cx| cx.notify()).detach();
        cx.observe(&settings, |this, _, cx| {
            this.start_part(cx);
            cx.notify();
        })
        .detach();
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
            permission: None,
            account: Account::CannotAllow,
            asking: false,
            allowed: false,
            part: Part::Waiting,
            reading: None,
            starting: None,
            refused: None,
        }
    }

    pub fn use_permission(&mut self, permission: Arc<dyn Permission>, cx: &mut Context<Self>) {
        self.account = permission.account();
        self.permission = Some(permission);
        self.read_allowed(cx);
    }

    /// Asks Windows whether the task is there, which can also be deleted in the Task Scheduler.
    fn read_allowed(&mut self, cx: &mut Context<Self>) {
        // The answer to an open question brings the state too.
        let can_allow = self.account == Account::CanAllow && !self.asking;
        let Some(permission) = self.permission.clone().filter(|_| can_allow) else { return };
        let allowed = cx.background_executor().spawn(async move { permission.is_allowed() });
        self.reading = Some(cx.spawn(async move |this, cx| {
            let allowed = allowed.await;
            this.update(cx, |this, cx| this.set_allowed(allowed, cx)).ok();
        }));
    }

    fn set_allowed(&mut self, allowed: bool, cx: &mut Context<Self>) {
        self.allowed = allowed;
        if !allowed {
            self.starting = None;
        }
        if self.starting.is_none() {
            // What it was before no longer counts.
            self.part = Part::Waiting;
        }
        self.start_part(cx);
        cx.notify();
    }

    /// What the second process says about itself.
    pub fn set_part(&mut self, part: Part, cx: &mut Context<Self>) {
        self.part = part;
        if part == Part::Gone {
            self.read_allowed(cx);
        }
        cx.notify();
    }

    /// Once, as soon as it is allowed and there is a hotkey that can act.
    fn start_part(&mut self, cx: &mut Context<Self>) {
        let can_act = self.settings.read(cx).hotkeys.iter().any(Hotkey::is_complete);
        let Some(permission) = self.permission.clone().filter(|_| self.allowed && !self.asking && can_act) else {
            return;
        };
        if self.starting.is_some() {
            return;
        }
        let started = cx.background_executor().spawn(async move { permission.start() });
        self.starting = Some(cx.spawn(async move |this, cx| {
            let started = started.await;
            if let Err(e) = &started {
                log::error!("the part with administrator rights does not start: {e}");
            } else {
                cx.background_executor().timer(PATIENCE).await;
            }
            this.update(cx, |this, cx| {
                if this.part == Part::Waiting {
                    this.part = Part::Gone;
                    this.refused = started.err();
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    fn allow(&mut self, on: bool, cx: &mut Context<Self>) {
        let Some(permission) = self.permission.clone().filter(|_| !self.asking) else { return };
        (self.asking, self.refused, self.reading) = (true, None, None);
        cx.notify();
        let answer = cx.background_executor().spawn(async move { (permission.ask(on), permission.is_allowed()) });
        cx.spawn(async move |this, cx| {
            let (answer, allowed) = answer.await;
            let word = |on| if on { "on" } else { "off" };
            match &answer {
                Ok(()) => log::info!("keys over administrator programs: {} → {}", word(!on), word(on)),
                Err(e) => log::error!("keys over administrator programs: {} → {} failed ({e})", word(!on), word(on)),
            }
            this.update(cx, |this, cx| {
                (this.asking, this.refused) = (false, answer.err());
                this.set_allowed(allowed, cx);
            })
            .ok();
        })
        .detach();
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
        self.change(|hotkeys| toggle(&mut hotkeys[i].apply_to, target), cx);
    }

    /// Whether hotkeys act over programs that run as administrator, and the switch for it.
    fn over(&self, cx: &Context<Self>) -> AnyElement {
        if self.permission.is_none() {
            return note(NOT_OVER, cx).into_any_element();
        }
        let state = Administrator::new(self.account, self.asking, self.allowed, self.part);
        let (line, problem) = match state {
            Administrator::NotNeeded => {
                return note("Hotkeys also act over programs that run as administrator.", cx).into_any_element();
            }
            Administrator::NotPossible => (format!("{NOT_OVER} Your Windows account cannot allow it."), None),
            Administrator::Off => (OFF.into(), None),
            Administrator::Asking => ("Waiting for your permission…".into(), None),
            Administrator::Starting | Administrator::Works => (ON.into(), None),
            Administrator::DoesNotWork => (
                ON.into(),
                Some(
                    "The part with administrator rights does not run. Hotkeys do not act over such programs. Switch it off and on again.",
                ),
            ),
            Administrator::Outdated => (
                ON.into(),
                Some("The part with administrator rights is from another version. Switch it off and on again."),
            ),
        };
        let fixed = matches!(state, Administrator::NotPossible | Administrator::Asking);
        let switch = Switch::new(OVER)
            .checked(self.allowed)
            .disabled(fixed)
            .accessibility_label(OVER)
            .on_change(cx.listener(|this, on: &bool, _, cx| this.allow(*on, cx)));
        div()
            .v_flex()
            .gap_1()
            .max_w(px(700.))
            .child(
                div()
                    .h_flex()
                    .gap_4()
                    .child(
                        div()
                            .v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(div().text_sm().child(OVER))
                            .child(note(line, cx)),
                    )
                    .child(switch),
            )
            .children(problem.map(|text| status("over-problem", text.into(), cx.theme().warning)))
            .children(self.refused.clone().map(|text| status("over-refused", text, cx.theme().danger)))
            .into_any_element()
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
                    .child(words("Hotkeys act in every program, also while this window is hidden.").text_sm()),
            )
            .child(self.over(cx))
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

        let targets = names(&hotkey.apply_to, mixer);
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

    fn grid(&self, i: usize, hotkey: &Hotkey, cx: &Context<Self>) -> impl IntoElement + use<> {
        let page = cx.entity();
        let toggle = move |target, _: &mut Window, cx: &mut App| page.update(cx, |page, cx| page.toggle(i, target, cx));
        let label = format!("Hotkey {} applies to", i + 1);
        grid(label, &hotkey.apply_to, (self.settings.read(cx), self.mixer.read(cx)), toggle, cx)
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
}

/// Everything that can be muted, in the order of the Mixer page: strips and buses at the edges, cells between them.
/// `toggle` adds or takes away one of them.
pub fn grid<F: Fn(Target, &mut Window, &mut App) + Clone + 'static>(
    label: String,
    chosen: &[Target],
    (settings, mixer): (&Settings, &Mixer),
    toggle: F,
    cx: &App,
) -> impl IntoElement + use<F> {
    let field = |target: Target| {
        let on = chosen.contains(&target);
        let button = Button::new(("hotkey-target", index(target))).small().w_full().toggled(on);
        let button = button.accessibility_label(name(target, mixer));
        // Not marked by its colour alone.
        let button = if on { button.primary().icon(IconName::Check) } else { button.outline() };
        let toggle = toggle.clone();
        button.on_click(move |_, window, cx| toggle(target, window, cx))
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
        .aria_label(label)
        .test_support()
        .v_flex()
        .overflow_x_scroll()
        .pt_2()
        .gap_2()
        .child(div().flex().gap_2().child(div().flex_none().w(HEADING)).children(buses))
        .children(strips)
}

/// Takes it away if it is there.
pub fn toggle(targets: &mut Vec<Target>, target: Target) {
    match targets.iter().position(|other| *other == target) {
        Some(at) => _ = targets.remove(at),
        None => targets.push(target),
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
    use crate::administrator::{VERSION, fake::Fake};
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

    /// The page with this permission.
    fn over(
        cx: &mut TestAppContext,
        name: &str,
        hotkeys: Vec<Hotkey>,
        account: Account,
        allowed: bool,
    ) -> (WithTray, Arc<Fake>) {
        let app = open(cx, &format!("over-{name}"), hotkeys);
        let permission = Arc::new(Fake::new(account, allowed));
        let used = permission.clone();
        app.act(cx, |shell, _, cx| shell.use_permission(used, cx));
        advance(cx, 40);
        (app, permission)
    }

    /// The switch, and whether it can be changed.
    fn switch(app: &WithTray, cx: &mut TestAppContext) -> Option<(bool, bool)> {
        app.act(cx, |_, window, _| {
            let switch = window.try_find(OVER)?;
            Some((switch.checked()?, switch.disabled() != Some(true)))
        })
    }

    fn says(app: &WithTray, cx: &mut TestAppContext, text: &'static str) -> bool {
        app.finds(cx, gpui_kit::SharedString::from(text))
    }

    fn part(app: &WithTray, cx: &mut TestAppContext, part: Part) {
        app.act(cx, |shell, window, cx| shell.key_event(crate::keys::Event::Part(part), window, cx));
    }

    fn problem(app: &WithTray, cx: &mut TestAppContext, id: &'static str) -> Option<String> {
        app.act(cx, |_, window, _| Some(window.try_find(id)?.label()?.to_owned()))
    }

    #[gpui_kit::test]
    fn the_switch_is_shown_only_where_it_can_help(cx: &mut TestAppContext) {
        let app = open(cx, "over-none", examples());
        assert!(says(&app, cx, NOT_OVER));
        assert_eq!(switch(&app, cx), None);
        for (account, shown, text) in [
            (Account::Administrator, None, "Hotkeys also act over programs that run as administrator."),
            (
                Account::CannotAllow,
                Some((false, false)),
                "Hotkeys do not act while a program that runs as administrator is in front. Your Windows account cannot allow it.",
            ),
            (Account::CanAllow, Some((false, true)), OFF),
        ] {
            let (app, permission) = over(cx, &format!("{account:?}"), examples(), account, false);
            assert_eq!(switch(&app, cx), shown, "{account:?}");
            assert!(says(&app, cx, text), "{account:?}");
            advance(cx, 11_000);
            assert_eq!((*permission.starts.lock().unwrap(), problem(&app, cx, "over-problem")), (0, None));
        }
    }

    #[gpui_kit::test]
    fn switching_on_and_off_follows_what_windows_says(cx: &mut TestAppContext) {
        let (app, permission) = over(cx, "switch", examples(), Account::CanAllow, false);
        let refuse = |reason: &str| *permission.refuses.lock().unwrap() = Some(reason.into());
        let before = std::fs::read(&app.path).unwrap();
        refuse("You did not allow it.");
        app.click(cx, OVER);
        assert_eq!(switch(&app, cx), Some((false, true)));
        assert_eq!(problem(&app, cx, "over-refused").as_deref(), Some("You did not allow it."));
        assert_eq!(*permission.starts.lock().unwrap(), 0);

        press_key(&app, cx, OVER, "space");
        assert_eq!((switch(&app, cx), problem(&app, cx, "over-refused")), (Some((true, true)), None));
        assert!(says(&app, cx, ON));
        assert_eq!(*permission.starts.lock().unwrap(), 1);
        part(&app, cx, Part::Reported(VERSION));
        advance(cx, 11_000);
        assert_eq!(problem(&app, cx, "over-problem"), None);

        refuse("You did not allow it.");
        app.click(cx, OVER);
        assert_eq!(switch(&app, cx), Some((true, true)), "it is still there");
        assert_eq!(problem(&app, cx, "over-refused").as_deref(), Some("You did not allow it."));
        app.click(cx, OVER);
        part(&app, cx, Part::Gone);
        assert_eq!((switch(&app, cx), problem(&app, cx, "over-problem")), (Some((false, true)), None));
        app.click(cx, OVER);
        assert_eq!(*permission.starts.lock().unwrap(), 2, "again from the beginning");
        assert_eq!(std::fs::read(&app.path).unwrap(), before, "nothing of it is in the file");
    }

    #[gpui_kit::test]
    fn the_switch_waits_for_the_answer(cx: &mut TestAppContext) {
        let (app, permission) = over(cx, "asking", examples(), Account::CanAllow, false);
        let page = app.act(cx, |shell, _, _| shell.hotkeys_page.clone());
        page.update(cx, |page, cx| {
            page.asking = true;
            cx.notify();
        });
        assert_eq!(switch(&app, cx), Some((false, false)));
        assert!(says(&app, cx, "Waiting for your permission…"));
        app.click(cx, OVER);
        assert!(!*permission.allowed.lock().unwrap(), "no second question");
    }

    #[gpui_kit::test]
    fn the_second_process_starts_once_for_hotkeys_that_can_act(cx: &mut TestAppContext) {
        let (app, permission) = over(cx, "starts", vec![hotkey(ToggleMute, ["F13"], &[])], Account::CanAllow, true);
        let starts = || *permission.starts.lock().unwrap();
        advance(cx, 11_000);
        assert_eq!((switch(&app, cx), starts()), (Some((true, true)), 0), "the hotkey has no target");
        assert_eq!(problem(&app, cx, "over-problem"), None, "nothing to wait for");
        let page = app.act(cx, |shell, _, _| shell.hotkeys_page.clone());
        page.update(cx, |page, cx| page.toggle(0, MIC, cx));
        advance(cx, 100);
        page.update(cx, |page, cx| page.toggle(0, STREAM, cx));
        advance(cx, 9000);
        assert_eq!((starts(), problem(&app, cx, "over-problem")), (1, None));
        advance(cx, 1100);
        assert!(problem(&app, cx, "over-problem").unwrap().contains("does not run"));
        part(&app, cx, Part::Reported(VERSION));
        assert_eq!(problem(&app, cx, "over-problem"), None, "late, but there");
        part(&app, cx, Part::Reported(VERSION + 1));
        assert!(problem(&app, cx, "over-problem").unwrap().contains("another version"));
        part(&app, cx, Part::Gone);
        assert!(problem(&app, cx, "over-problem").unwrap().contains("does not run"));
        assert_eq!(starts(), 1);
    }

    #[gpui_kit::test]
    fn a_deleted_task_is_off_when_the_helper_ends(cx: &mut TestAppContext) {
        let (app, permission) = over(cx, "deleted", examples(), Account::CanAllow, true);
        part(&app, cx, Part::Reported(VERSION));
        *permission.allowed.lock().unwrap() = false;
        part(&app, cx, Part::Gone);
        advance(cx, 100);
        assert_eq!(switch(&app, cx), Some((false, true)));
        assert_eq!(problem(&app, cx, "over-problem"), None);
    }

    #[gpui_kit::test]
    fn switching_back_on_without_hotkeys_does_not_reuse_the_previous_failure(cx: &mut TestAppContext) {
        let (app, permission) = over(cx, "no-keys", examples(), Account::CanAllow, true);
        part(&app, cx, Part::Reported(VERSION));
        let page = app.act(cx, |shell, _, _| shell.hotkeys_page.clone());
        page.update(cx, |page, cx| page.change(Vec::clear, cx));
        advance(cx, 100);
        app.click(cx, OVER);
        part(&app, cx, Part::Gone);
        app.click(cx, OVER);
        assert_eq!(switch(&app, cx), Some((true, true)));
        assert_eq!(*permission.starts.lock().unwrap(), 1, "nothing to start yet");
        assert_eq!(problem(&app, cx, "over-problem"), None);
    }

    #[gpui_kit::test]
    fn a_task_that_cannot_be_started_says_why(cx: &mut TestAppContext) {
        let app = open(cx, "over-fails", examples());
        let permission = Arc::new(Fake::new(Account::CanAllow, true));
        *permission.refuses.lock().unwrap() = Some("The file is missing.".into());
        app.act(cx, |shell, _, cx| shell.use_permission(permission, cx));
        advance(cx, 40);
        assert_eq!(problem(&app, cx, "over-refused").as_deref(), Some("The file is missing."));
        assert!(problem(&app, cx, "over-problem").unwrap().contains("does not run"));
    }
}
