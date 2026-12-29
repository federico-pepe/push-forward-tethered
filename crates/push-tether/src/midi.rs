//! The MIDI of the system: its ports, and how to open one.

use crate::cables::group;
use crate::{MidiUnit, Named, pair};
use midir::{MidiIO, MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
use std::fmt;

pub(crate) const CLIENT: &str = "PushForward Tethered";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MidiError {
    NotFound,
    /// More than one Push has this name.
    Ambiguous(String),
    /// Something was plugged in or out since the list was made: make a new one.
    Changed(String),
    /// Channels are 1 to 16.
    Channel(u8),
    Other(String),
}

impl fmt::Display for MidiError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            MidiError::NotFound => write!(f, "no MIDI port of a Push found"),
            MidiError::Ambiguous(unit) => {
                write!(f, "more than one Push has the MIDI name \"{unit}\"")
            }
            MidiError::Changed(name) => write!(f, "MIDI port \"{name}\" is not there any more"),
            MidiError::Channel(ch) => write!(f, "no MIDI channel {ch}: they are 1 to 16"),
            MidiError::Other(why) => write!(f, "MIDI: {why}"),
        }
    }
}

impl std::error::Error for MidiError {}

pub(crate) fn other(e: impl fmt::Display) -> MidiError {
    MidiError::Other(e.to_string())
}

fn names<T: MidiIO>(io: &T) -> Vec<Named> {
    let ports = io.ports();
    let one = |(port, p)| Some((port, io.port_name(p).ok()?));
    let named = ports.iter().enumerate().filter_map(one);
    named.map(|(port, name)| Named { name, port }).collect()
}

/// All inputs and all outputs of this computer, as the system names them.
pub fn ports() -> Result<(Vec<Named>, Vec<Named>), MidiError> {
    let input = MidiInput::new(CLIENT).map_err(other)?;
    let output = MidiOutput::new(CLIENT).map_err(other)?;
    Ok((names(&input), names(&output)))
}

/// All Pushes with their ports.
pub fn units() -> Result<Vec<MidiUnit>, MidiError> {
    let (inputs, outputs) = ports()?;
    Ok(group(pair(&inputs, &outputs)))
}

/// By place, not by name: two Pushes can have one name. The name must still be the one of the list.
fn find<T: MidiIO>(io: &T, port: &Named) -> Result<T::Port, MidiError> {
    let found = io.ports().into_iter().nth(port.port);
    found
        .filter(|p| io.port_name(p).is_ok_and(|n| n == port.name))
        .ok_or_else(|| MidiError::Changed(port.name.clone()))
}

pub(crate) fn connect_out(port: &Named) -> Result<MidiOutputConnection, MidiError> {
    let output = MidiOutput::new(CLIENT).map_err(other)?;
    let port = find(&output, port)?;
    output.connect(&port, "out").map_err(other)
}

/// `on` runs on the thread of the MIDI system: never wait in it.
pub(crate) fn connect_in(
    port: &Named,
    mut on: impl FnMut(&[u8]) + Send + 'static,
) -> Result<MidiInputConnection<()>, MidiError> {
    let input = MidiInput::new(CLIENT).map_err(other)?;
    let port = find(&input, port)?;
    let read = move |_: u64, bytes: &[u8], _: &mut ()| on(bytes);
    input.connect(&port, "in", read, ()).map_err(other)
}
