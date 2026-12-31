//! One add-on as a process. Three threads of ours: one writes to it, one reads its messages, one
//! reads its errors. So an add-on that hangs holds only them, never pads, lights or pictures.

use process_wrap::std::{ChildWrapper, CommandWrap};
use push_frame::wire::{self, Call, FromChild, Lines};
use push_frame::{Event, Frame};
use std::collections::VecDeque;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{ChildStdin, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

/// macOS looks at a new program for seconds before its first start. Nothing waits for it here.
const START: Duration = Duration::from_secs(10);
/// To answer `close`, and then once more to end.
const CLOSE: Duration = Duration::from_secs(2);
/// No answer to a picture: ask once more, in case it lost the request.
const AGAIN: Duration = Duration::from_secs(1);
/// Lines that wait for an add-on that does not read.
const WAITING: usize = 1024;
/// A computer that slept is no add-on that hangs.
const STEP: Duration = Duration::from_millis(100);
const ERROR_LINE: usize = 4096;
const ERROR_LINES_A_SECOND: u32 = 200;
const INIT: i64 = 1;

/// A panic elsewhere must not stop the way out.
pub(crate) fn lock<T: ?Sized>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Debug, PartialEq)]
pub enum Answer {
    Done,
    Refused(String),
    /// To `store_get`.
    Stored(Option<String>),
}

/// What an add-on can do to the world. Called from its threads: never wait here, a clock comes
/// through it.
pub trait Calls: Send + Sync {
    fn call(&self, call: Call) -> Answer;
    /// A line for the user.
    fn say(&self, line: &str);
}

#[derive(Debug)]
pub enum Picture {
    /// It has not answered `init` yet.
    Starting,
    /// And how many operations the add-on could not make.
    New(Frame, i32),
    /// Nothing new, for so long.
    Waiting(Duration),
    /// Close it now. The reason is for the user.
    Ended(String),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Closed {
    ByItself,
    ByForce,
}

#[derive(Default)]
struct Queue {
    /// Requests and answers: they go before events.
    first: VecDeque<String>,
    events: VecDeque<String>,
    dropped: u64,
    over: bool,
}

#[derive(Default)]
struct Heard {
    init: Option<Result<(), String>>,
    /// The last request for a picture without an answer.
    asked: Option<i64>,
    shown: i64,
    picture: Option<(Frame, i32)>,
    close: Option<i64>,
    closed: bool,
    errors: Errors,
    /// A picture that failed was said. Not again until a good one.
    complained: bool,
    /// Any answer to `draw`, good or not.
    answered: bool,
    errors_read: bool,
    /// All of its output is read.
    ended: Option<String>,
}

/// Finds the line that says why a program ended. Python has it last. After it Node writes its version,
/// Go its stack, Rust a hint.
#[derive(Default)]
struct Errors {
    last: String,
    /// Reads like a reason, and when it came.
    reason: Option<(String, Instant)>,
    at: Option<Instant>,
    /// The next line is the message of a Rust panic.
    panicked: bool,
    /// All after "panic:" of Go is its stack.
    stack: bool,
}

/// An older reason belongs to a fault that it survived.
const TOGETHER: Duration = Duration::from_millis(500);

impl Errors {
    fn take(&mut self, line: &str, now: Instant) {
        if self
            .reason
            .as_ref()
            .is_some_and(|(_, at)| now - *at > TOGETHER)
        {
            (self.reason, self.stack) = (None, false);
        }
        self.at = Some(now);
        let panicked = std::mem::take(&mut self.panicked);
        if self.stack || (line.starts_with([' ', '\t']) && !panicked) {
            return;
        }
        let hint = line.starts_with("Node.js v") || line.starts_with("note: ");
        if !hint {
            self.last = line.into();
        }
        self.panicked = line.contains(" panicked at ") && line.ends_with(':');
        self.stack = line.starts_with("panic: ");
        if panicked || self.stack || line.contains("Error") || line.contains(" panicked at ") {
            self.reason = Some((line.into(), now));
        }
    }

