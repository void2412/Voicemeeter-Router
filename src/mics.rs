//! Mic trays as they are saved, what they show, and what a click or "Mute" does. It knows no Windows.
//! The rules: data-model.md of spec 007.

use crate::hotkeys::Target;
use crate::mixer::{Connection, Mixer};
use crate::settings::Settings;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::path::Path;

pub const NUMBERS: RangeInclusive<u16> = 1..=999;
/// Of an overlay, in percent.
pub const SIZES: RangeInclusive<u16> = 60..=300;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mic {
    pub apply_to: Vec<Target>,
    pub live: Look,
    pub muted: Look,
    pub overlay: bool,
    /// In percent.
    pub size: u16,
    /// The top left corner of the overlay, in pixels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<(i32, i32)>,
    pub sounds: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub live_sound: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub muted_sound: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<Device>,
}

impl Default for Mic {
    fn default() -> Self {
        Self {
            apply_to: Vec::new(),
            live: Look::Green,
            muted: Look::Yellow,
            overlay: true,
            size: 100,
            place: None,
            sounds: true,
            live_sound: None,
            muted_sound: None,
            output: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Look {
    Green,
    Yellow,
    White,
    Cyan,
    Lavender,
    Red,
    /// Red, green and blue.
    Own([u8; 3]),
    /// A file in the folder mic-trays.
    Picture(String),
}

impl Look {
    pub const COLOURS: [(Self, &str); 6] = [
        (Self::Green, "green"),
        (Self::Yellow, "yellow"),
        (Self::White, "white"),
        (Self::Cyan, "cyan"),
        (Self::Lavender, "lavender"),
        (Self::Red, "red"),
    ];
}

impl From<Look> for String {
    fn from(look: Look) -> Self {
        match look {
            Look::Own([r, g, b]) => format!("#{r:02x}{g:02x}{b:02x}"),
            Look::Picture(file) => file,
            _ => Look::COLOURS.into_iter().find(|(colour, _)| *colour == look).unwrap().1.into(),
        }
    }
}

impl TryFrom<String> for Look {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        if let Some((colour, _)) = Self::COLOURS.into_iter().find(|(_, name)| *name == text) {
            return Ok(colour);
        }
        let digits = text.strip_prefix('#').filter(|digits| digits.len() == 6);
        if let Some(digits) = digits.filter(|digits| digits.bytes().all(|digit| digit.is_ascii_hexdigit())) {
            return Ok(Self::Own([0, 2, 4].map(|i| u8::from_str_radix(&digits[i..i + 2], 16).unwrap())));
        }
        let wrong = format!("{text:?} is no colour and no name of a .png file");
        is_file(&text, ".png").then_some(Self::Picture(text)).ok_or(wrong)
    }
}

/// Whether it names a file of this kind that can only be in the folder mic-trays.
fn is_file(name: &str, ending: &str) -> bool {
    name.len() > ending.len() && name.ends_with(ending) && !name.contains(['/', '\\', ':'])
}

/// A playback device.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Device {
    pub id: String,
    pub name: String,
}

/// Reads and writes their numbers as `mic-1`.
pub mod names {
    use super::*;
    use serde::{Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(mics: &BTreeMap<u16, Mic>, to: S) -> Result<S::Ok, S::Error> {
        to.collect_map(mics.iter().map(|(number, mic)| (format!("mic-{number}"), mic)))
    }

    pub fn deserialize<'a, D: Deserializer<'a>>(from: D) -> Result<BTreeMap<u16, Mic>, D::Error> {
        let number = |name: &str| NUMBERS.into_iter().find(|number| name == format!("mic-{number}"));
        let mics = BTreeMap::<String, Mic>::deserialize(from)?.into_iter().map(|(name, mic)| match number(&name) {
            Some(number) => Ok((number, mic)),
            None => Err(D::Error::custom(format!("mics.{name:?}: the names are mic-1 to mic-{}", NUMBERS.end()))),
        });
        mics.collect()
    }
}

/// Names the first wrong entry.
pub fn check(mics: &BTreeMap<u16, Mic>) -> Result<(), String> {
    for (number, mic) in mics {
        let twice = mic.apply_to.iter().enumerate().find(|(i, target)| mic.apply_to[..*i].contains(target));
        let sounds = [("live_sound", &mic.live_sound), ("muted_sound", &mic.muted_sound)];
        let sound = sounds.into_iter().find_map(|(entry, file)| {
            let file = file.as_ref().filter(|file| !is_file(file, ".wav"))?;
            Some(format!("{entry} {file:?} is no name of a .wav file"))
        });
        let wrong = if let Some((_, target)) = twice {
            format!("apply_to: {target} is there twice")
        } else if !SIZES.contains(&mic.size) {
            format!("size {} is not between {} and {}", mic.size, SIZES.start(), SIZES.end())
        } else if let Some(sound) = sound {
            sound
        } else {
            continue;
        };
        return Err(format!("mics.mic-{number}: {wrong}"));
    }
    Ok(())
}

/// Changes one mic tray and saves it. Nothing happens if it is gone, and nothing changes if it cannot be saved.
pub fn change(settings: &mut Settings, number: u16, change: impl FnOnce(&mut Mic)) -> Result<(), String> {
    if !settings.mics.contains_key(&number) {
        return Ok(());
    }
    settings.change(|settings| _ = settings.mics.get_mut(&number).map(change))
}

/// Writes a new file into the folder mic-trays, such as `sound-1.wav` with the kind "sound" and the ending "wav". Returns
/// its name. No file there is ever overwritten or deleted.
pub fn keep(_folder: &Path, _kind: &str, _ending: &str, _content: &[u8]) -> Result<String, String> {
    Err("not written yet".into())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Unknown,
    Muted,
    Live,
}

impl State {
    pub fn word(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::Muted => "Muted",
            Self::Live => "Live",
        }
    }
}

impl Mic {
    /// As Voicemeeter reports it.
    pub fn state(&self, mixer: &Mixer) -> State {
        let muted: Option<Vec<bool>> = self.apply_to.iter().map(|target| mixer.reported(*target)).collect();
        match muted.as_deref() {
            None | Some([]) => State::Unknown,
            Some(muted) if muted.iter().all(|muted| *muted) => State::Muted,
            Some(_) => State::Live,
        }
    }
}

/// One that has to be played.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sound {
    /// Of these mic trays.
    pub mics: Vec<u16>,
    pub muted: bool,
    /// In the folder mic-trays. `None`: the built-in one.
    pub file: Option<String>,
    /// The id of a playback device. `None`: where Windows' volume mixer wants it.
    pub output: Option<String>,
}

