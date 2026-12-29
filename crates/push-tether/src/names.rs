//! Names of MIDI ports. Each system writes them its own way.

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

/// None: not a port of a Push. "Push" alone is not enough, our own ports have it too.
pub fn cable(name: &str) -> Option<Cable> {
    if !name.contains("Ableton Push") {
        return None;
    }
    let name = cut_index(cut_address(name.trim()));
    let found = |unit: &str, role| {
        let unit = unit.trim().to_string();
        Some(Cable { unit, role })
    };
    // macOS and Linux: the Push's own words
    for (word, role) in [
        ("Live Port", Role::Live),
        ("User Port", Role::User),
        ("External Port", Role::External),
    ] {
        if let Some(unit) = name.strip_suffix(word) {
            return found(unit, role);
        }
    }
    // Windows has no words: first port plain, the others wrapped
    if let Some((number, unit)) = unwrap(name) {
        return match number {
            2 => found(unit, Role::User),
            3 => found(unit, Role::External),
            _ => None,
        };
    }
    found(name, Role::Live)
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

/// "MIDIIN2 (Ableton Push 3 MIDI)"
fn unwrap(name: &str) -> Option<(u32, &str)> {
    let rest = name
        .strip_prefix("MIDIIN")
        .or_else(|| name.strip_prefix("MIDIOUT"))?;
    let (n, unit) = rest.strip_suffix(')')?.split_once(" (")?;
    Some((n.parse().ok()?, unit))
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