    fn why(&self) -> String {
        match (&self.reason, self.at) {
            (Some((line, at)), Some(last)) if last - *at <= TOGETHER => line.clone(),
            _ if self.last.is_empty() => "it ended by itself".into(),
            _ => self.last.clone(),
        }
    }
}

struct Shared {
    queue: Mutex<Queue>,
    work: Condvar,
    heard: Mutex<Heard>,
    news: Condvar,
    /// False: its calls do nothing any more. Held during a call, so none is on its way after that.
    open: Mutex<bool>,
    calls: Arc<dyn Calls>,
    lines: Mutex<Lined>,
}

/// So many lines a second to the user, the others are counted.
struct Lined {
    since: Instant,
    said: u32,
    left_out: u32,
}

impl Shared {
    fn say(&self, line: &str) {
        let mut l = lock(&self.lines);
        if l.since.elapsed() >= Duration::from_secs(1) {
            self.say_left_out(&mut l);
            (l.since, l.said) = (Instant::now(), 0);
        }
        if l.said < ERROR_LINES_A_SECOND {
            l.said += 1;
            self.calls.say(line);
        } else {
            l.left_out += 1;
        }
    }

    fn say_left_out(&self, l: &mut Lined) {
        if l.left_out > 0 {
            self.calls.say(&format!("{} more lines", l.left_out));
            l.left_out = 0;
        }
    }

    /// Before all events.
    fn send(&self, line: String) {
        let mut q = lock(&self.queue);
        if q.first.len() < WAITING {
            q.first.push_back(line);
        } else {
            q.dropped += 1;
        }
        drop(q);
        self.work.notify_one();
    }

    fn write(&self, mut to: ChildStdin) {
        loop {
            let mut q = lock(&self.queue);
            let line = loop {
                if let Some(line) = q.first.pop_front() {
                    break line;
                }
                if q.over {
                    return; // closes its input
                }
                if let Some(line) = q.events.pop_front() {
                    break line;
                }
                q = self.work.wait(q).unwrap_or_else(|e| e.into_inner());
            };
            drop(q);
            if to.write_all(line.as_bytes()).is_err() {
                return; // it is gone: the reader says so
            }
        }
    }

    fn read(&self, from: impl Read) {
        let mut why = String::new();
        for line in Lines::new(from) {
            match line {
                Ok(line) => self.take(&line),
                Err(e) => why = e.to_string(),
            }
        }
        // its last error line is the reason, and can come a moment later
        let heard = lock(&self.heard);
        let wait = Duration::from_millis(300);
        let (mut heard, _) = self
            .news
            .wait_timeout_while(heard, wait, |h| !h.errors_read)
            .unwrap_or_else(|e| e.into_inner());
        if why.is_empty() {
            why = heard.errors.why();
        }
        heard.ended = Some(why);
        drop(heard);
        self.news.notify_all();
    }

    fn take(&self, line: &str) {
        let message = match wire::parse(line) {
            Ok(message) => message,
            Err(e) => return self.say(&format!("not a message: {e}")),
        };
        let answer = message.wants_answer();
        match message {
            FromChild::Answer { id, result } => self.answered(id, result),
            FromChild::Call { id, method, call } => {
                let done = match call {
                    Err(why) => Answer::Refused(why),
                    Ok(Call::Log(line)) => {
                        self.say(&line);
                        Answer::Done
                    }
                    Ok(call) => {
                        let open = lock(&self.open);
                        if !*open {
                            return;
                        }
                        self.calls.call(call)
                    }
                };
                if !answer {
                    if let Answer::Refused(why) = done {
                        self.say(&format!("{method}: {why}"));
                    }
                    return;
                }
                self.send(match done {
                    Answer::Done => wire::done(id),
                    Answer::Refused(why) => wire::refused(id, &why),
                    Answer::Stored(doc) => wire::stored(id, doc.as_deref()).unwrap_or_else(|e| {
                        wire::refused(id, &format!("the saved document is damaged: {e}"))
                    }),
                });
            }
        }
    }

