//! Voicemeeter's Remote API: the interface, the real DLL and a fake for tests.
//! What may be read and written: contracts/external-interfaces.md.

use serde::{Deserialize, Serialize};
use std::ffi::{CString, c_char, c_void};
use std::path::PathBuf;
use std::sync::RwLock;
use windows::Win32::Foundation::{ERROR_SUCCESS, HMODULE};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW};
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::core::{HSTRING, PCSTR, s, w};

/// A negative result of the Remote API.
pub type Code = i32;

pub const POTATO: i32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Mme = 1,
    Wdm = 3,
    Ks = 4,
    Asio = 5,
}

impl Kind {
    /// The end of the parameter that selects such a device, as in `Bus[0].device.wdm`.
    pub fn parameter(self) -> &'static str {
        match self {
            Self::Mme => "mme",
            Self::Wdm => "wdm",
            Self::Ks => "ks",
            Self::Asio => "asio",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Output {
    pub name: String,
    pub kind: Kind,
}

/// Why there is no `Remote`. Both need a restart, because login may happen only once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectError {
    NotInstalled,
    Refused(Code),
}

/// Everything except `outputs` and `inputs` must be called from one thread.
/// Where to measure, with the numbers of the Remote API.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stage {
    /// A strip before its fader and mute.
    Input = 0,
    /// A bus.
    Output = 3,
}

pub trait Remote: Send + Sync {
    /// When another program logs out, Voicemeeter accepts the writes of this one but ignores them. A new login
    /// ends that. It takes a quarter of a second.
    fn reconnect(&self) -> Result<(), Code>;
    /// Whether anything changed since the last call.
    fn dirty(&self) -> Result<bool, Code>;
    fn edition(&self) -> Result<i32, Code>;
    fn get(&self, parameter: &str) -> Result<f32, Code>;
    fn get_text(&self, parameter: &str) -> Result<String, Code>;
    fn set(&self, parameter: &str, value: f32) -> Result<(), Code>;
    fn set_text(&self, parameter: &str, value: &str) -> Result<(), Code>;
    /// How loud one channel is right now, 1.0 being 0 dB. Call it from one thread only.
    fn level(&self, stage: Stage, channel: usize) -> Result<f32, Code>;
    /// Slow (about 80 ms); call it in the background.
    fn outputs(&self) -> Vec<Output>;
    /// The devices a hardware strip can listen to. As slow.
    fn inputs(&self) -> Vec<Output>;
}

type Plain = unsafe extern "system" fn() -> i32;
type ReadLong = unsafe extern "system" fn(*mut i32) -> i32;
type GetFloat = unsafe extern "system" fn(*const c_char, *mut f32) -> i32;
type GetText = unsafe extern "system" fn(*const c_char, *mut u16) -> i32;
type SetFloat = unsafe extern "system" fn(*const c_char, f32) -> i32;
type SetText = unsafe extern "system" fn(*const c_char, *const u16) -> i32;
type GetLevel = unsafe extern "system" fn(i32, i32, *mut f32) -> i32;
type DeviceDesc = unsafe extern "system" fn(i32, *mut i32, *mut u16, *mut u16) -> i32;

pub struct Dll {
    /// Locked for writing while logged out, because `outputs` runs on another thread.
    logged_in: RwLock<()>,
    login: Plain,
    logout: Plain,
    dirty: Plain,
    edition: ReadLong,
    get: GetFloat,
    get_text: GetText,
    set: SetFloat,
    set_text: SetText,
    level: GetLevel,
    output_count: Plain,
    output: DeviceDesc,
    input_count: Plain,
    input: DeviceDesc,
}

