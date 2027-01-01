//! The window: title bar, sidebar, and the two loops that keep the page up to date.

use crate::administrator::Permission;
use crate::controls::Meters;
use crate::device_names::{self, DeviceNames, VirtualDevice, original_name};
use crate::flow_page::{Dots, FlowPage, Lines};
use crate::fx;
use crate::fx_page::FxPage;
use crate::hotkeys::{self, Command, Target};
use crate::hotkeys_page::{Choosing, HotkeysPage, names};
use crate::keys::{self, Keys};
use crate::mic_art::{self, Pictures, Rgb};
use crate::mic_window::{self, MicWindow};
use crate::mics::{self, Change, Mic, Stamp, Trays};
use crate::mics_page::{self, Edit, MicsPage};
use crate::mixer::{Cell, Connection, Line, Mixer};
use crate::mixer_page::{AddEffects, MixerPage};
use crate::overlay::{Overlay, Overlays, Placed};
use crate::programs::Programs;
use crate::properties;
use crate::remote::{ConnectError, Remote};
use crate::settings::{SavedFormat, Settings, WindowsRename};
use crate::settings_window::{self, SettingsWindow};
use crate::sounds::{self, Sounds};
use crate::sources::{Sources, find_missing, read_icons};
use crate::tray::{self, Event, Look, Menus, MicIcon, STILL_RUNNING, Tray};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::scroll::ScrollbarMode;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Selectable as _, StyledExt as _, Theme, ThemeMode, TitleBar, WindowExt as _,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyView, AnyWindowHandle, App, Context, Entity, PathPromptOptions, StyleRefinement, WeakEntity, Window, div, px,
    rgb,
};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

pub const TITLE: &str = "Voicemeeter Router";
const STEP: Duration = Duration::from_millis(20);
const SLOW: Duration = Duration::from_millis(50);
/// Windows reports one change several times; wait for the rest before reading.
const SETTLE: Duration = Duration::from_millis(200);
/// A name or format must stay the same for this long before the one in Windows is replaced.
const SYNC: Duration = Duration::from_secs(1);
/// So long the application stays hidden although its icon is missing, as while the taskbar restarts.
const UNSEEN: Duration = Duration::from_secs(30);

/// The warning that Voicemeeter's buffers are not the saved ones. It has to be restarted for that, so that is left to the user.
fn other_buffers(devices: &dyn DeviceNames, settings: &Settings) -> Option<String> {
    let others = (0..8).filter_map(|vaio| {
        let (saved, now) = (settings.buffer(vaio)?, devices.buffer(vaio).ok()?);
        let strip = &settings.words.strip;
        (saved != now).then(|| format!("{strip} {}: {now} samples, but {saved} are saved here.", vaio + 1))
    });
    let others: Vec<_> = others.collect();
    let others = (!others.is_empty()).then(|| others.join("\n"))?;
    Some(format!("Voicemeeter uses other VAIO buffers:\n{others}\nRight-click the name to change that."))
}

/// Dark, with the greys and the red of Wave Link's mixer.
pub fn set_look(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |theme| {
        theme.background = rgb(0x1b1b1b).into();
        theme.title_bar = rgb(0x1b1b1b).into();
        theme.secondary = rgb(0x262626).into();
        theme.danger = rgb(0xc93d34).into();
        // Buttons under the mouse. The usual colours cannot be told from the tiles.
        theme.accent = rgb(0x7a7a7a).into();
        theme.button_danger_hover = rgb(0xf0655b).into();
        // Hidden scrollbars would hide that there are more buses.
        theme.scrollbar_mode = ScrollbarMode::Always;
    });
}

/// Voicemeeter only knows on and off for a cell, so an empty one is muted too.
fn is_muted(target: Target, mixer: &Mixer) -> bool {
    match target {
        Target::Line(Line::Strip(strip)) => mixer.strip(strip).mute,
        Target::Line(Line::Bus(bus)) => mixer.bus(bus).mute,
        Target::Cell(strip, bus) => mixer.cell(strip, bus) != Cell::On,
    }
}

/// The pages that can be chosen in the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Mixer,
    AudioFlow,
    SoundFx,
    Hotkeys,
    MicTray,
}

pub struct Shell {
    shown: Page,
    mixer: Entity<Mixer>,
    pub settings: Entity<Settings>,
    pub page: Entity<MixerPage>,
    pub meters: Entity<Meters>,
    pub flow_page: Entity<FlowPage>,
    pub lines: Entity<Lines>,
    pub dots: Entity<Dots>,
    pub fx_page: Entity<FxPage>,
    pub hotkeys_page: Entity<HotkeysPage>,
    pub mics_page: Entity<MicsPage>,
    pub sources: Entity<Sources>,
    /// Voicemeeter's devices, as Windows last listed them.
    devices: Vec<VirtualDevice>,
    /// Not minimized.
    pub visible: bool,
    /// Whether this run draws with the graphics card.
    accelerated: bool,
    /// `None` if there is no icon; then closing the window ends the application.
    tray: Option<Rc<dyn Tray>>,
    /// `None` if Windows does not report keys.
    keys: Option<Rc<dyn Keys>>,
    hotkeys: hotkeys::State,
    /// Whether Voicemeeter was there at the last step.
    connected: bool,
    /// What the icon shows.
    look: Option<Look>,
    mics: Trays,
    /// What the tray was told last about the mic trays.
    mic_icons: Vec<MicIcon>,
    mic_menus: Menus,
    sounds: Option<Rc<dyn Sounds>>,
    /// Of the mic trays.
    pictures: Entity<Pictures>,
    /// Asks the user for a colour, beginning with this one, and waits for the answer.
    ask_colour: Arc<dyn Fn(Rgb) -> Option<Rgb> + Send + Sync>,
    overlays: Option<Rc<dyn Overlays>>,
    /// What they were told last.
    shown_overlays: Vec<Overlay>,
    /// Only in the tray. `visible` is also false while minimized or on another virtual desktop.
    hidden: bool,
    /// Since when it is hidden without an icon.
    unseen: Option<Instant>,
    /// Shown as soon as the user can see it.
    warning: Option<String>,
    window: AnyWindowHandle,
    settings_window: Option<(AnyWindowHandle, WeakEntity<SettingsWindow>)>,
    /// While Windows is making it.
    opening_settings: bool,
    mic_window: Option<(AnyWindowHandle, WeakEntity<MicWindow>)>,
    /// The mic tray for it, while Windows is making it.
    opening_mic: Option<u16>,
}

impl Shell {
    pub fn new(
        remote: Result<Arc<dyn Remote>, ConnectError>,
        devices: Option<Arc<dyn DeviceNames>>,
        programs: Option<Arc<dyn Programs>>,
        settings: Settings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mixer = cx.new(|_| {
            let mut mixer = Mixer::new(remote.clone());
            mixer.restore_faders(settings.faders.clone());
            mixer
        });
        let settings = cx.new(|_| settings);
        let sources = cx.new(|_| Sources::default());
        let page = cx.new(|cx| {
            let (sources, programs) = (sources.clone(), programs.clone());
            MixerPage::new(mixer.clone(), settings.clone(), devices.clone(), sources, programs, window, cx)
        });
        if let Some(programs) = programs {
            Self::read_programs(programs.clone(), window, cx);
            Self::listen_to_programs(programs.clone(), cx);
            Self::write_programs(programs, window, cx);
        }

        cx.spawn(async move |this, cx| {
            let mut last = Instant::now();
            loop {
                cx.background_executor().timer(STEP).await;
                let gap = last.elapsed();
                last = Instant::now();
                if gap > SLOW {
                    log::warn!("{} ms between two steps", gap.as_millis());
                }
                if this.update(cx, |this, cx| this.step(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();

        let warning = devices.as_ref().and_then(|devices| other_buffers(&**devices, settings.read(cx)));
        if let Some(devices) = devices.clone() {
            let names = devices.clone();
            Self::keep(window, cx, Self::outdated_names, move |(device, name): &(VirtualDevice, String)| {
                let reason = device_names::rename(&*names, device, name).err()?;
                Some(format!("Windows refused the name \"{name}\": {reason}"))
            });
            Self::keep(window, cx, Self::outdated_formats, move |(device, wanted): &(VirtualDevice, SavedFormat)| {
                let reason = device_names::restore_format(&*devices, device, *wanted).err()?;
                let SavedFormat { bits, rate } = wanted;
                Some(format!("\"{}\" cannot be set to {bits} bit, {rate} Hz again: {reason}", device.name))
            });
        }
        if let (Ok(remote), Some(devices)) = (remote, devices) {
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(STEP).await;
                    if !devices.changed().load(Ordering::Acquire) {
                        continue;
                    }
                    cx.background_executor().timer(SETTLE).await;
                    // Cleared before reading, so a change during the reading causes another one.
                    devices.changed().store(false, Ordering::Release);
                    let (remote, names) = (remote.clone(), devices.clone());
                    let read = async move { (remote.outputs(), remote.inputs(), names.list()) };
                    let (outputs, inputs, list) = cx.background_executor().spawn(read).await;
                    let shown = this.update(cx, |this, cx| {
                        match list {
                            Ok(list) => {
                                this.page.update(cx, |page, cx| page.set_formats(&list, cx));
                                let strips = list.iter().filter_map(|device| match device.pin {
                                    Line::Strip(i) => Some((i, device.id.clone())),
                                    Line::Bus(_) => None,
                                });
                                let strips = strips.collect();
                                this.sources.update(cx, |sources, cx| {
                                    sources.set_devices(strips);
                                    cx.notify();
                                });
                                this.devices = list;
                            }
                            Err(e) => log::error!("the formats of the Windows devices cannot be read: {e}"),
                        }
                        this.mixer.update(cx, |mixer, cx| {
                            mixer.set_outputs(outputs);
                            mixer.set_inputs(inputs);
                            cx.notify();
                        })
                    });
                    if shown.is_err() {
                        break;
                    }
                }
            })
            .detach();
        }
        cx.observe_window_visibility(window, |this, visibility, _, _| this.visible = visibility.is_visible()).detach();
        let meters = cx.new(|cx| page.read(cx).meters());
        let flow_page = cx.new(|cx| FlowPage::new(mixer.clone(), settings.clone(), sources.clone(), page.clone(), cx));
        let lines = cx.new(|cx| {
            // They are drawn again with the page, but not with every movement of the bars.
            cx.observe(&flow_page, |_, _, cx| cx.notify()).detach();
            flow_page.read(cx).lines()
        });
        let dots = cx.new(|cx| {
            cx.observe(&flow_page, |_, _, cx| cx.notify()).detach();
            flow_page.read(cx).dots(cx)
        });
        let fx_page = cx.new(|cx| FxPage::new(mixer.clone(), settings.clone(), cx));
        cx.subscribe_in(&page, window, |this, _, _: &AddEffects, window, cx| {
            this.show(Page::SoundFx, window, cx);
            window.activate_window();
        })
        .detach();
        let hotkeys_page = cx.new(|cx| HotkeysPage::new(mixer.clone(), settings.clone(), window, cx));
        let pictures = cx.new(|_| Pictures::default());
        let mics_page = cx.new(|cx| MicsPage::new(mixer.clone(), settings.clone(), pictures.clone(), cx));
        cx.subscribe(&mics_page, |this, _, Edit(number): &Edit, cx| this.open_mic(*number, cx)).detach();
        cx.subscribe(&hotkeys_page, |this, _, Choosing(on): &Choosing, cx| {
            if let Some(keys) = &this.keys {
                keys.choose(*on);
            }
            let commands = this.hotkeys.choose(*on);
            this.mute(commands, cx);
        })
        .detach();
        // With the window, which is also dropped when the application is told to quit.
        cx.on_release(|this, cx| this.let_go(cx)).detach();
        let shell = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            shell.update(cx, |shell, cx| shell.may_close(window, cx)).unwrap_or(true)
        });
        let accelerated = settings.read(cx).hardware_acceleration;
        Self {
            shown: Page::Mixer,
            mixer,
            settings,
            page,
            meters,
            flow_page,
            lines,
            dots,
            fx_page,
            hotkeys_page,
            mics_page,
            sources,
            devices: Vec::new(),
            visible: window.is_visible(),
            accelerated,
            tray: None,
            keys: None,
            hotkeys: hotkeys::State::default(),
            connected: false,
            look: None,
            mics: Trays::default(),
            mic_icons: Vec::new(),
            mic_menus: Menus::default(),
            sounds: None,
            pictures,
            ask_colour: Arc::new(|_| None),
            overlays: None,
            shown_overlays: Vec::new(),
            hidden: false,
            unseen: None,
            warning,
            window: window.window_handle(),
            settings_window: None,
            opening_settings: false,
            mic_window: None,
            opening_mic: None,
        }
    }

    /// `hidden`: the window was made without showing it.
    pub fn use_tray(&mut self, tray: Rc<dyn Tray>, hidden: bool) {
        self.tray = Some(tray);
        self.hidden = hidden;
        if hidden {
            log::info!("started hidden");
        }
    }

    pub fn use_overlays(&mut self, overlays: Rc<dyn Overlays>) {
        self.overlays = Some(overlays);
    }

    pub fn use_sounds(&mut self, sounds: Rc<dyn Sounds>) {
        self.sounds = Some(sounds);
    }

    pub fn use_colours(&mut self, ask: impl Fn(Rgb) -> Option<Rgb> + Send + Sync + 'static) {
        self.ask_colour = Arc::new(ask);
    }

    pub fn use_keys(&mut self, keys: Rc<dyn Keys>) {
        self.keys = Some(keys);
    }

    pub fn use_permission(&mut self, permission: Arc<dyn Permission>, cx: &mut Context<Self>) {
        self.hotkeys_page.update(cx, |page, cx| page.use_permission(permission, cx));
    }

