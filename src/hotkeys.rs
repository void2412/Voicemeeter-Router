//! Hotkeys as they are saved, and what a press and a release do. It knows neither Windows nor Voicemeeter.
//! The rules: data-model.md of spec 006.

use crate::app::Page;
use crate::keys::Key;
use crate::mixer::Line;
use crate::settings::entry;
use serde::{Deserialize, Serialize};
use std::fmt;

pub const MAX_KEYS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    ToggleMute,
    PushToMute,
    PushToTalk,
    OpenMixer,
    OpenAudioFlow,
}

impl Action {
    pub const ALL: [Self; 5] =
        [Self::ToggleMute, Self::PushToMute, Self::PushToTalk, Self::OpenMixer, Self::OpenAudioFlow];

    pub fn title(self) -> &'static str {
        match self {
            Self::ToggleMute => "Toggle mute",
            Self::PushToMute => "Push to mute",
            Self::PushToTalk => "Push to talk",
            Self::OpenMixer => "Open Mixer page",
            Self::OpenAudioFlow => "Open Audio Flow page",
        }
    }

    /// The page it opens. The others mute something.
    pub fn page(self) -> Option<Page> {
        match self {
            Self::OpenMixer => Some(Page::Mixer),
            Self::OpenAudioFlow => Some(Page::AudioFlow),
            _ => None,
        }
    }
}

/// Something that can be muted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Target {
    Line(Line),
    /// A strip in a bus.
    Cell(usize, usize),
}

impl Target {
    pub fn all() -> impl Iterator<Item = Self> {
        let cells = (0..64).map(|i| Self::Cell(i / 8, i % 8));
        Line::all().map(Self::Line).chain(cells)
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Line(line) => f.write_str(&entry(*line)),
            Self::Cell(strip, bus) => write!(f, "{}/{}", entry(Line::Strip(*strip)), entry(Line::Bus(*bus))),
        }
    }
}

impl From<Target> for String {
    fn from(target: Target) -> Self {
        target.to_string()
    }
}

impl TryFrom<String> for Target {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        Self::all().find(|target| target.to_string() == text).ok_or_else(|| format!("there is no {text:?}"))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hotkey {
    pub action: Action,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<Key>,
    /// Empty if the action opens a page.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub apply_to: Vec<Target>,
}

impl Hotkey {
    /// Only these act.
    pub fn is_complete(&self) -> bool {
        !self.keys.is_empty() && (self.action.page().is_some() || !self.apply_to.is_empty())
    }

    fn has_all_keys_of(&self, other: &Self) -> bool {
        other.keys.iter().all(|key| self.keys.contains(key))
    }

    fn has_same_keys(&self, other: &Self) -> bool {
        self.keys.len() == other.keys.len() && self.has_all_keys_of(other)
    }
}

/// Names the first wrong hotkey.
pub fn check(hotkeys: &[Hotkey]) -> Result<(), String> {
    fn twice<T: PartialEq + ToString>(items: &[T]) -> Option<String> {
        let (_, item) = items.iter().enumerate().find(|(i, item)| items[..*i].contains(item))?;
        Some(format!("{} is there twice", item.to_string()))
    }
    for (i, hotkey) in hotkeys.iter().enumerate() {
        let wrong = if hotkey.keys.len() > MAX_KEYS {
            Some(format!("more than {MAX_KEYS} keys"))
        } else if hotkey.action.page().is_some() && !hotkey.apply_to.is_empty() {
            Some("opening a page needs no apply_to".into())
        } else {
            twice(&hotkey.keys).or_else(|| twice(&hotkey.apply_to))
        };
        if let Some(wrong) = wrong {
            return Err(format!("hotkeys, number {}: {wrong}", i + 1));
        }
    }
    Ok(())
}

/// What the user should know about a hotkey of the list.
pub fn notes(hotkeys: &[Hotkey], i: usize) -> Vec<&'static str> {
    let hotkey = &hotkeys[i];
    if hotkey.keys.is_empty() {
        return Vec::new();
    }
    let shared = hotkeys.iter().enumerate().any(|(other, one)| other != i && one.has_same_keys(hotkey));
    let mut others = hotkey.keys.iter().filter(|key| !key.is_shift()).peekable();
    let writes = others.peek().is_some() && others.all(|key| key.writes());
    let notes = [(shared, "Same keys as another hotkey."), (writes, "Also acts while you write.")];
    notes.into_iter().filter(|(applies, _)| *applies).map(|(_, note)| note).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Mute(Target, bool),
    Show(Page),
}