impl Dll {
    pub fn connect() -> Result<Self, ConnectError> {
        let path = dll_path().ok_or(ConnectError::NotInstalled)?;
        unsafe {
            let dll = LoadLibraryExW(&HSTRING::from(path.as_path()), None, LOAD_WITH_ALTERED_SEARCH_PATH)
                .map_err(|_| ConnectError::NotInstalled)?;
            let this = Self {
                logged_in: RwLock::new(()),
                login: function(dll, s!("VBVMR_Login"))?,
                logout: function(dll, s!("VBVMR_Logout"))?,
                dirty: function(dll, s!("VBVMR_IsParametersDirty"))?,
                edition: function(dll, s!("VBVMR_GetVoicemeeterType"))?,
                get: function(dll, s!("VBVMR_GetParameterFloat"))?,
                get_text: function(dll, s!("VBVMR_GetParameterStringW"))?,
                set: function(dll, s!("VBVMR_SetParameterFloat"))?,
                set_text: function(dll, s!("VBVMR_SetParameterStringW"))?,
                level: function(dll, s!("VBVMR_GetLevel"))?,
                output_count: function(dll, s!("VBVMR_Output_GetDeviceNumber"))?,
                output: function(dll, s!("VBVMR_Output_GetDeviceDescW"))?,
                input_count: function(dll, s!("VBVMR_Input_GetDeviceNumber"))?,
                input: function(dll, s!("VBVMR_Input_GetDeviceDescW"))?,
            };
            // Without a login there is nothing to log out of, so `this` must not be dropped.
            let this = std::mem::ManuallyDrop::new(this);
            match (this.login)() {
                code if code < 0 => Err(ConnectError::Refused(code)),
                _ => Ok(std::mem::ManuallyDrop::into_inner(this)),
            }
        }
    }
}

impl Drop for Dll {
    fn drop(&mut self) {
        unsafe { (self.logout)() };
    }
}

/// `T` must be the function's type in VoicemeeterRemote.h.
unsafe fn function<T: Copy>(dll: HMODULE, name: PCSTR) -> Result<T, ConnectError> {
    const { assert!(size_of::<T>() == size_of::<*const c_void>()) };
    let address = unsafe { GetProcAddress(dll, name) }.ok_or(ConnectError::NotInstalled)?;
    Ok(unsafe { std::mem::transmute_copy(&address) })
}

fn dll_path() -> Option<PathBuf> {
    installed("VoicemeeterRemote64.dll")
}

/// A file of Voicemeeter. They are next to its uninstaller.
pub fn installed(file: &str) -> Option<PathBuf> {
    let mut text = [0u16; 1024];
    let mut bytes = size_of_val(&text) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\VB:Voicemeeter {17359A74-1236-5467}"),
            w!("UninstallString"),
            RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    if result != ERROR_SUCCESS {
        return None;
    }
    let path = PathBuf::from(until_zero(&text).trim_matches('"')).with_file_name(file);
    path.is_file().then_some(path)
}

fn until_zero(text: &[u16]) -> String {
    String::from_utf16_lossy(text.split(|c| *c == 0).next().unwrap_or_default())
}

fn check(code: i32) -> Result<i32, Code> {
    if code < 0 { Err(code) } else { Ok(code) }
}

fn ansi(parameter: &str) -> CString {
    CString::new(parameter).expect("parameter names contain no zero")
}

impl Remote for Dll {
    fn reconnect(&self) -> Result<(), Code> {
        let _logged_out = self.logged_in.write().unwrap();
        unsafe { (self.logout)() };
        check(unsafe { (self.login)() }).map(drop)
    }

    fn dirty(&self) -> Result<bool, Code> {
        check(unsafe { (self.dirty)() }).map(|r| r != 0)
    }

    fn edition(&self) -> Result<i32, Code> {
        let mut edition = 0;
        check(unsafe { (self.edition)(&mut edition) }).map(|_| edition)
    }

    fn get(&self, parameter: &str) -> Result<f32, Code> {
        let mut value = 0.0;
        check(unsafe { (self.get)(ansi(parameter).as_ptr(), &mut value) }).map(|_| value)
    }

    fn level(&self, stage: Stage, channel: usize) -> Result<f32, Code> {
        let mut value = 0.0;
        check(unsafe { (self.level)(stage as i32, channel as i32, &mut value) }).map(|_| value)
    }

    fn get_text(&self, parameter: &str) -> Result<String, Code> {
        // The header asks for 512 characters.
        let mut text = [0u16; 1024];
        check(unsafe { (self.get_text)(ansi(parameter).as_ptr(), text.as_mut_ptr()) }).map(|_| until_zero(&text))
    }

    fn set(&self, parameter: &str, value: f32) -> Result<(), Code> {
        check(unsafe { (self.set)(ansi(parameter).as_ptr(), value) }).map(drop)
    }

