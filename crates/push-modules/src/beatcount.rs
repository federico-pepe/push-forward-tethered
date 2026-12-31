//! Counts a MIDI clock from another program. The smallest example with MIDI from outside.

use crate::parts::{WHITE, title};
use push_addon::{Addon, Event, Frame, Push};

const BEATS: usize = 4;
/// In a quarter note, at every tempo.
const CLOCKS: i32 = 24;

/// The top row first, the left pad is the highest bit.
const DIGITS: [[u8; 8]; BEATS] = [
    [
        0b00011000, 0b00111000, 0b00011000, 0b00011000, 0b00011000, 0b00011000, 0b00011000,
        0b01111110,
    ],
    [
        0b00111100, 0b01100110, 0b00000110, 0b00001100, 0b00011000, 0b00110000, 0b01100000,
        0b01111110,
    ],
    [
        0b01111100, 0b00000110, 0b00000110, 0b00111100, 0b00000110, 0b00000110, 0b00000110,
        0b01111100,
    ],
    [
        0b00001100, 0b00011100, 0b00110100, 0b01100100, 0b01111110, 0b00000100, 0b00000100,
        0b00001100,
    ],
];

#[derive(Default)]
pub struct BeatCount {
    /// 0 to 3. None: no clock yet.
    beat: Option<usize>,
    /// Since the beat. -1: after Start, the next clock is the beat itself.
    clocks: i32,
}

impl BeatCount {
    fn show(&mut self, push: &mut Push, beat: usize) {
        self.beat = Some(beat);
        for row in 0..8 {
            for col in 0..8 {
                let on = DIGITS[beat][7 - row] >> (7 - col) & 1 == 1;
                push.pad(col, row as u8, if on { WHITE } else { 0 });
            }
        }
    }
}

impl Addon for BeatCount {
    fn start(&mut self, push: &mut Push) -> Result<(), String> {
        push.log("waits for a MIDI clock: send one from another program to our port");
        Ok(())
    }

    fn event(&mut self, push: &mut Push, event: &Event) {
        let Event::ExternalMidi(bytes) = event else {
            return;
        };
        match (bytes.first(), self.beat) {
            (Some(0xFA), _) => {
                self.clocks = -1;
                self.show(push, 0);
            }
            (Some(0xF8), None) => {
                self.clocks = 0;
                self.show(push, 0);
            }
            (Some(0xF8), Some(beat)) => {
                self.clocks += 1;
                if self.clocks == CLOCKS {
                    self.clocks = 0;
                    self.show(push, (beat + 1) % BEATS);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, push: &mut Push, f: &mut Frame) {
        let t = &push.theme;
        title(f, t, "beat counter");
        match self.beat {
            None => f.text(8, 60, "waiting for an external MIDI clock...", t.gray),
            Some(beat) => f.text(8, 60, &format!("beat {} / {BEATS}", beat + 1), t.white),
        }
    }
}
