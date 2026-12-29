//! Names of Voicemeeter's virtual devices in Windows: the interface, Windows and a fake for tests.
//! This is the only file that uses undocumented parts of Windows (see plan.md, Complexity Tracking).

use crate::buffers;
use crate::mixer::Line;
use crate::settings::SavedFormat;
use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_DeviceDesc;
use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG, PROPERTYKEY, S_OK};
use windows::Win32::Media::Audio::{
    AUDCLNT_SHAREMODE_EXCLUSIVE, DEVICE_STATE, DEVICE_STATE_ACTIVE, DEVICE_STATE_DISABLED, EDataFlow, ERole,
    IAudioClient, IMMDeviceEnumerator, IMMNotificationClient, IMMNotificationClient_Impl, MMDeviceEnumerator,
    PKEY_AudioEngine_DeviceFormat, WAVEFORMATEX, WAVEFORMATEXTENSIBLE, WAVEFORMATEXTENSIBLE_0, eCapture, eConsole,
    eMultimedia, eRender,
};
use windows::Win32::Media::KernelStreaming::{KSDATAFORMAT_SUBTYPE_PCM, WAVE_FORMAT_EXTENSIBLE};
use windows::Win32::Media::Multimedia::KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantChangeType};
use windows::Win32::System::Com::{
    CLSCTX_ALL, CoCreateInstance, CoIncrementMTAUsage, CoTaskMemFree, STGM_READ, STGM_READWRITE,
};
use windows::Win32::System::Variant::{VT_BLOB, VT_LPWSTR};
use windows::Win32::System::WinRT::RoGetActivationFactory;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::core::{GUID, HRESULT, HSTRING, IUnknown, Interface as _, PCWSTR, Result, implement, interface};

/// The path of the driver's pin. Undocumented, only read. It stays the same after a rename.
const DRIVER_PATH: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x233164c8_1b2c_4c7d_bc68_b671687a2567), pid: 1 };

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VirtualDevice {
    pub pin: Line,
    pub id: String,
    pub name: String,
    /// The default format, if Windows reports one.
    pub format: Option<Format>,
}

/// The name the driver gives its device. Playback devices belong to strips, recording devices to buses.
/// As in the log: "playback pin 6".
pub fn place(line: Line) -> String {
    match line {
        Line::Strip(i) => format!("playback pin {}", i + 1),
        Line::Bus(i) => format!("recording pin {}", i + 1),
    }
}

/// Renames a device and logs it.
pub fn rename(devices: &dyn DeviceNames, device: &VirtualDevice, name: &str) -> std::result::Result<(), String> {
    let (place, old) = (place(device.pin), &device.name);
    let done = devices.rename(&device.id, name);
    match &done {
        Ok(()) => log::info!("Windows {place}: {old:?} → {name:?}"),
        Err(e) => log::error!("Windows {place}: {old:?} → {name:?} failed ({e})"),
    }
    done
}

/// Sets a device to a bit depth and sample rate and logs it. The rest of its format stays.
pub fn restore_format(
    devices: &dyn DeviceNames,
    device: &VirtualDevice,
    wanted: SavedFormat,
) -> std::result::Result<(), String> {
    let formats = devices.formats(&device.id)?;
    let same = |f: &&Format| (f.bits, f.rate) == (wanted.bits, wanted.rate);
    let new = formats.available.iter().find(same).ok_or("the device does not support it")?;
    set_format_logged(devices, device, &formats.current, new)
}

pub fn set_format_logged(
    devices: &dyn DeviceNames,
    device: &VirtualDevice,
    old: &Format,
    new: &Format,
) -> std::result::Result<(), String> {
    let place = place(device.pin);
    let done = devices.set_format(&device.id, new);
    match &done {
        Ok(()) => log::info!("Windows {place} format: {old} → {new}"),
        Err(e) => log::error!("Windows {place} format: {old} → {new} failed ({e})"),
    }
    done
}

pub fn original_name(line: Line) -> String {
    match line {
        Line::Strip(5) => "Voicemeeter Input".into(),
        Line::Strip(6) => "Voicemeeter AUX Input".into(),
        Line::Strip(7) => "Voicemeeter VAIO3 Input".into(),
        Line::Strip(i) => format!("Voicemeeter In {}", i + 1),
        Line::Bus(_) => format!("Voicemeeter Out {}", line.position()),
    }
}

