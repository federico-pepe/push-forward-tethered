//! The host with real processes, but a Push and ports that only write down.

use push_draw::Canvas;
use push_host::desk::{Desk, Hands, Say};
use push_host::folder::Folder;
use push_host::host::{BuiltIn, Ears, Host, ears};
use push_host::manifest::Manifest;
use push_host::store::Store;
use push_host::wires::{Port, Sounds};
use push_tether::{Event, MidiError, Mode, Model};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// All that would reach the Push, the MIDI port or the terminal, in order.
type Tape = Arc<Mutex<Vec<String>>>;

struct Push(Tape);

impl Push {
    fn say(&self, what: String) -> Result<(), MidiError> {
        self.0.lock().unwrap().push(what);
        Ok(())
    }
}

impl Hands for Push {
    fn ask_for(&mut self, mode: Mode) -> Result<(), MidiError> {
        self.say(format!("{mode:?} Mode"))
    }
    fn pad(&mut self, note: u8, colour: u8) -> Result<(), MidiError> {
        self.say(format!("pad {note} {colour}"))
    }
    fn button(&mut self, cc: u8, colour: u8) -> Result<(), MidiError> {
        self.say(format!("button {cc} {colour}"))
    }
    fn clear(&mut self) {
        let _ = self.say("clear".into());
    }
    fn hand_over(&mut self) {
        let _ = self.say("hand over".into());
    }
}

struct Synth(Tape);

impl Port for Synth {
    fn send(&mut self, bytes: &[u8]) -> Result<(), MidiError> {
        self.0.lock().unwrap().push(format!("midi {bytes:?}"));
        Ok(())
    }
    fn name(&self) -> String {
        "synth".into()
    }
}

struct Room {
    host: Option<Host<Push>>,
    ears: Ears,
    tape: Tape,
    folder: Folder,
    path: PathBuf,
    canvas: Canvas,
}

impl Drop for Room {
    fn drop(&mut self) {
        self.host = None;
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// Each has "The" and its id as name.
fn built_in() -> Vec<BuiltIn> {
    let one = |id: &str, program: &str, fault: &str| BuiltIn {
        manifest: Manifest::built_in((id, &format!("The {id}")), "1", "", true, false),
        command: vec![program.into(), fault.into()],
    };
    let probe = env!("CARGO_BIN_EXE_test-addon");
    vec![
        one("in-good", probe, "good"),
        one("in-crash", probe, "crashes-on-pad"),
        one("in-gone", "/no/such/program", ""),
    ]
}

/// `faults`: one add-on each. `ports`: are there any?
fn room(faults: &[&str], ports: bool) -> Room {
    static N: AtomicU32 = AtomicU32::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("push-host-room-{}-{n}", std::process::id()));
    let folder = Folder::at(&path);
    for fault in faults {
        let dir = folder.addons().join(fault);
        std::fs::create_dir_all(&dir).unwrap();
        // the program itself, no copy: macOS looks at each new one for seconds
        let program = env!("CARGO_BIN_EXE_test-addon").replace('\\', "/");
        let midi = !fault.starts_with("no-midi");
        let manifest = format!(
            r#"{{"id":"{fault}","name":"The {fault}","needs_midi_out":{midi},"needs_midi_in":{midi},"exec":"{program} {fault}"}}"#
        );
        std::fs::write(dir.join("manifest.json"), manifest).unwrap();
    }
    let tape = Tape::default();
    let note = |tape: &Tape, what: &str| tape.lock().unwrap().push(what.into());
    let to = tape.clone();
    let say: Say = Arc::new(move |line| note(&to, &format!("say {line}")));
    let desk = Desk::new(Push(tape.clone()), "test", say.clone());
    let to = tape.clone();
    let sounds = Sounds::new(Box::new(move || {
        note(&to, "open out");
        match ports {
            true => Ok(Box::new(Synth(to.clone()))),
            false => Err("Make one with loopMIDI".into()),
        }
    }));
    let to = tape.clone();
    let open_in = Box::new(move |_| {
        note(&to, "open in");
        match ports {
            true => Ok(Box::new(()) as Box<dyn std::any::Any>),
            false => Err("none".into()),
        }
    });
    let ears = ears(Model::Push3);
    let hear = ears.0.clone();
    let host = Host::new(
        folder.clone(),
        built_in(),
        desk,
        ears,
        sounds,
        open_in,
        "serial:1",
        say,
    );
    Room {
        host: Some(host),
        ears: hear,
        tape,
        folder,
        path,
        canvas: Canvas::new(960, 160),
    }
}

impl Room {
    fn host(&mut self) -> &mut Host<Push> {
        self.host.as_mut().unwrap()
    }

