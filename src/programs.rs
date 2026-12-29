//! The programs that play sound and the microphones, as the Windows volume mixer has them: the interface, Windows
//! and a fake for tests.

use crate::device_names::{application_device, enumerator, set_application_device};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, PROPERTYKEY, S_OK};
use windows::Win32::Graphics::Gdi::{
    BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, HBITMAP, ReleaseDC,
};
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::{
    AudioSessionDisconnectReason, AudioSessionState, AudioSessionStateActive, AudioSessionStateExpired, DEVICE_STATE,
    DEVICE_STATE_ACTIVE, EDataFlow, ERole, IAudioSessionControl, IAudioSessionControl2, IAudioSessionEvents,
    IAudioSessionEvents_Impl, IAudioSessionManager2, IAudioSessionNotification, IAudioSessionNotification_Impl,
    IMMDevice, IMMNotificationClient, IMMNotificationClient_Impl, ISimpleAudioVolume, eCapture, eMultimedia, eRender,
};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::{CLSCTX_ALL, CoIncrementMTAUsage, CoTaskMemFree, STGM_READ};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, EnumWindows, GetIconInfo, GetWindowTextLengthW, GetWindowThreadProcessId, HICON, ICONINFO,
    IsWindowVisible, PrivateExtractIconsW,
};
use windows::core::{BOOL, GUID, HSTRING, Interface as _, PCWSTR, PWSTR, Ref, Result, implement, w};

/// Windows' own sounds. No program has this file name.
pub const SYSTEM_SOUNDS: &str = "";

/// A program is known by its file name in small letters. Its folder may change with an update, as Discord's does.
// shortcut: programs with the same file name count as one, compare folders if users have such programs
pub fn key(file: &Path) -> String {
    file.file_name().unwrap_or_default().to_string_lossy().to_lowercase()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volume {
    /// From 0 to 1.
    pub level: f32,
    pub mute: bool,
}

/// A program with a window.
#[derive(Clone, Debug, PartialEq)]
pub struct Running {
    pub title: String,
    pub file: PathBuf,
}

/// One connection of a program to a playback device.
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub program: String,
    pub title: String,
    pub file: PathBuf,
    /// The id of the playback device.
    pub device: String,
    /// It plays right now.
    pub active: bool,
    pub volume: Volume,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Microphone {
    pub id: String,
    pub name: String,
    pub volume: Volume,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Listing {
    pub sessions: Vec<Session>,
    pub microphones: Vec<Microphone>,
    /// The device chosen for a program in Windows, if there is one.
    pub chosen: HashMap<String, String>,
    /// The device of all other programs.
    pub default: String,
}

/// What a volume belongs to.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    Program { program: String, device: String },
    Microphone(String),
}

pub trait Programs: Send + Sync {
    fn list(&self) -> std::result::Result<Listing, String>;
    /// Every program with a window, by `key`.
    fn running(&self) -> BTreeMap<String, Running>;
    /// The program's own icon as a BMP file.
    fn icon(&self, file: &Path) -> Option<Vec<u8>>;
    fn title(&self, file: &Path) -> String;
    fn set_volume(&self, item: &Item, volume: Volume) -> std::result::Result<(), String>;
    /// The loudest sample each of them has now, from 0 to 1, before its volume and mute.
    fn peaks(&self, items: &[Item]) -> Vec<f32>;
    /// The same for every active connection of every program. One with several connections to a device is there several times.
    fn sounds(&self) -> Vec<(Item, f32)>;
    /// Chooses the playback device of a program that has a session; `None` for the default device.
    fn route(&self, program: &str, device: Option<&str>) -> std::result::Result<(), String>;
    /// Set to true whenever something in the listing may have changed. Starts as true.
    fn changed(&self) -> &AtomicBool;
}

pub struct Windows {
    watcher: Watching,
    changed: Arc<AtomicBool>,
    held: Mutex<Held>,
    titles: Mutex<HashMap<PathBuf, String>>,
}

struct Watching {
    devices: IMMNotificationClient,
    created: IAudioSessionNotification,
    events: IAudioSessionEvents,
}

/// Windows reports changes only for what is held here.
#[derive(Default)]
struct Held {
    /// By device.
    managers: HashMap<String, IAudioSessionManager2>,
    /// By instance.
    sessions: HashMap<String, Known>,
    /// Of the microphones, by device.
    meters: HashMap<String, IAudioMeterInformation>,
}

struct Known {
    control: IAudioSessionControl2,
    meter: IAudioMeterInformation,
    active: bool,
    process: u32,
    program: String,
    title: String,
    file: PathBuf,
    device: String,
}

// SAFETY: these interfaces belong to the multithreaded apartment, which every thread that uses them shares.
unsafe impl Send for Held {}
unsafe impl Send for Watching {}
unsafe impl Sync for Watching {}

impl Windows {
    pub fn new() -> std::result::Result<Self, String> {
        let changed = Arc::new(AtomicBool::new(true));
        let watcher = Watching {
            devices: Watcher(changed.clone()).into(),
            created: Watcher(changed.clone()).into(),
            events: Watcher(changed.clone()).into(),
        };
        let start = || unsafe {
            // Lets every thread use COM for as long as the program runs.
            CoIncrementMTAUsage()?;
            let enumerator = enumerator()?;
            enumerator.RegisterEndpointNotificationCallback(&watcher.devices)?;
            // The notifications stop when this is dropped.
            std::mem::forget(enumerator);
            Ok(())
        };
        start().map_err(|e: windows::core::Error| e.message())?;
        Ok(Self { watcher, changed, held: Mutex::default(), titles: Mutex::default() })
    }
}

/// Windows calls this on its own threads and must not be kept waiting.
#[implement(IMMNotificationClient, IAudioSessionNotification, IAudioSessionEvents)]
struct Watcher(Arc<AtomicBool>);

impl Watcher {
    fn report(&self) -> Result<()> {
        self.0.store(true, Ordering::Release);
        Ok(())
    }
}

impl IMMNotificationClient_Impl for Watcher_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        self.report()
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        self.report()
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        self.report()
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> {
        self.report()
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        // Also the volume of a microphone.
        self.report()
    }
}

