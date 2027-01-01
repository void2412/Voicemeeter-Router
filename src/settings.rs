//! The settings file. Format: contracts/settings-and-log.md.

use crate::buffers::CHOICES;
use crate::fx::{self, Effect, Type, Values};
use crate::hotkeys::{self, Hotkey};
use crate::icons::{self, LineIcon};
use crate::mixer::{Line, MAX_LEVEL, MIN_LEVEL};
use crate::remote::{Kind, Output};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::num::NonZeroUsize;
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
    /// "Strip 1" or the word the user chose instead.
    pub fn of(&self, line: Line) -> String {
        match line {
            Line::Strip(i) => format!("{} {}", self.strip, i + 1),
            Line::Bus(i) => format!("{} {}", self.bus, i + 1),
        }
    }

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

/// How the page shows the strips from top to bottom and the buses from left to right, by their numbers from 1.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Order {
    strips: [usize; 8],
    buses: [usize; 8],
}

impl Default for Order {
    fn default() -> Self {
        let order = std::array::from_fn(|i| i + 1);
        Self { strips: order, buses: order }
    }
}

/// Bit depth and sample rate the user chose for a Voicemeeter device in Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedFormat {
    pub bits: u16,
    pub rate: u32,
}

/// A program the user has put under a strip, or only on the Audio Flow page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Application {
    pub title: String,
    /// Counted from 1. `None` if it is only on the Audio Flow page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    strip: Option<usize>,
    /// Other strips to show it under, for a program that plays on several devices of its own choice. Counted from 1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    also: Vec<usize>,
    /// It has not played since; then it goes to the strip once. After that, Windows remembers the strip.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub waiting: bool,
    /// Where it was last seen. Only for its icon.
    #[serde(default, skip_serializing_if = "no_file")]
    pub file: PathBuf,
}

fn no_file(file: &Path) -> bool {
    file.as_os_str().is_empty()
}

impl Application {
    pub fn new(title: String, strip: Option<usize>, waiting: bool) -> Self {
        Self { title, strip: strip.map(|strip| strip + 1), also: Vec::new(), waiting, file: PathBuf::new() }
    }

    /// Counted from 0.
    pub fn strip(&self) -> Option<usize> {
        self.strip.map(|strip| strip - 1)
    }

    /// Keeps it only on the Audio Flow page and under the strips of `also`.
    pub fn clear_strip(&mut self) {
        self.strip = None;
        self.waiting = false;
    }

    /// The other strips it is shown under, counted from 0.
    pub fn also(&self) -> impl Iterator<Item = usize> {
        self.also.iter().map(|strip| strip - 1)
    }

    /// Whether to show it under another strip too, counted from 0.
    pub fn show_also(&mut self, strip: usize, show: bool) {
        self.also.retain(|other| *other != strip + 1);
        if show {
            self.also.push(strip + 1);
            self.also.sort();
        }
    }
}

/// An effect that the user has switched on for a strip or bus.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Use {
    /// The name of the item.
    pub effect: String,
    /// What Voicemeeter gets back when it is switched off, without equal channels.
    before: Values,
}

/// A bus for which the user has chosen how much of the shared reverb or delay it plays.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Return {
    /// From 0, which is off, to 10. The same for `before`.
    pub amount: f32,
    /// What Voicemeeter gets back when the last effect of that kind is switched off.
    pub before: f32,
}

/// The entry of a strip or bus in `Settings::formats`.
pub fn entry(line: Line) -> String {
    match line {
        Line::Strip(i) => format!("strip-{}", i + 1),
        Line::Bus(i) => format!("bus-{}", i + 1),
    }
}

