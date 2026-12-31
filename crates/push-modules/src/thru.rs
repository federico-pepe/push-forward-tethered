//! Sends the controls to other programs as MIDI. The smallest test of the way out.
//!
//! All notes go to channel 1, also with MPE: easy to follow for whoever listens.

use crate::parts::{GREEN, Log, Rate, button_name, status, title};
use push_addon::{Addon, Event, Frame, Push};
use push_draw::text;
use std::collections::BTreeSet;

const CHANNEL: u8 = 1;
/// The middle, so that the first turn is heard in both directions.
const START: i32 = 64;
const LINES: usize = 6;

pub struct Thru {
    /// Notes that sound.
    held: BTreeSet<u8>,
    encoders: [i32; 8],
    log: Log,
    last: Option<String>,
    sent: u64,
    errors: u64,
    why: String,
    rate: Rate,
}

impl Default for Thru {
    fn default() -> Self {
        Thru {
            held: BTreeSet::new(),
            encoders: [START; 8],
            log: Log::default(),
            last: None,
            sent: 0,
            errors: 0,
            why: String::new(),
            rate: Rate::default(),
        }
    }
}

impl Addon for Thru {
    fn start(&mut self, push: &mut Push) -> Result<(), String> {
        push.log(&format!("sends on MIDI channel {CHANNEL}"));
        Ok(())
    }

    fn event(&mut self, push: &mut Push, event: &Event) {
        let midi = push.midi();
        let line = match event {
            Event::Pad {
                note,
                col,
                row,
                velocity,
                pressed,
                ..
            } => {
                push.pad(*col as u8, *row as u8, if *pressed { GREEN } else { 0 });
                if *pressed {
                    self.held.insert(*note);
                    midi.note(CHANNEL, *note, *velocity);
                    format!("note {note} on  vel {velocity}")
                } else {
                    self.held.remove(note);
                    midi.note_off(CHANNEL, *note);
                    format!("note {note} off")
                }
            }
            Event::Encoder {
                index: index @ 0..8,
                delta,
                ..
            } => {
                let value = &mut self.encoders[*index as usize];
                *value = value.saturating_add(*delta).clamp(0, 127);
                // not Push's own number: this is another control, one with a position
                let cc = *index as u8 + 1;
                midi.cc(CHANNEL, cc, *value as u8);
                format!("cc   {cc} = {value}  (enc {cc})")
            }
            Event::Button { cc, name, pressed } => {
                let value = if *pressed { 127 } else { 0 };
                midi.cc(CHANNEL, *cc, value);
                let name = button_name(*cc, name, "CC unmapped");
                format!("cc   {cc} = {value}  ({name})")
            }
            _ => return,
        };
        self.sent += 1;
        self.log.add(LINES, line.clone());
        self.last = Some(line);
    }

    fn refused(&mut self, _: &mut Push, method: &str, why: &str) {
        self.errors += 1;
        self.why = why.into();
        self.log.add(LINES, format!("ERR  {method}"));
    }

    fn draw(&mut self, push: &mut Push, f: &mut Frame) {
        let t = &push.theme;
        title(f, t, &format!("thru  ->  ch {CHANNEL}"));
        self.rate.draw(f, t, &format!("{} sent", self.sent));

        f.text(10, 34, "ENCODERS -> CC 1-8", t.gray);
        for (i, value) in self.encoders.iter().enumerate() {
            let y = 44 + i as i32 * 12;
            f.text(10, y + 8, &(i + 1).to_string(), t.gray);
            let frac = f64::from(*value) / 127.0;
            f.meter(24, y, 90, 8, frac, t.accent, t.dark_gray);
            f.text(120, y + 8, &format!("{value:3}"), t.white);
        }

        // a note that hangs must be easy to see
        const X: i32 = 170;
        f.text(X, 34, "SOUNDING", t.gray);
        let count = format!("{} note(s)", self.held.len());
        f.text(X, 50, &count, t.white);
        for (i, note) in self.held.iter().enumerate().take(7) {
            let y = 66 + i as i32 * 14;
            if i == 6 {
                f.text(X, y, "...", t.gray);
            } else {
                f.text(X, y, &note.to_string(), t.on_color);
            }
        }
        self.log.draw(f, t, X + 110, "SENT", 44);

        if self.errors > 0 {
            let why = text::truncate(&self.why, 90);
            status(f, &format!("{} send error(s): {why}", self.errors), true);
            return;
        }
        let last = self.last.as_deref();
        let last = last.unwrap_or("press a pad or turn an encoder");
        status(f, &format!("last sent: {last}"), false);
    }

    fn close(&mut self, push: &mut Push) {
        for note in std::mem::take(&mut self.held) {
            push.midi().note_off(CHANNEL, note);
        }
    }
}
