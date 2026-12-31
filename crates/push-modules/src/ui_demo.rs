//! What an add-on can draw, one page for each group, moved by the real controls.

use crate::parts::{BAR, H, W, WHITE, status, title};
use push_addon::{
    Addon, Event, Frame, HListView, Knob, ListRow, ListView, Push, SoftButton, SoftButtonState,
    State, Theme, rgb,
};
use push_map::buttons::{CC_DPAD_LEFT, CC_DPAD_RIGHT, CC_SCREEN_BOT_1, CC_SCREEN_BOT_8};

const PAGES: [&str; 8] = [
    "bars", "knobs", "meters", "lists", "buttons", "pad grid", "fonts", "envelope",
];

#[derive(Default)]
pub struct UiDemo {
    page: usize,
    /// 0 to 100.
    encoders: [i32; 8],
    /// By row and column.
    pads: [[bool; 8]; 8],
    /// One of the first three buttons.
    selected: Option<usize>,
    /// Buttons 5 and 6, each for itself.
    on: [bool; 2],
}

impl UiDemo {
    fn value(&self, encoder: usize) -> f64 {
        f64::from(self.encoders[encoder])
    }

    fn part(&self, encoder: usize) -> f64 {
        self.value(encoder) / 100.0
    }

    fn knob(&self, label: &str, encoder: usize) -> Knob {
        Knob {
            label: label.into(),
            value: self.value(encoder),
            max: 100.0,
            ..Knob::default()
        }
    }

    fn lists(&self, f: &mut Frame, t: &Theme) {
        let rows = |n: usize, name: &str| {
            let row = |i| ListRow {
                text: format!("{name}{}", i + 1),
                bg: t.black,
                text_col: t.white,
            };
            (0..n).map(row).collect()
        };
        let cursor = (self.part(5) * 14.0) as i32;
        let list = ListView {
            rows: rows(15, "item "),
            cursor,
            scroll: (cursor - 2).clamp(0, 11),
            breadcrumb: "List (enc 6)".into(),
            ..ListView::default()
        };
        f.list(list, 20, W, 13, 90);
        const WIDE: i32 = 110;
        let cursor = (self.part(6) * 9.0) as i32;
        let list = HListView {
            cols: rows(10, "c"),
            cursor,
            scroll: (cursor - W / WIDE / 2).clamp(0, 10 - W / WIDE),
            breadcrumb: "HList (enc 7)".into(),
            ..HListView::default()
        };
        f.hlist(list, 95, W, 40, WIDE, W);
    }

    fn buttons(&self, f: &mut Frame, t: &Theme) {
        let help = "press soft buttons 1-3: exclusive group  |  5-6: independent toggles";
        f.text(10, 40, help, t.gray);
        let button = |label: &str, on: bool, group| SoftButton {
            label: label.into(),
            state: State(match on {
                true => SoftButtonState::On,
                false => SoftButtonState::Neutral,
            }),
            group,
            ..SoftButton::default()
        };
        let one = |label, i| button(label, self.selected == Some(i), 1);
        let pink = SoftButton {
            color: rgb("pink_hot"),
            ..button("PINK", false, 0)
        };
        let all = [
            one("1/16", 0),
            one("1/8", 1),
            one("1/4", 2),
            SoftButton::default(),
            button("MUTE", self.on[0], 2),
            button("SOLO", self.on[1], 2),
            SoftButton::default(),
            pink,
        ];
        f.bot_strip(BAR, W, W / 8, 18, all, "");
    }
}

impl Addon for UiDemo {
    fn event(&mut self, push: &mut Push, event: &Event) {
        match event {
            Event::Button {
                cc, pressed: true, ..
            } => match *cc {
                CC_DPAD_LEFT => self.page = (self.page + PAGES.len() - 1) % PAGES.len(),
                CC_DPAD_RIGHT => self.page = (self.page + 1) % PAGES.len(),
                CC_SCREEN_BOT_1..=CC_SCREEN_BOT_8 => match usize::from(cc - CC_SCREEN_BOT_1) {
                    i @ 0..=2 => self.selected = Some(i),
                    i @ 4..=5 => self.on[i - 4] = !self.on[i - 4],
                    _ => {}
                },
                _ => {}
            },
            Event::Pad {
                col: col @ 0..8,
                row: row @ 0..8,
                pressed: true,
                ..
            } => {
                let on = &mut self.pads[*row as usize][*col as usize];
                *on = !*on;
                push.pad(*col as u8, *row as u8, if *on { WHITE } else { 0 });
            }
            Event::Encoder {
                index: index @ 0..8,
                delta,
                ..
            } => {
                // held at the ends: a turn back is seen at once
                let value = &mut self.encoders[*index as usize];
                *value = value.saturating_add(*delta).clamp(0, 100);
            }
            _ => {}
        }
    }

    fn draw(&mut self, push: &mut Push, f: &mut Frame) {
        let t = &push.theme;
        let name = PAGES[self.page];
        title(
            f,
            t,
            &format!(
                "ui-demo  [{}/{}] {name}  (D-Pad left/right to change page)",
                self.page + 1,
                PAGES.len()
            ),
        );
        match name {
            "bars" => {
                f.breadcrumb(24, W, "Header (above) + Breadcrumb (this bar)", "");
                status(f, "StatusBar, normal state", false);
            }
            "knobs" => {
                f.knob(140, 75, 35, self.knob("Knob (enc 1)", 0));
                f.knob_full(360, 75, 35, self.knob("KnobFull (enc 2)", 1));
            }
            "meters" => {
                f.meter(40, 40, 260, 14, self.part(2), t.on_color, t.dark_gray);
                f.text(40, 70, "Meter (enc 3)", t.gray);
                f.meter_v(340, 30, 24, 90, self.part(3), t.on_color, t.dark_gray);
                f.text(340, 132, "MeterV (enc 4)", t.gray);
                f.fader(560, 30, 24, 90, self.knob("Fader (enc 5)", 4));
            }
            "lists" => self.lists(f, t),
            "buttons" => return self.buttons(f, t),
            "pad grid" => {
                let help = "press pads to toggle cells (also lights their own LED)";
                f.text(300, 40, help, t.gray);
                let color = |on: &bool| if *on { t.on_color } else { t.dark_gray };
                let colors = self.pads.map(|row| row.iter().map(color).collect());
                f.pad_grid(10, 28, 14, &colors);
            }
            "fonts" => {
                f.text(10, 40, "enc 1: size. The font has whole sizes only", t.gray);
                let size = 13.0 + self.part(0) * 39.0;
                let text = format!("StyledText, size {size:.0}");
                f.styled_text(10, 80, &text, t.white, 0, size);
                f.text_scaled(10, 130, "TextScaled 2x", t.white, 2);
            }
            _ => {
                f.text(10, 40, "enc 1-5: envelope points", t.gray);
                let points: Vec<f64> = (0..5).map(|i| self.part(i)).collect();
                f.envelope(40, 50, W - 80, H - 80, &points, t.on_color);
            }
        }
        status(f, "turn encoders 1-8 to change values on this page", false);
    }
}
