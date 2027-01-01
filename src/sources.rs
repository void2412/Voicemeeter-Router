//! What plays into each strip: its input device and the programs, with the volume Windows has for them.

use crate::device_names::place;
use crate::mics::Device;
use crate::mixer::{Line, Mixer};
use crate::programs::{Change, Endpoint, Item, Listing, Programs, SYSTEM_SOUNDS, Volume};
use crate::remote::{Kind, Output};
use crate::settings::{Application, Settings};
use gpui_kit::{App, Entity, Image, ImageFormat};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a volume set here counts more than an older one Windows still reports.
const CONFIRM: Duration = Duration::from_secs(1);
/// By then, a program that is playing has moved to its new device.
const MOVE: Duration = Duration::from_secs(3);
/// How long the sound from before a move may still be heard at the old device.
const LEAVE: Duration = Duration::from_secs(1);
/// A program that has been silent on a device for this much longer than on another one has left it.
const RECENT: Duration = Duration::from_secs(10);
/// Peaks above this are sound, -80 dB.
const SOUND: f32 = 0.0001;
/// How many times a program must be heard with a sound of its own before that counts, 0.2 s. When a program begins to
/// record another one, their peaks differ for a moment.
const OWN: usize = 10;

/// Why a program cannot be put under a strip.
pub const NO_DEVICE: &str = "Windows has no playback device for this strip, or it is disabled.";

/// One line under a strip.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub title: String,
    /// By `programs::key`; `None` for an input device.
    pub program: Option<String>,
    pub volume: Result<(Item, Volume), &'static str>,
}

/// A change for Windows.
#[derive(Clone, Debug, PartialEq)]
pub enum Write {
    Volume {
        item: Item,
        title: String,
        place: String,
        old: Volume,
        new: Volume,
    },
    /// `old` and `new` are for the log.
    Route {
        program: String,
        title: String,
        device: Option<String>,
        old: String,
        new: String,
    },
}

impl Write {
    /// Carries it out and logs it.
    pub fn send(&self, programs: &dyn Programs) -> Result<(), String> {
        let (change, done) = match self {
            Self::Volume { item, title, place, old, new } => {
                let show = |v: &Volume| format!("{:.0}%{}", v.level * 100., if v.mute { ", muted" } else { "" });
                let change = format!("Windows volume of {title:?}{place}: {} → {}", show(old), show(new));
                let level = (new.level != old.level).then_some(new.level);
                let mute = (new.mute != old.mute).then_some(new.mute);
                (change, programs.set_volume(item, Change { level, mute }))
            }
            Self::Route { program, title, device, old, new } => {
                (format!("Windows device of {title:?}: {old} → {new}"), programs.route(program, device.as_deref()))
            }
        };
        match &done {
            Ok(()) => log::info!("{change}"),
            Err(e) => log::error!("{change} failed ({e})"),
        }
        done.map_err(|e| match self {
            Self::Volume { title, .. } => format!("The volume of {title} cannot be changed: {e}"),
            Self::Route { title, .. } => format!("{title} cannot be moved: {e}"),
        })
    }
}

/// Several connections count as one: as loud as the loudest, and muted if all are.
fn both(a: Volume, b: Volume) -> Volume {
    Volume { level: a.level.max(b.level), mute: a.mute && b.mute }
}

struct Asked {
    volume: Volume,
    at: Instant,
}

struct Move {
    program: String,
    title: String,
    device: String,
    at: Instant,
}

#[derive(Default)]
pub struct Sources {
    listing: Listing,
    /// The playback device of each strip.
    devices: BTreeMap<usize, String>,
    /// When each program was last heard on each device.
    heard: HashMap<String, BTreeMap<String, Instant>>,
    /// How many times a program was heard on a device since it last repeated the sound of another one.
    own: HashMap<Item, usize>,
    /// Volumes set here that Windows has not reported yet.
    asked: HashMap<Item, Asked>,
    writes: Vec<Write>,
    /// Programs that were sent to another device.
    moves: Vec<Move>,
    /// When programs were sent away from devices. Windows keeps those connections until the program closes, so they do not
    /// count while they are silent.
    left: HashMap<(String, String), Instant>,
    /// `None` for a program without one.
    icons: HashMap<String, Option<Arc<Image>>>,
    /// Saved programs whose file is gone.
    missing: HashSet<String>,
}

/// Reads the icons of programs. Slow; call it in the background.
pub fn read_icons(programs: &dyn Programs, files: Vec<(String, PathBuf)>) -> Vec<(String, Option<Arc<Image>>)> {
    let image = |file: PathBuf| Some(Arc::new(Image::from_bytes(ImageFormat::Bmp, programs.icon(&file)?)));
    files.into_iter().map(|(program, file)| (program, image(file))).collect()
}

/// The programs whose file is gone. Slow, as `read_icons`.
pub fn find_missing(files: Vec<(String, PathBuf)>) -> HashSet<String> {
    // shortcut: files on another computer are never missing, because asking takes seconds while it is off; mapped drives
    // are still asked, so leave them out too if they turn out slow.
    let is_remote = |file: &PathBuf| file.to_string_lossy().starts_with(r"\\");
    // A file that may not be read is not gone.
    let gone = files.into_iter().filter(|(_, file)| !is_remote(file) && matches!(file.try_exists(), Ok(false)));
    gone.map(|(program, _)| program).collect()
}

/// `Sources::add`, for the pages.
pub fn add_program(
    sources: &Entity<Sources>,
    settings: &Entity<Settings>,
    (program, title): (&str, &str),
    file: Option<PathBuf>,
    strip: usize,
    cx: &mut App,
) -> Result<(), String> {
    let now = cx.background_executor().now();
    settings.update(cx, |settings, cx| {
        cx.notify();
        sources.update(cx, |sources, cx| {
            cx.notify();
            sources.add(settings, (program, title), file, strip, now)
        })
    })
}

impl Sources {
    pub fn icon(&self, program: &str) -> Option<Arc<Image>> {
        self.icons.get(program).cloned().flatten()
    }

    pub fn add_icons(&mut self, icons: Vec<(String, Option<Arc<Image>>)>) {
        self.icons.extend(icons);
    }

    /// The files of the programs whose icons have not been read yet.
    pub fn without_icon(&self, settings: &Settings) -> Vec<(String, PathBuf)> {
        let open = self.listing.sessions.iter().map(|session| (session.program.clone(), session.file.clone()));
        let saved = settings.applications.iter().map(|(program, saved)| (program.clone(), saved.file.clone()));
        let mut files: BTreeMap<String, PathBuf> = saved.chain(open).collect();
        files.retain(|program, file| !self.icons.contains_key(program) && !file.as_os_str().is_empty());
        files.into_iter().collect()
    }

    /// The files of the saved programs that are not open.
    pub fn closed_files(&self, settings: &Settings) -> Vec<(String, PathBuf)> {
        let closed = settings
            .applications
            .iter()
            .filter(|(program, saved)| !self.is_open(program) && !saved.file.as_os_str().is_empty());
        closed.map(|(program, saved)| (program.clone(), saved.file.clone())).collect()
    }

    /// Whether this is new.
    pub fn set_missing(&mut self, missing: HashSet<String>) -> bool {
        let is_new = self.missing != missing;
        self.missing = missing;
        is_new
    }

    /// The saved programs that run from another file now, as after an update.
    pub fn moved_files(&self, settings: &Settings) -> Vec<(String, PathBuf)> {
        let moved = settings.applications.iter().filter_map(|(program, saved)| {
            let files = || self.listing.sessions.iter().filter(|s| s.program == *program).map(|s| &s.file);
            let is_known = saved.file.as_os_str().is_empty() || files().any(|file| *file == saved.file);
            let new = files().find(|file| !file.as_os_str().is_empty()).filter(|_| !is_known)?;
            Some((program.clone(), new.clone()))
        });
        moved.collect()
    }

    /// Puts a program under a strip. One that has not opened a device yet follows when it does.
    pub fn add(
        &mut self,
        settings: &mut Settings,
        (program, title): (&str, &str),
        file: Option<PathBuf>,
        strip: usize,
        now: Instant,
    ) -> Result<(), String> {
        if !self.has_device(strip) {
            return Err(NO_DEVICE.into());
        }
        let waiting = !self.is_open(program);
        let mut application = Application::new(title.into(), Some(strip), waiting);
        let old = settings.applications.get(program);
        old.into_iter().flat_map(Application::also).for_each(|strip| application.show_also(strip, true));
        let old = old.map(|old| old.file.clone());
        application.file = file.or_else(|| self.file(program)).or(old).unwrap_or_default();
        settings
            .change(|s| drop(s.applications.insert(program.into(), application)))
            .map_err(|e| format!("The settings cannot be saved: {e}"))?;
        if !waiting {
            self.route(program, Some(strip), now);
        }
        Ok(())
    }

    /// Whether Windows sends a program to the device of a strip. Otherwise it plays there by its own choice.
    pub fn is_sent_to(&self, program: &str, strip: usize) -> bool {
        self.devices.get(&strip) == Some(self.listing.chosen.get(program).unwrap_or(&self.listing.default))
    }

