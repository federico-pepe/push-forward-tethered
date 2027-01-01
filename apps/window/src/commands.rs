//! What the page can ask. Each one checks its words, calls the center on another thread, and answers.

use crate::{CENTER, VERSION, outside};
use push_center::{Center, How, Line, Outcome, Overview, Pair, Shelf, Sockets, Source, Which};
use rfd::{AsyncFileDialog, FileHandle};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, PoisonError};
use tauri::ipc::{Invoke, Response};
use tauri::{AppHandle, State};

pub fn all() -> impl Fn(Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        look,
        about,
        connect,
        disconnect,
        start,
        stop,
        keep_user_mode,
        use_sockets,
        identify,
        picture,
        open_mirror,
        record,
        stop_recording,
        shop,
        install,
        choose_and_install,
        install_again,
        uninstall,
        set_check,
        log,
        licenses,
        open_page
    ]
}

type Answer<T> = Result<T, String>;

/// What the user has chosen last. The page never gets or gives a path.
#[derive(Clone, Default)]
pub struct Picked(Arc<Mutex<Option<PathBuf>>>);

/// The main thread draws the window, so it never waits for a Push or a file.
async fn work<T: Send + 'static>(
    f: impl FnOnce(&Center) -> Answer<T> + Send + 'static,
) -> Answer<T> {
    let center = CENTER.get().ok_or("the app is not ready")?.clone();
    let done = tauri::async_runtime::spawn_blocking(move || f(&center)).await;
    done.map_err(|e| e.to_string())?
}

/// Opens it on the main thread, as all systems want it, and waits here for the user.
fn asked<F>(app: &AppHandle, ask: impl FnOnce() -> F + Send + 'static) -> Answer<Option<PathBuf>>
where
    F: Future<Output = Option<FileHandle>> + Send + 'static,
{
    let (send, opened) = channel();
    app.run_on_main_thread(move || _ = send.send(ask()))
        .map_err(|e| e.to_string())?;
    let opened = opened.recv().map_err(|_| "the app ends")?;
    let file = tauri::async_runtime::block_on(opened);
    Ok(file.map(|f| f.path().to_owned()))
}

#[tauri::command]
async fn look() -> Answer<Overview> {
    work(|c| Ok(c.look())).await
}

#[derive(Serialize)]
struct About {
    version: &'static str,
    log: String,
}

#[tauri::command]
async fn about() -> Answer<About> {
    work(|c| {
        Ok(About {
            version: VERSION,
            log: c.log_file().display().to_string(),
        })
    })
    .await
}

#[tauri::command]
async fn connect(pair: Pair, how: How) -> Answer<u32> {
    work(move |c| c.connect(pair, how)).await
}

#[tauri::command]
async fn disconnect(number: u32) -> Answer<()> {
    work(move |c| c.disconnect(number)).await
}

#[tauri::command]
async fn start(number: u32, id: String) -> Answer<()> {
    work(move |c| c.start(number, &id)).await
}

#[tauri::command]
async fn stop(number: u32) -> Answer<()> {
    work(move |c| c.stop(number)).await
}

#[tauri::command]
async fn keep_user_mode(number: u32, on: bool) -> Answer<()> {
    work(move |c| c.keep_user_mode(number, on)).await
}

#[tauri::command]
async fn use_sockets(number: u32, sockets: Sockets) -> Answer<()> {
    work(move |c| c.use_sockets(number, sockets)).await
}

#[tauri::command]
async fn identify(which: Which) -> Answer<()> {
    work(move |c| c.identify(which)).await
}

/// 8 bytes for its number, then a PNG. Nothing: there is no new one.
#[tauri::command]
async fn picture(number: u32, since: u64) -> Answer<Response> {
    let new = work(move |c| c.picture(number, since)).await?;
    let bytes = new.map(|(number, png)| [&number.to_be_bytes()[..], &png].concat());
    Ok(Response::new(bytes.unwrap_or_default()))
}

/// By its number, so that the page cannot open any address.
#[tauri::command]
async fn open_mirror(number: u32) -> Answer<()> {
    work(move |c| {
        let pushes = c.look().pushes.into_iter();
        let address = pushes.filter(|p| p.number == number).find_map(|p| p.mirror);
        let address = address.ok_or("the ports 7790 to 7799 are taken by other programs")?;
        outside::open(&address)
    })
    .await
}

/// False: the user has chosen no file.
#[tauri::command]
async fn record(app: AppHandle, number: u32, name: String) -> Answer<bool> {
    work(move |c| {
        let video = c.look().has_ffmpeg;
        let ask = move || {
            let mut ask = AsyncFileDialog::new().add_filter("GIF", &["gif"]);
            if video {
                ask = ask.add_filter("Video", &["mp4", "mov"]);
            }
            ask.set_file_name(name).save_file()
        };
        let Some(mut file) = asked(&app, ask)? else {
            return Ok(false);
        };
        if file.extension().is_none() {
            file.set_extension("gif");
        }
        if file.exists() {
            return Err("There is a file with this name. Choose another name".into());
        }
        c.record(number, &file).map(|()| true)
    })
    .await
}

#[tauri::command]
async fn stop_recording(number: u32) -> Answer<()> {
    work(move |c| c.stop_recording(number)).await
}

#[tauri::command]
async fn shop() -> Answer<Shelf> {
    work(Center::shop).await
}

#[tauri::command]
async fn install(id: String, replace: bool) -> Answer<Outcome> {
    work(move |c| c.install(Source::Catalog(id), replace)).await
}

/// None: the user has chosen nothing.
#[tauri::command]
async fn choose_and_install(
    app: AppHandle,
    picked: State<'_, Picked>,
    folder: bool,
) -> Answer<Option<Outcome>> {
    let picked = picked.inner().clone();
    work(move |c| {
        let path = match folder {
            true => asked(&app, || AsyncFileDialog::new().pick_folder()),
            false => asked(&app, || {
                let ask = AsyncFileDialog::new();
                ask.add_filter("Add-on", &["gz", "tgz"]).pick_file()
            }),
        };
        let Some(path) = path? else { return Ok(None) };
        *picked.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(path.clone());
        c.install(Source::Path(path), false).map(Some)
    })
    .await
}

/// The same one, in place of the one that is there.
#[tauri::command]
async fn install_again(picked: State<'_, Picked>) -> Answer<Outcome> {
    let picked = picked.inner().clone();
    work(move |c| {
        let path = picked.0.lock().unwrap_or_else(PoisonError::into_inner);
        let path = path.clone().ok_or("nothing is chosen")?;
        c.install(Source::Path(path), true)
    })
    .await
}

#[tauri::command]
async fn uninstall(id: String) -> Answer<()> {
    work(move |c| c.uninstall(&id).map(drop)).await
}

#[tauri::command]
async fn set_check(on: bool) -> Answer<()> {
    work(move |c| {
        c.set_check(on);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn log(seen: u64) -> Answer<Vec<Line>> {
    work(move |c| Ok(c.log(seen))).await
}

/// Made by tools/licenses.sh.
#[tauri::command]
async fn licenses() -> &'static str {
    include_str!("../licenses.txt")
}

#[tauri::command]
async fn open_page(address: String) -> Answer<()> {
    if !outside::may_open(&address) {
        return Err(format!("not a page of GitHub or our Discord: {address}"));
    }
    work(move |_| outside::open(&address)).await
}
