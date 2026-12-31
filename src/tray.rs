//! The icon beside the Windows clock, with its menu and notifications, and hiding the window behind it.
//! What happens then is decided in app.rs. Texts: contracts/external-interfaces.md of spec 004.

use crate::app::TITLE;
use crate::mixer::Connection;
use crate::startup::Startup;
use gpui_kit::{App, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromWindow};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NIN_SELECT,
    NINF_KEY, NOTIFY_ICON_MESSAGE, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

pub const STILL_RUNNING: &str = "Voicemeeter Router is still running. Its icon is beside the clock, maybe behind the arrow. \
     To end it, right-click the icon and choose Exit.";

/// What the user did with the icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Open,
    Exit,
    /// Has changed "Start with Windows".
    Startup,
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

/// The part of the tray that the application needs, so that it can be tested without one.
pub trait Tray {
    /// Whether the user can see the icon. Without it, the window must not be hidden.
    fn is_added(&self) -> bool;
    fn set_look(&self, look: Look);
    fn notify(&self, text: &str);
    fn hide(&self, window: &Window, cx: &mut App);
    /// Also brings it to the front.
    fn show(&self, window: &Window, cx: &mut App);
}

const FROM_ICON: u32 = WM_APP + 1;
const NEW_LOOK: u32 = WM_APP + 2;
const NEW_NOTICE: u32 = WM_APP + 3;
const RETRY: usize = 1;
const RETRY_MS: u32 = 1000;

/// What both threads use.
#[derive(Default)]
struct Shared {
    added: AtomicBool,
    look: Mutex<Option<Look>>,
    notices: Mutex<Vec<String>>,
}

pub struct Windows {
    /// The window of the icon, never shown.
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

