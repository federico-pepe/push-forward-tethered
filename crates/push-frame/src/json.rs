//! JSON by the rules of Go's `encoding/json`, which add-ons were written against. serde_json differs:
//! it refuses half a character (Node makes them when it cuts an emoji), names in another case, a name
//! that comes twice, and `1e400` in a field that nobody reads.

use push_draw::Rgba;
use std::fmt::{self, Write};

/// Not JSON, or not of the type we need. Holds the byte where reading stopped.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Bad {
    pub what: &'static str,
    pub at: usize,
}

impl fmt::Display for Bad {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} at byte {}", self.what, self.at)
    }
}

impl std::error::Error for Bad {}

/// Arrays and objects in each other. More is no add-on, and would fill the stack.
const DEPTH: u32 = 200;

/// Reads one value after the other.
pub struct Reader<'a> {
    s: &'a str,
    at: usize,
    depth: u32,
}

/// `read` changes only what the text has: a name that comes twice reads into the same value again.
pub(crate) trait Wire: Default {
    fn read(&mut self, r: &mut Reader) -> Result<(), Bad>;
    /// Err: a number that JSON does not have.
    fn write(&self, out: &mut String) -> fmt::Result;
}

/// The whole of `s` as one value.
pub(crate) fn parse<T: Wire>(s: &str) -> Result<T, Bad> {
    let mut r = Reader { s, at: 0, depth: 0 };
    let mut v = T::default();
    v.read(&mut r)?;
    r.space();
    if r.at < s.len() {
        return r.bad("more after the end");
    }
    Ok(v)
}

/// `s` is one object. `each` gets every name and must read its value, with one of the methods or `skip`.
pub fn object(s: &str, each: impl FnMut(&mut Reader, &str) -> Result<(), Bad>) -> Result<(), Bad> {
    let mut r = Reader { s, at: 0, depth: 0 };
    r.object(each)?;
    r.space();
    if r.at < s.len() {
        return r.bad("more after the end");
    }
    Ok(())
}

/// Same name, in any case. As Go: two letters outside ASCII count as `s` and `k`.
pub fn same(a: &str, b: &str) -> bool {
    let fold = |c: char| match c {
        '\u{17f}' => 's',
        '\u{212a}' => 'k',
        c => c.to_ascii_lowercase(),
    };
    a.chars().map(fold).eq(b.chars().map(fold))
}

impl<'a> Reader<'a> {
    pub fn bad<T>(&self, what: &'static str) -> Result<T, Bad> {
        Err(Bad { what, at: self.at })
    }

    fn peek(&self) -> Option<u8> {
        self.s.as_bytes().get(self.at).copied()
    }

    fn space(&mut self) {
        while let Some(b' ' | b'\t' | b'\r' | b'\n') = self.peek() {
            self.at += 1;
        }
    }

    /// Next byte that is not space.
    fn next(&mut self) -> Option<u8> {
        self.space();
        self.peek()
    }

    fn take(&mut self, c: u8) -> bool {
        let is = self.next() == Some(c);
        self.at += usize::from(is);
        is
    }

    fn word(&mut self, w: &str) -> bool {
        self.space();
        let is = self.s[self.at..].starts_with(w);
        self.at += if is { w.len() } else { 0 };
        is
    }

    /// `null` changes nothing, in each type.
    pub fn null(&mut self) -> bool {
        self.word("null")
    }

    fn open(&mut self, c: u8, what: &'static str) -> Result<(), Bad> {
        if !self.take(c) {
            return self.bad(what);
        }
        self.depth += 1;
        if self.depth > DEPTH {
            return self.bad("too deep");
        }
        Ok(())
    }

