// No console window beside the application.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod administrator;
mod app;
mod buffers;
mod controls;
mod device_names;
mod effects;
mod flow;
mod flow_page;
mod fx;
mod fx_page;
mod hotkeys;
mod hotkeys_page;
mod icons;
mod instance;
mod keys;
mod logfile;
mod mic_art;
mod mic_window;
mod mics;
mod mics_page;
mod mixer;
mod mixer_page;
mod outputs;
mod overlay;
mod programs;
mod properties;
mod remote;
mod settings;
mod settings_window;
mod sounds;
mod sources;
mod startup;
mod tray;

use app::{Problem, Shell};
use device_names::{DeviceNames, Windows};
use gpui_kit::component::TitleBar;
use gpui_kit::{App, AppContext as _, TitlebarOptions, Window, WindowBounds, WindowOptions, px, size};
use instance::CloseRequest;
use programs::Programs;
use remote::{Dll, Remote};
use settings::Settings;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

fn main() {
    if let Some(code) = administrator::start(std::env::args()) {
        std::process::exit(code);
    }
    // Before anything else, so that the one before has saved its settings and left Voicemeeter.
    let instance = claim_instance();
    let folder = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(app::TITLE);
    if let Err(e) = logfile::start(&folder.join("voicemeeter-router.log")) {
        eprintln!("no log file: {e}");
    }
    let (close_request, settings) = match instance {
        Ok(request) => (Some(request), Settings::load(&folder.join("settings.toml"))),
        Err(problem) => (None, Err(problem)),
    };

    if settings.as_ref().is_ok_and(|settings| !settings.hardware_acceleration) {
        // Read by vendor/gpui_renderer_d3d11 when it opens the first window.
        // SAFETY: always sound on Windows, and no other thread runs yet.
        unsafe { std::env::set_var("VOICEMEETER_ROUTER_SOFTWARE_DRAWING", "1") };
    }

    // With a problem in the settings there is nothing to keep running.
    let tray = settings.is_ok().then(tray::Windows::start).and_then(|started| {
        started.inspect_err(|e| log::error!("no tray icon, so closing the window ends the application: {e}")).ok()
    });
    let (tray, events) = tray.map(|(tray, events)| (Rc::new(tray), events)).unzip();
    let icon = tray.clone();
    let keys = settings.is_ok().then(keys::Windows::start).and_then(|started| {
        started.inspect_err(|e| log::error!("hotkeys do not work, because keys cannot be watched: {e}")).ok()
    });
    let hidden = tray.is_some() && starts_hidden(std::env::args());
    let (overlays, placed) = overlay::Windows::new();
    let overlays = Rc::new(overlays);
    let shown = overlays.clone();

    gpui_kit::application().with_assets(gpui_kit::assets::AllAssets).run(move |cx| {
        gpui_kit::init(cx);
        app::set_look(cx);
        cx.set_reduce_motion(!animations());
        if let Some(request) = close_request {
            quit_when_replaced(request, cx);
        }

        let options = WindowOptions { show: !hidden, ..window_options(cx) };
        match settings {
            Err(problem) => gpui_kit::open_window(options, cx, |window, cx| {
                quit_with(window, cx);
                cx.new(|_| Problem(problem))
            })
            .detach(),
            Ok(settings) => {
                let remote = Dll::connect().map(|dll| Arc::new(dll) as Arc<dyn Remote>);
                let devices = Windows::new()
                    .map(|windows| Arc::new(windows) as Arc<dyn DeviceNames>)
                    .inspect_err(|e| log::error!("no notifications about audio devices: {e}"))
                    .ok();
                let programs = programs::Windows::new()
                    .map(|windows| Arc::new(windows) as Arc<dyn Programs>)
                    .inspect_err(|e| log::error!("no notifications about programs that play sound: {e}"))
                    .ok();
                gpui_kit::open_window(options, cx, move |window, cx| {
                    quit_with(window, cx);
                    cx.new(|cx| {
                        let mut shell = Shell::new(remote, devices, programs, settings, window, cx);
                        if let Some((tray, events)) = icon.zip(events) {
                            shell.use_tray(tray, hidden);
                            Shell::follow(events, Shell::tray_event, window, cx);
                        }
                        shell.use_overlays(shown);
                        shell.use_colours(tray::ask_colour);
                        shell.use_sounds(Rc::new(sounds::Windows::new(folder.join(mics::FOLDER))));
                        Shell::follow(placed, Shell::placed, window, cx);
                        if let Some((keys, events)) = keys {
                            shell.use_keys(Rc::new(keys));
                            Shell::follow(events, Shell::key_event, window, cx);
                            shell.use_permission(Arc::new(administrator::Windows), cx);
                        }
                        shell
                    })
                })
                .detach();
            }
        }
    });
    if let Some(tray) = tray {
        tray.remove();
    }
    overlays.remove();
    buffers::wait_until_done();
}

/// Windows starts it like that when the user signs in.
fn starts_hidden(arguments: impl Iterator<Item = String>) -> bool {
    arguments.skip(1).any(|argument| argument == startup::HIDDEN)
}

fn claim_instance() -> Result<CloseRequest, String> {
    instance::claim("VoicemeeterRouter", Duration::from_secs(5))
}

fn quit_when_replaced(request: CloseRequest, cx: &App) {
    let requested = cx.background_executor().spawn(async move { request.wait() });
    cx.spawn(async move |cx| {
        requested.await;
        log::info!("closing, because the application was started again");
        cx.update(|cx| cx.quit());
    })
    .detach();
}

/// Closing the main window also closes the properties windows.
fn quit_with(window: &Window, cx: &App) {
    let main = window.window_handle().window_id();
    cx.on_window_closed(move |cx, closed| {
        if closed == main {
            cx.quit();
        }
    })
    .detach();
}

fn window_options(cx: &App) -> WindowOptions {
    // Room for the whole grid, if the screen has it.
    let mut wanted = size(px(1790.), px(830.));
    if let Some(display) = cx.primary_display() {
        wanted = wanted.min(&(display.bounds().size - size(px(40.), px(80.))));
    }
    WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, wanted, cx)),
        window_min_size: Some(size(px(640.), px(420.))),
        titlebar: Some(TitlebarOptions { title: Some(app::TITLE.into()), ..TitleBar::title_bar_options() }),
        ..TitleBar::window_options()
    }
}

/// Whether Windows shows animations (Settings > Accessibility > Visual effects). Read once, at the start.
fn animations() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};
    let mut on = windows::core::BOOL(1);
    let to = Some((&raw mut on).cast());
    // SAFETY: Windows writes one BOOL for this question.
    let read = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, to, Default::default()) };
    read.is_err() || on.as_bool()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_argument_starts_it_hidden() {
        let starts = |arguments: &[&str]| starts_hidden(arguments.iter().map(|argument| argument.to_string()));
        assert!(starts(&["voicemeeter-router.exe", "--hidden"]));
        assert!(!starts(&["voicemeeter-router.exe"]) && !starts(&["--hidden"]) && !starts(&["a.exe", "hidden"]));
    }
}
