//! Keys and their names, choosing keys, and the thread that Windows reports keys to.
//! What a key does is decided in hotkeys.rs. Names: contracts/external-interfaces.md of spec 006.

use crate::hotkeys::MAX_KEYS;
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::fmt;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, MAPVK_VK_TO_CHAR, MapVirtualKeyW, VK_SHIFT};
use windows::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT, RIDEV_INPUTSINK, RIDEV_REMOVE,
    RIM_TYPEKEYBOARD, RIM_TYPEMOUSE, RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

/// Windows' code of a key or mouse button. Left and right Ctrl, Shift, Alt and Win are the same key.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Key(u8);

const SHIFT: u8 = 0x10;
const CTRL: u8 = 0x11;
const ALT: u8 = 0x12;
const WIN: u8 = 0x5b;
const RIGHT_WIN: u8 = 0x5c;
/// Written first, in this order.
const MODIFIERS: [u8; 4] = [CTRL, SHIFT, ALT, WIN];

/// Letters, digits, F1 to F24 and the digits of the number pad are not in it.
const NAMES: [(u8, &str); 31] = [
    (CTRL, "Ctrl"),
    (SHIFT, "Shift"),
    (ALT, "Alt"),
    (WIN, "Win"),
    (0x04, "Middle mouse"),
    (0x05, "Mouse 4"),
    (0x06, "Mouse 5"),
    (0x08, "Backspace"),
    (0x0d, "Enter"),
    (0x13, "Pause"),
    (0x14, "Caps Lock"),
    (0x20, "Space"),
    (0x21, "Page Up"),
    (0x22, "Page Down"),
    (0x23, "End"),
    (0x24, "Home"),
    (0x25, "Left"),
    (0x26, "Up"),
    (0x27, "Right"),
    (0x28, "Down"),
    (0x2c, "Print Screen"),
    (0x2d, "Insert"),
    (0x2e, "Delete"),
    (0x5d, "Menu"),
    (0x6a, "Num *"),
    (0x6b, "Num +"),
    (0x6d, "Num -"),
    (0x6e, "Num ."),
    (0x6f, "Num /"),
    (0x90, "Num Lock"),
    (0x91, "Scroll Lock"),
];

impl Key {
    /// `None` for what cannot be chosen: the left and right mouse button, Tab and Escape, and codes that are no key.
    pub fn new(code: u16) -> Option<Self> {
        let code = u8::try_from(code).ok()?;
        match code {
            0 | 0x01 | 0x02 | 0x09 | 0x1b | 0xff => None,
            // A character that a program has "typed".
            0xe7 => None,
            0xa0 | 0xa1 => Some(Self(SHIFT)),
            0xa2 | 0xa3 => Some(Self(CTRL)),
            0xa4 | 0xa5 => Some(Self(ALT)),
            RIGHT_WIN => Some(Self(WIN)),
            code => Some(Self(code)),
        }
    }

    fn all() -> impl Iterator<Item = Self> {
        let is_first = |code: &u16| Self::new(*code).is_some_and(|key| key.0 as u16 == *code);
        (0..=0xff).filter(is_first).filter_map(Self::new)
    }

    /// For the page: the character of the user's keyboard if the key has no name of its own.
    pub fn title(self) -> String {
        let name = self.to_string();
        if !name.starts_with("Key ") {
            return name;
        }
        // SAFETY: only looks into the layout of the keyboard. The highest bit says that the key waits for a letter.
        let character = unsafe { MapVirtualKeyW(self.0 as u32, MAPVK_VK_TO_CHAR) } & 0x7fff_ffff;
        char::from_u32(character).filter(|c| !c.is_control() && !c.is_whitespace()).map_or(name, String::from)
    }

    pub fn is_shift(self) -> bool {
        self.0 == SHIFT
    }

    /// Whether it is used for writing.
    pub fn writes(self) -> bool {
        matches!(self.0, 0x08 | 0x0d | 0x20 | b'0'..=b'9' | b'A'..=b'Z' | 0x60..=0x6f | 0xba..=0xc0 | 0xdb..=0xdf | 0xe2)
    }

    fn is_button(self) -> bool {
        self.0 < 0x07
    }

