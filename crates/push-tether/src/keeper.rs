//! Keeps the Push in User Mode, so that Live can run beside us. Only decides: who has it sends.
//!
//! Live sets Live Mode when it starts. Never answer at once: it is in the middle of its handshake
//! then, and an answer after 1 ms once made a Push hang (2026-10-03).

use crate::Mode;
use std::time::{Duration, Instant};

/// So long nothing about the mode before we ask again.
const QUIET: Duration = Duration::from_secs(3);
/// Two programs that fight must not flood the Push: so many requests in `WINDOW`.
const MOST: usize = 3;
const WINDOW: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Send(Mode),
    /// Light of the User button.
    LampOff,
    /// Push is in User Mode. Live's lights may still be on: darken all, then light ours.
    Entered,
    /// Another program wants Live Mode again and again. Said once.
    TooOften,
}

pub struct Keeper {
    on: bool,
    /// What the Push said last.
    last: Mode,
    sent: Vec<Instant>,
    /// When to ask again.
    due: Option<Instant>,
    warned: bool,
}

impl Default for Keeper {
    fn default() -> Keeper {
        Keeper::new()
    }
}

impl Keeper {
    pub fn new() -> Keeper {
        Keeper {
            on: false,
            last: Mode::Live,
            sent: Vec::new(),
            due: None,
            warned: false,
        }
    }

    pub fn set_on(&mut self, on: bool, now: Instant) -> Vec<Act> {
        match (self.on, on) {
            (false, true) => {
                self.on = true;
                self.warned = false;
                self.ask(now)
            }
            (true, false) => self.release(),
            _ => Vec::new(),
        }
    }

    /// The Push said its mode.
    pub fn seen(&mut self, mode: Mode, now: Instant) -> Vec<Act> {
        self.last = mode;
        self.due = (self.on && mode == Mode::Live).then(|| now + QUIET);
        match self.on && mode == Mode::User {
            true => vec![Act::Entered],
            false => Vec::new(),
        }
    }

    /// A few times a second.
    pub fn tick(&mut self, now: Instant) -> Vec<Act> {
        match self.due.take_if(|due| now >= *due) {
            Some(_) => self.ask(now),
            None => Vec::new(),
        }
    }

    /// On the way out. Off already: nothing, the mode was never ours.
    pub fn release(&mut self) -> Vec<Act> {
        self.due = None;
        match std::mem::take(&mut self.on) {
            true => vec![Act::LampOff, Act::Send(Mode::Live)],
            false => Vec::new(),
        }
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    /// On, and the Push has said yes.
    pub fn in_user_mode(&self) -> bool {
        self.on && self.last == Mode::User
    }

    fn ask(&mut self, now: Instant) -> Vec<Act> {
        self.sent.retain(|at| now.duration_since(*at) < WINDOW);
        if self.sent.len() < MOST {
            self.sent.push(now);
            return vec![Act::Send(Mode::User)];
        }
        self.due = Some(self.sent[0] + WINDOW);
        match std::mem::replace(&mut self.warned, true) {
            true => Vec::new(),
            false => vec![Act::TooOften],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Rig {
        k: Keeper,
        now: Instant,
    }

    impl Rig {
        /// On, and the Push has said yes.
        fn kept() -> Rig {
            let mut r = Rig::off();
            assert_eq!(r.k.set_on(true, r.now), [Act::Send(Mode::User)]);
            assert_eq!(r.seen(Mode::User), [Act::Entered]);
            r
        }
        fn off() -> Rig {
            let (k, now) = (Keeper::new(), Instant::now());
            Rig { k, now }
        }
        fn seen(&mut self, mode: Mode) -> Vec<Act> {
            self.k.seen(mode, self.now)
        }
        fn after(&mut self, ms: u64) -> Vec<Act> {
            self.now += Duration::from_millis(ms);
            self.k.tick(self.now)
        }
    }

    #[test]
    fn on_asks_once() {
        let mut r = Rig::off();
        assert_eq!(r.k.set_on(true, r.now), [Act::Send(Mode::User)]);
        assert!(!r.k.in_user_mode(), "the Push has not said so yet");
        assert_eq!(r.k.set_on(true, r.now), []);
    }

    #[test]
    fn each_yes_of_the_push_lights_all_again() {
        let mut r = Rig::kept();
        assert!(r.k.in_user_mode());
        assert_eq!(r.seen(Mode::User), [Act::Entered]);
    }

    // answer in 1 ms: once made a Push hang, only a hard reset helped (2026-10-03)
    #[test]
    fn live_mode_is_not_answered_at_once() {
        let mut r = Rig::kept();
        assert_eq!(r.seen(Mode::Live), []);
        assert_eq!(r.after(2999), []);
        assert_eq!(r.after(1), [Act::Send(Mode::User)]);
        assert_eq!(r.after(1), []);
    }

    #[test]
    fn each_new_live_mode_starts_the_wait_again() {
        let mut r = Rig::kept();
        r.seen(Mode::Live);
        assert_eq!(r.after(2000), []);
        assert_eq!(r.seen(Mode::Live), []);
        assert_eq!(r.after(2000), []);
        assert_eq!(r.after(1000), [Act::Send(Mode::User)]);
    }

    #[test]
    fn user_mode_from_somebody_else_ends_the_wait() {
        let mut r = Rig::kept();
        r.seen(Mode::Live);
        r.after(1000);
        r.seen(Mode::User);
        assert_eq!(r.after(60_000), []);
    }

    #[test]
    fn off_does_nothing() {
        let mut r = Rig::off();
        assert_eq!(r.seen(Mode::Live), []);
        assert_eq!(r.seen(Mode::User), []);
        assert_eq!(r.after(60_000), []);
        assert_eq!(r.k.release(), []);
    }

    #[test]
    fn turned_off_gives_live_mode_back_and_does_not_fight_the_answer() {
        let mut r = Rig::kept();
        let back = [Act::LampOff, Act::Send(Mode::Live)];
        assert_eq!(r.k.set_on(false, r.now), back);
        assert_eq!(r.seen(Mode::Live), []);
        assert_eq!(r.after(60_000), []);
    }

    #[test]
    fn release_gives_live_mode_back_once() {
        let mut r = Rig::kept();
        assert_eq!(r.k.release(), [Act::LampOff, Act::Send(Mode::Live)]);
        assert_eq!(r.k.release(), []);
    }

    #[test]
    fn a_fight_is_three_requests_one_warning_and_a_try_later() {
        let mut r = Rig::off();
        let mut all = r.k.set_on(true, r.now);
        for _ in 0..8 {
            all.extend(r.seen(Mode::Live));
            all.extend(r.after(3001));
        }
        let sent = all.iter().filter(|a| **a == Act::Send(Mode::User));
        assert_eq!(sent.count(), 3);
        assert_eq!(all.iter().filter(|a| **a == Act::TooOften).count(), 1);
        assert_eq!(r.after(30_000), [Act::Send(Mode::User)]);
    }

    #[test]
    fn in_user_mode_time_changes_nothing() {
        assert_eq!(Rig::kept().after(60_000), []);
    }

    /// Lost request, or no answer: no storm.
    #[test]
    fn no_answer_is_not_asked_again() {
        let mut r = Rig::off();
        r.k.set_on(true, r.now);
        assert_eq!(r.after(60_000), []);
    }
}
