//! The Mixer page: a grid of strips by buses.

use crate::device_names::{DeviceNames, Format, VirtualDevice};
use crate::effects::{self, Effects};
use crate::mixer::{Cell, Connection, DEVICE_BUSES, Line, MAX_LEVEL, METER_FALL, MIN_LEVEL, Mixer};
use crate::outputs::{Applications, Outputs, program_icon};
use crate::programs::{Item, Programs, SYSTEM_SOUNDS, Volume};
use crate::properties::{self, Properties};
use crate::settings::Settings;
use crate::sources::{Source, Sources, add_program};
use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::scroll::{ScrollableElement as _, ScrollbarAxis::Both};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, WindowExt as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, Bounds, ClickEvent, ContentMask, Context, DragMoveEvent, Element, ElementId,
    Entity, FocusHandle, GlobalElementId, InspectorElementId, KeyDownEvent, LayoutId, MouseButton, MouseDownEvent,
    Pixels, Point, Role, ScrollEvent, ScrollHandle, SharedString, Window, canvas, div, fill, point, px, rgb, size,
    white,
};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

const CELL_WIDTH: Pixels = px(168.);
const CELL_HEIGHT: Pixels = px(76.);
const STRIP_WIDTH: Pixels = px(316.);
const BUS_HEIGHT: Pixels = px(176.);
/// One line under an open strip, and the button below them.
const SOURCE_HEIGHT: Pixels = px(32.);
const ADD_HEIGHT: Pixels = px(40.);
/// How long a strip takes to open or close.
const SLIDE: Duration = Duration::from_millis(150);
/// How much bigger the sliders are than the usual ones.
const SLIDER_SCALE: f32 = 1.25;
/// The width of the knob at that scale.
const KNOB: Pixels = px(20.);
const GREEN: u32 = 0x4caf50;
const METER: u32 = 0x69df6f;
const THUMB: u32 = 0x6fbbf5;
const MUTED_TILE: u32 = 0x341d19;
/// Cells under the mouse.
const TILE_HOVER: u32 = 0x363636;
const MUTED_HOVER: u32 = 0x4d2a24;
const MUTED_TRACK: u32 = 0x6a4a45;

#[derive(Clone, Copy)]
enum Fader {
    Cell(usize, usize),
    Heading(Line),
}

impl Fader {
    fn set(self, mixer: &mut Mixer, level: f32) {
        match self {
            Self::Cell(strip, bus) => mixer.set_level(strip, bus, level),
            Self::Heading(Line::Strip(i)) => mixer.set_strip_level(i, level),
            Self::Heading(Line::Bus(i)) => mixer.set_bus_level(i, level),
        }
    }
}

/// The windows a strip or bus can have.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Extra {
    Properties,
    Effects,
    Output,
    Sources,
}

/// What a slider is for.
#[derive(Clone)]
enum Control {
    Fader(Fader),
    Source(Item),
}

/// Where the page has drawn a slider.
struct Track {
    control: Control,
    /// Where its knob is, from 0 to 1.
    place: f32,
    knob: Pixels,
    bounds: Bounds<Pixels>,
    /// The rest is scrolled out of sight.
    visible: Bounds<Pixels>,
}

type Tracks = Rc<RefCell<Vec<Track>>>;

/// The bars that move with the sound, on the scale of the sliders. They lie over the page, so that it is not
/// drawn again for each movement.
pub struct Meters {
    mixer: Entity<Mixer>,
    tracks: Tracks,
    /// How loud the sources are, from 0 to 1.
    sources: HashMap<Item, f32>,
}

impl Meters {
    /// The sources whose sliders are on the page.
    pub fn sources(&self) -> Vec<Item> {
        let tracks = self.tracks.borrow();
        let sources = tracks.iter().filter_map(|track| match &track.control {
            Control::Source(item) => Some(item.clone()),
            Control::Fader(_) => None,
        });
        sources.collect()
    }

    /// Takes over the peaks of the sources that are shown. Call it every 20 ms. Returns whether a bar moved.
    /// They rise at once and fall slowly, as those of the strips do.
    pub fn hear(&mut self, peaks: Vec<(Item, f32)>) -> bool {
        let loudness = |(item, peak): (Item, f32)| {
            // From -60 to 0 dB.
            let now = (1.0 - 20.0 * peak.log10() / MIN_LEVEL).clamp(0.0, 1.0);
            let before = self.sources.get(&item).copied().unwrap_or(0.0);
            (item, now.max(before + METER_FALL / MIN_LEVEL))
        };
        let heard = peaks.into_iter().map(loudness).collect();
        std::mem::replace(&mut self.sources, heard) != self.sources
    }

    /// The bars to draw, and the part of the window each may cover.
    pub fn bars(&self, cx: &App) -> Vec<(Bounds<Pixels>, Bounds<Pixels>)> {
        let mixer = self.mixer.read(cx);
        let mut bars = Vec::new();
        for Track { control, place, knob: thumb, bounds, visible } in &*self.tracks.borrow() {
            let end = match control {
                Control::Fader(Fader::Cell(strip, bus)) => part(mixer.cell_meter(*strip, *bus)),
                Control::Fader(Fader::Heading(Line::Strip(i))) => part(mixer.strip_meter(*i)),
                Control::Fader(Fader::Heading(Line::Bus(i))) => part(mixer.bus_meter(*i)),
                // Windows measures before the volume: the loudest sound reaches the knob.
                Control::Source(item) => place * self.sources.get(item).copied().unwrap_or(0.0),
            };
            let (end, knob) = (bounds.size.width * end, bounds.size.width * *place);
            // On both sides of the knob, not over it.
            for (from, to) in [(px(0.), end.min(knob - *thumb / 2.)), (knob + *thumb / 2., end)] {
                if to > from {
                    let origin = bounds.origin + point(from, px(0.));
                    bars.push((Bounds::new(origin, size(to - from, bounds.size.height)), *visible));
                }
            }
        }
        bars
    }
}

impl Render for Meters {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        // Asked for only while painting: by then the page below has noted its sliders.
        let paint = move |_, _, window: &mut Window, cx: &mut App| {
            for (bar, visible) in this.read(cx).bars(cx) {
                window.with_content_mask(Some(ContentMask { bounds: visible }), |window| {
                    window.paint_quad(fill(bar, rgb(METER)));
                });
            }
        };
        canvas(|_, _, _| (), paint).absolute().size_full()
    }
}

pub struct MixerPage {
    mixer: Entity<Mixer>,
    settings: Entity<Settings>,
    devices: Option<Arc<dyn DeviceNames>>,
    sources: Entity<Sources>,
    programs: Option<Arc<dyn Programs>>,
    /// The strips whose sources are shown. Not saved: the page starts with all of them closed.
    open_strips: HashSet<usize>,
    /// The strips that are opening or closing: how far each was open when that began, from 0 to 1, and when.
    sliding: HashMap<usize, (f32, Instant)>,
    /// The time of the frame that is drawn, so that all its parts move together.
    frame: Instant,
    /// The sliders of the sources that have been shown.
    volumes: HashMap<Item, Entity<SliderState>>,
    /// The formats of the Voicemeeter devices in Windows.
    formats: HashMap<Line, Format>,
    /// The open windows of the strips and buses; `None` while one is opening.
    windows: HashMap<(Line, Extra), Option<AnyWindowHandle>>,
    scroll: ScrollHandle,
    name_focus: Vec<FocusHandle>,
    cell_focus: Vec<FocusHandle>,
    /// The faders of the cells, row by row.
    levels: Vec<Entity<SliderState>>,
    /// The faders of the headings, by `Line::index`.
    overall: Vec<Entity<SliderState>>,
    tracks: Tracks,
    /// The strip or bus being dragged, and the gap it would go to.
    target: Option<(Line, usize)>,
}

