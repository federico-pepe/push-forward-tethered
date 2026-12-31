//! PushForward Tethered, the app with a window. All logic is in `push-center` and in the page.
#![forbid(unsafe_code)]
// no console window beside ours
#![cfg_attr(windows, windows_subsystem = "windows")]

mod commands;
#[cfg(feature = "made-up")]
mod made_up;
mod outside;

use push_center::{Center, Options};
use push_host::folder::{Brought, Folder};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use tauri::{App, AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Here and not in Tauri's state: each way out must reach it, also a panic.
static CENTER: OnceLock<Arc<Center>> = OnceLock::new();
static CLOSED: AtomicBool = AtomicBool::new(false);

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    if push_center::modules::ran(&words) {
        return;
    }
    let app = tauri::Builder::default()
        // first: a second start must not touch a Push
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .manage(commands::Picked::default())
        .setup(|app| set_up(app).map_err(told))
        .invoke_handler(commands::all())
        .build(tauri::generate_context!());
    match app {
        Ok(app) => app.run(on),
        Err(why) => {
            eprintln!("{why}");
            std::process::exit(1);
        }
    }
}

fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Without a terminal and without a log, the user would see nothing at all.
fn told(why: Box<dyn std::error::Error>) -> Box<dyn std::error::Error> {
    eprintln!("{why}");
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("PushForward Tethered")
        .set_description(format!("The app cannot start: {why}"))
        .show();
    std::process::exit(1);
}

fn set_up(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    push_host::programs::ask_the_shell();
    // on macOS only the thread with the event loop hears of new MIDI ports, and only if the first call
    // came from it
    let _ = push_tether::ports();
    let (folder, brought) = folder()?;
    let mut options = Options::new(folder, push_center::modules::built_in()?, VERSION);
    if let Ok(address) = std::env::var("PUSH_FORWARD_CATALOG") {
        options.catalog = address;
    }
    let handle = app.handle().clone();
    let news = move || _ = handle.emit("news", ());
    #[cfg(not(feature = "made-up"))]
    let hardware = push_center::Real;
    #[cfg(feature = "made-up")]
    let hardware = made_up::MadeUp::default();
    let center = Arc::new(Center::new(options, hardware, news)?);
    center.say(format!("PushForward Tethered {VERSION}"));
    if let Brought::Copied {
        addons,
        documents,
        left_out,
    } = brought
        && addons + documents + left_out.len() > 0
    {
        center.say(format!(
            "Copied from push-tethered-app: {addons} add-ons, {documents} saved settings"
        ));
        for one in left_out {
            center.say(format!("Left out: {one}"));
        }
    }
    let _ = CENTER.set(center.clone());
    on_panic();
    let handle = app.handle().clone();
    // Ctrl-C, SIGTERM, SIGHUP
    ctrlc::set_handler(move || handle.exit(0))?;
    std::thread::Builder::new()
        .name("check".into())
        .spawn(move || center.check())?;
    #[cfg(feature = "made-up")]
    made_up::leave(app.handle().clone());
    WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .title("PushForward Tethered")
        .inner_size(1000.0, 740.0)
        .min_inner_size(480.0, 360.0)
        // an address that is not ours
        .on_navigation(|url| {
            matches!(url.scheme(), "tauri") || url.host_str() == Some("tauri.localhost")
        })
        .build()?;
    Ok(())
}

/// `--folder PATH`: another one than usual. Nothing is copied into it.
fn folder() -> Result<(Folder, Brought), Box<dyn std::error::Error>> {
    let mut words = std::env::args_os().skip_while(|w| w != "--folder").skip(1);
    Ok(match words.next() {
        Some(path) => (Folder::at(std::path::absolute(path)?), Brought::NotNeeded),
        None => Folder::usual()?,
    })
}

/// The log is all that a user without a terminal has. And a panic here can end us at once.
fn on_panic() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        usual(info);
        let main = std::thread::current().name() == Some("main");
        let Some(center) = CENTER.get() else { return };
        // others can hold a lock that `say` needs
        let line = format!("Fault in the app: {info}");
        let center = center.clone();
        let tell = std::thread::Builder::new().spawn(move || {
            center.say(line);
            if main {
                center.close();
            }
        });
        if main && let Ok(tell) = tell {
            let _ = tell.join();
        }
    }));
}

fn on(app: &AppHandle, event: RunEvent) {
    match event {
        // the window is closed, or somebody asked us
        RunEvent::ExitRequested { api, code, .. } if !CLOSED.load(Ordering::Relaxed) => {
            api.prevent_exit();
            for (_, window) in app.webview_windows() {
                let _ = window.hide();
            }
            let app = app.clone();
            let close = move || {
                close();
                app.exit(code.unwrap_or(0));
            };
            if std::thread::Builder::new().spawn(close).is_err() {
                self::close();
            }
        }
        // on macOS, Cmd-Q and log out come here at once
        RunEvent::Exit => close(),
        _ => {}
    }
}

/// The lights are off after it. Twice does no harm.
fn close() {
    if let Some(center) = CENTER.get() {
        center.close();
    }
    CLOSED.store(true, Ordering::Relaxed);
}
