//! The overlays of the mic trays: small windows over all others that say the state. Plain windows of Windows, because GPUI
//! would draw each of them 120 times a second (research.md of spec 007, 2). Where they may be: data-model.md there.

use crate::mic_art::{self, Chosen, Rgb};
use crate::mics::{SIZES, State};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use tiny_skia::Pixmap;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, w};

/// What an overlay shows, and where the settings want it.
#[derive(Clone, Debug, PartialEq)]
pub struct Overlay {
    pub number: u16,
    /// Of what it is linked to, if there are several mic trays.
    pub name: Option<String>,
    pub state: State,
    pub colour: Rgb,
    /// Instead of the symbol.
    pub picture: Option<Chosen>,
    /// In percent.
    pub size: u16,
    /// The top left corner in pixels. `None`: wherever there is room.
    pub place: Option<(i32, i32)>,
}

/// The user has put it there, or it was brought there. It is switched on from then on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    pub number: u16,
    pub size: u16,
    pub place: (i32, i32),
}

/// The part that the application needs, so that it can be tested without windows.
pub trait Overlays {
    /// All that are switched on. They go to where this says, also if the user has dragged one away.
    fn show(&self, overlays: Vec<Overlay>);
    /// Onto the screen with the mouse. Answers with `Placed`.
    fn bring(&self, overlay: Overlay);
}