impl MixerPage {
    pub fn new(
        mixer: Entity<Mixer>,
        settings: Entity<Settings>,
        devices: Option<Arc<dyn DeviceNames>>,
        sources: Entity<Sources>,
        programs: Option<Arc<dyn Programs>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&sources, |_, _, cx| cx.notify()).detach();
        cx.observe_in(&mixer, window, Self::mixer_changed).detach();
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        // A new size can move the cells; they are drawn first and the headings follow one frame later.
        cx.observe_window_bounds(window, |_, window, cx| cx.on_next_frame(window, |_, _, cx| cx.notify())).detach();
        let levels = (0..64).map(|i| slider(cx, Fader::Cell(i / 8, i % 8))).collect();
        let overall = Line::all().map(|line| slider(cx, Fader::Heading(line))).collect();
        Self {
            mixer,
            settings,
            devices,
            sources,
            programs,
            open_strips: HashSet::new(),
            sliding: HashMap::new(),
            frame: cx.background_executor().now(),
            volumes: HashMap::new(),
            formats: HashMap::new(),
            windows: HashMap::new(),
            levels,
            overall,
            tracks: Tracks::default(),
            target: None,
            scroll: ScrollHandle::new(),
            cell_focus: (0..64).map(|_| cx.focus_handle().tab_stop(true).tab_index(0)).collect(),
            name_focus: Line::all().map(|_| cx.focus_handle()).collect(),
        }
    }

    /// Whether the sources of a strip are shown.
    pub fn shows_sources(&self) -> bool {
        !self.open_strips.is_empty()
    }

    pub fn meters(&self) -> Meters {
        Meters { mixer: self.mixer.clone(), tracks: self.tracks.clone(), sources: HashMap::new() }
    }

    fn mixer_changed(&mut self, mixer: Entity<Mixer>, window: &mut Window, cx: &mut Context<Self>) {
        for error in mixer.update(cx, |mixer, _| mixer.take_errors()) {
            window.push_notification(Notification::error(error), cx);
        }
        let state = mixer.read(cx);
        let cells = (0..8).flat_map(|i| state.strip(i).levels);
        let overall = (0..8).map(|i| state.strip(i).level).chain((0..8).map(|i| state.bus(i).level));
        let levels: Vec<f32> = cells.chain(overall).collect();
        for (fader, level) in self.levels.iter().chain(&self.overall).zip(levels) {
            if fader.read(cx).value().end() != level {
                fader.update(cx, |fader, cx| fader.set_value(level, window, cx));
            }
        }
        cx.notify();
    }

    fn change(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut Mixer)) {
        self.mixer.update(cx, |mixer, cx| {
            change(mixer);
            cx.notify();
        });
    }

    #[cfg(test)]
    pub fn set_inputs_for_test(&mut self, inputs: Vec<crate::remote::Output>, cx: &mut Context<Self>) {
        self.change(cx, |mixer| mixer.set_inputs(inputs));
    }

    pub fn set_formats(&mut self, devices: &[VirtualDevice], cx: &mut Context<Self>) {
        self.formats = devices.iter().filter_map(|device| Some((device.pin, device.format?))).collect();
        cx.notify();
    }

    /// How far the cells are scrolled. The handle itself may be beyond the end until the next frame.
    fn limit(&self, offset: Point<Pixels>) -> Point<Pixels> {
        offset.max(&-self.scroll.max_offset()).min(&Point::default())
    }

    /// The cells scroll by themselves; this lets the wheel work over the headings too.
    fn scroll(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(window.line_height());
        self.scroll.set_offset(self.limit(self.scroll.offset() + delta));
        cx.notify();
    }

    fn relocate(&mut self, line: Line, gap: usize, window: &mut Window, cx: &mut Context<Self>) {
        let saved = self.settings.update(cx, |settings, cx| {
            cx.notify();
            settings.change(|s| s.relocate(line, gap))
        });
        if let Err(e) = saved {
            log::error!("the new order cannot be saved: {e}");
            window.push_notification(Notification::error(format!("The new order cannot be saved: {e}")), cx);
        }
    }

    fn dragged(&mut self, event: &DragMoveEvent<Line>, _: &mut Window, cx: &mut Context<Self>) {
        let line = *event.drag(cx);
        let mouse = event.event.position;
        let cells = event.bounds.origin + point(STRIP_WIDTH, BUS_HEIGHT) + self.limit(self.scroll.offset());
        let gap = match line {
            Line::Strip(_) => {
                let distance = |gap: &usize| (mouse.y - cells.y - self.top(*gap, cx)).abs();
                (0..=8).min_by(|a, b| distance(a).as_f32().total_cmp(&distance(b).as_f32())).unwrap_or(0)
            }
            Line::Bus(_) => ((mouse.x - cells.x) / CELL_WIDTH).round().clamp(0., 8.) as usize,
        };
        let place = self.settings.read(cx).place(line);
        let moves = event.bounds.contains(&mouse) && gap != place && gap != place + 1;
        let target = moves.then_some((line, gap));
        if self.target != target {
            self.target = target;
            cx.notify();
        }
    }

    fn dropped(&mut self, line: &Line, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((_, gap)) = self.target.take().filter(|(target, _)| target == line) {
            self.relocate(*line, gap, window, cx);
        }
    }

    fn dropped_program(&mut self, dragged: &DraggedProgram, to: usize, window: &mut Window, cx: &mut Context<Self>) {
        if dragged.strip == to {
            return;
        }
        let program = (dragged.program.as_str(), &*dragged.title);
        if let Err(e) = add_program(&self.sources, &self.settings, program, None, to, cx) {
            window.push_notification(Notification::error(format!("{} cannot be moved: {e}", dragged.title)), cx);
        }
    }

    /// Alt and an arrow key do the same as dragging.
    fn key_on_name(&mut self, line: Line, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !event.keystroke.modifiers.alt {
            return;
        }
        let place = self.settings.read(cx).place(line);
        let gap = match (line, event.keystroke.key.as_str()) {
            (Line::Strip(_), "up") | (Line::Bus(_), "left") if place > 0 => place - 1,
            (Line::Strip(_), "down") | (Line::Bus(_), "right") if place < 7 => place + 2,
            _ => return,
        };
        cx.stop_propagation();
        self.relocate(line, gap, window, cx);
    }

    fn sources_of(&self, strip: usize, cx: &App) -> Vec<Source> {
        self.sources.read(cx).of(strip, self.mixer.read(cx), self.settings.read(cx))
    }

    /// The height of the part under a strip.
    fn sources_height(&self, strip: usize, cx: &App) -> Pixels {
        if !self.is_shown(strip) {
            return px(0.);
        }
        (SOURCE_HEIGHT * self.sources_of(strip, cx).len() as f32 + ADD_HEIGHT) * self.openness(strip, self.frame)
    }

    /// Open, or not yet closed.
    fn is_shown(&self, strip: usize) -> bool {
        self.open_strips.contains(&strip) || self.sliding.contains_key(&strip)
    }

    /// How far a strip is open, from 0 to 1. Fast at first, then slower.
    fn openness(&self, strip: usize, now: Instant) -> f32 {
        let end = if self.open_strips.contains(&strip) { 1.0 } else { 0.0 };
        let Some((start, since)) = self.sliding.get(&strip) else { return end };
        let left = 1.0 - (now - *since).as_secs_f32() / SLIDE.as_secs_f32();
        end + (start - end) * left.clamp(0.0, 1.0).powi(3)
    }

    /// Where the strip at a place starts, below the buses.
    fn top(&self, place: usize, cx: &App) -> Pixels {
        let above = self.settings.read(cx).strips().into_iter().take(place);
        above.map(|strip| CELL_HEIGHT + self.sources_height(strip, cx)).fold(px(0.), |sum, height| sum + height)
    }

    /// Creates the sliders of the open strips and moves them to the volumes Windows reports.
    fn update_volumes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for strip in self.open_strips.clone() {
            for source in self.sources_of(strip, cx) {
                let Ok((item, volume)) = source.volume else { continue };
                let slider = self.volumes.entry(item.clone()).or_insert_with(|| {
                    let slider = cx.new(|_| SliderState::new().min(0.).max(100.).step(1.));
                    cx.subscribe(&slider, move |this, _, event: &SliderEvent, cx| {
                        if let SliderEvent::Change(level) = event {
                            let (level, now) = (level.end() / 100., cx.background_executor().now());
                            this.change_source(cx, |sources| sources.set_level(item.clone(), level, now));
                        }
                    })
                    .detach();
                    slider
                });
                let level = (volume.level * 100.).round();
                if slider.read(cx).value().end() != level {
                    slider.update(cx, |slider, cx| slider.set_value(level, window, cx));
                }
            }
        }
    }

    fn change_source(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut Sources)) {
        self.sources.update(cx, |sources, cx| {
            change(sources);
            cx.notify();
        });
    }

    /// The input device and the programs of a strip, and a button to add more.
    fn sources_list(&self, strip: usize, cx: &Context<Self>) -> impl IntoElement + use<> {
        let line = Line::Strip(strip);
        let sources = self.sources_of(strip, cx);
        let rows: Vec<_> =
            sources.into_iter().enumerate().map(|(i, source)| self.source(strip, i, source, cx)).collect();
        let text = if strip < DEVICE_BUSES { "Add application or device" } else { "Add application" };
        let add = Button::new(("add-source", strip))
            .ghost()
            .small()
            .w_full()
            .justify_start()
            .icon(IconName::Plus)
            .label(text)
            .accessibility_label(format!("{}, {}", self.word(line, cx), text.to_lowercase()))
            .on_click(cx.listener(move |this, _, _, cx| this.open_sources(strip, cx)));
        tile(false, cx)
            .group_drag_over::<DraggedProgram>(strip_group(strip), |style| style.border_color(rgb(THUMB)))
            .w(STRIP_WIDTH)
            .h(self.sources_height(strip, cx))
            .v_flex()
            .overflow_hidden()
            .children(rows)
            // Without the border of the tile. It keeps its height while the strip opens.
            .child(div().flex_none().h(ADD_HEIGHT - px(4.)).h_flex().px_1().child(add))
    }

    /// One line under a strip. A program can be dragged to another strip by its icon or name.
    fn source(&self, strip: usize, i: usize, source: Source, cx: &Context<Self>) -> impl IntoElement + use<> {
        let index = strip * 100 + i;
        let grey = cx.theme().muted_foreground;
        let title = SharedString::from(source.title);
        let tooltip = title.clone();
        let icon = match &source.program {
            Some(program) => program_icon(self.sources.read(cx).icon(program), cx),
            None => Icon::new(IconName::Mic).small().text_color(grey).into_any_element(),
        };
        let name = div()
            .id(("source-title", index))
            .test_support()
            .flex_1()
            .min_w_0()
            .h_full()
            .h_flex()
            .gap_2()
            .child(icon)
            .child(div().flex_1().min_w_0().truncate().text_sm().child(title.clone()))
            .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx));
        // Windows' own sounds cannot be moved.
        let name = match source.program.filter(|program| program != SYSTEM_SOUNDS) {
            Some(program) => {
                let (dragged, title) = (DraggedProgram { program, title: title.clone(), strip }, title.clone());
                name.cursor_grab()
                    .on_drag(dragged, move |_, mouse, _, cx| cx.new(|_| Dragged { name: title.clone(), mouse }))
            }
            None => name,
        };
        let row = div()
            .id(("source", index))
            .role(Role::Group)
            .aria_label(title.clone())
            .test_support()
            .flex_none()
            .h(SOURCE_HEIGHT)
            .h_flex()
            .gap_1()
            .px_2()
            .child(name);
        let (item, Volume { level, mute }) = match source.volume {
            Ok(volume) => volume,
            Err(note) => return row.child(div().flex_none().text_xs().text_color(grey).child(note)),
        };
        let slider = self.volumes.get(&item).map(|slider| {
            let slider = Slider::new(slider)
                .accessibility_label(format!("{title}, volume"))
                .bg(if mute { rgb(MUTED_TRACK) } else { rgb(GREEN).opacity(0.4) })
                .text_color(rgb(THUMB));
            self.with_track(slider, Control::Source(item.clone()), level, KNOB / SLIDER_SCALE, !mute)
        });
        let button = speaker(("source-mute", index), !mute, cx)
            .toggled(mute)
            .accessibility_label(format!("Mute {title}"))
            .tooltip(if mute { "Unmute" } else { "Mute" })
            .on_click(cx.listener(move |this, _, _, cx| {
                let now = cx.background_executor().now();
                this.change_source(cx, |sources| sources.set_mute(item.clone(), !mute, now));
            }));
        row.child(button)
            .child(div().flex_none().w(px(92.)).px_1().children(slider))
            .child(div().flex_none().w(px(34.)).h_flex().justify_end().text_xs().child(format!("{:.0}%", level * 100.)))
    }

    /// A line where the dragged strip or bus would go.
    fn mark(&self, strips: bool, cx: &App) -> Option<impl IntoElement + use<>> {
        let (line, gap) = self.target.filter(|_| cx.has_active_drag())?;
        let mark = div().absolute().bg(rgb(THUMB));
        match line {
            Line::Strip(_) if strips => Some(mark.left_0().w_full().h(px(4.)).top(self.top(gap, cx) - px(2.))),
            Line::Bus(_) if !strips => Some(mark.top_0().h_full().w(px(4.)).left(CELL_WIDTH * gap as f32 - px(2.))),
            _ => None,
        }
    }

    pub fn open_properties(&mut self, line: Line, cx: &mut Context<Self>) {
        let title = format!("{} · {}", self.word(line, cx), line.position());
        let (mixer, settings, devices) = (self.mixer.clone(), self.settings.clone(), self.devices.clone());
        self.open(line, Extra::Properties, title.clone(), px(760.), cx, move |window, cx| {
            cx.new(|cx| Properties::new(line, title, mixer, settings, devices, window, cx))
        });
    }

    pub fn open_effects(&mut self, line: Line, cx: &mut Context<Self>) {
        let title = format!("{} · {} · Sound effects", self.word(line, cx), line.position());
        self.open(line, Extra::Effects, title.clone(), effects::window_height(line), cx, move |_, cx| {
            cx.new(|_| Effects { line, title })
        });
    }

    pub fn open_outputs(&mut self, bus: usize, cx: &mut Context<Self>) {
        let line = Line::Bus(bus);
        let title = format!("{} · {} · Output device", self.word(line, cx), line.position());
        let mixer = self.mixer.clone();
        self.open(line, Extra::Output, title.clone(), px(720.), cx, move |window, cx| {
            cx.new(|cx| Outputs::new(line, title, mixer, None, window, cx))
        });
    }

    pub fn open_sources(&mut self, strip: usize, cx: &mut Context<Self>) {
        let line = Line::Strip(strip);
        let title = format!("{} · {} · Add", self.word(line, cx), line.position());
        let (mixer, sources) = (self.mixer.clone(), self.sources.clone());
        let (settings, programs) = (self.settings.clone(), self.programs.clone());
        self.open(line, Extra::Sources, title.clone(), px(720.), cx, move |window, cx| {
            cx.new(|cx| {
                let applications = Applications::new(sources, settings, programs, window, cx);
                Outputs::new(line, title, mixer, Some(applications), window, cx)
            })
        });
    }

    pub fn toggle_sources(&mut self, strip: usize, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        if !cx.reduce_motion() {
            self.sliding.insert(strip, (self.openness(strip, now), now));
        }
        if !self.open_strips.remove(&strip) {
            self.open_strips.insert(strip);
        }
        // The cells are drawn first; the headings follow one frame later if the end of the page moves.
        cx.notify();
    }

    /// Opens the window, or brings it to the front if it is already open.
    fn open<V: Render>(
        &mut self,
        line: Line,
        extra: Extra,
        title: String,
        height: Pixels,
        cx: &mut Context<Self>,
        build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
    ) {
        let key = (line, extra);
        match self.windows.get(&key) {
            Some(None) => return,
            Some(Some(window)) if window.update(cx, |_, window, _| window.activate_window()).is_ok() => return,
            _ => self.windows.insert(key, None),
        };
        let window = gpui_kit::open_window(properties::window_options(&title, height, cx), cx, build);
        cx.spawn(async move |this, cx| {
            let opened = window.await.inspect_err(|e| log::error!("the window \"{title}\" does not open: {e}"));
            this.update(cx, |this, _| match opened {
                Ok((window, _)) => this.windows.insert(key, Some(window)),
                Err(_) => this.windows.remove(&key),
            })
            .ok();
        })
        .detach();
    }

    fn word(&self, line: Line, cx: &App) -> String {
        self.settings.read(cx).words.of(line)
    }

    /// The name set in Voicemeeter, or the position if there is none.
    fn name(&self, line: Line, cx: &App) -> String {
        let mixer = self.mixer.read(cx);
        let name = match line {
            Line::Strip(i) => mixer.strip(i).name,
            Line::Bus(i) => mixer.bus(i).name,
        };
        if name.is_empty() { line.position().into() } else { name }
    }

    /// The icon the user chose.
    fn icon(&self, line: Line, cx: &App) -> Option<impl IntoElement + use<>> {
        let icon = self.settings.read(cx).icon(line)?;
        let image = div()
            .id(("line-icon", line.index()))
            .role(Role::Image)
            .aria_label(icon.title)
            .test_support()
            .child(icon.colored().size_6());
        Some(image)
    }

    fn name_and_position(&self, line: Line, cx: &Context<Self>) -> impl IntoElement + use<> {
        let name = SharedString::from(self.name(line, cx));
        let position = format!("{} · {}", self.word(line, cx), line.position());
        let right_click = cx.listener(move |this, _: &MouseDownEvent, _, cx| this.open_properties(line, cx));
        let mixer = self.mixer.read(cx);
        let same = properties::same_name(line, &mixer.name(line), mixer, &self.settings.read(cx).words);
        let same = same.map(SharedString::from);
        let key = cx.listener(move |this, event: &KeyDownEvent, window, cx| this.key_on_name(line, event, window, cx));
        let format = self.formats.get(&line).map(|format| {
            let text = SharedString::from(format!("{} bit, {} Hz", format.bits, format.rate));
            div()
                .id(("heading-format", line.index()))
                .role(Role::Label)
                .aria_label(text.clone())
                .test_support()
                .truncate()
                .child(text)
        });
        let details = div()
            .v_flex()
            .flex_1()
            .min_w_0()
            .px_2()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(div().truncate().child(position.clone()))
            .children(format);
        div()
            .v_flex()
            .min_w_0()
            .child(
                div()
                    .h_flex()
                    .child(
                        div().flex_1().min_w_0().on_mouse_down(MouseButton::Right, right_click).on_key_down(key).child(
                            Button::new(("name", line.index()))
                                .ghost()
                                .small()
                                .w_full()
                                .justify_start()
                                .track_focus(&self.name_focus[line.index()])
                                .accessibility_label(format!("{position}: {name}"))
                                .tooltip(name.clone())
                                // For the keyboard.
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if !cx.has_active_drag() {
                                        this.open_properties(line, cx);
                                    }
                                }))
                                .child(div().w_full().min_w_0().truncate().font_semibold().child(name)),
                        ),
                    )
                    .children(same.map(|text| {
                        div()
                            .id(("same-name", line.index()))
                            .role(Role::Image)
                            .aria_label(text.clone())
                            .test_support()
                            .flex_none()
                            .px_1()
                            .child(Icon::new(IconName::TriangleAlert).small().text_color(cx.theme().warning))
                            .tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
                    }))
                    .child(
                        Button::new(("effects", line.index()))
                            .ghost()
                            .border_1()
                            .border_color(cx.theme().muted_foreground.opacity(0.4))
                            .xsmall()
                            .flex_none()
                            .label("Fx")
                            .accessibility_label(format!("{}, sound effects", self.word(line, cx)))
                            .tooltip("Sound effects")
                            .on_click(cx.listener(move |this, _, _, cx| this.open_effects(line, cx))),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .child(details)
                    .when(matches!(line, Line::Bus(_)), |this| this.children(self.icon(line, cx)).pr_1()),
            )
    }

    /// The mute button, the overall fader and its level.
    fn controls(&self, line: Line, cx: &Context<Self>) -> impl IntoElement + use<> {
        let mixer = self.mixer.read(cx);
        let (mute, level) = match line {
            Line::Strip(i) => (mixer.strip(i).mute, mixer.strip(i).level),
            Line::Bus(i) => (mixer.bus(i).mute, mixer.bus(i).level),
        };
        let word = self.word(line, cx);
        let button = speaker(("mute", line.index()), !mute, cx)
            .toggled(mute)
            .accessibility_label(format!("Mute {word}"))
            .tooltip(if mute { "Unmute" } else { "Mute" })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.change(cx, |mixer| match line {
                    Line::Strip(i) => mixer.set_strip_mute(i, !mute),
                    Line::Bus(i) => mixer.set_bus_mute(i, !mute),
                });
            }));
        self.button_and_fader(button, Fader::Heading(line), format!("{word}, level"), level, !mute, cx)
    }

    /// Can be dragged, except by its fader and mute button.
    fn heading(&self, line: Line, muted: bool, cx: &Context<Self>) -> gpui_kit::Stateful<gpui_kit::Div> {
        let name = SharedString::from(self.name(line, cx));
        let (width, height) = match line {
            Line::Strip(_) => (STRIP_WIDTH, CELL_HEIGHT),
            Line::Bus(_) => (CELL_WIDTH, BUS_HEIGHT),
        };
        tile(muted, cx)
            .w(width)
            .h(height)
            .id(("heading", line.index()))
            .cursor_grab()
            .on_drag(line, move |_, mouse, _, cx| cx.new(|_| Dragged { name: name.clone(), mouse }))
    }

    fn strip_heading(&self, i: usize, cx: &Context<Self>) -> impl IntoElement + use<> {
        let line = Line::Strip(i);
        let open = self.open_strips.contains(&i);
        let word = self.word(line, cx);
        let arrow = if open { IconName::ChevronDown } else { IconName::ChevronRight };
        let expand = Button::new(("expand", i))
            .ghost()
            .w(px(28.))
            .h(px(32.))
            .p_0()
            .child(Icon::new(arrow).size(px(22.)))
            .aria_expanded(open)
            .accessibility_label(format!("{word}, applications and devices"))
            .tooltip(if open { "Hide applications and devices" } else { "Show applications and devices" })
            .on_click(cx.listener(move |this, _, _, cx| {
                if !cx.has_active_drag() {
                    this.toggle_sources(i, cx);
                }
            }));
        self.heading(line, self.mixer.read(cx).strip(i).mute, cx)
            .group_drag_over::<DraggedProgram>(strip_group(i), |style| style.border_color(rgb(THUMB)))
            .flex()
            .items_center()
            .child(
                div()
                    .v_flex()
                    .flex_none()
                    .items_center()
                    .gap_0p5()
                    .w(px(30.))
                    .pl(px(2.))
                    .children(self.icon(line, cx))
                    .child(expand),
            )
            .child(div().flex_1().min_w_0().child(self.name_and_position(line, cx)))
            .child(div().flex_none().w(px(142.)).px_2().child(self.controls(line, cx)))
    }

    fn bus_heading(&self, i: usize, cx: &Context<Self>) -> impl IntoElement + use<> {
        let line = Line::Bus(i);
        let mixer = self.mixer.read(cx);
        let bus = mixer.bus(i);
        let missing = !mixer.device_available(line);
        self.heading(line, bus.mute, cx)
            .v_flex()
            .pt_1()
            .gap_1()
            .child(self.name_and_position(line, cx))
            .child(div().px_2().child(self.controls(line, cx)))
            .when(i < DEVICE_BUSES, |this| {
                let device = SharedString::from(if bus.device.is_empty() { "None".into() } else { bus.device });
                let right_click = cx.listener(move |this, _: &MouseDownEvent, _, cx| this.open_outputs(i, cx));
                let button = Button::new(("device", i))
                    .ghost()
                    .small()
                    .w_full()
                    .justify_start()
                    .accessibility_label(format!("{}, output device: {device}", self.word(line, cx)))
                    .tooltip(device.clone())
                    // For the keyboard.
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !cx.has_active_drag() {
                            this.open_outputs(i, cx);
                        }
                    }))
                    .child(div().w_full().min_w_0().truncate().text_xs().child(device));
                this.child(div().on_mouse_down(MouseButton::Right, right_click).child(button))
                    .when(missing, |this| this.child(unavailable(cx)))
            })
    }

    /// Empty while off. A click on it, but not on its controls, switches it on and off.
    fn cell(&self, strip: usize, bus: usize, cx: &Context<Self>) -> impl IntoElement + use<> {
        let mixer = self.mixer.read(cx);
        let cell = mixer.cell(strip, bus);
        let index = strip * 8 + bus;
        let label = format!("{} to {}", self.word(Line::Strip(strip), cx), self.word(Line::Bus(bus), cx));
        let names = format!("{} → {}", self.name(Line::Strip(strip), cx), self.name(Line::Bus(bus), cx));
        let set = move |to: Cell| {
            cx.listener(move |this, _: &ClickEvent, _, cx| this.change(cx, |mixer| mixer.set_cell(strip, bus, to)))
        };
        let tile = tile(cell == Cell::Muted, cx)
            .id(("cell", index))
            .role(Role::CheckBox)
            .aria_label(if cell == Cell::Muted { format!("{label}, muted") } else { label.clone() })
            .aria_toggled((cell == Cell::On).into())
            .test_support()
            .track_focus(&self.cell_focus[index])
            .focus_visible(|style| style.border_color(cx.theme().ring))
            .cursor_pointer()
            .hover(|style| {
                let light = if cell == Cell::Muted { MUTED_HOVER } else { TILE_HOVER };
                style.bg(rgb(light)).border_color(cx.theme().muted_foreground)
            })
            .w(CELL_WIDTH)
            .h(CELL_HEIGHT)
            .flex()
            .flex_col()
            .justify_center()
            .px_2()
            .on_click(set(if cell == Cell::Off { Cell::On } else { Cell::Off }));
        if cell == Cell::Off {
            return tile.tooltip(move |window, cx| Tooltip::new(names.clone()).build(window, cx));
        }
        let on = cell == Cell::On;
        let button = speaker(("send", index), on, cx)
            .toggled(!on)
            .accessibility_label(format!("Mute {label}"))
            .tooltip(if on { "Mute" } else { "Unmute" })
            .on_click(set(if on { Cell::Muted } else { Cell::On }));
        let level = mixer.strip(strip).levels[bus];
        tile.child(self.button_and_fader(button, Fader::Cell(strip, bus), format!("{label}, level"), level, on, cx))
    }

    fn button_and_fader(
        &self,
        button: Button,
        fader: Fader,
        label: String,
        level: f32,
        on: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let state = match fader {
            Fader::Cell(strip, bus) => &self.levels[strip * 8 + bus],
            Fader::Heading(line) => &self.overall[line.index()],
        };
        let slider = Slider::new(state)
            .accessibility_label(label)
            // Darker than the meters.
            .bg(if on { rgb(GREEN).opacity(0.4) } else { rgb(MUTED_TRACK) })
            .text_color(rgb(THUMB));
        // Seen before the slider sees it: the second press of a double-click must not move the fader.
        let press = cx.listener(move |this, event: &MouseDownEvent, _, cx| {
            if event.button == MouseButton::Left && event.click_count > 1 {
                cx.stop_propagation();
                this.change(cx, |mixer| fader.set(mixer, 0.0));
            }
        });
        div()
            .v_flex()
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    // A press on or beside the controls must not also count as a click on the cell.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(button)
                    .child(div().flex_1().min_w_0().pr_1().capture_any_mouse_down(press).child(Bigger(
                        self.with_track(slider, Control::Fader(fader), part(level), KNOB, on).into_any_element(),
                    ))),
            )
            .child(div().h_flex().justify_end().text_xs().child(percent(level)))
    }

    /// Notes where the slider is drawn, for its meter. While it is not `on`, no sound passes and it has none.
    fn with_track(
        &self,
        slider: Slider,
        control: Control,
        place: f32,
        knob: Pixels,
        on: bool,
    ) -> impl IntoElement + use<> {
        let tracks = self.tracks.clone();
        let note = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let visible = window.content_mask().bounds;
                if on {
                    tracks.borrow_mut().push(Track { control, place, knob, bounds, visible });
                }
            },
        );
        let track = div()
            .w_full()
            .h_1p5()
            .rounded_full()
            .bg(rgb(if on { GREEN } else { MUTED_TRACK }).opacity(0.2))
            .child(note.size_full());
        // Seen while the mouse is over the slider.
        let light = div().absolute().inset_0().rounded_full().group_hover("slider", |s| s.bg(white().opacity(0.15)));
        div()
            .group("slider")
            .relative()
            .w_full()
            .child(light)
            .child(div().absolute().inset_0().flex().items_center().child(track))
            .child(slider)
    }

    fn grid(&self, window: &Window, cx: &Context<Self>) -> impl IntoElement + use<> {
        let offset = self.limit(self.scroll.offset());
        let settings = self.settings.read(cx);
        let (strips, buses) = (settings.strips(), settings.buses());
        let focused = Line::all().find(|line| self.name_focus[line.index()].is_focused(window));
        div()
            .v_flex()
            .size_full()
            .on_drag_move(cx.listener(Self::dragged))
            .on_drop(cx.listener(Self::dropped))
            .child(
                div().flex().flex_none().on_scroll(cx.listener(Self::scroll)).child(corner()).child(
                    // Moves sideways with the cells below it.
                    div().flex_1().min_w_0().overflow_hidden().child(
                        div()
                            .flex()
                            .relative()
                            .left(offset.x)
                            .children(buses.map(|i| self.bus_heading(i, cx)))
                            .children(self.mark(false, cx)),
                    ),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        // Moves up and down with the cells beside it.
                        div().flex_none().h_full().overflow_hidden().on_scroll(cx.listener(Self::scroll)).child(
                            div()
                                .v_flex()
                                .relative()
                                .top(offset.y)
                                .children(strips.map(|i| {
                                    let shown = self.is_shown(i);
                                    let drop = cx.listener(move |this, dragged: &DraggedProgram, window, cx| {
                                        this.dropped_program(dragged, i, window, cx);
                                    });
                                    let heading = div().v_flex().group(strip_group(i)).on_drop(drop);
                                    let heading = heading.child(self.strip_heading(i, cx));
                                    heading.when(shown, |this| this.child(self.sources_list(i, cx)))
                                }))
                                .children(self.mark(true, cx)),
                        ),
                    )
                    .child(div().relative().flex_1().min_w_0().h_full().scrollbar(&self.scroll, Both).child(
                        div().id("cells").size_full().overflow_scroll().track_scroll(&self.scroll).child(
                            div().v_flex().w(CELL_WIDTH * 8.).children(strips.map(|strip| {
                                let row = div().flex().flex_none().h(CELL_HEIGHT + self.sources_height(strip, cx));
                                row.items_start().children(buses.map(|bus| self.cell(strip, bus, cx)))
                            })),
                        ),
                    )),
            )
            // Tooltips need a mouse; this shows shortened names to keyboard users.
            .children(focused.map(|line| {
                div().flex_none().p_2().text_sm().border_t_1().border_color(cx.theme().border).child(format!(
                    "{} · {}: {} (move it with Alt and the arrow keys)",
                    self.word(line, cx),
                    line.position(),
                    self.name(line, cx)
                ))
            }))
    }
}

