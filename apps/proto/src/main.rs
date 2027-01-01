//! Tries push-tether on a real Push: pictures, controls, lights, User Mode, MIDI ports, flash.
#![forbid(unsafe_code)]

use push_draw::{Canvas, Rgba, text};
use push_host::desk::{Desk, WHITE};
use push_host::pick::{choose_midi, choose_screen, open_screen, same_push};
use push_tether::{Event, In, Lights, MidiUnit, Out, Role, Surface, UsbError};
use std::error::Error;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 30);
const GREEN: u8 = 11;
const BLUE: u8 = 125;
const FLASH: Duration = Duration::from_secs(4);
const HELP: &str = "proto list
proto run [--device ID] [--midi UNIT] [--seconds N] [--user-mode]
    for two Pushes: --device ID --midi UNIT --device ID --midi UNIT
proto flash --device ID    its screen
proto flash --out N        the pads behind MIDI output N of the list
proto ports [--external] [--seconds N]
    our MIDI ports for other programs, or the MIDI sockets of a Push 3
proto listen [--midi UNIT] [--seconds N]
    each MIDI message of each Push. Sends nothing";

/// For all that runs while lights are on. println! panics when nobody reads any more (Ctrl-C ends
/// `| tee` too), and a second panic on the way out would leave the Push in User Mode.
fn say(line: std::fmt::Arguments) {
    let _ = writeln!(std::io::stdout(), "{line}");
}

type Done = Result<(), Box<dyn Error + Send + Sync>>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options = Options::read(args.get(1..).unwrap_or_default());
    let done = match (args.first().map(String::as_str), options) {
        (Some("list"), Ok(_)) => list(),
        (Some("run"), Ok(o)) => run_all(&o),
        (Some("flash"), Ok(o)) => flash(&o),
        (Some("ports"), Ok(o)) => ports(&o),
        (Some("listen"), Ok(o)) => listen(&o),
        (_, Err(why)) => Err(why.into()),
        _ => Err(HELP.into()),
    };
    if let Err(why) = done {
        eprintln!("{why}");
        std::process::exit(1);
    }
}

fn list() -> Done {
    println!("Screens on USB:");
    for unit in push_tether::list()? {
        println!(
            "  {}  --device {}  ({})",
            unit.model.name(),
            unit.id,
            unit.at
        );
    }
    println!("\nControls on MIDI:");
    for unit in push_tether::units()? {
        println!("  {}  --midi \"{}\"", unit.model.name(), unit.unit);
        for p in &unit.cables {
            let output = match (&p.output, p.ambiguous) {
                (Some(o), _) => format!("out {} {:?}", o.port, o.name),
                (None, true) => "not clear: another Push has this name. Try proto flash".into(),
                (None, false) => "no output found".into(),
            };
            let role = format!("{:?}", p.role);
            println!(
                "    {role:<8} in {} {:?} -> {output}",
                p.input.port, p.input.name
            );
        }
    }
    let (inputs, outputs) = push_tether::ports()?;
    println!("\nAll MIDI ports of this computer:");
    for (kind, names) in [("in ", inputs), ("out", outputs)] {
        for n in names {
            println!("  {kind} {} {:?}", n.port, n.name);
        }
    }
    Ok(())
}

#[derive(Debug, Default, PartialEq)]
struct Options {
    devices: Vec<String>,
    midis: Vec<String>,
    out: Option<usize>,
    seconds: Option<u64>,
    user_mode: bool,
    external: bool,
}

/// Screen and controls: --device and --midi.
type Job<'a> = (Option<&'a str>, Option<&'a str>);

impl Options {
    fn read(args: &[String]) -> Result<Options, String> {
        let mut o = Options::default();
        let mut args = args.iter();
        while let Some(key) = args.next() {
            let mut value = || args.next().cloned().ok_or(HELP);
            match key.as_str() {
                "--user-mode" => o.user_mode = true,
                "--external" => o.external = true,
                "--device" => o.devices.push(value()?),
                "--midi" => o.midis.push(value()?),
                "--out" => o.out = Some(value()?.parse().map_err(|_| HELP)?),
                "--seconds" => o.seconds = Some(value()?.parse().map_err(|_| HELP)?),
                _ => return Err(HELP.into()),
            }
        }
        Ok(o)
    }