    fn answered(&self, id: i64, result: Result<Option<String>, String>) {
        // before the lock: 4 MB take a moment
        let picture = match (&result, id) {
            (Ok(text), 2..) => Some(wire::picture(text.as_deref())),
            _ => None,
        };
        let mut h = lock(&self.heard);
        let mut say = None;
        if id == INIT {
            h.init = Some(result.map(drop));
        } else if h.close == Some(id) {
            h.closed = true;
        } else if id > h.shown && h.asked.is_some_and(|asked| id <= asked) {
            h.shown = id;
            if h.asked == Some(id) {
                h.asked = None;
            }
            h.answered = true;
            let why = match (result, picture) {
                (Err(why), _) => why,
                (_, Some(Err(e))) => e.to_string(),
                (_, picture) => {
                    h.picture = picture.and_then(Result::ok);
                    h.complained = false;
                    String::new()
                }
            };
            if !why.is_empty() && !std::mem::replace(&mut h.complained, true) {
                say = Some(format!("draw: {why}"));
            }
        }
        drop(h);
        self.news.notify_all();
        if let Some(line) = say {
            self.say(&line);
        }
    }

    fn read_errors(&self, mut from: impl Read) {
        let mut block = [0; 4096];
        let mut line = Vec::new();
        let end = |line: &mut Vec<u8>| {
            let text = String::from_utf8_lossy(line).trim_end().to_owned();
            line.clear();
            if !text.trim().is_empty() {
                self.say(&text);
                lock(&self.heard).errors.take(&text, Instant::now());
            }
        };
        while let Ok(n @ 1..) = from.read(&mut block) {
            for b in &block[..n] {
                if *b == b'\n' {
                    end(&mut line);
                } else if line.len() < ERROR_LINE {
                    line.push(*b);
                }
            }
        }
        end(&mut line);
        self.say_left_out(&mut lock(&self.lines));
        lock(&self.heard).errors_read = true;
        self.news.notify_all();
    }
}

/// Gives pads, buttons and MIDI to an add-on. Never waits: for the thread of the MIDI system.
#[derive(Clone)]
pub struct Events(Arc<Shared>);

impl Events {
    pub fn push(&self, event: &Event) {
        let line = wire::handle(event);
        let mut q = lock(&self.0.queue);
        if q.over {
            return;
        }
        if q.events.len() < WAITING {
            q.events.push_back(line);
        } else {
            q.dropped += 1; // the newest: those before it keep their order
        }
        drop(q);
        self.0.work.notify_one();
    }
}

/// Dropped without [`Child::close`]: ended by force.
pub struct Child {
    process: Box<dyn ChildWrapper>,
    shared: Arc<Shared>,
    next: i64,
    ready: bool,
    waited: Duration,
    /// `waited` at the last request.
    asked_at: Duration,
    looked: Instant,
    /// It has ended, and nothing of it is left.
    done: bool,
}

impl Child {
    /// `init` makes the first message from its number. Does not wait for the answer.
    pub fn start(
        command: &[OsString],
        dir: &Path,
        init: impl FnOnce(i64) -> String,
        calls: Arc<dyn Calls>,
    ) -> Result<Child, String> {
        let (program, arguments) = command.split_first().ok_or("its command is empty")?;
        let mut process = Command::new(program);
        process
            .args(arguments)
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // what it starts by itself must be found too
        if !crate::programs::path().is_empty() {
            process.env("PATH", crate::programs::path());
        }
        let mut process = CommandWrap::from(process);
        // a group of its own: we can end all that it started, and Ctrl-C reaches only us
        #[cfg(unix)]
        process.wrap(process_wrap::std::ProcessGroup::leader());
        #[cfg(windows)]
        {
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;
            // the app has no console, so each add-on would open one
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let flags = CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW;
            process
                .wrap(process_wrap::std::CreationFlags(flags))
                .wrap(process_wrap::std::KillOnDrop)
                .wrap(process_wrap::std::JobObject);
        }
        // one at a time: on macOS a program that starts at the same moment gets our pipes too, and
        // then we never see their end
        static ONE: Mutex<()> = Mutex::new(());
        let one = lock(&ONE);
        let started = process.spawn();
        drop(one);
        let mut process = started.map_err(|e| format!("{}: {e}", program.to_string_lossy()))?;
        let pipes = (
            process.stdin().take(),
            process.stdout().take(),
            process.stderr().take(),
        );
        let shared = Arc::new(Shared {
            queue: Mutex::default(),
            work: Condvar::new(),
            heard: Mutex::default(),
            news: Condvar::new(),
            open: Mutex::new(true),
            calls,
            lines: Mutex::new(Lined {
                since: Instant::now(),
                said: 0,
                left_out: 0,
            }),
        });
        shared.send(init(INIT));
        // from here on, Drop ends it
        let child = Child {
            process,
            shared: shared.clone(),
            next: INIT,
            ready: false,
            waited: Duration::ZERO,
            asked_at: Duration::ZERO,
            looked: Instant::now(),
            done: false,
        };
        let (Some(input), Some(output), Some(errors)) = pipes else {
            return Err("no way to talk to it".into());
        };
        let run = |name: &str, f: Box<dyn FnOnce(&Shared) + Send>| {
            let shared = shared.clone();
            let thread = thread::Builder::new().name(name.into());
            thread.spawn(move || f(&shared)).map_err(|e| e.to_string())
        };
        run("to add-on", Box::new(move |s| s.write(input)))?;
        run("errors", Box::new(move |s| s.read_errors(errors)))?;
        run("from add-on", Box::new(move |s| s.read(output)))?;
        Ok(child)
    }

