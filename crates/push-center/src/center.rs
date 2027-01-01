//! All connected Pushes. Each has a thread of its own, and no thread holds the lock while it works:
//! one Push never waits for another one.

use crate::hardware::{Hardware, Job};
use crate::log::{self, Line, Log};
use crate::pairs::{Pair, clear, unclear};
use crate::settings::{Settings, Sockets};
use crate::views::*;
use push_catalog::CATALOG;
use push_draw::Canvas;
use push_host::folder::Folder;
use push_host::host::BuiltIn;
use push_host::programs;
use push_host::session::{self, Ended, Order, State, Way};
use push_tether::{IN, MidiUnit, Model, OUT, Unit};
use push_view::{Mirror, Pictures, Recorder};
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// Of the mirror. The first free one.
const PORTS: std::ops::RangeInclusive<u16> = 7790..=7799;
/// A session ends its add-on in 4 s at most.
const END: Duration = Duration::from_secs(6);
/// ffmpeg gets 10 s for the end of a file.
const FILE: Duration = Duration::from_secs(11);
/// A Push that comes up can fail at first.
const TRIES: u32 = 3;
/// It ran so long: the next fault is a new one.
const RAN: Duration = Duration::from_secs(10);
/// Many changes at once are one for the window.
const CALM: Duration = Duration::from_millis(50);

pub(crate) fn lock<T: ?Sized>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Options {
    pub folder: Folder,
    pub built_in: Vec<BuiltIn>,
    /// Address of the catalog.
    pub catalog: String,
    /// Of this app.
    pub version: String,
    /// How often we look for Pushes.
    pub every: Duration,
}

impl Options {
    pub fn new(folder: Folder, built_in: Vec<BuiltIn>, version: &str) -> Options {
        Options {
            folder,
            built_in,
            catalog: CATALOG.into(),
            version: version.into(),
            every: Duration::from_secs(1),
        }
    }
}

/// Dropped: as [`Center::close`].
pub struct Center {
    pub(crate) shared: Arc<Shared>,
}

pub(crate) struct Shared {
    pub options: Options,
    hardware: Box<dyn Hardware>,
    inner: Mutex<Inner>,
    /// Each change of `inner`.
    bell: Condvar,
    /// Only the end.
    end: Condvar,
    pub log: Log,
}

type Cell = Arc<Mutex<Option<Recorder>>>;

struct Slot {
    number: u32,
    model: Model,
    pair: Pair,
    how: How,
    phase: Phase,
    state: State,
    orders: Sender<Order>,
    /// So many orders are on their way or done.
    sent: u64,
    /// The add-on that shall run.
    next: Option<String>,
    /// Ends only to start again.
    again: bool,
    pictures: Arc<Pictures>,
    mirror: Option<String>,
    recorder: Cell,
    recording: Option<PathBuf>,
}

#[derive(Default)]
pub(crate) struct Inner {
    screens: Vec<Unit>,
    controls: Vec<MidiUnit>,
    slots: Vec<Slot>,
    pub settings: Settings,
    unsaved: bool,
    /// Installed ones.
    pub addons: Vec<AddonView>,
    pub unusable: Vec<String>,
    /// Newer versions by id.
    pub updates: HashMap<String, String>,
    pub new_app: Option<NewApp>,
    /// The user has disconnected these. Until the cable is out.
    quiet: HashSet<String>,
    tries: HashMap<String, u32>,
    problems: HashMap<String, String>,
    /// The cable is out. They come back as they were.
    away: HashMap<String, How>,
    /// Pairs of the last look.
    steady: Vec<Pair>,
    trouble: Option<String>,
    flashing: Option<Arc<AtomicBool>>,
    /// Something is installed or removed. The id, once we know it.
    pub changing: Option<Option<String>>,
    ffmpeg: bool,
    pub closing: bool,
    clerk_done: bool,
    changes: u64,
}

/// "One" and "one" are one folder on macOS and Windows.
fn same_id(a: &Option<String>, id: &str) -> bool {
    a.as_ref().is_some_and(|a| a.eq_ignore_ascii_case(id))
}

