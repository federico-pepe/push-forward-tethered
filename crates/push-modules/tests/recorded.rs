//! Replays what the modules of the Go app did (tests/rec, made by tools/record). A difference that we
//! want is in this file, with its reason. Never edit the recording.

use push_addon::{Call, Frame, Model, Push, Theme};
use push_frame::wire::{self, ToChild};
use push_frame::{KINDS, json};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// Changes an operation of Go into the one that we want.
type Wanted = fn(op: &mut Value);

struct Step {
    n: u64,
    event: Value,
    ops: Value,
    lights: Value,
    sent: Vec<Value>,
}

fn steps(id: &str) -> Vec<Step> {
    let all = include_str!("rec/modules.txt").lines();
    let all = all.map(|l| serde_json::from_str::<Vec<Value>>(l).expect(l));
    all.filter(|l| l[1] == id)
        .map(|l| Step {
            n: l[2].as_u64().unwrap(),
            event: l[3].clone(),
            ops: l[4].clone(),
            lights: l[5].clone(),
            sent: l[6].as_array().unwrap().clone(),
        })
        .collect()
}

#[derive(Default)]
struct Did {
    lights: [BTreeMap<String, u8>; 2],
    sent: Vec<Value>,
}

impl Did {
    fn light(&mut self, which: usize, n: u8, color: u8) {
        match color {
            0 => self.lights[which].remove(&n.to_string()),
            _ => self.lights[which].insert(n.to_string(), color),
        };
    }

    fn take(&mut self, call: Call) {
        self.sent.push(match call {
            Call::SetPad { note, color } => return self.light(0, note, color),
            Call::SetButton { cc, color } => return self.light(1, cc, color),
            Call::Log(_) => return,
            Call::SendCc { ch, cc, val } => json!(["send_cc", ch, cc, val]),
            Call::SendNote { ch, note, vel } => json!(["send_note", ch, note, vel]),
            Call::NoteOff { ch, note } => json!(["note_off", ch, note]),
            Call::StoreSet(doc) => {
                let doc: Value = serde_json::from_str(&doc).unwrap();
                json!(["store_set", doc])
            }
            other => json!([other.method()]),
        });
    }
}

/// The rate changes, and with it the place of its text.
fn steady(op: &mut Value) {
    let Some(at) = op["params"]["s"].as_str().and_then(|s| s.find(" fps")) else {
        return;
    };
    let s = op["params"]["s"].as_str().unwrap();
    let text = s[..at].trim_end_matches(|c: char| c.is_ascii_digit());
    let text = format!("{text}NN fps");
    op["params"]["x"] = json!(960 - 8 - push_draw::text::width(&text));
    op["params"]["s"] = json!(text);
}

fn ours(f: &Frame) -> Vec<Value> {
    let one = |op: &push_frame::Op| {
        let params: Value = serde_json::from_str(op.params.as_deref().unwrap()).unwrap();
        let mut op = json!({"kind": op.kind, "params": params});
        steady(&mut op);
        plain(&mut op);
        op
    };
    f.ops().iter().map(one).collect()
}

/// Our lists have no icons. And 0.57 * 100 is not 57.
fn plain(v: &mut Value) {
    match v {
        Value::Number(n) if n.is_f64() => {
            let n = (n.as_f64().unwrap() * 1e9).round() / 1e9;
            *v = if n.fract() == 0.0 {
                json!(n as i64)
            } else {
                json!(n)
            };
        }
        Value::Object(o) => {
            o.retain(|k, v| k != "Icon" || !v.is_null());
            o.values_mut().for_each(plain);
        }
        Value::Array(a) => a.iter_mut().for_each(plain),
        _ => {}
    }
}

