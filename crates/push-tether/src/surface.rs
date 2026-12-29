//! Controls and lights of one Push, over its Live and its User port.
//!
//! Pads come only on the port of the mode, and only that port lights. For buttons, encoders and touch
//! our notes differ: on both ports (2026-08-20), or on the one of the mode (2026-10-07). So we take
//! them from the one of the mode: right in both cases. The mode is read from what the Push says,
//! never from what we asked.

use crate::midi::{connect_in, connect_out, other};
use crate::{Event, MidiError, MidiUnit, Mode, Model, Role, decode};
use midir::{MidiInputConnection, MidiOutputConnection};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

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

/// Whose are the lights in Live Mode? In User Mode the User port is ours in any case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lights {
    Ours,
    /// Another program has the screen, mostly Live. Then we send none, not even "off".
    NotOurs,
}

trait Wire: Send {
    fn send(&mut self, bytes: &[u8]) -> Result<(), MidiError>;
}

impl Wire for MidiOutputConnection {
    fn send(&mut self, bytes: &[u8]) -> Result<(), MidiError> {
        MidiOutputConnection::send(self, bytes).map_err(other)
    }
}

fn send(port: Option<&mut Box<dyn Wire>>, bytes: &[u8]) -> Result<(), MidiError> {
    port.ok_or(MidiError::NotFound)?.send(bytes)
}

/// The mode, for the threads of both inputs and for the lights.
#[derive(Clone, Default)]
struct Now(Arc<AtomicBool>);

impl Now {
    fn get(&self) -> Mode {
        match self.0.load(Ordering::Relaxed) {
            true => Mode::User,
            false => Mode::Live,
        }
    }

    fn set(&self, mode: Mode) {
        self.0.store(mode == Mode::User, Ordering::Relaxed);
    }
}

/// So that nothing comes twice. `lead`: the port that tells the mode, the Push says it on both.
fn passes(from: Role, lead: Role, mode: Mode, event: &Event) -> bool {
    let of_the_mode = match mode {
        Mode::Live => Role::Live,
        Mode::User => Role::User,
    };
    match event {
        Event::Pad { .. } => true,
        Event::Mode(_) => from == lead,
        _ => from == of_the_mode,
    }
}

/// A pad tells it too: the Push says its mode only when that changes, not when we come.
fn mode_after(from: Role, event: &Event) -> Option<Mode> {
    match (event, from) {
        (Event::Mode(mode), _) => Some(*mode),
        (Event::Pad { .. }, Role::Live) => Some(Mode::Live),
        (Event::Pad { .. }, Role::User) => Some(Mode::User),
        _ => None,
    }
}

/// One message of the Push, for the thread of an input.
fn hear(from: Role, lead: Role, model: Model, mode: &Now, bytes: &[u8]) -> Option<Event> {
    let event = decode(model, bytes)?;
    if let Some(now) = mode_after(from, &event) {
        mode.set(now);
    }
    passes(from, lead, mode.get(), &event).then_some(event)
}

/// On Windows, Live can hold the Live port alone. With a User port we go on without it.
fn or_without<T>(live: Result<T, MidiError>, user: bool) -> Result<Option<T>, MidiError> {
    match live {
        Ok(port) => Ok(Some(port)),
        Err(MidiError::Other(_)) if user => Ok(None),
        Err(e) => Err(e),
    }
}

/// Dropped: our lights go off.
pub struct Surface {
    // first: no event after the end
    _inputs: Vec<MidiInputConnection<()>>,
    model: Model,
    /// None: another program holds it.
    live: Option<Box<dyn Wire>>,
    user: Option<Box<dyn Wire>>,
    lights: Lights,
    mode: Now,
    /// Handed over.
    over: bool,
}

impl Surface {
    /// `on_event` runs on the threads of the MIDI system: never wait in it.
    pub fn open(
        unit: &MidiUnit,
        lights: Lights,
        on_event: impl FnMut(Event) + Send + 'static,
    ) -> Result<Surface, MidiError> {
        if unit.cables.iter().any(|p| p.ambiguous) {
            return Err(MidiError::Ambiguous(unit.unit.clone()));
        }
        let output = |role| unit.cable(role).and_then(|p| p.output.as_ref());
        let live = connect_out(output(Role::Live).ok_or(MidiError::NotFound)?);
        let live = or_without(live, output(Role::User).is_some())?;
        let live = live.map(|port| Box::new(port) as Box<dyn Wire>);
        let user: Option<Box<dyn Wire>> = match output(Role::User) {
            Some(port) => Some(Box::new(connect_out(port)?)),
            None => None,
        };
        let mut surface = Surface::over(unit.model, live, user, lights);
        let on_event = Arc::new(Mutex::new(on_event));
        let mut lead = Role::Live;
        for role in [Role::Live, Role::User] {
            let Some(pair) = unit.cable(role) else {
                continue;
            };
            let (model, mode, on_event) = (unit.model, surface.mode.clone(), on_event.clone());
            let read = move |bytes: &[u8]| {
                if let Some(event) = hear(role, lead, model, &mode, bytes) {
                    let mut on = on_event.lock().unwrap_or_else(|e| e.into_inner());
                    on(event);
                }
            };
            let other = role == Role::Live && unit.cable(Role::User).is_some();
            match or_without(connect_in(&pair.input, read), other)? {
                Some(input) => surface._inputs.push(input),
                None => lead = Role::User,
            }
        }
        surface.clear(); // lights of who was here before
        Ok(surface)
    }