/// What is held right now. Everything returns what has to be done, in this order.
#[derive(Default)]
pub struct State {
    /// The complete ones.
    hotkeys: Vec<Hotkey>,
    /// Their keys that are down.
    held: Vec<Key>,
    /// Their keys that were down when the list changed. They count after their release.
    early: Vec<Key>,
    /// Up only as a guess, so the next press may be the same one, seen again.
    guessed: Vec<Key>,
    /// The hotkeys that have begun and are not released, by their place in `hotkeys`.
    active: Vec<usize>,
    /// What "Push to mute" has muted and opens again.
    silenced: Vec<Target>,
    /// The user is choosing keys, so nothing begins.
    choosing: bool,
}

impl State {
    /// The keys to watch.
    pub fn keys(&self) -> Vec<Key> {
        let mut keys: Vec<_> = self.hotkeys.iter().flat_map(|hotkey| hotkey.keys.iter().copied()).collect();
        keys.sort();
        keys.dedup();
        keys
    }

    /// Takes over the hotkeys of the settings. `None` if nothing has changed.
    pub fn change(&mut self, hotkeys: &[Hotkey]) -> Option<Vec<Command>> {
        let complete = || hotkeys.iter().filter(|hotkey| hotkey.is_complete());
        if complete().eq(&self.hotkeys) {
            return None;
        }
        let mut commands = self.let_go();
        let before = self.talk_targets();
        self.hotkeys = complete().cloned().collect();
        let keys = self.keys();
        self.early.append(&mut self.held);
        self.early.retain(|key| keys.contains(key));
        let new = self.talk_targets().into_iter().filter(|target| !before.contains(target));
        commands.extend(new.map(|target| Command::Mute(target, true)));
        Some(commands)
    }

    /// Voicemeeter is there, or there again. What was held before that is forgotten, because nothing was muted for it.
    pub fn connected(&mut self) -> Vec<Command> {
        self.active.clear();
        self.silenced.clear();
        self.talk_targets().into_iter().map(|target| Command::Mute(target, true)).collect()
    }

    /// The user has decided about these, so "Push to mute" does not open them on release.
    pub fn forget(&mut self, targets: &[Target]) {
        self.silenced.retain(|target| !targets.contains(target));
    }

    /// While the user chooses keys, no hotkey acts.
    pub fn choose(&mut self, on: bool) -> Vec<Command> {
        self.choosing = on;
        if on { self.let_go() } else { Vec::new() }
    }

    pub fn press(&mut self, key: Key, is_muted: impl Fn(Target) -> bool) -> Vec<Command> {
        let is_known = self.hotkeys.iter().any(|hotkey| hotkey.keys.contains(&key));
        if !is_known || self.held.contains(&key) || self.early.contains(&key) {
            return Vec::new();
        }
        self.held.push(key);
        if self.choosing {
            return Vec::new();
        }
        let held: Vec<usize> = (0..self.hotkeys.len())
            .filter(|i| self.hotkeys[*i].keys.iter().all(|key| self.held.contains(key)))
            .collect();
        let is_part = |i: usize| {
            let longer = |j: &usize| self.hotkeys[*j].keys.len() > self.hotkeys[i].keys.len();
            held.iter().filter(|j| longer(j)).any(|j| self.hotkeys[*j].has_all_keys_of(&self.hotkeys[i]))
        };
        let over: Vec<_> = self.active.iter().copied().filter(|i| is_part(*i)).collect();
        let new: Vec<_> =
            held.iter().copied().filter(|i| self.hotkeys[*i].keys.contains(&key) && !is_part(*i)).collect();
        let mut commands = Vec::new();
        for i in over {
            self.end(i, true, &mut commands);
        }
        for i in new {
            self.begin(i, &is_muted, &mut commands);
        }
        commands
    }