impl Inner {
    fn slot(&mut self, number: u32) -> Result<&mut Slot, String> {
        let slot = self.slots.iter_mut().find(|s| s.number == number);
        slot.ok_or_else(|| "this Push is not connected any more".into())
    }

    /// Nobody may start it now.
    fn changes(&self, id: &str) -> bool {
        self.changing.as_ref().is_some_and(|c| same_id(c, id))
    }

    /// Name of the Push that runs it, or is about to.
    pub fn runs_on(&self, id: &str) -> Option<&'static str> {
        let runs = |s: &&Slot| same_id(&s.state.addon, id) || same_id(&s.next, id);
        self.slots.iter().find(runs).map(|s| s.model.name())
    }
}

/// Always short: some callers are threads of MIDI.
impl Shared {
    pub fn lock(&self) -> MutexGuard<'_, Inner> {
        lock(&self.inner)
    }

    pub fn changed(&self, mut inner: MutexGuard<Inner>) {
        inner.changes += 1;
        drop(inner);
        self.bell.notify_all();
    }

    pub fn say(&self, text: String) {
        self.log.add(text);
        self.changed(self.lock());
    }

    /// What is in the folder now.
    pub fn read_addons(&self) {
        let reserved: Vec<&str> = self.reserved();
        let (good, bad) = push_host::install::installed(&self.options.folder, &reserved);
        let good: Vec<AddonView> = good.into_iter().map(|a| view(&a.manifest, false)).collect();
        let mut inner = self.lock();
        if inner.addons != good || inner.unusable != bad {
            (inner.addons, inner.unusable) = (good, bad);
            self.changed(inner);
        }
    }

    pub fn reserved(&self) -> Vec<&str> {
        let all = self.options.built_in.iter();
        all.map(|b| &*b.manifest.id).collect()
    }
}

fn view(m: &push_host::manifest::Manifest, built_in: bool) -> AddonView {
    AddonView {
        id: m.id.clone(),
        name: m.name.clone(),
        version: m.version.clone(),
        description: m.description.clone(),
        author: m.author.clone(),
        built_in,
        update: None,
    }
}

impl Center {
    /// `news`: something has changed, ask [`Center::look`] again. Comes on a thread of ours.
    pub fn new(
        options: Options,
        hardware: impl Hardware,
        news: impl Fn() + Send + 'static,
    ) -> std::io::Result<Center> {
        let every = options.every;
        let inner = Inner {
            settings: Settings::read(&options.folder),
            // so that the old switch counts only once
            unsaved: true,
            ..Inner::default()
        };
        let shared = Arc::new(Shared {
            options,
            hardware: Box::new(hardware),
            inner: Mutex::new(inner),
            bell: Condvar::new(),
            end: Condvar::new(),
            log: Log::default(),
        });
        shared.read_addons();
        let center = Center {
            shared: shared.clone(),
        };
        let ours = shared.clone();
        thread::Builder::new()
            .name("clerk".into())
            .spawn(move || clerk(&ours, news))?;
        let ours = shared.clone();
        thread::Builder::new()
            .name("watcher".into())
            .spawn(move || watch(&ours, every))?;
        // the login shell can take a second
        thread::Builder::new()
            .name("programs".into())
            .spawn(move || {
                let found = programs::find("ffmpeg").is_some();
                let mut inner = shared.lock();
                inner.ffmpeg = found;
                shared.changed(inner);
            })?;
        Ok(center)
    }