    fn over(
        model: Model,
        live: Option<Box<dyn Wire>>,
        user: Option<Box<dyn Wire>>,
        lights: Lights,
    ) -> Surface {
        // who holds the port has the lights
        let lights = match live {
            Some(_) => lights,
            None => Lights::NotOurs,
        };
        Surface {
            _inputs: Vec::new(),
            model,
            live,
            user,
            lights,
            mode: Now::default(),
            over: false,
        }
    }

    pub fn model(&self) -> Model {
        self.model
    }

    /// As the Push said it last. Before it has said anything: Live.
    pub fn mode(&self) -> Mode {
        self.mode.get()
    }

    /// False: another program holds the Live port. Then only User Mode works.
    pub fn has_live(&self) -> bool {
        self.live.is_some()
    }

    /// No light from now on, in no mode: they are of the next program.
    pub fn hand_over(&mut self) {
        self.over = true;
    }

    /// The Push answers with [`Event::Mode`]. This is no light, so it is sent in any case.
    pub fn ask_for(&mut self, mode: Mode) -> Result<(), MidiError> {
        send(self.live.as_mut().or(self.user.as_mut()), &mode.message())
    }

    /// `colour`: number in the Push's palette, 0 is off.
    pub fn pad(&mut self, note: u8, colour: u8) -> Result<(), MidiError> {
        self.light(&[0x90, note, colour])
    }

    /// Same palette as the pads, no brightness.
    pub fn button(&mut self, cc: u8, colour: u8) -> Result<(), MidiError> {
        self.light(&[0xB0, cc, colour])
    }

    /// Lights that are not ours are left alone: no error.
    fn light(&mut self, bytes: &[u8]) -> Result<(), MidiError> {
        if self.over {
            return Ok(());
        }
        match (self.mode.get(), self.lights) {
            (Mode::User, _) => send(self.user.as_mut(), bytes),
            (Mode::Live, Lights::Ours) => send(self.live.as_mut(), bytes),
            (Mode::Live, Lights::NotOurs) => Ok(()),
        }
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
    use std::sync::mpsc::{Receiver, Sender, channel};

    struct Tape(&'static str, Sender<(&'static str, Vec<u8>)>);

    impl Wire for Tape {
        fn send(&mut self, bytes: &[u8]) -> Result<(), MidiError> {
            self.1.send((self.0, bytes.to_vec())).map_err(other)
        }
    }

