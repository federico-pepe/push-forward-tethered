//! An add-on for the tests that does one thing wrong: its first argument says which.

use std::io::{self, BufRead, Write};
use std::time::Duration;

fn say(line: &str) {
    let mut out = io::stdout();
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

fn sleep(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

fn forever() -> ! {
    loop {
        sleep(1000);
    }
}

fn id(line: &str) -> &str {
    let rest = line.split_once("\"id\":").map_or("0", |(_, r)| r);
    let end = rest.find(|c: char| !c.is_ascii_digit());
    &rest[..end.unwrap_or(rest.len())]
}

/// Its color is the number of the request, so a test sees which picture this is.
fn picture(id: &str) -> String {
    let red = id.parse::<u32>().unwrap_or(0) % 256;
    format!(
        r#"{{"id":{id},"result":{{"ops":[{{"kind":"rect","params":{{"x":0,"y":0,"w":960,"h":160,"c":{{"R":{red},"G":9,"B":9,"A":255}}}}}}]}}}}"#
    )
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let fault = args.first().map(String::as_str).unwrap_or_default();
    match fault {
        "ends-at-once" => {
            eprintln!("first line\nImportError: no module");
            std::process::exit(1);
        }
        "endless-line" => loop {
            if io::stdout().write_all(&[b'x'; 4096]).is_err() {
                return;
            }
        },
        "endless-errors" => {
            std::thread::spawn(|| {
                while writeln!(io::stderr(), "bad {}", "x".repeat(10_000)).is_ok() {}
            });
        }
        // never waits for it: we must end it
        #[allow(clippy::zombie_processes)]
        "starts-another" => {
            let me = std::env::current_exe().expect("path of this program");
            let other = std::process::Command::new(me)
                .arg("sleep")
                .stdin(std::process::Stdio::null())
                .spawn()
                .expect("start another");
            std::fs::write(&args[1], other.id().to_string()).expect("write its number");
        }
        "sleep" => forever(),
        _ => {}
    }
    let mut held = Vec::new();
    for line in io::stdin().lock().lines() {
        let Ok(line) = line else { return };
        let is = |method: &str| line.contains(&format!("\"method\":\"{method}\""));
        if is("init") {
            match fault {
                "no-answer-to-init" => forever(),
                "refuses-init" => say(&format!(r#"{{"id":{},"error":"no Push 2"}}"#, id(&line))),
                "slow-init" => {
                    sleep(500);
                    say(&format!(r#"{{"id":{},"result":{{}}}}"#, id(&line)));
                }
                _ => say(&format!(r#"{{"id":{},"result":{{}}}}"#, id(&line))),
            }
            if fault == "never-reads" {
                forever();
            }
            if fault == "lights" {
                say(r#"{"method":"set_pad","params":{"note":40,"colour":5}}"#);
                say(r#"{"method":"set_button","params":{"cc":85,"brightness":7}}"#);
                say(r#"{"id":70,"method":"store_get"}"#);
            }
        } else if is("draw") {
            match fault {
                "never-draws" => {}
                "cannot-draw" => say(&format!(r#"{{"id":{},"error":"bad draw"}}"#, id(&line))),
                "ends-after-draw" => {
                    say(&picture(id(&line)));
                    eprintln!("ValueError: \u{fc}ber");
                    std::process::exit(3);
                }
                "rubbish" => {
                    say("Traceback");
                    say(r#"{"method":"no_such_thing","id":9}"#);
                    say(&picture(id(&line)));
                }
                "late" => {
                    sleep(300);
                    say(&picture(id(&line)));
                }
                // the first one gets its answer after the second
                "late-by-one" => {
                    held.push(picture(id(&line)));
                    if held.len() == 2 {
                        say(&held[1]);
                        say(&held[0]);
                    } else if held.len() > 2 {
                        say(&held[held.len() - 1]);
                    }
                }
                _ => say(&picture(id(&line))),
            }
        } else if is("handle") {
            if line.contains("\"kind\":\"pad\"") && line.contains("\"pressed\":true") {
                // two notes, and it forgets the second
                say(r#"{"id":71,"method":"send_note","params":{"ch":1,"note":60,"vel":100}}"#);
                say(r#"{"id":72,"method":"send_note","params":{"ch":2,"note":61,"vel":100}}"#);
                if fault == "crashes-on-pad" {
                    sleep(50);
                    eprintln!("KeyError: 'x'");
                    std::process::exit(1);
                }
            } else if line.contains("external_midi") {
                say(r#"{"method":"log","params":{"message":"heard MIDI"}}"#);
            }
        } else if is("close") {
            if fault == "ignores-close" {
                forever();
            }
            say(r#"{"id":73,"method":"note_off","params":{"ch":1,"note":60}}"#);
            say(r#"{"method":"set_pad","params":{"note":41,"colour":5}}"#);
            say(&format!(r#"{{"id":{},"result":{{}}}}"#, id(&line)));
            return;
        } else if line.contains("\"id\":70") {
            // what was saved before comes back with one more letter
            let doc = line.split("\"doc\":\"").nth(1).unwrap_or("\"");
            let doc = doc.split('"').next().unwrap_or_default();
            say(&format!(
                r#"{{"id":74,"method":"store_set","params":{{"doc":"{doc}x"}}}}"#
            ));
        }
    }
}