    /// `guessed`: Windows says that the key is up, but has not reported its release. The user may still hold it.
    pub fn release(&mut self, key: Key, guessed: bool) -> Vec<Command> {
        self.held.retain(|held| *held != key);
        self.early.retain(|early| *early != key);
        self.guessed.retain(|other| *other != key);
        if guessed {
            self.guessed.push(key);
        }
        let over: Vec<_> = self.active.iter().copied().filter(|i| self.hotkeys[*i].keys.contains(&key)).collect();
        let mut commands = Vec::new();
        over.into_iter().for_each(|i| self.end(i, !guessed, &mut commands));
        commands
    }

    /// Ends all hotkeys without unmuting anything. Their keys stay held, so that they begin nothing again.
    pub fn let_go(&mut self) -> Vec<Command> {
        let mut commands = Vec::new();
        self.active.clone().into_iter().for_each(|i| self.end(i, false, &mut commands));
        commands
    }

    fn begin(&mut self, i: usize, is_muted: &impl Fn(Target) -> bool, commands: &mut Vec<Command>) {
        self.active.push(i);
        let Hotkey { action, apply_to, keys } = self.hotkeys[i].clone();
        // Another hotkey with the same keys may have changed it just now.
        let asked = commands.clone();
        let is_muted = |target: &Target| {
            let last = asked.iter().rev().find_map(|command| match command {
                Command::Mute(other, mute) if other == target => Some(*mute),
                _ => None,
            });
            last.unwrap_or_else(|| is_muted(*target))
        };
        match action {
            Action::ToggleMute => {
                let mute = !apply_to.iter().all(is_muted);
                // A second time in one hold could undo the first and open a microphone.
                if !mute && keys.iter().any(|key| self.guessed.contains(key)) {
                    return;
                }
                self.forget(&apply_to);
                commands.extend(apply_to.into_iter().map(|target| Command::Mute(target, mute)));
            }
            Action::PushToMute => {
                for target in apply_to.into_iter().filter(|target| !is_muted(target)) {
                    if !self.silenced.contains(&target) {
                        self.silenced.push(target);
                    }
                    commands.push(Command::Mute(target, true));
                }
            }
            Action::PushToTalk => commands.extend(apply_to.into_iter().map(|target| Command::Mute(target, false))),
            Action::OpenMixer | Action::OpenAudioFlow => commands.extend(action.page().map(Command::Show)),
        }
    }

    /// `released`: Windows has reported it. Otherwise nothing may be unmuted.
    fn end(&mut self, i: usize, released: bool, commands: &mut Vec<Command>) {
        self.active.retain(|active| *active != i);
        let Hotkey { action, apply_to, .. } = self.hotkeys[i].clone();
        for target in apply_to {
            let held = |action| self.active.iter().any(|i| self.hotkeys[*i].mutes(action, target));
            let talks = held(Action::PushToTalk);
            match action {
                Action::PushToTalk if !talks => commands.push(Command::Mute(target, true)),
                Action::PushToMute if self.silenced.contains(&target) && !held(Action::PushToMute) => {
                    self.silenced.retain(|silenced| *silenced != target);
                    if released && (talks || !self.talk_targets().contains(&target)) {
                        commands.push(Command::Mute(target, false));
                    }
                }
                _ => (),
            }
        }
    }

    /// Everything that "Push to talk" keeps muted, each once.
    fn talk_targets(&self) -> Vec<Target> {
        let talk = |target: &Target| self.hotkeys.iter().any(|hotkey| hotkey.mutes(Action::PushToTalk, *target));
        Target::all().filter(talk).collect()
    }
}

