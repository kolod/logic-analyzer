//! The logic analyzer application.
//!
//! A thin iced shell: it draws what the host API describes and turns input into host commands.
//! No domain logic lives here (see `specs/006-ui-shell-signal-view`).

// The release build is a program of the Windows GUI subsystem, so that starting it from a shortcut does not open a
// console window (spec 022). A debug build keeps the console for the developer. Output that would go to the console
// goes to the log (`LA_FRAME_STATS` and the other diagnostics are written there, never to the screen).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod decoder_view;
mod dialogs;
mod dwell;
mod fonts;
mod frame_log;
mod icons;
mod lane_layout;
mod marker_marks;
mod marker_view;
mod side_panel;
mod signal_view;
mod tab_bar;
mod theme;

use iced::{Point, Size, window};
use la_diagnostics::{LogConfig, init_logging, install_panic_hook};
use la_host::ShellConfig;
use la_host::settings::{RealSettingsFs, Settings};

use crate::app::App;

/// Asks the graphics layer for the presentation mode that shows the newest picture at the next refresh instead of
/// queueing pictures (`mailbox`). Measured with `scripts/frame-trace` on Windows: the picture of a drag was about
/// 100 ms behind the pointer with the mode the toolkit chose for "no vsync" (it behaves like a queue), and about
/// 20 ms behind with `mailbox`. Only on Windows, where that was measured: a mode a graphics driver does not offer
/// is an error, so elsewhere the toolkit's own choice stays. A value the user has set (`ICED_PRESENT_MODE`) is
/// never replaced.
fn prefer_newest_picture() {
    if cfg!(windows) && std::env::var_os("ICED_PRESENT_MODE").is_none() {
        #[allow(
            unsafe_code,
            reason = "changing the environment is unsafe while other threads read it; this runs first in main, before any thread of ours exists"
        )]
        // SAFETY: called once at the very start of `main`, before the logger, the shell or the toolkit start a
        // thread, so nothing can read the environment at the same time.
        unsafe {
            std::env::set_var("ICED_PRESENT_MODE", "mailbox");
        }
    }
}

fn main() -> iced::Result {
    prefer_newest_picture();
    let _log = init_logging(LogConfig::default());
    install_panic_hook();
    // Where the window was last time (the settings are read again by the shell afterwards).
    let saved = Settings::load(&RealSettingsFs, &ShellConfig::for_user().settings_path)
        .settings
        .window;
    let minimum = Size::new(800.0, 560.0);
    let size = saved.map_or(Size::new(1180.0, 720.0), |g| {
        Size::new(
            (g.width as f32).max(minimum.width),
            (g.height as f32).max(minimum.height),
        )
    });
    // The place is used only when it is plausibly on a screen; the system moves a window that
    // is not visible at all, and the size alone is always restored.
    let position = saved
        .filter(|g| (-50..=7_680).contains(&g.x) && (-50..=4_320).contains(&g.y))
        .map_or(window::Position::Default, |g| {
            window::Position::Specific(Point::new(g.x as f32, g.y as f32))
        });
    iced::application(App::new, App::update, App::view)
        // Without waiting for the display's refresh the hover line follows the pointer closely; the
        // frames are drawn only when something changes, so this costs no power at rest.
        // `LA_VSYNC=1` waits for the display instead: even frames, for comparing how smooth a drag is.
        .settings(iced::Settings {
            vsync: std::env::var("LA_VSYNC").is_ok_and(|v| v == "1"),
            ..iced::Settings::default()
        })
        .title(App::title)
        .theme(App::theme)
        .scale_factor(App::scale_factor)
        .font(fonts::JAPANESE)
        // The arrows of the spin edit of a number option are glyphs of this font.
        .font(fonts::SPIN_ARROWS)
        .subscription(App::subscription)
        .antialiasing(std::env::var("LA_AA").map_or(true, |v| v != "0"))
        .window(window::Settings {
            size,
            position,
            min_size: Some(minimum),
            exit_on_close_request: false,
            icon: window_icon(),
            ..window::Settings::default()
        })
        .run()
}

/// The icon of the window: 64 x 64 raw pixels embedded in the executable. A failure to build it is
/// logged and the window has the default icon; it never stops the application.
fn window_icon() -> Option<window::Icon> {
    const PIXELS: &[u8] = include_bytes!("../assets/icon/app-64.rgba");
    match window::icon::from_rgba(PIXELS.to_vec(), 64, 64) {
        Ok(icon) => Some(icon),
        Err(error) => {
            tracing::warn!(target: "la_app", %error, "the window icon could not be built");
            None
        }
    }
}