    /// Screen and controls that belong together. More than one Push: both for each.
    fn jobs(&self) -> Result<Vec<Job<'_>>, String> {
        let (d, m) = (&self.devices, &self.midis);
        if d.len().max(m.len()) <= 1 {
            return Ok(vec![(
                d.first().map(String::as_str),
                m.first().map(String::as_str),
            )]);
        }
        if d.len() != m.len() {
            return Err("for more than one Push, give --device and --midi for each".into());
        }
        let pairs = d.iter().zip(m);
        Ok(pairs.map(|(d, m)| (Some(&**d), Some(&**m))).collect())
    }
}

fn stopper() -> Result<Arc<AtomicBool>, ctrlc::Error> {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    ctrlc::set_handler(move || flag.store(true, Ordering::Relaxed))?;
    Ok(stop)
}

fn run_all(o: &Options) -> Done {
    let mut jobs = Vec::new();
    for (device, midi) in o.jobs()? {
        let (screen, controls) = (choose_screen(device)?, choose_midi(midi)?);
        same_push(screen.model, controls.model)?;
        jobs.push((screen.id, controls));
    }
    let stop = stopper()?;
    let (stop, seconds, user_mode) = (&*stop, o.seconds, o.user_mode);
    std::thread::scope(|all| {
        let start = |(id, unit)| all.spawn(move || run(id, &unit, stop, seconds, user_mode));
        let threads: Vec<_> = jobs.into_iter().map(start).collect();
        let mut result = Ok(());
        for thread in threads {
            let done = thread.join().unwrap_or(Err("a thread panicked".into()));
            result = result.and(done);
        }
        result
    })
}

fn run(
    id: String,
    unit: &MidiUnit,
    stop: &AtomicBool,
    seconds: Option<u64>,
    user_mode: bool,
) -> Done {
    // first the screen: it says whose the lights are
    let mut screen = open_screen(&id, |line| say(format_args!("{line}")))?.ok();
    let lights = match &screen {
        Some(_) => Lights::Ours,
        None => Lights::NotOurs,
    };
    let (send, events) = mpsc::channel();
    let surface = Surface::open(unit, lights, move |event| _ = send.send(event))?;
    let has_live = surface.has_live();
    let line = Arc::new(|line| say(format_args!("{line}")));
    let mut desk = Desk::new(surface, &unit.unit, line);
    // on while nothing is pressed
    for cc in (20..=27).chain(102..=109) {
        desk.light_button(cc, button_colour(cc, false));
    }
    if user_mode {
        desk.keep_user_mode(true);
    }
    if !has_live {
        say(format_args!(
            "{}: another program holds the Live port. Without --user-mode nothing comes in",
            unit.unit
        ));
    }
    say(format_args!("{}: running, Ctrl-C ends it", unit.unit));

    let mut view = View::new();
    let (mut shown, mut failed, mut seen) = (0_u32, 0_u32, 0_u32);
    let (mut in_a_row, mut result) = (0, Ok(()));
    let mut slowest = Duration::ZERO;
    let start = Instant::now();
    let mut next = start;
    let mut looked = start;
    while !stop.load(Ordering::Relaxed) {
        if seconds.is_some_and(|s| start.elapsed().as_secs() >= s) {
            break;
        }
        for event in events.try_iter() {
            seen += 1;
            view.take(event);
            light(&mut desk, event);
        }
        desk.tick();
        if let Some(screen) = &mut screen {
            view.rate = f64::from(shown) / start.elapsed().as_secs_f64().max(0.001);
            view.draw();
            let before = Instant::now();
            match screen.show(&view.canvas) {
                Ok(()) => {
                    shown += 1;
                    in_a_row = 0;
                }
                Err(UsbError::Gone) => {
                    say(format_args!("{}: the Push is gone", unit.unit));
                    break;
                }
                Err(e) => {
                    failed += 1;
                    in_a_row += 1;
                    say(format_args!("{}: frame not shown: {e}", unit.unit));
                    if in_a_row >= 3 && screen.is_gone() {
                        say(format_args!("{}: the Push is gone", unit.unit));
                        break;
                    }
                    if in_a_row >= 3 {
                        result =
                            Err(format!("{}: the screen takes no frames: {e}", unit.unit).into());
                        break;
                    }
                }
            }
            slowest = slowest.max(before.elapsed());
        } else if looked.elapsed().as_secs() >= 1 {
            looked = Instant::now();
            if !push_tether::list()?.iter().any(|u| u.id == id) {
                say(format_args!("{}: the Push is gone", unit.unit));
                break;
            }
        }
        next += FRAME;
        match next.checked_duration_since(Instant::now()) {
            Some(rest) => std::thread::sleep(rest),
            None => next = Instant::now(), // late: do not catch up
        }
    }
    let rate = f64::from(shown) / start.elapsed().as_secs_f64();
    say(format_args!(
        "{}: frames {shown}, failed {failed}, {rate:.1} a second, slowest {} ms, events {seen}",
        unit.unit,
        slowest.as_millis()
    ));
    result
}