    /// Takes a program away from a strip: back to the default device, or only no longer shown there.
    pub fn take_away(
        &mut self,
        settings: &mut Settings,
        (program, title): (&str, &str),
        strip: usize,
        now: Instant,
    ) -> Result<(), String> {
        let saved = settings.applications.get(program).cloned();
        let is_also = saved.iter().flat_map(Application::also).any(|also| also == strip);
        let mut application = saved.unwrap_or_else(|| {
            let mut new = Application::new(title.into(), None, false);
            new.file = self.file(program).unwrap_or_default();
            new
        });
        if is_also {
            application.show_also(strip, false)
        } else {
            application.clear_strip()
        }
        settings
            .change(|s| drop(s.applications.insert(program.into(), application)))
            .map_err(|e| format!("The settings cannot be saved: {e}"))?;
        if !is_also && self.is_open(program) {
            self.route(program, None, now);
        }
        Ok(())
    }

    fn file(&self, program: &str) -> Option<PathBuf> {
        self.listing.sessions.iter().find(|session| session.program == program).map(|session| session.file.clone())
    }

    pub fn set_devices(&mut self, devices: BTreeMap<usize, String>) {
        self.devices = devices;
    }

    /// Takes over what Windows reports. Returns whether that is something new, and whether to read again soon.
    pub fn update(&mut self, listing: Listing, now: Instant) -> (bool, bool) {
        let changed = self.listing != listing;
        self.listing = listing;
        self.heard.retain(|program, _| self.listing.sessions.iter().any(|session| session.program == *program));
        // One that still plays after the move, or again, is there by the program's own choice.
        self.left.retain(|(program, device), at| {
            let mut sessions = self.listing.sessions.iter().filter(|s| (&s.program, &s.device) == (program, device));
            now < *at + MOVE || !sessions.any(|session| session.active)
        });
        let mut asked = std::mem::take(&mut self.asked);
        asked.retain(|item, asked| self.reported(item) != Some(asked.volume) && now < asked.at + CONFIRM);
        self.asked = asked;
        (changed, !self.asked.is_empty())
    }

    /// Takes over how loud each connection is. Returns whether a program now belongs elsewhere.
    ///
    /// A program that records another one, as Discord does with games for its clips, has a connection where that one
    /// plays. Windows does not mark it, but its peak is exactly that of the recorded one.
    // shortcut: which of the two is recorded is not known, so a recorded program does not count as heard either and is
    // shown where Windows sends it, compare further if recorded programs that choose their own device matter
    pub fn hear(&mut self, sounds: &[(Item, f32)], now: Instant) -> bool {
        let is_copy = |program: &str, device: &str, peak: f32| {
            sounds.iter().any(|(item, other)| {
                matches!(item, Item::Program { program: p, device: d } if p != program && d == device) && *other == peak
            })
        };
        let mut own = HashMap::new();
        for (item, peak) in sounds.iter().filter(|(_, peak)| *peak > SOUND) {
            let Item::Program { program, device } = item else { continue };
            *own.entry(item).or_insert(false) |= !is_copy(program, device, *peak);
        }
        let mut changed = false;
        for (item, own) in own {
            let Item::Program { program, device } = item else { continue };
            let leaving = |entry: &Move| entry.program == *program && now + MOVE < entry.at + LEAVE;
            if !own || self.moves.iter().any(leaving) || !self.is_open(program) {
                self.own.remove(item);
                continue;
            }
            let times = self.own.entry(item.clone()).or_default();
            *times += 1;
            if *times >= OWN {
                let before = self.devices_of(program);
                self.heard.entry(program.clone()).or_default().insert(device.clone(), now);
                changed |= before != self.devices_of(program);
            }
        }
        changed
    }

    /// The devices where a program was heard last.
    fn heard_on(&self, program: &str) -> BTreeSet<String> {
        let Some(heard) = self.heard.get(program) else { return BTreeSet::new() };
        let last = heard.values().max().copied();
        heard.iter().filter(|(_, at)| Some(**at + RECENT) > last).map(|(device, _)| device.clone()).collect()
    }

    /// The name of the stream of a program on a device, if it has one that is used only there.
    fn stream_on(&self, program: &str, device: &str) -> Option<&str> {
        let sessions = || self.listing.sessions.iter().filter(|session| session.program == program);
        let name = &sessions().find(|session| session.device == device)?.stream;
        let is_only = sessions().all(|session| (session.device == device) == (session.stream == *name));
        (is_only && !name.is_empty()).then_some(name)
    }

    /// The devices of a program: each one it is connected to, as in Voicemeeter's audio map, also if it is silent or only
    /// records another program there; and the one where it belongs.
    // shortcut: a program that opens every device, as Steam does, is at all of them, leave out the silent ones if that is
    // too much
    fn devices_of(&self, program: &str) -> BTreeSet<String> {
        let sessions = self.listing.sessions.iter().filter(|s| s.program == program && s.active);
        let active: BTreeSet<String> = sessions.map(|session| session.device.clone()).collect();
        // Windows' own sounds have a connection to every device.
        let is_old =
            |device: &String| program == SYSTEM_SOUNDS || self.left.contains_key(&(program.to_owned(), device.clone()));
        let connected = self.listing.sessions.iter().filter(|s| s.program == program);
        let connected = connected.filter(|s| s.active || !is_old(&s.device)).map(|session| session.device.clone());
        let heard = self.heard_on(program);
        let chosen: BTreeSet<String> = self.listing.chosen.get(program).cloned().into_iter().collect();
        // One that names its streams has several, so one that plays says nothing about the others: it stays at each.
        // shortcut: a stream that is changed to another device in the program stays at the old one too until the program
        // closes or is moved, forget it earlier if programs give each stream a name of its own
        if self.listing.sessions.iter().any(|session| session.program == program && !session.stream.is_empty()) {
            let ever = self.heard.get(program).into_iter().flat_map(|heard| heard.keys().cloned());
            let all: BTreeSet<String> = ever.chain(chosen.clone()).chain(connected.clone()).collect();
            if !all.is_empty() {
                return all;
            }
        }
        let playing: BTreeSet<String> = heard.intersection(&active).cloned().collect();
        // The best evidence first.
        let belongs = [playing, chosen, heard].into_iter().find(|devices| !devices.is_empty());
        let mut devices: BTreeSet<String> = belongs.into_iter().flatten().chain(connected).collect();
        if devices.is_empty() {
            devices.insert(self.listing.default.clone());
        }
        devices
    }

    /// The programs that have opened a device, with their titles.
    pub fn programs(&self) -> BTreeMap<&str, &str> {
        let programs = self.listing.sessions.iter().map(|s| (s.program.as_str(), s.title.as_str()));
        programs.filter(|(program, _)| *program != SYSTEM_SOUNDS).collect()
    }

    pub fn is_open(&self, program: &str) -> bool {
        self.listing.sessions.iter().any(|session| session.program == program)
    }

    /// Whether a program has opened the device of a strip. It may not have played there.
    pub fn is_connected(&self, program: &str, strip: usize) -> bool {
        let device = self.devices.get(&strip);
        self.listing.sessions.iter().any(|session| session.program == program && Some(&session.device) == device)
    }

    /// The strips a program is shown under.
    pub fn strips_of(&self, program: &str, settings: &Settings) -> Vec<usize> {
        let saved = settings.applications.get(program);
        let mut strips: BTreeSet<usize> = saved.into_iter().flat_map(Application::also).collect();
        if self.is_open(program) {
            let devices = self.devices_of(program);
            strips.extend(self.devices.iter().filter(|(_, device)| devices.contains(*device)).map(|(strip, _)| *strip));
        } else {
            strips.extend(saved.and_then(Application::strip));
        }
        strips.into_iter().collect()
    }