/// A default format as in the Windows sound panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    pub channels: u16,
    pub bits: u16,
    pub rate: u32,
    /// Bits used to store one sample; 24-bit sound is often stored in 32.
    stored: u16,
    /// Which speakers the channels belong to.
    speakers: u32,
}

impl std::fmt::Display for Format {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let plural = if self.channels == 1 { "" } else { "s" };
        write!(f, "{} channel{plural}, {} bit, {} Hz", self.channels, self.bits, self.rate)?;
        match (self.bits, self.rate) {
            (16, 44100) => f.write_str(" (CD Quality)"),
            (16, 48000) => f.write_str(" (DVD Quality)"),
            (24.., 44100..) => f.write_str(" (Studio Quality)"),
            _ => Ok(()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Formats {
    pub current: Format,
    /// What the device supports, always including `current`.
    pub available: Vec<Format>,
}

pub trait DeviceNames: Send + Sync {
    fn list(&self) -> std::result::Result<Vec<VirtualDevice>, String>;
    fn rename(&self, id: &str, name: &str) -> std::result::Result<(), String>;
    fn formats(&self, id: &str) -> std::result::Result<Formats, String>;
    fn set_format(&self, id: &str, format: &Format) -> std::result::Result<(), String>;
    /// Opens the control panel of Voicemeeter's driver at the device of a strip or bus.
    fn show_panel(&self, line: Line) -> std::result::Result<(), String>;
    /// The buffer Voicemeeter has saved for a virtual device, in samples.
    fn buffer(&self, vaio: usize) -> std::result::Result<u32, String>;
    /// Only while Voicemeeter is closed, see `buffers::change`.
    fn set_buffer(&self, vaio: usize, samples: u32) -> std::result::Result<(), String>;
    /// Whether Voicemeeter runs.
    fn is_running(&self) -> bool;
    /// Starts Voicemeeter.
    fn start(&self) -> std::result::Result<(), String>;
    /// Set to true whenever an audio device, its name or its format changed. Starts as true.
    fn changed(&self) -> &AtomicBool;
}

pub struct Windows {
    changed: Arc<AtomicBool>,
}

impl Windows {
    pub fn new() -> std::result::Result<Self, String> {
        let changed = Arc::new(AtomicBool::new(true));
        let start = || unsafe {
            // Lets every thread use COM for as long as the program runs.
            CoIncrementMTAUsage()?;
            let enumerator = enumerator()?;
            let watcher: IMMNotificationClient = Watcher(changed.clone()).into();
            enumerator.RegisterEndpointNotificationCallback(&watcher)?;
            // Windows does not keep the watcher alive itself, and calls it until the program ends.
            std::mem::forget(watcher);
            // The notifications stop when this is dropped.
            std::mem::forget(enumerator);
            Ok(())
        };
        start().map_err(|e: windows::core::Error| e.message())?;
        Ok(Self { changed })
    }
}

/// Windows calls this on its own thread and must not be kept waiting.
#[implement(IMMNotificationClient)]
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
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, key: &PROPERTYKEY) -> Result<()> {
        // Volume changes also arrive here; only names and formats matter.
        if [PKEY_Device_DeviceDesc, PKEY_AudioEngine_DeviceFormat].contains(key) { self.report() } else { Ok(()) }
    }
}

impl DeviceNames for Windows {
    fn list(&self) -> std::result::Result<Vec<VirtualDevice>, String> {
        list().map_err(|e| e.message())
    }

    fn rename(&self, id: &str, name: &str) -> std::result::Result<(), String> {
        write_name(id, name).map_err(|e| e.message())
    }

    fn formats(&self, id: &str) -> std::result::Result<Formats, String> {
        formats(id).map_err(|e| e.message())
    }

    fn set_format(&self, id: &str, format: &Format) -> std::result::Result<(), String> {
        set_format(id, format).map_err(|e| e.message())
    }

    fn show_panel(&self, line: Line) -> std::result::Result<(), String> {
        let file = "VBVoicemeeterVAIO_ControlPanel.exe";
        let panel = crate::remote::installed(file).ok_or(format!("{file} is not installed"))?;
        // Voicemeeter starts the panel the same way. It counts from 0.
        std::process::Command::new(panel)
            .arg(format!("-io{}", line.vaio()))
            .spawn()
            .map(drop)
            .map_err(|e| e.to_string())
    }

