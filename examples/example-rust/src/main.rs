//! Turn a knob: it is selected. Press a pad: it lights up in the color of that knob. Play is on or off.
//!
//! The same add-on is there in Python, Node and Go.

use push_addon::{Addon, Event, Frame, Knob, Push, rgb, run};
use serde_json::json;

const NAMES: [&str; 8] = [
    "red",
    "orange",
    "yellow_lt",
    "green",
    "sky",
    "blue",
    "violet",
    "pink_hot",
];

struct Example {
    values: [i32; 8],
    selected: usize,
    last: Option<(i32, i32)>,
    playing: bool,
}

impl Addon for Example {
    fn start(&mut self, push: &mut Push) -> Result<(), String> {
        let doc = push.saved.as_deref().unwrap_or("null");
        let doc: serde_json::Value = serde_json::from_str(doc).unwrap_or_default();
        if let Ok(values) = serde_json::from_value(doc["values"].clone()) {
            self.values = values;
        }
        Ok(())
    }

    fn event(&mut self, push: &mut Push, event: &Event) {
        match event {
            Event::Encoder {
                index: index @ 0..8,
                delta,
                ..
            } => {
                self.selected = *index as usize;
                let value = &mut self.values[self.selected];
                *value = (*value + delta).clamp(0, 100);
            }
            Event::Pad {
                col, row, pressed, ..
            } => {
                self.last = Some((*col, *row));
                let color = if *pressed {
                    NAMES[self.selected]
                } else {
                    "off"
                };
                push.pad(*col as u8, *row as u8, color);
            }
            Event::Button {
                name,
                pressed: true,
                ..
            } if name == "Play" => {
                self.playing = !self.playing;
                push.button("Play", if self.playing { "white" } else { "off" });
            }
            _ => {}
        }
    }

    fn draw(&mut self, _: &mut Push, frame: &mut Frame) {
        let white = rgb("white");
        frame.header(0, 960, 20, "Example");
        for (i, name) in NAMES.iter().enumerate() {
            let x = i as i32 * 120;
            if i == self.selected {
                frame.border(x + 2, 24, 116, 106, rgb(*name));
            }
            let knob = Knob {
                label: format!("KNOB {}", i + 1),
                value: self.values[i].into(),
                max: 100.0,
                color: rgb(*name),
                ..Knob::default()
            };
            frame.knob_arc(x + 60, 74, 26, knob);
        }
        let pad = match self.last {
            Some((col, row)) => format!("pad {col}, {row}"),
            None => "press a pad".into(),
        };
        frame.text(8, 150, &pad, white);
        let state = if self.playing { "playing" } else { "stopped" };
        frame.text(848, 150, state, white);
    }

    fn close(&mut self, push: &mut Push) {
        let _ = push.save(&json!({ "values": self.values }).to_string());
    }
}

fn main() -> std::io::Result<()> {
    run(Example {
        values: [50; 8],
        selected: 0,
        last: None,
        playing: false,
    })
}
