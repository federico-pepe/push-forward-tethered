//! Add-ons that misbehave. Each one is a real process.

use push_frame::wire::{self, Call};
use push_frame::{Event, Op};
use push_host::child::{Answer, Calls, Child, Closed, Picture};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_millis(15);

#[derive(Default)]
struct Tape {
    calls: Mutex<Vec<Call>>,
    lines: Mutex<Vec<String>>,
}

impl Calls for Tape {
    fn call(&self, call: Call) -> Answer {
        self.calls.lock().unwrap().push(call);
        Answer::Done
    }
    fn say(&self, line: &str) {
        self.lines.lock().unwrap().push(line.into());
    }
}

fn start_with(arguments: &[&str]) -> (Child, Arc<Tape>) {
    let tape = Arc::new(Tape::default());
    let mut command = vec![env!("CARGO_BIN_EXE_test-addon").into()];
    command.extend(arguments.iter().map(Into::into));
    let init = |id| wire::init(id, "Push 3", &push_draw::widgets::Theme::DEFAULT);
    let dir = std::env::temp_dir();
    let child = Child::start(&command, &dir, init, tape.clone()).unwrap();
    (child, tape)
}

fn start(fault: &str) -> (Child, Arc<Tape>) {
    start_with(&[fault])
}

/// Looks 30 times a second until it is neither starting nor waiting.
fn next(child: &mut Child) -> Picture {
    let start = Instant::now();
    loop {
        match child.picture(WAIT) {
            Picture::Starting | Picture::Waiting(_) if start.elapsed().as_secs() < 15 => {
                std::thread::sleep(WAIT);
            }
            other => return other,
        }
    }
}

fn ended(child: &mut Child) -> String {
    let start = Instant::now();
    while start.elapsed().as_secs() < 15 {
        if let Picture::Ended(why) = next(child) {
            return why;
        }
    }
    panic!("it runs and runs");
}

fn params(picture: Picture) -> String {
    match picture {
        Picture::New(frame, 0) => match frame.ops() {
            [
                Op {
                    params: Some(p), ..
                },
            ] => p.clone(),
            ops => panic!("{ops:?}"),
        },
        other => panic!("{other:?}"),
    }
}

fn pad(pressed: bool) -> Event {
    Event::Pad {
        note: 36,
        col: 0,
        row: 0,
        channel: 1,
        velocity: 100,
        pressed,
    }
}

#[test]
fn a_good_one() {
    let (mut child, tape) = start("good");
    for n in 2..20 {
        assert!(params(next(&mut child)).contains(&format!("\"R\":{n},")));
    }
    child.events().push(&pad(true));
    let start = Instant::now();
    while tape.calls.lock().unwrap().len() < 2 && start.elapsed().as_secs() < 5 {
        std::thread::sleep(WAIT);
    }
    let start = Instant::now();
    assert_eq!(child.close(), Closed::ByItself);
    assert!(start.elapsed() < Duration::from_secs(1), "{start:?}");
    // the note-off that it sent last is not lost
    let calls = tape.calls.lock().unwrap();
    assert!(calls.contains(&Call::SendNote {
        ch: 1,
        note: 60,
        vel: 100
    }));
    assert!(
        calls.contains(&Call::NoteOff { ch: 1, note: 60 }),
        "{calls:?}"
    );
}

/// A look counts for 100 ms at most, so on a slow computer the 10 s take longer. Counted here in the
/// same way.
#[test]
fn does_not_answer_to_init() {
    let (mut child, _) = start("no-answer-to-init");
    let (start, mut last) = (Instant::now(), Instant::now());
    let (mut counted, mut looks) = (Duration::ZERO, 0);
    let why = loop {
        let now = Instant::now();
        counted += (now - last).min(Duration::from_millis(100));
        (last, looks) = (now, looks + 1);
        match child.picture(WAIT) {
            Picture::Starting if start.elapsed().as_secs() < 60 => std::thread::sleep(WAIT),
            Picture::Ended(why) => break why,
            other => panic!("{other:?} after {looks} looks, {counted:?}"),
        }
    };
    assert_eq!(why, "it did not answer within 10 s");
    let counted = counted.as_secs_f32();
    assert!((9.9..10.5).contains(&counted), "{counted}, {looks} looks");
}

#[test]
fn refuses_init() {
    let (mut child, _) = start("refuses-init");
    assert_eq!(ended(&mut child), "it refused to start: no Push 2");
}

#[test]
fn starts_slowly() {
    let (mut child, _) = start("slow-init");
    assert!(matches!(child.picture(WAIT), Picture::Starting));
    assert!(matches!(next(&mut child), Picture::New(..)));
}

#[test]
fn ends_at_once() {
    let begin = Instant::now();
    let (mut child, _) = start("ends-at-once");
    assert_eq!(ended(&mut child), "ImportError: no module");
    child.close();
    assert!(begin.elapsed() < Duration::from_secs(2), "{begin:?}");
}

#[test]
fn ends_after_a_picture() {
    let (mut child, _) = start("ends-after-draw");
    assert!(matches!(next(&mut child), Picture::New(..)));
    assert_eq!(ended(&mut child), "ValueError: \u{fc}ber");
}

#[test]
fn never_reads() {
    let (mut child, _) = start("never-reads");
    let events = child.events();
    let begin = Instant::now();
    for n in 0..100_000 {
        events.push(&pad(n % 2 == 0));
    }
    assert!(begin.elapsed() < Duration::from_secs(1), "{begin:?}");
    assert!(child.dropped() > 90_000);
    // 500 ms are for a busy computer. Without a limit it would be seconds
    let mut waited = Duration::ZERO;
    let begin = Instant::now();
    while begin.elapsed() < Duration::from_millis(2500) {
        let look = Instant::now();
        match child.picture(WAIT) {
            Picture::Waiting(time) => waited = time,
            Picture::Starting => {}
            other => panic!("{other:?}"),
        }
        assert!(look.elapsed() < Duration::from_millis(500));
    }
    assert!(waited > Duration::from_secs(1), "{waited:?}");
    let begin = Instant::now();
    assert_eq!(child.close(), Closed::ByForce);
    assert!(begin.elapsed() < Duration::from_secs(6));
}

