//! All of the center, with made-up Pushes and a made-up GitHub.

use push_center::*;
use push_draw::Canvas;
use push_host::folder::Folder;
use push_host::session::{Ended, Order, State, Way};
use push_tether::{MidiUnit, Model, Named, Role, Unit};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
struct World {
    screens: Vec<Unit>,
    controls: Vec<MidiUnit>,
    /// What each session got: add-on, name of its MIDI output, User Mode.
    began: Vec<(Option<String>, Way, bool)>,
    /// Lights that burn.
    lit: Vec<String>,
    flashes: Vec<String>,
    panics: bool,
    /// Sessions end with this fault at once.
    fault: Option<String>,
    /// No right to open a screen.
    not_allowed: bool,
    /// Sessions need so long for their end.
    slow: Duration,
}

#[derive(Clone, Default)]
struct Made(Arc<Mutex<World>>);

impl Made {
    fn plug(&self, model: Model, id: &str, midi: &str) {
        let mut w = self.0.lock().unwrap();
        w.screens.push(Unit {
            model,
            serial: Some(id.into()),
            id: id.into(),
            at: "usb:1.1".into(),
        });
        let named = |port| Named {
            name: midi.into(),
            port,
        };
        let twice = w.controls.iter_mut().find(|c| c.unit == midi);
        if let Some(c) = twice {
            c.cables[0].ambiguous = true;
            return;
        }
        w.controls.push(MidiUnit {
            unit: midi.into(),
            model,
            cables: vec![push_tether::Pair {
                unit: midi.into(),
                role: Role::Live,
                model,
                input: named(0),
                output: Some(named(0)),
                ambiguous: false,
            }],
        });
    }

    fn pull(&self, id: &str, midi: &str) {
        let mut w = self.0.lock().unwrap();
        w.screens.retain(|u| u.id != id);
        w.controls.retain(|c| c.unit != midi);
    }

    fn world(&self) -> std::sync::MutexGuard<'_, World> {
        self.0.lock().unwrap()
    }
}

struct Light(Made, String);

impl Drop for Light {
    fn drop(&mut self) {
        self.0.world().lit.retain(|l| *l != self.1);
    }
}

impl Hardware for Made {
    fn screens(&self) -> Result<Vec<Unit>, String> {
        Ok(self.world().screens.clone())
    }

    fn controls(&self) -> Result<Vec<MidiUnit>, String> {
        Ok(self.world().controls.clone())
    }

    fn run(&self, job: Job) -> Result<Ended, String> {
        let id = job.options.device.clone().unwrap();
        let mut state = State {
            addon: job.options.addon.clone(),
            keep_user_mode: job.options.user_mode,
            has_screen: true,
            has_live: true,
            ..State::default()
        };
        let slow = {
            let mut w = self.world();
            let o = &job.options;
            let began = (o.addon.clone(), o.midi_out.clone(), o.user_mode);
            w.began.push(began);
            if let Some(why) = &w.fault {
                return Err(why.clone());
            }
            state.has_screen = !w.not_allowed;
            state.not_allowed = w.not_allowed;
            w.lit.push(id.clone());
            w.slow
        };
        let _light = Light(self.clone(), id.clone());
        (job.tell)(&state);
        (job.say)("running".into());
        let canvas = Canvas::new(960, 160);
        loop {
            (job.show)(&canvas);
            match job.orders.recv_timeout(Duration::from_millis(5)) {
                Ok(Order::End) => {
                    std::thread::sleep(slow);
                    return Ok(Ended::Asked);
                }
                Ok(order) => {
                    match order {
                        Order::Start(id) if id == "panics" => panic!("made up"),
                        Order::Start(id) if id == "bad" => {
                            state.addon = None;
                            state.failed = Some((id, "no".into()));
                        }
                        Order::Start(id) => (state.addon, state.failed) = (Some(id), None),
                        Order::Stop => (state.addon, state.failed) = (None, None),
                        Order::UserMode(on) => state.keep_user_mode = on,
                        Order::End => {}
                    }
                    state.orders += 1;
                    (job.tell)(&state);
                }
                Err(_) => {}
            }
            if self.world().panics {
                panic!("made up");
            }
            if !self.world().screens.iter().any(|u| u.id == id) {
                return Ok(Ended::Gone);
            }
        }
    }

    fn flash_screen(&self, id: &str, stop: &AtomicBool) -> Result<(), String> {
        self.world().flashes.push(id.into());
        self.world().lit.push(format!("flash {id}"));
        let _light = Light(self.clone(), format!("flash {id}"));
        while !stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    }

