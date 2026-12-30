//! The parts of the pages that both of them use: sliders with their moving bars, mute buttons, tiles and messages.

use crate::mixer::{Connection, Line, MAX_LEVEL, METER_FALL, MIN_LEVEL, Mixer};
use crate::programs::{Item, Volume};
use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Bounds, ContentMask, Context, Element, ElementId, Entity, GlobalElementId, InspectorElementId,
    LayoutId, MouseButton, MouseDownEvent, Pixels, Point, Role, SharedString, Window, canvas, div, fill, point, px,
    rgb, size, white,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// How much bigger the sliders are than the usual ones.
pub const SLIDER_SCALE: f32 = 1.25;
/// The width of the knob at that scale.
pub const KNOB: Pixels = px(20.);
pub const GREEN: u32 = 0x4caf50;
pub const METER: u32 = 0x69df6f;
pub const THUMB: u32 = 0x6fbbf5;
pub const MUTED_TILE: u32 = 0x341d19;
pub const MUTED_TRACK: u32 = 0x6a4a45;

#[derive(Clone, Copy)]
pub enum Fader {
    Cell(usize, usize),
    Heading(Line),
}

impl Fader {
    pub fn set(self, mixer: &mut Mixer, level: f32) {
        match self {
            Self::Cell(strip, bus) => mixer.set_level(strip, bus, level),
            Self::Heading(Line::Strip(i)) => mixer.set_strip_level(i, level),
            Self::Heading(Line::Bus(i)) => mixer.set_bus_level(i, level),
        }
    }
}

/// What a slider is for.
#[derive(Clone)]
pub enum Control {
    Fader(Fader),
    /// Several if a program plays on several devices.
    Sources(Vec<Item>),
}

/// Where the page has drawn a slider.
pub struct Track {
    pub control: Control,
    /// Where its knob is, from 0 to 1.
    pub place: f32,
    pub knob: Pixels,
    pub bounds: Bounds<Pixels>,
    /// The rest is scrolled out of sight.
    pub visible: Bounds<Pixels>,
    /// Less than 1 on an item that is dimmed.
    pub opacity: f32,
}

pub type Tracks = Rc<RefCell<Vec<Track>>>;

/// The bars that move with the sound, on the scale of the sliders. They lie over the page, so that it is not
/// drawn again for each movement.
pub struct Meters {
    mixer: Entity<Mixer>,
    tracks: Tracks,
    /// How loud the sources are, from 0 to 1.
    sources: HashMap<Item, f32>,
}

impl Meters {
    pub fn new(mixer: Entity<Mixer>, tracks: Tracks) -> Self {
        Self { mixer, tracks, sources: HashMap::new() }
    }

    /// The sources whose sliders are on the page.
    pub fn sources(&self) -> Vec<Item> {
        let tracks = self.tracks.borrow();
        let sources = tracks.iter().filter_map(|track| match &track.control {
            Control::Sources(items) => Some(items.clone()),
            Control::Fader(_) => None,
        });
        sources.flatten().collect()
    }

    /// Takes over the peaks of the sources that are shown. Call it every 20 ms. Returns whether a bar moved.
    /// They rise at once and fall slowly, as those of the strips do.
    pub fn hear(&mut self, peaks: HashMap<Item, f32>) -> bool {
        let loudness = |(item, peak): (Item, f32)| {
            // From -60 to 0 dB.
            let now = (1.0 - 20.0 * peak.log10() / MIN_LEVEL).clamp(0.0, 1.0);
            let before = self.sources.get(&item).copied().unwrap_or(0.0);
            (item, now.max(before + METER_FALL / MIN_LEVEL))
        };
        let heard = peaks.into_iter().map(loudness).collect();
        std::mem::replace(&mut self.sources, heard) != self.sources
    }

