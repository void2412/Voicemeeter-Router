//! The icons beside the Windows clock, of the application and of the mic trays, with their menus and notifications, and hiding
//! the window behind the first one. What happens then is decided in app.rs. Texts: contracts/external-interfaces.md of the
//! specs 004 and 007.

use crate::app::TITLE;
use crate::mic_art::{self, Chosen, Rgb};
use crate::mics::{self, Change, Device, Mic, Stamp, State};
use crate::mixer::Connection;
use crate::startup::Startup;
use gpui_kit::{App, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, DeleteObject, GetMonitorInfoW, HBITMAP, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITORINFO,
    MonitorFromPoint, MonitorFromWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::Dialogs::{CC_ENABLEHOOK, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW, ChooseColorW};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NIN_SELECT,
    NINF_KEY, NOTIFY_ICON_MESSAGE, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

pub const STILL_RUNNING: &str = "Voicemeeter Router is still running. Its icon is beside the clock, maybe behind the arrow. \
     To end it, right-click the icon and choose Exit.";

/// What the user did with an icon, and what the icons of the mic trays show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Open,
    Exit,
    /// Has changed "Start with Windows".
    Startup,
    /// Wants to see the Mic Tray page.
    MicPage,
    /// Wants this from the mic tray with this number.
    Mic(u16, Change),
    /// What the icon of this mic tray shows from now on. `None`: it is not there.
    Shown(u16, Option<State>),
}

/// What the tray has to know of a mic tray.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MicIcon {
    pub number: u16,
    /// Of what it is linked to.
    pub names: String,
    pub state: State,
    pub stamp: Stamp,
    /// Of the symbol for this state.
    pub colour: Rgb,
    /// Instead of the symbol.
    pub picture: Option<Chosen>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Connected,
    NotRunning,
    NotConnected,
}

impl Look {
    pub fn of(connection: Connection) -> Self {
        match connection {
            Connection::Connected => Self::Connected,
            Connection::Disconnected => Self::NotRunning,
            Connection::NotInstalled | Connection::CannotConnect(_) | Connection::Unsupported(_) => Self::NotConnected,
        }
    }

    fn tooltip(self) -> String {
        match self {
            Self::Connected => TITLE.into(),
            Self::NotRunning => format!("{TITLE} - Voicemeeter is not running"),
            Self::NotConnected => format!("{TITLE} - not connected to Voicemeeter"),
        }
    }

    /// The number in assets/app.rc.
    fn icon(self) -> usize {
        if self == Self::Connected { 1 } else { 2 }
    }
}

/// What the menus of the mic trays show besides the state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Menus {
    pub mics: BTreeMap<u16, Mic>,
    /// The playback devices that are connected.
    pub devices: Vec<Device>,
}

/// The part of the tray that the application needs, so that it can be tested without one.
pub trait Tray {
    /// Whether the user can see the icon. Without it, the window must not be hidden.
    fn is_added(&self) -> bool;
    fn set_look(&self, look: Look);
    /// All mic trays that have an icon.
    fn set_mics(&self, mics: Vec<MicIcon>);
    fn set_menus(&self, menus: Menus);
    fn notify(&self, text: &str);
    fn hide(&self, window: &Window, cx: &mut App);
    /// Also brings it to the front.
    fn show(&self, window: &Window, cx: &mut App);
}

const FROM_ICON: u32 = WM_APP + 1;
const REFRESH: u32 = WM_APP + 2;
const NEW_NOTICE: u32 = WM_APP + 3;
const RETRY: usize = 1;
const RETRY_MS: u32 = 1000;

/// What both threads use.
#[derive(Default)]
struct Shared {
    added: AtomicBool,
    look: Mutex<Option<Look>>,
    mics: Mutex<Vec<MicIcon>>,
    menus: Mutex<Menus>,
    notices: Mutex<Vec<String>>,
}

pub struct Windows {
    /// The window of the icons, never shown.
    icon: isize,
    shared: Arc<Shared>,
    /// Whether `hide` was the last thing done to the main window.
    hidden: Cell<bool>,
}

impl Windows {
    /// On a thread of its own, because an open menu stops the thread it belongs to.
    pub fn start() -> Result<(Self, Receiver<Event>), String> {
        let (events, received) = channel();
        let (ready, started) = channel();
        let shared = Arc::new(Shared::default());
        let ours = shared.clone();
        std::thread::Builder::new()
            .name("tray".into())
            .spawn(move || run(ours, events, ready))
            .map_err(|e| e.to_string())?;
        let icon = started.recv().map_err(|e| e.to_string())??;
        Ok((Self { icon, shared, hidden: Cell::new(false) }, received))
    }

    /// Takes the icons away. Windows would leave them there until the mouse touches them.
    pub fn remove(&self) {
        // SAFETY: only sends a message, which has no pointers. The answer comes when the icons are gone.
        unsafe { SendMessageTimeoutW(hwnd(self.icon), WM_CLOSE, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 1000, None) };
    }

    fn post(&self, message: u32) {
        // SAFETY: only sends a message, which has no pointers.
        if let Err(e) = unsafe { PostMessageW(Some(hwnd(self.icon)), message, WPARAM(0), LPARAM(0)) } {
            log::error!("the tray icon does not react: {e}");
        }
    }
}

impl Tray for Windows {
    fn is_added(&self) -> bool {
        self.shared.added.load(Ordering::Acquire)
    }

    fn set_look(&self, look: Look) {
        *self.shared.look.lock().unwrap() = Some(look);
        self.post(REFRESH);
    }

    fn set_mics(&self, mics: Vec<MicIcon>) {
        *self.shared.mics.lock().unwrap() = mics;
        self.post(REFRESH);
    }

    fn set_menus(&self, menus: Menus) {
        *self.shared.menus.lock().unwrap() = menus;
    }

    fn notify(&self, text: &str) {
        self.shared.notices.lock().unwrap().push(text.into());
        self.post(NEW_NOTICE);
    }

    fn hide(&self, window: &Window, cx: &mut App) {
        let Some(main) = main_window(window) else { return };
        self.hidden.set(true);
        // Later, because Windows calls GPUI back at once, and GPUI is busy now.
        // SAFETY: the window belongs to this thread; if it is gone by then, Windows refuses the call.
        cx.spawn(async move |_| _ = unsafe { ShowWindow(hwnd(main), SW_HIDE) }).detach();
    }

    fn show(&self, window: &Window, cx: &mut App) {
        let was_hidden = self.hidden.replace(false);
        let (main, handle) = (main_window(window), window.window_handle());
        cx.spawn(async move |cx| {
            // GPUI itself shows a window that was never shown, and restores a minimized one.
            if let Some(main) = main.filter(|_| was_hidden) {
                // SAFETY: as in `hide`.
                unsafe { show_again(hwnd(main)) };
            }
            handle.update(cx, |_, window, _| window.activate_window()).ok();
        })
        .detach();
    }
}

fn hwnd(window: isize) -> HWND {
    HWND(window as *mut c_void)
}

/// `None` in tests, whose windows are not real.
fn main_window(window: &Window) -> Option<isize> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

/// Where it was, or on a screen that is there if that one is gone.
unsafe fn show_again(window: HWND) {
    unsafe {
        if MonitorFromWindow(window, MONITOR_DEFAULTTONULL).is_invalid() {
            let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            if GetWindowPlacement(window, &mut place).is_ok() {
                let maximized =
                    place.showCmd == SW_SHOWMAXIMIZED.0 as u32 || place.flags.contains(WPF_RESTORETOMAXIMIZED);
                place.showCmd = if maximized { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL }.0 as u32;
                // Windows moves it onto a screen.
                if SetWindowPlacement(window, &place).is_ok() {
                    return;
                }
            }
        }
        _ = ShowWindow(window, if IsIconic(window).as_bool() { SW_RESTORE } else { SW_SHOW });
    }
}

/// The number of the application's own icon. That of a mic tray is `MIC` and its number.
const OWN: u32 = 1;
const MIC: u32 = 100;

/// What an icon looks like.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Face {
    id: u32,
    tooltip: String,
    picture: Picture,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Picture {
    /// The number in assets/app.rc.
    Own(usize),
    Symbol(State, Rgb),
    Chosen(Chosen),
}

/// The calls to Windows for the icons, so that tests can refuse each of them. They return whether Windows has done it.
trait Taskbar {
    fn add(&self, face: &Face) -> bool;
    fn change(&self, face: &Face) -> bool;
    fn remove(&self, id: u32) -> bool;
    /// Without it, the messages of a new icon do not say whose they are.
    fn set_version(&self, id: u32) -> bool;
    /// `Icons::retry` has to be called every second, or not any more.
    fn set_timer(&self, on: bool);
}

/// The menu of an icon.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Menu {
    Own,
    /// As it was when the menu was asked for.
    Mic(MicIcon),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Entry {
    Separator,
    Item {
        text: String,
        tick: bool,
        grey: bool,
        bold: bool,
        /// What is sent if the user chooses it.
        event: Option<Event>,
    },
    /// The symbol in this colour is beside it.
    Colour {
        text: String,
        tick: bool,
        state: State,
        colour: Rgb,
        event: Event,
    },
    /// Opens more of them.
    Sub {
        text: String,
        entries: Vec<Entry>,
    },
}

fn item(text: &str, event: impl Into<Option<Event>>) -> Entry {
    Entry::Item { text: text.into(), tick: false, grey: false, bold: false, event: event.into() }
}

fn startup_item(tick: bool) -> Entry {
    Entry::Item { text: "Start with Windows".into(), tick, grey: false, bold: false, event: Some(Event::Startup) }
}

/// Those in the menu of the application's own icon.
fn own_entries(startup: bool) -> Vec<Entry> {
    let open = Entry::Item { text: "Open".into(), tick: false, grey: false, bold: true, event: Some(Event::Open) };
    vec![open, startup_item(startup), Entry::Separator, item("Exit", Event::Exit)]
}