    /// Passes on what a thread reports, such as the one of the icon or of the keys.
    pub fn follow<T: Send + 'static>(
        events: Receiver<T>,
        act: fn(&mut Self, T, &mut Window, &mut Context<Self>),
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            let mut events = events;
            loop {
                let next = cx.background_executor().spawn(async move { (events.recv(), events) });
                let (event, same) = next.await;
                events = same;
                let Ok(event) = event else { break };
                if this.update_in(cx, |this, window, cx| act(this, event, window, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// Does what the user wants from the icon.
    pub fn tray_event(&mut self, event: Event, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            Event::Open => self.open(window, cx),
            Event::Exit => self.exit(window, cx),
            Event::Startup => self.startup_changed(cx),
            Event::MicPage => {
                self.open(window, cx);
                self.show(Page::MicTray, window, cx);
            }
            // From an icon or a menu that was still there when it was switched off.
            Event::Mic(number, Change::Click(..) | Change::Mute(..))
                if !self.settings.read(cx).mics.get(&number).is_some_and(Mic::is_used) => {}
            Event::Mic(number, change) => self.change_mic(number, change, "from its menu", cx),
            Event::Shown(number, state) => self.mics.shown(number, state),
        }
    }

    /// What a button for "Mute" or "Unmute" has to carry.
    pub fn mic_stamp(&self, number: u16) -> Option<Stamp> {
        self.mics.stamp(number)
    }

    /// Does what the user wants from a mic tray. `place`: where "Mute" and "Unmute" are, for the log.
    pub fn change_mic(&mut self, number: u16, change: Change, place: &str, cx: &mut Context<Self>) {
        let mics = self.settings.read(cx).mics.clone();
        match change {
            Change::Click(..) | Change::Mute(..) => (),
            Change::Bring => {
                let Some(mic) = mics.get(&number).filter(|mic| mic.is_used()) else { return };
                let overlay = overlay(number, mic, &mics, self.mixer.read(cx), self.pictures.read(cx));
                if let Some(overlays) = &self.overlays {
                    overlays.bring(overlay);
                }
                return;
            }
            Change::Test(muted) => {
                if let (Some(sounds), Some(mic)) = (&self.sounds, mics.get(&number)) {
                    sounds.play(mic.sound(number, muted));
                }
                return;
            }
            Change::AskPicture(muted) => {
                let set = move |mic: &mut Mic, name| *mic.look_mut(muted) = mics::Look::Picture(name);
                return self.choose_file(number, mic_art::copy, set, cx);
            }
            Change::AskColour(muted) => {
                let state = if muted { mics::State::Muted } else { mics::State::Live };
                let Some(present) = mics.get(&number).map(|mic| mic_art::colour_of(mic, state)) else { return };
                let ask = self.ask_colour.clone();
                let chosen = cx.background_executor().spawn(async move { ask(present) });
                cx.spawn(async move |this, cx| {
                    let Some(colour) = chosen.await else { return };
                    let set = |mic: &mut Mic| *mic.look_mut(muted) = mics::Look::Own(colour);
                    this.update(cx, |this, cx| this.set_mic(number, set, cx)).ok();
                })
                .detach();
                return;
            }
            _ => return self.set_mic(number, |mic| change.apply(mic), cx),
        }
        let done = self.mixer.update(cx, |mixer, cx| {
            cx.notify();
            self.mics.act(number, change.clone(), &mics, mixer)
        });
        if !done {
            return;
        }
        self.hotkeys.forget(&mics[&number].apply_to);
        let what = match change {
            Change::Mute(true, _) => format!("muted {place}"),
            Change::Mute(false, _) => format!("unmuted {place}"),
            _ => "clicked".into(),
        };
        log::info!("mic tray {number}: {what}");
    }

    /// Changes its settings from outside the window, so a failure becomes a notification.
    fn set_mic(&mut self, number: u16, change: impl FnOnce(&mut Mic), cx: &mut Context<Self>) {
        let saved = self.settings.update(cx, |settings, cx| {
            cx.notify();
            mics::change(settings, number, change)
        });
        let Err(e) = saved else { return };
        self.mic_problem(number, format!("It cannot be saved: {e}"), cx);
        // An overlay that was dragged goes back.
        if let Some(overlays) = &self.overlays {
            overlays.show(self.shown_overlays.clone());
        }
    }

    /// Lets the user choose a file for the sound of this mic tray, for muted or for live.
    pub fn choose_sound(&mut self, number: u16, muted: bool, cx: &mut Context<Self>) {
        self.choose_file(number, sounds::copy, move |mic, name| *mic.sound_mut(muted) = Some(name), cx);
    }

    /// `copy` checks the chosen file and copies it into the folder mic-trays, `set` notes its name there.
    fn choose_file(
        &mut self,
        number: u16,
        copy: fn(&std::path::Path, &std::path::Path) -> Result<String, String>,
        set: impl FnOnce(&mut Mic, String) + 'static,
        cx: &mut Context<Self>,
    ) {
        // The menu may have been open when it was deleted.
        if !self.settings.read(cx).mics.contains_key(&number) {
            return;
        }
        let options = PathPromptOptions { files: true, directories: false, multiple: false, prompt: None };
        let (chosen, folder) = (cx.prompt_for_paths(options), self.settings.read(cx).folder().join(mics::FOLDER));
        cx.spawn(async move |this, cx| {
            let files = match chosen.await {
                Ok(Ok(Some(files))) => files,
                Ok(Err(e)) => return log::error!("the dialog for a file does not open: {e}"),
                _ => return,
            };
            let Some(file) = files.into_iter().next() else { return };
            let copied = cx.background_executor().spawn(async move { copy(&file, &folder) }).await;
            this.update(cx, |this, cx| match copied {
                Ok(name) => this.set_mic(number, |mic| set(mic, name), cx),
                Err(e) => this.mic_problem(number, format!("It cannot be used: {e}"), cx),
            })
            .ok();
        })
        .detach();
    }

    /// Told in the window of this mic tray, or as a notification if that is not open.
    fn mic_problem(&self, number: u16, problem: String, cx: &mut Context<Self>) {
        log::error!("mic tray {number}: {problem}");
        let window = self.mic_window.as_ref().and_then(|(_, view)| view.upgrade());
        if !window.is_some_and(|window| window.update(cx, |window, cx| window.tell(number, &problem, cx)))
            && let Some(tray) = &self.tray
        {
            tray.notify(&tray::fit(&problem, "", 255));
        }
    }

    /// An overlay was dragged, or brought to the mouse.
    pub fn placed(&mut self, placed: Placed, _: &mut Window, cx: &mut Context<Self>) {
        let change = |mic: &mut Mic| (mic.overlay, mic.size, mic.place) = (true, placed.size, Some(placed.place));
        self.set_mic(placed.number, change, cx);
    }

    /// Keeps the icons and the overlays of the mic trays right. Call it after each step of the mixer.
    fn step_mics(&mut self, cx: &mut Context<Self>) {
        if self.settings.read(cx).mics != self.mic_menus.mics {
            let (settings, folder) = (self.settings.clone(), self.settings.read(cx).folder().join(mics::FOLDER));
            self.pictures.update(cx, |pictures, cx| {
                pictures.update(&settings.read(cx).mics, &folder);
                cx.notify();
            });
        }
        let (mixer, mics, pictures) = (self.mixer.read(cx), &self.settings.read(cx).mics, self.pictures.read(cx));
        let shown = mics.iter().filter(|(_, mic)| mic.overlay && mic.is_used());
        let shown: Vec<_> = shown.map(|(number, mic)| overlay(*number, mic, mics, mixer, pictures)).collect();
        if let Some(overlays) = self.overlays.as_ref().filter(|_| shown != self.shown_overlays) {
            overlays.show(shown.clone());
            self.shown_overlays = shown;
        }
        let devices = if mics.is_empty() { Vec::new() } else { self.sources.read(cx).outputs() };
        if (mics, &devices) != (&self.mic_menus.mics, &self.mic_menus.devices) {
            self.mic_menus = Menus { mics: mics.clone(), devices };
            if let Some(tray) = &self.tray {
                tray.set_menus(self.mic_menus.clone());
            }
        }
        for (number, mute) in self.mics.step(mics, mixer) {
            let what = if mute { "mute" } else { "unmute" };
            let text = format!(": Voicemeeter did not carry out the {what}.");
            if let Some(tray) = &self.tray {
                // Windows takes 255 characters.
                tray.notify(&tray::fit(&names(&mics[&number].apply_to, mixer), &text, 255));
            }
        }
        let icon = |(number, mic): (&u16, &Mic)| {
            let state = mic.state(mixer);
            let (stamp, colour) = (self.mics.stamp(*number)?, mic_art::colour_of(mic, state));
            let (names, picture) = (names(&mic.apply_to, mixer), pictures.of(mic, state));
            Some(MicIcon { number: *number, names, state, stamp, colour, picture })
        };
        let icons: Vec<_> = mics.iter().filter(|(_, mic)| mic.is_used()).filter_map(icon).collect();
        if icons == self.mic_icons {
            return;
        }
        for icon in &icons {
            let before = self.mic_icons.iter().find(|before| before.number == icon.number);
            if before.is_none_or(|before| before.state != icon.state) {
                log::info!("mic tray {}: is {}", icon.number, icon.state.word().to_lowercase());
            }
        }
        if let Some(tray) = &self.tray {
            tray.set_mics(icons.clone());
        }
        self.mic_icons = icons;
        // Its button carries the stamp.
        if let Some((_, view)) = &self.mic_window {
            view.update(cx, |_, cx| cx.notify()).ok();
        }
    }

    /// Does what a hotkey is for.
    pub fn key_event(&mut self, event: keys::Event, window: &mut Window, cx: &mut Context<Self>) {
        let mixer = self.mixer.read(cx);
        let commands = match event {
            keys::Event::Down(key) => self.hotkeys.press(key, |target| is_muted(target, mixer)),
            keys::Event::Up(key) => self.hotkeys.release(key, false),
            keys::Event::Guess(key) => self.hotkeys.release(key, true),
            keys::Event::Chosen(keys) => return self.hotkeys_page.update(cx, |page, cx| page.choose(keys, cx)),
            keys::Event::Part(part) => return self.hotkeys_page.update(cx, |page, cx| page.set_part(part, cx)),
        };
        let page = commands.iter().find_map(|command| match command {
            Command::Show(page) => Some(*page),
            Command::Mute(..) => None,
        });
        self.mute(commands, cx);
        if let Some(page) = page {
            self.open(window, cx);
            self.show(page, window, cx);
        }
    }

    /// Mutes and unmutes as a click does.
    fn mute(&self, commands: Vec<Command>, cx: &mut App) {
        if commands.is_empty() {
            return;
        }
        self.mixer.update(cx, |mixer, cx| {
            for command in commands {
                if let Command::Mute(target, mute) = command {
                    mixer.set_mute(target, mute);
                }
            }
            cx.notify();
        });
    }

    /// Before the application ends: nothing stays open because its release comes too late.
    fn let_go(&mut self, cx: &mut App) {
        let commands = self.hotkeys.let_go();
        self.mute(commands, cx);
        // Also without commands: the mute of the last release may not be written yet.
        let now = cx.background_executor().now();
        self.mixer.update(cx, |mixer, _| mixer.step(now));
    }

    /// Takes over changed hotkeys, and mutes what is for talking when Voicemeeter is there.
    fn step_hotkeys(&mut self, cx: &mut Context<Self>) {
        if let Some(commands) = self.hotkeys.change(&self.settings.read(cx).hotkeys) {
            if let Some(keys) = &self.keys {
                keys.watch(self.hotkeys.keys());
            }
            self.mute(commands, cx);
        }
        let connected = self.mixer.read(cx).connection() == Connection::Connected;
        if connected && !self.connected {
            let commands = self.hotkeys.connected();
            self.mute(commands, cx);
        }
        self.connected = connected;
    }

    /// Whether the window may be closed, which ends the application. It is hidden instead if the user wants that and there is
    /// an icon in the tray.
    fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let keep = self.settings.read(cx).keep_in_tray;
        let Some(tray) = self.tray.clone().filter(|tray| keep && tray.is_added()) else {
            log::info!("exit with ×");
            return self.may_end(window, cx);
        };
        for other in cx.windows().into_iter().filter(|other| *other != self.window) {
            other.update(cx, |_, window, _| window.remove_window()).ok();
        }
        tray.hide(window, cx);
        self.hidden = true;
        log::info!("hidden in the tray");
        if !self.settings.read(cx).tray_notice_shown {
            tray.notify(STILL_RUNNING);
            let saved = self.settings.update(cx, |settings, _| settings.change(|s| s.tray_notice_shown = true));
            if let Err(e) = saved {
                log::error!("the settings cannot be saved: {e}");
            }
        }
        false
    }

    /// Brings the window to the front, wherever it is.
    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.tray {
            Some(tray) => tray.show(window, cx),
            None => window.activate_window(),
        }
        if std::mem::take(&mut self.hidden) {
            log::info!("opened from the tray");
        }
    }

    fn exit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        log::info!("exit from the tray");
        if self.may_end(window, cx) {
            window.remove_window();
        }
    }

    /// Whether the application may end now. If not, it ends by itself after a change that has begun, or after a question about
    /// unsaved changes, which the user must be able to see.
    fn may_end(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // An open question keeps the page from ending by itself.
        let asks = self.fx_page.read(cx).is_unsaved(cx) || window.has_active_dialog(cx);
        let may = self.fx_page.update(cx, |effects, cx| effects.may_close(window, cx));
        if asks && !may {
            self.open(window, cx);
        }
        may
    }

    /// Opens the window, or brings it to the front if it is already open.
    fn open_settings(&mut self, cx: &mut Context<Self>) {
        let to_front = |_: AnyView, window: &mut Window, _: &mut App| window.activate_window();
        let is_open = self.settings_window.as_ref().is_some_and(|(window, _)| window.update(cx, to_front).is_ok());
        if is_open || self.opening_settings {
            return;
        }
        self.opening_settings = true;
        let (settings, running) = (self.settings.clone(), self.accelerated);
        let options = properties::window_options(settings_window::TITLE, px(340.), cx);
        let window = gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| SettingsWindow::new(settings, running, window, cx))
        });
        cx.spawn(async move |this, cx| {
            let opened = window.await.inspect_err(|e| log::error!("the settings window does not open: {e}"));
            this.update(cx, |this, _| {
                this.opening_settings = false;
                this.settings_window = opened.ok().map(|(window, view)| (window, view.downgrade()));
            })
            .ok();
        })
        .detach();
    }

    /// Opens the window of this mic tray, or shows it in the one that is open.
    fn open_mic(&mut self, number: u16, cx: &mut Context<Self>) {
        if self.show_mic(number, cx) || self.opening_mic.replace(number).is_some() {
            return;
        }
        let entities = (self.mixer.clone(), self.settings.clone(), self.sources.clone(), self.pictures.clone());
        let shell = cx.entity().downgrade();
        let window = gpui_kit::open_window(mic_window::window_options(cx), cx, move |window, cx| {
            cx.new(|cx| MicWindow::new(number, shell, entities, window, cx))
        });
        cx.spawn(async move |this, cx| {
            let opened = window.await.inspect_err(|e| log::error!("the window of a mic tray does not open: {e}"));
            this.update(cx, |this, cx| {
                this.mic_window = opened.ok().map(|(window, view)| (window, view.downgrade()));
                // The user may have chosen another one meanwhile, or hidden the application.
                let number = this.opening_mic.take().unwrap_or(number);
                match &this.mic_window {
                    Some((window, _)) if this.hidden => {
                        window.update(cx, |_, window, _| window.remove_window()).ok();
                    }
                    _ => _ = this.show_mic(number, cx),
                }
            })
            .ok();
        })
        .detach();
    }

    /// Whether the window is there.
    fn show_mic(&self, number: u16, cx: &mut Context<Self>) -> bool {
        let Some((window, view)) = &self.mic_window else { return false };
        let show = |_: AnyView, window: &mut Window, cx: &mut App| {
            window.activate_window();
            view.update(cx, |view, cx| view.show(number, window, cx)).is_ok()
        };
        window.update(cx, show).unwrap_or(false)
    }

    /// The user has changed "Start with Windows" in the menu of the icon.
    fn startup_changed(&self, cx: &mut Context<Self>) {
        if let Some((_, view)) = &self.settings_window {
            view.update(cx, |view, cx| view.read_startup(cx)).ok();
        }
    }

    /// Keeps the icon right, and the window reachable.
    fn step_tray(&mut self, now: Instant, cx: &mut Context<Self>) {
        if !self.hidden
            && let Some(text) = self.warning.take()
        {
            let warn = |_: AnyView, window: &mut Window, cx: &mut App| {
                window.push_notification(Notification::warning(text), cx)
            };
            self.window.update(cx, warn).ok();
        }
        let Some(tray) = &self.tray else { return };
        let look = Look::of(self.mixer.read(cx).connection());
        if self.look.replace(look) != Some(look) {
            tray.set_look(look);
        }
        if !self.hidden || tray.is_added() {
            self.unseen = None;
        } else if now - *self.unseen.get_or_insert(now) >= UNSEEN {
            log::warn!("no tray icon for {} seconds, so the window opens", UNSEEN.as_secs());
            let (window, shell) = (self.window, cx.entity());
            cx.defer(move |cx| {
                let open = |_: AnyView, window: &mut Window, cx: &mut App| {
                    shell.update(cx, |shell, cx| shell.open(window, cx));
                };
                window.update(cx, open).ok();
            });
        }
    }

    /// The Sound Fx page may have to ask about unsaved changes first.
    pub fn show(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if self.shown == page {
            return;
        }
        if self.shown == Page::SoundFx {
            let shell = cx.entity();
            let go = move |_: &mut Window, cx: &mut App| shell.update(cx, |shell, cx| shell.go(page, cx));
            return self.fx_page.update(cx, |effects, cx| effects.leave(go, window, cx));
        }
        self.go(page, cx);
    }

    pub fn go(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page.update(cx, |page, cx| page.leave(cx));
        self.hotkeys_page.update(cx, |page, cx| page.stop(cx));
        self.shown = page;
        cx.notify();
    }

    /// Reads the programs, microphones and playback devices again whenever Windows reports a change.
    fn read_programs(programs: Arc<dyn Programs>, window: &Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(STEP).await;
                if !programs.changed().load(Ordering::Acquire) {
                    continue;
                }
                cx.background_executor().timer(SETTLE).await;
                // Cleared before reading, so a change during the reading causes another one.
                programs.changed().store(false, Ordering::Release);
                let reader = programs.clone();
                let listing = match cx.background_executor().spawn(async move { reader.list() }).await {
                    Ok(listing) => listing,
                    Err(e) => {
                        log::error!("the programs that play sound cannot be read: {e}");
                        continue;
                    }
                };
                let again = this.update(cx, |this, cx| {
                    let now = cx.background_executor().now();
                    let again = this.sources.update(cx, |sources, cx| {
                        let (changed, again) = sources.update(listing, now);
                        if changed || !again {
                            cx.notify();
                        }
                        again
                    });
                    this.route_waiting(cx);
                    this.save_moved_files(cx);
                    let (sources, settings) = (this.sources.read(cx), this.settings.read(cx));
                    (again, sources.without_icon(settings), sources.closed_files(settings))
                });
                let Ok((again, files, closed)) = again else { break };
                let reader = programs.clone();
                let read = async move { (read_icons(&*reader, files), find_missing(closed)) };
                let (icons, missing) = cx.background_executor().spawn(read).await;
                let shown = this.update(cx, |this, cx| {
                    this.sources.update(cx, |sources, cx| {
                        let is_new = !icons.is_empty();
                        sources.add_icons(icons);
                        if sources.set_missing(missing) || is_new {
                            cx.notify();
                        }
                    })
                });
                if shown.is_err() {
                    break;
                }
                if again {
                    programs.changed().store(true, Ordering::Release);
                }
            }
        })
        .detach();
    }

    /// Moves the bars of the programs, microphones and playback devices, and notes where each program is heard. Windows does not report
    /// sound, so it is asked again and again, but only while applications are shown.
    fn listen_to_programs(programs: Arc<dyn Programs>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(STEP).await;
                let items = this.read_with(cx, |this, cx| {
                    let shown = this.visible && (this.shown == Page::AudioFlow || this.page.read(cx).shows_sources());
                    shown.then(|| this.meters.read(cx).sources())
                });
                let Ok(items) = items else { break };
                let Some(items) = items else { continue };
                let reader = programs.clone();
                let read = async move { (reader.peaks(&items).into_iter().zip(items), reader.sounds()) };
                let (peaks, sounds) = cx.background_executor().spawn(read).await;
                let heard = this.update(cx, |this, cx| {
                    let now = cx.background_executor().now();
                    let peaks: HashMap<_, _> = peaks.map(|(peak, item)| (item, peak)).collect();
                    this.dots.update(cx, |dots, _| dots.hear(peaks.clone()));
                    this.meters.update(cx, |meters, cx| {
                        if meters.hear(peaks) {
                            cx.notify();
                        }
                    });
                    this.sources.update(cx, |sources, cx| {
                        if sources.hear(&sounds, now) {
                            cx.notify();
                        }
                    });
                });
                if heard.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// Sends programs that have opened a device to the strip the user chose before. Only once: from then on, Windows
    /// remembers it, and the user may choose otherwise there.
    fn route_waiting(&mut self, cx: &mut Context<Self>) {
        let sources = self.sources.read(cx);
        let applications = &self.settings.read(cx).applications;
        let due = applications.iter().filter_map(|(program, application)| {
            let strip = application.strip().filter(|strip| application.waiting && sources.has_device(*strip))?;
            sources.is_open(program).then(|| (program.clone(), strip))
        });
        let due: Vec<_> = due.collect();
        let now = cx.background_executor().now();
        for (program, strip) in due {
            self.sources.update(cx, |sources, _| sources.route(&program, Some(strip), now));
            let saved = self.settings.update(cx, |settings, cx| {
                cx.notify();
                settings.change(|s| s.applications.get_mut(&program).unwrap().waiting = false)
            });
            if let Err(e) = saved {
                log::error!("the settings cannot be saved: {e}");
            }
        }
    }

    /// So that a program is not taken for missing, or without its icon, after an update.
    fn save_moved_files(&mut self, cx: &mut Context<Self>) {
        let moved = self.sources.read(cx).moved_files(self.settings.read(cx));
        if moved.is_empty() {
            return;
        }
        let saved = self.settings.update(cx, |settings, _| {
            settings.change(|s| {
                moved.into_iter().for_each(|(program, file)| s.applications.get_mut(&program).unwrap().file = file)
            })
        });
        if let Err(e) = saved {
            log::error!("the settings cannot be saved: {e}");
        }
    }

    /// Carries out the changes of volumes and devices one after the other.
    fn write_programs(programs: Arc<dyn Programs>, window: &Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(STEP).await;
                let due = this.update(cx, |this, cx| {
                    let now = cx.background_executor().now();
                    let settings = this.settings.clone();
                    this.sources
                        .update(cx, |sources, cx| (sources.take_writes(), sources.take_unmoved(now, settings.read(cx))))
                });
                let Ok((writes, unmoved)) = due else { break };
                let mut errors: Vec<String> = unmoved
                    .into_iter()
                    .map(|title| {
                        format!(
                            "{title} still plays on another device. It probably chooses its device itself: \
                             change it in the settings of {title}."
                        )
                    })
                    .collect();
                if !writes.is_empty() {
                    let writer = programs.clone();
                    let work =
                        async move { writes.iter().filter_map(|write| write.send(&*writer).err()).collect::<Vec<_>>() };
                    let refused = cx.background_executor().spawn(work).await;
                    if !refused.is_empty() {
                        programs.changed().store(true, Ordering::Release);
                        this.update(cx, |this, cx| {
                            this.sources.update(cx, |sources, cx| {
                                sources.forget_asked();
                                cx.notify();
                            })
                        })
                        .ok();
                        errors.extend(refused);
                    }
                }
                for error in errors {
                    let error = Notification::error(error);
                    this.update_in(cx, |_, window, cx| window.push_notification(error, cx)).ok();
                }
            }
        })
        .detach();
    }

    /// The devices whose name in Windows is not the one in Voicemeeter, with the name they should have.
    fn outdated_names(&self, cx: &App) -> Vec<(VirtualDevice, String)> {
        let mixer = self.mixer.read(cx);
        if self.settings.read(cx).windows_rename != WindowsRename::Both || mixer.connection() != Connection::Connected {
            return Vec::new();
        }
        let wanted = |device: &VirtualDevice| match mixer.name(device.pin).trim() {
            "" => original_name(device.pin),
            name => name.to_owned(),
        };
        let devices = self.devices.iter().filter(|device| !mixer.is_name_pending(device.pin));
        devices.map(|device| (device.clone(), wanted(device))).filter(|(device, name)| device.name != *name).collect()
    }

    /// The devices whose format is not the one the user chose in this application, with that one.
    fn outdated_formats(&self, cx: &App) -> Vec<(VirtualDevice, SavedFormat)> {
        if self.mixer.read(cx).connection() != Connection::Connected {
            return Vec::new();
        }
        let settings = self.settings.read(cx);
        let differs = |device: &VirtualDevice| {
            let (wanted, now) = (settings.format(device.pin)?, device.format?);
            ((now.bits, now.rate) != (wanted.bits, wanted.rate)).then(|| (device.clone(), wanted))
        };
        self.devices.iter().filter_map(differs).collect()
    }

    /// Corrects what is `outdated` in Windows, also if that happened while the application was closed.
    /// `correct` runs in the background and returns what went wrong.
    fn keep<T: Clone + PartialEq + Send + 'static>(
        window: &Window,
        cx: &mut Context<Self>,
        outdated: fn(&Self, &App) -> Vec<T>,
        correct: impl Fn(&T) -> Option<String> + Send + Sync + 'static,
    ) {
        let correct = Arc::new(correct);
        cx.spawn_in(window, async move |this, cx| {
            let (mut before, mut tried) = (Vec::new(), Vec::new());
            loop {
                cx.background_executor().timer(SYNC).await;
                let Ok(outdated) = this.read_with(cx, outdated) else { break };
                // Once is enough: Windows may refuse a value or store it differently.
                tried.retain(|item| outdated.contains(item));
                let due: Vec<T> =
                    outdated.iter().filter(|item| before.contains(*item) && !tried.contains(*item)).cloned().collect();
                tried.extend(due.iter().cloned());
                before = outdated;
                let correct = correct.clone();
                let work = async move { due.iter().filter_map(|item| correct(item)).collect::<Vec<_>>() };
                let refused = cx.background_executor().spawn(work).await;
                if !refused.is_empty() {
                    let error = Notification::error(refused.join("\n"));
                    this.update_in(cx, |_, window, cx| window.push_notification(error, cx)).ok();
                }
            }
        })
        .detach();
    }

    fn step(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let effects = fx::places(self.settings.read(cx));
        let (heard, moved) = self.mixer.update(cx, |mixer, cx| {
            mixer.watch(effects);
            if mixer.step(now) {
                cx.notify();
            }
            (self.visible && mixer.listen(), mixer.faders_to_save(now))
        });
        let mixer = self.mixer.clone();
        self.settings.update(cx, |settings, cx| match mixer.update(cx, |mixer, _| fx::settle(settings, mixer)) {
            Ok(true) => cx.notify(),
            Ok(false) => (),
            Err(e) => log::error!("an effect that was switched off cannot be taken out of the settings: {e}"),
        });
        if heard {
            self.meters.update(cx, |_, cx| cx.notify());
        }
        self.dots.update(cx, |dots, cx| dots.step(self.visible && self.shown == Page::AudioFlow, cx));
        if let Some(faders) = moved
            && let Err(e) = self.settings.update(cx, |settings, _| settings.change(|s| s.faders = faders))
        {
            log::error!("the positions of the faders cannot be saved: {e}");
        }
        self.step_mics(cx);
        self.step_hotkeys(cx);
        // After the hotkeys, because what "Push to talk" mutes at the beginning is silent.
        let sounds = self.mics.sounds(&self.settings.read(cx).mics, self.mixer.read(cx));
        if let Some(player) = &self.sounds {
            sounds.into_iter().for_each(|sound| player.play(sound));
        }
        self.step_tray(now, cx);
    }
}

