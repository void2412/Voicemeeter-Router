//! The Sound Fx page: effects that the user makes and names here. They are switched on in the window of a strip or bus.

use crate::controls::THUMB;
use crate::fx::{self, BANDS, Effect, Field, Group, State, Type};
use crate::mixer::{Connection, Line, Mixer, enumerate};
use crate::settings::Settings;
use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState, NumberInput};
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectState};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IndexPath, Sizable as _, StyledExt as _, WindowExt as _,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Bounds, ContentMask, Context, Entity, FocusHandle, Hsla, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, Point, Role, ScrollHandle, SharedString, Window, canvas, div,
    fill, point, px, relative, rgb, size,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// How often to look whether Voicemeeter has the earlier values again, and how often at most while closing.
const WAIT: Duration = Duration::from_millis(20);
const LAST_WAITS: usize = 100;
/// The curve is drawn from -15 to +15 dB, so that a band at its end does not touch the edge.
const TOP: f32 = 15.;
const GRAPH_HEIGHT: Pixels = px(190.);
const POINT: Pixels = px(22.);
const LOWEST: f32 = 20.;
const NAMELESS: &str = "It needs a name.";
const UNHEARD: &str = "You do not hear this yet. Save it and switch it on with the Fx button of a strip or bus; then \
                       you hear each change while you make it.";
/// How many times higher the highest frequency is.
const OCTAVES: f32 = 1000.;

/// What to do when nothing unsaved is left.
type Then = Rc<dyn Fn(&mut Window, &mut App)>;
type Choices = SelectState<SearchableVec<SharedString>>;

#[derive(Clone, Debug, PartialEq)]
enum Task {
    New,
    Edit(String),
    Rename(String),
}

/// What changes one value.
enum Knob {
    Slider(Entity<SliderState>),
    Number(Entity<InputState>),
    Shape(Entity<Choices>),
    /// One button for each choice.
    Buttons,
}

struct Editor {
    task: Task,
    effect: Effect,
    /// The field for the name; not shown while only values are edited.
    name: Entity<InputState>,
    /// In the order of the values.
    knobs: Vec<Knob>,
    error: Option<String>,
    /// The band that is dragged, and where the mouse holds it.
    grabbed: Option<(usize, Point<Pixels>)>,
    /// Where the curve is drawn.
    graph: Rc<Cell<Bounds<Pixels>>>,
}

pub struct FxPage {
    mixer: Entity<Mixer>,
    settings: Entity<Settings>,
    group: Group,
    /// The type of the new item is asked for.
    choosing: bool,
    editor: Option<Editor>,
    /// An item is being switched off, to be saved or deleted after that.
    waiting: bool,
    /// Why the last item could not be deleted.
    error: Option<String>,
    add_focus: FocusHandle,
    scroll: ScrollHandle,
}

/// A value as the user reads it.
fn show(field: &Field, value: f32) -> String {
    if let Some((_, name)) = field.choices.get(value as usize).filter(|_| !field.choices.is_empty()) {
        return (*name).into();
    }
    let digits = if field.step >= 1. { 0 } else { (field.step < 0.1) as usize + 1 };
    // Without a minus before a zero.
    let value = (value * 100.).round() / 100. + 0.;
    match field.unit {
        "" => format!("{value:.digits$}"),
        "%" => format!("{value:.digits$}%"),
        unit => format!("{value:.digits$} {unit}"),
    }
}

fn plain(value: f32) -> String {
    ((value * 10.).round() / 10. + 0.).to_string()
}

fn parse(field: &Field, text: &str) -> Option<f32> {
    let value = text.trim().parse().ok()?;
    (field.min..=field.max).contains(&value).then_some(value)
}

/// Where a frequency or level is on the curve, from 0 to 1.
fn across(frequency: f32) -> f32 {
    (frequency / LOWEST).log(OCTAVES)
}

fn down(level: f32) -> f32 {
    (0.5 - level / TOP / 2.).clamp(0., 1.)
}

/// The name in Voicemeeter with the position, or only the position.
pub fn place(line: Line, mixer: &Mixer) -> String {
    match mixer.name(line) {
        name if name.is_empty() => line.position().into(),
        name => format!("{name} ({})", line.position()),
    }
}

fn places(lines: &[Line], mixer: &Mixer) -> String {
    enumerate(lines.iter().map(|line| place(*line, mixer)).collect()).unwrap_or_default()
}

/// A question with its own buttons. Escape closes it and does nothing else.
fn ask(
    title: String,
    text: String,
    buttons: Vec<(&'static str, &'static str, bool, Option<Then>)>,
    window: &mut Window,
    cx: &mut App,
) {
    window.open_dialog(cx, move |dialog, _, _| {
        let buttons = buttons.iter().map(|(id, label, danger, then)| {
            let then = then.clone();
            let button = Button::new(*id).label(*label).on_click(move |_, window, cx| {
                window.close_dialog(cx);
                if let Some(then) = &then {
                    then(window, cx);
                }
            });
            if *danger { button.danger() } else { button.outline() }
        });
        dialog
            .title(title.clone())
            .child(div().id("question").role(Role::Status).aria_label(text.clone()).test_support().child(text.clone()))
            .footer(div().h_flex().justify_end().gap_2().children(buttons))
    });
}

impl FxPage {
    pub fn new(mixer: Entity<Mixer>, settings: Entity<Settings>, cx: &mut Context<Self>) -> Self {
        cx.observe(&mixer, |_, _, cx| cx.notify()).detach();
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        Self {
            mixer,
            settings,
            group: Group::Effect,
            choosing: false,
            editor: None,
            waiting: false,
            error: None,
            add_focus: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
        }
    }