fn replay(id: &str, wanted: Wanted) {
    let did = Arc::new(Mutex::new(Did::default()));
    let to = did.clone();
    let ops = KINDS.map(String::from).to_vec();
    let out = Arc::new(move |call| to.lock().unwrap().take(call));
    let mut push = Push::new(Model::Push3, Theme::DEFAULT, ops, None, out);
    let mut addon = push_modules::find(id).unwrap().addon();
    addon.start(&mut push).unwrap();
    let (mut want_ops, mut want_lights) = (Vec::new(), json!([{}, {}]));
    let all = steps(id);
    assert!(all.len() > 50);
    for step in all {
        let at = format!("{id}, step {}: {}", step.n, step.event);
        let mut frame = Frame::new();
        let line = step.event.as_str().unwrap_or_default();
        let left_out = id == "ui-demo" && onto_helvetica(&want_ops, &step.ops, line);
        if let Value::Array(ops) = step.ops {
            want_ops = ops;
        }
        match step.event.as_str() {
            Some("close") => addon.close(&mut push),
            Some(_) if left_out => {}
            Some(line) => {
                let Ok(ToChild::Handle(event)) = wire::heard(line) else {
                    panic!("{at}");
                };
                addon.event(&mut push, &event);
                if event == push_addon::Event::ExternalMidi(vec![0xFA]) {
                    // Go took Start itself for the first clock, so each step came one clock too early
                    addon.event(&mut push, &push_addon::Event::ExternalMidi(vec![0xF8]));
                }
            }
            None => {}
        }
        if step.event != "close" {
            addon.draw(&mut push, &mut frame);
        }
        if !step.lights.is_null() {
            want_lights = step.lights;
        }
        let mut did = did.lock().unwrap();
        let mut sent = step.sent;
        for call in &mut sent {
            if call[0] == "store_set" {
                call[1] = serde_json::from_str(call[1].as_str().unwrap()).unwrap();
            }
        }
        assert_eq!(std::mem::take(&mut did.sent), sent, "{at}");
        if step.event == "close" {
            continue; // the lights go off after it, for all add-ons
        }
        let ours = ours(&frame);
        let mut lights = json!(did.lights);
        if id == "seq" {
            // Go lit Play red, and not at the start
            for l in [&mut lights, &mut want_lights] {
                l[1].as_object_mut().unwrap().remove("85");
            }
        }
        // in Go, the pads of the playhead stayed lit after a stop
        if id != "seq" || has_playhead(&ours) {
            assert_eq!(lights, want_lights, "{at}");
        }
        let mut want = want_ops.clone();
        for op in &mut want {
            plain(op);
            if let Some(s) = op["params"]["s"].as_str() {
                // the app has another name
                op["params"]["s"] = json!(s.replacen("pushapp - ", "", 1));
            }
            wanted(op);
        }
        // no such page any more, and "fonts" has other text: src/ui_demo.rs tests it
        if page(&want).contains("helvetica") || page(&want).contains("] fonts") {
            continue;
        }
        assert_eq!(ours.len(), want.len(), "{at}\n{ours:?}\n{want:?}");
        for (ours, want) in ours.iter().zip(&want) {
            let same = json::same(&ours.to_string(), &want.to_string());
            assert!(same, "{at}\nours {ours}\nwant {want}");
        }
    }
}

fn page(ops: &[Value]) -> &str {
    let header = ops.iter().find(|op| op["kind"] == "header");
    header.map_or("", |op| op["params"]["s"].as_str().unwrap())
}

/// `ui-demo` has this page no more: the presses of D-Pad that Go needed for it are left out.
fn onto_helvetica(before: &[Value], after: &Value, event: &str) -> bool {
    let is = |ops: &[Value]| page(ops).contains("helvetica");
    let after = after.as_array().map_or(before, Vec::as_slice);
    let (right, left) = (event.contains(r#""cc":45"#), event.contains(r#""cc":44"#));
    event.contains("true")
        && (right && !is(before) && is(after) || left && is(before) && !is(after))
}

fn has_playhead(ops: &[Value]) -> bool {
    let grid = ops.iter().find(|op| op["kind"] == "padgrid").unwrap();
    let colors = [Theme::DEFAULT.select, Theme::DEFAULT.on_color];
    let colors = colors.map(|c| json!({"R": c.r, "G": c.g, "B": c.b, "A": c.a}));
    let rows = grid["params"]["colors"].as_array().unwrap();
    rows.iter()
        .flat_map(|row| row.as_array().unwrap())
        .any(|c| colors.contains(c))
}

#[test]
fn monitor() {
    replay("monitor", |_| {});
}

#[test]
fn thru() {
    replay("thru", |_| {});
}

#[test]
fn beatcount() {
    replay("beatcount", |_| {});
}

#[test]
fn seq() {
    replay("seq", |_| {});
}

#[test]
fn remap() {
    replay("remap", |op| {
        // a new rule for encoder 5 began with Push's own number, not with what it sends without a rule
        if op["params"]["s"] == "75" && op["params"]["scale"] == 2 {
            op["params"]["s"] = json!("5");
            op["params"]["x"] = json!(293);
        }
    });
}

#[test]
fn padpointer() {
    replay("padpointer", |_| {});
}

#[test]
fn ui_demo() {
    let gone = |op: &mut Value| {
        if op["kind"] == "header" {
            let s = op["params"]["s"].as_str().unwrap().replace("/9]", "/8]");
            op["params"]["s"] = json!(s.replace("[9/8] envelope", "[8/8] envelope"));
        }
    };
    replay("ui-demo", gone);
}
