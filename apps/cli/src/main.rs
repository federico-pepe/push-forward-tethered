//! push-forward-tethered: add-ons on a Push, from the terminal.
#![forbid(unsafe_code)]

mod catalog;

use push_draw::Canvas;
use push_host::desk::Say;
use push_host::folder::{Brought, Folder};
use push_host::host::BuiltIn;
use push_host::install::{Addon, install, installed, uninstall};
use push_host::manifest::Manifest;
use push_host::session::{self, Options, Way};
use push_view::{Mirror, Recorder};
use std::error::Error;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::time::Duration;

const HELP: &str = "push-forward-tethered run [ADD-ON]
        [--user-mode]                    beside Live. User on the Push changes sides
        [--device ID] [--midi UNIT]      which Push, see devices
        [--midi-out NAME | --external-out]
        [--midi-in NAME | --external-in]
            a port of this name, or the MIDI sockets of Push 3
        [--mirror [PORT]]                the screen in a browser on this computer
        [--record FILE]                  .gif, or .mp4 and .mov with ffmpeg
push-forward-tethered add-ons            what there is to run
push-forward-tethered catalog            add-ons that you can get
push-forward-tethered install ADD-ON     from the catalog
push-forward-tethered install PATH [--replace]
            a folder, a .tar.gz or a .tgz
push-forward-tethered update [ADD-ON]    without a name: only shows what is newer
push-forward-tethered uninstall ADD-ON
push-forward-tethered devices            each connected Push
push-forward-tethered version [--check]  is there a newer app?
All: [--folder PATH]    another settings folder. Nothing is copied into it
catalog, install, update: [--catalog ADDRESS]    another catalog";

/// Usual port of the mirror.
const MIRROR: u16 = 7790;
const VERSION: &str = env!("CARGO_PKG_VERSION");

type Done = Result<(), Box<dyn Error + Send + Sync>>;

#[derive(Debug, PartialEq)]
enum Command {
    Run,
    Addons,
    Catalog,
    Install,
    Update,
    Uninstall,
    Devices,
    Version,
    Help,
}

#[derive(Debug, PartialEq)]
struct Line {
    command: Command,
    /// Add-on or path.
    what: Option<String>,
    folder: Option<PathBuf>,
    device: Option<String>,
    midi: Option<String>,
    midi_out: Way,
    midi_in: Way,
    user_mode: bool,
    replace: bool,
    catalog: Option<String>,
    check: bool,
    mirror: Option<u16>,
    record: Option<PathBuf>,
}

impl Line {
    fn read(words: &[String]) -> Result<Line, String> {
        let mut words = words.iter().peekable();
        let command = match words.next().map(String::as_str) {
            Some("run") => Command::Run,
            Some("add-ons") => Command::Addons,
            Some("catalog") => Command::Catalog,
            Some("update") => Command::Update,
            Some("install") => Command::Install,
            Some("uninstall") => Command::Uninstall,
            Some("devices") => Command::Devices,
            Some("version" | "--version") => Command::Version,
            None | Some("help" | "--help" | "-h") => Command::Help,
            Some(other) => return Err(format!("no command {other:?}\n\n{HELP}")),
        };
        let mut l = Line {
            command,
            what: None,
            folder: None,
            device: None,
            midi: None,
            midi_out: Way::Port(None),
            midi_in: Way::Port(None),
            user_mode: false,
            replace: false,
            catalog: None,
            check: false,
            mirror: None,
            record: None,
        };
        let shops = matches!(
            l.command,
            Command::Catalog | Command::Install | Command::Update | Command::Version
        );
        let runs = l.command == Command::Run;
        while let Some(word) = words.next() {
            let mut value = || {
                let next = words.next().filter(|v| !v.starts_with("--"));
                next.cloned().ok_or(format!("{word} needs a value"))
            };
            match word.as_str() {
                "--folder" => l.folder = Some(value()?.into()),
                "--replace" if l.command == Command::Install => l.replace = true,
                "--catalog" if shops => l.catalog = Some(value()?),
                "--check" if l.command == Command::Version => l.check = true,
                "--user-mode" if runs => l.user_mode = true,
                "--mirror" if runs => {
                    let port = words.next_if(|w| w.bytes().all(|c| c.is_ascii_digit()));
                    let port = port.map_or(Ok(MIRROR), |p| p.parse());
                    l.mirror = Some(port.map_err(|_| "a port is 0 to 65535")?);
                }
                "--record" if runs => l.record = Some(value()?.into()),
                "--device" if runs => l.device = Some(value()?),
                "--midi" if runs => l.midi = Some(value()?),
                "--midi-out" if runs => l.midi_out = Way::Port(Some(value()?)),
                "--midi-in" if runs => l.midi_in = Way::Port(Some(value()?)),
                "--external-out" if runs => l.midi_out = Way::Socket,
                "--external-in" if runs => l.midi_in = Way::Socket,
                w if w.starts_with("--") => return Err(format!("{w} does not fit here\n\n{HELP}")),
                _ if l.what.is_none() && takes_one(&l.command) => l.what = Some(word.clone()),
                w => return Err(format!("{w:?} is too much\n\n{HELP}")),
            }
        }
        if l.what.is_none() && matches!(l.command, Command::Install | Command::Uninstall) {
            return Err(format!("what?\n\n{HELP}"));
        }
        Ok(l)
    }
}