    pub fn look(&self) -> Overview {
        let inner = self.shared.lock();
        let used = |id: &str| {
            let mut slots = inner.slots.iter();
            slots.any(|s| s.pair.screen == id || s.pair.controls == id)
        };
        let pairs = clear(&inner.screens, &inner.controls).into_iter();
        let pairs: Vec<(Model, Pair)> = pairs
            .filter(|(_, p)| !used(&p.screen) && !used(&p.controls))
            .collect();
        let alone = |id: &str| {
            !used(id)
                && !pairs
                    .iter()
                    .any(|(_, p)| p.screen == id || p.controls == id)
        };
        let sockets = |model, id: &str| {
            let saved = inner.settings.pushes.get(id).map(|p| p.sockets);
            (model == Model::Push3).then(|| saved.unwrap_or_default())
        };
        let built_in = self.shared.options.built_in.iter();
        let mut addons: Vec<AddonView> = built_in.map(|b| view(&b.manifest, true)).collect();
        addons.extend(inner.addons.iter().map(|a| AddonView {
            update: inner.updates.get(&a.id).cloned(),
            ..a.clone()
        }));
        let screens = inner.screens.iter().filter(|u| alone(&u.id));
        let controls = inner.controls.iter().filter(|c| alone(&c.unit));
        Overview {
            pushes: inner.slots.iter().map(push_view).collect(),
            screens: screens
                .map(|u| Part {
                    id: u.id.clone(),
                    name: u.model.name().into(),
                    unclear: false,
                })
                .collect(),
            controls: controls
                .map(|c| Part {
                    id: c.unit.clone(),
                    name: c.model.name().into(),
                    unclear: unclear(c),
                })
                .collect(),
            free: pairs
                .iter()
                .map(|(model, pair)| FreeView {
                    name: model.name().into(),
                    pair: pair.clone(),
                    sockets: sockets(*model, &pair.screen),
                    why: inner.problems.get(&pair.screen).cloned(),
                })
                .collect(),
            addons,
            unusable: inner.unusable.clone(),
            trouble: inner.trouble.clone(),
            check: inner.settings.check,
            new_app: inner.new_app.clone(),
            has_ffmpeg: inner.ffmpeg,
            changing: inner.changing.is_some(),
            flashing: inner.flashing.is_some(),
            lines: self.shared.log.last(),
        }
    }

    /// Lines of the log with a higher number than `seen`.
    pub fn log(&self, seen: u64) -> Vec<Line> {
        self.shared.log.after(seen)
    }

    pub fn log_file(&self) -> PathBuf {
        log::file(self.shared.options.folder.path())
    }

    pub fn say(&self, text: String) {
        self.shared.say(text);
    }

    /// Gives the number of the Push, for all other calls.
    pub fn connect(&self, pair: Pair, how: How) -> Result<u32, String> {
        let mut inner = self.shared.lock();
        // the wish of the user, so it counts from new
        inner.tries.remove(&pair.screen);
        connect(&self.shared, inner, pair, how)
    }

    /// It stays disconnected until you connect it, or until its cable was out.
    pub fn disconnect(&self, number: u32) -> Result<(), String> {
        let mut inner = self.shared.lock();
        let slot = inner.slot(number)?;
        slot.again = false;
        slot.phase = Phase::Ending;
        let _ = slot.orders.send(Order::End);
        let screen = slot.pair.screen.clone();
        inner.quiet.insert(screen);
        self.shared.changed(inner);
        Ok(())
    }

    /// Returns at once. [`Center::look`] says later what became of it.
    pub fn start(&self, number: u32, id: &str) -> Result<(), String> {
        let mut inner = self.shared.lock();
        if inner.changes(id) {
            return Err(format!("{id} is just being changed"));
        }
        let slot = inner.slot(number)?;
        slot.next = Some(id.into());
        slot.order(Order::Start(id.into()));
        self.shared.changed(inner);
        Ok(())
    }

    /// Nor does it start again after the next connection.
    pub fn stop(&self, number: u32) -> Result<(), String> {
        let mut inner = self.shared.lock();
        let slot = inner.slot(number)?;
        slot.next = None;
        slot.order(Order::Stop);
        let screen = slot.pair.screen.clone();
        inner.settings.pushes.entry(screen).or_default().addon = None;
        inner.unsaved = true;
        self.shared.changed(inner);
        Ok(())
    }

    pub fn keep_user_mode(&self, number: u32, on: bool) -> Result<(), String> {
        let mut inner = self.shared.lock();
        let slot = inner.slot(number)?;
        slot.how.user_mode = on;
        slot.order(Order::UserMode(on));
        self.shared.changed(inner);
        Ok(())
    }

