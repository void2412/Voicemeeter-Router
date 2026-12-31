//! What the Audio Flow page shows: the items of its four sections and the routes between them. Knows neither windows
//! nor DLLs. Rules: data-model.md.

use crate::mixer::{Cell, DEVICE_BUSES, Line, Mixer, enumerate};
use crate::outputs::KINDS;
use crate::programs::{self, SYSTEM_SOUNDS, Volume};
use crate::remote::{Kind, Output};
use crate::settings::{Application, Settings};
use crate::sources::{NO_DEVICE, Sources};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How long a line counts as carrying sound after the last sound, so that short pauses do not stop it.
const PAUSE: Duration = Duration::from_millis(300);
/// Peaks above this are sound, -60 dB.
const SOUND: f32 = 0.001;

/// One box on the page.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    /// An input device, by name and kind.
    Input(String, Kind),
    /// An ASIO input, from 1.
    Asio(usize),
    /// By `programs::key`.
    Program(String),
    Line(Line),
    /// An output device, by name and kind.
    Output(String, Kind),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: Id,
    pub title: String,
    /// "Not playing", "Waiting" or "Unavailable".
    pub note: Option<&'static str>,
    /// "WDM", "KS", "MME" or "ASIO": only if the same name is in the section under another kind.
    pub kind: Option<&'static str>,
    /// Can be taken off the page: every device, and an application that was added.
    pub removable: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub from: Id,
    pub to: Id,
    /// The application has not opened an audio device since it was sent there.
    pub waiting: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Flow {
    pub sections: [Vec<Item>; 4],
    pub routes: Vec<Route>,
}

/// What connecting two items would replace, if anything, or why it is not possible.
pub type Answer = Result<Option<String>, String>;

fn unless(available: bool) -> Option<&'static str> {
    (!available).then_some("Unavailable")
}

/// The devices of these strips or buses, then the added ones, each once.
fn devices<'a>(
    mixer: &Mixer,
    lines: [Line; 8],
    added: impl Iterator<Item = &'a Output>,
    id: fn(String, Kind) -> Id,
) -> Vec<Item> {
    let used = lines.into_iter().filter_map(|line| Some((mixer.device_with_kind(line)?, mixer.device_available(line))));
    let added = added.map(|device| (device.clone(), mixer.choices(lines[0], device.kind).contains(device)));
    let mut devices: Vec<(Output, bool)> = Vec::new();
    for (device, available) in used.chain(added) {
        if devices.iter().all(|(other, _)| *other != device) {
            devices.push((device, available));
        }
    }
    let item = |(device, available): &(Output, bool)| {
        let is_twice = devices.iter().any(|(other, _)| other.name == device.name && other.kind != device.kind);
        let kind = KINDS.iter().find(|(kind, _)| is_twice && *kind == device.kind).map(|(_, title)| *title);
        let title = device.name.clone();
        Item { id: id(title.clone(), device.kind), title, note: unless(*available), kind, removable: true }
    };
    devices.iter().map(item).collect()
}

/// The device as it is in the settings; `None` for what is no device.
fn device(id: &Id) -> Option<Output> {
    match id {
        Id::Input(name, kind) | Id::Output(name, kind) => Some(Output { name: name.clone(), kind: *kind }),
        Id::Asio(input) => Some(Output { name: input.to_string(), kind: Kind::Asio }),
        Id::Program(_) | Id::Line(_) => None,
    }
}

/// The strips or buses that use a device.
pub fn users(id: &Id, mixer: &Mixer) -> Vec<Line> {
    let uses = |line: Line| mixer.device_with_kind(line) == device(id);
    match id {
        Id::Input(..) => (0..8).map(Line::Strip).filter(|line| uses(*line)).collect(),
        Id::Output(..) => (0..8).map(Line::Bus).filter(|line| uses(*line)).collect(),
        Id::Asio(input) => (0..8).filter(|i| mixer.asio_inputs(*i).contains(input)).map(Line::Strip).collect(),
        Id::Program(_) | Id::Line(_) => Vec::new(),
    }
}

/// Clears a device wherever it is used.
pub fn disconnect(id: &Id, mixer: &mut Mixer) {
    for line in users(id, mixer) {
        match (id, line) {
            (Id::Asio(input), Line::Strip(strip)) => mixer.clear_asio_input(strip, *input),
            _ => mixer.set_device(line, None),
        }
    }
}

/// What else happens when an item is taken off the page.
pub fn loss(id: &Id, mixer: &Mixer, sources: &Sources) -> Option<String> {
    if let Id::Program(program) = id {
        return sources.is_open(program).then(|| "It stays here until it closes, and so do its lines".into());
    }
    let users = users(id, mixer);
    let names = enumerate(users.iter().map(|line| mixer.title(*line)).collect())?;
    let asio = mixer.asio_strips().filter(|_| users.contains(&Line::Bus(0)));
    let asio = asio.map(|strips| format!(". Takes the ASIO inputs from {strips}")).unwrap_or_default();
    Some(format!("Disconnects {names}{asio}"))
}

/// Whether the user has put it on the page. It may be there without that.
pub fn is_added(id: &Id, settings: &Settings) -> bool {
    match id {
        Id::Program(program) => settings.applications.contains_key(program),
        Id::Output(..) => device(id).is_some_and(|device| settings.outputs.contains(&device)),
        _ => device(id).is_some_and(|device| settings.inputs.contains(&device)),
    }
}

fn save(settings: &mut Settings, change: impl FnOnce(&mut Settings)) -> Result<(), String> {
    settings.change(change).map_err(|e| format!("The settings cannot be saved: {e}"))
}

/// Shows a device on the page although nothing uses it. Changes no route.
pub fn put_on_page(id: &Id, settings: &mut Settings) -> Result<(), String> {
    let Some(device) = device(id).filter(|_| !is_added(id, settings)) else { return Ok(()) };
    let is_output = matches!(id, Id::Output(..));
    save(settings, |s| if is_output { s.outputs.push(device) } else { s.inputs.push(device) })
}

/// The same for an application. It has no strip until it is dragged to one.
pub fn put_application_on_page(
    (program, title): (&str, &str),
    file: Option<PathBuf>,
    settings: &mut Settings,
) -> Result<(), String> {
    save(settings, |settings| {
        let new = || Application::new(title.into(), None, false);
        let application = settings.applications.entry(program.into()).or_insert_with(new);
        application.file = file.unwrap_or_else(|| std::mem::take(&mut application.file));
    })
}

/// It stays on the page for as long as something uses it, or an application is open. Changes no route, but an application
/// no longer waits for its strip.
pub fn take_off(id: &Id, settings: &mut Settings) -> Result<(), String> {
    if !is_added(id, settings) {
        return Ok(());
    }
    save(settings, |settings| match id {
        Id::Program(program) => drop(settings.applications.remove(program)),
        Id::Output(..) => settings.outputs.retain(|other| Some(other) != device(id).as_ref()),
        _ => settings.inputs.retain(|other| Some(other) != device(id).as_ref()),
    })
}

/// The volume Windows has for an item that is no strip or bus, and what it belongs to; or why there is none and where to
/// change it.
pub fn volume(id: &Id, mixer: &Mixer, sources: &Sources) -> Result<(Vec<programs::Item>, Volume), &'static str> {
    let device = |name: &String, kind: Kind, line: Line, bypassed: &'static str| {
        let device = Output { name: name.clone(), kind };
        if matches!(kind, Kind::Asio | Kind::Ks) {
            return Err(bypassed);
        }
        if !mixer.choices(line, kind).contains(&device) {
            return Err("No volume while it is unavailable");
        }
        let (item, volume) =
            sources.device_volume(&device, line == Line::Bus(0)).ok_or("Windows has no volume for it")?;
        Ok((vec![item], volume))
    };
    const STRIP: &str = "No volume of its own: use its strip";
    match id {
        Id::Program(program) => sources.program_volume(program).ok_or("No volume until it plays"),
        Id::Input(name, kind) => device(name, *kind, Line::Strip(0), STRIP),
        Id::Asio(_) | Id::Line(_) => Err(STRIP),
        Id::Output(name, kind) => device(name, *kind, Line::Bus(0), "No volume of its own: use its bus"),
    }
}