    fn set_text(&self, parameter: &str, value: &str) -> Result<(), Code> {
        let value = HSTRING::from(value);
        check(unsafe { (self.set_text)(ansi(parameter).as_ptr(), value.as_ptr()) }).map(drop)
    }

    fn outputs(&self) -> Vec<Output> {
        self.devices(self.output_count, self.output)
    }

    fn inputs(&self) -> Vec<Output> {
        self.devices(self.input_count, self.input)
    }
}

impl Dll {
    fn devices(&self, count: Plain, device: DeviceDesc) -> Vec<Output> {
        let _logged_in = self.logged_in.read().unwrap();
        let count = unsafe { count() };
        (0..count)
            .filter_map(|i| {
                let (mut kind, mut name, mut hardware) = (0, [0u16; 1024], [0u16; 1024]);
                let result = unsafe { device(i, &mut kind, name.as_mut_ptr(), hardware.as_mut_ptr()) };
                let kind = match kind {
                    1 => Kind::Mme,
                    3 => Kind::Wdm,
                    4 => Kind::Ks,
                    5 => Kind::Asio,
                    _ => return None,
                };
                (result == 0).then(|| Output { name: until_zero(&name), kind })
            })
            .collect()
    }
}

#[cfg(test)]
pub mod fake {
    use super::*;
    use crate::fx::{self, Type};
    use crate::mixer::Line;
    use std::collections::{HashMap, HashSet};
    use std::sync::{Mutex, MutexGuard};

    /// Voicemeeter Potato without Voicemeeter. As in the real one, a write shows up a little
    /// later: at the next `tick`.
    pub struct Fake(Mutex<State>);

    pub struct State {
        pub numbers: HashMap<String, f32>,
        pub texts: HashMap<String, String>,
        /// What each channel plays; silence if missing.
        pub levels: HashMap<(Stage, usize), f32>,
        pub level_reads: usize,
        pub outputs: Vec<Output>,
        pub inputs: Vec<Output>,
        pub edition: i32,
        pub online: bool,
        /// Every accepted write, as `parameter=value`.
        pub writes: Vec<String>,
        /// Parameters whose writes fail with -1.
        pub refuse: HashSet<String>,
        /// Parameters whose writes are accepted but have no effect.
        pub ignore: HashSet<String>,
        /// Another program has left: writes are accepted but have no effect until `reconnect`.
        pub deaf: bool,
        pub reconnects: usize,
        /// Makes `reconnect` fail.
        pub refuse_login: bool,
        /// Parameters that cannot be read.
        pub unreadable: HashSet<String>,
        pub longest_name: usize,
        pub dirty: bool,
        waiting: Vec<(String, Written)>,
        fades: HashMap<String, (f32, f32)>,
        /// What the last `Command.Save` has saved.
        saved: (HashMap<String, f32>, HashMap<String, String>),
    }

    enum Written {
        Number(f32),
        Text(String),
    }

    impl Fake {
        pub fn potato() -> Self {
            let (mut numbers, mut texts) = (HashMap::new(), HashMap::new());
            for i in 0..8 {
                texts.insert(format!("Strip[{i}].Label"), String::new());
                texts.insert(format!("Bus[{i}].Label"), String::new());
                numbers.insert(format!("Strip[{i}].Mute"), 0.0);
                numbers.insert(format!("Bus[{i}].Mute"), 0.0);
                numbers.insert(format!("Bus[{i}].Gain"), 0.0);
                for (j, bus) in ["A1", "A2", "A3", "A4", "A5", "B1", "B2", "B3"].iter().enumerate() {
                    numbers.insert(format!("Strip[{i}].{bus}"), 0.0);
                    numbers.insert(format!("Strip[{i}].GainLayer[{j}]"), 0.0);
                }
                if i < 5 {
                    texts.insert(format!("Bus[{i}].device.name"), String::new());
                    numbers.insert(format!("Bus[{i}].device.type"), 0.0);
                    texts.insert(format!("Strip[{i}].device.name"), String::new());
                    numbers.insert(format!("Strip[{i}].device.type"), 0.0);
                    numbers.insert(format!("Strip[{i}].VAIO"), 1.0);
                    numbers.insert(format!("Bus[{i}].VAIO"), 1.0);
                }
            }
            numbers.extend((0..10).map(|i| (format!("patch.asio[{i}]"), 0.0)));
            for (line, kind) in Line::all().flat_map(|line| Type::ALL.map(|kind| (line, kind))) {
                if kind.fits(line) {
                    let values = fx::tests::neutral(kind, line);
                    numbers.extend(values.into_iter().map(|(name, value)| (fx::parameter(line, &name), value)));
                }
            }
            for bus in 0..8 {
                numbers.insert(format!("Bus[{bus}].ReturnReverb"), 0.0);
                numbers.insert(format!("Bus[{bus}].ReturnDelay"), 0.0);
            }
            Self(Mutex::new(State {
                numbers,
                texts,
                levels: HashMap::new(),
                level_reads: 0,
                outputs: Vec::new(),
                inputs: Vec::new(),
                edition: POTATO,
                online: true,
                writes: Vec::new(),
                refuse: HashSet::new(),
                ignore: HashSet::new(),
                deaf: false,
                reconnects: 0,
                refuse_login: false,
                unreadable: HashSet::new(),
                longest_name: usize::MAX,
                dirty: true,
                waiting: Vec::new(),
                fades: HashMap::new(),
                saved: Default::default(),
            }))
        }

