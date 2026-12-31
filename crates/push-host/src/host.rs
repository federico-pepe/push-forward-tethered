//! Runs one add-on at a time on one Push.

use crate::child::{Answer, Calls, Child, Closed, Events, Picture, lock};
use crate::desk::{Desk, Hands, Say};
use crate::folder::Folder;
use crate::install::installed;
use crate::manifest::{Manifest, system};
use crate::store::Store;
use crate::wires::{OpenIn, Sounds, for_addons};
use push_draw::widgets::Theme;
use push_draw::{Canvas, text};
use push_frame::wire::{self, Call};
use push_frame::{Expression, Stats, render};
use push_tether::{Event, Expr, Mode, Model};
use std::any::Any;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const THEME: &Theme = &Theme::DEFAULT;
/// A good add-on answers within this, so its picture is not one frame late.
const WAIT: Duration = Duration::from_millis(15);
const DRAWING: Duration = Duration::from_millis(20);
const HANGS: Duration = Duration::from_secs(2);

/// Takes what the threads of the MIDI system hear, and gives it to the add-on that runs. Made before
/// the surface, because that wants it at once.
#[derive(Clone)]
pub struct Ears {
    model: Model,
    to: Arc<Mutex<Option<Events>>>,
    modes: Sender<Mode>,
}

pub fn ears(model: Model) -> (Ears, Receiver<Mode>) {
    let (modes, seen) = channel();
    let to = Arc::default();
    (Ears { model, to, modes }, seen)
}

impl Ears {
    /// From the Push. Never waits.
    pub fn push(&self, event: Event) {
        if let Event::Mode(mode) = event {
            let _ = self.modes.send(mode);
        } else if let Some(event) = for_addon(self.model, event) {
            self.give(&event);
        }
    }

    /// From another program. Never waits.
    pub fn midi(&self, bytes: &[u8]) {
        if for_addons(bytes) {
            self.give(&push_frame::Event::ExternalMidi(bytes.into()));
        }
    }

    fn give(&self, event: &push_frame::Event) {
        if let Some(to) = &*lock(&self.to) {
            to.push(event);
        }
    }
}

/// Names as in the Go app.
fn for_addon(model: Model, event: Event) -> Option<push_frame::Event> {
    use push_frame::Event as To;
    let name = |cc| model.control(cc).unwrap_or_default().to_owned();
    Some(match event {
        Event::Mode(_) => return None,
        Event::Pad {
            note,
            col,
            row,
            channel,
            velocity,
            pressed,
        } => To::Pad {
            note,
            col: col.into(),
            row: row.into(),
            channel: channel.into(),
            velocity,
            pressed,
        },
        Event::Button { cc, pressed } => To::Button {
            cc,
            name: name(cc),
            pressed,
        },
        Event::Encoder { cc, delta } => {
            let (index, name) = match cc {
                71..=78 => (i32::from(cc) - 71, format!("encoder {}", cc - 70)),
                _ if name(cc).is_empty() => (-1, format!("CC {cc}")),
                _ => (-1, name(cc)),
            };
            To::Encoder {
                cc,
                index,
                delta,
                name,
            }
        }
        Event::Touch { note, touched } => To::Touch {
            note,
            name: match model.touch(note) {
                Some(name) => name.into(),
                None => format!("unknown note {note}"),
            },
            touched,
        },
        Event::Expression {
            channel,
            kind,
            value,
        } => To::Expression {
            channel: channel.into(),
            kind: match kind {
                Expr::Pressure => Expression::Pressure,
                Expr::Slide => Expression::Slide,
                Expr::Bend => Expression::Bend,
            },
            value: value.into(),
        },
    })
}

/// What an add-on can reach.
struct Reach<S: Hands> {
    desk: Arc<Mutex<Desk<S>>>,
    sounds: Arc<Sounds>,
    store: Store,
    id: String,
    say: Say,
}

impl<S: Hands> Calls for Reach<S> {
    fn call(&self, call: Call) -> Answer {
        let done = match call {
            Call::SetPad { note, color } => {
                lock(&self.desk).light_pad(note, color);
                Ok(())
            }
            Call::SetButton { cc, color } => {
                lock(&self.desk).light_button(cc, color);
                Ok(())
            }
            Call::Log(line) => {
                self.say(&line);
                Ok(())
            }
            Call::StoreGet => match self.store.get() {
                Ok(doc) => return Answer::Stored(doc),
                Err(e) => Err(e.to_string()),
            },
            Call::StoreSet(doc) => self.store.set(&doc).map_err(|e| e.to_string()),
            midi => self.sounds.play(&midi),
        };
        match done {
            Ok(()) => Answer::Done,
            Err(why) => Answer::Refused(why),
        }
    }

    fn say(&self, line: &str) {
        (self.say)(format!("{}: {line}", self.id));
    }
}

struct Running {
    child: Child,
    id: String,
    name: String,
    /// Each fault of its pictures is said once.
    said: bool,
}

/// An add-on that is a part of the app, and how to start it.
#[derive(Clone, Debug)]
pub struct BuiltIn {
    pub manifest: Manifest,
    pub command: Vec<OsString>,
}