    /// Changes the settings together with Voicemeeter.
    fn apply<R>(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut Settings, &mut Mixer) -> R) -> R {
        self.settings.update(cx, |settings, cx| {
            cx.notify();
            self.mixer.update(cx, |mixer, cx| {
                cx.notify();
                change(settings, mixer)
            })
        })
    }

    pub fn is_unsaved(&self, cx: &App) -> bool {
        let Some(editor) = &self.editor else { return false };
        let name = editor.name.read(cx).value();
        match &editor.task {
            Task::New => !name.trim().is_empty() || editor.effect != Effect::new(editor.effect.kind),
            Task::Edit(name) => self.settings.read(cx).effects.get(name) != Some(&editor.effect),
            Task::Rename(old) => name.trim() != old,
        }
    }

    /// Asks about unsaved changes, if there are any, and then goes on.
    fn ask_then(&mut self, then: Then, window: &mut Window, cx: &mut Context<Self>) {
        if self.waiting || window.has_active_dialog(cx) {
            return;
        }
        if !self.is_unsaved(cx) {
            self.close(cx);
            return window.defer(cx, move |window, cx| then(window, cx));
        }
        let page = cx.entity();
        let (save, after) = (page.clone(), then.clone());
        let save: Then = Rc::new(move |window, cx| {
            save.update(cx, |page, cx| page.save(Some(after.clone()), window, cx));
        });
        let discard: Then = Rc::new(move |window, cx| {
            page.update(cx, |page, cx| page.close(cx));
            then(window, cx);
        });
        let name = match &self.editor.as_ref().unwrap().task {
            Task::New => "the new item".into(),
            Task::Edit(name) | Task::Rename(name) => format!("\"{name}\""),
        };
        let buttons = vec![
            ("save-changes", "Save", false, Some(save)),
            ("discard-changes", "Discard", false, Some(discard)),
            ("keep-editing", "Cancel", false, None),
        ];
        ask("Save the changes?".into(), format!("The changes to {name} are not saved."), buttons, window, cx);
    }

    /// Goes on to another page, after asking about unsaved changes.
    pub fn leave(
        &mut self,
        then: impl Fn(&mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ask_then(Rc::new(then), window, cx);
    }

    /// Whether the window may be closed at once. If not, it is closed after the answer.
    pub fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // A change that has begun is finished first, so that nothing stays halfway.
        if !self.is_unsaved(cx) && !self.mixer.read(cx).is_changing_effects() {
            return true;
        }
        let mixer = self.mixer.clone();
        let close = move |window: &mut Window, cx: &mut App| {
            let mixer = mixer.clone();
            // Until Voicemeeter has the right values.
            window
                .spawn(cx, async move |cx| {
                    for _ in 0..LAST_WAITS {
                        cx.background_executor().timer(WAIT).await;
                        if !mixer.read_with(cx, |mixer, _| mixer.is_changing_effects()) {
                            break;
                        }
                    }
                    cx.update(|window, _| window.remove_window()).ok();
                })
                .detach();
        };
        self.ask_then(Rc::new(close), window, cx);
        false
    }

    /// Closes the editor. Where the item is on, Voicemeeter gets the saved values back.
    fn close(&mut self, cx: &mut Context<Self>) {
        if let Some(Editor { task: Task::Edit(name), .. }) = self.editor.take() {
            self.apply(cx, |settings, mixer| fx::edit(settings, mixer, &name, None));
        }
        self.choosing = false;
        self.error = None;
        cx.notify();
    }

    fn open(&mut self, task: Task, effect: Effect, window: &mut Window, cx: &mut Context<Self>) {
        self.choosing = false;
        self.error = None;
        let old = if let Task::Rename(old) = &task { old.clone() } else { String::new() };
        let name = cx.new(|cx| InputState::new(window, cx).default_value(old).placeholder("Name, such as Clear voice"));
        cx.subscribe_in(&name, window, |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => this.save(None, window, cx),
            InputEvent::Change => {
                this.editor.iter_mut().for_each(|editor| editor.error = None);
                cx.notify();
            }
            _ => (),
        })
        .detach();
        let editing = matches!(task, Task::Edit(_));
        let shows_values = !matches!(task, Task::Rename(_));
        let knobs = if shows_values { Self::knobs(&effect, window, cx) } else { Vec::new() };
        if !editing {
            name.update(cx, |name, cx| name.focus(window, cx));
        }
        self.editor = Some(Editor { task, effect, name, knobs, error: None, grabbed: None, graph: Rc::default() });
        cx.notify();
    }

    fn knobs(effect: &Effect, window: &mut Window, cx: &mut Context<Self>) -> Vec<Knob> {
        let fields = effect.fields().into_iter().zip(effect.values.clone()).enumerate();
        let knob = |(i, (field, value)): (usize, (Field, f32))| {
            if effect.kind != Type::Equalizer {
                if !field.choices.is_empty() {
                    return Knob::Buttons;
                }
                let slider = SliderState::new().min(field.min).max(field.max).step(field.step).default_value(value);
                let slider = cx.new(|_| slider);
                cx.subscribe(&slider, move |this, _, event: &SliderEvent, cx| {
                    if let SliderEvent::Change(value) = event {
                        // Without the rounding errors of the slider's steps.
                        this.set(i, (value.end() * 100.).round() / 100., cx);
                    }
                })
                .detach();
                return Knob::Slider(slider);
            }
            if !field.choices.is_empty() {
                let names = field.choices.iter().map(|(_, name)| (*name).into()).collect::<Vec<SharedString>>();
                let selected = Some(IndexPath::new(value as usize));
                let shape = cx.new(|cx| SelectState::new(SearchableVec::new(names), selected, window, cx));
                cx.subscribe(&shape, move |this, shape, _: &SelectEvent<SearchableVec<SharedString>>, cx| {
                    if let Some(index) = shape.read(cx).selected_index(cx) {
                        this.set(i, index.row as f32, cx);
                    }
                })
                .detach();
                return Knob::Shape(shape);
            }
            // Up and down move a point by the same distance on the curve everywhere.
            let step = move |now: f64, _, _: &mut App| {
                if field.key == "frequency" { (now * 0.05).round().max(1.) } else { 0.5 }
            };
            let number = cx.new(|cx| {
                let number = InputState::new(window, cx).default_value(plain(value)).step_by(step);
                number.min(field.min.into()).max(field.max.into())
            });
            cx.subscribe(&number, move |this, number, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    if let Some(value) = parse(&field, &number.read(cx).value()) {
                        this.set(i, value, cx);
                    }
                    cx.notify();
                }
            })
            .detach();
            Knob::Number(number)
        };
        fields.map(knob).collect()
    }

    /// The user has changed a value. It is heard at once where the item is on.
    fn set(&mut self, i: usize, value: f32, cx: &mut Context<Self>) {
        let Some(editor) = self.editor.as_mut().filter(|_| !self.waiting) else { return };
        if editor.effect.values.get(i).is_none_or(|now| *now == value) {
            return;
        }
        editor.effect.values[i] = value;
        self.hear(cx);
    }

    fn hear(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some(Editor { task: Task::Edit(name), effect, .. }) = &self.editor else { return };
        self.apply(cx, |settings, mixer| fx::edit(settings, mixer, name, Some(effect.clone())));
    }

    /// Sets a value of a band and shows it in its field.
    fn set_number(&mut self, i: usize, value: f32, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &self.editor else { return };
        let (field, Knob::Number(number)) = (editor.effect.fields()[i], &editor.knobs[i]) else { return };
        let value = value.clamp(field.min, field.max);
        number.clone().update(cx, |number, cx| number.set_value(plain(value), window, cx));
        self.set(i, value, cx);
    }

    fn drag(&mut self, mouse: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &self.editor else { return };
        let Some((band, held)) = editor.grabbed else { return };
        let (graph, center) = (editor.graph.get(), mouse - held);
        if graph.size.width <= px(0.) {
            return;
        }
        let across = (center.x - graph.left()) / graph.size.width;
        let down = (center.y - graph.top()) / graph.size.height;
        let has_level = editor.effect.band(band).has_level();
        self.set_number(4 * band + 1, (LOWEST * OCTAVES.powf(across)).round(), window, cx);
        if has_level {
            self.set_number(4 * band + 2, ((0.5 - down) * 2. * TOP * 10.).round() / 10., window, cx);
        }
    }

    fn set_detailed(&mut self, detailed: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut editor) = self.editor.take() else { return };
        editor.effect.set_detailed(detailed);
        editor.knobs = Self::knobs(&editor.effect, window, cx);
        self.editor = Some(editor);
        self.hear(cx);
    }

    /// What must be corrected before the item can be saved.
    fn wrong(&self, cx: &App) -> Option<String> {
        let editor = self.editor.as_ref()?;
        let settings = self.settings.read(cx);
        for (i, (field, knob)) in editor.effect.fields().iter().zip(&editor.knobs).enumerate() {
            let band = editor.effect.band_of(i);
            if let Knob::Number(number) = knob
                && editor.shows(i)
                && parse(field, &number.read(cx).value()).is_none()
            {
                let Field { label, min, max, .. } = field;
                return Some(format!("{label} of band {}: a number from {min} to {max}.", band + 1));
            }
        }
        let name = editor.name.read(cx).value();
        let own = match &editor.task {
            Task::Edit(_) => return None,
            Task::Rename(old) => Some(old.as_str()),
            Task::New => None,
        };
        if name.trim().is_empty() {
            return Some(NAMELESS.into());
        }
        let other = settings.find_effect(&name).filter(|other| Some(*other) != own)?;
        let place = settings.effects[other].kind.group().title();
        Some(format!("There is already \"{other}\" under {place}."))
    }

    fn save(&mut self, then: Option<Then>, window: &mut Window, cx: &mut Context<Self>) {
        if self.waiting {
            return;
        }
        let wrong = self.wrong(cx);
        let Some(editor) = &mut self.editor else { return };
        if wrong.is_some() {
            editor.error = wrong;
            return cx.notify();
        }
        let new = editor.name.read(cx).value().trim().to_owned();
        let (task, effect) = (editor.task.clone(), editor.effect.clone());
        let result = self.apply(cx, |settings, mixer| match &task {
            Task::New => fx::save(settings, mixer, &new, &effect),
            Task::Edit(name) => fx::save(settings, mixer, name, &effect),
            Task::Rename(old) => settings.change(|s| s.rename_effect(old, &new)).map(|()| true),
        });
        match (result, task) {
            (Ok(true), _) => {
                // The new values stay in Voicemeeter.
                self.editor = None;
                self.add_focus.focus(window, cx);
                if let Some(then) = then {
                    window.defer(cx, move |window, cx| then(window, cx));
                }
            }
            (Ok(false), Task::Edit(name)) => {
                let still = move |settings: &Settings| fx::unfit(settings, &name, &effect);
                self.wait(still, move |page, window, cx| page.save(then.clone(), window, cx), window, cx);
            }
            (Ok(false), _) => (),
            (Err(e), _) => self.editor.as_mut().unwrap().error = Some(e),
        }
        cx.notify();
    }

    /// Goes on when the item is off in all places where it is `still` on. If Voicemeeter refuses that, it says so.
    fn wait(
        &mut self,
        still: impl Fn(&Settings) -> Vec<Line> + 'static,
        then: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.waiting = true;
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(WAIT).await;
                let finished = this.update_in(cx, |this, window, cx| {
                    let (settings, mixer) = (this.settings.read(cx), this.mixer.read(cx));
                    let places = still(settings);
                    if mixer.is_changing_effects() && !places.is_empty() {
                        return false;
                    }
                    this.waiting = false;
                    if places.is_empty() {
                        then(this, window, cx);
                    } else {
                        let places = self::places(&places, mixer);
                        let error = Some(format!("Nothing was changed, because it is still on for {places}."));
                        match &mut this.editor {
                            Some(editor) => editor.error = error,
                            None => this.error = error,
                        }
                    }
                    cx.notify();
                    true
                });
                if finished.unwrap_or(true) {
                    break;
                }
            }
        })
        .detach();
    }

    fn ask_delete(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.waiting || window.has_active_dialog(cx) {
            return;
        }
        let mixer = self.mixer.read(cx);
        let on = self.settings.read(cx).places(&name);
        let text = match places(&on, mixer) {
            _ if on.is_empty() => "It is not on anywhere.".into(),
            _ if mixer.connection() != Connection::Connected => {
                let text = "It was switched on for a strip or bus, so it can only be deleted while Voicemeeter runs.";
                return ask(format!("\"{name}\""), text.into(), vec![("understood", "OK", false, None)], window, cx);
            }
            places => format!("It is switched off for {places} first."),
        };
        let (page, title) = (cx.entity(), format!("Delete \"{name}\"?"));
        let delete: Then = Rc::new(move |window, cx| page.update(cx, |page, cx| page.delete(name.clone(), window, cx)));
        let buttons = vec![("delete", "Delete", true, Some(delete)), ("keep", "Cancel", false, None)];
        ask(title, text, buttons, window, cx);
    }

    fn delete(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let is_open = self
            .editor
            .as_ref()
            .is_some_and(|editor| matches!(&editor.task, Task::Edit(edited) | Task::Rename(edited) if *edited == name));
        if is_open {
            self.close(cx);
        }
        self.error = None;
        match self.apply(cx, |settings, mixer| fx::delete(settings, mixer, &name)) {
            Ok(true) => self.add_focus.focus(window, cx),
            Ok(false) => {
                let one = name.clone();
                let then = move |page: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                    page.delete(name.clone(), window, cx);
                };
                self.wait(move |settings| settings.places(&one), then, window, cx);
            }
            Err(e) => self.error = Some(e),
        }
        cx.notify();
    }
}

