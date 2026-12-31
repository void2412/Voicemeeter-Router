//! The window with the settings of the application itself. Texts: contracts/external-interfaces.md of spec 005.

use crate::fx_page::{note, status, words};
use crate::settings::Settings;
use crate::startup::Startup;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, TitleBar};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, Entity, FocusHandle, KeyDownEvent, Window, div};

pub const TITLE: &str = "Settings";

pub struct SettingsWindow {
    settings: Entity<Settings>,
    /// Windows' list of what it starts.
    list: Result<Startup, String>,
    /// What Windows said last.
    startup: bool,
    /// Whether this run draws with the graphics card.
    running: bool,
    /// Why the last change failed.
    error: Option<String>,
    focus: FocusHandle,
}

impl SettingsWindow {
    pub fn new(settings: Entity<Settings>, running: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        // The user may come back from the Task Manager, where it can be changed too.
        cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.read_startup(cx);
            }
        })
        .detach();
        // So that Tab and Escape work without a click.
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let mut this = Self { settings, list: Startup::new(), startup: false, running, error: None, focus };
        this.read_startup(cx);
        this
    }

    pub fn read_startup(&mut self, cx: &mut Context<Self>) {
        self.startup = self.list.as_ref().is_ok_and(Startup::is_on);
        cx.notify();
    }

    fn set_startup(&mut self, on: bool, cx: &mut Context<Self>) {
        let changed = self.list.as_ref().map_err(String::clone).and_then(|list| list.switch(on));
        self.error = changed.err();
        self.read_startup(cx);
    }

    /// Changes one of the settings in the file.
    fn set(&mut self, name: &str, entry: impl Fn(&mut Settings) -> &mut bool, on: bool, cx: &mut Context<Self>) {
        let word = |on| if on { "on" } else { "off" };
        let saved = self.settings.update(cx, |settings, cx| {
            cx.notify();
            settings.change(|settings| *entry(settings) = on)
        });
        match &saved {
            Ok(()) => log::info!("{name}: {} → {}", word(!on), word(on)),
            Err(e) => log::error!("{name}: {} → {} failed ({e})", word(!on), word(on)),
        }
        self.error = saved.err();
        cx.notify();
    }
}

/// The name of a setting with a line that explains it, and its switch.
fn row(
    name: &'static str,
    line: &'static str,
    on: bool,
    change: impl Fn(&mut SettingsWindow, bool, &mut Context<SettingsWindow>) + 'static,
    cx: &Context<SettingsWindow>,
) -> Div {
    let change = cx.listener(move |this, on: &bool, _, cx| change(this, *on, cx));
    div()
        .h_flex()
        .gap_4()
        .child(div().v_flex().flex_1().min_w_0().gap_1().child(name).child(note(line, cx)))
        .child(Switch::new(name).checked(on).accessibility_label(name).on_change(change))
}

