//! The buffer ("latency") of Voicemeeter's virtual devices, one for each strip and bus of the same number.
//! The Remote API has no parameter for it and Voicemeeter reads it only when it starts, so a change restarts it.
//! This is the only file that changes Voicemeeter outside its Remote API (see plan.md, Complexity Tracking).

use crate::device_names::DeviceNames;
use crate::remote::{Remote, installed};
use std::fs;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD, RegGetValueW, RegSetKeyValueW};
use windows::core::{HSTRING, w};

/// In samples, as in Voicemeeter's own menu.
// shortcut: ends at the driver's usual maximum, offer more when users raise that in the VAIO Control Panel
pub const CHOICES: [u32; 9] = [768, 1024, 1536, 2048, 3072, 4096, 5120, 6144, RECOMMENDED];
pub const RECOMMENDED: u32 = 7168;

const PROGRAM: &str = "voicemeeter8x64.exe";
/// Voicemeeter needs a moment after a start and after loading settings.
const SETTLE: Duration = if cfg!(test) { Duration::ZERO } else { Duration::from_secs(2) };

/// Locked while Voicemeeter is restarted.
static CHANGING: Mutex<()> = Mutex::new(());

/// The application must not end between closing Voicemeeter and starting it again.
pub fn wait_until_done() {
    drop(CHANGING.lock());
}

/// Restarts Voicemeeter with a new buffer and loads its settings again, because it may start with older ones.
/// Takes several seconds. Nothing else may write to Voicemeeter meanwhile, see `Mixer::pause`.
pub fn change(
    remote: &dyn Remote,
    windows: &dyn DeviceNames,
    vaio: usize,
    samples: u32,
    folder: &Path,
) -> Result<(), String> {
    change_with(SETTLE, remote, windows, vaio, samples, folder)
}

fn change_with(
    settle: Duration,
    remote: &dyn Remote,
    windows: &dyn DeviceNames,
    vaio: usize,
    samples: u32,
    folder: &Path,
) -> Result<(), String> {
    let _changing = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
    let (backup, check) = (folder.join("before-buffer-change.xml"), folder.join("after-buffer-change.xml"));
    let old = windows.buffer(vaio)?;
    if !windows.is_running() {
        return Err("Voicemeeter is not running.".into());
    }
    fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    save(remote, &backup)?;

    log::info!("closing Voicemeeter to change a buffer; its settings are in {}", backup.display());
    remote.set("Command.Shutdown", 1.0).map_err(|code| format!("Voicemeeter does not close ({code})."))?;
    if !until(Duration::from_secs(15), || !windows.is_running()) {
        return Err("Voicemeeter did not close. The buffer was not changed.".into());
    }
    let written = windows.set_buffer(vaio, samples);
    match &written {
        Ok(()) => log::info!("VAIOLatency{}: {old} → {samples}", vaio + 1),
        Err(e) => log::error!("VAIOLatency{}: {old} → {samples} failed ({e})", vaio + 1),
    }
    let help = || format!("Start it, then load your settings from {}", backup.display());
    windows.start().map_err(|e| format!("Voicemeeter does not start again: {e}. {}", help()))?;
    if !until(Duration::from_secs(30), || remote.dirty().is_ok() && remote.edition().is_ok()) {
        return Err(format!("Voicemeeter does not answer after its restart. {}", help()));
    }
    sleep(settle);
    restore(settle, remote, &backup, &check)?;
    log::info!("Voicemeeter is back with the same settings");
    written.map_err(|e| format!("The buffer was not changed: {e}"))
}

/// Loads the settings and compares them, because the user may lose work otherwise.
fn restore(settle: Duration, remote: &dyn Remote, backup: &Path, check: &Path) -> Result<(), String> {
    for _ in 0..3 {
        let loaded = remote.set_text("Command.Load", &backup.to_string_lossy());
        sleep(settle);
        // The buffers reach the devices when the sound starts. Those of A1-A5 may have been off until now.
        let restarted = loaded.and_then(|()| remote.set("Command.Restart", 1.0));
        sleep(settle);
        if restarted.is_ok() && save(remote, check).is_ok() && fs::read(backup).ok() == fs::read(check).ok() {
            fs::remove_file(check).ok();
            return Ok(());
        }
    }
    Err(format!(
        "Voicemeeter was restarted, but its settings differ from before. Load them in Voicemeeter from {}",
        backup.display()
    ))
}