fn takes_one(command: &Command) -> bool {
    matches!(
        command,
        Command::Run | Command::Install | Command::Update | Command::Uninstall
    )
}

/// We start ourselves with this word to run a module: it then is a process of its own, as each add-on.
const MODULE: &str = "module";

fn module(id: Option<&String>) -> Result<(), String> {
    let module = id.and_then(|id| push_modules::find(id));
    let module = module.ok_or("this is only for the app itself. Try: run monitor")?;
    module.run().map_err(|e| e.to_string())
}

fn built_in() -> std::io::Result<Vec<BuiltIn>> {
    let me = std::env::current_exe()?;
    let one = |m: &push_modules::Module| BuiltIn {
        manifest: Manifest::built_in(
            (m.id, m.name),
            m.version,
            m.description,
            m.needs_midi_out,
            m.needs_midi_in,
        ),
        command: vec![me.clone().into(), MODULE.into(), m.id.into()],
    };
    Ok(push_modules::ALL.iter().map(one).collect())
}

fn reserved() -> Vec<&'static str> {
    push_modules::ALL.iter().map(|m| m.id).collect()
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    if words.first().is_some_and(|w| w == MODULE) {
        if let Err(why) = module(words.get(1)) {
            eprintln!("{why}");
            std::process::exit(1);
        }
        return;
    }
    let done = Line::read(&words).map_err(Into::into).and_then(act);
    if let Err(why) = done {
        for line in why.to_string().lines() {
            eprintln!("{}", plain(line));
        }
        std::process::exit(1);
    }
}

fn act(l: Line) -> Done {
    match l.command {
        Command::Help => show(HELP),
        Command::Version => {
            show(&format!("push-forward-tethered {VERSION}"));
            if l.check {
                catalog::newer_app(&open(&l)?, l.catalog.as_deref())?;
            }
        }
        Command::Catalog => catalog::list(&open(&l)?, l.catalog.as_deref())?,
        Command::Update => {
            catalog::update(&open(&l)?, l.catalog.as_deref(), l.what.as_deref())?;
        }
        Command::Install if !is_path(l.what.as_deref().unwrap_or_default()) => {
            let id = l.what.clone().unwrap_or_default();
            catalog::install(&open(&l)?, l.catalog.as_deref(), &id, l.replace)?;
        }
        Command::Devices => devices()?,
        Command::Addons => show(&table(&open(&l)?)),
        Command::Install => {
            let from = PathBuf::from(l.what.clone().unwrap_or_default());
            let done = install(&open(&l)?, &from, l.replace, &reserved())?;
            left_out(&done.left_out);
            let m = done.manifest;
            show(&format!(
                "{} {} is installed: run {}",
                m.name, m.version, m.id
            ));
            if let Some(old) = done.old {
                show(&format!("The version before is in {}", old.display()));
            }
        }
        Command::Uninstall => {
            let id = l.what.clone().unwrap_or_default();
            let to = uninstall(&open(&l)?, &id)?;
            show(&format!(
                "{id} is no longer installed. It is in {}",
                to.display()
            ));
        }
        Command::Run => run(l)?,
    }
    Ok(())
}

/// Else it is the id of an add-on in the catalog.
fn is_path(what: &str) -> bool {
    let low = what.to_lowercase();
    what.contains(['/', '\\'])
        || low.ends_with(".tar.gz")
        || low.ends_with(".tgz")
        || matches!(what, "." | "..")
        || Path::new(what).is_dir()
}

fn left_out(all: &[String]) {
    for one in all {
        show(&format!("Left out: {one}"));
    }
}