/// The columns are the mixes.
fn corner() -> impl IntoElement {
    div().flex_none().h_flex().justify_center().w(STRIP_WIDTH).h(BUS_HEIGHT).text_lg().font_semibold().child("Mixes")
}

/// A strip with everything below it lights up when a program is held over it.
fn strip_group(strip: usize) -> SharedString {
    format!("strip-{strip}").into()
}

/// One rectangle of the grid, tinted red when muted.
fn tile(muted: bool, cx: &App) -> gpui_kit::Div {
    let theme = cx.theme();
    div().flex_none().border_2().border_color(theme.background).bg(if muted {
        rgb(MUTED_TILE).into()
    } else {
        theme.secondary
    })
}

/// A program on its way to another strip.
struct DraggedProgram {
    program: String,
    title: SharedString,
    /// Where it comes from.
    strip: usize,
}

/// The name beside the mouse while something is dragged. Small, so that the mark stays in sight.
struct Dragged {
    name: SharedString,
    /// The mouse, seen from the corner of the heading.
    mouse: Point<Pixels>,
}

impl Render for Dragged {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = div()
            .id("dragged")
            .test_support()
            .max_w(CELL_WIDTH)
            .truncate()
            .px_2()
            .py_1()
            .rounded_md()
            .border_1()
            .border_color(rgb(THUMB))
            .bg(cx.theme().secondary)
            .text_color(cx.theme().foreground)
            .font_semibold()
            .child(self.name.clone());
        div().pl(self.mouse.x + px(12.)).pt(self.mouse.y + px(12.)).child(name)
    }
}

