//! Write an add-on for `push-forward-tethered` in Rust: make an [`Addon`], give it to [`run`].
//! Guide: `docs/add-ons.md`. Never print to stdout, it belongs to the messages. `eprintln!` is fine.
#![forbid(unsafe_code)]

mod run;

pub use push_draw::widgets::{SoftButtonState, Theme};
pub use push_draw::{Rgba, palette};
pub use push_frame::frame::{
    HListView, HeaderCol, Knob, KvRow, ListRow, ListView, SoftButton, State,
};
pub use push_frame::json::{Bad, Reader, object};
pub use push_frame::wire::Call;
pub use push_frame::{Event, Expression, Frame};
pub use push_map::Model;
pub use run::{run, run_on};

use std::collections::BTreeMap;
use std::sync::Arc;

/// What your add-on does. Leave out what you do not need. Never two at the same time.
#[allow(unused_variables)]
pub trait Addon {
    /// Once, with `push.saved` there. Err: the add-on does not start, and Push shows the text.
    fn start(&mut self, push: &mut Push) -> Result<(), String> {
        Ok(())
    }
    fn event(&mut self, push: &mut Push, event: &Event) {}
    /// Many times a second. `frame` is empty.
    fn draw(&mut self, push: &mut Push, frame: &mut Frame) {}
    /// The app refused a call, for example `"send_note"` when the MIDI port is gone. It is logged too.
    fn refused(&mut self, push: &mut Push, method: &str, why: &str) {}
    /// Last chance to save. The lights go off after it by themselves.
    fn close(&mut self, push: &mut Push) {}
}

impl<A: Addon + ?Sized> Addon for Box<A> {
    fn start(&mut self, push: &mut Push) -> Result<(), String> {
        (**self).start(push)
    }
    fn event(&mut self, push: &mut Push, event: &Event) {
        (**self).event(push, event);
    }
    fn draw(&mut self, push: &mut Push, frame: &mut Frame) {
        (**self).draw(push, frame);
    }
    fn refused(&mut self, push: &mut Push, method: &str, why: &str) {
        (**self).refused(push, method, why);
    }
    fn close(&mut self, push: &mut Push) {
        (**self).close(push);
    }
}

/// Takes the calls of an add-on. Must not wait: a clock comes through it.
pub type Out = Arc<dyn Fn(Call) + Send + Sync>;

/// A light that a Push can lose comes back after so many pictures.
const AGAIN: u32 = 30;

/// The Push, as your add-on sees it.
pub struct Push {
    pub device: Model,
    pub theme: Theme,
    /// What [`save`](Push::save) got the last time, as JSON.
    pub saved: Option<String>,
    ops: Vec<String>,
    may_save: bool,
    midi: Midi,
    /// By note.
    pads: BTreeMap<u8, u8>,
    /// By controller.
    buttons: BTreeMap<u8, u8>,
    pictures: u32,
}

impl Push {
    /// `ops`: the operations that the app draws.
    pub fn new(
        device: Model,
        theme: Theme,
        ops: Vec<String>,
        saved: Option<String>,
        out: Out,
    ) -> Push {
        Push {
            device,
            theme,
            saved,
            ops,
            may_save: true,
            midi: Midi(out),
            pads: BTreeMap::new(),
            buttons: BTreeMap::new(),
            pictures: 0,
        }
    }

    /// For a document that is damaged, or not what you expect: a person can still repair the file, so
    /// [`save`](Push::save) does nothing any more.
    pub fn no_document(&mut self, why: &str) {
        self.may_save = false;
        self.log(&format!("nothing is saved in this run: {why}"));
    }

    /// Does the app draw this operation, for example `"knob"`?
    pub fn supports(&self, kind: &str) -> bool {
        self.ops.iter().any(|k| k == kind)
    }

    /// `col` and `row` from the bottom left, 0 to 7. `color`: name or number of the palette, 0 is off.
    /// Only changes go out: set all pads for each picture if you like.
    pub fn pad(&mut self, col: u8, row: u8, color: impl IntoColor) {
        assert!(col < 8 && row < 8, "no pad {col}, {row}");
        let (note, color) = (36 + 8 * row + col, color.color());
        if self.pads.insert(note, color).unwrap_or(0) != color {
            self.midi.send(Call::SetPad { note, color });
        }
    }