/// The entries in the menu of a mic tray. `startup`: whether the application starts with Windows.
fn entries(mic: &MicIcon, settings: &Mic, devices: &[Device], startup: bool) -> Vec<Entry> {
    let mute = mic.state != State::Muted;
    let change = |text: &str, tick, grey, change| {
        let (text, event) = (text.into(), Some(Event::Mic(mic.number, change)));
        Entry::Item { text, tick, grey, bold: false, event }
    };
    let size = |size: u16| {
        let text = format!("{size}%{}", if size == Mic::default().size { " (default)" } else { "" });
        change(&text, size == settings.size, false, Change::Size(size))
    };
    let looks = |text: &str, muted: bool| {
        let present = settings.look(muted);
        let mut entries: Vec<_> = mics::Look::COLOURS
            .into_iter()
            .map(|(look, name)| {
                let first = if look == *Mic::default().look(muted) { " (default)" } else { "" };
                let (name, tick) = (mics::title(name), look == *present);
                let (state, colour) = (if muted { State::Muted } else { State::Live }, mic_art::colour(&look));
                let event = Event::Mic(mic.number, Change::Look(muted, look));
                Entry::Colour { text: name + first, tick, state, colour: colour.unwrap_or(mic_art::GREY), event }
            })
            .collect();
        let (own, picture) = (matches!(present, mics::Look::Own(_)), matches!(present, mics::Look::Picture(_)));
        entries.extend([
            Entry::Separator,
            change("Own colour…", own, false, Change::AskColour(muted)),
            change("Picture…", picture, false, Change::AskPicture(muted)),
        ]);
        Entry::Sub { text: text.into(), entries }
    };
    let outputs = settings.outputs(devices).into_iter();
    let mut outputs: Vec<_> = outputs
        .map(|(output, text)| change(&text, settings.plays_on(output.as_ref()), false, Change::Output(output)))
        .collect();
    outputs.insert(1, Entry::Separator);
    vec![
        Entry::Item { text: mic.text(usize::MAX), tick: false, grey: true, bold: false, event: None },
        Entry::Item {
            text: if mute { "Mute" } else { "Unmute" }.into(),
            tick: false,
            grey: mic.state == State::Unknown,
            bold: true,
            event: Some(Event::Mic(mic.number, Change::Mute(mute, mic.stamp))),
        },
        Entry::Separator,
        change("Show overlay", settings.overlay, false, Change::Overlay(!settings.overlay)),
        Entry::Sub {
            text: format!("Overlay size ({}%)", settings.size),
            entries: [60, 75, 100, 125, 150, 175, 200, 250, 300].map(size).into(),
        },
        change("Bring overlay here", false, false, Change::Bring),
        change("Reset overlay position", false, !settings.overlay, Change::ResetPlace),
        Entry::Separator,
        looks("Live icon", false),
        looks("Muted icon", true),
        Entry::Separator,
        change("Play sounds", settings.sounds, false, Change::Sounds(!settings.sounds)),
        Entry::Sub { text: "Output of the sounds".into(), entries: outputs },
        Entry::Sub {
            text: "Test sounds".into(),
            entries: vec![
                change("Mute sound", false, false, Change::Test(true)),
                change("Unmute sound", false, false, Change::Test(false)),
            ],
        },
        Entry::Separator,
        item("Mic Tray page", Event::MicPage),
        startup_item(startup),
        change("Exit", false, false, Change::Off),
    ]
}

impl MicIcon {
    /// Names and state, in at most `length` UTF-16 units.
    fn text(&self, length: usize) -> String {
        fit(&self.names, &format!(" - {}", self.state.word()), length)
    }

    fn face(&self) -> Face {
        let id = MIC + self.number as u32;
        let symbol = Picture::Symbol(self.state, self.colour);
        Face { id, tooltip: self.text(127), picture: self.picture.clone().map_or(symbol, Picture::Chosen) }
    }
}

/// Both together. If that has more than `length` UTF-16 units, the names are cut.
pub fn fit(names: &str, rest: &str, length: usize) -> String {
    let units = |text: &str| text.encode_utf16().count();
    if units(names) + units(rest) <= length {
        return format!("{names}{rest}");
    }
    let mut room = length.saturating_sub(units(rest) + 1);
    let fits = |character: &char| {
        let left = room.checked_sub(character.len_utf16());
        room = left.unwrap_or(0);
        left.is_some()
    };
    format!("{}…{rest}", names.chars().take_while(fits).collect::<String>())
}

/// The rules for all icons. They show what is in `shared`. Windows may call this thread again during a call of `taskbar` and
/// while a menu is open, so nothing stays borrowed then.
struct Icons<T> {
    taskbar: T,
    shared: Arc<Shared>,
    events: Sender<Event>,
    slots: RefCell<BTreeMap<u32, Slot>>,
    timer: Cell<bool>,
    menu: Cell<bool>,
    /// The application ends, so no icon may come back.
    ended: Cell<bool>,
}

/// What is known of one icon.
#[derive(Clone, Default)]
struct Slot {
    /// What Windows has taken last. `None`: it counts as not there, and is tried again.
    shown: Option<Shown>,
    /// Windows has added it, and not taken it away since.
    added: bool,
    /// Whether the log already says that it is missing.
    told: bool,
    /// What it showed when the left button was released, if that was its last message. The picture can change before Windows
    /// reports the click.
    released: Option<MicIcon>,
}

#[derive(Clone)]
struct Shown {
    face: Face,
    /// `None` for the application's own icon.
    mic: Option<MicIcon>,
}

impl<T: Taskbar> Icons<T> {
    fn new(taskbar: T, shared: Arc<Shared>, events: Sender<Event>) -> Self {
        let [timer, menu, ended] = [(); 3].map(|()| Cell::new(false));
        Self { taskbar, shared, events, slots: RefCell::default(), timer, menu, ended }
    }

    fn own_face(&self) -> Face {
        // Until the first step of the application it is as good as connected.
        let look = self.shared.look.lock().unwrap().unwrap_or(Look::Connected);
        Face { id: OWN, tooltip: look.tooltip(), picture: Picture::Own(look.icon()) }
    }

    fn wanted(&self) -> Vec<Shown> {
        let mics = self.shared.mics.lock().unwrap().clone();
        let mics = mics.into_iter().map(|mic| Shown { face: mic.face(), mic: Some(mic) });
        std::iter::once(Shown { face: self.own_face(), mic: None }).chain(mics).collect()
    }

    /// At the start, and when the taskbar has restarted.
    fn add_all(&self) {
        let wanted = self.wanted();
        self.take_away_others(&wanted);
        // The new taskbar has none of them, so there is nothing to try again.
        self.slots.borrow_mut().retain(|id, _| wanted.iter().any(|icon| icon.face.id == *id));
        wanted.into_iter().for_each(|icon| self.add(icon));
        self.set_timer();
    }

    /// There is something new in `shared`.
    fn refresh(&self) {
        let wanted = self.wanted();
        self.take_away_others(&wanted);
        for icon in wanted {
            let id = icon.face.id;
            let slot = self.slots.borrow().get(&id).cloned();
            match slot.map(|slot| slot.shown) {
                None => self.add(icon),
                // Its next second comes.
                Some(None) => (),
                // What a click carries may be new.
                Some(Some(shown)) if shown.face == icon.face => self.set_slot(id, |slot| slot.shown = Some(icon)),
                Some(Some(_)) if self.taskbar.change(&icon.face) => self.taken(icon),
                Some(Some(_)) => self.add(icon),
            }
        }
        self.set_timer();
    }

    /// A second is over.
    fn retry(&self) {
        let wanted = self.wanted();
        self.take_away_others(&wanted);
        let missing = |icon: &Shown| self.slots.borrow().get(&icon.face.id).is_none_or(|slot| slot.shown.is_none());
        wanted.into_iter().filter(missing).for_each(|icon| self.add(icon));
        self.set_timer();
    }

    /// An icon has sent one of Windows' messages. Returns the menu that has to be opened for it.
    fn message(&self, id: u32, message: u32) -> Option<Menu> {
        let (shown, released) = {
            let mut slots = self.slots.borrow_mut();
            let slot = slots.get_mut(&id)?;
            let shown = slot.shown.clone()?;
            let release = shown.mic.clone().filter(|_| message == WM_LBUTTONUP && !self.menu.get());
            (shown, std::mem::replace(&mut slot.released, release))
        };
        let Some(mic) = shown.mic else {
            return match message {
                // A click, or Enter and Space.
                NIN_SELECT | NIN_KEYSELECT => {
                    self.send(Event::Open);
                    None
                }
                WM_CONTEXTMENU if !self.menu.replace(true) => Some(Menu::Own),
                _ => None,
            };
        };
        if self.menu.get() {
            return None;
        }
        match message {
            // Without the release it may be Enter, which Windows may report twice (research.md of spec 007, 7).
            NIN_SELECT if let Some(seen) = released => {
                self.send(Event::Mic(seen.number, Change::Click(seen.state, seen.stamp)));
                None
            }
            NIN_SELECT | NIN_KEYSELECT | WM_CONTEXTMENU => {
                let last = self.shared.mics.lock().unwrap().iter().find(|last| last.number == mic.number).cloned()?;
                self.menu.set(true);
                Some(Menu::Mic(last))
            }
            _ => None,
        }
    }

    /// Call it after each menu, whatever the user has chosen.
    fn menu_closed(&self) {
        self.menu.set(false);
    }

    /// Before the application ends.
    fn remove_all(&self) {
        self.ended.set(true);
        for id in self.slots.take().into_keys() {
            self.taskbar.remove(id);
        }
    }

    /// An icon that Windows does not take away stays in `slots`, to be tried again.
    fn take_away_others(&self, wanted: &[Shown]) {
        let mut others: Vec<u32> = self.slots.borrow().keys().copied().collect();
        others.retain(|id| wanted.iter().all(|icon| icon.face.id != *id));
        for id in others {
            self.missing(id);
            // Windows also refuses it for an icon that is not there.
            let refused = !self.taskbar.remove(id);
            let mut slots = self.slots.borrow_mut();
            if !(refused && slots.get(&id).is_some_and(|slot| slot.added)) {
                slots.remove(&id);
            }
        }
    }