    /// Of a Push that is connected: it ends and starts again, with the same add-on.
    pub fn use_sockets(&self, number: u32, sockets: Sockets) -> Result<(), String> {
        let mut inner = self.shared.lock();
        let slot = inner.slot(number)?;
        if slot.model != Model::Push3 {
            return Err("only Push 3 has MIDI sockets".into());
        }
        if slot.phase == Phase::Ending && !slot.again {
            return Err("this Push is not connected any more".into());
        }
        if slot.how.sockets == sockets {
            return Ok(());
        }
        slot.how.sockets = sockets;
        slot.again = true;
        slot.phase = Phase::Starting;
        let _ = slot.orders.send(Order::End);
        let screen = slot.pair.screen.clone();
        inner.settings.pushes.entry(screen).or_default().sockets = sockets;
        inner.unsaved = true;
        self.shared.changed(inner);
        Ok(())
    }

    /// The screen or the pads flash. Another one that flashes ends.
    pub fn identify(&self, which: Which) -> Result<(), String> {
        let mut inner = self.shared.lock();
        let id = match &which {
            Which::Screen(id) | Which::Controls(id) => id.clone(),
        };
        if inner.closing {
            return Err("the app ends".into());
        }
        let mut slots = inner.slots.iter();
        if slots.any(|s| s.pair.screen == id || s.pair.controls == id) {
            return Err("this Push is connected: look at its screen".into());
        }
        let before = inner.flashing.take();
        let unit = inner.controls.iter().find(|c| c.unit == id).cloned();
        let stop = Arc::new(AtomicBool::new(false));
        let (ours, flag) = (self.shared.clone(), stop.clone());
        let flash = move || {
            stopped(before);
            let done = match (&which, unit) {
                (Which::Screen(id), _) => ours.hardware.flash_screen(id, &flag),
                (_, Some(unit)) => ours.hardware.flash_pads(&unit, &flag),
                (_, None) => Err("this Push is not there any more".into()),
            };
            if let Err(why) = done {
                ours.log.add(format!("Identify: {why}"));
            }
            let mut inner = ours.lock();
            let this = |f: &Arc<AtomicBool>| Arc::ptr_eq(f, &flag);
            if inner.flashing.as_ref().is_some_and(this) {
                inner.flashing = None;
            }
            ours.changed(inner);
        };
        let thread = thread::Builder::new().name("identify".into());
        thread.spawn(flash).map_err(|e| e.to_string())?;
        inner.flashing = Some(stop);
        self.shared.changed(inner);
        Ok(())
    }

    /// Waits 1 second at most for another picture than `since`. None: there is no new one.
    pub fn picture(&self, number: u32, since: u64) -> Result<Option<(u64, Vec<u8>)>, String> {
        let pictures = self.shared.lock().slot(number)?.pictures.clone();
        Ok(pictures.after(since))
    }

    /// `.gif`, or with ffmpeg `.mp4` or `.mov`.
    pub fn record(&self, number: u32, file: &Path) -> Result<(), String> {
        let mut inner = self.shared.lock();
        let slot = inner.slot(number)?;
        if slot.recording.is_some() {
            return Err("this Push is being recorded".into());
        }
        slot.recording = Some(file.into());
        let cell = slot.recorder.clone();
        drop(inner);
        let (ours, of) = (self.shared.clone(), Arc::downgrade(&cell));
        let ended = move |why| {
            ours.log.add(why);
            let mut inner = ours.lock();
            let mut slots = inner.slots.iter_mut();
            if let Some(slot) = slots.find(|s| Arc::downgrade(&s.recorder).ptr_eq(&of)) {
                slot.recording = None;
            }
            ours.changed(inner);
        };
        let ffmpeg = programs::find("ffmpeg").map_or("ffmpeg".into(), OsString::from);
        let recorder = Recorder::with(file, &ffmpeg, ended);
        let mut inner = self.shared.lock();
        let slot = inner.slot(number);
        let slot = slot.map(|s| (Arc::ptr_eq(&s.recorder, &cell), s));
        let done = match (recorder, slot) {
            (Ok(recorder), Ok((true, _))) => {
                *lock(&cell) = Some(recorder);
                Ok(())
            }
            (Ok(recorder), _) => {
                drop(inner);
                let _ = recorder.close();
                return Err("this Push is not connected any more".into());
            }
            (Err(why), slot) => {
                if let Ok((true, slot)) = slot {
                    slot.recording = None;
                }
                Err(why)
            }
        };
        self.shared.changed(inner);
        done
    }