#[cfg(test)]
impl FxPage {
    /// An item with a name that is not saved.
    pub fn start_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open(Task::New, Effect::new(Type::Limiter), window, cx);
        self.editor.as_ref().unwrap().name.update(cx, |name, cx| name.set_value("New", window, cx));
    }

    pub fn preview(&mut self, kind: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.group = Group::ALL[kind];
        let settings = self.settings.read(cx);
        let mut items = settings.effects.iter().filter(|(_, effect)| effect.kind.group() == self.group);
        let (name, effect) = items.next().unwrap();
        self.open(Task::Edit(name.clone()), effect.clone(), window, cx);
    }
}

impl Editor {
    /// Whether this value is used, so that it can be changed.
    fn shows(&self, i: usize) -> bool {
        if self.effect.kind != Type::Equalizer {
            return true;
        }
        let band = self.effect.band(self.effect.band_of(i));
        match i % 4 {
            2 => band.has_level(),
            3 => band.has_q(),
            _ => true,
        }
    }
}

/// A text that explains something. A screen reader reads it, and a test finds it by its words.
/// Windows takes the name of a `Role::Label` from its value, and tests from its label.
pub fn words<T: Into<SharedString>>(text: T) -> impl ParentElement + Styled + IntoElement {
    let text = text.into();
    div()
        .id(text.clone())
        .role(Role::Label)
        .aria_label(text.clone())
        .aria_value(text.clone())
        .test_support()
        .child(text)
}

/// The same, small and grey.
pub fn note<T: Into<SharedString>>(text: T, cx: &App) -> impl IntoElement + use<T> {
    words(text).text_xs().text_color(cx.theme().muted_foreground)
}

/// Text that a screen reader reads, and a test finds.
pub fn status(id: &'static str, text: String, color: Hsla) -> impl IntoElement {
    div().id(id).role(Role::Status).aria_label(text.clone()).test_support().text_sm().text_color(color).child(text)
}

impl FxPage {
    /// The kinds, and what stays above the list.
    fn head(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let kinds = Group::ALL.into_iter().enumerate().map(|(i, group)| {
            let chosen = group == self.group;
            let show = cx.listener(move |this: &mut Self, _, window, cx| {
                if this.group == group {
                    return;
                }
                let page = cx.entity();
                let show = move |_: &mut Window, cx: &mut App| {
                    page.update(cx, |page, cx| {
                        page.group = group;
                        page.scroll.set_offset(Point::default());
                        cx.notify();
                    });
                };
                this.ask_then(Rc::new(show), window, cx);
            });
            let button = Button::new(("fx-kind", i)).label(group.title()).toggled(chosen).on_click(show);
            // Not marked by its colour alone.
            if chosen { button.primary().icon(IconName::Check) } else { button.outline() }
        });
        let title = self.group.title();
        let add = Button::new("fx-add")
            .primary()
            .label(format!("Add {title}"))
            .track_focus(&self.add_focus)
            .disabled(self.waiting)
            .on_click(cx.listener(|this, _, window, cx| {
                let page = cx.entity();
                let add = move |window: &mut Window, cx: &mut App| {
                    page.update(cx, |page, cx| {
                        let mut types = page.group.types();
                        match (types.next(), types.next()) {
                            (Some(kind), None) => page.open(Task::New, Effect::new(kind), window, cx),
                            _ => page.choosing = true,
                        }
                        page.scroll.set_offset(Point::default());
                        cx.notify();
                    });
                };
                this.ask_then(Rc::new(add), window, cx);
            }));
        let types = self.group.types().enumerate().map(|(i, kind)| {
            let choose = cx.listener(move |this: &mut Self, _, window, cx| {
                this.open(Task::New, Effect::new(kind), window, cx);
            });
            div()
                .h_flex()
                .gap_3()
                .child(Button::new(("fx-type", i)).outline().w(px(170.)).label(kind.title()).on_click(choose))
                .child(words(kind.explanation()).text_sm())
        });
        let types = self.choosing.then(|| {
            let cancel =
                Button::new("fx-type-cancel").ghost().label("Cancel").on_click(cx.listener(|this, _, _, cx| {
                    this.choosing = false;
                    cx.notify();
                }));
            card(cx).p_4().gap_2().child("Which one?").children(types).child(div().h_flex().child(cancel))
        });
        div()
            .v_flex()
            .flex_none()
            .p_4()
            .pb_2()
            .gap_4()
            .child(div().flex().flex_wrap().gap_2().children(kinds))
            .child(div().h_flex().gap_4().child(add).child(words(self.group.explanation()).flex_1().min_w_0()))
            .children(types)
            .children(self.error.clone().map(|error| status("fx-error", error, cx.theme().danger)))
    }