    /// Also instead of one that is there.
    fn add(&self, icon: Shown) {
        let id = icon.face.id;
        let before = self.slots.borrow().get(&id).is_some_and(|slot| slot.shown.is_some());
        self.set_slot(id, |slot| slot.shown = None);
        // Windows may have added it although it reported a failure; it refuses a second one.
        if self.taskbar.remove(id) {
            self.set_slot(id, |slot| slot.added = false);
        }
        if self.ended.get() {
            return;
        }
        let added = self.taskbar.add(&icon.face);
        if self.ended.get() {
            self.taskbar.remove(id);
            return;
        }
        if added {
            self.set_slot(id, |slot| slot.added = true);
        }
        let complete = added && self.taskbar.set_version(id);
        let problem = windows::core::Error::from_thread();
        if added && !complete {
            let removed = self.taskbar.remove(id);
            self.set_slot(id, |slot| (slot.shown, slot.added) = (None, !removed));
        }
        let told = std::mem::replace(&mut self.slots.borrow_mut().entry(id).or_default().told, !complete);
        let (missing, there) = match &icon.mic {
            Some(mic) => {
                (format!("mic tray {}: no icon yet", mic.number), format!("mic tray {}: icon added", mic.number))
            }
            None => ("no tray icon yet".into(), "tray icon added".into()),
        };
        if complete {
            if told {
                log::info!("{there}");
            }
            return self.taken(icon);
        }
        if !told {
            log::warn!("{missing}: {problem}");
        }
        // Windows may have called this thread meanwhile, and the icon is there since then.
        if before && self.slots.borrow().get(&id).is_none_or(|slot| slot.shown.is_none()) {
            self.report(id, None);
        }
    }

    /// Windows shows this now.
    fn taken(&self, icon: Shown) {
        let (id, state) = (icon.face.id, icon.mic.as_ref().map(|mic| mic.state));
        let mut before = None;
        self.set_slot(id, |slot| before = slot.shown.replace(icon).and_then(|shown| shown.mic));
        if let Some(state) = state.filter(|state| before.is_none_or(|before| before.state != *state)) {
            log::info!("mic tray {}: icon shows {}", id - MIC, state.word().to_lowercase());
        }
        self.report(id, Some(state));
    }

    /// From now on it does nothing.
    fn missing(&self, id: u32) {
        let mut before = None;
        self.set_slot(id, |slot| before = slot.shown.take());
        if before.is_some() {
            self.report(id, None);
        }
    }

    /// `shown`: whether the icon is there, with the state if it is that of a mic tray.
    fn report(&self, id: u32, shown: Option<Option<State>>) {
        if id == OWN {
            self.shared.added.store(shown.is_some(), Ordering::Release);
        } else {
            self.send(Event::Shown((id - MIC) as u16, shown.flatten()));
        }
    }

    fn set_slot(&self, id: u32, set: impl FnOnce(&mut Slot)) {
        set(self.slots.borrow_mut().entry(id).or_default());
    }

    /// Runs while an icon is missing.
    fn set_timer(&self) {
        let on = self.slots.borrow().values().any(|slot| slot.shown.is_none());
        if self.timer.replace(on) != on {
            self.taskbar.set_timer(on);
        }
    }

    fn send(&self, event: Event) {
        // Fails only while the application ends.
        _ = self.events.send(event);
    }
}

/// The taskbar of Windows.
struct Real {
    /// Gets the messages of the icons.
    window: HWND,
    module: HINSTANCE,
}

impl Real {
    fn tell(&self, what: NOTIFY_ICON_MESSAGE, data: &NOTIFYICONDATAW) -> bool {
        // SAFETY: `data` is complete, with its size.
        unsafe { Shell_NotifyIconW(what, data) }.as_bool()
    }

    fn data(&self, id: u32) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: id,
            ..Default::default()
        }
    }

    /// `text`: of a notification.
    fn tell_face(&self, what: NOTIFY_ICON_MESSAGE, face: &Face, text: Option<&str>) -> bool {
        let mut data = self.data(face.id);
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        data.uCallbackMessage = FROM_ICON;
        write(&mut data.szTip, &face.tooltip);
        if let Some(text) = text {
            data.uFlags |= NIF_INFO;
            write(&mut data.szInfo, text);
        }
        // SAFETY: only asks for two numbers.
        let (width, height) = unsafe { (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON)) };
        let drawn = match &face.picture {
            Picture::Own(_) => None,
            Picture::Symbol(state, colour) => Some(mic_art::symbol(*state, *colour, width as u32)),
            Picture::Chosen(picture) => Some(mic_art::mark(State::Unknown, mic_art::GREY, Some(picture), width as u32)),
        };
        match (&face.picture, drawn) {
            (Picture::Own(number), _) => {
                // SAFETY: the icon is part of the executable. A shared one needs no cleaning up.
                let icon = unsafe {
                    LoadImageW(Some(self.module), PCWSTR(*number as _), IMAGE_ICON, width, height, LR_SHARED)
                };
                match icon {
                    Ok(icon) => data.hIcon = HICON(icon.0),
                    Err(e) => log::error!("the picture of the tray icon cannot be loaded: {e}"),
                }
                self.tell(what, &data)
            }
            (_, None) => false,
            (_, Some(picture)) => match make_icon(&picture) {
                Ok(icon) => {
                    data.hIcon = icon;
                    let done = self.tell(what, &data);
                    // SAFETY: it was made above, and Windows has its own copy.
                    unsafe { _ = DestroyIcon(icon) };
                    done
                }
                // Without its picture the icon would not say whether the microphone is open.
                Err(e) => {
                    log::error!("the picture of a mic tray cannot be made: {e}");
                    false
                }
            },
        }
    }
}

impl Taskbar for Real {
    fn add(&self, face: &Face) -> bool {
        self.tell_face(NIM_ADD, face, None)
    }

    fn change(&self, face: &Face) -> bool {
        self.tell_face(NIM_MODIFY, face, None)
    }

    fn remove(&self, id: u32) -> bool {
        self.tell(NIM_DELETE, &self.data(id))
    }

    fn set_version(&self, id: u32) -> bool {
        let mut data = self.data(id);
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        self.tell(NIM_SETVERSION, &data)
    }

    fn set_timer(&self, on: bool) {
        // SAFETY: the timer belongs to the window of this thread.
        unsafe {
            if on {
                SetTimer(Some(self.window), RETRY, RETRY_MS, None);
            } else {
                _ = KillTimer(Some(self.window), RETRY);
            }
        }
    }
}

/// The caller has to destroy it.
fn make_icon(picture: &tiny_skia::Pixmap) -> windows::core::Result<HICON> {
    let (width, height) = (picture.width() as i32, picture.height() as i32);
    // Each row has whole words.
    let mask = vec![0u8; (width as usize).div_ceil(16) * 2 * height as usize];
    // SAFETY: `mask` is as large as its bitmap, and Windows copies both bitmaps.
    unsafe {
        let colour = mic_art::bitmap(picture)?;
        let mask = CreateBitmap(width, height, 1, 1, Some(mask.as_ptr().cast()));
        let icon =
            CreateIconIndirect(&ICONINFO { fIcon: true.into(), hbmMask: mask, hbmColor: colour, ..Default::default() });
        _ = DeleteObject(colour.into());
        _ = DeleteObject(mask.into());
        icon
    }
}

/// Lives on the thread of the icons.
struct Thread {
    /// Windows' message that the taskbar has restarted.
    taskbar_created: u32,
    icons: Icons<Real>,
}

thread_local! {
    static THREAD: std::cell::OnceCell<Thread> = const { std::cell::OnceCell::new() };
}

fn run(shared: Arc<Shared>, events: Sender<Event>, ready: Sender<Result<isize, String>>) {
    // SAFETY: the window, its class and its messages stay on this thread.
    unsafe {
        let window = (|| {
            let module: HINSTANCE = GetModuleHandleW(None)?.into();
            let name = w!("VoicemeeterRouterTray");
            let class =
                WNDCLASSW { lpfnWndProc: Some(handle), hInstance: module, lpszClassName: name, ..Default::default() };
            RegisterClassW(&class);
            // An ordinary window: "message-only" ones are not told that the taskbar has restarted.
            let window =
                CreateWindowExW(WS_EX_TOOLWINDOW, name, name, WS_POPUP, 0, 0, 0, 0, None, None, Some(module), None)?;
            windows::core::Result::Ok((window, module))
        })();
        let (window, module) = match window {
            Ok(window) => window,
            Err(e) => {
                _ = ready.send(Err(e.message()));
                return;
            }
        };
        let taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated"));
        // Otherwise an application with administrator rights does not get it.
        _ = ChangeWindowMessageFilterEx(window, taskbar_created, MSGFLT_ALLOW, None);
        THREAD.with(|thread| {
            let icons = Icons::new(Real { window, module }, shared.clone(), events);
            thread.get_or_init(|| Thread { taskbar_created, icons }).icons.add_all();
        });
        _ = ready.send(Ok(window.0 as isize));
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        shared.added.store(false, Ordering::Release);
    }
}

unsafe extern "system" fn handle(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let known = THREAD.with(|thread| thread.get().is_some_and(|thread| thread.handle(message, wparam, lparam)));
    if known { LRESULT(0) } else { unsafe { DefWindowProcW(window, message, wparam, lparam) } }
}

impl Thread {
    /// Whether the message was meant for the icons.
    fn handle(&self, message: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
        match message {
            FROM_ICON => {
                let (id, event) = (lparam.0 as u32 >> 16, lparam.0 as u32 & 0xffff);
                if let Some(menu) = self.icons.message(id, event) {
                    // Two signed halves: screens left of or above the first one have negative places.
                    self.menu(&menu, wparam.0 as i16 as i32, (wparam.0 >> 16) as i16 as i32);
                    self.icons.menu_closed();
                }
            }
            REFRESH => self.icons.refresh(),
            NEW_NOTICE => self.notify(),
            WM_TIMER if wparam.0 == RETRY => self.icons.retry(),
            WM_CLOSE => {
                self.icons.remove_all();
                // SAFETY: ends the loop of this thread.
                unsafe { PostQuitMessage(0) };
            }
            _ if message == self.taskbar_created => self.icons.add_all(),
            _ => return false,
        }
        true
    }

    /// Read again, because the user may also change it in Windows.
    fn switch_startup(&self) {
        if let Err(e) = Startup::new().and_then(|startup| startup.switch(!startup.is_on())) {
            let problem = format!("\"Start with Windows\" could not be changed: {e}");
            self.icons.shared.notices.lock().unwrap().push(problem);
            self.notify();
        }
    }

    fn notify(&self) {
        let notices = std::mem::take(&mut *self.icons.shared.notices.lock().unwrap());
        for text in notices {
            if !self.icons.taskbar.tell_face(NIM_MODIFY, &self.icons.own_face(), Some(&text)) {
                log::warn!("not shown: {text}");
            }
        }
    }