    /// Waits for the end of the file.
    pub fn stop_recording(&self, number: u32) -> Result<(), String> {
        let cell = self.shared.lock().slot(number)?.recorder.clone();
        file_it(&self.shared, &cell);
        let mut inner = self.shared.lock();
        if let Ok(slot) = inner.slot(number) {
            slot.recording = None;
        }
        self.shared.changed(inner);
        Ok(())
    }

    /// Ask at the start for newer versions?
    pub fn set_check(&self, on: bool) {
        let mut inner = self.shared.lock();
        inner.settings.check = on;
        inner.unsaved = true;
        self.shared.changed(inner);
    }

    /// Ends all Pushes at the same time: their lights are off then. Waits 6 seconds, and 11 more for
    /// recordings. False: not all have ended.
    pub fn close(&self) -> bool {
        let shared = &self.shared;
        let mut inner = shared.lock();
        inner.closing = true;
        for slot in &mut inner.slots {
            slot.again = false;
            slot.phase = Phase::Ending;
            let _ = slot.orders.send(Order::End);
        }
        if let Some(stop) = &inner.flashing {
            stop.store(true, Ordering::Relaxed);
        }
        inner.changes += 1;
        shared.bell.notify_all();
        shared.end.notify_all();
        let begin = Instant::now();
        loop {
            // an install that is cut off can leave nothing in place of the old add-on
            let changes = matches!(inner.changing, Some(Some(_)));
            let busy = !inner.slots.is_empty() || inner.flashing.is_some() || changes;
            let files = inner.slots.iter().any(|s| s.recording.is_some());
            let most = if files { END + FILE } else { END };
            // the clerk writes the last lines
            if (!busy && inner.clerk_done) || begin.elapsed() > most {
                return !busy;
            }
            let woke = shared.bell.wait_timeout(inner, Duration::from_millis(100));
            inner = woke.unwrap_or_else(PoisonError::into_inner).0;
        }
    }
}

impl Drop for Center {
    fn drop(&mut self) {
        self.close();
    }
}

impl Slot {
    fn order(&mut self, order: Order) {
        // while it starts again, `next` and `how` say it all
        if !self.again {
            self.sent += self.orders.send(order).is_ok() as u64;
        }
    }
}

fn push_view(s: &Slot) -> PushView {
    let name = |usual| port(usual, s.number).unwrap_or_else(|| usual.into());
    PushView {
        number: s.number,
        name: s.model.name().into(),
        phase: s.phase,
        addon: s.state.addon.clone(),
        failed: s
            .state
            .failed
            .clone()
            .map(|(name, why)| Failed { name, why }),
        keep_user_mode: s.how.user_mode,
        in_user_mode: s.state.in_user_mode,
        has_screen: s.state.has_screen,
        allow: s.state.not_allowed.then(|| push_host::pick::ALLOW.into()),
        has_live: s.state.has_live,
        sockets: (s.model == Model::Push3).then_some(s.how.sockets),
        midi_out: name(OUT),
        midi_in: name(IN),
        mirror: s.mirror.clone(),
        recording: s.recording.as_ref().map(|f| f.display().to_string()),
    }
}

/// Of our MIDI ports. None: the usual one.
fn port(usual: &str, number: u32) -> Option<String> {
    (number > 1).then(|| format!("{usual} {number}"))
}

