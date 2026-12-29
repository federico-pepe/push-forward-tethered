//! Prototype: shows a picture on the Push, reads its controls, lights its pads.
#![forbid(unsafe_code)]

use push_draw::{Canvas, Rgba, text};
use push_tether::{Event, Screen, Surface, UsbError};
use std::error::Error;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 30);
const GREEN: u8 = 11;
const BLUE: u8 = 125;
const WHITE: u8 = 122; // what Ableton takes for a lit button
const HELP: &str = "proto list
proto run [--device ID] [--midi UNIT] [--seconds N]";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.first().map(String::as_str) {
        Some("list") => list(),
        Some("run") => Options::read(&args[1..])
            .map_err(Into::into)
            .and_then(|o| run(&o)),
        _ => Err(HELP.into()),
    };
    if let Err(why) = done {
        eprintln!("{why}");
        std::process::exit(1);
    }
}

fn list() -> Result<(), Box<dyn Error>> {
    for unit in push_tether::list()? {
        println!("USB  {}  --device {}", unit.model.name(), unit.id);
    }
    for unit in push_tether::units()? {
        println!("MIDI --midi \"{unit}\"");
    }
    let (inputs, outputs) = push_tether::port_names()?;
    println!("\nAll MIDI ports of this computer:");
    for (kind, names) in [("in ", inputs), ("out", outputs)] {
        for name in names {
            println!("{kind} {name:?}  {:?}", push_tether::cable(&name));
        }
    }
    Ok(())
}

#[derive(Debug, Default, PartialEq)]
struct Options {
    device: Option<String>,
    midi: Option<String>,
    seconds: Option<u64>,
}

impl Options {
    fn read(args: &[String]) -> Result<Options, String> {
        let mut o = Options::default();
        let mut args = args.iter();
        while let Some(key) = args.next() {
            let value = args.next().ok_or(HELP)?.clone();
            match key.as_str() {
                "--device" => o.device = Some(value),
                "--midi" => o.midi = Some(value),
                "--seconds" => o.seconds = Some(value.parse().map_err(|_| HELP)?),
                _ => return Err(HELP.into()),
            }
        }
        Ok(o)
    }
}

/// Never one at random: that could be the wrong Push.
fn choose(found: &[String], wanted: Option<&str>) -> Result<String, String> {
    let all = found.join("\n  ");
    match (wanted, found) {
        (_, []) => Err("no Push found. Connected, and in controller mode?".into()),
        (Some(w), _) if found.iter().any(|f| f == w) => Ok(w.into()),
        (Some(w), _) => Err(format!("no Push is \"{w}\". There is:\n  {all}")),
        (None, [one]) => Ok(one.clone()),
        (None, _) => Err(format!("more than one Push, choose one:\n  {all}")),
    }
}

fn open_screen(id: &str) -> Result<Option<Screen>, UsbError> {
    match push_tether::open(id) {
        Ok(screen) => return Ok(Some(screen)),
        Err(UsbError::Denied) if cfg!(target_os = "linux") => println!(
            "No right to open the screen. Put this line into /etc/udev/rules.d/99-push-display.rules:
SUBSYSTEM==\"usb\", ATTR{{idVendor}}==\"2982\", MODE=\"0666\"
then: sudo udevadm control --reload-rules && sudo udevadm trigger, and plug the Push in again.
Going on with MIDI only"
        ),
        Err(UsbError::Busy | UsbError::Denied) => {
            println!("Another program has the screen (is Live open?), going on with MIDI only");
        }
        Err(e) => return Err(e),
    }
    Ok(None)
}

fn run(o: &Options) -> Result<(), Box<dyn Error>> {
    let ids: Vec<String> = push_tether::list()?.into_iter().map(|u| u.id).collect();
    let id = choose(&ids, o.device.as_deref()).map_err(|e| format!("USB (--device): {e}"))?;
    let unit = choose(&push_tether::units()?, o.midi.as_deref())
        .map_err(|e| format!("MIDI (--midi): {e}"))?;

    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    ctrlc::set_handler(move || flag.store(true, Ordering::Relaxed))?;

    let (send, events) = mpsc::channel();
    let mut surface = Surface::open(&unit, move |event| _ = send.send(event))?;
    for cc in (20..=27).chain(102..=109) {
        surface.button(cc, button_colour(cc, false))?;
    }
    let mut screen = open_screen(&id)?;
    println!("{unit}: running, Ctrl-C ends it");

    let mut view = View::new();
    let (mut shown, mut failed, mut seen) = (0_u32, 0_u32, 0_u32);
    let mut slowest = Duration::ZERO;
    let start = Instant::now();
    let mut next = start;
    let mut looked = start;
    while !stop.load(Ordering::Relaxed) {
        if o.seconds.is_some_and(|s| start.elapsed().as_secs() >= s) {
            break;
        }
        for event in events.try_iter() {
            seen += 1;
            view.take(event);
            light(&mut surface, event);
        }
        if let Some(screen) = &mut screen {
            view.rate = f64::from(shown) / start.elapsed().as_secs_f64().max(0.001);
            view.draw();
            let before = Instant::now();
            match screen.show(&view.canvas) {
                Ok(()) => shown += 1,
                Err(UsbError::Gone) => {
                    println!("The Push is gone");
                    break;
                }
                Err(e) => {
                    failed += 1;
                    println!("frame not shown: {e}");
                    if failed >= 3 {
                        break;
                    }
                }
            }
            slowest = slowest.max(before.elapsed());
        } else if looked.elapsed().as_secs() >= 1 {
            looked = Instant::now();
            if !push_tether::list()?.iter().any(|u| u.id == id) {
                println!("The Push is gone");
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
    println!(
        "frames {shown}, failed {failed}, {rate:.1} a second, slowest {} ms, events {seen}",
        slowest.as_millis()
    );
    Ok(())
}

/// The light for an event: pads green, buttons white while pressed.
fn light(surface: &mut Surface, event: Event) {
    // errors: the Push is gone, the screen notices
    let _ = match event {
        Event::Pad { note, pressed, .. } => surface.pad(note, if pressed { GREEN } else { 0 }),
        Event::Button { cc, pressed } => surface.button(cc, button_colour(cc, pressed)),
        _ => Ok(()),
    };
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
    fn never_guesses_between_two() {
        let two = ["serial:A".to_string(), "serial:B".to_string()];
        let err = choose(&two, None).unwrap_err();
        assert!(err.contains("serial:A") && err.contains("serial:B"));
        assert_eq!(choose(&two, Some("serial:B")), Ok("serial:B".into()));
        assert!(choose(&two, Some("serial:C")).is_err());
        assert_eq!(choose(&two[..1], None), Ok("serial:A".into()));
        assert!(choose(&[], None).is_err());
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
        assert!(read("--seconds x").is_err());
        assert!(read("--device").is_err());
        assert!(read("--what 1").is_err());
    }
}
