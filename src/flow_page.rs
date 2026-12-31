//! The Audio Flow page: everything that plays sound from left to right, with a line for each route.

use crate::controls::{
    Dragged, METER, MUTED_TILE, THUMB, Tracks, message_page, show_volume, speaker, unavailable, volume_controls,
    volume_slider,
};
use crate::flow::{Answer, Flow, Id, Item, Route, Sounds, disconnect, loss, take_off, volume};
use crate::mixer::{Line, Mixer};
use crate::mixer_page::MixerPage;
use crate::outputs::program_icon;
use crate::programs::{self, Volume};
use crate::settings::{Settings, Words};
use crate::sources::Sources;
use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::slider::SliderState;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, WindowExt as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, Context, DismissEvent, DragMoveEvent, Entity, FocusHandle,
    Focusable as _, Hsla, KeyDownEvent, MouseButton, MouseDownEvent, PathBuilder, Pixels, Point, Role, ScrollHandle,
    SharedString, Window, anchored, canvas, deferred, div, fill, point, px, rgb, size,
};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// The sections share the width, with room for the lines between them.
const SECTION_WIDTH: Pixels = px(316.);
const NARROWEST: Pixels = px(220.);
const GAP: Pixels = px(70.);
/// Between the items and the edge of their section, for the scrollbar and the connectors.
const EDGE: Pixels = px(18.);
/// The same for all strips and buses, with room for the output device of A1-A5.
const LINE_HEIGHT: Pixels = px(83.);
/// How close to a line a click must be.
const NEAR: f32 = 6.;
/// An item that would be connected by letting go.
const TARGET: u32 = 0x363636;
/// How much is left of an item that is dimmed.
const DIM: f32 = 0.4;
/// The dots on a line that carries sound: how many, their size, how long one takes from end to end, and the time
/// between two pictures.
const DOTS: usize = 4;
const DOT: Pixels = px(6.);
const TRAVEL: Duration = Duration::from_secs(2);
const PICTURE: Duration = Duration::from_nanos(1_000_000_000 / 30);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Look {
    Usual,
    /// Selected, or on the path of the item under the mouse or with the focus.
    StandsOut,
    /// While another path stands out.
    Dim,
}

/// How an item is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mark {
    Usual,
    /// Beside the path that stands out, or no place for what is dragged.
    Dim,
    /// What is dragged can be dropped here.
    Accepts,
    /// It is held over this item, which accepts it.
    Target,
}

struct Drag {
    item: Id,
    /// The items as they were when the drag began, so that none moves away from the mouse.
    sections: [Vec<Item>; 4],
    /// The item of the next section under the mouse.
    target: Option<Id>,
    label: Entity<Dragged>,
}

/// The open list of a connector.
struct List {
    from: Id,
    menu: Entity<PopupMenu>,
    place: Point<Pixels>,
}

/// The item itself, and its connector.
struct Focus {
    item: FocusHandle,
    connector: FocusHandle,
}

/// What the page has drawn, for the lines.
#[derive(Default)]
struct Drawn {
    /// Each item, and the visible part of its section.
    places: HashMap<Id, (Bounds<Pixels>, Bounds<Pixels>)>,
    routes: Vec<(Route, Look)>,
}

/// The line of a route, from the right edge of one item to the left edge of another.
#[derive(Clone, Debug, PartialEq)]
struct Curve {
    route: Route,
    look: Look,
    from: Point<Pixels>,
    to: Point<Pixels>,
}

/// The lines. They lie over the page, so that it is not drawn again when only they change.
pub struct Lines(Rc<RefCell<Drawn>>);

impl Drawn {
    fn curves(&self) -> Vec<Curve> {
        let curve = |(route, look): &(Route, Look)| {
            let ((from, from_section), (to, to_section)) = (self.places.get(&route.from)?, self.places.get(&route.to)?);
            // An item that is scrolled out of sight has its lines end at the edge of its section.
            let height = |item: &Bounds<Pixels>, section: &Bounds<Pixels>| {
                item.center().y.clamp(section.top(), section.bottom().max(section.top()))
            };
            Some(Curve {
                route: route.clone(),
                look: *look,
                from: point(from.right(), height(from, from_section)),
                to: point(to.left(), height(to, to_section)),
            })
        };
        let mut curves: Vec<Curve> = self.routes.iter().filter_map(curve).collect();
        // Those that stand out lie over the others.
        curves.sort_by_key(|curve| curve.look == Look::StandsOut);
        curves
    }
}

impl Curve {
    /// Sideways, from each end to its control point.
    fn bend(&self) -> Point<Pixels> {
        point((self.to.x - self.from.x) / 2., px(0.))
    }

    /// The place on the curve at `t`, from 0 to 1.
    fn at(&self, t: f32) -> Point<Pixels> {
        let u = 1. - t;
        self.from * (u * u * u)
            + (self.from + self.bend()) * (3. * u * u * t)
            + (self.to - self.bend()) * (3. * u * t * t)
            + self.to * (t * t * t)
    }

    fn distance(&self, mouse: Point<Pixels>) -> f32 {
        const PARTS: usize = 32;
        let parts = (0..PARTS).map(|i| [i, i + 1].map(|i| self.at(i as f32 / PARTS as f32) - mouse));
        let distance = |[a, b]: [Point<Pixels>; 2]| {
            let (a, b) = ((f32::from(a.x), f32::from(a.y)), (f32::from(b.x), f32::from(b.y)));
            let part = (b.0 - a.0, b.1 - a.1);
            let length = part.0 * part.0 + part.1 * part.1;
            let t = if length > 0. { (-(a.0 * part.0 + a.1 * part.1) / length).clamp(0., 1.) } else { 0. };
            (a.0 + t * part.0).hypot(a.1 + t * part.1)
        };
        parts.map(distance).fold(f32::INFINITY, f32::min)
    }

    fn paint(&self, window: &mut Window, cx: &App) {
        let grey = cx.theme().muted_foreground;
        let (width, color): (_, Hsla) = match self.look {
            Look::Usual => (px(2.), grey.opacity(0.6)),
            Look::StandsOut => (px(3.), rgb(THUMB).into()),
            Look::Dim => (px(2.), grey.opacity(0.15)),
        };
        self.stroke(width, color, window);
    }

    fn stroke(&self, width: Pixels, color: Hsla, window: &mut Window) {
        let mut path = PathBuilder::stroke(width);
        if self.route.waiting {
            path = path.dash_array(&[px(8.), px(6.)]);
        }
        path.move_to(self.from);
        path.cubic_bezier_to(self.to, self.from + self.bend(), self.to - self.bend());
        match path.build() {
            Ok(path) => window.paint_path(path, color),
            Err(e) => log::error!("a line cannot be drawn: {e}"),
        }
    }
}

impl Render for Lines {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        // Asked for only while painting: by then the page below has noted its items.
        let paint = move |bounds, _, window: &mut Window, cx: &mut App| {
            let curves = this.read(cx).0.borrow().curves();
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                curves.iter().for_each(|curve| curve.paint(window, cx));
            });
        };
        let layer = div().id("flow-lines").test_support().absolute().inset_0();
        layer.child(canvas(|_, _, _| (), paint).size_full())
    }
}

/// Marks the lines that carry sound: with dots that move along them, or in green if Windows shows no animations.
/// A layer of its own, drawn less often than the bars and more often than the lines.
pub struct Dots {
    drawn: Rc<RefCell<Drawn>>,
    mixer: Entity<Mixer>,
    sources: Entity<Sources>,
    sounds: Sounds,
    start: Instant,
    /// When the next picture is due.
    next: Instant,
}

impl Dots {
    /// Takes over how loud applications and microphones are.
    pub fn hear(&mut self, peaks: HashMap<programs::Item, f32>) {
        self.sounds.hear(peaks);
    }

    /// Call every 20 ms. Draws only while a line carries sound and the page can be seen.
    pub fn step(&mut self, is_seen: bool, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        if !is_seen {
            if !self.sounds.is_silent() {
                self.sounds = Sounds::default();
                cx.notify();
            }
            return;
        }
        let drawn = self.drawn.borrow();
        let routes: Vec<Route> = drawn.routes.iter().map(|(route, _)| route.clone()).collect();
        let changed = self.sounds.listen(&routes, self.mixer.read(cx), self.sources.read(cx), now);
        if changed || (!self.sounds.is_silent() && !cx.reduce_motion() && now >= self.next) {
            // Keeps the pace although steps are not a multiple of it.
            self.next = (self.next + PICTURE).max(now);
            cx.notify();
        }
    }

    fn curves(&self) -> Vec<Curve> {
        let mut curves = self.drawn.borrow().curves();
        curves.retain(|curve| self.sounds.carries(&curve.route));
        curves
    }

    /// How far each dot is on its line, from 0 to 1.
    fn places(&self, now: Instant) -> [f32; DOTS] {
        let first = (now - self.start).as_secs_f64() / TRAVEL.as_secs_f64();
        std::array::from_fn(|i| (first + i as f64 / DOTS as f64).fract() as f32)
    }
}

impl Render for Dots {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        // Asked for only while painting: by then the page below has noted its items.
        let paint = move |bounds, _, window: &mut Window, cx: &mut App| {
            let this = this.read(cx);
            let (curves, places) = (this.curves(), this.places(cx.background_executor().now()));
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                for curve in &curves {
                    let color = rgb(METER).opacity(if curve.look == Look::Dim { DIM } else { 1. });
                    if cx.reduce_motion() {
                        curve.stroke(px(4.), color.into(), window);
                        continue;
                    }
                    for place in places {
                        let dot = Bounds::centered_at(curve.at(place), size(DOT, DOT));
                        window.paint_quad(fill(dot, color).corner_radii(DOT / 2.));
                    }
                }
            });
        };
        canvas(|_, _, _| (), paint).size_full()
    }
}

pub struct FlowPage {
    mixer: Entity<Mixer>,
    settings: Entity<Settings>,
    sources: Entity<Sources>,
    /// Draws the strips and buses here too, and opens their windows.
    mixer_page: Entity<MixerPage>,
    lists: [ScrollHandle; 4],
    /// Sideways, in a small window.
    across: ScrollHandle,
    focus: HashMap<Id, Focus>,
    /// The item under the mouse.
    pointed: Option<Id>,
    drag: Option<Drag>,
    list: Option<List>,
    /// The two ends of the selected line.
    selected: Option<(Id, Id)>,
    line_focus: FocusHandle,
    /// The sliders of the applications and devices.
    volumes: HashMap<Id, Entity<SliderState>>,
    /// Where the sliders are, for their bars.
    tracks: Tracks,
    drawn: Rc<RefCell<Drawn>>,
}