impl Mic {
    pub fn sound(&self, number: u16, muted: bool) -> Sound {
        let file = if muted { &self.muted_sound } else { &self.live_sound }.clone();
        Sound { mics: vec![number], muted, file, output: self.output.as_ref().map(|device| device.id.clone()) }
    }
}

/// What can mute carries the one it was offered with. With another one it does nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp(u64);

/// What the user wants from a mic tray.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// With what the icon showed.
    Click(State, Stamp),
    /// "Mute", or "Unmute" if false.
    Mute(bool, Stamp),
    /// Whether it is shown.
    Overlay(bool),
    /// In percent.
    Size(u16),
    /// Brings the overlay onto the screen with the mouse.
    Bring,
    ResetPlace,
}

impl Change {
    /// What it changes in the settings.
    pub fn apply(self, mic: &mut Mic) {
        match self {
            Self::Overlay(on) => mic.overlay = on,
            Self::Size(size) => mic.size = size,
            Self::ResetPlace => mic.place = None,
            Self::Click(..) | Self::Mute(..) | Self::Bring => (),
        }
    }
}

/// What is known of the mic trays while the application runs. `mics` are always those of the settings, as they are now.
#[derive(Default)]
pub struct Trays {
    trays: BTreeMap<u16, Tray>,
    /// The number of the last stamp.
    last: u64,
    connected: bool,
}

struct Tray {
    links: Vec<Target>,
    stamp: Stamp,
    /// What the icon shows. `None` if it is not there.
    shown: Option<State>,
    wish: Option<Wish>,
    /// The state that the next sound is compared with: the last one since the connection and the links are there.
    heard: Option<State>,
}

/// What the user has asked for last.
struct Wish {
    mute: bool,
    /// Only then the next click turns it around.
    by_click: bool,
    /// How often changes of each target had been asked for after it.
    asked: Vec<u64>,
    /// Voicemeeter has reported it once.
    carried_out: bool,
}

