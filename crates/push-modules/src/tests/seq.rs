use super::*;
use crate::room::{Room, midi, pad, room, turn};
use push_addon::Call;

/// Half a second is one step at 60 BPM, a quarter at 120.
const STEP: Duration = Duration::from_millis(250);

/// Stands on step 1 since `now`.
fn playing(notes: &[u8]) -> (Room<Seq>, Instant) {
    let mut r = room(Seq::default(), None);
    for note in notes {
        r.hear(pad(*note, 1, 100));
        r.hear(pad(*note, 1, 0));
    }
    let now = Instant::now();
    r.addon.tick(&mut r.push, now);
    (r, now)
}

fn clocks(r: &mut Room<Seq>, n: usize) {
    for _ in 0..n {
        r.hear(midi(&[0xF8]));
    }
}

#[test]
fn plays_and_ends_each_step() {
    let (mut r, now) = playing(&[36, 37, 45]);
    assert_eq!(r.sent(), ["on 1 60 100"]);
    r.addon
        .tick(&mut r.push, now + STEP - Duration::from_millis(1));
    assert!(r.sent().is_empty());
    r.addon.tick(&mut r.push, now + STEP);
    assert_eq!(r.sent(), ["off 1 60", "on 1 60 100", "on 1 61 100"]);
    // an empty step ends the one before
    r.addon.tick(&mut r.push, now + STEP * 2);
    assert_eq!(r.sent(), ["off 1 60", "off 1 61"]);
    // a late picture: 6 steps later it is step 1 again
    r.addon.tick(&mut r.push, now + STEP * 8);
    assert_eq!(r.sent(), ["on 1 60 100"]);
    r.addon.close(&mut r.push);
    assert_eq!(r.sent(), ["off 1 60"]);
}

#[test]
fn a_step_turned_off_while_it_sounds_ends() {
    let (mut r, now) = playing(&[36]);
    r.did();
    r.hear(pad(36, 1, 100));
    r.addon.tick(&mut r.push, now + STEP);
    assert_eq!(r.sent(), ["off 1 60"]);
}

#[test]
fn the_second_step_comes_with_the_thirteenth_clock() {
    let (mut r, _) = playing(&[36, 37]);
    r.did();
    r.hear(midi(&[0xFA]));
    assert_eq!(r.sent(), ["off 1 60", "on 1 60 100"]);
    clocks(&mut r, 12);
    assert!(r.sent().is_empty());
    clocks(&mut r, 1);
    assert_eq!(r.sent(), ["off 1 60", "on 1 60 100"]);
    assert_eq!(r.addon.step, 1);
    clocks(&mut r, 12);
    assert_eq!(r.addon.step, 2);
}

#[test]
fn continue_goes_on_from_the_same_clock() {
    let (mut r, _) = playing(&[]);
    r.hear(midi(&[0xFA]));
    clocks(&mut r, 1 + 12 + 5);
    r.hear(midi(&[0xFC]));
    clocks(&mut r, 50);
    r.hear(midi(&[0xFB]));
    clocks(&mut r, 6);
    assert_eq!(r.addon.step, 1);
    clocks(&mut r, 1);
    assert_eq!(r.addon.step, 2);
}

#[test]
fn a_new_tempo_keeps_the_step() {
    let (mut r, now) = playing(&[]);
    let half = STEP * 2 + STEP / 2;
    r.addon.tick(&mut r.push, now + half);
    assert_eq!(r.addon.step, 2);
    r.addon.pattern.bpm = 60;
    // half a step is left: 250 ms at 60 BPM
    r.addon
        .tick(&mut r.push, now + half + Duration::from_millis(249));
    assert_eq!(r.addon.step, 2);
    r.addon
        .tick(&mut r.push, now + half + Duration::from_millis(251));
    assert_eq!(r.addon.step, 3);
}

