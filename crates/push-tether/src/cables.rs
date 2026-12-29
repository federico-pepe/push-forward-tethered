//! Which MIDI input and output belong together, and to which Push. Never by a guess: the wrong pair
//! would light one Push while another one is played.

use crate::names::{Place, place};
use crate::{Model, Role};
use std::collections::HashSet;

/// A MIDI port of the system: its name, and its place in the list of inputs or outputs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub name: String,
    pub port: usize,
}

/// An input of a Push and its output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pair {
    pub unit: String,
    pub role: Role,
    pub model: Model,
    pub input: Named,
    /// None: there is none, or it is not clear which.
    pub output: Option<Named>,
    /// Two Pushes have this name. A flash shows which is which.
    pub ambiguous: bool,
}

/// All ports with one name of a Push. Two Pushes with the same name are one here, and their pairs
/// are ambiguous.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MidiUnit {
    pub unit: String,
    pub model: Model,
    pub cables: Vec<Pair>,
}

impl MidiUnit {
    pub fn cable(&self, role: Role) -> Option<&Pair> {
        self.cables.iter().find(|p| p.role == role)
    }
}

/// Ports that are no Push are left out.
pub fn pair(inputs: &[Named], outputs: &[Named]) -> Vec<Pair> {
    let read = |all: &[Named]| -> Vec<(Place, Named)> {
        let one = |n: &Named| Some((place(&n.name)?, n.clone()));
        all.iter().filter_map(one).collect()
    };
    let mut inputs = read(inputs);
    let mut free = read(outputs);
    complete(&mut inputs, &mut free);
    free.sort_by_key(|(place, _)| place.number);

    let mut twice = HashSet::new();
    for side in [&inputs, &free] {
        let mut seen = HashSet::new();
        for (place, _) in side {
            let key = (place.unit.clone(), place.number);
            if !seen.insert(key.clone()) {
                twice.insert(key);
            }
        }
    }
    let unclear = |p: &Place| twice.contains(&(p.unit.clone(), p.number));
    let two_boxes = |p: &Place| twice.iter().any(|(unit, _)| *unit == p.unit);

    let mut pairs: Vec<(Place, Pair)> = Vec::new();
    for (place, input) in inputs {
        let Some(role) = place.role() else { continue };
        let same = free.iter().position(|(_, o)| o.name == input.name);
        let output = same.filter(|_| !unclear(&place)).map(|n| free.remove(n).1);
        let pair = Pair {
            unit: place.unit.clone(),
            role,
            model: Model::from_name(&place.unit),
            input,
            output,
            ambiguous: unclear(&place),
        };
        pairs.push((place, pair));
    }
    // Windows counts inputs and outputs apart: only their order in the unit says what belongs
    // together. Where ports have words, a wrong word is no pair
    let mut open: Vec<_> = pairs
        .iter_mut()
        .filter(|(p, pair)| pair.output.is_none() && !p.words && !two_boxes(p))
        .collect();
    open.sort_by_key(|(place, _)| place.number);
    for (place, pair) in open {
        let next = free.iter().position(|(o, _)| o.unit == place.unit);
        pair.output = next.map(|n| free.remove(n).1);
    }
    pairs.into_iter().map(|(_, pair)| pair).collect()
}

/// Gives a cut name its whole unit, if only one fits.
fn complete(inputs: &mut [(Place, Named)], outputs: &mut [(Place, Named)]) {
    let all = inputs.iter().chain(&*outputs);
    let whole = all.filter(|(p, _)| !p.cut).map(|(p, _)| p.unit.clone());
    let whole: HashSet<String> = whole.collect();
    for (place, _) in inputs.iter_mut().chain(outputs) {
        let mut fits = whole.iter().filter(|w| w.starts_with(&place.unit));
        if let (true, Some(one), None) = (place.cut, fits.next(), fits.next()) {
            place.unit = one.clone();
        }
    }
}

