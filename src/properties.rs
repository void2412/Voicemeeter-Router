//! The window with the properties of one strip or bus: its name and its Windows format.

use crate::buffers::{self, CHOICES, RECOMMENDED};
use crate::device_names::{self, DeviceNames, Format, Formats, VirtualDevice, original_name};
use crate::icons::{ICONS, LineIcon};
use crate::mixer::{Connection, Line, Mixer, is_name_accepted};
use crate::settings::{SavedFormat, Settings, WindowsRename, Words};
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::{SearchableVec, Select, SelectState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IndexPath, StyledExt as _, TitleBar};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, Pixels, Role, SharedString, TitlebarOptions, Window, WindowBounds, WindowOptions, div, px,
    size,
};
use std::sync::Arc;
use std::time::Duration;

type Choices = SelectState<SearchableVec<SharedString>>;

pub struct Properties {
    line: Line,
    title: String,
    mixer: Entity<Mixer>,
    settings: Entity<Settings>,
    devices: Option<Arc<dyn DeviceNames>>,
    name: Entity<InputState>,
    /// The Voicemeeter device in Windows that belongs to the strip or bus.
    device: Option<VirtualDevice>,
    formats: Option<Formats>,
    choices: Entity<Choices>,
    /// The buffer Voicemeeter has saved, in samples.
    buffer: Option<u32>,
    /// What `buffer_choices` offers.
    buffers: Vec<u32>,
    buffer_choices: Entity<Choices>,
    busy: bool,
    /// How the last action went.
    result: Option<Result<String, String>>,
}

pub fn window_options(title: &str, height: Pixels, cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, size(px(520.), height), cx)),
        window_min_size: Some(size(px(420.), px(280.))),
        titlebar: Some(TitlebarOptions { title: Some(title.to_owned().into()), ..TitleBar::title_bar_options() }),
        ..TitleBar::window_options()
    }
}

/// Says which others have this name, if any.
pub fn same_name(line: Line, name: &str, mixer: &Mixer, words: &Words) -> Option<String> {
    let others = mixer.others_named(line, name);
    let others: Vec<_> = others.iter().map(|other| format!("{} ({})", words.of(*other), other.position())).collect();
    (!others.is_empty()).then(|| format!("Same name as {}.", others.join(" and ")))
}

/// Reads the device and its formats once. Asking for formats takes a few milliseconds per device.
fn read(devices: &dyn DeviceNames, line: Line) -> Result<(VirtualDevice, Formats), String> {
    let device = devices.list()?.into_iter().find(|device| device.pin == line);
    let device = device.ok_or("Windows has no Voicemeeter device for it")?;
    let formats = devices.formats(&device.id)?;
    Ok((device, formats))
}

impl Properties {
    pub fn new(
        line: Line,
        title: String,
        mixer: Entity<Mixer>,
        settings: Entity<Settings>,
        devices: Option<Arc<dyn DeviceNames>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = mixer.read(cx).name(line);
        let name = cx.new(|cx| InputState::new(window, cx).default_value(name));
        cx.subscribe(&name, |this, _, event: &InputEvent, cx| match event {
            InputEvent::PressEnter { .. } => this.rename(cx),
            // The warning about equal names.
            InputEvent::Change => cx.notify(),
            _ => (),
        })
        .detach();
        let choices = cx.new(|cx| SelectState::new(SearchableVec::new(Vec::new()), None, window, cx));

        if let Some(devices) = devices.clone() {
            cx.spawn_in(window, async move |this, cx| {
                let found = cx.background_executor().spawn(async move { read(&*devices, line) }).await;
                this.update_in(cx, |this, window, cx| this.show(found, window, cx)).ok();
            })
            .detach();
        }
        let buffer = devices.as_ref().and_then(|devices| {
            let read = devices.buffer(line.vaio());
            read.inspect_err(|e| log::error!("the buffer of VAIO {} cannot be read: {e}", line.vaio() + 1)).ok()
        });
        let mut buffers = CHOICES.to_vec();
        buffers.extend(buffer.filter(|buffer| !CHOICES.contains(buffer)));
        buffers.sort();
        let titles = buffers.iter().map(|samples| {
            let note = if *samples == RECOMMENDED { " (recommended)" } else { "" };
            format!("{samples} samples{note}").into()
        });
        // The saved one, so that one click brings it back.
        let wanted = settings.read(cx).buffer(line.vaio()).or(buffer);
        let selected = buffers.iter().position(|samples| Some(*samples) == wanted).map(IndexPath::new);
        let titles = SearchableVec::new(titles.collect::<Vec<SharedString>>());
        let buffer_choices = cx.new(|cx| SelectState::new(titles, selected, window, cx));

        let result = devices.is_none().then(|| Err("The audio devices of Windows cannot be read.".into()));
        Self {
            line,
            title,
            mixer,
            settings,
            devices,
            name,
            device: None,
            formats: None,
            choices,
            buffer,
            buffers,
            buffer_choices,
            busy: false,
            result,
        }
    }