    /// `button`: name, for example `"Play"`, or controller. Some buttons are white only: there
    /// `color` is how bright, 0 to 127.
    pub fn button(&mut self, button: impl IntoButton, color: impl IntoColor) {
        let (cc, color) = (button.cc(self.device), color.color());
        if self.buttons.insert(cc, color).unwrap_or(0) != color {
            self.midi.send(Call::SetButton { cc, color });
        }
    }

    /// Turns off all lights of this add-on.
    pub fn dark(&mut self) {
        for (note, color) in &mut self.pads {
            if std::mem::take(color) != 0 {
                self.midi.send(Call::SetPad {
                    note: *note,
                    color: 0,
                });
            }
        }
        for (cc, color) in &mut self.buttons {
            if std::mem::take(color) != 0 {
                self.midi.send(Call::SetButton { cc: *cc, color: 0 });
            }
        }
    }

    /// After each picture.
    pub(crate) fn pictured(&mut self) {
        self.pictures += 1;
        if self.pictures < AGAIN {
            return;
        }
        self.pictures = 0;
        for (&note, &color) in &self.pads {
            self.midi.send(Call::SetPad { note, color });
        }
        for (&cc, &color) in &self.buttons {
            self.midi.send(Call::SetButton { cc, color });
        }
    }

    /// Sends MIDI and log lines, also from another thread.
    pub fn midi(&self) -> Midi {
        self.midi.clone()
    }

    /// Keeps one JSON document, for this add-on and this Push. Err: `doc` is not JSON.
    pub fn save(&mut self, doc: &str) -> Result<(), Bad> {
        let doc = push_frame::json::one_line(doc)?;
        if self.may_save {
            self.midi.send(Call::StoreSet(doc));
        }
        Ok(())
    }

    /// A line for the user, in the terminal.
    pub fn log(&self, text: &str) {
        self.midi.log(text);
    }
}

/// MIDI to other programs. Needs `"needs_midi_out": true` in `manifest.json`. Channels are 1 to 16.
#[derive(Clone)]
pub struct Midi(Out);

impl Midi {
    fn send(&self, call: Call) {
        (self.0)(call);
    }

    pub fn note(&self, ch: u8, note: u8, vel: u8) {
        self.send(Call::SendNote { ch, note, vel });
    }

    pub fn note_off(&self, ch: u8, note: u8) {
        self.send(Call::NoteOff { ch, note });
    }

    pub fn cc(&self, ch: u8, cc: u8, val: u8) {
        self.send(Call::SendCc { ch, cc, val });
    }

    /// One of 24 for each quarter note.
    pub fn clock(&self) {
        self.send(Call::SendClock);
    }

    pub fn start(&self) {
        self.send(Call::SendStart);
    }

    /// Goes on where `stop` was: MIDI Continue.
    pub fn resume(&self) {
        self.send(Call::SendContinue);
    }

    pub fn stop(&self) {
        self.send(Call::SendStop);
    }

    pub fn log(&self, text: &str) {
        self.send(Call::Log(text.into()));
    }
}

/// A color of the palette by number or name. A name that is none panics.
pub trait IntoColor {
    fn color(self) -> u8;
}

impl IntoColor for u8 {
    fn color(self) -> u8 {
        assert!(self < 128, "no color {self}");
        self
    }
}

impl IntoColor for &str {
    fn color(self) -> u8 {
        palette::index(self).unwrap_or_else(|| panic!("no color {self:?}"))
    }
}

/// A button by controller or name. A name that this Push does not have panics.
pub trait IntoButton {
    fn cc(self, device: Model) -> u8;
}

impl IntoButton for u8 {
    fn cc(self, _: Model) -> u8 {
        assert!(self < 128, "no button {self}");
        self
    }
}

impl IntoButton for &str {
    fn cc(self, device: Model) -> u8 {
        device
            .lights()
            .find(|&cc| device.control(cc) == Some(self))
            .unwrap_or_else(|| panic!("{} has no button {self:?}", device.name()))
    }
}

/// A color of the palette for the screen, by number or name.
pub fn rgb(color: impl IntoColor) -> Rgba {
    palette::rgb(color.color())
}
