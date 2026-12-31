//! What all modules have in common, and the small ones.

use super::*;
use crate::room::{button, midi, pad, room, turn};
use push_addon::{Event, Expression};
use push_frame::KINDS;
use std::collections::BTreeSet;

#[test]
fn ids_are_different_and_plain() {
    let ids: BTreeSet<_> = ALL.iter().map(|m| m.id).collect();
    assert_eq!(ids.len(), 7);
    let plain = |c: char| c.is_ascii_lowercase() || c == '-';
    assert!(ids.iter().all(|id| id.chars().all(plain)));
    assert!(find("seq").is_some() && find("Seq").is_none());
}

/// Values that no Push sends, but the messages allow.
#[test]
fn nothing_makes_a_module_panic() {
    for m in ALL {
        let mut r = room(m.addon(), None);
        let far = |index, delta| Event::Encoder {
            cc: 200,
            index,
            delta,
            name: String::new(),
        };
        for page in 0..9 {
            for e in [far(0, i32::MAX), far(0, i32::MIN), far(-1, 1), far(8, 1)] {
                r.hear(e);
            }
            for value in [i32::MIN, 0, 127, i32::MAX] {
                for kind in [Expression::Pressure, Expression::Slide, Expression::Bend] {
                    r.hear(pad(36 + page, 2, 100));
                    let channel = 2;
                    r.hear(Event::Expression {
                        channel,
                        kind,
                        value,
                    });
                    r.draw();
                }
            }
            r.hear(midi(&[]));
            r.hear(midi(&[0xF8]));
            r.press(45);
        }
        r.addon.close(&mut r.push);
    }
}

#[test]
fn a_refused_note_is_on_the_screen() {
    let mut r = room(thru::Thru::default(), None);
    r.hear(pad(40, 7, 90));
    r.addon
        .refused(&mut r.push, "send_note", "the port is gone");
    let all = r.draw();
    assert!(all.contains("1 send error(s): the port is gone"), "{all}");
    assert!(all.contains("ERR  send_note"));
}

#[test]
fn thru_ends_its_notes_and_shows_them_in_order() {
    let mut r = room(thru::Thru::default(), None);
    for note in [50, 40, 60] {
        r.hear(pad(note, 7, 90));
    }
    let all = r.draw();
    let at = |note: &str| all.find(&format!("\"s\":\"{note}\"")).unwrap();
    assert!(at("40") < at("50") && at("50") < at("60"));
    r.did();
    r.addon.close(&mut r.push);
    assert_eq!(r.sent(), ["off 1 40", "off 1 50", "off 1 60"]);
}

#[test]
fn the_first_clock_after_start_is_the_first_beat() {
    let mut r = room(beatcount::BeatCount::default(), None);
    assert!(r.draw().contains("waiting"));
    r.hear(midi(&[0xFA]));
    for _ in 0..24 {
        r.hear(midi(&[0xF8]));
    }
    assert!(r.draw().contains("beat 1 / 4"));
    r.hear(midi(&[0xF8]));
    assert!(r.draw().contains("beat 2 / 4"));
}

#[test]
fn without_start_the_first_clock_is_the_first_beat() {
    let mut r = room(beatcount::BeatCount::default(), None);
    for _ in 0..24 {
        r.hear(midi(&[0xF8]));
    }
    assert!(r.draw().contains("beat 1 / 4"));
    r.hear(midi(&[0xF8]));
    assert!(r.draw().contains("beat 2 / 4"));
}

fn firm(channel: i32) -> Event {
    Event::Expression {
        channel,
        kind: Expression::Pressure,
        value: 100,
    }
}

#[test]
fn a_new_page_has_no_held_pad() {
    let mut r = room(padpointer::PadPointer::default(), None);
    r.hear(pad(92, 1, 80));
    r.press(45);
    r.press(44);
    r.hear(firm(1));
    assert!(!r.draw().contains("checked"));
    r.hear(pad(92, 1, 80));
    r.hear(firm(1));
    assert!(r.draw().contains("Item 1: checked"));
}

#[test]
fn the_second_pad_keeps_the_pointer() {
    let mut r = room(padpointer::PadPointer::default(), None);
    r.press(45);
    r.hear(pad(36, 2, 80));
    r.hear(pad(99, 3, 80));
    let there = r.draw();
    r.hear(pad(36, 2, 0));
    r.hear(firm(2));
    assert_eq!(r.draw(), there);
    r.hear(firm(3));
    assert!(r.draw().contains("press detected!"));
}

/// A new operation must be decided on: a page, or this list.
#[test]
fn each_operation_is_shown() {
    let mut shown = BTreeSet::new();
    let mut r = room(ui_demo::UiDemo::default(), None);
    for _ in 0..8 {
        let mut f = push_addon::Frame::new();
        r.addon.draw(&mut r.push, &mut f);
        shown.extend(f.ops().iter().map(|op| op.kind.clone()));
        r.press(45);
    }
    let missing: Vec<_> = KINDS.iter().filter(|k| !shown.contains(**k)).collect();
    let known = [
        "arc",
        "border",
        "hline",
        "image",
        "knobarc",
        "kvrows",
        "touchheader",
        "vline",
    ];
    assert_eq!(missing, known.iter().collect::<Vec<_>>());
}

#[test]
fn fonts_shows_the_size() {
    let mut r = room(ui_demo::UiDemo::default(), None);
    for _ in 0..6 {
        r.press(45);
    }
    assert!(r.draw().contains("StyledText, size 13"));
    r.hear(turn(0, 500));
    assert!(r.draw().contains("StyledText, size 52"));
    r.hear(button(27, true));
}
