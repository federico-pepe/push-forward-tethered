//! The add-ons that come with the app. What each one does: `docs/modules.md`. Each is an example for an
//! add-on in Rust too.
#![forbid(unsafe_code)]

mod beatcount;
mod monitor;
mod padpointer;
mod parts;
mod remap;
#[cfg(test)]
#[path = "tests/room.rs"]
mod room;
mod seq;
mod thru;
mod ui_demo;

use push_addon::Addon;

pub struct Module {
    pub id: &'static str,
    pub name: &'static str,
    pub version: &'static str,
    pub description: &'static str,
    pub needs_midi_out: bool,
    pub needs_midi_in: bool,
    make: fn() -> Box<dyn Addon>,
}

/// In the order that a user sees.
pub const ALL: &[Module] = &[
    Module {
        id: "monitor",
        name: "Push MIDI Monitor",
        version: "1.0.0",
        description: "Shows every pad, button and encoder event as it arrives",
        needs_midi_out: false,
        needs_midi_in: false,
        make: || Box::new(monitor::Monitor::default()),
    },
    Module {
        id: "thru",
        name: "MIDI Thru (Test)",
        version: "1.0.0",
        description: "Sends pads, buttons and encoders to other programs as MIDI",
        needs_midi_out: true,
        needs_midi_in: false,
        make: || Box::new(thru::Thru::default()),
    },
    Module {
        id: "remap",
        name: "MIDI Remap (Test)",
        version: "1.0.0",
        description: "As MIDI Thru, but you choose what each control sends",
        needs_midi_out: true,
        needs_midi_in: false,
        make: || Box::new(remap::Remap::default()),
    },
    Module {
        id: "seq",
        name: "Step Sequencer (Test)",
        version: "1.0.0",
        description: "8 steps on the pads, with its own clock or one from outside",
        needs_midi_out: true,
        needs_midi_in: true,
        make: || Box::new(seq::Seq::default()),
    },
    Module {
        id: "beatcount",
        name: "Beat Counter (Clock Test)",
        version: "1.0.0",
        description: "Counts a MIDI clock from outside and shows the beat on the pads",
        needs_midi_out: false,
        needs_midi_in: true,
        make: || Box::new(beatcount::BeatCount::default()),
    },
    Module {
        id: "padpointer",
        name: "Pad Pointer",
        version: "1.0.0",
        description: "The pads move a pointer on the screen, a firm press selects",
        needs_midi_out: false,
        needs_midi_in: false,
        make: || Box::new(padpointer::PadPointer::default()),
    },
    Module {
        id: "ui-demo",
        name: "UI Demo",
        version: "1.0.0",
        description: "Shows what an add-on can draw, moved by the controls",
        needs_midi_out: false,
        needs_midi_in: false,
        make: || Box::new(ui_demo::UiDemo::default()),
    },
];

pub fn find(id: &str) -> Option<&'static Module> {
    ALL.iter().find(|m| m.id == id)
}

impl Module {
    pub fn addon(&self) -> Box<dyn Addon> {
        (self.make)()
    }

    /// Over stdin and stdout, until the app closes it.
    pub fn run(&self) -> std::io::Result<()> {
        push_addon::run(self.addon())
    }
}

#[cfg(test)]
#[path = "tests/all.rs"]
mod tests;