/// Dropped, also in a panic: the add-on ends by force, notes end, lights go off.
pub struct Host<S: Hands + 'static> {
    folder: Folder,
    built_in: Vec<BuiltIn>,
    device: String,
    model: Model,
    desk: Arc<Mutex<Desk<S>>>,
    sounds: Arc<Sounds>,
    open_in: OpenIn,
    input: Option<Box<dyn Any>>,
    ears: Ears,
    modes: Receiver<Mode>,
    say: Say,
    running: Option<Running>,
    /// Name, and why it does not run.
    failed: Option<(String, String)>,
    /// The last picture of the add-on.
    last: Canvas,
}

impl<S: Hands + 'static> Host<S> {
    /// `device`: id of the Push, for the settings.
    #[allow(clippy::too_many_arguments)] // all from one place, and each has its own type
    pub fn new(
        folder: Folder,
        built_in: Vec<BuiltIn>,
        desk: Desk<S>,
        (ears, modes): (Ears, Receiver<Mode>),
        sounds: Sounds,
        open_in: OpenIn,
        device: &str,
        say: Say,
    ) -> Host<S> {
        Host {
            folder,
            built_in,
            device: device.into(),
            model: ears.model,
            desk: Arc::new(Mutex::new(desk)),
            sounds: Arc::new(sounds),
            open_in,
            input: None,
            ears,
            modes,
            say,
            running: None,
            failed: None,
            last: Canvas::new(960, 160),
        }
    }

    pub fn keep_user_mode(&mut self, on: bool) {
        lock(&self.desk).keep_user_mode(on);
    }

    /// Of the add-on that runs.
    pub fn runs_id(&self) -> Option<&str> {
        self.running.as_ref().map(|r| r.id.as_str())
    }

    /// Name of an add-on, and why it does not run.
    pub fn failed(&self) -> Option<&(String, String)> {
        self.failed.as_ref()
    }

    /// Nothing runs, and the Push says no fault any more.
    pub fn rest(&mut self) {
        self.stop();
        self.failed = None;
    }

    /// Do we keep it, and has the Push said yes?
    pub fn user_mode(&self) -> (bool, bool) {
        let desk = lock(&self.desk);
        (desk.keeps_user_mode(), desk.in_user_mode())
    }

    /// Ends the one that runs first. Err: the reason, which is on the screen too.
    pub fn start(&mut self, id: &str) -> Result<(), String> {
        self.stop();
        self.failed = None;
        let (name, done) = match self.find(id) {
            Some((m, dir, command)) => {
                let done = command.and_then(|command| self.run(&m, dir, &command));
                (m.name, done)
            }
            None => (id.into(), Err("it is not installed".into())),
        };
        if let Err(why) = &done {
            self.failed = Some((name, why.clone()));
        }
        done
    }

    /// With its folder and its command.
    fn find(&self, id: &str) -> Option<(Manifest, PathBuf, Result<Vec<OsString>, String>)> {
        if let Some(b) = self.built_in.iter().find(|b| b.manifest.id == id) {
            // no folder of its own. Not ours either: on Windows nobody could remove that one
            let dir = std::env::temp_dir();
            return Some((b.manifest.clone(), dir, Ok(b.command.clone())));
        }
        let reserved: Vec<&str> = self.built_in.iter().map(|b| &*b.manifest.id).collect();
        let (all, _) = installed(&self.folder, &reserved);
        let addon = all.into_iter().find(|a| a.manifest.id == id)?;
        let command = addon.manifest.command(&addon.dir, &system());
        Some((addon.manifest, addon.dir, command))
    }

    fn run(&mut self, m: &Manifest, dir: PathBuf, command: &[OsString]) -> Result<(), String> {
        if m.needs_midi_out {
            let name = self.sounds.ready();
            let name = name.map_err(|e| format!("it needs a MIDI output. {e}"))?;
            (self.say)(format!("{}: sends MIDI to {name:?}", m.id));
        }
        if m.needs_midi_in && self.input.is_none() {
            let ears = self.ears.clone();
            match (self.open_in)(Box::new(move |bytes| ears.midi(bytes))) {
                Ok(input) => self.input = Some(input),
                Err(why) => (self.say)(format!("{}: hears no MIDI from outside: {why}", m.id)),
            }
        }
        lock(&self.desk).dark();
        let reach = Reach {
            desk: self.desk.clone(),
            sounds: self.sounds.clone(),
            store: Store::new(&self.folder, &m.id, &self.device),
            id: m.id.clone(),
            say: self.say.clone(),
        };
        let init = |id| wire::init(id, self.model.name(), THEME);
        let child = Child::start(command, &dir, init, Arc::new(reach))?;
        *lock(&self.ears.to) = Some(child.events());
        clear(&mut self.last);
        self.running = Some(Running {
            child,
            id: m.id.clone(),
            name: m.name.clone(),
            said: false,
        });
        Ok(())
    }

    /// Lets it save and end its notes, 4 s at most. Then nothing sounds or lights any more.
    pub fn stop(&mut self) {
        let Some(running) = self.running.take() else {
            return;
        };
        *lock(&self.ears.to) = None;
        let (name, lost) = (running.name, running.child.dropped());
        if lost > 0 {
            (self.say)(format!("{name} was too slow for {lost} events"));
        }
        if running.child.close() == Closed::ByForce {
            (self.say)(format!("{name} did not end, so we ended it"));
        }
        self.sounds.quiet();
        lock(&self.desk).dark();
    }

    /// An add-on runs. False too after a crash.
    pub fn runs(&self) -> bool {
        self.running.is_some()
    }

    /// Fills `c`, 30 times a second. Waits 15 ms at most for the add-on.
    pub fn draw(&mut self, c: &mut Canvas) {
        let (notice, user_mode) = {
            let mut desk = lock(&self.desk);
            for mode in self.modes.try_iter() {
                desk.take_mode(mode);
            }
            desk.tick();
            let mode = (desk.keeps_user_mode(), desk.in_user_mode());
            (desk.notice(), mode)
        };
        let picture = self.running.as_mut().map(|r| r.child.picture(WAIT));
        if let Some(Picture::Ended(why)) = &picture {
            let name = self.running.as_ref().map(|r| r.name.clone());
            let name = name.unwrap_or_default();
            (self.say)(format!("{name} stopped: {why}"));
            self.stop();
            self.failed = Some((name, why.clone()));
        }
        let Some(running) = &mut self.running else {
            return self.draw_message(c, user_mode);
        };
        let mut line = None;
        match picture {
            Some(Picture::New(frame, failed)) => {
                clear(&mut self.last);
                let stats = render(&frame, &mut self.last, THEME, DRAWING);
                if (stats != Stats::default() || failed > 0) && !running.said {
                    running.said = true;
                    (self.say)(format!(
                        "{}: parts of a picture are missing: {} unknown, {} damaged, {} too slow, {failed} not made",
                        running.name, stats.unknown, stats.failed, stats.late
                    ));
                }
            }
            Some(Picture::Starting) => line = Some(format!("Starting {}", running.name)),
            Some(Picture::Waiting(time)) if time > HANGS => {
                line = Some(format!("{} does not answer", running.name));
            }
            _ => {}
        }
        c.pixels_mut().copy_from_slice(self.last.pixels());
        if notice && line.is_none() {
            line = Some("User Mode Active".into());
        }
        if let Some(line) = line {
            c.fill(0, 142, 960, 18, THEME.status_bg);
            text::draw(c, 8, 155, &fits(&line), THEME.status_col);
        }
    }

    /// Without an add-on.
    fn draw_message(&self, c: &mut Canvas, user_mode: (bool, bool)) {
        clear(c);
        let (big, small) = match &self.failed {
            Some((name, why)) => (format!("{name} stopped"), why.as_str()),
            None => {
                let (big, small) = match user_mode {
                    (_, true) => ("User Mode Active", "No add-on is running."),
                    (true, false) => ("Entering User Mode", "Waiting for Push."),
                    (false, false) => ("Choose an add-on", "In the app on your computer."),
                };
                (big.into(), small)
            }
        };
        let mut big = fits(&big);
        big.truncate(33);
        for (line, scale, y, color) in
            [(big, 4, 80, THEME.white), (fits(small), 1, 115, THEME.gray)]
        {
            let x = (960 - text::width_scaled(&line, scale)) / 2;
            text::draw_scaled(c, x, y, scale, &line, color);
        }
    }
}