    fn flash_pads(&self, unit: &MidiUnit, stop: &AtomicBool) -> Result<(), String> {
        self.flash_screen(&unit.unit, stop)
    }
}

struct Room {
    made: Made,
    path: PathBuf,
    center: Option<Center>,
    news: Arc<AtomicU32>,
    catalog: String,
}

fn room() -> Room {
    static N: AtomicU32 = AtomicU32::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("push-center-{}-{n}", std::process::id()));
    std::fs::create_dir_all(path.join("ours")).unwrap();
    Room {
        made: Made::default(),
        path,
        center: None,
        news: Arc::default(),
        // nobody is there
        catalog: "http://127.0.0.1:9/catalog.json".into(),
    }
}

impl Room {
    fn folder(&self) -> Folder {
        Folder::at(self.path.join("ours"))
    }

    fn open(&mut self) {
        self.center = None;
        let built_in = modules::built_in().unwrap();
        let mut options = Options::new(self.folder(), built_in, "0.1.0");
        options.every = Duration::from_millis(10);
        options.catalog = self.catalog.clone();
        let news = self.news.clone();
        let tell = move || _ = news.fetch_add(1, Ordering::Relaxed);
        self.center = Some(Center::new(options, self.made.clone(), tell).unwrap());
    }

    fn c(&self) -> &Center {
        self.center.as_ref().unwrap()
    }

    fn look(&self) -> Overview {
        self.c().look()
    }