fn flash(o: &Options) -> Done {
    let stop = stopper()?;
    if let Some(n) = o.out {
        let outputs = push_tether::ports()?.1;
        let port = outputs
            .get(n)
            .ok_or("no such MIDI output, see proto list")?;
        if !push_tether::can_flash(port, &push_tether::units()?) {
            return Err(format!("{:?} has no pads of a Push behind it", port.name).into());
        }
        say(format_args!(
            "Pads behind {:?} are green for 4 seconds",
            port.name
        ));
        return Ok(push_tether::flash_pads(port, GREEN, FLASH, &stop)?);
    }
    let id = choose_screen(o.devices.first().map(String::as_str))?.id;
    let mut screen = push_tether::open(&id)?;
    println!("The screen of {id} flashes for 4 seconds");
    let orange = Rgba {
        r: 255,
        g: 120,
        b: 0,
        a: 255,
    };
    let mut canvas = Canvas::new(960, 160);
    let start = Instant::now();
    while start.elapsed() < FLASH && !stop.load(Ordering::Relaxed) {
        let phase = start.elapsed().as_millis() / 250;
        push_tether::marker(&mut canvas, &id, orange, phase as u32);
        screen.show(&canvas)?;
        std::thread::sleep(FRAME);
    }
    Ok(())
}

fn ports(o: &Options) -> Done {
    // printing can block: not on the thread of the MIDI system
    let (send, heard) = mpsc::channel();
    let hear = move |bytes: &[u8]| _ = send.send(bytes.to_vec());
    let (mut output, input) = if o.external {
        let unit = choose_midi(o.midis.first().map(String::as_str))?;
        let pair = unit
            .cable(Role::External)
            .ok_or("this Push has no External port")?;
        (Out::external(pair)?, In::external(pair, hear)?)
    } else {
        (Out::open(None)?, In::open(None, hear)?)
    };
    say(format_args!(
        "out: {:?} ({:?}), a note each second",
        output.name(),
        output.made()
    ));
    say(format_args!("in:  {:?} ({:?})", input.name(), input.made()));
    let stop = stopper()?;
    let start = Instant::now();
    let print_for = |ms| {
        let end = Instant::now() + Duration::from_millis(ms);
        while let Some(rest) = end.checked_duration_since(Instant::now()) {
            if let Ok(bytes) = heard.recv_timeout(rest) {
                say(format_args!("in  {bytes:02X?}"));
            }
        }
    };
    while !stop.load(Ordering::Relaxed) && o.seconds.is_none_or(|s| start.elapsed().as_secs() < s) {
        output.send(&push_tether::note(1, 60, 100)?)?;
        print_for(200);
        output.send(&push_tether::note_off(1, 60)?)?;
        print_for(800);
    }
    Ok(())
}

/// Opens no output, so it cannot disturb what the Push does.
fn listen(o: &Options) -> Done {
    let wanted = |u: &MidiUnit| o.midis.is_empty() || o.midis.contains(&u.unit);
    let (send, heard) = mpsc::channel();
    let start = Instant::now();
    let mut open = Vec::new();
    for unit in push_tether::units()?.iter().filter(|u| wanted(u)) {
        for pair in &unit.cables {
            let send = send.clone();
            let name = format!("in {} {:?}", pair.input.port, pair.input.name);
            let tag = name.clone();
            let hear = move |bytes: &[u8]| {
                if !is_sign_of_life(bytes) {
                    // printing can block: not on the thread of the MIDI system
                    let _ = send.send((start.elapsed(), tag.clone(), bytes.to_vec()));
                }
            };
            match In::listen(pair, hear) {
                Ok(input) => {
                    say(format_args!("listening: {name}"));
                    open.push(input);
                }
                // on Windows, another program can hold it
                Err(why) => say(format_args!("{name}: {why}")),
            }
        }
    }
    if open.is_empty() {
        return Err("no MIDI input of a Push is open, see proto list".into());
    }
    let stop = stopper()?;
    while !stop.load(Ordering::Relaxed) && o.seconds.is_none_or(|s| start.elapsed().as_secs() < s) {
        if let Ok((at, name, bytes)) = heard.recv_timeout(Duration::from_millis(100)) {
            say(format_args!(
                "{:9.3}  {name}  {bytes:02X?}",
                at.as_secs_f64()
            ));
        }
    }
    Ok(())
}