    /// What Windows says. "No" also while it keeps keys from this application.
    fn is_down(self) -> bool {
        // SAFETY: only reads.
        let is_down = |code: u8| unsafe { GetAsyncKeyState(code as i32) } < 0;
        is_down(self.0) || (self.0 == WIN && is_down(RIGHT_WIN))
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if let Some((_, name)) = NAMES.iter().find(|(code, _)| *code == self.0) {
            return f.write_str(name);
        }
        match self.0 {
            code @ (b'0'..=b'9' | b'A'..=b'Z') => write!(f, "{}", code as char),
            code @ 0x60..=0x69 => write!(f, "Num {}", code - 0x60),
            code @ 0x70..=0x87 => write!(f, "F{}", code - 0x6f),
            code => write!(f, "Key {code}"),
        }
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{self}")
    }
}

impl From<Key> for String {
    fn from(key: Key) -> Self {
        key.to_string()
    }
}

impl TryFrom<String> for Key {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let is_it = |key: &Self| key.to_string().eq_ignore_ascii_case(&text);
        Self::all().find(is_it).ok_or_else(|| format!("there is no key {text:?}"))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Down(Key),
    Up(Key),
    /// Windows says that the key is up, but has not reported its release.
    Guess(Key),
    /// What the user pressed together while choosing.
    Chosen(Vec<Key>),
}

/// The part of the thread that the application needs, so that it can be tested without one.
pub trait Keys {
    /// Reports these keys from now on, and no others.
    fn watch(&self, keys: Vec<Key>);
    /// Reports the next keys pressed together, whichever they are, or stops that.
    fn choose(&self, on: bool);
}

/// Listens until the user has pressed keys together and released one.
struct Recorder {
    /// Were down before. They count after their release.
    early: Vec<Key>,
    keys: Vec<Key>,
}

impl Recorder {
    fn new(is_down: impl Fn(Key) -> bool) -> Self {
        Self { early: Key::all().filter(|key| is_down(*key)).collect(), keys: Vec::new() }
    }

    /// The keys, if that was the end.
    fn key(&mut self, key: Key, down: bool) -> Option<Vec<Key>> {
        if self.early.contains(&key) {
            if !down {
                self.early.retain(|early| *early != key);
            }
        } else if self.keys.contains(&key) {
            if !down {
                let mut keys = std::mem::take(&mut self.keys);
                keys.sort_by_key(|key| MODIFIERS.iter().position(|code| *code == key.0).unwrap_or(MODIFIERS.len()));
                return Some(keys);
            }
        } else if down && self.keys.len() < MAX_KEYS {
            self.keys.push(key);
        }
        None
    }
}

/// What the thread knows. Without Windows, so that it can be tested.
#[derive(Default)]
struct Watcher {
    /// Everything else is dropped.
    chosen: Vec<Key>,
    /// Chosen keys that are down.
    held: Vec<Key>,
    /// Chosen keys that were down before they were chosen. They count after their release.
    early: Vec<Key>,
    /// Went down after the last look. Windows may not know it yet, so the next look leaves them out.
    fresh: Vec<Key>,
    /// Chosen keys that are down, with the side: there are two of Ctrl, Shift, Alt and Win.
    sides: Vec<(Key, u16)>,
    recorder: Option<Recorder>,
}

impl Watcher {
    fn watch(&mut self, keys: Vec<Key>, is_down: impl Fn(Key) -> bool) {
        self.held.retain(|key| keys.contains(key));
        self.sides.retain(|(key, _)| keys.contains(key));
        self.early.retain(|key| keys.contains(key));
        self.early.extend(keys.iter().filter(|key| !self.chosen.contains(key) && is_down(**key)));
        self.chosen = keys;
    }

    fn choose(&mut self, on: bool, is_down: impl Fn(Key) -> bool) {
        self.recorder = on.then(|| Recorder::new(is_down));
    }

    /// A key that is there twice is up when both are.
    fn side(&mut self, key: Key, side: u16, down: bool) -> Vec<Event> {
        let went_down = self.sides.contains(&(key, side));
        self.sides.retain(|other| *other != (key, side));
        if down && self.chosen.contains(&key) {
            self.sides.push((key, side));
        } else if self.sides.iter().any(|(other, _)| *other == key) || went_down && self.early.contains(&key) {
            // The other side is down. Of an early key that is the one which has not been reported.
            return Vec::new();
        }
        self.key(key, down)
    }

