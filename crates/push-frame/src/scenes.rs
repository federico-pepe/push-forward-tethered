//! Test pictures, the ones of the Go app. For `screensim` and the tests.

use crate::frame::*;
use push_draw::Rgba;
use push_draw::palette;
use push_draw::widgets::{SoftButtonState, Theme};

const T: Theme = Theme::DEFAULT;

type Scene = (&'static str, fn(&mut Frame));

pub const SCENES: [Scene; 11] = [
    ("botstrip", bot_strip),
    ("breadcrumb", breadcrumb),
    ("button-groups", button_groups),
    ("controls", controls),
    ("fonts", fonts),
    ("hlist", hlist),
    ("kitchen-sink", kitchen_sink),
    ("list", list),
    ("padgrid", pad_grid),
    ("text-scale", text_scale),
    ("touchheader", touch_header),
];

fn black(f: &mut Frame) {
    f.rect(0, 0, 960, 160, T.black);
}

fn named(name: &str) -> Rgba {
    palette::index(name).map_or(T.white, palette::rgb)
}

fn button(label: &str, state: SoftButtonState, group: i32) -> SoftButton {
    SoftButton {
        label: label.into(),
        state: State(state),
        group,
        ..SoftButton::default()
    }
}

fn row(text: &str) -> ListRow {
    ListRow {
        text: text.into(),
        ..ListRow::default()
    }
}

fn knob_of(label: &str, value: f64, color: Rgba) -> Knob {
    Knob {
        label: label.into(),
        value,
        max: 100.0,
        color,
        ..Knob::default()
    }
}

fn kitchen_sink(f: &mut Frame) {
    black(f);
    f.header(0, 960, 18, "screensim kitchen sink");
    let kv = |label: &str, value: &str| KvRow {
        label: label.into(),
        value: value.into(),
        ..KvRow::default()
    };
    f.kv_rows(
        20,
        300,
        14,
        100,
        90,
        &[kv("tempo", "120.0"), kv("mode", "session")],
    );
    f.meter(320, 30, 200, 10, 0.65, T.on_color, T.dark_gray);
    f.arc(700, 70, 40, 0.75, T.select);
    let mut b: [SoftButton; 8] = Default::default();
    b[0] = button("PLAY", SoftButtonState::On, 0);
    b[1] = button("STOP", SoftButtonState::Off, 0);
    b[2] = button("DEL", SoftButtonState::Confirm, 0);
    f.bot_strip(140, 960, 120, 20, b, "hint");
}

fn bot_strip(f: &mut Frame) {
    use SoftButtonState::*;
    black(f);
    let states = [Neutral, On, Off, Confirm, Neutral, On, Off, Confirm];
    f.bot_strip(140, 960, 120, 20, states.map(|s| button("BTN", s, 0)), "");
}

fn touch_header(f: &mut Frame) {
    bot_strip(f);
    let col = |col, label: &str, name: &str, value: &str| HeaderCol {
        col,
        label: label.into(),
        name: name.into(),
        value: value.into(),
        ..HeaderCol::default()
    };
    let mut cols = [
        col(0, "Loop", "Loop Start", "97.1.1"),
        col(1, "Mute", "Gain", "-6.0 dB"),
        col(2, "", "Cutoff", "1.20 kHz"),
        col(7, "Next", "Tempo", "120.0"),
    ];
    (cols[0].toggle, cols[0].on, cols[1].toggle) = (true, true, true);
    f.touch_header(&cols);
}

/// The second bar shows its status instead.
fn breadcrumb(f: &mut Frame) {
    black(f);
    f.breadcrumb(0, 960, "root / folder / deep", "");
    f.breadcrumb(20, 960, "root / folder / deep", "3 files copied");
}

/// 12 columns, 8 fit: shows the scrollbar.
fn hlist(f: &mut Frame) {
    black(f);
    let view = HListView {
        cols: vec![row("preset"); 12],
        cursor: 3,
        breadcrumb: "presets (scroll right)".into(),
        ..HListView::default()
    };
    f.hlist(view, 0, 960, 140, 120, 960);
}

fn list(f: &mut Frame) {
    black(f);
    let view = ListView {
        rows: vec![row("item"); 10],
        cursor: 2,
        breadcrumb: "root / folder".into(),
        ..ListView::default()
    };
    f.list(view, 0, 960, 14, 160);
}

/// One of three is on, and two that are on each for itself.
fn button_groups(f: &mut Frame) {
    use SoftButtonState::*;
    black(f);
    let mut custom = button("CUSTOM", Neutral, 0);
    custom.color = named("cyan_lt");
    let b = [
        button("1/16", Neutral, 1),
        button("1/8", On, 1),
        button("1/4", Neutral, 1),
        SoftButton::default(),
        button("MUTE", On, 2),
        button("SOLO", On, 2),
        SoftButton::default(),
        custom,
    ];
    f.bot_strip(140, 960, 120, 20, b, "");
}

fn controls(f: &mut Frame) {
    black(f);
    f.knob(80, 80, 35, knob_of("CUTOFF", 65.0, Rgba::default()));
    f.knob_full(210, 80, 35, knob_of("RESO", 30.0, Rgba::default()));
    f.knob_arc(340, 80, 35, knob_of("GAIN", 45.0, named("orange")));
    f.fader(480, 20, 24, 110, knob_of("VOL", 80.0, named("mint")));
    f.envelope(600, 20, 320, 110, &[0.0, 1.0, 0.6, 0.6, 0.0], T.on_color);
}

fn pad_grid(f: &mut Frame) {
    black(f);
    let color = |row, col| if row == col { T.on_color } else { T.dark_gray };
    let colors: Vec<Vec<_>> = (0..8)
        .map(|row| (0..8).map(|col| color(row, col)).collect())
        .collect();
    f.pad_grid(10, 10, 14, &colors);
}

fn text_scale(f: &mut Frame) {
    black(f);
    let mut y = 20;
    for scale in 1..=4 {
        f.text_scaled(10, y, &format!("scale {scale}x"), T.white, scale);
        y += 10 + scale * 13;
    }
    f.text(700, 20, "CUTOFF", T.gray);
    f.text_scaled(690, 45, "64", T.white, 2);
}

fn fonts(f: &mut Frame) {
    black(f);
    f.text(10, 20, "Face7x13 (default, bitmap)", T.white);
    let names = ["Regular", "Bold", "Italic", "BoldItalic"];
    for (n, name) in (0..).zip(names) {
        f.styled_text(10, 50 + n * 30, &format!("{name} 16pt"), T.white, n, 16.0);
    }
}
