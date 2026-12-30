//! Names of MIDI ports. Each system writes them its own way.

use crate::Model;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Live,
    User,
    External,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cable {
    /// Same for all ports of one Push. Two Pushes of one model can have the same.
    pub unit: String,
    pub role: Role,
}

/// What a name says, before a role is given to its number.
#[derive(Clone, Debug)]
pub(crate) struct Place {
    pub unit: String,
    /// 1 is Live, 2 User, 3 External. Outputs on Windows can have others.
    pub number: u32,
    /// The name has words for its role: not on Windows.
    pub words: bool,
    /// Windows keeps 31 characters: the end of `unit` can be missing.
    pub cut: bool,
}

impl Place {
    pub fn role(&self) -> Option<Role> {
        match self.number {
            1 => Some(Role::Live),
            2 => Some(Role::User),
            3 => Some(Role::External),
            _ => None,
        }
    }
}

pub fn cable(name: &str) -> Option<Cable> {
    let place = place(name)?;
    let role = place.role()?;
    let unit = place.unit;
    Some(Cable { unit, role })
}

/// None: not a port of a Push. "Push" alone is not enough, our own ports have it too.
pub(crate) fn place(name: &str) -> Option<Place> {
    if !name.contains("Ableton Push") {
        return None;
    }
    let name = cut_index(cut_address(name.trim()));
    let found = |unit: &str, number, words, cut| {
        let unit = unit.trim().to_string();
        Some(Place {
            unit,
            number,
            words,
            cut,
        })
    };
    // macOS and Linux: the Push's own words
    for (word, number) in [("Live Port", 1), ("User Port", 2), ("External Port", 3)] {
        if let Some(unit) = name.strip_suffix(word) {
            return found(unit, number, true, false);
        }
    }
    // Windows has no words: first port plain, the others wrapped
    if name.starts_with("MIDIIN") || name.starts_with("MIDIOUT") {
        // cannot be read: never take it for the Live port
        let (number, unit, cut) = unwrap(name)?;
        return found(unit, number, false, cut);
    }
    found(name, 1, false, false)
}

/// Linux: " 28:0" at the end.
fn cut_address(name: &str) -> &str {
    let Some((head, last)) = name.rsplit_once(' ') else {
        return name;
    };
    match last.split_once(':') {
        Some((client, port)) if number(client) && number(port) => head,
        _ => name,
    }
}

/// Windows: some libraries put " 1" at the end. The 2 in "Ableton Push 2" is no index.
fn cut_index(name: &str) -> &str {
    let Some((head, last)) = name.rsplit_once(' ') else {
        return name;
    };
    let after = head.ends_with("MIDI") || head.ends_with(|c: char| c == ')' || c.is_ascii_digit());
    if number(last) && after { head } else { name }
}

/// "MIDIIN2 (Ableton Push 3 MIDI)". True: cut, the ")" is missing.
fn unwrap(name: &str) -> Option<(u32, &str, bool)> {
    let rest = name
        .strip_prefix("MIDIIN")
        .or_else(|| name.strip_prefix("MIDIOUT"))?;
    let (n, unit) = rest.split_once(" (")?;
    let whole = unit.strip_suffix(')');
    Some((n.parse().ok()?, whole.unwrap_or(unit), whole.is_none()))
}

/// From the name of a MIDI port.
pub(crate) fn model(name: &str) -> Model {
    match name.contains("Push 2") {
        true => Model::Push2,
        false => Model::Push3,
    }
}

fn number(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_names_of_all_systems() {
        for (name, unit, role) in [
            // macOS, seen with midir on 2026-12-29
            ("Ableton Push 3 Live Port", "Ableton Push 3", Role::Live),
            ("Ableton Push 3 User Port", "Ableton Push 3", Role::User),
            (
                "Ableton Push 3 External Port",
                "Ableton Push 3",
                Role::External,
            ),
            // Linux
            (
                "Ableton Push 2:Ableton Push 2 Live Port 28:0",
                "Ableton Push 2:Ableton Push 2",
                Role::Live,
            ),
            (
                "Ableton Push 2:Ableton Push 2 User Port 28:1",
                "Ableton Push 2:Ableton Push 2",
                Role::User,
            ),
            // Linux Mint, seen with midir on 2026-12-29
            (
                "Ableton Push 3:Ableton Push 3 Live Port 28:0",
                "Ableton Push 3:Ableton Push 3",
                Role::Live,
            ),
            (
                "Ableton Push 3:Ableton Push 3 User Port 28:1",
                "Ableton Push 3:Ableton Push 3",
                Role::User,
            ),
            (
                "Ableton Push 3:Ableton Push 3 External Port 28:2",
                "Ableton Push 3:Ableton Push 3",
                Role::External,
            ),
            // Windows, seen with midir on 2026-12-29: no number at the end
            ("Ableton Push 3 MIDI", "Ableton Push 3 MIDI", Role::Live),
            (
                "MIDIIN2 (Ableton Push 3 MIDI)",
                "Ableton Push 3 MIDI",
                Role::User,
            ),
            (
                "MIDIIN3 (Ableton Push 3 MIDI)",
                "Ableton Push 3 MIDI",
                Role::External,
            ),
            (
                "MIDIOUT2 (Ableton Push 3 MIDI)",
                "Ableton Push 3 MIDI",
                Role::User,
            ),
            // Windows, names of other libraries
            ("Ableton Push 3 MIDI 0", "Ableton Push 3 MIDI", Role::Live),
            ("Ableton Push 2", "Ableton Push 2", Role::Live),
            ("Ableton Push 2 0", "Ableton Push 2", Role::Live),
            (
                "MIDIIN2 (Ableton Push 3 MIDI) 1",
                "Ableton Push 3 MIDI",
                Role::User,
            ),
            (
                "MIDIOUT3 (Ableton Push 3 MIDI)",
                "Ableton Push 3 MIDI",
                Role::External,
            ),
        ] {
            let unit = unit.into();
            assert_eq!(cable(name), Some(Cable { unit, role }), "{name}");
        }
    }

    /// Windows keeps 31 characters of a name. "2- " comes before the name of a second device.
    #[test]
    fn a_cut_name_is_never_the_live_port() {
        for (name, role) in [
            ("MIDIIN2 (2- Ableton Push 3 MIDI", Some(Role::User)),
            ("MIDIOUT3 (2- Ableton Push 3 MID", Some(Role::External)),
            ("MIDIIN (Ableton Push 3 MIDI)", None),
            ("MIDIOUTX (Ableton Push 3 MIDI)", None),
        ] {
            assert_eq!(cable(name).map(|c| c.role), role, "{name}");
        }
    }

    #[test]
    fn other_ports_are_not_a_push() {
        for name in [
            "Push Tethered App",
            "Push Tethered App (A)",
            "Midi Through:Midi Through Port-0 14:0",
            "PushForward",
            "IAC Driver Bus 1",
            "",
        ] {
            assert_eq!(cable(name), None, "{name}");
        }
    }
}