impl<S: Hands + 'static> Drop for Host<S> {
    fn drop(&mut self) {
        *lock(&self.ears.to) = None;
        self.running = None;
        self.sounds.quiet();
        // its threads can still hold the desk
        lock(&self.desk).leave();
    }
}

fn clear(c: &mut Canvas) {
    c.fill(0, 0, 960, 160, THEME.black);
}

/// What the font has, and not wider than the screen.
fn fits(s: &str) -> String {
    let plain = |c: char| match c {
        ' '..='~' => c,
        _ => '?',
    };
    s.chars().take(130).map(plain).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_have_the_names_of_the_go_app() {
        let line = |model, event| wire::handle(&for_addon(model, event).unwrap());
        let turn = |cc| Event::Encoder { cc, delta: -2 };
        let got = line(Model::Push3, turn(72));
        assert!(
            got.contains(r#""index":1,"delta":-2,"name":"encoder 2""#),
            "{got}"
        );
        let got = line(Model::Push2, turn(15));
        assert!(
            got.contains(r#""index":-1"#) && got.contains(r#""name":""#),
            "{got}"
        );
        let touch = Event::Touch {
            note: 127,
            touched: true,
        };
        assert!(line(Model::Push3, touch).contains("unknown note 127"));
        let button = Event::Button {
            cc: 85,
            pressed: true,
        };
        assert!(line(Model::Push3, button).contains(r#""cc":85,"name":""#));
        assert_eq!(for_addon(Model::Push3, Event::Mode(Mode::User)), None);
    }

    #[test]
    fn what_is_on_the_screen_is_ascii() {
        assert_eq!(fits("\u{fc}ber\u{2026}"), "?ber?");
        assert_eq!(fits(&"x".repeat(1000)).len(), 130);
    }
}