#[test]
fn never_draws() {
    let (mut child, _) = start("never-draws");
    let begin = Instant::now();
    while begin.elapsed() < Duration::from_millis(1500) {
        assert!(matches!(
            child.picture(WAIT),
            Picture::Waiting(_) | Picture::Starting
        ));
    }
    assert_eq!(child.close(), Closed::ByItself);
}

#[test]
fn an_error_for_a_picture_is_an_answer() {
    let (mut child, tape) = start("cannot-draw");
    let begin = Instant::now();
    while begin.elapsed() < Duration::from_millis(1500) {
        match child.picture(WAIT) {
            Picture::Starting => {}
            Picture::Waiting(time) => assert!(time < Duration::from_secs(1), "{time:?}"),
            other => panic!("{other:?}"),
        }
        std::thread::sleep(WAIT);
    }
    assert_eq!(*tape.lines.lock().unwrap(), ["draw: bad draw"]);
}

#[test]
fn draws_slowly_but_is_seen() {
    let (mut child, _) = start("late");
    for _ in 0..3 {
        assert!(matches!(next(&mut child), Picture::New(..)));
    }
}

#[test]
fn an_old_answer_is_not_shown_after_a_newer_one() {
    let (mut child, _) = start("late-by-one");
    assert!(params(next(&mut child)).contains("\"R\":3,"));
    assert!(params(next(&mut child)).contains("\"R\":4,"));
}

#[test]
fn ignores_close() {
    let (mut child, _) = start("ignores-close");
    assert!(matches!(next(&mut child), Picture::New(..)));
    let begin = Instant::now();
    assert_eq!(child.close(), Closed::ByForce);
    let took = begin.elapsed().as_secs_f32();
    assert!((3.9..6.0).contains(&took), "{took}");
}

#[test]
fn a_line_without_end() {
    let (mut child, _) = start("endless-line");
    assert!(ended(&mut child).contains("longer than 4194304 bytes"));
}

#[test]
fn errors_without_end() {
    let (mut child, tape) = start("endless-errors");
    let begin = Instant::now();
    while begin.elapsed() < Duration::from_millis(1500) {
        assert!(matches!(next(&mut child), Picture::New(..)));
    }
    child.close();
    let lines = tape.lines.lock().unwrap();
    assert!((200..=1000).contains(&lines.len()), "{}", lines.len());
    assert!(lines.iter().all(|l| l.len() <= 4096));
    assert!(lines.iter().any(|l| l.ends_with("more lines")));
}

#[test]
fn rubbish_costs_only_itself() {
    let (mut child, tape) = start("rubbish");
    assert!(matches!(next(&mut child), Picture::New(..)));
    child.close();
    let lines = tape.lines.lock().unwrap();
    assert!(lines[0].starts_with("not a message"), "{lines:?}");
}

/// Also when it is dropped, as after a panic.
#[test]
fn nothing_that_it_started_stays() {
    for close in [true, false] {
        let name = format!("push-host-other-{}-{close}", std::process::id());
        let file: PathBuf = std::env::temp_dir().join(name);
        let (mut child, _) = start_with(&["starts-another", file.to_str().unwrap()]);
        assert!(matches!(next(&mut child), Picture::New(..)));
        let other = std::fs::read_to_string(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert!(runs(&other) && runs(&child.id().to_string()));
        let me = child.id().to_string();
        if close {
            child.close();
        } else {
            drop(child);
        }
        let begin = Instant::now();
        while runs(&other) && begin.elapsed().as_secs() < 3 {
            std::thread::sleep(WAIT);
        }
        assert!(!runs(&other) && !runs(&me), "close: {close}");
    }
}

fn runs(id: &str) -> bool {
    #[cfg(unix)]
    let list = std::process::Command::new("ps")
        .args(["-o", "stat=", "-p", id])
        .output();
    #[cfg(windows)]
    let list = std::process::Command::new("tasklist")
        .args(["/NH", "/FO", "CSV", "/FI", &format!("PID eq {id}")])
        .output();
    let list = String::from_utf8_lossy(&list.unwrap().stdout).into_owned();
    match cfg!(unix) {
        true => !list.trim().is_empty() && !list.trim().starts_with('Z'),
        false => list.contains("test-addon"),
    }
}

/// From the thread of the MIDI system to the add-on and back, while pictures are drawn.
#[test]
fn a_press_does_not_wait_for_a_picture() {
    let (mut child, tape) = start("good");
    assert!(matches!(next(&mut child), Picture::New(..)));
    let events = child.events();
    let presses = std::thread::spawn(move || {
        let mut times = Vec::new();
        for n in 0..50 {
            let begin = Instant::now();
            events.push(&pad(true));
            while tape.calls.lock().unwrap().len() <= n * 2 {
                assert!(begin.elapsed().as_secs() < 5, "no answer");
                std::thread::sleep(Duration::from_micros(100));
            }
            times.push(begin.elapsed());
            std::thread::sleep(Duration::from_millis(7));
        }
        times.sort();
        times
    });
    while !presses.is_finished() {
        child.picture(WAIT);
        std::thread::sleep(Duration::from_millis(18));
    }
    let times = presses.join().unwrap();
    println!("middle {:?}, slowest {:?}", times[25], times[49]);
    assert!(times[25] < Duration::from_millis(15), "{times:?}");
}