pub(crate) fn group(pairs: Vec<Pair>) -> Vec<MidiUnit> {
    let mut units: Vec<MidiUnit> = Vec::new();
    for pair in pairs {
        match units.iter_mut().find(|u| u.unit == pair.unit) {
            Some(unit) => unit.cables.push(pair),
            None => units.push(MidiUnit {
                unit: pair.unit.clone(),
                model: pair.model,
                cables: vec![pair],
            }),
        }
    }
    units
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(names: &[&str]) -> Vec<Named> {
        let name = |(port, n): (usize, &&str)| Named {
            name: n.to_string(),
            port,
        };
        names.iter().enumerate().map(name).collect()
    }

    /// Role and place of the output, in order of the inputs.
    fn outs(inputs: &[&str], outputs: &[&str]) -> Vec<(Role, Option<usize>)> {
        let pairs = pair(&named(inputs), &named(outputs));
        assert!(pairs.iter().all(|p| !p.ambiguous), "{pairs:?}");
        let out = |p: &Pair| (p.role, p.output.as_ref().map(|o| o.port));
        pairs.iter().map(out).collect()
    }

    const ALL: [(Role, Option<usize>); 3] = [
        (Role::Live, Some(0)),
        (Role::User, Some(1)),
        (Role::External, Some(2)),
    ];

    // seen with midir on 2026-12-29
    #[test]
    fn real_names_of_the_three_systems() {
        let mac = [
            "Ableton Push 3 Live Port",
            "Ableton Push 3 User Port",
            "Ableton Push 3 External Port",
        ];
        assert_eq!(outs(&mac, &mac), ALL);

        let linux = [
            "Midi Through:Midi Through Port-0 14:0",
            "Ableton Push 3:Ableton Push 3 Live Port 28:0",
            "Ableton Push 3:Ableton Push 3 User Port 28:1",
            "Ableton Push 3:Ableton Push 3 External Port 28:2",
        ];
        let after_through = ALL.map(|(role, out)| (role, out.map(|n| n + 1)));
        assert_eq!(outs(&linux, &linux), after_through);

        let windows_in = [
            "Push Tethered App (A)",
            "Loop Test (A)",
            "Ableton Push 3 MIDI",
            "MIDIIN2 (Ableton Push 3 MIDI)",
            "MIDIIN3 (Ableton Push 3 MIDI)",
        ];
        let windows_out = [
            "Microsoft GS Wavetable Synth",
            "Push Tethered App (A)",
            "Loop Test (A)",
            "Ableton Push 3 MIDI",
            "MIDIOUT2 (Ableton Push 3 MIDI)",
            "MIDIOUT3 (Ableton Push 3 MIDI)",
        ];
        let want = ALL.map(|(role, out)| (role, out.map(|n| n + 3)));
        assert_eq!(outs(&windows_in, &windows_out), want);
    }

    // as the Go library named them
    #[test]
    fn numbers_at_the_end_that_differ() {
        let ins = [
            "Ableton Push 3 MIDI 0",
            "MIDIIN2 (Ableton Push 3 MIDI) 1",
            "MIDIIN3 (Ableton Push 3 MIDI) 2",
        ];
        let out = [
            "Ableton Push 3 MIDI 5",
            "MIDIOUT2 (Ableton Push 3 MIDI) 6",
            "MIDIOUT3 (Ableton Push 3 MIDI) 7",
        ];
        assert_eq!(outs(&ins, &out), ALL);
    }

    #[test]
    fn windows_counts_outputs_apart() {
        let ins = [
            "Ableton Push 3 MIDI",
            "MIDIIN2 (Ableton Push 3 MIDI)",
            "MIDIIN3 (Ableton Push 3 MIDI)",
        ];
        let out = [
            "Some Other Synth",
            "MIDIOUT2 (Some Other Synth)",
            "Ableton Push 3 MIDI",
            "MIDIOUT5 (Ableton Push 3 MIDI)",
            "MIDIOUT4 (Ableton Push 3 MIDI)",
        ];
        let want = [
            (Role::Live, Some(2)),
            (Role::User, Some(4)),
            (Role::External, Some(3)),
        ];
        assert_eq!(outs(&ins, &out), want);
    }

    /// Windows keeps 31 characters of a name.
    #[test]
    fn cut_names_belong_to_their_push() {
        let ins = [
            "Ableton Push 3 MIDI",
            "MIDIIN2 (Ableton Push 3 MIDI)",
            "2- Ableton Push 3 MIDI",
            "MIDIIN2 (2- Ableton Push 3 MIDI",
            "MIDIIN3 (2- Ableton Push 3 MIDI",
        ];
        let out = [
            "Ableton Push 3 MIDI",
            "MIDIOUT2 (Ableton Push 3 MIDI)",
            "2- Ableton Push 3 MIDI",
            "MIDIOUT2 (2- Ableton Push 3 MID",
            "MIDIOUT3 (2- Ableton Push 3 MID",
        ];
        let units = group(pair(&named(&ins), &named(&out)));
        let names: Vec<_> = units.iter().map(|u| u.unit.as_str()).collect();
        assert_eq!(names, ["Ableton Push 3 MIDI", "2- Ableton Push 3 MIDI"]);
        let ports = |u: &MidiUnit| -> Vec<_> {
            let port = |p: &Pair| p.output.as_ref().map(|o| o.port);
            u.cables.iter().map(port).collect()
        };
        assert_eq!(ports(&units[0]), [Some(0), Some(1)]);
        assert_eq!(ports(&units[1]), [Some(2), Some(3), Some(4)]);
    }

    #[test]
    fn two_of_one_name_are_never_paired() {
        let two = named(&["Ableton Push 3 Live Port", "Ableton Push 3 Live Port"]);
        for outputs in [&two[..], &two[..1]] {
            let pairs = pair(&two, outputs);
            assert_eq!(pairs.len(), 2);
            let unclear = |p: &Pair| p.ambiguous && p.output.is_none();
            assert!(pairs.iter().all(unclear), "{pairs:?}");
        }
        // one input, two outputs
        let pairs = pair(&two[..1], &two);
        assert!(pairs[0].ambiguous && pairs[0].output.is_none());
    }

    #[test]
    fn a_port_that_is_there_once_is_still_paired() {
        let all = named(&[
            "Ableton Push 3 Live Port",
            "Ableton Push 3 Live Port",
            "Ableton Push 3 User Port",
        ]);
        let pairs = pair(&all, &all);
        assert!(!pairs[2].ambiguous);
        assert_eq!(pairs[2].output.as_ref().unwrap().port, 2);
    }

    /// Two boxes with one name: the order of what is left says nothing.
    #[test]
    fn no_order_among_two_boxes() {
        let ins = named(&[
            "Ableton Push 3 MIDI",
            "Ableton Push 3 MIDI",
            "MIDIIN2 (Ableton Push 3 MIDI)",
        ]);
        let outs = named(&[
            "Ableton Push 3 MIDI",
            "Ableton Push 3 MIDI",
            "MIDIOUT2 (Ableton Push 3 MIDI)",
        ]);
        assert_eq!(pair(&ins, &outs)[2].output, None);
    }

    #[test]
    fn two_that_can_be_told_apart() {
        let all = [
            "Ableton Push 3 (1) Live Port",
            "Ableton Push 3 (2) Live Port",
            "Ableton Push 2 Live Port",
        ];
        let live = |n| (Role::Live, Some(n));
        assert_eq!(outs(&all, &all), [live(0), live(1), live(2)]);
        let units = group(pair(&named(&all), &named(&all)));
        let names: Vec<_> = units.iter().map(|u| (u.unit.as_str(), u.model)).collect();
        let want = [
            ("Ableton Push 3 (1)", Model::Push3),
            ("Ableton Push 3 (2)", Model::Push3),
            ("Ableton Push 2", Model::Push2),
        ];
        assert_eq!(names, want);
    }

    #[test]
    fn no_output_is_no_pair() {
        let pairs = pair(&named(&["Ableton Push 3 Live Port"]), &[]);
        assert!(!pairs[0].ambiguous && pairs[0].output.is_none());
    }
}
