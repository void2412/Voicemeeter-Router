//! The window with the properties of one strip or bus: its name and its Windows format.

use crate::device_names::{DeviceNames, Format, Formats, VirtualDevice, original_name};
use crate::mixer::{Connection, Line, Mixer, is_name_accepted};
use crate::settings::{Settings, WindowsRename};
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
    in_windows: bool,
    /// The Voicemeeter device in Windows that belongs to the strip or bus.
    device: Option<VirtualDevice>,
    formats: Option<Formats>,
    choices: Entity<Choices>,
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

/// Reads the device and its formats once. Asking for formats takes a few milliseconds per device.
fn read(devices: &dyn DeviceNames, line: Line) -> Result<(VirtualDevice, Formats), String> {
    let device = devices.list()?.into_iter().find(|device| device.pin == line);
    let device = device.ok_or("Windows has no Voicemeeter device for it")?;
    let formats = devices.formats(&device.id)?;
    Ok((device, formats))
}

/// As in the log: "playback pin 6".
fn place(line: Line) -> String {
    match line {
        Line::Strip(i) => format!("playback pin {}", i + 1),
        Line::Bus(i) => format!("recording pin {}", i + 1),
    }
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
        cx.subscribe(&name, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.rename(cx);
            }
        })
        .detach();
        let in_windows = settings.read(cx).windows_rename != WindowsRename::VoicemeeterOnly;
        let choices = cx.new(|cx| SelectState::new(SearchableVec::new(Vec::new()), None, window, cx));

        if let Some(devices) = devices.clone() {
            cx.spawn_in(window, async move |this, cx| {
                let found = cx.background_executor().spawn(async move { read(&*devices, line) }).await;
                this.update_in(cx, |this, window, cx| this.show(found, window, cx)).ok();
            })
            .detach();
        }
        let result = devices.is_none().then(|| Err("The audio devices of Windows cannot be read.".into()));
        Self {
            line,
            title,
            mixer,
            settings,
            devices,
            name,
            in_windows,
            device: None,
            formats: None,
            choices,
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

    fn rename(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if self.mixer.read(cx).connection() != Connection::Connected {
            return self.finish(Err("Voicemeeter is not running.".into()), cx);
        }
        let device = self.device.clone().filter(|_| self.in_windows);
        if self.device.is_some() {
            let choice = if self.in_windows { WindowsRename::Both } else { WindowsRename::VoicemeeterOnly };
            if self.settings.read(cx).windows_rename != choice {
                let saved = self.settings.update(cx, |settings, _| settings.change(|s| s.windows_rename = choice));
                if let Err(reason) = saved {
                    return self.finish(Err(format!("Nothing was renamed, the choice cannot be saved: {reason}")), cx);
                }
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
                    cx.background_executor()
                        .spawn(async move {
                            devices
                                .rename(&device.id, &name)
                                .inspect_err(|e| {
                                    log::error!("Windows {}: {:?} → {name:?} failed ({e})", place(line), device.name)
                                })
                                .inspect(|_| log::info!("Windows {}: {:?} → {name:?}", place(line), device.name))
                        })
                        .await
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
        let (old, place) = (formats.current, place(self.line));
        self.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let done = cx.background_executor().spawn(async move { devices.set_format(&device.id, &new) }).await;
            match &done {
                Ok(()) => log::info!("Windows {place} format: {old} → {new}"),
                Err(e) => log::error!("Windows {place} format: {old} → {new} failed ({e})"),
            }
            this.update(cx, |this, cx| {
                if let (Ok(()), Some(formats)) = (&done, &mut this.formats) {
                    formats.current = new;
                }
                let result = done.map(|()| "The format was changed.".into());
                this.finish(result.map_err(|e| format!("Windows refused the format: {e}")), cx);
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
        let changed = self.formats.as_ref().is_some_and(|f| self.chosen(cx).is_some_and(|new| new != f.current));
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
            .children(self.device.as_ref().map(|_| {
                Checkbox::new("in-windows")
                    .label("Also rename its device in Windows")
                    .checked(self.in_windows)
                    .on_change(cx.listener(|this, checked: &bool, _, cx| {
                        this.in_windows = *checked;
                        cx.notify();
                    }))
            }))
            .children(self.device.as_ref().map(|_| {
                note("Programs that find their device by name may need it selected again afterwards.".into())
            }));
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
            .child(div().v_flex().flex_1().min_h_0().p_4().gap_6().child(name).children(format).children(result))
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
        assert_eq!(result(cx, window), "The format was changed.");
        advance(cx, 400);
        let heading = act(cx, rig.main, |w, _| w.find(("heading-format", 9usize)).label().unwrap().to_owned());
        assert_eq!(heading, "24 bit, 44100 Hz");
        let changes = rig.devices.format_changes.lock().unwrap().clone();
        assert_eq!(changes, ["Bus(1)=2 channels, 24 bit, 44100 Hz (Studio Quality)"]);
        assert_eq!(rig.fake.take_writes(), [""; 0]);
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