impl IAudioSessionNotification_Impl for Watcher_Impl {
    fn OnSessionCreated(&self, _: Ref<IAudioSessionControl>) -> Result<()> {
        self.report()
    }
}

impl IAudioSessionEvents_Impl for Watcher_Impl {
    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnSimpleVolumeChanged(&self, _: f32, _: BOOL, _: *const GUID) -> Result<()> {
        self.report()
    }
    fn OnChannelVolumeChanged(&self, _: u32, _: *const f32, _: u32, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnStateChanged(&self, _: AudioSessionState) -> Result<()> {
        self.report()
    }
    fn OnSessionDisconnected(&self, _: AudioSessionDisconnectReason) -> Result<()> {
        self.report()
    }
}

impl Programs for Windows {
    fn list(&self) -> std::result::Result<Listing, String> {
        self.read(&mut self.held.lock().unwrap()).map_err(|e| e.message())
    }

    fn running(&self) -> BTreeMap<String, Running> {
        let mut processes = HashSet::new();
        // SAFETY: EnumWindows calls `note` only before it returns, with the pointer to `processes`.
        unsafe {
            EnumWindows(Some(note), LPARAM(&raw mut processes as isize)).ok();
        }
        processes.remove(&std::process::id());
        let files = processes.into_iter().filter_map(file);
        files
            .map(|file| (key(&file), Running { title: self.title(&file), file }))
            .filter(|(key, _)| !SHELL.contains(&key.as_str()))
            .collect()
    }

    fn icon(&self, file: &Path) -> Option<Vec<u8>> {
        icon(file)
    }

    fn title(&self, file: &Path) -> String {
        let mut titles = self.titles.lock().unwrap();
        titles.entry(file.to_owned()).or_insert_with(|| description(file).unwrap_or_else(|| stem(file))).clone()
    }