    /// The bars to draw, the part of the window each may cover, and how opaque they are.
    pub fn bars(&self, cx: &App) -> Vec<(Bounds<Pixels>, Bounds<Pixels>, f32)> {
        let mixer = self.mixer.read(cx);
        let mut bars = Vec::new();
        for Track { control, place, knob: thumb, bounds, visible, opacity } in &*self.tracks.borrow() {
            let end = match control {
                Control::Fader(Fader::Cell(strip, bus)) => part(mixer.cell_meter(*strip, *bus)),
                Control::Fader(Fader::Heading(Line::Strip(i))) => part(mixer.strip_meter(*i)),
                Control::Fader(Fader::Heading(Line::Bus(i))) => part(mixer.bus_meter(*i)),
                // Windows measures before the volume: the loudest sound reaches the knob.
                Control::Sources(items) => {
                    place * items.iter().filter_map(|item| self.sources.get(item)).copied().fold(0.0, f32::max)
                }
            };
            let (end, knob) = (bounds.size.width * end, bounds.size.width * *place);
            // On both sides of the knob, not over it.
            for (from, to) in [(px(0.), end.min(knob - *thumb / 2.)), (knob + *thumb / 2., end)] {
                if to > from {
                    let origin = bounds.origin + point(from, px(0.));
                    bars.push((Bounds::new(origin, size(to - from, bounds.size.height)), *visible, *opacity));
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
            for (bar, visible, opacity) in this.read(cx).bars(cx) {
                window.with_content_mask(Some(ContentMask { bounds: visible }), |window| {
                    window.paint_quad(fill(bar, rgb(METER).opacity(opacity)));
                });
            }
        };
        canvas(|_, _, _| (), paint).absolute().size_full()
    }
}

/// One rectangle of the grid, tinted red when muted.
pub fn tile(muted: bool, cx: &App) -> gpui_kit::Div {
    let theme = cx.theme();
    div().flex_none().border_2().border_color(theme.background).bg(if muted {
        rgb(MUTED_TILE).into()
    } else {
        theme.secondary
    })
}

/// The name beside the mouse while something is dragged. Small, so that the mark stays in sight.
pub struct Dragged {
    pub name: SharedString,
    /// What letting go would replace, or why it does nothing.
    pub note: Option<SharedString>,
    /// The mouse, seen from the corner of what is dragged.
    mouse: Point<Pixels>,
}

impl Dragged {
    /// How wide the note may be.
    const NOTE: Pixels = px(260.);

    pub fn new(name: SharedString, mouse: Point<Pixels>) -> Self {
        Self { name, note: None, mouse }
    }
}

impl Render for Dragged {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The note must be readable at the right edge of the window too.
        let left = window.viewport_size().width - window.mouse_position().x - Self::NOTE;
        let beside = if self.note.is_some() { left.min(px(12.)) } else { px(12.) };
        let name = div().max_w(px(168.)).truncate().font_semibold().child(self.name.clone());
        let label = div()
            .id("dragged")
            .role(Role::Status)
            .aria_label(self.note.clone().unwrap_or_default())
            .test_support()
            .px_2()
            .py_1()
            .rounded_md()
            .border_1()
            .border_color(rgb(THUMB))
            .bg(cx.theme().secondary)
            .text_color(cx.theme().foreground)
            .child(name)
            .children(self.note.clone().map(|note| div().max_w(Self::NOTE - px(20.)).text_sm().child(note)));
        div().relative().left(self.mouse.x + beside).top(self.mouse.y + px(12.)).child(label)
    }
}

/// Draws a slider larger. Its sizes are fixed, but relative to the size of text.
pub struct Bigger(pub AnyElement);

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

/// A speaker while sound passes, a crossed-out one on red while it does not.
pub fn speaker(id: (&'static str, usize), on: bool, cx: &App) -> Button {
    let button = Button::new(id).small();
    if on {
        return button.ghost().icon(IconName::Volume2);
    }
    button.danger().bg(cx.theme().danger).text_color(white()).icon(Icon::new(IconName::VolumeX).text_color(white()))
}

/// Notes where the slider is drawn, for its meter. While it is not `on`, no sound passes and it has none.
pub fn with_track(
    tracks: &Tracks,
    slider: Slider,
    control: Control,
    place: f32,
    knob: Pixels,
    on: bool,
) -> impl IntoElement + use<> {
    let tracks = tracks.clone();
    let note = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let visible = window.content_mask().bounds;
            if on {
                tracks.borrow_mut().push(Track { control, place, knob, bounds, visible, opacity: 1. });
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

/// A slider for a volume in Windows. `change` gets the new one, from 0 to 1.
pub fn volume_slider<V: 'static>(
    cx: &mut Context<V>,
    change: impl Fn(&mut V, f32, &mut Context<V>) + 'static,
) -> Entity<SliderState> {
    let slider = cx.new(|_| SliderState::new().min(0.).max(100.).step(1.));
    cx.subscribe(&slider, move |this, _, event: &SliderEvent, cx| {
        if let SliderEvent::Change(level) = event {
            change(this, level.end() / 100., cx);
        }
    })
    .detach();
    slider
}

/// Moves it to the volume Windows reports.
pub fn show_volume(slider: &Entity<SliderState>, volume: Volume, window: &mut Window, cx: &mut App) {
    let level = (volume.level * 100.).round();
    if slider.read(cx).value().end() != level {
        slider.update(cx, |slider, cx| slider.set_value(level, window, cx));
    }
}

/// The mute button, the slider and the percentage of a volume in Windows. The button does nothing yet.
/// A double-click on the slider of an application sets it to 100%, where Windows starts it. A device has no such
/// volume, and 100% could be far too loud.
pub fn volume_controls(
    tracks: &Tracks,
    slider: Option<&Entity<SliderState>>,
    button: (&'static str, usize),
    title: &str,
    items: Vec<Item>,
    Volume { level, mute }: Volume,
    cx: &App,
) -> (Button, Option<impl IntoElement + use<>>, gpui_kit::Div) {
    let resets = items.iter().all(|item| matches!(item, Item::Program { .. }));
    let slider = slider.map(|state| {
        let slider = Slider::new(state)
            .accessibility_label(format!("{title}, volume"))
            .bg(if mute { rgb(MUTED_TRACK) } else { rgb(GREEN).opacity(0.4) })
            .text_color(rgb(THUMB));
        let state = state.clone();
        // Seen before the slider sees it, which would move to the mouse.
        let press = move |event: &MouseDownEvent, _: &mut Window, cx: &mut App| {
            if resets && event.button == MouseButton::Left && event.click_count > 1 {
                cx.stop_propagation();
                state.update(cx, |_, cx| cx.emit(SliderEvent::Change(100_f32.into())));
            }
        };
        let slider = with_track(tracks, slider, Control::Sources(items), level, KNOB / SLIDER_SCALE, !mute);
        div().w_full().capture_any_mouse_down(press).child(slider)
    });
    let button = speaker(button, !mute, cx)
        .toggled(mute)
        .accessibility_label(format!("Mute {title}"))
        .tooltip(if mute { "Unmute" } else { "Mute" });
    let percent = div().flex_none().w(px(34.)).h_flex().justify_end().text_xs().child(format!("{:.0}%", level * 100.));
    (button, slider, percent)
}

/// Where a level is within the range, from 0 to 1.
pub fn part(level: f32) -> f32 {
    (level - MIN_LEVEL) / (MAX_LEVEL - MIN_LEVEL)
}

/// The whole range as 0 to 100 %, evenly spread over the decibels, so 0 dB is 83 %.
pub fn percent(level: f32) -> String {
    format!("{:.0}%", part(level) * 100.)
}

pub fn unavailable(cx: &App) -> impl IntoElement {
    div().px_2().text_xs().text_color(cx.theme().danger).child("Unavailable")
}

/// What to show instead of the grid.
pub fn message(connection: Connection) -> Option<String> {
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

/// The same, as a page shows it. `None` while Voicemeeter can be used.
pub fn message_page(mixer: &Mixer) -> Option<AnyElement> {
    let restarting = "Voicemeeter is being restarted. The mixer returns in a few seconds.";
    let text = if mixer.is_paused() { restarting.into() } else { message(mixer.connection())? };
    let text = div()
        .id("message")
        .role(Role::Status)
        .aria_label(text.clone())
        .test_support()
        .max_w(px(520.))
        .text_center()
        .child(text);
    Some(div().size_full().flex().items_center().justify_center().p_8().child(text).into_any_element())
}

#[cfg(test)]
mod tests {
    use super::*;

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