    /// Every program that has opened a device or was added, by title, with its key, its title and why it does not play.
    pub fn all<'a>(&'a self, settings: &'a Settings) -> Vec<(&'a str, &'a str, Option<&'static str>)> {
        let sounds = self.is_open(SYSTEM_SOUNDS).then_some((SYSTEM_SOUNDS, "System sounds"));
        let open = self.programs().into_iter().chain(sounds).map(|(program, title)| (program, title, None));
        let closed = settings.applications.iter().filter(|(program, _)| !self.is_open(program));
        let closed = closed.map(|(program, application)| {
            let note = match (self.missing.contains(program), application.waiting) {
                (true, _) => "Missing",
                (false, true) => "Waiting",
                (false, false) => "Not playing",
            };
            (program.as_str(), application.title.as_str(), Some(note))
        });
        let mut all: Vec<_> = open.chain(closed).collect();
        all.sort_by_key(|(_, title, _)| title.to_lowercase());
        all
    }

    /// What is under a strip: its input device first, then the programs by title.
    pub fn of(&self, strip: usize, mixer: &Mixer, settings: &Settings) -> Vec<Source> {
        let mut sources: Vec<Source> = self.input(strip, mixer).into_iter().collect();
        for (program, title, note) in self.all(settings) {
            if self.strips_of(program, settings).contains(&strip) {
                let device = self.devices.get(&strip).cloned().unwrap_or_default();
                let title = self.stream_on(program, &device).unwrap_or(title);
                let item = Item::Program { program: program.into(), device: device.clone() };
                let volume = self.volume(&item).map(|volume| (item, volume)).ok_or(note.unwrap_or("Not playing"));
                sources.push(Source { title: title.into(), program: Some(program.into()), volume });
            }
        }
        sources
    }

    fn input(&self, strip: usize, mixer: &Mixer) -> Option<Source> {
        let line = Line::Strip(strip);
        if !Mixer::allows(line, Kind::Wdm) {
            return None;
        }
        let name = mixer.device(line);
        if name.is_empty() {
            let sides = [mixer.patch(2 * strip), mixer.patch(2 * strip + 1)];
            if !mixer.uses_asio() || sides == [0, 0] {
                return None;
            }
            let [left, right] = sides.map(|input| if input == 0 { "-".into() } else { input.to_string() });
            let title = format!("ASIO {left} | {right} · {}", mixer.device(Line::Bus(0)));
            return Some(Source { title, program: None, volume: Err("No volume") });
        }
        let device = mixer.device_with_kind(line).filter(|_| mixer.device_available(line));
        let volume =
            device.ok_or("Unavailable").and_then(|device| self.device_volume(&device, false).ok_or("No volume"));
        Some(Source { title: name, program: None, volume })
    }

    /// The volume Windows has for a microphone or a playback device. ASIO and KS pass it by.
    pub fn device_volume(&self, device: &Output, playback: bool) -> Option<(Item, Volume)> {
        if matches!(device.kind, Kind::Asio | Kind::Ks) {
            return None;
        }
        // MME cuts names off after 31 characters.
        let name = &device.name;
        let same = |other: &str| name == other || (name.len() >= 31 && other.starts_with(name));
        let devices = if playback { &self.listing.outputs } else { &self.listing.microphones };
        let item = Item::Device(devices.iter().find(|device| same(&device.name))?.id.clone());
        self.volume(&item).map(|volume| (item, volume))
    }

    /// The volume of a program on all its devices: the loudest, and muted if all are. `None` if it has opened none.
    pub fn program_volume(&self, program: &str) -> Option<(Vec<Item>, Volume)> {
        let sessions = self.listing.sessions.iter().filter(|session| session.program == program);
        let devices: BTreeSet<&String> = sessions.map(|session| &session.device).collect();
        let item = |device: &String| Item::Program { program: program.into(), device: device.clone() };
        let items: Vec<Item> = devices.into_iter().map(item).collect();
        let volume = items.iter().filter_map(|item| self.volume(item)).reduce(both)?;
        Some((items, volume))
    }

    /// The connection of a program to the device of a strip, and its volume.
    pub fn program_on(&self, program: &str, strip: usize) -> Option<(Item, Volume)> {
        let item = Item::Program { program: program.into(), device: self.devices.get(&strip)?.clone() };
        self.volume(&item).map(|volume| (item, volume))
    }

    /// The playback devices that are connected.
    pub fn outputs(&self) -> Vec<Device> {
        let devices = self.listing.outputs.iter();
        let mut devices: Vec<_> =
            devices.map(|device| Device { id: device.id.clone(), name: device.name.clone() }).collect();
        devices.sort_by_cached_key(|device| device.name.to_lowercase());
        devices
    }

    /// The microphone or playback device with this id.
    fn endpoint(&self, id: &str) -> Option<&Endpoint> {
        self.listing.microphones.iter().chain(&self.listing.outputs).find(|device| device.id == id)
    }

    fn reported(&self, item: &Item) -> Option<Volume> {
        match item {
            Item::Device(id) => self.endpoint(id).map(|device| device.volume),
            // Several windows of one program count as one, by the loudest.
            Item::Program { program, device } => {
                let sessions = self.listing.sessions.iter().filter(|s| (&s.program, &s.device) == (program, device));
                sessions.map(|s| s.volume).reduce(both)
            }
        }
    }

    /// The volume to show: what the user asked for, until Windows reports it.
    fn volume(&self, item: &Item) -> Option<Volume> {
        let reported = self.reported(item)?;
        Some(self.asked.get(item).map_or(reported, |asked| asked.volume))
    }

    fn set(&mut self, item: Item, now: Instant, change: impl FnOnce(&mut Volume)) {
        let Some(old) = self.volume(&item) else { return };
        let mut new = old;
        change(&mut new);
        if new == old {
            return;
        }
        let title = match &item {
            Item::Program { program, .. } => {
                self.listing.sessions.iter().find(|s| s.program == *program).map(|s| &s.title)
            }
            Item::Device(id) => self.endpoint(id).map(|device| &device.name),
        };
        let title = title.cloned().unwrap_or_default();
        self.asked.insert(item.clone(), Asked { volume: new, at: now });
        // While the user drags, only the latest position matters.
        let waiting = self.writes.iter_mut().find_map(|write| match write {
            Write::Volume { item: other, new, .. } if *other == item => Some(new),
            _ => None,
        });
        match waiting {
            Some(waiting) => *waiting = new,
            None => {
                let place = match &item {
                    Item::Program { device, .. } => format!(" on {}", self.place(Some(device))),
                    Item::Device(_) => String::new(),
                };
                self.writes.push(Write::Volume { item, title, place, old, new });
            }
        }
    }

    pub fn set_level(&mut self, item: Item, level: f32, now: Instant) {
        self.set(item, now, |volume| volume.level = level.clamp(0.0, 1.0));
    }

    pub fn set_mute(&mut self, item: Item, mute: bool, now: Instant) {
        self.set(item, now, |volume| volume.mute = mute);
    }

    /// Sends a program that has opened a device to a strip, or back to the default device.
    /// Returns false if Windows has no device for the strip.
    pub fn route(&mut self, program: &str, strip: Option<usize>, now: Instant) -> bool {
        let device = strip.map(|strip| self.devices.get(&strip).cloned());
        if device == Some(None) {
            return false;
        }
        let device = device.flatten();
        let title = self.programs().get(program).map_or(program, |title| *title).to_owned();
        self.heard.remove(program);
        self.moves.retain(|other| other.program != program);
        if let Some(device) = &device {
            let (program, title, device) = (program.to_owned(), title.clone(), device.clone());
            self.moves.push(Move { program, title, device, at: now + MOVE });
        }
        let from = self.listing.chosen.get(program).unwrap_or(&self.listing.default).clone();
        self.left.insert((program.into(), from), now);
        self.left.remove(&(program.into(), device.as_ref().unwrap_or(&self.listing.default).clone()));
        let old = self.place(self.listing.chosen.get(program).map(String::as_str));
        let new = self.place(device.as_deref());
        self.writes.push(Write::Route { program: program.into(), title, device, old, new });
        true
    }

    /// A device as the log names it.
    fn place(&self, device: Option<&str>) -> String {
        let Some(device) = device else { return "the default device".into() };
        let strip = self.devices.iter().find(|(_, id)| *id == device);
        strip.map_or_else(|| device.to_owned(), |(strip, _)| place(Line::Strip(*strip)))
    }

    /// Whether this strip has the device that all programs use for which none is chosen.
    pub fn is_default(&self, strip: usize) -> bool {
        self.devices.get(&strip) == Some(&self.listing.default)
    }

    /// Whether Windows has a device for the strip.
    pub fn has_device(&self, strip: usize) -> bool {
        self.devices.contains_key(&strip)
    }

    pub fn take_writes(&mut self) -> Vec<Write> {
        std::mem::take(&mut self.writes)
    }

    /// The titles of the programs that were moved but still play elsewhere, even if only a part of them, as Discord's
    /// voice chat does.
    pub fn take_unmoved(&mut self, now: Instant, settings: &Settings) -> Vec<String> {
        let due: Vec<Move> = self.moves.extract_if(.., |entry| entry.at <= now).collect();
        // Only what was heard after the move counts here, see `hear`.
        let elsewhere = |entry: &Move| {
            let mut heard = self.heard_on(&entry.program);
            // Where the user knows that it plays by its own choice.
            let also = settings.applications.get(&entry.program).into_iter().flat_map(Application::also);
            also.filter_map(|strip| self.devices.get(&strip)).for_each(|device| drop(heard.take(device)));
            let mut sessions = self.listing.sessions.iter().filter(|s| s.active && s.program == entry.program);
            sessions.any(|s| s.device != entry.device && heard.contains(&s.device))
        };
        due.into_iter().filter(elsewhere).map(|entry| entry.title).collect()
    }

    /// After a refused change, show what Windows has.
    pub fn forget_asked(&mut self) {
        self.asked.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{advance, open_with_programs, shell};
    use crate::device_names::{fake::Fake as FakeDevices, original_name};
    use crate::programs::{Running, fake::Fake as FakePrograms};
    use crate::remote::fake::Fake;
    use gpui_kit::component::WindowExt as _;
    use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
    use gpui_kit::{AnyWindowHandle, App, AppContext as _, TestAppContext, Window, point, px, size};
    use std::path::PathBuf;
    use std::sync::Arc;

    struct Rig {
        voicemeeter: Arc<Fake>,
        programs: Arc<FakePrograms>,
        main: AnyWindowHandle,
        file: PathBuf,
    }

    impl Rig {
        fn new(cx: &mut TestAppContext, name: &str, programs: FakePrograms) -> Self {
            let file = std::env::temp_dir().join(format!("vmr-sources-{name}-{}.toml", std::process::id()));
            std::fs::remove_file(&file).ok();
            let (voicemeeter, programs) = (Arc::new(Fake::potato()), Arc::new(programs));
            let devices = Arc::new(FakeDevices::new(original_name));
            let settings = Settings::load(&file).unwrap();
            let window = size(px(1900.), px(1400.));
            let main = open_with_programs(cx, voicemeeter.clone(), devices, programs.clone(), settings, window);
            advance(cx, 300);
            Self { voicemeeter, programs, main, file }
        }

        fn run(&self, cx: &mut TestAppContext, ms: u64) {
            for _ in 0..ms / 20 {
                self.voicemeeter.tick(20);
                advance(cx, 20);
            }
        }

        fn toggle(&self, cx: &mut TestAppContext, strip: usize) {
            act(cx, self.main, |w, cx| w.click(("expand", strip), cx));
            advance(cx, 200);
        }

        /// The titles under an open strip.
        fn shown(&self, cx: &mut TestAppContext, strip: usize) -> Vec<String> {
            act(cx, self.main, |w, _| {
                let rows = (0..20).map_while(|i| w.try_find(("source", strip * 100 + i)));
                rows.map(|row| row.label().unwrap().to_owned()).collect()
            })
        }

        fn adding(&self, cx: &mut TestAppContext, strip: usize) -> AnyWindowHandle {
            let before = cx.windows();
            act(cx, self.main, |w, cx| w.click(("add-source", strip), cx));
            advance(cx, 100);
            cx.windows().into_iter().find(|window| !before.contains(window)).unwrap()
        }

        fn notices(&self, cx: &mut TestAppContext) -> usize {
            act(cx, self.main, |w, cx| w.notifications(cx).len())
        }
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            std::fs::remove_file(&self.file).ok();
        }
    }

    fn act<R>(cx: &mut TestAppContext, window: AnyWindowHandle, action: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let result = cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            action(window, cx)
        });
        cx.run_until_parked();
        result.unwrap()
    }

    fn sound(program: &str, device: &str, peak: f32) -> (Item, f32) {
        (Item::Program { program: program.into(), device: device.into() }, peak)
    }

    /// talk.exe is heard long enough.
    fn talks(sources: &mut Sources, device: &str, now: Instant) -> bool {
        (0..OWN).map(|_| sources.hear(&[sound("talk.exe", device, 0.1)], now)).max().unwrap()
    }

    fn with_strips() -> Sources {
        let mut sources = Sources::default();
        sources.set_devices((0..8).map(|i| (i, i.to_string())).collect());
        sources
    }

    /// As in Voicemeeter's audio map.
    #[test]
    fn a_program_is_at_every_device_it_is_connected_to() {
        let programs = FakePrograms::new(&[
            ("talk.exe", "7", true),
            ("talk.exe", "5", false),
            ("store.exe", "4", false),
            ("store.exe", "6", false),
        ]);
        let now = Instant::now();
        let mut sources = with_strips();
        let settings = Settings::default();
        programs.change(|listing| listing.default = "5".into());
        let read = |sources: &mut Sources| {
            sources.update(programs.list().unwrap(), now);
        };
        let check = |sources: &Sources, talk: &[usize], store: &[usize]| {
            assert_eq!(sources.strips_of("talk.exe", &settings), talk);
            assert_eq!(sources.strips_of("store.exe", &settings), store);
        };
        // Whether they play or not.
        read(&mut sources);
        check(&sources, &[5, 7], &[4, 6]);
        programs.change(|listing| listing.sessions[0].active = false);
        read(&mut sources);
        check(&sources, &[5, 7], &[4, 6]);
        // Also where Windows sends it, until it plays elsewhere by its own choice.
        programs.change(|listing| {
            listing.chosen = [("talk.exe", "3"), ("store.exe", "speakers")].map(|(p, d)| (p.into(), d.into())).into();
        });
        read(&mut sources);
        check(&sources, &[3, 5, 7], &[4, 6]);
        programs.change(|listing| listing.sessions[0].active = true);
        read(&mut sources);
        check(&sources, &[3, 5, 7], &[4, 6]);
        assert!(talks(&mut sources, "7", now));
        check(&sources, &[5, 7], &[4, 6]);
        // Windows' own sounds are connected to every device.
        (0..8).for_each(|strip| programs.open(SYSTEM_SOUNDS, &strip.to_string(), false));
        read(&mut sources);
        assert_eq!(sources.strips_of(SYSTEM_SOUNDS, &settings), [5]);
        // It closes a connection.
        programs.change(|listing| drop(listing.sessions.remove(1)));
        read(&mut sources);
        check(&sources, &[7], &[4, 6]);
    }

    /// Windows keeps the old connection until the program closes.
    #[test]
    fn a_program_that_was_moved_is_no_longer_at_the_old_device() {
        let start = Instant::now();
        let settings = Settings::default();
        for (to, new) in [(Some(6), 6), (None, 5)] {
            let programs = FakePrograms::new(&[("talk.exe", "7", true), ("talk.exe", "2", false)]);
            programs.change(|listing| {
                listing.default = "5".into();
                listing.chosen.insert("talk.exe".into(), "7".into());
            });
            let mut sources = with_strips();
            let read = |sources: &mut Sources, active: [bool; 3], after: Duration| {
                programs.change(|listing| listing.sessions.iter_mut().zip(active).for_each(|(s, on)| s.active = on));
                sources.update(programs.list().unwrap(), start + after);
                sources.strips_of("talk.exe", &settings)
            };
            let sorted = |mut strips: Vec<usize>| {
                strips.sort();
                strips
            };
            assert_eq!(read(&mut sources, [true, false, false], Duration::ZERO), [2, 7]);
            assert!(sources.route("talk.exe", to, start));
            programs.open("talk.exe", &new.to_string(), true);
            programs.change(|listing| {
                match to {
                    Some(_) => listing.chosen.insert("talk.exe".into(), "6".into()),
                    None => listing.chosen.remove("talk.exe"),
                };
            });
            // The old one plays for a moment longer. The one it chose itself stays.
            assert_eq!(read(&mut sources, [true, false, true], LEAVE), sorted(vec![2, 7, new]));
            assert_eq!(read(&mut sources, [false, false, true], LEAVE * 2), sorted(vec![2, new]));
            assert_eq!(read(&mut sources, [false; 3], MOVE * 2), sorted(vec![2, new]));
            // It plays there again, so it does so by its own choice.
            assert_eq!(read(&mut sources, [true, false, true], MOVE * 3), sorted(vec![2, 7, new]));
            assert_eq!(read(&mut sources, [false; 3], MOVE * 4), sorted(vec![2, 7, new]));
        }
    }

    /// The game is recorded by talk.exe, which has a connection beside it. It is listed there too, but not as heard there.
    #[test]
    fn a_program_that_records_another_one_is_listed_beside_it() {
        let programs = FakePrograms::new(&[("game.exe", "7", true), ("talk.exe", "7", true), ("talk.exe", "6", true)]);
        let now = Instant::now();
        let mut sources = with_strips();
        let settings = Settings::default();
        let strips = |sources: &Sources| ["game.exe", "talk.exe"].map(|p| sources.strips_of(p, &settings));
        sources.update(programs.list().unwrap(), now);
        talks(&mut sources, "6", now);
        assert_eq!(strips(&sources), [vec![7], vec![6, 7]]);
        // At first the peaks differ, then they are the same. Another window of the game is heard as well.
        let record = |sources: &mut Sources, device: &str, at: Instant| {
            for i in 0..200 {
                let peak = 0.01 + i as f32 / 1000.;
                let copy = if i % 50 < OWN - 1 { 0.5 } else { peak };
                let window = sound("game.exe", device, 0.3);
                sources.hear(&[window, sound("game.exe", device, peak), sound("talk.exe", device, copy)], at);
            }
        };
        record(&mut sources, "7", now);
        assert_eq!(strips(&sources), [vec![7], vec![6, 7]]);
        assert_eq!(sources.heard_on("talk.exe"), ["6".to_owned()].into());
        // The game goes to another strip, and the recording with it.
        programs.change(|listing| listing.sessions[..2].iter_mut().for_each(|s| s.device = "5".into()));
        sources.update(programs.list().unwrap(), now);
        record(&mut sources, "5", now);
        assert_eq!(strips(&sources), [vec![5], vec![5, 6]]);
        // It is silent where Windows sends it, and goes on recording.
        programs.change(|listing| {
            listing.chosen.insert("talk.exe".into(), "6".into());
            listing.sessions.iter_mut().for_each(|s| s.active = s.device == "5");
        });
        sources.update(programs.list().unwrap(), now);
        assert_eq!(strips(&sources), [vec![5], vec![5, 6]]);
        // It really talks beside the game.
        assert!(!talks(&mut sources, "5", now), "listed already");
        assert_eq!(strips(&sources), [vec![5], vec![5, 6]]);
        // Even a recorded game that was never heard by itself is where it plays.
        let mut sources = with_strips();
        sources.update(programs.list().unwrap(), now);
        for _ in 0..50 {
            sources.hear(&[sound("game.exe", "5", 0.2), sound("talk.exe", "5", 0.2)], now);
        }
        assert_eq!(strips(&sources)[0], [5]);
    }

    /// One stream plays where Windows sends the program, the other one on a device it chooses itself.
    #[test]
    fn a_program_with_named_streams_stays_on_all_its_strips() {
        let programs = FakePrograms::new(&[("talk.exe", "1", false), ("talk.exe", "3", false)]);
        let name = |names: [&str; 2]| {
            programs.change(|listing| {
                listing.sessions.iter_mut().zip(names).for_each(|(session, name)| session.stream = name.into());
            });
        };
        programs.change(|listing| drop(listing.chosen.insert("talk.exe".into(), "1".into())));
        let now = Instant::now();
        let (mut sources, settings) = (with_strips(), Settings::default());
        let play = |sources: &mut Sources, session: Option<usize>| {
            programs.change(|listing| {
                listing.sessions.iter_mut().enumerate().for_each(|(i, s)| s.active = Some(i) == session);
            });
            sources.update(programs.list().unwrap(), now);
        };
        let strips = |sources: &Sources| sources.strips_of("talk.exe", &settings);
        // Some programs give all their streams the same name.
        name(["talk reader"; 2]);
        play(&mut sources, None);
        assert_eq!(strips(&sources), [1, 3]);
        play(&mut sources, Some(1));
        assert!(!talks(&mut sources, "3", now), "listed already");
        assert_eq!(strips(&sources), [1, 3], "it does not leave the other strip");
        play(&mut sources, None);
        assert_eq!(strips(&sources), [1, 3], "nor this one when it is silent");
        play(&mut sources, Some(0));
        talks(&mut sources, "1", now + RECENT * 9);
        assert_eq!(strips(&sources), [1, 3], "nor when only the other one plays for long");
        assert_eq!(["1", "3"].map(|device| sources.stream_on("talk.exe", device)), [None; 2]);
        name(["talk alerts", "talk reader"]);
        play(&mut sources, None);
        let names = ["1", "3", "5"].map(|device| sources.stream_on("talk.exe", device));
        assert_eq!(names, [Some("talk alerts"), Some("talk reader"), None]);
        // Two play on the same device.
        programs.open("talk.exe", "1", false);
        play(&mut sources, None);
        assert_eq!(["1", "3"].map(|device| sources.stream_on("talk.exe", device)), [None, Some("talk reader")]);
        // The user moves the program.
        assert!(sources.route("talk.exe", Some(6), now));
        programs.change(|listing| drop(listing.chosen.insert("talk.exe".into(), "6".into())));
        play(&mut sources, Some(1));
        talks(&mut sources, "3", now + RECENT * 10);
        assert_eq!(strips(&sources), [3, 6]);
    }

    #[test]
    fn a_closed_program_without_its_file_is_missing() {
        let dir = std::env::temp_dir().join(format!("vmr-missing-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (here, gone) = (dir.join("here.exe"), dir.join("gone.exe"));
        std::fs::write(&here, "").unwrap();
        let mut settings = Settings::default();
        for (program, file) in
            [("here.exe", here), ("gone.exe", gone.clone()), ("other.exe", r"\\localhost\no\other.exe".into())]
        {
            let mut application = Application::new(program.into(), Some(1), true);
            application.file = file;
            settings.applications.insert(program.into(), application);
        }
        let mut sources = with_strips();
        let missing = find_missing(sources.closed_files(&settings));
        std::fs::remove_dir_all(dir).unwrap();
        assert_eq!(missing, ["gone.exe".to_owned()].into());
        assert!(sources.set_missing(missing.clone()) && !sources.set_missing(missing));
        let note = |sources: &Sources, program| {
            sources.all(&settings).into_iter().find(|(name, ..)| *name == program).unwrap().2
        };
        assert_eq!(note(&sources, "gone.exe"), Some("Missing"));
        assert_eq!((note(&sources, "here.exe"), note(&sources, "other.exe")), (Some("Waiting"), Some("Waiting")));
        // It was only somewhere else, as after an update.
        let programs = FakePrograms::new(&[("gone.exe", "Strip(1)", true)]);
        sources.update(programs.list().unwrap(), Instant::now());
        assert_eq!(note(&sources, "gone.exe"), None);
        assert_eq!(sources.closed_files(&settings).len(), 2);
        assert_eq!(sources.moved_files(&settings), [("gone.exe".to_owned(), PathBuf::from("gone.exe"))]);
        // It runs from both places.
        programs.open("gone.exe", "Strip(2)", true);
        programs.change(|listing| listing.sessions[1].file = gone);
        sources.update(programs.list().unwrap(), Instant::now());
        assert_eq!(sources.moved_files(&settings), []);
    }

    #[test]
    fn a_program_that_moves_only_partly_is_reported() {
        let now = Instant::now();
        let unmoved = |sessions: &[(&str, &str, bool)], heard_on: &[&str]| {
            let mut sources = with_strips();
            sources.update(FakePrograms::new(&[("talk.exe", "7", true)]).list().unwrap(), now);
            talks(&mut sources, "7", now);
            assert!(sources.route("talk.exe", Some(6), now));
            // The last sound before the change arrives.
            talks(&mut sources, "7", now + LEAVE / 2);
            sources.update(FakePrograms::new(sessions).list().unwrap(), now + LEAVE);
            for device in heard_on {
                talks(&mut sources, device, now + LEAVE);
            }
            assert_eq!(sources.take_unmoved(now + LEAVE, &Settings::default()), [""; 0], "too early");
            sources.take_unmoved(now + MOVE, &Settings::default())
        };
        let both = [("talk.exe", "6", true), ("talk.exe", "7", true)];
        assert_eq!(unmoved(&both, &["6", "7"]), ["talk"]);
        assert_eq!(unmoved(&both, &["6"]), [""; 0], "it only listens to the other one");
        assert_eq!(unmoved(&[("talk.exe", "7", true)], &["7"]), ["talk"]);
        assert_eq!(unmoved(&[("talk.exe", "6", true), ("talk.exe", "7", false)], &["6"]), [""; 0]);
        assert_eq!(unmoved(&[], &[]), [""; 0]);
    }

    #[gpui_kit::test]
    fn a_stream_is_shown_by_its_name(cx: &mut TestAppContext) {
        let programs = FakePrograms::new(&[("talk.exe", "Strip(2)", true), ("talk.exe", "Strip(5)", false)]);
        programs.change(|listing| {
            listing.sessions[0].stream = "talk reader".into();
            listing.chosen.insert("talk.exe".into(), "Strip(5)".into());
        });
        let reader = Item::Program { program: "talk.exe".into(), device: "Strip(2)".into() };
        programs.peaks.lock().unwrap().insert(reader, 0.1);
        let rig = Rig::new(cx, "stream", programs);
        rig.toggle(cx, 2);
        rig.toggle(cx, 5);
        advance(cx, 1000);
        assert_eq!((rig.shown(cx, 2), rig.shown(cx, 5)), (vec!["talk reader".into()], vec!["talk".into()]));
    }

    #[gpui_kit::test]
    fn strips_are_closed_at_first_and_open_one_by_one(cx: &mut TestAppContext) {
        let programs = FakePrograms::new(&[("talk.exe", "Strip(2)", true), (SYSTEM_SOUNDS, "Strip(5)", false)]);
        let rig = Rig::new(cx, "open", programs);
        for strip in 0..8 {
            assert_eq!(rig.shown(cx, strip), [""; 0]);
            act(cx, rig.main, |w, _| assert!(w.try_find(("add-source", strip)).is_none()));
        }
        rig.toggle(cx, 2);
        rig.toggle(cx, 5);
        assert_eq!((rig.shown(cx, 2), rig.shown(cx, 5)), (vec!["talk".into()], vec!["System sounds".into()]));
        // The cells stay beside their strip, below an open one too, and strips can still be dragged there.
        let in_line = |w: &Window| {
            (0..8usize).all(|i| {
                let (cell, name) = (w.find(("cell", i * 8)).bounds(), w.find(("name", i)).bounds());
                (cell.top()..cell.bottom()).contains(&name.center().y)
            })
        };
        act(cx, rig.main, |w, _| assert!(in_line(w)));
        act(cx, rig.main, |w, cx| {
            let to = w.find(("cell", 6 * 8usize)).bounds();
            w.drag(w.find(("name", 0usize)).bounds().center(), point(px(300.), to.top() + px(6.)), cx);
        });
        act(cx, rig.main, |w, _| {
            assert!(in_line(w));
            let top = |i: usize| w.find(("name", i)).bounds().top();
            assert!(top(5) < top(0) && top(0) < top(6));
        });
        rig.toggle(cx, 2);
        assert_eq!(rig.shown(cx, 2), [""; 0]);
        // A program that starts is shown by itself, and goes when it is closed.
        rig.programs.open("game.exe", "Strip(5)", true);
        advance(cx, 300);
        assert_eq!(rig.shown(cx, 5), ["game", "System sounds"]);
        rig.programs.change(|listing| listing.sessions.retain(|session| session.program != "game.exe"));
        advance(cx, 300);
        assert_eq!(rig.shown(cx, 5), ["System sounds"]);
        assert_eq!((rig.programs.take_writes(), rig.voicemeeter.take_writes()), (vec![], vec![]));
    }

    #[gpui_kit::test]
    fn strips_open_and_close_smoothly(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "slide", FakePrograms::new(&[("talk.exe", "Strip(2)", true)]));
        // How far the next strip is below this one. Its cells must be beside it at every moment.
        let below = |cx: &mut TestAppContext| {
            act(cx, rig.main, |w, _| {
                let next = w.find(("name", 3usize)).bounds();
                let cell = w.find(("cell", 24usize)).bounds();
                assert!((cell.top()..cell.bottom()).contains(&next.center().y));
                (next.top() - w.find(("name", 2usize)).bounds().top()).as_f32()
            })
        };
        let click = |cx: &mut TestAppContext| act(cx, rig.main, |w, cx| w.click(("expand", 2usize), cx));
        let closed = below(cx);
        click(cx);
        assert!(below(cx) - closed < 20., "no jump at the start");
        advance(cx, 60);
        let half = below(cx);
        advance(cx, 200);
        let open = below(cx);
        assert!(closed < half && half < open, "{closed} {half} {open}");
        assert_eq!(open - closed, 72.);
        // Closing can be reversed on the way without a jump.
        click(cx);
        advance(cx, 40);
        let before = below(cx);
        assert!(closed < before && before < open);
        click(cx);
        assert!((below(cx) - before).abs() < 10.);
        advance(cx, 200);
        assert_eq!(below(cx), open);
        click(cx);
        advance(cx, 200);
        assert_eq!(below(cx), closed);
        // Not if animations are switched off in Windows.
        cx.update(|cx| cx.set_reduce_motion(true));
        click(cx);
        assert_eq!(below(cx), open);
    }

    #[gpui_kit::test]
    fn volumes_are_those_of_windows(cx: &mut TestAppContext) {
        let programs = FakePrograms::new(&[
            ("game.exe", "Strip(5)", true),
            ("game.exe", "Strip(5)", true),
            ("game.exe", "Strip(6)", false),
        ]);
        let volume = Volume { level: 0.5, mute: false };
        let microphone = Endpoint { id: "mic".into(), name: "Microphone (Example)".into(), volume };
        programs.change(|listing| listing.microphones.push(microphone));
        let rig = Rig::new(cx, "volume", programs);
        rig.voicemeeter.state().inputs = vec![Output { name: "Microphone (Example)".into(), kind: Kind::Wdm }];
        rig.voicemeeter.put_text("Strip[0].device.name", "Microphone (Example)");
        rig.toggle(cx, 0);
        rig.toggle(cx, 5);
        let drag = |cx: &mut TestAppContext, label: &str, to: f32| {
            act(cx, rig.main, |w, cx| {
                let bar = w.find_by_label(label).bounds();
                let at = |part: f32| point(bar.left() + bar.size.width * part, bar.center().y);
                w.drag(at(0.9), at(to), cx);
            });
            advance(cx, 40);
        };
        drag(cx, "game, volume", 0.5);
        let writes = rig.programs.take_writes();
        assert!(writes.iter().all(|write| write.starts_with("game.exe on Strip(5): ")), "{writes:?}");
        let level = |rig: &Rig, i: usize| rig.programs.listing.lock().unwrap().sessions[i].volume.level;
        assert!((0.4..0.6).contains(&level(&rig, 0)), "{writes:?}");
        assert_eq!((level(&rig, 1), level(&rig, 2)), (level(&rig, 0), 1.0));
        // Muting keeps the level. It has only one button for both windows of the game.
        act(cx, rig.main, |w, cx| w.click(("source-mute", 500usize), cx));
        advance(cx, 40);
        assert_eq!(rig.programs.take_writes(), ["game.exe on Strip(5): muted"]);
        act(cx, rig.main, |w, _| assert_eq!(w.find(("source-mute", 500usize)).checked(), Some(true)));
        // A change in the Windows volume mixer.
        rig.programs.change(|listing| listing.sessions[..2].iter_mut().for_each(|s| s.volume = volume));
        advance(cx, 1500);
        act(cx, rig.main, |w, _| assert_eq!(w.find(("source-mute", 500usize)).checked(), Some(false)));
        assert_eq!(rig.programs.take_writes(), [""; 0]);
        // A refused change is reported, and the real volume returns.
        *rig.programs.refuse.lock().unwrap() = Some("no".into());
        act(cx, rig.main, |w, cx| w.click(("source-mute", 500usize), cx));
        advance(cx, 300);
        assert_eq!(rig.notices(cx), 1);
        act(cx, rig.main, |w, _| assert_eq!(w.find(("source-mute", 500usize)).checked(), Some(false)));
        *rig.programs.refuse.lock().unwrap() = None;

        // The microphone, which may be unplugged.
        rig.programs.changed().store(true, std::sync::atomic::Ordering::Release);
        act(cx, rig.main, |w, _| assert!(w.try_find(("source-mute", 0usize)).is_none(), "not in Voicemeeter's list"));
        let page = shell(cx, rig.main);
        page.update(cx, |shell, cx| {
            shell.page.update(cx, |page, cx| page.set_inputs_for_test(rig.voicemeeter.state().inputs.clone(), cx))
        });
        act(cx, rig.main, |w, cx| w.click(("source-mute", 0usize), cx));
        advance(cx, 40);
        assert_eq!(rig.programs.take_writes(), ["mic: muted"]);
        assert_eq!(rig.voicemeeter.take_writes(), [""; 0]);
    }

    #[test]
    fn a_program_has_one_volume_for_all_its_devices() {
        let programs = FakePrograms::new(&[
            ("game.exe", "Strip(5)", true),
            ("game.exe", "Strip(5)", true),
            ("game.exe", "Strip(6)", false),
            ("other.exe", "Strip(5)", true),
        ]);
        let set = |levels: [(f32, bool); 3]| {
            programs.change(|listing| {
                let volumes = levels.map(|(level, mute)| Volume { level, mute });
                listing.sessions.iter_mut().zip(volumes).for_each(|(session, volume)| session.volume = volume);
            });
        };
        let (mut sources, now) = (with_strips(), Instant::now());
        let shown = |sources: &Sources| {
            let (items, Volume { level, mute }) = sources.program_volume("game.exe").unwrap();
            assert_eq!(items.len(), 2);
            (level, mute)
        };
        let change = |sources: &mut Sources, change: &dyn Fn(&mut Sources, Item)| {
            sources.update(programs.list().unwrap(), now);
            sources.program_volume("game.exe").unwrap().0.into_iter().for_each(|item| change(sources, item));
            sources.take_writes().iter().for_each(|write| write.send(&programs).unwrap());
            sources.update(programs.list().unwrap(), now);
            programs.take_writes()
        };
        set([(0.2, true), (0.4, true), (0.6, false)]);
        sources.update(programs.list().unwrap(), now);
        assert_eq!(shown(&sources), (0.6, false));
        let muted = change(&mut sources, &|sources, item| sources.set_mute(item, true, now));
        assert_eq!((muted, shown(&sources)), (vec!["game.exe on Strip(6): muted".to_owned()], (0.6, true)));
        // Each of them keeps its own volume.
        let on = change(&mut sources, &|sources, item| sources.set_mute(item, false, now));
        assert_eq!(on, ["game.exe on Strip(5): not muted", "game.exe on Strip(6): not muted"]);
        let levels = || programs.list().unwrap().sessions.iter().map(|s| s.volume.level).collect::<Vec<_>>();
        assert_eq!(levels(), [0.2, 0.4, 0.6, 1.0]);
        let moved = change(&mut sources, &|sources, item| sources.set_level(item, 0.5, now));
        assert_eq!(moved, ["game.exe on Strip(5): 50%", "game.exe on Strip(6): 50%"]);
        assert_eq!((levels(), shown(&sources)), (vec![0.5, 0.5, 0.5, 1.0], (0.5, false)));
        assert_eq!(sources.program_volume("closed.exe"), None);
    }

    #[test]
    fn a_device_is_found_by_its_name() {
        let programs = FakePrograms::new(&[]);
        let long = "Speakers (Example Interface Pro 24)";
        for (name, playback, level) in [("Speakers", true, 0.1), (long, true, 0.2), ("Speakers", false, 0.3)] {
            programs.add_device(name, playback, level);
        }
        let mut sources = Sources::default();
        sources.update(programs.list().unwrap(), Instant::now());
        let level = |name: &str, kind, playback| {
            let volume = sources.device_volume(&Output { name: name.into(), kind }, playback);
            volume.map(|(_, volume)| volume.level)
        };
        assert_eq!(level("Speakers", Kind::Wdm, true), Some(0.1));
        assert_eq!(level("Speakers", Kind::Wdm, false), Some(0.3));
        assert_eq!(level(long, Kind::Wdm, true), Some(0.2));
        // As MME cuts it off.
        assert_eq!(level(&long[..31], Kind::Mme, true), Some(0.2));
        assert_eq!(level(&long[..20], Kind::Mme, true), None);
        for kind in [Kind::Ks, Kind::Asio] {
            assert_eq!((level("Speakers", kind, true), level("Speakers", kind, false)), (None, None));
        }
        let item = sources.device_volume(&Output { name: long.into(), kind: Kind::Wdm }, true).unwrap().0;
        sources.set_level(item, 0.8, Instant::now());
        let [Write::Volume { title, place, old, new, .. }] = &sources.take_writes()[..] else { panic!() };
        // For the log.
        assert_eq!((title.as_str(), place.as_str(), old.level, new.level), (long, "", 0.2, 0.8));
    }

    #[gpui_kit::test]
    fn sliders_show_how_loud_a_program_is(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "peaks", FakePrograms::new(&[("game.exe", "Strip(5)", true)]));
        let reads = || rig.programs.peak_reads.swap(0, std::sync::atomic::Ordering::Relaxed);
        let game = Item::Program { program: "game.exe".into(), device: "Strip(5)".into() };
        let play = |peak: f32| rig.programs.peaks.lock().unwrap().extend([(game.clone(), peak)]);
        let shell = shell(cx, rig.main);
        // How far the bar reaches on the slider, in percent.
        let bar = |cx: &mut TestAppContext| {
            advance(cx, 60);
            act(cx, rig.main, |w, cx| {
                let slider = w.find_by_label("game, volume").bounds();
                let bars = shell.read(cx).meters.read(cx).bars(cx);
                let ends = bars.iter().filter(|(bar, ..)| slider.contains(&bar.origin)).map(|(bar, ..)| bar.right());
                ((ends.fold(slider.left(), gpui_kit::Pixels::max) - slider.left()) / slider.size.width * 100.).round()
            })
        };
        // Nothing is asked for while all strips are closed.
        play(0.1);
        advance(cx, 200);
        assert_eq!(reads(), 0);
        rig.toggle(cx, 5);
        // -20 dB is two thirds of the way from -60 to 0 dB, up to the knob at half of the slider.
        assert_eq!(bar(cx), 67.);
        let half = Volume { level: 0.5, mute: false };
        rig.programs.change(|listing| listing.sessions[0].volume = half);
        advance(cx, 300);
        assert_eq!(bar(cx), 33.);
        // It rises at once and falls slowly.
        play(0.0);
        let falling = bar(cx);
        assert!((25.0..33.0).contains(&falling), "{falling}");
        advance(cx, 1500);
        assert_eq!(bar(cx), 0.);
        play(0.1);
        assert_eq!(bar(cx), 33.);
        // Muted: nothing to show. Minimized or closed: nothing is asked for either.
        let mute = |mute| rig.programs.change(|listing| listing.sessions[0].volume = Volume { mute, ..half });
        mute(true);
        advance(cx, 300);
        assert_eq!(bar(cx), 0.);
        mute(false);
        advance(cx, 300);
        assert_eq!(bar(cx), 33.);
        shell.update(cx, |shell, _| shell.visible = false);
        advance(cx, 40);
        reads();
        advance(cx, 200);
        assert_eq!(reads(), 0);
        shell.update(cx, |shell, _| shell.visible = true);
        advance(cx, 200);
        assert!(reads() > 5);
        rig.toggle(cx, 5);
        act(cx, rig.main, |_, _| ());
        advance(cx, 40);
        reads();
        advance(cx, 200);
        assert_eq!(reads(), 0);
        assert_eq!((rig.programs.take_writes(), rig.voicemeeter.take_writes()), (vec![], vec![]));
    }

    #[gpui_kit::test]
    fn programs_are_added_moved_and_removed(cx: &mut TestAppContext) {
        let programs = FakePrograms::new(&[("talk.exe", "Strip(5)", true), ("own.exe", "Strip(5)", true)]);
        let editor = Running { title: "Editor".into(), file: "C:/editor.exe".into() };
        programs.running.lock().unwrap().insert("editor.exe".into(), editor);
        programs.stubborn.lock().unwrap().insert("own.exe".into());
        programs.peaks.lock().unwrap().extend([sound("own.exe", "Strip(5)", 0.1)]);
        let rig = Rig::new(cx, "add", programs);
        rig.toggle(cx, 1);
        rig.toggle(cx, 5);
        let window = rig.adding(cx, 1);
        act(cx, window, |w, _| {
            for program in ["talk", "own", "editor"] {
                assert_eq!(w.find(format!("application-{program}.exe")).checked(), Some(false));
            }
        });
        act(cx, window, |w, cx| w.click("application-talk.exe", cx));
        advance(cx, 300);
        assert_eq!(rig.programs.take_writes(), ["talk.exe → Strip(1)"]);
        assert_eq!((rig.shown(cx, 1), rig.shown(cx, 5)), (vec!["talk".into()], vec!["own".into()]));
        advance(cx, 4000);
        assert_eq!(rig.notices(cx), 0);
        // One that chooses its device itself stays where it is, and the user is told.
        act(cx, window, |w, cx| w.click("application-own.exe", cx));
        advance(cx, 4000);
        assert_eq!(rig.programs.take_writes(), ["own.exe → Strip(1)"]);
        assert_eq!((rig.shown(cx, 5), rig.notices(cx)), (vec!["own".into()], 1));
        // One without sound waits, is moved once, and is then left to the user and Windows.
        act(cx, window, |w, cx| w.click("application-editor.exe", cx));
        assert_eq!(rig.shown(cx, 1), ["Editor", "talk"]);
        assert_eq!(rig.programs.take_writes(), [""; 0]);
        assert!(Settings::load(&rig.file).unwrap().applications["editor.exe"].waiting);
        rig.programs.open("editor.exe", "Strip(5)", true);
        advance(cx, 600);
        assert_eq!(rig.programs.take_writes(), ["editor.exe → Strip(1)"]);
        rig.programs.route("editor.exe", Some("Strip(5)")).unwrap();
        advance(cx, 5000);
        assert_eq!(rig.programs.take_writes(), ["editor.exe → Strip(5)"]);
        assert!(!Settings::load(&rig.file).unwrap().applications["editor.exe"].waiting);
        // An added one stays when it is closed; another click removes it.
        rig.programs.change(|listing| listing.sessions.retain(|session| session.program != "talk.exe"));
        advance(cx, 300);
        assert_eq!(rig.shown(cx, 1), ["talk"]);
        act(cx, window, |w, cx| w.click("application-talk.exe", cx));
        assert_eq!(rig.shown(cx, 1), [""; 0]);
        rig.programs.open("talk.exe", "Strip(1)", true);
        advance(cx, 300);
        act(cx, window, |w, cx| w.click("application-talk.exe", cx));
        advance(cx, 300);
        assert_eq!(rig.programs.take_writes(), ["talk.exe → default"]);
        assert_eq!(rig.voicemeeter.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn programs_are_dragged_to_another_strip(cx: &mut TestAppContext) {
        let programs = FakePrograms::new(&[("talk.exe", "Strip(5)", true), (SYSTEM_SOUNDS, "Strip(5)", false)]);
        let rig = Rig::new(cx, "drag", programs);
        rig.toggle(cx, 5);
        rig.toggle(cx, 6);
        assert_eq!(rig.shown(cx, 5), ["System sounds", "talk"]);
        let drag = |cx: &mut TestAppContext, row: usize, to: (&'static str, usize)| {
            act(cx, rig.main, |w, cx| {
                let from = w.find(("source-title", row)).bounds().center();
                w.drag(from, w.find(to).bounds().center(), cx);
            });
            advance(cx, 300);
            rig.programs.take_writes()
        };
        // To a closed strip, then to the list below an open one, then nowhere.
        assert_eq!(drag(cx, 501, ("name", 1)), ["talk.exe → Strip(1)"]);
        rig.toggle(cx, 1);
        assert_eq!((rig.shown(cx, 1), rig.shown(cx, 5)), (vec!["talk".into()], vec!["System sounds".into()]));
        assert_eq!(drag(cx, 100, ("add-source", 6)), ["talk.exe → Strip(6)"]);
        assert_eq!(rig.shown(cx, 6), ["talk"]);
        assert_eq!(drag(cx, 600, ("name", 6)), [""; 0]);
        assert_eq!(drag(cx, 600, ("name", 10)), [""; 0]);
        // Windows' own sounds stay, and neither the order of the strips nor Voicemeeter changes.
        assert_eq!(drag(cx, 500, ("name", 1)), [""; 0]);
        let saved = Settings::load(&rig.file).unwrap();
        assert_eq!((saved.applications["talk.exe"].strip(), saved.strips()), (Some(6), [0, 1, 2, 3, 4, 5, 6, 7]));
        assert_eq!(rig.voicemeeter.take_writes(), [""; 0]);
        // One that waits takes its strip along.
        let window = rig.adding(cx, 6);
        act(cx, window, |w, cx| {
            w.click("file", cx);
            w.input("Game", cx);
        });
        act(cx, window, |w, cx| w.click("add-file", cx));
        assert_eq!(rig.shown(cx, 6), ["Game", "talk"]);
        assert_eq!(drag(cx, 600, ("name", 1)), [""; 0]);
        assert_eq!(rig.shown(cx, 1), ["Game"]);
        rig.programs.open("game.exe", "Strip(5)", true);
        advance(cx, 600);
        assert_eq!(rig.programs.take_writes(), ["game.exe → Strip(1)"]);
    }

    /// Some programs play on several devices that are set in them.
    #[gpui_kit::test]
    fn a_program_can_be_shown_under_several_strips(cx: &mut TestAppContext) {
        let programs = FakePrograms::new(&[
            ("alerts.exe", "Strip(3)", false),
            ("alerts.exe", "Strip(1)", false),
            ("talk.exe", "Strip(5)", true),
        ]);
        programs.change(|listing| drop(listing.chosen.insert("alerts.exe".into(), "Strip(1)".into())));
        programs.stubborn.lock().unwrap().insert("alerts.exe".into());
        let rig = Rig::new(cx, "several", programs);
        [1, 3, 4].into_iter().for_each(|strip| rig.toggle(cx, strip));
        assert_eq!((rig.shown(cx, 1), rig.shown(cx, 3)), (vec!["alerts".into()], vec!["alerts".into()]));
        // Moved away from one of them, it keeps a silent connection there.
        act(cx, rig.main, |w, cx| {
            let from = w.find(("source-title", 100usize)).bounds().center();
            w.drag(from, w.find(("name", 3usize)).bounds().center(), cx);
        });
        advance(cx, 300);
        assert_eq!(rig.programs.take_writes(), ["alerts.exe → Strip(3)"]);
        assert_eq!((rig.shown(cx, 1), rig.shown(cx, 3)), (vec![], vec!["alerts".into()]));
        let window = rig.adding(cx, 1);
        // Offered only for a program that has opened the device of this strip.
        act(cx, window, |w, cx| {
            assert!(w.try_find("also-talk.exe").is_none());
            w.click("also-alerts.exe", cx);
        });
        assert_eq!((rig.shown(cx, 1), rig.shown(cx, 3)), (vec!["alerts".into()], vec!["alerts".into()]));
        act(cx, window, |w, _| {
            assert!(w.try_find("also-alerts.exe").is_none());
            assert_eq!(w.find("application-alerts.exe").checked(), Some(true));
        });
        assert_eq!(rig.programs.take_writes(), [""; 0], "it is not moved");
        // Each strip has the volume of its own connection.
        act(cx, rig.main, |w, cx| w.click(("source-mute", 100usize), cx));
        advance(cx, 40);
        assert_eq!(rig.programs.take_writes(), ["alerts.exe on Strip(1): muted"]);
        // It stays when the program is moved or closed, and is saved.
        act(cx, rig.main, |w, cx| {
            let from = w.find(("source-title", 300usize)).bounds().center();
            w.drag(from, w.find(("name", 4usize)).bounds().center(), cx);
        });
        advance(cx, 300);
        assert_eq!(rig.programs.take_writes(), ["alerts.exe → Strip(4)"]);
        assert_eq!((rig.shown(cx, 1), rig.shown(cx, 4)), (vec!["alerts".into()], vec!["alerts".into()]));
        rig.programs.change(|listing| listing.sessions.retain(|session| session.program != "alerts.exe"));
        advance(cx, 300);
        assert_eq!((rig.shown(cx, 1), rig.shown(cx, 4)), (vec!["alerts".into()], vec!["alerts".into()]));
        let saved = Settings::load(&rig.file).unwrap();
        assert_eq!(saved.applications["alerts.exe"].also().collect::<Vec<_>>(), [1]);
        // A click removes it from this strip only.
        act(cx, window, |w, cx| w.click("application-alerts.exe", cx));
        assert_eq!((rig.shown(cx, 1), rig.shown(cx, 4)), (vec![], vec!["alerts".into()]));
        assert_eq!(rig.programs.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn a_program_is_not_removed_where_it_only_has_a_connection(cx: &mut TestAppContext) {
        let programs = FakePrograms::new(&[
            ("game.exe", "Strip(7)", true),
            ("talk.exe", "Strip(6)", false),
            ("talk.exe", "Strip(7)", true),
        ]);
        programs.change(|listing| {
            listing.chosen =
                [("game.exe", "Strip(7)"), ("talk.exe", "Strip(6)")].map(|(p, d)| (p.into(), d.into())).into();
        });
        let rig = Rig::new(cx, "connected", programs);
        [6, 7].into_iter().for_each(|strip| rig.toggle(cx, strip));
        assert_eq!((rig.shown(cx, 6), rig.shown(cx, 7)), (vec!["talk".into()], vec!["game".into(), "talk".into()]));
        let window = rig.adding(cx, 7);
        act(cx, window, |w, cx| w.click("application-talk.exe", cx));
        advance(cx, 300);
        assert_eq!(rig.programs.take_writes(), [""; 0], "it left the strip where it talks");
        act(cx, window, |w, _| {
            assert_eq!(w.find("problem").label(), Some("Change it in the settings of talk."));
        });
        // The game itself can go.
        act(cx, window, |w, cx| w.click("application-game.exe", cx));
        advance(cx, 300);
        assert_eq!(rig.programs.take_writes(), ["game.exe → default"]);
    }

    #[gpui_kit::test]
    fn a_program_without_a_strip_is_never_moved(cx: &mut TestAppContext) {
        let programs = Arc::new(FakePrograms::new(&[]));
        let mut settings = Settings::default();
        settings.applications.insert("player.exe".into(), Application::new("Player".into(), None, true));
        let devices = Arc::new(FakeDevices::new(original_name));
        let window = size(px(1900.), px(1400.));
        open_with_programs(cx, Arc::new(Fake::potato()), devices, programs.clone(), settings, window);
        programs.open("player.exe", "Strip(5)", true);
        advance(cx, 600);
        assert_eq!(programs.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn a_program_can_be_added_by_its_file(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "file", FakePrograms::new(&[]));
        rig.toggle(cx, 7);
        let window = rig.adding(cx, 7);
        let add = |cx: &mut TestAppContext, text: &str| {
            act(cx, window, |w, cx| {
                w.click("file", cx);
                w.press("ctrl-a", cx);
                w.input(text, cx);
            });
            act(cx, window, |w, cx| w.click("add-file", cx));
            act(cx, window, |w, _| w.try_find("problem").is_none())
        };
        for wrong in ["C:/nowhere/game.exe", "notes.txt"] {
            assert!(!add(cx, wrong), "{wrong}");
        }
        assert!(add(cx, "Launcher"));
        let file = std::env::temp_dir().join(format!("Vmr-Game-{}.exe", std::process::id()));
        std::fs::write(&file, "").unwrap();
        assert!(add(cx, &format!("\"{}\"", file.display())));
        std::fs::remove_file(&file).unwrap();
        let name = file.file_stem().unwrap().to_string_lossy().into_owned();
        assert_eq!(rig.shown(cx, 7), ["Launcher".to_owned(), name]);
        // Virtual strips have no input device.
        act(cx, window, |w, _| assert!(w.try_find("no-device").is_none() && w.try_find("WDM").is_none()));
        assert_eq!(rig.programs.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn a_hardware_strip_gets_a_microphone_or_asio_inputs(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "device", FakePrograms::new(&[]));
        rig.voicemeeter.put_text("Bus[0].device.name", "Interface");
        rig.voicemeeter.put("Bus[0].device.type", Kind::Asio as u8 as f32);
        let inputs = [(Kind::Wdm, "Microphone"), (Kind::Asio, "Interface")];
        let inputs = inputs.map(|(kind, name)| Output { name: name.into(), kind });
        let page = shell(cx, rig.main);
        page.update(cx, |shell, cx| {
            shell.page.update(cx, |page, cx| page.set_inputs_for_test(inputs.into(), cx));
        });
        rig.run(cx, 100);
        rig.toggle(cx, 1);
        assert_eq!(rig.shown(cx, 1), [""; 0]);
        let window = rig.adding(cx, 1);
        act(cx, window, |w, cx| {
            assert!(w.try_find("ASIO").is_none() && w.try_find(("patch", 0usize)).is_none());
            w.click(("patch", 2usize), cx);
        });
        rig.run(cx, 100);
        assert_eq!(rig.voicemeeter.take_writes(), ["patch.asio[2]=1"]);
        assert_eq!(rig.shown(cx, 1), ["ASIO 1 | - · Interface"]);
        act(cx, window, |w, cx| w.click(("WDM", 0usize), cx));
        rig.run(cx, 100);
        assert_eq!(rig.voicemeeter.take_writes(), ["Strip[1].device.wdm=Microphone"]);
        assert_eq!(rig.shown(cx, 1), ["Microphone"]);
        act(cx, window, |w, cx| w.click("no-device", cx));
        rig.run(cx, 100);
        assert_eq!(rig.voicemeeter.take_writes(), ["Strip[1].device.wdm="]);
    }
}

/// Uses the real Windows. Run it with `cargo test live_places -- --ignored --nocapture`.
#[cfg(test)]
mod live {
    use super::*;

    #[test]
    #[ignore = "needs programs that play; only reads"]
    fn live_places() {
        let windows = crate::programs::Windows::new().unwrap();
        let (mut sources, start) = (Sources::default(), Instant::now());
        let (mut shown, mut loud) = (Vec::new(), BTreeMap::new());
        while start.elapsed() < Duration::from_secs(40) {
            if windows.changed().swap(false, std::sync::atomic::Ordering::AcqRel) {
                sources.update(windows.list().unwrap(), Instant::now());
            }
            let sounds = windows.sounds();
            sources.hear(&sounds, Instant::now());
            for (item, _) in sounds.into_iter().filter(|(_, peak)| *peak > SOUND) {
                *loud.entry(format!("{item:?}")).or_insert(0) += 1;
            }
            let programs: BTreeSet<String> = sources.listing.sessions.iter().map(|s| s.program.clone()).collect();
            let now: Vec<_> =
                programs.iter().map(|p| (p.clone(), sources.heard_on(p), sources.devices_of(p))).collect();
            if now != shown {
                println!("{:?}: (program, heard on, shown on) {now:?}", start.elapsed());
                shown = now;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        println!("times with sound {loud:?}");
    }
}
