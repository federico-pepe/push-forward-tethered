//! One Push from the start to the end.

use crate::child::lock;
use crate::desk::{Desk, Say};
use crate::folder::Folder;
use crate::host::{BuiltIn, Host, ears};
use crate::pick::{choose_midi, choose_screen, open_screen, same_push};
use crate::wires::{OpenIn, OpenOut, Port, Sounds, our_in, our_out};
use push_draw::Canvas;
use push_tether::{In, Lights, MidiUnit, Out, Role, Screen, Surface, UsbError};
use std::error::Error;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 30);

/// Where MIDI of add-ons goes to or comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Way {
    /// A port of ours, with this name or the usual one.
    Port(Option<String>),
    /// The MIDI socket of Push 3.
    Socket,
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

/// Until `stop`, or until the Push is gone. An add-on that ends does not end this.
/// `show` gets each picture, also while Live has the screen. It must not wait.
pub fn run(
    folder: Folder,
    built_in: Vec<BuiltIn>,
    options: &Options,
    stop: &AtomicBool,
    say: Say,
    show: &mut dyn FnMut(&Canvas),
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let unit = choose_screen(options.device.as_deref())?;
    let controls = choose_midi(options.midi.as_deref())?;
    same_push(unit.model, controls.model)?;
    // first the screen: it says whose the lights are
    let mut screen = open_screen(&unit.id, |line| say(line))?;
    let lights = match &screen {
        Some(_) => Lights::Ours,
        None => Lights::NotOurs,
    };
    let ears = ears(controls.model);
    let hear = ears.0.clone();
    let surface = Surface::open(&controls, lights, move |event| hear.push(event))?;
    let live = surface.has_live() && screen.is_some();
    if !live && !options.user_mode {
        say("Live has the lights or the controls. With --user-mode both can run together".into());
    }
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
        host.keep_user_mode();
    }
    if let Some(addon) = &options.addon
        && let Err(why) = host.start(addon)
    {
        say(format!("{addon} does not start: {why}"));
    }
    say(format!("{}: running, Ctrl-C ends it", controls.unit));
    let done = turn(&mut host, &mut screen, &unit.id, stop, &say, show);
    host.stop();
    done
}

fn turn(
    host: &mut Host<Surface>,
    screen: &mut Option<Screen>,
    id: &str,
    stop: &AtomicBool,
    say: &Say,
    show: &mut dyn FnMut(&Canvas),
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let mut canvas = Canvas::new(960, 160);
    let mut failed = 0;
    let mut next = Instant::now();
    let mut looked = next;
    while !stop.load(Ordering::Relaxed) {
        host.draw(&mut canvas);
        show(&canvas);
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
    Ok(())
}

fn gone(say: &Say) -> Result<(), Box<dyn Error + Send + Sync>> {
    say("the Push is gone".into());
    Ok(())
}

type Heard = Box<dyn FnMut(&[u8]) + Send>;

/// The socket, or our port when that does not work.
fn output(way: &Way, unit: &MidiUnit, say: Say) -> OpenOut {
    let socket = unit.cable(Role::External).cloned();
    match way {
        Way::Port(name) => our_out(name.clone()),
        Way::Socket => Box::new(move || {
            let why = match socket.as_ref().map(Out::external) {
                Some(Ok(out)) => return Ok(Box::new(out) as Box<dyn Port>),
                Some(Err(e)) => e.to_string(),
                None => "this Push has none".into(),
            };
            say(format!("no MIDI out socket ({why}), our own port instead"));
            our_out(None)()
        }),
    }
}

fn input(way: &Way, unit: &MidiUnit, say: Say) -> OpenIn {
    let socket = unit.cable(Role::External).cloned();
    match way {
        Way::Port(name) => our_in(name.clone()),
        Way::Socket => Box::new(move |on| {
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
            our_in(None)(Box::new(hear(&on)))
        }),
    }
}