    fn set_volume(&self, item: &Item, volume: Volume) -> std::result::Result<(), String> {
        let held = self.held.lock().unwrap();
        let level = volume.level.clamp(0.0, 1.0);
        let set = || unsafe {
            match item {
                Item::Microphone(id) => {
                    let endpoint = endpoint_volume(&enumerator()?.GetDevice(&HSTRING::from(id))?)?;
                    endpoint.SetMasterVolumeLevelScalar(level, std::ptr::null())?;
                    endpoint.SetMute(volume.mute, std::ptr::null())
                }
                Item::Program { program, device } => {
                    for session in held.sessions.values().filter(|s| (&s.program, &s.device) == (program, device)) {
                        let simple: ISimpleAudioVolume = session.control.cast()?;
                        simple.SetMasterVolume(level, std::ptr::null())?;
                        simple.SetMute(volume.mute, std::ptr::null())?;
                    }
                    Ok(())
                }
            }
        };
        set().map_err(|e: windows::core::Error| e.message())
    }

    fn peaks(&self, items: &[Item]) -> Vec<f32> {
        let held = self.held.lock().unwrap();
        let loudest = |item: &Item| match item {
            Item::Microphone(id) => held.meters.get(id).map_or(0.0, peak),
            Item::Program { program, device } => {
                let sessions = held.sessions.values().filter(|s| (&s.program, &s.device) == (program, device));
                sessions.map(|session| peak(&session.meter)).fold(0.0, f32::max)
            }
        };
        items.iter().map(loudest).collect()
    }

    fn sounds(&self) -> Vec<(Item, f32)> {
        let held = self.held.lock().unwrap();
        let sound = |s: &Known| {
            let item = Item::Program { program: s.program.clone(), device: s.device.clone() };
            (item, peak(&s.meter))
        };
        held.sessions.values().filter(|session| session.active).map(sound).collect()
    }

    fn route(&self, program: &str, device: Option<&str>) -> std::result::Result<(), String> {
        let held = self.held.lock().unwrap();
        let processes: HashSet<u32> =
            held.sessions.values().filter(|s| s.program == program).map(|s| s.process).collect();
        if processes.is_empty() {
            return Err("it has just been closed".into());
        }
        for process in processes {
            set_application_device(process, device).map_err(|e| e.message())?;
        }
        // Windows does not report this change if the program is silent.
        self.changed.store(true, Ordering::Release);
        Ok(())
    }