impl Flow {
    pub fn new(mixer: &Mixer, sources: &Sources, settings: &Settings) -> Self {
        let mut routes = Vec::new();
        let mut connect = |from, to, waiting| routes.push(Route { from, to, waiting });
        let (strips, buses) = (settings.strips().map(Line::Strip), settings.buses().map(Line::Bus));

        let (asio, added): (Vec<_>, Vec<_>) = settings.inputs.iter().partition(|device| device.kind == Kind::Asio);
        let mut asio: BTreeSet<usize> = asio.into_iter().filter_map(|input| input.name.parse().ok()).collect();
        let mut first = devices(mixer, strips, added.into_iter(), Id::Input);
        for i in settings.strips() {
            let strip = Line::Strip(i);
            if let Some(device) = mixer.device_with_kind(strip) {
                connect(Id::Input(device.name, device.kind), Id::Line(strip), false);
            }
            for input in mixer.asio_inputs(i) {
                connect(Id::Asio(input), Id::Line(strip), false);
                asio.insert(input);
            }
        }
        first.extend(asio.into_iter().map(|input| Item {
            id: Id::Asio(input),
            title: format!("ASIO input {input}"),
            note: unless(mixer.uses_asio()),
            kind: None,
            removable: true,
        }));
        for (program, title, note) in sources.all(settings) {
            let id = Id::Program(program.into());
            let saved = settings.applications.get(program).filter(|saved| saved.waiting && !sources.is_open(program));
            let waits_for = saved.and_then(Application::strip);
            for strip in sources.strips_of(program, settings) {
                connect(id.clone(), Id::Line(Line::Strip(strip)), waits_for == Some(strip));
            }
            let removable = settings.applications.contains_key(program);
            first.push(Item { id, title: title.into(), note, kind: None, removable });
        }

        for i in settings.strips() {
            let sends = mixer.strip(i).sends;
            for bus in settings.buses().into_iter().filter(|bus| sends[*bus]) {
                connect(Id::Line(Line::Strip(i)), Id::Line(Line::Bus(bus)), false);
            }
        }
        for bus in buses {
            if let Some(device) = mixer.device_with_kind(bus) {
                connect(Id::Line(bus), Id::Output(device.name, device.kind), false);
            }
        }

        let item = |line: Line| Item {
            id: Id::Line(line),
            title: mixer.title(line),
            note: None,
            kind: None,
            removable: false,
        };
        let last = devices(mixer, buses, settings.outputs.iter(), Id::Output);
        Self { sections: [first, strips.map(item).into(), buses.map(item).into(), last], routes }
    }

    /// The name of an item, with its kind if another device has the same name.
    pub fn title(&self, id: &Id) -> String {
        let item = self.sections.iter().flatten().find(|item| item.id == *id);
        item.map_or_else(String::new, |item| match item.kind {
            Some(kind) => format!("{} ({kind})", item.title),
            None => item.title.clone(),
        })
    }

    /// The items an item can have a line to: those of the next section.
    pub fn next(&self, id: &Id) -> &[Item] {
        let section = self.sections.iter().position(|items| items.iter().any(|item| item.id == *id));
        section.and_then(|section| self.sections.get(section + 1)).map_or(&[], Vec::as_slice)
    }

    pub fn connects(&self, from: &Id, to: &Id) -> bool {
        self.routes.iter().any(|route| route.from == *from && route.to == *to)
    }

    /// Whether an item can be connected to one in the next section.
    pub fn check(&self, from: &Id, to: &Id, mixer: &Mixer, sources: &Sources, settings: &Settings) -> Answer {
        if self.connects(from, to) {
            return Err("Already connected".into());
        }
        let replaces = |routes: Vec<&Id>| {
            Some(format!("Replaces {}", enumerate(routes.into_iter().map(|id| self.title(id)).collect())?))
        };
        let inputs = || {
            let routes = self.routes.iter().filter(|route| route.to == *to && !matches!(route.from, Id::Program(_)));
            replaces(routes.map(|route| &route.from).collect())
        };
        match (from, to) {
            (Id::Program(program), Id::Line(Line::Strip(strip))) => {
                if program == SYSTEM_SOUNDS {
                    return Err("System sounds cannot be moved".into());
                }
                if !sources.has_device(*strip) {
                    return Err(NO_DEVICE.into());
                }
                let saved = settings.applications.get(program);
                let also: Vec<_> =
                    saved.into_iter().flat_map(Application::also).map(Line::Strip).map(Id::Line).collect();
                let left = self.routes.iter().filter(|route| route.from == *from && !also.contains(&route.to));
                let left = enumerate(left.map(|route| self.title(&route.to)).collect());
                Ok(left.map(|left| format!("Moves it from {left}")))
            }
            (Id::Input(..) | Id::Asio(_), Id::Line(line @ Line::Strip(_))) if !Mixer::allows(*line, Kind::Wdm) => {
                Err("Takes applications only".into())
            }
            (Id::Input(name, kind), Id::Line(line @ Line::Strip(_))) => {
                let device = Output { name: name.clone(), kind: *kind };
                if mixer.choices(*line, *kind).contains(&device) { Ok(inputs()) } else { Err("Unavailable".into()) }
            }
            (Id::Asio(_), Id::Line(Line::Strip(_))) => {
                if mixer.uses_asio() {
                    Ok(inputs())
                } else {
                    Err("Works only while A1 plays on an ASIO device".into())
                }
            }
            (Id::Line(Line::Strip(_)), Id::Line(Line::Bus(_))) => Ok(None),
            (Id::Line(line @ Line::Bus(bus)), Id::Output(name, kind)) => {
                let device = Output { name: name.clone(), kind: *kind };
                if *bus >= DEVICE_BUSES {
                    return Err(format!("{} has no output device: other programs pick it up", line.position()));
                }
                if !Mixer::allows(*line, *kind) {
                    return Err("Only A1 can use ASIO".into());
                }
                if !mixer.choices(*line, *kind).contains(&device) {
                    return Err("Unavailable".into());
                }
                let old = replaces(self.routes.iter().filter(|route| route.from == *from).map(|r| &r.to).collect());
                let strips = mixer.asio_strips().filter(|_| *bus == 0 && *kind != Kind::Asio);
                let warning = strips.map(|strips| format!("Takes the ASIO inputs from {strips}"));
                let notes: Vec<_> = old.into_iter().chain(warning).collect();
                Ok((!notes.is_empty()).then(|| notes.join(". ")))
            }
            _ => Err("Not possible".into()),
        }
    }

    /// Connects an item to one in the next section, if `check` allows it.
    pub fn connect(
        &self,
        (from, to): (&Id, &Id),
        mixer: &mut Mixer,
        sources: &mut Sources,
        settings: &mut Settings,
        now: Instant,
    ) -> Result<(), String> {
        self.check(from, to, mixer, sources, settings)?;
        let device = |name: &String, kind: &Kind| Some(Output { name: name.clone(), kind: *kind });
        match (from, to) {
            (Id::Program(program), Id::Line(Line::Strip(strip))) => {
                sources.add(settings, (program, &self.title(from)), None, *strip, now)?;
            }
            (Id::Input(name, kind), Id::Line(line)) => mixer.set_device(*line, device(name, kind)),
            (Id::Asio(input), Id::Line(Line::Strip(strip))) => mixer.set_asio_input(*strip, *input),
            (Id::Line(Line::Strip(strip)), Id::Line(Line::Bus(bus))) => mixer.set_cell(*strip, *bus, Cell::On),
            (Id::Line(line), Id::Output(name, kind)) => mixer.set_device(*line, device(name, kind)),
            _ => {}
        }
        Ok(())
    }

    /// Whether a line can be removed, and what else that takes away.
    pub fn check_removal(&self, from: &Id, to: &Id, mixer: &Mixer, sources: &Sources, settings: &Settings) -> Answer {
        if !self.connects(from, to) {
            return Err("Not connected".into());
        }
        match (from, to) {
            (Id::Program(program), Id::Line(Line::Strip(strip))) => {
                let saved = settings.applications.get(program);
                if saved.into_iter().flat_map(Application::also).any(|also| also == *strip) {
                    return Ok(Some("Only hides it here".into()));
                }
                if program == SYSTEM_SOUNDS {
                    return Err("System sounds cannot be moved".into());
                }
                if !sources.is_open(program) {
                    return Ok(None);
                }
                if !sources.is_sent_to(program, *strip) {
                    return Err(format!("Change it in the settings of {}", self.title(from)));
                }
                if sources.is_default(*strip) {
                    return Err("It uses the default device of Windows, which is this strip".into());
                }
                Ok(Some("Goes back to the default device of Windows".into()))
            }
            (Id::Line(Line::Bus(0)), Id::Output(..)) => {
                Ok(mixer.asio_strips().map(|strips| format!("Takes the ASIO inputs from {strips}")))
            }
            _ => Ok(None),
        }
    }