        pub fn state(&self) -> MutexGuard<'_, State> {
            self.0.lock().unwrap()
        }

        /// A change made in Voicemeeter's own window.
        pub fn put(&self, parameter: &str, value: f32) {
            let mut s = self.state();
            *s.numbers.get_mut(parameter).unwrap() = value;
            s.dirty = true;
        }

        pub fn put_text(&self, parameter: &str, value: &str) {
            let mut s = self.state();
            *s.texts.get_mut(parameter).unwrap() = value.into();
            s.dirty = true;
        }

        pub fn number(&self, parameter: &str) -> f32 {
            self.state().numbers[parameter]
        }

        pub fn text(&self, parameter: &str) -> String {
            self.state().texts[parameter].clone()
        }

        /// The writes since the last call.
        pub fn take_writes(&self) -> Vec<String> {
            std::mem::take(&mut self.state().writes)
        }

        /// Voicemeeter starts, with other settings than it had when it was closed.
        pub fn start(&self) {
            self.put_text("Strip[0].Label", "Old");
            self.put("Strip[3].Mute", 0.0);
            self.state().online = true;
        }

        /// The commands act at once.
        fn command(s: &mut State, command: &str, value: &Written) {
            match (command, value) {
                ("Command.Shutdown", _) => s.online = false,
                ("Command.Save", Written::Text(file)) => {
                    s.saved = (s.numbers.clone(), s.texts.clone());
                    let mut lines: Vec<_> = s.numbers.iter().map(|entry| format!("{entry:?}")).collect();
                    lines.extend(s.texts.iter().map(|entry| format!("{entry:?}")));
                    lines.sort();
                    std::fs::write(file, lines.join("\n") + "</VBAudioVoicemeeterSettings>\n").unwrap();
                }
                ("Command.Load", _) => {
                    (s.numbers, s.texts) = s.saved.clone();
                    s.dirty = true;
                }
                _ => {}
            }
        }

        /// Lets `ms` pass: carries out waiting writes, then moves running fades.
        pub fn tick(&self, ms: u32) {
            let mut guard = self.state();
            let s = &mut *guard;
            for (parameter, value) in std::mem::take(&mut s.waiting) {
                s.dirty = true;
                if s.ignore.contains(&parameter) {
                    continue;
                }
                match value {
                    Written::Number(value) => {
                        s.fades.remove(&parameter);
                        for (parameter, value) in Self::effect(s, &parameter, value) {
                            s.numbers.insert(parameter, value);
                        }
                        s.numbers.insert(parameter, value);
                    }
                    Written::Text(text) => match parameter.rsplit_once('.').unwrap() {
                        (bus, "FadeTo") => {
                            let (db, time) = text.trim_matches(['(', ')']).split_once(',').unwrap();
                            s.fades.insert(
                                format!("{bus}.Gain"),
                                (db.trim().parse().unwrap(), time.trim().parse().unwrap()),
                            );
                        }
                        (device, kind @ ("wdm" | "ks" | "mme" | "asio")) => {
                            let kinds = [Kind::Mme, Kind::Wdm, Kind::Ks, Kind::Asio];
                            let kind = kinds.into_iter().find(|k| k.parameter() == kind).unwrap();
                            s.numbers.insert(format!("{device}.type"), kind as u8 as f32);
                            s.texts.insert(format!("{device}.name"), text);
                        }
                        _ => {
                            let text = text.chars().take(s.longest_name).collect();
                            s.texts.insert(parameter, text);
                        }
                    },
                }
            }
            let ms = ms as f32;
            for (parameter, (target, left)) in &mut s.fades {
                let value = s.numbers.get_mut(parameter).unwrap();
                *value += (*target - *value) * (ms / left.max(ms));
                *left -= ms;
                s.dirty = true;
            }
            s.fades.retain(|_, (_, left)| *left > 0.0);
        }