/// Voicemeeter writes the file a little later, or never if another program has logged out, see `Remote::reconnect`.
fn save(remote: &dyn Remote, file: &Path) -> Result<(), String> {
    let complete =
        || fs::read(file).is_ok_and(|text| text.trim_ascii_end().ends_with(b"</VBAudioVoicemeeterSettings>"));
    let try_for = |seconds| {
        fs::remove_file(file).ok();
        remote.set_text("Command.Save", &file.to_string_lossy()).is_ok()
            && until(Duration::from_secs(seconds), complete)
    };
    if try_for(2) || (remote.reconnect().is_ok() && try_for(5)) {
        return Ok(());
    }
    Err(format!("Voicemeeter does not save its settings to {}", file.display()))
}

fn until(patience: Duration, done: impl Fn() -> bool) -> bool {
    let start = Instant::now();
    while !done() {
        if start.elapsed() > patience {
            return false;
        }
        sleep(Duration::from_millis(50));
    }
    true
}

pub fn read(vaio: usize) -> Result<u32, String> {
    let (mut samples, mut bytes) = (0u32, 4u32);
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"VB-Audio\VoiceMeeter"),
            &HSTRING::from(format!("VAIOLatency{}", vaio + 1)),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut samples).cast()),
            Some(&mut bytes),
        )
    };
    if result == ERROR_SUCCESS { Ok(samples) } else { Err(windows::core::Error::from(result.to_hresult()).message()) }
}

pub fn write(vaio: usize, samples: u32) -> Result<(), String> {
    let name = HSTRING::from(format!("VAIOLatency{}", vaio + 1));
    let result = unsafe {
        let key = w!(r"VB-Audio\VoiceMeeter");
        RegSetKeyValueW(HKEY_CURRENT_USER, key, &name, REG_DWORD.0, Some((&raw const samples).cast()), 4)
    };
    if result == ERROR_SUCCESS { Ok(()) } else { Err(windows::core::Error::from(result.to_hresult()).message()) }
}

pub fn is_running() -> bool {
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return true };
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(list, &mut entry);
        let mut found = false;
        while more.is_ok() && !found {
            let name = entry.szExeFile.split(|c| *c == 0).next().unwrap_or_default();
            found = String::from_utf16_lossy(name).eq_ignore_ascii_case(PROGRAM);
            more = Process32NextW(list, &mut entry);
        }
        CloseHandle(list).ok();
        found
    }
}

