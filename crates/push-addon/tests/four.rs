//! The same add-on in Rust, Python, Node and Go must say the same.
//! `WITHOUT=go,node` leaves out languages that this computer does not have.

use push_frame::Event;
use push_frame::wire::{self, Call, FromChild, ToChild};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

type Way = (&'static str, Vec<PathBuf>);

fn here(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/probes")
        .join(path)
}

fn works(program: &str, argument: &str) -> bool {
    let run = Command::new(program).arg(argument).output();
    run.is_ok_and(|o| o.status.success())
}

/// How to start the probe in each language. Rust is the first.
fn probes() -> &'static [Way] {
    static ALL: OnceLock<Vec<Way>> = OnceLock::new();
    ALL.get_or_init(|| {
        let rust = env!("CARGO_BIN_EXE_probe").into();
        ways(
            "probe",
            rust,
            here("probe.py"),
            here("probe.js"),
            here("go"),
        )
    })
}

/// The same for the examples.
fn examples() -> &'static [Way] {
    static ALL: OnceLock<Vec<Way>> = OnceLock::new();
    ALL.get_or_init(|| {
        let folder = here("../../../../examples");
        let build = Command::new(env!("CARGO"))
            .args([
                "build",
                "--quiet",
                "--locked",
                "-p",
                "example-rust",
                "--target-dir",
            ])
            .arg(env!("CARGO_TARGET_TMPDIR"))
            .current_dir(&folder)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&build.stderr);
        assert!(build.status.success(), "{said}");
        let rust = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "debug/example-rust{}",
            std::env::consts::EXE_SUFFIX
        ));
        let [python, node] =
            ["example-python/run.py", "example-node/run.js"].map(|f| folder.join(f));
        ways("example", rust, python, node, folder.join("example-go"))
    })
}

fn ways(name: &str, rust: PathBuf, python: PathBuf, node: PathBuf, go: PathBuf) -> Vec<Way> {
    let without = std::env::var("WITHOUT").unwrap_or_default();
    let wanted = |name: &str| {
        let yes = !without.split(',').any(|w| w == name);
        if !yes {
            eprintln!("without {name}, as WITHOUT says");
        }
        yes
    };
    let mut all = vec![("rust", vec![rust])];
    if wanted("python") {
        // PYTHON: another one, for example an old one
        let named = std::env::var("PYTHON").ok();
        let program = ["python3", "python"]
            .map(String::from)
            .into_iter()
            .fold(named, |found, p| {
                found.or_else(|| works(&p, "--version").then_some(p))
            })
            .expect("python3 is not installed. WITHOUT=python leaves it out");
        all.push(("python", vec![program.into(), python]));
    }
    if wanted("node") {
        assert!(
            works("node", "--version"),
            "node is not installed. WITHOUT=node leaves it out"
        );
        all.push(("node", vec!["node".into(), node]));
    }
    if wanted("go") {
        assert!(
            works("go", "version"),
            "go is not installed. WITHOUT=go leaves it out"
        );
        let to = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("{name}-go{}", std::env::consts::EXE_SUFFIX));
        let build = Command::new("go")
            .args(["build", "-o"])
            .args([&to])
            .arg(".")
            .current_dir(go)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&build.stderr);
        assert!(build.status.success(), "{said}");
        all.push(("go", vec![to]));
    }
    all
}

fn command(way: &[PathBuf], mode: &str) -> Command {
    let mut c = Command::new(&way[0]);
    c.args(&way[1..]).arg(mode);
    c.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    c
}

/// All that it writes to stdout and stderr, if the app writes `script` and goes.
fn play(way: &[PathBuf], mode: &str, script: &str) -> (String, String) {
    let mut child = command(way, mode).spawn().unwrap();
    let mut to = child.stdin.take().unwrap();
    let script = script.to_owned();
    // it can end before it has read all
    let write = std::thread::spawn(move || drop(to.write_all(script.as_bytes())));
    let out = child.wait_with_output().unwrap();
    write.join().unwrap();
    let text = |b| String::from_utf8(b).unwrap().replace("\r\n", "\n");
    (text(out.stdout), text(out.stderr))
}

/// Plays it in all languages at the same time.
fn all(ways: &[Way], mode: &str, script: &str) -> Vec<(&'static str, String, String)> {
    std::thread::scope(|s| {
        let runs: Vec<_> = ways
            .iter()
            .map(|(name, way)| (name, s.spawn(|| play(way, mode, script))))
            .collect();
        runs.into_iter()
            .map(|(name, run)| {
                let (out, errors) = run.join().unwrap();
                (*name, out, errors)
            })
            .collect()
    })
}