    fn draw(&mut self) {
        self.host.as_mut().unwrap().draw(&mut self.canvas);
    }

    /// Draws until `done`, or fails after 15 s.
    fn until(&mut self, what: &str, done: impl Fn(&Room) -> bool) {
        let start = Instant::now();
        while !done(self) {
            assert!(
                start.elapsed().as_secs() < 15,
                "never: {what}, {:?}",
                self.said()
            );
            self.draw();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The picture of the test add-on fills all.
    fn shows_addon(&self) -> bool {
        let p = self.canvas.get(900, 5);
        (p.g, p.b) == (9, 9)
    }

    fn said(&self) -> Vec<String> {
        self.tape.lock().unwrap().clone()
    }

    fn has(&self, line: &str) -> bool {
        self.said().iter().any(|l| l == line)
    }

    fn forget(&self) {
        self.tape.lock().unwrap().clear();
    }

    fn press(&self) {
        self.ears.push(Event::Pad {
            note: 36,
            col: 0,
            row: 0,
            channel: 1,
            velocity: 100,
            pressed: true,
        });
    }

    fn at(&self, line: &str) -> usize {
        let said = self.said();
        let found = said.iter().position(|l| l == line);
        found.unwrap_or_else(|| panic!("no {line:?} in {said:?}"))
    }
}

#[test]
fn an_addon_plays_and_leaves_nothing_on() {
    let mut r = room(&["good"], true);
    r.host().start("good").unwrap();
    r.until("a picture", Room::shows_addon);
    r.press();
    r.until("both notes", |r| r.has("midi [145, 61, 100]"));
    r.host().stop();
    // it ends note 60, we end 61, and only then the lights. Pad 41 is lit during close
    let (its, ours) = (r.at("midi [128, 60, 0]"), r.at("midi [129, 61, 0]"));
    assert!(its < ours && ours < r.at("pad 41 0"));
    assert_eq!(r.said().last().unwrap(), "clear");
}

#[test]
fn after_a_crash_it_is_dark_and_quiet() {
    let mut r = room(&["crashes-on-pad"], true);
    r.host().start("crashes-on-pad").unwrap();
    r.until("a picture", Room::shows_addon);
    r.forget();
    r.press();
    r.until("the end", |r| !r.host.as_ref().unwrap().runs());
    assert!(r.has("midi [128, 60, 0]") && r.has("midi [129, 61, 0]"));
    assert!(r.has("clear"));
    assert!(
        r.has("say The crashes-on-pad stopped: KeyError: 'x'"),
        "{:?}",
        r.said()
    );
    r.draw();
    assert!(!r.shows_addon());
    assert!(r.canvas.pixels().iter().any(|p| p.r > 200), "no message");
    // and again
    r.host().start("crashes-on-pad").unwrap();
    r.until("a picture", Room::shows_addon);
}

#[test]
fn a_built_in_module_runs() {
    // the folder of an installed one with the same id does not count
    let mut r = room(&["in-good", "good"], true);
    std::fs::write(r.folder.addons().join("in-good/manifest.json"), "{").unwrap();
    r.host().start("in-good").unwrap();
    r.until("a picture", Room::shows_addon);
    r.press();
    r.until("both notes", |r| r.has("midi [145, 61, 100]"));
    r.host().start("good").unwrap();
    r.until("a picture", Room::shows_addon);
    assert!(!r.said().iter().any(|l| l.contains("did not end")));
}

#[test]
fn a_module_that_crashes_is_said_on_the_push() {
    let mut r = room(&[], true);
    r.host().start("in-crash").unwrap();
    r.until("a picture", Room::shows_addon);
    r.press();
    r.until("the end", |r| !r.host.as_ref().unwrap().runs());
    assert!(r.has("say The in-crash stopped: KeyError: 'x'"));
    r.draw();
    assert!(r.canvas.pixels().iter().any(|p| p.r > 200), "no message");
    assert_eq!(r.said().last().unwrap(), "clear");
}

#[test]
fn a_module_without_its_program_is_an_error() {
    let mut r = room(&[], true);
    let why = r.host().start("in-gone").unwrap_err();
    assert!(why.contains("/no/such/program"), "{why}");
    assert!(!r.host().runs());
}

#[test]
fn a_switch_goes_in_order() {
    let mut r = room(&["lights", "good"], true);
    r.host().start("lights").unwrap();
    r.until("its lights", |r| r.has("button 85 7") && r.has("pad 40 5"));
    r.forget();
    r.host().start("good").unwrap();
    r.until("a picture", Room::shows_addon);
    let said = r.said();
    let dark = r.at("pad 40 0");
    assert!(r.at("pad 41 5") < dark, "{said:?}");
    assert!(
        !said[dark..]
            .iter()
            .any(|l| l.starts_with("pad") && !l.ends_with(" 0"))
    );
}

#[test]
fn ports_open_only_when_needed() {
    let mut r = room(&["no-midi", "good"], true);
    assert!(!r.has("open out") && !r.has("open in"));
    r.host().start("no-midi").unwrap();
    r.until("a picture", Room::shows_addon);
    assert!(!r.has("open out") && !r.has("open in"));
    r.host().start("good").unwrap();
    r.host().start("good").unwrap();
    let opened = r.said().iter().filter(|l| l.starts_with("open")).count();
    assert_eq!(opened, 2);
}

#[test]
fn without_an_output_it_does_not_start() {
    let mut r = room(&["good"], false);
    let why = r.host().start("good").unwrap_err();
    assert_eq!(why, "it needs a MIDI output. Make one with loopMIDI");
    assert!(!r.host().runs());
    r.draw();
    assert!(r.canvas.pixels().iter().any(|p| p.r > 200), "no message");
    assert!(
        r.host()
            .start("nobody")
            .unwrap_err()
            .contains("not installed")
    );
}

#[test]
fn clock_comes_in_and_active_sensing_does_not() {
    let mut r = room(&["good"], true);
    r.host().start("good").unwrap();
    r.until("a picture", Room::shows_addon);
    r.ears.midi(&[0xFE]);
    r.ears.midi(&[0xF8]);
    r.until("the clock", |r| r.has("say good: heard MIDI"));
    let heard = r.said().iter().filter(|l| l.contains("heard MIDI")).count();
    assert_eq!(heard, 1);
}

#[test]
fn a_document_goes_to_the_file_and_back() {
    let mut r = room(&["lights"], true);
    let store = Store::new(&r.folder, "lights", "serial:1");
    store.set("\"a\"").unwrap();
    for want in ["\"ax\"", "\"axx\""] {
        r.host().start("lights").unwrap();
        r.until(want, |_| store.get().unwrap().unwrap() == want);
    }
}

#[test]
fn a_hang_shows_the_last_picture_and_a_line() {
    let mut r = room(&["never-draws"], true);
    r.host().start("never-draws").unwrap();
    r.draw();
    let line = |r: &Room| r.canvas.pixels()[150 * 960..].iter().any(|p| p.r > 100);
    r.until("the start", |r| !line(r));
    let start = Instant::now();
    r.until("half a second", |_| {
        start.elapsed() > Duration::from_millis(500)
    });
    assert!(!line(&r), "a line too early");
    r.until("the line", line);
    assert!(start.elapsed() > Duration::from_millis(1500));
    assert!(r.host().runs());
}

#[test]
fn user_mode_is_said_on_the_screen() {
    let mut r = room(&["good"], true);
    r.host().keep_user_mode(true);
    r.draw();
    let entering = r.canvas.pixels().to_vec();
    assert!(r.has("User Mode"));
    r.ears.push(Event::Mode(Mode::User));
    r.draw();
    assert!(r.canvas.pixels() != entering);
    assert!(r.has("button 59 122"));
    r.host = None;
    assert_eq!(
        r.said()
            .iter()
            .rev()
            .find(|l| !l.starts_with("say"))
            .unwrap(),
        "hand over"
    );
}

#[test]
fn without_an_addon_the_push_says_what_to_do() {
    let mut r = room(&["good"], true);
    r.draw();
    let choose = r.canvas.pixels().to_vec();
    r.host().keep_user_mode(true);
    r.draw();
    assert!(r.canvas.pixels() != choose);
    r.host().keep_user_mode(false);
    r.draw();
    assert!(r.canvas.pixels() == choose);
    r.host().start("good").unwrap();
    assert_eq!(r.host().runs_id(), Some("good"));
    r.until("its picture", Room::shows_addon);
    r.host().rest();
    r.draw();
    assert!(r.canvas.pixels() == choose && r.host().runs_id().is_none());
    assert!(r.host().start("nothing").is_err());
    assert!(r.host().failed().unwrap().1.contains("not installed"));
    r.host().rest();
    assert!(r.host().failed().is_none());
}

#[test]
fn a_panic_leaves_it_dark() {
    let mut r = room(&["lights"], true);
    r.host().start("lights").unwrap();
    r.until("its lights", |r| r.has("pad 40 5"));
    let host = r.host.take().unwrap();
    // the ports stay where they are made, so no thread
    let gone = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let _host = host;
        panic!("on purpose");
    }));
    assert!(gone.is_err());
    r.at("pad 40 0");
    assert_eq!(r.said().last().unwrap(), "clear");
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(r.said().last().unwrap(), "clear");
}