// shortcut: a Voicemeeter that ran as administrator comes back without those rights, handle that if users run it so
pub fn start() -> Result<(), String> {
    let program = installed(PROGRAM).ok_or(format!("{PROGRAM} is not installed"))?;
    // As after a double-click. Started directly, it could end together with this application or its terminal.
    std::process::Command::new("explorer.exe").arg(program).spawn().map(drop).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device_names::{fake::Fake as FakeDevices, original_name};
    use crate::remote::fake::Fake;
    use std::sync::Arc;

    struct Rig {
        fake: Arc<Fake>,
        devices: FakeDevices,
        folder: std::path::PathBuf,
    }

    impl Rig {
        fn new(test: &str) -> Self {
            let fake = Arc::new(Fake::potato());
            fake.put_text("Strip[0].Label", "Mic");
            fake.put("Strip[3].Mute", 1.0);
            let devices = FakeDevices::new(original_name);
            *devices.voicemeeter.lock().unwrap() = Some(fake.clone());
            let folder = std::env::temp_dir().join(format!("vmr-buffer-{test}-{}", std::process::id()));
            Self { fake, devices, folder }
        }

        fn change(&self) -> Result<(), String> {
            change(&*self.fake, &self.devices, 5, 3072, &self.folder)
        }

        fn state(&self) -> (String, f32) {
            (self.fake.text("Strip[0].Label"), self.fake.number("Strip[3].Mute"))
        }
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.folder).ok();
        }
    }

    #[test]
    fn the_settings_survive_the_restart() {
        let rig = Rig::new("survive");
        assert_eq!(rig.change(), Ok(()));
        assert_eq!(rig.devices.buffer(5), Ok(3072));
        assert_eq!(rig.devices.buffer(4), Ok(RECOMMENDED));
        assert_eq!(rig.state(), ("Mic".into(), 1.0));
        let commands: Vec<_> = rig.fake.take_writes().iter().map(|w| w.split('=').next().unwrap().to_owned()).collect();
        assert_eq!(
            commands,
            ["Command.Save", "Command.Shutdown", "Command.Load", "Command.Restart", "Command.Save"],
            "in this order"
        );
        assert!(rig.folder.join("before-buffer-change.xml").exists());
    }

    #[test]
    fn a_program_that_has_left_voicemeeter_does_not_prevent_it() {
        let rig = Rig::new("deaf");
        rig.fake.state().deaf = true;
        assert_eq!(rig.change(), Ok(()));
        assert_eq!((rig.devices.buffer(5), rig.fake.state().reconnects), (Ok(3072), 1));
        assert_eq!(rig.state(), ("Mic".into(), 1.0));
    }

    #[test]
    fn nothing_is_closed_without_a_backup() {
        let rig = Rig::new("backup");
        rig.fake.state().refuse.insert("Command.Save".into());
        assert!(rig.change().unwrap_err().contains("does not save"));
        assert!(rig.fake.state().online);
        assert_eq!(rig.devices.buffer(5), Ok(RECOMMENDED));
        rig.fake.state().online = false;
        assert_eq!(rig.change().unwrap_err(), "Voicemeeter is not running.");
    }

    #[test]
    fn a_refused_buffer_still_brings_everything_back() {
        let rig = Rig::new("refused");
        *rig.devices.refuse.lock().unwrap() = Some("no".into());
        assert!(rig.change().unwrap_err().contains("not changed: no"));
        assert_eq!(rig.state(), ("Mic".into(), 1.0));
    }

    #[test]
    fn settings_that_do_not_come_back_are_reported() {
        let rig = Rig::new("lost");
        rig.fake.state().refuse.insert("Command.Load".into());
        let error = rig.change().unwrap_err();
        assert!(error.contains("differ from before") && error.contains("before-buffer-change.xml"), "{error}");
    }

    #[test]
    #[ignore = "needs Voicemeeter; only reads"]
    fn live_buffers() {
        println!("running {}, buffers {:?}", is_running(), (0..8).map(read).collect::<Vec<_>>());
        assert!((0..8).all(|vaio| read(vaio).is_ok()));
    }

    /// Another program logs in and out first, after which Voicemeeter ignores this one.
    #[test]
    #[ignore = "needs Voicemeeter; only saves its settings to a temporary file"]
    fn live_save_after_another_program_has_left() {
        let remote = crate::remote::Dll::connect().unwrap();
        sleep(Duration::from_millis(500));
        let other = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["remote::live::live_read", "--exact", "--ignored"])
            .output()
            .unwrap();
        assert!(String::from_utf8_lossy(&other.stdout).contains("1 passed"), "the other program did not run");
        let file = std::env::temp_dir().join("vmr-live-save.xml");
        fs::remove_file(&file).ok();
        remote.set_text("Command.Save", &file.to_string_lossy()).unwrap();
        let ignored = !until(Duration::from_secs(2), || file.exists());
        let saved = save(&remote, &file);
        println!("ignored at first: {ignored}, then: {saved:?}, {:?} bytes", fs::metadata(&file).map(|m| m.len()));
        fs::remove_file(&file).ok();
        assert_eq!(saved, Ok(()));
    }

    /// Sets the buffer of strip 5 and A5 to 6144 and back. Close the application first.
    #[test]
    #[ignore = "ASK FIRST: restarts Voicemeeter twice"]
    fn ask_first_buffer_can_be_changed() {
        let remote = crate::remote::Dll::connect().unwrap();
        let windows = crate::device_names::Windows::new().unwrap();
        let folder = std::env::temp_dir().join("vmr-live-buffer");
        let old = read(4).unwrap();
        let change = |samples| {
            let start = Instant::now();
            let result = change_with(Duration::from_secs(2), &remote, &windows, 4, samples, &folder);
            println!("{samples}: {result:?} after {:?}, saved {:?}", start.elapsed(), read(4));
            result
        };
        let changed = change(6144);
        println!("look at the control panel now");
        windows.show_panel(crate::mixer::Line::Strip(4)).unwrap();
        sleep(Duration::from_secs(6));
        assert_eq!((changed, change(old), read(4)), (Ok(()), Ok(()), Ok(old)));
    }
}