    type Said = Receiver<(&'static str, Vec<u8>)>;

    fn taped(lights: Lights) -> (Surface, Said) {
        let (send, said) = channel();
        let live = Box::new(Tape("live", send.clone()));
        let user = Box::new(Tape("user", send));
        (
            Surface::over(Model::Push3, Some(live), Some(user), lights),
            said,
        )
    }

    fn pad() -> Event {
        decode(Model::Push3, &[0x91, 36, 100]).unwrap()
    }

    /// What comes out when the Push sends these, in order.
    fn heard(lead: Role, sent: &[(Role, &[u8])]) -> Vec<Event> {
        let mode = Now::default();
        let one = |(from, bytes): &(Role, &[u8])| hear(*from, lead, Model::Push3, &mode, bytes);
        sent.iter().filter_map(one).collect()
    }

    /// Our two notes about buttons in User Mode differ. Each press comes once in both cases.
    #[test]
    fn a_button_comes_once_on_one_port_or_on_both() {
        let (live, user) = (Role::Live, Role::User);
        let press: &[u8] = &[0xB0, 85, 127];
        let (to_user, to_live) = (Mode::User.message(), Mode::Live.message());
        let button = decode(Model::Push3, press).unwrap();
        let want = [
            button,
            Event::Mode(Mode::User),
            button,
            Event::Mode(Mode::Live),
            button,
        ];
        let both = [
            (live, press),
            (user, press),
            (live, &to_user),
            (user, &to_user),
            (live, press),
            (user, press),
            (live, &to_live),
            (user, &to_live),
            (live, press),
            (user, press),
        ];
        assert_eq!(heard(live, &both), want);
        let one = [
            (live, press),
            (live, &to_user),
            (user, &to_user),
            (user, press),
            (live, &to_live),
            (user, &to_live),
            (live, press),
        ];
        assert_eq!(heard(live, &one), want);
    }

    #[test]
    fn pads_come_from_both_and_expression_from_the_port_of_the_mode() {
        let (live, user) = (Role::Live, Role::User);
        let slide = decode(Model::Push3, &[0xB1, 74, 64]).unwrap();
        // the Push sends pads on one port only: the port tells the mode
        assert!(passes(live, live, Mode::User, &pad()) && passes(user, live, Mode::Live, &pad()));
        for (mode, of_it, not) in [(Mode::Live, live, user), (Mode::User, user, live)] {
            assert!(passes(of_it, live, mode, &slide) && !passes(not, live, mode, &slide));
        }
    }

    /// Windows: Live holds the Live port alone.
    #[test]
    fn without_the_live_port_user_mode_still_works() {
        let (send, said) = channel();
        let user = Box::new(Tape("user", send));
        let mut s = Surface::over(Model::Push3, None, Some(user), Lights::Ours);
        assert!(!s.has_live());
        s.pad(36, 11).unwrap(); // Live's lights
        s.ask_for(Mode::User).unwrap();
        s.mode.set(Mode::User);
        s.pad(36, 11).unwrap();
        let all: Vec<_> = said.try_iter().collect();
        let want = [
            ("user", Mode::User.message().to_vec()),
            ("user", vec![0x90, 36, 11]),
        ];
        assert_eq!(all, want);

        let to_user = Mode::User.message();
        let sent: [(Role, &[u8]); 2] = [(Role::User, &to_user), (Role::User, &[0xB0, 85, 127])];
        assert_eq!(heard(Role::User, &sent).len(), 2);
    }

    #[test]
    fn only_a_held_port_is_left_out() {
        let held = || Err::<(), _>(other("in use"));
        assert_eq!(or_without(held(), true), Ok(None));
        assert!(or_without(held(), false).is_err());
        assert!(or_without(Err::<(), _>(MidiError::NotFound), true).is_err());
        assert!(or_without(Err::<(), _>(MidiError::Changed("x".into())), true).is_err());
    }

    #[test]
    fn the_mode_follows_what_the_push_says_and_where_pads_come_from() {
        assert_eq!(
            mode_after(Role::Live, &Event::Mode(Mode::User)),
            Some(Mode::User)
        );
        assert_eq!(
            mode_after(Role::User, &Event::Mode(Mode::Live)),
            Some(Mode::Live)
        );
        assert_eq!(mode_after(Role::User, &pad()), Some(Mode::User));
        assert_eq!(mode_after(Role::Live, &pad()), Some(Mode::Live));
        let button = decode(Model::Push3, &[0xB0, 85, 127]).unwrap();
        assert_eq!(mode_after(Role::User, &button), None);
    }

    /// Live has the screen, so the lights are Live's: not one byte, also not "off" at the end.
    #[test]
    fn not_ours_means_silent() {
        let (mut s, said) = taped(Lights::NotOurs);
        s.pad(36, 11).unwrap();
        s.button(85, 122).unwrap();
        s.clear();
        drop(s);
        assert_eq!(said.iter().count(), 0);
    }

    #[test]
    fn in_user_mode_the_user_port_lights_also_beside_live() {
        let (mut s, said) = taped(Lights::NotOurs);
        s.mode.set(Mode::User);
        s.pad(36, 11).unwrap();
        s.button(85, 122).unwrap();
        let all: Vec<_> = said.try_iter().collect();
        let want = [("user", vec![0x90, 36, 11]), ("user", vec![0xB0, 85, 122])];
        assert_eq!(all, want);
        s.mode.set(Mode::Live);
        drop(s);
        assert_eq!(said.iter().count(), 0);
    }

    /// The Push answers a mode only later: until then we still think it is in User Mode.
    #[test]
    fn after_the_hand_over_no_light_is_sent() {
        let (mut s, said) = taped(Lights::Ours);
        s.mode.set(Mode::User);
        s.ask_for(Mode::Live).unwrap();
        s.hand_over();
        s.pad(36, 11).unwrap();
        drop(s);
        assert_eq!(said.iter().count(), 1, "only the mode");
    }

    #[test]
    fn ours_go_dark_at_the_end() {
        let (mut s, said) = taped(Lights::Ours);
        s.pad(36, 11).unwrap();
        drop(s);
        let all: Vec<_> = said.iter().collect();
        assert!(all.iter().all(|(port, _)| *port == "live"));
        let dark = |status| {
            all.iter()
                .filter(move |(_, b)| b[0] == status && b[2] == 0)
                .count()
        };
        assert_eq!(dark(0x90), 64);
        assert_eq!(dark(0xB0), buttons().count());
    }

    #[test]
    fn asking_for_a_mode_is_no_light() {
        let (mut s, said) = taped(Lights::NotOurs);
        s.ask_for(Mode::User).unwrap();
        let want = ("live", Mode::User.message().to_vec());
        assert_eq!(said.try_iter().collect::<Vec<_>>(), [want]);
    }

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