    /// Removes a line, if `check_removal` allows it.
    pub fn remove(
        &self,
        (from, to): (&Id, &Id),
        mixer: &mut Mixer,
        sources: &mut Sources,
        settings: &mut Settings,
        now: Instant,
    ) -> Result<(), String> {
        self.check_removal(from, to, mixer, sources, settings)?;
        match (from, to) {
            (Id::Program(program), Id::Line(Line::Strip(strip))) => {
                sources.take_away(settings, (program, &self.title(from)), *strip, now)?;
            }
            (Id::Input(..), Id::Line(line)) | (Id::Line(line), Id::Output(..)) => mixer.set_device(*line, None),
            (Id::Asio(input), Id::Line(Line::Strip(strip))) => mixer.clear_asio_input(*strip, *input),
            (Id::Line(Line::Strip(strip)), Id::Line(Line::Bus(bus))) => mixer.set_cell(*strip, *bus, Cell::Off),
            _ => {}
        }
        Ok(())
    }

    /// The item, everything that feeds it and everything it feeds: from it only to the right, and only to the left.
    /// A route is on that path if both of its ends are.
    pub fn path(&self, id: &Id) -> HashSet<Id> {
        let mut path = HashSet::from([id.clone()]);
        for right in [true, false] {
            let mut ends = vec![id];
            while let Some(end) = ends.pop() {
                for route in &self.routes {
                    let (from, to) = if right { (&route.from, &route.to) } else { (&route.to, &route.from) };
                    if from == end && path.insert(to.clone()) {
                        ends.push(to);
                    }
                }
            }
        }
        path
    }
}

/// Which lines carry sound.
#[derive(Default)]
pub struct Sounds {
    /// How loud applications and microphones are, as Windows measures them: before their volume.
    peaks: HashMap<programs::Item, f32>,
    /// The two ends of each line that carries sound, and when it was last heard.
    last: HashMap<(Id, Id), Instant>,
}

impl Sounds {
    pub fn hear(&mut self, peaks: HashMap<programs::Item, f32>) {
        self.peaks = peaks;
    }

    /// Call every 20 ms, after `Mixer::listen`. Returns whether a line has begun or stopped to carry sound.
    pub fn listen(&mut self, routes: &[Route], mixer: &Mixer, sources: &Sources, now: Instant) -> bool {
        let before = self.last.len();
        self.last.retain(|_, at| now < *at + PAUSE);
        let mut changed = self.last.len() != before;
        for route in routes {
            if !self.is_loud(route, mixer, sources) {
                continue;
            }
            changed |= self.last.insert((route.from.clone(), route.to.clone()), now).is_none();
        }
        changed
    }

    pub fn carries(&self, route: &Route) -> bool {
        self.last.contains_key(&(route.from.clone(), route.to.clone()))
    }

    pub fn is_silent(&self) -> bool {
        self.last.is_empty()
    }