    fn show(&mut self, found: Result<(VirtualDevice, Formats), String>, window: &mut Window, cx: &mut Context<Self>) {
        match found {
            Ok((device, formats)) => {
                let titles: Vec<SharedString> = formats.available.iter().map(|f| f.to_string().into()).collect();
                let current = formats.available.iter().position(|f| *f == formats.current);
                self.choices.update(cx, |choices, cx| {
                    choices.set_items(SearchableVec::new(titles), window, cx);
                    choices.set_selected_index(current.map(IndexPath::new), window, cx);
                });
                self.device = Some(device);
                self.formats = Some(formats);
            }
            Err(reason) => self.result = Some(Err(format!("The Windows device cannot be read: {reason}"))),
        }
        cx.notify();
    }

    fn finish(&mut self, result: Result<String, String>, cx: &mut Context<Self>) {
        self.busy = false;
        self.result = Some(result);
        cx.notify();
    }

    fn in_windows(&self, cx: &App) -> bool {
        self.settings.read(cx).windows_rename != WindowsRename::VoicemeeterOnly
    }

    /// For all strips and buses. Names that already differ follow shortly after, see `Shell::outdated_names`.
    fn set_in_windows(&mut self, on: bool, cx: &mut Context<Self>) {
        let choice = if on { WindowsRename::Both } else { WindowsRename::VoicemeeterOnly };
        let saved = self.settings.update(cx, |settings, _| settings.change(|s| s.windows_rename = choice));
        self.result = saved.err().map(|reason| Err(format!("The choice cannot be saved: {reason}")));
        cx.notify();
    }

    fn rename(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if self.mixer.read(cx).connection() != Connection::Connected {
            return self.finish(Err("Voicemeeter is not running.".into()), cx);
        }
        let device = self.device.clone().filter(|_| self.in_windows(cx));
        // The checkbox was shown and left as it is.
        if device.is_some() && self.settings.read(cx).windows_rename == WindowsRename::Ask {
            self.set_in_windows(true, cx);
            if self.settings.read(cx).windows_rename == WindowsRename::Ask {
                return;
            }
        }
        let asked = self.name.read(cx).value().trim().to_owned();
        let (line, mixer, devices) = (self.line, self.mixer.clone(), self.devices.clone());
        mixer.update(cx, |mixer, cx| {
            mixer.set_name(line, &asked);
            cx.notify();
        });
        self.busy = true;
        cx.notify();

        // Goes on to Windows even if this window is closed meanwhile, so that the names do not differ.
        cx.spawn(async move |this, cx| {
            while mixer.read_with(cx, |mixer, _| mixer.is_name_pending(line)) {
                cx.background_executor().timer(Duration::from_millis(20)).await;
            }
            let (reported, connection) = mixer.read_with(cx, |mixer, _| (mixer.name(line), mixer.connection()));
            let mut renamed = None;
            let result = if connection != Connection::Connected || !is_name_accepted(&asked, &reported) {
                Err("Voicemeeter did not accept the name.".into())
            } else if let (Some(devices), Some(device)) = (devices, device) {
                let name = if reported.is_empty() { original_name(line) } else { reported };
                let new = VirtualDevice { name: name.clone(), ..device.clone() };
                let done = if device.name == name {
                    Ok(())
                } else {
                    cx.background_executor().spawn(async move { device_names::rename(&*devices, &device, &name) }).await
                };
                match done {
                    Ok(()) => {
                        renamed = Some(new);
                        Ok("Renamed in Voicemeeter and Windows.".into())
                    }
                    Err(reason) => Err(format!("Renamed in Voicemeeter, but Windows refused the name: {reason}")),
                }
            } else {
                Ok("Renamed in Voicemeeter.".into())
            };
            this.update(cx, |this, cx| {
                this.device = renamed.or(this.device.take());
                this.finish(result, cx);
            })
            .ok();
        })
        .detach();
    }