    fn buffer(&self, vaio: usize) -> std::result::Result<u32, String> {
        buffers::read(vaio)
    }

    fn set_buffer(&self, vaio: usize, samples: u32) -> std::result::Result<(), String> {
        buffers::write(vaio, samples)
    }

    fn is_running(&self) -> bool {
        buffers::is_running()
    }

    fn start(&self) -> std::result::Result<(), String> {
        buffers::start()
    }

    fn changed(&self) -> &AtomicBool {
        &self.changed
    }
}

pub fn enumerator() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

fn text(store: &IPropertyStore, key: &PROPERTYKEY) -> Result<String> {
    unsafe { store.GetValue(key) }.map(|value| value.to_string())
}

fn list() -> Result<Vec<VirtualDevice>> {
    let mut devices = Vec::new();
    unsafe {
        let enumerator = enumerator()?;
        for flow in [eRender, eCapture] {
            let found =
                enumerator.EnumAudioEndpoints(flow, DEVICE_STATE(DEVICE_STATE_ACTIVE.0 | DEVICE_STATE_DISABLED.0))?;
            for i in 0..found.GetCount()? {
                let device = found.Item(i)?;
                let store = device.OpenPropertyStore(STGM_READ)?;
                let Some(pin) = pin(&text(&store, &DRIVER_PATH)?) else { continue };
                let id = device.GetId()?;
                devices.push(VirtualDevice {
                    pin,
                    id: id.to_string().unwrap_or_default(),
                    name: text(&store, &PKEY_Device_DeviceDesc)?,
                    format: current_format(&store).ok(),
                });
                CoTaskMemFree(Some(id.as_ptr().cast()));
            }
        }
    }
    Ok(devices)
}

/// Never touch a device that is not Voicemeeter's, whatever the caller asks for.
fn must_be_voicemeeters(store: &IPropertyStore) -> Result<()> {
    match pin(&text(store, &DRIVER_PATH)?) {
        Some(_) => Ok(()),
        None => Err(windows::core::Error::new(E_INVALIDARG, "not a Voicemeeter virtual device")),
    }
}

fn write_name(id: &str, name: &str) -> Result<()> {
    unsafe {
        let store = enumerator()?.GetDevice(&HSTRING::from(id))?.OpenPropertyStore(STGM_READWRITE)?;
        must_be_voicemeeters(&store)?;
        let mut value = PROPVARIANT::default();
        PropVariantChangeType(&mut value, &PROPVARIANT::from(name), Default::default(), VT_LPWSTR)?;
        store.SetValue(&PKEY_Device_DeviceDesc, &value)?;
        store.Commit()
    }
}

const RATES: [u32; 13] = [8000, 11025, 16000, 22050, 32000, 44100, 48000, 88200, 96000, 176400, 192000, 352800, 384000];

/// The driver is asked for each usual format, as the Windows sound panel does.
fn formats(id: &str) -> Result<Formats> {
    unsafe {
        let device = enumerator()?.GetDevice(&HSTRING::from(id))?;
        let store = device.OpenPropertyStore(STGM_READ)?;
        let current = current_format(&store)?;
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
        let mut available = Vec::new();
        for bits in [16, 24, 32] {
            for rate in RATES {
                let stored = if bits == 24 { vec![24, 32] } else { vec![bits] };
                let formats = stored.into_iter().map(|stored| Format { bits, rate, stored, ..current });
                let supported = |format: &Format| {
                    let wave = format.wave();
                    client.IsFormatSupported(AUDCLNT_SHAREMODE_EXCLUSIVE, &wave.Format, None) == S_OK
                };
                available.extend(formats.into_iter().find(supported));
            }
        }
        if !available.iter().any(|f| (f.bits, f.rate) == (current.bits, current.rate)) {
            available.push(current);
        }
        Ok(Formats { current, available })
    }
}

/// Undocumented, but unchanged since Windows 7. Windows has no documented way to set a default format.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn get_mix_format(&self, id: PCWSTR, format: *mut *mut WAVEFORMATEX) -> HRESULT;
    fn get_device_format(&self, id: PCWSTR, original: i32, format: *mut *mut WAVEFORMATEX) -> HRESULT;
    fn reset_device_format(&self, id: PCWSTR) -> HRESULT;
    fn set_device_format(&self, id: PCWSTR, device: *const WAVEFORMATEX, mix: *const WAVEFORMATEX) -> HRESULT;
}

const POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

fn set_format(id: &str, format: &Format) -> Result<()> {
    unsafe {
        let device = enumerator()?.GetDevice(&HSTRING::from(id))?;
        must_be_voicemeeters(&device.OpenPropertyStore(STGM_READ)?)?;
        let policy: IPolicyConfig = CoCreateInstance(&POLICY_CONFIG, None, CLSCTX_ALL)?;
        // Programs that share the device are mixed as 32-bit floating point at the same rate.
        let mut mix = Format { bits: 32, stored: 32, ..*format }.wave();
        mix.SubFormat = KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;
        let id = HSTRING::from(id);
        policy.set_device_format(PCWSTR(id.as_ptr()), &format.wave().Format, &mix.Format).ok()?;
        let now = current_format(&device.OpenPropertyStore(STGM_READ)?)?;
        if (now.bits, now.rate) != (format.bits, format.rate) {
            return Err(windows::core::Error::new(E_FAIL, "Windows kept the old format"));
        }
        Ok(())
    }
}

/// Undocumented. It is what the volume mixer in the Windows settings uses to give a program its own device.
/// Windows 10 has it under another id, `OLD_AUDIO_POLICY`.
#[interface("ab3d4648-e242-459f-b02f-541c70306324")]
unsafe trait IAudioPolicyConfig: IUnknown {
    // Three of every WinRT interface, and 19 about other things.
    fn unused_01(&self) -> HRESULT;
    fn unused_02(&self) -> HRESULT;
    fn unused_03(&self) -> HRESULT;
    fn unused_04(&self) -> HRESULT;
    fn unused_05(&self) -> HRESULT;
    fn unused_06(&self) -> HRESULT;
    fn unused_07(&self) -> HRESULT;
    fn unused_08(&self) -> HRESULT;
    fn unused_09(&self) -> HRESULT;
    fn unused_10(&self) -> HRESULT;
    fn unused_11(&self) -> HRESULT;
    fn unused_12(&self) -> HRESULT;
    fn unused_13(&self) -> HRESULT;
    fn unused_14(&self) -> HRESULT;
    fn unused_15(&self) -> HRESULT;
    fn unused_16(&self) -> HRESULT;
    fn unused_17(&self) -> HRESULT;
    fn unused_18(&self) -> HRESULT;
    fn unused_19(&self) -> HRESULT;
    fn unused_20(&self) -> HRESULT;
    fn unused_21(&self) -> HRESULT;
    fn unused_22(&self) -> HRESULT;
    fn set_application_device(&self, process: u32, flow: EDataFlow, role: ERole, device: *mut c_void) -> HRESULT;
    fn application_device(&self, process: u32, flow: EDataFlow, role: ERole, device: *mut HSTRING) -> HRESULT;
}

const OLD_AUDIO_POLICY: GUID = GUID::from_u128(0x2a59116d_6c4f_45e0_a74f_707e3fef9258);
/// Around the id of a playback device.
const PLAYBACK_DEVICE: (&str, &str) = (r"\\?\SWD#MMDEVAPI#", "#{e6327cad-dcec-4949-ae8a-991e976a79d2}");

fn audio_policy() -> Result<IAudioPolicyConfig> {
    unsafe {
        let factory: IUnknown = RoGetActivationFactory(&HSTRING::from("Windows.Media.Internal.AudioPolicyConfig"))?;
        factory.cast().or_else(|_| {
            let mut old = std::ptr::null_mut();
            factory.query(&OLD_AUDIO_POLICY, &mut old).ok()?;
            Ok(IAudioPolicyConfig::from_raw(old))
        })
    }
}

/// The playback device chosen for a program in Windows; `None` if it uses the default one.
pub fn application_device(process: u32) -> Result<Option<String>> {
    let mut device = HSTRING::new();
    unsafe { audio_policy()?.application_device(process, eRender, eMultimedia, &mut device).ok()? };
    let device = device.to_string_lossy();
    let id = device.strip_prefix(PLAYBACK_DEVICE.0).and_then(|rest| rest.strip_suffix(PLAYBACK_DEVICE.1));
    Ok(id.map(str::to_owned))
}

