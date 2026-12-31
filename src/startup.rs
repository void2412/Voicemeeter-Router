//! Whether Windows starts the application when the user signs in. Windows keeps that; here it is only asked and changed.

use std::path::Path;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::core::{HSTRING, w};

/// Makes the application start in the tray only.
pub const HIDDEN: &str = "--hidden";
const VALUE: windows::core::PCWSTR = w!("Voicemeeter Router");

pub struct Startup {
    /// Programs that Windows starts.
    run: HSTRING,
    /// Where Windows notes that the user has switched one of them off in the Task Manager or the Settings. Microsoft does
    /// not describe it: 12 bytes, of which the first is 3 then.
    switched_off: HSTRING,
    command: String,
}

impl Startup {
    pub fn new() -> Result<Self, String> {
        let program = std::env::current_exe().map_err(|e| e.to_string())?;
        Ok(Self::at(r"Software\Microsoft\Windows\CurrentVersion", &program))
    }

    fn at(key: &str, program: &Path) -> Self {
        Self {
            run: format!(r"{key}\Run").into(),
            switched_off: format!(r"{key}\Explorer\StartupApproved\Run").into(),
            command: format!("\"{}\" {HIDDEN}", program.display()),
        }
    }

    /// Whether Windows will really do it.
    pub fn is_on(&self) -> bool {
        let command = read(&self.run, RRF_RT_REG_SZ.0).map(|bytes| {
            let units: Vec<_> = bytes.as_chunks().0.iter().map(|unit| u16::from_le_bytes(*unit)).collect();
            String::from_utf16_lossy(&units).trim_end_matches('\0').to_owned()
        });
        // Windows does not tell capital letters in paths apart.
        command.is_some_and(|command| command.to_lowercase() == self.command.to_lowercase())
            && read(&self.switched_off, RRF_RT_REG_BINARY.0).is_none_or(|note| note.first() != Some(&3))
    }

    pub fn switch(&self, on: bool) -> Result<(), String> {
        let word = |on| if on { "on" } else { "off" };
        let old = word(self.is_on());
        let changed = if on { self.write() } else { delete(&self.run) }.and_then(|()| delete(&self.switched_off));
        match &changed {
            Ok(()) => log::info!("start with Windows: {old} → {}", word(on)),
            Err(e) => log::error!("start with Windows: {old} → {} failed ({e})", word(on)),
        }
        changed
    }

    fn write(&self) -> Result<(), String> {
        let command = HSTRING::from(&self.command);
        // With the zero at the end.
        let bytes = (command.len() as u32 + 1) * 2;
        check(unsafe {
            RegSetKeyValueW(HKEY_CURRENT_USER, &self.run, VALUE, REG_SZ.0, Some(command.as_ptr().cast()), bytes)
        })
    }
}

fn check(result: WIN32_ERROR) -> Result<(), String> {
    if result == ERROR_SUCCESS { Ok(()) } else { Err(windows::core::Error::from(result.to_hresult()).message()) }
}

fn delete(key: &HSTRING) -> Result<(), String> {
    match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key, VALUE) } {
        ERROR_FILE_NOT_FOUND => Ok(()),
        result => check(result),
    }
}