    fn changed(&self) -> &AtomicBool {
        &self.changed
    }
}

impl Windows {
    fn read(&self, held: &mut Held) -> Result<Listing> {
        let mut listing = Listing::default();
        let (mut devices, mut instances) = (HashSet::new(), HashSet::new());
        unsafe {
            let enumerator = enumerator()?;
            if let Ok(default) = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) {
                listing.default = owned(default.GetId()?);
            }
            let found = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            for i in 0..found.GetCount()? {
                let device = found.Item(i)?;
                let id = owned(device.GetId()?);
                // One device that cannot be read must not hide the others.
                if let Err(e) = self.read_sessions(&device, &id, held, &mut instances, &mut listing) {
                    log::warn!("the programs on a playback device cannot be read: {}", e.message());
                }
                devices.insert(id);
            }
            held.managers.retain(|id, manager| {
                let keep = devices.contains(id);
                if !keep {
                    manager.UnregisterSessionNotification(&self.watcher.created).ok();
                }
                keep
            });
            held.sessions.retain(|instance, session| {
                let keep = instances.contains(instance);
                if !keep {
                    session.control.UnregisterAudioSessionNotification(&self.watcher.events).ok();
                }
                keep
            });
            for session in held.sessions.values() {
                if session.program != SYSTEM_SOUNDS
                    && let Ok(Some(device)) = application_device(session.process)
                {
                    listing.chosen.insert(session.program.clone(), device);
                }
            }
            held.meters.clear();
            let found = enumerator.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
            for i in 0..found.GetCount()? {
                let device = found.Item(i)?;
                let Ok(volume) = endpoint_volume(&device) else { continue };
                let id = owned(device.GetId()?);
                if let Ok(meter) = device.Activate(CLSCTX_ALL, None) {
                    held.meters.insert(id.clone(), meter);
                }
                listing.microphones.push(Microphone {
                    id,
                    name: device.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_FriendlyName)?.to_string(),
                    volume: Volume { level: volume.GetMasterVolumeLevelScalar()?, mute: volume.GetMute()?.as_bool() },
                });
            }
        }
        listing.sessions.sort_by(|a, b| (&a.program, &a.device).cmp(&(&b.program, &b.device)));
        Ok(listing)
    }

    unsafe fn read_sessions(
        &self,
        device: &IMMDevice,
        id: &str,
        held: &mut Held,
        instances: &mut HashSet<String>,
        listing: &mut Listing,
    ) -> Result<()> {
        unsafe {
            if !held.managers.contains_key(id) {
                let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
                manager.RegisterSessionNotification(&self.watcher.created)?;
                held.managers.insert(id.to_owned(), manager);
            }
            // Windows reports new sessions only after they have been counted once.
            let found = held.managers[id].GetSessionEnumerator()?;
            for i in 0..found.GetCount()? {
                let control: IAudioSessionControl2 = found.GetSession(i)?.cast()?;
                let state = control.GetState()?;
                if state == AudioSessionStateExpired {
                    continue;
                }
                let instance = owned(control.GetSessionInstanceIdentifier()?);
                if !held.sessions.contains_key(&instance) {
                    let process = control.GetProcessId().unwrap_or(0);
                    let (program, title, file) = if control.IsSystemSoundsSession() == S_OK {
                        (SYSTEM_SOUNDS.to_owned(), "System sounds".to_owned(), PathBuf::new())
                    } else {
                        let Some(file) = file(process) else { continue };
                        (key(&file), self.title(&file), file)
                    };
                    control.RegisterAudioSessionNotification(&self.watcher.events)?;
                    let (meter, device) = (control.cast()?, id.to_owned());
                    let known =
                        Known { control: control.clone(), meter, active: false, process, program, title, file, device };
                    held.sessions.insert(instance.clone(), known);
                }
                let known = held.sessions.get_mut(&instance).unwrap();
                known.active = state == AudioSessionStateActive;
                let simple: ISimpleAudioVolume = control.cast()?;
                listing.sessions.push(Session {
                    program: known.program.clone(),
                    title: known.title.clone(),
                    file: known.file.clone(),
                    device: id.to_owned(),
                    active: known.active,
                    volume: Volume { level: simple.GetMasterVolume()?, mute: simple.GetMute()?.as_bool() },
                });
                instances.insert(instance);
            }
        }
        Ok(())
    }
}

/// Windows of Windows itself that hold no program the user knows.
const SHELL: [&str; 3] = ["applicationframehost.exe", "textinputhost.exe", "explorer.exe"];

/// Notes the process of a window the user can see.
unsafe extern "system" fn note(window: HWND, processes: LPARAM) -> BOOL {
    unsafe {
        if IsWindowVisible(window).as_bool() && GetWindowTextLengthW(window) > 0 {
            let mut process = 0;
            GetWindowThreadProcessId(window, Some(&mut process));
            (*(processes.0 as *mut HashSet<u32>)).insert(process);
        }
    }
    true.into()
}

unsafe fn endpoint_volume(device: &IMMDevice) -> Result<IAudioEndpointVolume> {
    unsafe { device.Activate(CLSCTX_ALL, None) }
}

/// Copies a text that Windows has allocated for the caller, and frees it.
unsafe fn owned(text: PWSTR) -> String {
    unsafe {
        let copy = text.to_string().unwrap_or_default();
        CoTaskMemFree(Some(text.as_ptr().cast()));
        copy
    }
}

/// The file of a running program.
fn file(process: u32) -> Option<PathBuf> {
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let read = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut length);
        CloseHandle(handle).ok();
        read.ok()?;
    }
    Some(String::from_utf16_lossy(&path[..length as usize]).into())
}