    /// Takes the icon away. Windows would leave it there until the mouse touches it.
    pub fn remove(&self) {
        // SAFETY: only sends a message, which has no pointers. The answer comes when the icon is gone.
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
        self.post(NEW_LOOK);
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

/// Lives on the thread of the icon.
struct Icon {
    window: HWND,
    module: HINSTANCE,
    /// Windows' message that the taskbar has restarted.
    taskbar_created: u32,
    /// Whether the log already says that the icon is missing.
    told: Cell<bool>,
    shared: Arc<Shared>,
    events: Sender<Event>,
}

thread_local! {
    static ICON: std::cell::OnceCell<Icon> = const { std::cell::OnceCell::new() };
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
        ICON.with(|icon| {
            let new = Icon { window, module, taskbar_created, told: Cell::new(false), shared: shared.clone(), events };
            icon.get_or_init(|| new).add();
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
    let known = ICON.with(|icon| icon.get().is_some_and(|icon| icon.handle(message, wparam, lparam)));
    if known { LRESULT(0) } else { unsafe { DefWindowProcW(window, message, wparam, lparam) } }
}

impl Icon {
    /// Whether the message was meant for the icon.
    fn handle(&self, message: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
        match message {
            FROM_ICON => match lparam.0 as u32 & 0xffff {
                // A click, or Enter and Space.
                NIN_SELECT | NIN_KEYSELECT => self.send(Event::Open),
                // Two signed halves: screens left of or above the first one have negative places.
                WM_CONTEXTMENU => self.menu(wparam.0 as i16 as i32, (wparam.0 >> 16) as i16 as i32),
                _ => (),
            },
            NEW_LOOK if self.shared.added.load(Ordering::Acquire) => _ = self.tell(NIM_MODIFY, &self.data()),
            NEW_NOTICE => self.notify(),
            WM_TIMER if wparam.0 == RETRY => self.add(),
            WM_CLOSE => {
                self.tell(NIM_DELETE, &self.data());
                // SAFETY: ends the loop of this thread.
                unsafe { PostQuitMessage(0) };
            }
            _ if message == self.taskbar_created => self.add(),
            _ => return false,
        }
        true
    }

    fn send(&self, event: Event) {
        // Fails only while the application ends.
        _ = self.events.send(event);
    }

    fn tell(&self, what: NOTIFY_ICON_MESSAGE, data: &NOTIFYICONDATAW) -> bool {
        // SAFETY: `data` is complete, with its size.
        unsafe { Shell_NotifyIconW(what, data) }.as_bool()
    }

    fn data(&self) -> NOTIFYICONDATAW {
        // Until the first step of the application it is as good as connected.
        let look = self.shared.look.lock().unwrap().unwrap_or(Look::Connected);
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: FROM_ICON,
            ..Default::default()
        };
        // SAFETY: the icon is part of the executable. A shared one needs no cleaning up.
        let icon = unsafe {
            let (width, height) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
            LoadImageW(Some(self.module), PCWSTR(look.icon() as _), IMAGE_ICON, width, height, LR_SHARED)
        };
        match icon {
            Ok(icon) => data.hIcon = HICON(icon.0),
            Err(e) => log::error!("the picture of the tray icon cannot be loaded: {e}"),
        }
        write(&mut data.szTip, &look.tooltip());
        data
    }

    /// Tries again every second, because right after signing in the taskbar may not be there yet.
    fn add(&self) {
        let mut data = self.data();
        // Windows may have added it although it reported a failure; it refuses a second one.
        self.tell(NIM_DELETE, &data);
        let added = self.tell(NIM_ADD, &data);
        let problem = windows::core::Error::from_thread();
        self.shared.added.store(added, Ordering::Release);
        // SAFETY: the timer belongs to the window of this thread.
        unsafe {
            if added {
                data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                self.tell(NIM_SETVERSION, &data);
                _ = KillTimer(Some(self.window), RETRY);
            } else {
                SetTimer(Some(self.window), RETRY, RETRY_MS, None);
            }
        }
        if added && self.told.replace(false) {
            log::info!("tray icon added");
        } else if !added && !self.told.replace(true) {
            log::warn!("no tray icon yet: {problem}");
        }
    }

    /// Read again, because the user may also change it in Windows.
    fn switch_startup(&self) {
        if let Err(e) = Startup::new().and_then(|startup| startup.switch(!startup.is_on())) {
            self.shared.notices.lock().unwrap().push(format!("\"Start with Windows\" could not be changed: {e}"));
            self.notify();
        }
    }

    fn notify(&self) {
        for text in std::mem::take(&mut *self.shared.notices.lock().unwrap()) {
            let mut data = self.data();
            data.uFlags |= NIF_INFO;
            write(&mut data.szInfo, &text);
            if !self.tell(NIM_MODIFY, &data) {
                log::warn!("not shown: {text}");
            }
        }
    }

    fn menu(&self, x: i32, y: i32) {
        match self.choose(x, y) {
            Ok(OPEN) => self.send(Event::Open),
            Ok(EXIT) => self.send(Event::Exit),
            Ok(STARTUP) => {
                self.switch_startup();
                self.send(Event::Startup);
            }
            Ok(_) => (),
            Err(e) => log::error!("the menu of the tray icon cannot be opened: {e}"),
        }
    }

    /// The number of the chosen entry, or 0.
    fn choose(&self, x: i32, y: i32) -> windows::core::Result<usize> {
        // SAFETY: the menu lives until the end of this block, and its window belongs to this thread.
        unsafe {
            let startup = if Startup::new().is_ok_and(|startup| startup.is_on()) { MF_CHECKED } else { MF_UNCHECKED };
            let menu = CreatePopupMenu()?;
            let filled = (|| {
                AppendMenuW(menu, MF_STRING, OPEN, w!("Open"))?;
                SetMenuDefaultItem(menu, OPEN as u32, 0)?;
                AppendMenuW(menu, MF_STRING | startup, STARTUP, w!("Start with Windows"))?;
                AppendMenuW(menu, MF_SEPARATOR, 0, None)?;
                AppendMenuW(menu, MF_STRING, EXIT, w!("Exit"))
            })();
            // Without these two the menu would stay open after a click elsewhere (Microsoft's documentation).
            _ = SetForegroundWindow(self.window);
            let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN;
            let chosen = TrackPopupMenu(menu, flags, x, y, None, self.window, None);
            _ = PostMessageW(Some(self.window), WM_NULL, WPARAM(0), LPARAM(0));
            _ = DestroyMenu(menu);
            filled.map(|()| chosen.0 as usize)
        }
    }
}

const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY;
const OPEN: usize = 1;
const STARTUP: usize = 2;
const EXIT: usize = 3;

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
    }

    impl Fake {
        pub fn new() -> Self {
            Self { added: Cell::new(true), calls: RefCell::default() }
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