        /// What else changes with this one, and the value itself if it is limited. See research.md of spec 003.
        fn effect(s: &State, parameter: &str, value: f32) -> Vec<(String, f32)> {
            let line = Line::all().find(|line| parameter.starts_with(&line.parameter()));
            let Some((line, (_, name))) = line.zip(parameter.split_once("].")) else { return Vec::new() };
            let mut others = match name {
                "Comp" | "Gate" if s.numbers[parameter] != value => {
                    let kind = if name == "Comp" { Type::Compressor } else { Type::NoiseGate };
                    fx::details(kind, value)
                }
                "Denoiser" => [(fx::PITCH_ON.into(), 0.0)].into(),
                _ => return Vec::new(),
            };
            others.insert(name.into(), fx::limit(line, name, value));
            others.into_iter().map(|(name, value)| (fx::parameter(line, &name), value)).collect()
        }

        fn write(&self, parameter: &str, shown: String, value: Written) -> Result<(), Code> {
            let mut s = self.state();
            if !s.online {
                return Err(-2);
            }
            if s.refuse.contains(parameter) {
                return Err(-1);
            }
            s.writes.push(format!("{parameter}={shown}"));
            if parameter.starts_with("Command.") {
                if !s.deaf {
                    Self::command(&mut s, parameter, &value);
                }
                return Ok(());
            }
            if !s.deaf {
                s.waiting.push((parameter.into(), value));
            }
            Ok(())
        }
    }

    impl Remote for Fake {
        fn reconnect(&self) -> Result<(), Code> {
            let mut s = self.state();
            if s.refuse_login {
                return Err(-1);
            }
            s.reconnects += 1;
            s.deaf = false;
            Ok(())
        }

        fn dirty(&self) -> Result<bool, Code> {
            let mut s = self.state();
            if s.online { Ok(std::mem::take(&mut s.dirty)) } else { Err(-2) }
        }

        fn edition(&self) -> Result<i32, Code> {
            Ok(self.state().edition)
        }

        fn get(&self, parameter: &str) -> Result<f32, Code> {
            let s = self.state();
            if s.unreadable.contains(parameter) {
                return Err(-1);
            }
            s.numbers.get(parameter).copied().ok_or(-3)
        }

        fn level(&self, stage: Stage, channel: usize) -> Result<f32, Code> {
            let mut s = self.state();
            s.level_reads += 1;
            Ok(s.levels.get(&(stage, channel)).copied().unwrap_or(0.0))
        }

        fn get_text(&self, parameter: &str) -> Result<String, Code> {
            self.state().texts.get(parameter).cloned().ok_or(-3)
        }

        fn set(&self, parameter: &str, value: f32) -> Result<(), Code> {
            self.write(parameter, value.to_string(), Written::Number(value))
        }

        fn set_text(&self, parameter: &str, value: &str) -> Result<(), Code> {
            self.write(parameter, value.into(), Written::Text(value.into()))
        }

        fn outputs(&self) -> Vec<Output> {
            self.state().outputs.clone()
        }

        fn inputs(&self) -> Vec<Output> {
            self.state().inputs.clone()
        }
    }
}

/// These need Voicemeeter Potato. Run one with `cargo test NAME -- --ignored --nocapture`.
#[cfg(test)]
mod live {
    use super::*;
    use std::thread::sleep;
    use std::time::Duration;

    fn connect() -> Dll {
        let remote = Dll::connect().unwrap();
        sleep(Duration::from_millis(300));
        remote.dirty().unwrap();
        assert_eq!(remote.edition(), Ok(POTATO));
        remote
    }