fn stem(file: &Path) -> String {
    file.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

/// What the maker of a program calls it, as in the Task Manager.
fn description(file: &Path) -> Option<String> {
    let file = HSTRING::from(file);
    unsafe {
        let mut data = vec![0u8; GetFileVersionInfoSizeW(&file, None) as usize];
        GetFileVersionInfoW(&file, None, data.len() as u32, data.as_mut_ptr().cast()).ok()?;
        let (mut value, mut length) = (std::ptr::null_mut(), 0);
        // The first language the file has.
        let languages = w!("\\VarFileInfo\\Translation");
        if !VerQueryValueW(data.as_ptr().cast(), languages, &mut value, &mut length).as_bool() || length < 4 {
            return None;
        }
        let [language, page] = value.cast::<[u16; 2]>().read_unaligned();
        let name = HSTRING::from(format!("\\StringFileInfo\\{language:04x}{page:04x}\\FileDescription"));
        if !VerQueryValueW(data.as_ptr().cast(), &name, &mut value, &mut length).as_bool() || length == 0 {
            return None;
        }
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(value.cast::<u16>(), length as usize));
        let text = text.trim_end_matches('\0').trim();
        (!text.is_empty()).then(|| text.to_owned())
    }
}

/// One that has just gone is silent.
fn peak(meter: &IAudioMeterInformation) -> f32 {
    unsafe { meter.GetPeakValue() }.unwrap_or(0.0)
}

const ICON_SIZE: usize = 32;

/// The first icon in a program's file.
fn icon(file: &Path) -> Option<Vec<u8>> {
    let mut path = [0u16; 260];
    let text = HSTRING::from(file);
    // One place stays 0, the end of the text.
    path[..259].get_mut(..text.len())?.copy_from_slice(&text);
    let size = ICON_SIZE as i32;
    unsafe {
        let mut icons = [HICON::default()];
        if PrivateExtractIconsW(&path, 0, size, size, Some(&mut icons), None, 0) != 1 || icons[0].is_invalid() {
            return None;
        }
        let mut parts = ICONINFO::default();
        let read = GetIconInfo(icons[0], &mut parts);
        DestroyIcon(icons[0]).ok();
        read.ok()?;
        let (color, mask) = (pixels(parts.hbmColor), pixels(parts.hbmMask));
        for part in [parts.hbmColor, parts.hbmMask] {
            let _ = DeleteObject(part.into());
        }
        let (mut color, mask) = (color?, mask?);
        // Old icons have no transparency of their own, but a mask that is white where nothing is.
        if color.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 0) {
            let pixels = color.as_chunks_mut::<4>().0.iter_mut();
            pixels.zip(mask.as_chunks::<4>().0).for_each(|(pixel, mask)| pixel[3] = !mask[0]);
        }
        Some(bitmap(&color))
    }
}

/// Four bytes for each pixel: blue, green, red and how opaque it is, from the bottom line up.
unsafe fn pixels(image: HBITMAP) -> Option<Vec<u8>> {
    let mut data = vec![0u8; ICON_SIZE * ICON_SIZE * 4];
    let header = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: ICON_SIZE as i32,
        biHeight: ICON_SIZE as i32,
        biPlanes: 1,
        biBitCount: 32,
        ..Default::default()
    };
    let mut info = BITMAPINFO { bmiHeader: header, ..Default::default() };
    let lines = unsafe {
        let screen = GetDC(None);
        let to = Some(data.as_mut_ptr().cast());
        let lines = GetDIBits(screen, image, 0, ICON_SIZE as u32, to, &mut info, DIB_RGB_COLORS);
        ReleaseDC(None, screen);
        lines
    };
    (lines == ICON_SIZE as i32).then_some(data)
}