fn connect(
    shared: &Arc<Shared>,
    mut inner: MutexGuard<Inner>,
    pair: Pair,
    how: How,
) -> Result<u32, String> {
    let Pair { screen, controls } = &pair;
    if inner.closing {
        return Err("the app ends".into());
    }
    let mut slots = inner.slots.iter();
    if slots.any(|s| s.pair.screen == *screen || s.pair.controls == *controls) {
        return Err("this Push is connected already".into());
    }
    let unit = inner.screens.iter().find(|u| u.id == *screen);
    let midi = inner.controls.iter().find(|c| c.unit == *controls);
    let (Some(unit), Some(midi)) = (unit, midi) else {
        return Err("this Push is not there any more".into());
    };
    push_host::pick::same_push(unit.model, midi.model)?;
    if unclear(midi) {
        return Err(format!(
            "two Pushes have the MIDI name {controls:?}, so we cannot say which is which. \
             Unplug one of them"
        ));
    }
    let model = unit.model;
    let taken = |n: &u32| inner.slots.iter().any(|s| s.number == *n);
    let number = (1..).find(|n| !taken(n)).unwrap_or(1);
    let how = How {
        sockets: match model {
            Model::Push3 => how.sockets,
            Model::Push2 => Sockets::default(),
        },
        ..how
    };
    let saved = inner.settings.pushes.entry(screen.clone()).or_default();
    saved.sockets = how.sockets;
    let addon = saved.addon.clone().filter(|_| !how.user_mode);
    inner.unsaved = true;
    // End would wait here for the first session
    let (orders, _) = channel();
    inner.slots.push(Slot {
        number,
        model,
        pair: pair.clone(),
        how,
        phase: Phase::Starting,
        state: State::default(),
        orders,
        sent: 0,
        next: addon,
        again: true,
        pictures: Arc::default(),
        mirror: None,
        recorder: Cell::default(),
        recording: None,
    });
    inner.slots.sort_by_key(|s| s.number);
    inner.quiet.remove(screen);
    inner.away.remove(screen);
    inner.problems.remove(screen);
    let ours = shared.clone();
    let started = thread::Builder::new()
        .name(format!("push {number}"))
        .spawn(move || sessions(&ours, number));
    if let Err(e) = started {
        inner.slots.retain(|s| s.number != number);
        return Err(e.to_string());
    }
    shared.changed(inner);
    Ok(number)
}

/// Ends a flash, and waits until it has let go of the screen.
fn stopped(flash: Option<Arc<AtomicBool>>) {
    let Some(flash) = flash else { return };
    flash.store(true, Ordering::Relaxed);
    let begin = Instant::now();
    // its thread has one, and maybe the list
    let weak = Arc::downgrade(&flash);
    drop(flash);
    while weak.strong_count() > 0 && begin.elapsed().as_secs() < 2 {
        thread::sleep(Duration::from_millis(10));
    }
}

/// How a session has ended, with a panic as a fault.
type Done = Result<Ended, String>;

/// One Push, until it is no longer connected.
fn sessions(shared: &Arc<Shared>, number: u32) {
    let mut mirror = None;
    let flash = shared.lock().flashing.clone();
    stopped(flash);
    let begin = Instant::now();
    let done = loop {
        let Some(done) = one_session(shared, number, &mut mirror) else {
            break Ok(Ended::Asked);
        };
        let mut inner = shared.lock();
        let again = inner.slot(number).is_ok_and(|s| s.again);
        if !again || done != Ok(Ended::Asked) {
            break done;
        }
    };
    let cell = shared.lock().slot(number).map(|s| s.recorder.clone());
    if let Ok(cell) = cell {
        file_it(shared, &cell);
    }
    let mut inner = shared.lock();
    let Some(n) = inner.slots.iter().position(|s| s.number == number) else {
        return;
    };
    let slot = inner.slots.remove(n);
    let (name, screen) = (slot.model.name(), slot.pair.screen);
    match done {
        Ok(Ended::Asked) => shared.log.add(format!("{name}: disconnected")),
        Ok(Ended::Gone) => {
            if !inner.quiet.contains(&screen) {
                inner.away.insert(screen, slot.how);
            }
        }
        Err(why) => {
            shared.log.add(format!("{name}: {why}"));
            let tries = inner.tries.entry(screen.clone()).or_default();
            *tries = if begin.elapsed() > RAN { 1 } else { *tries + 1 };
            if *tries < TRIES && !inner.quiet.contains(&screen) {
                inner.away.insert(screen.clone(), slot.how);
            } else {
                inner.quiet.insert(screen.clone());
            }
            inner.problems.insert(screen, why);
        }
    }
    shared.changed(inner);
}

