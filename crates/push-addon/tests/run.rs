//! The loop with made-up pipes.

use push_addon::{Addon, Event, Frame, Push, rgb, run_on};
use push_frame::wire::{self, Call, FromChild};
use std::io::{self, Cursor, Write};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
struct Paper(Arc<Mutex<Vec<u8>>>);

impl Write for Paper {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct Test {
    did: Arc<Mutex<Vec<String>>>,
    refuse: bool,
    /// Sent for each picture.
    notes: bool,
}

impl Test {
    fn did(&self, what: impl Into<String>) {
        self.did.lock().unwrap().push(what.into());
    }
}

impl Addon for Test {
    fn start(&mut self, push: &mut Push) -> Result<(), String> {
        self.did(format!("start {:?}", push.saved));
        push.pad(0, 0, "green");
        push.button("Play", 122);
        if self.refuse {
            return Err("needs a cat".into());
        }
        Ok(())
    }
    fn event(&mut self, _: &mut Push, event: &Event) {
        self.did(format!("{event:?}"));
    }
    fn draw(&mut self, push: &mut Push, frame: &mut Frame) {
        push.pad(0, 0, 11);
        push.pad(1, 0, 0);
        if self.notes {
            push.midi().note(1, 60, 100);
        }
        frame.rect(0, 0, 960, 160, rgb("red"));
    }
    fn close(&mut self, push: &mut Push) {
        self.did("close");
        push.save("{ \"a\":\n 1 }").unwrap();
        assert!(push.save("{").is_err());
    }
}

fn init() -> String {
    wire::init(1, "Push 3", &push_addon::Theme::DEFAULT)
}

fn no_doc() -> String {
    wire::stored(1, None).unwrap()
}

const PRESS: &str = r#"{"method":"handle","params":{"kind":"button","data":{"cc":85,"pressed":true}}}
"#;

/// What the add-on did, and what it said.
fn play(addon: Test, lines: &[String]) -> (Vec<String>, Vec<FromChild>) {
    let (did, paper) = (addon.did.clone(), Paper::default());
    run_on(Cursor::new(lines.concat()), paper.clone(), addon).unwrap();
    let said = String::from_utf8(paper.0.lock().unwrap().clone()).unwrap();
    let said = said.lines().map(|l| wire::parse(l).unwrap()).collect();
    (did.lock().unwrap().clone(), said)
}

fn calls(said: &[FromChild]) -> Vec<Call> {
    let call = |m: &FromChild| match m {
        FromChild::Call { call, .. } => Some(call.clone().unwrap()),
        FromChild::Answer { .. } => None,
    };
    said.iter().filter_map(call).collect()
}

fn answer(id: i64, result: Result<&str, &str>) -> FromChild {
    FromChild::Answer {
        id,
        result: result.map(|r| Some(r.into())).map_err(Into::into),
    }
}

const PAD: Call = Call::SetPad {
    note: 36,
    color: 11,
};
const PAD_OFF: Call = Call::SetPad { note: 36, color: 0 };
const PLAY: Call = Call::SetButton { cc: 85, color: 122 };
const PLAY_OFF: Call = Call::SetButton { cc: 85, color: 0 };

#[test]
fn asks_for_the_document_before_start() {
    let doc = wire::stored(1, Some(r#"{"a": "ü"}"#)).unwrap();
    let (did, said) = play(Test::default(), &[init(), doc, wire::close(2)]);
    assert_eq!(did, [r#"start Some("{\"a\":\"ü\"}")"#, "close"]);
    assert_eq!(calls(&said[..1]), [Call::StoreGet]);
    assert_eq!(said[3], answer(1, Ok("{}")));
}

#[test]
fn a_press_before_the_document_waits() {
    let (did, _) = play(Test::default(), &[init(), PRESS.into(), no_doc()]);
    assert_eq!(did[0], "start None");
    assert!(did[1].starts_with("Button { cc: 85"), "{did:?}");
    assert_eq!(did.len(), 3);
}

#[test]
fn a_refused_document_is_not_written_over() {
    let lines = [init(), wire::refused(1, "damaged"), wire::close(2)];
    let (_, said) = play(Test::default(), &lines);
    let calls = calls(&said);
    let log = Call::Log("nothing is saved in this run: damaged".into());
    assert_eq!(calls.iter().filter(|c| **c == log).count(), 1);
    assert!(!calls.iter().any(|c| matches!(c, Call::StoreSet(_))));
    // else it is written, on one line
    let (_, said) = play(Test::default(), &[init(), no_doc(), wire::close(2)]);
    assert!(self::calls(&said).contains(&Call::StoreSet(r#"{"a":1}"#.into())));
}

#[test]
fn only_changes_go_out_and_the_30th_picture_sends_all() {
    let mut lines = vec![init(), no_doc()];
    lines.extend((0..30).map(|n| wire::draw(n + 2)));
    let (_, said) = play(Test::default(), &lines[..31]);
    let end = [PAD_OFF, PLAY_OFF];
    let save = Call::StoreSet(r#"{"a":1}"#.into());
    let mut want = vec![Call::StoreGet, PAD, PLAY, save.clone()];
    want.extend(end.clone());
    assert_eq!(calls(&said), want);
    let (_, said) = play(Test::default(), &lines);
    let dark = Call::SetPad { note: 37, color: 0 };
    let mut want = vec![Call::StoreGet, PAD, PLAY, PAD, dark, PLAY, save];
    want.extend(end);
    assert_eq!(calls(&said), want);
}

#[test]
fn close_turns_off_what_was_lit() {
    let (_, said) = play(Test::default(), &[init(), no_doc(), wire::close(7)]);
    let n = said.len();
    assert_eq!(calls(&said[n - 3..]), [PAD_OFF, PLAY_OFF]);
    assert_eq!(said[n - 1], answer(7, Ok("{}")));
}

#[test]
fn the_end_of_stdin_closes_too() {
    let (did, said) = play(Test::default(), &[init(), no_doc()]);
    assert_eq!(did.last().unwrap(), "close");
    assert_eq!(calls(&said).last(), Some(&PLAY_OFF));
}

#[test]
fn a_start_can_refuse() {
    let addon = Test {
        refuse: true,
        ..Test::default()
    };
    let (did, said) = play(addon, &[init(), no_doc(), wire::draw(2)]);
    assert_eq!(did.len(), 1);
    assert_eq!(said.last(), Some(&answer(1, Err("needs a cat"))));
}

#[test]
fn an_unknown_method_gets_an_error() {
    let ask = "{\"id\":5,\"method\":\"resize\"}\nno JSON\n{\"method\":\"new\"}\n";
    let (_, said) = play(Test::default(), &[init(), no_doc(), ask.into()]);
    let answers = said
        .iter()
        .filter(|m| matches!(m, FromChild::Answer { .. }))
        .collect::<Vec<_>>();
    assert_eq!(answers.len(), 2);
    assert_eq!(answers[1], &answer(5, Err("unknown method \"resize\"")));
}

#[test]
fn a_refused_note_is_logged_once_in_5_seconds() {
    let addon = Test {
        notes: true,
        ..Test::default()
    };
    let paper = Paper::default();
    let mut lines = vec![init(), no_doc()];
    lines.extend((0..3).map(|_| wire::refused(4, "no port")));
    lines.push(wire::draw(2));
    run_on(Cursor::new(lines.concat()), paper.clone(), addon).unwrap();
    let said = String::from_utf8(paper.0.lock().unwrap().clone()).unwrap();
    // the note has the id that the refusals had
    assert!(said.contains(r#"{"id":4,"method":"send_note""#), "{said}");
    assert_eq!(said.matches("send_note: no port").count(), 1);
}

#[test]
fn an_addon_hears_each_refusal() {
    #[derive(Default)]
    struct Hears(Arc<Mutex<Vec<String>>>);
    impl Addon for Hears {
        fn refused(&mut self, _: &mut Push, method: &str, why: &str) {
            self.0.lock().unwrap().push(format!("{method}: {why}"));
        }
    }
    let heard = Arc::default();
    let paper = Paper::default();
    let mut lines = vec![init(), no_doc(), wire::done(4)];
    lines.extend((0..3).map(|_| wire::refused(4, "no port")));
    let addon: Box<dyn Addon> = Box::new(Hears(Arc::clone(&heard)));
    run_on(Cursor::new(lines.concat()), paper.clone(), addon).unwrap();
    assert_eq!(*heard.lock().unwrap(), ["send_note: no port"; 3]);
    let said = String::from_utf8(paper.0.lock().unwrap().clone()).unwrap();
    assert_eq!(said.matches("send_note: no port").count(), 1);
}

#[test]
fn an_addon_can_give_up_its_document() {
    struct Picky;
    impl Addon for Picky {
        fn start(&mut self, push: &mut Push) -> Result<(), String> {
            push.no_document("no cat in it");
            Ok(())
        }
        fn close(&mut self, push: &mut Push) {
            push.save("{}").unwrap();
        }
    }
    let paper = Paper::default();
    let lines = [init(), wire::stored(1, Some("{}")).unwrap(), wire::close(2)];
    run_on(Cursor::new(lines.concat()), paper.clone(), Picky).unwrap();
    let said = String::from_utf8(paper.0.lock().unwrap().clone()).unwrap();
    assert!(said.contains("nothing is saved in this run: no cat in it"));
    assert!(!said.contains("store_set"), "{said}");
}

/// Text until the sender is gone.
struct Slow(Receiver<String>);

impl io::Read for Slow {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let Ok(line) = self.0.recv() else {
            return Ok(0);
        };
        out[..line.len()].copy_from_slice(line.as_bytes());
        Ok(line.len())
    }
}

struct Gone;

impl Write for Gone {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::ErrorKind::BrokenPipe.into())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_pipe_that_is_gone_ends_it() {
    struct Clock;
    impl Addon for Clock {
        fn start(&mut self, push: &mut Push) -> Result<(), String> {
            let midi = push.midi();
            std::thread::spawn(move || {
                loop {
                    midi.clock();
                    std::thread::sleep(Duration::from_millis(1));
                }
            });
            Ok(())
        }
    }
    let (say, hear): (Sender<String>, _) = channel();
    say.send(init()).unwrap();
    say.send(no_doc()).unwrap();
    let run = std::thread::spawn(|| run_on(Slow(hear), Gone, Clock));
    std::thread::sleep(Duration::from_millis(50));
    assert!(!run.is_finished());
    let at = Instant::now();
    drop(say);
    run.join().unwrap().unwrap();
    assert!(at.elapsed() < Duration::from_secs(2));
}

#[test]
#[should_panic(expected = "Push 2 has no button \"Swap\"")]
fn a_button_that_this_push_has_not() {
    struct Wrong;
    impl Addon for Wrong {
        fn start(&mut self, push: &mut Push) -> Result<(), String> {
            push.button("Swap", "red");
            Ok(())
        }
    }
    let init = wire::init(1, "Push 2", &push_addon::Theme::DEFAULT);
    let _ = run_on(Cursor::new(init + &no_doc()), Paper::default(), Wrong);
}

#[test]
#[should_panic(expected = "no color \"grun\"")]
fn a_color_that_is_none() {
    rgb("grun");
}