    /// An item as it is in the list, open or not. `effect` has the values that are shown.
    fn item(&self, i: usize, name: Option<&str>, effect: &Effect, cx: &Context<Self>) -> AnyElement {
        let editor = self.editor.as_ref().filter(|editor| match &editor.task {
            Task::New => name.is_none(),
            Task::Edit(edited) | Task::Rename(edited) => name == Some(edited),
        });
        let (settings, mixer) = (self.settings.read(cx), self.mixer.read(cx));
        let kind = effect.kind;
        let task = editor.map(|editor| &editor.task);
        let heading = match editor {
            Some(editor) if !matches!(editor.task, Task::Edit(_)) => {
                let input = Input::new(&editor.name).id("fx-name").aria_label("Name").disabled(self.waiting);
                div().w(px(280.)).child(input)
            }
            _ => div().text_lg().font_semibold().child(name.unwrap_or_default().to_owned()),
        };
        let types = kind.group().types().count();
        let tags = effect.places().into_iter().map(|place| {
            div()
                .px_2()
                .py_0p5()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().muted_foreground.opacity(0.4))
                .text_xs()
                .child(place)
        });
        let usable = SharedString::from(format!("Can be used on {}", effect.places().join(", ")));
        let tags = div()
            .id("fx-places")
            .role(Role::Label)
            .aria_label(usable.clone())
            .aria_value(usable)
            .test_support()
            .h_flex()
            .gap_2()
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child("Can be used on"))
            .children(tags);
        let button = |id: &'static str, label: &'static str, task: fn(String) -> Task| {
            let name = name?.to_owned();
            let spoken = format!("{label} {name}");
            let open = cx.listener(move |this: &mut Self, _, window, cx| {
                let (page, task) = (cx.entity(), task(name.clone()));
                let open = move |window: &mut Window, cx: &mut App| {
                    page.update(cx, |page, cx| {
                        let (Task::Edit(name) | Task::Rename(name)) = &task else { return };
                        let Some(effect) = page.settings.read(cx).effects.get(name).cloned() else { return };
                        page.open(task.clone(), effect, window, cx);
                    });
                };
                this.ask_then(Rc::new(open), window, cx);
            });
            let button = Button::new((id, i)).outline().small().label(label).accessibility_label(spoken);
            Some(button.disabled(self.waiting).on_click(open))
        };
        let delete = name.map(|name| {
            let (name, spoken) = (name.to_owned(), format!("Delete {name}"));
            Button::new(("fx-delete", i))
                .outline()
                .small()
                .label("Delete")
                .accessibility_label(spoken)
                .disabled(self.waiting)
                .on_click(cx.listener(move |this, _, window, cx| this.ask_delete(name.clone(), window, cx)))
        });
        let uses = name.map(|name| settings.places(name)).unwrap_or_default();
        let on = uses.iter().map(|line| match fx::state(settings, mixer, *line, kind) {
            State::Changed => format!("{}, changed in Voicemeeter", place(*line, mixer)),
            _ => place(*line, mixer),
        });
        let on = (!uses.is_empty()).then(|| {
            let text = format!("On for: {}", on.collect::<Vec<_>>().join("; "));
            div().id(("fx-uses", i)).role(Role::Status).aria_label(text.clone()).test_support().text_sm().child(text)
        });
        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(heading)
            .when(types > 1, |this| this.child(div().text_color(cx.theme().muted_foreground).child(kind.title())))
            .child(div().flex_1())
            .child(tags)
            .when(!matches!(task, Some(Task::New | Task::Edit(_))), |this| {
                this.children(button("fx-edit", "Edit", Task::Edit))
            })
            .when(!matches!(task, Some(Task::New | Task::Rename(_))), |this| {
                this.children(button("fx-rename", "Rename", Task::Rename))
            })
            .children(delete);
        let label = name.unwrap_or("New item").to_owned();
        card(cx)
            .id(("fx-item", i))
            .role(Role::ListItem)
            .aria_label(label)
            .test_support()
            .px_4()
            .py_3()
            .gap_2()
            .child(header)
            .children(on)
            .children(effect.place_note().map(|text| note(text, cx)))
            .children(kind.notes().iter().map(|text| note(*text, cx)))
            .children(editor.map(|editor| self.body(editor, &uses, cx)))
            .into_any_element()
    }

    /// The values of the open item, and the buttons below them.
    fn body(&self, editor: &Editor, uses: &[Line], cx: &Context<Self>) -> impl IntoElement + use<> {
        let (settings, mixer) = (self.settings.read(cx), self.mixer.read(cx));
        let effect = &editor.effect;
        let values = !editor.knobs.is_empty();
        let has_details = fx::fields(effect.kind, true) != fx::fields(effect.kind, false);
        let details = (values && has_details).then(|| {
            let button = |id: &'static str, label: &'static str, detailed: bool| {
                let chosen = effect.detailed == detailed;
                let button = Button::new(id).small().label(label).toggled(chosen).disabled(self.waiting);
                let button = if chosen { button.primary().icon(IconName::Check) } else { button.outline() };
                button.on_click(cx.listener(move |this, _, window, cx| this.set_detailed(detailed, window, cx)))
            };
            let text =
                if effect.detailed { "Going back to the amount loses the details." } else { "One slider is enough." };
            let amount = button("fx-amount", "Amount", false);
            div().h_flex().gap_2().child(amount).child(button("fx-details", "Details", true)).child(note(text, cx))
        });
        let heard = uses.iter().any(|line| fx::state(settings, mixer, *line, effect.kind) == State::On);
        let silent = (values && !heard).then(|| note(UNHEARD, cx));
        let unfit = match &editor.task {
            Task::Edit(name) => fx::unfit(settings, name, effect),
            _ => Vec::new(),
        };
        let unfit = (!unfit.is_empty()).then(|| {
            let text =
                format!("Saving switches it off for {}, where this value is not possible.", places(&unfit, mixer));
            status("fx-unfit", text, cx.theme().warning)
        });
        // A name that is taken is told at once, a missing one only when it is needed.
        let wrong = self.wrong(cx).filter(|wrong| wrong != NAMELESS || editor.error.is_some());
        let error = wrong.or_else(|| editor.error.clone().filter(|_| self.wrong(cx).is_none()));
        div()
            .v_flex()
            .gap_4()
            .pt_2()
            .children(details)
            .when(values && effect.kind == Type::Equalizer, |this| {
                this.child(self.graph(editor, cx)).child(self.bands(editor, cx))
            })
            .when(values && effect.kind != Type::Equalizer, |this| this.children(self.sliders(editor, cx)))
            .children(silent)
            .children(unfit)
            .children(error.map(|error| status("fx-wrong", error, cx.theme().danger)))
            .child(
                div()
                    .h_flex()
                    .justify_end()
                    .gap_2()
                    .child(Button::new("fx-cancel").outline().label("Cancel").disabled(self.waiting).on_click(
                        cx.listener(|this, _, window, cx| {
                            this.close(cx);
                            this.add_focus.focus(window, cx);
                        }),
                    ))
                    .child(
                        Button::new("fx-save")
                            .primary()
                            .label("Save")
                            .disabled(self.waiting || self.wrong(cx).is_some())
                            .on_click(cx.listener(|this, _, window, cx| this.save(None, window, cx))),
                    ),
            )
    }

    fn sliders(&self, editor: &Editor, cx: &Context<Self>) -> Vec<AnyElement> {
        let fields = editor.effect.fields().into_iter().zip(&editor.effect.values).zip(&editor.knobs).enumerate();
        let row = |(i, ((field, value), knob)): (usize, ((Field, &f32), &Knob))| {
            let shown = show(&field, *value);
            let control = match knob {
                Knob::Slider(slider) => {
                    let slider = Slider::new(slider)
                        .accessibility_label(format!("{}, {shown}", field.label))
                        .disabled(self.waiting)
                        .text_color(rgb(THUMB));
                    let slider = div().id(("fx-slider", i)).test_support().flex_1().min_w(px(120.)).child(slider);
                    let value = div().flex_none().w(px(120.)).text_right().child(shown);
                    div().h_flex().gap_4().child(slider).child(value)
                }
                _ => {
                    let buttons = field.choices.iter().enumerate().map(|(choice, (_, name))| {
                        let chosen = choice as f32 == *value;
                        let button = Button::new(("fx-choice", 10 * i + choice)).small().label(*name).toggled(chosen);
                        let button = if chosen { button.primary().icon(IconName::Check) } else { button.outline() };
                        let choose = cx.listener(move |this: &mut Self, _, _, cx| this.set(i, choice as f32, cx));
                        button.disabled(self.waiting).on_click(choose)
                    });
                    div().flex().flex_wrap().gap_2().children(buttons)
                }
            };
            let label = div().flex_none().w(px(210.)).child(field.label).child(note(field.explanation, cx));
            div().h_flex().gap_4().child(label).child(control.flex_1().min_w_0()).into_any_element()
        };
        fields.map(row).collect()
    }

    /// The curve of all bands, with a point for each that can be dragged.
    fn graph(&self, editor: &Editor, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (graph, effect, grabbed) = (editor.graph.clone(), editor.effect.clone(), editor.grabbed.is_some());
        let (grid, page) = (cx.theme().muted_foreground.opacity(0.4), cx.entity());
        let paint = move |bounds: Bounds<Pixels>, _, window: &mut Window, _: &mut App| {
            let at = |x: f32, y: f32| bounds.origin + point(bounds.size.width * x, bounds.size.height * y);
            for level in [-12., -6., 0., 6., 12.] {
                let color = if level == 0. { grid } else { grid.opacity(0.5) };
                window.paint_quad(fill(Bounds::new(at(0., down(level)), size(bounds.size.width, px(1.))), color));
            }
            for frequency in [100., 1000., 10000.] {
                let line = Bounds::new(at(across(frequency), 0.), size(px(1.), bounds.size.height));
                window.paint_quad(fill(line, grid.opacity(0.5)));
            }
            let mut path = PathBuilder::stroke(px(2.));
            const PARTS: usize = 240;
            for i in 0..=PARTS {
                let x = i as f32 / PARTS as f32;
                let to = at(x, down(effect.response(LOWEST * OCTAVES.powf(x))));
                if i == 0 { path.move_to(to) } else { path.line_to(to) }
            }
            match path.build() {
                Ok(path) => {
                    window.with_content_mask(Some(ContentMask { bounds }), |window| {
                        window.paint_path(path, rgb(THUMB));
                    });
                }
                Err(e) => log::error!("the curve cannot be drawn: {e}"),
            }
            if grabbed {
                // The whole window, so that the mouse may leave the curve while it drags.
                let (moving, ending) = (page.clone(), page.clone());
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase.bubble() {
                        moving.update(cx, |page, cx| page.drag(event.position, window, cx));
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                    ending.update(cx, |page, cx| {
                        if let Some(editor) = &mut page.editor {
                            editor.grabbed = None;
                        }
                        cx.notify();
                    });
                });
            }
        };
        let canvas = canvas(move |bounds, _, _| graph.set(bounds), paint).absolute().size_full();
        let points = (0..BANDS).map(|i| {
            let band = editor.effect.band(i);
            let level = if band.has_level() { band.level } else { 0. };
            let text = format!("Band {}, {} Hz", i + 1, plain(band.frequency));
            let grab = cx.listener(move |this: &mut Self, event: &MouseDownEvent, _, cx| {
                let waiting = this.waiting;
                let Some(editor) = this.editor.as_mut().filter(|_| !waiting) else { return };
                let (graph, band) = (editor.graph.get(), editor.effect.band(i));
                let level = if band.has_level() { band.level } else { 0. };
                let (x, y) = (graph.size.width * across(band.frequency), graph.size.height * down(level));
                editor.grabbed = Some((i, event.position - graph.origin - point(x, y)));
                cx.stop_propagation();
                cx.notify();
            });
            div()
                .id(("fx-point", i))
                .role(Role::Image)
                .aria_label(text)
                .test_support()
                .absolute()
                .left(relative(across(band.frequency)))
                .top(relative(down(level)))
                .ml(-POINT / 2.)
                .mt(-POINT / 2.)
                .size(POINT)
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(rgb(THUMB))
                .text_color(gpui_kit::black())
                .text_xs()
                .font_semibold()
                .cursor_grab()
                .hover(|this| this.border_2().border_color(gpui_kit::white()))
                .on_mouse_down(MouseButton::Left, grab)
                .child((i + 1).to_string())
        });
        let label = |text: &'static str| div().absolute().text_xs().text_color(cx.theme().muted_foreground).child(text);
        let levels = [(12., "+12 dB"), (6., "+6"), (0., "0"), (-6., "-6"), (-12., "-12")];
        let levels = levels.map(|(level, text)| label(text).left_0().top(relative(down(level))).mt(px(-8.)));
        let frequencies = [(20., "20 Hz"), (100., "100"), (1000., "1k"), (10000., "10k")];
        let frequencies = frequencies.map(|(at, text)| label(text).top_0().left(relative(across(at))));
        div()
            .v_flex()
            .child(
                div()
                    .flex()
                    .h(GRAPH_HEIGHT)
                    .child(div().relative().flex_none().w(px(48.)).h_full().children(levels))
                    .child(div().relative().flex_1().min_w_0().h_full().mr_3().child(canvas).children(points)),
            )
            .child(div().relative().h(px(18.)).ml(px(48.)).mr_3().children(frequencies))
    }

    /// The values of the bands, one column for each.
    fn bands(&self, editor: &Editor, cx: &Context<Self>) -> impl IntoElement + use<> {
        let fields = editor.effect.fields();
        let row = |row: usize| {
            let cells = (0..BANDS).map(|band| {
                let i = 4 * band + row;
                let label = format!("{} of band {}", fields[i].label, band + 1);
                let control = match &editor.knobs[i] {
                    _ if !editor.shows(i) => div().text_center().child("–").into_any_element(),
                    Knob::Shape(shape) => {
                        let shape = Select::new(shape).id(("fx-shape", band)).accessibility_label(label);
                        shape.small().disabled(self.waiting).into_any_element()
                    }
                    Knob::Number(number) => {
                        let number = NumberInput::new(number).stepper(false).small().accessibility_label(label);
                        let number = number.disabled(self.waiting);
                        div().id(("fx-number", i)).test_support().child(number).into_any_element()
                    }
                    _ => unreachable!("a band has no other knobs"),
                };
                div().flex_1().min_w(px(84.)).child(control)
            });
            let Field { label, explanation, unit, .. } = fields[row];
            let label = if unit.is_empty() { label.to_owned() } else { format!("{label} ({unit})") };
            let label = div().flex_none().w(px(170.)).child(label).child(note(explanation, cx));
            div().flex().items_center().gap_2().child(label).children(cells)
        };
        let numbers =
            (1..=BANDS).map(|band| div().flex_1().min_w(px(84.)).text_center().font_semibold().child(band.to_string()));
        let numbers = div().flex().gap_2().child(div().flex_none().w(px(170.)).child("Band")).children(numbers);
        let table = div().v_flex().gap_2().min_w(px(760.)).child(numbers).children((0..4).map(row));
        div().id("fx-bands").overflow_x_scroll().child(table)
    }
}