/// None: it is not wanted any more.
fn one_session(shared: &Arc<Shared>, number: u32, mirror: &mut Option<Mirror>) -> Option<Done> {
    let (send, orders) = channel();
    let mut inner = shared.lock();
    let next = inner.slot(number).ok()?.next.clone();
    let next = next.filter(|id| {
        let changes = inner.changes(id);
        if changes {
            let line = format!("{id} is just being changed, so it does not start by itself");
            shared.log.add(line);
        }
        !changes
    });
    let slot = inner.slot(number).ok()?;
    if !slot.again {
        return None;
    }
    slot.next = next;
    (slot.again, slot.orders, slot.sent) = (false, send, 0);
    slot.state = State::default();
    let way = |socket, usual| match socket {
        true => Way::Socket(port(usual, number)),
        false => Way::Port(port(usual, number)),
    };
    let options = session::Options {
        addon: slot.next.clone(),
        device: Some(slot.pair.screen.clone()),
        midi: Some(slot.pair.controls.clone()),
        user_mode: slot.how.user_mode,
        midi_out: way(slot.how.sockets.midi_out, OUT),
        midi_in: way(slot.how.sockets.midi_in, IN),
    };
    let (pictures, cell) = (slot.pictures.clone(), slot.recorder.clone());
    let name = slot.model.name();
    drop(inner);
    if mirror.is_none() {
        *mirror = PORTS
            .into_iter()
            .find_map(|port| Mirror::of(pictures.clone(), port).ok());
        let address = mirror.as_ref().map(|m| format!("http://{}", m.address()));
        if let Ok(slot) = shared.lock().slot(number) {
            slot.mirror = address;
        }
    }
    let ours = shared.clone();
    let say = Arc::new(move |line: String| ours.say(format!("{name}: {line}")));
    let mut show = |c: &Canvas| {
        pictures.show(c);
        if let Some(recorder) = &mut *lock(&cell) {
            recorder.show(c);
        }
    };
    let mut tell = |state: &State| told(shared, number, state);
    let job = Job {
        folder: shared.options.folder.clone(),
        built_in: shared.options.built_in.clone(),
        options,
        orders: &orders,
        say,
        show: &mut show,
        tell: &mut tell,
    };
    let run = catch_unwind(AssertUnwindSafe(|| shared.hardware.run(job)));
    Some(run.unwrap_or_else(|_| Err("a fault in the app has ended it".into())))
}

fn told(shared: &Shared, number: u32, state: &State) {
    let mut inner = shared.lock();
    let Ok(slot) = inner.slot(number) else { return };
    slot.state = state.clone();
    if slot.phase == Phase::Starting && !slot.again {
        slot.phase = Phase::Running;
    }
    // else a newer wish is on its way
    let newest = slot.sent == state.orders && !slot.again;
    if newest {
        slot.next = state.addon.clone();
    }
    if let Some(addon) = state.addon.as_ref().filter(|_| newest) {
        let screen = slot.pair.screen.clone();
        let saved = inner.settings.pushes.entry(screen).or_default();
        if saved.addon.as_ref() != Some(addon) {
            saved.addon = Some(addon.clone());
            inner.unsaved = true;
        }
    }
    shared.changed(inner);
}

/// Ends a recording, if there is one.
fn file_it(shared: &Shared, cell: &Cell) {
    let recorder = lock(cell).take();
    let Some(recorder) = recorder else { return };
    shared.log.add(match recorder.close() {
        Ok(r) => {
            let missing = match r.left_out {
                0 => String::new(),
                n => format!(". This computer was too slow for {n} pictures"),
            };
            let time = r.time.as_secs_f64();
            format!("{}: {time:.1} seconds{missing}", r.file.display())
        }
        Err(why) => why,
    });
}

/// Looks for Pushes. A look that hangs holds nobody.
fn watch(shared: &Arc<Shared>, every: Duration) {
    let mut looks = 0u32;
    loop {
        look_around(shared);
        // the terminal program can install too
        looks += 1;
        if looks.is_multiple_of(5) {
            shared.read_addons();
        }
        let inner = shared.lock();
        if inner.closing {
            return;
        }
        let _ = shared.end.wait_timeout(inner, every);
    }
}