/// A BMP file with transparency.
fn bitmap(pixels: &[u8]) -> Vec<u8> {
    const FILE_HEADER: u32 = 14;
    const HEADER: u32 = 108;
    let size = ICON_SIZE as u32;
    let mut file = b"BM".to_vec();
    let mut add = |numbers: &[u32]| numbers.iter().for_each(|number| file.extend(number.to_le_bytes()));
    add(&[FILE_HEADER + HEADER + pixels.len() as u32, 0, FILE_HEADER + HEADER]);
    // One plane of 32 bits, described by the masks for red, green, blue and opacity.
    add(&[HEADER, size, size, 1 | 32 << 16, 3, pixels.len() as u32, 0, 0, 0, 0]);
    add(&[0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000]);
    // "sRGB", and 48 bytes that do not matter then.
    add(&[0x7352_4742]);
    add(&[0; 12]);
    file.extend(pixels);
    file
}

#[cfg(test)]
pub mod fake {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[derive(Default)]
    pub struct Fake {
        pub listing: Mutex<Listing>,
        pub running: Mutex<BTreeMap<String, Running>>,
        /// Every accepted change.
        pub writes: Mutex<Vec<String>>,
        /// If set, every change fails with this reason.
        pub refuse: Mutex<Option<String>>,
        /// Programs that choose their device themselves.
        pub stubborn: Mutex<HashSet<String>>,
        /// The rest is silent.
        pub peaks: Mutex<HashMap<Item, f32>>,
        /// How often the peaks were read.
        pub peak_reads: AtomicUsize,
        pub changed: AtomicBool,
    }

    impl Fake {
        /// `(program, device, active)`, all at full volume. The default device is that of strip 6.
        pub fn new(sessions: &[(&str, &str, bool)]) -> Self {
            let this = Self { changed: AtomicBool::new(true), ..Self::default() };
            this.listing.lock().unwrap().default = "Strip(5)".into();
            sessions.iter().for_each(|(program, device, active)| this.open(program, device, *active));
            this
        }

        /// A program opens a session.
        pub fn open(&self, program: &str, device: &str, active: bool) {
            let volume = Volume { level: 1.0, mute: false };
            let title = if program == SYSTEM_SOUNDS { "System sounds".into() } else { stem(Path::new(program)) };
            let file = program.into();
            let session = Session { program: program.into(), title, file, device: device.into(), active, volume };
            self.change(|listing| listing.sessions.push(session));
        }

        /// Something changes in Windows.
        pub fn change(&self, change: impl FnOnce(&mut Listing)) {
            change(&mut self.listing.lock().unwrap());
            self.changed.store(true, Ordering::Release);
        }

        pub fn take_writes(&self) -> Vec<String> {
            std::mem::take(&mut self.writes.lock().unwrap())
        }

        fn write(&self, text: String) -> std::result::Result<(), String> {
            if let Some(reason) = self.refuse.lock().unwrap().clone() {
                return Err(reason);
            }
            self.writes.lock().unwrap().push(text);
            Ok(())
        }
    }

    impl Programs for Fake {
        fn list(&self) -> std::result::Result<Listing, String> {
            Ok(self.listing.lock().unwrap().clone())
        }

        fn running(&self) -> BTreeMap<String, Running> {
            self.running.lock().unwrap().clone()
        }

        fn icon(&self, file: &Path) -> Option<Vec<u8>> {
            icon(file)
        }

        fn title(&self, file: &Path) -> String {
            stem(file)
        }

        fn set_volume(&self, item: &Item, volume: Volume) -> std::result::Result<(), String> {
            let what = match item {
                Item::Program { program, device } => format!("{program} on {device}"),
                Item::Microphone(id) => id.clone(),
            };
            let muted = if volume.mute { ", muted" } else { "" };
            self.write(format!("{what}: {:.0}%{muted}", volume.level * 100.))?;
            self.change(|listing| match item {
                Item::Program { program, device } => listing
                    .sessions
                    .iter_mut()
                    .filter(|s| (&s.program, &s.device) == (program, device))
                    .for_each(|s| s.volume = volume),
                Item::Microphone(id) => {
                    listing.microphones.iter_mut().filter(|m| m.id == *id).for_each(|m| m.volume = volume);
                }
            });
            Ok(())
        }

        fn peaks(&self, items: &[Item]) -> Vec<f32> {
            self.peak_reads.fetch_add(1, Ordering::Relaxed);
            let peaks = self.peaks.lock().unwrap();
            items.iter().map(|item| peaks.get(item).copied().unwrap_or(0.0)).collect()
        }

