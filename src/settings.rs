//! The settings file. Format: contracts/settings-and-log.md.

use crate::mixer::{MAX_LEVEL, MIN_LEVEL};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WindowsRename {
    #[default]
    Ask,
    Both,
    VoicemeeterOnly,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Words {
    pub strip: String,
    pub bus: String,
}

impl Default for Words {
    fn default() -> Self {
        Self { strip: "Strip".into(), bus: "Bus".into() }
    }
}

impl Words {
    /// Removes surrounding spaces; an empty word becomes the default.
    pub fn tidy(self) -> Self {
        let pick = |word: String, default: String| match word.trim() {
            "" => default,
            word => word.to_owned(),
        };
        let default = Self::default();
        Self { strip: pick(self.strip, default.strip), bus: pick(self.bus, default.bus) }
    }
}

/// Where the faders of the strips and of their cells stand, in dB. Voicemeeter knows only their sum.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Faders {
    pub strips: [f32; 8],
    pub cells: [[f32; 8]; 8],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub windows_rename: WindowsRename,
    /// Draw with the graphics card. Read once, at start.
    pub hardware_acceleration: bool,
    pub words: Words,
    pub faders: Faders,
    #[serde(skip)]
    path: PathBuf,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            windows_rename: WindowsRename::default(),
            hardware_acceleration: true,
            words: Words::default(),
            faders: Faders::default(),
            path: PathBuf::new(),
        }
    }
}

impl Settings {
    /// A missing file gives the defaults. The error names the file and the wrong entry.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("{}\n\n{e}", path.display())),
        };
        let mut settings: Self = toml::from_str(&text).map_err(|e| format!("{}\n\n{e}", path.display()))?;
        let range = MIN_LEVEL..=MAX_LEVEL;
        for (entry, levels) in [
            ("faders.strips", settings.faders.strips.as_slice()),
            ("faders.cells", settings.faders.cells.as_flattened()),
        ] {
            if let Some(wrong) = levels.iter().find(|level| !range.contains(level)) {
                return Err(format!("{}\n\n{entry}: {wrong} is not between -60 and 12", path.display()));
            }
        }
        settings.words = settings.words.tidy();
        settings.path = path.to_owned();
        Ok(settings)
    }

    /// Applies `change` and stores it. If storing fails, nothing changes.
    pub fn change(&mut self, change: impl FnOnce(&mut Self)) -> Result<(), String> {
        let mut new = self.clone();
        change(&mut new);
        new.words = new.words.tidy();
        new.save().map_err(|e| format!("{}: {e}", new.path.display()))?;
        *self = new;
        Ok(())
    }

    fn save(&self) -> io::Result<()> {
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        let text = toml::to_string(self).map_err(io::Error::other)?;
        let temporary = self.path.with_extension("tmp");
        fs::write(&temporary, format!("# windows_rename: \"ask\", \"both\" or \"voicemeeter-only\"\n{text}"))?;
        fs::rename(&temporary, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("vmr-settings-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }
        fn file(&self) -> PathBuf {
            self.0.join("settings.toml")
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn missing_file_gives_defaults_and_creates_nothing() {
        let folder = Folder::new("missing");
        let settings = Settings::load(&folder.file()).unwrap();
        assert_eq!(settings.words, Words { strip: "Strip".into(), bus: "Bus".into() });
        assert_eq!(settings.windows_rename, WindowsRename::Ask);
        assert!(!folder.file().exists());
    }

    #[test]
    fn changes_are_kept() {
        let folder = Folder::new("kept");
        let mut settings = Settings::load(&folder.file()).unwrap();
        settings
            .change(|s| {
                s.words = Words { strip: "  Channel ".into(), bus: "  ".into() };
                s.windows_rename = WindowsRename::VoicemeeterOnly;
                s.hardware_acceleration = false;
                s.faders.strips[2] = -7.5;
                s.faders.cells[7][3] = -28.100002;
            })
            .unwrap();
        assert_eq!(settings.words, Words { strip: "Channel".into(), bus: "Bus".into() });
        assert_eq!(Settings::load(&folder.file()).unwrap(), settings);
    }

    #[test]
    fn missing_entries_give_defaults() {
        let folder = Folder::new("partial");
        fs::write(folder.file(), "[words]\nbus = \"Mix\"\n").unwrap();
        let settings = Settings::load(&folder.file()).unwrap();
        assert_eq!(settings.words, Words { strip: "Strip".into(), bus: "Mix".into() });
        assert!(settings.hardware_acceleration);
    }

    #[test]
    fn wrong_entries_are_named_and_the_file_is_left_alone() {
        let folder = Folder::new("wrong");
        for (text, entry) in [
            ("colour = 1", "colour"),
            ("[words]\nstripp = \"x\"", "stripp"),
            ("[words]\nstrip = 3", "strip = 3"),
            ("windows_rename = \"never\"", "windows_rename = \"never\""),
            ("windows_rename = ", "windows_rename"),
            ("[faders]\nstrips = [0, 0, 0, 13, 0, 0, 0, 0]", "faders.strips: 13"),
            ("[faders]\nstrips = [nan, 0, 0, 0, 0, 0, 0, 0]", "faders.strips: NaN"),
            ("[faders]\nstrips = [0]", "strips = [0]"),
        ] {
            fs::write(folder.file(), text).unwrap();
            let error = Settings::load(&folder.file()).unwrap_err();
            assert!(error.contains(entry) && error.contains("settings.toml"), "{error}");
            assert_eq!(fs::read_to_string(folder.file()).unwrap(), text);
        }
    }

    #[test]
    fn failed_save_changes_nothing() {
        let folder = Folder::new("failed");
        let mut settings = Settings::load(&folder.file()).unwrap();
        fs::create_dir(folder.file()).unwrap();
        assert!(settings.change(|s| s.words.strip = "Channel".into()).unwrap_err().contains("settings.toml"));
        assert_eq!(settings.words.strip, "Strip");
    }
}
