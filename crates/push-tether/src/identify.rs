//! Which Push is which: its screen or its pads flash. For two Pushes with the same name.

use crate::midi::{connect_out, other};
use crate::names::place;
use crate::{MidiError, MidiUnit, Named, Role};
use push_draw::{Canvas, Rgba, text};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const BLACK: Rgba = Rgba {
    r: 0,
    g: 0,
    b: 0,
    a: 255,
};

/// One picture of a flash. `phase` goes up twice a second or so: colour and black in turns.
pub fn marker(canvas: &mut Canvas, label: &str, colour: Rgba, phase: u32) {
    let (ground, ink) = match phase % 2 {
        0 => (colour, BLACK),
        _ => (BLACK, colour),
    };
    let (w, h) = (canvas.width() as i32, canvas.height() as i32);
    canvas.fill(0, 0, w, h, ground);
    let label: String = label.chars().filter(|c| (' '..='~').contains(c)).collect();
    let label = text::truncate(label.trim(), 40);
    let x = (w - text::width_scaled(&label, 2)) / 2;
    text::draw_scaled(canvas, x, h / 2 + 8, 2, &label, ink);
}

/// Can the pads behind this output flash? Not the External port: there it would play what is plugged in.
/// `units` come first, because on Windows the number in a name can be wrong.
pub fn can_flash(output: &Named, units: &[MidiUnit]) -> bool {
    let mut pairs = units.iter().flat_map(|u| &u.cables);
    let role = match pairs.find(|p| p.output.as_ref() == Some(output)) {
        Some(pair) => Some(pair.role),
        None => match place(&output.name) {
            Some(place) => place.role(),
            None => return false,
        },
    };
    role != Some(Role::External)
}

/// All pads of the Push behind this output, then dark again. Waits so long, or until `stop`. Needs no
/// input, so it also works where the pairs are not clear. Only the Live port lights, or the User port
/// in User Mode.
pub fn flash_pads(
    output: &Named,
    colour: u8,
    time: Duration,
    stop: &AtomicBool,
) -> Result<(), MidiError> {
    let mut out = connect_out(output)?;
    flash(|bytes| out.send(bytes).map_err(other), colour, time, stop)
}

fn flash(
    mut send: impl FnMut(&[u8]) -> Result<(), MidiError>,
    colour: u8,
    time: Duration,
    stop: &AtomicBool,
) -> Result<(), MidiError> {
    let mut all = |colour| (36..=99).try_for_each(|note| send(&[0x90, note, colour]));
    let lit = all(colour);
    let start = Instant::now();
    while lit.is_ok() && start.elapsed() < time && !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let dark = all(0);
    lit.and(dark)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgba = Rgba {
        r: 200,
        g: 50,
        b: 50,
        a: 255,
    };
    const BLACK: Rgba = Rgba {
        r: 0,
        g: 0,
        b: 0,
        a: 255,
    };

    #[test]
    fn colour_and_black_in_turns_with_a_label_that_shows() {
        for (phase, ground, ink) in [(0, RED, BLACK), (1, BLACK, RED), (2, RED, BLACK)] {
            let mut c = Canvas::new(960, 160);
            marker(&mut c, "A", RED, phase);
            assert_eq!(c.get(2, 2), ground);
            assert!(c.pixels().contains(&ink), "{phase}");
        }
    }

    #[test]
    fn stopped_early_the_pads_are_dark() {
        let mut said = Vec::new();
        let send = |b: &[u8]| {
            said.push(b.to_vec());
            Ok(())
        };
        let start = Instant::now();
        flash(send, 11, Duration::from_secs(60), &AtomicBool::new(true)).unwrap();
        assert!(start.elapsed() < Duration::from_secs(5));
        assert_eq!(said.len(), 128);
        assert!(said[..64].iter().all(|b| b[2] == 11) && said[64..].iter().all(|b| b[2] == 0));
    }

    #[test]
    fn flashes_each_push_but_never_what_is_plugged_in() {
        let named = |all: &[&str]| -> Vec<Named> {
            let one = |(port, n): (usize, &&str)| Named {
                name: n.to_string(),
                port,
            };
            all.iter().enumerate().map(one).collect()
        };
        let ins = named(&[
            "Ableton Push 3 MIDI",
            "MIDIIN2 (Ableton Push 3 MIDI)",
            "MIDIIN3 (Ableton Push 3 MIDI)",
        ]);
        let outs = named(&[
            "Microsoft GS Wavetable Synth",
            "Ableton Push 3 MIDI",
            "MIDIOUT4 (Ableton Push 3 MIDI)",
            "MIDIOUT5 (Ableton Push 3 MIDI)",
        ]);
        let units = crate::cables::group(crate::pair(&ins, &outs));
        let can: Vec<bool> = outs.iter().map(|o| can_flash(o, &units)).collect();
        assert_eq!(can, [false, true, true, false]);
        // pairs not clear: only the name is left
        let mac = named(&["Ableton Push 3 Live Port", "Ableton Push 3 External Port"]);
        assert!(can_flash(&mac[0], &[]) && !can_flash(&mac[1], &[]));
    }

    #[test]
    fn any_label_is_fine() {
        let mut c = Canvas::new(960, 160);
        for label in ["", &"X".repeat(300), "\u{fc}\n\u{0}"] {
            marker(&mut c, label, RED, 0);
            assert_eq!(c.get(2, 80), RED, "runs to the edge");
        }
    }
}
