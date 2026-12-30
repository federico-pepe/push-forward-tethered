//! What an add-on hears. Made from `push_tether::Event` by the app.

use crate::json::{Wire, wire_struct};
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Expression {
    Pressure,
    Slide,
    Bend,
}

/// `name` is empty for a control without one.
#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    /// `col` and `row` from the bottom left, 0 to 7. `channel` 1 to 16: with MPE it changes.
    Pad {
        note: u8,
        col: i32,
        row: i32,
        channel: i32,
        velocity: u8,
        pressed: bool,
    },
    Button {
        cc: u8,
        name: String,
        pressed: bool,
    },
    /// `index`: 0 to 7 above the screen, -1 for the others. `delta` can be more than 1.
    Encoder {
        cc: u8,
        index: i32,
        delta: i32,
        name: String,
    },
    Touch {
        note: u8,
        name: String,
        touched: bool,
    },
    /// MPE, on the channel of the note. Many a second.
    Expression {
        channel: i32,
        kind: Expression,
        value: i32,
    },
    /// From another program, not from Push. As it came.
    ExternalMidi(Vec<u8>),
}

wire_struct! {
    struct Pad {
        note: u8 = "note",
        col: i32 = "col",
        row: i32 = "row",
        channel: i32 = "channel",
        velocity: u8 = "velocity",
        pressed: bool = "pressed",
    }
}
wire_struct! {
    struct Button { cc: u8 = "cc", name: String = "name" omit, pressed: bool = "pressed", }
}
wire_struct! {
    struct Encoder { cc: u8 = "cc", index: i32 = "index", delta: i32 = "delta", name: String = "name" omit, }
}
wire_struct! {
    struct Touch { note: u8 = "note", name: String = "name" omit, touched: bool = "touched", }
}
wire_struct! {
    struct Express { channel: i32 = "channel", kind: String = "kind", value: i32 = "value", }
}
wire_struct! {
    struct External { raw: String = "raw", }
}

impl Event {
    /// The word for it on the wire.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Pad { .. } => "pad",
            Self::Button { .. } => "button",
            Self::Encoder { .. } => "encoder",
            Self::Touch { .. } => "touch",
            Self::Expression { .. } => "expression",
            Self::ExternalMidi(_) => "external_midi",
        }
    }

    pub(crate) fn write(&self, out: &mut String) -> fmt::Result {
        match self.clone() {
            Self::Pad {
                note,
                col,
                row,
                channel,
                velocity,
                pressed,
            } => Pad {
                note,
                col,
                row,
                channel,
                velocity,
                pressed,
            }
            .write(out),
            Self::Button { cc, name, pressed } => Button { cc, name, pressed }.write(out),
            Self::Encoder {
                cc,
                index,
                delta,
                name,
            } => Encoder {
                cc,
                index,
                delta,
                name,
            }
            .write(out),
            Self::Touch {
                note,
                name,
                touched,
            } => Touch {
                note,
                name,
                touched,
            }
            .write(out),
            Self::Expression {
                channel,
                kind,
                value,
            } => {
                let kind = match kind {
                    Expression::Pressure => "pressure",
                    Expression::Slide => "slide",
                    Expression::Bend => "bend",
                };
                Express {
                    channel,
                    kind: kind.into(),
                    value,
                }
                .write(out)
            }
            Self::ExternalMidi(raw) => External { raw: base64(&raw) }.write(out),
        }
    }
}

fn base64(raw: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for three in raw.chunks(3) {
        let n = three.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - three.len()));
        for i in 0..4 {
            let letter = LETTERS[(n >> (18 - 6 * i)) as usize & 63];
            out.push(if i <= three.len() { letter.into() } else { '=' });
        }
    }
    out
}