impl Trays {
    /// Call after every step of the mixer. Returns what Voicemeeter did not carry out, each once: the number of the mic
    /// tray, and whether it was to be muted.
    pub fn step(&mut self, mics: &BTreeMap<u16, Mic>, mixer: &Mixer) -> Vec<(u16, bool)> {
        let connected = mixer.connection() == Connection::Connected;
        if std::mem::replace(&mut self.connected, connected) && !connected {
            self.trays.values_mut().for_each(|tray| tray.links.clear());
        }
        self.trays.retain(|number, _| mics.contains_key(number));
        for (number, mic) in mics {
            let tray = self.trays.get(number);
            if tray.is_none_or(|tray| tray.links != mic.apply_to) {
                self.last += 1;
                let shown = tray.and_then(|tray| tray.shown);
                let new = Tray { links: mic.apply_to.clone(), stamp: Stamp(self.last), shown, wish: None, heard: None };
                self.trays.insert(*number, new);
            }
        }
        let trays = self.trays.iter_mut();
        trays.filter_map(|(number, tray)| tray.follow_wish(mixer).map(|mute| (*number, mute))).collect()
    }

    /// Call after `step`, when everything that this step asks for was asked for. Each sound is to be played once.
    pub fn sounds(&mut self, mics: &BTreeMap<u16, Mic>, mixer: &Mixer) -> Vec<Sound> {
        let mut sounds: Vec<Sound> = Vec::new();
        for (number, tray) in &mut self.trays {
            let Some(mic) = mics.get(number) else { continue };
            let state = mic.state(mixer);
            if state == State::Unknown || tray.heard == Some(state) {
                continue;
            }
            // Such as the mute of "Push to talk" when Voicemeeter connects: it belongs to the beginning.
            if tray.heard.is_none() && mic.apply_to.iter().any(|target| mixer.is_changing_mute(*target)) {
                continue;
            }
            if tray.heard.replace(state).is_none() || !mic.sounds {
                continue;
            }
            let new = mic.sound(*number, state == State::Muted);
            let same = |one: &&mut Sound| (one.muted, &one.file, &one.output) == (new.muted, &new.file, &new.output);
            match sounds.iter_mut().find(same) {
                Some(one) => one.mics.push(*number),
                None => sounds.push(new),
            }
        }
        sounds
    }

    /// `None` if there is no such mic tray.
    pub fn stamp(&self, number: u16) -> Option<Stamp> {
        self.trays.get(&number).map(|tray| tray.stamp)
    }

    /// Windows has taken this picture for the icon. `None`: the icon is not there.
    pub fn shown(&mut self, number: u16, state: Option<State>) {
        if let Some(tray) = self.trays.get_mut(&number) {
            tray.shown = state;
        }
    }

    /// Returns whether it was carried out, and not dropped because it was meant for something else.
    pub fn act(&mut self, number: u16, change: Change, mics: &BTreeMap<u16, Mic>, mixer: &mut Mixer) -> bool {
        let (Some(mic), Some(tray)) = (mics.get(&number), self.trays.get_mut(&number)) else { return false };
        let (Change::Click(_, stamp) | Change::Mute(_, stamp)) = change else { return false };
        if stamp != tray.stamp || tray.links != mic.apply_to || mic.state(mixer) == State::Unknown {
            return false;
        }
        let clicked = tray.wish.as_ref().filter(|wish| wish.by_click && wish.asked == tray.asked(mixer));
        let mute = match change {
            Change::Mute(mute, _) => mute,
            Change::Click(shown, _) if shown != State::Unknown => {
                clicked.map_or(shown == State::Live, |wish| !wish.mute)
            }
            _ => return false,
        };
        tray.links.iter().for_each(|target| mixer.set_mute(*target, mute));
        let by_click = matches!(change, Change::Click(..));
        tray.wish = Some(Wish { mute, by_click, asked: tray.asked(mixer), carried_out: false });
        true
    }
}

impl Tray {
    fn asked(&self, mixer: &Mixer) -> Vec<u64> {
        self.links.iter().map(|target| mixer.times_asked(*target)).collect()
    }