/// Windows remembers it for the program's file and moves what is playing. `None` returns to the default device.
pub fn set_application_device(process: u32, device: Option<&str>) -> Result<()> {
    let (before, after) = PLAYBACK_DEVICE;
    let name = device.map(|id| HSTRING::from(format!("{before}{id}{after}"))).unwrap_or_default();
    let policy = audio_policy()?;
    for role in [eMultimedia, eConsole] {
        // SAFETY: an HSTRING is one pointer, and Windows only reads it during the call.
        unsafe { policy.set_application_device(process, eRender, role, std::mem::transmute_copy(&name)).ok()? };
    }
    if application_device(process)?.as_deref() != device {
        return Err(windows::core::Error::new(E_FAIL, "Windows kept the old device"));
    }
    Ok(())
}

impl Format {
    fn wave(&self) -> WAVEFORMATEXTENSIBLE {
        let block = self.channels * self.stored / 8;
        WAVEFORMATEXTENSIBLE {
            Format: WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_EXTENSIBLE as u16,
                nChannels: self.channels,
                nSamplesPerSec: self.rate,
                nAvgBytesPerSec: self.rate * block as u32,
                nBlockAlign: block,
                wBitsPerSample: self.stored,
                cbSize: (size_of::<WAVEFORMATEXTENSIBLE>() - size_of::<WAVEFORMATEX>()) as u16,
            },
            Samples: WAVEFORMATEXTENSIBLE_0 { wValidBitsPerSample: self.bits },
            dwChannelMask: self.speakers,
            SubFormat: KSDATAFORMAT_SUBTYPE_PCM,
        }
    }
}

fn current_format(store: &IPropertyStore) -> Result<Format> {
    unsafe {
        let value = store.GetValue(&PKEY_AudioEngine_DeviceFormat)?;
        let blob = value.Anonymous.Anonymous.Anonymous.blob;
        if value.Anonymous.Anonymous.vt != VT_BLOB || (blob.cbSize as usize) < size_of::<WAVEFORMATEX>() {
            return Err(windows::core::Error::new(E_FAIL, "Windows reports no format for this device"));
        }
        let plain: WAVEFORMATEX = blob.pBlobData.cast::<WAVEFORMATEX>().read_unaligned();
        let stored = plain.wBitsPerSample;
        let (bits, speakers) = if blob.cbSize as usize >= size_of::<WAVEFORMATEXTENSIBLE>() {
            let wave = blob.pBlobData.cast::<WAVEFORMATEXTENSIBLE>().read_unaligned();
            (wave.Samples.wValidBitsPerSample, wave.dwChannelMask)
        } else {
            (stored, if plain.nChannels == 1 { 4 } else { 3 })
        };
        Ok(Format { channels: plain.nChannels, bits, rate: plain.nSamplesPerSec, stored, speakers })
    }
}

/// `...\vbvoicemeetervaio2023_out5_wave_...` is the playback device of strip 5.
fn pin(driver_path: &str) -> Option<Line> {
    let path = driver_path.to_ascii_lowercase();
    let rest = &path[path.find("vbvoicemeetervaio")?..];
    let numbered = |marker: &str| {
        let after = &rest[rest.find(marker)? + marker.len()..];
        let number = after[..after.find("_wave")?].parse::<usize>().ok()?;
        (1..=8).contains(&number).then(|| number - 1)
    };
    numbered("_out").map(Line::Strip).or_else(|| numbered("_in").map(Line::Bus))
}

#[cfg(test)]
pub mod fake {
    use super::*;
    use std::sync::Mutex;

    pub struct Fake {
        pub devices: Mutex<Vec<VirtualDevice>>,
        /// If set, every rename fails with this reason.
        pub refuse: Mutex<Option<String>>,
        /// Every successful rename, as `id=name`.
        pub renames: Mutex<Vec<String>>,
        /// The id of each device whose formats were read.
        pub format_reads: Mutex<Vec<String>>,
        /// Every successful change of a format, as `id=format`.
        pub format_changes: Mutex<Vec<String>>,
        /// The strip or bus of each opened control panel.
        pub panels: Mutex<Vec<Line>>,
        pub buffers: Mutex<[u32; 8]>,
        /// What `is_running` and `start` are about.
        pub voicemeeter: Mutex<Option<Arc<crate::remote::fake::Fake>>>,
        pub changed: AtomicBool,
    }