    /// Windows repeats a key while it is held; that is no other press.
    fn key(&mut self, key: Key, down: bool) -> Vec<Event> {
        let chosen = self.recorder.as_mut().and_then(|recorder| recorder.key(key, down));
        if chosen.is_some() {
            self.recorder = None;
        }
        let mut events = Vec::new();
        if self.early.contains(&key) {
            if !down {
                self.early.retain(|early| *early != key);
            }
        } else if self.chosen.contains(&key) && self.held.contains(&key) != down {
            if down {
                self.held.push(key);
                self.fresh.push(key);
                events.push(Event::Down(key));
            } else {
                self.held.retain(|held| *held != key);
                events.push(Event::Up(key));
            }
        }
        events.extend(chosen.map(Event::Chosen));
        events
    }

    /// Finds releases that Windows has not reported.
    fn look(&mut self, is_down: impl Fn(Key) -> bool) -> Vec<Event> {
        let fresh = std::mem::take(&mut self.fresh);
        self.early.retain(|key| is_down(*key));
        let is_held = |key: &Key| fresh.contains(key) || is_down(*key);
        let (held, up): (_, Vec<_>) = std::mem::take(&mut self.held).into_iter().partition(is_held);
        self.held = held;
        self.sides.retain(|(key, _)| self.held.contains(key) || self.early.contains(key));
        up.into_iter().map(Event::Guess).collect()
    }

    fn is_held(&self) -> bool {
        !self.held.is_empty() || !self.early.is_empty()
    }

    /// Whether it needs the keyboard, and the mouse. Of a mouse Windows also reports each movement.
    fn needs(&self) -> [bool; 2] {
        let all = self.recorder.is_some();
        [all || !self.chosen.is_empty(), all || self.chosen.iter().any(|key| key.is_button())]
    }
}

const RI_KEY_BREAK: u16 = 1;
const RI_KEY_E0: u16 = 2;
/// The button, and its flags for "down" and "up".
const BUTTONS: [(u16, u32, u32); 3] = [
    (0x04, RI_MOUSE_MIDDLE_BUTTON_DOWN, RI_MOUSE_MIDDLE_BUTTON_UP),
    (0x05, RI_MOUSE_BUTTON_4_DOWN, RI_MOUSE_BUTTON_4_UP),
    (0x06, RI_MOUSE_BUTTON_5_DOWN, RI_MOUSE_BUTTON_5_UP),
];

/// A key and whether it went down.
fn read_key(code: u16, flags: u16) -> Option<(Key, bool)> {
    Some((Key::new(code)?, flags & RI_KEY_BREAK == 0))
}

fn read_buttons(flags: u16) -> impl Iterator<Item = (Key, bool)> {
    let changes = BUTTONS.into_iter().flat_map(|(code, down, up)| [(code, down, true), (code, up, false)]);
    changes
        .filter(move |(_, flag, _)| flags as u32 & flag != 0)
        .filter_map(|(code, _, down)| Some((Key::new(code)?, down)))
}

const NEW_KEYS: u32 = WM_APP + 1;
const CHOOSE: u32 = WM_APP + 2;
const LOOK: usize = 1;
const LOOK_MS: u32 = 100;

pub struct Windows {
    /// The window of the thread, never shown.
    window: isize,
    /// What to watch, for the thread to take.
    wanted: Arc<Mutex<Vec<Key>>>,
}

impl Windows {
    /// On a thread of its own, so that no other work and no open menu delays a key.
    pub fn start() -> Result<(Self, Receiver<Event>), String> {
        let (events, received) = channel();
        let (ready, started) = channel();
        let wanted = Arc::new(Mutex::new(Vec::new()));
        let ours = wanted.clone();
        std::thread::Builder::new()
            .name("keys".into())
            .spawn(move || run(ours, events, ready))
            .map_err(|e| e.to_string())?;
        let window = started.recv().map_err(|e| e.to_string())??;
        Ok((Self { window, wanted }, received))
    }

    fn post(&self, message: u32, on: bool) {
        let window = HWND(self.window as *mut c_void);
        // SAFETY: only sends a message, which has no pointers.
        if let Err(e) = unsafe { PostMessageW(Some(window), message, WPARAM(on as usize), LPARAM(0)) } {
            log::error!("the thread for the keys does not react: {e}");
        }
    }
}

