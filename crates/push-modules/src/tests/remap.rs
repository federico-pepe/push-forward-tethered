use super::*;
use crate::room::{Room, button, pad, room, turn};

fn rules(all: &str) -> Room<Remap> {
    room(
        Remap::default(),
        Some(&format!(r#"{{"overrides":{{{all}}}}}"#)),
    )
}

const PAD_TO_5: &str =
    r#""note:40":{"out_type":"note","out_ch":5,"out_num":45,"out_min":0,"out_max":127}"#;

#[test]
fn a_note_ends_on_its_own_channel() {
    let mut r = rules(PAD_TO_5);
    r.hear(pad(40, 3, 90));
    assert_eq!(r.sent(), ["on 5 45 90"]);
    r.addon.close(&mut r.push);
    assert_eq!(r.sent(), ["off 5 45"]);
}

#[test]
fn a_pad_released_after_remap_was_pressed_ends() {
    let mut r = room(Remap::default(), None);
    r.hear(pad(40, 3, 90));
    r.press(EDIT);
    r.hear(pad(40, 3, 0));
    assert_eq!(r.sent(), ["on 1 40 90", "off 1 40"]);
    // chosen by this press: neither it nor its release is sent
    r.hear(pad(41, 3, 90));
    r.press(EDIT);
    r.press(EDIT);
    r.hear(pad(41, 3, 0));
    assert!(r.sent().is_empty());
}

#[test]
fn a_pad_released_after_its_rule_changed_ends_the_old_note() {
    let mut r = room(Remap::default(), None);
    r.hear(pad(40, 3, 90));
    r.press(EDIT);
    r.hear(pad(40, 4, 90)); // a second press without a release, as after a lost message
    r.hear(turn(2, 5));
    r.press(SAVE);
    r.hear(pad(40, 4, 0));
    assert_eq!(r.sent(), ["on 1 40 90", "off 1 40"]);
}

#[test]
fn a_button_held_while_remap_is_pressed_is_released() {
    let mut r = room(Remap::default(), None);
    r.hear(button(49, true));
    r.press(EDIT);
    r.hear(button(49, false));
    assert_eq!(r.sent(), ["cc 1 49 127", "cc 1 49 0"]);
}

#[test]
fn two_pads_to_one_note() {
    let other = PAD_TO_5.replace("note:40", "note:41");
    let mut r = rules(&format!("{PAD_TO_5},{other}"));
    r.hear(pad(40, 1, 90));
    r.hear(pad(41, 1, 80));
    r.hear(pad(40, 1, 0));
    assert_eq!(r.sent(), ["on 5 45 90", "on 5 45 80"]);
    r.hear(pad(41, 1, 0));
    assert_eq!(r.sent(), ["off 5 45"]);
}

#[test]
fn a_new_rule_changes_nothing() {
    let play = |r: &mut Room<Remap>| {
        r.hear(turn(0, -200));
        r.hear(turn(0, 7));
        r.hear(pad(50, 7, 33));
        r.hear(pad(50, 7, 0));
        r.press(49);
        r.sent()
    };
    let mut r = room(Remap::default(), None);
    let before = play(&mut r);
    r.press(EDIT);
    for event in [turn(0, 1), pad(50, 7, 90), button(49, true)] {
        r.hear(event);
        r.press(SAVE);
    }
    r.press(EDIT);
    assert_eq!(r.addon.rules.len(), 3);
    r.did();
    assert_eq!(play(&mut r), before);
}

#[test]
fn minimum_above_maximum() {
    let mut r = rules(
        r#""cc:71":{"out_type":"cc","out_ch":1,"out_num":9,"out_min":100,"out_max":20},
           "cc:49":{"out_type":"cc","out_ch":1,"out_num":8,"out_min":100,"out_max":20}"#,
    );
    r.press(49);
    assert_eq!(r.sent(), ["cc 1 8 20", "cc 1 8 100"]);
    r.hear(turn(0, 1));
    r.hear(turn(0, 500));
    r.hear(turn(0, -500));
    assert_eq!(r.sent(), ["cc 1 9 20", "cc 1 9 100", "cc 1 9 20"]);
}

#[test]
fn an_encoder_can_play_a_note() {
    let mut r = rules(
        r#""cc:71":{"out_type":"note","out_ch":2,"out_num":9,"out_min":0,"out_max":127},
           "cc:79":{"out_type":"cc","out_ch":2,"out_num":9,"out_min":0,"out_max":127}"#,
    );
    for delta in [5, 5, -20] {
        r.hear(turn(0, delta));
    }
    assert_eq!(r.sent(), ["on 2 9 5", "on 2 9 10", "off 2 9"]);
    r.hear(turn(0, 3));
    r.addon.close(&mut r.push);
    assert_eq!(r.sent(), ["on 2 9 3", "off 2 9"]);
    // the volume knob does something only with a rule
    let volume = |cc| Event::Encoder {
        cc,
        index: -1,
        delta: 4,
        name: String::new(),
    };
    r.hear(volume(79));
    r.hear(volume(14));
    assert_eq!(r.sent(), ["cc 2 9 4"]);
}

#[test]
fn a_wrong_number_in_the_document() {
    let good = r#"{"overrides":{"note:40":{"out_type":"note","out_ch":1,"out_num":45,"out_min":0,"out_max":1,"NAME":"a \"b\""}}}"#;
    let mut read_good = read(good).unwrap();
    assert_eq!(read(&write(&read_good)).unwrap(), read_good);
    assert_eq!(read_good.pop_first().unwrap().1.name, "a \"b\"");
    assert!(read(r#"{"overrides":null}"#).unwrap().is_empty());
    for (old, new) in [
        (r#""out_ch":1"#, r#""out_ch":0"#),
        (r#""out_ch":1"#, r#""out_ch":17"#),
        (r#""out_num":45"#, r#""out_num":200"#),
        (r#""out_num":45"#, r#""out_num":-1"#),
        ("note:40", "note:128"),
        ("note:40", "touch:4"),
        (r#""out_type":"note""#, r#""out_type":"clock""#),
    ] {
        let doc = good.replacen(old, new, 1);
        assert_ne!(doc, good);
        let mut r = room(Remap::default(), Some(&doc));
        assert!(r.addon.rules.is_empty(), "{doc}");
        r.press(EDIT);
        r.hear(pad(41, 1, 90));
        r.press(SAVE);
        assert_eq!(r.addon.rules.len(), 1);
        assert!(r.saved().is_empty(), "{doc}");
    }
}

#[test]
fn more_rules_than_lines() {
    let one = |n: usize| PAD_TO_5.replace("note:40", &format!("note:{}", 40 + n));
    let many = |n| (0..n).map(one).collect::<Vec<_>>().join(",");
    assert!(rules(&many(5)).draw().contains("note:44"));
    let all = rules(&many(20)).draw();
    assert!(all.contains("note:43") && !all.contains("note:44"));
    assert!(all.contains("and 16 more"));
}

#[test]
fn an_error_is_on_the_screen() {
    let mut r = room(Remap::default(), None);
    r.addon.refused(&mut r.push, "note_off", "no port");
    assert!(r.draw().contains("send error: no port"));
}
