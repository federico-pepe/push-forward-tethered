//! The real program, started as the app starts itself for a built-in module. Needs no Push.

use push_draw::widgets::Theme;
use push_frame::wire::{self, FromChild, Lines};
use std::io::Write;
use std::process::{Command, Stdio};

fn program() -> Command {
    Command::new(env!("CARGO_BIN_EXE_push-forward-tethered"))
}

/// Starts it, gets a picture, closes it.
fn run(id: &str) {
    let mut child = program()
        .args(["module", id])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut to = child.stdin.take().unwrap();
    let lines = [
        wire::init(1, "Push 3", &Theme::DEFAULT),
        wire::stored(1, None).unwrap(),
        wire::draw(2),
        wire::close(3),
    ];
    to.write_all(lines.concat().as_bytes()).unwrap();
    // its stdin stays open: only `close` ends it
    let mut answers = Vec::new();
    for line in Lines::new(child.stdout.take().unwrap()) {
        if let FromChild::Answer { id, result } = wire::parse(&line.unwrap()).unwrap() {
            answers.push((id, result.unwrap().unwrap_or_default()));
        }
    }
    assert!(child.wait().unwrap().success(), "{id}");
    drop(to);
    let ids: Vec<i64> = answers.iter().map(|a| a.0).collect();
    assert_eq!(ids, [1, 2, 3], "{id}");
    let (picture, failed) = wire::picture(Some(&answers[1].1)).unwrap();
    assert!(picture.ops().len() > 2 && failed == 0, "{id}");
}

#[test]
fn runs_each_module_over_the_pipe() {
    // one after the other, a few times: none may hang at the end
    for _ in 0..3 {
        for m in push_modules::ALL {
            run(m.id);
        }
    }
}

#[test]
fn module_without_a_known_name_is_an_error() {
    for args in [&["module"][..], &["module", "x"]] {
        let done = program().args(args).output().unwrap();
        assert_eq!(done.status.code(), Some(1));
        assert!(!done.stderr.is_empty() && done.stdout.is_empty());
    }
}