    fn chosen(&self, cx: &App) -> Option<Format> {
        let row = self.choices.read(cx).selected_index(cx)?.row;
        self.formats.as_ref()?.available.get(row).copied()
    }

    fn apply_format(&mut self, cx: &mut Context<Self>) {
        let (Some(devices), Some(device), Some(formats), Some(new)) =
            (self.devices.clone(), self.device.clone(), &self.formats, self.chosen(cx))
        else {
            return;
        };
        let (old, settings) = (formats.current, self.settings.clone());
        self.busy = true;
        cx.notify();
        // Saved even if this window is closed meanwhile.
        cx.spawn(async move |this, cx| {
            let line = device.pin;
            let set = async move {
                if new == old { Ok(()) } else { device_names::set_format_logged(&*devices, &device, &old, &new) }
            };
            let done = cx.background_executor().spawn(set).await;
            let result = match &done {
                Ok(()) => {
                    let chosen = SavedFormat { bits: new.bits, rate: new.rate };
                    let saved = settings.update(cx, |settings, _| settings.change(|s| s.set_format(line, chosen)));
                    let saved = saved.map(|()| "The format is set and saved.".into());
                    saved.map_err(|e| format!("The format is set, but cannot be saved: {e}"))
                }
                Err(e) => Err(format!("Windows refused the format: {e}")),
            };
            this.update(cx, |this, cx| {
                if let (Ok(()), Some(formats)) = (&done, &mut this.formats) {
                    formats.current = new;
                }
                this.finish(result, cx);
            })
            .ok();
        })
        .detach();
    }

    fn chosen_buffer(&self, cx: &App) -> Option<u32> {
        self.buffers.get(self.buffer_choices.read(cx).selected_index(cx)?.row).copied()
    }

    /// Restarts Voicemeeter, unless it has this buffer already.
    fn apply_buffer(&mut self, cx: &mut Context<Self>) {
        let (Some(devices), Some(samples)) = (self.devices.clone(), self.chosen_buffer(cx)) else { return };
        let (vaio, mixer, settings) = (self.line.vaio(), self.mixer.clone(), self.settings.clone());
        // Another window, or Voicemeeter's own menu, may have changed it since this one was opened.
        let needed = devices.buffer(vaio) != Ok(samples);
        let remote = if needed {
            let paused = mixer.update(cx, |mixer, cx| {
                cx.notify();
                mixer.pause()
            });
            let Some(remote) = paused else { return self.finish(Err("Voicemeeter is not running.".into()), cx) };
            Some(remote)
        } else {
            None
        };
        self.busy = true;
        self.result = None;
        cx.notify();
        // Goes on even if this window is closed meanwhile.
        cx.spawn(async move |this, cx| {
            let mut result = Ok(());
            if let Some(remote) = remote {
                let folder = settings.read_with(cx, |settings, _| settings.folder().to_owned());
                let change = async move { buffers::change(&*remote, &*devices, vaio, samples, &folder) };
                result = cx.background_executor().spawn(change).await;
                mixer.update(cx, |mixer, cx| {
                    mixer.resume();
                    cx.notify();
                });
            }
            let result = result.and_then(|()| {
                let saved = settings.update(cx, |settings, _| settings.change(|s| s.set_buffer(vaio, samples)));
                saved.map_err(|e| format!("The buffer is set, but cannot be saved: {e}"))
            });
            if let Err(e) = &result {
                log::error!("changing the buffer of VAIO {}: {e}", vaio + 1);
            }
            this.update(cx, |this, cx| {
                this.buffer = this.devices.as_ref().and_then(|devices| devices.buffer(vaio).ok());
                this.finish(result.map(|()| "The buffer is set and saved.".into()), cx);
            })
            .ok();
        })
        .detach();
    }

    fn set_icon(&mut self, icon: Option<&'static LineIcon>, cx: &mut Context<Self>) {
        let line = self.line;
        let saved = self.settings.update(cx, |settings, cx| {
            cx.notify();
            settings.change(|s| s.set_icon(line, icon))
        });
        self.result = saved.err().map(|reason| Err(format!("The icon cannot be saved: {reason}")));
        cx.notify();
    }