impl Render for SettingsWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = self.settings.read(cx);
        let (keep, accelerated) = (settings.keep_in_tray, settings.hardware_acceleration);
        let close = |event: &KeyDownEvent, window: &mut Window, _: &mut App| {
            if event.keystroke.key == "escape" {
                window.remove_window();
            }
        };
        let to_apply = "To apply it, choose Exit in the menu of the tray icon and start the app again.";
        div()
            .v_flex()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(close)
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(TitleBar::new().child(TITLE))
            .child(
                div()
                    .id("content")
                    .v_flex()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_4()
                    .gap_6()
                    .child(row(
                        "Start with Windows",
                        "Starts after you sign in, with only the tray icon.",
                        self.startup,
                        Self::set_startup,
                        cx,
                    ))
                    .child(row(
                        "Keep running in the tray",
                        "The window's × hides it. When off, × exits the app.",
                        keep,
                        |this, on, cx| {
                            this.set("keep running in the tray", |settings| &mut settings.keep_in_tray, on, cx)
                        },
                        cx,
                    ))
                    .child(row(
                        "Hardware acceleration",
                        "Draws with the graphics card instead of the processor.",
                        accelerated,
                        |this, on, cx| {
                            this.set("hardware acceleration", |settings| &mut settings.hardware_acceleration, on, cx)
                        },
                        cx,
                    ))
                    .when(accelerated != self.running, |this| {
                        this.child(words(to_apply).text_sm().text_color(cx.theme().warning))
                    })
                    .children(self.error.as_ref().map(|reason| {
                        status("settings-error", format!("It cannot be changed: {reason}"), cx.theme().danger)
                    })),
            )
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::app::tests::press_on;
    use crate::startup::tests::{Key, refused};
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AnyWindowHandle, TestAppContext, VisualTestContext, base::Root, px, size};
    use std::path::PathBuf;

    const START: &str = "Start with Windows";
    const KEEP: &str = "Keep running in the tray";
    const DRAWING: &str = "Hardware acceleration";
    const TO_APPLY: &str = "To apply it, choose Exit in the menu of the tray icon and start the app again.";

    impl SettingsWindow {
        /// Instead of Windows' real list.
        pub fn use_list(&mut self, list: Startup, cx: &mut Context<Self>) {
            self.list = Ok(list);
            self.read_startup(cx);
        }

        pub fn startup(&self) -> bool {
            self.startup
        }
    }

    struct Rig {
        folder: PathBuf,
        settings: Entity<Settings>,
        key: Key,
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.folder).ok();
        }
    }

    impl Rig {
        fn new(cx: &mut TestAppContext, test: &str) -> Self {
            cx.update(gpui_kit::init);
            let folder = std::env::temp_dir().join(format!("vmr-settings-window-{test}-{}", std::process::id()));
            let settings = Settings::load(&folder.join("settings.toml")).unwrap();
            Self { folder, settings: cx.new(|_| settings), key: Key::new(test) }
        }

        fn saved(&self) -> Settings {
            Settings::load(&self.folder.join("settings.toml")).unwrap()
        }

        fn open(&self, cx: &mut TestAppContext, list: Startup) -> (AnyWindowHandle, Entity<SettingsWindow>) {
            let (settings, mut view) = (self.settings.clone(), None);
            let window = cx.open_window(size(px(520.), px(400.)), |window, cx| {
                let settings = cx.new(|cx| {
                    let mut this = SettingsWindow::new(settings, true, window, cx);
                    this.use_list(list, cx);
                    this
                });
                view = Some(settings.clone());
                Root::new(settings, window, cx)
            });
            (window.into(), view.unwrap())
        }
    }

    fn act<R>(cx: &mut TestAppContext, window: AnyWindowHandle, act: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let result = cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            act(window, cx)
        });
        cx.run_until_parked();
        result.unwrap()
    }

    fn shown(cx: &mut TestAppContext, window: AnyWindowHandle) -> [bool; 3] {
        act(cx, window, |w, _| [START, KEEP, DRAWING].map(|name| w.find(name).checked().unwrap()))
    }

    fn error(cx: &mut TestAppContext, window: AnyWindowHandle) -> Option<String> {
        act(cx, window, |w, _| Some(w.try_find("settings-error")?.label()?.to_owned()))
    }

    #[gpui_kit::test]
    fn a_switch_changes_its_setting_at_once(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "switches");
        let (window, _) = rig.open(cx, rig.key.startup());
        assert_eq!(shown(cx, window), [false, true, true]);
        for name in [START, KEEP, DRAWING] {
            assert_eq!(act(cx, window, |w, _| w.find(name).label().map(str::to_owned)).as_deref(), Some(name));
        }
        for on in [true, false, true] {
            act(cx, window, |w, cx| w.click(START, cx));
            assert_eq!((rig.key.startup().is_on(), shown(cx, window)[0]), (on, on));
        }
        for on in [false, true, false] {
            act(cx, window, |w, cx| w.click(KEEP, cx));
            assert_eq!((rig.saved().keep_in_tray, shown(cx, window)[1]), (on, on));
            act(cx, window, |w, cx| w.click(DRAWING, cx));
            assert_eq!((rig.saved().hardware_acceleration, shown(cx, window)[2]), (on, on));
        }
        assert_eq!(error(cx, window), None);
    }

    #[gpui_kit::test]
    fn a_refused_change_says_why_and_leaves_the_switch(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "refused");
        let (window, view) = rig.open(cx, refused());
        act(cx, window, |w, cx| w.click(START, cx));
        assert!(error(cx, window).unwrap().starts_with("It cannot be changed: "));
        // The folder cannot be made where a file has its name.
        std::fs::write(&rig.folder, "").unwrap();
        for name in [KEEP, DRAWING] {
            view.update(cx, |view, _| view.error = None);
            act(cx, window, |w, cx| w.click(name, cx));
            assert!(error(cx, window).unwrap().contains("settings.toml"), "{name}");
        }
        assert_eq!(shown(cx, window), [false, true, true]);
        std::fs::remove_file(&rig.folder).unwrap();
        act(cx, window, |w, cx| w.click(KEEP, cx));
        assert_eq!((error(cx, window), shown(cx, window)), (None, [false, false, true]));
    }

    #[gpui_kit::test]
    fn a_change_in_windows_is_seen_on_coming_back(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "elsewhere");
        let (window, _) = rig.open(cx, rig.key.startup());
        for on in [true, false] {
            VisualTestContext::from_window(window, cx).deactivate_window();
            rig.key.startup().switch(on).unwrap();
            assert_eq!(shown(cx, window)[0], !on, "read all the time");
            act(cx, window, |w, _| w.activate_window());
            assert_eq!(shown(cx, window)[0], on);
        }
    }

    #[gpui_kit::test]
    fn the_keyboard_is_enough(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "keyboard");
        let (window, _) = rig.open(cx, rig.key.startup());
        act(cx, window, |w, cx| w.press("tab", cx));
        act(cx, window, |w, cx| w.press("space", cx));
        assert_eq!(shown(cx, window), [true, true, true]);
        act(cx, window, |w, cx| press_on(w, KEEP, "space", cx));
        assert_eq!(shown(cx, window), [true, false, true]);
        act(cx, window, |w, cx| w.press("escape", cx));
        assert!(cx.windows().is_empty());
        // Also before anything else is pressed.
        let (window, _) = rig.open(cx, rig.key.startup());
        act(cx, window, |w, cx| w.press("escape", cx));
        assert!(cx.windows().is_empty());
    }

    #[gpui_kit::test]
    fn it_says_how_to_apply_hardware_acceleration(cx: &mut TestAppContext) {
        let rig = Rig::new(cx, "apply");
        let says = |cx: &mut TestAppContext, window| act(cx, window, |w, _| w.try_find(TO_APPLY).is_some());
        let (window, _) = rig.open(cx, rig.key.startup());
        assert!(!says(cx, window));
        act(cx, window, |w, cx| w.click(DRAWING, cx));
        assert!(says(cx, window));
        act(cx, window, |w, _| w.remove_window());
        let (window, _) = rig.open(cx, rig.key.startup());
        assert!(says(cx, window), "forgotten");
        act(cx, window, |w, cx| w.click(DRAWING, cx));
        assert!(!says(cx, window));
    }
}