    /// Ends the wish when it is over. Returns it if Voicemeeter did not carry it out.
    fn follow_wish(&mut self, mixer: &Mixer) -> Option<bool> {
        let asked = self.asked(mixer);
        let wish = self.wish.as_mut()?;
        if wish.asked == asked {
            if self.links.iter().any(|target| mixer.is_changing_mute(*target)) {
                return None;
            }
            if self.links.iter().all(|target| mixer.reported(*target) == Some(wish.mute)) {
                wish.carried_out = true;
                // Until the icon shows it, another click still means the old picture.
                let wanted = if wish.mute { State::Muted } else { State::Live };
                if self.shown.is_some_and(|shown| shown != wanted) {
                    return None;
                }
            }
        }
        let wish = self.wish.take()?;
        (wish.asked == asked && !wish.carried_out).then_some(wish.mute)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mixer::{Cell, Connection, Line};
    use crate::remote::fake::Fake;
    use State::*;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    const MIC: Target = Target::Line(Line::Strip(0));
    const GAME: Target = Target::Line(Line::Strip(6));
    const STREAM: Target = Target::Line(Line::Bus(6));
    const CELL: Target = Target::Cell(0, 5);
    const ALL: [Target; 3] = [MIC, STREAM, CELL];
    /// Enough for Voicemeeter to confirm something, or to ignore it twice.
    const SETTLED: usize = 60;

    fn mic(apply_to: &[Target]) -> Mic {
        Mic {
            apply_to: apply_to.into(),
            live: Look::Green,
            muted: Look::Yellow,
            overlay: true,
            size: 100,
            place: None,
            sounds: true,
            live_sound: None,
            muted_sound: None,
            output: None,
        }
    }

    /// Every way in which some of `ALL` are muted.
    fn mixtures() -> impl Iterator<Item = [bool; 3]> {
        (0..8).map(|bits| [0, 1, 2].map(|i| bits >> i & 1 == 1))
    }

    /// Mic trays from number 1 on, with a Voicemeeter of their own.
    struct Rig {
        fake: Arc<Fake>,
        mixer: Mixer,
        mics: BTreeMap<u16, Mic>,
        trays: Trays,
        /// What the icons show. They get a new picture only from `draw`.
        icons: BTreeMap<u16, State>,
        notices: Vec<(u16, bool)>,
        sounds: Vec<Sound>,
        now: Instant,
    }

    impl Rig {
        /// Connected, with a picture on each icon. `muted` is for `ALL`.
        fn new(mics: &[&[Target]], muted: [bool; 3]) -> Self {
            let mut rig = Self::without_icons(mics, muted);
            rig.draw();
            rig
        }

        fn without_icons(mics: &[&[Target]], muted: [bool; 3]) -> Self {
            let fake = Arc::new(Fake::potato());
            let mut rig = Self {
                mixer: Mixer::new(Ok(fake.clone())),
                fake,
                mics: (1..).zip(mics.iter().map(|apply_to| mic(apply_to))).collect(),
                trays: Trays::default(),
                icons: BTreeMap::new(),
                notices: Vec::new(),
                sounds: Vec::new(),
                now: Instant::now(),
            };
            rig.put(muted);
            rig.steps(1);
            assert_eq!(rig.mixer.connection(), Connection::Connected);
            rig
        }

        /// Another beginning for the same mic trays, after everything was carried out. Cheaper than a new `Rig`.
        fn start(&mut self, muted: [bool; 3]) {
            self.draw();
            self.steps(1);
            self.put(muted);
            self.steps(1);
            self.draw();
        }

        fn steps(&mut self, count: usize) {
            for _ in 0..count {
                self.now += Duration::from_millis(20);
                self.fake.tick(20);
                self.mixer.step(self.now);
                self.notices.extend(self.trays.step(&self.mics, &self.mixer));
                self.sounds.extend(self.trays.sounds(&self.mics, &self.mixer));
            }
        }

        /// Changed in Voicemeeter itself.
        fn put(&self, muted: [bool; 3]) {
            self.fake.put("Strip[0].Mute", muted[0] as u8 as f32);
            self.fake.put("Bus[6].Mute", muted[1] as u8 as f32);
            self.fake.put("Strip[0].B1", !muted[2] as u8 as f32);
        }

        /// Asked for by a hotkey or on a page.
        fn ask(&mut self, target: Target, mute: bool) {
            match target {
                Target::Line(Line::Strip(strip)) => self.mixer.set_strip_mute(strip, mute),
                Target::Line(Line::Bus(bus)) => self.mixer.set_bus_mute(bus, mute),
                Target::Cell(strip, bus) => self.mixer.set_cell(strip, bus, if mute { Cell::Muted } else { Cell::On }),
            }
        }

        /// Windows takes the present picture for every icon.
        fn draw(&mut self) {
            for (number, mic) in &self.mics {
                let state = mic.state(&self.mixer);
                self.icons.insert(*number, state);
                self.trays.shown(*number, Some(state));
            }
        }

        fn stamp(&self, number: u16) -> Stamp {
            self.trays.stamp(number).unwrap()
        }

        fn act(&mut self, number: u16, change: Change) {
            self.trays.act(number, change, &self.mics, &mut self.mixer);
        }

        fn click(&mut self, number: u16) {
            self.act(number, Change::Click(self.icons[&number], self.stamp(number)));
        }

        fn mute(&mut self, number: u16, mute: bool) {
            self.act(number, Change::Mute(mute, self.stamp(number)));
        }

        /// What Voicemeeter has for `ALL` after everything was carried out.
        #[track_caller]
        fn expect(&mut self, muted: [bool; 3], case: &str) {
            self.steps(SETTLED);
            let is_on = |parameter| self.fake.number(parameter) != 0.0;
            assert_eq!([is_on("Strip[0].Mute"), is_on("Bus[6].Mute"), !is_on("Strip[0].B1")], muted, "{case}");
        }
    }

    #[test]
    fn a_stamp_ends_with_the_links_and_with_the_connection() {
        let mut rig = Rig::without_icons(&[&[MIC], &[STREAM]], [false; 3]);
        let (first, other) = (rig.stamp(1), rig.stamp(2));
        assert_eq!(rig.trays.stamp(3), None);
        // Nothing else ends it.
        rig.mics.get_mut(&1).unwrap().size = 150;
        rig.put([true; 3]);
        rig.steps(2);
        assert_eq!((rig.stamp(1), rig.stamp(2)), (first, other));

        rig.mics.get_mut(&1).unwrap().apply_to.push(CELL);
        rig.steps(1);
        assert_eq!(rig.stamp(2), other, "its links are the same");
        let mut stamps = vec![first, rig.stamp(1)];
        for _ in 0..2 {
            rig.fake.state().online = false;
            rig.steps(1);
            rig.fake.state().online = true;
            rig.steps(1);
            stamps.push(rig.stamp(1));
            assert_ne!(rig.stamp(2), other);
        }
        for (i, stamp) in stamps.iter().enumerate() {
            assert!(!stamps[..i].contains(stamp), "{stamps:?}");
        }
    }

    #[test]
    fn it_is_muted_only_if_all_it_is_linked_to_is() {
        let before = Mixer::new(Ok(Arc::new(Fake::potato())));
        assert_eq!(mic(&ALL).state(&before), Unknown, "nothing is reported yet");
        let mut rig = Rig::without_icons(&[&ALL], [false; 3]);
        for muted in mixtures() {
            rig.put(muted);
            rig.steps(1);
            let expected = if muted == [true; 3] { Muted } else { Live };
            assert_eq!(rig.mics[&1].state(&rig.mixer), expected, "{muted:?}");
        }
        rig.fake.state().online = false;
        rig.steps(1);
        assert_eq!(rig.mics[&1].state(&rig.mixer), Unknown, "not connected");
    }

    #[test]
    fn a_click_mutes_all_unless_all_are_muted() {
        let mut rig = Rig::new(&[&ALL], [false; 3]);
        for muted in mixtures() {
            rig.start(muted);
            let mutes = muted != [true; 3];
            rig.click(1);
            rig.expect([mutes; 3], &format!("one click, {muted:?}"));
            rig.draw();
            // So two clicks open all of a mixed group.
            rig.click(1);
            rig.expect([!mutes; 3], &format!("two clicks, {muted:?}"));
            assert_eq!(rig.notices, []);
        }
    }

    #[test]
    fn each_of_several_quick_clicks_counts() {
        let mut rig = Rig::new(&[&ALL], [false; 3]);
        for muted in mixtures() {
            // In the same step, before the answer, and between the answer and the new picture.
            for (gap, clicks) in [(0, 2), (0, 3), (1, 2), (1, 3), (2, 2), (2, 3)] {
                rig.start(muted);
                let first = muted != [true; 3];
                for _ in 0..clicks {
                    rig.click(1);
                    rig.steps(gap);
                }
                let case = format!("{clicks} clicks, {gap} steps after each, {muted:?}");
                rig.expect([first == (clicks % 2 == 1); 3], &case);
                assert_eq!(rig.notices, [], "{case}");
            }
        }
    }

    #[test]
    fn a_click_does_what_the_icon_shows_whatever_others_have_asked_for() {
        let mut rig = Rig::new(&[&ALL, &ALL], [false; 3]);
        for mute in [true, false] {
            // In the same step, before the answer, and between the answer and the new picture.
            for (by_tray, gap) in [false, true].into_iter().flat_map(|by_tray| [0, 1, 2].map(|gap| (by_tray, gap))) {
                rig.start([!mute; 3]);
                if by_tray {
                    rig.click(2);
                } else {
                    ALL.into_iter().for_each(|target| rig.ask(target, mute));
                }
                rig.steps(gap);
                rig.click(1);
                rig.expect([mute; 3], &format!("another mic tray: {by_tray}, {gap} steps later"));
            }
        }
    }

    #[test]
    fn only_a_click_turns_the_next_click_around() {
        for mute in [true, false] {
            let mut rig = Rig::new(&[&ALL], [!mute; 3]);
            rig.mute(1, mute);
            rig.click(1);
            rig.expect([mute; 3], "after the menu");
            // The choice in the menu takes the place of the click before it.
            let mut rig = Rig::new(&[&ALL], [!mute; 3]);
            rig.click(1);
            rig.mute(1, mute);
            rig.click(1);
            rig.expect([mute; 3], "after a click and the menu");
        }
    }

    #[test]
    fn a_change_by_others_ends_the_wish_of_a_click_even_if_it_was_changed_back() {
        let mut rig = Rig::new(&[&ALL], [false; 3]);
        for target in ALL {
            for asked in [&[false][..], &[false, true]] {
                for gap in [0, 1] {
                    rig.start([false; 3]);
                    rig.click(1);
                    asked.iter().for_each(|mute| rig.ask(target, *mute));
                    rig.steps(gap);
                    rig.click(1);
                    rig.expect([true; 3], &format!("{target}: {asked:?}, {gap} steps later"));
                }
            }
        }
    }

    #[test]
    fn mute_never_unmutes_and_unmute_never_mutes() {
        let mut rig = Rig::new(&[&ALL], [false; 3]);
        for mute in [true, false] {
            for muted in mixtures() {
                rig.start([!mute; 3]);
                // The state changes while the menu is open.
                rig.put(muted);
                rig.steps(1);
                rig.mute(1, mute);
                rig.expect([mute; 3], &format!("{muted:?}"));
                assert_eq!(rig.notices, []);
            }
        }
    }

    #[test]
    fn nothing_is_changed_while_the_state_is_unknown() {
        let mut rig = Rig::new(&[&ALL], [false, true, false]);
        let stamp = rig.stamp(1);
        // The icon has not got its picture yet.
        rig.act(1, Change::Click(Unknown, stamp));
        rig.expect([false, true, false], "the icon shows a question mark");
        rig.fake.state().online = false;
        rig.steps(1);
        let stamp = rig.stamp(1);
        for change in [Change::Click(Live, stamp), Change::Click(Muted, stamp)]
            .into_iter()
            .chain([true, false].map(|mute| Change::Mute(mute, stamp)))
        {
            rig.act(1, change);
            rig.steps(1);
        }
        rig.fake.state().online = true;
        rig.expect([false, true, false], "also not later");
        assert_eq!((rig.fake.take_writes(), rig.notices), (vec![], vec![]));
    }

    #[test]
    fn what_was_offered_before_other_links_or_another_connection_does_nothing() {
        type Event = fn(&mut Rig);
        let events: [(&str, Event); 3] = [
            ("links, in the same step", |rig| rig.mics.get_mut(&1).unwrap().apply_to = ALL.into()),
            ("links", |rig| {
                rig.mics.get_mut(&1).unwrap().apply_to = ALL.into();
                rig.steps(1);
            }),
            ("connection", |rig| {
                rig.fake.state().online = false;
                rig.steps(1);
                rig.fake.state().online = true;
                rig.steps(1);
            }),
        ];
        for (name, event) in events {
            for old in [|stamp| Change::Click(Muted, stamp), |stamp| Change::Mute(false, stamp)] {
                let mut rig = Rig::new(&[&[MIC]], [true; 3]);
                let change = old(rig.stamp(1));
                event(&mut rig);
                rig.act(1, change);
                rig.expect([true; 3], &format!("{name}: {change:?}"));
                // A new one works.
                let linked = rig.mics[&1].apply_to.len() == 3;
                rig.act(1, old(rig.stamp(1)));
                rig.expect([false, !linked, !linked], &format!("{name}: new"));
            }
        }
    }

    #[test]
    fn what_was_meant_for_a_deleted_one_reaches_no_other() {
        let mut rig = Rig::new(&[&[MIC]], [true; 3]);
        let stamp = rig.stamp(1);
        for gap in [0, 1] {
            rig.mics = BTreeMap::from([(2, mic(&ALL))]);
            rig.steps(gap);
            rig.act(1, Change::Click(Muted, stamp));
            rig.act(1, Change::Mute(false, stamp));
            rig.expect([true; 3], "deleted");
        }
        rig.mute(2, false);
        rig.expect([false; 3], "the other one works");
    }

    #[test]
    fn a_change_that_voicemeeter_ignores_is_told_once() {
        for mute in [true, false] {
            for by_click in [true, false] {
                let mut rig = Rig::new(&[&[GAME], &ALL], [!mute; 3]);
                rig.fake.state().ignore.insert("Strip[0].B1".into());
                if by_click {
                    rig.click(2)
                } else {
                    rig.mute(2, mute)
                }
                // Not while the mixer still tries.
                let mut steps = 0;
                loop {
                    rig.steps(1);
                    if !rig.mixer.take_errors().is_empty() {
                        break;
                    }
                    assert_eq!(rig.notices, []);
                    steps += 1;
                    assert!(steps < SETTLED, "the mixer does not give up");
                }
                rig.expect([mute, mute, !mute], "the others are carried out");
                assert_eq!(rig.notices, [(2, mute)]);
                // The wish is over, so the next click is the first one again.
                rig.fake.state().ignore.clear();
                rig.draw();
                let mutes = rig.icons[&2] == Live;
                rig.click(2);
                rig.expect([mutes; 3], "the next click");
                assert_eq!(rig.notices.len(), 1);
            }
        }
    }

    #[test]
    fn what_voicemeeter_has_reported_once_was_carried_out() {
        let mut rig = Rig::new(&[&ALL], [false; 3]);
        rig.click(1);
        rig.steps(2);
        assert_eq!(rig.mics[&1].state(&rig.mixer), Muted);
        // Opened again in Voicemeeter, before the icon has got a new picture.
        rig.put([false, true, true]);
        rig.steps(1);
        rig.click(1);
        rig.expect([true; 3], "the wish is over");
        assert_eq!(rig.notices, []);
    }

    #[test]
    fn a_wish_that_something_else_has_ended_is_not_told() {
        type Event = fn(&mut Rig);
        let events: [(&str, Event); 5] = [
            ("another change", |rig| rig.ask(MIC, false)),
            ("another mic tray", |rig| rig.mute(2, false)),
            ("links", |rig| rig.mics.get_mut(&1).unwrap().apply_to = vec![STREAM]),
            ("deleted", |rig| _ = rig.mics.remove(&1)),
            ("connection", |rig| {
                rig.fake.state().online = false;
                rig.steps(1);
                rig.fake.state().online = true;
            }),
        ];
        for (name, event) in events {
            let mut rig = Rig::new(&[&[MIC], &[MIC]], [false; 3]);
            rig.fake.state().ignore.insert("Strip[0].Mute".into());
            rig.click(1);
            rig.steps(1);
            event(&mut rig);
            rig.steps(SETTLED);
            assert_eq!(rig.notices, [], "{name}");
        }
    }

    /// Those since the last time: the mic trays and whether it was the one for muted.
    fn heard(rig: &mut Rig) -> Vec<(Vec<u16>, bool)> {
        rig.sounds.drain(..).map(|sound| (sound.mics, sound.muted)).collect()
    }

    #[test]
    fn each_change_is_heard_once_whoever_made_it() {
        let mut rig = Rig::new(&[&ALL], [false; 3]);
        rig.steps(SETTLED);
        assert_eq!(heard(&mut rig), [], "the start is silent");
        // In Voicemeeter. It is live until all are muted.
        rig.put([true, true, false]);
        rig.steps(SETTLED);
        assert_eq!(heard(&mut rig), []);
        rig.put([true; 3]);
        rig.steps(SETTLED);
        assert_eq!(heard(&mut rig), [(vec![1], true)]);
        rig.ask(STREAM, false);
        assert_eq!(heard(&mut rig), [], "only asked for");
        rig.steps(SETTLED);
        assert_eq!(heard(&mut rig), [(vec![1], false)]);
        rig.draw();
        rig.click(1);
        rig.steps(SETTLED);
        assert_eq!(heard(&mut rig), [(vec![1], true)]);
        // Ignored by Voicemeeter.
        rig.fake.state().ignore.insert("Strip[0].Mute".into());
        rig.ask(MIC, false);
        rig.steps(SETTLED);
        assert_eq!(heard(&mut rig), []);
    }

    #[test]
    fn the_beginning_is_silent() {
        // Push to talk mutes in the step in which Voicemeeter connects, and is pressed 400 ms later.
        let mut rig = Rig::new(&[&[MIC]], [true, false, false]);
        rig.fake.state().online = false;
        rig.steps(SETTLED);
        rig.put([false; 3]);
        rig.fake.state().online = true;
        while rig.mixer.connection() != Connection::Connected {
            rig.now += Duration::from_millis(20);
            rig.mixer.step(rig.now);
        }
        rig.trays.step(&rig.mics, &rig.mixer);
        rig.ask(MIC, true);
        assert_eq!(rig.trays.sounds(&rig.mics, &rig.mixer), []);
        rig.steps(20);
        assert_eq!(rig.mics[&1].state(&rig.mixer), Muted);
        assert_eq!(heard(&mut rig), []);
        rig.ask(MIC, false);
        rig.steps(SETTLED);
        assert_eq!(heard(&mut rig), [(vec![1], false)]);

        // Changed while Voicemeeter was away.
        rig.fake.state().online = false;
        rig.steps(SETTLED);
        rig.put([true; 3]);
        rig.fake.state().online = true;
        rig.steps(SETTLED * 3);
        assert_eq!((rig.mixer.connection(), rig.mics[&1].state(&rig.mixer)), (Connection::Connected, Muted));
        assert_eq!(heard(&mut rig), []);
        // Other links, with another state.
        rig.put([true, false, false]);
        rig.mics.get_mut(&1).unwrap().apply_to = vec![STREAM];
        rig.steps(SETTLED);
        rig.mics.get_mut(&1).unwrap().apply_to = vec![MIC];
        rig.steps(SETTLED);
        assert_eq!(heard(&mut rig), []);
        // Switched on later.
        rig.mics.get_mut(&1).unwrap().sounds = false;
        rig.put([false; 3]);
        rig.steps(SETTLED);
        rig.mics.get_mut(&1).unwrap().sounds = true;
        rig.steps(SETTLED);
        assert_eq!(heard(&mut rig), []);
        rig.put([true; 3]);
        rig.steps(SETTLED);
        assert_eq!(heard(&mut rig), [(vec![1], true)]);
    }

    #[test]
    fn what_changes_together_is_heard_once() {
        let mut rig = Rig::new(&[&[MIC], &[STREAM], &[MIC], &[MIC]], [false; 3]);
        let speakers = Device { id: "a".into(), name: "Speakers".into() };
        rig.mics.get_mut(&3).unwrap().output = Some(speakers);
        rig.mics.get_mut(&4).unwrap().muted_sound = Some("sound-1.wav".into());
        rig.steps(SETTLED);
        rig.put([true, true, false]);
        rig.steps(SETTLED);
        let sound = |mics: &[u16], file: Option<&str>, output: Option<&str>| {
            let (file, output) = (file.map(str::to_owned), output.map(str::to_owned));
            Sound { mics: mics.into(), muted: true, file, output }
        };
        let expected =
            [sound(&[1, 2], None, None), sound(&[3], None, Some("a")), sound(&[4], Some("sound-1.wav"), None)];
        assert_eq!(std::mem::take(&mut rig.sounds), expected);
        // 90 ms apart.
        rig.mics.retain(|number, _| *number < 3);
        rig.put([false, true, false]);
        rig.steps(4);
        rig.put([false; 3]);
        rig.steps(SETTLED);
        assert_eq!(heard(&mut rig), [(vec![1], false), (vec![2], false)]);
    }

    #[test]
    fn a_thousand_changes_have_a_thousand_sounds() {
        let mut rig = Rig::new(&[&[MIC, STREAM]], [false; 3]);
        rig.steps(SETTLED);
        let mut random = 1_u32;
        let mut changes = 0;
        while changes < 1000 {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let (target, mute, by) =
                ([MIC, STREAM][(random >> 30) as usize & 1], random >> 29 & 1 == 1, random >> 28 & 1);
            let before = rig.mics[&1].state(&rig.mixer);
            if by == 0 {
                rig.ask(target, mute);
            } else {
                let parameter = if target == MIC { "Strip[0].Mute" } else { "Bus[6].Mute" };
                rig.fake.put(parameter, mute as u8 as f32);
            }
            rig.steps(5);
            let after = rig.mics[&1].state(&rig.mixer);
            let expected = if before == after { vec![] } else { vec![(vec![1], after == Muted)] };
            assert_eq!(heard(&mut rig), expected, "change {changes}");
            changes += (before != after) as usize;
        }
    }
}