impl Hotkey {
    fn mutes(&self, action: Action, target: Target) -> bool {
        self.action == action && self.apply_to.contains(&target)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::keys::fake::{key, keys};
    use Action::*;
    use std::collections::HashSet;

    const MIC: Target = Target::Line(Line::Strip(0));
    const GAME: Target = Target::Line(Line::Strip(6));
    const STREAM: Target = Target::Line(Line::Bus(6));
    const CELL: Target = Target::Cell(0, 5);

    pub fn hotkey<const N: usize>(action: Action, names: [&str; N], apply_to: &[Target]) -> Hotkey {
        Hotkey { action, keys: keys(names), apply_to: apply_to.into() }
    }

    /// The rules together with something that is muted by them.
    struct Rig {
        state: State,
        muted: HashSet<String>,
        shown: Vec<Page>,
    }

    impl Rig {
        /// Connected, with nothing muted before.
        fn new(hotkeys: &[Hotkey]) -> Self {
            let mut rig = Self { state: State::default(), muted: HashSet::new(), shown: Vec::new() };
            rig.change(hotkeys);
            rig
        }

        fn change(&mut self, hotkeys: &[Hotkey]) {
            check(hotkeys).unwrap();
            let commands = self.state.change(hotkeys).unwrap_or_default();
            self.carry_out(commands);
        }

        fn carry_out(&mut self, commands: Vec<Command>) {
            for command in commands {
                match command {
                    Command::Mute(target, mute) => self.set(target, mute),
                    Command::Show(page) => self.shown.push(page),
                }
            }
        }

        /// Also what the user does with a click.
        fn set(&mut self, target: Target, mute: bool) {
            if mute {
                self.muted.insert(target.to_string())
            } else {
                self.muted.remove(&target.to_string())
            };
        }

        fn is_muted(&self, target: Target) -> bool {
            self.muted.contains(&target.to_string())
        }

        fn press(&mut self, name: &str) {
            let muted = self.muted.clone();
            let commands = self.state.press(key(name), |target| muted.contains(&target.to_string()));
            self.carry_out(commands);
        }

        fn release(&mut self, name: &str) {
            let commands = self.state.release(key(name), false);
            self.carry_out(commands);
        }

        fn guess(&mut self, name: &str) {
            let commands = self.state.release(key(name), true);
            self.carry_out(commands);
        }

        fn tap(&mut self, name: &str) {
            self.press(name);
            self.release(name);
        }

        fn let_go(&mut self) {
            let commands = self.state.let_go();
            self.carry_out(commands);
        }

        #[track_caller]
        fn expect<const N: usize>(&self, targets: [(Target, bool); N]) {
            for (target, muted) in targets {
                assert_eq!(self.is_muted(target), muted, "{target}");
            }
        }
    }

    #[test]
    fn a_held_toggle_that_windows_hid_does_not_flip_again() {
        let talk = hotkey(PushToTalk, ["V"], &[STREAM]);
        let mut rig = Rig::new(&[hotkey(ToggleMute, ["Ctrl", "M"], &[MIC]), talk]);
        rig.set(MIC, false);
        rig.press("Ctrl");
        rig.press("M");
        rig.expect([(MIC, true)]);
        // A program with more rights comes to the front and goes again. The keys were held all the time.
        rig.guess("Ctrl");
        rig.guess("M");
        rig.press("Ctrl");
        rig.press("M");
        rig.expect([(MIC, true)]);
        rig.release("M");
        rig.release("Ctrl");
        rig.press("Ctrl");
        rig.tap("M");
        rig.expect([(MIC, false)]);

        // "Push to talk" is open again, because the key is held, and only as long.
        rig.press("V");
        rig.guess("V");
        rig.expect([(STREAM, true)]);
        rig.press("V");
        rig.expect([(STREAM, false)]);
        rig.release("V");
        rig.expect([(STREAM, true)]);
    }

    #[test]
    fn targets_have_names() {
        let names: Vec<_> = Target::all().map(|target| target.to_string()).collect();
        assert_eq!(names.len(), 80);
        assert_eq!(
            [MIC, GAME, STREAM, CELL].map(|target| target.to_string()),
            ["strip-1", "strip-7", "bus-7", "strip-1/bus-6"]
        );
        for (target, name) in Target::all().zip(names) {
            assert_eq!(Target::try_from(name), Ok(target));
        }
        for wrong in ["", "strip-0", "strip-9", "bus-9", "strip-1/bus-9", "bus-1/strip-1", "strip-1/strip-1", "Strip-1"]
        {
            assert!(Target::try_from(wrong.to_owned()).is_err(), "{wrong}");
        }
    }

    #[test]
    fn wrong_hotkeys_are_named() {
        let right = hotkey(ToggleMute, ["Ctrl", "Shift", "Alt", "M"], &[MIC, GAME, STREAM, CELL]);
        assert_eq!(check(&[right.clone(), hotkey(OpenMixer, [], &[])]), Ok(()));
        for (wrong, reason) in [
            (hotkey(ToggleMute, ["A", "B", "C", "D", "E"], &[]), "more than 4 keys"),
            (hotkey(ToggleMute, ["M", "Ctrl", "M"], &[]), "M is there twice"),
            (hotkey(PushToTalk, ["M"], &[CELL, MIC, CELL]), "strip-1/bus-6 is there twice"),
            (hotkey(OpenAudioFlow, ["M"], &[MIC]), "opening a page needs no apply_to"),
        ] {
            assert_eq!(check(&[right.clone(), wrong]), Err(format!("hotkeys, number 2: {reason}")));
        }
    }

    #[test]
    fn a_hotkey_needs_keys_and_targets() {
        for (hotkey, complete) in [
            (hotkey(ToggleMute, ["M"], &[MIC]), true),
            (hotkey(ToggleMute, [], &[MIC]), false),
            (hotkey(PushToTalk, ["M"], &[]), false),
            (hotkey(OpenMixer, ["M"], &[]), true),
            (hotkey(OpenMixer, [], &[]), false),
        ] {
            assert_eq!(hotkey.is_complete(), complete, "{hotkey:?}");
            let mut state = State::default();
            assert_eq!(state.change(&[hotkey]).is_some(), complete);
            assert_eq!(!state.keys().is_empty(), complete);
            assert_eq!(!state.press(key("M"), |_| false).is_empty(), complete);
        }
    }

    #[test]
    fn notes_tell_what_is_unexpected() {
        const SAME: &str = "Same keys as another hotkey.";
        const WRITES: &str = "Also acts while you write.";
        let list = [
            hotkey(ToggleMute, ["Ctrl", "M"], &[]),
            hotkey(ToggleMute, ["M", "Ctrl"], &[MIC]),
            hotkey(ToggleMute, ["M"], &[]),
            hotkey(ToggleMute, ["Shift", "Num 4"], &[]),
            hotkey(ToggleMute, ["Shift"], &[]),
            hotkey(ToggleMute, ["F13", "A"], &[]),
            hotkey(ToggleMute, [], &[]),
            hotkey(ToggleMute, [], &[]),
            hotkey(ToggleMute, ["Space"], &[]),
            hotkey(OpenMixer, ["Space"], &[]),
        ];
        let expected: [&[&str]; 10] =
            [&[SAME], &[SAME], &[WRITES], &[WRITES], &[], &[], &[], &[], &[SAME, WRITES], &[SAME, WRITES]];
        for (i, expected) in expected.into_iter().enumerate() {
            assert_eq!(notes(&list, i), expected, "{:?}", list[i]);
        }
    }

    #[test]
    fn a_hotkey_begins_with_its_last_key() {
        let mut rig = Rig::new(&[hotkey(ToggleMute, ["M"], &[MIC]), hotkey(ToggleMute, ["Ctrl", "M"], &[GAME])]);
        rig.tap("M");
        rig.expect([(MIC, true), (GAME, false)]);
        // Only the longer one, in either order.
        rig.press("Ctrl");
        rig.press("M");
        rig.expect([(MIC, true), (GAME, true)]);
        rig.press("M");
        rig.expect([(GAME, true)]);
        // Neither release begins anything.
        rig.release("Ctrl");
        rig.expect([(MIC, true), (GAME, true)]);
        rig.release("M");
        rig.expect([(MIC, true), (GAME, true)]);
        // M again, with keys that no hotkey has.
        rig.press("Shift");
        rig.press("W");
        rig.tap("M");
        rig.expect([(MIC, false), (GAME, true)]);
        assert_eq!(rig.state.held, []);
    }

    #[test]
    fn a_longer_combination_takes_over() {
        let mut rig = Rig::new(&[
            hotkey(PushToMute, ["M"], &[MIC]),
            hotkey(ToggleMute, ["Ctrl", "M"], &[GAME]),
            hotkey(PushToMute, ["F13"], &[STREAM]),
        ]);
        rig.press("F13");
        rig.press("M");
        rig.expect([(MIC, true), (GAME, false), (STREAM, true)]);
        rig.press("Ctrl");
        rig.expect([(MIC, false), (GAME, true), (STREAM, true)]);
        rig.release("Ctrl");
        rig.release("M");
        rig.expect([(MIC, false), (GAME, true), (STREAM, true)]);
    }

    #[test]
    fn hotkeys_with_the_same_keys_all_act() {
        let mut rig = Rig::new(&[
            hotkey(ToggleMute, ["F13"], &[MIC]),
            hotkey(ToggleMute, ["F13"], &[GAME]),
            hotkey(OpenMixer, ["F13"], &[]),
        ]);
        rig.set(GAME, true);
        rig.tap("F13");
        rig.expect([(MIC, true), (GAME, false)]);
        assert_eq!(rig.shown, [Page::Mixer]);
        // For the same thing, the second one sees what the first one did.
        let mut rig = Rig::new(&[hotkey(ToggleMute, ["F13"], &[MIC]), hotkey(ToggleMute, ["F13"], &[MIC])]);
        rig.tap("F13");
        rig.expect([(MIC, false)]);
    }

    #[test]
    fn toggling_mutes_all_unless_all_are_muted() {
        let all = [MIC, STREAM, CELL];
        let mut rig = Rig::new(&[hotkey(ToggleMute, ["F13"], &all)]);
        rig.tap("F13");
        rig.expect(all.map(|target| (target, true)));
        rig.tap("F13");
        rig.expect(all.map(|target| (target, false)));
        for some in all {
            all.into_iter().for_each(|target| rig.set(target, target == some));
            rig.tap("F13");
            rig.expect(all.map(|target| (target, true)));
        }
    }

    #[test]
    fn push_to_mute_opens_only_what_it_has_muted() {
        let mut rig = Rig::new(&[hotkey(PushToMute, ["F13"], &[MIC, GAME]), hotkey(ToggleMute, ["F14"], &[MIC])]);
        rig.set(GAME, true);
        rig.press("F13");
        rig.expect([(MIC, true), (GAME, true)]);
        rig.release("F13");
        rig.expect([(MIC, false), (GAME, true)]);
        // The user has decided about it in the meantime.
        rig.press("F13");
        rig.tap("F14");
        rig.expect([(MIC, false)]);
        rig.tap("F14");
        rig.release("F13");
        rig.expect([(MIC, true)]);
        // A guess opens nothing, also not later.
        rig.set(MIC, false);
        rig.press("F13");
        rig.guess("F13");
        rig.expect([(MIC, true)]);
        rig.tap("F13");
        rig.expect([(MIC, true), (GAME, true)]);
    }

    #[test]
    fn two_push_to_mute_open_with_the_last_release() {
        let mut rig = Rig::new(&[hotkey(PushToMute, ["F13"], &[MIC]), hotkey(PushToMute, ["F14"], &[MIC])]);
        for guessed in [false, true] {
            rig.set(MIC, false);
            rig.press("F13");
            rig.press("F14");
            if guessed {
                rig.guess("F13")
            } else {
                rig.release("F13")
            }
            rig.expect([(MIC, true)]);
            rig.release("F14");
            rig.expect([(MIC, false)]);
        }
    }

    #[test]
    fn push_to_talk_is_muted_unless_it_is_held() {
        let talk = hotkey(PushToTalk, ["Ctrl", "F13"], &[MIC, CELL]);
        let mut rig = Rig::new(std::slice::from_ref(&talk));
        rig.expect([(MIC, true), (CELL, true), (GAME, false)]);
        rig.press("Ctrl");
        rig.expect([(MIC, true)]);
        rig.press("F13");
        rig.expect([(MIC, false), (CELL, false)]);
        // Muted by hand meanwhile, and then by the release anyway.
        rig.set(CELL, true);
        rig.release("Ctrl");
        rig.expect([(MIC, true), (CELL, true)]);
        // Opened by hand, it stays until the next time.
        rig.set(MIC, false);
        rig.release("F13");
        rig.expect([(MIC, false)]);
        rig.press("F13");
        rig.press("Ctrl");
        rig.guess("F13");
        rig.expect([(MIC, true), (CELL, true)]);
        // At every start, and when Voicemeeter comes back.
        rig.set(MIC, false);
        assert_eq!(rig.state.connected(), [MIC, CELL].map(|target| Command::Mute(target, true)));
        assert_eq!(rig.state.change(&[talk]), None, "nothing has changed");
    }

    #[test]
    fn two_push_to_talk_close_with_the_last_release() {
        let mut rig =
            Rig::new(&[hotkey(PushToTalk, ["F13"], &[MIC, GAME]), hotkey(PushToTalk, ["Mouse 4"], &[MIC, STREAM])]);
        rig.press("F13");
        rig.press("Mouse 4");
        rig.release("F13");
        rig.expect([(MIC, false), (GAME, true), (STREAM, false)]);
        rig.release("Mouse 4");
        rig.expect([(MIC, true), (GAME, true), (STREAM, true)]);
        rig.press("F13");
        rig.press("Mouse 4");
        rig.let_go();
        rig.expect([(MIC, true), (GAME, true), (STREAM, true)]);
    }

    #[test]
    fn the_last_press_counts_for_talk_and_mute() {
        let mut rig = Rig::new(&[hotkey(PushToTalk, ["F13"], &[MIC]), hotkey(PushToMute, ["F14"], &[MIC])]);
        // Coughing while talking.
        rig.press("F13");
        rig.press("F14");
        rig.expect([(MIC, true)]);
        rig.release("F14");
        rig.expect([(MIC, false)]);
        rig.press("F14");
        rig.release("F13");
        rig.release("F14");
        rig.expect([(MIC, true)]);
        // Opened by hand, and nothing talks.
        rig.set(MIC, false);
        rig.tap("F14");
        rig.expect([(MIC, true)]);
    }

    #[test]
    fn a_new_talk_combination_waits_for_an_already_watched_key_to_go_up() {
        let other = hotkey(OpenMixer, ["Ctrl", "M"], &[]);
        let mut rig = Rig::new(std::slice::from_ref(&other));
        rig.press("Ctrl");
        rig.change(&[other, hotkey(PushToTalk, ["Ctrl", "T"], &[MIC])]);
        rig.press("T");
        rig.expect([(MIC, true)]);
        rig.release("Ctrl");
        rig.press("Ctrl");
        rig.expect([(MIC, false)]);
    }

    #[test]
    fn a_changed_list_lets_go() {
        let talk = hotkey(PushToTalk, ["F13"], &[MIC]);
        let hush = hotkey(PushToMute, ["F14"], &[GAME]);
        let mut rig = Rig::new(&[talk.clone(), hush.clone()]);
        rig.press("F13");
        rig.press("F14");
        rig.expect([(MIC, false), (GAME, true)]);
        // An incomplete one changes nothing yet.
        rig.change(&[talk.clone(), hush.clone(), hotkey(PushToTalk, ["F15"], &[])]);
        rig.expect([(MIC, false), (GAME, true)]);
        rig.change(&[talk.clone(), hush.clone(), hotkey(PushToTalk, ["F15"], &[STREAM])]);
        rig.expect([(MIC, true), (GAME, true), (STREAM, true)]);
        // Still held, so it begins nothing again.
        rig.press("F13");
        rig.expect([(MIC, true)]);
        rig.release("F13");
        rig.release("F14");
        rig.expect([(MIC, true), (GAME, true)]);
        rig.press("F13");
        rig.expect([(MIC, false)]);
        // Deleted while it is held. What was opened by hand stays as it is.
        rig.set(STREAM, false);
        rig.change(&[hush, hotkey(PushToTalk, ["F15"], &[STREAM])]);
        rig.expect([(MIC, true), (STREAM, false)]);
        assert_eq!(rig.state.keys(), keys(["F14", "F15"]));
        rig.change(&[]);
        assert_eq!((rig.state.keys(), rig.state.held.len()), (vec![], 0));
        rig.tap("F13");
        rig.expect([(MIC, true), (GAME, true), (STREAM, false)]);
    }

    #[test]
    fn nothing_acts_while_keys_are_chosen() {
        let mut rig = Rig::new(&[hotkey(PushToTalk, ["F13"], &[MIC]), hotkey(ToggleMute, ["F13", "M"], &[GAME])]);
        rig.press("F13");
        let commands = rig.state.choose(true);
        rig.carry_out(commands);
        rig.expect([(MIC, true)]);
        rig.tap("M");
        rig.release("F13");
        rig.press("F13");
        assert_eq!(rig.state.choose(false), []);
        rig.expect([(MIC, true), (GAME, false)]);
        // F13 is still down from choosing.
        rig.press("F13");
        rig.expect([(MIC, true)]);
        rig.press("M");
        rig.expect([(GAME, true)]);
    }

    #[test]
    fn what_began_without_voicemeeter_is_forgotten() {
        let mut rig = Rig::new(&[hotkey(PushToMute, ["F13"], &[MIC]), hotkey(PushToTalk, ["F14"], &[GAME])]);
        rig.press("F13");
        rig.press("F14");
        // Voicemeeter comes back with other mutes.
        rig.set(MIC, true);
        let commands = rig.state.connected();
        rig.carry_out(commands);
        rig.release("F13");
        rig.release("F14");
        rig.expect([(MIC, true), (GAME, true)]);
    }

    #[test]
    fn opening_a_page_mutes_nothing() {
        let mut rig = Rig::new(&[hotkey(OpenMixer, ["F13"], &[]), hotkey(OpenAudioFlow, ["F14"], &[])]);
        rig.tap("F14");
        rig.tap("F13");
        rig.press("F13");
        rig.let_go();
        assert_eq!(rig.shown, [Page::AudioFlow, Page::Mixer, Page::Mixer]);
        assert!(rig.muted.is_empty());
    }

    /// Any order of presses, releases, guesses, clicks and changes, always the same ones.
    #[test]
    fn a_microphone_never_stays_open() {
        let names = ["Ctrl", "F13", "F14", "M"];
        let targets = [MIC, GAME, STREAM, CELL];
        let mut seed = 1u64;
        let mut random = |below: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % below
        };
        for _ in 0..200 {
            // Without "Toggle mute", with which the user opens things for good.
            let some = |random: &mut dyn FnMut(usize) -> usize| {
                let hotkeys = (0..1 + random(4)).map(|_| {
                    let mut keys: Vec<_> = names.into_iter().filter(|_| random(2) == 0).map(key).collect();
                    if keys.is_empty() {
                        keys.push(key("M"));
                    }
                    let apply_to = targets.into_iter().filter(|_| random(2) == 0).collect();
                    Hotkey { action: [PushToTalk, PushToMute][random(2)], keys, apply_to }
                });
                hotkeys.collect::<Vec<_>>()
            };
            let mut rig = Rig::new(&some(&mut random));
            let mut by_hand = HashSet::new();
            for _ in 0..1000 {
                let name = names[random(names.len())];
                let before = rig.muted.clone();
                match random(20) {
                    0..9 => rig.press(name),
                    9..15 => rig.release(name),
                    15..17 => {
                        rig.guess(name);
                        assert!(rig.muted.is_superset(&before), "a guess has opened something");
                    }
                    17 => {
                        rig.change(&some(&mut random));
                        assert!(rig.muted.is_superset(&before), "a new list has opened something");
                    }
                    18 => {
                        rig.let_go();
                        assert!(rig.muted.is_superset(&before), "letting go has opened something");
                    }
                    _ => {
                        let target = targets[random(targets.len())];
                        let mute = !rig.is_muted(target);
                        rig.set(target, mute);
                        if !mute {
                            by_hand.insert(target.to_string());
                        }
                    }
                }
                by_hand.retain(|target| !rig.muted.contains(target));
            }
            names.into_iter().for_each(|name| rig.release(name));
            for target in rig.state.talk_targets().into_iter().filter(|target| !by_hand.contains(&target.to_string())) {
                assert!(rig.is_muted(target), "{target} is open: {:?}", rig.state.hotkeys);
            }
            assert!(rig.state.active.is_empty() && rig.state.silenced.is_empty() && rig.state.held.is_empty());
        }
    }
}
