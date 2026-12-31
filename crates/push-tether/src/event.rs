//! MIDI bytes of the Push as events.

use crate::{Mode, Model};

/// Channels count from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Column and row from 0, bottom left.
    Pad {
        note: u8,
        col: u8,
        row: u8,
        channel: u8,
        velocity: u8,
        pressed: bool,
    },
    Button {
        cc: u8,
        pressed: bool,
    },
    /// Fast turns give more than 1.
    Encoder {
        cc: u8,
        delta: i32,
    },
    Touch {
        note: u8,
        touched: bool,
    },
    Expression {
        channel: u8,
        kind: Expr,
        value: u16,
    },
    /// The Push says which mode it is in now.
    Mode(Mode),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expr {
    Pressure,
    Slide,
    Bend,
}

/// None: nothing for us, or cut off.
pub fn decode(model: Model, bytes: &[u8]) -> Option<Event> {
    let (&status, data) = bytes.split_first()?;
    // before any mask: Active Sensing comes 37 times a second
    if status >= 0xF0 {
        return Mode::read(bytes).map(Event::Mode);
    }
    let channel = (status & 0x0F) + 1;
    let first = *data.first()?;
    let second = data.get(1).copied();
    let expression = |kind, value| {
        Some(Event::Expression {
            channel,
            kind,
            value,
        })
    };
    // channel before number: 74 is encoder 4 on channel 1, slide on the others
    match status & 0xF0 {
        0x80 | 0x90 => {
            let velocity = second?;
            let on = status & 0xF0 == 0x90 && velocity > 0;
            match first {
                36..=99 => Some(Event::Pad {
                    note: first,
                    col: (first - 36) % 8,
                    row: (first - 36) / 8,
                    channel,
                    velocity,
                    pressed: on,
                }),
                _ if channel == 1 => Some(Event::Touch {
                    note: first,
                    touched: on,
                }),
                _ => None,
            }
        }
        0xB0 if channel > 1 => expression(Expr::Slide, second?.into()),
        0xB0 if model.is_encoder(first) => {
            let value = i32::from(second?);
            let delta = if value < 64 { value } else { value - 128 };
            Some(Event::Encoder { cc: first, delta })
        }
        0xB0 => Some(Event::Button {
            cc: first,
            pressed: second? > 0,
        }),
        // Polyphonic Aftertouch: a setting of the Push, in place of MPE
        0xA0 if (36..=99).contains(&first) => expression(Expr::Pressure, second?.into()),
        0xD0 => expression(Expr::Pressure, first.into()),
        0xE0 if channel > 1 => expression(Expr::Bend, u16::from(first) | u16::from(second?) << 7),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_controls() {
        let d = |b: &[u8]| decode(Model::Push3, b);
        let pad = |note, col, row, channel, velocity, pressed| {
            Some(Event::Pad {
                note,
                col,
                row,
                channel,
                velocity,
                pressed,
            })
        };
        assert_eq!(d(&[0x90, 36, 100]), pad(36, 0, 0, 1, 100, true));
        assert_eq!(d(&[0x95, 99, 0]), pad(99, 7, 7, 6, 0, false));
        assert_eq!(d(&[0x80, 43, 64]), pad(43, 7, 0, 1, 64, false));
        assert_eq!(
            d(&[0xB0, 85, 127]),
            Some(Event::Button {
                cc: 85,
                pressed: true
            })
        );
        assert_eq!(
            d(&[0xB0, 71, 127]),
            Some(Event::Encoder { cc: 71, delta: -1 })
        );
        assert_eq!(
            d(&[0x90, 0, 127]),
            Some(Event::Touch {
                note: 0,
                touched: true
            })
        );
    }

    #[test]
    fn channel_decides_before_the_number() {
        let d = |b: &[u8]| decode(Model::Push3, b);
        let expr = |channel, kind, value| {
            Some(Event::Expression {
                channel,
                kind,
                value,
            })
        };
        assert_eq!(d(&[0xB0, 74, 1]), Some(Event::Encoder { cc: 74, delta: 1 }));
        assert_eq!(d(&[0xB1, 74, 64]), expr(2, Expr::Slide, 64));
        assert_eq!(d(&[0xE1, 0, 64]), expr(2, Expr::Bend, 8192));
        assert_eq!(d(&[0xD0, 50]), expr(1, Expr::Pressure, 50));
    }

    /// From a Push 3 with Polyphonic Aftertouch, 2026-12-31: a pad held firmly.
    #[test]
    fn pressure_of_one_pad_is_pressure() {
        for model in [Model::Push2, Model::Push3] {
            let want = Event::Expression {
                channel: 1,
                kind: Expr::Pressure,
                value: 0x7F,
            };
            assert_eq!(decode(model, &[0xA0, 0x44, 0x7F]), Some(want));
            // not a pad, and cut off
            assert_eq!(decode(model, &[0xA0, 0x0C, 0x7F]), None);
            assert_eq!(decode(model, &[0xA0, 0x44]), None);
        }
    }

    #[test]
    fn controller_15_differs() {
        assert_eq!(
            decode(Model::Push2, &[0xB0, 15, 1]),
            Some(Event::Encoder { cc: 15, delta: 1 })
        );
        assert_eq!(
            decode(Model::Push3, &[0xB0, 15, 127]),
            Some(Event::Button {
                cc: 15,
                pressed: true
            })
        );
    }

    #[test]
    fn mode_is_the_only_sysex_we_read() {
        for mode in [Mode::Live, Mode::User] {
            let event = decode(Model::Push2, &mode.message());
            assert_eq!(event, Some(Event::Mode(mode)));
        }
    }

    #[test]
    fn noise_and_cut_messages_are_nothing() {
        for b in [
            &[0xFE][..],
            &[0xF8],
            &[],
            &[0x90],
            &[0x90, 36],
            &[0xD0],
            &[0xB0, 71],
            &[0xF0, 0, 0x21, 0x1D, 0xF7],
        ] {
            assert_eq!(decode(Model::Push3, b), None, "{b:?}");
        }
    }
}