/// Real add-ons: ADDONS=/folder/one:/folder/two cargo test -p push-host --test host -- --ignored
/// Writes to a folder of its own, but an add-on can still look for Live.
#[test]
#[ignore = "needs real add-ons, Python and Node"]
fn real_addons() {
    let all = std::env::var_os("ADDONS").expect("ADDONS");
    for from in std::env::split_paths(&all) {
        let mut r = room(&[], true);
        let done = push_host::install::install(&r.folder, &from, false, &[]).unwrap();
        let id = done.manifest.id;
        r.host().start(&id).unwrap();
        let start = Instant::now();
        let mut colors = std::collections::HashSet::new();
        while start.elapsed() < Duration::from_secs(4) {
            r.draw();
            assert!(r.host().runs(), "{id}: {:?}", r.said());
            std::thread::sleep(Duration::from_millis(18));
            if start.elapsed() > Duration::from_secs(2) {
                r.press();
                for (cc, delta) in [(71, 1), (72, -1)] {
                    r.ears.push(Event::Encoder { cc, delta });
                }
                r.ears.midi(&[0xF8]);
            }
        }
        colors.extend(r.canvas.pixels().iter().map(|p| (p.r, p.g, p.b)));
        let begin = Instant::now();
        r.host().stop();
        let said = r.said();
        let forced = said.iter().any(|l| l.contains("did not end"));
        let texts: Vec<_> = said
            .iter()
            .filter(|l| l.starts_with("say"))
            .take(5)
            .collect();
        println!(
            "{id}: {} colors, {} lines to the Push and synth, closed in {:?}, by force: {forced}, {texts:?}",
            colors.len(),
            said.len(),
            begin.elapsed()
        );
        assert!(colors.len() > 2 && !forced, "{id}");
    }
}