    /// Whether there is sound now, after the mutes in front of the line.
    fn is_loud(&self, route: &Route, mixer: &Mixer, sources: &Sources) -> bool {
        let is_heard = |(item, volume): (programs::Item, Volume)| {
            !volume.mute && self.peaks.get(&item).is_some_and(|peak| peak * volume.level > SOUND)
        };
        match (&route.from, &route.to) {
            // One that waits has no connection yet.
            (Id::Program(program), Id::Line(Line::Strip(strip))) => {
                sources.program_on(program, *strip).is_some_and(is_heard)
            }
            // What Windows does not measure is judged by what the strip hears.
            (Id::Input(name, kind), Id::Line(Line::Strip(strip))) => {
                let device = Output { name: name.clone(), kind: *kind };
                sources.device_volume(&device, false).map_or_else(|| mixer.hears(*strip), is_heard)
            }
            (Id::Asio(_), Id::Line(Line::Strip(strip))) => mixer.hears(*strip),
            (Id::Line(Line::Strip(strip)), Id::Line(Line::Bus(bus))) => mixer.feeds(*strip, *bus),
            (Id::Line(Line::Bus(bus)), Id::Output(..)) => mixer.plays(*bus),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mixer::{BUSES, STRIPS};
    use crate::programs::{Programs as _, fake::Fake as FakePrograms};
    use crate::remote::{Stage, fake::Fake};
    use std::sync::Arc;

    struct Rig {
        voicemeeter: Arc<Fake>,
        programs: FakePrograms,
        mixer: Mixer,
        sources: Sources,
        settings: Settings,
        now: Instant,
    }

    impl Rig {
        /// The device of strip 6 is `Strip(5)`, and so on.
        fn new(sessions: &[(&str, &str, bool)]) -> Self {
            let voicemeeter = Arc::new(Fake::potato());
            let mut sources = Sources::default();
            sources.set_devices((0..8).map(|i| (i, format!("Strip({i})"))).collect());
            Self {
                mixer: Mixer::new(Ok(voicemeeter.clone())),
                voicemeeter,
                programs: FakePrograms::new(sessions),
                sources,
                settings: Settings::default(),
                now: Instant::now(),
            }
        }

        /// Chosen in Voicemeeter.
        fn select(&self, line: &str, name: &str, kind: Kind) {
            self.voicemeeter.put_text(&format!("{line}.device.name"), name);
            self.voicemeeter.put(&format!("{line}.device.type"), kind as u8 as f32);
        }

        fn add(&mut self, program: &str, strip: Option<usize>, waiting: bool) {
            let title = program.trim_end_matches(".exe").into();
            self.settings.applications.insert(program.into(), Application::new(title, strip, waiting));
        }

        fn loss(&self, id: &Id) -> Option<String> {
            loss(id, &self.mixer, &self.sources)
        }

        /// Reads everything and checks what is always true: nothing is written, no item is there twice, and each route
        /// is there once and joins two sections next to each other.
        fn flow(&mut self) -> Flow {
            self.mixer.step(self.now);
            self.mixer.set_outputs(self.voicemeeter.state().outputs.clone());
            self.mixer.set_inputs(self.voicemeeter.state().inputs.clone());
            self.sources.update(self.programs.list().unwrap(), self.now);
            let flow = Flow::new(&self.mixer, &self.sources, &self.settings);
            self.mixer.step(self.now);
            assert_eq!((self.voicemeeter.take_writes(), self.programs.take_writes()), (vec![], vec![]));
            assert_eq!(self.sources.take_writes(), []);
            let section = |id: &Id| {
                let sections = flow.sections.iter().enumerate();
                let places = sections.flat_map(|(i, items)| items.iter().filter(|item| item.id == *id).map(move |_| i));
                let places: Vec<_> = places.collect();
                assert_eq!(places.len(), 1, "{id:?}");
                places[0]
            };
            for item in flow.sections.iter().flatten() {
                section(&item.id);
            }
            for (i, route) in flow.routes.iter().enumerate() {
                assert_eq!(section(&route.from) + 1, section(&route.to), "{route:?}");
                assert!(!flow.routes[..i].contains(route), "{route:?}");
            }
            flow
        }
    }

    /// Settings that can be saved.
    struct File(std::path::PathBuf);

    impl File {
        fn new(name: &str) -> (Self, Settings) {
            let path = std::env::temp_dir().join(format!("vmr-flow-{name}-{}.toml", std::process::id()));
            let settings = Settings::load(&path).unwrap();
            (Self(path), settings)
        }
    }

    impl Drop for File {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    impl Rig {
        /// Drops an item on one in the next section, both by their titles. Returns what the page says before and what
        /// is written to Voicemeeter and Windows.
        fn connect(&mut self, from: &str, to: &str) -> (Answer, Vec<String>) {
            self.change(from, to, false)
        }

        /// The same for removing the line between them.
        fn remove(&mut self, from: &str, to: &str) -> (Answer, Vec<String>) {
            self.change(from, to, true)
        }

        fn change(&mut self, from: &str, to: &str, remove: bool) -> (Answer, Vec<String>) {
            let flow = self.flow();
            let find = |section: usize, title: &str| {
                let id = flow.sections[section].iter().map(|item| &item.id).find(|id| flow.title(id) == title);
                id.cloned()
            };
            let (from, to) = (0..3).find_map(|i| Some((find(i, from)?, find(i + 1, to)?))).unwrap();
            let check = if remove { Flow::check_removal } else { Flow::check };
            let answer = check(&flow, &from, &to, &self.mixer, &self.sources, &self.settings);
            let (mixer, sources, settings) = (&mut self.mixer, &mut self.sources, &mut self.settings);
            let change = if remove { Flow::remove } else { Flow::connect };
            let done = change(&flow, (&from, &to), mixer, sources, settings, self.now);
            assert_eq!(done, answer.clone().map(|_| ()));
            (answer, self.writes())
        }

        /// Carries out what is waiting. Returns what is written to Voicemeeter and Windows.
        fn writes(&mut self) -> Vec<String> {
            for _ in 0..10 {
                self.mixer.step(self.now);
                self.now += std::time::Duration::from_millis(20);
                self.voicemeeter.tick(20);
            }
            self.sources.take_writes().iter().for_each(|write| write.send(&self.programs).unwrap());
            let mut writes = self.voicemeeter.take_writes();
            writes.extend(self.programs.take_writes());
            // FR-022.
            for write in &writes {
                assert!(!["Gain", "Mute", "Fade", "%"].iter().any(|level| write.contains(level)), "{write}");
            }
            assert_eq!(self.mixer.take_errors(), NONE);
            writes
        }
    }

    fn done(note: &str, writes: &[&str]) -> (Answer, Vec<String>) {
        let note = (!note.is_empty()).then(|| note.to_owned());
        (Ok(note), writes.iter().map(|write| write.to_string()).collect())
    }

    fn refused(reason: &str) -> (Answer, Vec<String>) {
        (Err(reason.into()), vec![])
    }

    #[test]
    fn an_application_is_moved_to_the_strip_it_is_dropped_on() {
        let sessions = [("talk.exe", "Strip(5)", true), (SYSTEM_SOUNDS, "Strip(5)", false)];
        let mut rig = Rig::new(&sessions);
        let (_file, settings) = File::new("application");
        rig.settings = settings;
        rig.voicemeeter.state().inputs = vec![device(Kind::Wdm, "Microphone")];
        rig.select("Strip[0]", "Microphone", Kind::Wdm);
        let moved = done("Moves it from Virtual In 1", &["talk.exe → Strip(0)"]);
        assert_eq!(rig.connect("talk", "Hardware In 1"), moved);
        // Its microphone stays.
        let expected = ["Microphone → Hardware In 1", "System sounds → Virtual In 1", "talk → Hardware In 1"];
        assert_eq!(lines(&rig.flow()), expected);
        assert_eq!(rig.settings.applications["talk.exe"], {
            let mut saved = Application::new("talk".into(), Some(0), false);
            saved.file = "talk.exe".into();
            saved
        });
        assert_eq!(rig.connect("talk", "Hardware In 1"), refused("Already connected"));
        assert_eq!(rig.connect("System sounds", "Hardware In 1"), refused("System sounds cannot be moved"));
        // "Show here too" is not a route of its own, and stays.
        rig.settings.applications.get_mut("talk.exe").unwrap().show_also(6, true);
        assert_eq!(rig.connect("talk", "Virtual In 3"), done("Moves it from Hardware In 1", &["talk.exe → Strip(7)"]));
        assert_eq!(lines(&rig.flow())[2..], ["talk → Virtual In 2", "talk → Virtual In 3"]);
        rig.sources.set_devices([(5, "Strip(5)".into())].into());
        assert_eq!(rig.connect("talk", "Hardware In 1"), refused(NO_DEVICE));
    }

    #[test]
    fn an_application_without_a_device_waits_for_the_strip() {
        let mut rig = Rig::new(&[]);
        let (_file, settings) = File::new("waiting");
        rig.settings = settings;
        rig.add("game.exe", None, false);
        assert_eq!(rig.connect("game", "Virtual In 3"), done("", &[]));
        assert_eq!(lines(&rig.flow()), ["game → Virtual In 3 waiting"]);
        assert_eq!(rig.connect("game", "Virtual In 2"), done("Moves it from Virtual In 3", &[]));
        assert_eq!(lines(&rig.flow()), ["game → Virtual In 2 waiting"]);
    }

    #[test]
    fn nothing_moves_if_the_settings_cannot_be_saved() {
        let mut rig = Rig::new(&[("talk.exe", "Strip(5)", true)]);
        let flow = rig.flow();
        let (from, to) = (Id::Program("talk.exe".into()), Id::Line(Line::Strip(0)));
        // The usual settings of a test have no file.
        let done = flow.connect((&from, &to), &mut rig.mixer, &mut rig.sources, &mut rig.settings, rig.now);
        assert!(done.unwrap_err().starts_with("The settings cannot be saved"));
        assert_eq!(lines(&rig.flow()), ["talk → Virtual In 1"]);
    }

    #[test]
    fn a_microphone_replaces_the_one_of_the_strip() {
        let mut rig = Rig::new(&[("talk.exe", "Strip(0)", true)]);
        let (wdm, mme) = (device(Kind::Wdm, "Microphone"), device(Kind::Mme, "Microphone"));
        rig.voicemeeter.state().inputs = vec![wdm.clone(), mme.clone()];
        rig.settings.inputs = vec![wdm, mme, device(Kind::Ks, "Unplugged"), device(Kind::Asio, "1")];
        let (wdm, mme) = ("Microphone (WDM)", "Microphone (MME)");
        assert_eq!(rig.connect(wdm, "Hardware In 1"), done("", &["Strip[0].device.wdm=Microphone"]));
        assert_eq!(lines(&rig.flow()), ["Microphone → Hardware In 1", "talk → Hardware In 1"]);
        let replaces = format!("Replaces {wdm}");
        assert_eq!(rig.connect(mme, "Hardware In 1"), done(&replaces, &["Strip[0].device.mme=Microphone"]));
        assert_eq!(rig.connect(mme, "Hardware In 1"), refused("Already connected"));
        assert_eq!(rig.connect("Unplugged", "Hardware In 1"), refused("Unavailable"));
        assert_eq!(rig.connect(wdm, "Virtual In 1"), refused("Takes applications only"));
        assert_eq!(rig.connect("ASIO input 1", "Virtual In 1"), refused("Takes applications only"));
        let no_asio = refused("Works only while A1 plays on an ASIO device");
        assert_eq!(rig.connect("ASIO input 1", "Hardware In 1"), no_asio);
    }

    #[test]
    fn an_asio_input_replaces_the_device_of_the_strip_and_the_other_way_round() {
        let mut rig = Rig::new(&[]);
        rig.voicemeeter.state().inputs = vec![device(Kind::Wdm, "Microphone")];
        rig.voicemeeter.state().outputs = vec![device(Kind::Asio, "Interface")];
        rig.select("Bus[0]", "Interface", Kind::Asio);
        rig.select("Strip[1]", "Microphone", Kind::Wdm);
        rig.settings.inputs = vec![device(Kind::Asio, "2")];
        let writes = ["Strip[1].device.wdm=", "patch.asio[2]=2", "patch.asio[3]=2"];
        assert_eq!(rig.connect("ASIO input 2", "Hardware In 2"), done("Replaces Microphone", &writes));
        assert_eq!(lines(&rig.flow()), ["ASIO input 2 → Hardware In 2", "A1 → Interface"]);
        rig.voicemeeter.put("patch.asio[2]", 1.0);
        rig.settings.inputs.push(device(Kind::Wdm, "Microphone"));
        let replaced = done("Replaces ASIO input 1 and ASIO input 2", &["Strip[1].device.wdm=Microphone"]);
        assert_eq!(rig.connect("Microphone", "Hardware In 2"), replaced);
        assert_eq!(lines(&rig.flow()), ["Microphone → Hardware In 2", "A1 → Interface"]);
    }

    #[test]
    fn a_strip_is_sent_to_one_more_bus() {
        let mut rig = Rig::new(&[]);
        rig.voicemeeter.put("Strip[5].A2", 1.0);
        assert_eq!(rig.connect("Virtual In 1", "A1"), done("", &["Strip[5].A1=1"]));
        assert_eq!(rig.connect("Virtual In 1", "B3"), done("", &["Strip[5].B3=1"]));
        assert_eq!(rig.connect("Virtual In 1", "A2"), refused("Already connected"));
        assert_eq!(lines(&rig.flow()), ["Virtual In 1 → A1", "Virtual In 1 → A2", "Virtual In 1 → B3"]);
    }

    #[test]
    fn a_bus_plays_on_the_device_it_is_dropped_on() {
        let mut rig = Rig::new(&[]);
        let devices = [(Kind::Wdm, "Speakers"), (Kind::Ks, "Headphones"), (Kind::Mme, "Headphones")];
        let asio = [device(Kind::Asio, "Interface"), device(Kind::Asio, "Other interface")];
        rig.settings.outputs = devices.map(|(kind, name)| device(kind, name)).into_iter().chain(asio).collect();
        rig.voicemeeter.state().outputs = rig.settings.outputs.clone();
        rig.settings.outputs.push(device(Kind::Wdm, "Unplugged"));
        assert_eq!(rig.connect("A2", "Speakers"), done("", &["Bus[1].device.wdm=Speakers"]));
        assert_eq!(rig.connect("A2", "Headphones (KS)"), done("Replaces Speakers", &["Bus[1].device.ks=Headphones"]));
        assert_eq!(
            rig.connect("A2", "Headphones (MME)"),
            done("Replaces Headphones (KS)", &["Bus[1].device.mme=Headphones"])
        );
        assert_eq!(rig.connect("A2", "Interface"), refused("Only A1 can use ASIO"));
        assert_eq!(rig.connect("A2", "Unplugged"), refused("Unavailable"));
        let picked_up = refused("B1 has no output device: other programs pick it up");
        assert_eq!(rig.connect("B1", "Speakers"), picked_up);
        assert_eq!(rig.connect("A1", "Interface"), done("", &["Bus[0].device.asio=Interface"]));

        // Two strips hear the inputs of that interface.
        rig.voicemeeter.put_text("Strip[0].Label", "Voice");
        for channel in [0, 1, 4] {
            rig.voicemeeter.put(&format!("patch.asio[{channel}]"), 1.0);
        }
        let other = done("Replaces Interface", &["Bus[0].device.asio=Other interface"]);
        assert_eq!(rig.connect("A1", "Other interface"), other);
        let warning = "Replaces Other interface. Takes the ASIO inputs from Voice and Hardware In 3";
        assert_eq!(rig.connect("A1", "Speakers"), done(warning, &["Bus[0].device.wdm=Speakers"]));
        assert_eq!(rig.connect("A1", "Headphones (KS)").0, Ok(Some("Replaces Speakers".into())));
    }

    #[test]
    fn removing_the_line_of_an_application_sends_it_to_the_default_device() {
        let sessions = [("talk.exe", "Strip(5)", true), (SYSTEM_SOUNDS, "Strip(5)", true)];
        let mut rig = Rig::new(&sessions);
        let (_file, settings) = File::new("removed");
        rig.settings = settings;
        rig.connect("talk", "Virtual In 2").0.unwrap();
        rig.settings.applications.get_mut("talk.exe").unwrap().show_also(7, true);
        // Only the strip it is shown under too.
        assert_eq!(rig.remove("talk", "Virtual In 3"), done("Only hides it here", &[]));
        let sounds = "System sounds → Virtual In 1";
        assert_eq!(lines(&rig.flow()), [sounds, "talk → Virtual In 2"]);
        let default = "Goes back to the default device of Windows";
        assert_eq!(rig.remove("talk", "Virtual In 2"), done(default, &["talk.exe → default"]));
        // It stays on the page.
        assert_eq!(rig.settings.applications["talk.exe"].strip(), None);
        assert_eq!(rig.remove("System sounds", "Virtual In 1"), refused("System sounds cannot be moved"));
    }

    #[test]
    fn a_line_that_the_application_or_windows_chose_is_not_removed() {
        let mut rig = Rig::new(&[("own.exe", "Strip(0)", true)]);
        let (_file, settings) = File::new("own");
        rig.settings = settings;
        rig.flow();
        for _ in 0..20 {
            let sound = (programs::Item::Program { program: "own.exe".into(), device: "Strip(0)".into() }, 0.2);
            rig.sources.hear(&[sound], rig.now);
        }
        // It plays on strip 1, but Windows sends it to strip 6.
        rig.programs.change(|listing| drop(listing.chosen.insert("own.exe".into(), "Strip(5)".into())));
        assert_eq!(lines(&rig.flow()), ["own → Hardware In 1"]);
        assert_eq!(rig.remove("own", "Hardware In 1"), refused("Change it in the settings of own"));
        rig.programs.change(|listing| {
            listing.chosen.clear();
            listing.default = "Strip(0)".into();
        });
        let default = refused("It uses the default device of Windows, which is this strip");
        assert_eq!(rig.remove("own", "Hardware In 1"), default);
        assert!(rig.settings.applications.is_empty());
    }

    #[test]
    fn a_waiting_application_no_longer_waits_without_its_line() {
        let mut rig = Rig::new(&[]);
        let (_file, settings) = File::new("no-longer-waiting");
        rig.settings = settings;
        rig.add("game.exe", None, false);
        rig.connect("game", "Virtual In 3").0.unwrap();
        assert_eq!(rig.remove("game", "Virtual In 3"), done("", &[]));
        assert_eq!(lines(&rig.flow()), NONE);
        let saved = &rig.settings.applications["game.exe"];
        assert_eq!((saved.strip(), saved.waiting), (None, false));
    }

    #[test]
    fn removing_any_other_line_clears_only_that_route() {
        let mut rig = Rig::new(&[]);
        rig.voicemeeter.state().inputs = vec![device(Kind::Wdm, "Microphone")];
        rig.voicemeeter.state().outputs = vec![device(Kind::Asio, "Interface"), device(Kind::Wdm, "Speakers")];
        rig.select("Strip[0]", "Microphone", Kind::Wdm);
        rig.select("Bus[0]", "Interface", Kind::Asio);
        rig.select("Bus[1]", "Speakers", Kind::Wdm);
        for (parameter, value) in
            [("patch.asio[2]", 1.0), ("patch.asio[3]", 2.0), ("Strip[0].A1", 1.0), ("Strip[0].B1", 1.0)]
        {
            rig.voicemeeter.put(parameter, value);
        }
        rig.settings.inputs = vec![device(Kind::Wdm, "Microphone")];
        assert_eq!(rig.remove("Hardware In 1", "A1"), done("", &["Strip[0].A1=0"]));
        assert_eq!(rig.remove("Hardware In 1", "A1"), refused("Not connected"));
        assert_eq!(rig.remove("Microphone", "Hardware In 1"), done("", &["Strip[0].device.wdm="]));
        // Only the side that hears it.
        assert_eq!(rig.remove("ASIO input 2", "Hardware In 2"), done("", &["patch.asio[3]=0"]));
        assert_eq!(rig.remove("A2", "Speakers"), done("", &["Bus[1].device.wdm="]));
        let left = ["ASIO input 1 → Hardware In 2", "Hardware In 1 → B1", "A1 → Interface"];
        assert_eq!(lines(&rig.flow()), left);
        let warning = "Takes the ASIO inputs from Hardware In 2";
        assert_eq!(rig.remove("A1", "Interface").0, Ok(Some(warning.into())));
        assert_eq!(lines(&rig.flow()), ["Hardware In 1 → B1"]);
    }

    #[test]
    fn items_have_the_volume_of_windows_or_a_reason_why_not() {
        let mut rig = Rig::new(&[("talk.exe", "Strip(5)", true)]);
        rig.add("game.exe", None, false);
        let state = || rig.voicemeeter.state();
        state().inputs = vec![device(Kind::Wdm, "Microphone"), device(Kind::Ks, "Microphone")];
        state().outputs =
            vec![device(Kind::Wdm, "Speakers"), device(Kind::Mme, "Other"), device(Kind::Asio, "Interface")];
        rig.programs.add_device("Microphone", false, 0.3);
        rig.programs.add_device("Speakers", true, 0.4);
        rig.flow();
        let shown = |id: Id| volume(&id, &rig.mixer, &rig.sources).map(|(items, volume)| (items.len(), volume.level));
        let output = |name: &str, kind| shown(Id::Output(name.into(), kind));
        assert_eq!(shown(Id::Program("talk.exe".into())), Ok((1, 1.0)));
        assert_eq!(shown(Id::Program("game.exe".into())), Err("No volume until it plays"));
        assert_eq!(shown(Id::Input("Microphone".into(), Kind::Wdm)), Ok((1, 0.3)));
        let strip = Err("No volume of its own: use its strip");
        assert_eq!([shown(Id::Input("Microphone".into(), Kind::Ks)), shown(Id::Asio(1))], [strip, strip]);
        assert_eq!(output("Speakers", Kind::Wdm), Ok((1, 0.4)));
        assert_eq!(output("Interface", Kind::Asio), Err("No volume of its own: use its bus"));
        assert_eq!(output("Other", Kind::Mme), Err("Windows has no volume for it"));
        assert_eq!(output("Unplugged", Kind::Wdm), Err("No volume while it is unavailable"));
    }

    #[test]
    fn a_line_carries_sound_after_the_mutes_in_front_of_it() {
        let mut rig = Rig::new(&[("talk.exe", "Strip(5)", true)]);
        let state = || rig.voicemeeter.state();
        state().inputs = vec![device(Kind::Wdm, "Microphone"), device(Kind::Ks, "Direct")];
        state().outputs = vec![device(Kind::Asio, "Interface")];
        rig.select("Strip[0]", "Microphone", Kind::Wdm);
        rig.select("Strip[1]", "Direct", Kind::Ks);
        rig.select("Bus[0]", "Interface", Kind::Asio);
        rig.voicemeeter.put("patch.asio[4]", 3.0);
        rig.programs.add_device("Microphone", false, 1.0);
        for send in ["Strip[0].A1", "Strip[5].A1", "Strip[5].B1"] {
            rig.voicemeeter.put(send, 1.0);
        }
        rig.add("later.exe", Some(5), true);

        let mut sounds = Sounds::default();
        // Every line with sound after 20 ms, by its two ends.
        let mut listen = |rig: &mut Rig, wait: u64| {
            rig.now += Duration::from_millis(wait);
            let flow = rig.flow();
            rig.mixer.listen();
            let changed = sounds.listen(&flow.routes, &rig.mixer, &rig.sources, rig.now);
            let carries = flow.routes.iter().filter(|route| sounds.carries(route));
            let mut lines: Vec<_> =
                carries.map(|route| format!("{} → {}", flow.title(&route.from), flow.title(&route.to))).collect();
            assert_eq!(lines.is_empty(), sounds.is_silent());
            lines.sort();
            let peaks = rig.programs.peaks.lock().unwrap();
            sounds.hear(peaks.iter().map(|(item, peak)| (item.clone(), *peak)).collect());
            (lines, changed)
        };
        let lines = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        assert_eq!(listen(&mut rig, 20), (vec![], false));

        // Each line by its own measure.
        let level = |rig: &Rig, stage, channel, level: f32| {
            rig.voicemeeter.state().levels.insert((stage, channel), level);
        };
        let peak = |rig: &Rig, item: programs::Item, peak: f32| {
            rig.programs.peaks.lock().unwrap().insert(item, peak);
        };
        let talk = programs::Item::Program { program: "talk.exe".into(), device: "Strip(5)".into() };
        let microphone = programs::Item::Device("input Microphone".into());
        peak(&rig, talk.clone(), 0.1);
        listen(&mut rig, 20);
        assert_eq!(listen(&mut rig, 20), (lines(&["talk → Virtual In 1"]), true));
        assert_eq!(listen(&mut rig, 20), (lines(&["talk → Virtual In 1"]), false));
        peak(&rig, talk.clone(), 0.0);
        peak(&rig, microphone.clone(), 0.1);
        listen(&mut rig, 20);
        assert_eq!(listen(&mut rig, 300), (lines(&["Microphone → Hardware In 1"]), true));
        peak(&rig, microphone.clone(), 0.0);
        level(&rig, Stage::Input, 2, 0.1);
        level(&rig, Stage::Input, 5, 0.1);
        listen(&mut rig, 20);
        // Neither is measured by Windows.
        let unmeasured = ["ASIO input 3 → Hardware In 3", "Direct → Hardware In 2"];
        assert_eq!(listen(&mut rig, 300).0, lines(&unmeasured));
        rig.voicemeeter.state().levels.clear();
        level(&rig, Stage::Input, 10, 0.1);
        let sends = ["Virtual In 1 → A1", "Virtual In 1 → B1"];
        assert_eq!(listen(&mut rig, 300).0, lines(&sends));
        level(&rig, Stage::Input, 10, 0.0);
        level(&rig, Stage::Output, 0, 0.1);
        assert_eq!(listen(&mut rig, 300).0, lines(&["A1 → Interface"]));

        // A mute stops what is after it, not what is before it. The volume counts too.
        level(&rig, Stage::Input, 10, 0.1);
        peak(&rig, talk.clone(), 0.1);
        listen(&mut rig, 20);
        let all = [&["A1 → Interface"], &sends[..], &["talk → Virtual In 1"]].concat();
        assert_eq!(listen(&mut rig, 20).0, lines(&all));
        rig.voicemeeter.put("Strip[5].Mute", 1.0);
        assert_eq!(listen(&mut rig, 280).0.len(), 4, "a short pause");
        assert_eq!(listen(&mut rig, 40), (lines(&["A1 → Interface", "talk → Virtual In 1"]), true));
        rig.voicemeeter.put("Bus[0].Mute", 1.0);
        assert_eq!(listen(&mut rig, 300).0, lines(&["talk → Virtual In 1"]));
        rig.programs.change(|listing| listing.sessions[0].volume.level = 0.005);
        assert_eq!(listen(&mut rig, 300).0, lines(&[]));
        rig.programs.change(|listing| listing.sessions[0].volume = Volume { level: 1.0, mute: true });
        assert_eq!(listen(&mut rig, 300).0, lines(&[]));
    }

    #[test]
    fn a_device_is_put_on_the_page_and_taken_off_without_a_route() {
        let (file, settings) = File::new("on-page");
        let mut rig = Rig::new(&[]);
        rig.settings = settings;
        let (speakers, headphones) = (device(Kind::Wdm, "Speakers"), device(Kind::Ks, "Speakers"));
        rig.voicemeeter.state().outputs = vec![speakers.clone(), headphones.clone()];
        rig.voicemeeter.state().inputs = vec![device(Kind::Wdm, "Microphone")];
        rig.select("Bus[1]", "Speakers", Kind::Wdm);
        let (used, new) = (Id::Output("Speakers".into(), Kind::Wdm), Id::Output("Speakers".into(), Kind::Ks));
        let removable = |rig: &mut Rig, section: usize| {
            rig.flow().sections[section].iter().map(|item| item.removable).collect::<Vec<_>>()
        };
        assert_eq!(removable(&mut rig, 3), [true]);
        assert_eq!((users(&used, &rig.mixer), users(&new, &rig.mixer)), (vec![Line::Bus(1)], vec![]));
        assert_eq!([&used, &new].map(|id| rig.loss(id)), [Some("Disconnects A2".into()), None]);
        // Twice is the same as once.
        for _ in 0..2 {
            put_on_page(&new, &mut rig.settings).unwrap();
        }
        assert_eq!(rig.settings.outputs, [headphones]);
        assert_eq!(removable(&mut rig, 3), [true, true]);
        assert_eq!(lines(&rig.flow()), ["A2 → Speakers | WDM"].map(|line| line.replace(" | WDM", "")));
        // Kept over a restart, also while it is unplugged.
        rig.settings = Settings::load(&file.0).unwrap();
        rig.voicemeeter.state().outputs.pop();
        assert_eq!(shown(&rig.flow(), 3), ["Speakers | WDM", "Speakers | KS | Unavailable"]);
        // One in use stays, even if it was added.
        put_on_page(&used, &mut rig.settings).unwrap();
        for id in [&used, &new] {
            take_off(id, &mut rig.settings).unwrap();
        }
        assert_eq!(shown(&rig.flow(), 3), ["Speakers"]);
        assert_eq!(Settings::load(&file.0).unwrap().outputs, []);
        // The same for an input device.
        let microphone = Id::Input("Microphone".into(), Kind::Wdm);
        put_on_page(&microphone, &mut rig.settings).unwrap();
        assert_eq!((removable(&mut rig, 0), rig.settings.outputs.len()), (vec![true], 0));
        take_off(&microphone, &mut rig.settings).unwrap();
        assert_eq!(shown(&rig.flow(), 0), NONE);
        rig.select("Strip[0]", "Microphone", Kind::Wdm);
        rig.flow();
        assert_eq!(rig.loss(&microphone).unwrap(), "Disconnects Hardware In 1");
        // The strips that hear A1's device lose it too.
        rig.voicemeeter.put("patch.asio[2]", 1.0);
        rig.select("Bus[0]", "Interface", Kind::Asio);
        rig.flow();
        let text = "Disconnects A1. Takes the ASIO inputs from Hardware In 2";
        assert_eq!(rig.loss(&Id::Output("Interface".into(), Kind::Asio)).unwrap(), text);
        assert_eq!(rig.loss(&used).unwrap(), "Disconnects A2");
        // Nothing changes if it cannot be saved.
        rig.settings = Settings::default();
        assert!(put_on_page(&new, &mut rig.settings).unwrap_err().starts_with("The settings cannot be saved: "));
        // One that was never added needs no saving.
        assert_eq!(take_off(&new, &mut rig.settings), Ok(()));
        assert_eq!(rig.settings.outputs, []);
    }

    #[test]
    fn inputs_in_use_are_disconnected_when_they_are_taken_off() {
        let mut rig = Rig::new(&[]);
        rig.voicemeeter.state().inputs = vec![device(Kind::Wdm, "Microphone")];
        rig.select("Bus[0]", "Interface", Kind::Asio);
        for strip in ["Strip[0]", "Strip[3]"] {
            rig.select(strip, "Microphone", Kind::Wdm);
        }
        for (channel, input) in [(2, 1.0), (3, 2.0), (4, 2.0), (5, 2.0)] {
            rig.voicemeeter.put(&format!("patch.asio[{channel}]"), input);
        }
        let flow = rig.flow();
        assert_eq!(shown(&flow, 0), ["Microphone", "ASIO input 1", "ASIO input 2"]);
        assert!(flow.sections[0].iter().all(|item| item.removable));
        let (microphone, input) = (Id::Input("Microphone".into(), Kind::Wdm), Id::Asio(2));
        assert_eq!(rig.loss(&microphone).unwrap(), "Disconnects Hardware In 1 and Hardware In 4");
        assert_eq!(rig.loss(&input).unwrap(), "Disconnects Hardware In 2 and Hardware In 3");
        disconnect(&input, &mut rig.mixer);
        disconnect(&microphone, &mut rig.mixer);
        let mut writes = rig.writes();
        writes.sort();
        let sources = ["Strip[0].device.wdm=", "Strip[3].device.wdm="];
        assert_eq!(writes, [&sources[..], &["patch.asio[3]=0", "patch.asio[4]=0", "patch.asio[5]=0"]].concat());
        assert_eq!(lines(&rig.flow()), ["ASIO input 1 → Hardware In 2", "A1 → Interface"]);
    }

    #[test]
    fn an_application_and_an_asio_input_are_put_on_the_page_without_a_route() {
        let (file, settings) = File::new("add-source");
        let mut rig = Rig::new(&[]);
        rig.settings = settings;
        let id = |program: &str| Id::Program(program.into());
        put_application_on_page(("game.exe", "Game"), Some("C:/Games/game.exe".into()), &mut rig.settings).unwrap();
        // Again, without knowing the file.
        put_application_on_page(("game.exe", "Other"), None, &mut rig.settings).unwrap();
        put_on_page(&Id::Asio(2), &mut rig.settings).unwrap();
        rig.settings = Settings::load(&file.0).unwrap();
        assert_eq!(rig.settings.applications["game.exe"].file, PathBuf::from("C:/Games/game.exe"));
        let flow = rig.flow();
        assert_eq!(shown(&flow, 0), ["ASIO input 2 | Unavailable", "Game | Not playing"]);
        assert!(flow.sections[0].iter().all(|item| item.removable));
        assert_eq!((lines(&flow), rig.loss(&id("game.exe"))), (vec![], None));
        // Its strip is kept if it is added again.
        rig.settings.applications.insert("game.exe".into(), Application::new("Game".into(), Some(6), true));
        put_application_on_page(("game.exe", "Game"), None, &mut rig.settings).unwrap();
        assert_eq!(lines(&rig.flow()), ["Game → Virtual In 2 waiting"]);
        // One that is open is there anyway, and stays with its line.
        rig.programs.open("talk.exe", "Strip(0)", true);
        assert_eq!(rig.flow().sections[0].iter().map(|item| item.removable).collect::<Vec<_>>(), [true, true, false]);
        put_application_on_page(("talk.exe", "talk"), None, &mut rig.settings).unwrap();
        assert!(rig.flow().sections[0].iter().all(|item| item.removable));
        assert_eq!(rig.loss(&id("talk.exe")).unwrap(), "It stays here until it closes, and so do its lines");
        for id in [id("talk.exe"), id("game.exe"), Id::Asio(2)] {
            take_off(&id, &mut rig.settings).unwrap();
        }
        let flow = rig.flow();
        assert_eq!((shown(&flow, 0), lines(&flow)), (vec!["talk".to_owned()], vec!["talk → Hardware In 1".to_owned()]));
        assert_eq!(rig.writes(), NONE);
    }

    /// The titles of a section, with kind and note if there is one.
    fn shown(flow: &Flow, section: usize) -> Vec<String> {
        let items = flow.sections[section].iter();
        items
            .map(|item| {
                [Some(&*item.title), item.kind, item.note].into_iter().flatten().collect::<Vec<_>>().join(" | ")
            })
            .collect()
    }

    fn lines(flow: &Flow) -> Vec<String> {
        let title = |id: &Id| &flow.sections.iter().flatten().find(|item| item.id == *id).unwrap().title;
        let line = |route: &Route| {
            let waiting = if route.waiting { " waiting" } else { "" };
            format!("{} → {}{waiting}", title(&route.from), title(&route.to))
        };
        flow.routes.iter().map(line).collect()
    }

    fn device(kind: Kind, name: &str) -> Output {
        Output { name: name.into(), kind }
    }

    const NONE: [&str; 0] = [];

    #[test]
    fn strips_and_buses_are_there_in_the_order_of_the_mixer_page() {
        let mut rig = Rig::new(&[]);
        let flow = rig.flow();
        assert_eq!(
            [0, 1, 2, 3].map(|i| shown(&flow, i)),
            [vec![], STRIPS.map(String::from).into(), BUSES.map(String::from).into(), vec![]]
        );
        assert_eq!(lines(&flow), NONE);
        rig.settings.relocate(Line::Strip(7), 0);
        rig.settings.relocate(Line::Bus(0), 8);
        rig.voicemeeter.put_text("Strip[7].Label", "Chat");
        rig.voicemeeter.put_text("Bus[1].Label", "Headphones");
        let flow = rig.flow();
        assert_eq!(shown(&flow, 1)[..2], ["Chat", "Hardware In 1"]);
        assert_eq!(shown(&flow, 2), ["Headphones", "A3", "A4", "A5", "B1", "B2", "B3", "A1"]);
    }

    #[test]
    fn a_strip_has_a_line_to_each_bus_it_is_sent_to() {
        let mut rig = Rig::new(&[]);
        for send in ["Strip[0].A1", "Strip[0].B1", "Strip[7].A1"] {
            rig.voicemeeter.put(send, 1.0);
        }
        assert_eq!(lines(&rig.flow()), ["Hardware In 1 → A1", "Hardware In 1 → B1", "Virtual In 3 → A1"]);
        rig.voicemeeter.put("Strip[0].A1", 0.0);
        assert_eq!(lines(&rig.flow()), ["Hardware In 1 → B1", "Virtual In 3 → A1"]);
    }

    #[test]
    fn an_application_has_a_line_to_each_strip_where_it_plays() {
        let mut rig = Rig::new(&[
            ("talk.exe", "Strip(2)", true),
            ("talk.exe", "Strip(5)", true),
            ("Zoo.exe", "Strip(5)", true),
            (SYSTEM_SOUNDS, "Strip(5)", false),
            ("player.exe", "Speakers", true),
        ]);
        let flow = rig.flow();
        assert_eq!(shown(&flow, 0), ["player", "System sounds", "talk", "Zoo"]);
        let expected =
            ["System sounds → Virtual In 1", "talk → Hardware In 3", "talk → Virtual In 1", "Zoo → Virtual In 1"];
        assert_eq!(lines(&flow), expected);
        // It is closed and was not added.
        rig.programs.change(|listing| listing.sessions.clear());
        assert_eq!(shown(&rig.flow(), 0), NONE);
    }

    #[test]
    fn an_added_application_stays_and_waits_only_for_its_strip() {
        let mut rig = Rig::new(&[]);
        rig.add("editor.exe", None, false);
        rig.add("game.exe", Some(6), false);
        rig.add("talk.exe", Some(1), true);
        rig.settings.applications.get_mut("talk.exe").unwrap().show_also(5, true);
        let flow = rig.flow();
        assert_eq!(shown(&flow, 0), ["editor | Not playing", "game | Not playing", "talk | Waiting"]);
        let expected = ["game → Virtual In 2", "talk → Hardware In 2 waiting", "talk → Virtual In 1"];
        assert_eq!(lines(&flow), expected);
        // They open a device; Windows decides where they play.
        rig.programs.open("editor.exe", "Strip(0)", true);
        rig.programs.open("talk.exe", "Strip(5)", true);
        let flow = rig.flow();
        assert_eq!(shown(&flow, 0), ["editor", "game | Not playing", "talk"]);
        assert_eq!(lines(&flow), ["editor → Hardware In 1", "game → Virtual In 2", "talk → Virtual In 1"]);
    }

    #[test]
    fn an_application_that_records_another_one_has_a_line_for_that_too() {
        let mut rig =
            Rig::new(&[("game.exe", "Strip(5)", true), ("talk.exe", "Strip(5)", true), ("talk.exe", "Strip(6)", true)]);
        rig.flow();
        let sound = |program: &str, device: &str| {
            (programs::Item::Program { program: program.into(), device: device.into() }, 0.1)
        };
        for _ in 0..20 {
            rig.sources.hear(&[sound("talk.exe", "Strip(6)")], rig.now);
        }
        for _ in 0..20 {
            rig.sources.hear(&[sound("game.exe", "Strip(5)"), sound("talk.exe", "Strip(5)")], rig.now);
        }
        assert_eq!(lines(&rig.flow()), ["game → Virtual In 1", "talk → Virtual In 1", "talk → Virtual In 2"]);
    }

    #[test]
    fn input_devices_are_those_in_use_and_the_added_ones() {
        let mut rig = Rig::new(&[("talk.exe", "Strip(5)", true)]);
        let (wdm, mme) = (device(Kind::Wdm, "Microphone (Example)"), device(Kind::Mme, "Microphone (Example)"));
        let own = device(Kind::Wdm, "Voicemeeter Out B1");
        let camera = device(Kind::Wdm, "Camera (Example)");
        rig.voicemeeter.state().inputs = vec![wdm.clone(), mme.clone(), own.clone(), camera.clone()];
        assert_eq!(shown(&rig.flow(), 0), ["talk"], "none is in use");
        rig.settings.inputs = vec![camera, wdm, device(Kind::Ks, "Unplugged (Example)")];
        rig.select("Strip[0]", "Microphone (Example)", Kind::Wdm);
        rig.select("Strip[3]", "Voicemeeter Out B1", Kind::Wdm);
        let flow = rig.flow();
        let mut expected = vec![
            "Microphone (Example)",
            "Voicemeeter Out B1",
            "Camera (Example)",
            "Unplugged (Example) | Unavailable",
            "talk",
        ];
        assert_eq!(shown(&flow, 0), expected);
        let both = ["Microphone (Example) → Hardware In 1", "Voicemeeter Out B1 → Hardware In 4"];
        assert_eq!(lines(&flow)[..2], both);
        // The same name under another kind is another device.
        rig.select("Strip[3]", "Microphone (Example)", Kind::Mme);
        let flow = rig.flow();
        expected.splice(..2, ["Microphone (Example) | WDM", "Microphone (Example) | MME"]);
        assert_eq!(shown(&flow, 0), expected);
        let from: Vec<_> = flow.routes[..2].iter().map(|route| route.from.clone()).collect();
        assert_eq!(from, [Kind::Wdm, Kind::Mme].map(|kind| Id::Input("Microphone (Example)".into(), kind)));
        // A strip stops using it, but it was added. The other one was not.
        rig.select("Strip[0]", "", Kind::Wdm);
        rig.select("Strip[3]", "", Kind::Mme);
        assert_eq!(lines(&rig.flow()), ["talk → Virtual In 1"]);
        let expected = ["Camera (Example)", "Microphone (Example)", "Unplugged (Example) | Unavailable", "talk"];
        assert_eq!(shown(&rig.flow(), 0), expected);
    }

    #[test]
    fn asio_inputs_are_heard_only_while_a1_uses_asio_and_the_strip_has_no_device() {
        let mut rig = Rig::new(&[("talk.exe", "Strip(5)", true)]);
        for (channel, input) in [(0, 2.0), (1, 2.0), (2, 1.0), (3, 10.0), (4, 3.0), (9, 1.0)] {
            rig.voicemeeter.put(&format!("patch.asio[{channel}]"), input);
        }
        rig.voicemeeter.state().inputs = vec![device(Kind::Wdm, "Microphone (Example)")];
        rig.voicemeeter.state().outputs = vec![device(Kind::Asio, "Interface"), device(Kind::Wdm, "Interface")];
        rig.select("Strip[2]", "Microphone (Example)", Kind::Wdm);
        rig.settings.inputs = vec![device(Kind::Asio, "4"), device(Kind::Asio, "2")];
        rig.select("Bus[0]", "Interface", Kind::Wdm);
        let flow = rig.flow();
        let unavailable = ["ASIO input 2 | Unavailable", "ASIO input 4 | Unavailable"];
        assert_eq!(shown(&flow, 0), [&["Microphone (Example)"], &unavailable[..], &["talk"]].concat());
        let others = ["Microphone (Example) → Hardware In 3", "talk → Virtual In 1", "A1 → Interface"];
        assert_eq!(lines(&flow), others);

        rig.select("Bus[0]", "Interface", Kind::Asio);
        let flow = rig.flow();
        let inputs = ["ASIO input 1", "ASIO input 2", "ASIO input 4", "ASIO input 10"];
        assert_eq!(shown(&flow, 0), [&["Microphone (Example)"], &inputs[..], &["talk"]].concat());
        let expected = [
            "ASIO input 2 → Hardware In 1",
            "ASIO input 1 → Hardware In 2",
            "ASIO input 10 → Hardware In 2",
            "Microphone (Example) → Hardware In 3",
            "ASIO input 1 → Hardware In 5",
            "talk → Virtual In 1",
            "A1 → Interface",
        ];
        assert_eq!(lines(&flow), expected);
    }

    #[test]
    fn output_devices_are_those_in_use_and_the_added_ones() {
        let mut rig = Rig::new(&[]);
        let (wdm, ks) = (device(Kind::Wdm, "Speakers (Example)"), device(Kind::Ks, "Speakers (Example)"));
        let headphones = device(Kind::Mme, "Headphones (Example)");
        rig.voicemeeter.state().outputs = vec![wdm.clone(), ks.clone(), headphones.clone()];
        assert_eq!(shown(&rig.flow(), 3), NONE);
        // Two buses on one device, and one on a device that was unplugged.
        rig.select("Bus[0]", "Speakers (Example)", Kind::Wdm);
        rig.select("Bus[1]", "Unplugged (Example)", Kind::Wdm);
        rig.select("Bus[4]", "Speakers (Example)", Kind::Wdm);
        rig.settings.outputs = vec![headphones, wdm, device(Kind::Asio, "Interface")];
        rig.settings.relocate(Line::Bus(1), 0);
        let flow = rig.flow();
        let rest = ["Headphones (Example)", "Interface | Unavailable"];
        let expected = [&["Unplugged (Example) | Unavailable", "Speakers (Example)"], &rest[..]].concat();
        assert_eq!(shown(&flow, 3), expected);
        let expected = ["A2 → Unplugged (Example)", "A1 → Speakers (Example)", "A5 → Speakers (Example)"];
        assert_eq!(lines(&flow), expected);
        // The same name under another kind is another device.
        rig.select("Bus[1]", "Speakers (Example)", Kind::Ks);
        let flow = rig.flow();
        let expected = [&["Speakers (Example) | KS", "Speakers (Example) | WDM"], &rest[..]].concat();
        assert_eq!(shown(&flow, 3), expected);
        assert_eq!(flow.routes[0].to, Id::Output("Speakers (Example)".into(), Kind::Ks));
    }

    #[test]
    fn only_what_feeds_an_item_and_what_it_feeds_stands_out() {
        let mut rig = Rig::new(&[("talk.exe", "Strip(0)", true), ("game.exe", "Strip(5)", true)]);
        for send in ["Strip[0].A1", "Strip[0].A2", "Strip[5].A1"] {
            rig.voicemeeter.put(send, 1.0);
        }
        rig.select("Strip[0]", "Microphone", Kind::Wdm);
        rig.select("Bus[0]", "Speakers", Kind::Wdm);
        rig.select("Bus[1]", "Headphones", Kind::Wdm);
        let flow = rig.flow();
        let path = |title: &str| {
            let items = || flow.sections.iter().flatten();
            let path = flow.path(&items().find(|item| item.title == title).unwrap().id);
            let titles: Vec<_> = items().filter(|item| path.contains(&item.id)).map(|item| &*item.title).collect();
            assert_eq!(titles.len(), path.len());
            titles.join(", ")
        };
        for (item, expected) in [
            ("talk", "talk, Hardware In 1, A1, A2, Speakers, Headphones"),
            ("Microphone", "Microphone, Hardware In 1, A1, A2, Speakers, Headphones"),
            ("Hardware In 1", "Microphone, talk, Hardware In 1, A1, A2, Speakers, Headphones"),
            ("Virtual In 1", "game, Virtual In 1, A1, Speakers"),
            ("A1", "Microphone, game, talk, Hardware In 1, Virtual In 1, A1, Speakers"),
            ("A2", "Microphone, talk, Hardware In 1, A2, Headphones"),
            ("Headphones", "Microphone, talk, Hardware In 1, A2, Headphones"),
            ("B1", "B1"),
        ] {
            assert_eq!(path(item), expected, "{item}");
        }
    }
}