    fn show_panel(&mut self, cx: &mut Context<Self>) {
        let Some(devices) = self.devices.clone() else { return };
        let line = self.line;
        cx.spawn(async move |this, cx| {
            let opened = cx.background_executor().spawn(async move { devices.show_panel(line) }).await;
            let result = opened.err().map(|e| Err(format!("The VAIO Control Panel does not open: {e}")));
            this.update(cx, |this, cx| {
                this.result = result;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for Properties {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let grey = cx.theme().muted_foreground;
        let note = move |text: String| div().text_xs().text_color(grey).child(text);
        let kind = if matches!(self.line, Line::Strip(_)) { "playback" } else { "recording" };
        let saved = self.settings.read(cx).format(self.line);
        // Also the format in use can be chosen, so that it is kept.
        let changed = self.formats.as_ref().zip(self.chosen(cx)).is_some_and(|(formats, new)| {
            new != formats.current || saved != Some(SavedFormat { bits: new.bits, rate: new.rate })
        });
        let words = &self.settings.read(cx).words;
        let same = same_name(self.line, &self.name.read(cx).value(), self.mixer.read(cx), words).map(|same| {
            let windows = self.device.is_some() && self.in_windows(cx);
            let alike = if windows { ", but their devices in Windows will look alike" } else { "" };
            format!("{same} That is allowed{alike}.")
        });
        let name = div()
            .v_flex()
            .gap_2()
            .child(div().font_semibold().child("Name"))
            .child(
                div().h_flex().gap_2().child(div().flex_1().child(Input::new(&self.name).id("new-name"))).child(
                    Button::new("rename")
                        .primary()
                        .label("Rename")
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, _, cx| this.rename(cx))),
                ),
            )
            .child(note(format!("Leave it empty to use \"{}\".", self.line.position())))
            .children(same.map(|text| {
                div()
                    .id("same-name")
                    .role(Role::Status)
                    .aria_label(text.clone())
                    .test_support()
                    .text_xs()
                    .text_color(cx.theme().warning)
                    .child(text)
            }))
            .children(self.device.as_ref().map(|_| {
                Checkbox::new("in-windows")
                    .label("Keep all names in Windows the same as in Voicemeeter")
                    .checked(self.in_windows(cx))
                    .on_change(cx.listener(|this, checked: &bool, _, cx| this.set_in_windows(*checked, cx)))
            }))
            .children(self.device.as_ref().map(|_| {
                note("Programs that find their device by name may need it selected again afterwards.".into())
            }));
        let current = self.settings.read(cx).icon(self.line).map(|icon| icon.key);
        let choice = |i: usize, icon: Option<&'static LineIcon>| {
            let title = icon.map_or("No icon", |icon| icon.title);
            let chosen = current == icon.map(|icon| icon.key);
            let button = Button::new(("icon", i));
            let button = button
                .outline()
                .when(chosen, |this| this.border_2().border_color(cx.theme().foreground))
                .toggled(chosen)
                .accessibility_label(title)
                .tooltip(title)
                .on_click(cx.listener(move |this, _, _, cx| this.set_icon(icon, cx)));
            match icon {
                Some(icon) => button.icon(icon.colored()),
                None => button.label("None"),
            }
        };
        let icons = div().v_flex().gap_2().child(div().font_semibold().child("Icon")).child(
            div()
                .h_flex()
                .flex_wrap()
                .gap_2()
                .child(choice(0, None))
                .children(ICONS.iter().enumerate().map(|(i, icon)| choice(i + 1, Some(icon)))),
        );
        let format = self.device.as_ref().map(|device| {
            div()
                .v_flex()
                .gap_2()
                .child(div().font_semibold().child("Bit depth and sample rate"))
                .child(
                    div()
                        .h_flex()
                        .gap_2()
                        .child(div().flex_1().min_w_0().child(Select::new(&self.choices).id("format")))
                        .child(
                            Button::new("apply-format")
                                .primary()
                                .label("Apply")
                                .disabled(self.busy || !changed)
                                .on_click(cx.listener(|this, _, _, cx| this.apply_format(cx))),
                        ),
                )
                .child(note(format!("Of the Windows {kind} device \"{}\".", device.name)))
                .child(note(match saved {
                    Some(_) => "Saved. The app sets it again if something else changes it.".into(),
                    None => "Click Apply to keep it, even if something else changes it.".into(),
                }))
        });
        let saved = self.settings.read(cx).buffer(self.line.vaio());
        let chosen = self.chosen_buffer(cx);
        let changed = chosen.is_some() && (chosen != self.buffer || chosen != saved);
        let restarts = chosen != self.buffer;
        let buffer = self.buffer.map(|now| {
            let word = &self.settings.read(cx).words;
            let vaio = self.line.vaio();
            let shared = format!("{} {} and {} {}", word.strip, vaio + 1, word.bus, Line::Bus(vaio).position());
            div()
                .v_flex()
                .gap_2()
                .child(div().font_semibold().child("VAIO buffer"))
                .child(
                    div()
                        .h_flex()
                        .gap_2()
                        .child(div().flex_1().min_w_0().child(Select::new(&self.buffer_choices).id("buffer")))
                        .child(
                            Button::new("apply-buffer")
                                .primary()
                                .label(if restarts { "Apply and restart" } else { "Apply" })
                                .disabled(self.busy || !changed)
                                .on_click(cx.listener(|this, _, _, cx| this.apply_buffer(cx))),
                        ),
                )
                .children(saved.filter(|saved| *saved != now).map(|saved| {
                    div()
                        .text_xs()
                        .text_color(cx.theme().warning)
                        .child(format!("Voicemeeter uses {now} samples, but {saved} are saved here."))
                }))
                .child(note(format!(
                    "Used by {shared}. Less means less delay, but too little makes the sound crackle."
                )))
                .child(note(
                    "A change closes Voicemeeter and opens it again with the same settings. \
                     There is no sound for about 10 seconds."
                        .into(),
                ))
        });
        let panel = self.devices.is_some().then(|| {
            Button::new("show-panel")
                .label("Show VAIO Control Panel")
                .on_click(cx.listener(|this, _, _, cx| this.show_panel(cx)))
        });
        let result = self.result.clone().map(|result| {
            let failed = result.is_err();
            let text = result.unwrap_or_else(|e| e);
            div()
                .id("result")
                .role(Role::Status)
                .aria_label(text.clone())
                .test_support()
                .text_sm()
                .when(failed, |this| this.text_color(cx.theme().danger))
                .child(text)
        });
        div()
            .v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(TitleBar::new().child(self.title.clone()))
            .child(
                div()
                    .id("content")
                    .v_flex()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_4()
                    .gap_6()
                    .child(name)
                    .child(icons)
                    .children(format)
                    .children(buffer)
                    .children(panel)
                    .children(result),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{advance, open_with};
    use crate::device_names::fake::Fake as FakeDevices;
    use crate::remote::fake::Fake;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AnyWindowHandle, TestAppContext};

    struct Rig {
        fake: Arc<Fake>,
        devices: Arc<FakeDevices>,
        main: AnyWindowHandle,
        folder: std::path::PathBuf,
    }

    impl Rig {
        fn new(cx: &mut TestAppContext, test: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("voicemeeter-router-{test}-{}", std::process::id()));
            let settings = Settings::load(&folder.join("settings.toml")).unwrap();
            let (fake, devices) = (Arc::new(Fake::potato()), Arc::new(FakeDevices::new(original_name)));
            *devices.voicemeeter.lock().unwrap() = Some(fake.clone());
            let main = open_with(cx, fake.clone(), devices.clone(), settings, 1900., 1000.);
            Self { fake, devices, main, folder }
        }

        /// Right-clicks a heading and returns the new window.
        fn open(&self, cx: &mut TestAppContext, line: Line) -> AnyWindowHandle {
            let before = cx.windows();
            act(cx, self.main, |w, cx| w.right_click(("name", line.index()), cx));
            advance(cx, 100);
            cx.windows().into_iter().find(|w| !before.contains(w)).expect("no new window")
        }

        fn choice(&self) -> WindowsRename {
            Settings::load(&self.folder.join("settings.toml")).unwrap().windows_rename
        }
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.folder).ok();
        }
    }