impl FlowPage {
    pub fn new(
        mixer: Entity<Mixer>,
        settings: Entity<Settings>,
        sources: Entity<Sources>,
        mixer_page: Entity<MixerPage>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&mixer, |_, _, cx| cx.notify()).detach();
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        cx.observe(&sources, |_, _, cx| cx.notify()).detach();
        // It keeps the formats.
        cx.observe(&mixer_page, |_, _, cx| cx.notify()).detach();
        let tracks = mixer_page.read(cx).tracks();
        Self {
            mixer,
            settings,
            sources,
            mixer_page,
            lists: std::array::from_fn(|_| ScrollHandle::new()),
            across: ScrollHandle::new(),
            focus: HashMap::new(),
            pointed: None,
            drag: None,
            list: None,
            selected: None,
            line_focus: cx.focus_handle(),
            volumes: HashMap::new(),
            tracks,
            drawn: Rc::default(),
        }
    }

    pub fn lines(&self) -> Lines {
        Lines(self.drawn.clone())
    }

    pub fn dots(&self, cx: &App) -> Dots {
        let start = cx.background_executor().now();
        Dots {
            drawn: self.drawn.clone(),
            mixer: self.mixer.clone(),
            sources: self.sources.clone(),
            sounds: Sounds::default(),
            start,
            next: start,
        }
    }

    fn flow(&self, cx: &App) -> Flow {
        let mut flow = Flow::new(self.mixer.read(cx), self.sources.read(cx), self.settings.read(cx));
        if let Some(drag) = &self.drag {
            flow.sections = drag.sections.clone();
            let is_shown = |id: &Id| drag.sections.iter().flatten().any(|item| item.id == *id);
            flow.routes.retain(|route| is_shown(&route.from) && is_shown(&route.to));
        }
        flow
    }

    fn check(&self, flow: &Flow, from: &Id, to: &Id, cx: &App) -> Answer {
        flow.check(from, to, self.mixer.read(cx), self.sources.read(cx), self.settings.read(cx))
    }

    fn check_removal(&self, flow: &Flow, from: &Id, to: &Id, cx: &App) -> Answer {
        flow.check_removal(from, to, self.mixer.read(cx), self.sources.read(cx), self.settings.read(cx))
    }

    /// Connects two items, or removes the line between them.
    fn change(&self, from: &Id, to: &Id, remove: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (flow, now) = (self.flow(cx), cx.background_executor().now());
        let change = if remove { Flow::remove } else { Flow::connect };
        let done = self.settings.update(cx, |settings, cx| {
            cx.notify();
            self.sources.update(cx, |sources, cx| {
                cx.notify();
                self.mixer.update(cx, |mixer, cx| {
                    cx.notify();
                    change(&flow, (from, to), mixer, sources, settings, now)
                })
            })
        });
        if let Err(e) = done {
            let (from, to) = (flow.title(from), flow.title(to));
            let text = if remove {
                format!("The line from {from} to {to} cannot be removed: {e}")
            } else {
                format!("{from} cannot be connected to {to}: {e}")
            };
            log::error!("{text}");
            window.push_notification(Notification::error(text), cx);
        }
    }

    fn drag_started(&mut self, item: Id, label: Entity<Dragged>, cx: &mut Context<Self>) {
        self.drag = Some(Drag { item, sections: self.flow(cx).sections, target: None, label });
        self.list = None;
        self.selected = None;
        cx.notify();
    }

    /// Selects the line at the mouse. A press on an item has given it the focus before.
    fn pressed(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = None;
        cx.notify();
        if window.default_prevented() {
            return;
        }
        let curves = self.drawn.borrow().curves();
        let near = curves.into_iter().map(|curve| (curve.distance(event.position), curve.route));
        match near.min_by(|a, b| a.0.total_cmp(&b.0)).filter(|(distance, _)| *distance <= NEAR) {
            Some((_, route)) => {
                self.selected = Some((route.from, route.to));
                self.line_focus.focus(window, cx);
            }
            None => window.blur(cx),
        }
    }

    fn remove_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((from, to)) = self.selected.clone() else { return };
        // The reason is beside the line.
        if self.check_removal(&self.flow(cx), &from, &to, cx).is_ok() {
            self.change(&from, &to, true, window, cx);
            self.selected = None;
            window.blur(cx);
        }
        cx.notify();
    }

    /// The button in the middle of the selected line, and what else is lost with it.
    fn remover(&self, flow: &Flow, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let (from, to) = self.selected.clone()?;
        let answer = self.check_removal(flow, &from, &to, cx);
        let possible = answer.is_ok();
        let note = answer.unwrap_or_else(Some).map(SharedString::from);
        let name = format!("The line from {} to {}", flow.title(&from), flow.title(&to));
        let label = [Some(name), note.as_ref().map(|note| note.to_string())].into_iter().flatten();
        let button = Button::new("remove-line").ghost().xsmall().icon(IconName::X).label("Remove");
        let button = button.on_click(cx.listener(|this, _, window, cx| this.remove_selected(window, cx)));
        let keys = cx.listener(|this, event: &KeyDownEvent, window, cx| match event.keystroke.key.as_str() {
            "delete" => this.remove_selected(window, cx),
            "escape" => {
                this.selected = None;
                window.blur(cx);
                cx.notify();
            }
            _ => {}
        });
        let panel = div()
            .id("selected-line")
            .role(Role::Group)
            .aria_label(label.collect::<Vec<_>>().join(". "))
            .test_support()
            .track_focus(&self.line_focus)
            .on_key_down(keys)
            .occlude()
            .v_flex()
            .items_center()
            .p_1()
            .rounded_md()
            .border_1()
            .border_color(rgb(THUMB))
            .bg(cx.theme().secondary)
            .text_xs()
            .when(possible, |this| this.child(button))
            // Hardly wider than the space between two sections, so that both names stay readable.
            .children(note.map(|note| div().w(px(130.)).text_center().child(note)));
        let mut panel = panel.into_any_element();
        let drawn = self.drawn.clone();
        // By now the page has noted its items.
        let place = move |_, window: &mut Window, cx: &mut App| {
            let curves = drawn.borrow().curves();
            let curve = curves.iter().find(|curve| (&curve.route.from, &curve.route.to) == (&from, &to))?;
            let size = panel.layout_as_root(AvailableSpace::min_size(), window, cx);
            panel.prepaint_at(curve.at(0.5) - point(size.width / 2., size.height / 2.), window, cx);
            Some(panel)
        };
        let paint = |_, panel: Option<AnyElement>, window: &mut Window, cx: &mut App| {
            panel.into_iter().for_each(|mut panel| panel.paint(window, cx));
        };
        Some(deferred(canvas(place, paint)))
    }

    fn drag_moved(&mut self, event: &DragMoveEvent<Id>, _: &mut Window, cx: &mut Context<Self>) {
        let mouse = event.event.position;
        let flow = self.flow(cx);
        let Some(drag) = &self.drag else { return };
        let is_under_mouse = |id: &Id| {
            let place = self.drawn.borrow().places.get(id).copied();
            place.is_some_and(|(item, section)| item.contains(&mouse) && section.contains(&mouse))
        };
        let target = event.bounds.contains(&mouse).then(|| flow.next(&drag.item)).into_iter().flatten();
        let target = target.map(|item| &item.id).find(|id| is_under_mouse(id)).cloned();
        if drag.target == target {
            return;
        }
        let answer = target.as_ref().map(|target| self.check(&flow, &drag.item, target, cx));
        let note = answer.and_then(|answer| answer.unwrap_or_else(Some)).map(SharedString::from);
        drag.label.update(cx, |label, cx| {
            label.note = note;
            cx.notify();
        });
        self.drag.as_mut().unwrap().target = target;
        cx.notify();
    }

    fn dropped(&mut self, from: &Id, window: &mut Window, cx: &mut Context<Self>) {
        let Some(to) = self.drag.as_ref().and_then(|drag| drag.target.clone()) else { return };
        // The reason was shown before.
        if self.check(&self.flow(cx), from, &to, cx).is_ok() {
            self.change(from, &to, false, window, cx);
        }
        self.drag = None;
        cx.notify();
    }

    /// The next section as a list, for connecting without dragging.
    fn open_list(&mut self, from: Id, window: &mut Window, cx: &mut Context<Self>) {
        let Some((item, _)) = self.drawn.borrow().places.get(&from).copied() else { return };
        let flow = self.flow(cx);
        let rows = flow.next(&from).iter().map(|item| {
            let (to, connected) = (item.id.clone(), flow.connects(&from, &item.id));
            let check = if connected { Self::check_removal } else { Self::check };
            let answer = check(self, &flow, &from, &to, cx);
            let possible = answer.is_ok();
            let note = match answer {
                answer if !connected => answer.unwrap_or_else(Some),
                Ok(None) => Some("Connected".into()),
                Ok(Some(note)) => Some(format!("Connected. Choose to remove. {note}")),
                Err(reason) => Some(format!("Connected. {reason}")),
            };
            let label = [flow.title(&to)].into_iter().chain(note).collect::<Vec<_>>().join(" · ");
            let (this, from) = (cx.weak_entity(), from.clone());
            let row = PopupMenuItem::new(label).disabled(!possible);
            // Not `checked`: the list would open on that row, and Enter held too long would remove the line.
            let row = if connected { row.icon(IconName::Check) } else { row };
            row.on_click(move |_, window, cx| {
                this.update(cx, |this, cx| this.change(&from, &to, connected, window, cx)).ok();
            })
        });
        let rows: Vec<_> = rows.collect();
        let title = format!("Connect {} to", flow.title(&from));
        let menu = PopupMenu::build(window, cx, |menu, _, _| {
            let menu = menu.accessibility_label(title.clone()).max_w(px(560.)).scrollable(true).label(title);
            if rows.is_empty() {
                return menu.label("No output device is on this page yet");
            }
            rows.into_iter().fold(menu, PopupMenu::item)
        });
        menu.focus_handle(cx).focus(window, cx);
        cx.subscribe_in(&menu, window, |this, menu, _: &DismissEvent, window, cx| {
            let Some(list) = this.list.take_if(|list| list.menu == *menu) else { return };
            if menu.focus_handle(cx).contains_focused(window, cx)
                && let Some(focus) = this.focus.get(&list.from)
            {
                focus.connector.focus(window, cx);
            }
            cx.notify();
        })
        .detach();
        self.selected = None;
        self.list = Some(List { from, menu, place: point(item.right() + px(8.), item.center().y) });
        cx.notify();
    }

    /// Keeps the focus handles of each item. In the strips and buses, the name can be reached with the Tab key already.
    fn update_focus(&mut self, flow: &Flow, cx: &mut Context<Self>) {
        let items: HashSet<&Id> = flow.sections.iter().flatten().map(|item| &item.id).collect();
        self.focus.retain(|id, _| items.contains(id));
        for id in items {
            self.focus.entry(id.clone()).or_insert_with(|| {
                let stop = || cx.focus_handle().tab_stop(true).tab_index(0);
                let item = if matches!(id, Id::Line(_)) { cx.focus_handle() } else { stop() };
                Focus { item, connector: stop() }
            });
        }
        self.pointed.take_if(|id| !self.focus.contains_key(id));
        self.list.take_if(|list| !self.focus.contains_key(&list.from));
    }

    fn volume(&self, id: &Id, cx: &App) -> Result<(Vec<programs::Item>, Volume), &'static str> {
        volume(id, self.mixer.read(cx), self.sources.read(cx))
    }

    /// Changes the volume or mute of an application or a device, on all its devices.
    fn change_volume(&self, id: &Id, cx: &mut Context<Self>, change: impl Fn(&mut Sources, programs::Item, Instant)) {
        let Ok((items, _)) = self.volume(id, cx) else { return };
        let now = cx.background_executor().now();
        self.sources.update(cx, |sources, cx| {
            items.into_iter().for_each(|item| change(sources, item, now));
            cx.notify();
        });
    }

    /// Creates the sliders and moves them to the volumes Windows reports.
    fn update_volumes(&mut self, flow: &Flow, window: &mut Window, cx: &mut Context<Self>) {
        self.volumes.retain(|id, _| self.focus.contains_key(id));
        for id in flow.sections.iter().flatten().map(|item| &item.id) {
            let Ok((_, volume)) = self.volume(id, cx) else { continue };
            let slider = self.volumes.entry(id.clone()).or_insert_with(|| {
                let id = id.clone();
                volume_slider(cx, move |this: &mut Self, level, cx| {
                    this.change_volume(&id, cx, |sources, item, now| sources.set_level(item, level, now));
                })
            });
            show_volume(slider, volume, window, cx);
        }
    }

    /// The mute button and slider of an application or a device, or why it has none.
    fn volume_row(&self, index: usize, item: &Item, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        // A press on them must not begin to drag the item.
        let row = div().h_flex().w_full().gap_1().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        match self.volume(&item.id, cx) {
            Ok((items, volume)) => {
                let (slider, button) = (self.volumes.get(&item.id), ("flow-mute", index));
                let (button, slider, percent) =
                    volume_controls(&self.tracks, slider, button, &item.title, items, volume, cx);
                let id = item.id.clone();
                let button = button.on_click(cx.listener(move |this, _, _, cx| {
                    this.change_volume(&id, cx, |sources, item, now| sources.set_mute(item, !volume.mute, now));
                }));
                row.child(button).child(div().flex_1().min_w_0().px_1().children(slider)).child(percent)
            }
            Err(reason) => {
                let button = speaker(("flow-mute", index), true, cx).disabled(true);
                let button = button.accessibility_label(format!("Mute {}", item.title));
                let reason = div()
                    .id(("no-volume", index))
                    .role(Role::Label)
                    .aria_label(reason)
                    .aria_value(reason)
                    .test_support()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(reason)
                    .tooltip(move |window, cx| Tooltip::new(reason).build(window, cx));
                row.child(button).child(reason)
            }
        }
    }

    /// A small × that takes an item off the page. If a strip or bus uses it, that ends.
    fn remover_of(&self, index: usize, item: &Item, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let id = item.id.clone();
        let loss = loss(&id, self.mixer.read(cx), self.sources.read(cx));
        let text = |what: String| [Some(what), loss.clone()].into_iter().flatten().collect::<Vec<_>>().join(". ");
        Button::new(("take-off", index))
            .ghost()
            .xsmall()
            .icon(IconName::Close)
            .accessibility_label(text(format!("Take {} off the page", item.title)))
            .tooltip(text("Take off the page".into()))
            .on_click(cx.listener(move |this, _, window, cx| {
                let saved = this.settings.update(cx, |settings, cx| {
                    cx.notify();
                    take_off(&id, settings)
                });
                if let Err(error) = saved {
                    return window.push_notification(Notification::error(error), cx);
                }
                this.mixer.update(cx, |mixer, cx| {
                    disconnect(&id, mixer);
                    cx.notify();
                });
            }))
    }

    /// Icon, name, note and volume of an application or a device.
    fn source_or_device(&self, index: usize, item: &Item, tooltip: SharedString, cx: &mut Context<Self>) -> AnyElement {
        let grey = cx.theme().muted_foreground;
        let icon = |name| Icon::new(name).small().text_color(grey).into_any_element();
        let icon = match &item.id {
            Id::Program(program) => program_icon(self.sources.read(cx).icon(program), cx),
            Id::Input(..) | Id::Asio(_) => icon(IconName::Mic),
            _ => icon(IconName::Volume2),
        };
        let small = |text| div().flex_none().text_xs().text_color(grey).child(text).into_any_element();
        let note =
            item.note.map(|note| if note == "Unavailable" { unavailable(cx).into_any_element() } else { small(note) });
        // The tooltip only here: it would cover the slider.
        let name = div()
            .id(("flow-name", index))
            .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
            .h_flex()
            .w_full()
            .h(px(28.))
            .px_1()
            .gap_2()
            .child(icon)
            .child(div().flex_1().min_w_0().truncate().text_sm().child(item.title.clone()))
            .children(item.kind.map(small))
            .children(note)
            .children(item.removable.then(|| self.remover_of(index, item, cx)));
        div().v_flex().w_full().py_1().px_2().child(name).child(self.volume_row(index, item, cx)).into_any_element()
    }

    /// The same as its heading on the Mixer page.
    fn strip_or_bus(&self, line: Line, cx: &mut Context<Self>) -> AnyElement {
        self.mixer_page.update(cx, |page, cx| {
            // That of a bus is part of its name.
            let icon = if matches!(line, Line::Strip(_)) { page.icon(line, cx) } else { None };
            let controls = page.controls(line, cx).into_any_element();
            div()
                .h_flex()
                .w_full()
                .min_h(LINE_HEIGHT)
                .py_0p5()
                .px_1()
                .children(icon)
                .child(div().flex_1().min_w_0().child(page.name_and_position(line, Some(controls), cx)))
                .into_any_element()
        })
    }

    fn item(
        &self,
        section: usize,
        i: usize,
        item: &Item,
        mark: Mark,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let index = section * 100 + i;
        let mixer = self.mixer.read(cx);
        let muted = match item.id {
            Id::Line(Line::Strip(i)) => mixer.strip(i).mute,
            Id::Line(Line::Bus(i)) => mixer.bus(i).mute,
            _ => self.volume(&item.id, cx).is_ok_and(|(_, volume)| volume.mute),
        };
        let (id, drawn, list) = (item.id.clone(), self.drawn.clone(), self.lists[section].clone());
        let note_place = move |bounds, _: &mut Window, _: &mut App| {
            drawn.borrow_mut().places.insert(id, (bounds, list.bounds()));
        };
        // Its sliders have been painted by then. Their bars lie over the page and are not dimmed with the item.
        let (tracks, opacity) = (self.tracks.clone(), if mark == Mark::Dim { DIM } else { 1. });
        let dim_bars = move |bounds: Bounds<Pixels>, _, _: &mut Window, _: &mut App| {
            let mut tracks = tracks.borrow_mut();
            let own = tracks.iter_mut().filter(|track| bounds.contains(&track.bounds.origin));
            own.for_each(|track| track.opacity = opacity);
        };
        let label =
            [Some(item.title.as_str()), item.kind, item.note].into_iter().flatten().collect::<Vec<_>>().join(", ");
        let label = SharedString::from(label);
        let content = match item.id {
            Id::Line(line) => self.strip_or_bus(line, cx),
            _ => self.source_or_device(index, item, label.clone(), cx),
        };
        let id = item.id.clone();
        let (page, title) = (cx.entity(), SharedString::from(item.title.clone()));
        let start = move |id: &Id, mouse, _: &mut Window, cx: &mut App| {
            let label = cx.new(|_| Dragged::new(title.clone(), mouse));
            page.update(cx, |page, cx| page.drag_started(id.clone(), label.clone(), cx));
            label
        };
        div()
            .id(("flow-item", index))
            .role(Role::Group)
            .aria_label(label)
            .test_support()
            .track_focus(&self.focus[&item.id].item)
            .relative()
            .flex_none()
            .rounded_md()
            .border_1()
            .border_color(match mark {
                Mark::Usual | Mark::Dim => cx.theme().border,
                Mark::Accepts | Mark::Target => rgb(THUMB).into(),
            })
            .bg(match mark {
                Mark::Target => rgb(TARGET).into(),
                _ if muted => rgb(MUTED_TILE).into(),
                _ => cx.theme().secondary,
            })
            .focus_visible(|style| style.border_color(cx.theme().ring))
            .hover(|style| style.border_color(rgb(THUMB)))
            .when(mark == Mark::Dim, |this| this.opacity(DIM))
            .when(section < 3, |this| this.cursor_grab().on_drag(item.id.clone(), start))
            .on_hover(cx.listener(move |this, inside: &bool, _, cx| {
                if *inside {
                    this.pointed = Some(id.clone());
                } else {
                    this.pointed.take_if(|pointed| *pointed == id);
                }
                cx.notify();
            }))
            .child(content)
            .child(canvas(note_place, dim_bars).absolute().inset_0())
            .when(section < 3, |this| this.child(self.connector(index, item, cx)))
    }

    /// A dot at the right edge of an item, where its lines begin.
    fn connector(&self, index: usize, item: &Item, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let id = item.id.clone();
        let dot = div().size(px(10.)).rounded_full().border_2().border_color(rgb(THUMB)).bg(cx.theme().background);
        let button = Button::new(("connect", index))
            .ghost()
            .w(px(16.))
            .h(px(24.))
            .p_0()
            .track_focus(&self.focus[&id].connector)
            .accessibility_label(format!("Connect {}", item.title))
            .tooltip("Drag to connect, or click for a list")
            .child(dot)
            .on_click(cx.listener(move |this, _, window, cx| {
                if !cx.has_active_drag() {
                    this.open_list(id.clone(), window, cx);
                }
            }));
        div().absolute().top_0().bottom_0().right(px(-8.)).flex().items_center().child(button)
    }

    /// How to draw an item. `path` is what stands out while nothing is dragged.
    fn mark(&self, flow: &Flow, id: &Id, path: Option<&HashSet<Id>>, cx: &App) -> Mark {
        let Some(drag) = &self.drag else {
            return if path.is_some_and(|path| !path.contains(id)) { Mark::Dim } else { Mark::Usual };
        };
        if drag.item == *id {
            return Mark::Usual;
        }
        let is_next = flow.next(&drag.item).iter().any(|item| item.id == *id);
        if !is_next || self.check(flow, &drag.item, id, cx).is_err() {
            return Mark::Dim;
        }
        if drag.target.as_ref() == Some(id) { Mark::Target } else { Mark::Accepts }
    }

    fn section(
        &self,
        i: usize,
        title: String,
        flow: &Flow,
        path: Option<&HashSet<Id>>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let items = flow.sections[i].iter().enumerate();
        let items: Vec<_> =
            items.map(|(n, item)| self.item(i, n, item, self.mark(flow, &item.id, path, cx), cx)).collect();
        let list = div()
            .id(("flow-list", i))
            .size_full()
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&self.lists[i])
            .child(div().v_flex().gap_1p5().px(EDGE).pb_0p5().children(items));
        div()
            .id(("flow-section", i))
            .role(Role::Group)
            .aria_label(title.clone())
            .test_support()
            .v_flex()
            .flex_1()
            .min_w(NARROWEST)
            .max_w(SECTION_WIDTH + EDGE * 2.)
            .h_full()
            .child(div().flex_none().px(EDGE).py_2().truncate().font_semibold().child(title))
            .child(div().relative().flex_1().min_h_0().vertical_scrollbar(&self.lists[i]).child(list))
    }
}