/// 1 and 1.0 are the same number.
fn plain(v: Value) -> Value {
    match v {
        Value::Number(n) => serde_json::json!(n.as_f64()),
        Value::Array(a) => a.into_iter().map(plain).collect(),
        Value::Object(o) => o.into_iter().map(|(k, v)| (k, plain(v))).collect(),
        v => v,
    }
}

fn values(lang: &str, out: &str) -> Vec<Value> {
    out.lines()
        .map(|l| {
            wire::parse(l).unwrap_or_else(|e| panic!("{lang}: {e}: {l}"));
            plain(serde_json::from_str(l).unwrap())
        })
        .collect()
}

/// As long and in the same order as in Rust. Gives that.
fn same(mode: &str, script: &str) -> Vec<FromChild> {
    same_in(probes(), mode, script)
}

fn same_in(ways: &[Way], mode: &str, script: &str) -> Vec<FromChild> {
    let all = all(ways, mode, script);
    let want = values("rust", &all[0].1);
    for (lang, out, errors) in &all {
        assert_eq!(errors, "", "{lang}");
        let got = values(lang, out);
        for (n, (got, want)) in got.iter().zip(&want).enumerate() {
            assert_eq!(got, want, "{lang}, line {}", n + 1);
        }
        assert_eq!(got.len(), want.len(), "{lang}: lines");
    }
    all[0].1.lines().map(|l| wire::parse(l).unwrap()).collect()
}

fn init(device: &str) -> String {
    wire::init(1, device, &push_draw::widgets::Theme::DEFAULT)
}

const NO_DOC: &str = "{\"id\":1,\"result\":{}}\n";

fn logs(said: &[FromChild]) -> Vec<&str> {
    let log = |m: &'_ FromChild| {
        matches!(
            m,
            FromChild::Call {
                call: Ok(Call::Log(_)),
                ..
            }
        )
    };
    said.iter()
        .filter(|m| log(m))
        .map(|m| match m {
            FromChild::Call {
                call: Ok(Call::Log(text)),
                ..
            } => text.as_str(),
            _ => unreachable!(),
        })
        .collect()
}

#[test]
fn all_four_say_the_same() {
    let script = include_str!("script.txt");
    let said = same("", script);
    // the measure itself, looked at by hand
    assert_eq!(
        logs(&said),
        [
            "start Push 3 \u{fc} 1 0",
            "white 255 255 255 255",
            "pad 43 7 0 2 100 1",
            "send_note: no port",
            "button 85 Play 1",
            "encoder 71 0 -11 encoder 1",
            "touch 12  1",
            "expression 16 slide 64",
            "expression 1 bend -8192",
            "external_midi 144,60,100",
            "external_midi 248",
            "external_midi ",
            "pad 43 7 0 2 0 0",
            "button 1  0",
            "close",
        ]
    );
    // each operation once, but `image`
    let mut kinds = std::collections::BTreeSet::new();
    let mut failed = 0;
    for m in &said {
        if let FromChild::Answer { id: 100.., result } = m {
            let result = result.as_ref().unwrap().as_deref();
            let (f, n) = wire::picture(result).unwrap();
            kinds.extend(f.ops().iter().map(|o| o.kind.clone()));
            let mut c = push_draw::Canvas::new(960, 160);
            let stats = push_frame::render(
                &f,
                &mut c,
                &push_draw::widgets::Theme::DEFAULT,
                Duration::from_secs(1),
            );
            assert_eq!(stats, push_frame::Stats::default(), "{f:?}");
            failed += n;
        }
    }
    assert_eq!((kinds.len(), failed), (push_frame::KINDS.len() - 1, 2));
}

#[test]
fn a_push_2_and_no_document() {
    let said = same("", &(init("Push 2") + NO_DOC + &wire::close(2)));
    assert_eq!(logs(&said)[0], "start Push 2 nothing 1 0");
}

#[test]
fn a_damaged_document_is_not_written_over() {
    let turn = wire::handle(&Event::Encoder {
        cc: 71,
        index: 0,
        delta: 1,
        name: String::new(),
    });
    let script = init("Push 3") + &wire::refused(1, "damaged") + &turn + &wire::close(2);
    let said = same("", &script);
    assert_eq!(logs(&said)[0], "nothing is saved in this run: damaged");
    let saves =
        |m: &&FromChild| matches!(m, FromChild::Call { method, .. } if method == "store_set");
    assert_eq!(said.iter().filter(saves).count(), 0);
}

#[test]
fn a_start_can_refuse() {
    let said = same("refuse", &(init("Push 3") + NO_DOC));
    let why = Err("needs a cat".to_string());
    assert_eq!(said.last(), Some(&FromChild::Answer { id: 1, result: why }));
}

