//! The messages: one JSON object a line, both ways. A line with `method` is a call, one without is an
//! answer. A call without `id` (or with 0) gets no answer.

use crate::event::Event;
use crate::frame::{Frame, KINDS, Op, WireOp};
use crate::json::{Bad, Raw, Wire, one_line, parse as read, wire_struct, write_str};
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
    let call = call(&e.method, e.params.0.as_deref());
    Ok(FromChild::Call {
        id: e.id,
        method: e.method,
        call,
    })
}

fn call(method: &str, params: Option<&str>) -> Result<Call, String> {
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