/// Draws a slider larger. Its sizes are fixed, but relative to the size of text.
struct Bigger(AnyElement);

impl Element for Bigger {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let size = window.rem_size() * SLIDER_SCALE;
        (window.with_rem_size(Some(size), |window| self.0.request_layout(window, cx)), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let size = window.rem_size() * SLIDER_SCALE;
        window.with_rem_size(Some(size), |window| self.0.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let size = window.rem_size() * SLIDER_SCALE;
        window.with_rem_size(Some(size), |window| self.0.paint(window, cx));
    }
}

fn slider(cx: &mut Context<MixerPage>, fader: Fader) -> Entity<SliderState> {
    let slider = cx.new(|_| SliderState::new().min(MIN_LEVEL).max(MAX_LEVEL).step(0.5));
    cx.subscribe(&slider, move |this, _, event: &SliderEvent, cx| {
        if let SliderEvent::Change(level) = event {
            this.change(cx, |mixer| fader.set(mixer, level.end()));
        }
    })
    .detach();
    slider
}

/// A speaker while sound passes, a crossed-out one on red while it does not.
fn speaker(id: (&'static str, usize), on: bool, cx: &App) -> Button {
    let button = Button::new(id).small();
    if on {
        return button.ghost().icon(IconName::Volume2);
    }
    button.danger().bg(cx.theme().danger).text_color(white()).icon(Icon::new(IconName::VolumeX).text_color(white()))
}

/// Where a level is within the range, from 0 to 1.
fn part(level: f32) -> f32 {
    (level - MIN_LEVEL) / (MAX_LEVEL - MIN_LEVEL)
}

/// The whole range as 0 to 100 %, evenly spread over the decibels, so 0 dB is 83 %.
fn percent(level: f32) -> String {
    format!("{:.0}%", part(level) * 100.)
}

fn unavailable(cx: &App) -> impl IntoElement {
    div().px_2().text_xs().text_color(cx.theme().danger).child("Unavailable")
}

/// What to show instead of the grid.
fn message(connection: Connection) -> Option<String> {
    Some(match connection {
        Connection::Connected => return None,
        Connection::NotInstalled => {
            "Voicemeeter was not found on this computer. Install Voicemeeter Potato, then start this application again."
                .into()
        }
        Connection::CannotConnect(code) => format!(
            "Voicemeeter refused the connection ({code}). It accepts only 4 connected programs at a time. \
             Close another one, then start this application again."
        ),
        Connection::Disconnected => {
            "Voicemeeter is not running. The mixer appears here as soon as Voicemeeter Potato is started.".into()
        }
        Connection::Unsupported(edition) => {
            let edition = match edition {
                1 => "Voicemeeter Standard",
                2 => "Voicemeeter Banana",
                _ => "This edition of Voicemeeter",
            };
            format!("{edition} is not supported yet. Please start Voicemeeter Potato.")
        }
    })
}

impl Render for MixerPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.tracks.borrow_mut().clear();
        self.frame = cx.background_executor().now();
        self.sliding.retain(|_, (_, since)| self.frame < *since + SLIDE);
        if !self.sliding.is_empty() {
            window.request_animation_frame();
        }
        self.update_volumes(window, cx);
        let mixer = self.mixer.read(cx);
        let restarting = "Voicemeeter is being restarted. The mixer returns in a few seconds.";
        match if mixer.is_paused() { Some(restarting.into()) } else { message(mixer.connection()) } {
            Some(text) => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p_8()
                .child(
                    div()
                        .id("message")
                        .role(Role::Status)
                        .aria_label(text.clone())
                        .test_support()
                        .max_w(px(520.))
                        .text_center()
                        .child(text),
                )
                .into_any_element(),
            None => self.grid(window, cx).into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{advance, open, open_with, press_on, shell};
    use crate::device_names::{fake::Fake as FakeDevices, original_name};
    use crate::remote::{Stage, fake::Fake};
    use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
    use gpui_kit::{MouseUpEvent, PlatformInput, ScrollDelta, TestAppContext};

    #[gpui_kit::test]
    fn cells_are_in_order_and_follow_voicemeeter(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::potato());
        let window = open(cx, fake.clone(), 1900., 1000.);
        let check = |cx: &mut TestAppContext, on: Option<(usize, usize)>| {
            cx.update_window(window, |_, window, cx| {
                window.render_frame(cx);
                let cell = |strip: usize, bus: usize| window.find(("cell", strip * 8 + bus));
                for strip in 0..8 {
                    for bus in 0..8 {
                        let this = cell(strip, bus);
                        assert_eq!(this.label(), Some(format!("Strip {} to Bus {}", strip + 1, bus + 1).as_str()));
                        assert_eq!(this.checked(), Some(on == Some((strip, bus))));
                        assert!(bus == 0 || this.bounds().left() >= cell(strip, bus - 1).bounds().right());
                        assert!(strip == 0 || this.bounds().top() >= cell(strip - 1, bus).bounds().bottom());
                    }
                }
            })
            .unwrap();
        };
        check(cx, None);
        fake.put("Strip[6].B2", 1.0);
        advance(cx, 40);
        check(cx, Some((6, 6)));
    }

    #[gpui_kit::test]
    fn headings_stay_in_place_and_in_line_while_cells_scroll(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::potato());
        fake.put_text("Strip[0].Label", &"A very long name ".repeat(20));
        let window = open(cx, fake, 900., 600.);
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let left = |w: &Window, id: (&'static str, usize)| w.find(id).bounds().left();
            let top = |w: &Window, id: (&'static str, usize)| w.find(id).bounds().top();
            let measure = |w: &Window| {
                (
                    left(w, ("name", 8)) - left(w, ("cell", 0usize)),
                    top(w, ("name", 0usize)) - top(w, ("cell", 0usize)),
                    left(w, ("name", 0usize)),
                    top(w, ("name", 8)),
                )
            };
            let (before, cell) = (measure(window), window.find(("cell", 0usize)).bounds().origin);
            // One gesture scrolls in one direction.
            for delta in [point(px(-90.), px(0.)), point(px(0.), px(-60.))] {
                window.scroll(("cell", 2usize), ScrollDelta::Pixels(delta), cx);
            }
            window.render_frame(cx);
            assert_eq!(window.find(("cell", 0usize)).bounds().origin, cell - point(px(90.), px(60.)));
            assert_eq!(measure(window), before);
            // The long name is shortened to the heading, and the whole of it is still read out.
            assert!(window.find(("name", 0usize)).bounds().size.width < STRIP_WIDTH);
            assert!(window.find(("name", 0usize)).label().unwrap().len() > 300);
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn headings_are_dragged_to_another_place_with_their_cells(cx: &mut TestAppContext) {
        let folder = std::env::temp_dir().join(format!("vmr-drag-{}", std::process::id()));
        let file = folder.join("settings.toml");
        let settings = Settings::load(&file).unwrap();
        let fake = Arc::new(Fake::potato());
        let devices = Arc::new(FakeDevices::new(original_name));
        let window = open_with(cx, fake.clone(), devices, settings, 1900., 1000.);
        fake.take_writes();
        let order = |cx: &mut TestAppContext| {
            act(cx, window, |w, _| {
                let sorted = |offset: usize, across: bool| {
                    let place = |i: &usize| {
                        let at = w.find(("name", offset + i)).bounds().center();
                        // The cells must be in line with their heading.
                        let cell = w.find(("cell", if across { *i } else { i * 8 })).bounds();
                        let (at, cell) = if across {
                            (at.x, (cell.left(), cell.right()))
                        } else {
                            (at.y, (cell.top(), cell.bottom()))
                        };
                        assert!(cell.0 <= at && at <= cell.1);
                        at
                    };
                    let mut order: Vec<usize> = (0..8).collect();
                    order.sort_by(|a, b| place(a).partial_cmp(&place(b)).unwrap());
                    order.iter().map(|i| i + 1).collect::<Vec<_>>()
                };
                (sorted(0, false), sorted(8, true))
            })
        };
        let start: Vec<usize> = (1..=8).collect();
        assert_eq!(order(cx), (start.clone(), start.clone()));

        // Strip 8 by its name to the upper half of strip 2; bus 7 beside its name to the right half of bus 1.
        act(cx, window, |w, cx| {
            let to = w.find(("cell", 8usize)).bounds();
            w.drag(w.find(("name", 7usize)).bounds().center(), point(px(300.), to.top() + px(8.)), cx);
        });
        let strips = vec![1, 8, 2, 3, 4, 5, 6, 7];
        assert_eq!(order(cx), (strips.clone(), start));
        act(cx, window, |w, cx| {
            let (from, to) = (w.find(("name", 14usize)).bounds(), w.find(("cell", 0usize)).bounds());
            let below = from.bottom_left() + point(px(4.), px(8.));
            w.drag(below, point(to.right() - px(20.), from.center().y), cx);
        });
        let buses = vec![1, 7, 2, 3, 4, 5, 6, 8];
        assert_eq!(order(cx), (strips.clone(), buses.clone()));
        let saved = Settings::load(&file).unwrap();
        assert_eq!((saved.strips()[1], saved.buses()[1]), (7, 6));

        // Dropped at its own place, or outside the grid: nothing moves, and no window opens.
        let windows = cx.windows().len();
        act(cx, window, |w, cx| {
            let name = w.find(("name", 14usize)).bounds();
            w.drag(name.center(), name.center() + point(px(10.), px(0.)), cx);
        });
        act(cx, window, |w, cx| w.drag(w.find(("name", 0usize)).bounds().center(), point(px(40.), px(600.)), cx));
        // A fader moves its level only.
        act(cx, window, |w, cx| {
            let bar = w.find_by_label("Strip 1, level").bounds();
            w.drag(bar.center(), bar.center() + point(px(0.), px(300.)), cx);
        });
        advance(cx, 100);
        assert_eq!(order(cx), (strips, buses));
        assert_eq!(cx.windows().len(), windows);

        // By keyboard, and not beyond the end.
        let page = shell(cx, window).read_with(cx, |shell, _| shell.page.clone());
        for (name, key) in [(0, "alt-up"), (0, "alt-down"), (0, "alt-down"), (15, "alt-left"), (15, "left")] {
            act(cx, window, |w, cx| page.read(cx).name_focus[name].clone().focus(w, cx));
            act(cx, window, |w, cx| w.press(key, cx));
        }
        assert_eq!(order(cx), (vec![8, 2, 1, 3, 4, 5, 6, 7], vec![1, 7, 2, 3, 4, 5, 8, 6]));
        // A cell still switches its own strip and bus.
        fake.take_writes();
        act(cx, window, |w, cx| w.click_at(("cell", 7 * 8 + 6usize), point(px(4.), px(4.)), cx));
        run(cx, &fake, 100);
        assert_eq!(fake.take_writes(), ["Strip[7].B2=1"]);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[gpui_kit::test]
    fn the_dragged_heading_follows_the_mouse(cx: &mut TestAppContext) {
        let window = open(cx, Arc::new(Fake::potato()), 1900., 1000.);
        for (line, way) in [(Line::Strip(7), point(px(0.), px(-300.))), (Line::Bus(6), point(px(-700.), px(0.)))] {
            let start = act(cx, window, |w, _| w.find(("name", line.index())).bounds().center());
            let button = MouseButton::Left;
            let down = MouseDownEvent { button, position: start, click_count: 1, ..Default::default() };
            act(cx, window, |w, cx| w.dispatch_event(PlatformInput::MouseDown(down), cx));
            let mut seen = Vec::new();
            for position in [start + point(px(3.), px(3.)), start + way] {
                let to = gpui_kit::MouseMoveEvent { position, pressed_button: Some(button), ..Default::default() };
                act(cx, window, |w, cx| w.dispatch_event(PlatformInput::MouseMove(to), cx));
                seen.push(act(cx, window, |w, _| w.find("dragged").bounds().origin));
            }
            assert_eq!(seen, [start + point(px(15.), px(15.)), start + way + point(px(12.), px(12.))]);
            let up = MouseUpEvent { button, position: start + way, click_count: 1, ..Default::default() };
            act(cx, window, |w, cx| w.dispatch_event(PlatformInput::MouseUp(up), cx));
            act(cx, window, |w, _| assert!(w.try_find("dragged").is_none()));
        }
    }

    #[gpui_kit::test]
    fn a_heading_can_be_dragged_in_a_scrolled_page_and_is_kept_if_not_saved(cx: &mut TestAppContext) {
        let folder = std::env::temp_dir().join(format!("vmr-drag-small-{}", std::process::id()));
        let settings = Settings::load(&folder.join("settings.toml")).unwrap();
        let devices = Arc::new(FakeDevices::new(original_name));
        let window = open_with(cx, Arc::new(Fake::potato()), devices, settings, 900., 600.);
        let shell = shell(cx, window);
        let strips = |cx: &mut TestAppContext| {
            let page = shell.read_with(cx, |shell, _| shell.page.clone());
            page.read_with(cx, |page, cx| page.settings.read(cx).strips().map(|i| i + 1))
        };
        let above = |cx: &mut TestAppContext, strip: usize, other: usize| {
            act(cx, window, |w, cx| {
                let [from, to] = [strip, other].map(|i| w.find(("name", i - 1)).bounds());
                w.drag(from.center(), to.center() - point(px(0.), px(10.)), cx);
            });
        };
        act(cx, window, |w, cx| w.scroll(("cell", 2usize), ScrollDelta::Pixels(point(px(0.), px(-150.))), cx));
        above(cx, 6, 4);
        assert_eq!(strips(cx), [1, 2, 3, 6, 4, 5, 7, 8]);
        // The file cannot be replaced.
        std::fs::remove_dir_all(&folder).unwrap();
        std::fs::write(&folder, "").unwrap();
        above(cx, 5, 6);
        assert_eq!(strips(cx), [1, 2, 3, 6, 4, 5, 7, 8]);
        act(cx, window, |w, cx| assert_eq!(w.notifications(cx).len(), 1));
        std::fs::remove_file(&folder).unwrap();
    }

    fn places(cx: &mut TestAppContext, window: AnyWindowHandle) -> [Point<Pixels>; 3] {
        act(cx, window, |w, _| [("cell", 0usize), ("name", 0usize), ("name", 8)].map(|id| w.find(id).bounds().origin))
    }

    #[gpui_kit::test]
    fn the_wheel_moves_headings_and_cells_together_or_not_at_all(cx: &mut TestAppContext) {
        // Everything fits: nothing may move, wherever the mouse is.
        let window = open(cx, Arc::new(Fake::potato()), 1900., 1000.);
        let before = places(cx, window);
        let over = [("cell", 2usize), ("name", 2), ("name", 10)];
        for id in over {
            for delta in [point(px(0.), px(-90.)), point(px(-90.), px(0.))] {
                act(cx, window, |w, cx| w.scroll(id, ScrollDelta::Pixels(delta), cx));
                assert_eq!(places(cx, window), before);
            }
        }
        // Too small: the same distance for all, over a heading as well as over a cell.
        let window = open(cx, Arc::new(Fake::potato()), 900., 600.);
        for id in over {
            let before = places(cx, window);
            act(cx, window, |w, cx| w.scroll(id, ScrollDelta::Pixels(point(px(0.), px(-20.))), cx));
            let after = places(cx, window);
            let moved = point(px(0.), px(-20.));
            assert_eq!(after, [before[0] + moved, before[1] + moved, before[2]], "{id:?}");
        }
        // Far beyond the end, and then a larger window.
        act(cx, window, |w, cx| w.scroll(("cell", 18usize), ScrollDelta::Pixels(point(px(0.), px(-9000.))), cx));
        let shift = |[cell, strip, _]: [Point<Pixels>; 3]| ((strip.y - cell.y) - (before[1].y - before[0].y)).abs();
        let now = places(cx, window);
        assert!(shift(now) < px(1.), "{now:?} {before:?}");
        cx.simulate_window_resize(window, gpui_kit::size(px(900.), px(1000.)));
        advance(cx, 100);
        places(cx, window);
        let now = places(cx, window);
        assert!(shift(now) < px(1.), "{now:?} {before:?}");
    }

    #[gpui_kit::test]
    fn headings_show_the_format_and_follow_its_changes(cx: &mut TestAppContext) {
        let devices = Arc::new(FakeDevices::new(original_name));
        let window = open_with(cx, Arc::new(Fake::potato()), devices.clone(), Settings::default(), 1900., 1000.);
        let shown = |cx: &mut TestAppContext, line: Line| {
            advance(cx, 400);
            act(cx, window, |w, _| {
                w.try_find(("heading-format", line.index())).map(|format| format.label().unwrap().to_owned())
            })
        };
        for line in Line::all() {
            assert_eq!(shown(cx, line).as_deref(), Some("24 bit, 48000 Hz"));
        }
        let new = devices.formats("Bus(1)").unwrap().available[0];
        devices.set_format("Bus(1)", &new).unwrap();
        assert_eq!(shown(cx, Line::Bus(1)).as_deref(), Some("16 bit, 44100 Hz"));
        assert_eq!(shown(cx, Line::Strip(1)).as_deref(), Some("24 bit, 48000 Hz"));
        devices.devices.lock().unwrap().retain(|device| device.pin != Line::Bus(1));
        devices.changed().store(true, std::sync::atomic::Ordering::Release);
        assert_eq!(shown(cx, Line::Bus(1)), None);
    }

    #[gpui_kit::test]
    fn sliders_show_the_sound_that_passes_them(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::potato());
        fake.put("Strip[6].A1", 1.0);
        fake.put("Strip[6].GainLayer[0]", -30.0);
        fake.put("Bus[0].Gain", -30.0);
        let window = open(cx, fake.clone(), 1900., 1000.);
        let shell = shell(cx, window);
        // The ends of the bars in dB: strip 7, bus A1 and the cell between them.
        let shown = |cx: &mut TestAppContext| {
            advance(cx, 40);
            act(cx, window, |w, cx| {
                let bars = shell.read(cx).meters.read(cx).bars(cx);
                ["Strip 7, level", "Bus 1, level", "Strip 7 to Bus 1, level"].map(|slider| {
                    let slider = w.find_by_label(slider).bounds();
                    let on_it = bars.iter().filter(|(bar, _)| slider.contains(&bar.origin));
                    let end = on_it.map(|(bar, _)| bar.right()).fold(slider.left(), Pixels::max);
                    ((end - slider.left()) / slider.size.width * 72. - 60.).round()
                })
            })
        };
        assert_eq!(shown(cx), [-60., -60., -60.]);
        // -18 dB on the last channel of the strip, -6 dB on one of the bus: beyond its knob.
        fake.state().levels.extend([((Stage::Input, 25), 0.1259), ((Stage::Output, 7), 0.5012)]);
        assert_eq!(shown(cx), [-18., -6., -48.]);
        fake.put("Strip[6].Mute", 1.0);
        fake.put("Bus[0].Mute", 1.0);
        assert_eq!(shown(cx), [-60., -60., -60.]);
        assert_eq!(fake.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn sound_moves_only_the_bars_and_only_while_visible(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::potato());
        let window = open(cx, fake.clone(), 1900., 1000.);
        let shell = shell(cx, window);
        let (page, meters) = shell.read_with(cx, |shell, _| (shell.page.clone(), shell.meters.clone()));
        let drawings = Rc::new(RefCell::new((0, 0)));
        let count = drawings.clone();
        cx.update(|cx| {
            let both = count.clone();
            cx.observe(&page, move |_, _| both.borrow_mut().0 += 1).detach();
            cx.observe(&meters, move |_, _| count.borrow_mut().1 += 1).detach();
        });
        let play = |cx: &mut TestAppContext, level: f32| {
            *drawings.borrow_mut() = (0, 0);
            fake.state().levels.insert((Stage::Input, 0), level);
            advance(cx, 20);
            *drawings.borrow()
        };
        assert_eq!(play(cx, 0.1), (0, 1));
        shell.update(cx, |shell, _| shell.visible = false);
        assert_eq!(play(cx, 0.5), (0, 0));
        shell.update(cx, |shell, _| shell.visible = true);
        assert_eq!(play(cx, 0.5), (0, 1));
    }

    /// Lets `ms` pass for the fake as well as for the application.
    fn run(cx: &mut TestAppContext, fake: &Fake, ms: u32) {
        for _ in 0..ms / 20 {
            fake.tick(20);
            advance(cx, 20);
        }
    }

    fn act<R>(cx: &mut TestAppContext, window: AnyWindowHandle, action: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let result = cx
            .update_window(window, |_, window, cx| {
                window.render_frame(cx);
                action(window, cx)
            })
            .unwrap();
        cx.run_until_parked();
        result
    }

    #[gpui_kit::test]
    fn a_cell_works_by_mouse_and_keyboard_and_changes_nothing_else(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::potato());
        let window = open(cx, fake.clone(), 1900., 1000.);
        const LEVEL: &str = "Strip 3 to Bus 6, level";

        const CELL: (&str, usize) = ("cell", 2 * 8 + 5);
        const SPEAKER: (&str, usize) = ("send", 2 * 8 + 5);
        let press_space_on = |cx: &mut TestAppContext, id: (&'static str, usize)| {
            act(cx, window, |w, cx| press_on(w, id, "space", cx));
            run(cx, &fake, 100);
        };
        // An empty cell shows no controls. A click on it adds the route, a second one removes it.
        for (write, controls) in [("Strip[2].B1=1", true), ("Strip[2].B1=0", false)] {
            act(cx, window, |w, cx| {
                assert_eq!(w.try_find(SPEAKER).is_some(), !controls);
                w.click_at(CELL, point(px(4.), px(4.)), cx);
            });
            run(cx, &fake, 100);
            assert_eq!(fake.take_writes(), [write]);
            act(cx, window, |w, _| assert_eq!(w.try_find(SPEAKER).is_some(), controls));
        }
        // The same by keyboard, and the speaker mutes without removing the cell.
        press_space_on(cx, CELL);
        assert_eq!(fake.take_writes(), ["Strip[2].B1=1"]);
        press_space_on(cx, SPEAKER);
        assert_eq!(fake.take_writes(), ["Strip[2].B1=0"]);
        act(cx, window, |w, cx| {
            assert_eq!(w.find(CELL).label(), Some("Strip 3 to Bus 6, muted"));
            assert_eq!(w.find(SPEAKER).checked(), Some(true));
            w.click(SPEAKER, cx);
        });
        run(cx, &fake, 100);
        assert_eq!(fake.take_writes(), ["Strip[2].B1=1"]);
        press_space_on(cx, SPEAKER);
        press_space_on(cx, SPEAKER);
        assert_eq!(fake.take_writes(), ["Strip[2].B1=0", "Strip[2].B1=1"]);

        act(cx, window, |w, cx| w.press("tab", cx));
        act(cx, window, |w, cx| {
            assert_eq!(w.find_by_label(LEVEL).focused(), Some(true));
            w.press("left", cx);
        });
        run(cx, &fake, 100);
        assert_eq!(fake.take_writes(), ["Strip[2].GainLayer[5]=-0.5"]);

        act(cx, window, |w, cx| {
            let bar = w.find_by_label(LEVEL).bounds();
            let at = |x: f32| point(bar.left() + bar.size.width * x, bar.center().y);
            w.drag(at(0.8), at(0.4), cx);
        });
        run(cx, &fake, 600);
        let writes = fake.take_writes();
        assert!(!writes.is_empty() && writes.iter().all(|w| w.starts_with("Strip[2].GainLayer[5]=")), "{writes:?}");
        let level = fake.number("Strip[2].GainLayer[5]");
        assert!((-34.0..-28.0).contains(&level), "{level}");
        act(cx, window, |w, cx| {
            assert_eq!(w.find_by_label(LEVEL).numeric_value(), Some(level as f64));
            assert!(w.notifications(cx).is_empty());
        });
    }

    #[gpui_kit::test]
    fn a_refused_change_shows_an_error_and_returns_the_control(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::potato());
        fake.put("Strip[0].A1", 1.0);
        fake.state().refuse.insert("Strip[0].GainLayer[0]".into());
        let window = open(cx, fake.clone(), 1900., 1000.);
        act(cx, window, |w, cx| {
            let bar = w.find_by_label("Strip 1 to Bus 1, level").bounds();
            let left = point(bar.left() + px(4.), bar.center().y);
            w.drag(left, left, cx);
        });
        run(cx, &fake, 100);
        act(cx, window, |w, cx| {
            assert_eq!(w.find_by_label("Strip 1 to Bus 1, level").numeric_value(), Some(0.0));
            assert_eq!(w.notifications(cx).len(), 1);
        });
        assert_eq!(fake.take_writes(), [""; 0]);
    }

    // Two tests, because reaching the controls with the Tab key takes time.
    #[gpui_kit::test]
    fn a_strip_heading_mutes_and_moves_only_its_strip(cx: &mut TestAppContext) {
        use_heading(cx, 2, "Strip 3, level", "Strip[2].Mute=1", "Strip[2].GainLayer[");
    }

    #[gpui_kit::test]
    fn a_bus_heading_mutes_and_moves_only_its_bus(cx: &mut TestAppContext) {
        use_heading(cx, 8 + 4, "Bus 5, level", "Bus[4].Mute=1", "Bus[4].");
    }

    fn use_heading(cx: &mut TestAppContext, index: usize, label: &str, mute: &str, level: &str) {
        let fake = Arc::new(Fake::potato());
        let window = open(cx, fake.clone(), 1900., 1000.);
        act(cx, window, |w, cx| w.click(("mute", index), cx));
        run(cx, &fake, 100);
        assert_eq!(fake.take_writes(), [mute]);
        for value in ["0", "1"] {
            act(cx, window, |w, cx| press_on(w, ("mute", index), "space", cx));
            run(cx, &fake, 100);
            assert_eq!(fake.take_writes(), [mute.replace("=1", &format!("={value}"))]);
        }
        act(cx, window, |w, cx| {
            assert_eq!(w.find(("mute", index)).checked(), Some(true));
            let bar = w.find_by_label(label).bounds();
            let at = |x: f32| point(bar.left() + bar.size.width * x, bar.center().y);
            w.drag(at(0.8), at(0.4), cx);
        });
        run(cx, &fake, 1000);
        let writes = fake.take_writes();
        assert!(!writes.is_empty() && writes.iter().all(|w| w.starts_with(level)), "{writes:?}");
        act(cx, window, |w, cx| {
            let shown = w.find_by_label(label).numeric_value().unwrap();
            assert!((-34.0..-28.0).contains(&shown), "{shown}");
            assert!(w.notifications(cx).is_empty());
        });
        act(cx, window, |w, cx| w.press("tab", cx));
        act(cx, window, |w, cx| {
            assert_eq!(w.find_by_label(label).focused(), Some(true));
            w.press("right", cx);
        });
        run(cx, &fake, 1000);
        let writes = fake.take_writes();
        assert!(!writes.is_empty() && writes.iter().all(|w| w.starts_with(level)), "{writes:?}");
    }

    #[gpui_kit::test]
    fn a_double_click_on_a_fader_resets_it(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::potato());
        fake.put("Strip[2].B1", 1.0);
        for bus in 0..8 {
            fake.put(&format!("Strip[2].GainLayer[{bus}]"), -10.0);
        }
        fake.put("Strip[2].GainLayer[7]", -50.0);
        fake.put("Bus[4].Gain", -10.0);
        let window = open(cx, fake.clone(), 1900., 1000.);
        let double_click = |cx: &mut TestAppContext, label: &str| {
            for click_count in [1, 2] {
                act(cx, window, |w, cx| {
                    let bar = w.find_by_label(label).bounds();
                    // Far left, where the first click alone silences everything.
                    let position = point(bar.left() + px(2.), bar.center().y);
                    let button = MouseButton::Left;
                    let modifiers = Default::default();
                    let down = MouseDownEvent { button, position, modifiers, click_count, first_mouse: false };
                    w.dispatch_event(PlatformInput::MouseDown(down), cx);
                    let up = MouseUpEvent { button, position, modifiers, click_count };
                    w.dispatch_event(PlatformInput::MouseUp(up), cx);
                });
                run(cx, &fake, 100);
            }
            run(cx, &fake, 2000);
        };
        double_click(cx, "Strip 3 to Bus 6, level");
        assert_eq!(fake.number("Strip[2].GainLayer[5]"), 0.0);
        assert_eq!(fake.number("Strip[2].GainLayer[4]"), -10.0);
        assert_eq!(fake.number("Strip[2].B1"), 1.0);
        // The strip starts at 0 dB, so its first click moves it away and the second brings it back.
        double_click(cx, "Strip 3, level");
        assert_eq!(fake.number("Strip[2].GainLayer[5]"), 0.0);
        assert_eq!(fake.number("Strip[2].GainLayer[4]"), -10.0);
        assert_eq!(fake.number("Strip[2].GainLayer[7]"), -50.0);
        double_click(cx, "Bus 5, level");
        assert_eq!(fake.number("Bus[4].Gain"), 0.0);
    }

    #[test]
    fn levels_are_shown_as_a_part_of_the_range() {
        let shown = [-60.0, -24.0, -0.0, 12.0].map(percent);
        assert_eq!(shown, ["0%", "50%", "83%", "100%"]);
    }

    #[test]
    fn every_state_but_connected_has_its_own_message() {
        let states = [
            Connection::NotInstalled,
            Connection::CannotConnect(-1),
            Connection::Disconnected,
            Connection::Unsupported(1),
            Connection::Unsupported(2),
        ];
        let messages: std::collections::HashSet<_> = states.into_iter().map(|s| message(s).unwrap()).collect();
        assert_eq!(messages.len(), states.len());
        assert_eq!(message(Connection::Connected), None);
    }
}