fn open(l: &Line) -> Result<Folder, Box<dyn Error + Send + Sync>> {
    if let Some(path) = &l.folder {
        return Ok(Folder::at(std::path::absolute(path)?));
    }
    let (folder, brought) = Folder::usual().map_err(|e| format!("settings folder: {e}"))?;
    if let Brought::Copied {
        addons,
        documents,
        left_out: out,
    } = brought
        && addons + documents + out.len() > 0
    {
        show(&format!(
            "Copied from push-tethered-app: {addons} add-ons, {documents} saved settings"
        ));
        left_out(&out);
    }
    Ok(folder)
}

fn table(folder: &Folder) -> String {
    let (good, bad) = installed(folder, &reserved());
    let ids = good.iter().map(|a| a.manifest.id.len());
    let wide = ids.chain(reserved().iter().map(|id| id.len())).max();
    let wide = wide.unwrap_or(0);
    let mut out = String::from("Built in:\n");
    for m in push_modules::ALL {
        out += &format!("  {:wide$}  {}: {}\n", m.id, m.name, m.description);
    }
    out += match good.is_empty() {
        true => "No add-on is installed. push-forward-tethered catalog shows what there is\n",
        false => "Installed:\n",
    };
    for Addon { manifest: m, .. } in good {
        out += &format!("  {:wide$}  {} {}\n", m.id, m.name, m.version);
    }
    for why in bad {
        out += &format!("Not usable: {why}\n");
    }
    out
}

/// Without a name only if one add-on is installed: the built-in ones do not count. Err: the list.
fn choose(folder: &Folder, wanted: Option<&str>) -> Result<String, String> {
    if let Some(w) = wanted.filter(|w| push_modules::find(w).is_some()) {
        return Ok(w.into());
    }
    let (all, _) = installed(folder, &reserved());
    let why = match (wanted, &all[..]) {
        (Some(w), _) if all.iter().any(|a| a.manifest.id == w) => return Ok(w.into()),
        (None, [one]) => return Ok(one.manifest.id.clone()),
        (Some(w), _) => format!("no add-on is called {w:?}"),
        (None, _) => "which add-on?".into(),
    };
    Err(format!("{why}\n{}", table(folder)))
}

fn devices() -> Done {
    show("Screens on USB:");
    for unit in push_tether::list()? {
        show(&format!("  {}  --device {}", unit.model.name(), unit.id));
    }
    show("Controls on MIDI:");
    for unit in push_tether::units()? {
        show(&format!(
            "  {}  --midi \"{}\"",
            unit.model.name(),
            unit.unit
        ));
    }
    Ok(())
}

fn run(l: Line) -> Done {
    let folder = open(&l)?;
    // User Mode alone is of use too: the Push then says that it is on
    let addon = match (&l.what, l.user_mode) {
        (None, true) => choose(&folder, None).ok(),
        (what, _) => Some(choose(&folder, what.as_deref())?),
    };
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    ctrlc::set_handler(move || flag.store(true, Ordering::Relaxed))?;
    let options = Options {
        addon,
        device: l.device,
        midi: l.midi,
        user_mode: l.user_mode,
        midi_out: l.midi_out,
        midi_in: l.midi_in,
    };
    let (say, printed) = printer()?;
    let mut mirror = l.mirror.and_then(|port| match Mirror::open(port) {
        Ok(m) => {
            say(format!("The screen is at http://{}", m.address()));
            Some(m)
        }
        Err(why) => {
            say(format!("no mirror: {why}"));
            None
        }
    });
    let ended = Arc::new(AtomicBool::new(false));
    let (tell, at_once) = (say.clone(), ended.clone());
    let tell = move |line| {
        at_once.store(true, Ordering::Relaxed);
        tell(line);
    };
    let recorder = l.record.map(|file| Recorder::open(&file, tell));
    let mut recorder = recorder.transpose()?;
    let mut show = |c: &Canvas| {
        if let Some(m) = &mut mirror {
            m.show(c);
        }
        if let Some(r) = &mut recorder {
            r.show(c);
        }
    };
    let done = session::run(folder, built_in()?, &options, &stop, say.clone(), &mut show);
    match recorder.map(Recorder::close) {
        Some(Ok(r)) => {
            let time = r.time.as_secs_f64();
            say(format!("{}: {time:.1} seconds", r.file.display()));
            if r.left_out > 0 {
                say(format!(
                    "{} pictures are missing in it: this computer was too slow",
                    r.left_out
                ));
            }
        }
        Some(Err(why)) if !ended.load(Ordering::Relaxed) => say(why),
        _ => {}
    }
    say(END.into());
    // a terminal that is held (Ctrl-S) must not hold us
    let _ = printed.recv_timeout(Duration::from_secs(1));
    done
}

