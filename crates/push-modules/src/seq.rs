//! 8 steps on 8 rows of pads, each row a note. The pattern and the tempo are there after a restart.
//!
//! It has its own clock, which moves with the pictures. As long as a MIDI clock comes from outside,
//! that one moves the steps.

use crate::parts::{GREEN, Log, WHITE, status, title};
use push_addon::{Addon, Bad, Event, Frame, Push, Theme, object};
use push_draw::text;
use push_map::buttons::CC_PLAY;
use std::time::{Duration, Instant};

const CHANNEL: u8 = 1;
/// Of the bottom row: middle C.
const LOWEST: u8 = 60;
const TEMPO: std::ops::RangeInclusive<i32> = 40..=240;
const STEPS_IN_A_BEAT: f64 = 2.0;
/// Of 24 in a beat.
const CLOCKS: i32 = 12;
/// No clock for so long: we go on alone. At 40 BPM one comes each 62 ms.
const GONE: Duration = Duration::from_secs(2);
/// An error stays on the screen for so long.
const ERROR: Duration = Duration::from_secs(5);
const LINES: usize = 5;

/// By row and step.
type Steps = [[bool; 8]; 8];

#[derive(Clone, Copy, PartialEq, Debug)]
struct Pattern {
    bpm: i32,
    steps: Steps,
}

const EMPTY: Pattern = Pattern {
    bpm: 120,
    steps: [[false; 8]; 8],
};

/// Numbers and names as in the Go app.
fn read(doc: &str) -> Result<Pattern, Bad> {
    let mut p = EMPTY;
    object(doc, |r, name| match name.to_ascii_lowercase().as_str() {
        "bpm" => {
            let Ok(bpm) = r.number()?.parse() else {
                return r.bad("no whole number");
            };
            p.bpm = bpm;
            Ok(())
        }
        "steps" => {
            let mut rows = 0;
            r.array(|r| {
                let mut n = 0;
                r.array(|r| {
                    let on = r.yes()?;
                    let Some(step) = p.steps.get_mut(rows).and_then(|row| row.get_mut(n)) else {
                        return r.bad("more than 8 rows or steps");
                    };
                    (*step, n) = (on, n + 1);
                    Ok(())
                })?;
                rows += 1;
                match n {
                    8 => Ok(()),
                    _ => r.bad("a row without 8 steps"),
                }
            })?;
            match rows {
                8 => Ok(()),
                _ => r.bad("not 8 rows"),
            }
        }
        _ => r.skip().map(drop),
    })?;
    if !TEMPO.contains(&p.bpm) {
        p.bpm = EMPTY.bpm;
    }
    Ok(p)
}