impl Keys for Windows {
    fn watch(&self, keys: Vec<Key>) {
        *self.wanted.lock().unwrap() = keys;
        self.post(NEW_KEYS, true);
    }

    fn choose(&self, on: bool) {
        self.post(CHOOSE, on);
    }
}

/// Lives on the thread of the keys.
struct Listener {
    window: HWND,
    watcher: RefCell<Watcher>,
    /// What Windows reports to the window now: of the keyboard, of the mouse.
    reported: Cell<[bool; 2]>,
    wanted: Arc<Mutex<Vec<Key>>>,
    events: Sender<Event>,
}

thread_local! {
    static LISTENER: std::cell::OnceCell<Listener> = const { std::cell::OnceCell::new() };
}

fn run(wanted: Arc<Mutex<Vec<Key>>>, events: Sender<Event>, ready: Sender<Result<isize, String>>) {
    // SAFETY: the window, its class and its messages stay on this thread.
    unsafe {
        let window = (|| {
            let module: HINSTANCE = GetModuleHandleW(None)?.into();
            let name = w!("VoicemeeterRouterKeys");
            let class =
                WNDCLASSW { lpfnWndProc: Some(handle), hInstance: module, lpszClassName: name, ..Default::default() };
            RegisterClassW(&class);
            let (style, only_messages) = (WINDOW_EX_STYLE(0), Some(HWND_MESSAGE));
            CreateWindowExW(style, name, name, WS_POPUP, 0, 0, 0, 0, only_messages, None, Some(module), None)
        })();
        let window = match window {
            Ok(window) => window,
            Err(e) => {
                _ = ready.send(Err(e.message()));
                return;
            }
        };
        LISTENER.with(|listener| {
            let watcher = RefCell::default();
            listener.get_or_init(|| Listener { window, watcher, reported: Cell::default(), wanted, events });
        });
        _ = ready.send(Ok(window.0 as isize));
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            DispatchMessageW(&message);
        }
    }
}