    fn format(bits: u16, rate: u32) -> Format {
        Format { channels: 2, bits, rate, stored: bits, speakers: 3 }
    }

    impl Fake {
        /// All 16 devices with the given names, strips first.
        pub fn new(name: impl Fn(Line) -> String) -> Self {
            let pins = (0..8).map(Line::Strip).chain((0..8).map(Line::Bus));
            let devices = pins
                .map(|pin| VirtualDevice {
                    pin,
                    id: format!("{pin:?}"),
                    name: name(pin),
                    format: Some(format(24, 48000)),
                })
                .collect();
            Self {
                devices: Mutex::new(devices),
                refuse: Mutex::default(),
                renames: Mutex::default(),
                format_reads: Mutex::default(),
                format_changes: Mutex::default(),
                panels: Mutex::default(),
                buffers: Mutex::new([buffers::RECOMMENDED; 8]),
                voicemeeter: Mutex::default(),
                changed: AtomicBool::new(true),
            }
        }
    }

    impl DeviceNames for Fake {
        fn list(&self) -> std::result::Result<Vec<VirtualDevice>, String> {
            Ok(self.devices.lock().unwrap().clone())
        }

        fn rename(&self, id: &str, name: &str) -> std::result::Result<(), String> {
            if let Some(reason) = self.refuse.lock().unwrap().clone() {
                return Err(reason);
            }
            let mut devices = self.devices.lock().unwrap();
            devices.iter_mut().find(|d| d.id == id).ok_or("no such device")?.name = name.into();
            self.renames.lock().unwrap().push(format!("{id}={name}"));
            self.changed.store(true, Ordering::Release);
            Ok(())
        }

        fn formats(&self, id: &str) -> std::result::Result<Formats, String> {
            self.format_reads.lock().unwrap().push(id.into());
            let available = vec![format(16, 44100), format(16, 48000), format(24, 44100), format(24, 48000)];
            let devices = self.devices.lock().unwrap();
            let current = devices.iter().find(|d| d.id == id).and_then(|d| d.format).ok_or("no such device")?;
            Ok(Formats { current, available })
        }

        fn set_format(&self, id: &str, format: &Format) -> std::result::Result<(), String> {
            if let Some(reason) = self.refuse.lock().unwrap().clone() {
                return Err(reason);
            }
            let mut devices = self.devices.lock().unwrap();
            devices.iter_mut().find(|d| d.id == id).ok_or("no such device")?.format = Some(*format);
            self.format_changes.lock().unwrap().push(format!("{id}={format}"));
            self.changed.store(true, Ordering::Release);
            Ok(())
        }

        fn show_panel(&self, line: Line) -> std::result::Result<(), String> {
            if let Some(reason) = self.refuse.lock().unwrap().clone() {
                return Err(reason);
            }
            self.panels.lock().unwrap().push(line);
            Ok(())
        }

        fn buffer(&self, vaio: usize) -> std::result::Result<u32, String> {
            Ok(self.buffers.lock().unwrap()[vaio])
        }

        fn set_buffer(&self, vaio: usize, samples: u32) -> std::result::Result<(), String> {
            if let Some(reason) = self.refuse.lock().unwrap().clone() {
                return Err(reason);
            }
            assert!(!self.is_running(), "Voicemeeter would overlook it");
            self.buffers.lock().unwrap()[vaio] = samples;
            Ok(())
        }

        fn is_running(&self) -> bool {
            self.voicemeeter.lock().unwrap().as_ref().is_some_and(|fake| fake.state().online)
        }