    fn menu(&self, menu: &Menu, x: i32, y: i32) {
        let startup = Startup::new().is_ok_and(|startup| startup.is_on());
        let entries = match menu {
            Menu::Own => own_entries(startup),
            Menu::Mic(mic) => {
                let menus = self.icons.shared.menus.lock().unwrap().clone();
                let settings = menus.mics.get(&mic.number).cloned().unwrap_or_default();
                entries(mic, &settings, &menus.devices, startup)
            }
        };
        match self.choose(&entries, x, y) {
            Ok(Some(event)) => {
                if event == Event::Startup {
                    self.switch_startup();
                }
                self.icons.send(event);
            }
            Ok(None) => (),
            Err(e) => log::error!("the menu of the tray icon cannot be opened: {e}"),
        }
    }

    fn choose(&self, entries: &[Entry], x: i32, y: i32) -> windows::core::Result<Option<Event>> {
        let window = self.icons.taskbar.window;
        // SAFETY: the menu lives until the end of this block, and its window belongs to this thread.
        unsafe {
            let menu = CreatePopupMenu()?;
            let (mut events, mut symbols) = (Vec::new(), Vec::new());
            let filled = fill(menu, entries, &mut events, &mut symbols);
            // Without these two the menu would stay open after a click elsewhere (Microsoft's documentation).
            _ = SetForegroundWindow(window);
            let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN;
            let chosen = TrackPopupMenu(menu, flags, x, y, None, window, None);
            _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));
            _ = DestroyMenu(menu);
            symbols.into_iter().for_each(|symbol| _ = DeleteObject(symbol.into()));
            filled?;
            // 0 if the user has chosen nothing.
            Ok((chosen.0 as usize).checked_sub(1).and_then(|index| events.get(index).cloned().flatten()))
        }
    }
}

/// The number of an item, also in a menu within this one, is that of its event in `events`, counted from 1. The caller has to
/// delete `symbols` after the menu.
unsafe fn fill(
    menu: HMENU,
    entries: &[Entry],
    events: &mut Vec<Option<Event>>,
    symbols: &mut Vec<HBITMAP>,
) -> windows::core::Result<()> {
    // A single one would underline the next letter.
    let plain = |text: &str| HSTRING::from(text.replace('&', "&&"));
    for entry in entries {
        // SAFETY: the menus live until the caller destroys `menu`, which has the others in it.
        unsafe {
            match entry {
                Entry::Separator => AppendMenuW(menu, MF_SEPARATOR, 0, None)?,
                Entry::Sub { text, entries } => {
                    let sub = CreatePopupMenu()?;
                    AppendMenuW(menu, MF_POPUP, sub.0 as usize, &plain(text))?;
                    fill(sub, entries, events, symbols)?;
                }
                Entry::Colour { text, tick, state, colour, event } => {
                    events.push(Some(event.clone()));
                    let tick = if *tick { MF_CHECKED } else { MF_UNCHECKED };
                    AppendMenuW(menu, MF_STRING | tick, events.len(), &plain(text))?;
                    let side = GetSystemMetrics(SM_CXSMICON) as u32;
                    let symbol = mic_art::bitmap(&mic_art::symbol(*state, *colour, side))?;
                    symbols.push(symbol);
                    let info = MENUITEMINFOW {
                        cbSize: size_of::<MENUITEMINFOW>() as u32,
                        fMask: MIIM_BITMAP,
                        hbmpItem: symbol,
                        ..Default::default()
                    };
                    SetMenuItemInfoW(menu, events.len() as u32, false, &info)?;
                }
                Entry::Item { text, tick, grey, bold, event } => {
                    events.push(event.clone());
                    let tick = if *tick { MF_CHECKED } else { MF_UNCHECKED };
                    let grey = if *grey { MF_GRAYED } else { MF_ENABLED };
                    AppendMenuW(menu, MF_STRING | tick | grey, events.len(), &plain(text))?;
                    if *bold {
                        SetMenuDefaultItem(menu, events.len() as u32, 0)?;
                    }
                }
            }
        }
    }
    Ok(())
}

/// Windows' dialog for a colour, on a thread of its own, so that nothing waits for it but the caller. `None` if the user closes it.
pub fn ask_colour(present: Rgb) -> Option<Rgb> {
    std::thread::spawn(move || {
        // The user's own colours in the dialog, until the application ends.
        static OWN: Mutex<[COLORREF; 16]> = Mutex::new([COLORREF(0xff_ffff); 16]);
        let mut own = *OWN.lock().unwrap();
        let [r, g, b] = present;
        let mut dialog = CHOOSECOLORW {
            lStructSize: size_of::<CHOOSECOLORW>() as u32,
            rgbResult: COLORREF(u32::from_le_bytes([r, g, b, 0])),
            lpCustColors: own.as_mut_ptr(),
            Flags: CC_FULLOPEN | CC_RGBINIT | CC_ENABLEHOOK,
            lpfnHook: Some(place_dialog),
            ..Default::default()
        };
        // SAFETY: `dialog` is complete, and lives until the dialog is closed.
        let chosen = unsafe { ChooseColorW(&mut dialog) }.as_bool();
        *OWN.lock().unwrap() = own;
        let [r, g, b, _] = dialog.rgbResult.0.to_le_bytes();
        chosen.then_some([r, g, b])
    })
    .join()
    .unwrap_or(None)
}

/// It has no window above it, so Windows would open it in a corner, maybe behind others.
unsafe extern "system" fn place_dialog(dialog: HWND, message: u32, _: WPARAM, _: LPARAM) -> usize {
    if message == WM_INITDIALOG {
        let (mut mouse, mut area) = (POINT::default(), RECT::default());
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        // SAFETY: Windows fills what it is given, and the dialog belongs to this thread.
        unsafe {
            _ = GetCursorPos(&mut mouse);
            _ = GetMonitorInfoW(MonitorFromPoint(mouse, MONITOR_DEFAULTTONEAREST), &mut info);
            _ = GetWindowRect(dialog, &mut area);
            let work = info.rcWork;
            let x = (work.left + work.right - (area.right - area.left)) / 2;
            let y = (work.top + work.bottom - (area.bottom - area.top)) / 2;
            _ = SetWindowPos(dialog, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER);
            _ = SetForegroundWindow(dialog);
        }
    }
    0
}

const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY;

/// As Windows wants texts: with a zero at the end, cut if it is too long.
fn write(field: &mut [u16], text: &str) {
    let end = field.len() - 1;
    field.fill(0);
    for (to, from) in field[..end].iter_mut().zip(text.encode_utf16()) {
        *to = from;
    }
}

#[cfg(test)]
pub mod fake {
    use super::*;
    use std::cell::RefCell;

    /// Notes what the application wants. Its windows stay as they are.
    pub struct Fake {
        pub added: Cell<bool>,
        pub calls: RefCell<Vec<String>>,
        /// Each list of mic trays it was told.
        pub mics: RefCell<Vec<Vec<MicIcon>>>,
        pub menus: RefCell<Menus>,
    }

    impl Fake {
        pub fn new() -> Self {
            let added = Cell::new(true);
            Self { added, calls: RefCell::default(), mics: RefCell::default(), menus: RefCell::default() }
        }

        /// What was wanted since the last time.
        pub fn take(&self) -> Vec<String> {
            self.calls.take()
        }

        fn note(&self, call: impl Into<String>) {
            self.calls.borrow_mut().push(call.into());
        }
    }