/// The frame around an item.
fn card(cx: &App) -> gpui_kit::Div {
    div().v_flex().flex_none().rounded_md().border_1().border_color(cx.theme().border).bg(cx.theme().secondary)
}

impl Render for FxPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = self.settings.read(cx);
        let mut names: Vec<_> =
            settings.effects.iter().filter(|(_, effect)| effect.kind.group() == self.group).collect();
        names.sort_by_cached_key(|(name, _)| name.to_lowercase());
        let new = self.editor.as_ref().filter(|editor| editor.task == Task::New);
        let empty = names.is_empty() && new.is_none();
        let items = names
            .into_iter()
            .enumerate()
            .map(|(i, (name, effect))| self.item(i, Some(name), settings.effect(name).unwrap_or(effect), cx));
        let new = new.map(|editor| self.item(usize::MAX, None, &editor.effect, cx));
        let title = self.group.title();
        let empty = empty.then(|| {
            let text = format!("Nothing here yet. Press \"Add {title}\" to make the first one.");
            div().py_8().child(status("fx-empty", text, cx.theme().muted_foreground))
        });
        let items: Vec<_> = new.into_iter().chain(items).collect();
        let list = div()
            .id("fx-list")
            .role(Role::List)
            .aria_label(title)
            .v_flex()
            .flex_1()
            .min_h_0()
            .px_4()
            .pb_4()
            .gap_3()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .children(items)
            .children(empty);
        div().id("fx-page").test_support().v_flex().size_full().child(self.head(cx)).child(list)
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
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AnyWindowHandle, TestAppContext, VisualTestContext};
    use std::path::PathBuf;
    use std::sync::Arc;

    struct Rig {
        fake: Arc<Fake>,
        window: AnyWindowHandle,
        path: PathBuf,
        page: Entity<FxPage>,
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            _ = std::fs::remove_file(&self.path);
        }
    }

    fn limiter(level: f32) -> Effect {
        Effect { values: vec![level], ..Effect::new(Type::Limiter) }
    }

    impl Rig {
        fn new(cx: &mut TestAppContext, name: &str, items: &[(&str, Effect)]) -> Self {
            let path = std::env::temp_dir().join(format!("vmr-page-{name}-{}.toml", std::process::id()));
            _ = std::fs::remove_file(&path);
            let mut settings = Settings::load(&path).unwrap();
            let items = items.iter().map(|(name, effect)| ((*name).to_owned(), effect.clone()));
            settings.change(|s| s.effects.extend(items)).unwrap();
            let fake = Arc::new(Fake::potato());
            let devices = Arc::new(FakeDevices::new(|_| String::new()));
            let window = open_with(cx, fake.clone(), devices, settings, 1300., 1400.);
            let shell = shell(cx, window);
            shell.update(cx, |shell, cx| shell.go(Page::SoundFx, cx));
            let page = shell.read_with(cx, |shell, _| shell.fx_page.clone());
            let rig = Self { fake, window, path, page };
            rig.wait(cx, 40);
            rig
        }

        /// Voicemeeter works on as well.
        fn wait(&self, cx: &mut TestAppContext, ms: u64) {
            for _ in 0..ms / 20 {
                self.fake.tick(20);
                advance(cx, 20);
            }
        }

        fn act<R>(&self, cx: &mut TestAppContext, action: impl FnOnce(&mut Window, &mut App) -> R) -> R {
            let result = cx.update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                action(window, cx)
            });
            self.wait(cx, 40);
            result.unwrap()
        }

        fn click(&self, cx: &mut TestAppContext, id: impl Into<gpui_kit::ElementId>) {
            self.act(cx, |w, cx| w.click(id, cx));
        }

        fn is_there(&self, cx: &mut TestAppContext, id: impl Into<gpui_kit::ElementId>) -> bool {
            self.act(cx, |w, _| w.try_find(id).is_some())
        }

        fn label(&self, cx: &mut TestAppContext, id: impl Into<gpui_kit::ElementId>) -> String {
            self.act(cx, |w, _| w.find(id).label().unwrap().to_owned())
        }

        fn group(&self, cx: &mut TestAppContext, group: Group) {
            let i = Group::ALL.iter().position(|one| *one == group).unwrap();
            self.click(cx, ("fx-kind", i));
        }

        fn type_name(&self, cx: &mut TestAppContext, name: &str) {
            self.act(cx, |w, cx| w.click("fx-name", cx));
            self.act(cx, |w, cx| w.press("ctrl-a", cx));
            self.act(cx, |w, cx| w.input(name, cx));
        }

        /// The names in the list.
        fn listed(&self, cx: &mut TestAppContext) -> Vec<String> {
            self.act(cx, |w, _| {
                let items = (0..200usize).map_while(|i| w.try_find(("fx-item", i)));
                items.map(|item| item.label().unwrap().to_owned()).collect()
            })
        }

        /// What is in the file.
        fn saved(&self) -> Settings {
            Settings::load(&self.path).unwrap()
        }

        /// Changes a value as its slider or field does it.
        fn set(&self, cx: &mut TestAppContext, i: usize, value: f32) {
            self.page.update(cx, |page, cx| page.set(i, value, cx));
            self.wait(cx, 40);
        }

        fn value(&self, cx: &mut TestAppContext, i: usize) -> f32 {
            self.page.read_with(cx, |page, _| page.editor.as_ref().unwrap().effect.values[i])
        }

        fn switch_on(&self, cx: &mut TestAppContext, line: Line, name: &str) {
            self.page.update(cx, |page, cx| {
                page.apply(cx, |settings, mixer| fx::switch_on(settings, mixer, line, name)).unwrap();
            });
            self.wait(cx, 500);
        }
    }

    #[gpui_kit::test]
    fn one_item_of_each_type_is_made_and_kept(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "each", &[]);
        let labels: Vec<_> = (0..7usize).map(|i| rig.label(cx, ("fx-kind", i))).collect();
        let expected = ["Effect", "Equalizer", "Noise Gate", "Noise Remover", "Compressor", "Limiter", "Voice Changer"];
        assert_eq!(labels, expected);
        for (n, kind) in Type::ALL.into_iter().enumerate() {
            let group = kind.group();
            rig.group(cx, group);
            let marked: Vec<_> = rig.act(cx, |w, _| (0..7usize).map(|i| w.find(("fx-kind", i)).checked()).collect());
            assert_eq!(marked, Group::ALL.map(|one| Some(one == group)));
            assert_eq!(rig.label(cx, "fx-add"), format!("Add {}", group.title()));
            // Every other one with the keyboard only.
            let keyboard = n % 2 == 1;
            let press = |cx: &mut TestAppContext, id: gpui_kit::ElementId| {
                rig.act(cx, |w, cx| if keyboard { press_on(w, id, "enter", cx) } else { w.click(id, cx) });
            };
            press(cx, "fx-add".into());
            let types: Vec<_> = group.types().collect();
            assert_eq!(rig.is_there(cx, ("fx-type", 0usize)), types.len() > 1, "{kind:?}");
            if types.len() > 1 {
                press(cx, ("fx-type", types.iter().position(|one| *one == kind).unwrap()).into());
            }
            // A new item leaves the sound as it is.
            let neutral = Effect::new(kind);
            rig.page.read_with(cx, |page, _| assert_eq!(page.editor.as_ref().unwrap().effect, neutral));
            // The field for the name has the focus. A press on enter saves.
            rig.act(cx, |w, cx| w.input(&format!("  My {}  ", kind.key()), cx));
            rig.act(cx, |w, cx| if keyboard { w.press("enter", cx) } else { w.click("fx-save", cx) });
            assert!(rig.listed(cx).contains(&format!("My {}", kind.key())), "{kind:?}");
            assert_eq!(rig.saved().effects[&format!("My {}", kind.key())], neutral);
        }
        assert_eq!((rig.saved().effects.len(), rig.fake.take_writes()), (12, vec![]));
    }

    #[gpui_kit::test]
    fn a_name_is_needed_and_must_be_free(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "name", &[("Clear voice", Effect::new(Type::Equalizer))]);
        rig.group(cx, Group::Limiter);
        rig.click(cx, "fx-add");
        let is_blocked = |cx: &mut TestAppContext| rig.act(cx, |w, _| w.find("fx-save").disabled()) == Some(true);
        assert!(is_blocked(cx));
        rig.act(cx, |w, cx| w.press("enter", cx));
        assert_eq!(rig.label(cx, "fx-wrong"), NAMELESS);
        rig.type_name(cx, " clear VOICE ");
        assert_eq!(rig.label(cx, "fx-wrong"), "There is already \"Clear voice\" under Equalizer.");
        assert!(is_blocked(cx));
        rig.type_name(cx, "Loud");
        assert!(!is_blocked(cx) && !rig.is_there(cx, "fx-wrong"));
        rig.click(cx, "fx-cancel");
        assert_eq!((rig.listed(cx).len(), rig.saved().effects.len()), (0, 1));
        assert!(rig.label(cx, "fx-empty").contains("Add Limiter"));
    }

    #[gpui_kit::test]
    fn a_failed_save_keeps_the_editor_open(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "failed", &[]);
        rig.group(cx, Group::Limiter);
        rig.click(cx, "fx-add");
        rig.type_name(cx, "Loud");
        let blocked = rig.path.with_extension("tmp");
        std::fs::create_dir(&blocked).unwrap();
        rig.click(cx, "fx-save");
        std::fs::remove_dir(&blocked).unwrap();
        assert!(rig.label(cx, "fx-wrong").contains("vmr-page-failed"));
        rig.click(cx, "fx-save");
        assert_eq!(rig.saved().effects.len(), 1);
    }

    #[gpui_kit::test]
    fn sliders_and_buttons_change_every_value(cx: &mut TestAppContext) {
        let items: Vec<_> = examples().into_iter().filter(|effect| effect.kind != Type::Equalizer).collect();
        let names: Vec<_> = (0..items.len()).map(|i| format!("Item {i}")).collect();
        let all: Vec<_> = names.iter().map(String::as_str).zip(items.iter().map(|e| Effect::new(e.kind))).collect();
        let rig = Rig::new(cx, "sliders", &all);
        for (name, example) in names.iter().zip(&items) {
            rig.group(cx, example.kind.group());
            let i = rig.listed(cx).iter().position(|listed| listed == name).unwrap();
            rig.click(cx, ("fx-edit", i));
            if example.detailed {
                rig.click(cx, "fx-details");
            }
            for (i, (field, value)) in example.fields().iter().zip(&example.values).enumerate() {
                if !field.choices.is_empty() {
                    rig.click(cx, ("fx-choice", 10 * i + *value as usize));
                    assert_eq!(rig.value(cx, i), *value, "{name} {}", field.key);
                    continue;
                }
                // To the right end.
                rig.act(cx, |w, cx| {
                    let bounds = w.find(("fx-slider", i)).bounds();
                    w.click_at(("fx-slider", i), point(bounds.size.width - px(1.), bounds.size.height / 2.), cx);
                });
                assert!((rig.value(cx, i) - field.max).abs() <= (field.max - field.min) / 50., "{name} {}", field.key);
            }
            let effect = rig.page.read_with(cx, |page, _| page.editor.as_ref().unwrap().effect.clone());
            rig.click(cx, "fx-save");
            assert_eq!(rig.saved().effects[name], effect);
        }
        assert_eq!(rig.fake.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn the_curve_and_the_numbers_move_together(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "curve", &[("Voice", Effect::new(Type::Equalizer))]);
        rig.group(cx, Group::Equalizer);
        rig.click(cx, ("fx-edit", 0usize));
        let center = |cx: &mut TestAppContext, i: usize| rig.act(cx, |w, _| w.find(("fx-point", i)).bounds().center());
        let text = |cx: &mut TestAppContext, i: usize| {
            rig.page.read_with(cx, |page, cx| match &page.editor.as_ref().unwrap().knobs[i] {
                Knob::Number(number) => number.read(cx).value().to_string(),
                _ => panic!("no number"),
            })
        };
        // To the right and up.
        let from = center(cx, 2);
        let to = from + point(px(120.), px(-40.));
        rig.act(cx, |w, cx| w.drag(from, to, cx));
        let (frequency, level) = (rig.value(cx, 9), rig.value(cx, 10));
        assert!(frequency > 1200. && (5. ..8.).contains(&level), "{frequency} {level}");
        assert_eq!((text(cx, 9), text(cx, 10)), (plain(frequency), plain(level)));
        let moved = center(cx, 2) - to;
        assert!(moved.x.abs() < px(2.) && moved.y.abs() < px(2.), "{moved:?}");
        // Far outside it stops at the end.
        rig.act(cx, |w, cx| w.drag(to, point(px(3000.), px(3000.)), cx));
        assert_eq!((rig.value(cx, 9), rig.value(cx, 10)), (20000., -12.));

        // Typing moves the point.
        let write = |cx: &mut TestAppContext, i: usize, text: &str| {
            rig.act(cx, |w, cx| w.click(("fx-number", i), cx));
            rig.act(cx, |w, cx| w.press("ctrl-a", cx));
            rig.act(cx, |w, cx| w.input(text, cx));
        };
        let before = center(cx, 0);
        write(cx, 1, "440");
        assert!(rig.value(cx, 1) == 440. && center(cx, 0).x > before.x);
        rig.act(cx, |w, cx| w.press("up", cx));
        assert_eq!((rig.value(cx, 1), text(cx, 1)), (462., "462".into()));
        // What is out of range is refused.
        write(cx, 1, "20001");
        assert_eq!(rig.value(cx, 1), 462.);
        assert_eq!(rig.label(cx, "fx-wrong"), "Frequency of band 1: a number from 20 to 20000.");
        assert_eq!(rig.act(cx, |w, _| w.find("fx-save").disabled()), Some(true));
        write(cx, 1, "80.5");
        assert_eq!(rig.value(cx, 1), 80.5);

        // Each value only for the shapes that use it.
        assert!(rig.is_there(cx, ("fx-number", 2usize)) && rig.is_there(cx, ("fx-number", 3usize)));
        rig.act(cx, |w, cx| w.within(("fx-shape", 0usize)).click("input", cx));
        for _ in 0..4 {
            rig.act(cx, |w, cx| w.press("down", cx));
        }
        rig.act(cx, |w, cx| w.press("enter", cx));
        assert_eq!(rig.value(cx, 0), 4.);
        assert!(!rig.is_there(cx, ("fx-number", 2usize)) && !rig.is_there(cx, ("fx-number", 3usize)));
        rig.click(cx, "fx-save");
        let band = rig.saved().effects["Voice"].band(0);
        assert_eq!((band.shape, band.frequency), (4, 80.5));
    }

    #[gpui_kit::test]
    fn unsaved_changes_are_asked_about(cx: &mut TestAppContext) {
        let items = [("A", limiter(-3.)), ("B", limiter(-6.)), ("C", Effect::new(Type::Compressor))];
        for (answer, saved) in [("save-changes", -5.), ("discard-changes", -3.), ("keep-editing", -3.)] {
            let rig = Rig::new(cx, answer, &items);
            let stays = answer == "keep-editing";
            // Another kind, another item, a new item, another page.
            for way in 0..4 {
                rig.group(cx, Group::Limiter);
                if rig.page.read_with(cx, |page, _| page.editor.is_none()) {
                    rig.click(cx, ("fx-edit", 0usize));
                }
                let go = |cx: &mut TestAppContext| match way {
                    0 => rig.group(cx, Group::Compressor),
                    1 => rig.click(cx, ("fx-edit", 1usize)),
                    2 => rig.click(cx, "fx-add"),
                    _ => rig.click(cx, "Mixer"),
                };
                let is_gone = |cx: &mut TestAppContext| {
                    let there = rig.is_there(cx, "fx-page");
                    !there
                        || rig.page.read_with(cx, |page, _| {
                            page.editor.as_ref().is_none_or(|editor| editor.task != Task::Edit("A".into()))
                        })
                };
                rig.set(cx, 0, -5.);
                if rig.saved().effects["A"] != limiter(-5.) {
                    go(cx);
                    assert!(!is_gone(cx) && rig.label(cx, "question").contains("\"A\""), "{way}");
                    rig.click(cx, answer);
                    rig.wait(cx, 400);
                    assert!(!rig.is_there(cx, "question"));
                    assert_eq!(is_gone(cx), !stays, "{answer} {way}");
                    assert_eq!(rig.saved().effects["A"], limiter(saved), "{answer} {way}");
                } else {
                    // Nothing has changed, so nothing is asked.
                    go(cx);
                    assert!(is_gone(cx), "{way}");
                }
                if !stays {
                    shell(cx, rig.window).update(cx, |shell, cx| shell.go(Page::SoundFx, cx));
                    rig.page.update(cx, |page, cx| page.close(cx));
                    rig.wait(cx, 40);
                }
            }
        }
    }

    #[gpui_kit::test]
    fn closing_the_window_asks_first(cx: &mut TestAppContext) {
        for (answer, level, closes) in
            [("save-changes", -5., true), ("discard-changes", -3., true), ("keep-editing", -5., false)]
        {
            let rig = Rig::new(cx, &format!("close-{answer}"), &[("A", limiter(-3.))]);
            rig.switch_on(cx, Line::Strip(0), "A");
            rig.group(cx, Group::Limiter);
            rig.click(cx, ("fx-edit", 0usize));
            let close = |cx: &mut TestAppContext| VisualTestContext::from_window(rig.window, cx).simulate_close();
            rig.set(cx, 0, -5.);
            assert_eq!(rig.fake.number("Strip[0].Limit"), -5.);
            assert!(!close(cx), "closed without a question");
            rig.click(cx, answer);
            rig.wait(cx, 600);
            assert_eq!(!cx.windows().contains(&rig.window), closes, "{answer}");
            assert_eq!(rig.fake.number("Strip[0].Limit"), level);
            if !closes {
                rig.set(cx, 0, -3.);
                assert!(close(cx), "asked without a change");
            }
        }
    }

    #[gpui_kit::test]
    fn closing_the_window_finishes_a_change(cx: &mut TestAppContext) {
        let loud = Effect { values: vec![12., 12., 12.], ..Effect::new(Type::Tone) };
        let rig = Rig::new(cx, "finishes", &[("Loud", loud)]);
        rig.page.update(cx, |page, cx| {
            page.apply(cx, |settings, mixer| fx::switch_on(settings, mixer, Line::Strip(5), "Loud")).unwrap();
        });
        rig.wait(cx, 60);
        assert!(rig.fake.number("Strip[5].EQGain1") < 12.);
        assert!(!VisualTestContext::from_window(rig.window, cx).simulate_close());
        rig.wait(cx, 1000);
        assert!(!cx.windows().contains(&rig.window));
        assert_eq!(rig.fake.number("Strip[5].EQGain1"), 12.);
    }

    #[gpui_kit::test]
    fn everything_is_explained(cx: &mut TestAppContext) {
        let mut items: Vec<_> = examples().into_iter().take(12).map(|effect| (effect.kind.key(), effect)).collect();
        items.push(("low", limiter(-30.)));
        items.push(("high", limiter(3.)));
        let rig = Rig::new(cx, "explained", &items);
        let has = |cx: &mut TestAppContext, text: &str| {
            let id = SharedString::from(text.to_owned());
            rig.act(cx, |w, _| !w.find_all(id).is_empty())
        };
        for kind in Type::ALL {
            rig.group(cx, kind.group());
            assert!(has(cx, kind.group().explanation()), "{kind:?}");
            let i = rig.listed(cx).iter().position(|name| name == kind.key()).unwrap();
            rig.click(cx, ("fx-edit", i));
            for note in kind.notes() {
                assert!(has(cx, note), "{note}");
            }
            for detailed in [false, true] {
                if detailed && fx::fields(kind, true) != fx::fields(kind, false) {
                    rig.click(cx, "fx-details");
                }
                for field in fx::fields(kind, detailed) {
                    assert!(!field.explanation.is_empty() && has(cx, field.explanation), "{kind:?} {}", field.key);
                }
            }
            assert!(has(cx, UNHEARD));
            rig.click(cx, "fx-cancel");
        }
        rig.group(cx, Group::Limiter);
        // In the order high, limiter, low.
        for (i, level) in [3., -12., -30.].into_iter().enumerate() {
            let effect = limiter(level);
            let places = rig.act(cx, |w, _| w.within(("fx-item", i)).find("fx-places").label().unwrap().to_owned());
            assert_eq!(places, format!("Can be used on {}", effect.places().join(", ")));
            assert_eq!(effect.place_note().is_some(), level != -12.);
            assert!(effect.place_note().is_none_or(|note| has(cx, note)));
        }
    }

    #[gpui_kit::test]
    fn details_start_where_the_amount_is(cx: &mut TestAppContext) {
        let gate = Effect { values: vec![3.], ..Effect::new(Type::NoiseGate) };
        let rig = Rig::new(cx, "details", &[("Quiet", gate.clone())]);
        rig.group(cx, Group::NoiseGate);
        rig.click(cx, ("fx-edit", 0usize));
        assert!(rig.is_there(cx, ("fx-slider", 0usize)) && !rig.is_there(cx, ("fx-slider", 1usize)));
        rig.click(cx, "fx-details");
        assert!(rig.is_there(cx, ("fx-slider", 5usize)));
        assert_eq!((rig.value(cx, 0), rig.value(cx, 4)), (-41., 170.));
        rig.click(cx, "fx-save");
        assert!(rig.saved().effects["Quiet"].detailed);
        rig.click(cx, ("fx-edit", 0usize));
        rig.click(cx, "fx-amount");
        rig.click(cx, "fx-cancel");
        assert!(rig.saved().effects["Quiet"].detailed);
    }

    #[gpui_kit::test]
    fn items_are_edited_renamed_and_deleted(cx: &mut TestAppContext) {
        let items =
            [("b", limiter(-3.)), ("A", limiter(-6.)), ("c", limiter(-9.)), ("Gate", Effect::new(Type::NoiseGate))];
        let rig = Rig::new(cx, "work", &items);
        rig.group(cx, Group::Limiter);
        assert_eq!(rig.listed(cx), ["A", "b", "c"]);
        rig.click(cx, ("fx-edit", 1usize));
        rig.set(cx, 0, -4.);
        rig.click(cx, "fx-cancel");
        assert_eq!(rig.saved().effects["b"], limiter(-3.));
        rig.act(cx, |w, cx| press_on(w, ("fx-edit", 1usize), "enter", cx));
        rig.set(cx, 0, -4.);
        rig.act(cx, |w, cx| press_on(w, "fx-save", "enter", cx));
        assert_eq!(rig.saved().effects["b"], limiter(-4.));

        rig.click(cx, ("fx-rename", 1usize));
        rig.type_name(cx, "GATE");
        assert!(rig.label(cx, "fx-wrong").contains("under Noise Gate"));
        // Only other capitals are fine.
        rig.type_name(cx, "B");
        rig.act(cx, |w, cx| w.press("enter", cx));
        assert_eq!(rig.listed(cx), ["A", "B", "c"]);
        rig.act(cx, |w, cx| press_on(w, ("fx-rename", 1usize), "enter", cx));
        rig.act(cx, |w, cx| w.press("ctrl-a", cx));
        rig.act(cx, |w, cx| w.input("Z", cx));
        rig.act(cx, |w, cx| press_on(w, "fx-save", "enter", cx));
        assert_eq!(
            (rig.listed(cx), &rig.saved().effects["Z"]),
            (vec!["A".into(), "c".into(), "Z".into()], &limiter(-4.))
        );

        rig.click(cx, ("fx-delete", 0usize));
        rig.click(cx, "keep");
        assert_eq!(rig.listed(cx).len(), 3);
        rig.act(cx, |w, cx| press_on(w, ("fx-delete", 0usize), "enter", cx));
        rig.act(cx, |w, cx| press_on(w, "delete", "enter", cx));
        rig.wait(cx, 400);
        assert_eq!(rig.listed(cx), ["c", "Z"]);
        assert_eq!(rig.act(cx, |w, _| w.find("fx-add").focused()), Some(true));
        assert_eq!((rig.saved().effects.len(), rig.fake.take_writes()), (3, vec![]));
    }

    #[gpui_kit::test]
    fn an_item_that_is_on_is_heard_while_it_is_edited(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "heard", &[("A", limiter(-3.))]);
        rig.fake.put_text("Strip[0].Label", "Mic");
        for line in [Line::Strip(0), Line::Bus(5), Line::Bus(1)] {
            rig.switch_on(cx, line, "A");
        }
        rig.fake.put("Bus[1].Limit", -8.);
        rig.wait(cx, 40);
        let limits = || ["Strip[0].Limit", "Bus[5].Limit", "Bus[1].Limit"].map(|name| rig.fake.number(name));
        rig.group(cx, Group::Limiter);
        assert_eq!(rig.label(cx, ("fx-uses", 0usize)), "On for: Mic (Hardware In 1); A2, changed in Voicemeeter; B1");
        rig.click(cx, ("fx-edit", 0usize));
        rig.set(cx, 0, -5.);
        assert_eq!(limits(), [-5., -5., -8.]);
        rig.click(cx, "fx-cancel");
        rig.wait(cx, 400);
        assert_eq!(limits(), [-3., -3., -8.]);

        // Too low for a bus: said before it is saved, then switched off there.
        rig.click(cx, ("fx-edit", 0usize));
        assert!(!rig.is_there(cx, "fx-unfit"));
        rig.set(cx, 0, -30.);
        assert!(rig.label(cx, "fx-unfit").contains("A2 and B1"));
        rig.click(cx, "fx-save");
        rig.wait(cx, 600);
        assert_eq!((limits(), &rig.saved().effects["A"]), ([-30., 12., -8.], &limiter(-30.)));
        assert_eq!(rig.label(cx, ("fx-uses", 0usize)), "On for: Mic (Hardware In 1)");

        // Deleting names the place, and brings back what was there.
        rig.click(cx, ("fx-delete", 0usize));
        assert!(rig.label(cx, "question").contains("Mic (Hardware In 1)"));
        rig.click(cx, "delete");
        rig.wait(cx, 600);
        assert_eq!((limits()[0], rig.listed(cx).len(), rig.saved().uses().count()), (12., 0, 0));
    }

    #[gpui_kit::test]
    fn an_item_that_is_on_is_not_deleted_without_voicemeeter(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "offline", &[("A", limiter(-3.))]);
        rig.switch_on(cx, Line::Bus(0), "A");
        rig.group(cx, Group::Limiter);
        rig.fake.state().online = false;
        rig.wait(cx, 100);
        rig.click(cx, ("fx-delete", 0usize));
        assert!(rig.label(cx, "question").contains("while Voicemeeter runs"));
        rig.click(cx, "understood");
        rig.wait(cx, 400);
        rig.click(cx, ("fx-edit", 0usize));
        rig.set(cx, 0, -30.);
        rig.click(cx, "fx-save");
        assert!(rig.label(cx, "fx-wrong").contains("must be switched off first"));
        // What still fits can be saved.
        rig.set(cx, 0, -7.);
        rig.click(cx, "fx-save");
        assert_eq!(rig.saved().effects["A"], limiter(-7.));
    }

    #[gpui_kit::test]
    fn a_refused_way_back_keeps_the_item(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "refused", &[("A", limiter(-3.))]);
        rig.switch_on(cx, Line::Bus(0), "A");
        rig.group(cx, Group::Limiter);
        rig.fake.state().refuse.insert("Bus[0].Limit".into());
        rig.click(cx, ("fx-delete", 0usize));
        rig.click(cx, "delete");
        rig.wait(cx, 600);
        assert!(rig.label(cx, "fx-error").contains("still on for A1"));
        assert_eq!((rig.listed(cx).len(), rig.saved().uses().count()), (1, 1));
    }
}