/// The entry of a virtual device in `Settings::buffers`.
fn buffer_entry(vaio: usize) -> String {
    format!("vaio-{}", vaio + 1)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub windows_rename: WindowsRename,
    /// Draw with the graphics card. Read once, at start.
    pub hardware_acceleration: bool,
    /// Whether closing the window hides it. Otherwise it ends the application.
    pub keep_in_tray: bool,
    /// Whether the user was told that the application goes on in the tray.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tray_notice_shown: bool,
    pub words: Words,
    pub faders: Faders,
    order: Order,
    /// `LineIcon::key` of the strips and buses that have one.
    icons: BTreeMap<String, String>,
    /// Buffers of Voicemeeter's virtual devices in samples, as chosen in this application.
    buffers: BTreeMap<String, u32>,
    /// Only of strips and buses whose format was chosen in this application.
    formats: BTreeMap<String, SavedFormat>,
    /// By `programs::key`.
    pub applications: BTreeMap<String, Application>,
    /// Output devices the user put on the Audio Flow page.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outputs: Vec<Output>,
    /// The same for input devices. The name of an ASIO input is its number, from 1.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<Output>,
    /// The items of the Sound Fx page, by name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub effects: BTreeMap<String, Effect>,
    /// Which of them are on, by strip or bus.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    uses: BTreeMap<String, BTreeMap<Type, Use>>,
    /// By `Type::Reverb` or `Type::Delay` and by bus. It is kept for the next time one is switched on.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    returns: BTreeMap<Type, BTreeMap<String, Return>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hotkeys: Vec<Hotkey>,
    /// The item that is being edited, with its unsaved values.
    #[serde(skip)]
    pub draft: Option<(String, Effect)>,
    #[serde(skip)]
    path: PathBuf,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            windows_rename: WindowsRename::default(),
            hardware_acceleration: true,
            keep_in_tray: true,
            tray_notice_shown: false,
            words: Words::default(),
            faders: Faders::default(),
            order: Order::default(),
            icons: BTreeMap::new(),
            buffers: BTreeMap::new(),
            formats: BTreeMap::new(),
            applications: BTreeMap::new(),
            outputs: Vec::new(),
            inputs: Vec::new(),
            effects: BTreeMap::new(),
            uses: BTreeMap::new(),
            returns: BTreeMap::new(),
            hotkeys: Vec::new(),
            draft: None,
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
        for (entry, order) in [("order.strips", settings.order.strips), ("order.buses", settings.order.buses)] {
            if !(1..=8).all(|number| order.contains(&number)) {
                return Err(format!("{}\n\n{entry}: {order:?} is not each number from 1 to 8 once", path.display()));
            }
        }
        let known: Vec<_> = (0..8).flat_map(|i| [entry(Line::Strip(i)), entry(Line::Bus(i))]).collect();
        if let Some(wrong) = settings.formats.keys().find(|name| !known.contains(name)) {
            return Err(format!("{}\n\nformats.{wrong}: there is no such strip or bus", path.display()));
        }
        for (name, icon) in &settings.icons {
            if !known.contains(name) || icons::find(icon).is_none() {
                return Err(format!("{}\n\nicons.{name}: {icon:?} is not possible", path.display()));
            }
        }
        for (name, samples) in &settings.buffers {
            if !(0..8).any(|vaio| *name == buffer_entry(vaio)) || !CHOICES.contains(samples) {
                return Err(format!("{}\n\nbuffers.{name}: {samples} is not possible", path.display()));
            }
        }
        for (name, application) in &settings.applications {
            let mut strips = application.strip.iter().chain(&application.also);
            if strips.any(|strip| !(1..=8).contains(strip))
                || (application.waiting && application.strip.is_none())
                || *name != name.to_lowercase()
                || !name.ends_with(".exe")
            {
                let wrong = "needs a file name in small letters and a strip from 1 to 8";
                return Err(format!("{}\n\napplications.{name:?}: {wrong}", path.display()));
            }
        }
        for (entry, devices) in [("outputs", &settings.outputs), ("inputs", &settings.inputs)] {
            for (i, Output { name, kind }) in devices.iter().enumerate() {
                let is_number = name.parse().is_ok_and(|number: NonZeroUsize| number.to_string() == *name);
                let wrong = if name.trim().is_empty() {
                    "needs a name"
                } else if devices[..i].contains(&devices[i]) {
                    "is there twice"
                } else if entry == "inputs" && *kind == Kind::Asio && !is_number {
                    "needs the number of the ASIO input as its name, from 1"
                } else {
                    continue;
                };
                return Err(format!("{}\n\n{entry}: {name:?} {wrong}", path.display()));
            }
        }
        settings.check_effects().map_err(|e| format!("{}\n\n{e}", path.display()))?;
        hotkeys::check(&settings.hotkeys).map_err(|e| format!("{}\n\n{e}", path.display()))?;
        settings.words = settings.words.tidy();
        settings.path = path.to_owned();
        Ok(settings)
    }

    fn check_effects(&self) -> Result<(), String> {
        for name in self.effects.keys() {
            let wrong = if name.trim().is_empty() {
                "needs a name"
            } else if name.trim() != name {
                "has spaces around its name"
            } else if self.find_effect(name) != Some(name) {
                "has the name of another one"
            } else {
                continue;
            };
            return Err(format!("effects.{name:?} {wrong}"));
        }
        for (place, uses) in &self.uses {
            let line = Line::all().find(|line| entry(*line) == *place);
            let line = line.ok_or_else(|| format!("uses.{place}: there is no such strip or bus"))?;
            for (kind, Use { effect, before }) in uses {
                let wrong = match self.effects.get(effect) {
                    None => Some(format!("there is no effect {effect:?}")),
                    Some(item) if item.kind != *kind => Some(format!("{effect:?} is another kind of effect")),
                    Some(item) if !item.fits(line) => Some(format!("{effect:?} cannot be used there")),
                    Some(_) => fx::expand(*kind, line, before).err().map(|e| format!("before: {e}")),
                };
                if let Some(wrong) = wrong {
                    return Err(format!("uses.{place}.{}: {wrong}", kind.key()));
                }
            }
        }
        for (kind, buses) in &self.returns {
            for (place, choice) in buses {
                let wrong = if kind.shared().is_none() {
                    "only reverb and delay have buses"
                } else if !(0..8).any(|bus| entry(Line::Bus(bus)) == *place) {
                    "there is no such bus"
                } else if ![choice.amount, choice.before].iter().all(|value| (0.0..=10.0).contains(value)) {
                    "amount and before must be between 0 and 10"
                } else {
                    continue;
                };
                return Err(format!("returns.{}.{place}: {wrong}", kind.key()));
            }
        }
        Ok(())
    }

    /// The item that has this name, also if only the case of letters differs.
    pub fn find_effect(&self, name: &str) -> Option<&str> {
        let name = name.trim().to_lowercase();
        self.effects.keys().find(|other| other.to_lowercase() == name).map(String::as_str)
    }

    /// An item with the values it has on the page.
    pub fn effect(&self, name: &str) -> Option<&Effect> {
        match &self.draft {
            Some((edited, effect)) if edited == name => Some(effect),
            _ => self.effects.get(name),
        }
    }

    pub fn rename_effect(&mut self, old: &str, new: &str) {
        if let Some(effect) = self.effects.remove(old) {
            self.effects.insert(new.into(), effect);
        }
        for one in self.uses.values_mut().flat_map(BTreeMap::values_mut).filter(|one| one.effect == old) {
            one.effect = new.into();
        }
        if let Some((name, _)) = self.draft.as_mut().filter(|(name, _)| name == old) {
            *name = new.into();
        }
    }

    /// What is on, with the names of the items.
    pub fn uses(&self) -> impl Iterator<Item = (Line, Type, &str)> {
        Line::all().flat_map(|line| {
            let uses = self.uses.get(&entry(line)).into_iter().flatten();
            uses.map(move |(kind, one)| (line, *kind, one.effect.as_str()))
        })
    }

    /// Where an item is on.
    pub fn places(&self, name: &str) -> Vec<Line> {
        self.uses().filter(|(_, _, effect)| *effect == name).map(|(line, ..)| line).collect()
    }

    pub fn used(&self, line: Line, kind: Type) -> Option<&str> {
        self.uses.get(&entry(line))?.get(&kind).map(|one| one.effect.as_str())
    }

    /// What Voicemeeter gets back when the item there is switched off.
    pub fn before(&self, line: Line, kind: Type) -> Option<Values> {
        fx::expand(kind, line, &self.uses.get(&entry(line))?.get(&kind)?.before).ok()
    }

    pub fn set_use(&mut self, line: Line, kind: Type, effect: &str, before: &Values) {
        let one = Use { effect: effect.into(), before: fx::compact(before) };
        self.uses.entry(entry(line)).or_default().insert(kind, one);
    }

    pub fn remove_use(&mut self, line: Line, kind: Type) {
        if let Some(uses) = self.uses.get_mut(&entry(line)) {
            uses.remove(&kind);
        }
        self.uses.retain(|_, uses| !uses.is_empty());
    }

    /// The buses with a choice for the shared reverb or delay.
    pub fn returns(&self, kind: Type) -> Vec<(usize, Return)> {
        let chosen = |bus| Some((bus, self.returns.get(&kind)?.get(&entry(Line::Bus(bus)))?.clone()));
        (0..8).filter_map(chosen).collect()
    }

    /// `None` forgets the choice.
    pub fn set_return(&mut self, kind: Type, bus: usize, choice: Option<Return>) {
        let (buses, bus) = (self.returns.entry(kind).or_default(), entry(Line::Bus(bus)));
        match choice {
            Some(choice) => _ = buses.insert(bus, choice),
            None => _ = buses.remove(&bus),
        }
        self.returns.retain(|_, buses| !buses.is_empty());
    }

    /// The strips as the page shows them.
    pub fn strips(&self) -> [usize; 8] {
        self.order.strips.map(|number| number - 1)
    }

    /// The buses as the page shows them.
    pub fn buses(&self) -> [usize; 8] {
        self.order.buses.map(|number| number - 1)
    }

    /// Where the page shows it among the strips or buses, from 0.
    pub fn place(&self, line: Line) -> usize {
        let (order, i) = match line {
            Line::Strip(i) => (self.strips(), i),
            Line::Bus(i) => (self.buses(), i),
        };
        order.iter().position(|shown| *shown == i).unwrap()
    }

    /// `gap` counts the gaps between the strips or buses as shown, 0 being before the first.
    pub fn relocate(&mut self, line: Line, gap: usize) {
        let from = self.place(line);
        let order = match line {
            Line::Strip(_) => &mut self.order.strips,
            Line::Bus(_) => &mut self.order.buses,
        };
        if gap > from {
            order[from..gap].rotate_left(1);
        } else {
            order[gap..=from].rotate_right(1);
        }
    }

    pub fn icon(&self, line: Line) -> Option<&'static LineIcon> {
        icons::find(self.icons.get(&entry(line))?)
    }

    pub fn set_icon(&mut self, line: Line, icon: Option<&LineIcon>) {
        match icon {
            Some(icon) => self.icons.insert(entry(line), icon.key.into()),
            None => self.icons.remove(&entry(line)),
        };
    }

    pub fn format(&self, line: Line) -> Option<SavedFormat> {
        self.formats.get(&entry(line)).copied()
    }

    pub fn set_format(&mut self, line: Line, format: SavedFormat) {
        self.formats.insert(entry(line), format);
    }

    pub fn buffer(&self, vaio: usize) -> Option<u32> {
        self.buffers.get(&buffer_entry(vaio)).copied()
    }

    pub fn set_buffer(&mut self, vaio: usize, samples: u32) {
        self.buffers.insert(buffer_entry(vaio), samples);
    }

    /// Where the application keeps its files.
    pub fn folder(&self) -> &Path {
        self.path.parent().unwrap_or(Path::new(""))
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
                s.keep_in_tray = false;
                s.tray_notice_shown = true;
                s.faders.strips[2] = -7.5;
                s.faders.cells[7][3] = -28.100002;
                s.set_format(Line::Bus(0), SavedFormat { bits: 24, rate: 96000 });
                s.set_buffer(5, 3072);
                s.set_icon(Line::Strip(5), icons::find("music"));
                s.set_icon(Line::Bus(1), icons::find("game"));
                s.set_icon(Line::Bus(1), None);
                s.applications.insert("discord.exe".into(), Application::new("Discord".into(), Some(7), true));
            })
            .unwrap();
        assert_eq!(settings.format(Line::Bus(0)), Some(SavedFormat { bits: 24, rate: 96000 }));
        assert_eq!(settings.format(Line::Strip(0)), None);
        assert_eq!((settings.buffer(5), settings.buffer(0)), (Some(3072), None));
        let discord = &settings.applications["discord.exe"];
        assert_eq!((discord.strip(), discord.waiting), (Some(7), true));
        let icon = |line| settings.icon(line).map(|icon| icon.title);
        assert_eq!((icon(Line::Strip(5)), icon(Line::Bus(1))), (Some("Music"), None));
        assert_eq!(settings.words, Words { strip: "Channel".into(), bus: "Bus".into() });
        assert_eq!(Settings::load(&folder.file()).unwrap(), settings);
    }

    #[test]
    fn strips_and_buses_move_to_a_gap_and_stay_there() {
        let folder = Folder::new("order");
        let mut settings = Settings::load(&folder.file()).unwrap();
        // Strip 8 above strip 2, bus 7 right after bus 1, and one to each end.
        settings.change(|s| s.relocate(Line::Strip(7), 1)).unwrap();
        assert_eq!(settings.strips(), [0, 7, 1, 2, 3, 4, 5, 6]);
        settings.change(|s| s.relocate(Line::Bus(6), 1)).unwrap();
        settings.change(|s| s.relocate(Line::Bus(0), 8)).unwrap();
        settings.change(|s| s.relocate(Line::Bus(4), 0)).unwrap();
        assert_eq!(settings.buses(), [4, 6, 1, 2, 3, 5, 7, 0]);
        assert_eq!((settings.place(Line::Strip(7)), settings.place(Line::Bus(0))), (1, 7));
        // The gaps beside it.
        for gap in [1, 2] {
            settings.relocate(Line::Strip(7), gap);
            assert_eq!(settings.strips(), [0, 7, 1, 2, 3, 4, 5, 6]);
        }
        assert_eq!(Settings::load(&folder.file()).unwrap(), settings);
        assert!(fs::read_to_string(folder.file()).unwrap().contains("strips = [1, 8, 2, 3, 4, 5, 6, 7]"));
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
    fn what_was_added_without_a_route_is_kept() {
        let folder = Folder::new("added");
        let mut settings = Settings::load(&folder.file()).unwrap();
        settings.change(|_| ()).unwrap();
        let text = fs::read_to_string(folder.file()).unwrap();
        assert!(!text.contains("outputs") && !text.contains("inputs"), "{text}");

        let device = |kind, name: &str| Output { name: name.into(), kind };
        let mut player = Application::new("Player".into(), None, false);
        player.show_also(2, true);
        settings
            .change(|s| {
                s.applications.insert("player.exe".into(), player);
                s.applications.insert("talk.exe".into(), Application::new("Talk".into(), Some(0), true));
                s.set_buffer(5, 3072);
                // The same name as another kind is another device.
                let speakers = [Kind::Wdm, Kind::Ks, Kind::Mme].map(|kind| device(kind, "Speakers (Example)"));
                s.outputs = [&speakers[..], &[device(Kind::Asio, "Interface")]].concat();
                s.inputs = vec![device(Kind::Wdm, "Microphone (Example)"), device(Kind::Asio, "12")];
            })
            .unwrap();
        assert_eq!(settings.applications["player.exe"].strip(), None);
        assert_eq!(Settings::load(&folder.file()).unwrap(), settings);
        // As in the contract.
        let text = "[applications.\"player.exe\"]\ntitle = \"Player\"\n\n\
                    [[outputs]]\nname = \"Speakers (Example)\"\nkind = \"wdm\"\n\n\
                    [[inputs]]\nname = \"3\"\nkind = \"asio\"\n";
        fs::write(folder.file(), text).unwrap();
        let settings = Settings::load(&folder.file()).unwrap();
        assert_eq!(settings.applications["player.exe"], Application::new("Player".into(), None, false));
        assert_eq!(settings.outputs, [device(Kind::Wdm, "Speakers (Example)")]);
        assert_eq!(settings.inputs, [device(Kind::Asio, "3")]);
    }

    #[test]
    fn effects_and_their_uses_are_kept() {
        let folder = Folder::new("effects");
        let mut settings = Settings::load(&folder.file()).unwrap();
        settings.change(|_| ()).unwrap();
        let text = fs::read_to_string(folder.file()).unwrap();
        assert!(!text.contains("effects") && !text.contains("[uses") && !text.contains("returns"), "{text}");

        let examples = fx::tests::examples();
        settings
            .change(|s| {
                for (i, effect) in examples.iter().enumerate() {
                    let name = format!("Effect \"{i}\"");
                    s.effects.insert(name.clone(), effect.clone());
                    for line in Line::all().filter(|line| effect.fits(*line)) {
                        s.set_use(line, effect.kind, &name, &fx::tests::neutral(effect.kind, line));
                    }
                }
                s.set_return(Type::Delay, 7, Some(Return { amount: 7.3, before: 2.5 }));
            })
            .unwrap();
        assert_eq!(Settings::load(&folder.file()).unwrap(), settings);
        assert_eq!(settings.before(Line::Bus(3), Type::Equalizer).unwrap().len(), 241);
        assert!(!fs::read_to_string(folder.file()).unwrap().contains("EQ.channel[1]"));

        let name = settings.used(Line::Strip(6), Type::VocalRemover).unwrap().to_owned();
        assert_eq!(settings.places(&name), [Line::Strip(6)]);
        settings.draft = Some((name.clone(), Effect::new(Type::VocalRemover)));
        assert_ne!(settings.effect(&name), settings.effects.get(&name));
        settings.change(|s| s.rename_effect(&name, "Singing")).unwrap();
        assert_eq!((settings.places("Singing"), settings.places(&name)), (vec![Line::Strip(6)], vec![]));
        assert_eq!(settings.effect("Singing"), Some(&Effect::new(Type::VocalRemover)));
        assert_eq!((settings.find_effect(" SINGING "), settings.find_effect("Sing")), (Some("Singing"), None));
        settings.change(|s| s.remove_use(Line::Strip(6), Type::VocalRemover)).unwrap();
        assert_eq!(settings.used(Line::Strip(6), Type::VocalRemover), None);
        // The unsaved values stay out of the file.
        let loaded = Settings::load(&folder.file()).unwrap();
        assert_eq!(loaded.effects["Singing"], examples[4]);
    }

    #[test]
    fn hotkeys_are_kept() {
        let folder = Folder::new("hotkeys");
        let mut settings = Settings::load(&folder.file()).unwrap();
        settings.change(|_| ()).unwrap();
        assert!(!fs::read_to_string(folder.file()).unwrap().contains("hotkeys"));
        // As in the contract.
        let text = "[[hotkeys]]\naction = \"push-to-talk\"\nkeys = [\"Ctrl\", \"M\"]\n\
                    apply_to = [\"strip-2\", \"strip-1/bus-6\"]\n\n\
                    [[hotkeys]]\naction = \"open-mixer\"\nkeys = [\"F13\"]\n";
        fs::write(folder.file(), text).unwrap();
        let mut settings = Settings::load(&folder.file()).unwrap();
        assert_eq!(settings.hotkeys.len(), 2);
        settings.change(|_| ()).unwrap();
        let saved = fs::read_to_string(folder.file()).unwrap();
        assert!(saved.contains(text), "{saved}");
        assert_eq!(Settings::load(&folder.file()).unwrap(), settings);
        settings.change(|s| s.hotkeys.truncate(1)).unwrap();
        assert_eq!(Settings::load(&folder.file()).unwrap().hotkeys, settings.hotkeys);
    }

    #[test]
    fn closing_hides_unless_the_file_says_otherwise() {
        let folder = Folder::new("keep-in-tray");
        for (text, keep) in [("hardware_acceleration = true", true), ("keep_in_tray = false", false)] {
            fs::write(folder.file(), text).unwrap();
            assert_eq!(Settings::load(&folder.file()).unwrap().keep_in_tray, keep);
        }
        fs::write(folder.file(), "keep_in_tray = \"no\"").unwrap();
        assert!(Settings::load(&folder.file()).unwrap_err().contains("keep_in_tray"));
    }

    #[test]
    fn wrong_effects_are_named() {
        let folder = Folder::new("wrong-effects");
        let limiter = "[effects.Soft]\nkind = \"limiter\"\nlevel = -30\n";
        let with = |more: &str| format!("{limiter}{more}");
        let used = |place: &str, before: &str| with(&format!("[uses.{place}]\neffect = \"Soft\"\nbefore = {before}"));
        // As in the contract.
        fs::write(folder.file(), used("strip-1.limiter", "{ Limit = 12.0 }")).unwrap();
        let settings = Settings::load(&folder.file()).unwrap();
        assert_eq!(settings.before(Line::Strip(0), Type::Limiter), Some(Values::from([("Limit".into(), 12.)])));
        for (text, entry) in [
            (limiter.replace("Soft", "\" \""), "effects.\" \" needs a name"),
            (limiter.replace("Soft", "\"Soft \""), "effects.\"Soft \" has spaces"),
            (with(&limiter.replace("Soft", "sOFT")), "has the name of another one"),
            (limiter.replace("limiter", "limitter"), "limitter"),
            (limiter.replace("-30", "-41"), "level: -41"),
            (used("strip-9.limiter", "{ Limit = 12.0 }"), "uses.strip-9"),
            (used("strip-1.limitter", "{ Limit = 12.0 }"), "limitter"),
            (used("strip-1.compressor", "{ Limit = 12.0 }"), "uses.strip-1.compressor: \"Soft\" is another kind"),
            (used("bus-1.limiter", "{ Limit = 12.0 }"), "uses.bus-1.limiter: \"Soft\" cannot be used there"),
            (used("strip-1.limiter", "{}"), "uses.strip-1.limiter: before: \"Limit\" is missing"),
            (used("strip-1.limiter", "{ Limit = 12.0, Gain = 1 }"), "\"Gain\" is not known"),
            (used("strip-1.limiter", "{ Limit = nan }"), "\"Limit\" is not a number"),
            ("[returns.limiter]\nbus-1 = { amount = 3.0, before = 0.0 }".into(), "returns.limiter.bus-1"),
            ("[returns.reverb]\nstrip-1 = { amount = 3.0, before = 0.0 }".into(), "returns.reverb.strip-1"),
            (
                "[returns.reverb]\nbus-1 = { amount = 3.0, before = 11.0 }".into(),
                "returns.reverb.bus-1: amount and before",
            ),
            (
                "[returns.reverb]\nbus-1 = { amount = nan, before = 0.0 }".into(),
                "returns.reverb.bus-1: amount and before",
            ),
            (used("strip-1.limiter", "{ Limit = 1 }").replace("\"Soft\"", "\"Hard\""), "there is no effect \"Hard\""),
        ] {
            fs::write(folder.file(), &text).unwrap();
            let error = Settings::load(&folder.file()).unwrap_err();
            assert!(error.contains(entry) && error.contains("settings.toml"), "{text}\n{error}");
        }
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
            ("[order]\nstrips = [1, 2, 3, 4, 5, 6, 7, 7]", "order.strips: [1, 2, 3, 4, 5, 6, 7, 7]"),
            ("[order]\nbuses = [0, 1, 2, 3, 4, 5, 6, 7]", "order.buses"),
            ("[order]\nbuses = [1, 2]", "buses = [1, 2]"),
            ("[formats.bus-9]\nbits = 16\nrate = 48000", "formats.bus-9"),
            ("[formats.bus-1]\nbits = 16", "formats.bus-1"),
            ("[applications]\n\"a.exe\" = { title = \"A\", strip = 9 }", "applications.\"a.exe\""),
            ("[applications]\n\"a.exe\" = { title = \"A\", strip = 1, also = [0] }", "applications.\"a.exe\""),
            ("[applications]\n\"A.exe\" = { title = \"A\", strip = 1 }", "applications.\"A.exe\""),
            ("[applications]\n\"a.exe\" = { title = \"A\", waiting = true }", "applications.\"a.exe\""),
            ("[[outputs]]\nname = \"A\"\nkind = \"usb\"", "kind = \"usb\""),
            ("[[outputs]]\nname = \"A\"", "[[outputs]]"),
            ("[[outputs]]\nname = \" \"\nkind = \"wdm\"", "outputs: \" \" needs a name"),
            (
                "outputs = [{ name = \"A\", kind = \"ks\" }, { name = \"A\", kind = \"ks\" }]",
                "outputs: \"A\" is there twice",
            ),
            (
                "inputs = [{ name = \"2\", kind = \"asio\" }, { name = \"2\", kind = \"asio\" }]",
                "inputs: \"2\" is there twice",
            ),
            ("[[inputs]]\nname = \"0\"\nkind = \"asio\"", "inputs: \"0\" needs the number"),
            ("[[inputs]]\nname = \"02\"\nkind = \"asio\"", "inputs: \"02\" needs the number"),
            ("[[inputs]]\nname = \"Interface\"\nkind = \"asio\"", "inputs: \"Interface\" needs the number"),
            ("[icons]\nstrip-9 = \"music\"", "icons.strip-9"),
            ("[icons]\nstrip-1 = \"musik\"", "icons.strip-1: \"musik\""),
            ("[buffers]\nvaio-9 = 7168", "buffers.vaio-9"),
            ("[buffers]\nvaio-1 = 7000", "buffers.vaio-1: 7000"),
            ("[[hotkeys]]\nkeys = [\"M\"]", "action"),
            ("[[hotkeys]]\naction = \"mute\"", "action = \"mute\""),
            ("[[hotkeys]]\naction = \"toggle-mute\"\nkeys = [\"Tab\"]", "there is no key \"Tab\""),
            ("[[hotkeys]]\naction = \"toggle-mute\"\napply_to = [\"strip-9\"]", "there is no \"strip-9\""),
            (
                "[[hotkeys]]\naction = \"open-mixer\"\n[[hotkeys]]\naction = \"toggle-mute\"\nkeys = [\"M\", \"m\"]",
                "hotkeys, number 2: M is there twice",
            ),
        ] {
            fs::write(folder.file(), text).unwrap();
            let error = Settings::load(&folder.file()).unwrap_err();
            assert!(error.contains(entry) && error.contains("settings.toml"), "{error}");
            assert_eq!(fs::read_to_string(folder.file()).unwrap(), text);
        }
    }

    #[test]
    fn a_failed_hotkey_edit_preserves_the_existing_file() {
        let folder = Folder::new("hotkey-edit");
        let file = folder.file();
        let text = "[[hotkeys]]\naction = 'push-to-talk'\nkeys = ['M']\napply_to = ['strip-1']\n";
        fs::write(&file, text).unwrap();
        let mut settings = Settings::load(&file).unwrap();
        fs::create_dir(file.with_extension("tmp")).unwrap();
        assert!(settings.change(|s| s.hotkeys.clear()).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), text);
        assert_eq!(settings, Settings::load(&file).unwrap());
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