type Place = (i32, i32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Area {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Area {
    fn new((left, top): Place, (width, height): (i32, i32)) -> Self {
        Self { left, top, right: left + width, bottom: top + height }
    }

    fn size(self) -> (i32, i32) {
        (self.right - self.left, self.bottom - self.top)
    }

    fn count(self) -> i64 {
        self.size().0 as i64 * self.size().1 as i64
    }

    fn contains(self, other: Self) -> bool {
        self.common(other) == Some(other)
    }

    fn common(self, other: Self) -> Option<Self> {
        let common = Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        (common.left < common.right && common.top < common.bottom).then_some(common)
    }

    /// The nearest place within it. It must be large enough.
    fn nearest(self, (x, y): Place, (width, height): (i32, i32)) -> Place {
        (x.min(self.right - width).max(self.left), y.min(self.bottom - height).max(self.top))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Screen {
    whole: Area,
    /// Without the taskbar.
    work: Area,
}

/// The main screen is the first one.
#[derive(Clone, Debug, PartialEq)]
struct Screens(Vec<Screen>);

impl Screens {
    /// The largest rectangles that are wholly on screens. They may reach over the edge between two of them.
    fn areas(&self) -> Vec<Area> {
        let screens: Vec<Area> = self.0.iter().map(|screen| screen.whole).collect();
        let edges = |edge: fn(&Area) -> i32| screens.iter().map(edge).collect::<Vec<_>>();
        let (lefts, tops) = (edges(|area| area.left), edges(|area| area.top));
        let (rights, bottoms) = (edges(|area| area.right), edges(|area| area.bottom));
        let mut areas: Vec<Area> = Vec::new();
        for left in lefts {
            for &top in &tops {
                for &right in &rights {
                    for &bottom in &bottoms {
                        let area = Area { left, top, right, bottom };
                        if left >= right || top >= bottom || areas.iter().any(|larger| larger.contains(area)) {
                            continue;
                        }
                        let covered = screens.iter().filter_map(|screen| screen.common(area)).map(Area::count);
                        if covered.sum::<i64>() == area.count() {
                            areas.retain(|smaller| !area.contains(*smaller));
                            areas.push(area);
                        }
                    }
                }
            }
        }
        areas
    }

    /// The nearest place at which all of it can be seen.
    fn fit(&self, place: Place, size: (i32, i32)) -> Place {
        let areas = self.areas().into_iter().filter(|area| area.size().0 >= size.0 && area.size().1 >= size.1);
        let away = |other: &Place| {
            let (x, y) = ((place.0 - other.0) as i64, (place.1 - other.1) as i64);
            x * x + y * y
        };
        let nearest = areas.map(|area| area.nearest(place, size)).min_by_key(away);
        // It is larger than every screen.
        nearest.unwrap_or((self.0[0].work.left, self.0[0].work.top))
    }

    /// Where one belongs for which the settings have this place. `others` are there already.
    fn place(&self, saved: Option<Place>, size: (i32, i32), others: &[Area], scale: f32) -> Place {
        let is_seen =
            |place: &Place| self.0.iter().any(|screen| screen.whole.common(Area::new(*place, size)).is_some());
        if let Some(place) = saved.filter(is_seen) {
            return self.fit(place, size);
        }
        let units = |units: f32| (units * scale).round() as i32;
        let work = self.0[0].work;
        let corner = work.nearest((work.right - size.0 - units(24.), work.top + units(24.)), size);
        let mut area = Area::new(corner, size);
        // Each step goes below another one, so there are at most as many steps.
        while let Some(other) = others.iter().find(|other| other.common(area).is_some()) {
            area = Area::new((corner.0, other.bottom + units(8.)), size);
        }
        if work.contains(area) { (area.left, area.top) } else { corner }
    }

    /// In the middle of the screen with the mouse, near its top.
    fn near(&self, mouse: Place, size: (i32, i32), scale: f32) -> Place {
        let under = |screen: &&Screen| screen.whole.contains(Area::new(mouse, (1, 1)));
        let work = self.0.iter().find(under).unwrap_or(&self.0[0]).work;
        let place = (work.left + (work.right - work.left - size.0) / 2, work.top + (80. * scale).round() as i32);
        self.fit(place, size)
    }

    /// One point at each side where it may be over the taskbar.
    fn over_taskbar(&self, area: Area) -> Vec<Place> {
        let (middle_x, middle_y) = ((area.left + area.right) / 2, (area.top + area.bottom) / 2);
        let mut points = Vec::new();
        for Screen { whole, work } in &self.0 {
            let Some(here) = whole.common(area) else { continue };
            for (is_over, x, y) in [
                (here.left < work.left, here.left + 2, middle_y),
                (here.right > work.right, here.right - 3, middle_y),
                (here.top < work.top, middle_x, here.top + 2),
                (here.bottom > work.bottom, middle_x, here.bottom - 3),
            ] {
                if is_over {
                    let last = |from: i32, to: i32| (from, to - 1);
                    let ((left, right), (top, bottom)) = (last(here.left, here.right), last(here.top, here.bottom));
                    points.push((x.clamp(left, right), y.clamp(top, bottom)));
                }
            }
        }
        points
    }
}

/// The calls to Windows, so that tests can refuse them. `show` returns whether Windows did it.
trait Desk {
    fn screens(&self) -> Screens;
    fn mouse(&self) -> Place;
    /// Above all other windows.
    fn show(&self, number: u16, place: Place, picture: &Pixmap) -> bool;
    fn move_to(&self, number: u16, place: Place);
    fn raise(&self, number: u16);
    fn hide(&self, number: u16);
    /// It does not come back.
    fn remove(&self, number: u16);
    /// Whether the taskbar is what the user sees there.
    fn is_taskbar(&self, at: Place) -> bool;
    /// `Rules::retry` has to be called every second, or not any more.
    fn set_retry(&self, on: bool);
    /// The same for `Rules::watch`, every 450 ms.
    fn set_watch(&self, on: bool);
}

/// What both threads use.
#[derive(Default)]
struct Shared {
    overlays: Mutex<Vec<Overlay>>,
    /// To be brought to the mouse.
    brought: Mutex<Vec<Overlay>>,
}

/// The rules for all overlays. Windows may call this thread again during a call of `desk`, so nothing stays borrowed then.
struct Rules<D> {
    desk: D,
    /// Pixels for each unit, at 100%.
    scale: f32,
    shared: Arc<Shared>,
    events: Sender<Placed>,
    shown: RefCell<BTreeMap<u16, Shown>>,
    retry: Cell<bool>,
    watch: Cell<bool>,
}

#[derive(Clone)]
struct Shown {
    /// With the size and the place it has now, if the user is changing them.
    overlay: Overlay,
    area: Area,
    /// Whether Windows has taken the picture.
    there: bool,
    drag: Option<Drag>,
}

#[derive(Clone, Copy)]
struct Drag {
    mouse: Place,
    from: Place,
    /// At the beginning, if the corner is dragged.
    size: Option<u16>,
    moved: bool,
}

impl<D: Desk> Rules<D> {
    fn new(desk: D, scale: f32, shared: Arc<Shared>, events: Sender<Placed>) -> Self {
        let (retry, watch) = (Cell::new(false), Cell::new(false));
        Self { desk, scale, shared, events, shown: RefCell::default(), retry, watch }
    }

    fn pixels(&self, overlay: &Overlay) -> f32 {
        self.scale * overlay.size as f32 / 100.
    }

    fn size(&self, overlay: &Overlay) -> (i32, i32) {
        let scale = self.pixels(overlay);
        let size = mic_art::overlay_size(overlay.name.as_deref(), scale).unwrap_or_else(|e| {
            log::error!("the name of an overlay cannot be measured: {e}");
            ((mic_art::WIDTH * scale) as u32, (mic_art::HEIGHT * scale) as u32)
        });
        (size.0 as i32, size.1 as i32)
    }

    fn get(&self, number: u16) -> Option<Shown> {
        self.shown.borrow().get(&number).cloned()
    }

    fn set(&self, number: u16, set: impl FnOnce(&mut Shown)) {
        if let Some(shown) = self.shown.borrow_mut().get_mut(&number) {
            set(shown);
        }
    }

    /// There is something new in `shared`.
    fn refresh(&self) {
        let overlays = self.shared.overlays.lock().unwrap().clone();
        let mut gone: Vec<u16> = self.shown.borrow().keys().copied().collect();
        gone.retain(|number| overlays.iter().all(|overlay| overlay.number != *number));
        for number in gone {
            self.shown.borrow_mut().remove(&number);
            self.desk.remove(number);
        }
        let screens = self.desk.screens();
        // Those with a place first, so that the others find the room that is left.
        for has_place in [true, false] {
            for overlay in overlays.iter().filter(|overlay| overlay.place.is_some() == has_place) {
                self.update(overlay.clone(), &screens);
            }
        }
        let brought = std::mem::take(&mut *self.shared.brought.lock().unwrap());
        for overlay in brought {
            let place = screens.near(self.desk.mouse(), self.size(&overlay), self.scale);
            self.send(Placed { number: overlay.number, size: overlay.size, place });
        }
        self.set_timers(&screens);
    }

    fn update(&self, mut overlay: Overlay, screens: &Screens) {
        let number = overlay.number;
        let before = self.get(number);
        if before.as_ref().is_some_and(|shown| shown.overlay == overlay) {
            return;
        }
        let drag = before.as_ref().and_then(|shown| shown.drag);
        if let Some(shown) = before.as_ref().filter(|_| drag.is_some()) {
            // The user is still deciding these two.
            (overlay.size, overlay.place) = (shown.overlay.size, shown.overlay.place);
        }
        let size = self.size(&overlay);
        let stays = |shown: &&Shown| (shown.overlay.place, shown.area.size()) == (overlay.place, size);
        let place = match before.as_ref().filter(|shown| drag.is_some() || stays(shown)) {
            Some(shown) => screens.fit((shown.area.left, shown.area.top), size),
            None => self.home(&overlay, size, screens),
        };
        let there = before.as_ref().is_some_and(|shown| shown.there);
        let (area, state) = (Area::new(place, size), overlay.state);
        self.shown.borrow_mut().insert(number, Shown { overlay, area, there, drag });
        let is_new = before.is_none_or(|shown| shown.overlay.state != state);
        if self.draw(number) && is_new {
            log::info!("mic tray {number}: overlay shows {}", state.word().to_lowercase());
        }
    }

    fn home(&self, overlay: &Overlay, size: (i32, i32), screens: &Screens) -> Place {
        let shown = self.shown.borrow();
        let others: Vec<_> =
            shown.iter().filter(|(number, _)| **number != overlay.number).map(|(_, shown)| shown.area).collect();
        screens.place(overlay.place, size, &others, self.scale)
    }

    /// Returns whether Windows has taken the picture. If not, nothing stays there that says an old state.
    fn draw(&self, number: u16) -> bool {
        let Some(Shown { overlay, area, there: before, .. }) = self.get(number) else { return false };
        let (name, state, scale) = (overlay.name.as_deref(), overlay.state, self.pixels(&overlay));
        let mark = |side| mic_art::mark(state, overlay.colour, overlay.picture.as_ref(), side);
        let picture = mic_art::overlay(name, state, mark, scale);
        let there = picture.as_ref().is_ok_and(|picture| self.desk.show(number, (area.left, area.top), picture));
        if !there {
            if before {
                log::warn!("mic tray {number}: the overlay cannot be drawn: {:?}", picture.err());
            }
            self.desk.hide(number);
        }
        self.set(number, |shown| shown.there = there);
        there
    }

    /// A second is over.
    fn retry(&self) {
        let missing: Vec<_> = self.shown.borrow().iter().filter(|(_, shown)| !shown.there).map(|(n, _)| *n).collect();
        for number in missing {
            if self.draw(number)
                && let Some(shown) = self.get(number)
            {
                log::info!("mic tray {number}: overlay shows {}", shown.overlay.state.word().to_lowercase());
            }
        }
        self.set_timers(&self.desk.screens());
    }

    /// Windows puts the taskbar on top of it again and again.
    fn watch(&self) {
        let screens = self.desk.screens();
        let shown: Vec<_> =
            self.shown.borrow().iter().filter(|(_, shown)| shown.there).map(|(n, s)| (*n, s.area)).collect();
        for (number, area) in shown {
            if screens.over_taskbar(area).into_iter().any(|point| self.desk.is_taskbar(point)) {
                self.desk.raise(number);
            }
        }
    }

    /// Another screen, or another size of one.
    fn screens_changed(&self) {
        // A drag ends here, and nothing of it was saved.
        self.shown.borrow_mut().values_mut().for_each(|shown| shown.drag = None);
        self.refresh();
        let screens = self.desk.screens();
        let mut all: Vec<_> = self.shown.borrow().values().map(|shown| shown.overlay.clone()).collect();
        all.sort_by_key(|overlay| overlay.place.is_none());
        // So that they do not make room for where the others were.
        self.shown.borrow_mut().values_mut().for_each(|shown| shown.area = Area::new((0, 0), (0, 0)));
        for overlay in all {
            let size = self.size(&overlay);
            let place = self.home(&overlay, size, &screens);
            self.set(overlay.number, |shown| shown.area = Area::new(place, size));
            self.draw(overlay.number);
        }
        self.set_timers(&screens);
    }

    /// Whether the mouse is on the corner.
    fn on_corner(&self, number: u16, mouse: Place) -> bool {
        self.get(number).is_some_and(|Shown { overlay, area, .. }| {
            let units = |units: f32| (units * self.pixels(&overlay)).round() as i32;
            mouse.0 >= area.right - units(23.).max(16) && mouse.1 >= area.bottom - units(18.).max(12)
        })
    }

    fn press(&self, number: u16) {
        let mouse = self.desk.mouse();
        let corner = self.on_corner(number, mouse);
        self.set(number, |shown| {
            let size = corner.then_some(shown.overlay.size);
            shown.drag = Some(Drag { mouse, from: (shown.area.left, shown.area.top), size, moved: false });
        });
        self.desk.raise(number);
    }

    fn motion(&self, number: u16) {
        let Some(Shown { mut overlay, area, drag: Some(drag), .. }) = self.get(number) else { return };
        let mouse = self.desk.mouse();
        let (x, y) = (mouse.0 - drag.mouse.0, mouse.1 - drag.mouse.1);
        let screens = self.desk.screens();
        if let Some(size) = drag.size {
            // Right and down by as much as it has: twice as large.
            let whole = (area.size().0 + area.size().1) as f32 / overlay.size as f32;
            let size = size as i32 + ((x + y) as f32 / whole).round() as i32;
            overlay.size = size.clamp(*SIZES.start() as i32, *SIZES.end() as i32) as u16;
        }
        let size = if drag.size.is_some() { self.size(&overlay) } else { area.size() };
        let to = if drag.size.is_some() { drag.from } else { (drag.from.0 + x, drag.from.1 + y) };
        let new = Area::new(screens.fit(to, size), size);
        if new == area {
            return;
        }
        overlay.place = Some((new.left, new.top));
        self.set(number, |shown| {
            (shown.overlay, shown.area, shown.drag) = (overlay, new, Some(Drag { moved: true, ..drag }));
        });
        if new.size() == area.size() {
            self.desk.move_to(number, (new.left, new.top));
        } else {
            self.draw(number);
        }
        self.set_timers(&screens);
    }

    /// The user has let go, or something has taken the mouse away.
    fn release(&self, number: u16) {
        let Some(Shown { overlay, area, drag: Some(drag), .. }) = self.get(number) else { return };
        self.set(number, |shown| shown.drag = None);
        self.desk.raise(number);
        if drag.moved {
            self.send(Placed { number, size: overlay.size, place: (area.left, area.top) });
        } else {
            // The settings may have changed while the button was down.
            self.refresh();
        }
    }

    fn send(&self, placed: Placed) {
        // Fails only while the application ends.
        _ = self.events.send(placed);
    }

    /// Nothing runs while all are there and none is over the taskbar.
    fn set_timers(&self, screens: &Screens) {
        let (retry, watch) = {
            let shown = self.shown.borrow();
            let watch = shown.values().any(|shown| shown.there && !screens.over_taskbar(shown.area).is_empty());
            (shown.values().any(|shown| !shown.there), watch)
        };
        if self.retry.replace(retry) != retry {
            self.desk.set_retry(retry);
        }
        if self.watch.replace(watch) != watch {
            self.desk.set_watch(watch);
        }
    }
}

const REFRESH: u32 = WM_APP + 1;
const RETRY: usize = 1;
const WATCH: usize = 2;

/// The overlays, on a thread of their own, which never calls the taskbar: an icon that waits for it must not keep an old
/// state on the screen. The thread begins with the first overlay.
pub struct Windows {
    shared: Arc<Shared>,
    events: Sender<Placed>,
    /// A window that is never shown and gets the messages. `None` if it cannot be made.
    host: OnceCell<Option<isize>>,
}

impl Windows {
    pub fn new() -> (Self, Receiver<Placed>) {
        let (events, received) = channel();
        (Self { shared: Arc::default(), events, host: OnceCell::new() }, received)
    }

    fn start(&self) -> Result<isize, String> {
        let (ready, started) = channel();
        let (shared, events) = (self.shared.clone(), self.events.clone());
        let thread = std::thread::Builder::new().name("overlays".into());
        thread.spawn(move || run(shared, events, ready)).map_err(|e| e.to_string())?;
        started.recv().map_err(|e| e.to_string())?
    }

    fn refresh(&self) {
        let start = || self.start().inspect_err(|e| log::error!("there are no overlays: {e}")).ok();
        if let Some(host) = *self.host.get_or_init(start) {
            // SAFETY: only sends a message, which has no pointers.
            if let Err(e) = unsafe { PostMessageW(Some(hwnd(host)), REFRESH, WPARAM(0), LPARAM(0)) } {
                log::error!("the overlays do not react: {e}");
            }
        }
    }

    /// Before the application ends.
    pub fn remove(&self) {
        if let Some(Some(host)) = self.host.get() {
            // SAFETY: as above. The answer comes when they are gone.
            unsafe { SendMessageTimeoutW(hwnd(*host), WM_CLOSE, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 1000, None) };
        }
    }
}

impl Overlays for Windows {
    fn show(&self, overlays: Vec<Overlay>) {
        let needed = !overlays.is_empty() || self.host.get().is_some();
        *self.shared.overlays.lock().unwrap() = overlays;
        if needed {
            self.refresh();
        }
    }

    fn bring(&self, overlay: Overlay) {
        self.shared.brought.lock().unwrap().push(overlay);
        self.refresh();
    }
}

fn hwnd(window: isize) -> HWND {
    HWND(window as *mut _)
}

thread_local! {
    static RULES: OnceCell<Rules<Real>> = const { OnceCell::new() };
}

const HOST: windows::core::PCWSTR = w!("VoicemeeterRouterOverlays");
const CLASS: windows::core::PCWSTR = w!("VoicemeeterRouterOverlay");

fn run(shared: Arc<Shared>, events: Sender<Placed>, ready: Sender<Result<isize, String>>) {
    // SAFETY: the windows, their classes and their messages stay on this thread.
    unsafe {
        // Places are real pixels, on each screen.
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let host = (|| {
            let module: HINSTANCE = GetModuleHandleW(None)?.into();
            for (name, handle) in [(HOST, handle_host as unsafe extern "system" fn(_, _, _, _) -> _), (CLASS, handle)] {
                let class = WNDCLASSW {
                    lpfnWndProc: Some(handle),
                    hInstance: module,
                    lpszClassName: name,
                    ..Default::default()
                };
                RegisterClassW(&class);
            }
            // An ordinary window: "message-only" ones are not told that the screens have changed.
            let host =
                CreateWindowExW(WS_EX_TOOLWINDOW, HOST, HOST, WS_POPUP, 0, 0, 0, 0, None, None, Some(module), None)?;
            windows::core::Result::Ok((host, module))
        })();
        let (host, module) = match host {
            Ok(host) => host,
            Err(e) => {
                _ = ready.send(Err(e.message()));
                return;
            }
        };
        let scale = GetDpiForSystem() as f32 / 96.;
        let desk = Real { host, module, windows: RefCell::default() };
        RULES.with(|rules| _ = rules.set(Rules::new(desk, scale, shared, events)));
        _ = ready.send(Ok(host.0 as isize));
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            DispatchMessageW(&message);
        }
    }
}

/// `None` if the rules do not exist yet.
fn with_rules<R>(act: impl FnOnce(&Rules<Real>) -> R) -> Option<R> {
    RULES.with(|rules| rules.get().map(act))
}

unsafe extern "system" fn handle_host(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let known = with_rules(|rules| {
        match message {
            REFRESH => rules.refresh(),
            WM_TIMER if wparam.0 == RETRY => rules.retry(),
            WM_TIMER if wparam.0 == WATCH => rules.watch(),
            WM_DISPLAYCHANGE => rules.screens_changed(),
            WM_SETTINGCHANGE if wparam.0 == SPI_SETWORKAREA.0 as usize => rules.screens_changed(),
            WM_CLOSE => {
                let numbers: Vec<u16> = rules.shown.take().into_keys().collect();
                numbers.into_iter().for_each(|number| rules.desk.remove(number));
                // SAFETY: ends the loop of this thread.
                unsafe { PostQuitMessage(0) };
            }
            _ => return false,
        }
        true
    });
    if known == Some(true) { LRESULT(0) } else { unsafe { DefWindowProcW(window, message, wparam, lparam) } }
}

unsafe extern "system" fn handle(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: the window belongs to this thread.
    let number = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as u16;
    let answer = with_rules(|rules| {
        match message {
            // A click does not take the keyboard from the program in front.
            WM_MOUSEACTIVATE => return Some(MA_NOACTIVATE as isize),
            // SAFETY: as above.
            WM_LBUTTONDOWN => unsafe {
                SetCapture(window);
                rules.press(number);
            },
            WM_MOUSEMOVE => rules.motion(number),
            WM_LBUTTONUP => {
                rules.release(number);
                // SAFETY: as above.
                unsafe {
                    if GetCapture() == window {
                        _ = ReleaseCapture();
                    }
                }
            }
            WM_CAPTURECHANGED => rules.release(number),
            WM_SETCURSOR => {
                let resizes = match rules.get(number).and_then(|shown| shown.drag) {
                    Some(drag) => drag.size.is_some(),
                    None => rules.on_corner(number, rules.desk.mouse()),
                };
                // SAFETY: the cursors are Windows' own and need no cleaning up.
                unsafe { SetCursor(LoadCursorW(None, if resizes { IDC_SIZENWSE } else { IDC_SIZEALL }).ok()) };
                return Some(1);
            }
            _ => return None,
        }
        Some(0)
    });
    match answer.flatten() {
        Some(answer) => LRESULT(answer),
        None => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

/// The screens of Windows, and a window for each overlay.
struct Real {
    host: HWND,
    module: HINSTANCE,
    windows: RefCell<BTreeMap<u16, isize>>,
}

impl Real {
    fn window(&self, number: u16) -> Option<HWND> {
        self.windows.borrow().get(&number).map(|window| hwnd(*window))
    }

    fn make(&self, number: u16) -> windows::core::Result<HWND> {
        if let Some(window) = self.window(number) {
            return Ok(window);
        }
        let style = WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
        // SAFETY: the window belongs to this thread, and is destroyed in `remove` or with the thread.
        let window = unsafe {
            let window =
                CreateWindowExW(style, CLASS, CLASS, WS_POPUP, 0, 0, 0, 0, None, None, Some(self.module), None)?;
            SetWindowLongPtrW(window, GWLP_USERDATA, number as isize);
            window
        };
        self.windows.borrow_mut().insert(number, window.0 as isize);
        Ok(window)
    }

    fn draw(&self, number: u16, place: Place, picture: &Pixmap) -> windows::core::Result<()> {
        let window = self.make(number)?;
        let (place, from) = (POINT { x: place.0, y: place.1 }, POINT::default());
        let size = SIZE { cx: picture.width() as i32, cy: picture.height() as i32 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
            ..Default::default()
        };
        // SAFETY: Windows copies the bitmap, which is deleted after that.
        unsafe {
            let bitmap = mic_art::bitmap(picture)?;
            let dc = CreateCompatibleDC(None);
            let before = SelectObject(dc, bitmap.into());
            let (place, size, from) = (Some(&raw const place), Some(&raw const size), Some(&raw const from));
            let drawn =
                UpdateLayeredWindow(window, None, place, size, Some(dc), from, COLORREF(0), Some(&blend), ULW_ALPHA);
            SelectObject(dc, before);
            _ = DeleteDC(dc);
            _ = DeleteObject(bitmap.into());
            drawn?;
            let flags = SWP_SHOWWINDOW | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, flags)
        }
    }

    fn set_timer(&self, timer: usize, ms: u32, on: bool) {
        // SAFETY: the timer belongs to the window of this thread.
        unsafe {
            if on {
                SetTimer(Some(self.host), timer, ms, None);
            } else {
                _ = KillTimer(Some(self.host), timer);
            }
        }
    }
}

impl Desk for Real {
    fn screens(&self) -> Screens {
        unsafe extern "system" fn add(monitor: HMONITOR, _: HDC, _: *mut RECT, to: LPARAM) -> BOOL {
            let area = |area: RECT| Area { left: area.left, top: area.top, right: area.right, bottom: area.bottom };
            let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            // SAFETY: `to` is the list below, which lives until all screens are there.
            unsafe {
                if GetMonitorInfoW(monitor, &mut info).as_bool() {
                    let screen = Screen { whole: area(info.rcMonitor), work: area(info.rcWork) };
                    let screens = &mut *(to.0 as *mut Vec<Screen>);
                    let first = info.dwFlags & MONITORINFOF_PRIMARY != 0;
                    screens.insert(if first { 0 } else { screens.len() }, screen);
                }
            }
            true.into()
        }
        let mut screens: Vec<Screen> = Vec::new();
        // SAFETY: as above.
        unsafe { _ = EnumDisplayMonitors(None, None, Some(add), LPARAM(&raw mut screens as isize)) };
        if screens.is_empty() {
            // Such as for a moment while the only one is changed.
            let whole = Area::new((0, 0), (1024, 768));
            screens.push(Screen { whole, work: whole });
        }
        Screens(screens)
    }

    fn mouse(&self) -> Place {
        let mut point = POINT::default();
        // SAFETY: Windows writes one point.
        unsafe { _ = GetCursorPos(&mut point) };
        (point.x, point.y)
    }

    fn show(&self, number: u16, place: Place, picture: &Pixmap) -> bool {
        let drawn = self.draw(number, place, picture);
        drawn.inspect_err(|e| log::debug!("mic tray {number}: no overlay: {e}")).is_ok()
    }

    fn move_to(&self, number: u16, (x, y): Place) {
        let Some(window) = self.window(number) else { return };
        // SAFETY: the window belongs to this thread.
        unsafe { _ = SetWindowPos(window, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER) };
    }

    fn raise(&self, number: u16) {
        let Some(window) = self.window(number) else { return };
        // SAFETY: as above.
        unsafe {
            _ = SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    fn hide(&self, number: u16) {
        let Some(window) = self.window(number) else { return };
        // SAFETY: as above.
        unsafe { _ = ShowWindow(window, SW_HIDE) };
    }

    fn remove(&self, number: u16) {
        let window = self.windows.borrow_mut().remove(&number);
        if let Some(window) = window {
            // SAFETY: as above, and nothing else knows it any more.
            unsafe { _ = DestroyWindow(hwnd(window)) };
        }
    }

    fn is_taskbar(&self, (x, y): Place) -> bool {
        let mut name = [0; 64];
        // SAFETY: Windows writes no more than fits into `name`.
        let length = unsafe { GetClassNameW(GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT), &mut name) };
        let name = String::from_utf16_lossy(&name[..length as usize]);
        ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"].contains(&name.as_str())
    }

    fn set_retry(&self, on: bool) {
        self.set_timer(RETRY, 1000, on);
    }

    fn set_watch(&self, on: bool) {
        self.set_timer(WATCH, 450, on);
    }
}

#[cfg(test)]
pub mod fake {
    use super::*;

    /// Notes what the application wants.
    #[derive(Default)]
    pub struct Fake {
        /// Each list it was told.
        pub shown: RefCell<Vec<Vec<Overlay>>>,
        pub brought: RefCell<Vec<Overlay>>,
    }

    impl Overlays for Fake {
        fn show(&self, overlays: Vec<Overlay>) {
            self.shown.borrow_mut().push(overlays);
        }
        fn bring(&self, overlay: Overlay) {
            self.brought.borrow_mut().push(overlay);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use State::*;
    use std::rc::Rc;

    fn screen(left: i32, top: i32, right: i32, bottom: i32) -> Screen {
        let whole = Area { left, top, right, bottom };
        // The taskbar is at the bottom.
        Screen { whole, work: Area { bottom: bottom - 48, ..whole } }
    }

    const SIZE: (i32, i32) = (154, 44);

    #[test]
    fn only_the_outer_edges_stop_it() {
        // Side by side, the second one left of the main one.
        let two = Screens(vec![screen(0, 0, 3840, 2160), screen(-3840, 0, 0, 2160)]);
        for x in -4000..4000 {
            assert_eq!(two.fit((x, -9), SIZE), (x.clamp(-3840, 3840 - 154), 0));
        }
        assert_eq!(two.fit((-80, 3000), SIZE), (-80, 2160 - 44));
        // At different heights: only where both are beside each other can it lie on the edge.
        let steps = Screens(vec![screen(0, 0, 800, 800), screen(800, 400, 1600, 1200)]);
        assert_eq!(steps.fit((720, 500), SIZE), (720, 500));
        for place in [(720, 300), (720, 790), (900, 100), (100, 1000), (790, 380)] {
            let area = Area::new(steps.fit(place, SIZE), SIZE);
            let seen: i64 = steps.0.iter().filter_map(|screen| screen.whole.common(area)).map(Area::count).sum();
            assert_eq!(seen, area.count(), "{place:?} became {area:?}");
        }
        assert_eq!(steps.fit((720, 300), SIZE), (646, 300));
    }

    #[test]
    fn the_saved_place_waits_for_its_screen() {
        let (one, other) = (screen(0, 0, 1920, 1080), screen(1920, 0, 3840, 1080));
        let saved = Some((3000, 500));
        let home = (1920 - 154 - 24, 24);
        assert_eq!(Screens(vec![one, other]).place(saved, SIZE, &[], 1.), (3000, 500));
        assert_eq!(Screens(vec![one]).place(saved, SIZE, &[], 1.), home);
        // Still partly on a screen.
        assert_eq!(Screens(vec![one]).place(Some((1900, 500)), SIZE, &[], 1.), (1920 - 154, 500));
        assert_eq!(Screens(vec![one]).place(None, SIZE, &[], 1.), home);
    }

    #[test]
    fn those_without_a_place_are_below_each_other() {
        let screens = Screens(vec![screen(0, 0, 1920, 1080)]);
        let mut others = Vec::new();
        for i in 0..5 {
            let place = screens.place(None, (193, 55), &others, 1.25);
            assert_eq!(place, (1920 - 193 - 30, 30 + i * 65));
            others.push(Area::new(place, (193, 55)));
        }
        // No room is left: better on top of each other than out of sight.
        let full = [Area::new((0, 0), (1920, 1000))];
        assert_eq!(screens.place(None, SIZE, &full, 1.), (1920 - 154 - 24, 24));
    }

    #[test]
    fn it_is_brought_to_the_screen_with_the_mouse() {
        let screens = Screens(vec![screen(0, 0, 1920, 1080), screen(-1000, 200, 0, 1200)]);
        assert_eq!(screens.near((500, 500), SIZE, 1.), ((1920 - 154) / 2, 80));
        assert_eq!(screens.near((-1, 900), SIZE, 1.), (-1000 + (1000 - 154) / 2, 280));
    }

    /// The place, and the size of the picture.
    type Seen = (Place, (u32, u32));

    #[derive(Default)]
    struct FakeDesk {
        screens: RefCell<Vec<Screen>>,
        mouse: Cell<Place>,
        seen: RefCell<BTreeMap<u16, Seen>>,
        refuses: Cell<bool>,
        calls: RefCell<Vec<String>>,
        taskbar_above: Cell<bool>,
        timers: Cell<[bool; 2]>,
        shared: Arc<Shared>,
        /// The calls during which the application would have to wait.
        locked: RefCell<Vec<&'static str>>,
    }

    impl FakeDesk {
        fn note(&self, call: &str, number: u16) {
            self.calls.borrow_mut().push(format!("{call} {number}"));
        }

        fn look(&self, call: &'static str) {
            if self.shared.overlays.try_lock().is_err() || self.shared.brought.try_lock().is_err() {
                self.locked.borrow_mut().push(call);
            }
        }
    }

    impl Desk for Rc<FakeDesk> {
        fn screens(&self) -> Screens {
            self.look("screens");
            Screens(self.screens.borrow().clone())
        }
        fn mouse(&self) -> Place {
            self.look("mouse");
            self.mouse.get()
        }
        fn show(&self, number: u16, place: Place, picture: &Pixmap) -> bool {
            self.look("show");
            self.note("show", number);
            if !self.refuses.get() {
                self.seen.borrow_mut().insert(number, (place, (picture.width(), picture.height())));
            }
            !self.refuses.get()
        }
        fn move_to(&self, number: u16, place: Place) {
            self.look("move_to");
            self.seen.borrow_mut().get_mut(&number).unwrap().0 = place;
        }
        fn raise(&self, number: u16) {
            self.look("raise");
            self.note("raise", number);
        }
        fn hide(&self, number: u16) {
            self.look("hide");
            self.seen.borrow_mut().remove(&number);
        }
        fn remove(&self, number: u16) {
            self.look("remove");
            self.seen.borrow_mut().remove(&number);
        }
        fn is_taskbar(&self, _: Place) -> bool {
            self.look("is_taskbar");
            self.taskbar_above.get()
        }
        fn set_retry(&self, on: bool) {
            self.look("set_retry");
            self.timers.set([on, self.timers.get()[1]]);
        }
        fn set_watch(&self, on: bool) {
            self.look("set_watch");
            self.timers.set([self.timers.get()[0], on]);
        }
    }

    fn overlay(number: u16, state: State) -> Overlay {
        Overlay { number, name: None, state, colour: mic_art::GREY, picture: None, size: 100, place: None }
    }

    struct Rig {
        desk: Rc<FakeDesk>,
        shared: Arc<Shared>,
        rules: Rules<Rc<FakeDesk>>,
        events: Receiver<Placed>,
    }

    impl Rig {
        fn new(overlays: &[Overlay]) -> Self {
            let (desk, (sender, events)) = (Rc::<FakeDesk>::default(), channel());
            let shared = desk.shared.clone();
            *desk.screens.borrow_mut() = vec![screen(0, 0, 1920, 1080)];
            let rig = Self { rules: Rules::new(desk.clone(), 1., shared.clone(), sender), desk, shared, events };
            rig.show(overlays);
            rig
        }

        fn show(&self, overlays: &[Overlay]) {
            *self.shared.overlays.lock().unwrap() = overlays.to_vec();
            self.rules.refresh();
        }

        fn seen(&self, number: u16) -> Option<Seen> {
            self.desk.seen.borrow().get(&number).copied()
        }

        fn drag(&self, number: u16, from: Place, steps: &[Place]) {
            self.desk.mouse.set(from);
            self.rules.press(number);
            for (x, y) in steps {
                self.desk.mouse.set((from.0 + x, from.1 + y));
                self.rules.motion(number);
            }
        }

        fn placed(&self) -> Vec<Placed> {
            self.events.try_iter().collect()
        }
    }

    #[test]
    fn nothing_is_drawn_while_nothing_changes() {
        let rig = Rig::new(&[overlay(1, Live), overlay(2, Live)]);
        assert_eq!(rig.desk.calls.take(), ["show 1", "show 2"]);
        rig.show(&[overlay(1, Live), overlay(2, Live)]);
        assert_eq!(rig.desk.calls.take(), [""; 0]);
        rig.show(&[overlay(1, Live), overlay(2, Muted)]);
        assert_eq!(rig.desk.calls.take(), ["show 2"]);
        rig.show(&[overlay(2, Muted)]);
        assert_eq!((rig.seen(1), rig.desk.calls.take()), (None, vec![]));
        assert_eq!(rig.desk.timers.get(), [false; 2]);
    }

    #[test]
    fn a_refused_picture_leaves_no_old_state() {
        let rig = Rig::new(&[overlay(1, Muted)]);
        rig.desk.refuses.set(true);
        rig.show(&[overlay(1, Live)]);
        assert_eq!((rig.seen(1), rig.desk.timers.get()), (None, [true, false]));
        rig.rules.retry();
        assert_eq!((rig.seen(1), rig.desk.timers.get()), (None, [true, false]));
        rig.show(&[overlay(1, Unknown)]);
        rig.desk.refuses.set(false);
        rig.rules.retry();
        // The state of that moment.
        assert_eq!(rig.rules.get(1).unwrap().overlay.state, Unknown);
        assert!(rig.seen(1).is_some());
        assert_eq!(rig.desk.timers.get(), [false; 2]);
    }

    #[test]
    fn it_is_dragged_and_saved_once() {
        let rig = Rig::new(&[overlay(1, Live)]);
        let (start, size) = rig.seen(1).unwrap();
        assert_eq!(start, (1742, 24));
        let from = (start.0 + 10, start.1 + 10);
        rig.drag(1, from, &[(-100, 50), (-900, 500), (-5000, 300)]);
        assert_eq!(rig.seen(1), Some(((0, 324), size)), "against the edge");
        // The state goes on meanwhile.
        rig.show(&[overlay(1, Muted)]);
        assert_eq!(rig.seen(1), Some(((0, 324), size)));
        assert_eq!(rig.placed(), []);
        rig.rules.release(1);
        rig.rules.release(1);
        assert_eq!(rig.placed(), [Placed { number: 1, size: 100, place: (0, 324) }]);
        // Saved: nothing moves, and nothing is drawn.
        rig.desk.calls.take();
        rig.show(&[Overlay { place: Some((0, 324)), ..overlay(1, Muted) }]);
        assert_eq!((rig.seen(1), rig.desk.calls.take()), (Some(((0, 324), size)), vec![]));
        // A click alone changes nothing.
        rig.drag(1, (5, 330), &[(0, 0)]);
        rig.rules.release(1);
        assert_eq!(rig.placed(), []);
        // It could not be saved, so the settings still say the old place.
        rig.drag(1, (5, 330), &[(200, 0)]);
        rig.rules.release(1);
        rig.show(&[Overlay { place: Some((0, 324)), ..overlay(1, Muted) }]);
        assert_eq!(rig.seen(1), Some(((0, 324), size)));
    }

    #[test]
    fn its_corner_changes_the_size() {
        let rig = Rig::new(&[Overlay { place: Some((500, 300)), ..overlay(1, Live) }]);
        let corner = (500 + 154 - 5, 300 + 44 - 5);
        for (steps, size) in [((99, 0), 150), ((0, 198), 200), ((900, 900), 300), ((-100, -100), 60)] {
            rig.show(&[Overlay { place: Some((500, 300)), ..overlay(1, Live) }]);
            rig.drag(1, corner, &[(1, 1), steps]);
            rig.rules.release(1);
            assert_eq!(rig.placed(), [Placed { number: 1, size, place: (500, 300) }]);
            let expected = mic_art::overlay_size(None, size as f32 / 100.).unwrap();
            assert_eq!(rig.seen(1), Some(((500, 300), expected)));
        }
        // At the edge there is no room to the right.
        rig.show(&[Overlay { place: Some((1766, 300)), ..overlay(1, Live) }]);
        rig.drag(1, (1766 + 150, 340), &[(198, 0)]);
        assert_eq!(rig.seen(1), Some(((1920 - 308, 300), (308, 88))));
    }

    #[test]
    fn it_follows_its_settings_and_the_screens() {
        let saved = Overlay { place: Some((3000, 500)), ..overlay(1, Live) };
        let rig = Rig::new(&[]);
        let both = [screen(0, 0, 1920, 1080), screen(1920, 0, 3840, 1080)];
        *rig.desk.screens.borrow_mut() = both.to_vec();
        rig.show(&[saved.clone(), overlay(2, Live)]);
        assert_eq!([1, 2].map(|number| rig.seen(number).unwrap().0), [(3000, 500), (1742, 24)]);
        rig.desk.screens.borrow_mut().truncate(1);
        rig.rules.screens_changed();
        assert_eq!([1, 2].map(|number| rig.seen(number).unwrap().0), [(1742, 24), (1742, 76)]);
        *rig.desk.screens.borrow_mut() = both.to_vec();
        rig.rules.screens_changed();
        assert_eq!([1, 2].map(|number| rig.seen(number).unwrap().0), [(3000, 500), (1742, 24)]);
        assert_eq!(rig.placed(), [], "the settings keep the place");
        // "Reset overlay position", and a size from the menu.
        rig.show(&[overlay(1, Live), overlay(2, Live)]);
        assert_eq!(rig.seen(1).unwrap().0, (1742, 76), "below the one that is there");
        rig.show(&[Overlay { size: 200, ..saved.clone() }, overlay(2, Live)]);
        assert_eq!(rig.seen(1), Some(((3000, 500), (308, 88))));
    }

    #[test]
    fn it_is_brought_to_the_mouse() {
        let rig = Rig::new(&[]);
        rig.desk.mouse.set((100, 900));
        rig.shared.brought.lock().unwrap().push(Overlay { size: 200, ..overlay(3, Live) });
        rig.rules.refresh();
        rig.rules.refresh();
        assert_eq!(rig.placed(), [Placed { number: 3, size: 200, place: ((1920 - 308) / 2, 80) }]);
    }

    #[test]
    fn it_is_raised_only_if_the_taskbar_is_above_it() {
        let rig = Rig::new(&[Overlay { place: Some((100, 1000)), ..overlay(1, Live) }, overlay(2, Live)]);
        // It reaches over the taskbar, the other one does not.
        assert_eq!(rig.desk.timers.get(), [false, true]);
        rig.desk.calls.take();
        rig.rules.watch();
        assert_eq!(rig.desk.calls.take(), [""; 0]);
        rig.desk.taskbar_above.set(true);
        rig.rules.watch();
        assert_eq!(rig.desk.calls.take(), ["raise 1"]);
        rig.show(&[Overlay { place: Some((100, 500)), ..overlay(1, Live) }, overlay(2, Live)]);
        assert_eq!(rig.desk.timers.get(), [false; 2]);
    }

    #[test]
    fn the_application_never_waits_for_windows() {
        let rig = Rig::new(&[Overlay { place: Some((100, 1000)), ..overlay(1, Live) }, overlay(2, Live)]);
        rig.drag(1, (110, 1010), &[(50, 0)]);
        rig.rules.release(1);
        rig.rules.watch();
        rig.rules.screens_changed();
        rig.desk.refuses.set(true);
        rig.show(&[overlay(1, Muted)]);
        rig.rules.retry();
        rig.shared.brought.lock().unwrap().push(overlay(1, Muted));
        rig.rules.refresh();
        // `show` and `bring` of the application need these locks.
        assert_eq!(rig.desk.locked.take(), [""; 0]);
    }

    #[test]
    fn a_drag_that_saves_nothing_leaves_it_where_the_settings_say() {
        let saved = Overlay { place: Some((500, 300)), ..overlay(1, Live) };
        let (inside, corner) = ((510, 310), (500 + 154 - 5, 300 + 44 - 5));
        let size = |percent: u16| mic_art::overlay_size(None, percent as f32 / 100.).unwrap();
        // It is there, or the settings get to know where it is.
        let check = |rig: &Rig, what: &str| {
            let settings = Placed { number: 1, size: 100, place: (500, 300) };
            let last = rig.placed().pop().unwrap_or(settings);
            assert_eq!(rig.seen(1), Some((last.place, size(last.size))), "{what}");
        };
        for (what, from) in [("moved", inside), ("another size", corner)] {
            let rig = Rig::new(std::slice::from_ref(&saved));
            rig.drag(1, from, &[(99, 0)]);
            // Another screen, or only the room beside the taskbar.
            rig.rules.screens_changed();
            rig.rules.release(1);
            check(&rig, what);
        }
        // The first drag could not be saved, which is told while the user has pressed the button again.
        let rig = Rig::new(std::slice::from_ref(&saved));
        rig.drag(1, inside, &[(99, 0)]);
        rig.rules.release(1);
        assert_eq!(rig.placed().len(), 1);
        rig.drag(1, (609, 310), &[]);
        rig.show(std::slice::from_ref(&saved));
        rig.rules.release(1);
        check(&rig, "pressed again");
    }
}
