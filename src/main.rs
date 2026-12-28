// No console window beside the application.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod device_names;
mod effects;
mod logfile;
mod mixer;
mod mixer_page;
mod properties;
mod remote;
mod settings;

use app::{Problem, Shell};
use device_names::{DeviceNames, Windows};
use gpui_kit::component::TitleBar;
use gpui_kit::{App, AppContext as _, TitlebarOptions, Window, WindowBounds, WindowOptions, px, size};
use remote::{Dll, Remote};
use settings::Settings;
use std::path::PathBuf;
use std::sync::Arc;

fn main() {
    let folder = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(app::TITLE);
    if let Err(e) = logfile::start(&folder.join("voicemeeter-router.log")) {
        eprintln!("no log file: {e}");
    }
    let settings = Settings::load(&folder.join("settings.toml"));

    if settings.as_ref().is_ok_and(|settings| !settings.hardware_acceleration) {
        // Read by vendor/gpui_renderer_d3d11 when it opens the first window.
        // SAFETY: always sound on Windows, and no other thread runs yet.
        unsafe { std::env::set_var("VOICEMEETER_ROUTER_SOFTWARE_DRAWING", "1") };
    }

    gpui_kit::application().with_assets(gpui_kit::assets::AllAssets).run(move |cx| {
        gpui_kit::init(cx);
        app::set_look(cx);

        let options = window_options(cx);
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
                gpui_kit::open_window(options, cx, |window, cx| {
                    quit_with(window, cx);
                    cx.new(|cx| Shell::new(remote, devices, settings, window, cx))
                })
                .detach();
            }
        }
    });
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