    /// Listens for five seconds; changes nothing.
    #[test]
    #[ignore = "needs Voicemeeter; only reads"]
    fn live_levels() {
        let remote = connect();
        let mut loudest = std::collections::BTreeMap::new();
        let mut changes = 0;
        let mut last = Vec::new();
        let mut spent = Duration::ZERO;
        for _ in 0..250 {
            let start = std::time::Instant::now();
            let mut now = Vec::new();
            for (stage, name, count) in [(0, "pre", 34), (1, "post", 34), (2, "mute", 34), (3, "out", 64)] {
                for channel in 0..count {
                    let mut value = 0.0;
                    let code = unsafe { (remote.level)(stage, channel, &mut value) };
                    now.push(value);
                    let top = loudest.entry((name, channel)).or_insert((code, 0f32));
                    *top = (top.0.min(code), top.1.max(value));
                }
            }
            spent += start.elapsed();
            changes += (now != last) as u32;
            last = now;
            sleep(Duration::from_millis(20));
        }
        println!("166 reads take {:?}, {changes} of 250 rounds differ", spent / 250);
        for ((name, channel), (code, value)) in loudest {
            if code != 0 || value > 0.0 {
                println!("{name} {channel}: code {code}, {:.1} dB", 20.0 * value.log10());
            }
        }
        let gains: Vec<_> = (0..8).map(|i| remote.get(&format!("Bus[{i}].Gain")).unwrap()).collect();
        println!("bus gains {gains:?}");
        for i in 0..8 {
            let layers: Vec<_> = (0..8).map(|j| remote.get(&format!("Strip[{i}].GainLayer[{j}]")).unwrap()).collect();
            println!("strip {i}: mute {:?}, layers {layers:?}", remote.get(&format!("Strip[{i}].Mute")));
        }
    }

    #[test]
    #[ignore = "needs Voicemeeter; only reads"]
    fn live_read() {
        let remote = connect();
        for i in 0..8 {
            println!("{:?} {:?}", remote.get_text(&format!("Strip[{i}].Label")), remote.get(&format!("Strip[{i}].A1")));
        }
        println!("{:?} {:?}", remote.get_text("Bus[0].device.name"), remote.outputs());
        for i in 0..5 {
            let device = format!("Strip[{i}].device");
            println!("{:?} {:?}", remote.get_text(&format!("{device}.name")), remote.get(&format!("{device}.type")));
        }
        println!("{:?}", remote.inputs());
        assert_eq!(remote.get("Strip[0].Nonsense"), Err(-3));
    }

    /// T008: does one level per bus move alone? Changes "Input 3" towards A5 by 1 dB for a second.
    #[test]
    #[ignore = "ASK FIRST: changes a level in Voicemeeter and restores it"]
    fn ask_first_one_level_moves_alone() {
        const PARAMETER: &str = "Strip[2].GainLayer[4]";
        struct Restore<'a>(&'a Dll, f32);
        impl Drop for Restore<'_> {
            fn drop(&mut self) {
                println!("restored to {}: {:?}", self.1, self.0.set(PARAMETER, self.1));
                sleep(Duration::from_millis(300));
                println!("now {:?}", (self.0.dirty(), self.0.get(PARAMETER)));
            }
        }
        let remote = connect();
        let read = || {
            let _ = remote.dirty();
            let layers: Vec<_> = (0..8).map(|j| remote.get(&format!("Strip[2].GainLayer[{j}]")).unwrap()).collect();
            (layers, remote.get("Strip[2].Gain").unwrap())
        };
        for bus in ["A1", "A2", "A3", "A4", "A5", "B1", "B2", "B3"] {
            assert_eq!(remote.get(&format!("Strip[2].{bus}")), Ok(0.0), "the strip is in use");
        }
        let (before, gain) = read();
        println!("before {before:?}, Gain {gain}");
        let _restore = Restore(&remote, before[4]);
        remote.set(PARAMETER, before[4] - 1.0).unwrap();
        sleep(Duration::from_millis(1000));
        let (after, gain) = read();
        println!("after  {after:?}, Gain {gain}");
        for j in 0..8 {
            let expected = if j == 4 { before[j] - 1.0 } else { before[j] };
            assert!((after[j] - expected).abs() < 0.05, "level {j}");
        }
    }
}
