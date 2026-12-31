//! The loop: reads lines, calls the add-on, writes answers.

use crate::{Addon, Call, Frame, Model, Push};
use push_frame::wire::{self, LineError, Lines, ToChild};
use std::collections::{HashMap, VecDeque};
use std::io::{self, Read, Write};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// A refused clock comes 48 times a second.
const COMPLAIN: Duration = Duration::from_secs(5);

/// The app sends back the id of a call: its place here says which call was refused.
const CALLS: [&str; 9] = [
    "store_get",
    "store_set",
    "send_cc",
    "send_note",
    "note_off",
    "send_clock",
    "send_start",
    "send_continue",
    "send_stop",
];
const DOCUMENT: i64 = 1;

/// 0 for lights and log lines: they get no answer.
fn id(call: &Call) -> i64 {
    let at = CALLS.iter().position(|m| *m == call.method());
    at.map_or(0, |n| n as i64 + 1)
}

/// The pipe to the app. A line is written as a whole. If the app is gone, nothing happens.
struct Pipe(Mutex<Box<dyn Write + Send>>);

impl Pipe {
    fn send(&self, line: &str) {
        let mut to = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        // the end of stdin comes too, and ends us in order
        let _ = to.write_all(line.as_bytes()).and_then(|()| to.flush());
    }
}

struct Ears<R> {
    lines: Lines<R>,
    /// Came while we waited for the document.
    before: VecDeque<ToChild>,
}

impl<R: Read> Ears<R> {
    /// None: the app is gone.
    fn hear(&mut self) -> io::Result<Option<ToChild>> {
        loop {
            match self.lines.next() {
                None => return Ok(None),
                Some(Err(LineError::Io(e))) => return Err(e),
                Some(Err(e @ LineError::TooLong)) => return Err(io::Error::other(e)),
                // not a message: the next one can be good
                Some(Ok(line)) => {
                    if let Ok(message) = wire::heard(&line) {
                        return Ok(Some(message));
                    }
                }
            }
        }
    }

    fn next(&mut self) -> io::Result<Option<ToChild>> {
        match self.before.pop_front() {
            Some(message) => Ok(Some(message)),
            None => self.hear(),
        }
    }

    /// Answer to `store_get`. None: the app is gone.
    fn document(&mut self) -> io::Result<Option<Result<Option<String>, String>>> {
        while let Some(message) = self.hear()? {
            match message {
                ToChild::Answer {
                    id: DOCUMENT,
                    result,
                } => {
                    let doc = result
                        .and_then(|r| wire::document(r.as_deref()).map_err(|e| e.to_string()));
                    return Ok(Some(doc));
                }
                other => self.before.push_back(other),
            }
        }
        Ok(None)
    }
}

/// Runs your add-on until the app closes it. Then let `main` end.
pub fn run(addon: impl Addon) -> io::Result<()> {
    run_on(io::stdin().lock(), io::stdout(), addon)
}

/// The same with other pipes, for tests.
pub fn run_on(
    from: impl Read,
    to: impl Write + Send + 'static,
    mut addon: impl Addon,
) -> io::Result<()> {
    let pipe = Arc::new(Pipe(Mutex::new(Box::new(to))));
    let out = pipe.clone();
    let out: crate::Out = Arc::new(move |call| out.send(&wire::call(id(&call), &call)));
    let mut ears = Ears {
        lines: Lines::new(from),
        before: VecDeque::new(),
    };
    let mut started: Option<Push> = None;
    let mut complained: HashMap<i64, Instant> = HashMap::new();

    let done = loop {
        let message = match ears.next() {
            Ok(Some(message)) => message,
            Ok(None) => break Ok(None),
            Err(e) => break Err(e),
        };
        match (message, &mut started) {
            (
                ToChild::Init {
                    id,
                    device,
                    theme,
                    ops,
                },
                None,
            ) => {
                out(Call::StoreGet);
                let doc = match ears.document() {
                    Ok(Some(doc)) => doc,
                    Ok(None) => return Ok(()),
                    Err(e) => return Err(e),
                };
                let model = if device == Model::Push2.name() {
                    Model::Push2
                } else {
                    Model::Push3
                };
                let saved = doc.clone().unwrap_or_default();
                let mut push = Push::new(model, theme, ops, saved, out.clone());
                if let Err(why) = doc {
                    push.no_document(&why);
                }
                if let Err(why) = addon.start(&mut push) {
                    push.dark();
                    pipe.send(&wire::refused(id, &why));
                    return Ok(());
                }
                pipe.send(&wire::done(id));
                started = Some(push);
            }
            (ToChild::Handle(event), Some(push)) => addon.event(push, &event),
            (ToChild::Draw { id }, Some(push)) => {
                let mut frame = Frame::new();
                addon.draw(push, &mut frame);
                push.pictured();
                pipe.send(&wire::drawn(id, &frame));
            }
            (ToChild::Close { id }, _) => break Ok(Some(id)),
            (ToChild::Answer { id, result }, Some(push)) => {
                let method = usize::try_from(id - 1).ok().and_then(|n| CALLS.get(n));
                if let (Err(why), Some(method)) = (result, method) {
                    let now = Instant::now();
                    if complained.get(&id).is_none_or(|at| now - *at > COMPLAIN) {
                        complained.insert(id, now);
                        push.log(&format!("{method}: {why}"));
                    }
                    addon.refused(push, method, &why);
                }
            }
            (ToChild::Unknown { id, method }, _) if id != 0 => {
                pipe.send(&wire::refused(id, &format!("unknown method {method:?}")));
            }
            (ToChild::Draw { id } | ToChild::Init { id, .. }, _) => {
                pipe.send(&wire::refused(id, "init must come first, and once"));
            }
            _ => {}
        }
    };
    if let Some(push) = &mut started {
        addon.close(push);
        push.dark();
    }
    if let Some(id) = done? {
        pipe.send(&wire::done(id));
    }
    Ok(())
}
