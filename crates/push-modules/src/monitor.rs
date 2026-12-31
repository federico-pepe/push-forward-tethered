//! Shows all that the Push sends. The first thing to look at when a control does not work.

use crate::parts::{Log, Rate, WHITE, button_name, status, title};
use push_addon::{Addon, Event, Frame, Push};
use std::collections::BTreeSet;

const LINES: usize = 6;

#[derive(Default)]
pub struct Monitor {
    held: BTreeSet<(i32, i32)>,
    log: Log,
    encoders: [i32; 8],
    events: u64,
    last_pad: Option<String>,
    rate: Rate,
}

impl Addon for Monitor {
    fn event(&mut self, push: &mut Push, event: &Event) {
        self.events += 1;
        let line = match event {
            Event::Pad {
                note,
                col,
                row,
                channel,
                velocity,
                pressed,
            } => {
                let color = if *pressed { WHITE } else { 0 };
                push.pad(*col as u8, *row as u8, color);
                if !pressed {
                    self.held.remove(&(*col, *row));
                    return;
                }
                self.held.insert((*col, *row));
                // people count from 1
                let (col, row) = (col + 1, row + 1);
                self.last_pad = Some(format!(
                    "note {note}  col {col} row {row}  ch{channel}  vel {velocity}"
                ));
                format!("pad  {note} ({col},{row}) ch{channel} vel {velocity}")
            }
            Event::Button { cc, name, pressed } if *pressed => {
                format!("btn  {}", button_name(*cc, name, "CC (unmapped)"))
            }
            Event::Encoder {
                index, delta, name, ..
            } => {
                if let Some(sum) = self.encoders.get_mut(*index as usize) {
                    *sum = sum.saturating_add(*delta);
                }
                format!("enc  {name} {delta:+}")
            }
            Event::Touch {
                name,
                touched: true,
                ..
            } => format!("touch {name}"),
            // too many a second for the list
            _ => return,
        };
        self.log.add(LINES, line);
    }

    fn draw(&mut self, push: &mut Push, f: &mut Frame) {
        let t = &push.theme;
        title(f, t, "monitor");
        self.rate.draw(f, t, &format!("{} events", self.events));

        const CELL: i32 = 12;
        let color = |col, row| match self.held.contains(&(col, row)) {
            true => t.on_color,
            false => t.dark_gray,
        };
        let colors: Vec<Vec<_>> = (0..8)
            .map(|row| (0..8).map(|col| color(col, row)).collect())
            .collect();
        f.pad_grid(10, 28, CELL, &colors);
        let held = format!("{} held", self.held.len());
        f.text(10, 28 + 8 * CELL + 12, &held, t.gray);

        let x = 10 + 8 * CELL + 24;
        f.text(x, 34, "ENCODERS", t.gray);
        for (i, sum) in self.encoders.iter().enumerate() {
            let (col, row) = (i as i32 % 2, i as i32 / 2);
            let text = format!("{}:{sum:+}", i + 1);
            f.text(x + col * 90, 50 + row * 16, &text, t.white);
        }
        self.log.draw(f, t, x + 200, "EVENTS", 40);
        let last = self.last_pad.as_deref().unwrap_or("press a pad");
        status(f, &format!("last pad: {last}"), false);
    }
}