/// `None` if it is not there, or not of this kind.
fn read(key: &HSTRING, kind: u32) -> Option<Vec<u8>> {
    let kind = windows::Win32::System::Registry::REG_ROUTINE_FLAGS(kind);
    let mut size = 0;
    check(unsafe { RegGetValueW(HKEY_CURRENT_USER, key, VALUE, kind, None, None, Some(&mut size)) }).ok()?;
    let mut bytes = vec![0; size as usize];
    let to = Some(bytes.as_mut_ptr().cast());
    check(unsafe { RegGetValueW(HKEY_CURRENT_USER, key, VALUE, kind, None, to, Some(&mut size)) }).ok()?;
    bytes.truncate(size as usize);
    Some(bytes)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use windows::Win32::System::Registry::{REG_BINARY, REG_VALUE_TYPE, RegDeleteTreeW};
    use windows::core::PCWSTR;

    /// A key of its own instead of the one that Windows uses.
    pub struct Key(String);

    impl Key {
        pub fn new(test: &str) -> Self {
            Self(format!(r"Software\Voicemeeter Router test {} {test}", std::process::id()))
        }

        pub fn startup(&self) -> Startup {
            Startup::at(&self.0, Path::new(r"C:\Some folder\voicemeeter-router.exe"))
        }
    }

    impl Drop for Key {
        fn drop(&mut self) {
            // SAFETY: only the key of this test.
            unsafe { _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(&self.0)) };
        }
    }

    fn put(key: &HSTRING, name: PCWSTR, kind: REG_VALUE_TYPE, bytes: &[u8]) {
        let result = unsafe {
            RegSetKeyValueW(HKEY_CURRENT_USER, key, name, kind.0, Some(bytes.as_ptr().cast()), bytes.len() as u32)
        };
        assert_eq!(result, ERROR_SUCCESS);
    }

    fn text(text: &str) -> Vec<u8> {
        text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
    }

    fn note(first: u8) -> [u8; 12] {
        std::array::from_fn(|i| if i == 0 { first } else { 0 })
    }

    #[test]
    fn the_tick_shows_what_windows_does() {
        let key = Key::new("tick");
        let startup = key.startup();
        let command = r#""C:\Some folder\voicemeeter-router.exe" --hidden"#;
        assert!(!startup.is_on());
        assert_eq!(startup.switch(false), Ok(()), "off already");

        startup.switch(true).unwrap();
        assert!(startup.is_on());
        assert_eq!(read(&startup.run, RRF_RT_REG_SZ.0), Some(text(command)));

        // Other notes than "switched off".
        for (first, on) in [(2, true), (3, false), (6, true)] {
            put(&startup.switched_off, VALUE, REG_BINARY, &note(first));
            assert_eq!(startup.is_on(), on, "{first}");
        }
        put(&startup.switched_off, VALUE, REG_BINARY, &note(3));
        startup.switch(true).unwrap();
        assert!(startup.is_on());
        assert_eq!(read(&startup.switched_off, RRF_RT_REG_BINARY.0), None);

        for (other, on) in [
            (command.to_uppercase(), true),
            (command.replace("Some folder", "Other folder"), false),
            (command.replace(" --hidden", ""), false),
            (String::new(), false),
        ] {
            put(&startup.run, VALUE, REG_SZ, &text(&other));
            assert_eq!(startup.is_on(), on, "{other}");
        }

        // Other programs stay as they are.
        put(&startup.run, w!("Other"), REG_SZ, &text("other.exe"));
        put(&startup.switched_off, w!("Other"), REG_BINARY, &note(3));
        put(&startup.switched_off, VALUE, REG_BINARY, &note(3));
        startup.switch(false).unwrap();
        assert!(!startup.is_on());
        assert_eq!(
            (read(&startup.run, RRF_RT_REG_SZ.0), read(&startup.switched_off, RRF_RT_REG_BINARY.0)),
            (None, None)
        );
        for (key, kind) in [(&startup.run, REG_SZ), (&startup.switched_off, REG_BINARY)] {
            let mut found = REG_VALUE_TYPE(0);
            let any = windows::Win32::System::Registry::RRF_RT_ANY;
            let result =
                unsafe { RegGetValueW(HKEY_CURRENT_USER, key, w!("Other"), any, Some(&mut found), None, None) };
            assert_eq!((result, found), (ERROR_SUCCESS, kind));
        }
    }

    #[test]
    fn a_refused_change_has_a_reason() {
        let startup = refused();
        assert!(!startup.switch(true).unwrap_err().is_empty());
        assert!(!startup.is_on());
    }

    /// Windows allows no names of that length.
    pub fn refused() -> Startup {
        Startup::at(&format!(r"Software\{}", "x".repeat(300)), Path::new("a.exe"))
    }
}