const END: &str = "\0";

/// Prints on a thread of its own: a slow terminal must not hold up MIDI. Too many lines are lost.
fn printer() -> Result<(Say, Receiver<()>), std::io::Error> {
    let (send, lines): (SyncSender<String>, _) = sync_channel(1000);
    let (ended, printed) = sync_channel(1);
    let print = move || {
        for line in lines {
            if line == END {
                break;
            }
            // println! panics when nobody reads any more
            for line in line.lines() {
                let _ = writeln!(std::io::stdout(), "{}", plain(line));
            }
        }
        let _ = ended.send(());
    };
    std::thread::Builder::new()
        .name("printer".into())
        .spawn(print)?;
    Ok((Arc::new(move |line| _ = send.try_send(line)), printed))
}

fn show(text: &str) {
    for line in text.lines() {
        println!("{}", plain(line));
    }
}

/// An add-on must not steer the terminal.
fn plain(line: &str) -> String {
    let safe = |c: char| match c {
        '\t' => ' ',
        c if c.is_control() => '?',
        // turns the direction of the text around
        '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => '?',
        c => c,
    };
    line.chars().map(safe).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(s: &str) -> Result<Line, String> {
        let words: Vec<String> = s.split_whitespace().map(String::from).collect();
        Line::read(&words)
    }

    #[test]
    fn reads_all_forms() {
        let l =
            read("run gridseq --user-mode --device D --midi M --external-out --midi-in X").unwrap();
        assert_eq!(
            (l.command, l.what.as_deref()),
            (Command::Run, Some("gridseq"))
        );
        assert!(l.user_mode && !l.replace);
        assert_eq!(
            (l.device.as_deref(), l.midi.as_deref()),
            (Some("D"), Some("M"))
        );
        assert_eq!(l.midi_out, Way::Socket);
        assert_eq!(l.midi_in, Way::Port(Some("X".into())));
        let l = read("install a.tgz --replace --folder F").unwrap();
        assert!(l.replace && l.folder == Some("F".into()));
        let l = read("run --mirror a --record b.gif").unwrap();
        assert_eq!((l.mirror, l.what.as_deref()), (Some(MIRROR), Some("a")));
        assert_eq!(l.record, Some("b.gif".into()));
        let l = read("run a --mirror 8000 --user-mode").unwrap();
        assert!(l.mirror == Some(8000) && l.user_mode);
        assert_eq!(read("").unwrap().command, Command::Help);
        assert_eq!(read("run").unwrap().what, None);
        for wrong in [
            "ran",
            "install",
            "uninstall",
            "run a b",
            "run --device",
            "run --device --midi",
            "run --replace",
            "add-ons --user-mode",
            "add-ons x",
            "add-ons --catalog x",
            "catalog x",
            "run a --check",
            "run a --mirror 70000",
            "run a --record",
            "catalog --mirror",
            "run --what",
        ] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_name_is_needed_only_when_there_is_a_choice() {
        let path = std::env::temp_dir().join(format!("push-cli-{}", std::process::id()));
        let folder = Folder::at(&path);
        let add = |id: &str| {
            let dir = folder.addons().join(id);
            std::fs::create_dir_all(&dir).unwrap();
            let text = format!(r#"{{"id":"{id}","name":"N","exec":"x"}}"#);
            std::fs::write(dir.join("manifest.json"), text).unwrap();
        };
        let list = choose(&folder, None).unwrap_err();
        assert!(list.contains("No add-on is installed"));
        for m in push_modules::ALL {
            assert!(list.contains(&format!("  {}", m.id)), "{list}");
            assert_eq!(choose(&folder, Some(m.id)), Ok(m.id.into()));
        }
        add("one");
        assert_eq!(choose(&folder, None), Ok("one".into()));
        add("two");
        let why = choose(&folder, None).unwrap_err();
        assert!(why.contains("one") && why.contains("two"));
        assert!(choose(&folder, Some("three")).unwrap_err().contains("two"));
        assert_eq!(choose(&folder, Some("two")), Ok("two".into()));
        std::fs::remove_dir_all(&path).unwrap();
    }

    #[test]
    fn an_addon_cannot_steer_the_terminal() {
        assert_eq!(plain("a\u{1b}[2Jb\tc\u{fc}"), "a?[2Jb c\u{fc}");
    }
}
