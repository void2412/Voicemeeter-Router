//! What Voicemeeter reports, and every rule for changing it. Knows neither windows nor DLLs.
//! Fields and limits: data-model.md.

use crate::fx::{self, Type, Values};
use crate::hotkeys::Target;
use crate::remote::{Code, ConnectError, Kind, Output, POTATO, Remote, Stage};
use crate::settings::Faders;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const STRIPS: [&str; 8] = [
    "Hardware In 1",
    "Hardware In 2",
    "Hardware In 3",
    "Hardware In 4",
    "Hardware In 5",
    "Virtual In 1",
    "Virtual In 2",
    "Virtual In 3",
];
pub const BUSES: [&str; 8] = ["A1", "A2", "A3", "A4", "A5", "B1", "B2", "B3"];
/// A1-A5 play on a device; B1-B3 do not.
pub const DEVICE_BUSES: usize = 5;

pub const MIN_LEVEL: f32 = -60.0;
pub const MAX_LEVEL: f32 = 12.0;
/// The most a per-bus level moves in one step: the whole range in 300 ms.
const MAX_STEP: f32 = 4.8;
const CONFIRM: Duration = Duration::from_millis(500);
/// Voicemeeter must open the device first.
const CONFIRM_DEVICE: Duration = Duration::from_secs(5);
/// Larger changes of a bus are faded by Voicemeeter.
const MAX_JUMP: f32 = 6.0;
/// The ASIO inputs the user can choose from.
// shortcut: Voicemeeter does not tell how many the device has; raise it for devices with more than two
pub const ASIO_INPUTS: usize = 2;
/// How far a meter falls in one step, 40 dB in a second.
pub const METER_FALL: f32 = 0.8;
const FADE: Duration = Duration::from_millis(300);

/// A strip or bus, counted from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Line {
    Strip(usize),
    Bus(usize),
}

impl Line {
    pub fn all() -> impl Iterator<Item = Self> {
        (0..8).map(Self::Strip).chain((0..8).map(Self::Bus))
    }

    pub fn index(self) -> usize {
        match self {
            Self::Strip(i) => i,
            Self::Bus(i) => 8 + i,
        }
    }

    /// The virtual device of Voicemeeter that belongs to it. A strip and a bus share one.
    pub fn vaio(self) -> usize {
        let (Self::Strip(i) | Self::Bus(i)) = self;
        i
    }