    /// `each` must read one value, with `read` or `skip`.
    pub fn object(
        &mut self,
        mut each: impl FnMut(&mut Self, &str) -> Result<(), Bad>,
    ) -> Result<(), Bad> {
        self.open(b'{', "no object")?;
        if !self.take(b'}') {
            loop {
                let name = self.string()?;
                if !self.take(b':') {
                    return self.bad("no ':'");
                }
                each(self, &name)?;
                if self.take(b'}') {
                    break;
                }
                if !self.take(b',') {
                    return self.bad("no ',' or '}'");
                }
            }
        }
        self.depth -= 1;
        Ok(())
    }

    pub fn array(&mut self, mut each: impl FnMut(&mut Self) -> Result<(), Bad>) -> Result<(), Bad> {
        self.open(b'[', "no array")?;
        if !self.take(b']') {
            loop {
                each(self)?;
                if self.take(b']') {
                    break;
                }
                if !self.take(b',') {
                    return self.bad("no ',' or ']'");
                }
            }
        }
        self.depth -= 1;
        Ok(())
    }

    /// Any value. Gives its text.
    pub fn skip(&mut self) -> Result<&'a str, Bad> {
        self.space();
        let from = self.at;
        match self.peek() {
            Some(b'{') => self.object(|r, _| r.skip().map(drop))?,
            Some(b'[') => self.array(|r| r.skip().map(drop))?,
            Some(b'"') => drop(self.string()?),
            _ if self.null() || self.word("true") || self.word("false") => {}
            _ => drop(self.number()?),
        }
        Ok(&self.s[from..self.at])
    }

    /// `true` or `false`. `null` is false.
    pub fn yes(&mut self) -> Result<bool, Bad> {
        let mut yes = false;
        yes.read(self)?;
        Ok(yes)
    }

    fn digits(&mut self) -> Result<(), Bad> {
        let from = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.at += 1;
        }
        if from == self.at {
            return self.bad("no value");
        }
        Ok(())
    }

    pub fn number(&mut self) -> Result<&'a str, Bad> {
        self.space();
        let from = self.at;
        self.at += usize::from(self.peek() == Some(b'-'));
        if self.peek() == Some(b'0') {
            self.at += 1;
        } else {
            self.digits()?;
        }
        if self.peek() == Some(b'.') {
            self.at += 1;
            self.digits()?;
        }
        if let Some(b'e' | b'E') = self.peek() {
            self.at += 1;
            self.at += usize::from(matches!(self.peek(), Some(b'+' | b'-')));
            self.digits()?;
        }
        Ok(&self.s[from..self.at])
    }

    pub fn string(&mut self) -> Result<String, Bad> {
        if !self.take(b'"') {
            return self.bad("no text");
        }
        let mut out = String::new();
        loop {
            let rest = &self.s[self.at..];
            // all three are ASCII: the cut is between two characters
            let Some(n) = rest
                .bytes()
                .position(|c| matches!(c, b'"' | b'\\' | ..0x20))
            else {
                return self.bad("text without end");
            };
            out.push_str(&rest[..n]);
            self.at += n + 1;
            match rest.as_bytes()[n] {
                b'"' => return Ok(out),
                b'\\' => out.push(self.escape()?),
                _ => return self.bad("control character in text"),
            }
        }
    }

    fn escape(&mut self) -> Result<char, Bad> {
        let c = self.peek();
        self.at += usize::from(c.is_some_and(|c| c.is_ascii()));
        Ok(match c {
            Some(c @ (b'"' | b'\\' | b'/')) => c.into(),
            Some(b'b') => '\u{8}',
            Some(b'f') => '\u{c}',
            Some(b'n') => '\n',
            Some(b'r') => '\r',
            Some(b't') => '\t',
            Some(b'u') => {
                let first = self.hex()?;
                let after = self.at;
                if (0xd800..0xdc00).contains(&first) && self.s[after..].starts_with("\\u") {
                    self.at += 2;
                    let second = self.hex()?;
                    if (0xdc00..0xe000).contains(&second) {
                        let c = 0x10000 + ((first - 0xd800) << 10) + (second - 0xdc00);
                        return Ok(char::from_u32(c).unwrap_or('\u{fffd}'));
                    }
                    self.at = after; // not its other half: a character of its own
                }
                char::from_u32(first).unwrap_or('\u{fffd}')
            }
            _ => return self.bad("unknown escape"),
        })
    }

    fn hex(&mut self) -> Result<u32, Bad> {
        let four = self.s.get(self.at..self.at + 4);
        match four.filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit())) {
            Some(h) => {
                self.at += 4;
                Ok(u32::from_str_radix(h, 16).unwrap_or(0xfffd))
            }
            None => self.bad("no four hex digits"),
        }
    }
}