        fn start(&self) -> std::result::Result<(), String> {
            self.voicemeeter.lock().unwrap().as_ref().ok_or("not installed")?.start();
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
    fn only_voicemeeters_pins_are_recognised() {
        let path = |tail: &str| format!(r"{{2}}.\\?\root#media#0004#{{6994ad04-93ef}}\{tail}");
        for (tail, expected) in [
            ("vbvoicemeetervaio2023_out1_wave_x", Some(Line::Strip(0))),
            ("VBVoicemeeterVAIO2023_Out8_Wave_x", Some(Line::Strip(7))),
            ("vbvoicemeetervaio2023_in1_wave_x", Some(Line::Bus(0))),
            ("vbvoicemeetervaio2023_in8_wave_x", Some(Line::Bus(7))),
            ("vbvoicemeetervaio2023_out9_wave_x", None),
            ("vbvoicemeetervaio2023_out0_wave_x", None),
            ("vbvoicemeetervaio2023_topology", None),
            ("vbaudiovaca_out1_wave_x", None),
            ("usbaudio_out1_wave_x", None),
            ("", None),
        ] {
            assert_eq!(pin(&path(tail)), expected, "{tail}");
        }
    }

    #[test]
    #[ignore = "needs Voicemeeter's driver; only reads"]
    fn live_list() {
        let windows = Windows::new().unwrap();
        let start = std::time::Instant::now();
        let devices = windows.list().unwrap();
        println!("{:?} {devices:#?}", start.elapsed());
        assert_eq!(devices.len(), 16);
    }

    #[test]
    #[ignore = "needs Voicemeeter's driver; only reads"]
    fn live_formats() {
        let devices = Windows::new().unwrap();
        // Safe: only reads, and the string outlives the call.
        let policy: IPolicyConfig = unsafe { CoCreateInstance(&POLICY_CONFIG, None, CLSCTX_ALL) }.unwrap();
        for device in devices.list().unwrap() {
            let id = HSTRING::from(&device.id);
            let mut wave = std::ptr::null_mut::<WAVEFORMATEX>();
            unsafe {
                policy.get_device_format(PCWSTR(id.as_ptr()), 0, &mut wave).ok().unwrap();
                let (rate, now) = ((*wave).nSamplesPerSec, formats(&device.id).unwrap().current);
                assert_eq!(rate, now.rate, "the undocumented interface differs from what is expected");
            }
            let start = std::time::Instant::now();
            match formats(&device.id) {
                Ok(f) => {
                    let list: Vec<_> = f.available.iter().map(|f| format!("{}/{}", f.bits, f.rate)).collect();
                    println!("{:?} {:?} now {} ({:?})", device.pin, device.name, f.current, start.elapsed());
                    println!("    stored {} speakers {:#x}: {}", f.current.stored, f.current.speakers, list.join(" "));
                }
                Err(e) => println!("{:?} {:?} {e:?}", device.pin, device.name),
            }
        }
    }

    /// Changes the default format of the device of bus A5 and sets it back.
    #[test]
    #[ignore = "ASK FIRST: changes a Windows device"]
    fn ask_first_format_can_be_changed() {
        let devices = Windows::new().unwrap();
        let device = devices.list().unwrap().into_iter().find(|d| d.pin == Line::Bus(4)).unwrap();
        let old = devices.formats(&device.id).unwrap();
        let new = *old.available.iter().find(|f| (f.bits, f.rate) == (16, 44100)).unwrap();
        println!("{:?}: {} → {new}", device.name, old.current);
        let changed = devices.set_format(&device.id, &new);
        let seen = devices.formats(&device.id).map(|f| f.current);
        let restored = devices.set_format(&device.id, &old.current);
        let last = devices.formats(&device.id).unwrap().current;
        println!("changed {changed:?}, seen {seen:?}, restored {restored:?}, now {last}");
        assert_eq!((changed, seen, restored, last), (Ok(()), Ok(new), Ok(()), old.current));
    }

    /// T009: can a normal user rename a device? Renames the recording device of A5 for 20 seconds.
    #[test]
    #[ignore = "ASK FIRST: renames a device in Windows and restores it"]
    fn ask_first_rename_without_administrator() {
        struct Restore<'a>(&'a Windows, VirtualDevice);
        impl Drop for Restore<'_> {
            fn drop(&mut self) {
                println!("restored to {:?}: {:?}", self.1.name, self.0.rename(&self.1.id, &self.1.name));
            }
        }
        let windows = Windows::new().unwrap();
        let find = || windows.list().unwrap().into_iter().find(|d| d.pin == Line::Bus(4)).unwrap();
        let device = find();
        let old = device.name.clone();
        println!("old name {old:?}");
        windows.changed().store(false, Ordering::Release);
        let id = device.id.clone();
        let restore = Restore(&windows, device);
        windows.rename(&id, "Router Test").unwrap();
        assert_eq!(find().name, "Router Test");
        std::thread::sleep(std::time::Duration::from_secs(20));
        assert!(windows.changed().load(Ordering::Acquire), "no notification about the new name");
        drop(restore);
        assert_eq!(find().name, old);
    }
}
