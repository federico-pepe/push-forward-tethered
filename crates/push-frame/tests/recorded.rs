//! Replays what the Go app did (tests/rec, made by tools/record): same JSON, same pixels.
//! A picture that differs goes to target/compare.

use push_draw::widgets::Theme;
use push_draw::{Canvas, Rgba};
use push_frame::wire::{self, Call, FromChild};
use push_frame::{Event, Expression, Frame, KINDS, Op, Stats, render, scenes::SCENES};
use serde_json::{Value, json};
use std::path::Path;
use std::time::{Duration, Instant};

fn recording(name: &str) -> Vec<Vec<Value>> {
    let path = format!("{}/tests/rec/{name}.txt", env!("CARGO_MANIFEST_DIR"));
    let all = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    all.lines()
        .map(|l| serde_json::from_str(l).expect(l))
        .collect()
}

fn text(v: &Value) -> &str {
    v.as_str().expect("text")
}

/// Black, as the app starts each picture.
fn canvas() -> Canvas {
    let mut c = Canvas::new(960, 160);
    c.pixels_mut().fill(Theme::DEFAULT.black);
    c
}

fn drawn(f: &Frame) -> (Canvas, Stats) {
    let mut c = canvas();
    let stats = render(f, &mut c, &Theme::DEFAULT, Duration::from_secs(60));
    (c, stats)
}

fn bytes(c: &Canvas) -> impl Iterator<Item = u8> {
    c.pixels().iter().flat_map(|p| [p.r, p.g, p.b, p.a])
}

fn hash(c: &Canvas) -> String {
    let fnv = |h: u64, b: u8| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
    format!("{:016x}", bytes(c).fold(0xcbf2_9ce4_8422_2325, fnv))
}

fn save(name: &str, c: &Canvas) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/compare");
    std::fs::create_dir_all(&dir).unwrap();
    let file = std::fs::File::create(dir.join(format!("{}.png", name.replace('/', "_")))).unwrap();
    let mut png = png::Encoder::new(file, c.width() as u32, c.height() as u32);
    png.set_color(png::ColorType::Rgba);
    let mut png = png.write_header().unwrap();
    png.write_image_data(&bytes(c).collect::<Vec<_>>()).unwrap();
}

/// Names of the pictures that differ.
#[derive(Default)]
struct Differs(Vec<String>);

impl Differs {
    fn look(&mut self, name: String, c: &Canvas, want: &str) {
        if hash(c) != want {
            save(&name, c);
            self.0.push(name);
        }
    }
    fn none(self, of: usize) {
        assert!(of > 0);
        assert!(self.0.is_empty(), "{} of {of}: {:?}", self.0.len(), self.0);
    }
}

fn op(kind: &str, params: &str) -> Op {
    Op {
        kind: kind.into(),
        params: (!params.is_empty()).then(|| params.into()),
    }
}

/// The two that the recorder has, with and without see-through pixels.
fn gradient(alpha: bool) -> Canvas {
    let mut c = Canvas::new(40, 30);
    for (y, line) in (0..30u8).zip(c.pixels_mut().chunks_mut(40)) {
        for (x, p) in (0..40u8).zip(line) {
            let a = if alpha { x * 6 } else { 255 };
            *p = Rgba {
                r: x * 6,
                g: y * 8,
                b: x ^ y,
                a,
            };
        }
    }
    c
}

#[test]
fn ops_draw_the_same() {
    let all = recording("ops");
    let mut differs = Differs::default();
    for r in &all {
        let (name, kind, params) = (text(&r[1]), text(&r[2]), text(&r[3]));
        let mut f = Frame::new();
        if kind == "image" {
            f.image(2000, 2000, gradient(false));
            f.image(2000, 2000, gradient(true));
        }
        f.push(op(kind, params));
        let (c, stats) = drawn(&f);
        let want = text(&r[6]);
        if want == "panic" {
            continue; // the Go app ended here. We only must not
        }
        let got = json!([stats.unknown, stats.failed]);
        assert_eq!(got, json!([r[4], r[5]]), "{name}: {params}");
        if kind != "styledtext" {
            differs.look(format!("op {name}"), &c, want);
        }
    }
    differs.none(all.len());
}

/// Go writes the field `Icon` that we do not have.
fn no_icon(mut v: Value) -> Value {
    match &mut v {
        Value::Object(o) => {
            o.retain(|k, v| k != "Icon" || !v.is_null());
            o.values_mut().for_each(|v| *v = no_icon(v.take()));
        }
        Value::Array(a) => a.iter_mut().for_each(|v| *v = no_icon(v.take())),
        _ => {}
    }
    v
}

