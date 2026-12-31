//! MIDI between add-ons and other programs. A port is made only when an add-on needs it: the whole
//! system sees it.

use crate::child::lock;
use push_frame::wire::Call;
use push_tether::{In, MidiError, Out, cc, note, note_off};
use std::any::Any;
use std::sync::Mutex;

pub trait Port: Send {
    fn send(&mut self, bytes: &[u8]) -> Result<(), MidiError>;
    fn name(&self) -> String;
}

impl Port for Out {
    fn send(&mut self, bytes: &[u8]) -> Result<(), MidiError> {
        Out::send(self, bytes)
    }
    fn name(&self) -> String {
        Out::name(self).into()
    }
}

pub type OpenOut = Box<dyn FnMut() -> Result<Box<dyn Port>, String> + Send>;
/// Gets what comes in. The result holds the port open.
pub type OpenIn = Box<dyn FnMut(Box<dyn FnMut(&[u8]) + Send>) -> Result<Box<dyn Any>, String>>;

/// As it is without a wish of the user.
pub fn our_out(name: Option<String>) -> OpenOut {
    Box::new(move || match Out::open(name.as_deref()) {
        Ok(out) => Ok(Box::new(out)),
        Err(e) => Err(e.to_string()),
    })
}

pub fn our_in(name: Option<String>) -> OpenIn {
    Box::new(move |on| match In::open(name.as_deref(), on) {
        Ok(input) => Ok(Box::new(input)),
        Err(e) => Err(e.to_string()),
    })
}

/// The output, and the notes that sound.
pub struct Sounds(Mutex<Inner>);

struct Inner {
    open: OpenOut,
    /// Err: not tried again with each note.
    port: Option<Result<Box<dyn Port>, String>>,
    /// Channel and note.
    held: [[bool; 128]; 16],
}

impl Sounds {
    pub fn new(open: OpenOut) -> Sounds {
        Sounds(Mutex::new(Inner {
            open,
            port: None,
            held: [[false; 128]; 16],
        }))
    }

    /// Opens it if it is not. Tries again if it did not work before. Gives its name.
    pub fn ready(&self) -> Result<String, String> {
        let mut s = lock(&self.0);
        if matches!(s.port, Some(Err(_))) {
            s.port = None;
        }
        s.port().map(|p| p.name())
    }

    /// Only those that send MIDI.
    pub fn play(&self, call: &Call) -> Result<(), String> {
        let bytes = match *call {
            Call::SendCc { ch, cc: n, val } => cc(ch, n, val),
            Call::SendNote { ch, note: n, vel } => note(ch, n, vel),
            Call::NoteOff { ch, note } => note_off(ch, note),
            Call::SendClock => return self.send(&[0xF8]),
            Call::SendStart => return self.send(&[0xFA]),
            Call::SendContinue => return self.send(&[0xFB]),
            Call::SendStop => return self.send(&[0xFC]),
            _ => return Err("no MIDI".into()),
        };
        self.send(&bytes.map_err(|e| e.to_string())?)
    }

    fn send(&self, bytes: &[u8]) -> Result<(), String> {
        let mut s = lock(&self.0);
        s.port()?.send(bytes).map_err(|e| e.to_string())?;
        if let [status @ 0x80..=0x9F, note, velocity] = *bytes {
            let on = status >= 0x90 && velocity > 0;
            s.held[usize::from(status & 15)][usize::from(note & 127)] = on;
        }
        Ok(())
    }

    /// Ends the notes that an add-on left on.
    pub fn quiet(&self) {
        let mut s = lock(&self.0);
        let held = std::mem::replace(&mut s.held, [[false; 128]; 16]);
        let Some(Ok(port)) = &mut s.port else { return };
        for (channel, notes) in (0u8..).zip(held) {
            for (note, _) in (0u8..).zip(notes).filter(|(_, on)| *on) {
                let _ = port.send(&[0x80 | channel, note, 0]);
            }
        }
    }
}

impl Inner {
    fn port(&mut self) -> Result<&mut Box<dyn Port>, String> {
        let open = &mut self.open;
        self.port
            .get_or_insert_with(open)
            .as_mut()
            .map_err(|why| why.clone())
    }
}

/// As in the Go app: no SysEx and no Active Sensing. Clock and all others.
pub fn for_addons(bytes: &[u8]) -> bool {
    matches!(
        bytes.first(),
        Some(0x80..=0xEF | 0xF1..=0xF6 | 0xF8..=0xFD | 0xFF)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    struct Tape(Arc<Mutex<Vec<Vec<u8>>>>);

    impl Port for Tape {
        fn send(&mut self, bytes: &[u8]) -> Result<(), MidiError> {
            self.0.lock().unwrap().push(bytes.into());
            Ok(())
        }
        fn name(&self) -> String {
            "tape".into()
        }
    }

    #[test]
    fn notes_left_on_end() {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let tape = sent.clone();
        let sounds = Sounds::new(Box::new(move || Ok(Box::new(Tape(tape.clone())))));
        for (ch, note, vel) in [
            (1, 60, 100),
            (16, 61, 1),
            (2, 62, 100),
            (2, 62, 0),
            (3, 63, 9),
        ] {
            sounds.play(&Call::SendNote { ch, note, vel }).unwrap();
        }
        sounds.play(&Call::NoteOff { ch: 3, note: 63 }).unwrap();
        for ch in [0, 17] {
            let note = 60;
            assert!(sounds.play(&Call::SendNote { ch, note, vel: 1 }).is_err());
        }
        assert_eq!(std::mem::take(&mut *sent.lock().unwrap()).len(), 6);
        sounds.quiet();
        sounds.quiet();
        assert_eq!(
            *sent.lock().unwrap(),
            [vec![0x80, 60, 0], vec![0x8F, 61, 0]]
        );
    }

    #[test]
    fn a_port_that_does_not_open_is_not_tried_with_each_note() {
        let tries = Arc::new(AtomicU32::new(0));
        let count = tries.clone();
        let sounds = Sounds::new(Box::new(move || {
            count.fetch_add(1, Ordering::Relaxed);
            Err("no loopMIDI".into())
        }));
        sounds.quiet();
        assert_eq!(tries.load(Ordering::Relaxed), 0);
        for _ in 0..5 {
            assert_eq!(sounds.play(&Call::SendClock), Err("no loopMIDI".into()));
        }
        assert_eq!(tries.load(Ordering::Relaxed), 1);
        assert!(sounds.ready().is_err());
        assert_eq!(tries.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn clock_goes_to_addons_and_active_sensing_does_not() {
        for yes in [&[0xF8][..], &[0xFA], &[0xFC], &[0x90, 60, 1], &[0xF2, 0, 0]] {
            assert!(for_addons(yes), "{yes:X?}");
        }
        for no in [&[0xFE][..], &[0xF0, 1, 0xF7], &[0xF7], &[60, 1], &[]] {
            assert!(!for_addons(no), "{no:X?}");
        }
    }
}