    pub fn position(self) -> &'static str {
        match self {
            Self::Strip(i) => STRIPS[i],
            Self::Bus(i) => BUSES[i],
        }
    }

    /// Voicemeeter's name for it, such as `Strip[0]`.
    pub fn parameter(self) -> String {
        match self {
            Self::Strip(i) => format!("Strip[{i}]"),
            Self::Bus(i) => format!("Bus[{i}]"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    NotInstalled,
    CannotConnect(Code),
    Disconnected,
    Unsupported(i32),
    Connected,
}

/// Voicemeeter only knows on and off. "Muted" is an off cell that the user wants to keep in view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Off,
    On,
    Muted,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Strip {
    pub name: String,
    pub mute: bool,
    pub sends: [bool; 8],
    /// The strip's own fader.
    pub level: f32,
    /// The faders of its cells. Voicemeeter has the sum of both.
    pub levels: [f32; 8],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bus {
    pub name: String,
    pub mute: bool,
    pub level: f32,
    /// Empty if none is chosen, and always for B1-B3.
    pub device: String,
}

pub struct Mixer {
    remote: Option<Arc<dyn Remote>>,
    connection: Connection,
    /// The last reported values, by Voicemeeter's own parameter names.
    numbers: HashMap<String, f32>,
    texts: HashMap<String, String>,
    outputs: Vec<Output>,
    inputs: Vec<Output>,
    /// What the user asked for and Voicemeeter has not confirmed yet, by parameter name.
    pending: BTreeMap<String, Change>,
    /// How often a change was asked for, by parameter name, also of what was wanted already.
    asked: HashMap<String, u64>,
    /// New names Voicemeeter has not reported yet, by parameter name.
    names: BTreeMap<String, NewName>,
    /// Newly chosen devices Voicemeeter has not reported yet.
    devices: BTreeMap<Line, NewDevice>,
    /// The effects to read, with the names of their parameters.
    watched: BTreeMap<(Line, Type), Vec<String>>,
    /// Effects that are on their way to other values.
    effects: BTreeMap<(Line, Type), EffectChange>,
    /// Effects that Voicemeeter has confirmed to be off since the last call of `take_released`.
    released: Vec<(Line, Type)>,
    /// Voicemeeter ignored a change, so it may ignore all of them until the next login.
    reconnect: bool,
    /// Something else works with Voicemeeter, see `pause`.
    paused: bool,
    errors: Vec<String>,
    /// Off cells shown as muted, as (strip, bus).
    // shortcut: forgotten when the application closes, store them in the settings if that annoys users
    muted: HashSet<(usize, usize)>,
    /// What Voicemeeter has for a strip in a bus is the sum of the strip's and the cell's fader.
    faders: Faders,
    /// The user moved one of `faders` since the last step.
    moved: bool,
    save_at: Option<Instant>,
    /// VAIO extensions that were off and have been switched on since. Voicemeeter may refuse, so once is enough.
    switched_on: HashSet<String>,
    /// How loud each strip is before its fader, and each bus, by `Line::index`, in dB.
    heard: [f32; 16],
    /// The same without the slow fall.
    loud: [f32; 16],
}

struct Change {
    target: f32,
    written: Option<Written>,
    /// Written once more after a new login; the next time it is an error.
    repeated: bool,
    /// Something was written for it already, which Voicemeeter may still have to carry out.
    sent: bool,
    /// Silences, and something was sent before. A report of silence may be from before that, so it does not count at once.
    overtakes: bool,
}

/// See "Change of an effect" in data-model.md of spec 003.
struct EffectChange {
    target: Values,
    /// What it is for, in messages.
    title: String,
    /// Back to the values from before the effect.
    off: bool,
    stage: Option<EffectStage>,
    /// Written, but not confirmed yet.
    sent: Values,
    /// How many stages there were.
    stages: u32,
    repeated: bool,
}

struct EffectStage {
    from: Values,
    to: Values,
    step: u32,
    steps: u32,
    written: Instant,
}

/// Stages an effect may need. More would mean that something else changes it all the time.
const MAX_STAGES: u32 = 20;

struct NewDevice {
    /// `None` for no device.
    target: Option<Output>,
    written: Option<Instant>,
    repeated: bool,
}

struct NewName {
    target: String,
    old: String,
    written: Option<Instant>,
    repeated: bool,
}

#[derive(Clone, Copy)]
struct Written {
    value: f32,
    /// When Voicemeeter should have it: now, or at the end of a fade.
    due: Instant,
}

/// "A, B and C"; `None` for nothing.
pub fn enumerate(mut names: Vec<String>) -> Option<String> {
    let last = names.pop()?;
    Some(if names.is_empty() { last } else { format!("{} and {last}", names.join(", ")) })
}

/// Voicemeeter may shorten a name.
pub fn is_name_accepted(asked: &str, reported: &str) -> bool {
    asked == reported || (!reported.is_empty() && asked.starts_with(reported))
}

/// Every level passes through here before it is written.
fn clamp(level: f32) -> f32 {
    level.clamp(MIN_LEVEL, MAX_LEVEL)
}

fn is_level(parameter: &str) -> bool {
    parameter.contains("Gain")
}

/// Whether nothing is heard after this change of a mute or a send.
fn silences(parameter: &str, value: f32) -> bool {
    if parameter.ends_with(".Mute") { value != 0.0 } else { value == 0.0 && !is_level(parameter) }
}

/// The parameter that mutes something, and whether it is on while that is muted.
fn mute_of(target: Target) -> (String, bool) {
    match target {
        Target::Line(line) => (format!("{}.Mute", line.parameter()), true),
        Target::Cell(strip, bus) => (format!("Strip[{strip}].{}", BUSES[bus]), false),
    }
}

fn vaio_extensions() -> impl Iterator<Item = String> {
    Line::all().filter(|line| line.index() % 8 < DEVICE_BUSES).map(|line| format!("{}.VAIO", line.parameter()))
}

/// The channels of a strip or bus in Voicemeeter Potato, as listed in VoicemeeterRemote.h.
fn channels(line: Line) -> (Stage, std::ops::Range<usize>) {
    match line {
        Line::Strip(i @ 0..5) => (Stage::Input, i * 2..i * 2 + 2),
        Line::Strip(i) => (Stage::Input, i * 8 - 30..i * 8 - 22),
        Line::Bus(i) => (Stage::Output, i * 8..i * 8 + 8),
    }
}

/// The level a strip gets in a bus. Either fader at its lowest end silences it.
fn sum(strip: f32, cell: f32) -> f32 {
    if strip <= MIN_LEVEL || cell <= MIN_LEVEL { MIN_LEVEL } else { clamp(strip + cell) }
}

/// The next value on the way to `target`, and whether Voicemeeter must fade to it.
fn next(parameter: &str, from: f32, target: f32, fading: bool) -> (f32, bool) {
    if parameter.ends_with(".Gain") {
        return (clamp(target), fading || (target - from).abs() > MAX_JUMP);
    }
    // The last step lands on the target itself, not on a rounded sum.
    if !is_level(parameter) || (target - from).abs() <= MAX_STEP + 0.001 {
        return (target, false);
    }
    (clamp(from + MAX_STEP.copysign(target - from)), false)
}

impl Mixer {
    pub fn new(remote: Result<Arc<dyn Remote>, ConnectError>) -> Self {
        let (remote, connection) = match remote {
            Ok(remote) => (Some(remote), Connection::Disconnected),
            Err(ConnectError::NotInstalled) => (None, Connection::NotInstalled),
            Err(ConnectError::Refused(code)) => (None, Connection::CannotConnect(code)),
        };
        Self {
            remote,
            connection,
            numbers: HashMap::new(),
            texts: HashMap::new(),
            outputs: Vec::new(),
            inputs: Vec::new(),
            pending: BTreeMap::new(),
            asked: HashMap::new(),
            names: BTreeMap::new(),
            devices: BTreeMap::new(),
            watched: BTreeMap::new(),
            effects: BTreeMap::new(),
            released: Vec::new(),
            reconnect: false,
            paused: false,
            errors: Vec::new(),
            muted: HashSet::new(),
            faders: Faders::default(),
            moved: false,
            save_at: None,
            switched_on: HashSet::new(),
            heard: [MIN_LEVEL; 16],
            loud: [MIN_LEVEL; 16],
        }
    }

    /// Call every 20 ms. Returns whether there is something new to show.
    pub fn step(&mut self, now: Instant) -> bool {
        let Some(remote) = self.remote.clone() else { return false };
        if self.paused {
            return false;
        }
        let before = self.connection;
        if self.reconnect {
            if let Err(code) = remote.reconnect() {
                // Tried again in the next step.
                if before != Connection::Disconnected {
                    log::error!("the new login to Voicemeeter failed ({code})");
                }
                self.connection = Connection::Disconnected;
                self.forget();
                return self.connection != before;
            }
            self.reconnect = false;
            self.repeat_all();
        }
        let mut read = true;
        self.connection = match remote.dirty() {
            Ok(false) if before != Connection::Disconnected && self.names.is_empty() && self.devices.is_empty() => {
                read = false;
                before
            }
            Ok(_) => self.read(&*remote).unwrap_or(Connection::Disconnected),
            Err(_) => Connection::Disconnected,
        };
        if read && self.connection == Connection::Connected {
            self.keep_vaio_on();
        }
        let finished = self.connection == Connection::Connected
            // Devices first: a strip hears an ASIO input only without a device of its own.
            && (self.work_on_devices(&*remote, now)
                | self.work_on_pending(&*remote, now)
                | self.work_on_effects(&*remote, now)
                | self.work_on_names(&*remote, now));
        if self.connection != Connection::Connected {
            self.forget();
        } else {
            if read || finished {
                (0..8).for_each(|strip| self.follow(strip));
            }
            let mut muted = std::mem::take(&mut self.muted);
            muted.retain(|(strip, bus)| !self.strip(*strip).sends[*bus]);
            self.muted = muted;
        }
        self.connection != before || finished || (read && self.connection == Connection::Connected)
    }

    /// Reads and writes nothing until `resume`, as if Voicemeeter were not running. For its restart: until its settings
    /// are back, the page must not show other ones or change them. `None` if there is no connection.
    pub fn pause(&mut self) -> Option<Arc<dyn Remote>> {
        if self.connection != Connection::Connected {
            return None;
        }
        self.paused = true;
        self.connection = Connection::Disconnected;
        self.forget();
        self.remote.clone()
    }

    pub fn resume(&mut self) {
        self.paused = false;
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Without a connection there is nothing to wait for.
    fn forget(&mut self) {
        self.pending.clear();
        self.names.clear();
        self.devices.clear();
        self.effects.clear();
        self.switched_on.clear();
        self.heard = [MIN_LEVEL; 16];
        self.loud = [MIN_LEVEL; 16];
    }

    /// Whatever is not confirmed yet may have been ignored too.
    fn repeat_all(&mut self) {
        for change in self.pending.values_mut() {
            // A target that was not written yet has both tries left.
            change.repeated |= change.written.is_some_and(|written| written.value == change.target);
            change.written = None;
        }
        self.names.values_mut().for_each(|name| (name.written, name.repeated) = (None, true));
        self.devices.values_mut().for_each(|device| (device.written, device.repeated) = (None, true));
        for change in self.effects.values_mut() {
            (change.stage, change.repeated) = (None, true);
            change.sent.clear();
        }
    }

    /// Whether a change that was not confirmed in time gets a second chance.
    fn repeat(&mut self, parameter: &str, repeated: bool) -> bool {
        if !repeated {
            log::warn!("Voicemeeter ignored the change of {parameter}; logging in again to repeat it");
            self.reconnect = true;
        }
        !repeated
    }

    /// Without its VAIO extension, a hardware strip or bus has no working device in Windows.
    fn keep_vaio_on(&mut self) {
        for parameter in vaio_extensions() {
            if self.numbers[&parameter] != 0.0 {
                self.switched_on.remove(&parameter);
            } else if self.switched_on.insert(parameter.clone()) {
                self.ask(parameter, 1.0);
            }
        }
    }

    /// Writes what is due and removes what is confirmed or has failed. Returns whether it removed any.
    fn work_on_pending(&mut self, remote: &dyn Remote, now: Instant) -> bool {
        let count = self.pending.len();
        let mut failed = Vec::new();
        for (parameter, mut change) in std::mem::take(&mut self.pending) {
            let reported = self.numbers[&parameter];
            if let Some(Written { value, due }) = change.written
                && value == change.target
            {
                let tolerance = if is_level(&parameter) { 0.1 } else { 0.0 };
                let (is_there, late) = ((reported - value).abs() <= tolerance, now > due + CONFIRM);
                if now >= due && is_there && (late || !change.overtakes) {
                    continue;
                }
                if late && !self.repeat(&parameter, change.repeated) {
                    failed.push(format!("Voicemeeter did not confirm the change of {parameter}."));
                    continue;
                }
            } else {
                let from = change.written.map_or(reported, |written| written.value);
                let fading = change.written.is_some_and(|written| now < written.due);
                let (value, fade) = next(&parameter, from, change.target, fading);
                change.overtakes = change.sent && silences(&parameter, value);
                change.sent = true;
                match write(remote, &parameter, from, value, fade) {
                    Ok(()) => change.written = Some(Written { value, due: if fade { now + FADE } else { now } }),
                    Err(-2) => {
                        self.connection = Connection::Disconnected;
                        return true;
                    }
                    Err(code) => {
                        failed.push(format!("Voicemeeter refused the change of {parameter} ({code})."));
                        continue;
                    }
                }
            }
            self.pending.insert(parameter, change);
        }
        self.report(failed, remote);
        self.pending.len() != count
    }

    /// Carries out the changes of effects, one stage after the other. Returns whether one has ended.
    fn work_on_effects(&mut self, remote: &dyn Remote, now: Instant) -> bool {
        let (count, mut failed) = (self.effects.len(), Vec::new());
        for (line, kind) in self.effects.keys().copied().collect::<Vec<_>>() {
            let mut change = self.effects.remove(&(line, kind)).unwrap();
            match self.work_on_effect(remote, line, kind, &mut change, now) {
                Ok(true) if change.off => self.released.push((line, kind)),
                Ok(true) => (),
                Ok(false) => _ = self.effects.insert((line, kind), change),
                Err(-2) => {
                    self.connection = Connection::Disconnected;
                    return true;
                }
                Err(0) => failed.push(format!("Voicemeeter did not confirm the change of {}.", change.title)),
                Err(code) => failed.push(format!("Voicemeeter refused the change of {} ({code}).", change.title)),
            }
        }
        self.report(failed, remote);
        self.effects.len() != count
    }

    /// Returns whether it is finished, and the code 0 if Voicemeeter does not confirm it.
    fn work_on_effect(
        &mut self,
        remote: &dyn Remote,
        line: Line,
        kind: Type,
        change: &mut EffectChange,
        now: Instant,
    ) -> Result<bool, Code> {
        let reported = self.effect(line, kind).ok_or(0)?;
        if let Some(stage) = change.stage.take_if(|stage| stage.step == stage.steps) {
            if fx::matches(&reported, &stage.to) {
                change.sent.clear();
                change.repeated = false;
            } else if now <= stage.written + CONFIRM {
                change.stage = Some(stage);
                return Ok(false);
            } else {
                change.sent.clear();
                return if self.repeat(&change.title, change.repeated) { Ok(false) } else { Err(0) };
            }
        }
        if change.stage.is_none() {
            let mut from = reported.clone();
            from.extend(change.sent.clone());
            if kind == Type::NoiseRemover {
                // It switches the voice changer off, so that must be switched on again right after it.
                let coming = self.effects.get(&(line, Type::VoiceChanger)).map(|voice| voice.target[fx::PITCH_ON]);
                let pitch = coming.unwrap_or(from[fx::PITCH_ON]);
                if pitch != 0.0 {
                    change.target.insert(fx::PITCH_ON.into(), pitch);
                } else {
                    change.target.remove(fx::PITCH_ON);
                }
            }
            let next = fx::next_stage(kind, &from, &change.target);
            if next.is_none() && change.sent.is_empty() {
                return Ok(true);
            }
            // Everything is written, but not confirmed.
            let step = if next.is_none() { 1 } else { 0 };
            let next = next.unwrap_or(fx::Stage { values: change.target.clone(), gradual: false });
            let gradual = next.gradual && next.values.iter().any(|(name, to)| fx::is_gradual(name, from[name], *to));
            let steps = if gradual { fx::STEPS } else { 1 };
            change.stages += 1;
            if change.stages > MAX_STAGES {
                return Err(0);
            }
            change.stage = Some(EffectStage { from, to: next.values, step, steps, written: now });
        }
        let stage = change.stage.as_mut().unwrap();
        if stage.step == stage.steps {
            return Ok(false);
        }
        stage.step += 1;
        stage.written = now;
        for (name, to) in &stage.to {
            let from = stage.from[name];
            let gradual = stage.steps > 1 && stage.step < stage.steps && fx::is_gradual(name, from, *to);
            let part = stage.step as f32 / stage.steps as f32;
            let value = if gradual { from + (to - from) * part } else { *to };
            let old = change.sent.get(name).or(reported.get(name)).copied().unwrap_or_default();
            // The noise remover has just switched the voice changer off, even if that is not reported yet.
            if old != value || (kind == Type::NoiseRemover && name == fx::PITCH_ON) {
                write(remote, &fx::parameter(line, name), old, value, false)?;
                change.sent.insert(name.clone(), value);
            }
        }
        Ok(false)
    }

    /// Reads these effects from now on, whenever Voicemeeter reports a change.
    pub fn watch(&mut self, places: BTreeSet<(Line, Type)>) {
        if self.watched.keys().eq(&places) {
            return;
        }
        for (line, kind) in &places {
            if !self.watched.contains_key(&(*line, *kind)) {
                self.read_effect(*line, *kind);
            }
        }
        // A change that is still going on needs its values.
        self.watched.retain(|place, _| places.contains(place) || self.effects.contains_key(place));
    }

    /// What Voicemeeter has right now for a type of effect. It is read again from now on.
    pub fn read_effect(&mut self, line: Line, kind: Type) -> Option<Values> {
        let mut names = kind.parameters(line);
        if kind == Type::NoiseRemover {
            names.push(fx::PITCH_ON.into());
        }
        let names = names.iter().map(|name| fx::parameter(line, name)).collect();
        self.watched.insert((line, kind), names);
        if let Some(remote) = self.remote.clone().filter(|_| self.connection == Connection::Connected) {
            self.read_watched(&*remote, (line, kind));
        }
        let mut values = self.effect(line, kind)?;
        if kind == Type::NoiseRemover {
            values.remove(fx::PITCH_ON);
        }
        Some(values)
    }

    fn read_watched(&mut self, remote: &dyn Remote, place: (Line, Type)) {
        for name in &self.watched[&place] {
            // One that cannot be read is not a lost connection: an older Voicemeeter may not have it.
            match remote.get(name) {
                Ok(value) => _ = self.numbers.insert(name.clone(), value),
                Err(_) => _ = self.numbers.remove(name),
            }
        }
    }

    /// What Voicemeeter has last reported. `None` without a connection.
    pub fn effect(&self, line: Line, kind: Type) -> Option<Values> {
        if self.connection != Connection::Connected {
            return None;
        }
        let prefix = format!("{}.", line.parameter());
        let value =
            |name: &String| Some((name.strip_prefix(&prefix).unwrap_or(name).to_owned(), *self.numbers.get(name)?));
        self.watched.get(&(line, kind))?.iter().map(value).collect()
    }

    /// Gives an effect other values, without a jump in loudness. A newer change goes on from where the last one is.
    pub fn change_effect(&mut self, line: Line, kind: Type, mut target: Values, title: String, off: bool) {
        if self.connection != Connection::Connected || self.effect(line, kind).is_none() {
            return;
        }
        // Every value passes through here before it is written; what is in between lies within the range too.
        target.iter_mut().for_each(|(name, value)| *value = fx::limit(line, name, *value));
        let before = self.effects.remove(&(line, kind));
        let sent = before.map(|change| change.sent).unwrap_or_default();
        let change = EffectChange { target, title, off, stage: None, sent, stages: 0, repeated: false };
        self.effects.insert((line, kind), change);
    }

    pub fn is_changing(&self, line: Line, kind: Type) -> bool {
        self.effects.contains_key(&(line, kind))
    }

    pub fn is_changing_effects(&self) -> bool {
        !self.effects.is_empty()
    }

    pub fn is_switching_off(&self, line: Line, kind: Type) -> bool {
        self.effects.get(&(line, kind)).is_some_and(|change| change.off)
    }

    pub fn take_released(&mut self) -> Vec<(Line, Type)> {
        std::mem::take(&mut self.released)
    }

    /// How much of the shared reverb or delay a bus plays, or is about to.
    pub fn returns(&self, kind: Type, bus: usize) -> f32 {
        let line = Line::Bus(bus);
        let values = self.effects.get(&(line, kind)).map(|change| change.target.clone());
        let value = values.or_else(|| self.effect(line, kind)).and_then(|values| values.into_values().next());
        value.unwrap_or_default()
    }

    /// From 0, which is off, to 10.
    pub fn set_returns(&mut self, kind: Type, bus: usize, amount: f32) {
        let line = Line::Bus(bus);
        let target = kind.parameters(line).into_iter().map(|name| (name, amount)).collect();
        let title = format!("{} on {}", kind.title(), line.position());
        self.change_effect(line, kind, target, title, false);
    }

    fn report(&mut self, mut failed: Vec<String>, remote: &dyn Remote) {
        if !failed.is_empty() {
            // Show what Voicemeeter really has, not what was read before the failure.
            self.connection = self.read(remote).unwrap_or(Connection::Disconnected);
            failed.iter().for_each(|error| log::error!("{error}"));
            self.errors.append(&mut failed);
        }
    }

    /// The same for names, which are read again in every step while one is pending.
    fn work_on_names(&mut self, remote: &dyn Remote, now: Instant) -> bool {
        let count = self.names.len();
        let mut failed = Vec::new();
        for (parameter, mut name) in std::mem::take(&mut self.names) {
            if let Some(at) = name.written {
                let reported = &self.texts[&parameter];
                let late = now > at + CONFIRM;
                // The old name may be the beginning of the new one, or just not replaced yet.
                if is_name_accepted(&name.target, reported) && (*reported != name.old || late) {
                    continue;
                }
                if late && !self.repeat(&parameter, name.repeated) {
                    failed.push(format!("Voicemeeter did not confirm the change of {parameter}."));
                    continue;
                }
            } else {
                match remote.set_text(&parameter, &name.target) {
                    Ok(()) => {
                        log::info!("{parameter}: {:?} → {:?}", name.old, name.target);
                        name.written = Some(now);
                    }
                    Err(-2) => {
                        self.connection = Connection::Disconnected;
                        return true;
                    }
                    Err(code) => {
                        failed.push(format!("Voicemeeter refused the change of {parameter} ({code})."));
                        continue;
                    }
                }
            }
            self.names.insert(parameter, name);
        }
        self.report(failed, remote);
        self.names.len() != count
    }

    /// The same for devices.
    fn work_on_devices(&mut self, remote: &dyn Remote, now: Instant) -> bool {
        let count = self.devices.len();
        let mut failed = Vec::new();
        for (line, mut new) in std::mem::take(&mut self.devices) {
            let (name, kind) = new.target.as_ref().map_or(("", Kind::Wdm), |device| (&device.name, device.kind));
            let device = format!("{}.device", line.parameter());
            if let Some(at) = new.written {
                if self.reports_device(line, new.target.as_ref()) {
                    continue;
                }
                if now > at + CONFIRM_DEVICE && !self.repeat(&device, new.repeated) {
                    let name = if name.is_empty() { "None" } else { name };
                    failed.push(format!("Voicemeeter did not switch {} to \"{name}\".", line.position()));
                    continue;
                }
            } else {
                let parameter = format!("{device}.{}", kind.parameter());
                match remote.set_text(&parameter, name) {
                    Ok(()) => {
                        log::info!("{parameter}: {:?} → {name:?}", self.texts[&format!("{device}.name")]);
                        new.written = Some(now);
                    }
                    Err(-2) => {
                        self.connection = Connection::Disconnected;
                        return true;
                    }
                    Err(code) => {
                        failed.push(format!("Voicemeeter refused the change of {parameter} ({code})."));
                        continue;
                    }
                }
            }
            self.devices.insert(line, new);
        }
        self.report(failed, remote);
        self.devices.len() != count
    }

    fn reports_device(&self, line: Line, device: Option<&Output>) -> bool {
        let parameter = line.parameter();
        let name = &self.texts[&format!("{parameter}.device.name")];
        let Some(device) = device else { return name.is_empty() };
        // 0 if Voicemeeter does not tell the kind.
        let kind = self.numbers[&format!("{parameter}.device.type")];
        *name == device.name && (kind == 0.0 || kind == device.kind as u8 as f32)
    }

    /// Only A1 can use ASIO. Hardware In 1-5 get its inputs by the patch.
    pub fn allows(line: Line, kind: Kind) -> bool {
        line == Line::Bus(0) || (line.vaio() < DEVICE_BUSES && kind != Kind::Asio)
    }

    /// The devices a strip or bus can have, of every kind.
    fn listed(&self, line: Line) -> &[Output] {
        if matches!(line, Line::Strip(_)) { &self.inputs } else { &self.outputs }
    }

    /// The devices of one kind. Voicemeeter's own ASIO devices would feed it into itself.
    pub fn choices(&self, line: Line, kind: Kind) -> Vec<Output> {
        let own = |device: &Output| kind == Kind::Asio && device.name.starts_with("Voicemeeter");
        self.listed(line).iter().filter(|device| device.kind == kind && !own(device)).cloned().collect()
    }

    /// Whether a strip or bus uses this device, or is about to.
    pub fn is_selected(&self, line: Line, device: Option<&Output>) -> bool {
        match self.devices.get(&line) {
            Some(new) => new.target.as_ref() == device,
            None => self.connection == Connection::Connected && self.reports_device(line, device),
        }
    }

    /// `None` selects no device.
    pub fn set_device(&mut self, line: Line, device: Option<Output>) {
        let offered =
            device.as_ref().is_none_or(|d| Self::allows(line, d.kind) && self.choices(line, d.kind).contains(d));
        let possible = self.connection == Connection::Connected && line.vaio() < DEVICE_BUSES && offered;
        if possible && !self.is_selected(line, device.as_ref()) {
            self.devices.insert(line, NewDevice { target: device, written: None, repeated: false });
        }
    }

    /// The name of the device a strip or bus uses. Empty if none is chosen, and always for Virtual In 1-3 and B1-B3.
    pub fn device(&self, line: Line) -> String {
        match self.devices.get(&line) {
            Some(new) => new.target.as_ref().map(|device| device.name.clone()).unwrap_or_default(),
            None => self.text(&format!("{}.device.name", line.parameter())),
        }
    }

    /// The same device with its kind.
    pub fn device_with_kind(&self, line: Line) -> Option<Output> {
        if let Some(new) = self.devices.get(&line) {
            return new.target.clone();
        }
        let name = Some(self.device(line)).filter(|name| !name.is_empty())?;
        let reported = self.number(&format!("{}.device.type", line.parameter()));
        let kinds = [Kind::Mme, Kind::Wdm, Kind::Ks, Kind::Asio];
        let kind = kinds.into_iter().find(|kind| *kind as u8 as f32 == reported);
        // Voicemeeter does not always tell the kind.
        let listed = || self.listed(line).iter().find(|device| device.name == name).map(|device| device.kind);
        let kind = kind.or_else(listed).unwrap_or(Kind::Wdm);
        Some(Output { name, kind })
    }

    /// Whether A1 plays on an ASIO device, whose inputs the strips can hear.
    pub fn uses_asio(&self) -> bool {
        match self.devices.get(&Line::Bus(0)) {
            Some(new) => new.target.as_ref().is_some_and(|device| device.kind == Kind::Asio),
            None => self.number("Bus[0].device.type") == Kind::Asio as u8 as f32,
        }
    }

    /// The ASIO input, counted from 1, that a channel of Hardware In 1-5 hears; 0 for none.
    /// Channels 0 and 1 are left and right of the first strip, and so on.
    pub fn patch(&self, channel: usize) -> usize {
        self.number(&format!("patch.asio[{channel}]")) as usize
    }

    /// The ASIO inputs a strip hears. None while it has a device of its own.
    pub fn asio_inputs(&self, strip: usize) -> BTreeSet<usize> {
        let line = Line::Strip(strip);
        if !Self::allows(line, Kind::Wdm) || !self.uses_asio() || !self.device(line).is_empty() {
            return BTreeSet::new();
        }
        [2 * strip, 2 * strip + 1].map(|channel| self.patch(channel)).into_iter().filter(|input| *input != 0).collect()
    }

    /// The names of the strips that hear ASIO inputs. They lose them when A1 leaves its ASIO device.
    pub fn asio_strips(&self) -> Option<String> {
        let strips = (0..DEVICE_BUSES).filter(|strip| !self.asio_inputs(*strip).is_empty());
        enumerate(strips.map(|strip| self.title(Line::Strip(strip))).collect())
    }

    /// Lets both sides of a strip hear an ASIO input instead of its device.
    pub fn set_asio_input(&mut self, strip: usize, input: usize) {
        self.set_device(Line::Strip(strip), None);
        for channel in [2 * strip, 2 * strip + 1] {
            self.ask(format!("patch.asio[{channel}]"), input as f32);
        }
    }

    /// Silences the sides of a strip that hear an ASIO input.
    pub fn clear_asio_input(&mut self, strip: usize, input: usize) {
        for channel in [2 * strip, 2 * strip + 1] {
            if self.patch(channel) == input {
                self.ask(format!("patch.asio[{channel}]"), 0.);
            }
        }
    }

    /// Goes to the next input, and after the last one to none, like a click in Voicemeeter.
    pub fn next_patch(&mut self, channel: usize) {
        let input = self.patch(channel) + 1;
        let input = if input > ASIO_INPUTS { 0 } else { input };
        self.ask(format!("patch.asio[{channel}]"), input as f32);
    }

    /// The name set in Voicemeeter; empty if there is none.
    pub fn name(&self, line: Line) -> String {
        self.text(&format!("{}.Label", line.parameter()))
    }

    /// The name to show: the position if there is none.
    pub fn title(&self, line: Line) -> String {
        Some(self.name(line)).filter(|name| !name.is_empty()).unwrap_or_else(|| line.position().into())
    }

    /// The other strips and buses with this name, also if only the case of letters differs.
    pub fn others_named(&self, line: Line, name: &str) -> Vec<Line> {
        let name = name.trim().to_lowercase();
        let same = |other: &Line| *other != line && self.name(*other).trim().to_lowercase() == name;
        if name.is_empty() { Vec::new() } else { Line::all().filter(same).collect() }
    }

    pub fn set_name(&mut self, line: Line, name: &str) {
        let parameter = format!("{}.Label", line.parameter());
        if self.connection == Connection::Connected && self.text(&parameter) != name {
            let old = self.texts[&parameter].clone();
            self.names.insert(parameter, NewName { target: name.into(), old, written: None, repeated: false });
        }
    }

    pub fn is_name_pending(&self, line: Line) -> bool {
        self.names.contains_key(&format!("{}.Label", line.parameter()))
    }

    pub fn cell(&self, strip: usize, bus: usize) -> Cell {
        if self.strip(strip).sends[bus] {
            Cell::On
        } else if self.muted.contains(&(strip, bus)) {
            Cell::Muted
        } else {
            Cell::Off
        }
    }

    pub fn set_cell(&mut self, strip: usize, bus: usize, cell: Cell) {
        if self.connection != Connection::Connected {
            return;
        }
        if cell == Cell::Muted {
            self.muted.insert((strip, bus));
        } else {
            self.muted.remove(&(strip, bus));
        }
        self.set_send(strip, bus, cell == Cell::On);
    }

    fn set_send(&mut self, strip: usize, bus: usize, on: bool) {
        self.ask(format!("Strip[{strip}].{}", BUSES[bus]), on as u8 as f32);
    }

    /// Sets a strip's level in one bus.
    pub fn set_level(&mut self, strip: usize, bus: usize, level: f32) {
        if self.connection == Connection::Connected && !level.is_nan() {
            self.faders.cells[strip][bus] = clamp(level);
            self.moved = true;
            self.ask_sum(strip, bus);
        }
    }

    /// How loud a strip, a bus or a strip in a bus is right now, in dB. Silent if muted or not sent.
    pub fn strip_meter(&self, strip: usize) -> f32 {
        let muted = self.strip(strip).mute;
        if muted { MIN_LEVEL } else { sum(self.faders.strips[strip], self.heard[strip]) }
    }

    pub fn bus_meter(&self, bus: usize) -> f32 {
        if self.bus(bus).mute { MIN_LEVEL } else { self.heard[Line::Bus(bus).index()] }
    }

    /// Voicemeeter does not measure this, but it is what the strip has plus the level it gets there.
    pub fn cell_meter(&self, strip: usize, bus: usize) -> f32 {
        self.in_bus(strip, bus, self.heard[strip])
    }

    /// What arrives in a bus if a strip is this loud.
    fn in_bus(&self, strip: usize, bus: usize, level: f32) -> f32 {
        let is_on = |name: &str| self.number(&format!("Strip[{strip}].{name}")) != 0.0;
        if is_on("Mute") || !is_on(BUSES[bus]) {
            return MIN_LEVEL;
        }
        sum(self.number(&format!("Strip[{strip}].GainLayer[{bus}]")), level)
    }

    /// Whether a strip hears something now, before its fader and mute.
    pub fn hears(&self, strip: usize) -> bool {
        self.loud[strip] > MIN_LEVEL
    }

    /// Whether a bus gets sound from a strip now.
    pub fn feeds(&self, strip: usize, bus: usize) -> bool {
        self.in_bus(strip, bus, self.loud[strip]) > MIN_LEVEL
    }

    /// Whether a bus plays something now.
    pub fn plays(&self, bus: usize) -> bool {
        !self.bus(bus).mute && self.loud[Line::Bus(bus).index()] > MIN_LEVEL
    }

    /// Call every 20 ms while the meters can be seen. Returns whether one of them moved.
    /// They rise at once and fall slowly, or they would only flicker.
    pub fn listen(&mut self) -> bool {
        let Some(remote) = self.remote.clone() else { return false };
        if self.connection != Connection::Connected {
            return false;
        }
        let before = self.heard;
        for line in Line::all() {
            let (stage, channels) = channels(line);
            let loudest = channels.filter_map(|channel| remote.level(stage, channel).ok()).fold(0.0, f32::max);
            let (loud, heard) = (&mut self.loud[line.index()], &mut self.heard[line.index()]);
            *loud = clamp(20.0 * loudest.log10());
            // Not a number: silence.
            *heard = loud.max(clamp(*heard - METER_FALL));
        }
        self.heard != before
    }

    /// Moves the strip's own fader. The faders of its cells stay where they are.
    pub fn set_strip_level(&mut self, strip: usize, level: f32) {
        if self.connection == Connection::Connected && !level.is_nan() {
            self.faders.strips[strip] = clamp(level);
            self.moved = true;
            (0..8).for_each(|bus| self.ask_sum(strip, bus));
        }
    }

    fn ask_sum(&mut self, strip: usize, bus: usize) {
        let level = sum(self.faders.strips[strip], self.faders.cells[strip][bus]);
        self.ask(format!("Strip[{strip}].GainLayer[{bus}]"), level);
    }

    /// Voicemeeter decides: if it reports a level the faders do not add up to, the cell's fader moves.
    /// The strip's moves only if the cells could not reach the level otherwise.
    fn follow(&mut self, strip: usize) {
        let parameters: [String; 8] = std::array::from_fn(|bus| format!("Strip[{strip}].GainLayer[{bus}]"));
        if parameters.iter().any(|parameter| self.pending.contains_key(parameter)) {
            return;
        }
        let levels = parameters.map(|parameter| clamp(self.number(&parameter)));
        let differs = |fader: f32, cell: f32, level: f32| (sum(fader, cell) - level).abs() > 0.1;
        let fader = &mut self.faders.strips[strip];
        let cells = &mut self.faders.cells[strip];
        if !cells.iter().zip(levels).any(|(cell, level)| differs(*fader, *cell, level)) {
            return;
        }
        let audible = levels.into_iter().filter(|level| *level > MIN_LEVEL);
        let (lowest, highest) = audible.fold((MAX_LEVEL, MIN_LEVEL), |(l, h), level| (l.min(level), h.max(level)));
        // A little above the lowest end, which would mean silence.
        let quietest = MIN_LEVEL + 0.5;
        *fader = fader.min(lowest - quietest).max(highest - MAX_LEVEL).max(quietest);
        for (cell, level) in cells.iter_mut().zip(levels) {
            if differs(*fader, *cell, level) {
                *cell = if level <= MIN_LEVEL { MIN_LEVEL } else { clamp(level - *fader) };
            }
        }
    }

    /// Call before the first step.
    pub fn restore_faders(&mut self, faders: Faders) {
        self.faders = faders;
    }

    /// The faders to store, once, a second after the user last moved one.
    // shortcut: closing the application within that second loses the positions, never the sound
    pub fn faders_to_save(&mut self, now: Instant) -> Option<Faders> {
        if std::mem::take(&mut self.moved) {
            self.save_at = Some(now + Duration::from_secs(1));
        }
        self.save_at.take_if(|at| *at <= now).map(|_| self.faders.clone())
    }

    pub fn set_strip_mute(&mut self, strip: usize, mute: bool) {
        self.ask(format!("Strip[{strip}].Mute"), mute as u8 as f32);
    }

    pub fn set_bus_mute(&mut self, bus: usize, mute: bool) {
        self.ask(format!("Bus[{bus}].Mute"), mute as u8 as f32);
    }

    /// Mutes or unmutes it as a click on the Mixer page does.
    pub fn set_mute(&mut self, target: Target, mute: bool) {
        match target {
            Target::Line(Line::Strip(strip)) => self.set_strip_mute(strip, mute),
            Target::Line(Line::Bus(bus)) => self.set_bus_mute(bus, mute),
            Target::Cell(strip, bus) => self.set_cell(strip, bus, if mute { Cell::Muted } else { Cell::On }),
        }
    }

    pub fn set_bus_level(&mut self, bus: usize, level: f32) {
        self.ask(format!("Bus[{bus}].Gain"), clamp(level));
    }

    fn ask(&mut self, parameter: String, target: f32) {
        if self.connection != Connection::Connected || target.is_nan() {
            return;
        }
        *self.asked.entry(parameter.clone()).or_default() += 1;
        if self.number(&parameter) == target {
            return;
        }
        let new = Change { target, written: None, repeated: false, sent: false, overtakes: false };
        let change = self.pending.entry(parameter).or_insert(new);
        (change.target, change.repeated) = (target, false);
    }

    /// Messages about failed changes since the last call.
    pub fn take_errors(&mut self) -> Vec<String> {
        std::mem::take(&mut self.errors)
    }

    /// Reads everything again; that takes a quarter of a millisecond.
    fn read(&mut self, remote: &dyn Remote) -> Result<Connection, Code> {
        let edition = remote.edition()?;
        if edition != POTATO {
            return Ok(Connection::Unsupported(edition));
        }
        for i in 0..8 {
            let mut numbers = vec![format!("Strip[{i}].Mute"), format!("Bus[{i}].Mute"), format!("Bus[{i}].Gain")];
            for (j, bus) in BUSES.iter().enumerate() {
                numbers.push(format!("Strip[{i}].{bus}"));
                numbers.push(format!("Strip[{i}].GainLayer[{j}]"));
            }
            for parameter in numbers {
                let value = remote.get(&parameter)?;
                self.numbers.insert(parameter, value);
            }
            let mut texts = vec![format!("Strip[{i}].Label"), format!("Bus[{i}].Label")];
            if i < DEVICE_BUSES {
                texts.push(format!("Bus[{i}].device.name"));
                texts.push(format!("Strip[{i}].device.name"));
            }
            for parameter in texts {
                let value = remote.get_text(&parameter)?;
                self.texts.insert(parameter, value);
            }
        }
        for line in Line::all().filter(|line| line.vaio() < DEVICE_BUSES) {
            // Not in the documentation of the Remote API, so it may be missing one day.
            let parameter = format!("{}.device.type", line.parameter());
            let value = remote.get(&parameter).unwrap_or(0.0);
            self.numbers.insert(parameter, value);
        }
        for channel in 0..2 * DEVICE_BUSES {
            let parameter = format!("patch.asio[{channel}]");
            let value = remote.get(&parameter)?;
            self.numbers.insert(parameter, value);
        }
        for parameter in vaio_extensions() {
            // An older Voicemeeter does not know it; then there is nothing to switch on.
            let value = remote.get(&parameter).unwrap_or(1.0);
            self.numbers.insert(parameter, value);
        }
        for place in self.watched.keys().copied().collect::<Vec<_>>() {
            self.read_watched(remote, place);
        }
        Ok(Connection::Connected)
    }

    pub fn connection(&self) -> Connection {
        self.connection
    }

    pub fn strip(&self, i: usize) -> Strip {
        Strip {
            name: self.text(&format!("Strip[{i}].Label")),
            mute: self.number(&format!("Strip[{i}].Mute")) != 0.0,
            sends: BUSES.map(|bus| self.number(&format!("Strip[{i}].{bus}")) != 0.0),
            level: self.faders.strips[i],
            levels: self.faders.cells[i],
        }
    }

    pub fn bus(&self, i: usize) -> Bus {
        Bus {
            name: self.text(&format!("Bus[{i}].Label")),
            mute: self.number(&format!("Bus[{i}].Mute")) != 0.0,
            level: self.number(&format!("Bus[{i}].Gain")),
            device: self.device(Line::Bus(i)),
        }
    }

    /// Whether something is muted, as Voicemeeter last reported it, without what was only asked for. An empty cell is
    /// muted too. `None` while there is no connection.
    pub fn reported(&self, target: Target) -> Option<bool> {
        let (parameter, when_muted) = mute_of(target);
        let value = self.numbers.get(&parameter).filter(|_| self.connection == Connection::Connected)?;
        Some((*value != 0.0) == when_muted)
    }

    /// Whether its mute is asked for, but neither confirmed nor refused yet.
    pub fn is_changing_mute(&self, target: Target) -> bool {
        self.pending.contains_key(&mute_of(target).0)
    }

    /// Another number means that something has asked for a change of its mute, also one that is there already.
    pub fn times_asked(&self, target: Target) -> u64 {
        self.asked.get(&mute_of(target).0).copied().unwrap_or_default()
    }

    /// The value to show: what the user asked for, until Voicemeeter confirms or refuses it.
    fn number(&self, parameter: &str) -> f32 {
        let asked = self.pending.get(parameter).map(|change| change.target);
        asked.or_else(|| self.numbers.get(parameter).copied()).unwrap_or_default()
    }

    fn text(&self, parameter: &str) -> String {
        let asked = self.names.get(parameter).map(|name| &name.target);
        asked.or_else(|| self.texts.get(parameter)).cloned().unwrap_or_default()
    }

    pub fn set_outputs(&mut self, outputs: Vec<Output>) {
        self.outputs = outputs;
    }

    pub fn set_inputs(&mut self, inputs: Vec<Output>) {
        self.inputs = inputs;
    }

    /// Whether the device of a strip or bus is still there. No device counts as available.
    pub fn device_available(&self, line: Line) -> bool {
        let name = self.device(line);
        name.is_empty() || self.listed(line).iter().any(|device| device.name == name)
    }
}

/// The only place that writes to Voicemeeter.
fn write(remote: &dyn Remote, parameter: &str, old: f32, new: f32, fade: bool) -> Result<(), Code> {
    if fade {
        let fade_to = parameter.replace(".Gain", ".FadeTo");
        remote.set_text(&fade_to, &format!("({new:.1}, {})", FADE.as_millis()))?;
        log::info!("{fade_to}: {old} → {new}");
        return Ok(());
    }
    remote.set(parameter, new)?;
    log::info!("{parameter}: {old} → {new}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote::fake::Fake;

    fn mixer() -> (Arc<Fake>, Mixer) {
        let fake = Arc::new(Fake::potato());
        let mut mixer = Mixer::new(Ok(fake.clone()));
        mixer.step(Instant::now());
        (fake, mixer)
    }

    #[test]
    fn every_value_is_read_into_the_right_place() {
        let fake = Arc::new(Fake::potato());
        for i in 0..8 {
            fake.put_text(&format!("Strip[{i}].Label"), &format!("strip {i}"));
            fake.put_text(&format!("Bus[{i}].Label"), &format!("bus {i}"));
            fake.put(&format!("Strip[{i}].Mute"), (i % 2) as f32);
            fake.put(&format!("Bus[{i}].Mute"), (i % 3 == 0) as u8 as f32);
            fake.put(&format!("Bus[{i}].Gain"), -(i as f32));
            for (j, bus) in BUSES.iter().enumerate() {
                fake.put(&format!("Strip[{i}].{bus}"), ((i + j) % 3 == 0) as u8 as f32);
                fake.put(&format!("Strip[{i}].GainLayer[{j}]"), -((i * 7 + j) as f32));
            }
            if i < DEVICE_BUSES {
                fake.put_text(&format!("Bus[{i}].device.name"), &format!("device {i}"));
            }
        }
        let mut mixer = Mixer::new(Ok(fake.clone()));
        assert!(mixer.step(Instant::now()));
        assert_eq!(mixer.connection(), Connection::Connected);
        for i in 0..8 {
            let strip = mixer.strip(i);
            assert_eq!((strip.name.as_str(), strip.mute), (format!("strip {i}").as_str(), i % 2 == 1));
            assert_eq!(strip.sends, std::array::from_fn(|j| (i + j) % 3 == 0));
            assert_eq!(strip.levels, std::array::from_fn(|j| -((i * 7 + j) as f32)));
            assert_eq!(strip.level, 0.0);
            let device = if i < DEVICE_BUSES { format!("device {i}") } else { String::new() };
            let bus = Bus { name: format!("bus {i}"), mute: i % 3 == 0, level: -(i as f32), device };
            assert_eq!(mixer.bus(i), bus);
        }
        assert_eq!(fake.take_writes(), [""; 0]);
    }

    #[test]
    fn positions_follow_voicemeeter() {
        assert_eq!(
            (STRIPS[0], STRIPS[4], STRIPS[5], STRIPS[7]),
            ("Hardware In 1", "Hardware In 5", "Virtual In 1", "Virtual In 3")
        );
        assert_eq!((BUSES[0], BUSES[4], BUSES[5], BUSES[7]), ("A1", "A5", "B1", "B3"));
        let (_, mixer) = mixer();
        assert_eq!((mixer.strip(0).name.as_str(), mixer.bus(7).name.as_str()), ("", ""));
    }

    #[test]
    fn only_changes_cause_a_new_reading() {
        let (fake, mut mixer) = mixer();
        assert!(!mixer.step(Instant::now()));
        fake.put("Strip[2].B1", 1.0);
        assert!(mixer.step(Instant::now()));
        assert!(mixer.strip(2).sends[5]);
    }

    #[test]
    fn a_device_of_any_kind_is_available_while_listed() {
        let (fake, mut mixer) = mixer();
        for kind in [Kind::Wdm, Kind::Asio, Kind::Mme, Kind::Ks] {
            fake.put_text("Bus[1].device.name", "Speakers");
            mixer.step(Instant::now());
            mixer.set_outputs(vec![Output { name: "Speakers".into(), kind }]);
            assert!(mixer.device_available(Line::Bus(1)), "{kind:?}");
            mixer.set_outputs(vec![Output { name: "Other".into(), kind }]);
            assert!(!mixer.device_available(Line::Bus(1)), "{kind:?}");
        }
        // No device is not a missing device.
        assert!(mixer.device_available(Line::Bus(2)));
    }

    #[test]
    fn no_connection_at_start_stays_that_way() {
        for (error, expected) in [
            (ConnectError::NotInstalled, Connection::NotInstalled),
            (ConnectError::Refused(-1), Connection::CannotConnect(-1)),
        ] {
            let mut mixer = Mixer::new(Err(error));
            assert!(!mixer.step(Instant::now()));
            assert_eq!(mixer.connection(), expected);
        }
    }

    #[test]
    fn every_change_of_connection_is_followed_without_writing() {
        type Change = fn(&Fake);
        let states: [(Change, Connection); 4] = [
            (|f| f.state().online = false, Connection::Disconnected),
            (|f| f.state().edition = 2, Connection::Unsupported(2)),
            (
                |f| {
                    f.state().unreadable.insert("Bus[7].Gain".into());
                },
                Connection::Disconnected,
            ),
            (|_| (), Connection::Connected),
        ];
        let (fake, mut mixer) = mixer();
        for (from, _) in &states {
            for (to, expected) in &states {
                for change in [from, to] {
                    {
                        let mut s = fake.state();
                        (s.online, s.edition, s.dirty) = (true, POTATO, true);
                        s.unreadable.clear();
                    }
                    change(&fake);
                    mixer.step(Instant::now());
                }
                assert_eq!(mixer.connection(), *expected);
            }
        }
        drop(mixer);
        assert_eq!(fake.take_writes(), [""; 0]);
    }

    /// A connected mixer whose clock moves 20 ms per step.
    #[test]
    fn a_device_is_chosen_by_name_and_kind() {
        let device = |kind, name: &str| Some(Output { name: name.into(), kind });
        let (wdm, ks) = (device(Kind::Wdm, "Speakers"), device(Kind::Ks, "Speakers"));
        let (asio, own) = (device(Kind::Asio, "Interface"), device(Kind::Asio, "Voicemeeter VAIO3 Virtual ASIO"));
        let mut rig = Rig::new(|_| ());
        rig.mixer.set_outputs([&wdm, &ks, &asio, &own].into_iter().flatten().cloned().collect());
        assert_eq!(rig.mixer.choices(Line::Bus(0), Kind::Asio), [asio.clone().unwrap()]);

        // The same name as another kind is another device.
        for (new, write) in [(&wdm, "wdm=Speakers"), (&ks, "ks=Speakers"), (&None, "wdm=")] {
            for _ in 0..2 {
                rig.mixer.set_device(Line::Bus(1), new.clone());
                assert!(rig.mixer.is_selected(Line::Bus(1), new.as_ref()));
                rig.steps(5);
            }
            assert_eq!(rig.fake.take_writes(), [format!("Bus[1].device.{write}")]);
            assert!(rig.mixer.devices.is_empty(), "not confirmed");
            assert!(rig.mixer.is_selected(Line::Bus(1), new.as_ref()));
        }
        // ASIO is for A1 only, B1 has no device, and what is not listed cannot be chosen.
        rig.mixer.set_device(Line::Bus(1), asio.clone());
        rig.mixer.set_device(Line::Bus(5), wdm.clone());
        rig.mixer.set_device(Line::Bus(0), own);
        rig.mixer.set_device(Line::Bus(0), device(Kind::Mme, "Speakers"));
        rig.steps(5);
        assert_eq!(rig.fake.take_writes(), [""; 0]);
        rig.mixer.set_device(Line::Bus(0), asio);
        rig.steps(5);
        assert_eq!(rig.fake.take_writes(), ["Bus[0].device.asio=Interface"]);
        assert_eq!(rig.mixer.take_errors(), [""; 0]);
    }

    #[test]
    fn a_device_has_a_kind_even_if_voicemeeter_does_not_tell_it() {
        let device = |kind| Output { name: "Speakers".into(), kind };
        let mut rig = Rig::new(|f| {
            f.put_text("Bus[1].device.name", "Speakers");
            f.put("Bus[1].device.type", Kind::Mme as u8 as f32);
            f.put_text("Bus[2].device.name", "Speakers");
        });
        let kind = |rig: &Rig, bus| rig.mixer.device_with_kind(Line::Bus(bus)).map(|device| device.kind);
        rig.steps(1);
        assert_eq!([1, 2, 3, 5].map(|bus| kind(&rig, bus)), [Some(Kind::Mme), Some(Kind::Wdm), None, None]);
        rig.mixer.set_outputs(vec![device(Kind::Ks), device(Kind::Mme)]);
        assert_eq!([1, 2].map(|bus| kind(&rig, bus)), [Some(Kind::Mme), Some(Kind::Ks)]);
        // Before Voicemeeter confirms it.
        rig.mixer.set_device(Line::Bus(3), Some(device(Kind::Mme)));
        rig.mixer.set_device(Line::Bus(1), None);
        assert_eq!([1, 3].map(|bus| kind(&rig, bus)), [None, Some(Kind::Mme)]);
    }

    #[test]
    fn a_change_that_was_ignored_is_repeated_after_a_new_login() {
        let speakers = Output { name: "Speakers".into(), kind: Kind::Wdm };
        let mut rig = Rig::new(|_| ());
        rig.mixer.set_outputs(vec![speakers.clone()]);
        type Change = fn(&mut Mixer);
        let changes: [(&str, Change); 4] = [
            ("Strip[1].Mute=1", |mixer| mixer.set_strip_mute(1, true)),
            ("Bus[1].Gain=-3", |mixer| mixer.set_bus_level(1, -3.0)),
            ("Bus[6].Label=Chat", |mixer| mixer.set_name(Line::Bus(6), "Chat")),
            ("Bus[3].device.wdm=Speakers", |mixer| {
                let device = mixer.choices(Line::Bus(0), Kind::Wdm).pop();
                mixer.set_device(Line::Bus(3), device);
            }),
        ];
        for (i, (write, change)) in changes.into_iter().enumerate() {
            rig.fake.state().deaf = true;
            change(&mut rig.mixer);
            rig.steps(270);
            assert_eq!(rig.fake.take_writes(), [write, write]);
            assert_eq!(rig.fake.state().reconnects, i + 1, "{write}");
        }
        assert_eq!(rig.mixer.take_errors(), [""; 0]);
        assert_eq!((rig.fake.number("Strip[1].Mute"), rig.fake.number("Bus[1].Gain")), (1.0, -3.0));
        assert_eq!((rig.mixer.name(Line::Bus(6)).as_str(), rig.mixer.bus(3).device.as_str()), ("Chat", "Speakers"));
        // One login is enough for several changes.
        rig.fake.state().deaf = true;
        (0..8).for_each(|strip| rig.mixer.set_send(strip, 0, true));
        rig.steps(100);
        assert_eq!(rig.fake.state().reconnects, 5);
        assert!((0..8).all(|strip| rig.fake.number(&format!("Strip[{strip}].A1")) == 1.0));
    }

    #[test]
    fn a_repeated_large_change_still_moves_in_small_steps() {
        let mut rig = Rig::new(|f| f.state().deaf = true);
        rig.mixer.set_level(0, 0, -60.0);
        rig.steps(100);
        let written = levels_written(&rig);
        let again = 1 + written.windows(2).position(|w| w[1] > w[0]).expect("not repeated");
        // Both times from 0 dB, where the level still was.
        for levels in [&written[..again], &written[again..]] {
            assert_eq!((levels[0], levels[levels.len() - 1]), (-MAX_STEP, -60.0), "{written:?}");
            assert!(levels.windows(2).all(|w| (w[1] - w[0]).abs() <= MAX_STEP + 0.001), "{written:?}");
        }
        assert_eq!(rig.fake.number("Strip[0].GainLayer[0]"), -60.0);
    }

    #[test]
    fn a_failed_login_is_tried_again_and_writes_nothing_meanwhile() {
        let mut rig = Rig::new(|f| {
            f.state().deaf = true;
            f.state().refuse_login = true;
        });
        rig.mixer.set_strip_mute(0, true);
        rig.steps(50);
        assert_eq!(rig.mixer.connection(), Connection::Disconnected);
        assert_eq!(rig.fake.take_writes(), ["Strip[0].Mute=1"]);
        rig.fake.state().refuse_login = false;
        rig.steps(5);
        assert_eq!(rig.mixer.connection(), Connection::Connected);
        assert_eq!((rig.fake.take_writes(), rig.mixer.strip(0).mute), (vec![], false));
    }

    #[test]
    fn asio_inputs_are_patched_one_channel_at_a_time() {
        let mut rig = Rig::new(|f| {
            f.put("patch.asio[0]", 1.0);
            f.put("patch.asio[1]", 7.0);
        });
        assert_eq!((rig.mixer.patch(0), rig.mixer.patch(1), rig.mixer.patch(9)), (1, 7, 0));
        for input in [1, 2, 0] {
            rig.mixer.next_patch(9);
            assert_eq!(rig.mixer.patch(9), input, "shown at once");
            rig.steps(5);
            assert_eq!(rig.fake.take_writes(), [format!("patch.asio[9]={input}")]);
        }
        // Chosen in Voicemeeter, and beyond what is offered here.
        rig.mixer.next_patch(1);
        rig.steps(5);
        assert_eq!(rig.fake.take_writes(), ["patch.asio[1]=0"]);
        rig.fake.state().ignore.insert("patch.asio[3]".into());
        rig.mixer.next_patch(3);
        rig.steps(60);
        assert_eq!((rig.mixer.patch(3), rig.mixer.take_errors().len()), (0, 1));
    }

    #[test]
    fn a_device_that_does_not_open_is_reported_and_not_shown() {
        let speakers = Output { name: "Speakers".into(), kind: Kind::Wdm };
        let mut rig = Rig::new(|f| f.put_text("Bus[2].device.name", "Old"));
        rig.mixer.set_outputs(vec![speakers.clone()]);
        rig.fake.state().ignore.insert("Bus[2].device.wdm".into());
        rig.mixer.set_device(Line::Bus(2), Some(speakers.clone()));
        rig.steps(240);
        assert_eq!((rig.mixer.bus(2).device.as_str(), rig.mixer.take_errors().len()), ("Speakers", 0));
        rig.steps(250);
        assert_eq!((rig.mixer.bus(2).device.as_str(), rig.mixer.take_errors().len()), ("Speakers", 0));
        rig.steps(20);
        assert_eq!((rig.mixer.bus(2).device.as_str(), rig.mixer.take_errors().len()), ("Old", 1));
        rig.fake.state().refuse.insert("Bus[2].device.wdm".into());
        rig.mixer.set_device(Line::Bus(2), Some(speakers.clone()));
        rig.steps(2);
        assert_eq!((rig.mixer.bus(2).device.as_str(), rig.mixer.take_errors().len()), ("Old", 1));
        assert_eq!(rig.fake.take_writes(), ["Bus[2].device.wdm=Speakers", "Bus[2].device.wdm=Speakers"]);
        // Lost with the connection, not written later.
        rig.mixer.set_device(Line::Bus(2), Some(speakers));
        rig.fake.state().online = false;
        rig.steps(5);
        rig.fake.state().online = true;
        rig.steps(5);
        assert_eq!(rig.fake.take_writes(), [""; 0]);
    }

    #[test]
    fn vaio_extensions_stay_on() {
        let mut rig = Rig::new(|f| {
            f.put("Strip[4].VAIO", 0.0);
            f.put("Bus[2].VAIO", 0.0);
        });
        rig.steps(50);
        assert_eq!(rig.fake.take_writes(), ["Bus[2].VAIO=1", "Strip[4].VAIO=1"]);
        for _ in 0..2 {
            rig.fake.put("Bus[0].VAIO", 0.0);
            rig.steps(50);
            assert_eq!(rig.fake.take_writes(), ["Bus[0].VAIO=1"]);
        }
        assert_eq!(rig.mixer.take_errors(), [""; 0]);

        // Without a license Voicemeeter may leave it off: a second attempt, one message, no endless attempts.
        rig.fake.state().ignore.insert("Bus[1].VAIO".into());
        rig.fake.put("Bus[1].VAIO", 0.0);
        rig.steps(60);
        rig.fake.put("Strip[0].Mute", 1.0);
        rig.steps(50);
        assert_eq!(rig.fake.take_writes(), ["Bus[1].VAIO=1", "Bus[1].VAIO=1"]);
        assert_eq!(rig.mixer.take_errors().len(), 1);
    }

    #[test]
    fn vaio_extensions_are_left_alone_where_they_do_not_exist() {
        let mut rig = Rig::new(|f| {
            f.state().unreadable.insert("Bus[2].VAIO".into());
        });
        rig.steps(50);
        assert_eq!(rig.fake.take_writes(), [""; 0]);
        let fake = Arc::new(Fake::potato());
        fake.put("Bus[2].VAIO", 0.0);
        fake.state().edition = 2;
        Mixer::new(Ok(fake.clone())).step(Instant::now());
        assert_eq!(fake.take_writes(), [""; 0]);
    }

    struct Rig {
        fake: Arc<Fake>,
        mixer: Mixer,
        now: Instant,
    }

    impl Rig {
        fn new(prepare: impl FnOnce(&Fake)) -> Self {
            let fake = Arc::new(Fake::potato());
            prepare(&fake);
            let mut rig = Self { mixer: Mixer::new(Ok(fake.clone())), fake, now: Instant::now() };
            rig.steps(1);
            assert_eq!(rig.mixer.connection(), Connection::Connected);
            rig
        }

        fn steps(&mut self, count: usize) {
            for _ in 0..count {
                self.now += Duration::from_millis(20);
                self.fake.tick(20);
                self.mixer.step(self.now);
            }
        }
    }

    const NOTHING: [&str; 0] = [];

    #[test]
    fn a_send_writes_only_itself_and_shows_the_target_at_once() {
        let mut rig = Rig::new(|f| f.put("Strip[2].GainLayer[5]", -7.0));
        let before = (0..8).map(|i| rig.mixer.strip(i)).collect::<Vec<_>>();
        rig.mixer.set_send(2, 5, true);
        assert!(rig.mixer.strip(2).sends[5]);
        rig.steps(10);
        assert_eq!(rig.fake.take_writes(), ["Strip[2].B1=1"]);
        for (i, mut expected) in before.into_iter().enumerate() {
            expected.sends[5] |= i == 2;
            assert_eq!(rig.mixer.strip(i), expected);
        }
        rig.mixer.set_send(2, 5, false);
        rig.steps(10);
        assert_eq!(rig.fake.take_writes(), ["Strip[2].B1=0"]);
        assert_eq!(rig.mixer.take_errors(), NOTHING);
    }

    #[test]
    fn a_level_writes_only_itself_and_stays_in_range() {
        for (asked, expected) in
            [(3.0, 3.0), (12.0, 12.0), (40.0, 12.0), (f32::INFINITY, 12.0), (-60.0, -60.0), (-90.0, -60.0)]
        {
            let mut rig = Rig::new(|_| ());
            rig.mixer.set_level(4, 7, asked);
            assert_eq!(rig.mixer.strip(4).levels[7], expected);
            rig.steps(60);
            assert_eq!(rig.fake.number("Strip[4].GainLayer[7]"), expected);
            let writes = rig.fake.take_writes();
            assert!(writes.iter().all(|w| w.starts_with("Strip[4].GainLayer[7]=")), "{writes:?}");
            assert_eq!(rig.mixer.take_errors(), NOTHING);
        }
        let mut rig = Rig::new(|_| ());
        rig.mixer.set_level(4, 7, f32::NAN);
        rig.steps(5);
        assert_eq!(rig.fake.take_writes(), NOTHING);
    }

    fn levels_written(rig: &Rig) -> Vec<f32> {
        rig.fake.take_writes().iter().map(|w| w.split_once('=').unwrap().1.parse().unwrap()).collect()
    }

    #[test]
    fn a_large_change_moves_in_small_steps() {
        for (from, to) in [(-60.0, 12.0), (12.0, -60.0)] {
            let mut rig = Rig::new(|f| f.put("Strip[0].GainLayer[0]", from));
            rig.mixer.set_level(0, 0, to);
            rig.steps(40);
            let mut last = from;
            let written = levels_written(&rig);
            assert_eq!(written.len(), 15);
            for level in written {
                assert!((level - last).abs() <= MAX_STEP + 0.001, "{last} to {level}");
                assert!((to - level).abs() < (to - last).abs());
                last = level;
            }
            assert_eq!(last, to);
        }
    }

    #[test]
    fn a_new_target_on_the_way_continues_from_the_last_written_level() {
        let mut rig = Rig::new(|_| ());
        rig.mixer.set_level(0, 0, -60.0);
        rig.steps(3);
        rig.mixer.set_level(0, 0, 10.0);
        rig.steps(40);
        let written = levels_written(&rig);
        assert!(written.windows(2).all(|w| (w[1] - w[0]).abs() <= MAX_STEP + 0.001), "{written:?}");
        assert_eq!(written.last(), Some(&10.0));
        assert_eq!(rig.mixer.take_errors(), NOTHING);
    }

    #[test]
    fn a_change_made_elsewhere_right_after_a_click_wins() {
        let mut rig = Rig::new(|_| ());
        rig.mixer.set_send(1, 0, true);
        rig.steps(2);
        rig.fake.put("Strip[1].A1", 0.0);
        rig.steps(40);
        assert!(!rig.mixer.strip(1).sends[0]);
        assert_eq!(rig.fake.take_writes(), ["Strip[1].A1=1"]);
    }

    #[test]
    fn a_failed_write_ends_in_an_error_and_the_reported_value() {
        type Break = fn(&Fake);
        let breaks: [(Break, usize); 2] = [
            (
                |f| {
                    f.state().refuse.insert("Strip[0].A1".to_string());
                },
                1,
            ),
            (
                |f| {
                    f.state().ignore.insert("Strip[0].A1".to_string());
                },
                54,
            ),
        ];
        for (break_it, steps) in breaks {
            let mut rig = Rig::new(break_it);
            rig.mixer.set_send(0, 0, true);
            rig.steps(steps);
            let errors = rig.mixer.take_errors();
            assert_eq!(errors.len(), 1);
            assert!(errors[0].contains("Strip[0].A1"), "{errors:?}");
            assert!(!rig.mixer.strip(0).sends[0]);
            assert_eq!(rig.mixer.take_errors(), NOTHING);
        }
    }

    #[test]
    fn a_delayed_unmute_is_not_confirmed_by_an_old_mute() {
        let mut rig = Rig::new(|f| f.put("Strip[0].Mute", 1.));
        rig.mixer.set_strip_mute(0, false);
        rig.steps(1);
        rig.fake.state().deaf = true;
        rig.mixer.set_strip_mute(0, true);
        // Voicemeeter has not applied the press yet and ignores the release.
        for _ in 0..7 {
            rig.now += Duration::from_millis(20);
            rig.mixer.step(rig.now);
        }
        assert_eq!(rig.fake.take_writes(), ["Strip[0].Mute=0", "Strip[0].Mute=1"]);
        rig.steps(40);
        assert_eq!(rig.fake.number("Strip[0].Mute"), 1.);
    }

    #[test]
    fn a_reported_unmute_is_not_retried_over_a_manual_mute() {
        let mut rig = Rig::new(|_| ());
        // A short push to mute. Both writes take effect and are read back.
        rig.mixer.set_strip_mute(0, true);
        rig.steps(1);
        rig.mixer.set_strip_mute(0, false);
        rig.steps(2);
        assert_eq!(rig.fake.number("Strip[0].Mute"), 0.);
        rig.fake.put("Strip[0].Mute", 1.);
        rig.steps(50);
        assert_eq!(rig.fake.number("Strip[0].Mute"), 1.);
    }

    #[test]
    fn a_retried_unmute_does_not_use_up_the_retry_for_the_release() {
        let mut rig = Rig::new(|f| f.put("Strip[0].Mute", 1.));
        rig.fake.state().deaf = true;
        rig.mixer.set_strip_mute(0, false);
        rig.steps(28);
        assert_eq!(rig.fake.take_writes(), ["Strip[0].Mute=0", "Strip[0].Mute=0"]);
        // The release comes before the next read, on a connection that has gone deaf again.
        rig.fake.state().deaf = true;
        rig.mixer.set_strip_mute(0, true);
        rig.steps(45);
        assert_eq!(rig.fake.number("Strip[0].Mute"), 1.);
    }

    #[test]
    fn the_first_release_cannot_confirm_the_second_one() {
        let mut rig = Rig::new(|f| f.put("Strip[0].Mute", 1.));
        rig.mixer.set_strip_mute(0, false);
        rig.steps(2);
        assert_eq!(rig.fake.number("Strip[0].Mute"), 0.);
        // The first release and the next press are both still in flight.
        for (mute, ignored) in [(true, false), (false, false), (true, true)] {
            rig.fake.state().deaf = ignored;
            rig.mixer.set_strip_mute(0, mute);
            rig.now += Duration::from_millis(20);
            rig.mixer.step(rig.now);
        }
        // Report the first release alone before tick applies the rest of the queue.
        rig.fake.put("Strip[0].Mute", 1.);
        rig.now += Duration::from_millis(20);
        rig.mixer.step(rig.now);
        rig.steps(40);
        assert_eq!(rig.fake.number("Strip[0].Mute"), 1.);
    }

    #[test]
    fn a_release_queued_just_before_another_parameters_reconnect_gets_its_own_retry() {
        let mut rig = Rig::new(|f| {
            f.put("Strip[0].Mute", 1.);
            f.state().ignore.insert("Bus[0].Mute".into());
        });
        rig.mixer.set_bus_mute(0, true);
        rig.steps(26);
        rig.mixer.set_strip_mute(0, false);
        rig.steps(1);
        assert!(rig.mixer.reconnect);
        // The first write of the release will be after the login for the bus.
        rig.mixer.set_strip_mute(0, true);
        rig.steps(1);
        assert_eq!(rig.fake.number("Strip[0].Mute"), 0.);
        rig.fake.state().ignore.insert("Strip[0].Mute".into());
        rig.steps(1);
        rig.fake.state().ignore.clear();
        rig.steps(45);
        assert_eq!(rig.fake.number("Strip[0].Mute"), 1.);
    }

    #[test]
    fn an_ignored_release_does_not_keep_logging_in() {
        let mut rig = Rig::new(|f| {
            f.state().ignore.insert("Strip[0].Mute".into());
        });
        rig.mixer.set_strip_mute(0, true);
        for _ in 0..150 {
            rig.mixer.set_strip_mute(0, true);
            rig.steps(1);
            if !rig.mixer.take_errors().is_empty() {
                break;
            }
        }
        rig.steps(150);
        assert_eq!(rig.fake.state().reconnects, 1);
        assert_eq!(rig.fake.take_writes(), ["Strip[0].Mute=1", "Strip[0].Mute=1"]);
    }

    #[test]
    fn an_unconfirmed_write_is_given_half_a_second_twice() {
        let mut rig = Rig::new(|f| {
            f.state().ignore.insert("Strip[0].A1".to_string());
        });
        rig.mixer.set_send(0, 0, true);
        rig.steps(25);
        assert_eq!(rig.fake.state().reconnects, 0);
        rig.steps(25);
        assert_eq!(rig.fake.state().reconnects, 1);
        assert!(rig.mixer.strip(0).sends[0]);
        assert_eq!(rig.mixer.take_errors(), NOTHING);
        rig.steps(4);
        assert!(!rig.mixer.strip(0).sends[0]);
        assert_eq!(rig.fake.state().reconnects, 1);
        assert_eq!(rig.mixer.take_errors().len(), 1);
    }

    #[test]
    fn losing_the_connection_drops_everything_pending() {
        let mut rig = Rig::new(|_| ());
        rig.mixer.set_level(0, 0, -60.0);
        rig.mixer.set_send(0, 0, true);
        rig.fake.state().online = false;
        rig.steps(1);
        assert_eq!(rig.mixer.connection(), Connection::Disconnected);
        // Not even accepted while there is nobody to send it to.
        rig.mixer.set_send(0, 1, true);
        rig.fake.state().online = true;
        rig.steps(40);
        assert_eq!(rig.mixer.connection(), Connection::Connected);
        assert_eq!(rig.fake.take_writes(), NOTHING);
        assert_eq!(rig.mixer.take_errors(), NOTHING);
    }

    #[test]
    fn asking_for_the_current_value_writes_nothing() {
        let mut rig = Rig::new(|_| ());
        rig.mixer.set_send(0, 0, false);
        rig.mixer.set_level(0, 0, 0.0);
        rig.steps(5);
        assert_eq!(rig.fake.take_writes(), NOTHING);
    }

    #[test]
    fn mutes_write_only_themselves() {
        let mut rig = Rig::new(|_| ());
        rig.mixer.set_strip_mute(3, true);
        rig.mixer.set_bus_mute(6, true);
        assert!(rig.mixer.strip(3).mute && rig.mixer.bus(6).mute);
        rig.steps(10);
        assert_eq!(rig.fake.take_writes(), ["Bus[6].Mute=1", "Strip[3].Mute=1"]);
        rig.mixer.set_strip_mute(3, false);
        rig.mixer.set_bus_mute(6, false);
        rig.steps(10);
        assert_eq!(rig.fake.take_writes(), ["Bus[6].Mute=0", "Strip[3].Mute=0"]);
        assert_eq!(rig.mixer.take_errors(), NOTHING);
    }

    #[test]
    fn meters_rise_at_once_fall_slowly_and_stop() {
        let mut rig = Rig::new(|_| {});
        rig.steps(5);
        assert!(!rig.mixer.listen(), "silence is nothing new to show");
        // Beyond 0 dB, and a value that is no number at all.
        for (value, expected) in [(1.0, 0.0), (100.0, 12.0), (f32::NAN, 11.2)] {
            rig.fake.state().levels.insert((Stage::Output, 63), value);
            assert!(rig.mixer.listen());
            assert!((rig.mixer.bus_meter(7) - expected).abs() < 0.01);
        }
        rig.fake.state().levels.clear();
        let steps = (0..500).take_while(|_| rig.mixer.listen()).count();
        assert!((85..95).contains(&steps), "{steps}");
        assert_eq!(rig.mixer.bus_meter(7), MIN_LEVEL);
        assert_eq!(rig.fake.take_writes(), NOTHING);
        // Nothing plays without a connection.
        rig.fake.state().levels.insert((Stage::Output, 63), 1.0);
        rig.mixer.listen();
        assert!(rig.mixer.plays(7));
        rig.mixer.pause();
        rig.mixer.listen();
        assert!(!rig.mixer.plays(7) && rig.mixer.bus_meter(7) == MIN_LEVEL);
    }

    #[test]
    fn every_channel_belongs_to_one_strip_or_bus() {
        for (lines, stage, count) in [(0..8, Stage::Input, 34), (8..16, Stage::Output, 64)] {
            let lines: Vec<Line> = Line::all().skip(lines.start).take(8).collect();
            let all: Vec<usize> = lines
                .into_iter()
                .flat_map(|line| {
                    assert_eq!(channels(line).0, stage);
                    channels(line).1
                })
                .collect();
            assert_eq!(all, (0..count).collect::<Vec<_>>());
        }
    }

    fn layers(rig: &Rig, strip: usize) -> [f32; 8] {
        std::array::from_fn(|bus| rig.fake.number(&format!("Strip[{strip}].GainLayer[{bus}]")))
    }

    #[test]
    fn strip_and_cell_faders_do_not_move_each_other() {
        let mut rig = Rig::new(|f| f.put("Strip[1].GainLayer[7]", -20.0));
        let cells = rig.mixer.strip(1).levels;
        assert_eq!((rig.mixer.strip(1).level, cells[7]), (0.0, -20.0));
        // Up beyond the top, down to silence and back: the cells stay, Voicemeeter gets the sums.
        for (level, first, last) in
            [(5.0, 5.0, -15.0), (50.0, 12.0, -8.0), (-55.0, -55.0, -60.0), (-60.0, -60.0, -60.0)]
        {
            rig.mixer.set_strip_level(1, level);
            rig.steps(40);
            assert_eq!(rig.mixer.strip(1).level, clamp(level));
            assert_eq!(rig.mixer.strip(1).levels, cells);
            assert_eq!((layers(&rig, 1)[0], layers(&rig, 1)[7]), (first, last));
        }
        rig.mixer.set_strip_level(1, -10.0);
        rig.steps(40);
        assert_eq!(layers(&rig, 1), cells.map(|cell| cell - 10.0));
        // And the other way round.
        rig.mixer.set_level(1, 2, 6.0);
        rig.steps(40);
        assert_eq!(rig.mixer.strip(1).level, -10.0);
        assert_eq!(layers(&rig, 1)[2], -4.0);
        assert_eq!(layers(&rig, 1)[3], -10.0);
        rig.mixer.set_level(1, 2, -60.0);
        rig.steps(40);
        assert_eq!(layers(&rig, 1)[2], -60.0);
        assert!(rig.fake.take_writes().iter().all(|w| w.starts_with("Strip[1].GainLayer[")));
        assert_eq!(rig.mixer.take_errors(), NOTHING);
    }

    #[test]
    fn faders_follow_changes_made_in_voicemeeter() {
        let mut rig = Rig::new(|_| {});
        rig.mixer.set_strip_level(1, -30.0);
        rig.steps(40);
        rig.fake.take_writes();
        for (level, strip, cell) in
            [(-40.0, -30.0, -10.0), (-60.0, -30.0, -60.0), (12.0, 0.0, 12.0), (-59.0, 0.0, -59.0)]
        {
            rig.fake.put("Strip[1].GainLayer[4]", level);
            rig.steps(2);
            let shown = rig.mixer.strip(1);
            assert_eq!((shown.level, shown.levels[4]), (strip, cell));
            // Whatever the faders show adds up to what Voicemeeter has.
            assert_eq!(shown.levels.map(|cell| sum(shown.level, cell)), layers(&rig, 1));
        }
        for (strip, level) in [(12.0, -58.0), (-60.0, -55.0)] {
            rig.mixer.set_strip_level(1, strip);
            rig.steps(40);
            rig.fake.put("Strip[1].GainLayer[4]", level);
            rig.steps(2);
            let shown = rig.mixer.strip(1);
            assert_eq!(shown.levels.map(|cell| sum(shown.level, cell)), layers(&rig, 1));
        }
    }

    #[test]
    fn faders_are_stored_once_and_restored_without_writing() {
        let mut rig = Rig::new(|f| f.put("Strip[1].GainLayer[7]", -20.0));
        let now = Instant::now() + Duration::from_secs(60);
        assert_eq!(rig.mixer.faders_to_save(now), None);
        rig.mixer.set_strip_level(1, -60.0);
        rig.steps(40);
        assert_eq!(rig.mixer.faders_to_save(now), None, "the user may still be moving it");
        let faders = rig.mixer.faders_to_save(now + Duration::from_secs(1)).unwrap();
        assert_eq!(rig.mixer.faders_to_save(now + Duration::from_secs(9)), None);
        rig.fake.take_writes();
        rig.mixer = Mixer::new(Ok(rig.fake.clone()));
        rig.mixer.restore_faders(faders);
        rig.steps(5);
        assert_eq!(rig.fake.take_writes(), NOTHING);
        // Voicemeeter has -60 dB everywhere, but the balance is still known.
        let shown = rig.mixer.strip(1);
        assert_eq!((shown.level, shown.levels[0], shown.levels[7]), (-60.0, 0.0, -20.0));
        // Settings that do not match Voicemeeter lose.
        rig.fake.put("Strip[1].GainLayer[0]", -3.0);
        rig.mixer = Mixer::new(Ok(rig.fake.clone()));
        rig.mixer.restore_faders(Faders::default());
        rig.steps(5);
        assert_eq!(rig.mixer.strip(1).levels[..2], [-3.0, -60.0]);
        assert_eq!(rig.fake.take_writes(), NOTHING);
    }

    #[test]
    fn a_bus_fades_when_it_moves_more_than_6_db() {
        let mut rig = Rig::new(|_| ());
        let cells = rig.mixer.strip(0).levels;
        rig.mixer.set_bus_level(2, -6.0);
        rig.steps(10);
        assert_eq!(rig.fake.take_writes(), ["Bus[2].Gain=-6"]);
        rig.mixer.set_bus_level(2, -12.5);
        rig.steps(5);
        assert_eq!(rig.mixer.bus(2).level, -12.5);
        assert!(rig.fake.number("Bus[2].Gain") > -12.0, "still on the way");
        // Even a small new target may not cut the running fade short.
        rig.mixer.set_bus_level(2, -12.0);
        rig.steps(40);
        assert_eq!(rig.fake.take_writes(), ["Bus[2].FadeTo=(-12.5, 300)", "Bus[2].FadeTo=(-12.0, 300)"]);
        assert!((rig.mixer.bus(2).level + 12.0).abs() < 0.1);
        rig.mixer.set_bus_level(2, 99.0);
        rig.steps(40);
        assert_eq!(rig.fake.take_writes(), ["Bus[2].FadeTo=(12.0, 300)"]);
        assert_eq!(rig.mixer.strip(0).levels, cells);
        assert_eq!(rig.mixer.take_errors(), NOTHING);
    }

    #[test]
    fn a_muted_cell_is_off_but_remembered() {
        let mut rig = Rig::new(|f| f.put("Strip[0].A1", 1.0));
        assert_eq!((rig.mixer.cell(0, 0), rig.mixer.cell(0, 1)), (Cell::On, Cell::Off));
        rig.mixer.set_cell(0, 0, Cell::Muted);
        assert_eq!(rig.mixer.cell(0, 0), Cell::Muted);
        rig.steps(40);
        assert_eq!((rig.mixer.cell(0, 0), rig.mixer.cell(0, 1)), (Cell::Muted, Cell::Off));
        assert_eq!(rig.fake.take_writes(), ["Strip[0].A1=0"]);

        // Removing a muted cell needs no write, because it is already off.
        rig.mixer.set_cell(0, 0, Cell::Off);
        rig.steps(5);
        assert_eq!(rig.mixer.cell(0, 0), Cell::Off);
        assert_eq!(rig.fake.take_writes(), NOTHING);
    }

    #[test]
    fn a_muted_cell_that_is_on_in_voicemeeter_is_shown_as_on() {
        let mut rig = Rig::new(|f| f.put("Strip[0].A1", 1.0));
        rig.mixer.set_cell(0, 0, Cell::Muted);
        rig.steps(5);
        rig.fake.put("Strip[0].A1", 1.0);
        rig.steps(1);
        assert_eq!(rig.mixer.cell(0, 0), Cell::On);
        rig.fake.put("Strip[0].A1", 0.0);
        rig.steps(1);
        assert_eq!(rig.mixer.cell(0, 0), Cell::Off);
        // The same if Voicemeeter refuses to mute it.
        rig.fake.put("Strip[0].A1", 1.0);
        rig.fake.state().refuse.insert("Strip[0].A1".into());
        rig.steps(1);
        rig.mixer.set_cell(0, 0, Cell::Muted);
        rig.steps(2);
        assert_eq!(rig.mixer.cell(0, 0), Cell::On);
        assert_eq!(rig.mixer.take_errors().len(), 1);
    }

    #[test]
    fn a_name_is_confirmed_also_if_it_was_shortened() {
        for (old, asked, longest, expected) in [
            ("", "Game", 99, "Game"),
            ("Game", "Gamer", 99, "Gamer"),
            ("Game", "Gamer", 4, "Game"),
            ("Old", "", 99, ""),
            ("Old", "A long name", 6, "A long"),
        ] {
            let mut rig = Rig::new(|f| f.put_text("Strip[6].Label", old));
            rig.fake.state().longest_name = longest;
            rig.mixer.set_name(Line::Strip(6), asked);
            assert_eq!(rig.mixer.name(Line::Strip(6)), asked);
            rig.steps(1);
            assert!(rig.mixer.is_name_pending(Line::Strip(6)), "the old name is not a confirmation");
            rig.steps(30);
            assert!(!rig.mixer.is_name_pending(Line::Strip(6)));
            assert_eq!(rig.mixer.name(Line::Strip(6)), expected);
            assert_eq!(rig.fake.take_writes(), [format!("Strip[6].Label={asked}")]);
            assert_eq!(rig.mixer.take_errors(), NOTHING);
        }
    }

    #[test]
    fn a_name_that_does_not_arrive_is_an_error() {
        for refuse in [true, false] {
            let mut rig = Rig::new(|f| f.put_text("Bus[1].Label", "Old"));
            {
                let mut state = rig.fake.state();
                let set = if refuse { &mut state.refuse } else { &mut state.ignore };
                set.insert("Bus[1].Label".into());
            }
            rig.mixer.set_name(Line::Bus(1), "New");
            rig.steps(60);
            assert!(!rig.mixer.is_name_pending(Line::Bus(1)));
            assert_eq!(rig.mixer.name(Line::Bus(1)), "Old");
            assert_eq!(rig.mixer.take_errors().len(), 1);
        }
    }

    /// Gives an effect other values and returns those that were written for this parameter.
    fn effect_writes(rig: &mut Rig, line: Line, kind: Type, target: &[(&str, f32)], name: &str) -> Vec<f32> {
        rig.mixer.read_effect(line, kind).unwrap();
        let mut values = rig.mixer.effect(line, kind).unwrap();
        values.extend(target.iter().map(|(name, value)| ((*name).to_owned(), *value)));
        rig.mixer.change_effect(line, kind, values, "Test".into(), false);
        rig.steps(80);
        assert!(!rig.mixer.is_changing_effects());
        assert_eq!(rig.mixer.take_errors(), [""; 0]);
        let start = format!("{}=", fx::parameter(line, name));
        let writes = rig.fake.take_writes();
        assert!(!writes.iter().any(|write| write.contains("Mute") || write.contains("].Gain=")), "{writes:?}");
        writes.iter().filter_map(|write| write.strip_prefix(&start)).map(|value| value.parse().unwrap()).collect()
    }

    #[test]
    fn a_louder_effect_rises_step_by_step() {
        let (strip, virtual_strip) = (Line::Strip(0), Line::Strip(5));
        for (line, kind, name, from, to) in [
            (strip, Type::Limiter, "Limit", -40., 12.),
            (strip, Type::Compressor, "Comp.GainOut", -24., 24.),
            (strip, Type::Compressor, "Comp.GainIn", -24., 24.),
            (strip, Type::Compressor, "Comp.Ratio", 1., 8.),
            (virtual_strip, Type::Tone, "EQGain1", -12., 12.),
        ] {
            let mut rig = Rig::new(|fake| fake.put(&fx::parameter(line, name), from));
            let writes = effect_writes(&mut rig, line, kind, &[(name, to)], name);
            assert_eq!((writes.len(), *writes.last().unwrap()), (fx::STEPS as usize, to), "{name}");
            let steps = std::iter::once(&from).chain(&writes).zip(&writes).map(|(a, b)| b - a);
            assert!(steps.clone().all(|step| step > 0. && step <= 6.), "{name}: {writes:?}");
        }
        // A limiter protects at once.
        let mut rig = Rig::new(|_| ());
        assert_eq!(effect_writes(&mut rig, strip, Type::Limiter, &[("Limit", -40.)], "Limit"), [-40.]);
    }

    #[test]
    fn effects_are_limited_to_their_own_ranges() {
        let mut rig = Rig::new(|_| ());
        for (line, kind, name, expected) in [
            (Line::Strip(0), Type::Compressor, "Comp.GainOut", 24.),
            (Line::Strip(0), Type::Compressor, "Comp.GainIn", 24.),
            (Line::Strip(5), Type::Tone, "EQGain1", 12.),
            (Line::Strip(0), Type::Equalizer, "EQ.channel[0].cell[0].gain", 18.),
        ] {
            let writes = effect_writes(&mut rig, line, kind, &[(name, 999.)], name);
            assert_eq!(writes.last(), Some(&expected), "{name}");
        }
    }

    #[test]
    fn a_newer_effect_goes_on_from_where_the_last_one_is() {
        let mut rig = Rig::new(|fake| fake.put("Strip[0].Limit", -40.));
        let line = Line::Strip(0);
        let change = |rig: &mut Rig, level: f32| {
            rig.mixer.read_effect(line, Type::Limiter).unwrap();
            let target = Values::from([("Limit".into(), level)]);
            rig.mixer.change_effect(line, Type::Limiter, target, "Test".into(), false);
        };
        change(&mut rig, 12.);
        rig.steps(5);
        change(&mut rig, 5.);
        rig.steps(40);
        let writes = rig.fake.take_writes();
        let levels: Vec<f32> =
            writes.iter().map(|w| w.strip_prefix("Strip[0].Limit=").unwrap().parse().unwrap()).collect();
        assert!(levels.is_sorted() && levels.windows(2).all(|pair| pair[1] - pair[0] <= 6.), "{levels:?}");
        assert_eq!((levels.last(), rig.fake.number("Strip[0].Limit")), (Some(&5.), 5.));
    }

    #[test]
    fn an_effect_ends_with_the_connection() {
        let mut rig = Rig::new(|fake| fake.put("Strip[0].Limit", -40.));
        rig.mixer.read_effect(Line::Strip(0), Type::Limiter).unwrap();
        let target = Values::from([("Limit".into(), 12.)]);
        rig.mixer.change_effect(Line::Strip(0), Type::Limiter, target, "Test".into(), true);
        rig.steps(5);
        rig.fake.state().online = false;
        rig.steps(5);
        rig.fake.state().online = true;
        rig.fake.take_writes();
        rig.steps(30);
        assert_eq!((rig.fake.take_writes(), rig.mixer.take_released()), (vec![], vec![]));
        assert_eq!(rig.mixer.take_errors(), [""; 0]);
    }

    #[test]
    fn the_reported_mute_is_the_one_of_voicemeeter() {
        // Each strip, bus and cell for itself. A cell that is on is not muted, also if its strip is.
        let muted = |target| match target {
            Target::Line(Line::Strip(i)) => i % 2 == 0,
            Target::Line(Line::Bus(i)) => i % 3 == 0,
            Target::Cell(strip, bus) => (strip + bus) % 3 == 0,
        };
        let rig = Rig::new(|f| {
            for i in 0..8 {
                f.put(&format!("Strip[{i}].Mute"), muted(Target::Line(Line::Strip(i))) as u8 as f32);
                f.put(&format!("Bus[{i}].Mute"), muted(Target::Line(Line::Bus(i))) as u8 as f32);
                for (j, bus) in BUSES.iter().enumerate() {
                    f.put(&format!("Strip[{i}].{bus}"), !muted(Target::Cell(i, j)) as u8 as f32);
                }
            }
        });
        for target in Target::all() {
            assert_eq!(rig.mixer.reported(target), Some(muted(target)), "{target}");
        }
    }

    #[test]
    fn what_was_only_asked_for_is_not_reported() {
        let targets = [Target::Line(Line::Strip(0)), Target::Line(Line::Bus(6)), Target::Cell(0, 5)];
        for (ignored, mute) in [(false, true), (false, false), (true, true), (true, false)] {
            let mut rig = Rig::new(|f| {
                f.put("Strip[0].Mute", !mute as u8 as f32);
                f.put("Bus[6].Mute", !mute as u8 as f32);
                f.put("Strip[0].B1", mute as u8 as f32);
            });
            rig.fake.state().deaf = ignored;
            rig.mixer.set_strip_mute(0, mute);
            rig.mixer.set_bus_mute(6, mute);
            rig.mixer.set_cell(0, 5, if mute { Cell::Muted } else { Cell::On });
            assert_eq!(targets.map(|target| rig.mixer.reported(target)), [Some(!mute); 3]);
            // Written, but not answered yet.
            rig.steps(1);
            assert_eq!(targets.map(|target| rig.mixer.reported(target)), [Some(!mute); 3]);
            rig.steps(1);
            assert_eq!(targets.map(|target| rig.mixer.reported(target)), [Some(mute != ignored); 3]);
        }
    }

    #[test]
    fn nothing_is_reported_without_a_connection() {
        let fake = Arc::new(Fake::potato());
        let mut mixer = Mixer::new(Ok(fake.clone()));
        let all = |mixer: &Mixer| Target::all().map(|target| mixer.reported(target)).collect::<HashSet<_>>();
        assert_eq!(all(&mixer), [None].into(), "before the first report");
        for (online, expected) in [(true, true), (false, false), (true, true)] {
            fake.state().online = online;
            mixer.step(Instant::now());
            assert_eq!(!all(&mixer).contains(&None), expected);
        }
    }
}
