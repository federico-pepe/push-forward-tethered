//! Each built-in module in the real host, with a Push and ports that only listen. Needs no Push.
//! Alone in its file: it looks for processes of our program that are left over.

use push_draw::Canvas;
use push_host::desk::{Desk, Hands, Say};
use push_host::folder::Folder;
use push_host::host::{BuiltIn, Host, ears};
use push_host::manifest::Manifest;
use push_host::wires::{Port, Sounds};
use push_tether::{MidiError, Mode, Model};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PROGRAM: &str = env!("CARGO_BIN_EXE_push-forward-tethered");

struct Quiet;

impl Hands for Quiet {
    fn ask_for(&mut self, _: Mode) -> Result<(), MidiError> {
        Ok(())
    }
    fn pad(&mut self, _: u8, _: u8) -> Result<(), MidiError> {
        Ok(())
    }
    fn button(&mut self, _: u8, _: u8) -> Result<(), MidiError> {
        Ok(())
    }
    fn clear(&mut self) {}
    fn hand_over(&mut self) {}
}

impl Port for Quiet {
    fn send(&mut self, _: &[u8]) -> Result<(), MidiError> {
        Ok(())
    }
    fn name(&self) -> String {
        "quiet".into()
    }
}

fn built_in() -> Vec<BuiltIn> {
    let one = |m: &push_modules::Module| BuiltIn {
        manifest: Manifest::built_in(
            (m.id, m.name),
            m.version,
            m.description,
            m.needs_midi_out,
            m.needs_midi_in,
        ),
        command: vec![PROGRAM.into(), "module".into(), m.id.into()],
    };
    push_modules::ALL.iter().map(one).collect()
}

/// Our program as a module, still there?
#[cfg(unix)]
fn left_over() -> Vec<String> {
    let done = std::process::Command::new("ps")
        .args(["-axww", "-o", "command="])
        .output()
        .unwrap();
    assert!(done.status.success());
    let start = format!("{PROGRAM} module ");
    String::from_utf8_lossy(&done.stdout)
        .lines()
        .filter(|l| l.starts_with(&start))
        .map(String::from)
        .collect()
}

#[test]
fn each_module_starts_and_ends_20_times() {
    let path = std::env::temp_dir().join(format!("push-cli-host-{}", std::process::id()));
    let said = Arc::new(Mutex::new(Vec::<String>::new()));
    let to = said.clone();
    let say: Say = Arc::new(move |line| to.lock().unwrap().push(line));
    let mut host = Host::new(
        Folder::at(&path),
        built_in(),
        Desk::new(Quiet, "test", say.clone()),
        ears(Model::Push3),
        Sounds::new(Box::new(|| Ok(Box::new(Quiet)))),
        Box::new(|_| Ok(Box::new(()))),
        "serial:1",
        say,
    );
    for m in push_modules::ALL {
        for n in 0..20 {
            host.start(m.id).unwrap();
            let start = Instant::now();
            let mut canvas = Canvas::new(960, 160);
            // above the host's own line at the bottom
            let shows = |c: &Canvas| c.pixels()[..960 * 140].iter().any(|p| p.r > 100);
            while !shows(&canvas) {
                assert!(start.elapsed().as_secs() < 15, "{} {n}: no picture", m.id);
                assert!(host.runs(), "{} {n}: {said:?}", m.id);
                host.draw(&mut canvas);
                std::thread::sleep(Duration::from_millis(2));
            }
            #[cfg(unix)]
            if n == 0 {
                assert_eq!(left_over().len(), 1, "the look finds nothing");
            }
            host.stop();
            assert!(!host.runs());
        }
    }
    #[cfg(unix)]
    assert_eq!(left_over(), Vec::<String>::new());
    drop(host);
    let _ = std::fs::remove_dir_all(&path);
    let said = said.lock().unwrap();
    assert!(!said.iter().any(|l| l.contains("did not end")), "{said:?}");
    assert!(!said.iter().any(|l| l.contains("stopped")), "{said:?}");
}
