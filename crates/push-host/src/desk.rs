//! Lights and mode of a Push together.

use push_tether::{Act, Keeper, MidiError, Mode, Surface};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const USER_BUTTON: u8 = 59;
/// What Ableton takes for a lit button.
pub const WHITE: u8 = 122;
/// So long the screen says that User Mode is on.
const NOTICE: Duration = Duration::from_secs(3);

/// A line for the user. Must not wait: MIDI and lights go on behind it.
pub type Say = Arc<dyn Fn(String) + Send + Sync>;

/// What a desk needs of a surface, so that a test can stand in.
pub trait Hands: Send {
    fn ask_for(&mut self, mode: Mode) -> Result<(), MidiError>;
    fn pad(&mut self, note: u8, colour: u8) -> Result<(), MidiError>;
    fn button(&mut self, cc: u8, colour: u8) -> Result<(), MidiError>;
    fn clear(&mut self);
    fn hand_over(&mut self);
}

impl Hands for Surface {
    fn ask_for(&mut self, mode: Mode) -> Result<(), MidiError> {
        Surface::ask_for(self, mode)
    }
    fn pad(&mut self, note: u8, colour: u8) -> Result<(), MidiError> {
        Surface::pad(self, note, colour)
    }
    fn button(&mut self, cc: u8, colour: u8) -> Result<(), MidiError> {
        Surface::button(self, cc, colour)
    }
    fn clear(&mut self) {
        Surface::clear(self)
    }
    fn hand_over(&mut self) {
        Surface::hand_over(self)
    }
}

/// Dropped, also in a panic: lights off, then Live Mode back. Who shares it calls [`Desk::leave`].
/// Errors of the surface are not looked at: then the Push is gone, and the screen notices.
pub struct Desk<S: Hands> {
    /// None: left.
    surface: Option<S>,
    keeper: Keeper,
    name: String,
    say: Say,
    /// What is lit, to light it again when Live has painted over it.
    pads: BTreeMap<u8, u8>,
    buttons: BTreeMap<u8, u8>,
    entered: Option<Instant>,
    /// User Mode was given up: light all again when the Push is in Live Mode.
    back: bool,
}

impl<S: Hands> Desk<S> {
    pub fn new(surface: S, name: &str, say: Say) -> Desk<S> {
        Desk {
            surface: Some(surface),
            keeper: Keeper::new(),
            name: name.into(),
            say,
            pads: BTreeMap::new(),
            buttons: BTreeMap::new(),
            entered: None,
            back: false,
        }
    }

    pub fn surface(&self) -> Option<&S> {
        self.surface.as_ref()
    }

    pub fn light_pad(&mut self, note: u8, colour: u8) {
        // more than 7 bits would be another MIDI message
        if let (Some(s), 0..=127, 0..=127) = (&mut self.surface, note, colour) {
            let _ = s.pad(note, colour);
            remember(&mut self.pads, note, colour);
        }
    }

    pub fn light_button(&mut self, cc: u8, colour: u8) {
        if let (Some(s), 0..=127, 0..=127) = (&mut self.surface, cc, colour) {
            let _ = s.button(cc, colour);
            remember(&mut self.buttons, cc, colour);
        }
    }

    /// All lights off, but the one that says User Mode.
    pub fn dark(&mut self) {
        let Some(s) = &mut self.surface else { return };
        // also those that a Push does not have, who knows
        for note in std::mem::take(&mut self.pads).into_keys() {
            let _ = s.pad(note, 0);
        }
        for cc in std::mem::take(&mut self.buttons).into_keys() {
            let _ = s.button(cc, 0);
        }
        s.clear();
        if self.keeper.in_user_mode() {
            let _ = s.button(USER_BUTTON, WHITE);
        }
    }

    /// Off gives Live Mode back. Our lights come again there, but only if they are ours in that mode.
    pub fn keep_user_mode(&mut self, on: bool) {
        if on == self.keeper.is_on() {
            return;
        }
        self.back = self.keeper.in_user_mode();
        if self.back
            && let Some(s) = &mut self.surface
        {
            // the Push keeps the lights of each mode
            s.clear();
        }
        let acts = self.keeper.set_on(on, Instant::now());
        self.act(acts);
    }