        fn sounds(&self) -> Vec<(Item, f32)> {
            self.peak_reads.fetch_add(1, Ordering::Relaxed);
            self.peaks.lock().unwrap().clone().into_iter().collect()
        }

        fn route(&self, program: &str, device: Option<&str>) -> std::result::Result<(), String> {
            self.write(format!("{program} → {}", device.unwrap_or("default")))?;
            let stubborn = self.stubborn.lock().unwrap().contains(program);
            self.change(|listing| {
                match device {
                    Some(device) => listing.chosen.insert(program.into(), device.into()),
                    None => listing.chosen.remove(program),
                };
                let device = device.map_or(listing.default.clone(), str::to_owned);
                if !stubborn {
                    let sessions = listing.sessions.iter_mut();
                    sessions.filter(|s| s.program == program).for_each(|s| s.device = device.clone());
                }
            });
            Ok(())
        }

        fn changed(&self) -> &AtomicBool {
            &self.changed
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_has_its_own_icon() {
        let folder = PathBuf::from(std::env::var_os("WINDIR").unwrap());
        let file = icon(&folder.join("explorer.exe")).unwrap();
        let pixels = &file[14 + 108..];
        assert_eq!((pixels.len(), &file[..2]), (ICON_SIZE * ICON_SIZE * 4, &b"BM"[..]));
        let opaque = pixels.as_chunks::<4>().0.iter().filter(|pixel| pixel[3] == 255).count();
        assert!((1..ICON_SIZE * ICON_SIZE).contains(&opaque), "{opaque}");
        for wrong in [folder.join("win.ini"), folder.join("missing.exe"), "x".repeat(300).into()] {
            assert_eq!(icon(&wrong), None);
        }
    }
}

/// These use the real Windows. Run one with `cargo test NAME -- --ignored --nocapture`.
#[cfg(test)]
mod live {
    use super::*;

    #[test]
    #[ignore = "needs audio devices; only reads"]
    fn live_programs() {
        let windows = Windows::new().unwrap();
        let start = std::time::Instant::now();
        let first = windows.list().unwrap();
        println!("first {:?}", start.elapsed());
        let start = std::time::Instant::now();
        let listing = windows.list().unwrap();
        println!("again {:?}, {} sessions", start.elapsed(), listing.sessions.len());
        assert_eq!(first.sessions.len(), listing.sessions.len());
        let programs: BTreeMap<_, _> = listing.sessions.iter().map(|s| (&s.program, &s.title)).collect();
        println!("programs {programs:?}");
        for session in listing.sessions.iter().filter(|s| s.active) {
            println!("plays: {} on {} {:?}", session.program, session.device, session.volume);
        }
        println!("chosen {:?}, default {}", listing.chosen, listing.default);
        listing.microphones.iter().for_each(|m| println!("{} {:?}", m.name, m.volume));
        println!("running {:?}", windows.running());
        let programs = listing.sessions.iter().filter(|s| s.active).map(|s| (s.program.clone(), s.device.clone()));
        let programs = programs.map(|(program, device)| Item::Program { program, device });
        let items: Vec<Item> =
            programs.chain(listing.microphones.iter().map(|m| Item::Microphone(m.id.clone()))).collect();
        let (mut loudest, start) = (vec![0.0; items.len()], std::time::Instant::now());
        for _ in 0..100 {
            loudest = windows.peaks(&items).into_iter().zip(loudest).map(|(a, b)| f32::max(a, b)).collect();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let reading = start.elapsed().saturating_sub(std::time::Duration::from_secs(2)) / 100;
        println!("peaks {:?}", items.iter().zip(loudest).collect::<Vec<_>>());
        println!("at most {reading:?} for each reading of {} peaks", items.len());
        let start = std::time::Instant::now();
        let count = (0..100).map(|_| windows.sounds().len()).max();
        println!("{:?} for all {count:?} connections", start.elapsed() / 100);
    }
}