#[test]
fn goes_on_alone_when_the_clock_is_gone() {
    let (mut r, now) = playing(&[36]);
    r.hear(midi(&[0xFA]));
    clocks(&mut r, 1);
    let soon = now + Duration::from_secs(1);
    r.addon.tick(&mut r.push, soon);
    r.did();
    let late = Instant::now() + GONE;
    r.addon.tick(&mut r.push, late);
    assert_eq!(r.sent(), ["off 1 60"]);
    assert_eq!(r.addon.step, 1);
    r.addon.tick(&mut r.push, late + STEP);
    assert_eq!(r.addon.step, 2);
}

#[test]
fn play_is_lit_while_it_runs() {
    let mut r = room(Seq::default(), None);
    let play = |r: &Room<Seq>| {
        let lights = r.did().into_iter().filter_map(|c| match c {
            Call::SetButton { cc: 85, color } => Some(color),
            _ => None,
        });
        lights.collect::<Vec<_>>()
    };
    assert_eq!(play(&r), [WHITE]);
    r.press(85);
    assert_eq!(play(&r), [0]);
    r.hear(midi(&[0xFB]));
    assert_eq!(play(&r), [WHITE]);
}

#[test]
fn stopped_is_quiet_and_dark() {
    let (mut r, now) = playing(&[36]);
    r.did();
    r.press(85);
    let lights = r.lights();
    assert_eq!((lights[&36], lights[&44]), (GREEN, 0));
    r.addon.tick(&mut r.push, now + STEP * 3);
    assert!(r.sent().is_empty());
    r.press(85);
    r.addon.tick(&mut r.push, now + STEP * 4);
    assert_eq!(r.sent(), ["on 1 60 100"]);
}

#[test]
fn the_tempo_has_limits_and_is_saved() {
    let mut r = room(Seq::default(), None);
    r.hear(turn(0, 500));
    assert_eq!(r.addon.pattern.bpm, 240);
    let doc = r.saved().pop().unwrap();
    assert!(doc.starts_with(r#"{"bpm":240,"steps":[[false,"#), "{doc}");
    r.hear(turn(0, 1));
    r.hear(turn(1, -5));
    assert!(r.saved().is_empty());
}

#[test]
fn reads_the_document_of_the_go_app() {
    let rec = include_str!("../../tests/rec/modules.txt");
    let mut calls = rec.lines().filter(|l| l.starts_with(r#"["module","seq""#));
    let line = calls.rfind(|l| l.contains("store_set")).unwrap();
    let line: serde_json::Value = serde_json::from_str(line).unwrap();
    let doc = line[6][0][1].as_str().unwrap();
    let pattern = read(doc).unwrap();
    assert!(pattern.steps[0][1] && !pattern.steps[7][0]);
    assert_eq!(read(&write(&pattern)), Ok(pattern));
    let mut r = room(Seq::default(), Some(doc));
    assert_eq!(r.addon.pattern, pattern);
    r.hear(pad(99, 1, 100));
    assert_eq!(r.saved().len(), 1);
}

#[test]
fn a_document_of_another_shape_is_not_overwritten() {
    let row = "[false,false,false,false,false,false,false,false]";
    for doc in [
        format!(r#"{{"steps":[{}]}}"#, [row; 7].join(",")),
        format!(r#"{{"steps":[{}]}}"#, [row; 9].join(",")),
        r#"{"steps":[[true]]}"#.into(),
        r#"{"bpm":"fast"}"#.into(),
        r#"{"bpm":120.5}"#.into(),
        "[1]".into(),
    ] {
        let mut r = room(Seq::default(), Some(&doc));
        assert_eq!(r.addon.pattern, EMPTY, "{doc}");
        r.hear(pad(36, 1, 100));
        assert!(r.saved().is_empty(), "{doc}");
    }
    assert_eq!(read(r#"{"bpm":9000}"#), Ok(EMPTY));
}

#[test]
fn an_error_is_shown_for_a_while() {
    let (mut r, _) = playing(&[36]);
    r.addon.refused(&mut r.push, "store_set", "disk full");
    assert!(!r.draw().contains("disk full"));
    r.addon.refused(&mut r.push, "send_note", "no port");
    assert!(r.draw().contains("send error: no port"));
    let mut f = Frame::new();
    r.addon.draw_at(&mut r.push, &mut f, Instant::now() + ERROR);
    assert!(!format!("{f:?}").contains("send error"));
}