/// The words are for one strip or bus. How the user's own word looks for several is not known.
fn titles(words: &Words) -> [String; 4] {
    let usual = Words::default();
    let several = |word: &str, usual: &str, several: &str| if word == usual { several.into() } else { word.to_owned() };
    [
        "Hardware Mic and Applications".into(),
        format!("Inputs ({})", several(&words.strip, &usual.strip, "Strips")),
        format!("Outputs ({})", several(&words.bus, &usual.bus, "Buses")),
        "Hardware Output Devices".into(),
    ]
}

impl Render for FlowPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        *self.drawn.borrow_mut() = Drawn::default();
        self.tracks.borrow_mut().clear();
        if let Some(message) = message_page(self.mixer.read(cx)) {
            self.list = None;
            self.selected = None;
            if self.drag.take().is_some() {
                cx.stop_active_drag(window);
            }
            return message;
        }
        if !cx.has_active_drag() {
            self.drag = None;
        }
        let flow = self.flow(cx);
        self.update_focus(&flow, cx);
        self.update_volumes(&flow, window, cx);
        self.selected.take_if(|(from, to)| !flow.connects(from, to));
        let focused = || self.focus.iter().find(|(_, focus)| focus.item.contains_focused(window, cx)).map(|(id, _)| id);
        let listed = self.list.as_ref().map(|list| &list.from);
        let path = listed.or(self.pointed.as_ref()).or_else(focused).filter(|_| self.drag.is_none());
        let ends = self.selected.clone().map(|(from, to)| [from, to].into());
        let path = ends.or_else(|| path.map(|id| flow.path(id)));
        let look = |route: &Route| match &path {
            None => Look::Usual,
            Some(path) if path.contains(&route.from) && path.contains(&route.to) => Look::StandsOut,
            Some(_) => Look::Dim,
        };
        self.drawn.borrow_mut().routes = flow.routes.iter().map(|route| (route.clone(), look(route))).collect();
        let titles = titles(&self.settings.read(cx).words);
        let sections: Vec<_> =
            titles.into_iter().enumerate().map(|(i, title)| self.section(i, title, &flow, path.as_ref(), cx)).collect();
        let page = div()
            .id("flow")
            .size_full()
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&self.across)
            .on_drag_move(cx.listener(Self::drag_moved))
            .on_drop(cx.listener(Self::dropped))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::pressed))
            .child(
                div().flex().justify_between().gap(GAP).h_full().min_w(NARROWEST * 4. + GAP * 3.).children(sections),
            );
        let list = self.list.as_ref().map(|list| {
            deferred(anchored().position(list.place).snap_to_window_with_margin(px(8.)).child(list.menu.clone()))
        });
        let page = div().relative().flex_1().min_h_0().w_full().horizontal_scrollbar(&self.across).child(page);
        let add = |id, label| Button::new(id).outline().small().icon(IconName::Plus).label(label);
        let add_source = add("add-source", "Add application or device")
            .on_click(cx.listener(|this, _, _, cx| this.mixer_page.update(cx, |page, cx| page.add_sources(cx))));
        let add_output = add("add-output", "Add Output")
            .on_click(cx.listener(|this, _, _, cx| this.mixer_page.update(cx, |page, cx| page.add_outputs(cx))));
        let bar = div().flex_none().h_flex().justify_between().px(EDGE).pt_2().child(add_source).child(add_output);
        let page = div().relative().size_full().v_flex().child(bar).child(page);
        page.children(list).children(self.remover(&flow, cx)).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Page;
    use crate::app::tests::{advance, open_with_programs, press_on, shell};
    use crate::device_names::{DeviceNames as _, fake::Fake as FakeDevices, original_name};
    use crate::programs::{Item, fake::Fake as FakePrograms};
    use crate::remote::{Kind, Output, Stage, fake::Fake};
    use crate::settings::Application;
    use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
    use gpui_kit::{
        AnyWindowHandle, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, ScrollDelta, TestAppContext, size,
    };
    use std::sync::Arc;
    use std::sync::atomic::Ordering;

    struct Rig {
        voicemeeter: Arc<Fake>,
        programs: Arc<FakePrograms>,
        devices: Arc<FakeDevices>,
        window: AnyWindowHandle,
    }

    impl Rig {
        /// A microphone and talk.exe go through strip 1 to A1, B1 and the speakers. game.exe goes to strip 8, which
        /// is sent to A1 as well.
        fn new(cx: &mut TestAppContext, width: f32, height: f32) -> Self {
            Self::with(cx, width, height, Settings::default())
        }

        fn with(cx: &mut TestAppContext, width: f32, height: f32, settings: Settings) -> Self {
            let voicemeeter = Arc::new(Fake::potato());
            for send in ["Strip[0].A1", "Strip[0].B1", "Strip[7].A1"] {
                voicemeeter.put(send, 1.0);
            }
            voicemeeter.put_text("Strip[0].Label", "Voice");
            voicemeeter.put_text("Strip[0].device.name", "Microphone (Example)");
            voicemeeter.put("Strip[0].device.type", Kind::Wdm as u8 as f32);
            voicemeeter.put_text("Bus[0].device.name", "Speakers (Example)");
            voicemeeter.put("Bus[0].device.type", Kind::Wdm as u8 as f32);
            let device = |name: &str| vec![Output { name: name.into(), kind: Kind::Wdm }];
            voicemeeter.state().inputs = device("Microphone (Example)");
            voicemeeter.state().outputs = device("Speakers (Example)");
            let programs =
                Arc::new(FakePrograms::new(&[("talk.exe", "Strip(0)", true), ("game.exe", "Strip(7)", true)]));
            programs.add_device("Microphone (Example)", false, 0.5);
            programs.add_device("Speakers (Example)", true, 0.5);
            let devices = Arc::new(FakeDevices::new(original_name));
            let size = size(px(width), px(height));
            let window = open_with_programs(cx, voicemeeter.clone(), devices.clone(), programs.clone(), settings, size);
            let shell = shell(cx, window);
            shell.update(cx, |shell, cx| shell.go(Page::AudioFlow, cx));
            advance(cx, 300);
            Self { voicemeeter, programs, devices, window }
        }

        /// Connects output devices, also to the ones that are there.
        fn plug_in(&self, cx: &mut TestAppContext, names: &[&str]) {
            let new = names.iter().map(|name| Output { name: (*name).into(), kind: Kind::Wdm });
            self.voicemeeter.state().outputs.extend(new);
            self.devices.changed().store(true, Ordering::Release);
            self.wait(cx, 300);
        }

        fn act<R>(&self, cx: &mut TestAppContext, action: impl FnOnce(&mut Window, &mut App) -> R) -> R {
            let result = cx.update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                action(window, cx)
            });
            cx.run_until_parked();
            result.unwrap()
        }

        /// What a section shows, from top to bottom.
        fn shown(&self, cx: &mut TestAppContext, section: usize) -> Vec<String> {
            self.act(cx, |w, _| {
                let items: Vec<_> = (0..20).map_while(|i| w.try_find(("flow-item", section * 100 + i))).collect();
                assert!(items.is_sorted_by(|a, b| a.bounds().bottom() < b.bounds().top()));
                items.iter().map(|item| item.label().unwrap().to_owned()).collect()
            })
        }

        /// The lines, each as "from > to".
        fn lines(&self, cx: &mut TestAppContext, look: impl Fn(Look) -> bool) -> Vec<String> {
            self.act(cx, |_, _| ());
            let curves = self.curves(cx);
            let curves = curves.iter().filter(|curve| look(curve.look));
            let mut lines: Vec<_> = curves.map(|curve| line_name(&curve.route)).collect();
            lines.sort();
            lines
        }

        fn mouse(&self, cx: &mut TestAppContext, position: Point<Pixels>, is_down: bool) {
            let pressed_button = is_down.then_some(MouseButton::Left);
            let event = MouseMoveEvent { position, pressed_button, ..Default::default() };
            self.act(cx, |w, cx| w.dispatch_event(PlatformInput::MouseMove(event), cx));
        }

        /// Begins to drag an item, by its name.
        fn grab(&self, cx: &mut TestAppContext, item: usize) {
            let position = self.act(cx, |w, _| w.find(("flow-item", item)).bounds().center());
            self.grab_at(cx, position);
        }

        fn grab_at(&self, cx: &mut TestAppContext, position: Point<Pixels>) {
            self.mouse(cx, position, false);
            let event = MouseDownEvent { button: MouseButton::Left, position, click_count: 1, ..Default::default() };
            self.act(cx, |w, cx| w.dispatch_event(PlatformInput::MouseDown(event), cx));
            self.mouse(cx, position + point(px(5.), px(0.)), true);
        }

        /// Holds what is dragged over an item. Returns what is written beside the mouse.
        fn hold(&self, cx: &mut TestAppContext, item: usize) -> String {
            let position = self.act(cx, |w, _| w.find(("flow-item", item)).bounds().center());
            self.mouse(cx, position, true);
            self.act(cx, |w, _| w.find("dragged").label().unwrap_or_default().to_owned())
        }

        fn release(&self, cx: &mut TestAppContext) {
            self.act(cx, |w, cx| {
                let position = w.mouse_position();
                let event = MouseUpEvent { button: MouseButton::Left, position, click_count: 1, ..Default::default() };
                w.dispatch_event(PlatformInput::MouseUp(event), cx)
            });
            self.wait(cx, 1000);
            assert!(self.act(cx, |w, _| w.try_find("dragged").is_none()));
        }

        /// Voicemeeter and Windows carry out what they were told.
        fn wait(&self, cx: &mut TestAppContext, ms: u32) {
            for _ in 0..ms / 20 {
                self.voicemeeter.tick(20);
                advance(cx, 20);
            }
        }

        fn click(&self, cx: &mut TestAppContext, position: Point<Pixels>) {
            self.mouse(cx, position, false);
            let button = MouseButton::Left;
            let down = MouseDownEvent { button, position, click_count: 1, ..Default::default() };
            self.act(cx, |w, cx| w.dispatch_event(PlatformInput::MouseDown(down), cx));
            let up = MouseUpEvent { button, position, click_count: 1, ..Default::default() };
            self.act(cx, |w, cx| w.dispatch_event(PlatformInput::MouseUp(up), cx));
            // So that no path stands out.
            self.mouse(cx, point(px(300.), px(815.)), false);
        }

        /// What is written at the selected line.
        fn selected(&self, cx: &mut TestAppContext) -> Option<String> {
            self.act(cx, |w, _| Some(w.try_find("selected-line")?.label().unwrap().to_owned()))
        }

        fn curve(&self, cx: &mut TestAppContext, name: &str) -> Curve {
            let mut curves = self.curves(cx).into_iter();
            curves.find(|curve| line_name(&curve.route) == name).unwrap()
        }

        /// The items with this mark, as section * 100 + place.
        fn marked(&self, cx: &mut TestAppContext, mark: Mark) -> Vec<usize> {
            let page = shell(cx, self.window).read_with(cx, |shell, _| shell.flow_page.clone());
            page.read_with(cx, |page, cx| {
                let flow = page.flow(cx);
                let items = flow.sections.iter().enumerate();
                let items =
                    items.flat_map(|(i, items)| items.iter().enumerate().map(move |(n, item)| (i * 100 + n, item)));
                items.filter(|(_, item)| page.mark(&flow, &item.id, None, cx) == mark).map(|(place, _)| place).collect()
            })
        }

        fn take_writes(&self) -> Vec<String> {
            [self.voicemeeter.take_writes(), self.programs.take_writes()].concat()
        }

        fn errors(&self, cx: &mut TestAppContext) -> usize {
            self.act(cx, |w, cx| w.notifications(cx).len())
        }

        fn curves(&self, cx: &mut TestAppContext) -> Vec<Curve> {
            let lines = shell(cx, self.window).read_with(cx, |shell, _| shell.lines.clone());
            lines.read_with(cx, |lines, _| lines.0.borrow().curves())
        }
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            // Nothing may change Voicemeeter or Windows but what a test has asked for and taken.
            if !std::thread::panicking() {
                assert_eq!(self.voicemeeter.take_writes(), [""; 0]);
                assert_eq!(self.programs.take_writes(), [""; 0]);
            }
        }
    }

    fn line_name(route: &Route) -> String {
        let name = |id: &Id| match id {
            Id::Line(line) => line.position().to_owned(),
            Id::Program(name) | Id::Input(name, _) | Id::Output(name, _) => name.clone(),
            Id::Asio(input) => format!("ASIO {input}"),
        };
        format!("{} > {}", name(&route.from), name(&route.to))
    }

    const ALL: [&str; 7] = [
        "Hardware In 1 > A1",
        "Hardware In 1 > B1",
        "Microphone (Example) > Hardware In 1",
        "A1 > Speakers (Example)",
        "Virtual In 3 > A1",
        "game.exe > Virtual In 3",
        "talk.exe > Hardware In 1",
    ];

    fn sorted(lines: &[&str]) -> Vec<String> {
        let mut lines: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
        lines.sort();
        lines
    }

    #[gpui_kit::test]
    fn every_route_has_a_line_between_the_right_items(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, 1790., 830.);
        assert_eq!(rig.shown(cx, 0), ["Microphone (Example)", "game", "talk"]);
        assert_eq!((rig.shown(cx, 1)[0].as_str(), rig.shown(cx, 1).len()), ("Voice", 8));
        assert_eq!((rig.shown(cx, 2)[0].as_str(), rig.shown(cx, 2).len()), ("A1", 8));
        assert_eq!(rig.shown(cx, 3), ["Speakers (Example)"]);
        assert_eq!(rig.lines(cx, |look| look == Look::Usual), sorted(&ALL));
        // Strips and buses are side by side, and all of them fit.
        rig.act(cx, |w, _| {
            let bounds = |item: usize| w.find(("flow-item", item)).bounds();
            for i in 0..8 {
                let (strip, bus) = (bounds(100 + i), bounds(200 + i));
                assert_eq!((strip.top(), strip.size), (bus.top(), bus.size), "{i}");
            }
            assert!(bounds(107).bottom() <= w.find(("flow-section", 1usize)).bounds().bottom());
        });
        // From the right edge of the last strip to the left edge of A1.
        let curves = rig.curves(cx);
        let curve = curves.iter().find(|curve| curve.route.from == Id::Line(Line::Strip(7))).unwrap();
        let [strip, bus] = rig.act(cx, |w, _| [107usize, 200].map(|i| w.find(("flow-item", i)).bounds()));
        let near = |a: Pixels, b: Pixels| (a - b).abs() <= px(1.);
        assert!(near(curve.from.x, strip.right()) && near(curve.from.y, strip.center().y), "{curve:?} {strip:?}");
        assert!(near(curve.to.x, bus.left()) && near(curve.to.y, bus.center().y), "{curve:?} {bus:?}");
        // Nothing of them is cut off.
        let [layer, first, last] = rig.act(cx, |w, _| {
            [w.find("flow-lines"), w.find(("flow-section", 0usize)), w.find(("flow-section", 3usize))]
                .map(|e| e.bounds())
        });
        assert!(layer.contains(&first.origin) && layer.bottom() >= last.bottom() && layer.right() >= last.right());
        // Changes from outside.
        rig.voicemeeter.put("Strip[7].A1", 0.0);
        rig.programs.change(|listing| listing.sessions.retain(|session| session.program != "game.exe"));
        advance(cx, 1000);
        assert_eq!(rig.shown(cx, 0), ["Microphone (Example)", "talk"]);
        assert_eq!(rig.lines(cx, |_| true), sorted(&[ALL[0], ALL[1], ALL[2], ALL[3], ALL[6]]));
    }

    #[gpui_kit::test]
    fn the_path_of_the_item_under_the_mouse_or_with_the_focus_stands_out(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, 1790., 830.);
        let bright = |cx: &mut TestAppContext| rig.lines(cx, |look| look == Look::StandsOut);
        assert_eq!(bright(cx), [""; 0]);
        // Not the other strip on the same bus.
        let talk = sorted(&[ALL[0], ALL[1], ALL[3], ALL[6]]);
        rig.act(cx, |w, cx| w.hover(("flow-item", 2usize), cx));
        assert_eq!(bright(cx), talk);
        assert_eq!(rig.lines(cx, |look| look == Look::Dim).len(), 3);
        // A1 has everything but the way to B1.
        rig.act(cx, |w, cx| w.hover(("flow-item", 200usize), cx));
        assert_eq!(bright(cx).len(), 6);
        // Beside the items.
        rig.act(cx, |w, cx| w.hover("Audio Map", cx));
        assert_eq!(bright(cx), [""; 0]);
        rig.act(cx, |w, cx| press_on(w, ("flow-item", 2usize), "shift", cx));
        assert_eq!(bright(cx), talk);
        rig.act(cx, |w, cx| press_on(w, ("name", 7usize), "shift", cx));
        assert_eq!(bright(cx), sorted(&[ALL[3], ALL[4], ALL[5]]));
        // A click selects, and one beside the items ends that.
        rig.act(cx, |w, cx| w.click(("flow-item", 2usize), cx));
        rig.act(cx, |w, cx| w.hover("Audio Map", cx));
        assert_eq!(bright(cx), talk);
        rig.act(cx, |w, cx| w.click(("flow-section", 3usize), cx));
        assert_eq!(bright(cx), [""; 0]);
    }

    #[gpui_kit::test]
    fn lines_to_items_out_of_sight_end_at_the_edge_of_the_section(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, 1500., 400.);
        let end = |cx: &mut TestAppContext| {
            let curves = rig.curves(cx);
            curves.iter().find(|curve| curve.route.from == Id::Line(Line::Strip(7))).unwrap().from.y
        };
        let edge = rig.act(cx, |w, _| w.find(("flow-section", 1usize)).bounds().bottom());
        assert!((end(cx) - edge).abs() <= px(1.), "{:?} {edge:?}", end(cx));
        let down = |by: f32| ScrollDelta::Pixels(point(px(0.), px(-by)));
        rig.act(cx, |w, cx| w.scroll(("flow-item", 101usize), down(2000.), cx));
        let strip = rig.act(cx, |w, _| w.find(("flow-item", 107usize)).bounds());
        assert!(strip.bottom() <= edge && (end(cx) - strip.center().y).abs() <= px(1.), "{strip:?} {:?}", end(cx));
        // The other sections stay where they are.
        assert!(rig.act(cx, |w, _| w.find(("flow-item", 200usize)).bounds().top()) > px(0.));
    }

    #[gpui_kit::test]
    fn without_voicemeeter_there_is_a_message_and_nothing_else(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, 1790., 830.);
        for online in [false, true] {
            rig.voicemeeter.state().online = online;
            advance(cx, 100);
            let message = rig.act(cx, |w, _| w.try_find("message").is_some());
            assert_eq!((message, rig.shown(cx, 1).is_empty(), rig.curves(cx).is_empty()), (!online, !online, !online));
        }
    }

    /// Settings that can be saved.
    fn saved(name: &str) -> (std::path::PathBuf, Settings) {
        let path = std::env::temp_dir().join(format!("vmr-flow-page-{name}-{}.toml", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let settings = Settings::load(&path).unwrap();
        (path, settings)
    }

    #[gpui_kit::test]
    fn an_item_is_connected_by_dragging_it_to_the_next_section(cx: &mut TestAppContext) {
        let (path, settings) = saved("drag");
        let rig = Rig::with(cx, 1790., 830., settings);
        // talk.exe
        rig.grab(cx, 2);
        assert_eq!(rig.marked(cx, Mark::Usual), [2]);
        assert_eq!(rig.marked(cx, Mark::Accepts), [101, 102, 103, 104, 105, 106, 107]);
        assert_eq!(rig.hold(cx, 107), "Moves it from Voice");
        assert_eq!(rig.marked(cx, Mark::Target), [107]);
        // Over the one where it plays, then beside all of them.
        assert_eq!(rig.hold(cx, 100), "Already connected");
        assert_eq!(rig.marked(cx, Mark::Target), [0; 0]);
        assert_eq!(rig.hold(cx, 200), "");
        assert_eq!(rig.marked(cx, Mark::Target), [0; 0]);
        rig.release(cx);
        assert_eq!((rig.take_writes(), rig.lines(cx, |_| true)), (vec![], sorted(&ALL)));

        rig.grab(cx, 2);
        rig.hold(cx, 107);
        rig.release(cx);
        assert_eq!(rig.take_writes(), ["talk.exe → Strip(7)"]);
        let mut lines = ALL;
        lines[6] = "talk.exe > Virtual In 3";
        assert_eq!(rig.lines(cx, |_| true), sorted(&lines));

        // A strip and a bus.
        rig.grab(cx, 107);
        assert_eq!(rig.marked(cx, Mark::Accepts), [201, 202, 203, 204, 205, 206, 207]);
        rig.hold(cx, 206);
        rig.release(cx);
        assert_eq!(rig.take_writes(), ["Strip[7].B2=1"]);
        rig.grab(cx, 201);
        assert_eq!(rig.hold(cx, 300), "");
        rig.release(cx);
        assert_eq!(rig.take_writes(), ["Bus[1].device.wdm=Speakers (Example)"]);
        let more = [&lines[..], &["Virtual In 3 > B2", "A2 > Speakers (Example)"]].concat();
        assert_eq!(rig.lines(cx, |_| true), sorted(&more));
        assert_eq!(rig.errors(cx), 0);
        // The name of a strip or bus was held, but not clicked.
        assert_eq!(cx.windows().len(), 1);
        std::fs::remove_file(path).unwrap();
    }

    #[gpui_kit::test]
    fn an_output_device_is_added_and_taken_off_again(cx: &mut TestAppContext) {
        let (path, settings) = saved("add-output");
        let rig = Rig::with(cx, 1790., 830., settings);
        let device = |name: &str| Output { name: name.into(), kind: Kind::Wdm };
        rig.plug_in(cx, &["Headphones", "Television"]);
        let open = |cx: &mut TestAppContext| {
            rig.act(cx, |w, cx| w.click("add-output", cx));
            advance(cx, 100);
            assert_eq!(cx.windows().len(), 2);
            *cx.windows().iter().find(|window| **window != rig.window).unwrap()
        };
        let window = open(cx);
        assert_eq!(open(cx), window);
        let in_window = |cx: &mut TestAppContext, click: Option<usize>| {
            let label = |w: &Window, i: usize| w.find(("WDM", i)).label().unwrap().to_owned();
            let rows = cx.update_window(window, |_, w, cx| {
                w.render_frame(cx);
                if let Some(row) = click {
                    w.click(("WDM", row), cx);
                    w.render_frame(cx);
                }
                assert!(w.try_find("no-device").is_none());
                let notice = |id: &'static str| w.try_find(id).is_some();
                ([0, 1, 2].map(|i| label(w, i)), notice("complete"), notice("problem"))
            });
            cx.run_until_parked();
            rows.unwrap()
        };
        let names = ["Speakers (Example), in use", "Headphones", "Television"].map(str::to_owned);
        // The one in use cannot be chosen.
        assert_eq!(in_window(cx, Some(0)), (names.clone(), false, false));
        assert_eq!(rig.shown(cx, 3).len(), 1);
        in_window(cx, Some(1));
        assert_eq!(rig.shown(cx, 3).len(), 2);
        assert_eq!(in_window(cx, Some(2)), (names, true, false));
        assert!(rig.shown(cx, 3)[2].contains("Television"));
        in_window(cx, Some(2));
        assert_eq!(rig.shown(cx, 3).len(), 2);
        assert_eq!((rig.take_writes(), rig.lines(cx, |_| true)), (vec![], sorted(&ALL)));
        assert_eq!(Settings::load(&path).unwrap().outputs, [device("Headphones")]);

        // The × takes it off, and does not drag it.
        let button =
            |cx: &mut TestAppContext, i: usize| rig.act(cx, |w, _| w.find(("take-off", i)).label().unwrap().to_owned());
        assert_eq!(button(cx, 300), "Take Speakers (Example) off the page. Disconnects A1");
        assert_eq!(button(cx, 301), "Take Headphones off the page");
        let place = rig.act(cx, |w, _| w.find(("take-off", 301usize)).bounds().center());
        rig.grab_at(cx, place);
        assert!(rig.act(cx, |w, _| w.try_find("dragged").is_none()));
        rig.release(cx);
        assert_eq!(rig.shown(cx, 3).len(), 1);
        in_window(cx, Some(1));
        rig.act(cx, |w, cx| press_on(w, ("take-off", 301usize), "enter", cx));
        assert_eq!(rig.shown(cx, 3).len(), 1);

        // Once a bus plays there it cannot be taken off in the window.
        in_window(cx, Some(1));
        rig.grab(cx, 201);
        rig.hold(cx, 301);
        rig.release(cx);
        assert_eq!(rig.take_writes(), ["Bus[1].device.wdm=Headphones"]);
        assert!(rig.lines(cx, |_| true).contains(&"A2 > Headphones".to_owned()));
        in_window(cx, Some(1));
        assert_eq!(Settings::load(&path).unwrap().outputs, [device("Headphones")]);

        // The × also ends that, for every bus that plays there.
        assert_eq!(button(cx, 301), "Take Headphones off the page. Disconnects A2");
        rig.act(cx, |w, cx| w.click(("take-off", 301usize), cx));
        rig.wait(cx, 300);
        assert_eq!(rig.take_writes(), ["Bus[1].device.wdm="]);
        assert_eq!((rig.shown(cx, 3).len(), rig.lines(cx, |_| true)), (1, sorted(&ALL)));
        assert_eq!(Settings::load(&path).unwrap().outputs, []);
        rig.grab(cx, 201);
        rig.hold(cx, 300);
        rig.release(cx);
        rig.take_writes();
        assert_eq!(button(cx, 300), "Take Speakers (Example) off the page. Disconnects A1 and A2");
        rig.act(cx, |w, cx| w.click(("take-off", 300usize), cx));
        rig.wait(cx, 300);
        assert_eq!(rig.take_writes(), ["Bus[0].device.wdm=", "Bus[1].device.wdm="]);
        assert_eq!(rig.shown(cx, 3).len(), 0);
        assert_eq!(rig.errors(cx), 0);
        std::fs::remove_file(path).unwrap();
    }

    #[gpui_kit::test]
    fn applications_and_microphones_are_added_and_taken_off_again(cx: &mut TestAppContext) {
        let (path, mut settings) = saved("add-source");
        let mut old = Application::new("Old game".into(), None, false);
        old.file = "C:/no such folder/old.exe".into();
        settings.change(|s| drop(s.applications.insert("old.exe".into(), old))).unwrap();
        let rig = Rig::with(cx, 1790., 830., settings);
        let microphone = |name: &str| Output { name: name.into(), kind: Kind::Wdm };
        rig.voicemeeter.state().inputs.push(microphone("Headset"));
        rig.devices.changed().store(true, Ordering::Release);
        rig.wait(cx, 300);
        let shown = rig.shown(cx, 0);
        assert!(shown.len() == 4 && shown[2].contains("Missing"), "{shown:?}");

        rig.act(cx, |w, cx| w.click("add-source", cx));
        advance(cx, 100);
        let window = *cx.windows().iter().find(|window| **window != rig.window).unwrap();
        let act = |cx: &mut TestAppContext, action: &dyn Fn(&mut Window, &mut App)| {
            let done = cx.update_window(window, |_, w, cx| {
                w.render_frame(cx);
                action(w, cx);
            });
            done.unwrap();
            advance(cx, 300);
        };
        act(cx, &|w, _| {
            for id in ["no-device", "also-talk.exe", "ASIO inputs", "complete"] {
                assert!(w.try_find(id).is_none(), "{id}");
            }
            assert_eq!(w.find(("WDM", 0usize)).label(), Some("Microphone (Example), in use"));
        });
        act(cx, &|w, cx| w.click(("WDM", 1usize), cx));
        act(cx, &|w, cx| {
            w.click("file", cx);
            w.input("editor", cx);
            w.click("add-file", cx);
        });
        // It is open, so it only stays longer.
        act(cx, &|w, cx| w.click("application-talk.exe", cx));
        assert_eq!(rig.shown(cx, 0).len(), 6);
        assert_eq!((rig.take_writes(), rig.lines(cx, |_| true)), (vec![], sorted(&ALL)));
        let new = Settings::load(&path).unwrap();
        assert_eq!(new.inputs, [microphone("Headset")]);
        assert_eq!(new.applications.keys().collect::<Vec<_>>(), ["editor.exe", "old.exe", "talk.exe"]);
        assert!(new.applications.values().all(|application| application.strip().is_none()));
        act(cx, &|w, cx| w.click("application-talk.exe", cx));
        assert!(!Settings::load(&path).unwrap().applications.contains_key("talk.exe"));

        // All that was added goes with its ×; what is open stays.
        for title in ["Take Headset", "Take editor", "Take Old game"] {
            let button = |w: &Window| {
                let is_it = |i: &usize| {
                    w.try_find(("take-off", *i)).is_some_and(|button| button.label().unwrap().starts_with(title))
                };
                (0..6usize).find(is_it).expect(title)
            };
            rig.act(cx, |w, cx| w.click(("take-off", button(w)), cx));
        }
        assert_eq!((rig.shown(cx, 0).len(), rig.take_writes()), (3, vec![]));
        // A microphone in use is disconnected.
        rig.act(cx, |w, cx| w.click(("take-off", 0usize), cx));
        rig.wait(cx, 300);
        assert_eq!((rig.shown(cx, 0).len(), rig.take_writes()), (2, vec!["Strip[0].device.wdm=".to_owned()]));
        assert_eq!(rig.errors(cx), 0);
        std::fs::remove_file(path).unwrap();
    }

    #[gpui_kit::test]
    fn an_asio_input_is_added_and_an_updated_application_is_found_again(cx: &mut TestAppContext) {
        let (path, mut settings) = saved("add-asio");
        let mut old = Application::new("Old".into(), None, false);
        old.file = "C:/no such folder/old.exe".into();
        settings.change(|s| drop(s.applications.insert("old.exe".into(), old))).unwrap();
        let rig = Rig::with(cx, 1790., 830., settings);
        rig.voicemeeter.put_text("Bus[0].device.name", "Interface");
        rig.voicemeeter.put("Bus[0].device.type", Kind::Asio as u8 as f32);
        rig.wait(cx, 300);
        rig.act(cx, |w, cx| w.click("add-source", cx));
        advance(cx, 100);
        let window = *cx.windows().iter().find(|window| **window != rig.window).unwrap();
        let label = cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            w.click(("ASIO", 2usize), cx);
            w.find(("ASIO", 2usize)).label().unwrap().to_owned()
        });
        assert_eq!(label.unwrap(), "ASIO input 2");
        rig.programs.open("old.exe", "Strip(0)", true);
        advance(cx, 1000);
        let new = Settings::load(&path).unwrap();
        assert_eq!(new.inputs, [Output { name: "2".into(), kind: Kind::Asio }]);
        assert_eq!(new.applications["old.exe"].file, std::path::PathBuf::from("old.exe"));
        assert_eq!(rig.take_writes(), [""; 0]);
        std::fs::remove_file(path).unwrap();
    }

    #[gpui_kit::test]
    fn adding_an_output_device_that_cannot_be_saved_says_so(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, 1790., 830.);
        rig.plug_in(cx, &["Headphones"]);
        rig.act(cx, |w, cx| w.click("add-output", cx));
        advance(cx, 100);
        let window = *cx.windows().iter().find(|window| **window != rig.window).unwrap();
        let problem = cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            w.click(("WDM", 1usize), cx);
            w.render_frame(cx);
            w.find("problem").label().unwrap().to_owned()
        });
        assert!(problem.unwrap().starts_with("The settings cannot be saved: "));
        assert_eq!(rig.shown(cx, 3).len(), 1);
    }

    #[gpui_kit::test]
    fn an_item_that_refuses_says_why_and_nothing_changes(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, 1790., 830.);
        // The microphone, over Virtual In 1.
        rig.grab(cx, 0);
        assert_eq!(rig.marked(cx, Mark::Accepts), [101, 102, 103, 104]);
        assert_eq!(rig.hold(cx, 105), "Takes applications only");
        rig.release(cx);
        rig.grab(cx, 205);
        assert_eq!(rig.marked(cx, Mark::Accepts), [0; 0]);
        assert_eq!(rig.hold(cx, 300), "B1 has no output device: other programs pick it up");
        rig.release(cx);
        assert_eq!((rig.take_writes(), rig.errors(cx)), (vec![], 0));
        assert_eq!(rig.lines(cx, |_| true), sorted(&ALL));
    }

    #[gpui_kit::test]
    fn the_items_keep_their_places_while_one_is_dragged(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, 1790., 830.);
        rig.grab(cx, 2);
        rig.programs.open("chat.exe", "Strip(5)", true);
        rig.programs.change(|listing| listing.sessions.retain(|session| session.program != "game.exe"));
        rig.voicemeeter.put("Strip[0].B1", 0.0);
        advance(cx, 1000);
        assert_eq!(rig.shown(cx, 0), ["Microphone (Example)", "game", "talk"]);
        // The lines still follow.
        assert_eq!(rig.lines(cx, |_| true), sorted(&[ALL[0], ALL[2], ALL[3], ALL[4], ALL[6]]));
        rig.release(cx);
        assert_eq!(rig.shown(cx, 0), ["Microphone (Example)", "chat", "talk"]);

        // Voicemeeter is closed meanwhile.
        rig.grab(cx, 2);
        rig.hold(cx, 107);
        rig.voicemeeter.state().online = false;
        advance(cx, 100);
        assert!(rig.act(cx, |w, _| w.try_find("dragged").is_none() && w.try_find("message").is_some()));
        rig.voicemeeter.state().online = true;
        advance(cx, 100);
        rig.release(cx);
        assert_eq!(rig.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn an_item_is_connected_from_its_list_with_the_keyboard(cx: &mut TestAppContext) {
        let (path, settings) = saved("list");
        let rig = Rig::with(cx, 1790., 830., settings);
        // The rows of the list, the first of which is its heading.
        let row = |cx: &mut TestAppContext, i: usize| {
            rig.act(cx, |w, _| {
                let row = w.find(i);
                (row.label().unwrap().to_owned(), row.disabled().unwrap_or(false))
            })
        };
        rig.act(cx, |w, cx| press_on(w, ("connect", 0usize), "enter", cx));
        assert_eq!(row(cx, 1), ("Voice · Connected".into(), false));
        assert_eq!(row(cx, 2), ("Hardware In 2".into(), false));
        assert_eq!(row(cx, 6), ("Virtual In 1 · Takes applications only".into(), true));
        // It names the item it belongs to by its path.
        assert_eq!(rig.lines(cx, |look| look == Look::StandsOut), sorted(&[ALL[0], ALL[1], ALL[2], ALL[3]]));
        rig.act(cx, |w, cx| w.press("escape", cx));
        assert!(rig.act(cx, |w, _| w.find(("connect", 0usize)).focused() == Some(true)));
        assert_eq!(rig.take_writes(), [""; 0]);

        // The second one as if held too long: nothing is chosen yet.
        rig.act(cx, |w, cx| w.press("enter", cx));
        rig.act(cx, |w, cx| w.press("enter", cx));
        rig.act(cx, |w, cx| w.press("down", cx));
        rig.act(cx, |w, cx| w.press("down", cx));
        rig.act(cx, |w, cx| w.press("enter", cx));
        rig.wait(cx, 1000);
        assert_eq!(rig.take_writes(), ["Strip[1].device.wdm=Microphone (Example)"]);
        assert!(rig.act(cx, |w, _| w.find(("connect", 0usize)).focused() == Some(true)));

        // With the mouse, and what is replaced.
        rig.act(cx, |w, cx| w.click(("connect", 1usize), cx));
        assert_eq!(row(cx, 1), ("Voice · Moves it from Virtual In 3".into(), false));
        rig.act(cx, |w, cx| w.click(1usize, cx));
        advance(cx, 1000);
        assert_eq!(rig.take_writes(), ["game.exe → Strip(0)"]);
        // Unchecking.
        rig.act(cx, |w, cx| w.click(("connect", 1usize), cx));
        let note = "Voice · Connected. Choose to remove. Goes back to the default device of Windows";
        assert_eq!(row(cx, 1), (note.into(), false));
        rig.act(cx, |w, cx| w.click(1usize, cx));
        rig.wait(cx, 1000);
        assert_eq!(rig.take_writes(), ["game.exe → default"]);
        // A send that is turned off elsewhere while the list is open is not turned on again.
        rig.act(cx, |w, cx| w.click(("connect", 100usize), cx));
        assert_eq!(row(cx, 1), ("A1 · Connected".into(), false));
        rig.voicemeeter.put("Strip[0].A1", 0.0);
        advance(cx, 100);
        rig.act(cx, |w, cx| w.click(1usize, cx));
        rig.wait(cx, 100);
        assert_eq!((rig.take_writes(), rig.errors(cx)), (vec![], 1));
        std::fs::remove_file(path).unwrap();
    }

    #[gpui_kit::test]
    fn the_nearest_line_is_selected_with_a_click(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, 1790., 830.);
        // Those of strips 1 and 8 to A1 and B1 cross.
        for curve in rig.curves(cx) {
            // At a quarter, it is away from the others that end at the same item.
            let at = curve.at(0.25);
            rig.click(cx, at + point(px(0.), px(2.)));
            assert_eq!(rig.lines(cx, |look| look == Look::StandsOut), [line_name(&curve.route)]);
            // Its button lies in the middle.
            let panel = rig.act(cx, |w, _| w.find("selected-line").bounds().center());
            let off = panel - curve.at(0.5);
            assert!(off.x.abs() < px(1.) && off.y.abs() < px(1.), "{off:?}");
        }
        // Escape, a click beside all lines, and one on an item end it.
        rig.act(cx, |w, cx| w.press("escape", cx));
        assert_eq!(rig.selected(cx), None);
        let line = rig.curves(cx)[0].at(0.25);
        let item = rig.act(cx, |w, _| w.find(("flow-item", 1usize)).bounds().center());
        for beside in [line - point(px(0.), px(20.)), item] {
            rig.click(cx, line);
            assert!(rig.selected(cx).is_some());
            rig.click(cx, beside);
            assert_eq!(rig.selected(cx), None);
        }
        // So does the line itself when it goes away.
        let send = rig.curve(cx, "Hardware In 1 > B1");
        rig.click(cx, send.at(0.25));
        assert!(rig.selected(cx).is_some());
        rig.voicemeeter.put("Strip[0].B1", 0.0);
        advance(cx, 100);
        assert_eq!(rig.selected(cx), None);
        rig.voicemeeter.put("Strip[0].B1", 1.0);
        advance(cx, 100);
        assert_eq!(rig.selected(cx), None);
        rig.act(cx, |w, cx| w.press("delete", cx));
        assert_eq!(rig.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn a_selected_line_is_removed_with_its_button_or_the_delete_key(cx: &mut TestAppContext) {
        let (path, settings) = saved("remove");
        let rig = Rig::with(cx, 1790., 830., settings);
        let send = rig.curve(cx, "Hardware In 1 > B1");
        rig.click(cx, send.at(0.25));
        assert_eq!(rig.selected(cx).unwrap(), "The line from Voice to B1");
        rig.act(cx, |w, cx| w.press("delete", cx));
        rig.wait(cx, 100);
        assert_eq!((rig.take_writes(), rig.selected(cx)), (vec!["Strip[0].B1=0".to_owned()], None));
        // Sent there in Windows before.
        rig.programs.change(|listing| drop(listing.chosen.insert("talk.exe".into(), "Strip(0)".into())));
        advance(cx, 1000);
        let talk = rig.curve(cx, "talk.exe > Hardware In 1");
        rig.click(cx, talk.at(0.25));
        assert!(rig.selected(cx).unwrap().ends_with(". Goes back to the default device of Windows"));
        assert!(rig.act(cx, |w, _| w.find("selected-line").bounds().size.width) < px(150.));
        rig.act(cx, |w, cx| w.click("remove-line", cx));
        rig.wait(cx, 1000);
        assert_eq!(rig.take_writes(), ["talk.exe → default"]);
        // The default device is that of Virtual In 1.
        let mut left: Vec<_> = ALL.into_iter().filter(|line| *line != "Hardware In 1 > B1").collect();
        *left.last_mut().unwrap() = "talk.exe > Virtual In 1";
        assert_eq!(rig.lines(cx, |_| true), sorted(&left));

        // One that cannot be removed says why, and has no button.
        rig.programs.change(|listing| listing.default = "Strip(7)".into());
        rig.programs.change(|listing| listing.chosen.clear());
        advance(cx, 1000);
        let game = rig.curve(cx, "game.exe > Virtual In 3");
        rig.click(cx, game.at(0.25));
        assert!(rig.selected(cx).unwrap().ends_with(". It uses the default device of Windows, which is this strip"));
        assert!(rig.act(cx, |w, _| w.try_find("remove-line").is_none()));
        rig.act(cx, |w, cx| w.press("delete", cx));
        rig.wait(cx, 1000);
        assert_eq!((rig.take_writes(), rig.errors(cx)), (vec![], 0));
        std::fs::remove_file(path).unwrap();
    }

    /// One item of each section: its place, its name and the parameter or device its volume belongs to.
    const VOLUMES: [(usize, &str, &str); 3] = [
        (0, "Microphone (Example)", "input Microphone (Example)"),
        (2, "talk", "talk.exe on Strip(0)"),
        (300, "Speakers (Example)", "output Speakers (Example)"),
    ];

    #[gpui_kit::test]
    fn applications_and_devices_have_their_volume_in_windows(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, 1790., 830.);
        let slide = |cx: &mut TestAppContext, label: &str, to: f32| {
            rig.act(cx, |w, cx| {
                let bar = w.find_by_label(label).bounds();
                let at = |part: f32| point(bar.left() + bar.size.width * part, bar.center().y);
                w.drag(at(0.5), at(to), cx);
            });
            rig.wait(cx, 300);
        };
        for (place, name, volume) in VOLUMES {
            let mute = ("flow-mute", place);
            // By mouse, and nothing else moves with it.
            slide(cx, &format!("{name}, volume"), 0.7);
            let writes = rig.take_writes();
            let level = writes.last().unwrap().strip_prefix(volume).unwrap();
            let level: f32 = level.trim_start_matches(": ").trim_end_matches('%').parse().unwrap();
            assert!((65.0..76.0).contains(&level), "{writes:?}");
            assert!(writes.iter().all(|write| write.starts_with(volume)), "{writes:?}");
            rig.act(cx, |w, cx| w.click(mute, cx));
            rig.wait(cx, 300);
            assert_eq!(rig.take_writes(), [format!("{volume}: muted")]);
            assert_eq!(rig.act(cx, |w, _| w.find(mute).checked()), Some(true));
            // By keyboard.
            rig.act(cx, |w, cx| press_on(w, mute, "space", cx));
            rig.wait(cx, 300);
            assert_eq!(rig.take_writes(), [format!("{volume}: not muted")]);
        }
        // Neither the slider nor what is beside it drags the item.
        let bar = rig.act(cx, |w, _| w.find_by_label("talk, volume").bounds());
        for beside in [bar.center(), point(bar.right() + px(25.), bar.center().y)] {
            rig.grab_at(cx, beside);
            assert!(rig.act(cx, |w, _| w.try_find("dragged").is_none()));
            rig.release(cx);
        }
        rig.take_writes();
        assert_eq!(rig.lines(cx, |_| true), sorted(&ALL));

        // Changed in Windows.
        rig.programs.change(|listing| listing.outputs[0].volume = Volume { level: 0.2, mute: true });
        rig.wait(cx, 1000);
        assert_eq!(rig.act(cx, |w, _| w.find(("flow-mute", 300usize)).checked()), Some(true));
        // Refused: an error, and the real value.
        *rig.programs.refuse.lock().unwrap() = Some("no".into());
        rig.act(cx, |w, cx| w.click(("flow-mute", 300usize), cx));
        rig.wait(cx, 300);
        assert_eq!(rig.errors(cx), 1);
        assert_eq!(rig.act(cx, |w, _| w.find(("flow-mute", 300usize)).checked()), Some(true));
        assert_eq!(rig.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn a_double_click_resets_an_application_but_no_device(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, 1790., 830.);
        let double_click = |cx: &mut TestAppContext, label: &str| {
            for click_count in [1, 2] {
                rig.act(cx, |w, cx| {
                    let bar = w.find_by_label(label).bounds();
                    let position = point(bar.left() + bar.size.width * 0.3, bar.center().y);
                    let button = MouseButton::Left;
                    let down = MouseDownEvent { button, position, click_count, ..Default::default() };
                    w.dispatch_event(PlatformInput::MouseDown(down), cx);
                    let up = MouseUpEvent { button, position, click_count, ..Default::default() };
                    w.dispatch_event(PlatformInput::MouseUp(up), cx);
                });
                rig.wait(cx, 300);
            }
            rig.wait(cx, 1000);
            rig.act(cx, |w, _| w.find_by_label(label).numeric_value().unwrap())
        };
        assert_eq!(double_click(cx, "talk, volume"), 100.);
        assert!(rig.take_writes().last().unwrap().ends_with(": 100%"));
        assert_eq!(double_click(cx, "Strip 2, level"), 0.);
        // 100% could be far too loud.
        for device in ["Microphone (Example), volume", "Speakers (Example), volume"] {
            let level = double_click(cx, device);
            assert!((25.0..35.0).contains(&level), "{device}: {level}");
        }
        rig.take_writes();
        assert_eq!(rig.lines(cx, |_| true), sorted(&ALL));
    }

    #[gpui_kit::test]
    fn strips_and_buses_have_the_level_and_mute_of_the_mixer_page(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, 1790., 830.);
        for (line, name) in [(Line::Strip(1), "Strip[1]"), (Line::Bus(2), "Bus[2]")] {
            rig.act(cx, |w, cx| w.click(("mute", line.index()), cx));
            rig.wait(cx, 100);
            assert_eq!(rig.take_writes(), [format!("{name}.Mute=1")]);
            rig.act(cx, |w, cx| press_on(w, ("mute", line.index()), "space", cx));
            rig.wait(cx, 100);
            assert_eq!(rig.take_writes(), [format!("{name}.Mute=0")]);
        }
        rig.act(cx, |w, cx| {
            let bar = w.find_by_label("Strip 2, level").bounds();
            let at = |part: f32| point(bar.left() + bar.size.width * part, bar.center().y);
            w.drag(at(0.83), at(0.5), cx);
        });
        rig.wait(cx, 1000);
        let writes = rig.take_writes();
        assert!(!writes.is_empty() && writes.iter().all(|write| write.starts_with("Strip[1].")), "{writes:?}");
        assert_eq!(rig.lines(cx, |_| true), sorted(&ALL));
        let level =
            |cx: &mut TestAppContext| rig.act(cx, |w, _| w.find_by_label("Strip 2, level").numeric_value().unwrap());
        let here = level(cx);
        assert!(here < -10., "{here}");
        shell(cx, rig.window).update(cx, |shell, cx| shell.go(Page::Mixer, cx));
        assert_eq!(level(cx), here);
    }

    #[gpui_kit::test]
    fn the_windows_of_the_mixer_page_open_here_too_and_only_once(cx: &mut TestAppContext) {
        let (path, settings) = saved("windows");
        let rig = Rig::with(cx, 1790., 830., settings);
        rig.plug_in(cx, &["Headphones"]);
        let show = |cx: &mut TestAppContext, page| shell(cx, rig.window).update(cx, |shell, cx| shell.go(page, cx));
        // The window that opens, or the one that is there already.
        let mut known = vec![rig.window];
        let mut opened = |cx: &mut TestAppContext| {
            advance(cx, 100);
            let new: Vec<_> = cx.windows().into_iter().filter(|window| !known.contains(window)).collect();
            known.extend(&new);
            new
        };
        let (strip, bus) = (Line::Strip(1).index(), Line::Bus(1).index());
        let mut windows = Vec::new();
        for button in [("name", strip), ("name", bus), ("effects", strip), ("effects", bus), ("device", 1)] {
            rig.act(cx, |w, cx| w.click(button, cx));
            let new = opened(cx);
            assert_eq!(new.len(), 1, "{button:?}");
            windows.extend(new);
            rig.act(cx, |w, cx| press_on(w, button, "space", cx));
            if button.0 != "effects" {
                rig.act(cx, |w, cx| w.right_click(button, cx));
            }
            show(cx, Page::Mixer);
            rig.act(cx, |w, cx| w.click(button, cx));
            assert_eq!(opened(cx), [], "{button:?}");
            show(cx, Page::AudioFlow);
        }
        // The keyboard alone opens them, too.
        for button in [("name", 2usize), ("effects", 2), ("device", 2)] {
            rig.act(cx, |w, cx| press_on(w, button, "space", cx));
            assert_eq!(opened(cx).len(), 1, "{button:?}");
        }
        rig.act(cx, |w, _| {
            assert!(w.try_find(("device", 4usize)).is_some() && w.try_find(("device", 5usize)).is_none());
        });

        // The bus goes to the device, which comes to the page with it.
        let device =
            |cx: &mut TestAppContext| rig.act(cx, |w, _| w.find(("device", 1usize)).label().unwrap().to_owned());
        assert_eq!(device(cx), "Bus 2, output device: None");
        cx.update_window(windows[4], |_, w, cx| {
            w.render_frame(cx);
            let row = (0..3usize).find(|i| w.find(("WDM", *i)).label().unwrap().starts_with("Headphones"));
            w.click(("WDM", row.unwrap()), cx);
        })
        .unwrap();
        rig.wait(cx, 1000);
        assert_eq!(rig.take_writes(), ["Bus[1].device.wdm=Headphones"]);
        assert!(rig.lines(cx, |_| true).contains(&"A2 > Headphones".to_owned()));
        assert_eq!((device(cx).as_str(), rig.shown(cx, 3).len()), ("Bus 2, output device: Headphones", 2));

        // A new name is on both pages.
        cx.update_window(windows[0], |_, w, cx| {
            w.render_frame(cx);
            w.click("new-name", cx);
            w.input("Music", cx);
            w.press("enter", cx);
        })
        .unwrap();
        rig.wait(cx, 1000);
        assert_eq!(rig.take_writes(), ["Strip[1].Label=Music"]);
        for page in [Page::Mixer, Page::AudioFlow] {
            show(cx, page);
            let name = rig.act(cx, |w, _| w.find(("name", strip)).label().unwrap().to_owned());
            assert_eq!(name, "Strip 2 · Hardware In 2: Music");
        }
        std::fs::remove_file(path).unwrap();
    }

    /// Let go where it began, which is a click as well.
    #[gpui_kit::test]
    fn a_drag_that_begins_at_a_name_opens_no_window(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, 1790., 830.);
        for button in [("name", 1usize), ("effects", 1), ("name", 9), ("effects", 9), ("device", 1)] {
            let place = rig.act(cx, |w, _| w.find(button).bounds().center());
            rig.grab_at(cx, place);
            assert!(rig.act(cx, |w, _| w.try_find("dragged").is_some()), "{button:?}");
            rig.release(cx);
            assert_eq!(cx.windows().len(), 1, "{button:?}");
        }
        assert_eq!((rig.take_writes(), rig.errors(cx)), (vec![], 0));
    }

    /// In a window that is too small for the lists and for the four sections.
    #[gpui_kit::test]
    fn the_tab_key_reaches_every_control_and_brings_it_into_sight(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, 1000., 500.);
        let names = ["flow-mute", "take-off", "connect", "name", "effects", "mute", "device"];
        let all = || names.into_iter().flat_map(|name| (0..302usize).map(move |i| (name, i)));
        let mut left: HashSet<_> = rig.act(cx, |w, _| all().filter(|control| w.try_find(*control).is_some()).collect());
        let mut sliders: HashSet<_> =
            ["game, volume", "Strip 8, level", "Bus 8, level", "Speakers (Example), volume"].into();
        // Strips and buses are reached by their names, the others by themselves.
        let page = shell(cx, rig.window).read_with(cx, |shell, _| shell.flow_page.clone());
        let mut items: Vec<_> = rig.act(cx, |_, cx| {
            let focus = page.read(cx).focus.iter().filter(|(id, _)| !matches!(id, Id::Line(_)));
            focus.map(|(_, focus)| focus.item.clone()).collect()
        });
        assert_eq!(items.len(), 4);
        // 3 sources, 8 strips, 8 buses and a device.
        assert_eq!(left.len(), 3 * 2 + 1 + 8 * 4 + 8 * 4 + 5 + 2, "{left:?}");
        for _ in 0..150 {
            if left.is_empty() && sliders.is_empty() && items.is_empty() {
                return;
            }
            rig.act(cx, |w, cx| w.press("tab", cx));
            rig.act(cx, |w, _| {
                let is_seen = |bounds: Bounds<Pixels>| {
                    let page = w.find("flow-lines").bounds();
                    page.union(&bounds) == page
                };
                for control in left.clone() {
                    let found = w.find(control);
                    if found.focused() == Some(true) {
                        assert!(!found.label().unwrap_or_default().is_empty(), "{control:?} has no name");
                        assert!(is_seen(found.bounds()), "{control:?} is out of sight: {:?}", found.bounds());
                        left.remove(&control);
                    }
                }
                sliders.retain(|label| w.find_by_label(label).focused() != Some(true));
                items.retain(|item| !item.is_focused(w));
            });
        }
        panic!("not reached: {left:?} {sliders:?} {} items", items.len());
    }

    #[gpui_kit::test]
    fn an_item_without_a_volume_says_why(cx: &mut TestAppContext) {
        let (path, mut settings) = saved("no-volume");
        settings.applications.insert("closed.exe".into(), Application::new("closed".into(), None, false));
        settings.outputs = vec![Output { name: "Interface".into(), kind: Kind::Asio }];
        let rig = Rig::with(cx, 1790., 830., settings);
        for (place, reason) in [(1usize, "No volume until it plays"), (301, "No volume of its own: use its bus")] {
            rig.act(cx, |w, _| {
                assert_eq!(w.find(("no-volume", place)).label(), Some(reason));
                assert_eq!(w.find(("flow-mute", place)).disabled(), Some(true));
            });
        }
        let _ = std::fs::remove_file(path);
    }

    #[gpui_kit::test]
    fn the_bars_show_the_sound_only_while_the_page_is_seen(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, 1790., 830.);
        let device = |id: &str| Item::Device(id.into());
        let talk = Item::Program { program: "talk.exe".into(), device: "Strip(0)".into() };
        let items = [device("input Microphone (Example)"), talk, device("output Speakers (Example)")];
        rig.programs.peaks.lock().unwrap().extend(items.map(|item| (item, 0.1)));
        rig.voicemeeter.state().levels.insert((Stage::Input, 0), 0.1);
        let shell = shell(cx, rig.window);
        let bars = |cx: &mut TestAppContext| {
            rig.wait(cx, 100);
            rig.act(cx, |w, cx| {
                let bars = shell.read(cx).meters.read(cx).bars(cx);
                VOLUMES.map(|(place, ..)| {
                    let item = w.find(("flow-item", place)).bounds();
                    bars.iter().filter(|(bar, ..)| item.contains(&bar.origin)).map(|bar| bar.2).next()
                })
            })
        };
        assert_eq!(bars(cx), [Some(1.); 3]);
        rig.act(cx, |w, cx| {
            let strip = w.find(("flow-item", 100usize)).bounds();
            assert!(shell.read(cx).meters.read(cx).bars(cx).iter().any(|(bar, ..)| strip.contains(&bar.origin)));
        });
        // The lines are drawn again with the page, not with the bars.
        let (page, meters, lines) =
            shell.read_with(cx, |shell, _| (shell.flow_page.clone(), shell.meters.clone(), shell.lines.clone()));
        let drawn = Rc::new(RefCell::new(0));
        let count = drawn.clone();
        cx.update(|cx| cx.observe(&lines, move |_, _| *count.borrow_mut() += 1).detach());
        cx.update(|cx| meters.update(cx, |_, cx| cx.notify()));
        assert_eq!(*drawn.borrow(), 0);
        cx.update(|cx| page.update(cx, |_, cx| cx.notify()));
        assert_eq!(*drawn.borrow(), 1);
        // The microphone does not go to the application: its bar is dimmed with it.
        let microphone = rig.act(cx, |w, _| w.find(("flow-item", 0usize)).bounds().center());
        rig.mouse(cx, microphone - point(px(0.), px(12.)), false);
        assert_eq!(bars(cx), [Some(1.), Some(DIM), Some(1.)]);
        // Muted: none.
        rig.programs.change(|listing| listing.outputs[0].volume.mute = true);
        rig.wait(cx, 1000);
        assert_eq!(bars(cx)[2], None);

        let reads = || rig.programs.peak_reads.swap(0, std::sync::atomic::Ordering::Relaxed);
        shell.update(cx, |shell, _| shell.visible = false);
        advance(cx, 40);
        reads();
        advance(cx, 200);
        assert_eq!(reads(), 0);
        shell.update(cx, |shell, _| shell.visible = true);
        advance(cx, 200);
        assert!(reads() > 5);
        // The sliders of this page are forgotten on the other one.
        shell.update(cx, |shell, cx| shell.go(Page::Mixer, cx));
        rig.act(cx, |_, _| ());
        advance(cx, 40);
        reads();
        advance(cx, 200);
        assert_eq!(reads(), 0);
    }

    #[gpui_kit::test]
    fn dots_move_only_where_sound_is_and_only_while_the_page_is_seen(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, 1790., 830.);
        let shell = shell(cx, rig.window);
        let dots = shell.read_with(cx, |shell, _| shell.dots.clone());
        let pictures = Rc::new(RefCell::new(0));
        let count = pictures.clone();
        cx.update(|cx| cx.observe(&dots, move |_, _| *count.borrow_mut() += 1).detach());
        let pictures = |cx: &mut TestAppContext| {
            pictures.replace(0);
            rig.wait(cx, 1000);
            pictures.replace(0)
        };
        let moving = |cx: &mut TestAppContext| {
            rig.act(cx, |_, _| ());
            let curves = dots.read_with(cx, |dots, _| dots.curves());
            let mut lines: Vec<_> = curves.iter().map(|curve| line_name(&curve.route)).collect();
            lines.sort();
            lines
        };
        assert_eq!((pictures(cx), moving(cx)), (0, vec![]), "silence");

        let talk = Item::Program { program: "talk.exe".into(), device: "Strip(0)".into() };
        rig.programs.peaks.lock().unwrap().insert(talk, 0.1);
        rig.voicemeeter.state().levels.extend([((Stage::Input, 0), 0.1), ((Stage::Output, 0), 0.1)]);
        let about_30 = 25..=34;
        let drawn = pictures(cx);
        assert!(about_30.contains(&drawn), "{drawn}");
        let heard = ["A1 > Speakers (Example)", "Hardware In 1 > A1", "Hardware In 1 > B1", "talk.exe > Hardware In 1"];
        assert_eq!(moving(cx), sorted(&heard));
        // To the right.
        let place = |cx: &mut TestAppContext| {
            dots.read_with(cx, |dots, cx| dots.places(cx.background_executor().now()).into_iter().fold(1., f32::min))
        };
        let before = place(cx);
        advance(cx, 20);
        let moved = (place(cx) - before).rem_euclid(1. / DOTS as f32);
        assert!((moved - 0.01).abs() < 0.001, "{moved}");

        // Without animations the lines are only drawn when one begins or stops.
        cx.update(|cx| cx.set_reduce_motion(true));
        assert_eq!((pictures(cx), moving(cx)), (0, sorted(&heard)));
        cx.update(|cx| cx.set_reduce_motion(false));

        shell.update(cx, |shell, _| shell.visible = false);
        rig.wait(cx, 100);
        assert_eq!((pictures(cx), moving(cx)), (0, vec![]), "minimized");
        shell.update(cx, |shell, _| shell.visible = true);
        assert!(about_30.contains(&pictures(cx)));
        shell.update(cx, |shell, cx| shell.go(Page::Mixer, cx));
        rig.wait(cx, 100);
        assert_eq!(pictures(cx), 0, "the other page");
        shell.update(cx, |shell, cx| shell.go(Page::AudioFlow, cx));
        assert!(about_30.contains(&pictures(cx)));

        rig.voicemeeter.put("Strip[0].Mute", 1.0);
        rig.wait(cx, 500);
        assert_eq!(moving(cx), sorted(&["A1 > Speakers (Example)", "talk.exe > Hardware In 1"]));
        rig.programs.peaks.lock().unwrap().clear();
        rig.voicemeeter.state().levels.clear();
        rig.wait(cx, 500);
        assert_eq!((pictures(cx), moving(cx)), (0, vec![]));
    }

    #[gpui_kit::test]
    fn what_did_not_work_is_told_and_the_real_line_is_shown(cx: &mut TestAppContext) {
        let (path, settings) = saved("refused");
        let rig = Rig::with(cx, 1790., 830., settings);
        // Voicemeeter refuses.
        rig.voicemeeter.state().refuse.insert("Strip[7].B1".into());
        rig.grab(cx, 107);
        rig.hold(cx, 205);
        rig.release(cx);
        assert_eq!((rig.errors(cx), rig.lines(cx, |_| true)), (1, sorted(&ALL)));
        // Windows refuses.
        *rig.programs.refuse.lock().unwrap() = Some("no".into());
        rig.grab(cx, 2);
        rig.hold(cx, 107);
        rig.release(cx);
        assert_eq!((rig.errors(cx), rig.lines(cx, |_| true)), (2, sorted(&ALL)));
        *rig.programs.refuse.lock().unwrap() = None;
        // The application chooses its device itself.
        rig.programs.stubborn.lock().unwrap().insert("talk.exe".into());
        let sound = Item::Program { program: "talk.exe".into(), device: "Strip(0)".into() };
        rig.programs.peaks.lock().unwrap().insert(sound, 0.2);
        // The messages go away by themselves.
        rig.wait(cx, 10_000);
        assert_eq!(rig.errors(cx), 0);
        rig.grab(cx, 2);
        rig.hold(cx, 107);
        rig.release(cx);
        rig.wait(cx, 3000);
        assert_eq!((rig.errors(cx), rig.lines(cx, |_| true)), (1, sorted(&ALL)));
        assert_eq!(rig.take_writes(), ["talk.exe → Strip(7)"]);
        std::fs::remove_file(path).unwrap();
        // The settings cannot be saved.
        let rig = Rig::new(cx, 1790., 830.);
        rig.grab(cx, 2);
        rig.hold(cx, 107);
        rig.release(cx);
        assert_eq!((rig.errors(cx), rig.lines(cx, |_| true)), (1, sorted(&ALL)));
    }

    #[test]
    fn the_headings_use_the_words_of_the_user() {
        let words = |strip: &str, bus: &str| titles(&Words { strip: strip.into(), bus: bus.into() });
        assert_eq!(words("Strip", "Bus")[1..3], ["Inputs (Strips)", "Outputs (Buses)"]);
        assert_eq!(words("Channel", "Mix")[1..3], ["Inputs (Channel)", "Outputs (Mix)"]);
    }
}
