//! The messages: one JSON object a line, both ways. A line with `method` is a call, one without is an
//! answer. A call without `id` (or with 0) gets no answer.

use crate::event::Event;
use crate::frame::{Frame, KINDS, Op, WireOp};
use crate::json::{Bad, Raw, Wire, one_line, parse as read, wire_struct, write_str};
use push_draw::Rgba;
use push_draw::widgets::Theme;
use std::fmt::{self, Write as _};
use std::io::{self, Read};

wire_struct! {
    struct Envelope {
        id: i64 = "id",
        method: String = "method",
        params: Raw = "params",
        result: Raw = "result",
        error: String = "error",
    }
}

// ---- to the add-on

/// Everything we write is finite: only `Frame` can meet a number that JSON does not have.
fn line(build: impl FnOnce(&mut String) -> fmt::Result) -> String {
    let mut s = String::new();
    let done = build(&mut s);
    debug_assert!(done.is_ok());
    s.push('\n');
    s
}

/// The first message. `device`: "Push 2" or "Push 3".
pub fn init(id: i64, device: &str, t: &Theme) -> String {
    let colors = [
        ("black", t.black),
        ("white", t.white),
        ("gray", t.gray),
        ("dark_gray", t.dark_gray),
        ("select", t.select),
        ("dir_color", t.dir_color),
        ("accent", t.accent),
        ("on_color", t.on_color),
        ("off_color", t.off_color),
        ("crumb_bg", t.crumb_bg),
        ("crumb_col", t.crumb_col),
        ("status_bg", t.status_bg),
        ("status_col", t.status_col),
    ];
    line(|s| {
        write!(s, r#"{{"id":{id},"method":"init","params":{{"device":"#)?;
        write_str(device, s)?;
        s.push_str(r#","theme":{"#);
        for (i, (name, c)) in colors.iter().enumerate() {
            let comma = if i > 0 { "," } else { "" };
            write!(s, r#"{comma}"{name}":[{},{},{},{}]"#, c.r, c.g, c.b, c.a)?;
        }
        write!(s, r#"}},"supported_ops":{KINDS:?}}}}}"#)
    })
}

/// No answer: an add-on must never hold us up here.
pub fn handle(e: &Event) -> String {
    line(|s| {
        let kind = e.kind();
        write!(
            s,
            r#"{{"method":"handle","params":{{"kind":"{kind}","data":"#
        )?;
        e.write(s)?;
        s.push_str("}}");
        Ok(())
    })
}

/// Asks for a picture. [`picture`] reads the answer.
pub fn draw(id: i64) -> String {
    line(|s| write!(s, r#"{{"id":{id},"method":"draw"}}"#))
}

pub fn close(id: i64) -> String {
    line(|s| write!(s, r#"{{"id":{id},"method":"close"}}"#))
}

/// Answers a call: it is done.
pub fn done(id: i64) -> String {
    line(|s| write!(s, r#"{{"id":{id},"result":{{}}}}"#))
}

/// Answers a call: it did not work.
pub fn refused(id: i64, why: &str) -> String {
    line(|s| {
        write!(s, r#"{{"id":{id},"error":"#)?;
        write_str(why, s)?;
        s.push('}');
        Ok(())
    })
}

/// Answers `store_get`. None: nothing stored. Err: `doc` is not JSON, for example a damaged file.
pub fn stored(id: i64, doc: Option<&str>) -> Result<String, Bad> {
    let Some(doc) = doc else {
        return Ok(done(id));
    };
    let doc = one_line(doc)?;
    Ok(line(|s| {
        write!(s, r#"{{"id":{id},"result":{{"doc":{doc}}}}}"#)
    }))
}

// ---- from the add-on

/// What an add-on asks for. Channels are 1 to 16, not checked here.
#[derive(Clone, PartialEq, Debug)]
pub enum Call {
    SetPad {
        note: u8,
        color: u8,
    },
    /// On the wire `brightness`, but it is a number of the palette, as for pads.
    SetButton {
        cc: u8,
        color: u8,
    },
    SendCc {
        ch: u8,
        cc: u8,
        val: u8,
    },
    SendNote {
        ch: u8,
        note: u8,
        vel: u8,
    },
    NoteOff {
        ch: u8,
        note: u8,
    },
    SendClock,
    SendStart,
    SendContinue,
    SendStop,
    Log(String),
    StoreGet,
    /// JSON on one line.
    StoreSet(String),
}

#[derive(Clone, PartialEq, Debug)]
pub enum FromChild {
    /// To the call with this `id`. `Ok(None)`: neither result nor error.
    Answer {
        id: i64,
        result: Result<Option<String>, String>,
    },
    /// `call` is Err if we cannot do it: this text goes back.
    Call {
        id: i64,
        method: String,
        call: Result<Call, String>,
    },
}

impl FromChild {
    /// True: send an answer. Lights and log lines never get one.
    pub fn wants_answer(&self) -> bool {
        match self {
            Self::Answer { .. } => false,
            Self::Call { id, method, .. } => {
                *id != 0 && !matches!(method.as_str(), "set_pad" | "set_button" | "log")
            }
        }
    }
}

wire_struct! {
    struct SetPad { note: u8 = "note", color: u8 = "colour", }
}
wire_struct! {
    struct SetButton { cc: u8 = "cc", color: u8 = "brightness", }
}
wire_struct! {
    struct SendCc { ch: u8 = "ch", cc: u8 = "cc", val: u8 = "val", }
}
wire_struct! {
    struct SendNote { ch: u8 = "ch", note: u8 = "note", vel: u8 = "vel", }
}
wire_struct! {
    struct NoteOff { ch: u8 = "ch", note: u8 = "note", }
}
wire_struct! {
    struct Log { message: String = "message", }
}
wire_struct! {
    struct StoreSet { doc: Raw = "doc", }
}

/// One line from an add-on. Err: not a message, log it and go on.
pub fn parse(line: &str) -> Result<FromChild, Bad> {
    let e: Envelope = read(line)?;
    if e.method.is_empty() {
        let result = if e.error.is_empty() {
            Ok(e.result.0)
        } else {
            Err(e.error)
        };
        return Ok(FromChild::Answer { id: e.id, result });
    }
    let call = asked(&e.method, e.params.0.as_deref());
    Ok(FromChild::Call {
        id: e.id,
        method: e.method,
        call,
    })
}

fn asked(method: &str, params: Option<&str>) -> Result<Call, String> {
    fn p<T: Wire>(params: Option<&str>) -> Result<T, String> {
        read(params.ok_or("no params")?).map_err(|e| format!("params: {e}"))
    }
    Ok(match method {
        "set_pad" => {
            let SetPad { note, color } = p(params)?;
            Call::SetPad { note, color }
        }
        "set_button" => {
            let SetButton { cc, color } = p(params)?;
            Call::SetButton { cc, color }
        }
        "send_cc" => {
            let SendCc { ch, cc, val } = p(params)?;
            Call::SendCc { ch, cc, val }
        }
        "send_note" => {
            let SendNote { ch, note, vel } = p(params)?;
            Call::SendNote { ch, note, vel }
        }
        "note_off" => {
            let NoteOff { ch, note } = p(params)?;
            Call::NoteOff { ch, note }
        }
        "send_clock" => Call::SendClock,
        "send_start" => Call::SendStart,
        "send_continue" => Call::SendContinue,
        "send_stop" => Call::SendStop,
        "log" => Call::Log(p::<Log>(params)?.message),
        "store_get" => Call::StoreGet,
        "store_set" => {
            let doc = p::<StoreSet>(params)?.doc.0;
            let doc = one_line(doc.as_deref().unwrap_or("null"));
            Call::StoreSet(doc.map_err(|e| e.to_string())?)
        }
        _ => return Err(format!("unknown method {method:?}")),
    })
}

wire_struct! {
    struct Drawn { ops: Vec<WireOp> = "ops", failed: i32 = "failed", }
}

/// The answer to `draw`, and how many operations the add-on itself could not make.
pub fn picture(result: Option<&str>) -> Result<(Frame, i32), Bad> {
    let drawn: Drawn = read(result.unwrap_or_default())?;
    let mut f = Frame::new();
    for op in drawn.ops {
        f.push(Op {
            kind: op.kind,
            params: op.params.0,
        });
    }
    Ok((f, drawn.failed))
}

// ---- the side of the add-on

/// What an add-on hears from the app. Ids are not looked at: 0 is none.
#[derive(Clone, PartialEq, Debug)]
pub enum ToChild {
    Init {
        id: i64,
        device: String,
        theme: Theme,
        ops: Vec<String>,
    },
    Handle(Event),
    Draw {
        id: i64,
    },
    Close {
        id: i64,
    },
    /// To a call of the add-on.
    Answer {
        id: i64,
        result: Result<Option<String>, String>,
    },
    /// From a newer app. Refuse it if it has an id.
    Unknown {
        id: i64,
        method: String,
    },
}

wire_struct! {
    struct Init {
        device: String = "device",
        theme: Raw = "theme",
        ops: Vec<String> = "supported_ops",
    }
}
wire_struct! {
    struct Handle { kind: String = "kind", data: Raw = "data", }
}
wire_struct! {
    struct Doc { doc: Raw = "doc", }
}

/// One line from the app. Err: not a message, go on with the next.
pub fn heard(line: &str) -> Result<ToChild, Bad> {
    let e: Envelope = read(line)?;
    let (id, params) = (e.id, e.params.0.unwrap_or_else(|| "null".into()));
    Ok(match e.method.as_str() {
        "" => ToChild::Answer {
            id,
            result: if e.error.is_empty() {
                Ok(e.result.0)
            } else {
                Err(e.error)
            },
        },
        "init" => {
            let i: Init = read(&params)?;
            ToChild::Init {
                id,
                device: i.device,
                theme: theme(i.theme.0.as_deref())?,
                ops: i.ops,
            }
        }
        "handle" => {
            let h: Handle = read(&params)?;
            let event = Event::read(&h.kind, h.data.0.as_deref().unwrap_or("null"))?;
            event.map_or(
                ToChild::Unknown {
                    id,
                    method: format!("handle {}", h.kind),
                },
                ToChild::Handle,
            )
        }
        "draw" => ToChild::Draw { id },
        "close" => ToChild::Close { id },
        _ => ToChild::Unknown {
            id,
            method: e.method,
        },
    })
}

/// A color that is missing is the one of the default.
fn theme(from: Option<&str>) -> Result<Theme, Bad> {
    let mut t = Theme::DEFAULT;
    let from = from.filter(|f| *f != "null").unwrap_or("{}");
    crate::json::object(from, |r, name| {
        let color = match name {
            "black" => &mut t.black,
            "white" => &mut t.white,
            "gray" => &mut t.gray,
            "dark_gray" => &mut t.dark_gray,
            "select" => &mut t.select,
            "dir_color" => &mut t.dir_color,
            "accent" => &mut t.accent,
            "on_color" => &mut t.on_color,
            "off_color" => &mut t.off_color,
            "crumb_bg" => &mut t.crumb_bg,
            "crumb_col" => &mut t.crumb_col,
            "status_bg" => &mut t.status_bg,
            "status_col" => &mut t.status_col,
            _ => return r.skip().map(drop),
        };
        let mut four = Vec::<u8>::new();
        four.read(r)?;
        if let [r, g, b, a] = four[..] {
            *color = Rgba { r, g, b, a };
        }
        Ok(())
    })?;
    Ok(t)
}

/// A call to the app. `id` 0: without one, so there is no answer.
pub fn call(id: i64, call: &Call) -> String {
    line(|s| {
        s.push('{');
        if id != 0 {
            write!(s, r#""id":{id},"#)?;
        }
        write!(s, r#""method":"{}""#, call.method())?;
        let mut with = |p: &dyn Fn(&mut String) -> fmt::Result| {
            s.push_str(r#","params":"#);
            p(s)
        };
        match call.clone() {
            Call::SetPad { note, color } => with(&|s| SetPad { note, color }.write(s))?,
            Call::SetButton { cc, color } => with(&|s| SetButton { cc, color }.write(s))?,
            Call::SendCc { ch, cc, val } => with(&|s| SendCc { ch, cc, val }.write(s))?,
            Call::SendNote { ch, note, vel } => with(&|s| SendNote { ch, note, vel }.write(s))?,
            Call::NoteOff { ch, note } => with(&|s| NoteOff { ch, note }.write(s))?,
            Call::Log(message) => with(&|s| {
                Log {
                    message: message.clone(),
                }
                .write(s)
            })?,
            Call::StoreSet(doc) => with(&|s| write!(s, r#"{{"doc":{doc}}}"#))?,
            Call::SendClock
            | Call::SendStart
            | Call::SendContinue
            | Call::SendStop
            | Call::StoreGet => {}
        }
        s.push('}');
        Ok(())
    })
}

impl Call {
    pub fn method(&self) -> &'static str {
        match self {
            Self::SetPad { .. } => "set_pad",
            Self::SetButton { .. } => "set_button",
            Self::SendCc { .. } => "send_cc",
            Self::SendNote { .. } => "send_note",
            Self::NoteOff { .. } => "note_off",
            Self::SendClock => "send_clock",
            Self::SendStart => "send_start",
            Self::SendContinue => "send_continue",
            Self::SendStop => "send_stop",
            Self::Log(_) => "log",
            Self::StoreGet => "store_get",
            Self::StoreSet(_) => "store_set",
        }
    }
}

/// Answers `draw`. An `image` cannot go over the wire and counts as failed.
pub fn drawn(id: i64, f: &Frame) -> String {
    let mut failed = f.failed();
    let mut ops = String::new();
    for op in f.ops() {
        if op.kind == "image" {
            failed += 1;
            continue;
        }
        if !ops.is_empty() {
            ops.push(',');
        }
        let params = op.params.as_deref().unwrap_or("null");
        let kind = &op.kind;
        ops.push_str(&format!(r#"{{"kind":"{kind}","params":{params}}}"#));
    }
    line(|s| {
        write!(
            s,
            r#"{{"id":{id},"result":{{"ops":[{ops}],"failed":{failed}}}}}"#
        )
    })
}

/// The answer to `store_get`. None: nothing saved yet.
pub fn document(result: Option<&str>) -> Result<Option<String>, Bad> {
    let doc = read::<Doc>(result.unwrap_or("null"))?.doc.0;
    Ok(doc.filter(|d| d != "null"))
}

// ---- lines

/// Longest line, in bytes. A picture with many rows needs more than you think.
pub const MAX_LINE: usize = 4 << 20;

#[derive(Debug)]
pub enum LineError {
    /// Longer than [`MAX_LINE`]. We cannot find the next line in time: stop the add-on.
    TooLong,
    Io(io::Error),
}

impl fmt::Display for LineError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::TooLong => write!(f, "a line is longer than {MAX_LINE} bytes"),
            Self::Io(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for LineError {}

/// The lines of an add-on, empty ones left out. Ends after the first error.
pub struct Lines<R> {
    from: R,
    buf: Vec<u8>,
    /// Where the next line starts in `buf`.
    start: usize,
    /// No line end from `start` to here.
    seen: usize,
    ended: bool,
}

impl<R: Read> Lines<R> {
    pub fn new(from: R) -> Self {
        Self {
            from,
            buf: Vec::new(),
            start: 0,
            seen: 0,
            ended: false,
        }
    }

    fn fail(&mut self, e: LineError) -> Option<Result<String, LineError>> {
        self.ended = true;
        (self.buf, self.start, self.seen) = (Vec::new(), 0, 0);
        Some(Err(e))
    }
}

impl<R: Read> Iterator for Lines<R> {
    type Item = Result<String, LineError>;

    fn next(&mut self) -> Option<Self::Item> {
        let mut block = [0; 16 * 1024];
        loop {
            let end = self.buf[self.seen..].iter().position(|b| *b == b'\n');
            let to = end.map_or(self.buf.len(), |n| self.seen + n);
            if to - self.start > MAX_LINE {
                return self.fail(LineError::TooLong);
            }
            if end.is_some() || (self.ended && to > self.start) {
                let line = text(self.buf[self.start..to].trim_ascii());
                self.start = self.buf.len().min(to + 1);
                self.seen = self.start;
                if line.is_empty() {
                    continue;
                }
                return Some(Ok(line));
            }
            if self.ended {
                return None;
            }
            // only the part of a line that is left moves, once for each block
            self.buf.drain(..self.start);
            (self.start, self.seen) = (0, self.buf.len());
            match self.from.read(&mut block) {
                Ok(0) => self.ended = true,
                Ok(n) => self.buf.extend_from_slice(&block[..n]),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return self.fail(LineError::Io(e)),
            }
        }
    }
}

/// Each byte that is no UTF-8 becomes one U+FFFD, as in Go.
fn text(mut b: &[u8]) -> String {
    let mut out = String::with_capacity(b.len());
    loop {
        match std::str::from_utf8(b) {
            Ok(s) => {
                out.push_str(s);
                return out;
            }
            Err(e) => {
                let (good, bad) = b.split_at(e.valid_up_to());
                out.push_str(std::str::from_utf8(good).unwrap_or_default());
                out.push('\u{fffd}');
                b = &bad[1..];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gives the bytes in parts of `n`.
    struct Parts<'a>(&'a [u8], usize);

    impl Read for Parts<'_> {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            let n = self.0.len().min(self.1).min(out.len());
            out[..n].copy_from_slice(&self.0[..n]);
            self.0 = &self.0[n..];
            Ok(n)
        }
    }

    fn lines(b: &[u8], n: usize) -> Vec<Option<String>> {
        Lines::new(Parts(b, n)).map(Result::ok).collect()
    }

    #[test]
    fn calls_come_back() {
        let calls = [
            Call::SetPad {
                note: 36,
                color: 11,
            },
            Call::SetButton { cc: 85, color: 1 },
            Call::SendCc {
                ch: 1,
                cc: 2,
                val: 3,
            },
            Call::SendNote {
                ch: 16,
                note: 60,
                vel: 127,
            },
            Call::NoteOff { ch: 16, note: 60 },
            Call::SendClock,
            Call::SendStart,
            Call::SendContinue,
            Call::SendStop,
            Call::Log("\u{fc} \"\n".into()),
            Call::StoreGet,
            Call::StoreSet(r#"{"a":[1,"\u00fc"]}"#.into()),
        ];
        for c in calls {
            let method = c.method().to_owned();
            let text = call(7, &c);
            assert_eq!(text.find('\n'), Some(text.len() - 1));
            let is = FromChild::Call {
                id: 7,
                method,
                call: Ok(c.clone()),
            };
            assert_eq!(parse(&text), Ok(is));
            assert!(!call(0, &c).contains("\"id\""));
        }
    }

    #[test]
    fn a_picture_comes_back() {
        for (name, scene) in crate::scenes::SCENES {
            let mut f = Frame::new();
            scene(&mut f);
            f.hline(1, 2, 3, Rgba::default());
            f.arc(1, 2, 3, f64::NAN, Rgba::default());
            let Ok(FromChild::Answer { id: 9, result }) = parse(&drawn(9, &f)) else {
                panic!("{name}");
            };
            let (back, failed) = picture(result.unwrap().as_deref()).unwrap();
            assert_eq!((back.ops(), failed), (f.ops(), 1), "{name}");
        }
        let mut f = Frame::new();
        f.image(0, 0, push_draw::Canvas::new(1, 1));
        assert!(drawn(1, &f).contains(r#""ops":[],"failed":1"#));
    }

    #[test]
    fn hears_answers_and_what_is_new() {
        let answer = |line: &str| match heard(line) {
            Ok(ToChild::Answer { id: 3, result }) => result.map(|r| document(r.as_deref())),
            other => panic!("{other:?}"),
        };
        assert_eq!(answer(&done(3)), Ok(Ok(None)));
        assert_eq!(answer(&refused(3, "no")), Err("no".into()));
        let doc = stored(3, Some("{ \"a\": 1 }")).unwrap();
        assert_eq!(answer(&doc), Ok(Ok(Some(r#"{"a":1}"#.into()))));
        assert_eq!(answer(&stored(3, Some("null")).unwrap()), Ok(Ok(None)));

        let unknown = |line| matches!(heard(line), Ok(ToChild::Unknown { .. }));
        assert!(unknown(r#"{"id":1,"method":"resize"}"#));
        assert!(unknown(
            r#"{"method":"handle","params":{"kind":"tilt","data":{}}}"#
        ));
        assert!(heard("no JSON").is_err());
        let bare = heard(r#"{"id":1,"method":"init"}"#).unwrap();
        let is = ToChild::Init {
            id: 1,
            device: String::new(),
            theme: Theme::DEFAULT,
            ops: vec![],
        };
        assert_eq!(bare, is);
    }

    #[test]
    fn lines_in_parts_of_any_size() {
        for n in [1, 2, 3, 100] {
            let got = lines(b"a\r\n\n  \n b \n\xe2\x82x\nlast", n);
            let is = ["a", "b", "\u{fffd}\u{fffd}x", "last"].map(|s| Some(s.to_owned()));
            assert_eq!(got, is, "{n}");
        }
        assert!(lines(b"", 1).is_empty());
        assert!(lines(b"\n\n", 1).is_empty());
    }

    #[test]
    fn a_line_has_a_limit() {
        let mut b = vec![b'x'; MAX_LINE];
        b.extend(b"\nnext\n");
        let got = lines(&b, 1 << 20);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].as_ref().unwrap().len(), MAX_LINE);
        b.insert(0, b'x');
        assert_eq!(lines(&b, 1 << 20), [None]);
    }

    #[test]
    fn a_line_without_end_does_not_fill_the_memory() {
        let mut l = Lines::new(io::repeat(b'x'));
        assert!(matches!(l.next(), Some(Err(LineError::TooLong))));
        assert!(l.next().is_none());
        assert_eq!(l.buf.capacity(), 0);
    }
}