/// The same JSON on one line. Err: it is not JSON.
pub fn one_line(s: &str) -> Result<String, Bad> {
    parse::<Raw>(s)?;
    let mut out = String::with_capacity(s.len());
    let (mut text, mut escape) = (false, false);
    for c in s.chars() {
        match c {
            ' ' | '\t' | '\r' | '\n' if !text => continue,
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c => out.push(c),
        }
        text ^= c == '"' && !escape;
        escape = c == '\\' && !escape;
    }
    Ok(out)
}

/// `s` as a JSON string, with its quotes.
pub fn quoted(s: &str) -> String {
    let mut out = String::new();
    let _ = write_str(s, &mut out); // text takes all
    out
}

pub(crate) fn write_str(s: &str, out: &mut String) -> fmt::Result {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            // Node ends a line at the last two
            ..' ' | '\u{2028}' | '\u{2029}' => write!(out, "\\u{:04x}", u32::from(c))?,
            c => out.push(c),
        }
    }
    out.push('"');
    Ok(())
}

pub(crate) fn write_list<T: Wire>(v: &[T], out: &mut String) -> fmt::Result {
    out.push('[');
    for (i, v) in v.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        v.write(out)?;
    }
    out.push(']');
    Ok(())
}

macro_rules! wire_numbers {
    ($($t:ty, $r:ident => $read:expr;)*) => {$(
        impl Wire for $t {
            fn read(&mut self, $r: &mut Reader) -> Result<(), Bad> {
                if !$r.null() {
                    *self = $read;
                }
                Ok(())
            }
            fn write(&self, out: &mut String) -> fmt::Result {
                write!(out, "{self}")
            }
        }
    )*};
}

/// Whole: `1.0` and `1e2` are not.
fn whole(r: &mut Reader) -> Result<i64, Bad> {
    match r.number()?.parse() {
        Ok(n) => Ok(n),
        Err(_) => r.bad("no whole number"),
    }
}

wire_numbers! {
    i64, r => whole(r)?;
    // Go has 64 bits. Beyond 32 is far off the screen in both
    i32, r => whole(r)?.clamp(i32::MIN.into(), i32::MAX.into()) as i32;
    u8, r => match r.number()?.parse() {
        Ok(n) => n,
        Err(_) => return r.bad("not 0 to 255"),
    };
    bool, r => match r.word("true") {
        true => true,
        false if r.word("false") => false,
        _ => return r.bad("not true or false"),
    };
}

impl Wire for f64 {
    fn read(&mut self, r: &mut Reader) -> Result<(), Bad> {
        if r.null() {
            return Ok(());
        }
        match r.number()?.parse::<f64>() {
            Ok(n) if n.is_finite() => *self = n,
            _ => return r.bad("number too big"),
        }
        Ok(())
    }
    fn write(&self, out: &mut String) -> fmt::Result {
        if !self.is_finite() {
            return Err(fmt::Error);
        }
        write!(out, "{self}")
    }
}

impl Wire for String {
    fn read(&mut self, r: &mut Reader) -> Result<(), Bad> {
        if !r.null() {
            *self = r.string()?;
        }
        Ok(())
    }
    fn write(&self, out: &mut String) -> fmt::Result {
        write_str(self, out)
    }
}