#[test]
fn a_press_before_the_document_waits() {
    let press = wire::handle(&Event::ExternalMidi(vec![0xF8]));
    let said = same("", &(init("Push 3") + &press + NO_DOC + &wire::draw(100)));
    let logs = logs(&said);
    assert_eq!(
        (logs[0], logs[2]),
        ("start Push 3 nothing 1 0", "external_midi 248")
    );
}

/// What add-ons print goes to stderr. Rust cannot do this.
#[test]
fn print_does_no_harm() {
    let script = init("Push 3") + NO_DOC + &wire::close(2);
    for (lang, out, errors) in all(probes(), "print", &script) {
        values(lang, &out);
        if lang != "rust" {
            assert!(errors.contains("hello"), "{lang}");
        }
    }
}

#[test]
fn a_long_line_is_read() {
    let doc = format!(r#"{{"name":"{}"}}"#, "x".repeat(1 << 20));
    let doc = wire::stored(1, Some(&doc)).unwrap();
    let said = same("", &(init("Push 3") + &doc + &wire::close(2)));
    assert!(logs(&said)[0].len() > 1 << 20);
}

#[test]
fn much_output_before_close_arrives() {
    let said = same("much", &(init("Push 3") + NO_DOC + &wire::close(2)));
    assert_eq!(logs(&said).len(), 5003);
    assert_eq!(
        said.last(),
        Some(&FromChild::Answer {
            id: 2,
            result: Ok(Some("{}".into()))
        })
    );
}

/// What it saved before a mistake arrives, and the reason too.
#[test]
fn a_crash_loses_nothing_that_was_said() {
    for (lang, out, errors) in all(probes(), "crash", &(init("Push 3") + NO_DOC)) {
        let said = values(lang, &out);
        assert!(said.last().unwrap().to_string().len() > 400_000, "{lang}");
        let reason = |l: &str| l.contains("lost the cat") && !l.starts_with(' ');
        assert!(errors.lines().any(reason), "{lang}: {errors}");
    }
}

/// Else it takes the messages of the app.
#[test]
fn a_program_of_a_python_add_on_does_not_read_our_messages() {
    let Some((_, way)) = probes().iter().find(|(lang, _)| *lang == "python") else {
        return;
    };
    let mut child = command(way, "program").spawn().unwrap();
    let mut to = child.stdin.take().unwrap();
    to.write_all((init("Push 3") + NO_DOC).as_bytes()).unwrap();
    let mut from = BufReader::new(child.stdout.take().unwrap()).lines();
    while !from.next().unwrap().unwrap().contains("\"result\"") {}
    to.write_all(wire::draw(100).as_bytes()).unwrap();
    to.write_all(wire::close(101).as_bytes()).unwrap();
    drop(to);
    let rest: Vec<_> = from.map(Result::unwrap).collect();
    child.wait().unwrap();
    for id in ["\"id\":100", "\"id\":101"] {
        assert!(rest.iter().any(|l| l.contains(id)), "{rest:?}");
    }
}

#[test]
fn node_says_that_async_does_not_work() {
    let Some((_, way)) = probes().iter().find(|(lang, _)| *lang == "node") else {
        return;
    };
    let (out, errors) = play(way, "async", &(init("Push 3") + NO_DOC));
    assert!(!out.contains("\"result\""), "{out}");
    assert!(errors.contains("start must not be async"), "{errors}");
}

/// The app is gone, while a thread sends clock.
#[test]
fn a_pipe_that_is_gone_ends_it() {
    let script = init("Push 3") + NO_DOC;
    std::thread::scope(|s| {
        for (lang, way) in probes() {
            let script = &script;
            s.spawn(move || {
                let mut child = command(way, "clock").spawn().unwrap();
                let mut to = child.stdin.take().unwrap();
                to.write_all(script.as_bytes()).unwrap();
                let mut from = BufReader::new(child.stdout.take().unwrap());
                let mut line = String::new();
                while !line.contains("send_clock") {
                    line.clear();
                    assert!(from.read_line(&mut line).unwrap() > 0, "{lang}");
                }
                drop(from);
                std::thread::sleep(Duration::from_millis(100));
                let at = Instant::now();
                drop(to);
                while child.try_wait().unwrap().is_none() {
                    if at.elapsed() > Duration::from_secs(2) {
                        child.kill().unwrap();
                        panic!("{lang} runs on");
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                let mut errors = String::new();
                child
                    .stderr
                    .take()
                    .unwrap()
                    .read_to_string(&mut errors)
                    .unwrap();
                assert_eq!(errors, "", "{lang}");
            });
        }
    });
}

/// Turns past both ends, two pads, Play, and a second start with what the first one saved.
#[test]
fn the_four_examples_are_the_same() {
    let turn = |index: i32, delta| Event::Encoder {
        cc: (71 + index) as u8,
        index,
        delta,
        name: format!("encoder {}", index + 1),
    };
    let pad = |col: i32, row: i32, pressed| Event::Pad {
        note: (36 + 8 * row + col) as u8,
        col,
        row,
        channel: 1,
        velocity: 90,
        pressed,
    };
    let play = |pressed| Event::Button {
        cc: 85,
        name: "Play".into(),
        pressed,
    };
    let mut script = init("Push 3") + NO_DOC;
    let events = [
        turn(2, 70),
        turn(3, -70),
        turn(4, 7),
        pad(0, 7, true),
        play(true),
        play(false),
        turn(-1, 9),
        pad(0, 7, false),
        pad(5, 1, true),
        play(true),
    ];
    for (n, e) in events.iter().enumerate() {
        script += &(wire::draw(100 + n as i64) + &wire::handle(e));
    }
    script += &(wire::draw(150) + &wire::close(2));
    let said = same_in(examples(), "", &script);
    let calls: Vec<_> = said
        .iter()
        .filter_map(|m| match m {
            FromChild::Call { call, .. } => call.clone().ok(),
            FromChild::Answer { .. } => None,
        })
        .collect();
    let doc = r#"{"values":[50,50,100,0,57,50,50,50]}"#;
    let color = |name| push_draw::palette::index(name).unwrap();
    let light = |note, color| Call::SetPad { note, color };
    let button = |color| Call::SetButton { cc: 85, color };
    assert_eq!(
        calls,
        [
            Call::StoreGet,
            light(92, color("sky")),
            button(color("white")),
            light(92, 0),
            light(49, color("sky")),
            button(0),
            Call::StoreSet(doc.into()),
            light(49, 0),
        ]
    );

    // a document of another shape: all start with their own values
    for odd in [
        "{}",
        "[1]",
        r#"{"values":"x"}"#,
        r#"{"values":[1,2]}"#,
        r#"{"values":[1,2,3,4,5,6,7,"8"]}"#,
    ] {
        let odd = wire::stored(1, Some(odd)).unwrap();
        let said = same_in(examples(), "", &(init("Push 3") + &odd + &wire::close(2)));
        let doc = r#"{"values":[50,50,50,50,50,50,50,50]}"#;
        let save = FromChild::Call {
            id: 2,
            method: "store_set".into(),
            call: Ok(Call::StoreSet(doc.into())),
        };
        assert!(said.contains(&save), "{said:?}");
    }

    let doc = wire::stored(1, Some(doc)).unwrap();
    let script = init("Push 2") + &doc + &wire::draw(100) + &wire::close(2);
    let said = same_in(examples(), "", &script);
    let FromChild::Answer { result, .. } = &said[2] else {
        panic!("{:?}", said[2]);
    };
    let (f, _) = wire::picture(result.as_ref().unwrap().as_deref()).unwrap();
    let mut c = push_draw::Canvas::new(960, 160);
    let theme = &push_draw::widgets::Theme::DEFAULT;
    let stats = push_frame::render(&f, &mut c, theme, Duration::from_secs(1));
    assert_eq!(stats, push_frame::Stats::default());
    // KEEP=file: look at it with `screensim -ops`
    if let Some(to) = std::env::var_os("KEEP") {
        std::fs::write(to, result.as_ref().unwrap().as_deref().unwrap()).unwrap();
    }
}

#[test]
fn the_examples_in_the_document_are_right() {
    let text = include_str!("../../../docs/protocol.md").replace("\r\n", "\n");
    let mut n = [0, 0];
    for block in text.split("```json ").skip(1) {
        let (from, rest) = block.split_once('\n').unwrap();
        let (lines, _) = rest.split_once("```").unwrap();
        for line in lines.lines() {
            if from == "app" {
                let heard = wire::heard(line);
                let good = !matches!(heard, Err(_) | Ok(ToChild::Unknown { .. }));
                assert!(good, "{line}: {heard:?}");
                n[0] += 1;
            } else {
                match wire::parse(line) {
                    Ok(FromChild::Call { call: Ok(_), .. }) => {}
                    Ok(FromChild::Answer { result: Ok(r), .. }) if r.as_deref() != Some("{}") => {
                        assert_eq!(wire::picture(r.as_deref()).unwrap().0.ops().len(), 1);
                    }
                    Ok(FromChild::Answer { .. }) => {}
                    other => panic!("{line}: {other:?}"),
                }
                n[1] += 1;
            }
        }
    }
    assert_eq!(n, [12, 15]);
    // each operation is in the table
    for kind in push_frame::KINDS {
        assert!(text.contains(&format!("`{kind}`")), "{kind}");
    }
}