/// The overlay of this mic tray, whether it is switched on or not.
fn overlay(number: u16, mic: &Mic, mics: &BTreeMap<u16, Mic>, mixer: &Mixer, pictures: &Pictures) -> Overlay {
    let several = mics.values().filter(|mic| mic.is_used()).count() > 1;
    let first = mic.apply_to.first().filter(|_| several);
    let name = first.map(|target| match target {
        Target::Line(line) => mixer.title(*line),
        Target::Cell(..) => names(&[*target], mixer),
    });
    let state = mic.state(mixer);
    let (colour, picture) = (mic_art::colour_of(mic, state), pictures.of(mic, state));
    Overlay { number, name, state, colour, picture, size: mic.size, place: mic.place }
}

#[cfg(test)]
impl Shell {
    /// Every type, 100 items in all, an equalizer on for all buses, and more on for the first strip.
    fn preview_effects(&mut self, kind: usize, window: &mut Window, cx: &mut Context<Self>) {
        use crate::mixer::Line;
        let examples = fx::tests::examples();
        self.settings.update(cx, |settings, cx| {
            let items = (0..100).map(|i| {
                let effect = examples[i % examples.len()].clone();
                (format!("{} {}", effect.kind.title(), i / examples.len() + 1), effect)
            });
            settings.change(|s| s.effects.extend(items)).unwrap();
            self.mixer.update(cx, |mixer, _| {
                let buses = (0..8).map(|bus| (Line::Bus(bus), "6 bands 1"));
                let strip = ["Reverb 1", "Delay 1", "Noise Gate 1", "Limiter 1"].map(|name| (Line::Strip(0), name));
                for (line, name) in buses.chain(strip) {
                    fx::switch_on(settings, mixer, line, name).unwrap();
                }
            });
        });
        if kind < fx::Group::ALL.len() {
            self.go(Page::SoundFx, cx);
            self.fx_page.update(cx, |page, cx| page.preview(kind, window, cx));
        }
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let button = |name: &'static str| Button::new(name).ghost().w_full().justify_start().label(name);
        let page = |name: &'static str, page: Page| {
            let shown = self.shown == page;
            let show = cx.listener(move |this, _, window, cx| this.show(page, window, cx));
            button(name).selected(shown).toggled(shown).on_click(show)
        };
        // Not drawn again when only the layer over it moves.
        let whole = StyleRefinement::default().size_full();
        let above = || StyleRefinement::default().absolute().inset_0();
        let area = div().relative().flex_1().min_w_0().h_full();
        let area = match self.shown {
            Page::Mixer => area.child(self.page.clone().cached(whole)).child(self.meters.clone()),
            Page::AudioFlow => area
                .child(self.flow_page.clone().cached(whole))
                .child(self.lines.clone().cached(above()))
                .child(self.dots.clone().cached(above()))
                .child(self.meters.clone()),
            Page::SoundFx => area.child(self.fx_page.clone().cached(whole)),
            Page::Hotkeys => area.child(self.hotkeys_page.clone().cached(whole)),
            Page::MicTray => area.child(self.mics_page.clone().cached(whole)),
        };
        div()
            .v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(TitleBar::new().child(TITLE))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .v_flex()
                            .flex_none()
                            .w(px(130.))
                            .p_2()
                            .gap_1()
                            .border_r_1()
                            .border_color(cx.theme().border)
                            .child(page("Mixer", Page::Mixer))
                            .child(page("Audio Flow", Page::AudioFlow))
                            .child(button("Audio Map").disabled(true))
                            .child(page("Sound Fx", Page::SoundFx))
                            .child(page("Hotkeys", Page::Hotkeys))
                            .child(page(mics_page::TITLE, Page::MicTray))
                            .child(div().flex_1())
                            .child(
                                button(settings_window::TITLE)
                                    .on_click(cx.listener(|this, _, _, cx| this.open_settings(cx))),
                            ),
                    )
                    .child(area),
            )
    }
}

/// Shown instead of everything else when the settings file is wrong.
pub struct Problem(pub String);

impl Render for Problem {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(TitleBar::new().child(TITLE))
            .child(
                div()
                    .v_flex()
                    .p_8()
                    .gap_4()
                    .child("The settings file has a problem. Correct it or delete it, then start again.")
                    .child(div().font_family("Consolas").text_sm().child(self.0.clone())),
            )
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::device_names::fake::Fake as FakeDevices;
    use crate::hotkeys::{Action, Hotkey, tests::hotkey};
    use crate::keys::fake::{Fake as FakeKeys, key};
    use crate::mic_art;
    use crate::mics::{self, Change, Mic, Stamp, Trays};
    use crate::overlay::{Overlay, Placed, fake::Fake as FakeOverlays};
    use crate::programs::{Endpoint, Listing, Volume};
    use crate::programs::{Item, fake::Fake as FakePrograms};
    use crate::remote::fake::Fake;
    use crate::remote::{Kind, Output, Stage};
    use crate::sounds::fake::Fake as FakeSounds;
    use crate::startup::tests::Key;
    use crate::tray::{MicIcon, fake::Fake as FakeTray};
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{TestAppContext, VisualTestContext, WindowVisibility, base::Root, size};
    use std::collections::BTreeMap;

    /// Opens the whole application on a fake Voicemeeter and lets it read once.
    pub fn open(cx: &mut TestAppContext, remote: Arc<Fake>, width: f32, height: f32) -> AnyWindowHandle {
        let settings = Settings::default();
        open_with(cx, remote, Arc::new(FakeDevices::new(|_| String::new())), settings, width, height)
    }

    pub fn open_with(
        cx: &mut TestAppContext,
        remote: Arc<Fake>,
        devices: Arc<FakeDevices>,
        settings: Settings,
        width: f32,
        height: f32,
    ) -> AnyWindowHandle {
        open_with_programs(cx, remote, devices, Arc::new(FakePrograms::new(&[])), settings, size(px(width), px(height)))
    }

    pub fn open_with_programs(
        cx: &mut TestAppContext,
        remote: Arc<Fake>,
        devices: Arc<FakeDevices>,
        programs: Arc<FakePrograms>,
        settings: Settings,
        size: gpui_kit::Size<gpui_kit::Pixels>,
    ) -> AnyWindowHandle {
        cx.update(gpui_kit::init);
        let window = cx.open_window(size, |window, cx| {
            let shell = cx.new(|cx| Shell::new(Ok(remote), Some(devices), Some(programs), settings, window, cx));
            Root::new(shell, window, cx)
        });
        advance(cx, 300);
        window.into()
    }

    pub fn shell(cx: &mut TestAppContext, window: AnyWindowHandle) -> Entity<Shell> {
        let root = window.downcast::<Root>().unwrap();
        root.read_with(cx, |root, _| root.view().clone().downcast().unwrap()).unwrap()
    }

    /// Presses `key` on a control after reaching it with the Tab key.
    pub fn press_on(window: &mut Window, id: impl Into<gpui_kit::ElementId>, key: &str, cx: &mut App) {
        let id = id.into();
        for _ in 0..300 {
            if window.find(id.clone()).focused() == Some(true) {
                return window.press(key, cx);
            }
            window.press("tab", cx);
        }
        panic!("the Tab key does not reach {id:?}");
    }

    pub fn advance(cx: &mut TestAppContext, ms: u64) {
        for _ in 0..ms / 20 {
            cx.executor().advance_clock(STEP);
            cx.run_until_parked();
        }
    }