#[test]
fn scenes_have_the_same_json_and_pixels() {
    let all = recording("scenes");
    assert_eq!(all.len(), SCENES.len());
    let mut differs = Differs::default();
    for (r, (name, scene)) in all.iter().zip(SCENES) {
        assert_eq!(text(&r[1]), name);
        let mut f = Frame::new();
        scene(&mut f);
        let params = |p: &str| serde_json::from_str::<Value>(p).expect(p);
        let ours: Vec<_> = f
            .ops()
            .iter()
            .map(|o| json!({"kind": o.kind, "params": params(o.params.as_deref().unwrap())}))
            .collect();
        assert_eq!(Value::from(ours), no_icon(r[2].clone()), "{name}");
        let (c, stats) = drawn(&f);
        assert_eq!((stats, f.failed()), (Stats::default(), 0));
        if name != "fonts" {
            differs.look(format!("scene {name}"), &c, text(&r[3]));
        }
    }
    differs.none(all.len());
}

#[test]
fn addons_draw_the_same() {
    let all = recording("addons");
    let mut differs = Differs::default();
    for r in &all {
        // the way of the app: from the answer of the add-on to pixels
        let (f, failed) = wire::picture(Some(&json!({"ops": r[3]}).to_string())).unwrap();
        let (c, stats) = drawn(&f);
        assert_eq!((stats, failed), (Stats::default(), 0));
        differs.look(format!("{} {}", text(&r[1]), r[2]), &c, text(&r[4]));
    }
    differs.none(all.len());
}

const RED: Rgba = Rgba {
    r: 255,
    g: 0,
    b: 0,
    a: 255,
};

fn hash_of(draw: impl FnOnce(&mut Frame)) -> String {
    let mut f = Frame::new();
    draw(&mut f);
    hash(&drawn(&f).0)
}

#[test]
fn styled_text_is_the_bitmap_font() {
    for (size, scale) in [
        (-5.0, 1),
        (0.0, 1),
        (9.0, 1),
        (16.0, 1),
        (20.0, 2),
        (39.0, 3),
        (1e9, 12),
    ] {
        let styled = hash_of(|f| f.styled_text(4, 100, "Aa", RED, 1, size));
        let bitmap = hash_of(|f| f.text_scaled(4, 100, "Aa", RED, scale));
        assert_eq!(styled, bitmap, "{size}");
        assert_ne!(styled, hash_of(|_| ()));
    }
}

#[test]
fn one_bad_op_costs_one_op() {
    let ops = r#"{"ops":[{"kind":"rect","params":{"x":1e400}},{"kind":"new","params":{}},
        {"kind":"rect"},{"kind":"rect","params":{"w":5,"h":5}}]}"#;
    let (c, stats) = drawn(&wire::picture(Some(ops)).unwrap().0);
    let want = Stats {
        unknown: 1,
        failed: 2,
        late: 0,
    };
    assert_eq!((stats, c.get(2, 2)), (want, Theme::DEFAULT.white));
}

#[test]
fn a_number_that_json_has_not_leaves_out_the_op() {
    let mut f = Frame::new();
    f.meter(0, 0, 9, 9, f64::NAN, RED, RED);
    assert_eq!((f.failed(), f.ops().len()), (1, 0));
}

/// Calls `each` with every number in `v`, one after the other, set to `to`.
fn with_each_number(v: &Value, to: &Value, each: &mut dyn FnMut(&Value)) {
    fn paths(v: &Value, at: String, out: &mut Vec<String>) {
        match v {
            Value::Number(_) => out.push(at),
            Value::Object(o) => o
                .iter()
                .for_each(|(k, v)| paths(v, format!("{at}/{k}"), out)),
            Value::Array(a) => {
                for (i, v) in a.iter().enumerate().take(2) {
                    paths(v, format!("{at}/{i}"), out);
                }
            }
            _ => {}
        }
    }
    let mut all = Vec::new();
    paths(v, String::new(), &mut all);
    for p in all {
        let mut v = v.clone();
        *v.pointer_mut(&p).unwrap() = to.clone();
        each(&v);
    }
}