impl<T: Wire> Wire for Vec<T> {
    fn read(&mut self, r: &mut Reader) -> Result<(), Bad> {
        self.clear();
        if r.null() {
            return Ok(());
        }
        r.array(|r| {
            let mut v = T::default();
            v.read(r)?;
            self.push(v);
            Ok(())
        })
    }
    fn write(&self, out: &mut String) -> fmt::Result {
        write_list(self, out)
    }
}

/// The eight buttons. More are ignored, missing ones are empty.
impl<T: Wire> Wire for [T; 8] {
    fn read(&mut self, r: &mut Reader) -> Result<(), Bad> {
        if r.null() {
            return Ok(());
        }
        let mut n = 0;
        r.array(|r| {
            n += 1;
            match self.get_mut(n - 1) {
                Some(v) => v.read(r),
                None => r.skip().map(drop),
            }
        })?;
        self.iter_mut().skip(n).for_each(|v| *v = T::default());
        Ok(())
    }
    fn write(&self, out: &mut String) -> fmt::Result {
        write_list(self, out)
    }
}

/// Text of any value, not looked into. None: not there.
#[derive(Clone, PartialEq, Default, Debug)]
pub(crate) struct Raw(pub Option<String>);

impl Wire for Raw {
    fn read(&mut self, r: &mut Reader) -> Result<(), Bad> {
        self.0 = Some(r.skip()?.to_owned());
        Ok(())
    }
    fn write(&self, out: &mut String) -> fmt::Result {
        out.push_str(self.0.as_deref().unwrap_or("null"));
        Ok(())
    }
}