    fn act<R>(cx: &mut TestAppContext, window: AnyWindowHandle, action: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let result = cx
            .update_window(window, |_, window, cx| {
                window.render_frame(cx);
                action(window, cx)
            })
            .unwrap();
        cx.run_until_parked();
        result
    }

    fn rename(rig: &Rig, cx: &mut TestAppContext, window: AnyWindowHandle, name: &str) -> String {
        act(cx, window, |w, cx| {
            w.click("new-name", cx);
            w.press("ctrl-a", cx);
            w.press("backspace", cx);
            w.input(name, cx);
            w.press("enter", cx);
        });
        for _ in 0..50 {
            rig.fake.tick(20);
            advance(cx, 20);
        }
        result(cx, window)
    }

    fn result(cx: &mut TestAppContext, window: AnyWindowHandle) -> String {
        act(cx, window, |w, _| w.find("result").label().unwrap().to_owned())
    }

    #[gpui_kit::test]
    fn renames_in_both_places_and_back(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "both");
        rig.fake.state().longest_name = 8;
        for (line, label) in [(Line::Strip(6), "Strip[6].Label"), (Line::Bus(5), "Bus[5].Label")] {
            let window = rig.open(cx, line);
            // Voicemeeter shortens the name, and Windows gets the same.
            assert_eq!(rename(&rig, cx, window, " Game sound "), "Renamed in Voicemeeter and Windows.");
            assert_eq!(rename(&rig, cx, window, ""), "Renamed in Voicemeeter and Windows.");
            assert_eq!(rig.fake.take_writes(), [format!("{label}=Game sound"), format!("{label}=")]);
            let renames = std::mem::take(&mut *rig.devices.renames.lock().unwrap());
            assert_eq!(renames, [format!("{line:?}=Game sou"), format!("{line:?}={}", original_name(line))]);
        }
        assert_eq!(rig.choice(), WindowsRename::Both);
    }

    #[gpui_kit::test]
    fn an_equal_name_is_allowed_with_a_warning(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "equal");
        rig.fake.put_text("Strip[1].Label", "Game");
        rig.fake.put_text("Bus[0].Label", "game ");
        advance(cx, 100);
        let on_page = |cx: &mut TestAppContext| -> Vec<(usize, String)> {
            act(cx, rig.main, |w, _| {
                let sign = |i: usize| Some((i, w.try_find(("same-name", i))?.label()?.to_owned()));
                (0..16).filter_map(sign).collect()
            })
        };
        let (strip, bus) = ("Same name as Bus 1 (A1).", "Same name as Strip 2 (Hardware In 2).");
        assert_eq!(on_page(cx), [(1, strip.to_owned()), (8, bus.to_owned())]);

        let window = rig.open(cx, Line::Strip(0));
        let warning = |cx: &mut TestAppContext| {
            act(cx, window, |w, _| w.try_find("same-name").map(|warning| warning.label().unwrap().to_owned()))
        };
        assert_eq!(warning(cx), None);
        // Already while typing.
        act(cx, window, |w, cx| {
            w.click("new-name", cx);
            w.input("GAME", cx);
        });
        let both = "Same name as Strip 2 (Hardware In 2) and Bus 1 (A1). That is allowed";
        assert_eq!(warning(cx), Some(format!("{both}, but their devices in Windows will look alike.")));
        assert_eq!((rig.fake.take_writes().len(), on_page(cx).len()), (0, 2));
        act(cx, window, |w, cx| w.click("in-windows", cx));
        assert_eq!(warning(cx), Some(format!("{both}.")));
        assert_eq!(rename(&rig, cx, window, "Game"), "Renamed in Voicemeeter.");
        assert_eq!(on_page(cx).len(), 3);

        // It goes when the others get another name, also in Voicemeeter, and empty names are not equal.
        rig.fake.put_text("Strip[1].Label", "");
        rig.fake.put_text("Bus[0].Label", "");
        advance(cx, 100);
        assert_eq!((warning(cx), on_page(cx)), (None, vec![]));
    }

    #[gpui_kit::test]
    fn an_icon_is_shown_left_of_a_strip_and_right_of_a_bus(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "icon");
        let shown = |cx: &mut TestAppContext, line: Line| {
            act(cx, rig.main, |w, _| {
                let icon = w.try_find(("line-icon", line.index()))?;
                let format = w.find(("heading-format", line.index())).bounds();
                Some((icon.label().unwrap().to_owned(), icon.bounds().center().x < format.left()))
            })
        };
        for (line, left) in [(Line::Strip(2), true), (Line::Bus(3), false)] {
            assert_eq!(shown(cx, line), None);
            let window = rig.open(cx, line);
            act(cx, window, |w, cx| w.click(("icon", 5usize), cx));
            assert_eq!(shown(cx, line), Some(("Music".into(), left)));
            act(cx, window, |w, cx| {
                assert_eq!(w.find(("icon", 5usize)).checked(), Some(true));
                assert_eq!(w.find(("icon", 0usize)).checked(), Some(false));
                w.click(("icon", 9usize), cx);
            });
            assert_eq!(shown(cx, line), Some(("Game".into(), left)));
            let saved = Settings::load(&rig.folder.join("settings.toml")).unwrap();
            assert_eq!(saved.icon(line).map(|icon| icon.key), Some("game"));
            act(cx, window, |w, cx| w.click(("icon", 0usize), cx));
            assert_eq!(shown(cx, line), None);
        }
        assert!(rig.fake.take_writes().is_empty());
    }

    #[gpui_kit::test]
    fn windows_is_left_alone_if_the_user_wants_or_voicemeeter_refuses(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "only");
        rig.fake.state().refuse.insert("Strip[1].Label".into());
        let refused = rig.open(cx, Line::Strip(1));
        assert_eq!(rename(&rig, cx, refused, "Mic"), "Voicemeeter did not accept the name.");
        let window = rig.open(cx, Line::Strip(0));
        act(cx, window, |w, cx| w.click("in-windows", cx));
        assert_eq!(rename(&rig, cx, window, "Mic"), "Renamed in Voicemeeter.");
        assert_eq!(rename(&rig, cx, window, ""), "Renamed in Voicemeeter.");
        assert_eq!(rig.choice(), WindowsRename::VoicemeeterOnly);
        rig.fake.state().online = false;
        advance(cx, 100);
        assert_eq!(rename(&rig, cx, window, "Other"), "Voicemeeter is not running.");
        assert!(rig.devices.renames.lock().unwrap().is_empty());
    }

    #[gpui_kit::test]
    fn a_refusal_of_windows_keeps_the_name_and_tells_why(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "refusal");
        *rig.devices.refuse.lock().unwrap() = Some("access denied".into());
        let window = rig.open(cx, Line::Strip(7));
        assert!(rename(&rig, cx, window, "Music").contains("access denied"));
        assert_eq!(rig.fake.text("Strip[7].Label"), "Music");
    }

    #[gpui_kit::test]
    fn formats_are_read_once_per_window_and_changed_on_request(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "format");
        let reads = || rig.devices.format_reads.lock().unwrap().clone();
        advance(cx, 3000);
        assert!(reads().is_empty(), "read without a right click");
        let window = rig.open(cx, Line::Bus(1));
        advance(cx, 3000);
        assert_eq!(reads(), ["Bus(1)"]);
        // The list starts at the current format, the last of four; go to the one before it.
        act(cx, window, |w, cx| {
            assert_eq!(w.find("format").value(), Some("2 channels, 24 bit, 48000 Hz (Studio Quality)"));
            w.within("format").click("input", cx);
        });
        act(cx, window, |w, cx| w.press("up", cx));
        act(cx, window, |w, cx| w.press("enter", cx));
        assert!(rig.devices.format_changes.lock().unwrap().is_empty(), "choosing alone changes nothing");
        act(cx, window, |w, cx| w.click("apply-format", cx));
        advance(cx, 100);
        assert_eq!(result(cx, window), "The format is set and saved.");
        let saved = || Settings::load(&rig.folder.join("settings.toml")).unwrap();
        assert_eq!(saved().format(Line::Bus(1)), Some(SavedFormat { bits: 24, rate: 44100 }));
        advance(cx, 400);
        let heading = act(cx, rig.main, |w, _| w.find(("heading-format", 9usize)).label().unwrap().to_owned());
        assert_eq!(heading, "24 bit, 44100 Hz");
        let changes = rig.devices.format_changes.lock().unwrap().clone();
        assert_eq!(changes, ["Bus(1)=2 channels, 24 bit, 44100 Hz (Studio Quality)"]);
        assert_eq!(rig.fake.take_writes(), [""; 0]);
    }

    #[gpui_kit::test]
    fn the_format_in_use_can_be_kept(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "keep");
        let window = rig.open(cx, Line::Strip(0));
        act(cx, window, |w, cx| w.click("apply-format", cx));
        advance(cx, 100);
        assert_eq!(result(cx, window), "The format is set and saved.");
        assert!(rig.devices.format_changes.lock().unwrap().is_empty());
        let settings = Settings::load(&rig.folder.join("settings.toml")).unwrap();
        assert_eq!(settings.format(Line::Strip(0)), Some(SavedFormat { bits: 24, rate: 48000 }));
    }

    #[gpui_kit::test]
    fn a_buffer_is_changed_with_a_restart_and_saved(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "buffer");
        rig.fake.put_text("Strip[0].Label", "Mic");
        advance(cx, 100);
        let window = rig.open(cx, Line::Bus(5));
        act(cx, window, |w, cx| {
            assert_eq!(w.find("buffer").value(), Some("7168 samples (recommended)"));
            w.within("buffer").click("input", cx);
        });
        act(cx, window, |w, cx| w.press("up", cx));
        act(cx, window, |w, cx| w.press("enter", cx));
        advance(cx, 100);
        assert!(rig.fake.take_writes().is_empty(), "choosing alone changes nothing");
        act(cx, window, |w, cx| w.click("apply-buffer", cx));
        advance(cx, 3000);
        assert_eq!(result(cx, window), "The buffer is set and saved.");
        assert_eq!(rig.devices.buffer(5), Ok(6144));
        let saved = Settings::load(&rig.folder.join("settings.toml")).unwrap();
        assert_eq!(saved.buffer(5), Some(6144));
        // The settings Voicemeeter started with were neither shown nor passed on to Windows.
        assert_eq!(rig.fake.text("Strip[0].Label"), "Mic");
        assert!(rig.devices.renames.lock().unwrap().iter().all(|rename| !rename.contains("Old")));
        assert!(rig.fake.take_writes().iter().all(|write| write.starts_with("Command.")));
        act(cx, rig.main, |w, _| assert!(w.try_find("message").is_none(), "the page must return"));

        // The same buffer again needs no restart, and without Voicemeeter there is nothing to restart.
        rig.devices.buffers.lock().unwrap()[0] = 3072;
        let window = rig.open(cx, Line::Strip(0));
        act(cx, window, |w, cx| w.click("apply-buffer", cx));
        advance(cx, 100);
        assert_eq!(result(cx, window), "The buffer is set and saved.");
        assert!(rig.fake.take_writes().is_empty());
        let window = rig.open(cx, Line::Strip(1));
        act(cx, window, |w, cx| w.within("buffer").click("input", cx));
        act(cx, window, |w, cx| w.press("up", cx));
        act(cx, window, |w, cx| w.press("enter", cx));
        rig.fake.state().online = false;
        advance(cx, 100);
        act(cx, window, |w, cx| w.click("apply-buffer", cx));
        advance(cx, 100);
        assert_eq!(result(cx, window), "Voicemeeter is not running.");
        assert_eq!(rig.devices.buffer(1), Ok(7168));
    }

    #[gpui_kit::test]
    fn the_control_panel_opens_at_the_strip_or_bus(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "panel");
        for line in [Line::Strip(4), Line::Bus(7)] {
            let window = rig.open(cx, line);
            act(cx, window, |w, cx| w.click("show-panel", cx));
            advance(cx, 100);
            assert!(act(cx, window, |w, _| w.try_find("result").is_none()));
        }
        assert_eq!(*rig.devices.panels.lock().unwrap(), [Line::Strip(4), Line::Bus(7)]);
        *rig.devices.refuse.lock().unwrap() = Some("not installed".into());
        let window = rig.open(cx, Line::Bus(0));
        act(cx, window, |w, cx| w.click("show-panel", cx));
        advance(cx, 100);
        assert!(result(cx, window).contains("not installed"));
    }

    #[gpui_kit::test]
    fn a_second_right_click_does_not_open_a_second_window(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "second");
        let window = rig.open(cx, Line::Strip(2));
        let count = cx.windows().len();
        act(cx, rig.main, |w, cx| w.right_click(("name", 2usize), cx));
        advance(cx, 100);
        assert_eq!(cx.windows().len(), count);
        cx.update_window(window, |_, window, _| window.remove_window()).unwrap();
        cx.run_until_parked();
        rig.open(cx, Line::Strip(2));
    }
}