    #[gpui_kit::test]
    fn the_sidebar_switches_between_the_pages(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::potato());
        let window = open(cx, fake.clone(), 1900., 1000.);
        let mut act = |action: &mut dyn FnMut(&mut Window, &mut App)| {
            cx.update_window(window, |_, window, cx| {
                window.render_frame(cx);
                action(window, cx);
            })
            .unwrap();
            advance(cx, 300);
        };
        // Which page is there, and which is marked as the current one.
        let check = |w: &Window, flow: bool| {
            assert_eq!(w.try_find(("cell", 0usize)).is_some(), !flow);
            assert_eq!(w.try_find(("flow-section", 0usize)).is_some(), flow);
            assert_eq!(["Mixer", "Audio Flow"].map(|page| w.find(page).checked()), [Some(!flow), Some(flow)]);
            assert!(w.try_find(("add-source", 5usize)).is_none());
        };
        act(&mut |w, _| check(w, false));
        act(&mut |w, cx| w.click(("expand", 5usize), cx));
        act(&mut |w, cx| {
            assert!(w.try_find(("add-source", 5usize)).is_some());
            w.click("Audio Flow", cx);
        });
        act(&mut |w, _| check(w, true));
        // The strip is closed again.
        act(&mut |w, cx| press_on(w, "Mixer", "enter", cx));
        act(&mut |w, _| check(w, false));
        act(&mut |w, cx| press_on(w, "Audio Flow", "space", cx));
        act(&mut |w, _| check(w, true));
        act(&mut |w, cx| {
            assert_eq!(w.find("Audio Map").disabled(), Some(true));
            w.click("Audio Map", cx);
        });
        act(&mut |w, _| check(w, true));
        for keyboard in [false, true] {
            act(&mut |w, cx| {
                if keyboard { press_on(w, "Sound Fx", "enter", cx) } else { w.click("Sound Fx", cx) }
            });
            act(&mut |w, cx| {
                assert!(w.try_find("fx-page").is_some() && w.try_find(("flow-section", 0usize)).is_none());
                assert_eq!(["Audio Flow", "Sound Fx"].map(|page| w.find(page).checked()), [Some(false), Some(true)]);
                w.click("Audio Flow", cx);
            });
            act(&mut |w, _| check(w, true));
        }
        // It needs no Voicemeeter.
        fake.state().online = false;
        act(&mut |w, cx| w.click("Sound Fx", cx));
        act(&mut |w, _| assert!(w.try_find("fx-page").is_some() && w.try_find("message").is_none()));
        assert_eq!(fake.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn the_grid_gives_way_to_a_message_and_returns(cx: &mut TestAppContext) {
        let fake = Arc::new(Fake::potato());
        let window = open(cx, fake.clone(), 1500., 900.);
        let shows_grid = |cx: &mut TestAppContext| {
            advance(cx, 40);
            cx.update_window(window, |_, window, cx| {
                window.render_frame(cx);
                let grid = window.try_find(("cell", 0usize)).is_some();
                assert_ne!(grid, window.try_find("message").is_some());
                grid
            })
            .unwrap()
        };
        assert!(shows_grid(cx));
        fake.state().online = false;
        assert!(!shows_grid(cx));
        fake.state().online = true;
        assert!(shows_grid(cx));
        assert_eq!(fake.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn windows_follows_the_names_of_voicemeeter(cx: &mut TestAppContext) {
        let path = std::env::temp_dir().join(format!("vmr-names-{}.toml", std::process::id()));
        let start = |cx: &mut TestAppContext, choice| {
            let mut settings = Settings::load(&path).unwrap();
            settings.change(|s| s.windows_rename = choice).unwrap();
            let fake = Arc::new(Fake::potato());
            // Both were renamed while the application was closed. The other devices have their original names.
            fake.put_text("Strip[5].Label", "Main PC");
            let devices = Arc::new(FakeDevices::new(|line| match line {
                Line::Bus(4) => "Old".into(),
                line => original_name(line),
            }));
            open_with(cx, fake.clone(), devices.clone(), settings, 1500., 900.);
            (fake, devices)
        };
        let take = |devices: &FakeDevices| std::mem::take(&mut *devices.renames.lock().unwrap());
        for choice in [WindowsRename::Ask, WindowsRename::VoicemeeterOnly] {
            let (_, devices) = start(cx, choice);
            advance(cx, 5000);
            assert_eq!(take(&devices), [""; 0], "{choice:?}");
        }

        let (fake, devices) = start(cx, WindowsRename::Both);
        advance(cx, 3000);
        assert_eq!(take(&devices), ["Strip(5)=Main PC", "Bus(4)=Voicemeeter Out A5"]);
        // A name that is still being changed is not passed on.
        for name in ["G", "Ga", "Gam", "Game"] {
            fake.put_text("Strip[6].Label", name);
            advance(cx, 700);
        }
        advance(cx, 3000);
        assert_eq!(take(&devices), ["Strip(6)=Game"]);
        // Voicemeeter wins over Windows, each time.
        for _ in 0..2 {
            devices.rename("Strip(6)", "Other").unwrap();
            advance(cx, 3000);
            assert_eq!(take(&devices), ["Strip(6)=Other", "Strip(6)=Game"]);
        }
        // A refused name is not tried again and again.
        *devices.refuse.lock().unwrap() = Some("no".into());
        fake.put_text("Strip[6].Label", "Refused");
        advance(cx, 3000);
        *devices.refuse.lock().unwrap() = None;
        advance(cx, 3000);
        assert_eq!(take(&devices), [""; 0]);
        // Without Voicemeeter, its names are unknown.
        fake.state().online = false;
        advance(cx, 100);
        fake.put_text("Strip[6].Label", "Offline");
        advance(cx, 3000);
        assert_eq!(take(&devices), [""; 0]);
        assert_eq!(fake.take_writes(), [""; 0]);
        std::fs::remove_file(path).unwrap();
    }

    #[gpui_kit::test]
    fn chosen_formats_are_set_again(cx: &mut TestAppContext) {
        let path = std::env::temp_dir().join(format!("vmr-formats-{}.toml", std::process::id()));
        let mut settings = Settings::load(&path).unwrap();
        let chosen = SavedFormat { bits: 16, rate: 44100 };
        // The second one is not among the formats of the device.
        let impossible = SavedFormat { bits: 32, rate: 8000 };
        settings.set_format(Line::Strip(5), chosen);
        settings.set_format(Line::Bus(2), impossible);
        let fake = Arc::new(Fake::potato());
        fake.state().online = false;
        let devices = Arc::new(FakeDevices::new(original_name));
        let window = open_with(cx, fake.clone(), devices.clone(), settings, 1500., 900.);
        let take = || std::mem::take(&mut *devices.format_changes.lock().unwrap());
        advance(cx, 3000);
        assert_eq!(take(), [""; 0], "changed without Voicemeeter");
        fake.state().online = true;
        advance(cx, 3000);
        assert_eq!(take(), ["Strip(5)=2 channels, 16 bit, 44100 Hz (CD Quality)"]);
        // The impossible one is reported once and not tried again.
        advance(cx, 3000);
        assert_eq!(devices.format_reads.lock().unwrap().iter().filter(|id| *id == "Bus(2)").count(), 1);
        let shown = cx.update_window(window, |_, window, cx| window.notifications(cx).len()).unwrap();
        assert_eq!(shown, 1);
        // Something else changes a chosen format and one that was never chosen.
        for id in ["Strip(5)", "Strip(6)"] {
            let other = devices.formats(id).unwrap().available[1];
            devices.set_format(id, &other).unwrap();
        }
        take();
        advance(cx, 3000);
        assert_eq!(take(), ["Strip(5)=2 channels, 16 bit, 44100 Hz (CD Quality)"]);
    }

    #[gpui_kit::test]
    fn another_buffer_than_the_saved_one_is_told_but_not_changed(cx: &mut TestAppContext) {
        for (now, expected) in [(6144, 1), (3072, 0)] {
            let mut settings = Settings::default();
            settings.set_buffer(5, 3072);
            let (fake, devices) = (Arc::new(Fake::potato()), Arc::new(FakeDevices::new(original_name)));
            devices.buffers.lock().unwrap()[5] = now;
            let window = open_with(cx, fake.clone(), devices.clone(), settings, 1500., 900.);
            let shown = cx.update_window(window, |_, window, cx| window.notifications(cx).len()).unwrap();
            assert_eq!(shown, expected);
            assert_eq!((devices.buffer(5), fake.take_writes()), (Ok(now), vec![]));
        }
    }

    #[gpui_kit::test]
    fn output_devices_are_read_again_only_after_a_notification(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let fake = Arc::new(Fake::potato());
        fake.put_text("Bus[0].device.name", "Speakers");
        fake.state().outputs = vec![Output { name: "Speakers".into(), kind: Kind::Wdm }];
        let devices = Arc::new(FakeDevices::new(|_| String::new()));
        let settings = Settings::default();
        let window =
            cx.add_window(|window, cx| Shell::new(Ok(fake.clone()), Some(devices.clone()), None, settings, window, cx));
        let shell = window.root(cx).unwrap();
        let available =
            |cx: &mut TestAppContext| shell.read_with(cx, |s, cx| s.mixer.read(cx).device_available(Line::Bus(0)));
        advance(cx, 300);
        assert!(available(cx));
        fake.state().outputs.clear();
        advance(cx, 2000);
        assert!(available(cx), "read again without a notification");
        devices.changed().store(true, Ordering::Release);
        advance(cx, 300);
        assert!(!available(cx));
    }

    /// The application with an icon in the tray, hotkeys and a settings file of its own.
    pub struct WithTray {
        pub window: AnyWindowHandle,
        /// Weak, so that it goes away with the window.
        pub shell: WeakEntity<Shell>,
        pub tray: Rc<FakeTray>,
        pub overlays: Rc<FakeOverlays>,
        pub sounds: Rc<FakeSounds>,
        pub keys: Rc<FakeKeys>,
        pub fake: Arc<Fake>,
        devices: Arc<FakeDevices>,
        pub path: std::path::PathBuf,
    }

    impl Drop for WithTray {
        fn drop(&mut self) {
            _ = std::fs::remove_file(&self.path);
        }
    }

    impl WithTray {
        pub fn new(cx: &mut TestAppContext, name: &str, hidden: bool, change: impl FnOnce(&mut Settings)) -> Self {
            let path = std::env::temp_dir().join(format!("vmr-tray-{name}-{}.toml", std::process::id()));
            Self::at(cx, path, hidden, change)
        }

        /// With this settings file, which is new.
        pub fn at(
            cx: &mut TestAppContext,
            path: std::path::PathBuf,
            hidden: bool,
            change: impl FnOnce(&mut Settings),
        ) -> Self {
            _ = std::fs::remove_file(&path);
            let mut settings = Settings::load(&path).unwrap();
            settings.change(change).unwrap();
            let (fake, tray) = (Arc::new(Fake::potato()), Rc::new(FakeTray::new()));
            let devices = Arc::new(FakeDevices::new(original_name));
            devices.buffers.lock().unwrap()[5] = 6144;
            cx.update(gpui_kit::init);
            let (keys, overlays) = (Rc::new(FakeKeys::default()), Rc::new(FakeOverlays::default()));
            let (shown, sounds) = (overlays.clone(), Rc::new(FakeSounds::default()));
            let player = sounds.clone();
            let (remote, names, icon, watched) = (fake.clone(), devices.clone(), tray.clone(), keys.clone());
            let window = cx.open_window(size(px(1500.), px(900.)), |window, cx| {
                let shell = cx.new(|cx| {
                    let mut shell = Shell::new(Ok(remote), Some(names), None, settings, window, cx);
                    shell.use_tray(icon, hidden);
                    shell.use_overlays(shown);
                    shell.use_sounds(player);
                    shell.use_keys(watched);
                    shell
                });
                Root::new(shell, window, cx)
            });
            let (window, shell) = (window.into(), shell(cx, window.into()).downgrade());
            let this = Self { window, shell, tray, overlays, sounds, keys, fake, devices, path };
            if hidden {
                this.see(cx, false);
            }
            advance(cx, 300);
            this
        }

        /// What Windows reports after hiding and showing.
        pub fn see(&self, cx: &mut TestAppContext, visible: bool) {
            let visibility = if visible { WindowVisibility::Visible } else { WindowVisibility::Hidden };
            VisualTestContext::from_window(self.window, cx).simulate_visibility_change(visibility);
            cx.run_until_parked();
        }

        /// The window's ×. Returns whether the window is gone.
        pub fn close(&self, cx: &mut TestAppContext) -> bool {
            let gone = VisualTestContext::from_window(self.window, cx).simulate_close();
            advance(cx, 40);
            if !gone && self.tray.added.get() {
                self.see(cx, false);
            }
            gone
        }

        pub fn act<R>(
            &self,
            cx: &mut TestAppContext,
            act: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>) -> R,
        ) -> R {
            let result = cx
                .update_window(self.window, |_, window, cx| {
                    window.render_frame(cx);
                    self.shell.update(cx, |shell, cx| act(shell, window, cx)).unwrap()
                })
                .unwrap();
            self.fake.tick(20);
            advance(cx, 20);
            result
        }

        pub fn open(&self, cx: &mut TestAppContext) {
            self.act(cx, |shell, window, cx| shell.open(window, cx));
            self.see(cx, true);
        }

        pub fn click(&self, cx: &mut TestAppContext, id: impl Into<gpui_kit::ElementId>) {
            cx.update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                window.click(id, cx);
            })
            .unwrap();
            advance(cx, 300);
        }

        pub fn finds(&self, cx: &mut TestAppContext, id: impl Into<gpui_kit::ElementId>) -> bool {
            cx.update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                window.try_find(id).is_some()
            })
            .unwrap()
        }

        /// A new item on the Sound Fx page that is not saved.
        pub fn leave_unsaved(&self, cx: &mut TestAppContext) {
            self.click(cx, "Sound Fx");
            self.act(cx, |shell, window, cx| shell.fx_page.update(cx, |page, cx| page.start_new(window, cx)));
            advance(cx, 100);
            assert!(self.unsaved(cx));
        }

        fn unsaved(&self, cx: &mut TestAppContext) -> bool {
            self.act(cx, |shell, _, cx| shell.fx_page.read(cx).is_unsaved(cx))
        }
    }

    const STILL: &str = crate::tray::STILL_RUNNING;

    #[gpui_kit::test]
    fn the_icon_brings_the_window_to_the_front(cx: &mut TestAppContext) {
        let app = WithTray::new(cx, "open", false, |s| s.tray_notice_shown = true);
        app.click(cx, "Audio Flow");
        app.tray.take();
        // Behind others or in front, then minimized, then hidden. The page stays.
        app.open(cx);
        app.open(cx);
        app.see(cx, false);
        app.open(cx);
        assert_eq!(app.tray.take(), ["show"; 3]);
        assert!(!app.close(cx));
        app.open(cx);
        assert_eq!(app.tray.take(), ["hide", "show"]);
        assert!(app.finds(cx, ("flow-section", 0usize)));
        assert_eq!(app.fake.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn closing_hides_the_window_if_there_is_an_icon(cx: &mut TestAppContext) {
        let app = WithTray::new(cx, "hide", false, |_| ());
        app.tray.take();
        app.act(cx, |shell, _, cx| shell.page.update(cx, |page, cx| page.open_properties(Line::Strip(6), cx)));
        advance(cx, 100);
        assert_eq!(cx.windows().len(), 2);
        assert!(!app.close(cx));
        assert_eq!(cx.windows(), [app.window], "small windows close");
        assert_eq!(app.tray.take(), ["hide", STILL]);
        assert!(Settings::load(&app.path).unwrap().tray_notice_shown);
        for _ in 0..20 {
            app.open(cx);
            assert!(!app.close(cx));
        }
        assert_eq!(app.tray.take(), ["show", "hide"].repeat(20), "the notification comes once");
        assert_eq!(app.fake.take_writes(), [""; 0]);
        assert_eq!(*app.devices.renames.lock().unwrap(), [""; 0]);

        app.open(cx);
        app.tray.added.set(false);
        assert!(app.close(cx), "it would run without a window and an icon");
    }

    #[gpui_kit::test]
    fn unsaved_changes_survive_hiding(cx: &mut TestAppContext) {
        let app = WithTray::new(cx, "unsaved", false, |_| ());
        app.leave_unsaved(cx);
        assert!(!app.close(cx));
        assert!(!app.finds(cx, "save-changes"), "asked although nothing is lost");
        app.open(cx);
        assert!(app.unsaved(cx));
    }

    #[gpui_kit::test]
    fn work_goes_on_while_hidden(cx: &mut TestAppContext) {
        let app = WithTray::new(cx, "work", false, |s| {
            s.windows_rename = WindowsRename::Both;
            s.set_format(Line::Strip(5), SavedFormat { bits: 16, rate: 44100 });
        });
        advance(cx, 3000);
        app.devices.renames.lock().unwrap().clear();
        app.devices.format_changes.lock().unwrap().clear();
        assert!(!app.close(cx));
        let reads = app.fake.state().level_reads;
        app.fake.put_text("Strip[6].Label", "Game");
        let other = app.devices.formats("Strip(5)").unwrap().available[1];
        app.devices.set_format("Strip(5)", &other).unwrap();
        advance(cx, 3000);
        assert_eq!(*app.devices.renames.lock().unwrap(), ["Strip(6)=Game"]);
        assert_eq!(
            app.devices.format_changes.lock().unwrap().last().unwrap(),
            "Strip(5)=2 channels, 16 bit, 44100 Hz (CD Quality)"
        );
        assert_eq!(app.fake.state().level_reads, reads, "levels are read although nobody sees them");
        // Lost and found again.
        app.fake.state().online = false;
        advance(cx, 100);
        app.open(cx);
        assert!(app.finds(cx, "message"));
        assert!(!app.close(cx));
        app.fake.state().online = true;
        advance(cx, 100);
        app.open(cx);
        assert!(app.finds(cx, ("cell", 0usize)));
        advance(cx, 100);
        assert!(app.fake.state().level_reads > reads);
    }

    #[gpui_kit::test]
    fn it_never_stays_without_window_and_icon(cx: &mut TestAppContext) {
        let app = WithTray::new(cx, "unseen", false, |s| s.tray_notice_shown = true);
        app.tray.take();
        // Minimized is not hidden: the taskbar button is there.
        app.tray.added.set(false);
        app.see(cx, false);
        advance(cx, 40_000);
        assert_eq!(app.tray.take(), [""; 0]);
        app.tray.added.set(true);
        app.open(cx);
        assert!(!app.close(cx));
        app.tray.take();
        // Shorter, as while the taskbar restarts.
        for _ in 0..3 {
            app.tray.added.set(false);
            advance(cx, 20_000);
            app.tray.added.set(true);
            advance(cx, 40);
        }
        assert_eq!(app.tray.take(), [""; 0]);
        app.tray.added.set(false);
        advance(cx, 31_000);
        assert_eq!(app.tray.take(), ["show"]);
    }

    #[gpui_kit::test]
    fn the_settings_have_one_window(cx: &mut TestAppContext) {
        let app = WithTray::new(cx, "settings", false, |_| ());
        app.leave_unsaved(cx);
        app.act(cx, |shell, _, cx| shell.startup_changed(cx));
        assert!(!app.finds(cx, "Hardware acceleration"));
        app.act(cx, |shell, _, cx| {
            shell.open_settings(cx);
            shell.open_settings(cx);
        });
        advance(cx, 100);
        app.click(cx, "Settings");
        assert_eq!(cx.windows().len(), 2);
        assert!(app.unsaved(cx) && app.act(cx, |shell, _, _| shell.shown == Page::SoundFx), "the page has changed");
        let (window, view) = app.shell.read_with(cx, |shell, _| shell.settings_window.clone()).unwrap().unwrap();
        assert_eq!(cx.update(|cx| cx.active_window()), Some(window));

        // The menu of the icon changes the same setting.
        let key = Key::new("menu");
        view.update(cx, |view, cx| view.use_list(key.startup(), cx)).unwrap();
        for on in [true, false] {
            key.startup().switch(on).unwrap();
            app.act(cx, |shell, _, cx| shell.startup_changed(cx));
            assert_eq!(view.read_with(cx, |view, _| view.startup()).unwrap(), on);
        }
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.click("Hardware acceleration", cx);
        })
        .unwrap();
        advance(cx, 100);
        assert!(!Settings::load(&app.path).unwrap().hardware_acceleration);
        assert_eq!(app.fake.take_writes(), [""; 0]);
        assert_eq!(*app.devices.renames.lock().unwrap(), [""; 0]);

        assert!(!app.close(cx));
        assert_eq!(cx.windows(), [app.window], "it stays without the main window");
        app.open(cx);
        app.click(cx, "Settings");
        assert_eq!(cx.windows().len(), 2);
    }

    #[gpui_kit::test]
    fn closing_does_what_the_user_chose(cx: &mut TestAppContext) {
        for (icon, keep) in [(true, true), (true, false), (false, true), (false, false)] {
            let app = WithTray::new(cx, "choice", false, |s| s.keep_in_tray = keep);
            app.tray.added.set(icon);
            app.tray.take();
            let hides = icon && keep;
            assert_eq!(app.close(cx), !hides, "icon {icon}, keep {keep}");
            assert_eq!(app.tray.take(), if hides { vec!["hide", STILL] } else { vec![] });
        }
        // The next × follows a change.
        let app = WithTray::new(cx, "next", false, |s| s.tray_notice_shown = true);
        for keep in [true, false, true] {
            app.act(cx, |shell, _, cx| {
                shell.settings.update(cx, |settings, _| settings.change(|s| s.keep_in_tray = keep)).unwrap()
            });
            assert_eq!(app.close(cx), !keep);
        }
    }

    #[gpui_kit::test]
    fn closing_for_good_asks_about_unsaved_changes(cx: &mut TestAppContext) {
        for icon in [true, false] {
            for (answer, ends) in [("save-changes", true), ("discard-changes", true), ("keep-editing", false)] {
                let app = WithTray::new(cx, &format!("ask-{answer}"), false, |s| s.keep_in_tray = false);
                app.tray.added.set(icon);
                app.leave_unsaved(cx);
                // Minimized, and closed from the taskbar.
                app.see(cx, false);
                app.tray.take();
                assert!(!app.close(cx));
                assert_eq!(app.tray.take(), ["show"], "{answer}: the question cannot be seen");
                app.see(cx, true);
                app.click(cx, answer);
                advance(cx, 600);
                assert_eq!(!cx.windows().contains(&app.window), ends, "{answer}");
                if !ends {
                    assert!(app.unsaved(cx));
                }
            }
        }
    }

    #[gpui_kit::test]
    fn exit_ends_the_application(cx: &mut TestAppContext) {
        for hidden in [false, true] {
            let app = WithTray::new(cx, "exit", false, |_| ());
            if hidden {
                app.close(cx);
            }
            app.tray.take();
            app.act(cx, |shell, window, cx| shell.exit(window, cx));
            advance(cx, 40);
            assert!(!cx.windows().contains(&app.window));
            assert_eq!(app.tray.take(), [""; 0], "the window appears");
        }
    }

    #[gpui_kit::test]
    fn exit_asks_about_unsaved_changes(cx: &mut TestAppContext) {
        for (answer, ends) in [("save-changes", true), ("discard-changes", true), ("keep-editing", false)] {
            let app = WithTray::new(cx, answer, false, |s| s.tray_notice_shown = true);
            app.leave_unsaved(cx);
            assert!(!app.close(cx));
            app.tray.take();
            for _ in 0..2 {
                app.act(cx, |shell, window, cx| shell.exit(window, cx));
            }
            assert!(app.tray.take().contains(&"show".into()), "{answer}: the question cannot be seen");
            app.see(cx, true);
            app.click(cx, answer);
            advance(cx, 600);
            assert_eq!(!cx.windows().contains(&app.window), ends, "{answer}");
            if !ends {
                assert!(!app.finds(cx, answer), "asked twice");
                assert!(app.unsaved(cx) && !app.close(cx));
            }
        }
    }

    #[gpui_kit::test]
    fn exit_finishes_a_change_that_has_begun(cx: &mut TestAppContext) {
        for by_closing in [false, true] {
            finishes_a_change(cx, by_closing);
        }
    }

    fn finishes_a_change(cx: &mut TestAppContext, by_closing: bool) {
        let app = WithTray::new(cx, "finish", false, |s| {
            s.tray_notice_shown = true;
            s.keep_in_tray = !by_closing;
            let loud = fx::Effect { values: vec![12., 12., 12.], ..fx::Effect::new(fx::Type::Tone) };
            s.effects.insert("Loud".into(), loud);
        });
        if !by_closing {
            assert!(!app.close(cx));
        }
        app.act(cx, |shell, _, cx| {
            shell.settings.update(cx, |settings, cx| {
                shell.mixer.update(cx, |mixer, _| fx::switch_on(settings, mixer, Line::Strip(5), "Loud")).unwrap();
            })
        });
        if by_closing {
            assert!(!app.close(cx));
        } else {
            app.act(cx, |shell, window, cx| shell.exit(window, cx));
        }
        assert!(cx.windows().contains(&app.window) && app.fake.number("Strip[5].EQGain1") < 12.);
        for _ in 0..50 {
            app.fake.tick(20);
            advance(cx, 20);
        }
        assert!(!cx.windows().contains(&app.window));
        assert_eq!(app.fake.number("Strip[5].EQGain1"), 12.);
        assert!(!app.tray.take().contains(&"show".into()));
    }

    impl WithTray {
        fn event(&self, cx: &mut TestAppContext, event: keys::Event) {
            self.act(cx, |shell, window, cx| shell.key_event(event, window, cx));
        }

        pub fn press(&self, cx: &mut TestAppContext, name: &str) {
            self.event(cx, keys::Event::Down(key(name)));
        }

        pub fn release(&self, cx: &mut TestAppContext, name: &str) {
            self.event(cx, keys::Event::Up(key(name)));
        }

        pub fn choose(&self, cx: &mut TestAppContext, names: &[&str]) {
            self.event(cx, keys::Event::Chosen(names.iter().map(|name| key(name)).collect()));
        }

        fn set_hotkeys(&self, cx: &mut TestAppContext, hotkeys: &[Hotkey]) {
            self.act(cx, |shell, _, cx| {
                shell.settings.update(cx, |settings, _| settings.change(|s| s.hotkeys = hotkeys.into())).unwrap()
            });
            advance(cx, 60);
        }
    }

    const MIC: Target = Target::Line(Line::Strip(0));
    const STREAM: Target = Target::Line(Line::Bus(6));
    const IN_B1: Target = Target::Cell(0, 5);

    #[gpui_kit::test]
    fn a_key_mutes_like_a_click(cx: &mut TestAppContext) {
        let app = WithTray::new(cx, "key-toggle", false, |s| {
            s.hotkeys = vec![hotkey(Action::ToggleMute, ["Ctrl", "F13"], &[MIC, STREAM, IN_B1])];
        });
        assert_eq!(app.keys.take(), ["watch [Ctrl, F13]"]);
        app.fake.put("Strip[0].B1", 1.);
        advance(cx, 40);
        for hidden in [false, true] {
            if hidden {
                assert!(!app.close(cx));
            }
            app.press(cx, "Ctrl");
            assert_eq!(app.fake.take_writes(), [""; 0]);
            app.press(cx, "F13");
            assert_eq!(app.fake.take_writes(), ["Bus[6].Mute=1", "Strip[0].B1=0", "Strip[0].Mute=1"]);
            let cell = |shell: &mut Shell, _: &mut Window, cx: &mut Context<Shell>| shell.mixer.read(cx).cell(0, 5);
            assert_eq!(app.act(cx, cell), Cell::Muted, "an empty cell would hide it");
            app.release(cx, "F13");
            assert_eq!(app.fake.take_writes(), [""; 0]);
            app.press(cx, "F13");
            assert_eq!(app.fake.take_writes(), ["Bus[6].Mute=0", "Strip[0].B1=1", "Strip[0].Mute=0"]);
            app.release(cx, "F13");
            app.release(cx, "Ctrl");
        }
        // Without Voicemeeter nothing happens, also not later.
        app.fake.state().online = false;
        advance(cx, 40);
        app.press(cx, "Ctrl");
        app.press(cx, "F13");
        app.release(cx, "F13");
        app.fake.state().online = true;
        advance(cx, 200);
        assert_eq!(app.fake.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn only_keys_of_hotkeys_are_watched(cx: &mut TestAppContext) {
        let app = WithTray::new(cx, "key-watch", false, |_| ());
        advance(cx, 1000);
        assert_eq!(app.keys.take(), [""; 0]);
        app.set_hotkeys(cx, &[hotkey(Action::ToggleMute, ["F13"], &[])]);
        assert_eq!(app.keys.take(), [""; 0], "it cannot act yet");
        app.set_hotkeys(cx, &[hotkey(Action::ToggleMute, ["F13"], &[MIC]), hotkey(Action::OpenMixer, ["F14"], &[])]);
        assert_eq!(app.keys.take(), ["watch [F13, F14]"]);
        app.set_hotkeys(cx, &[]);
        assert_eq!(app.keys.take(), ["watch []"]);
    }

    #[gpui_kit::test]
    fn push_to_talk_is_muted_from_the_start(cx: &mut TestAppContext) {
        let talk = hotkey(Action::PushToTalk, ["F13"], &[MIC]);
        let app = WithTray::new(cx, "key-talk", false, |s| s.hotkeys = vec![talk.clone()]);
        assert_eq!(app.fake.take_writes(), ["Strip[0].Mute=1"]);
        // As fast as possible, before Voicemeeter has confirmed anything.
        for _ in 0..100 {
            app.shell
                .update(cx, |shell, cx| {
                    for down in [true, false] {
                        let key = key("F13");
                        let mixer = shell.mixer.read(cx);
                        let commands = if down {
                            shell.hotkeys.press(key, |target| is_muted(target, mixer))
                        } else {
                            shell.hotkeys.release(key, false)
                        };
                        shell.mute(commands, cx);
                        if down {
                            shell.step(cx);
                        }
                    }
                })
                .unwrap();
            app.fake.tick(20);
            advance(cx, 20);
        }
        app.fake.tick(20);
        // A mute right after an unmute is watched for half a second.
        advance(cx, 600);
        let writes = app.fake.take_writes();
        assert_eq!(writes, ["Strip[0].Mute=0", "Strip[0].Mute=1"].repeat(100));
        // The user opens it by hand, and Voicemeeter goes and comes back.
        app.fake.put("Strip[0].Mute", 0.);
        advance(cx, 1000);
        assert_eq!(app.fake.take_writes(), [""; 0]);
        app.fake.state().online = false;
        advance(cx, 40);
        app.fake.state().online = true;
        advance(cx, 40);
        assert_eq!(app.fake.take_writes(), ["Strip[0].Mute=1"]);
        app.fake.tick(20);
        // From the moment it is complete.
        app.set_hotkeys(cx, &[talk.clone(), hotkey(Action::PushToTalk, [], &[IN_B1, STREAM])]);
        assert_eq!(app.fake.take_writes(), [""; 0]);
        app.set_hotkeys(cx, &[talk, hotkey(Action::PushToTalk, ["F14"], &[IN_B1, STREAM])]);
        assert_eq!(app.fake.take_writes(), ["Bus[6].Mute=1"], "the cell is off already");
    }

    #[gpui_kit::test]
    fn exit_flushes_a_release_before_the_next_step(cx: &mut TestAppContext) {
        let app = WithTray::new(cx, "key-release-exit", false, |s| {
            s.hotkeys = vec![hotkey(Action::PushToTalk, ["F13"], &[MIC])];
        });
        app.press(cx, "F13");
        app.fake.tick(20);
        assert_eq!(app.fake.number("Strip[0].Mute"), 0.);
        app.act(cx, |shell, window, cx| {
            shell.key_event(keys::Event::Up(key("F13")), window, cx);
            shell.exit(window, cx);
        });
        assert_eq!(app.fake.number("Strip[0].Mute"), 1.);
    }

    #[gpui_kit::test]
    fn a_late_unmute_cannot_hide_an_ignored_release(cx: &mut TestAppContext) {
        let app = WithTray::new(cx, "key-late", false, |s| {
            s.hotkeys = vec![hotkey(Action::PushToTalk, ["F13"], &[MIC])];
        });
        app.press(cx, "F13");
        app.fake.state().deaf = true;
        // The old mute is still reported for two steps after the release.
        app.shell
            .update(cx, |shell, cx| {
                let commands = shell.hotkeys.release(key("F13"), false);
                shell.mute(commands, cx);
            })
            .unwrap();
        advance(cx, 40);
        assert_eq!(app.fake.take_writes(), ["Strip[0].Mute=1", "Strip[0].Mute=0", "Strip[0].Mute=1"]);
        app.fake.tick(20);
        advance(cx, 900);
        app.fake.tick(20);
        assert_eq!(app.fake.number("Strip[0].Mute"), 1.);
    }

    #[gpui_kit::test]
    fn a_guessed_release_retries_an_ignored_mute(cx: &mut TestAppContext) {
        let app = WithTray::new(cx, "key-deaf", true, |s| {
            s.hotkeys = vec![hotkey(Action::PushToTalk, ["F13"], &[MIC])];
        });
        app.press(cx, "F13");
        app.fake.tick(20);
        advance(cx, 40);
        assert_eq!(app.fake.number("Strip[0].Mute"), 0.);
        app.fake.state().deaf = true;
        app.event(cx, keys::Event::Guess(key("F13")));
        advance(cx, 900);
        app.fake.tick(20);
        assert_eq!(app.fake.number("Strip[0].Mute"), 1.);
    }

    #[gpui_kit::test]
    fn an_unreadable_talk_target_is_muted_when_it_returns(cx: &mut TestAppContext) {
        let app = WithTray::new(cx, "key-missing", false, |s| {
            s.hotkeys = vec![hotkey(Action::PushToTalk, ["F13"], &[MIC])];
        });
        app.press(cx, "F13");
        app.fake.tick(20);
        assert_eq!(app.fake.number("Strip[0].Mute"), 0.);
        app.fake.state().unreadable.insert("Strip[0].Mute".into());
        advance(cx, 40);
        app.fake.take_writes();
        app.release(cx, "F13");
        assert!(app.fake.take_writes().is_empty());
        app.fake.state().unreadable.clear();
        advance(cx, 60);
        app.fake.tick(20);
        assert_eq!(app.fake.number("Strip[0].Mute"), 1.);
    }

    #[gpui_kit::test]
    fn offline_presses_leave_muted_cells_visible(cx: &mut TestAppContext) {
        let app = WithTray::new(cx, "key-offline-cell", false, |s| {
            s.hotkeys = vec![hotkey(Action::ToggleMute, ["F13"], &[IN_B1])];
        });
        app.fake.put("Strip[0].B1", 1.);
        advance(cx, 40);
        app.press(cx, "F13");
        app.release(cx, "F13");
        let cell = |shell: &mut Shell, _: &mut Window, cx: &mut Context<Shell>| shell.mixer.read(cx).cell(0, 5);
        assert_eq!(app.act(cx, cell), Cell::Muted);
        app.fake.state().online = false;
        advance(cx, 40);
        app.press(cx, "F13");
        app.release(cx, "F13");
        app.fake.state().online = true;
        advance(cx, 40);
        assert_eq!(app.fake.take_writes(), ["Strip[0].B1=0"]);
        assert_eq!(app.act(cx, cell), Cell::Muted);
    }

    #[gpui_kit::test]
    fn nothing_stays_open_when_the_hotkey_ends(cx: &mut TestAppContext) {
        let talk = || hotkey(Action::PushToTalk, ["F13"], &[MIC]);
        type End = fn(&WithTray, &mut TestAppContext);
        let ends: [(&str, End); 6] = [
            ("closed", |app, cx| {
                assert!(app.close(cx));
                app.act(cx, |_, window, _| window.remove_window());
            }),
            ("exit", |app, cx| app.act(cx, |shell, window, cx| shell.exit(window, cx))),
            ("started again", |_, cx| cx.update(|cx| cx.shutdown())),
            ("deleted", |app, cx| app.set_hotkeys(cx, &[])),
            ("changed", |app, cx| app.set_hotkeys(cx, &[hotkey(Action::PushToTalk, ["F14"], &[MIC])])),
            ("guessed", |app, cx| app.event(cx, keys::Event::Guess(key("F13")))),
        ];
        for (name, end) in ends {
            let app = WithTray::new(cx, "key-end", false, |s| {
                s.hotkeys = vec![talk()];
                s.keep_in_tray = false;
            });
            app.press(cx, "F13");
            app.fake.tick(20);
            advance(cx, 40);
            assert_eq!(app.fake.take_writes(), ["Strip[0].Mute=1", "Strip[0].Mute=0"]);
            end(&app, cx);
            assert_eq!(app.fake.take_writes(), ["Strip[0].Mute=1"], "{name}");
        }
        // Hiding is not the end.
        let app = WithTray::new(cx, "key-hide", false, |s| s.hotkeys = vec![talk()]);
        app.press(cx, "F13");
        app.fake.tick(20);
        advance(cx, 40);
        app.fake.take_writes();
        assert!(!app.close(cx));
        assert_eq!(app.fake.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn a_key_opens_a_page(cx: &mut TestAppContext) {
        let app = WithTray::new(cx, "key-page", false, |s| {
            s.tray_notice_shown = true;
            s.hotkeys = vec![hotkey(Action::OpenMixer, ["F13"], &[]), hotkey(Action::OpenAudioFlow, ["F14"], &[])];
        });
        let shown = |cx: &mut TestAppContext| app.act(cx, |shell, _, _| shell.shown);
        app.fake.state().online = false;
        advance(cx, 40);
        for hidden in [false, true] {
            for (name, page) in [("F14", Page::AudioFlow), ("F13", Page::Mixer), ("F13", Page::Mixer)] {
                if hidden {
                    assert!(!app.close(cx));
                } else {
                    app.see(cx, false);
                }
                app.tray.take();
                app.press(cx, name);
                app.release(cx, name);
                assert_eq!((app.tray.take(), shown(cx)), (vec!["show".to_owned()], page));
                app.see(cx, true);
            }
        }
        // Unsaved changes on the Sound Fx page are asked about, where the user can see it.
        app.leave_unsaved(cx);
        assert!(!app.close(cx));
        app.tray.take();
        app.press(cx, "F14");
        assert_eq!((app.tray.take(), shown(cx)), (vec!["show".to_owned()], Page::SoundFx));
        app.see(cx, true);
        app.click(cx, "discard-changes");
        assert_eq!(shown(cx), Page::AudioFlow);
        // Without an icon in the tray.
        app.act(cx, |shell, _, _| shell.tray = None);
        VisualTestContext::from_window(app.window, cx).deactivate_window();
        app.press(cx, "F13");
        assert_eq!(shown(cx), Page::Mixer);
        assert_eq!(cx.update(|cx| cx.active_window()), Some(app.window));
        assert_eq!(app.fake.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn the_icon_shows_the_connection(cx: &mut TestAppContext) {
        let app = WithTray::new(cx, "look", false, |s| s.tray_notice_shown = true);
        assert_eq!(app.tray.take(), ["Connected"], "told once, right after the start");
        assert!(!app.close(cx));
        app.tray.take();
        app.fake.state().online = false;
        advance(cx, 2000);
        assert_eq!(app.tray.take(), ["NotRunning"]);
        app.fake.state().online = true;
        advance(cx, 2000);
        assert_eq!(app.tray.take(), ["Connected"]);
    }

    #[gpui_kit::test]
    fn a_hidden_start_shows_nothing_until_it_is_opened(cx: &mut TestAppContext) {
        let app = WithTray::new(cx, "start", true, |s| s.set_buffer(5, 3072));
        let warnings = |cx: &mut TestAppContext| {
            cx.update_window(app.window, |_, window, cx| window.notifications(cx).len()).unwrap()
        };
        app.fake.state().online = false;
        advance(cx, 40_000);
        app.fake.state().online = true;
        advance(cx, 100);
        assert_eq!(app.tray.take(), ["Connected", "NotRunning", "Connected"]);
        assert_eq!((warnings(cx), app.fake.state().level_reads), (0, 0));
        app.open(cx);
        advance(cx, 40);
        assert_eq!(warnings(cx), 1);
        assert!(app.finds(cx, ("cell", 0usize)));
        assert_eq!(app.tray.take(), ["show"]);
        assert!(!app.close(cx));
        advance(cx, 10_000);
        app.open(cx);
        advance(cx, 40);
        assert_eq!(warnings(cx), 0, "warned twice");
    }

    /// Keeps what each test logs, by thread, because there is only one logger.
    struct TestLog;

    thread_local! {
        static LINES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    impl log::Log for TestLog {
        fn enabled(&self, metadata: &log::Metadata) -> bool {
            metadata.target().starts_with(env!("CARGO_CRATE_NAME"))
        }
        fn log(&self, record: &log::Record) {
            if self.enabled(record.metadata()) {
                // It may be too late for a thread that ends.
                _ = LINES.try_with(|lines| lines.borrow_mut().push(record.args().to_string()));
            }
        }
        fn flush(&self) {}
    }

    /// What was logged since the last time.
    pub fn take_log() -> Vec<String> {
        _ = log::set_logger(&TestLog);
        log::set_max_level(log::LevelFilter::Info);
        LINES.take()
    }

    fn mic_tray(apply_to: &[Target]) -> Mic {
        Mic { apply_to: apply_to.into(), ..Default::default() }
    }

    fn click(icon: &MicIcon) -> Event {
        Event::Mic(icon.number, Change::Click(icon.state, icon.stamp))
    }

    /// From the menu that was opened on this icon.
    fn from_menu(icon: &MicIcon, mute: bool) -> Event {
        Event::Mic(icon.number, Change::Mute(mute, icon.stamp))
    }

    impl WithTray {
        /// With one mic tray for these, and its icon.
        fn with_mic(cx: &mut TestAppContext, name: &str, apply_to: &[Target], hotkeys: &[Hotkey]) -> Self {
            let app = Self::new(cx, name, false, |s| {
                s.tray_notice_shown = true;
                s.mics.insert(1, mic_tray(apply_to));
                s.hotkeys = hotkeys.into();
            });
            app.draw(cx);
            app.fake.take_writes();
            app
        }

        /// The mic trays as the tray was told last.
        #[track_caller]
        fn icons(&self) -> Vec<MicIcon> {
            self.tray.mics.borrow().last().cloned().expect("the tray was told nothing about mic trays")
        }

        #[track_caller]
        fn icon(&self) -> MicIcon {
            self.icons().into_iter().next().expect("the tray was told that there are none")
        }

        /// Windows has taken the pictures of what the tray was told last.
        #[track_caller]
        fn draw(&self, cx: &mut TestAppContext) {
            let icons = self.icons();
            self.tray_events(cx, icons.iter().map(|icon| Event::Shown(icon.number, Some(icon.state))).collect());
        }

        /// All of them between two steps.
        fn tray_events(&self, cx: &mut TestAppContext, events: Vec<Event>) {
            self.act(cx, |shell, window, cx| {
                events.into_iter().for_each(|event| shell.tray_event(event, window, cx));
            });
        }

        /// Until Voicemeeter has confirmed everything, or ignored it twice.
        fn settle(&self, cx: &mut TestAppContext) {
            for _ in 0..80 {
                self.fake.tick(20);
                advance(cx, 20);
            }
        }

        fn change_mics(&self, cx: &mut TestAppContext, change: impl FnOnce(&mut BTreeMap<u16, Mic>)) {
            self.act(cx, |shell, _, cx| {
                shell.settings.update(cx, |settings, _| settings.change(|s| change(&mut s.mics))).unwrap()
            });
            advance(cx, 60);
        }

        /// The notifications about mic trays.
        fn take_notices(&self) -> Vec<String> {
            self.tray.take().into_iter().filter(|call| call.contains("did not carry out")).collect()
        }
    }

    #[gpui_kit::test]
    fn a_mic_tray_mutes_like_a_hotkey(cx: &mut TestAppContext) {
        let all = [MIC, STREAM, IN_B1];
        let app = WithTray::with_mic(cx, "mic-mute", &all, &[hotkey(Action::ToggleMute, ["F13"], &all)]);
        app.fake.put("Strip[0].B1", 1.);
        app.settle(cx);
        app.draw(cx);
        // The writes, the lines about them, and those about the mic tray's icon and menu.
        let act = |cx: &mut TestAppContext, by: &str, mute: bool| {
            app.fake.take_writes();
            take_log();
            let icon = app.icon();
            match by {
                "key" => app.press(cx, "F13"),
                "icon" => app.tray_events(cx, vec![click(&icon)]),
                _ => app.tray_events(cx, vec![from_menu(&icon, mute)]),
            }
            app.release(cx, "F13");
            app.settle(cx);
            app.draw(cx);
            let (changes, others): (Vec<_>, Vec<_>) = take_log().into_iter().partition(|line| line.contains(" → "));
            let done = |line: &String| line == "mic tray 1: clicked" || line.ends_with("muted from its menu");
            (app.fake.take_writes(), changes, others.into_iter().filter(done).collect::<Vec<_>>())
        };
        for hidden in [false, true] {
            if hidden {
                assert!(!app.close(cx));
            }
            let by_key = [true, false].map(|mute| act(cx, "key", mute));
            assert_eq!(by_key[0].0, ["Bus[6].Mute=1", "Strip[0].B1=0", "Strip[0].Mute=1"]);
            assert_eq!(by_key[1].0, ["Bus[6].Mute=0", "Strip[0].B1=1", "Strip[0].Mute=0"]);
            assert!(by_key.iter().all(|(_, changes, _)| changes.len() == 3), "{by_key:?}");
            let menu = ["mic tray 1: muted from its menu", "mic tray 1: unmuted from its menu"];
            for (by, lines) in [("icon", ["mic tray 1: clicked"; 2]), ("menu", menu)] {
                for (i, mute) in [true, false].into_iter().enumerate() {
                    let (writes, changes, others) = act(cx, by, mute);
                    assert_eq!((&writes, &changes), (&by_key[i].0, &by_key[i].1), "{by}, hidden: {hidden}");
                    assert_eq!(others, [lines[i]]);
                }
            }
        }
        assert_eq!(app.take_notices(), [""; 0]);
    }

    #[gpui_kit::test]
    fn what_a_mic_tray_did_survives_the_release_of_push_to_mute(cx: &mut TestAppContext) {
        let app = WithTray::with_mic(cx, "mic-push", &[MIC], &[hotkey(Action::PushToMute, ["F13"], &[MIC])]);
        let live = app.icon();
        let old = Event::Mic(1, Change::Mute(true, other_stamp(live.stamp)));
        let muted =
            |shell: &mut Shell, _: &mut Window, cx: &mut Context<Shell>| shell.mixer.read(cx).reported(MIC).unwrap();
        // Before the key in the same step, after it in the same step, and while it is held. Then what is left.
        for (case, before, same, held, expected) in [
            ("the key alone", None, None, None, false),
            ("a click, then the key", Some(click(&live)), None, None, true),
            ("the key, then a click", None, Some(click(&live)), None, true),
            ("Mute from before the key", None, None, Some(from_menu(&live, true)), true),
            ("Unmute while it is held", None, None, Some(from_menu(&live, false)), false),
            ("one that is dropped", None, None, Some(old), false),
        ] {
            app.fake.put("Strip[0].Mute", 0.);
            app.settle(cx);
            app.draw(cx);
            app.act(cx, |shell, window, cx| {
                before.into_iter().for_each(|event| shell.tray_event(event, window, cx));
                shell.key_event(keys::Event::Down(key("F13")), window, cx);
                same.into_iter().for_each(|event| shell.tray_event(event, window, cx));
            });
            app.settle(cx);
            assert!(app.act(cx, muted), "{case}: held");
            let opened = held == Some(from_menu(&live, false));
            app.tray_events(cx, held.into_iter().collect());
            app.settle(cx);
            assert_eq!(app.act(cx, muted), !opened, "{case}: still held");
            app.fake.take_writes();
            app.release(cx, "F13");
            app.settle(cx);
            assert_eq!(app.act(cx, muted), expected, "{case}: released");
            let writes: &[&str] = if expected || opened { &[] } else { &["Strip[0].Mute=0"] };
            assert_eq!(app.fake.take_writes(), writes, "{case}");
        }
    }

    /// One that no mic tray has any more.
    fn other_stamp(present: Stamp) -> Stamp {
        let mics = (1..=9).map(|number| (number, mic_tray(&[]))).collect();
        let mut trays = Trays::default();
        trays.step(&mics, &Mixer::new(Err(ConnectError::NotInstalled)));
        (1..=9).rev().filter_map(|number| trays.stamp(number)).find(|stamp| *stamp != present).unwrap()
    }

    #[gpui_kit::test]
    fn a_click_does_what_its_icon_shows_beside_toggle_mute(cx: &mut TestAppContext) {
        let app = WithTray::with_mic(cx, "mic-toggle", &[MIC], &[hotkey(Action::ToggleMute, ["F13"], &[MIC])]);
        // The click always sees a live icon.
        for (click_first, expected) in [(false, 1.), (true, 0.)] {
            app.fake.put("Strip[0].Mute", 0.);
            app.settle(cx);
            app.draw(cx);
            let event = click(&app.icon());
            app.act(cx, |shell, window, cx| {
                if click_first {
                    shell.tray_event(event.clone(), window, cx);
                }
                shell.key_event(keys::Event::Down(key("F13")), window, cx);
                shell.key_event(keys::Event::Up(key("F13")), window, cx);
                if !click_first {
                    shell.tray_event(event, window, cx);
                }
            });
            app.settle(cx);
            assert_eq!(app.fake.number("Strip[0].Mute"), expected, "click first: {click_first}");
            assert_eq!(app.take_notices(), [""; 0]);
        }
    }

    #[gpui_kit::test]
    fn a_click_before_the_icon_has_changed_undoes_the_last_one(cx: &mut TestAppContext) {
        let app = WithTray::with_mic(cx, "mic-twice", &[MIC], &[]);
        let live = app.icon();
        // Voicemeeter has reported the mute, but Windows has not taken the new picture.
        app.tray_events(cx, vec![click(&live)]);
        app.settle(cx);
        assert_eq!(app.fake.number("Strip[0].Mute"), 1.);
        app.tray_events(cx, vec![click(&live)]);
        app.settle(cx);
        assert_eq!(app.fake.number("Strip[0].Mute"), 0.);
        // With the new picture, a click is a new beginning.
        app.draw(cx);
        app.tray_events(cx, vec![click(&app.icon())]);
        app.settle(cx);
        app.draw(cx);
        assert_eq!(app.icon().state, mics::State::Muted);
        app.tray_events(cx, vec![click(&app.icon())]);
        app.settle(cx);
        assert_eq!(app.fake.number("Strip[0].Mute"), 0.);
    }

    #[gpui_kit::test]
    fn what_was_offered_before_voicemeeter_was_closed_does_nothing(cx: &mut TestAppContext) {
        let app = WithTray::with_mic(cx, "mic-stamp", &[MIC], &[]);
        app.fake.put("Strip[0].Mute", 1.);
        app.settle(cx);
        app.draw(cx);
        let old = app.icon();
        assert_eq!(old.state, mics::State::Muted);
        app.fake.state().online = false;
        advance(cx, 100);
        app.fake.state().online = true;
        advance(cx, 100);
        take_log();
        app.tray_events(cx, vec![from_menu(&old, false), click(&old)]);
        app.settle(cx);
        assert_eq!(app.fake.take_writes(), [""; 0]);
        assert_eq!(app.take_notices(), [""; 0]);
        let log = take_log();
        assert!(!log.iter().any(|line| line.contains("menu") || line.contains("clicked")), "{log:?}");
        // The new ones do.
        app.draw(cx);
        app.tray_events(cx, vec![from_menu(&app.icon(), false)]);
        assert_eq!(app.fake.take_writes(), ["Strip[0].Mute=0"]);
    }

    #[gpui_kit::test]
    fn an_icon_changes_when_voicemeeter_reports_it(cx: &mut TestAppContext) {
        let app = WithTray::with_mic(cx, "mic-report", &[MIC], &[]);
        let says = |state| format!("mic tray 1: is {state}");
        let states = || app.tray.mics.take().iter().map(|icons| icons[0].state).collect::<Vec<_>>();
        let event = click(&app.icon());
        states();
        take_log();
        app.tray_events(cx, vec![event]);
        advance(cx, 200);
        assert_eq!(app.fake.take_writes(), ["Strip[0].Mute=1"]);
        assert_eq!(states(), [], "only asked for");
        assert!(!take_log().contains(&says("muted")));
        app.fake.tick(20);
        advance(cx, 20);
        assert_eq!(states(), [mics::State::Muted], "in the step in which it is reported");
        assert!(take_log().contains(&says("muted")));
        // Whoever changes it.
        app.fake.put("Strip[0].Mute", 0.);
        advance(cx, 20);
        assert_eq!(states(), [mics::State::Live]);
        app.fake.state().online = false;
        advance(cx, 100);
        assert_eq!(states(), [mics::State::Unknown]);
        let log = take_log();
        assert!(log.contains(&says("live")) && log.contains(&says("unknown")), "{log:?}");
    }

    #[gpui_kit::test]
    fn icons_of_mic_trays_do_not_keep_the_window_hidden(cx: &mut TestAppContext) {
        let app = WithTray::with_mic(cx, "mic-unseen", &[MIC], &[]);
        assert!(!app.close(cx));
        app.tray.added.set(false);
        app.tray.take();
        app.draw(cx);
        advance(cx, 20_000);
        assert_eq!(app.tray.take(), [""; 0]);
        advance(cx, 11_000);
        assert_eq!(app.tray.take(), ["show"]);
        assert!(app.close(cx), "it would run without a window and its own icon");
    }

    #[gpui_kit::test]
    fn the_user_is_told_once_what_voicemeeter_did_not_do(cx: &mut TestAppContext) {
        let app = WithTray::with_mic(cx, "mic-ignored", &[MIC, IN_B1], &[]);
        app.fake.put_text("Strip[0].Label", "Mic");
        assert!(!app.close(cx));
        for (mute, by_menu) in [(true, false), (false, false), (true, true), (false, true)] {
            app.fake.state().ignore.clear();
            app.fake.put("Strip[0].Mute", !mute as u8 as f32);
            app.fake.put("Strip[0].B1", mute as u8 as f32);
            app.settle(cx);
            app.draw(cx);
            assert_eq!(app.take_notices(), [""; 0]);
            app.fake.state().ignore.insert("Strip[0].Mute".into());
            let icon = app.icon();
            app.tray_events(cx, vec![if by_menu { from_menu(&icon, mute) } else { click(&icon) }]);
            (0..3).for_each(|_| app.settle(cx));
            let what = if mute { "mute" } else { "unmute" };
            let names = "Mic (Hardware In 1), Mic in B1";
            let expected = format!("{names}: Voicemeeter did not carry out the {what}.");
            assert_eq!(app.take_notices(), [expected], "by menu: {by_menu}");
        }
    }

    #[gpui_kit::test]
    fn without_voicemeeter_a_mic_tray_writes_nothing(cx: &mut TestAppContext) {
        let app = WithTray::with_mic(cx, "mic-offline", &[MIC], &[]);
        app.fake.state().online = false;
        advance(cx, 100);
        app.draw(cx);
        let icon = app.icon();
        assert_eq!(icon.state, mics::State::Unknown);
        // Also if the old picture was still there.
        let as_live = MicIcon { state: mics::State::Live, ..icon.clone() };
        app.tray_events(cx, vec![click(&icon), click(&as_live), from_menu(&icon, true), from_menu(&icon, false)]);
        app.settle(cx);
        app.fake.state().online = true;
        app.settle(cx);
        assert_eq!(app.fake.take_writes(), [""; 0]);
        assert_eq!(app.take_notices(), [""; 0]);
    }

    #[gpui_kit::test]
    fn the_tray_is_told_what_has_changed_and_nothing_else(cx: &mut TestAppContext) {
        let app = WithTray::new(cx, "mic-told", false, |s| {
            s.mics.insert(1, mic_tray(&[MIC, IN_B1]));
            s.mics.insert(2, mic_tray(&[]));
            s.mics.insert(7, Mic { live: mics::Look::Cyan, ..mic_tray(&[STREAM]) });
        });
        let told = || app.tray.mics.take();
        let first = app.icons();
        let colours = [mics::Look::Green, mics::Look::Cyan].map(|look| mic_art::colour(&look).unwrap());
        let (live, names) = (mics::State::Live, ["Hardware In 1, Hardware In 1 in B1", "B2"]);
        let shown = |icon: &MicIcon| (icon.number, icon.names.clone(), icon.state, icon.colour);
        let expected = [(1, names[0].into(), live, colours[0]), (7, names[1].into(), live, colours[1])];
        assert_eq!(first.iter().map(shown).collect::<Vec<_>>(), expected);
        // Once for each connection at most: unknown, then live.
        assert!(told().len() <= 2);
        advance(cx, 1000);
        app.fake.put("Strip[3].Mute", 1.);
        app.fake.put_text("Strip[3].Label", "Other");
        advance(cx, 1000);
        app.change_mics(cx, |mics| mics.get_mut(&1).unwrap().size = 150);
        assert_eq!(told(), [] as [Vec<MicIcon>; 0], "nothing of this can be seen on an icon");

        app.fake.put_text("Strip[0].Label", "Mic");
        advance(cx, 1000);
        let names = |lists: Vec<Vec<MicIcon>>| lists.iter().map(|icons| icons[0].names.clone()).collect::<Vec<_>>();
        assert_eq!(names(told()), ["Mic (Hardware In 1), Mic in B1"]);
        app.fake.put("Bus[6].Mute", 1.);
        advance(cx, 1000);
        let lists = told();
        assert_eq!(lists.len(), 1);
        let muted = (7, "B2".into(), mics::State::Muted, mic_art::colour(&mics::Look::Yellow).unwrap());
        assert_eq!(shown(&lists[0][1]), muted);
        app.fake.state().online = false;
        advance(cx, 1000);
        let lists = told();
        assert_eq!(lists.len(), 1);
        let unknown = |icon: &MicIcon| (icon.state, icon.colour) == (mics::State::Unknown, mic_art::GREY);
        assert!(lists[0].iter().all(unknown), "{lists:?}");
    }

    #[gpui_kit::test]
    fn only_complete_mic_trays_reach_the_tray(cx: &mut TestAppContext) {
        let app = WithTray::new(cx, "mic-incomplete", false, |s| _ = s.mics.insert(1, mic_tray(&[])));
        app.fake.state().online = false;
        advance(cx, 1000);
        app.fake.state().online = true;
        advance(cx, 1000);
        app.change_mics(cx, |mics| _ = mics.insert(2, mic_tray(&[])));
        let numbers = || {
            let lists = app.tray.mics.take();
            lists.iter().map(|icons| icons.iter().map(|icon| icon.number).collect()).collect::<Vec<Vec<_>>>()
        };
        assert_eq!(numbers(), [[0; 0]; 0]);
        app.change_mics(cx, |mics| mics.get_mut(&2).unwrap().apply_to.push(MIC));
        assert_eq!(numbers(), [[2]]);
        // Otherwise its icon would stay.
        app.change_mics(cx, |mics| mics.get_mut(&2).unwrap().apply_to.clear());
        advance(cx, 1000);
        assert_eq!(numbers(), [[0; 0]]);
    }

    /// The mouse on what is on the screen, without drawing it again first.
    fn mouse(window: &mut Window, position: gpui_kit::Point<gpui_kit::Pixels>, presses: &[bool], cx: &mut App) {
        use gpui_kit::{MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput};
        window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, ..Default::default() }), cx);
        for down in presses {
            let event = if *down {
                PlatformInput::MouseDown(MouseDownEvent { position, click_count: 1, ..Default::default() })
            } else {
                PlatformInput::MouseUp(MouseUpEvent { position, click_count: 1, ..Default::default() })
            };
            window.dispatch_event(event, cx);
        }
    }

    #[gpui_kit::test]
    fn the_window_mutes_like_the_menu(cx: &mut TestAppContext) {
        let app = WithTray::with_mic(cx, "mic-window-mute", &[MIC, STREAM, IN_B1], &[]);
        app.fake.put("Strip[0].B1", 1.);
        app.settle(cx);
        app.edit_mic(cx, 1);
        for (id, writes, line) in [
            ("mic-mute", ["Bus[6].Mute=1", "Strip[0].B1=0", "Strip[0].Mute=1"], "mic tray 1: muted in its window"),
            ("mic-unmute", ["Bus[6].Mute=0", "Strip[0].B1=1", "Strip[0].Mute=0"], "mic tray 1: unmuted in its window"),
        ] {
            app.fake.take_writes();
            take_log();
            app.in_mic_window(cx, |window, cx| window.click(id, cx));
            app.settle(cx);
            assert_eq!(app.fake.take_writes(), writes);
            let log = take_log();
            let done: Vec<_> = log.iter().filter(|line| line.contains("muted ")).collect();
            assert_eq!(done, [line], "{log:?}");
        }
        assert_eq!(app.take_notices(), [""; 0]);
    }

    #[gpui_kit::test]
    fn what_the_window_did_survives_the_release_of_push_to_mute(cx: &mut TestAppContext) {
        let push = hotkey(Action::PushToMute, ["F13"], &[MIC]);
        let app = WithTray::with_mic(cx, "mic-window-push", &[MIC, STREAM], &[push]);
        app.edit_mic(cx, 1);
        // The bus decides what the button says while the key is held.
        for (id, bus, expected) in [("mic-mute", 0., 1.), ("mic-unmute", 1., 0.)] {
            app.fake.put("Strip[0].Mute", 0.);
            app.fake.put("Bus[6].Mute", bus);
            app.settle(cx);
            app.press(cx, "F13");
            app.settle(cx);
            assert_eq!(app.fake.number("Strip[0].Mute"), 1.);
            app.in_mic_window(cx, |window, cx| window.click(id, cx));
            app.settle(cx);
            app.fake.take_writes();
            app.release(cx, "F13");
            app.settle(cx);
            assert_eq!(app.fake.take_writes(), [""; 0], "{id}");
            assert_eq!(["Strip[0].Mute", "Bus[6].Mute"].map(|mute| app.fake.number(mute)), [expected; 2], "{id}");
        }
    }

    #[gpui_kit::test]
    fn a_button_drawn_before_a_change_does_nothing(cx: &mut TestAppContext) {
        type Between = fn(&WithTray, &mut App);
        fn step(app: &WithTray, cx: &mut App) {
            app.shell.update(cx, |shell, cx| shell.step(cx)).unwrap();
        }
        fn link(app: &WithTray, cx: &mut App) {
            let change = |s: &mut Settings| s.mics.get_mut(&1).unwrap().apply_to.push(STREAM);
            app.shell.update(cx, |shell, cx| shell.settings.update(cx, |s, _| s.change(change))).unwrap().unwrap();
        }
        fn lose(app: &WithTray, cx: &mut App) {
            app.fake.state().online = false;
            step(app, cx);
        }
        let cases: [(&str, Between, &[&str]); 5] = [
            ("nothing", |_, _| (), &["Strip[0].Mute=0"]),
            ("a link", link, &[]),
            ("a link that is known already", |app, cx| (link(app, cx), step(app, cx)).1, &[]),
            ("no connection", lose, &[]),
            (
                "another connection",
                |app, cx| {
                    lose(app, cx);
                    app.fake.state().online = true;
                    step(app, cx);
                    let shell = app.shell.upgrade().unwrap();
                    assert_eq!(shell.read(cx).mixer.read(cx).connection(), Connection::Connected);
                },
                &[],
            ),
        ];
        let app = WithTray::with_mic(cx, "mic-window-old", &[MIC], &[]);
        app.edit_mic(cx, 1);
        for (case, between, expected) in cases {
            app.change_mics(cx, |mics| mics.get_mut(&1).unwrap().apply_to = vec![MIC]);
            app.fake.put("Strip[0].Mute", 1.);
            app.fake.put("Bus[6].Mute", 1.);
            app.settle(cx);
            app.fake.take_writes();
            let place = app.in_mic_window(cx, |window, _| window.find("mic-unmute").bounds().center());
            let window = app.mic_window(cx).unwrap();
            // Nothing is drawn in between, as if the user was faster.
            cx.update(|cx| {
                between(&app, cx);
                window.update(cx, |_, window, cx| mouse(window, place, &[true, false], cx)).unwrap();
            });
            app.settle(cx);
            assert_eq!(app.fake.take_writes(), expected, "{case}");
            assert_eq!(app.take_notices(), [""; 0], "{case}");
            if expected.is_empty() {
                // The button that the user sees after that works, without drawing it here.
                app.fake.state().online = true;
                app.settle(cx);
                cx.update_window(window, |_, window, cx| mouse(window, place, &[true, false], cx)).unwrap();
                app.settle(cx);
                assert_eq!(app.fake.number("Strip[0].Mute"), 0., "{case}: the new button");
            }
        }
    }

    #[gpui_kit::test]
    fn a_button_that_changes_under_the_mouse_opens_nothing(cx: &mut TestAppContext) {
        let app = WithTray::with_mic(cx, "mic-window-held", &[MIC], &[]);
        app.edit_mic(cx, 1);
        for changes in [false, true] {
            app.fake.put("Strip[0].Mute", 0.);
            app.settle(cx);
            let place = app.in_mic_window(cx, |window, _| window.find("mic-mute").bounds().center());
            let window = app.mic_window(cx).unwrap();
            cx.update_window(window, |_, window, cx| mouse(window, place, &[true], cx)).unwrap();
            if changes {
                // Such as by a hotkey. The button says "Unmute" before the user lets go.
                app.fake.put("Strip[0].Mute", 1.);
            }
            app.settle(cx);
            app.fake.take_writes();
            cx.update_window(window, |_, window, cx| mouse(window, place, &[false], cx)).unwrap();
            app.settle(cx);
            let expected: &[&str] = if changes { &[] } else { &["Strip[0].Mute=1"] };
            assert_eq!(app.fake.take_writes(), expected, "changes: {changes}");
        }
        // The other way round: the user is faster than the drawing, and "Mute" never unmutes.
        app.fake.put("Strip[0].Mute", 0.);
        app.settle(cx);
        let place = app.in_mic_window(cx, |window, _| window.find("mic-mute").bounds().center());
        let window = app.mic_window(cx).unwrap();
        cx.update(|cx| {
            app.fake.put("Strip[0].Mute", 1.);
            app.shell.update(cx, |shell, cx| shell.step(cx)).unwrap();
            window.update(cx, |_, window, cx| mouse(window, place, &[true, false], cx)).unwrap();
        });
        app.settle(cx);
        assert_eq!(app.fake.take_writes(), [""; 0]);
        assert_eq!(app.fake.number("Strip[0].Mute"), 1.);
    }

    #[gpui_kit::test]
    fn a_link_of_the_window_brings_the_icon(cx: &mut TestAppContext) {
        let app = WithTray::new(cx, "mic-window-icon", false, |s| _ = s.mics.insert(1, mic_tray(&[])));
        app.edit_mic(cx, 1);
        let field = ("hotkey-target", crate::hotkeys_page::index(MIC));
        app.in_mic_window(cx, |window, cx| window.click(field, cx));
        let icon = app.icon();
        assert_eq!((icon.names.as_str(), icon.state), ("Hardware In 1", mics::State::Live));
        app.in_mic_window(cx, |window, cx| window.click(field, cx));
        assert_eq!(app.icons(), []);
    }

    /// To judge the look without touching Voicemeeter:
    /// `cargo test preview -- --ignored`, closes by itself after 15 seconds.
    #[test]
    #[ignore = "opens a window"]
    fn preview() {
        // It looks like the real application, so there must not be both.
        let request = crate::claim_instance().unwrap();
        let fake = Arc::new(Fake::potato());
        for (i, name) in ["Mic", "Reader", "", "", "", "Main PC", "Comms", "Games"].into_iter().enumerate() {
            fake.put_text(&format!("Strip[{i}].Label"), name);
        }
        for send in ["0].B1", "0].B2", "1].A1", "5].A1", "5].B2", "6].A1", "6].B2", "7].A1", "7].B2"] {
            fake.put(&format!("Strip[{send}"), 1.0);
        }
        fake.put("Strip[1].Mute", 1.0);
        fake.put("Bus[6].Mute", 1.0);
        for (bus, device) in ["Interface", "Speakers (Example)", "Unplugged"].into_iter().enumerate() {
            fake.put_text(&format!("Bus[{bus}].device.name"), device);
        }
        fake.put("Bus[0].device.type", Kind::Asio as u8 as f32);
        fake.put("Bus[1].device.type", Kind::Wdm as u8 as f32);
        fake.put("patch.asio[0]", 1.0);
        fake.put("patch.asio[1]", 1.0);
        let device = |(kind, name): (Kind, &str)| Output { name: name.into(), kind };
        fake.state().outputs = [
            (Kind::Wdm, "Headphones (Example)"),
            (Kind::Wdm, "Speakers (Example)"),
            (Kind::Ks, "Speakers"),
            (Kind::Mme, "Speakers (Example)"),
            (Kind::Asio, "Interface"),
        ]
        .map(device)
        .into();
        fake.state().inputs =
            [(Kind::Wdm, "Microphone (Example)"), (Kind::Mme, "Microphone (Example)")].map(device).into();
        let clock = fake.clone();
        std::thread::spawn(move || {
            for step in 0..u32::MAX {
                std::thread::sleep(STEP);
                clock.tick(20);
                let loud = |speed: f32| 0.3 * (step as f32 * speed).sin().abs();
                let inputs = [(0, 0.05), (2, 0.09), (10, 0.13), (18, 0.07), (26, 0.03)];
                let levels = inputs.map(|(channel, speed)| ((Stage::Input, channel), loud(speed)));
                clock.state().levels.extend(levels);
                clock.state().levels.extend([((Stage::Output, 0), loud(0.13)), ((Stage::Output, 48), loud(0.07))]);
            }
        });
        gpui_kit::application().with_assets(gpui_kit::assets::AllAssets).run(|cx| {
            gpui_kit::init(cx);
            set_look(cx);
            cx.set_reduce_motion(std::env::var_os("PREVIEW_STILL").is_some());
            crate::quit_when_replaced(request, cx);
            let options = crate::window_options(cx);
            gpui_kit::open_window(options, cx, |window, cx| {
                // In a file of its own, so that effects can be switched on.
                let file = std::env::temp_dir().join(format!("vmr-preview-{}.toml", std::process::id()));
                let mut settings = Settings::load(&file).unwrap();
                settings.inputs = vec![Output { name: "Microphone (Example)".into(), kind: Kind::Wdm }];
                let mut game = crate::settings::Application::new("Old game".into(), None, false);
                game.file = "C:/no such folder/old.exe".into();
                settings.applications.insert("old.exe".into(), game);
                settings.outputs = vec![Output { name: "Headphones (Example)".into(), kind: Kind::Wdm }];
                cx.new(|cx| {
                    let devices = Arc::new(FakeDevices::new(crate::device_names::original_name));
                    let programs = Arc::new(FakePrograms::new(&[
                        ("Discord.exe", "Strip(6)", true),
                        ("Browser.exe", "Strip(5)", true),
                        ("Steam.exe", "Strip(5)", false),
                        (crate::programs::SYSTEM_SOUNDS, "Strip(5)", false),
                        ("A game with a long name.exe", "Strip(7)", true),
                    ]));
                    programs.change(|listing| {
                        listing.sessions[1].volume.level = 0.6;
                        listing.sessions[2].volume.mute = true;
                        // Real icons, to see that they are drawn well.
                        for (session, file) in listing.sessions.iter_mut().zip(["explorer", "notepad", "regedit"]) {
                            session.file = format!("C:/Windows/{file}.exe").into();
                        }
                    });
                    let browser = Item::Program { program: "Browser.exe".into(), device: "Strip(5)".into() };
                    let sounds =
                        Item::Program { program: crate::programs::SYSTEM_SOUNDS.into(), device: "Strip(5)".into() };
                    programs.add_device("Microphone (Example)", false, 0.8);
                    programs.add_device("Speakers (Example)", true, 0.5);
                    let microphone = Item::Device("input Microphone (Example)".into());
                    let speakers = Item::Device("output Speakers (Example)".into());
                    let peaks = [(browser, 0.25), (sounds, 0.03), (microphone, 0.1), (speakers, 0.2)];
                    programs.peaks.lock().unwrap().extend(peaks);
                    let mut shell = Shell::new(Ok(fake), Some(devices), Some(programs), settings, window, cx);
                    shell.mixer.update(cx, |mixer, _| {
                        mixer.step(Instant::now());
                        mixer.set_cell(6, 0, Cell::Muted);
                        mixer.set_cell(0, 6, Cell::Muted);
                    });
                    if std::env::var_os("PREVIEW_SOURCES").is_some() {
                        let on_flow = std::env::var_os("PREVIEW_FLOW").is_some();
                        shell.page.update(cx, |page, cx| {
                            if on_flow {
                                return page.add_sources(cx);
                            }
                            page.toggle_sources(0, cx);
                            page.toggle_sources(5, cx);
                            page.open_sources(0, cx);
                        });
                    }
                    if std::env::var_os("PREVIEW_FLOW").is_some() {
                        shell.go(Page::AudioFlow, cx);
                    }
                    // The number of a kind: its list with 100 items, the first one opened. A higher one stays on the page.
                    if let Some(kind) = std::env::var("PREVIEW_FX").ok().and_then(|kind| kind.parse::<usize>().ok()) {
                        shell.preview_effects(kind, window, cx);
                    }
                    if std::env::var_os("PREVIEW_HOTKEYS").is_some() {
                        shell
                            .settings
                            .update(cx, |settings, _| settings.hotkeys = crate::hotkeys_page::tests::examples());
                        shell.go(Page::Hotkeys, cx);
                        shell.hotkeys_page.update(cx, |page, cx| page.preview(cx));
                    }
                    if std::env::var_os("PREVIEW_EFFECTS").is_some() {
                        shell.page.update(cx, |page, cx| page.open_effects(crate::mixer::Line::Strip(0), cx));
                    }
                    if std::env::var_os("PREVIEW_OUTPUTS").is_some() {
                        let on_flow = shell.shown == Page::AudioFlow;
                        shell.page.update(
                            cx,
                            |page, cx| if on_flow { page.add_outputs(cx) } else { page.open_outputs(0, cx) },
                        );
                    }
                    if std::env::var_os("PREVIEW_PROPERTIES").is_some() {
                        shell.page.update(cx, |page, cx| page.open_properties(crate::mixer::Line::Strip(6), cx));
                    }
                    shell
                })
            })
            .detach();
            // "x,y": shows what is under the mouse there.
            if let Ok(place) = std::env::var("PREVIEW_HOVER") {
                let (x, y) = place.split_once(',').unwrap();
                let position = gpui_kit::point(px(x.parse().unwrap()), px(y.parse().unwrap()));
                cx.spawn(async move |cx| {
                    loop {
                        cx.background_executor().timer(Duration::from_millis(500)).await;
                        cx.update(|cx| {
                            let event = gpui_kit::MouseMoveEvent { position, ..Default::default() };
                            let event = gpui_kit::PlatformInput::MouseMove(event);
                            cx.windows()[0].update(cx, |_, window, cx| window.dispatch_event(event, cx)).ok();
                        });
                    }
                })
                .detach();
            }
            // "x,y,x,y": drags from the first place to the second and holds it there.
            if let Ok(places) = std::env::var("PREVIEW_DRAG") {
                let at: Vec<f32> = places.split(',').map(|number| number.parse().unwrap()).collect();
                let places = [0, 2].map(|i| gpui_kit::point(px(at[i]), px(at[i + 1])));
                // A small step first: where the drag starts decides how the mouse holds it.
                let mut steps = [places[0] + gpui_kit::point(px(3.), px(3.))].into_iter();
                cx.spawn(async move |cx| {
                    use gpui_kit::{MouseButton, MouseDownEvent, MouseMoveEvent, PlatformInput};
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                    let (button, click_count) = (MouseButton::Left, 1);
                    let down = MouseDownEvent { button, position: places[0], click_count, ..Default::default() };
                    let mut event = PlatformInput::MouseDown(down);
                    loop {
                        cx.update(|cx| cx.windows()[0].update(cx, |_, window, cx| window.dispatch_event(event, cx)))
                            .ok();
                        cx.background_executor().timer(Duration::from_millis(200)).await;
                        let pressed_button = Some(button);
                        event = PlatformInput::MouseMove(MouseMoveEvent {
                            position: steps.next().unwrap_or(places[1]),
                            pressed_button,
                            ..Default::default()
                        });
                    }
                })
                .detach();
            }
            cx.spawn(async move |cx| {
                cx.background_executor().timer(Duration::from_secs(15)).await;
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
    }

    impl WithTray {
        /// What the overlays were told since the last time: number, text and size of each.
        fn overlays(&self) -> Vec<Vec<(u16, String, u16)>> {
            let text = |overlay: &Overlay| {
                let (name, state) = mic_art::words(overlay.name.as_deref(), overlay.state);
                (overlay.number, format!("{name}{state}"), overlay.size)
            };
            self.overlays.shown.take().iter().map(|all| all.iter().map(text).collect()).collect()
        }

        pub fn mic(&self, cx: &mut TestAppContext, number: u16) -> Mic {
            self.act(cx, |shell, _, cx| shell.settings.read(cx).mics[&number].clone())
        }
    }

    #[gpui_kit::test]
    fn an_overlay_says_the_state_without_the_icon(cx: &mut TestAppContext) {
        let app = WithTray::with_mic(cx, "overlay", &[MIC], &[]);
        let one = |text: &str| vec![(1, text.to_owned(), 100)];
        assert_eq!(app.overlays(), [one("Mic live")]);
        // The tray never answers, as while it waits for the taskbar. The window is hidden.
        app.close(cx);
        app.fake.put("Strip[0].Mute", 1.);
        app.settle(cx);
        assert_eq!(app.overlays(), [one("Mic muted")], "each state once, and nothing while nothing changes");
        app.change_mics(cx, |mics| mics.get_mut(&1).unwrap().overlay = false);
        assert_eq!(app.overlays(), [[]]);
        app.change_mics(cx, |mics| _ = mics.insert(2, mic_tray(&[])));
        assert!(app.overlays().is_empty(), "without links it does not count");
        // The name, also if only one of the overlays is on.
        app.change_mics(cx, |mics| {
            mics.get_mut(&2).unwrap().apply_to = vec![Target::Cell(0, 5)];
            mics.insert(3, mic_tray(&[Target::Line(Line::Bus(6)), MIC]));
        });
        let shown = app.overlays.shown.take().pop().unwrap();
        let expected = app.act(cx, |shell, _, cx| {
            let mixer = shell.mixer.read(cx);
            [names(&[Target::Cell(0, 5)], mixer), mixer.title(Line::Bus(6))]
        });
        assert_eq!(shown.iter().map(|overlay| overlay.name.clone().unwrap()).collect::<Vec<_>>(), expected);
        app.change_mics(cx, |mics| _ = mics.remove(&1));
        assert!(app.overlays().is_empty(), "still two, and its own was off");
        app.change_mics(cx, |mics| _ = mics.remove(&2));
        assert_eq!(app.overlays.shown.take().pop().unwrap()[0].name, None);
        app.fake.state().online = false;
        app.settle(cx);
        assert_eq!(app.overlays(), [[(3, "Unknown".to_owned(), 100)]]);
    }

    #[gpui_kit::test]
    fn the_menu_changes_the_overlay(cx: &mut TestAppContext) {
        let app = WithTray::with_mic(cx, "overlay-menu", &[MIC], &[]);
        app.change_mics(cx, |mics| _ = mics.insert(2, mic_tray(&[MIC])));
        let (icons, other) = (app.tray.mics.borrow().len(), app.mic(cx, 2));
        let menu = |cx: &mut TestAppContext, change| app.tray_events(cx, vec![Event::Mic(1, change)]);
        menu(cx, Change::Size(250));
        menu(cx, Change::Overlay(false));
        assert_eq!((app.mic(cx, 1).size, app.mic(cx, 1).overlay), (250, false));
        assert_eq!(app.tray.menus.borrow().mics[&1], app.mic(cx, 1), "the next menu shows it");
        app.overlays.shown.take();
        // Also while it is off.
        menu(cx, Change::Bring);
        let brought = app.overlays.brought.take();
        assert_eq!(brought.iter().map(|overlay| (overlay.number, overlay.size)).collect::<Vec<_>>(), [(1, 250)]);
        assert!(!app.mic(cx, 1).overlay, "only when it is there");
        let placed = Placed { number: 1, size: 250, place: (-900, 80) };
        app.act(cx, |shell, window, cx| shell.placed(placed, window, cx));
        let mic = app.mic(cx, 1);
        assert_eq!((mic.overlay, mic.size, mic.place), (true, 250, Some((-900, 80))));
        assert_eq!(app.overlays.shown.take().pop().unwrap()[0].place, Some((-900, 80)));
        menu(cx, Change::ResetPlace);
        assert_eq!((app.mic(cx, 1).place, app.mic(cx, 1).size), (None, 250));
        assert_eq!(app.mic(cx, 2), other, "only this one");
        assert_eq!(app.tray.mics.borrow().len(), icons, "the icons stay as they are");
        // What was open when it was deleted.
        app.change_mics(cx, |mics| _ = mics.remove(&1));
        menu(cx, Change::Overlay(true));
        menu(cx, Change::Bring);
        app.act(cx, |shell, window, cx| shell.placed(placed, window, cx));
        assert!(app.overlays.brought.take().is_empty());
        assert_eq!(app.act(cx, |shell, _, cx| shell.settings.read(cx).mics.len()), 1);
    }

    #[gpui_kit::test]
    fn an_overlay_goes_back_if_it_cannot_be_saved(cx: &mut TestAppContext) {
        let app = WithTray::with_mic(cx, "overlay-refused", &[MIC], &[]);
        let before = app.mic(cx, 1);
        let told = app.overlays.shown.take();
        app.tray.take();
        // A folder in the place of the file.
        std::fs::remove_file(&app.path).unwrap();
        std::fs::create_dir(&app.path).unwrap();
        let placed = Placed { number: 1, size: 200, place: (5, 5) };
        app.act(cx, |shell, window, cx| shell.placed(placed, window, cx));
        let calls = app.tray.take();
        std::fs::remove_dir(&app.path).unwrap();
        assert!(matches!(&calls[..], [call] if call.starts_with("It cannot be saved: ")), "{calls:?}");
        assert_eq!(app.mic(cx, 1), before);
        assert_eq!(app.overlays.shown.take(), told);
    }

    impl WithTray {
        /// What was played since the last time: the mic trays, and whether it was the sound for muted.
        pub fn heard(&self) -> Vec<(Vec<u16>, bool)> {
            self.sounds.0.take().into_iter().map(|sound| (sound.mics, sound.muted)).collect()
        }

        /// The playback devices of Windows are these from now on.
        pub fn connect_outputs(&self, cx: &mut TestAppContext, names: &[&str]) {
            let volume = Volume { level: 1., mute: false };
            let device = |name: &&str| Endpoint { id: format!("id of {name}"), name: name.to_string(), volume };
            let listing = Listing { outputs: names.iter().map(device).collect(), ..Default::default() };
            self.act(cx, |shell, _, cx| {
                let now = cx.background_executor().now();
                shell.sources.update(cx, |sources, cx| {
                    sources.update(listing, now);
                    cx.notify();
                });
            });
            advance(cx, 60);
        }
    }

    #[gpui_kit::test]
    fn each_mute_is_heard_once(cx: &mut TestAppContext) {
        let app = WithTray::with_mic(cx, "sounds", &[MIC], &[hotkey(Action::ToggleMute, ["F13"], &[MIC])]);
        assert_eq!(app.heard(), [], "the start is silent");
        take_log();
        app.press(cx, "F13");
        app.release(cx, "F13");
        app.settle(cx);
        assert_eq!(app.heard(), [(vec![1], true)], "by hotkey");
        app.fake.put("Strip[0].Mute", 0.);
        app.settle(cx);
        assert_eq!(app.heard(), [(vec![1], false)], "in Voicemeeter");
        let states: Vec<_> = take_log().into_iter().filter(|line| line.starts_with("mic tray 1: is ")).collect();
        assert_eq!(states, ["mic tray 1: is muted", "mic tray 1: is live"]);
        app.draw(cx);
        app.tray_events(cx, vec![click(&app.icon())]);
        app.settle(cx);
        assert_eq!(app.heard(), [(vec![1], true)], "from the icon");
        // Two at once.
        app.change_mics(cx, |mics| _ = mics.insert(2, mic_tray(&[MIC])));
        app.settle(cx);
        app.fake.put("Strip[0].Mute", 0.);
        app.settle(cx);
        assert_eq!(app.heard(), [(vec![1, 2], false)]);
        // Voicemeeter starts again.
        app.fake.state().online = false;
        app.settle(cx);
        app.fake.put("Strip[0].Mute", 1.);
        app.fake.state().online = true;
        app.settle(cx);
        app.settle(cx);
        assert_eq!(app.icon().state, mics::State::Muted);
        assert_eq!(app.heard(), []);
        // "Test sounds".
        app.fake.take_writes();
        app.tray_events(cx, vec![Event::Mic(2, Change::Test(false)), Event::Mic(2, Change::Test(true))]);
        app.settle(cx);
        assert_eq!(app.heard(), [(vec![2], false), (vec![2], true)]);
        assert_eq!((app.fake.take_writes(), app.icon().state), (vec![], mics::State::Muted));
        // Switched off in the menu: only for this one.
        app.tray_events(cx, vec![Event::Mic(1, Change::Sounds(false))]);
        app.fake.put("Strip[0].Mute", 0.);
        app.settle(cx);
        assert_eq!(app.heard(), [(vec![2], false)]);
    }

    #[gpui_kit::test]
    fn push_to_talk_is_silent_at_the_start_and_heard_afterwards(cx: &mut TestAppContext) {
        let talk = [hotkey(Action::PushToTalk, ["F13"], &[MIC])];
        let app = WithTray::with_mic(cx, "sounds-talk", &[MIC], &talk);
        app.settle(cx);
        assert_eq!(app.icon().state, mics::State::Muted);
        assert_eq!(app.heard(), []);
        app.press(cx, "F13");
        app.settle(cx);
        assert_eq!(app.heard(), [(vec![1], false)]);
        app.release(cx, "F13");
        app.settle(cx);
        assert_eq!(app.heard(), [(vec![1], true)]);
    }

    #[gpui_kit::test]
    fn the_menu_knows_the_outputs(cx: &mut TestAppContext) {
        let app = WithTray::with_mic(cx, "sounds-outputs", &[MIC], &[]);
        app.connect_outputs(cx, &["speakers", "Headphones"]);
        let devices = app.tray.menus.borrow().devices.clone();
        assert_eq!(devices.iter().map(|device| device.name.as_str()).collect::<Vec<_>>(), ["Headphones", "speakers"]);
        app.tray_events(cx, vec![Event::Mic(1, Change::Output(Some(devices[1].clone())))]);
        assert_eq!(app.mic(cx, 1).output, Some(devices[1].clone()));
        let missing = |cx: &mut TestAppContext| {
            let menus = app.tray.menus.borrow().clone();
            let missing = menus.mics[&1].missing_output(&menus.devices).is_some();
            app.tray_events(cx, vec![Event::Mic(1, Change::Test(true))]);
            let output = app.sounds.0.take().pop().unwrap().output;
            assert_eq!(output.as_deref(), Some("id of speakers"), "never another one");
            missing
        };
        assert!(!missing(cx));
        app.connect_outputs(cx, &["Headphones"]);
        assert!(missing(cx));
        app.connect_outputs(cx, &["Headphones", "speakers"]);
        assert!(!missing(cx));
    }

    #[gpui_kit::test]
    fn a_new_look_is_everywhere_at_once(cx: &mut TestAppContext) {
        use crate::mics::Look;
        let folder = mics::tests::Folder::new("looks");
        let app = WithTray::at(cx, folder.beside("settings.toml"), false, |s| {
            s.tray_notice_shown = true;
            s.mics = [(1, mic_tray(&[MIC])), (2, mic_tray(&[MIC]))].into();
        });
        app.act(cx, |shell, _, _| shell.use_colours(|present| (present != [1, 2, 3]).then_some([1, 2, 3])));
        let settle = |cx: &mut TestAppContext| {
            for _ in 0..3 {
                app.fake.tick(20);
                advance(cx, 20);
            }
        };
        let menu = |cx: &mut TestAppContext, number, change| {
            app.tray_events(cx, vec![Event::Mic(number, change)]);
            settle(cx);
        };
        // Colour and picture of both: on the icon, and on the overlay.
        let seen = || {
            let icons = app.tray.mics.borrow().last().unwrap().clone();
            let icons: Vec<_> = icons.into_iter().map(|icon| (icon.colour, icon.picture)).collect();
            let overlays = app.overlays.shown.borrow().last().unwrap().clone();
            let overlays: Vec<_> = overlays.into_iter().map(|overlay| (overlay.colour, overlay.picture)).collect();
            assert_eq!(icons, overlays);
            icons
        };
        let list = |cx: &mut TestAppContext| {
            app.act(cx, |shell, _, cx| {
                let (mics, pictures) = (&shell.settings.read(cx).mics, shell.pictures.read(cx));
                mics.values().map(|mic| pictures.of(mic, mics::State::Live)).collect::<Vec<_>>()
            })
        };
        let green = mic_art::colour(&Look::Green).unwrap();
        settle(cx);
        assert_eq!(seen(), [(green, None), (green, None)]);
        menu(cx, 1, Change::Look(false, Look::Red));
        assert_eq!(seen(), [(mic_art::colour(&Look::Red).unwrap(), None), (green, None)]);
        // The second time the user closes the dialog.
        for _ in 0..2 {
            menu(cx, 1, Change::AskColour(false));
            assert_eq!(seen(), [([1, 2, 3], None), (green, None)]);
        }
        assert_eq!(app.tray.menus.borrow().mics[&1], app.mic(cx, 1), "the next menu shows it");

        let from = folder.beside("photo.png");
        image::RgbaImage::from_pixel(20, 10, image::Rgba([9, 8, 7, 255])).save(&from).unwrap();
        let answer = |cx: &mut TestAppContext, file: Option<&std::path::PathBuf>| {
            let file = file.cloned();
            cx.simulate_path_prompt_response(|_| file.map(|file| vec![file]));
            settle(cx);
        };
        menu(cx, 1, Change::AskPicture(false));
        answer(cx, None);
        assert_eq!(seen(), [([1, 2, 3], None), (green, None)]);
        menu(cx, 1, Change::AskPicture(false));
        answer(cx, Some(&from));
        // Its own copy is used.
        std::fs::remove_file(&from).unwrap();
        let picture = seen()[0].1.clone().expect("a picture");
        assert_eq!(seen(), [(green, Some(picture.clone())), (green, None)]);
        assert_eq!(list(cx), [Some(picture.clone()), None]);
        assert_eq!(app.tray.menus.borrow().mics[&1].live, Look::Picture("picture-1.png".into()));
        // A refused one: without a window, the reason is a notification.
        app.tray.take();
        std::fs::write(&from, "no picture").unwrap();
        menu(cx, 1, Change::AskPicture(false));
        answer(cx, Some(&from));
        assert_eq!(app.tray.take(), ["It cannot be used: it is not a PNG, ICO, JPEG or BMP file"]);
        assert_eq!(seen()[0].1, Some(picture));

        // Deleted while a dialog is open.
        image::RgbaImage::new(9, 9).save(&from).unwrap();
        menu(cx, 2, Change::AskPicture(true));
        app.act(cx, |shell, _, cx| {
            shell.use_colours(|_| Some([4, 5, 6]));
            // The answer comes after this block.
            shell.change_mic(2, Change::AskColour(true), "", cx);
            shell.settings.update(cx, |settings, _| settings.change(|settings| _ = settings.mics.remove(&2))).unwrap();
        });
        answer(cx, Some(&from));
        assert_eq!(app.act(cx, |shell, _, cx| shell.settings.read(cx).mics.keys().copied().collect::<Vec<_>>()), [1]);
        menu(cx, 2, Change::AskColour(true));
        menu(cx, 2, Change::AskPicture(true));
        assert!(!cx.did_prompt_for_paths(), "nothing is asked for one that is gone");
    }

    #[gpui_kit::test]
    fn exit_in_its_menu_switches_only_that_mic_tray_off(cx: &mut TestAppContext) {
        let app = WithTray::with_mic(cx, "mic-off", &[MIC], &[]);
        app.change_mics(cx, |mics| _ = mics.insert(2, mic_tray(&[STREAM])));
        app.click(cx, mics_page::TITLE);
        let before = app.mic(cx, 1);
        let icons = || app.tray.mics.borrow().last().unwrap().iter().map(|icon| icon.number).collect::<Vec<_>>();
        let last = || app.overlays().pop().unwrap().into_iter().map(|(_, text, _)| text).collect::<Vec<_>>();
        let line = |cx: &mut TestAppContext| {
            cx.update_window(app.window, |_, window, cx| {
                window.render_frame(cx);
                let switch = window.find(("mic-on", 1usize)).checked();
                (window.find(("mic", 1usize)).label().unwrap().to_owned(), switch)
            })
            .unwrap()
        };
        assert_eq!((icons(), last()), (vec![1, 2], vec!["Hardware In 1 live".to_owned(), "B2 live".into()]));
        let on = line(cx);
        assert!(on.0.ends_with(", Live") && on.1 == Some(true), "{on:?}");
        app.tray.take();
        app.fake.take_writes();

        app.tray_events(cx, vec![Event::Mic(1, Change::Off)]);
        app.settle(cx);
        assert_eq!((icons(), last()), (vec![2], vec!["Mic live".to_owned()]), "the only one that is used has no name");
        assert_eq!(line(cx), (on.0.replace(", Live", ", Off"), Some(false)));
        assert_eq!(app.mic(cx, 1), Mic { off: true, ..before.clone() }, "it keeps its settings");
        assert!(app.tray.take().is_empty(), "the application stays as it is");
        // It is silent, and an old menu does not show its overlay.
        app.fake.put("Strip[0].Mute", 1.);
        app.settle(cx);
        app.tray_events(cx, vec![Event::Mic(1, Change::Bring)]);
        assert!(app.heard().is_empty() && app.overlays.brought.take().is_empty());

        app.click(cx, ("mic-on", 1usize));
        app.settle(cx);
        assert_eq!((icons(), last()), (vec![1, 2], vec!["Hardware In 1 muted".to_owned(), "B2 live".into()]));
        assert_eq!((app.mic(cx, 1), app.heard()), (before, vec![]), "nothing is played because of the switch");
        app.fake.put("Strip[0].Mute", 0.);
        app.settle(cx);
        assert_eq!(app.heard(), [(vec![1], false)]);
        assert_eq!(app.fake.take_writes(), [""; 0], "nothing is muted or unmuted");
    }

    #[gpui_kit::test]
    fn an_old_click_or_menu_does_nothing_while_the_mic_tray_is_off(cx: &mut TestAppContext) {
        let app = WithTray::with_mic(cx, "mic-off-old", &[MIC], &[]);
        let is_off = |off: bool| move |mics: &mut BTreeMap<u16, Mic>| mics.get_mut(&1).unwrap().off = off;
        let mut acted = Vec::new();
        for muted in [false, true] {
            for (what, by_menu) in [("click", false), ("menu", true)] {
                // Right after "Exit", and when its icon should be gone.
                for later in [false, true] {
                    app.fake.put("Strip[0].Mute", muted as u8 as f32);
                    app.change_mics(cx, is_off(false));
                    app.settle(cx);
                    app.draw(cx);
                    let icon = app.icon();
                    app.fake.take_writes();
                    let old = if by_menu { from_menu(&icon, !muted) } else { click(&icon) };
                    let off = Event::Mic(1, Change::Off);
                    if later {
                        app.tray_events(cx, vec![off]);
                        app.settle(cx);
                        app.tray_events(cx, vec![old]);
                    } else {
                        app.tray_events(cx, vec![off, old]);
                    }
                    app.settle(cx);
                    let writes = app.fake.take_writes();
                    if !writes.is_empty() {
                        acted.push(format!("{what}, muted: {muted}, later: {later}: {writes:?}"));
                    }
                }
            }
        }
        assert!(acted.is_empty(), "{acted:#?}");
    }

    #[gpui_kit::test]
    fn the_button_in_the_window_works_while_the_mic_tray_is_off(cx: &mut TestAppContext) {
        let app = WithTray::with_mic(cx, "mic-off-button", &[MIC], &[]);
        app.edit_mic(cx, 1);
        for off in [false, true] {
            app.change_mics(cx, |mics| _ = mics.insert(1, Mic { off, ..mic_tray(&[MIC]) }));
            let place = app.in_mic_window(cx, |window, _| window.find("mic-mute").bounds().center());
            let window = app.mic_window(cx).unwrap();
            // Without drawing it here: the user sees what the application has drawn by itself.
            let press = |cx: &mut TestAppContext| {
                cx.update_window(window, |_, window, cx| mouse(window, place, &[true, false], cx)).unwrap();
                app.settle(cx);
                let writes = app.fake.take_writes();
                app.fake.put("Strip[0].Mute", 0.);
                app.fake.put("Bus[6].Mute", 0.);
                app.settle(cx);
                writes
            };
            assert_eq!(press(cx), ["Strip[0].Mute=1"], "off: {off}");
            // As the grid in the window does it.
            app.act(cx, |shell, _, cx| {
                shell.settings.update(cx, |settings, cx| {
                    cx.notify();
                    mics::change(settings, 1, |mic| mic.apply_to.push(STREAM)).unwrap();
                })
            });
            app.settle(cx);
            assert_eq!(press(cx), ["Bus[6].Mute=1", "Strip[0].Mute=1"], "after another link, off: {off}");
        }
    }
}