pub(crate) fn zero<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// A struct and its names on the wire. `omit`: not written when zero.
macro_rules! wire_struct {
    ($(#[$m:meta])* $v:vis struct $s:ident { $($(#[$fm:meta])* $f:ident: $t:ty = $n:literal $($omit:ident)?,)* }) => {
        $(#[$m])*
        #[derive(Clone, PartialEq, Default, Debug)]
        $v struct $s { $($(#[$fm])* pub $f: $t,)* }
        $crate::json::wire_names!($s { $($f = $n $($omit)?,)* });
    };
}

/// The same for a struct that is there already.
macro_rules! wire_names {
    ($s:ident { $($f:ident = $n:literal $($omit:ident)?,)* }) => {
        impl $crate::json::Wire for $s {
            fn read(&mut self, r: &mut $crate::json::Reader) -> Result<(), $crate::json::Bad> {
                if r.null() {
                    return Ok(());
                }
                r.object(|r, name| {
                    $(if $crate::json::same(name, $n) {
                        return $crate::json::Wire::read(&mut self.$f, r);
                    })*
                    r.skip().map(drop)
                })
            }
            fn write(&self, out: &mut String) -> std::fmt::Result {
                out.push('{');
                let start = out.len();
                $(if !$crate::json::wire_names!(@omit self.$f $($omit)?) {
                    if out.len() > start {
                        out.push(',');
                    }
                    out.push_str(concat!("\"", $n, "\":"));
                    $crate::json::Wire::write(&self.$f, out)?;
                })*
                out.push('}');
                Ok(())
            }
        }
    };
    (@omit $s:ident.$f:ident omit) => { $crate::json::zero(&$s.$f) };
    (@omit $s:ident.$f:ident) => { false };
}

pub(crate) use {wire_names, wire_struct};

wire_names!(Rgba {
    r = "R",
    g = "G",
    b = "B",
    a = "A",
});

#[cfg(test)]
mod tests {
    use super::*;

    wire_struct! {
        struct P {
            x: i32 = "x",
            label: String = "Label",
            c: Rgba = "c",
            f: f64 = "f",
        }
    }

    fn p(s: &str) -> Result<P, Bad> {
        parse(s)
    }

    #[test]
    fn names_in_any_case_and_the_last_wins() {
        let is = P {
            x: 1,
            label: "a".into(),
            ..P::default()
        };
        assert_eq!(p(r#"{"X":1,"label":"a"}"#).unwrap(), is);
        assert_eq!(p(r#"{"x":1,"X":2}"#).unwrap().x, 2);
    }

    #[test]
    fn missing_null_and_unknown() {
        assert_eq!(
            p(r#"{"x":null,"new":[1,{"a":1e400}]}"#).unwrap(),
            P::default()
        );
        assert_eq!(p(" null ").unwrap(), P::default());
        // a color in two parts
        let c = p(r#"{"c":{"R":5},"c":{"a":6}}"#).unwrap().c;
        assert_eq!((c.r, c.a), (5, 6));
    }

    #[test]
    fn whole_numbers_only() {
        for bad in [
            r#"{"x":1.0}"#,
            r#"{"x":1e2}"#,
            r#"{"x":"1"}"#,
            r#"{"c":{"R":256}}"#,
            r#"{"x":1e400}"#,
            r#"{"f":1e400}"#,
            r#"{"c":{"R":-0}}"#,
        ] {
            assert!(p(bad).is_err(), "{bad}");
        }
        assert_eq!(p(r#"{"x":9000000000}"#).unwrap().x, i32::MAX);
        assert_eq!(p(r#"{"x":-0,"f":1e-400}"#).unwrap(), P::default());
    }

    #[test]
    fn half_an_emoji_is_one_unknown_character() {
        for (text, is) in [
            (r"a\ud83d", "a\u{fffd}"),
            (r"\ud83d\ude00", "\u{1f600}"),
            (r"\ud83d\ud83d\ude00", "\u{fffd}\u{1f600}"),
            (r"\ud83d\n", "\u{fffd}\n"),
            (r"\\ud83d", r"\ud83d"),
        ] {
            let got = p(&format!(r#"{{"Label":"{text}"}}"#)).unwrap().label;
            assert_eq!(got, is, "{text}");
        }
    }

    #[test]
    fn what_is_no_json() {
        for bad in [
            "",
            " ",
            "{",
            "}",
            "[",
            "{]",
            r#"{"x"}"#,
            r#"{"x":}"#,
            r#"{"x":1,}"#,
            r#"{"x":01}"#,
            r#"{"x":+1}"#,
            r#"{"x":1.}"#,
            r#"{"x":-}"#,
            r#"{"x":1e}"#,
            r#"{"a":nul}"#,
            r#"{"a":nulll}"#,
            r#"{'x':1}"#,
            r#"{"x":1} x"#,
            r#"{"a":[1,]}"#,
            r#"{"a":[1 2]}"#,
            r#"{"a":"\x"}"#,
            r#"{"a":"\u12"}"#,
            r#"{"a":"\u12é"}"#,
            r#"{"a":"\é"}"#,
            r#"{"a":"\"#,
            "{\"a\":\"\t\"}",
            r#"{"a":"b"#,
            r#"{"a":NaN}"#,
            r#"{"a":"\u+123"}"#,
        ] {
            assert!(p(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn deep_is_refused_and_does_not_crash() {
        let deep = |n: usize| format!(r#"{{"a":{}{}}}"#, "[".repeat(n), "]".repeat(n));
        assert!(p(&deep(100)).is_ok());
        assert!(p(&deep(1_000_000)).is_err());
        assert!(p(&r#"{"a":"#.repeat(1_000_000)).is_err());
    }

    #[test]
    fn writes_what_it_reads() {
        let is = P {
            x: -5,
            label: "a\"\\\n\u{1}é\u{1f600}".into(),
            c: Rgba {
                r: 1,
                g: 2,
                b: 3,
                a: 4,
            },
            f: 0.1,
        };
        let mut s = String::new();
        is.write(&mut s).unwrap();
        assert_eq!(p(&s).unwrap(), is);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&s).unwrap()["Label"],
            is.label
        );
        assert!(f64::NAN.write(&mut s).is_err());
    }
}