    /// On, but the Push may not have said yes.
    pub fn keeps_user_mode(&self) -> bool {
        self.keeper.is_on()
    }

    /// The Push said its mode.
    pub fn take_mode(&mut self, mode: Mode) {
        let acts = self.keeper.seen(mode, Instant::now());
        if acts.is_empty() && mode == Mode::User {
            // the user pressed User beside Live: until now no light of ours went out
            self.light_again();
        }
        if mode == Mode::Live && std::mem::take(&mut self.back) {
            self.light_again();
        }
        self.act(acts);
    }

    /// A few times a second.
    pub fn tick(&mut self) {
        let acts = self.keeper.tick(Instant::now());
        self.act(acts);
    }

    pub fn in_user_mode(&self) -> bool {
        self.keeper.in_user_mode()
    }

    /// User Mode has just begun.
    pub fn notice(&self) -> bool {
        self.entered.is_some_and(|at| at.elapsed() < NOTICE)
    }

    /// Live's colours can still be on it.
    fn light_again(&mut self) {
        let Some(s) = &mut self.surface else { return };
        s.clear();
        for (note, colour) in &self.pads {
            let _ = s.pad(*note, *colour);
        }
        for (cc, colour) in &self.buttons {
            let _ = s.button(*cc, *colour);
        }
    }

    fn act(&mut self, acts: Vec<Act>) {
        for act in acts {
            let Some(s) = &mut self.surface else { return };
            let name = &self.name;
            match act {
                Act::Send(mode) => {
                    let _ = s.ask_for(mode);
                    (self.say)(format!("{name}: asked for {mode:?} Mode"));
                }
                Act::LampOff => _ = s.button(USER_BUTTON, 0),
                Act::Entered => {
                    (self.say)(format!("{name}: in User Mode"));
                    self.entered = Some(Instant::now());
                    self.light_again();
                    if let Some(s) = &mut self.surface {
                        let _ = s.button(USER_BUTTON, WHITE);
                    }
                }
                Act::TooOften => {
                    (self.say)(format!("{name}: another program wants Live Mode, waiting"));
                }
            }
        }
    }

    /// For good: after this nothing lights, whoever still holds it.
    pub fn leave(&mut self) {
        if let Some(s) = &mut self.surface {
            for note in std::mem::take(&mut self.pads).into_keys() {
                let _ = s.pad(note, 0);
            }
            for cc in std::mem::take(&mut self.buttons).into_keys() {
                let _ = s.button(cc, 0);
            }
            s.clear();
        }
        let acts = self.keeper.release();
        if !acts.is_empty() {
            self.act(acts);
            if let Some(s) = &mut self.surface {
                s.hand_over();
            }
            // Live lights again only what changes: it does not know that we were here
            let name = &self.name;
            (self.say)(format!(
                "{name}: if Live's lights stay dark, press User twice"
            ));
        }
        self.surface = None;
    }
}

fn remember(lit: &mut BTreeMap<u8, u8>, number: u8, colour: u8) {
    match colour {
        0 => lit.remove(&number),
        _ => lit.insert(number, colour),
    };
}

impl<S: Hands> Drop for Desk<S> {
    fn drop(&mut self) {
        self.leave();
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, Sender, channel};

    pub struct Tape(pub Sender<String>);

    impl Tape {
        fn say(&mut self, what: String) -> Result<(), MidiError> {
            self.0.send(what).map_err(|_| MidiError::NotFound)
        }
    }

    impl Hands for Tape {
        fn ask_for(&mut self, mode: Mode) -> Result<(), MidiError> {
            self.say(format!("{mode:?} Mode"))
        }
        fn pad(&mut self, note: u8, colour: u8) -> Result<(), MidiError> {
            self.say(format!("pad {note} {colour}"))
        }
        fn button(&mut self, cc: u8, colour: u8) -> Result<(), MidiError> {
            self.say(format!("button {cc} {colour}"))
        }
        fn clear(&mut self) {
            let _ = self.say("clear".into());
        }
        fn hand_over(&mut self) {
            let _ = self.say("hand over".into());
        }
    }

