//! The Pushes on this computer, or made-up ones in tests.

use push_draw::{Canvas, Rgba};
use push_host::desk::Say;
use push_host::folder::Folder;
use push_host::host::BuiltIn;
use push_host::session::{self, Ended, Options, Order, State};
use push_tether::{MidiUnit, Role, Unit};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

/// Of a flash.
const FLASH: Duration = Duration::from_secs(4);
const GREEN: u8 = 11;
const ORANGE: Rgba = Rgba {
    r: 255,
    g: 120,
    b: 0,
    a: 255,
};

/// One session with a Push. See [`session::run`].
pub struct Job<'a> {
    pub folder: Folder,
    pub built_in: Vec<BuiltIn>,
    pub options: Options,
    pub orders: &'a Receiver<Order>,
    pub say: Say,
    pub show: &'a mut dyn FnMut(&Canvas),
    pub tell: &'a mut dyn FnMut(&State),
}

pub trait Hardware: Send + Sync + 'static {
    fn screens(&self) -> Result<Vec<Unit>, String>;
    fn controls(&self) -> Result<Vec<MidiUnit>, String>;
    /// Until it ends.
    fn run(&self, job: Job) -> Result<Ended, String>;
    /// Some seconds, or until `stop`.
    fn flash_screen(&self, id: &str, stop: &AtomicBool) -> Result<(), String>;
    fn flash_pads(&self, unit: &MidiUnit, stop: &AtomicBool) -> Result<(), String>;
}

/// On macOS, first call [`push_tether::ports`] on the main thread, and let its event loop run.
/// Else the system never tells this process about a new MIDI port (tried 2026-12-31).
pub struct Real;

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Hardware for Real {
    fn screens(&self) -> Result<Vec<Unit>, String> {
        push_tether::list().map_err(text)
    }

    fn controls(&self) -> Result<Vec<MidiUnit>, String> {
        push_tether::units().map_err(text)
    }

    fn run(&self, job: Job) -> Result<Ended, String> {
        let Job {
            folder,
            built_in,
            options,
            orders,
            say,
            show,
            tell,
        } = job;
        session::run(folder, built_in, &options, orders, say, show, tell).map_err(text)
    }

    fn flash_screen(&self, id: &str, stop: &AtomicBool) -> Result<(), String> {
        let mut screen = push_tether::open(id).map_err(text)?;
        let mut canvas = Canvas::new(960, 160);
        let start = Instant::now();
        while start.elapsed() < FLASH && !stop.load(Ordering::Relaxed) {
            let phase = start.elapsed().as_millis() / 250;
            push_tether::marker(&mut canvas, "This one", ORANGE, phase as u32);
            screen.show(&canvas).map_err(text)?;
            std::thread::sleep(Duration::from_millis(33));
        }
        Ok(())
    }

    fn flash_pads(&self, unit: &MidiUnit, stop: &AtomicBool) -> Result<(), String> {
        let live = unit.cable(Role::Live).and_then(|p| p.output.as_ref());
        let live = live.ok_or("its MIDI output is not clear")?;
        push_tether::flash_pads(live, GREEN, FLASH, stop).map_err(text)
    }
}