fn write(p: &Pattern) -> String {
    let row = |row: &[bool; 8]| format!("[{}]", row.map(|on| on.to_string()).join(","));
    let steps: Vec<String> = p.steps.iter().map(row).collect();
    format!(r#"{{"bpm":{},"steps":[{}]}}"#, p.bpm, steps.join(","))
}

pub struct Seq {
    pattern: Pattern,
    playing: bool,
    step: usize,
    /// The playhead is on `step`. Not while it is stopped, and not before the first step.
    shown: bool,
    /// Notes that we turned on.
    sounding: Vec<u8>,

    /// How much of `step` is over at `last`, by our own clock. 1 is all.
    over: f64,
    last: Option<Instant>,

    /// Clocks from outside since the step began. -1: after Start, the next one is the step itself.
    clocks: i32,
    last_clock: Option<Instant>,
    /// Those clocks move the steps.
    outside: bool,

    log: Log,
    sent: u64,
    error: Option<(String, Instant)>,
}

impl Default for Seq {
    fn default() -> Self {
        Seq {
            pattern: EMPTY,
            playing: false,
            step: 0,
            shown: false,
            sounding: Vec::new(),
            over: 0.0,
            last: None,
            clocks: 0,
            last_clock: None,
            outside: false,
            log: Log::default(),
            sent: 0,
            error: None,
        }
    }
}

impl Seq {
    fn quiet(&mut self, push: &Push) {
        for note in self.sounding.drain(..) {
            push.midi().note_off(CHANNEL, note);
        }
    }

    fn play_step(&mut self, push: &mut Push, step: usize) {
        self.quiet(push);
        (self.step, self.shown) = (step, true);
        for (row, steps) in self.pattern.steps.iter().enumerate() {
            if steps[step] {
                let note = LOWEST + row as u8;
                push.midi().note(CHANNEL, note, 100);
                self.sounding.push(note);
            }
        }
        if !self.sounding.is_empty() {
            self.sent += self.sounding.len() as u64;
            self.log.add(LINES, format!("step {}", step + 1));
        }
        self.light(push);
    }

    fn light(&self, push: &mut Push) {
        for (row, steps) in self.pattern.steps.iter().enumerate() {
            for (col, on) in steps.iter().enumerate() {
                let color = match (self.shown && col == self.step, on) {
                    (true, true) => WHITE,
                    (false, false) => 0,
                    _ => GREEN,
                };
                push.pad(col as u8, row as u8, color);
            }
        }
    }

    fn set_playing(&mut self, push: &mut Push, playing: bool) {
        self.playing = playing;
        push.button(CC_PLAY, if playing { WHITE } else { 0 });
        if !playing {
            self.quiet(push);
            self.shown = false;
            self.light(push);
        }
    }

    fn has_clock(&self, now: Instant) -> bool {
        self.last_clock
            .is_some_and(|at| now.saturating_duration_since(at) < GONE)
    }

    /// Goes to the step that belongs to `now`, by our own clock.
    fn tick(&mut self, push: &mut Push, now: Instant) {
        let before = self.last.replace(now);
        if !self.playing {
            return;
        }
        if self.has_clock(now) {
            self.outside = true;
            return;
        }
        let lost = std::mem::take(&mut self.outside);
        if !self.shown || lost {
            self.over = 0.0;
            let next = if lost && self.shown { self.step + 1 } else { 0 };
            return self.play_step(push, next % 8);
        }
        let time = before.map_or(Duration::ZERO, |b| now.saturating_duration_since(b));
        self.over += time.as_secs_f64() / 60.0 * f64::from(self.pattern.bpm) * STEPS_IN_A_BEAT;
        if self.over >= 1.0 {
            // a late picture leaves steps out, but never gets behind
            let steps = self.over.floor();
            self.over -= steps;
            let step = (self.step + (steps % 8.0) as usize) % 8;
            self.play_step(push, step);
        }
    }

    fn outside(&mut self, push: &mut Push, byte: u8, now: Instant) {
        match byte {
            0xF8 => {
                self.last_clock = Some(now);
                if !self.playing {
                    return;
                }
                self.clocks += 1;
                if self.clocks >= CLOCKS {
                    self.clocks = 0;
                    self.play_step(push, (self.step + 1) % 8);
                }
            }
            0xFA => {
                self.last_clock = Some(now);
                self.clocks = -1;
                self.set_playing(push, true);
                self.play_step(push, 0);
            }
            0xFB => {
                self.last_clock = Some(now);
                self.set_playing(push, true);
            }
            0xFC => {
                self.last_clock = Some(now);
                self.set_playing(push, false);
            }
            _ => {}
        }
    }

    fn save(&self, push: &mut Push) {
        if let Err(e) = push.save(&write(&self.pattern)) {
            push.log(&format!("not saved: {e}"));
        }
    }

    fn draw_at(&mut self, push: &mut Push, f: &mut Frame, now: Instant) {
        self.tick(push, now);
        let t: &Theme = &push.theme;
        let state = if self.playing { "playing" } else { "stopped" };
        let clock = match self.has_clock(now) {
            true => "EXT CLOCK",
            false => "internal",
        };
        let bpm = self.pattern.bpm;
        title(f, t, &format!("seq  BPM {bpm}  [{state}]  {clock}"));

        const CELL: i32 = 12;
        let color = |(col, on): (usize, &bool)| match (self.shown && col == self.step, on) {
            (true, true) => t.on_color,
            (true, false) => t.select,
            (false, true) => t.accent,
            (false, false) => t.dark_gray,
        };
        let row = |steps: &[bool; 8]| steps.iter().enumerate().map(color).collect();
        let colors: Vec<Vec<_>> = self.pattern.steps.iter().map(row).collect();
        f.pad_grid(10, 28, CELL, &colors);
        self.log.draw(f, t, 10 + 8 * CELL + 24, "EVENTS", 40);

        let recent = |at: &Instant| now.saturating_duration_since(*at) < ERROR;
        match &self.error {
            Some((why, at)) if recent(at) => {
                let why = text::truncate(why, 90);
                status(f, &format!("send error: {why}"), true);
            }
            _ if self.sent > 0 => status(f, &format!("{} notes sent", self.sent), false),
            _ => status(f, "press a pad to toggle a step", false),
        }
    }
}

impl Addon for Seq {
    fn start(&mut self, push: &mut Push) -> Result<(), String> {
        match push.saved.as_deref().map(read) {
            Some(Ok(pattern)) => self.pattern = pattern,
            Some(Err(why)) => push.no_document(&format!("its settings are no pattern: {why}")),
            None => {}
        }
        self.set_playing(push, true);
        self.light(push);
        Ok(())
    }

    fn event(&mut self, push: &mut Push, event: &Event) {
        let now = Instant::now();
        match event {
            Event::Pad {
                col: col @ 0..8,
                row: row @ 0..8,
                pressed: true,
                ..
            } => {
                let step = &mut self.pattern.steps[*row as usize][*col as usize];
                *step = !*step;
                self.light(push);
                self.save(push);
            }
            Event::Button {
                cc: CC_PLAY,
                pressed: true,
                ..
            } => self.set_playing(push, !self.playing),
            Event::Encoder {
                index: 0, delta, ..
            } => {
                let bpm = self.pattern.bpm.saturating_add(*delta);
                let bpm = bpm.clamp(*TEMPO.start(), *TEMPO.end());
                if bpm != self.pattern.bpm {
                    // the time until now has the old tempo
                    self.tick(push, now);
                    self.pattern.bpm = bpm;
                    self.save(push);
                }
            }
            Event::ExternalMidi(bytes) => {
                if let Some(byte) = bytes.first() {
                    self.outside(push, *byte, now);
                }
            }
            _ => {}
        }
    }

    fn refused(&mut self, _: &mut Push, method: &str, why: &str) {
        if method != "store_set" {
            self.error = Some((why.into(), Instant::now()));
            self.log.add(LINES, format!("ERR  {method}"));
        }
    }

    fn draw(&mut self, push: &mut Push, f: &mut Frame) {
        self.draw_at(push, f, Instant::now());
    }

    fn close(&mut self, push: &mut Push) {
        self.quiet(push);
    }
}

#[cfg(test)]
#[path = "tests/seq.rs"]
mod tests;
