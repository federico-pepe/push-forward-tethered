//! One Push from the start to the end.

use crate::child::lock;
use crate::desk::{Desk, Say};
use crate::folder::Folder;
use crate::host::{BuiltIn, Host, ears};
use crate::pick::{NoScreen, choose_midi, choose_screen, open_screen, same_push};
use crate::wires::{OpenIn, OpenOut, Port, Sounds, our_in, our_out};
use push_draw::Canvas;
use push_tether::{In, Lights, MidiUnit, Out, Role, Screen, Surface, UsbError};
use std::error::Error;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 30);

/// Where MIDI of add-ons goes to or comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Way {
    /// A port of ours, with this name or the usual one.
    Port(Option<String>),
    /// The MIDI socket of Push 3. If it does not open: a port as above.
    Socket(Option<String>),
}

pub struct Options {
    /// None: only the message that User Mode is on.
    pub addon: Option<String>,
    pub device: Option<String>,
    pub midi: Option<String>,
    pub user_mode: bool,
    pub midi_out: Way,
    pub midi_in: Way,
}

/// For a session that runs. If several wait, the newest of each kind counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Order {
    /// An add-on, by its id. The one that runs ends first.
    Start(String),
    /// No add-on. The Push says what to do.
    Stop,
    UserMode(bool),
    End,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// Id of the add-on that runs.
    pub addon: Option<String>,
    /// Name of the last one, and why it does not run.
    pub failed: Option<(String, String)>,
    pub keep_user_mode: bool,
    /// The Push has said yes.
    pub in_user_mode: bool,
    /// False: another program has the screen, or see `not_allowed`.
    pub has_screen: bool,
    /// Linux gives us no right to open the screen. See [`crate::pick::ALLOW`].
    pub not_allowed: bool,
    /// False: in Live Mode, another program has the lights or the controls.
    pub has_live: bool,
    /// So many orders are done.
    pub orders: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Asked,
    /// Cable out, or the Push is off.
    Gone,
}

pub type Fault = Box<dyn Error + Send + Sync>;

#[derive(Debug, Default, PartialEq, Eq)]
struct Todo {
    /// Some(None): none shall run.
    addon: Option<Option<String>>,
    user_mode: Option<bool>,
    end: bool,
    count: u64,
}

impl Todo {
    fn then(&mut self, newer: Todo) {
        self.addon = newer.addon.or(self.addon.take());
        self.user_mode = newer.user_mode.or(self.user_mode);
        self.end |= newer.end;
        self.count += newer.count;
    }
}

fn todo(orders: &Receiver<Order>) -> Todo {
    let mut todo = Todo::default();
    loop {
        let order = orders.try_recv();
        todo.count += order.is_ok() as u64;
        match order {
            Ok(Order::Start(id)) => todo.addon = Some(Some(id)),
            Ok(Order::Stop) => todo.addon = Some(None),
            Ok(Order::UserMode(on)) => todo.user_mode = Some(on),
            Ok(Order::End) | Err(TryRecvError::Disconnected) => {
                todo.end = true;
                return todo;
            }
            Err(TryRecvError::Empty) => return todo,
        }
    }
}

/// Until [`Order::End`], or until the Push is gone. An add-on that ends does not end this.
/// `show` gets each picture, also while Live has the screen. `tell` gets the first state and each
/// change. Both must not wait.
pub fn run(
    folder: Folder,
    built_in: Vec<BuiltIn>,
    options: &Options,
    orders: &Receiver<Order>,
    say: Say,
    show: &mut dyn FnMut(&Canvas),
    tell: &mut dyn FnMut(&State),
) -> Result<Ended, Fault> {
    let unit = choose_screen(options.device.as_deref())?;
    let controls = choose_midi(options.midi.as_deref())?;
    same_push(unit.model, controls.model)?;
    // first the screen: it says whose the lights are
    let screen = open_screen(&unit.id, |line| say(line))?;
    let not_allowed = matches!(screen, Err(NoScreen::NotAllowed));
    let mut screen = screen.ok();
    let lights = match &screen {
        Some(_) => Lights::Ours,
        None => Lights::NotOurs,
    };
    let ears = ears(controls.model);
    let hear = ears.0.clone();
    let surface = Surface::open(&controls, lights, move |event| hear.push(event))?;
    let first = State {
        has_screen: screen.is_some(),
        not_allowed,
        has_live: surface.has_live() && screen.is_some(),
        ..State::default()
    };
    let desk = Desk::new(surface, &controls.unit, say.clone());
    let sounds = Sounds::new(output(&options.midi_out, &controls, say.clone()));
    let open_in = input(&options.midi_in, &controls, say.clone());
    let mut host = Host::new(
        folder,
        built_in,
        desk,
        ears,
        sounds,
        open_in,
        &unit.id,
        say.clone(),
    );
    if options.user_mode {
        host.keep_user_mode(true);
    }
    if let Some(addon) = &options.addon
        && let Err(why) = host.start(addon)
    {
        say(format!("{addon} does not start: {why}"));
    }
    say(format!("{}: running", controls.unit));
    let mut told = None;
    let mut news = |host: &Host<Surface>, orders| {
        let (keep_user_mode, in_user_mode) = host.user_mode();
        let state = State {
            addon: host.runs_id().map(Into::into),
            failed: host.failed().cloned(),
            keep_user_mode,
            in_user_mode,
            orders,
            ..first
        };
        if told.as_ref() != Some(&state) {
            tell(&state);
            told = Some(state);
        }
    };
    let mut each = |host: &mut Host<Surface>, canvas: &Canvas, orders| {
        show(canvas);
        news(host, orders);
    };
    let done = turn(&mut host, &mut screen, &unit.id, orders, &say, &mut each);
    host.stop();
    done
}

