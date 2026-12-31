//! MIDI ports for other programs: a synth, Live, or what is plugged into the External port of Push 3.
//! macOS and Linux let us make ports. Windows does not: there we open one that loopMIDI made.

use crate::midi::{connect_in, connect_out, other};
use crate::{MidiError, Named, Pair, Role, cable};
use midir::{MidiInputConnection, MidiOutputConnection};

/// Names of our ports. Without "Ableton Push": else we take them for a Push.
pub const OUT: &str = "PushForward Tethered";
pub const IN: &str = "PushForward Tethered In";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    Ours,
    /// Another program made it, and can take it away.
    Attached,
}

pub struct Out {
    output: MidiOutputConnection,
    name: String,
    made: Made,
}

impl Out {
    /// None: [`OUT`]. On Windows somebody has made it, with loopMIDI or Windows MIDI Services.
    #[cfg(not(windows))]
    pub fn open(name: Option<&str>) -> Result<Out, MidiError> {
        use midir::ext::VirtualOutput;
        let name = name.unwrap_or(OUT);
        let output = midir::MidiOutput::new(crate::midi::CLIENT).map_err(other)?;
        Ok(Out {
            output: output.create_virtual(name).map_err(other)?,
            name: name.into(),
            made: Made::Ours,
        })
    }

    /// None: [`OUT`]. On Windows somebody has made it, with loopMIDI or Windows MIDI Services.
    #[cfg(windows)]
    pub fn open(name: Option<&str>) -> Result<Out, MidiError> {
        Out::attach(&attachable(crate::midi::ports()?.1, name, OUT)?)
    }

    /// The MIDI out socket of Push 3.
    pub fn external(pair: &Pair) -> Result<Out, MidiError> {
        must_be_external(pair)?;
        Out::attach(pair.output.as_ref().ok_or(MidiError::NotFound)?)
    }

    fn attach(port: &Named) -> Result<Out, MidiError> {
        Ok(Out {
            output: connect_out(port)?,
            name: port.name.clone(),
            made: Made::Attached,
        })
    }

    pub fn send(&mut self, bytes: &[u8]) -> Result<(), MidiError> {
        self.output.send(bytes).map_err(other)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn made(&self) -> Made {
        self.made
    }
}

/// What other programs send, as it comes: clock too.
pub struct In {
    _input: MidiInputConnection<()>,
    name: String,
    made: Made,
}

impl In {
    /// None: [`IN`]. On Windows somebody has made it, with loopMIDI or Windows MIDI Services. `on` runs on the thread of the MIDI
    /// system: never wait in it.
    #[cfg(not(windows))]
    pub fn open(
        name: Option<&str>,
        mut on: impl FnMut(&[u8]) + Send + 'static,
    ) -> Result<In, MidiError> {
        use midir::ext::VirtualInput;
        let name = name.unwrap_or(IN);
        let input = midir::MidiInput::new(crate::midi::CLIENT).map_err(other)?;
        let read = move |_: u64, bytes: &[u8], _: &mut ()| on(bytes);
        Ok(In {
            _input: input.create_virtual(name, read, ()).map_err(other)?,
            name: name.into(),
            made: Made::Ours,
        })
    }

    /// None: [`IN`]. On Windows somebody has made it, with loopMIDI or Windows MIDI Services. `on` runs on the thread of the MIDI
    /// system: never wait in it.
    #[cfg(windows)]
    pub fn open(
        name: Option<&str>,
        on: impl FnMut(&[u8]) + Send + 'static,
    ) -> Result<In, MidiError> {
        In::attach(&attachable(crate::midi::ports()?.0, name, IN)?, on)
    }

    /// The MIDI in socket of Push 3.
    pub fn external(pair: &Pair, on: impl FnMut(&[u8]) + Send + 'static) -> Result<In, MidiError> {
        must_be_external(pair)?;
        In::attach(&pair.input, on)
    }

    /// What a control or socket of a Push sends, as it comes in. Only to look at: not for an add-on.
    pub fn listen(pair: &Pair, on: impl FnMut(&[u8]) + Send + 'static) -> Result<In, MidiError> {
        In::attach(&pair.input, on)
    }