fn look_around(shared: &Arc<Shared>) {
    let screens = shared.hardware.screens();
    let new = screens.as_ref().is_ok_and(|all| {
        let inner = shared.lock();
        let used = |id: &str| inner.slots.iter().any(|s| s.pair.screen == id);
        all.iter().any(|u| !used(&u.id))
    });
    // a look at MIDI costs more, and without a free screen nobody needs it
    let controls = new.then(|| shared.hardware.controls()).transpose();
    let mut inner = shared.lock();
    let (screens, controls) = match (screens, controls) {
        (Ok(screens), Ok(controls)) => {
            if inner.trouble.take().is_some() {
                inner.changes += 1;
            }
            (screens, controls)
        }
        (Err(why), _) | (_, Err(why)) => {
            if inner.trouble.as_ref() != Some(&why) {
                shared.log.add(format!("Looking for a Push: {why}"));
                inner.trouble = Some(why);
                shared.changed(inner);
            }
            return;
        }
    };
    let there = |id: &String| screens.iter().any(|u| u.id == *id);
    inner.quiet.retain(there);
    inner.tries.retain(|id, _| there(id));
    inner.problems.retain(|id, _| there(id));
    let controls = controls.unwrap_or_else(|| match new || !screens.is_empty() {
        true => inner.controls.clone(),
        false => Vec::new(),
    });
    let changed = inner.screens != screens || inner.controls != controls;
    (inner.screens, inner.controls) = (screens, controls);
    let used = |id: &str| inner.slots.iter().any(|s| s.pair.screen == id);
    let pairs: Vec<Pair> = clear(&inner.screens, &inner.controls)
        .into_iter()
        .map(|(_, pair)| pair)
        .filter(|p| !used(&p.screen))
        .collect();
    let steady = std::mem::replace(&mut inner.steady, pairs.clone());
    // the cable of one is out: the other one is not a stand-in, Live can have it
    let only = inner.screens.len() == 1 && inner.slots.is_empty() && inner.away.is_empty();
    let wanted: Vec<(Pair, How)> = pairs
        .into_iter()
        // twice in a row: its parts do not all come at once
        .filter(|p| steady.contains(p) && !inner.quiet.contains(&p.screen))
        .filter_map(|p| {
            let away = inner.away.get(&p.screen).copied();
            let saved = inner.settings.pushes.get(&p.screen);
            let usual = How {
                user_mode: false,
                sockets: saved.map(|s| s.sockets).unwrap_or_default(),
            };
            let how = away.or(only.then_some(usual))?;
            Some((p, how))
        })
        .collect();
    match changed {
        true => shared.changed(inner),
        false => drop(inner),
    }
    for (pair, how) in wanted {
        if let Err(why) = connect(shared, shared.lock(), pair, how) {
            shared.say(why);
        }
    }
}

/// Files and news, so that nobody else waits for a disk or a window.
fn clerk(shared: &Shared, news: impl Fn()) {
    let folder = &shared.options.folder;
    let mut file = log::open(folder.path());
    let (mut seen, mut written) = (0, 0);
    loop {
        let mut inner = shared.lock();
        while inner.changes == seen && !inner.unsaved && !inner.closing {
            inner = shared
                .bell
                .wait(inner)
                .unwrap_or_else(PoisonError::into_inner);
        }
        seen = inner.changes;
        let unsaved = std::mem::take(&mut inner.unsaved);
        let settings = unsaved.then(|| inner.settings.clone());
        let last = inner.closing && inner.slots.is_empty() && inner.flashing.is_none();
        drop(inner);
        if let Some(Err(e)) = settings.map(|s| s.save(folder)) {
            shared.log.add(format!("The settings are not saved: {e}"));
        }
        let lines = shared.log.after(written);
        if let (Some(file), Some(newest)) = (&mut file, lines.last()) {
            log::write(file, &lines);
            written = newest.number;
        }
        if last {
            shared.lock().clerk_done = true;
            shared.bell.notify_all();
            return;
        }
        news();
        thread::sleep(CALM);
    }
}