    fn until(&self, what: &str, good: impl Fn(&Overview) -> bool) -> Overview {
        let begin = Instant::now();
        loop {
            let now = self.look();
            if good(&now) {
                return now;
            }
            let late = begin.elapsed().as_secs() >= 10;
            assert!(!late, "{what}: {now:#?}\n{:#?}", self.c().log(0));
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// One Push runs.
    fn runs(&self) -> PushView {
        let all = self.until("no Push runs", |o| {
            o.pushes.len() == 1 && o.pushes[0].phase == Phase::Running
        });
        all.pushes[0].clone()
    }

    /// Long enough for some looks.
    fn wait(&self) {
        std::thread::sleep(Duration::from_millis(150));
    }

    fn addon(&self, id: &str, version: &str) -> PathBuf {
        let dir = self.path.join("from").join(id);
        std::fs::create_dir_all(&dir).unwrap();
        let text = manifest(id, version);
        std::fs::write(dir.join("manifest.json"), text).unwrap();
        dir
    }
}

fn manifest(id: &str, version: &str) -> String {
    format!(r#"{{"id":"{id}","name":"N","version":"{version}","exec":"x"}}"#)
}

impl Drop for Room {
    fn drop(&mut self) {
        self.center = None;
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[test]
fn a_screen_that_we_may_not_open() {
    let mut r = room();
    r.made.plug(Model::Push3, "a", P3);
    r.open();
    r.until("no Push", |o| o.free.len() == 1);
    r.c().connect(pair("a", P3), How::default()).unwrap();
    assert_eq!(r.runs().allow, None);
    r.c().disconnect(1).unwrap();
    r.until("it runs on", |o| o.pushes.is_empty());
    r.made.world().not_allowed = true;
    r.c().connect(pair("a", P3), How::default()).unwrap();
    let push = r.runs();
    assert!(!push.has_screen);
    assert!(push.allow.unwrap().contains("udevadm"));
}

fn pair(screen: &str, controls: &str) -> Pair {
    Pair {
        screen: screen.into(),
        controls: controls.into(),
    }
}

const P2: &str = "Ableton Push 2";
const P3: &str = "Ableton Push 3";

#[test]
fn connects_one_by_itself_but_not_after_disconnect() {
    let mut r = room();
    r.made.plug(Model::Push3, "a", P3);
    r.open();
    let push = r.runs();
    assert_eq!((push.name.as_str(), push.number), ("Push 3", 1));
    assert_eq!(push.addon, None, "the first time");
    assert!(
        push.mirror
            .is_none_or(|m| m.starts_with("http://127.0.0.1:779"))
    );
    assert!(r.news.load(Ordering::Relaxed) > 0);
    r.c().disconnect(1).unwrap();
    r.until("gone", |o| o.pushes.is_empty());
    r.wait();
    let now = r.look();
    assert!(now.pushes.is_empty() && now.free.len() == 1);
    // but the user can
    r.c()
        .connect(now.free[0].pair.clone(), How::default())
        .unwrap();
    r.runs();
    // and a cable that was out counts as new
    r.c().disconnect(1).unwrap();
    r.until("gone", |o| o.pushes.is_empty());
    r.made.pull("a", P3);
    r.until("unplugged", |o| o.free.is_empty());
    r.made.plug(Model::Push3, "a", P3);
    r.runs();
}

#[test]
fn with_two_the_user_chooses() {
    let mut r = room();
    r.made.plug(Model::Push3, "a", P3);
    r.made.plug(Model::Push2, "b", P2);
    r.open();
    let now = r.until("two are free", |o| o.free.len() == 2);
    assert!(now.free[0].sockets.is_none() && now.free[1].sockets.is_some());
    r.wait();
    assert!(r.look().pushes.is_empty());
    let c = r.c();
    assert_eq!(c.connect(pair("a", P3), How::default()), Ok(1));
    assert_eq!(c.connect(pair("b", P2), How::default()), Ok(2));
    assert!(c.connect(pair("a", P3), How::default()).is_err(), "twice");
    let now = r.until("both", |o| {
        o.pushes
            .iter()
            .filter(|p| p.phase == Phase::Running)
            .count()
            == 2
    });
    assert_eq!(now.pushes[1].midi_out, "PushForward Tethered 2");
    let ways: Vec<Way> = r.made.world().began.iter().map(|b| b.1.clone()).collect();
    assert!(ways.contains(&Way::Port(None)));
    assert!(ways.contains(&Way::Port(Some("PushForward Tethered 2".into()))));
    // the number is free again
    c.disconnect(1).unwrap();
    r.until("one", |o| o.pushes.len() == 1);
    assert_eq!(c.connect(pair("a", P3), How::default()), Ok(1));
}

#[test]
fn two_of_one_model_are_never_a_guess() {
    let mut r = room();
    r.made.plug(Model::Push3, "a", P3);
    r.made.plug(Model::Push3, "b", P3);
    r.open();
    let now = r.until("both", |o| o.screens.len() == 2);
    assert!(now.free.is_empty() && now.controls.len() == 1 && now.controls[0].unclear);
    let why = r.c().connect(pair("a", P3), How::default()).unwrap_err();
    assert!(why.contains("two Pushes"), "{why}");
}

#[test]
fn parts_of_two_models_are_refused() {
    let mut r = room();
    r.made.plug(Model::Push3, "a", P3);
    r.made.plug(Model::Push2, "b", P2);
    r.open();
    r.until("two", |o| o.free.len() == 2);
    assert!(r.c().connect(pair("a", P2), How::default()).is_err());
    assert!(r.c().connect(pair("c", P2), How::default()).is_err());
}

#[test]
fn comes_back_after_the_cable_with_its_addon() {
    let mut r = room();
    r.made.plug(Model::Push3, "a", P3);
    r.made.plug(Model::Push2, "b", P2);
    r.open();
    r.until("two", |o| o.free.len() == 2);
    r.c().connect(pair("a", P3), How::default()).unwrap();
    r.runs();
    r.c().start(1, "seq").unwrap();
    r.until("seq", |o| o.pushes[0].addon.as_deref() == Some("seq"));
    r.made.pull("a", P3);
    r.until("gone", |o| o.pushes.is_empty());
    r.wait();
    assert!(r.look().pushes.is_empty(), "the other one is no stand-in");
    r.made.plug(Model::Push3, "a", P3);
    assert_eq!(
        r.runs().addon.as_deref(),
        Some("seq"),
        "though there are two"
    );
}

#[test]
fn the_last_addon_starts_but_not_in_user_mode() {
    let mut r = room();
    r.made.plug(Model::Push3, "a", P3);
    r.open();
    r.runs();
    r.c().start(1, "keys").unwrap();
    r.until("keys", |o| o.pushes[0].addon.is_some());
    r.open();
    assert_eq!(r.runs().addon.as_deref(), Some("keys"));
    let c = r.c();
    c.disconnect(1).unwrap();
    r.until("gone", |o| o.pushes.is_empty());
    let how = How {
        user_mode: true,
        ..How::default()
    };
    c.connect(pair("a", P3), how).unwrap();
    let push = r.runs();
    assert!(push.addon.is_none() && push.keep_user_mode);
    // off at each start of the app
    r.open();
    let push = r.runs();
    assert!(push.addon.is_some() && !push.keep_user_mode);
    // the user has stopped it
    r.c().stop(1).unwrap();
    r.until("none", |o| o.pushes[0].addon.is_none());
    r.open();
    assert_eq!(r.runs().addon, None);
}

#[test]
fn the_sockets_change_while_it_runs() {
    let mut r = room();
    r.made.plug(Model::Push3, "a", P3);
    r.open();
    r.runs();
    r.c().start(1, "seq").unwrap();
    r.until("seq", |o| o.pushes[0].addon.is_some());
    let out = Sockets {
        midi_out: true,
        midi_in: false,
    };
    r.c().use_sockets(1, out).unwrap();
    r.until("again", |o| {
        r.made.world().began.len() == 2 && o.pushes[0].addon.is_some()
    });
    let last = r.made.world().began.last().unwrap().clone();
    assert_eq!(
        (last.0.as_deref(), last.1),
        (Some("seq"), Way::Socket(None))
    );
    r.open();
    assert_eq!(r.runs().sockets, Some(out), "saved");
}

#[test]
fn a_panic_in_one_leaves_the_other() {
    let mut r = room();
    r.made.plug(Model::Push3, "a", P3);
    r.made.plug(Model::Push2, "b", P2);
    r.open();
    r.until("two", |o| o.free.len() == 2);
    r.c().connect(pair("a", P3), How::default()).unwrap();
    r.c().connect(pair("b", P2), How::default()).unwrap();
    r.until("both", |_| r.made.world().lit.len() == 2);
    r.c().start(1, "panics").unwrap();
    // it comes back by itself
    r.until("again", |_| r.made.world().began.len() == 3);
    let now = r.until("both", |o| o.pushes.len() == 2);
    assert_eq!(now.pushes[1].phase, Phase::Running);
}

#[test]
fn a_push_that_never_works_is_left_alone() {
    let mut r = room();
    r.made.plug(Model::Push3, "a", P3);
    r.made.world().fault = Some("no picture".into());
    r.open();
    let now = r.until("3 tries", |o| {
        r.made.world().began.len() == 3 && o.pushes.is_empty()
    });
    assert_eq!(now.free[0].why.as_deref(), Some("no picture"));
    r.wait();
    assert_eq!(r.made.world().began.len(), 3);
    r.made.world().fault = None;
    r.c().connect(pair("a", P3), How::default()).unwrap();
    r.runs();
}

#[test]
fn close_waits_for_all_and_the_lights_are_off() {
    let mut r = room();
    r.made.plug(Model::Push3, "a", P3);
    r.made.plug(Model::Push2, "b", P2);
    r.made.world().slow = Duration::from_millis(400);
    r.open();
    r.until("two", |o| o.free.len() == 2);
    r.c().identify(Which::Screen("b".into())).unwrap();
    r.c().identify(Which::Controls(P2.into())).unwrap();
    r.until("flashes", |_| r.made.world().flashes.len() == 2);
    r.c().connect(pair("a", P3), How::default()).unwrap();
    r.runs();
    assert!(r.c().identify(Which::Screen("a".into())).is_err());
    r.c().identify(Which::Screen("b".into())).unwrap();
    r.until("flash", |_| r.made.world().lit.len() == 2);
    let begin = Instant::now();
    assert!(r.c().close());
    assert!(r.made.world().lit.is_empty());
    assert!(begin.elapsed() < Duration::from_secs(3));
    assert!(r.c().connect(pair("b", P2), How::default()).is_err());
    let log = std::fs::read_to_string(r.path.join("ours/logs/app.log")).unwrap();
    assert!(log.contains("Push 3: running") && log.contains("disconnected"));
}

#[test]
fn records_and_ends_the_file_at_the_end() {
    let mut r = room();
    r.made.plug(Model::Push3, "a", P3);
    r.open();
    r.runs();
    let file = r.path.join("one.gif");
    r.c().record(1, &file).unwrap();
    assert!(r.c().record(1, &file).is_err(), "twice");
    r.wait();
    r.c().stop_recording(1).unwrap();
    assert!(r.look().pushes[0].recording.is_none() && file.exists());
    assert!(r.c().record(1, &r.path.join("x.txt")).is_err());
    assert!(r.look().pushes[0].recording.is_none());
    let file = r.path.join("two.gif");
    r.c().record(1, &file).unwrap();
    r.wait();
    assert!(r.c().close());
    // the end of a GIF
    assert_eq!(std::fs::read(&file).unwrap().last(), Some(&0x3b));
    assert!(r.c().picture(1, 0).is_err());
}

#[test]
fn settings_that_are_damaged_or_of_the_go_app() {
    let mut r = room();
    let old = r.path.join("push-tethered-app");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("settings.json"), r#"{"noUpdateCheck":true}"#).unwrap();
    r.open();
    assert!(!r.look().check);
    r.c().set_check(true);
    r.open();
    assert!(r.look().check, "read once");
    r.center = None;
    std::fs::write(r.path.join("ours/app.json"), "{").unwrap();
    r.open();
    assert!(r.look().check);
}

#[test]
fn an_addon_that_runs_stays_as_it_is() {
    let mut r = room();
    r.made.plug(Model::Push3, "a", P3);
    r.open();
    r.runs();
    let from = r.addon("one", "1");
    let c = r.c();
    let done = c.install(Source::Path(from.clone()), false).unwrap();
    assert!(matches!(done, Outcome::Installed { ref id, .. } if id == "one"));
    assert!(r.look().addons.iter().any(|a| a.id == "one"), "at once");
    c.start(1, "one").unwrap();
    // also before the Push has answered
    let why = c.install(Source::Path(from.clone()), true).unwrap_err();
    assert!(why.contains("runs on Push 3"), "{why}");
    r.until("one", |o| o.pushes[0].addon.is_some());
    assert!(c.uninstall("one").is_err());
    let there = c.install(Source::Path(from.clone()), false).unwrap();
    assert_eq!(there, Outcome::There { id: "one".into() });
    // one that does not start holds nothing
    c.start(1, "bad").unwrap();
    r.until("failed", |o| o.pushes[0].failed.is_some());
    c.install(Source::Path(from), true).unwrap();
    c.uninstall("one").unwrap();
    assert!(!r.look().addons.iter().any(|a| a.id == "one"));
    assert!(!r.look().changing);
}

type Pages = Arc<Mutex<HashMap<String, Vec<u8>>>>;

/// A catalog and a GitHub on this computer. Gives the paths that were asked for.
fn github(r: &mut Room) -> Arc<Mutex<Vec<String>>> {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let host = format!("http://{}", door.local_addr().unwrap());
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::fast(),
    ));
    let text = manifest("one", "2.0.0");
    let mut head = tar::Header::new_gnu();
    head.set_size(text.len() as u64);
    head.set_mode(0o644);
    tar.append_data(&mut head, "manifest.json", text.as_bytes())
        .unwrap();
    let pages = Pages::default();
    let add = |path: &str, body: Vec<u8>| pages.lock().unwrap().insert(path.into(), body);
    add("/one.tgz", tar.into_inner().unwrap().finish().unwrap());
    add(
        "/catalog.json",
        br#"{"catalog_version":1,"entries":[{"id":"one","name":"One\n two","needs":"Node.js","github_repo":"x/one","asset_name":"one.tgz"},
        {"id":"seq","name":"S","github_repo":"x/seq","asset_name":"s.tgz"}]}"#
            .to_vec(),
    );
    let release = format!(
        r#"{{"tag_name":"v2.0.0","assets":[{{"name":"one.tgz","browser_download_url":"{host}/one.tgz"}}]}}"#
    );
    add("/repos/x/one/releases/latest", release.into());
    add(
        "/repos/federico-pepe/push-forward-tethered/releases?per_page=30",
        br#"[{"tag_name":"v9.0.0","html_url":"https://github.com/x","assets":[]}]"#.to_vec(),
    );
    let asked = Arc::new(Mutex::new(Vec::new()));
    let to = asked.clone();
    std::thread::spawn(move || {
        for guest in door.incoming() {
            let mut guest = guest.unwrap();
            let mut lines = BufReader::new(guest.try_clone().unwrap()).lines();
            let first = lines.next().unwrap().unwrap();
            lines
                .map_while(Result::ok)
                .take_while(|l| !l.is_empty())
                .for_each(drop);
            let path = first.split(' ').nth(1).unwrap().to_owned();
            let page = pages.lock().unwrap().get(&path).cloned();
            let slow = path == "/one.tgz";
            to.lock().unwrap().push(path);
            if slow {
                std::thread::sleep(Duration::from_millis(500));
            }
            let status = page.as_ref().map_or("404 Not Found", |_| "200 OK");
            let body = page.unwrap_or_default();
            let length = body.len();
            let _ = write!(
                guest,
                "HTTP/1.1 {status}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n"
            );
            let _ = guest.write_all(&body);
        }
    });
    r.catalog = format!("{host}/catalog.json");
    asked
}

#[test]
fn the_check_can_be_off() {
    let mut r = room();
    let asked = github(&mut r);
    r.open();
    r.c().set_check(false);
    r.c().check();
    assert!(asked.lock().unwrap().is_empty());
    r.c().set_check(true);
    r.c().check();
    let new = r.look().new_app;
    assert_eq!(new.map(|n| n.version).as_deref(), Some("v9.0.0"));
    // no add-on is there, so nobody asks for one
    assert_eq!(asked.lock().unwrap().len(), 1);
}

#[test]
fn from_the_catalog() {
    let mut r = room();
    let _asked = github(&mut r);
    r.open();
    let from = r.addon("one", "1.0.0");
    r.c().install(Source::Path(from), false).unwrap();
    r.c().check();
    let update = |o: &Overview| {
        let one = o.addons.iter().find(|a| a.id == "one");
        one.and_then(|a| a.update.clone())
    };
    assert_eq!(update(&r.look()).as_deref(), Some("v2.0.0"));
    let shelf = r.c().shop().unwrap();
    assert_eq!(shelf.addons.len(), 1, "seq is ours");
    let one = &shelf.addons[0];
    assert!(one.newer && one.name == "One two" && one.needs == "Node.js");
    let get = |replace| r.c().install(Source::Catalog("one".into()), replace);
    assert_eq!(get(false).unwrap(), Outcome::There { id: "one".into() });
    let Outcome::Installed { version, notes, .. } = get(true).unwrap() else {
        panic!("not installed");
    };
    assert!(version == "2.0.0" && notes.len() == 2, "{notes:?}");
    assert_eq!(update(&r.look()), None);
    assert!(r.c().install(Source::Catalog("../x".into()), true).is_err());
}

#[test]
fn offline_is_no_error_at_the_start() {
    let mut r = room();
    r.open();
    let from = r.addon("one", "1.0.0");
    r.c().install(Source::Path(from), false).unwrap();
    r.c().check();
    let now = r.look();
    assert!(now.new_app.is_none() && now.trouble.is_none());
    assert!(r.c().shop().is_err());
}

#[test]
fn an_addon_that_is_just_replaced_does_not_start_by_itself() {
    let mut r = room();
    let asked = github(&mut r);
    r.made.plug(Model::Push3, "a", P3);
    r.open();
    let from = r.addon("one", "1.0.0");
    r.c().install(Source::Path(from), false).unwrap();
    r.runs();
    r.c().start(1, "one").unwrap();
    r.until("one", |o| o.pushes[0].addon.is_some());
    r.made.pull("a", P3);
    r.until("gone", |o| o.pushes.is_empty());
    std::thread::scope(|s| {
        let get = s.spawn(|| r.c().install(Source::Catalog("one".into()), true));
        r.until("the download", |_| {
            asked.lock().unwrap().iter().any(|p| p == "/one.tgz")
        });
        r.made.plug(Model::Push3, "a", P3);
        let push = r.runs();
        assert!(r.look().changing, "the download is still on its way");
        assert_eq!(push.addon, None);
        assert!(r.c().start(1, "ONE").is_err());
        get.join().unwrap().unwrap();
    });
    r.c().start(1, "one").unwrap();
    r.until("one", |o| o.pushes[0].addon.is_some());
}

#[test]
fn other_capitals_are_the_same_addon() {
    let mut r = room();
    r.made.plug(Model::Push3, "a", P3);
    r.open();
    r.runs();
    let from = r.addon("one", "1");
    r.c().install(Source::Path(from), false).unwrap();
    r.c().start(1, "one").unwrap();
    r.until("one", |o| o.pushes[0].addon.is_some());
    let from = r.path.join("other");
    std::fs::create_dir_all(&from).unwrap();
    std::fs::write(from.join("manifest.json"), manifest("ONE", "2")).unwrap();
    let why = r.c().install(Source::Path(from), true).unwrap_err();
    assert!(why.contains("runs on Push 3"), "{why}");
}

#[test]
fn start_and_then_stop_saves_none() {
    let mut r = room();
    r.made.plug(Model::Push3, "a", P3);
    r.open();
    r.runs();
    for n in 0..50 {
        r.c().start(1, "seq").unwrap();
        r.c().stop(1).unwrap();
        if n % 10 == 9 {
            r.wait();
            r.c().close();
            let text = std::fs::read_to_string(r.path.join("ours/app.json")).unwrap();
            assert!(!text.contains("seq"), "{n}: {text}");
            r.open();
            r.runs();
        }
    }
}