    pub fn events(&self) -> Events {
        Events(self.shared.clone())
    }

    /// Events and answers that it did not take in time.
    pub fn dropped(&self) -> u64 {
        lock(&self.shared.queue).dropped
    }

    /// Number of the process.
    pub fn id(&self) -> u32 {
        self.process.id()
    }

    /// Asks for a picture and waits at most `wait` for it. A later one comes with the next call.
    pub fn picture(&mut self, wait: Duration) -> Picture {
        let now = Instant::now();
        self.waited += now.duration_since(self.looked).min(STEP);
        self.looked = now;
        if !self.ready {
            let heard = self.news(wait, |h| h.init.is_none());
            match (&heard.init, &heard.ended) {
                (Some(Err(why)), _) => {
                    return Picture::Ended(format!("it refused to start: {why}"));
                }
                (None, Some(why)) => return Picture::Ended(why.clone()),
                (None, None) if self.waited > START => {
                    return Picture::Ended("it did not answer within 10 s".into());
                }
                (None, None) => {
                    drop(heard);
                    if self.waited > Duration::from_millis(500) && self.has_ended() {
                        return Picture::Ended(lock(&self.shared.heard).errors.why());
                    }
                    return Picture::Starting;
                }
                (Some(Ok(())), _) => {}
            }
            drop(heard);
            self.ready = true;
            (self.waited, self.asked_at) = (Duration::ZERO, Duration::ZERO);
        }
        self.ask();
        let mut heard = self.news(wait, |h| h.picture.is_none() && !h.answered);
        let answered = std::mem::take(&mut heard.answered);
        if let Some((frame, failed)) = heard.picture.take() {
            drop(heard);
            self.waited = Duration::ZERO;
            return Picture::New(frame, failed);
        }
        if let Some(why) = &heard.ended {
            return Picture::Ended(why.clone());
        }
        drop(heard);
        if answered {
            self.waited = Duration::ZERO;
        }
        // a program that it started can hold its output open, then we never read an end
        if self.waited > Duration::from_millis(500) && self.has_ended() {
            return Picture::Ended(lock(&self.shared.heard).errors.why());
        }
        Picture::Waiting(self.waited)
    }

