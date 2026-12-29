//! Controls and lights of one Push, over its Live port.

use crate::{Event, Model, Role, cable, decode};
use midir::{MidiIO, MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
use std::fmt;

/// Buttons that can have a light, of Push 2 and Push 3 together. A Push ignores those it lacks.
fn buttons() -> impl Iterator<Item = u8> {
    [3, 9, 15, 65]
        .into_iter()
        .chain(20..=63)
        .chain(80..=83)
        .chain(85..=95)
        .chain(102..=113)
        .chain(116..=119)
}

const CLIENT: &str = "PushForward Tethered";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MidiError {
    NotFound,
    /// More than one port has this name.
    Ambiguous(String),
    Other(String),
}

impl fmt::Display for MidiError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            MidiError::NotFound => write!(f, "no MIDI port of a Push found"),
            MidiError::Ambiguous(unit) => {
                write!(f, "more than one Push has the MIDI name \"{unit}\"")
            }
            MidiError::Other(why) => write!(f, "MIDI: {why}"),
        }
    }
}

impl std::error::Error for MidiError {}

fn other(e: impl fmt::Display) -> MidiError {
    MidiError::Other(e.to_string())
}

fn names<T: MidiIO>(io: &T) -> Vec<String> {
    let ports = io.ports();
    ports.iter().filter_map(|p| io.port_name(p).ok()).collect()
}

/// All inputs and all outputs of this computer, as the system names them.
pub fn port_names() -> Result<(Vec<String>, Vec<String>), MidiError> {
    let input = MidiInput::new(CLIENT).map_err(other)?;
    let output = MidiOutput::new(CLIENT).map_err(other)?;
    Ok((names(&input), names(&output)))
}

/// Pushes with a Live port. Two with the same name are in it twice.
pub fn units() -> Result<Vec<String>, MidiError> {
    let live = |name: &String| cable(name).filter(|c| c.role == Role::Live);
    let (inputs, _) = port_names()?;
    Ok(inputs.iter().filter_map(live).map(|c| c.unit).collect())
}

fn live_port<T: MidiIO>(io: &T, unit: &str) -> Result<T::Port, MidiError> {
    let fits = |port: &T::Port| {
        let name = io.port_name(port).unwrap_or_default();
        cable(&name).is_some_and(|c| c.role == Role::Live && c.unit == unit)
    };
    let mut ports = io.ports().into_iter().filter(fits);
    match (ports.next(), ports.next()) {
        (None, _) => Err(MidiError::NotFound),
        (Some(port), None) => Ok(port),
        _ => Err(MidiError::Ambiguous(unit.to_string())),
    }
}

/// Dropped: all lights go off.
pub struct Surface {
    output: MidiOutputConnection,
    _input: MidiInputConnection<()>,
}

impl Surface {
    /// `on_event` runs on the thread of the MIDI system: never wait in it.
    pub fn open(
        unit: &str,
        mut on_event: impl FnMut(Event) + Send + 'static,
    ) -> Result<Surface, MidiError> {
        let model = if unit.contains("Push 2") {
            Model::Push2
        } else {
            Model::Push3
        };
        let output = MidiOutput::new(CLIENT).map_err(other)?;
        let port = live_port(&output, unit)?;
        let output = output.connect(&port, "lights").map_err(other)?;

        let input = MidiInput::new(CLIENT).map_err(other)?;
        let port = live_port(&input, unit)?;
        let read = move |_: u64, bytes: &[u8], _: &mut ()| {
            if let Some(event) = decode(model, bytes) {
                on_event(event);
            }
        };
        let input = input.connect(&port, "controls", read, ()).map_err(other)?;
        let mut surface = Surface {
            output,
            _input: input,
        };
        surface.clear(); // lights of who was here before
        Ok(surface)
    }

    /// `colour`: number in the Push's palette, 0 is off.
    pub fn pad(&mut self, note: u8, colour: u8) -> Result<(), MidiError> {
        self.output.send(&[0x90, note, colour]).map_err(other)
    }

    /// Same palette as the pads, no brightness.
    pub fn button(&mut self, cc: u8, colour: u8) -> Result<(), MidiError> {
        self.output.send(&[0xB0, cc, colour]).map_err(other)
    }

    /// Pads and all buttons. Push can be gone: no errors.
    pub fn clear(&mut self) {
        for note in 36..=99 {
            let _ = self.pad(note, 0);
        }
        for cc in buttons() {
            let _ = self.button(cc, 0);
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        self.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn darkens_every_button_but_no_encoder() {
        let all: Vec<u8> = buttons().collect();
        for cc in [20, 27, 85, 102, 109] {
            assert!(all.contains(&cc), "{cc}");
        }
        for cc in (70..=79).chain([14]) {
            assert!(!all.contains(&cc), "{cc}");
        }
    }
}