fn turn(
    host: &mut Host<Surface>,
    screen: &mut Option<Screen>,
    id: &str,
    orders: &Receiver<Order>,
    say: &Say,
    each: &mut dyn FnMut(&mut Host<Surface>, &Canvas, u64),
) -> Result<Ended, Fault> {
    let mut canvas = Canvas::new(960, 160);
    let (mut failed, mut done) = (0, 0);
    let mut next = Instant::now();
    let mut looked = next;
    loop {
        let mut todo = todo(orders);
        if matches!(todo.addon, Some(Some(_))) {
            // this can take 4 s, and the user can want something else now
            host.stop();
            todo.then(self::todo(orders));
        }
        if todo.end {
            return Ok(Ended::Asked);
        }
        if let Some(on) = todo.user_mode {
            host.keep_user_mode(on);
        }
        match todo.addon {
            Some(Some(id)) => {
                if let Err(why) = host.start(&id) {
                    say(format!("{id} does not start: {why}"));
                }
            }
            Some(None) => host.rest(),
            None => {}
        }
        done += todo.count;
        host.draw(&mut canvas);
        each(host, &canvas, done);
        if let Some(screen) = screen {
            match screen.show(&canvas) {
                Ok(()) => failed = 0,
                Err(UsbError::Gone) => return gone(say),
                Err(e) => {
                    failed += 1;
                    say(format!("picture not shown: {e}"));
                    if failed >= 3 && screen.is_gone() {
                        return gone(say);
                    }
                    if failed >= 3 {
                        return Err(format!("the screen takes no pictures: {e}").into());
                    }
                }
            }
        } else if looked.elapsed().as_secs() >= 1 {
            looked = Instant::now();
            if !push_tether::list()?.iter().any(|u| u.id == id) {
                return gone(say);
            }
        }
        next += FRAME;
        match next.checked_duration_since(Instant::now()) {
            Some(rest) => std::thread::sleep(rest),
            None => next = Instant::now(), // late: do not catch up
        }
    }
}

fn gone(say: &Say) -> Result<Ended, Fault> {
    say("the Push is gone".into());
    Ok(Ended::Gone)
}

type Heard = Box<dyn FnMut(&[u8]) + Send>;

/// The socket, or our port when that does not work.
fn output(way: &Way, unit: &MidiUnit, say: Say) -> OpenOut {
    let socket = unit.cable(Role::External).cloned();
    match way {
        Way::Port(name) => our_out(name.clone()),
        Way::Socket(name) => {
            let name = name.clone();
            Box::new(move || {
                let why = match socket.as_ref().map(Out::external) {
                    Some(Ok(out)) => return Ok(Box::new(out) as Box<dyn Port>),
                    Some(Err(e)) => e.to_string(),
                    None => "this Push has none".into(),
                };
                say(format!("no MIDI out socket ({why}), our own port instead"));
                our_out(name.clone())()
            })
        }
    }
}

fn input(way: &Way, unit: &MidiUnit, say: Say) -> OpenIn {
    let socket = unit.cable(Role::External).cloned();
    match way {
        Way::Port(name) => our_in(name.clone()),
        Way::Socket(name) => {
            let name = name.clone();
            Box::new(move |on| {
                // shared: if the socket does not open, our port needs it
                let on = Arc::new(Mutex::new(on));
                let hear = |on: &Arc<Mutex<Heard>>| {
                    let on = on.clone();
                    move |bytes: &[u8]| lock(&on)(bytes)
                };
                let why = match socket.as_ref().map(|pair| In::external(pair, hear(&on))) {
                    Some(Ok(input)) => return Ok(Box::new(input)),
                    Some(Err(e)) => e.to_string(),
                    None => "this Push has none".into(),
                };
                say(format!("no MIDI in socket ({why}), our own port instead"));
                our_in(name.clone())(Box::new(hear(&on)))
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn the_last_order_counts() {
        let (send, orders) = channel();
        assert_eq!(todo(&orders), Todo::default());
        let start = |id: &str| send.send(Order::Start(id.into())).unwrap();
        for id in ["a", "b", "c"] {
            start(id);
        }
        send.send(Order::UserMode(true)).unwrap();
        send.send(Order::UserMode(false)).unwrap();
        let got = todo(&orders);
        assert_eq!(got.addon, Some(Some("c".into())));
        assert_eq!((got.user_mode, got.end), (Some(false), false));
        let mut first = todo(&orders);
        first.addon = Some(Some("x".into()));
        start("a");
        send.send(Order::Stop).unwrap();
        let newer = todo(&orders);
        assert_eq!(newer.addon, Some(None));
        first.then(newer);
        assert_eq!((first.addon, first.count), (Some(None), 2));
        send.send(Order::End).unwrap();
        assert!(todo(&orders).end);
        drop(send);
        assert!(todo(&orders).end, "nobody can end it any more");
    }
}