    /// `missing`: still nothing. Ends too when the add-on does.
    fn news(&self, wait: Duration, missing: impl Fn(&Heard) -> bool) -> MutexGuard<'_, Heard> {
        let heard = lock(&self.shared.heard);
        let more = |h: &mut Heard| missing(h) && h.ended.is_none();
        let news = &self.shared.news;
        let (heard, _) = news
            .wait_timeout_while(heard, wait, more)
            .unwrap_or_else(|e| e.into_inner());
        heard
    }

    fn ask(&mut self) {
        let mut heard = lock(&self.shared.heard);
        if heard.asked.is_some() {
            if self.waited < self.asked_at + AGAIN {
                return;
            }
            // it does not even read: more requests would only pile up
            if !lock(&self.shared.queue).first.is_empty() {
                return;
            }
        }
        self.next += 1;
        heard.asked = Some(self.next);
        drop(heard);
        self.asked_at = self.waited;
        self.shared.send(wire::draw(self.next));
    }

    /// Not of the programs that it started.
    fn has_ended(&mut self) -> bool {
        !matches!(self.process.inner_mut().try_wait(), Ok(None))
    }

    fn ends_within(&mut self, time: Duration) -> bool {
        let start = Instant::now();
        while !self.has_ended() {
            if start.elapsed() >= time {
                return false;
            }
            thread::sleep(Duration::from_millis(5));
        }
        true
    }

    /// It can still save, and end its notes. Takes 4 s at most, and one that has crashed no time.
    pub fn close(mut self) -> Closed {
        self.next += 1;
        lock(&self.shared.heard).close = Some(self.next);
        self.shared.send(wire::close(self.next));
        drop(self.news(CLOSE, |h| !h.closed));
        self.end(CLOSE)
    }

    fn end(&mut self, time: Duration) -> Closed {
        self.done = true;
        lock(&self.shared.queue).over = true;
        self.shared.work.notify_all();
        let by_itself = self.ends_within(time);
        // also what it has left behind
        let _ = self.process.start_kill();
        self.ends_within(Duration::from_secs(1));
        // its last calls can still be in the pipe: mostly the ends of notes
        drop(self.news(Duration::from_millis(500), |_| true));
        *lock(&self.shared.open) = false;
        match by_itself {
            true => Closed::ByItself,
            false => Closed::ByForce,
        }
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        if !self.done {
            self.end(Duration::ZERO);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn why(text: &str) -> String {
        let mut e = Errors::default();
        text.lines().for_each(|l| e.take(l, Instant::now()));
        e.why()
    }

    #[test]
    fn the_line_with_the_reason() {
        assert_eq!(why(""), "it ended by itself");
        assert_eq!(
            why("Traceback:\n  File \"run.py\"\nKeyError: 'x'"),
            "KeyError: 'x'"
        );
        assert_eq!(
            why("Traceback:\n  File \"run.py\"\nqueue.Empty"),
            "queue.Empty"
        );
        let node = "/a/run.js:3\nthrow new Error('x')\n^\n\nTypeError: a is not a function\n    at Error (x.js:1)\n  code: 'Error'\n\nNode.js v26.15.1";
        assert_eq!(why(node), "TypeError: a is not a function");
        let rust = "thread 'main' (1) panicked at src/main.rs:2:5:\nno Push\nnote: run with `RUST_BACKTRACE=1`";
        assert_eq!(why(rust), "no Push");
        let go = "panic: runtime error: index out of range\n\ngoroutine 1 [running]:\nmain.showError(0x1)\n\t/a/main.go:9\nexit status 2";
        assert_eq!(why(go), "panic: runtime error: index out of range");
    }

    #[test]
    fn an_old_error_is_not_the_reason() {
        let (mut e, now) = (Errors::default(), Instant::now());
        e.take("Error: no network, trying again", now);
        e.take("bye", now + Duration::from_secs(5));
        assert_eq!(e.why(), "bye");
    }
}