    impl Tray for Fake {
        fn is_added(&self) -> bool {
            self.added.get()
        }
        fn set_look(&self, look: Look) {
            self.note(format!("{look:?}"));
        }
        fn set_mics(&self, mics: Vec<MicIcon>) {
            self.mics.borrow_mut().push(mics);
        }
        fn set_menus(&self, menus: Menus) {
            self.menus.replace(menus);
        }
        fn notify(&self, text: &str) {
            self.note(text);
        }
        fn hide(&self, _: &Window, _: &mut App) {
            self.note("hide");
        }
        fn show(&self, _: &Window, _: &mut App) {
            self.note("show");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::take_log;
    use crate::mics::{Mic, Trays};
    use crate::mixer::Mixer;
    use crate::remote::ConnectError;
    use State::*;
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::rc::Rc;
    use windows::Win32::Foundation::RECT;

    #[test]
    fn the_icon_names_the_reason() {
        let tooltips = [
            (Connection::Connected, 1, "Voicemeeter Router"),
            (Connection::Disconnected, 2, "Voicemeeter Router - Voicemeeter is not running"),
            (Connection::NotInstalled, 2, "Voicemeeter Router - not connected to Voicemeeter"),
            (Connection::CannotConnect(-1), 2, "Voicemeeter Router - not connected to Voicemeeter"),
            (Connection::Unsupported(1), 2, "Voicemeeter Router - not connected to Voicemeeter"),
        ];
        for (connection, icon, tooltip) in tooltips {
            let look = Look::of(connection);
            assert_eq!((look.icon(), look.tooltip().as_str()), (icon, tooltip));
        }
    }

    #[test]
    fn texts_fit_their_fields() {
        let mut field = [7; 4];
        write(&mut field, "ab");
        assert_eq!(field, [97, 98, 0, 0]);
        write(&mut field, "abcdef");
        assert_eq!(field, [97, 98, 99, 0]);
        // Longer ones would be cut: 256 in a notification, 128 in a tooltip, each with the zero.
        assert!(STILL_RUNNING.len() < 256);
    }

    /// The taskbar, as far as the icons need it. As the real one, it refuses a second icon with the same number.
    #[derive(Default)]
    struct FakeTaskbar {
        /// What can be seen, and whether the version was set.
        icons: RefCell<BTreeMap<u32, (Face, bool)>>,
        /// What it does not do, for which icon.
        refused: RefCell<Vec<(&'static str, u32)>>,
        calls: RefCell<Vec<String>>,
        timer: Cell<bool>,
        /// Comes in while Windows is being called, after each call was carried out.
        meanwhile: RefCell<Option<Rc<dyn Fn()>>>,
    }

    impl FakeTaskbar {
        /// Whether it does this.
        fn note(&self, call: &'static str, id: u32, possible: bool) -> bool {
            self.calls.borrow_mut().push(format!("{call} {id}"));
            possible && !self.refused.borrow().contains(&(call, id))
        }

        fn come_in(&self) {
            // What comes in calls Windows too, but nothing comes in then.
            let Some(meanwhile) = self.meanwhile.take() else { return };
            meanwhile();
            self.meanwhile.replace(Some(meanwhile));
        }
    }

    impl Taskbar for Rc<FakeTaskbar> {
        fn add(&self, face: &Face) -> bool {
            let done = self.note("add", face.id, !self.icons.borrow().contains_key(&face.id));
            if done {
                self.icons.borrow_mut().insert(face.id, (face.clone(), false));
            }
            self.come_in();
            done
        }
        fn change(&self, face: &Face) -> bool {
            let done = self.note("change", face.id, self.icons.borrow().contains_key(&face.id));
            if done {
                self.icons.borrow_mut().get_mut(&face.id).unwrap().0 = face.clone();
            }
            self.come_in();
            done
        }
        fn remove(&self, id: u32) -> bool {
            let done = self.note("remove", id, self.icons.borrow().contains_key(&id));
            if done {
                self.icons.borrow_mut().remove(&id);
            }
            self.come_in();
            done
        }
        fn set_version(&self, id: u32) -> bool {
            let done = self.note("version", id, self.icons.borrow().contains_key(&id));
            if done {
                self.icons.borrow_mut().get_mut(&id).unwrap().1 = true;
            }
            self.come_in();
            done
        }
        fn set_timer(&self, on: bool) {
            self.timer.set(on);
        }
    }

    const GREEN: Rgb = [0x36, 0xec, 0x97];
    const MOVE: u32 = WM_MOUSEMOVE;
    const UP: u32 = WM_LBUTTONUP;
    const SELECT: u32 = NIN_SELECT;
    const KEY: u32 = NIN_KEYSELECT;
    const CONTEXT: u32 = WM_CONTEXTMENU;

    /// Different ones.
    fn stamps() -> [Stamp; 4] {
        let mics = (1..=4).map(|number| (number, Mic::default())).collect();
        let mut trays = Trays::default();
        trays.step(&mics, &Mixer::new(Err(ConnectError::NotInstalled)));
        [1, 2, 3, 4].map(|number| trays.stamp(number).unwrap())
    }

    /// "Mic 1" is the name of number 1. Its stamp is the first one.
    fn mic(number: u16, state: State) -> MicIcon {
        let stamp = stamps()[number as usize - 1];
        MicIcon { number, names: format!("Mic {number}"), state, stamp, colour: GREEN, picture: None }
    }

    fn click(mic: &MicIcon) -> Event {
        Event::Mic(mic.number, Change::Click(mic.state, mic.stamp))
    }

    struct Rig {
        taskbar: Rc<FakeTaskbar>,
        shared: Arc<Shared>,
        icons: Icons<Rc<FakeTaskbar>>,
        events: Receiver<Event>,
    }

    impl Rig {
        /// The application's own icon and these are there.
        fn new(mics: &[MicIcon]) -> Self {
            let (taskbar, shared, (sender, events)) =
                (Rc::<FakeTaskbar>::default(), Arc::<Shared>::default(), channel());
            let rig = Self { icons: Icons::new(taskbar.clone(), shared.clone(), sender), taskbar, shared, events };
            rig.icons.add_all();
            rig.show(mics);
            rig.take();
            rig.taskbar.calls.take();
            rig
        }

        fn show(&self, mics: &[MicIcon]) {
            *self.shared.mics.lock().unwrap() = mics.to_vec();
            self.icons.refresh();
        }

        fn refuse(&self, refused: &[(&'static str, u32)]) {
            *self.taskbar.refused.borrow_mut() = refused.to_vec();
        }

        fn second(&self) {
            if self.taskbar.timer.get() {
                self.icons.retry();
            }
        }

        fn restart_taskbar(&self) {
            self.taskbar.icons.take();
            self.icons.add_all();
        }

        /// Returns the last menu that was opened. It is closed again.
        fn send(&self, id: u32, messages: &[u32]) -> Option<Menu> {
            let open = |message: &u32| {
                let menu = self.icons.message(id, *message);
                if menu.is_some() {
                    self.icons.menu_closed();
                }
                menu
            };
            messages.iter().filter_map(open).last()
        }

        fn take(&self) -> Vec<Event> {
            self.events.try_iter().collect()
        }

        /// What was last said about the icon of this mic tray.
        fn take_shown(&self, number: u16) -> Option<Option<State>> {
            let shown = |event| match event {
                Event::Shown(other, state) if other == number => Some(state),
                _ => None,
            };
            self.take().into_iter().filter_map(shown).next_back()
        }

        /// What the taskbar was asked to do with this icon. Saying the same twice in a row makes no difference.
        fn take_calls(&self, id: u32) -> Vec<String> {
            let mut calls = self.taskbar.calls.take();
            calls.retain(|call| call.ends_with(&format!(" {id}")));
            calls.dedup();
            calls
        }

        /// What the user sees of this mic tray.
        fn seen(&self, number: u16) -> Option<(State, String)> {
            let (face, version) = self.taskbar.icons.borrow().get(&(MIC + number as u32))?.clone();
            let Picture::Symbol(state, _) = face.picture else { panic!("{face:?}") };
            assert!(version, "its messages cannot be told apart");
            Some((state, face.tooltip))
        }

        /// The application's own icon works.
        fn own_works(&self) -> bool {
            let seen = self.taskbar.icons.borrow().get(&OWN).is_some_and(|(_, version)| *version);
            assert_eq!(self.shared.added.load(Ordering::Acquire), seen);
            seen
        }
    }

    fn live(number: u16) -> Option<(State, String)> {
        Some((Live, format!("Mic {number} - Live")))
    }

    fn muted(number: u16) -> Option<(State, String)> {
        Some((Muted, format!("Mic {number} - Muted")))
    }

    #[test]
    fn the_menu_of_a_mic_tray_says_what_it_does() {
        let item = |text: &str, tick, grey, bold, event| {
            let text = text.to_owned();
            Entry::Item { text, tick, grey, bold, event }
        };
        for (state, heading, mute, other) in [
            (Live, "Mic 1 - Live", "Mute", Some(true)),
            (Muted, "Mic 1 - Muted", "Unmute", Some(false)),
            (Unknown, "Mic 1 - Unknown", "Mute", None),
        ] {
            for startup in [false, true] {
                let mic = mic(1, state);
                let mut entries = entries(&mic, &Mic::default(), &[], startup);
                // What a grey entry would do does not matter.
                if let (None, Some(Entry::Item { event, grey: true, .. })) = (other, entries.get_mut(1)) {
                    *event = None;
                }
                let change = other.map(|mute| Event::Mic(1, Change::Mute(mute, mic.stamp)));
                // Other stories add theirs between these two parts.
                let first = [
                    item(heading, false, true, false, None),
                    item(mute, false, other.is_none(), true, change),
                    Entry::Separator,
                ];
                let last = [
                    Entry::Separator,
                    item("Mic Tray page", false, false, false, Some(Event::MicPage)),
                    item("Start with Windows", startup, false, false, Some(Event::Startup)),
                    item("Exit", false, false, false, Some(Event::Mic(1, Change::Off))),
                ];
                assert!(entries.starts_with(&first), "{entries:#?}");
                assert!(entries.ends_with(&last), "{entries:#?}");
            }
        }
    }

    #[test]
    fn the_menu_has_the_settings_of_the_overlay() {
        let change = |text: &str, tick, grey, change| {
            let (text, event) = (text.to_owned(), Some(Event::Mic(1, change)));
            Entry::Item { text, tick, grey, bold: false, event }
        };
        for (overlay, size) in [(true, 100), (false, 82), (true, 300)] {
            let sizes = [
                (60, "60%"),
                (75, "75%"),
                (100, "100% (default)"),
                (125, "125%"),
                (150, "150%"),
                (175, "175%"),
                (200, "200%"),
                (250, "250%"),
                (300, "300%"),
            ];
            let expected = [
                change("Show overlay", overlay, false, Change::Overlay(!overlay)),
                Entry::Sub {
                    text: format!("Overlay size ({size}%)"),
                    entries: sizes.map(|(n, text)| change(text, n == size, false, Change::Size(n))).into(),
                },
                change("Bring overlay here", false, false, Change::Bring),
                change("Reset overlay position", false, !overlay, Change::ResetPlace),
                Entry::Separator,
            ];
            let entries = entries(&mic(1, Live), &Mic { overlay, size, ..Default::default() }, &[], false);
            assert_eq!(entries[3..8], expected);
        }
    }

    #[test]
    fn the_menu_has_the_settings_of_the_sounds() {
        let change = |text: &str, tick, change| {
            let (text, event) = (text.to_owned(), Some(Event::Mic(1, change)));
            Entry::Item { text, tick, grey: false, bold: false, event }
        };
        let device = |id: &str, name: &str| Device { id: id.into(), name: name.into() };
        let (speakers, headphones) = (device("a", "Speakers"), device("b", "Headphones"));
        // Its name was another one when it was chosen.
        let renamed = device("a", "Old name");
        for (sounds, output, chosen, missing) in [
            (true, None, 0, None),
            (false, Some(&renamed), 1, None),
            (true, Some(&headphones), 2, None),
            (true, Some(&device("c", "Gone")), 3, Some("Gone (not connected)")),
        ] {
            let mut outputs = vec![
                change("Windows volume mixer", chosen == 0, Change::Output(None)),
                Entry::Separator,
                change("Speakers", chosen == 1, Change::Output(Some(speakers.clone()))),
                change("Headphones", chosen == 2, Change::Output(Some(headphones.clone()))),
            ];
            outputs.extend(missing.map(|text| change(text, chosen == 3, Change::Output(output.cloned()))));
            let expected = [
                change("Play sounds", sounds, Change::Sounds(!sounds)),
                Entry::Sub { text: "Output of the sounds".into(), entries: outputs },
                Entry::Sub {
                    text: "Test sounds".into(),
                    entries: vec![
                        change("Mute sound", false, Change::Test(true)),
                        change("Unmute sound", false, Change::Test(false)),
                    ],
                },
                Entry::Separator,
            ];
            let settings = Mic { sounds, output: output.cloned(), ..Default::default() };
            let entries = entries(&mic(1, Live), &settings, &[speakers.clone(), headphones.clone()], false);
            assert_eq!(entries[entries.len() - 7..entries.len() - 3], expected);
        }
    }

    #[test]
    fn the_menu_has_the_looks() {
        use crate::mics::Look::{self, *};
        let names = ["Green", "Yellow", "White", "Cyan", "Lavender", "Red"];
        for (live, muted) in
            [(Green, Yellow), (Red, White), (Own([1, 2, 3]), Green), (Yellow, Look::Picture("picture-1.png".into()))]
        {
            let settings = Mic { live: live.clone(), muted: muted.clone(), ..Default::default() };
            let all = entries(&mic(1, Live), &settings, &[], false);
            assert_eq!(all[10], Entry::Separator);
            for (i, (text, is_muted, present, first)) in
                [("Live icon", false, live, "Green"), ("Muted icon", true, muted, "Yellow")].into_iter().enumerate()
            {
                let Entry::Sub { text: shown, entries } = &all[8 + i] else { panic!("{all:?}") };
                assert_eq!((shown.as_str(), entries.len()), (text, 9));
                for ((entry, name), (look, _)) in entries.iter().zip(names).zip(Look::COLOURS) {
                    let expected = Entry::Colour {
                        text: if name == first { format!("{name} (default)") } else { name.into() },
                        tick: look == present,
                        state: if is_muted { Muted } else { Live },
                        colour: mic_art::colour(&look).unwrap(),
                        event: Event::Mic(1, Change::Look(is_muted, look)),
                    };
                    assert_eq!(*entry, expected);
                }
                let last = |text: &str, tick, change| {
                    let (text, event) = (text.to_owned(), Some(Event::Mic(1, change)));
                    Entry::Item { text, tick, grey: false, bold: false, event }
                };
                let expected = [
                    Entry::Separator,
                    last("Own colour…", matches!(present, Own(_)), Change::AskColour(is_muted)),
                    last("Picture…", matches!(present, Look::Picture(_)), Change::AskPicture(is_muted)),
                ];
                assert_eq!(entries[6..], expected);
            }
        }
    }

    #[test]
    fn each_entry_sends_its_own_event() {
        // Without opening it.
        unsafe {
            let (menu, mut events) = (CreatePopupMenu().unwrap(), Vec::new());
            let entries = entries(&mic(1, Live), &Mic::default(), &[], false);
            fill(menu, &entries, &mut events, &mut Vec::new()).unwrap();
            let mut wanted = Vec::new();
            for (place, entry) in entries.iter().enumerate() {
                match entry {
                    Entry::Separator => (),
                    Entry::Item { event, .. } => wanted.push((menu, place, event.clone())),
                    Entry::Colour { .. } => panic!("{entry:?}"),
                    Entry::Sub { entries, .. } => {
                        let sub = GetSubMenu(menu, place as i32);
                        wanted.extend(entries.iter().enumerate().filter_map(|(place, entry)| match entry {
                            Entry::Item { event, .. } => Some((sub, place, event.clone())),
                            Entry::Colour { event, .. } => Some((sub, place, Some(event.clone()))),
                            Entry::Separator => None,
                            other => panic!("{other:?}"),
                        }));
                    }
                }
            }
            assert_eq!(wanted.len(), 37);
            for (menu, place, event) in wanted {
                assert_eq!(events[GetMenuItemID(menu, place as i32) as usize - 1], event);
            }
            DestroyMenu(menu).unwrap();
        }
    }

    #[test]
    fn the_menu_keeps_what_it_was_opened_with() {
        let rig = Rig::new(&[mic(1, Live)]);
        rig.show(&[mic(1, Muted)]);
        let menu = rig.icons.message(MIC + 1, CONTEXT);
        assert_eq!(menu, Some(Menu::Mic(mic(1, Muted))), "the last list counts");
        // Icons go on while it is open.
        rig.show(&[mic(1, Live)]);
        assert_eq!(rig.seen(1), live(1));
    }

    #[test]
    fn a_message_goes_to_the_icon_with_its_number() {
        let mics = [mic(1, Live), mic(2, Muted), mic(3, Unknown)];
        let rig = Rig::new(&mics);
        for mic in &mics {
            assert_eq!(rig.send(MIC + mic.number as u32, &[UP, SELECT]), None);
            assert_eq!(rig.take(), [click(mic)]);
            assert_eq!(rig.send(MIC + mic.number as u32, &[CONTEXT]), Some(Menu::Mic(mic.clone())));
        }
        for id in [0, 2, MIC, MIC + 4, MIC + 999, 0xffff] {
            assert_eq!(rig.send(id, &[UP, SELECT, KEY, CONTEXT]), None, "{id}");
        }
        assert_eq!(rig.take(), []);
    }

    #[test]
    fn only_a_selection_right_after_the_release_is_a_click() {
        let rig = Rig::new(&[mic(1, Live), mic(2, Live)]);
        let sequences: [(&[u32], usize, bool); 14] = [
            (&[UP, SELECT], 1, false),
            (&[MOVE, WM_LBUTTONDOWN, UP, SELECT, MOVE], 1, false),
            (&[UP, SELECT, UP, SELECT], 2, false),
            (&[WM_LBUTTONDOWN, UP, SELECT, WM_LBUTTONDBLCLK, UP, SELECT], 2, false),
            // Released without a selection, as after dragging it to another place.
            (&[WM_LBUTTONDOWN, MOVE, UP], 0, false),
            (&[UP, UP], 0, false),
            (&[MOVE, WM_RBUTTONDOWN, WM_RBUTTONUP], 0, false),
            // Enter after pointing with the mouse.
            (&[SELECT], 0, true),
            (&[MOVE, SELECT], 0, true),
            (&[UP, MOVE, SELECT], 0, true),
            (&[UP, SELECT, SELECT], 1, true),
            // The keyboard, also right after a click.
            (&[KEY], 0, true),
            (&[UP, KEY], 0, true),
            (&[CONTEXT], 0, true),
        ];
        for (messages, clicks, opens) in sequences {
            // Nothing is left of the sequence before.
            rig.send(MIC + 1, &[MOVE]);
            let menu = rig.send(MIC + 1, messages);
            assert_eq!(menu, opens.then(|| Menu::Mic(mic(1, Live))), "{messages:x?}");
            assert_eq!(rig.take(), vec![click(&mic(1, Live)); clicks], "{messages:x?}");
        }
        // What another icon sends in between does not count.
        rig.send(MIC + 1, &[UP]);
        rig.send(MIC + 2, &[MOVE]);
        assert_eq!((rig.send(MIC + 1, &[SELECT]), rig.take()), (None, vec![click(&mic(1, Live))]));
        rig.send(MIC + 2, &[UP]);
        assert_eq!((rig.send(MIC + 1, &[SELECT]), rig.take()), (Some(Menu::Mic(mic(1, Live))), vec![]));
    }

    #[test]
    fn nothing_else_happens_while_a_menu_is_open() {
        let rig = Rig::new(&[mic(1, Live), mic(2, Live)]);
        for open in [KEY, SELECT, CONTEXT] {
            assert!(rig.icons.message(MIC + 1, open).is_some());
            // Such as Enter, which some programs get twice.
            for message in [open, KEY, SELECT, CONTEXT, UP, SELECT] {
                assert_eq!(rig.icons.message(MIC + 1, message), None, "{open:x}, {message:x}");
            }
            for id in [MIC + 2, OWN] {
                assert_eq!(rig.icons.message(id, CONTEXT), None, "a second menu");
            }
            assert_eq!(rig.take(), []);
            rig.icons.menu_closed();
            rig.send(MIC + 1, &[MOVE]);
        }
        assert!(rig.send(MIC + 1, &[KEY]).is_some() && rig.send(MIC + 2, &[KEY]).is_some());
    }

    #[test]
    fn a_long_tooltip_keeps_the_state_and_whole_characters() {
        let long = |text: &str, count| text.repeat(count);
        let names = [long("a", 200), long("🎤", 90), format!("a{}", long("🎤", 90)), long("Ünï (B2), ", 30)];
        for (state, word) in [(Live, "Live"), (Muted, "Muted"), (Unknown, "Unknown")] {
            let shown = |names: &str| {
                let rig = Rig::new(&[MicIcon { names: names.into(), ..mic(1, state) }]);
                rig.seen(1).unwrap().1
            };
            for names in &names {
                let text = shown(names);
                let length = text.encode_utf16().count();
                assert!((120..=127).contains(&length), "{length}: {text}");
                let start = text.strip_suffix(&format!("… - {word}")).unwrap_or_else(|| panic!("{text}"));
                assert!(names.starts_with(start), "{text}");
            }
            // The longest one that fits, and one more.
            let fits = long("a", 127 - " - ".len() - word.len());
            assert_eq!(shown(&fits), format!("{fits} - {word}"));
            assert_eq!(shown(&(fits.clone() + "a")), format!("{}… - {word}", &fits[1..]));
        }
    }

    #[test]
    fn an_icon_shows_the_state_and_a_click_carries_it() {
        let rig = Rig::new(&[]);
        for (state, tooltip) in [(Live, "Mic 1 - Live"), (Muted, "Mic 1 - Muted"), (Unknown, "Mic 1 - Unknown")] {
            let mic = mic(1, state);
            rig.show(std::slice::from_ref(&mic));
            let (face, version) = rig.taskbar.icons.borrow()[&(MIC + 1)].clone();
            let expected = Face { id: MIC + 1, tooltip: tooltip.into(), picture: Picture::Symbol(state, GREEN) };
            assert_eq!((face, version), (expected, true));
            // In this order: a later click is about the new picture.
            rig.send(MIC + 1, &[UP, SELECT]);
            assert_eq!(rig.take(), [Event::Shown(1, Some(state)), click(&mic)]);
        }
        // Not yet on the icon when the user clicks.
        *rig.shared.mics.lock().unwrap() = vec![mic(1, Live)];
        rig.send(MIC + 1, &[UP, SELECT]);
        assert_eq!(rig.take(), [click(&mic(1, Unknown))]);
    }

    #[test]
    fn a_click_carries_a_new_stamp_also_with_the_same_picture() {
        let rig = Rig::new(&[mic(1, Live)]);
        // Such as after a change of the links behind the … of a long name.
        let new = MicIcon { stamp: stamps()[3], ..mic(1, Live) };
        rig.show(std::slice::from_ref(&new));
        rig.send(MIC + 1, &[UP, SELECT]);
        assert_eq!(rig.take().last(), Some(&click(&new)));
        assert_eq!(rig.send(MIC + 1, &[KEY]), Some(Menu::Mic(new)));
    }

    #[test]
    fn only_icons_that_change_are_touched() {
        let rig = Rig::new(&[mic(1, Live), mic(2, Live)]);
        rig.show(&[mic(1, Live), mic(2, Live)]);
        assert_eq!(rig.taskbar.calls.take(), [""; 0]);
        rig.show(&[mic(1, Live), mic(2, Muted)]);
        assert_eq!(rig.taskbar.calls.take(), ["change 102"]);
        assert_eq!((rig.seen(1), rig.seen(2)), (live(1), muted(2)));
        rig.show(&[mic(1, Live), mic(2, Muted), mic(3, Live)]);
        assert_eq!((rig.take_calls(OWN), rig.seen(3)), (vec![], live(3)));
        rig.show(&[mic(1, Live), mic(3, Live)]);
        assert_eq!((rig.seen(1), rig.seen(2), rig.seen(3)), (live(1), None, live(3)));
        assert!(rig.own_works() && !rig.taskbar.timer.get());
    }

    #[test]
    fn a_refused_change_takes_the_icon_away_and_adds_it_at_once() {
        let rig = Rig::new(&[mic(1, Muted), mic(2, Muted)]);
        rig.refuse(&[("change", MIC + 1)]);
        rig.show(&[mic(1, Live), mic(2, Live)]);
        assert_eq!(rig.take_calls(MIC + 1), ["change 101", "remove 101", "add 101", "version 101"]);
        assert_eq!((rig.seen(1), rig.seen(2)), (live(1), live(2)));
        assert!(!rig.taskbar.timer.get());
        rig.send(MIC + 1, &[UP, SELECT]);
        let events = rig.take();
        assert!(events.ends_with(&[click(&mic(1, Live))]), "{events:?}");
        assert!(events.contains(&Event::Shown(1, Some(Live))), "{events:?}");
    }

    #[test]
    fn an_icon_that_windows_refuses_is_tried_until_it_is_there() {
        let rig = Rig::new(&[mic(1, Muted), mic(2, Live)]);
        rig.refuse(&[("change", MIC + 1), ("add", MIC + 1)]);
        rig.show(&[mic(1, Live), mic(2, Live)]);
        assert_eq!((rig.seen(1), rig.take_shown(1)), (None, Some(None)));
        for _ in 0..5 {
            rig.taskbar.calls.take();
            rig.second();
            let calls = rig.taskbar.calls.take();
            assert!(calls.contains(&"add 101".into()), "{calls:?}");
            assert!(calls.iter().all(|call| call.ends_with(" 101")), "others are touched: {calls:?}");
            assert_eq!(rig.seen(1), None);
        }
        // What it is by then.
        rig.show(&[mic(1, Unknown), mic(2, Live)]);
        assert_ne!(rig.take_shown(1), Some(Some(Unknown)));
        rig.refuse(&[]);
        rig.second();
        assert_eq!(rig.seen(1), Some((Unknown, "Mic 1 - Unknown".into())));
        assert_eq!(rig.take_shown(1), Some(Some(Unknown)));
        assert!(!rig.taskbar.timer.get());
        // A new one that is refused from the start.
        rig.refuse(&[("add", MIC + 3)]);
        let mics = [mic(1, Unknown), mic(2, Live), mic(3, Live)];
        rig.show(&mics);
        rig.second();
        assert_eq!(rig.seen(3), None);
        rig.refuse(&[]);
        rig.second();
        assert_eq!((rig.seen(3), rig.take_shown(3)), (live(3), Some(Some(Live))));
    }

    #[test]
    fn the_log_says_once_that_an_icon_is_missing() {
        let rig = Rig::new(&[]);
        rig.refuse(&[("add", MIC + 1)]);
        take_log();
        for _ in 0..2 {
            rig.show(&[mic(1, Live)]);
            (0..5).for_each(|_| rig.second());
            let log = take_log();
            let missing = log.iter().filter(|line| line.starts_with("mic tray 1: no icon yet: ")).count();
            assert_eq!(missing, 1, "{log:?}");
            rig.refuse(&[]);
            rig.second();
            assert_eq!(take_log().iter().filter(|line| *line == "mic tray 1: icon added").count(), 1);
            // Once more for the next time.
            rig.show(&[]);
            rig.refuse(&[("add", MIC + 1)]);
        }
    }

    #[test]
    fn an_icon_that_is_not_there_does_nothing() {
        // Also if the old picture stays, because the taskbar does not take it away.
        for stays in [false, true] {
            let rig = Rig::new(&[mic(1, Muted)]);
            let mut refused = vec![("change", MIC + 1), ("add", MIC + 1)];
            if stays {
                refused.push(("remove", MIC + 1));
            }
            rig.refuse(&refused);
            rig.show(&[mic(1, Live)]);
            assert_eq!(rig.seen(1), if stays { muted(1) } else { None });
            for _ in 0..2 {
                assert_eq!(rig.take_shown(1).flatten(), None);
                assert_eq!(rig.send(MIC + 1, &[UP, SELECT, KEY, CONTEXT, SELECT]), None);
                assert_eq!(rig.take(), [], "stays {stays}");
                rig.second();
            }
            rig.refuse(&[]);
            rig.second();
            assert_eq!(rig.seen(1), live(1));
            rig.take();
            rig.send(MIC + 1, &[UP, SELECT]);
            assert_eq!(rig.take(), [click(&mic(1, Live))]);
        }
    }

    #[test]
    fn an_icon_without_its_version_is_not_there() {
        let rig = Rig::new(&[mic(1, Live)]);
        rig.refuse(&[("version", MIC + 2)]);
        rig.show(&[mic(1, Live), mic(2, Live)]);
        for _ in 0..2 {
            assert!(!rig.taskbar.icons.borrow().contains_key(&(MIC + 2)), "it is taken away at once");
            assert_eq!(rig.take_shown(2).flatten(), None);
            assert_eq!((rig.send(MIC + 2, &[UP, SELECT, KEY]), rig.take()), (None, vec![]));
            rig.second();
        }
        rig.refuse(&[]);
        rig.second();
        assert_eq!((rig.seen(1), rig.seen(2), rig.take_shown(2)), (live(1), live(2), Some(Some(Live))));
        assert!(!rig.taskbar.timer.get());
    }

    #[test]
    fn each_icon_comes_back_after_the_taskbar_has_restarted() {
        let mics = [mic(1, Live), mic(2, Muted), mic(3, Live)];
        let rig = Rig::new(&mics);
        rig.restart_taskbar();
        assert_eq!((rig.seen(1), rig.seen(2), rig.seen(3)), (live(1), muted(2), live(3)));
        assert!(rig.own_works() && !rig.taskbar.timer.get());
        // One of them is refused.
        rig.refuse(&[("add", MIC + 2)]);
        rig.restart_taskbar();
        assert_eq!((rig.seen(1), rig.seen(2), rig.seen(3)), (live(1), None, live(3)));
        assert_eq!(rig.take_shown(2), Some(None));
        assert_eq!((rig.send(MIC + 2, &[UP, SELECT]), rig.take()), (None, vec![]));
        rig.refuse(&[]);
        rig.taskbar.calls.take();
        rig.second();
        assert_eq!((rig.seen(1), rig.seen(2), rig.seen(3)), (live(1), muted(2), live(3)));
        assert!(rig.taskbar.calls.take().iter().all(|call| call.ends_with(" 102")));
        // More than one: the same second brings all of them back.
        rig.refuse(&[("add", MIC + 1), ("add", MIC + 3)]);
        rig.restart_taskbar();
        assert_eq!((rig.seen(1), rig.seen(2), rig.seen(3)), (None, muted(2), None));
        rig.refuse(&[]);
        rig.second();
        assert_eq!((rig.seen(1), rig.seen(2), rig.seen(3)), (live(1), muted(2), live(3)));
        assert!(rig.own_works() && !rig.taskbar.timer.get());
    }

    #[test]
    fn the_own_icon_counts_alone() {
        let mics = [mic(1, Live), mic(2, Live)];
        for call in ["add", "version"] {
            let rig = Rig::new(&mics);
            assert!(rig.own_works());
            rig.refuse(&[(call, OWN)]);
            rig.restart_taskbar();
            rig.second();
            assert!(!rig.own_works(), "{call}");
            assert_eq!((rig.seen(1), rig.seen(2)), (live(1), live(2)), "{call}");
            // The other way round.
            rig.refuse(&[(call, MIC + 1), (call, MIC + 2)]);
            rig.second();
            assert!(rig.own_works(), "{call}");
            rig.restart_taskbar();
            rig.second();
            assert!(rig.own_works(), "{call}");
            assert_eq!((rig.seen(1), rig.seen(2)), (None, None), "{call}");
        }
    }

    #[test]
    fn the_own_icon_works_as_before() {
        let rig = Rig::new(&[]);
        let check = |tooltip: &str, icon: usize| {
            let (face, _) = rig.taskbar.icons.borrow()[&OWN].clone();
            assert_eq!(face, Face { id: OWN, tooltip: tooltip.into(), picture: Picture::Own(icon) });
            assert!(rig.own_works());
            // A click of the mouse, and Enter.
            for message in [SELECT, KEY] {
                assert_eq!((rig.send(OWN, &[message]), rig.take()), (None, vec![Event::Open]));
            }
            assert_eq!(rig.send(OWN, &[UP]), None);
            assert_eq!((rig.send(OWN, &[CONTEXT]), rig.take()), (Some(Menu::Own), vec![]));
        };
        check("Voicemeeter Router", 1);
        // While mic trays come and go.
        for mics in [&[mic(1, Live), mic(2, Live)][..], &[mic(2, Muted)], &[]] {
            rig.show(mics);
            rig.take();
            check("Voicemeeter Router", 1);
        }
        *rig.shared.look.lock().unwrap() = Some(Look::NotRunning);
        rig.icons.refresh();
        check("Voicemeeter Router - Voicemeeter is not running", 2);
    }

    #[test]
    fn a_mic_tray_that_is_gone_leaves_no_icon() {
        let rig = Rig::new(&[mic(1, Live), mic(2, Live)]);
        // Before Windows has taken its icon.
        rig.refuse(&[("add", MIC + 3)]);
        rig.show(&[mic(1, Live), mic(2, Live), mic(3, Live)]);
        rig.show(&[mic(1, Live), mic(2, Live)]);
        rig.refuse(&[]);
        rig.second();
        assert_eq!(rig.seen(3), None);
        // The taskbar does not answer.
        rig.refuse(&[("remove", MIC + 1)]);
        rig.show(&[mic(2, Live)]);
        rig.take();
        assert_eq!((rig.send(MIC + 1, &[UP, SELECT, KEY]), rig.take()), (None, vec![]));
        rig.refuse(&[]);
        rig.second();
        assert_eq!((rig.seen(1), rig.seen(2)), (None, live(2)), "until it answers again");
    }

    #[test]
    fn no_icon_stays_when_the_application_ends() {
        let rig = Rig::new(&[mic(1, Live), mic(2, Muted)]);
        rig.icons.remove_all();
        assert_eq!(rig.taskbar.icons.take(), BTreeMap::new());
    }

    #[test]
    fn no_icon_comes_back_after_the_end() {
        // A message that was still on its way.
        let late: [fn(&Icons<Rc<FakeTaskbar>>); 3] = [Icons::refresh, Icons::retry, Icons::add_all];
        for late in late {
            let rig = Rig::new(&[mic(1, Live)]);
            rig.icons.remove_all();
            late(&rig.icons);
            assert_eq!(rig.taskbar.icons.take(), BTreeMap::new());
        }
        // The end comes while Windows is asked for something else.
        for calls_before in 0..5 {
            let Rig { taskbar, shared, icons, events: _events } = Rig::new(&[mic(1, Live)]);
            let icons = Rc::new(icons);
            let (end, left) = (icons.clone(), Cell::new(Some(calls_before)));
            taskbar.meanwhile.replace(Some(Rc::new(move || {
                if left.replace(left.get().and_then(|left: u32| left.checked_sub(1))) == Some(0) {
                    end.remove_all();
                }
            })));
            *shared.mics.lock().unwrap() = vec![mic(1, Muted), mic(2, Live)];
            icons.refresh();
            icons.refresh();
            icons.add_all();
            assert_eq!(taskbar.icons.take(), BTreeMap::new(), "after {calls_before} calls");
        }
    }

    #[test]
    fn windows_may_call_again_while_it_is_called() {
        type Act = fn(&Icons<Rc<FakeTaskbar>>);
        let meanwhile: [Act; 5] = [
            |icons| _ = icons.message(MIC + 1, UP),
            |icons| {
                if icons.message(MIC + 1, KEY).is_some() {
                    icons.menu_closed();
                }
            },
            Icons::refresh,
            Icons::retry,
            Icons::add_all,
        ];
        for act in meanwhile {
            for refused in [None, Some("change"), Some("add"), Some("version"), Some("remove")] {
                let Rig { taskbar, shared, icons, events: _events } = Rig::new(&[mic(1, Live), mic(2, Live)]);
                let icons = Rc::new(icons);
                let again = icons.clone();
                taskbar.refused.replace(refused.map(|call| (call, MIC + 1)).into_iter().collect());
                taskbar.meanwhile.replace(Some(Rc::new(move || act(&again))));
                for mics in [vec![mic(1, Muted), mic(2, Live)], vec![mic(2, Live)], vec![mic(1, Muted), mic(2, Live)]] {
                    *shared.mics.lock().unwrap() = mics;
                    icons.refresh();
                    icons.retry();
                }
                icons.add_all();
                // Then it is quiet again, and everything comes right.
                taskbar.meanwhile.take();
                taskbar.refused.take();
                for _ in 0..2 {
                    icons.refresh();
                    icons.retry();
                }
                let seen = taskbar.icons.borrow();
                let pictures: Vec<_> = seen.values().map(|(face, version)| (face.picture.clone(), *version)).collect();
                let expected = [Picture::Own(1), Picture::Symbol(Muted, GREEN), Picture::Symbol(Live, GREEN)];
                assert_eq!(pictures, expected.map(|picture| (picture, true)), "{refused:?}");
                assert!(!taskbar.timer.get());
            }
        }
    }

    #[test]
    fn an_icon_that_came_back_meanwhile_counts() {
        // The taskbar says twice that it has restarted, the second time while Windows is being called for the first.
        for calls_before in 0..6 {
            let Rig { taskbar, shared, icons, events } = Rig::new(&[mic(1, Live)]);
            let icons = Rc::new(icons);
            let (again, left) = (icons.clone(), Cell::new(Some(calls_before)));
            taskbar.meanwhile.replace(Some(Rc::new(move || {
                if left.replace(left.get().and_then(|left: u32| left.checked_sub(1))) == Some(0) {
                    again.add_all();
                }
            })));
            taskbar.icons.take();
            icons.add_all();
            taskbar.meanwhile.take();
            icons.retry();
            assert_eq!(taskbar.icons.borrow().len(), 2);
            // Otherwise × would end the application, and a hidden window would open by itself.
            assert!(shared.added.load(Ordering::Acquire), "after {calls_before} calls");
            let shown = events.try_iter().filter(|event| matches!(event, Event::Shown(1, _))).last();
            assert!(matches!(shown, None | Some(Event::Shown(1, Some(Live)))), "after {calls_before} calls: {shown:?}");
        }
    }

    #[test]
    fn a_click_is_about_what_the_icon_showed_at_the_release() {
        // The picture changes between Windows' two messages. The user wanted to mute, not to open it again.
        for (before, after) in [(Live, Muted), (Muted, Live)] {
            let rig = Rig::new(&[mic(1, before)]);
            rig.send(MIC + 1, &[UP]);
            rig.show(&[mic(1, after)]);
            rig.take();
            rig.send(MIC + 1, &[SELECT]);
            assert_eq!(rig.take(), [click(&mic(1, before))]);
            // The next one is about the new picture.
            rig.send(MIC + 1, &[UP, SELECT]);
            assert_eq!(rig.take(), [click(&mic(1, after))]);
        }
    }

    #[test]
    fn a_symbol_becomes_an_icon() {
        for side in [16, 20, 33] {
            let icon = make_icon(&mic_art::symbol(Live, GREEN, side)).unwrap();
            // SAFETY: it was made above.
            unsafe { DestroyIcon(icon) }.unwrap();
        }
    }

    /// `cargo test real_window -- --ignored`: opens a small window and hides and shows it, for about 20 seconds.
    #[test]
    #[ignore = "opens a window"]
    fn a_real_window_is_hidden_and_comes_back() {
        use gpui_kit::{AppContext as _, Bounds, Context, IntoElement, Render, WindowBounds, WindowOptions};
        use gpui_kit::{point, px, size};
        use std::rc::Rc;
        use std::time::Duration;

        struct Small(Rc<Cell<usize>>);
        impl Render for Small {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                self.0.set(self.0.get() + 1);
                "Test of hiding and showing"
            }
        }
        let failed = Rc::new(Cell::new(true));
        let result = failed.clone();
        gpui_kit::application().run(move |cx| {
            let bounds = Bounds::new(point(px(300.), px(300.)), size(px(500.), px(200.)));
            let window_bounds = Some(WindowBounds::Windowed(bounds));
            let options = WindowOptions { window_bounds, show: false, ..Default::default() };
            let drawn = Rc::new(Cell::new(0));
            let count = drawn.clone();
            let window = gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| Small(count)));
            cx.spawn(async move |cx| {
                let (handle, small) = window.await.unwrap();
                let tray = Windows { icon: 0, shared: Default::default(), hidden: Cell::new(false) };
                let main = handle.update(cx, |_, window, _| main_window(window)).unwrap().unwrap();
                let real = hwnd(main);
                let pause = |ms| cx.background_executor().timer(Duration::from_millis(ms));
                // Place, visible, maximized, minimized, in front.
                let look = || unsafe {
                    let mut place = RECT::default();
                    GetWindowRect(real, &mut place).unwrap();
                    let state = [IsWindowVisible(real), IsZoomed(real), IsIconic(real)].map(|is| is.as_bool());
                    (place, state, GetForegroundWindow() == real)
                };
                let mut problems = Vec::new();
                pause(300).await;
                if look().1[0] {
                    problems.push("shown at the start".to_owned());
                }
                let mut cx2 = cx.clone();
                handle.update(&mut cx2, |_, window, cx| tray.show(window, cx)).unwrap();
                pause(500).await;
                let first = look();
                println!("first: {first:?}");
                if first.1 != [true, false, false] || !first.2 {
                    problems.push(format!("the first time: {first:?}"));
                }
                let mut last = first;
                for round in 0..20 {
                    let mode = [SW_SHOWNORMAL, SW_SHOWMINIMIZED, SW_SHOWMAXIMIZED, SW_SHOWMINIMIZED][round % 4];
                    unsafe { _ = ShowWindow(real, mode) };
                    pause(300).await;
                    let before = look();
                    handle.update(&mut cx2, |_, window, cx| tray.hide(window, cx)).unwrap();
                    pause(200).await;
                    let (hidden, start) = (look(), drawn.get());
                    let seen = handle.update(&mut cx2, |_, window, _| window.is_visible()).unwrap();
                    for _ in 0..10 {
                        small.update(&mut cx2, |_, cx| cx.notify());
                        pause(20).await;
                    }
                    let in_vain = drawn.get() - start;
                    handle.update(&mut cx2, |_, window, cx| tray.show(window, cx)).unwrap();
                    pause(400).await;
                    let (after, end) = (look(), drawn.get());
                    small.update(&mut cx2, |_, cx| cx.notify());
                    pause(100).await;
                    // A minimized one comes back as it was before that, also maximized.
                    let expected = if mode == SW_SHOWMINIMIZED { last } else { before };
                    last = after;
                    println!("{round}: drawn while hidden {in_vain}, {hidden:?} -> {after:?}");
                    if !after.2 {
                        let mut class = [0; 64];
                        let length = unsafe { GetClassNameW(GetForegroundWindow(), &mut class) } as usize;
                        println!("in front instead: {:?}", String::from_utf16_lossy(&class[..length]));
                    }
                    if hidden.1[0] || seen || after.0 != expected.0 || after.1 != expected.1 || !after.2 {
                        problems.push(format!("round {round}: {before:?} {hidden:?} {seen} {after:?}"));
                    }
                    if drawn.get() == end {
                        problems.push(format!("round {round}: not drawn after it came back"));
                    }
                }
                problems.iter().for_each(|problem| println!("PROBLEM {problem}"));
                result.set(!problems.is_empty());
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
        assert!(!failed.get());
    }
}
