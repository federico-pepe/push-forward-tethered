//! Which screen and which controls are of one Push. Never by a guess.

use push_tether::{MidiUnit, Model, Unit};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pair {
    /// Id of the screen on USB.
    pub screen: String,
    /// Name of the controls on MIDI.
    pub controls: String,
}

/// Two Pushes of one model have the same MIDI names: we cannot say which is which.
pub fn unclear(unit: &MidiUnit) -> bool {
    unit.cables.iter().any(|c| c.ambiguous)
}

/// Only if there is one of each. USB does not tell which MIDI ports belong to it.
pub fn clear(screens: &[Unit], controls: &[MidiUnit]) -> Vec<(Model, Pair)> {
    let one = |model| {
        let mut screens = screens.iter().filter(|u| u.model == model);
        let mut controls = controls.iter().filter(|c| c.model == model);
        let (screen, unit) = (screens.next()?, controls.next()?);
        let only = screens.next().is_none() && controls.next().is_none();
        let pair = Pair {
            screen: screen.id.clone(),
            controls: unit.unit.clone(),
        };
        (only && !unclear(unit)).then_some((model, pair))
    };
    [Model::Push2, Model::Push3]
        .into_iter()
        .filter_map(one)
        .collect()
}