    fn desk() -> (Desk<Tape>, Receiver<String>) {
        let (send, said) = channel();
        (Desk::new(Tape(send), "test", Arc::new(|_| ())), said)
    }

    fn all(said: &Receiver<String>) -> Vec<String> {
        said.try_iter().collect()
    }

    #[test]
    fn on_the_way_out_lights_go_off_then_live_mode_comes_back() {
        let (mut d, said) = desk();
        d.keep_user_mode(true);
        assert_eq!(all(&said), ["User Mode"]);
        drop(d);
        let want = ["clear", "button 59 0", "Live Mode", "hand over"];
        assert_eq!(all(&said), want);
    }

    #[test]
    fn a_panic_gives_live_mode_back_too() {
        let (mut d, said) = desk();
        let gone = std::thread::spawn(move || {
            d.keep_user_mode(true);
            panic!("on purpose");
        });
        assert!(gone.join().is_err());
        assert!(all(&said).iter().any(|s| s == "Live Mode"));
    }

    #[test]
    fn without_user_mode_no_mode_is_sent() {
        let (d, said) = desk();
        drop(d);
        assert_eq!(all(&said), ["clear"]);
    }

    #[test]
    fn lights_come_back_with_user_mode() {
        let (mut d, said) = desk();
        d.keep_user_mode(true);
        d.light_pad(40, 5);
        d.light_pad(41, 6);
        d.light_pad(41, 0);
        d.light_button(85, 7);
        assert!(!d.in_user_mode() && !d.notice());
        all(&said);
        d.take_mode(Mode::User);
        assert_eq!(
            all(&said),
            ["clear", "pad 40 5", "button 85 7", "button 59 122"]
        );
        assert!(d.in_user_mode() && d.notice());
        d.dark();
        assert_eq!(
            all(&said),
            ["pad 40 0", "button 85 0", "clear", "button 59 122"]
        );
        d.take_mode(Mode::User);
        assert_eq!(all(&said), ["clear", "button 59 122"]);
    }

    #[test]
    fn user_mode_off_gives_live_mode_back_and_then_our_lights_come_again() {
        let (mut d, said) = desk();
        d.keep_user_mode(true);
        d.take_mode(Mode::User);
        d.light_pad(40, 5);
        all(&said);
        d.keep_user_mode(false);
        assert_eq!(all(&said), ["clear", "button 59 0", "Live Mode"]);
        assert!(!d.keeps_user_mode() && !d.in_user_mode());
        d.keep_user_mode(false);
        assert!(all(&said).is_empty(), "once");
        d.take_mode(Mode::Live);
        assert_eq!(all(&said), ["clear", "pad 40 5"]);
        d.take_mode(Mode::Live);
        assert!(all(&said).is_empty(), "once");
        d.keep_user_mode(true);
        assert_eq!(all(&said), ["User Mode"]);
    }

    #[test]
    fn off_before_the_push_said_yes_leaves_the_lights() {
        let (mut d, said) = desk();
        d.light_pad(40, 5);
        d.keep_user_mode(true);
        all(&said);
        d.keep_user_mode(false);
        assert_eq!(all(&said), ["button 59 0", "Live Mode"]);
    }

    #[test]
    fn lights_come_when_the_user_changes_to_user_mode() {
        let (mut d, said) = desk();
        d.light_pad(40, 5);
        d.light_button(85, 7);
        all(&said);
        d.take_mode(Mode::User);
        assert_eq!(all(&said), ["clear", "pad 40 5", "button 85 7"]);
        d.take_mode(Mode::Live);
        assert!(all(&said).is_empty());
    }

    #[test]
    fn nothing_after_leaving_and_no_other_midi_message() {
        let (mut d, said) = desk();
        d.light_pad(200, 1);
        d.light_pad(40, 0xC8);
        d.light_button(85, 128);
        assert!(all(&said).is_empty());
        d.leave();
        assert_eq!(all(&said), ["clear"]);
        d.light_pad(40, 5);
        d.dark();
        d.tick();
        drop(d);
        assert!(all(&said).is_empty());
    }
}