    fn attach(port: &Named, on: impl FnMut(&[u8]) + Send + 'static) -> Result<In, MidiError> {
        Ok(In {
            _input: connect_in(port, on)?,
            name: port.name.clone(),
            made: Made::Attached,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn made(&self) -> Made {
        self.made
    }
}

/// The other ports are the Push's own controls: what we send there would come back to us.
fn must_be_external(pair: &Pair) -> Result<(), MidiError> {
    match (pair.ambiguous, pair.role) {
        (true, _) => Err(MidiError::Ambiguous(pair.unit.clone())),
        (false, Role::External) => Ok(()),
        _ => Err(MidiError::NotFound),
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
fn attachable(all: Vec<Named>, name: Option<&str>, ours: &str) -> Result<Named, MidiError> {
    let names: Vec<String> = all.iter().map(|n| n.name.clone()).collect();
    let found = match name {
        Some(name) => pick(&names, name),
        None => pick_ours(&names, ours),
    };
    found.map(|n| all[n].clone()).ok_or_else(|| {
        let name = name.unwrap_or(ours);
        other(format!(
            "no port is called \"{name}\". Make it with loopMIDI or with Windows MIDI Services"
        ))
    })
}

/// The whole name first, then a part. Upper and lower case are the same. Never a Push, and never
/// one at random: the first in the list is mostly the synth of Windows.
#[cfg_attr(not(windows), allow(dead_code))]
fn pick(names: &[String], wanted: &str) -> Option<usize> {
    let wanted = wanted.to_lowercase();
    if wanted.is_empty() {
        return None;
    }
    let find = |fits: &dyn Fn(&str) -> bool| {
        names.iter().position(|n| {
            !n.contains("Ableton Push") && cable(n).is_none() && fits(&n.to_lowercase())
        })
    };
    find(&|n| n == wanted).or_else(|| find(&|n| n.contains(&wanted)))
}

/// Our own names: whole, or one end of a pair, " (A)". Not a part: OUT is a part of IN.
#[cfg_attr(not(windows), allow(dead_code))]
fn pick_ours(names: &[String], ours: &str) -> Option<usize> {
    let ours = ours.to_lowercase();
    let find = |fits: &dyn Fn(&str) -> bool| names.iter().position(|n| fits(&n.to_lowercase()));
    let end = |n: &str| {
        n.strip_prefix(&*ours)
            .is_some_and(|rest| rest.starts_with(" ("))
    };
    find(&|n| n == ours).or_else(|| find(&end))
}

/// `ch` from 1 to 16.
fn message(kind: u8, ch: u8, a: u8, b: u8) -> Result<[u8; 3], MidiError> {
    match ch {
        1..=16 => Ok([kind | (ch - 1), a & 0x7F, b & 0x7F]),
        _ => Err(MidiError::Channel(ch)),
    }
}

/// `ch` from 1 to 16. Velocity 0 ends the note.
pub fn note(ch: u8, note: u8, velocity: u8) -> Result<[u8; 3], MidiError> {
    message(0x90, ch, note, velocity)
}

/// `ch` from 1 to 16.
pub fn note_off(ch: u8, note: u8) -> Result<[u8; 3], MidiError> {
    message(0x80, ch, note, 0)
}

/// `ch` from 1 to 16.
pub fn cc(ch: u8, cc: u8, value: u8) -> Result<[u8; 3], MidiError> {
    message(0xB0, ch, cc, value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_count_from_one() {
        assert_eq!(note(1, 60, 100), Ok([0x90, 60, 100]));
        assert_eq!(note(16, 60, 100), Ok([0x9F, 60, 100]));
        assert_eq!(note_off(2, 60), Ok([0x81, 60, 0]));
        assert_eq!(cc(3, 7, 127), Ok([0xB2, 7, 127]));
        for ch in [0, 17, 255] {
            assert!(note(ch, 60, 1).is_err() && note_off(ch, 60).is_err());
            assert!(cc(ch, 7, 1).is_err());
        }
    }

    #[test]
    fn data_never_looks_like_a_status() {
        assert_eq!(note(1, 200, 255), Ok([0x90, 72, 127]));
    }

    #[test]
    fn attach_takes_what_was_asked_and_never_a_push() {
        let all = [
            "Microsoft GS Wavetable Synth",
            "Ableton Push 3 MIDI",
            "MIDIOUT2 (Ableton Push 3 MIDI)",
            "loopMIDI Port",
            "PushForward Tethered In",
            "PushForward Tethered",
        ];
        let pick = |wanted| pick(&all.map(String::from), wanted);
        assert_eq!(pick("LOOPmidi"), Some(3));
        assert_eq!(pick(IN), Some(4));
        assert_eq!(pick(OUT), Some(5), "the whole name comes first");
        assert_eq!(pick("Push 3"), None);
        assert_eq!(pick("nothing"), None);
        assert_eq!(pick(""), None, "never one at random");
    }

    /// Windows MIDI Services makes pairs: what goes into (A) comes out of (B).
    #[test]
    fn our_names_find_their_own_pair_and_never_the_other_one() {
        let all = [
            "PushForward Tethered In (A)",
            "PushForward Tethered In (B)",
            "PushForward Tethered (A)",
            "PushForward Tethered (B)",
        ];
        let pick = |names: &[&str], ours| {
            let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
            pick_ours(&names, ours)
        };
        assert_eq!(pick(&all, OUT), Some(2));
        assert_eq!(pick(&all, IN), Some(0));
        assert_eq!(pick(&all[..2], OUT), None, "we would hear ourselves");
        assert_eq!(pick(&["Loop", "pushforward tethered"], OUT), Some(1));
    }

    #[test]
    fn external_takes_only_the_external_port() {
        let port = Named {
            name: "Ableton Push 3 Live Port".into(),
            port: 0,
        };
        let live = &crate::pair(std::slice::from_ref(&port), std::slice::from_ref(&port))[0];
        assert!(Out::external(live).is_err());
        assert!(In::external(live, |_| ()).is_err());
    }

    /// Clock too: the Go app lost it in its MIDI library once.
    #[test]
    #[ignore = "needs the MIDI of a Mac or of Linux"]
    #[cfg(not(windows))]
    fn all_messages_arrive_in_order() {
        use std::sync::mpsc::channel;
        use std::time::Duration;
        let name = format!("PushForward Test {}", std::process::id());
        let (send, got) = channel();
        let _input = In::open(Some(&name), move |b| send.send(b.to_vec()).unwrap()).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let outputs = crate::midi::ports().unwrap().1;
        let ours = outputs.iter().find(|n| n.name.contains(&name)).unwrap();
        let mut out = crate::midi::connect_out(ours).unwrap();
        let all = [&[0xFA][..], &[0xF8], &[0x90, 60, 100], &[0xF8], &[0xFC]];
        for bytes in all {
            out.send(bytes).unwrap();
        }
        for want in all {
            assert_eq!(got.recv_timeout(Duration::from_secs(2)).unwrap(), want);
        }
    }

    /// The other way: another program listens to our output.
    #[test]
    #[ignore = "needs the MIDI of a Mac or of Linux"]
    #[cfg(not(windows))]
    fn another_program_hears_our_output() {
        use std::sync::mpsc::channel;
        use std::time::Duration;
        let name = format!("PushForward Test Out {}", std::process::id());
        let mut out = Out::open(Some(&name)).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let inputs = crate::midi::ports().unwrap().0;
        let ours = inputs.iter().find(|n| n.name.contains(&name)).unwrap();
        let (send, got) = channel();
        let _input =
            crate::midi::connect_in(ours, move |b| send.send(b.to_vec()).unwrap()).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        for want in [note(1, 60, 100).unwrap(), note_off(1, 60).unwrap()] {
            out.send(&want).unwrap();
            assert_eq!(got.recv_timeout(Duration::from_secs(2)).unwrap(), want);
        }
    }
}