unsafe extern "system" fn handle(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    LISTENER.with(|listener| {
        if let Some(listener) = listener.get() {
            listener.handle(message, wparam, lparam);
        }
    });
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

impl Listener {
    fn handle(&self, message: u32, wparam: WPARAM, lparam: LPARAM) {
        let mut watcher = self.watcher.borrow_mut();
        let was_held = watcher.is_held();
        let events = match message {
            WM_INPUT => read(HRAWINPUT(lparam.0 as *mut c_void), &mut watcher),
            WM_TIMER if wparam.0 == LOOK => {
                let events = watcher.look(Key::is_down);
                if !watcher.is_held() {
                    // SAFETY: the timer belongs to the window of this thread.
                    _ = unsafe { KillTimer(Some(self.window), LOOK) };
                }
                events
            }
            NEW_KEYS => {
                watcher.watch(self.wanted.lock().unwrap().clone(), Key::is_down);
                Vec::new()
            }
            CHOOSE => {
                watcher.choose(wparam.0 != 0, Key::is_down);
                Vec::new()
            }
            _ => return,
        };
        // Not anew with each press, or other presses would put off finding a missed release.
        if !was_held && watcher.is_held() {
            // SAFETY: the timer belongs to the window of this thread.
            unsafe { SetTimer(Some(self.window), LOOK, LOOK_MS, None) };
        }
        self.listen(watcher.needs());
        // Fails only while the application ends.
        events.into_iter().for_each(|event| _ = self.events.send(event));
    }

    /// Lets Windows report the keyboard and the mouse, whatever program is in front, or stops that.
    fn listen(&self, wanted: [bool; 2]) {
        let reported = self.reported.replace(wanted);
        for (i, usage) in [6, 2].into_iter().enumerate().filter(|(i, _)| wanted[*i] != reported[*i]) {
            let (flags, window) =
                if wanted[i] { (RIDEV_INPUTSINK, self.window) } else { (RIDEV_REMOVE, HWND::default()) };
            let device = RAWINPUTDEVICE { usUsagePage: 1, usUsage: usage, dwFlags: flags, hwndTarget: window };
            // SAFETY: one complete entry, with its size.
            if let Err(e) = unsafe { RegisterRawInputDevices(&[device], size_of::<RAWINPUTDEVICE>() as u32) } {
                log::error!("Windows does not report keys: {e}");
            }
        }
    }
}

fn read(input: HRAWINPUT, watcher: &mut Watcher) -> Vec<Event> {
    let mut raw = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    // SAFETY: Windows writes at most `size` bytes, and nothing if it needs more. The type says which part is filled.
    unsafe {
        let to = Some((&raw mut raw).cast());
        let length = GetRawInputData(input, RID_INPUT, to, &mut size, size_of::<RAWINPUTHEADER>() as u32);
        if length == 0 || length == u32::MAX {
            return Vec::new();
        }
        if raw.header.dwType == RIM_TYPEKEYBOARD.0 {
            let (code, flags, make) = (raw.data.keyboard.VKey, raw.data.keyboard.Flags, raw.data.keyboard.MakeCode);
            // Both Win keys have a code of their own. Only the place on the keyboard tells both Shift keys apart.
            let side = if code == VK_SHIFT.0 { make } else { code | (flags & RI_KEY_E0) << 8 };
            read_key(code, flags).map_or_else(Vec::new, |(key, down)| watcher.side(key, side, down))
        } else if raw.header.dwType == RIM_TYPEMOUSE.0 {
            let flags = raw.data.mouse.Anonymous.Anonymous.usButtonFlags;
            read_buttons(flags).flat_map(|(key, down)| watcher.key(key, down)).collect()
        } else {
            Vec::new()
        }
    }
}

#[cfg(test)]
pub mod fake {
    use super::*;

    /// Notes what the application wants to know about keys.
    #[derive(Default)]
    pub struct Fake(RefCell<Vec<String>>);

    impl Fake {
        /// What was wanted since the last time.
        pub fn take(&self) -> Vec<String> {
            self.0.take()
        }
    }

    impl Keys for Fake {
        fn watch(&self, keys: Vec<Key>) {
            self.0.borrow_mut().push(format!("watch {keys:?}"));
        }
        fn choose(&self, on: bool) {
            self.0.borrow_mut().push(format!("choose {on}"));
        }
    }

    pub fn key(name: &str) -> Key {
        Key::try_from(name.to_owned()).unwrap()
    }

    pub fn keys<const N: usize>(names: [&str; N]) -> Vec<Key> {
        names.map(key).into()
    }
}

#[cfg(test)]
mod tests {
    use super::fake::{key, keys};
    use super::*;
    use Event::{Chosen, Down, Guess, Up};

    #[test]
    fn every_key_has_a_name_that_is_read_again() {
        let contract = [
            ("A", 65),
            ("Z", 90),
            ("0", 48),
            ("9", 57),
            ("F1", 112),
            ("F13", 124),
            ("F24", 135),
            ("Ctrl", 17),
            ("Shift", 16),
            ("Alt", 18),
            ("Win", 91),
            ("Num 0", 96),
            ("Num 9", 105),
            ("Num +", 107),
            ("Num -", 109),
            ("Num *", 106),
            ("Num /", 111),
            ("Num .", 110),
            ("Page Up", 33),
            ("Print Screen", 44),
            ("Middle mouse", 4),
            ("Mouse 4", 5),
            ("Mouse 5", 6),
            ("Key 186", 186),
        ];
        for (name, code) in contract {
            assert_eq!(key(name), Key(code), "{name}");
        }
        assert_eq!(Key::all().count(), 242);
        for key in Key::all() {
            for name in [key.to_string(), key.to_string().to_lowercase(), key.to_string().to_uppercase()] {
                assert_eq!(Key::try_from(name), Ok(key));
            }
            assert!(!key.title().is_empty());
        }
        // The same keys on both sides of the keyboard.
        assert_eq!([0xa1, 0xa3, 0xa5, 0x5c].map(Key::new), ["Shift", "Ctrl", "Alt", "Win"].map(|name| Some(key(name))));
        for wrong in
            ["", "Tab", "Escape", "Esc", "Left mouse", "Key 1", "Key 9", "Key 27", "Key 77", "Key 161", "F25", "M "]
        {
            assert!(Key::try_from(wrong.to_owned()).unwrap_err().contains(wrong), "{wrong}");
        }
    }

    #[test]
    fn some_keys_are_used_for_writing() {
        for name in ["A", "7", "Space", "Enter", "Backspace", "Num 3", "Num +", "Key 186", "Key 226"] {
            assert!(key(name).writes(), "{name}");
        }
        for name in ["Ctrl", "Shift", "Alt", "Win", "F1", "F13", "Mouse 4", "Home", "Delete", "Pause", "Num Lock"] {
            assert!(!key(name).writes(), "{name}");
        }
    }

    #[test]
    fn raw_input_is_read() {
        assert_eq!(read_key(77, 0), Some((key("M"), true)));
        assert_eq!(read_key(77, RI_KEY_BREAK), Some((key("M"), false)));
        // Right Ctrl has another flag as well.
        assert_eq!(read_key(17, RI_KEY_BREAK | 2), Some((key("Ctrl"), false)));
        for code in [0, 9, 27, 0xe7, 0xff, 0x100, u16::MAX] {
            assert_eq!(read_key(code, 0), None, "{code}");
        }
        let buttons = |flags| read_buttons(flags).collect::<Vec<_>>();
        // Moving, left, right, and the wheel.
        for flags in [0, 1, 2, 4, 8, 0x400, 0x800] {
            assert_eq!(buttons(flags), []);
        }
        for (name, down, up) in [("Middle mouse", 0x10, 0x20), ("Mouse 4", 0x40, 0x80), ("Mouse 5", 0x100, 0x200)] {
            assert_eq!(buttons(down), [(key(name), true)]);
            assert_eq!(buttons(up), [(key(name), false)]);
        }
        assert_eq!(buttons(0x40 | 0x20 | 1), [(key("Middle mouse"), false), (key("Mouse 4"), true)]);
    }

    /// Nothing is down when it begins.
    fn watcher<const N: usize>(names: [&str; N]) -> Watcher {
        let mut watcher = Watcher::default();
        watcher.watch(keys(names), |_| false);
        watcher
    }

    #[test]
    fn only_chosen_keys_are_reported_once() {
        let (m, f13, a) = (key("M"), key("F13"), key("A"));
        let mut watcher = watcher(["M", "F13"]);
        assert_eq!(watcher.key(a, true), []);
        assert_eq!(watcher.key(a, false), []);
        assert_eq!(watcher.key(m, true), [Down(m)]);
        for _ in 0..30 {
            assert_eq!(watcher.key(m, true), []);
        }
        assert_eq!(watcher.key(f13, true), [Down(f13)]);
        assert!(watcher.is_held());
        assert_eq!(watcher.key(m, false), [Up(m)]);
        assert_eq!(watcher.key(m, false), []);
        assert_eq!(watcher.key(f13, false), [Up(f13)]);
        assert!(!watcher.is_held());
    }

    #[test]
    fn a_key_counts_after_it_was_released() {
        let (m, ctrl) = (key("M"), key("Ctrl"));
        let mut watcher = watcher(["M"]);
        watcher.key(m, true);
        // Ctrl becomes a chosen key while both are down. M was one before.
        watcher.watch(keys(["Ctrl", "M"]), |_| true);
        assert_eq!(watcher.key(ctrl, true), [], "repeated by Windows");
        assert_eq!(watcher.key(ctrl, false), []);
        assert_eq!(watcher.key(ctrl, true), [Down(ctrl)]);
        assert_eq!(watcher.key(m, false), [Up(m)]);
        // Also if its release was missed.
        watcher.watch(keys(["F13"]), |_| true);
        assert!(watcher.is_held());
        assert_eq!(watcher.look(|_| false), []);
        assert!(!watcher.is_held());
        assert_eq!(watcher.key(key("F13"), true), [Down(key("F13"))]);
        // No longer chosen while it is down.
        watcher.watch(Vec::new(), |_| true);
        assert!(!watcher.is_held());
        assert_eq!(watcher.key(key("F13"), false), []);
    }

    #[test]
    fn ctrl_stays_down_until_both_sides_are_released() {
        let mut watcher = watcher(["Ctrl"]);
        let mut ctrl = |flags| {
            let (key, down) = read_key(17, flags).unwrap();
            watcher.side(key, flags & RI_KEY_E0, down)
        };
        assert_eq!(ctrl(0), [Down(key("Ctrl"))]);
        assert_eq!(ctrl(2), []);
        assert_eq!(ctrl(RI_KEY_BREAK), [], "right Ctrl is still held");
        assert_eq!(ctrl(RI_KEY_BREAK | 2), [Up(key("Ctrl"))]);
    }

    #[test]
    fn a_missing_shift_scan_code_on_release_is_guessed_within_two_looks() {
        let shift = key("Shift");
        let mut watcher = watcher(["Shift"]);
        assert_eq!(watcher.side(shift, 0x2a, true), [Down(shift)]);
        assert_eq!(watcher.side(shift, 0, false), []);
        assert_eq!(watcher.look(|_| false), []);
        assert_eq!(watcher.look(|_| false), [Guess(shift)]);
        assert_eq!(watcher.side(shift, 0x36, true), [Down(shift)]);
        assert_eq!(watcher.side(shift, 0x36, false), [Up(shift)]);
    }

    #[test]
    fn releasing_the_other_ctrl_does_not_end_an_early_hold() {
        let ctrl = key("Ctrl");
        let mut watcher = Watcher::default();
        // Left Ctrl was already down when the hotkey was made.
        watcher.watch(vec![ctrl], |_| true);
        assert_eq!(watcher.side(ctrl, RI_KEY_E0, true), []);
        assert_eq!(watcher.side(ctrl, RI_KEY_E0, false), []);
        assert_eq!(watcher.side(ctrl, RI_KEY_E0, true), [], "left Ctrl never went up");
        watcher.side(ctrl, RI_KEY_E0, false);
        watcher.side(ctrl, 0, false);
        assert_eq!(watcher.side(ctrl, 0, true), [Down(ctrl)]);
    }

    #[test]
    fn a_missed_release_is_guessed() {
        let (m, ctrl) = (key("M"), key("Ctrl"));
        let mut watcher = watcher(["Ctrl", "M"]);
        watcher.key(ctrl, true);
        watcher.key(m, true);
        assert_eq!(watcher.look(|_| true), []);
        assert_eq!(watcher.look(|key| key == ctrl), [Guess(m)]);
        assert_eq!(watcher.look(|key| key == ctrl), []);
        // The real release comes after all, and later another press.
        assert_eq!(watcher.key(m, false), []);
        assert_eq!(watcher.key(m, true), [Down(m)]);
        // Windows may not know of a new press yet.
        assert_eq!(watcher.look(|_| false), [Guess(ctrl)]);
        assert_eq!(watcher.look(|_| false), [Guess(m)]);
        assert!(!watcher.is_held());
    }

    #[test]
    fn other_presses_do_not_put_off_a_guess() {
        let (m, f13) = (key("M"), key("F13"));
        let mut watcher = watcher(["M", "F13"]);
        watcher.key(f13, true);
        assert_eq!(watcher.look(|_| false), []);
        watcher.key(m, true);
        assert_eq!(watcher.look(|_| false), [Guess(f13)]);
    }

    #[test]
    fn a_guess_forgets_both_sides() {
        let (ctrl, mut watcher) = (key("Ctrl"), watcher(["Ctrl"]));
        watcher.side(ctrl, 0, true);
        watcher.side(ctrl, RI_KEY_E0, true);
        watcher.look(|_| true);
        assert_eq!(watcher.look(|_| false), [Guess(ctrl)]);
        assert_eq!(watcher.side(ctrl, 0, true), [Down(ctrl)]);
        assert_eq!(watcher.side(ctrl, 0, false), [Up(ctrl)]);
    }

    #[test]
    fn nothing_is_asked_for_without_need() {
        assert_eq!(watcher([]).needs(), [false, false]);
        assert_eq!(watcher(["M", "Backspace"]).needs(), [true, false]);
        for button in ["Middle mouse", "Mouse 4", "Mouse 5"] {
            assert_eq!(watcher(["M", button]).needs(), [true, true]);
        }
        let mut watcher = watcher([]);
        watcher.choose(true, |_| false);
        assert_eq!(watcher.needs(), [true, true]);
        watcher.choose(false, |_| false);
        assert_eq!(watcher.needs(), [false, false]);
    }

    /// Presses and releases keys, such as "+Ctrl -Ctrl", and returns what was chosen.
    fn record(recorder: &mut Recorder, steps: &str) -> Option<Vec<Key>> {
        let mut chosen = None;
        for step in steps.split_whitespace() {
            assert_eq!(chosen, None, "goes on after the end");
            chosen = recorder.key(key(&step[1..]), step.starts_with('+'));
        }
        chosen
    }

    #[test]
    fn keys_are_chosen_by_pressing_them() {
        let new = || Recorder::new(|_| false);
        for (steps, chosen) in [
            ("+M -M", keys(["M"])),
            ("+Ctrl +M -M", keys(["Ctrl", "M"])),
            ("+Ctrl +Ctrl +M +M -Ctrl", keys(["Ctrl", "M"])),
            // Ctrl, Shift, Alt and Win first, the others as they were pressed.
            ("+B +Win +A +Shift -A", keys(["Shift", "Win", "B", "A"])),
            // No more than four; the release of a fifth one ends nothing.
            ("+A +B +C +D +E -E +F -A", keys(["A", "B", "C", "D"])),
        ] {
            assert_eq!(record(&mut new(), steps), Some(chosen), "{steps}");
        }
        assert_eq!(record(&mut new(), "+Ctrl +M"), None);
        // Enter opened the field, and is still down.
        let mut recorder = Recorder::new(|key| key == self::key("Enter"));
        assert_eq!(record(&mut recorder, "+Enter +M -Enter"), None);
        assert_eq!(record(&mut recorder, "+Enter -M"), Some(keys(["M", "Enter"])));
    }

    #[test]
    fn choosing_ends_with_the_first_release() {
        let mut watcher = watcher(["M"]);
        let (m, f13) = (key("M"), key("F13"));
        watcher.choose(true, |_| false);
        assert_eq!(watcher.key(f13, true), []);
        assert_eq!(watcher.key(f13, false), [Chosen(vec![f13])]);
        assert_eq!((watcher.key(f13, true), watcher.key(f13, false)), (vec![], vec![]));
        // Chosen keys are still reported, so that the application knows what is down afterwards.
        watcher.choose(true, |_| false);
        assert_eq!(watcher.key(m, true), [Down(m)]);
        assert_eq!(watcher.key(m, false), [Up(m), Chosen(vec![m])]);
        // Stopped.
        watcher.choose(true, |_| false);
        watcher.key(f13, true);
        watcher.choose(false, |_| false);
        assert_eq!(watcher.key(f13, false), []);
    }

    /// `cargo test the_mouse_costs -- --ignored --nocapture`: 10000 movements by nothing, which move nothing.
    #[test]
    #[ignore = "takes 25 seconds; reports movements of the mouse to Windows"]
    fn what_a_movement_of_the_mouse_costs() {
        use std::time::{Duration, Instant};
        use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentThread};
        use windows::Win32::System::WindowsProgramming::{QueryProcessCycleTime, QueryThreadCycleTime};
        use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_MOUSE, MOUSEEVENTF_MOVE, SendInput};
        let mut input = INPUT { r#type: INPUT_MOUSE, ..Default::default() };
        input.Anonymous.mi.dwFlags = MOUSEEVENTF_MOVE;
        let of_thread = || {
            let mut cycles = 0;
            unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut cycles) }.unwrap();
            cycles
        };
        // What all other threads of this program have used, which are those of the keys.
        let of_others = || {
            let mut cycles = 0;
            unsafe { QueryProcessCycleTime(GetCurrentProcess(), &mut cycles) }.unwrap();
            cycles - of_thread()
        };
        let (begin, cycles) = (Instant::now(), of_thread());
        while begin.elapsed() < Duration::from_millis(200) {}
        let per_second = (of_thread() - cycles) as f64 / begin.elapsed().as_secs_f64();
        let (windows, _events) = Windows::start().unwrap();
        let mut costs = Vec::new();
        for watched in [vec![], keys(["Mouse 5"])] {
            windows.watch(watched);
            std::thread::sleep(Duration::from_millis(300));
            let (begin, cycles) = (Instant::now(), of_others());
            for _ in 0..10_000 {
                assert_eq!(unsafe { SendInput(&[input], size_of::<INPUT>() as i32) }, 1);
                std::thread::sleep(Duration::from_micros(500));
            }
            let time = begin.elapsed().as_secs_f64();
            std::thread::sleep(Duration::from_millis(200));
            let used = (of_others() - cycles) as f64 / per_second;
            println!("{:.0} movements a second: {:.1} µs each", 10_000. / time, used * 100.);
            costs.push(used / 10_000.);
        }
        println!("at 1000 a second: {:.2}% of one core", (costs[1] - costs[0]) * 1000. * 100.);
    }
}