/// Active Sensing: comes several times a second and says nothing.
fn is_sign_of_life(bytes: &[u8]) -> bool {
    bytes.first().is_none_or(|b| *b == 0xFE)
}

fn light(desk: &mut Desk<Surface>, event: Event) {
    match event {
        Event::Pad { note, pressed, .. } => desk.light_pad(note, if pressed { GREEN } else { 0 }),
        Event::Button { cc, pressed } => desk.light_button(cc, button_colour(cc, pressed)),
        Event::Mode(mode) => desk.take_mode(mode),
        _ => {}
    }
}

/// The 16 at the screen stay blue, so their lights are seen without a press.
fn button_colour(cc: u8, pressed: bool) -> u8 {
    match cc {
        _ if pressed => WHITE,
        20..=27 | 102..=109 => BLUE,
        _ => 0,
    }
}

struct View {
    canvas: Canvas,
    bars: [i32; 8],
    last: String,
    rate: f64,
}

impl View {
    fn new() -> View {
        View {
            canvas: Canvas::new(960, 160),
            bars: [50; 8],
            last: "press a pad".into(),
            rate: 0.0,
        }
    }

    fn take(&mut self, event: Event) {
        if let Event::Encoder {
            cc: cc @ 71..=78,
            delta,
        } = event
        {
            let bar = &mut self.bars[usize::from(cc - 71)];
            *bar = (*bar + delta).clamp(0, 100);
        }
        // would hide all others
        if !matches!(event, Event::Expression { .. }) {
            self.last = format!("{event:?}");
        }
    }

    fn draw(&mut self) {
        let rgb = |r, g, b| Rgba { r, g, b, a: 255 };
        let (black, white) = (rgb(0, 0, 0), rgb(255, 255, 255));
        let c = &mut self.canvas;
        c.fill(0, 0, 320, 160, rgb(255, 0, 0));
        c.fill(320, 0, 320, 160, rgb(0, 255, 0));
        c.fill(640, 0, 320, 160, rgb(0, 0, 255));
        for (x, name) in [(10, "RED"), (330, "GREEN"), (650, "BLUE")] {
            text::draw_scaled(c, x, 26, 2, name, black);
        }
        c.fill(0, 40, 960, 50, black);
        text::draw(c, 10, 58, &self.last, white);
        let rate = format!("{:.1} frames a second", self.rate);
        text::draw(c, 10, 80, &rate, white);
        for (i, &bar) in (0..).zip(&self.bars) {
            c.fill(i * 120 + 10, 120, 100, 20, black);
            c.fill(i * 120 + 10, 120, bar, 20, white);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listen_leaves_out_only_active_sensing() {
        assert!(is_sign_of_life(&[0xFE]) && is_sign_of_life(&[]));
        assert!(!is_sign_of_life(&[0xF8]) && !is_sign_of_life(&[0xA0, 60, 100]));
    }

    #[test]
    fn what_is_on_the_screen_is_ascii_and_bars_stay_in_their_box() {
        let mut view = View::new();
        view.take(Event::Encoder { cc: 71, delta: -90 });
        view.take(Event::Encoder { cc: 78, delta: 90 });
        assert_eq!((view.bars[0], view.bars[7]), (0, 100));
        assert!(view.last.is_ascii());
        view.draw();
    }

    #[test]
    fn each_button_lights_while_pressed() {
        assert_eq!(
            (button_colour(85, true), button_colour(85, false)),
            (WHITE, 0)
        );
        assert_eq!(
            (button_colour(20, true), button_colour(20, false)),
            (WHITE, BLUE)
        );
    }

    #[test]
    fn options() {
        let read = |s: &str| {
            let words: Vec<String> = s.split_whitespace().map(String::from).collect();
            Options::read(&words)
        };
        assert_eq!(read("--seconds 5").unwrap().seconds, Some(5));
        assert!(read("--user-mode").unwrap().user_mode);
        for wrong in ["--seconds x", "--device", "--what 1", "--out x"] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
        assert_eq!(read("").unwrap().jobs().unwrap(), [(None, None)]);
        assert_eq!(
            read("--midi M").unwrap().jobs().unwrap(),
            [(None, Some("M"))]
        );
        let two = read("--device A --midi M --device B --midi N").unwrap();
        let want = [(Some("A"), Some("M")), (Some("B"), Some("N"))];
        assert_eq!(two.jobs().unwrap(), want);
        assert!(
            read("--device A --midi M --device B")
                .unwrap()
                .jobs()
                .is_err()
        );
    }
}