#[test]
fn huge_numbers_do_not_hang_or_crash() {
    let all = recording("ops");
    let huge = [
        json!(i32::MAX),
        json!(i32::MIN),
        json!(i64::MAX),
        json!(1e308),
    ];
    for kind in KINDS {
        let cases = all.iter().filter(|r| r[2] == kind && r[5] == 0);
        // the one with the most in it
        let base = cases.max_by_key(|r| text(&r[3]).len()).expect(kind);
        let base: Value = serde_json::from_str(text(&base[3])).unwrap();
        for to in &huge {
            with_each_number(&base, to, &mut |v| {
                let mut f = Frame::new();
                f.image(0, 0, gradient(true));
                f.push(op(kind, &v.to_string()));
                let start = Instant::now();
                drawn(&f);
                let took = start.elapsed();
                assert!(took < Duration::from_secs(2), "{took:?}: {kind} {v}");
            });
        }
    }
}

/// What is cheap to send must not be slow to draw. All of these took seconds or minutes.
#[test]
fn many_parts_do_not_hang() {
    let list = |part: &str, n: usize| vec![part; n].join(",");
    let grid = |x: i32, cell: i32| {
        let rows = format!("[{}],{}", list("{}", 300_000), list("[]", 300_000));
        format!(r#"{{"x":{x},"cell":{cell},"colors":[{rows}]}}"#)
    };
    let points = |n| format!(r#"{{"w":960,"h":160,"points":[{}]}}"#, list("0,1", n));
    let rows = |name: &str, view: &str| {
        let rows = list(r#"{"Text":"a"}"#, 200_000);
        format!(
            r#"{{"w":960,"h":1,"row_h":1,"col_w":1,"max_y":2147483647,"max_x":2147483647,"{view}":{{"{name}":[{rows}]}}}}"#
        )
    };
    let columns = format!(r#"{{"cols":[{}]}}"#, list(r#"{"Label":"a"}"#, 200_000));
    let kv = list(r#"{"Label":"a"}"#, 200_000);
    let kv = format!(r#"{{"w":9,"row_h":1,"max_y":2147483647,"rows":[{kv}]}}"#);
    let long = format!(
        r#"{{"baseline":50,"scale":9,"x":-2147483648,"s":"{}"}}"#,
        "a".repeat(4_000_000)
    );
    for (kind, params) in [
        ("padgrid", grid(0, 9)),
        ("padgrid", grid(0, 0)),
        ("padgrid", grid(-1_000_000, 3)),
        ("envelope", points(700_000)),
        ("envelope", points(4_000)),
        ("list", rows("Rows", "view")),
        ("hlist", rows("Cols", "view")),
        ("touchheader", columns),
        ("kvrows", kv),
        ("text", long),
    ] {
        let mut f = Frame::new();
        f.push(op(kind, &params));
        let start = Instant::now();
        drawn(&f);
        let took = start.elapsed();
        assert!(
            took < Duration::from_secs(1),
            "{took:?}: {kind} {}",
            &params[..60]
        );
    }
}

/// Only cells on the screen are drawn: must not change what one sees.
#[test]
fn a_grid_over_each_edge_is_whole() {
    let color = |row: usize, col: usize| Rgba {
        r: (row * 7) as u8,
        g: (col * 5) as u8,
        b: 9,
        a: 255,
    };
    let colors: Vec<Vec<_>> = (0..60)
        .map(|row| (0..200).map(|col| color(row, col)).collect())
        .collect();
    for (x, y, cell) in [
        (0, 0, 14),
        (-33, -41, 14),
        (900, 150, 9),
        (-1000, -300, 9),
        (5, -160, 3),
        (2000, 0, 9),
        (0, 0, 2),
        (0, 0, -9),
    ] {
        let mut f = Frame::new();
        f.pad_grid(x, y, cell, &colors);
        let mut c = canvas();
        push_draw::widgets::draw_pad_grid(&mut c, x, y, cell, 200, 60, |col, row| {
            colors[row as usize][col as usize]
        });
        assert_eq!(hash(&drawn(&f).0), hash(&c), "{x} {y} {cell}");
    }
}

#[test]
fn the_time_for_a_picture_has_an_end() {
    let mut f = Frame::new();
    for _ in 0..200_000 {
        f.push(op("knobarc", r#"{"r":999}"#));
    }
    let start = Instant::now();
    let limit = Duration::from_millis(100);
    let stats = render(&f, &mut canvas(), &Theme::DEFAULT, limit);
    assert!(start.elapsed() < Duration::from_secs(1));
    assert!(stats.late > 1000 && stats.late < 200_000, "{stats:?}");
}

// ---- messages

fn events() -> Vec<Event> {
    let pad = |note, col, row, channel, velocity, pressed| Event::Pad {
        note,
        col,
        row,
        channel,
        velocity,
        pressed,
    };
    let button = |cc, name: &str, pressed| Event::Button {
        cc,
        name: name.into(),
        pressed,
    };
    let encoder = |cc, index, delta, name: &str| Event::Encoder {
        cc,
        index,
        delta,
        name: name.into(),
    };
    let touch = |note, name: &str, touched| Event::Touch {
        note,
        name: name.into(),
        touched,
    };
    let express = |channel, kind, value| Event::Expression {
        channel,
        kind,
        value,
    };
    vec![
        pad(36, 0, 0, 1, 100, true),
        pad(99, 7, 7, 16, 0, false),
        button(85, "Play", true),
        button(1, "", false),
        encoder(71, 0, -11, "Encoder 1"),
        encoder(70, -1, 1, ""),
        touch(0, "Encoder 1", true),
        touch(12, "", false),
        express(2, Expression::Pressure, 127),
        express(3, Expression::Slide, 64),
        express(4, Expression::Bend, -8192),
        Event::ExternalMidi(vec![0xf8]),
        Event::ExternalMidi(vec![0x90, 60, 100]),
        Event::ExternalMidi(vec![0xf0, 0, 0x21, 0x1d, 0xf7]),
    ]
}

/// `push-addon` reads what the app writes.
#[test]
fn hears_what_we_send() {
    use wire::ToChild;
    let mut n = 0;
    for r in recording("messages").iter().filter(|r| r[0] == "to_child") {
        let line = text(&r[1]);
        let again = match wire::heard(line).unwrap() {
            ToChild::Init {
                id,
                device,
                theme,
                ops,
            } => {
                assert_eq!(ops, push_frame::KINDS);
                wire::init(id, &device, &theme)
            }
            ToChild::Handle(e) => wire::handle(&e),
            ToChild::Draw { id } => wire::draw(id),
            ToChild::Close { id } => wire::close(id),
            // answers: their own test
            ToChild::Answer { .. } => continue,
            ToChild::Unknown { method, .. } => panic!("{method}"),
        };
        let value = |s: &str| serde_json::from_str::<Value>(s).unwrap();
        assert_eq!(value(&again), value(line));
        n += 1;
    }
    assert!(n > 8, "{n}");
}

#[test]
fn lines_to_the_child_are_the_same() {
    let mut ours = vec![wire::init(1, "Push 3", &Theme::DEFAULT), wire::draw(2)];
    ours.extend(events().iter().map(wire::handle));
    ours.push(wire::close(73));
    let all = recording("messages");
    let want: Vec<_> = all.iter().filter(|r| r[0] == "to_child").collect();
    assert_eq!(ours.len(), want.len());
    for (ours, want) in ours.iter().zip(want) {
        assert_eq!(ours.matches('\n').count(), 1);
        assert!(ours.ends_with('\n'));
        let json = |s: &str| serde_json::from_str::<Value>(s).expect(s);
        assert_eq!(json(ours), json(text(&want[1])));
    }
}

/// As the recorder writes it down.
fn written(c: &Call) -> Value {
    match c {
        Call::SetPad { note, color } => json!(["set_pad", note, color]),
        Call::SetButton { cc, color } => json!(["set_button", cc, color]),
        Call::SendCc { ch, cc, val } => json!(["send_cc", ch, cc, val]),
        Call::SendNote { ch, note, vel } => json!(["send_note", ch, note, vel]),
        Call::NoteOff { ch, note } => json!(["note_off", ch, note]),
        Call::SendClock => json!(["send_clock"]),
        Call::SendStart => json!(["send_start"]),
        Call::SendContinue => json!(["send_continue"]),
        Call::SendStop => json!(["send_stop"]),
        Call::Log(s) => json!(["log", s]),
        Call::StoreGet => json!(["store_get"]),
        Call::StoreSet(doc) => json!(["store_set", doc]),
    }
}

fn unhex(s: &str) -> Vec<u8> {
    let two = |i| u8::from_str_radix(&s[i..i + 2], 16).unwrap();
    (0..s.len()).step_by(2).map(two).collect()
}

/// The app in small. Gives its calls and its answer. A fault is only "log": the words are ours.
fn app(line: &[u8], doc: &mut Option<String>) -> (Vec<Value>, Vec<String>) {
    let fault = vec![json!("fault")];
    let Some(line) = wire::Lines::new(line).next() else {
        return (vec![], vec![]);
    };
    let Ok(m) = wire::parse(&line.unwrap()) else {
        return (fault, vec![]);
    };
    let wants = m.wants_answer();
    let FromChild::Call { id, method, call } = m else {
        return (vec![], vec![]);
    };
    match call {
        Err(_) if method == "log" => (vec![], vec![]),
        Err(why) if wants => (vec![], vec![wire::refused(id, &why)]),
        Err(_) => (fault, vec![]),
        Ok(call) => {
            let answer = match &call {
                Call::StoreGet => wire::stored(id, doc.as_deref()).unwrap(),
                Call::StoreSet(d) => {
                    *doc = Some(d.clone());
                    wire::done(id)
                }
                _ => wire::done(id),
            };
            let answers = if wants { vec![answer] } else { vec![] };
            (vec![written(&call)], answers)
        }
    }
}

#[test]
fn lines_from_the_child_mean_the_same() {
    let all = recording("messages");
    let mut n = 0;
    let mut doc = None;
    for r in all.iter().filter(|r| r[0] == "from_child") {
        n += 1;
        let line = &r[2];
        let (calls, answers) = app(&unhex(text(&r[1])), &mut doc);
        // the Go app logs a fault, with other words
        let ours_too = ["malformed line", "unknown notification", "set_pad: "];
        let is_fault =
            |c: &Value| c[0] == "log" && ours_too.iter().any(|t| text(&c[1]).starts_with(t));
        let want: Vec<_> = (r[3].as_array().unwrap().iter())
            .map(|c| {
                if is_fault(c) {
                    json!("fault")
                } else {
                    c.clone()
                }
            })
            .collect();
        assert_eq!(calls, want, "{line}");

        let want = r[4].as_array().unwrap();
        assert_eq!(answers.len(), want.len(), "{line}");
        for (ours, want) in answers.iter().zip(want) {
            let (ours, want) = (ours.trim_end(), text(want));
            let error = |s: &str| s.contains(r#""error""#);
            // unknown methods: the same words
            if error(want) && !want.contains("unknown") {
                assert!(error(ours), "{line}: {ours}");
            } else {
                assert_eq!(ours, want, "{line}");
            }
        }
    }
    assert!(n > 50);
}

#[test]
fn answers_to_draw_mean_the_same() {
    let all = recording("messages");
    let mut n = 0;
    for r in all.iter().filter(|r| r[0] == "drawn") {
        n += 1;
        let line = text(&r[1]).replace("ID", "5");
        let Ok(FromChild::Answer { id: 5, result }) = wire::parse(&line) else {
            panic!("{line}");
        };
        let logs = r[3].as_array().map_or(0, Vec::len);
        let got = result.and_then(|r| wire::picture(r.as_deref()).map_err(|e| e.to_string()));
        let ops = match got {
            Ok((f, failed)) => {
                assert_eq!(usize::from(failed > 0), logs, "{line}");
                f.ops().iter().map(|o| json!([o.kind, o.params])).collect()
            }
            Err(_) => {
                assert_eq!(logs, 1, "{line}");
                vec![]
            }
        };
        assert_eq!(Value::from(ops), r[2], "{line}");
    }
    assert!(n > 10);
}

/// The Go app stored documents over many lines, and Node ends a line at U+2028 too.
#[test]
fn a_stored_document_stays_on_one_line() {
    let doc = "{\n  \"a b\": \"c  \\\" d\u{2028}\u{2029}\",\r\n\t\"n\": [1, 2.50]\n}\n";
    let line = wire::stored(3, Some(doc)).unwrap();
    let want = r#"{"id":3,"result":{"doc":{"a b":"c  \" d\u2028\u2029","n":[1,2.50]}}}"#;
    assert_eq!(line, format!("{want}\n"));
    for bad in ["", "{", "{} {}", "{\"a\":\"b\nc\"}"] {
        assert!(wire::stored(3, Some(bad)).is_err(), "{bad}");
    }
    let event = Event::Button {
        cc: 1,
        name: "a\u{2028}\u{2029}".into(),
        pressed: true,
    };
    for line in [wire::handle(&event), wire::refused(1, "\u{2028}")] {
        assert!(!line.contains(['\u{2028}', '\u{2029}']), "{line}");
    }
}
