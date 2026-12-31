//! A Push that is not there, for `tools/ways-out.sh` and to look at the page. `MADE_UP`: "3", "2" or
//! "32". `LIGHTS`: a file with the lights that burn.

use push_center::{Hardware, Job};
use push_draw::{Canvas, Rgba, text};
use push_host::session::{Ended, Order, State};
use push_tether::{MidiUnit, Model, Named, Pair, Role, Unit};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

#[derive(Default)]
pub struct MadeUp(Mutex<Vec<String>>);

impl MadeUp {
    fn light(&self, id: &str, on: bool) {
        let mut all = self.0.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|l| l != id);
        if on {
            all.push(id.into());
        }
        if let Ok(file) = std::env::var("LIGHTS") {
            let _ = std::fs::write(file, format!("lit: {}\n", all.join(" ")));
        }
    }
}

struct Lit<'a>(&'a MadeUp, String);

impl Drop for Lit<'_> {
    fn drop(&mut self) {
        // as slow as an add-on that saves
        std::thread::sleep(Duration::from_millis(300));
        self.0.light(&self.1, false);
    }
}

fn models() -> Vec<Model> {
    let which = std::env::var("MADE_UP").unwrap_or("3".into());
    let one = |c| if c == '2' { Model::Push2 } else { Model::Push3 };
    which.chars().map(one).collect()
}

impl Hardware for MadeUp {
    fn screens(&self) -> Result<Vec<Unit>, String> {
        let one = |model: Model| Unit {
            model,
            serial: None,
            id: format!("made-up:{}", model.name()),
            at: "usb:0.0".into(),
        };
        Ok(models().into_iter().map(one).collect())
    }

    fn controls(&self) -> Result<Vec<MidiUnit>, String> {
        let one = |model: Model| {
            let unit = format!("Made-up {}", model.name());
            let named = Named {
                name: unit.clone(),
                port: 0,
            };
            MidiUnit {
                cables: vec![Pair {
                    unit: unit.clone(),
                    role: Role::Live,
                    model,
                    input: named.clone(),
                    output: Some(named),
                    ambiguous: false,
                }],
                unit,
                model,
            }
        };
        Ok(models().into_iter().map(one).collect())
    }

    fn run(&self, job: Job) -> Result<Ended, String> {
        let id = job.options.device.clone().unwrap_or_default();
        self.light(&id, true);
        let _lit = Lit(self, id);
        let mut state = State {
            addon: job.options.addon.clone(),
            keep_user_mode: job.options.user_mode,
            in_user_mode: job.options.user_mode,
            has_screen: true,
            has_live: true,
            ..State::default()
        };
        (job.tell)(&state);
        let mut canvas = Canvas::new(960, 160);
        for n in 0.. {
            let ink = Rgba {
                r: 80,
                g: 200,
                b: 250,
                a: 255,
            };
            let black = Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            };
            canvas.fill(0, 0, 960, 160, black);
            canvas.fill(n * 8 % 960, 120, 40, 20, ink);
            let name = state.addon.as_deref().unwrap_or("Choose an add-on");
            text::draw_scaled(&mut canvas, 20, 60, 3, name, ink);
            (job.show)(&canvas);
            while let Ok(order) = job.orders.recv_timeout(Duration::from_millis(33)) {
                match order {
                    Order::End => return Ok(Ended::Asked),
                    Order::Start(id) => state.addon = Some(id),
                    Order::Stop => state.addon = None,
                    Order::UserMode(on) => {
                        (state.keep_user_mode, state.in_user_mode) = (on, on);
                    }
                }
                state.orders += 1;
                (job.tell)(&state);
            }
        }
        Ok(Ended::Gone)
    }

    fn flash_screen(&self, id: &str, stop: &AtomicBool) -> Result<(), String> {
        self.light(id, true);
        let _lit = Lit(self, id.into());
        let mut rest = 100;
        while rest > 0 && !stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(40));
            rest -= 1;
        }
        Ok(())
    }

    fn flash_pads(&self, unit: &MidiUnit, stop: &AtomicBool) -> Result<(), String> {
        self.flash_screen(&unit.unit, stop)
    }
}

/// `WAY`: how the app ends by itself after 2 seconds, for the ways that no script can go.
pub fn leave(app: tauri::AppHandle) {
    use tauri::Manager;
    let way = std::env::var("WAY").unwrap_or_default();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(2));
        match way.as_str() {
            "close" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.close();
                }
            }
            "panic" => _ = app.run_on_main_thread(|| panic!("made up")),
            _ => {}
        }
    });
}
