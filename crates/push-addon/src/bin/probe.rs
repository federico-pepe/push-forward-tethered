//! Uses all that a helper has. `tests/probes` has the same in Python, Node and Go, and `tests/four.rs`
//! compares what they say. Change one, change all.

use push_addon::*;

struct Probe {
    mode: String,
    pictures: usize,
}

fn name(saved: Option<&str>) -> String {
    let mut name = "nothing".to_string();
    if let Some(doc) = saved {
        let read = object(doc, |r, field| {
            if field == "name" {
                name = r.string()?;
            } else {
                r.skip()?;
            }
            Ok(())
        });
        assert!(read.is_ok());
    }
    name
}

impl Addon for Probe {
    fn start(&mut self, push: &mut Push) -> Result<(), String> {
        let (name, white) = (name(push.saved.as_deref()), push.theme.white);
        push.log(&format!(
            "start {} {name} {} {}",
            push.device.name(),
            u8::from(push.supports("knob")),
            u8::from(push.supports("cube"))
        ));
        push.log(&format!(
            "white {} {} {} {}",
            white.r, white.g, white.b, white.a
        ));
        push.pad(0, 0, "green");
        push.pad(7, 7, 5);
        push.button("Play", 122);
        push.button(20, "red");
        match self.mode.as_str() {
            "refuse" => return Err("needs a cat".into()),
            "crash" => {
                let long = "x".repeat(400_000);
                push.save(&format!(r#"{{"name":"{long}"}}"#)).unwrap();
                panic!("lost the cat");
            }
            "clock" => {
                let midi = push.midi();
                std::thread::spawn(move || {
                    loop {
                        midi.clock();
                        std::thread::sleep(std::time::Duration::from_millis(1));
                    }
                });
            }
            _ => {}
        }
        Ok(())
    }

    fn event(&mut self, push: &mut Push, event: &Event) {
        let midi = push.midi();
        match event {
            Event::Pad {
                note,
                col,
                row,
                channel,
                velocity,
                pressed,
            } => {
                let on = u8::from(*pressed);
                push.log(&format!("pad {note} {col} {row} {channel} {velocity} {on}"));
                push.pad(*col as u8, *row as u8, on * 9);
                if *pressed {
                    midi.note(1, *note, *velocity);
                } else {
                    midi.note_off(1, *note);
                }
            }
            Event::Button { cc, name, pressed } => {
                push.log(&format!("button {cc} {name} {}", u8::from(*pressed)));
                if *pressed {
                    midi.cc(16, *cc, 127);
                    midi.start();
                    midi.clock();
                    midi.stop();
                    midi.resume();
                } else {
                    push.dark();
                }
            }
            Event::Encoder {
                cc,
                index,
                delta,
                name,
            } => {
                push.log(&format!("encoder {cc} {index} {delta} {name}"));
                let doc = format!(r#"{{"name":"\u00fc \"{name}\"","delta":{delta}}}"#);
                push.save(&doc).unwrap();
            }
            Event::Touch {
                note,
                name,
                touched,
            } => push.log(&format!("touch {note} {name} {}", u8::from(*touched))),
            Event::Expression {
                channel,
                kind,
                value,
            } => {
                let what = match kind {
                    Expression::Pressure => "pressure",
                    Expression::Slide => "slide",
                    Expression::Bend => "bend",
                };
                push.log(&format!("expression {channel} {what} {value}"));
            }
            Event::ExternalMidi(raw) => {
                let raw: Vec<_> = raw.iter().map(u8::to_string).collect();
                push.log(&format!("external_midi {}", raw.join(",")));
            }
        }
    }

    fn draw(&mut self, push: &mut Push, f: &mut Frame) {
        push.pad(3, 3, (self.pictures / 10) as u8);
        let (red, sky) = (rgb("red"), rgb(16));
        let k = || Knob {
            label: "CUT".into(),
            value: 12.5,
            min: -50.0,
            max: 50.0,
            color: sky,
            value_scale: 2,
            bipolar: true,
        };
        let row = |text: &str, bg| ListRow {
            text: text.into(),
            bg,
            text_col: push.theme.white,
        };
        match self.pictures {
            0 => f.text(8, 80, "a \"b\" <c> & \\", red),
            1 => f.text_scaled(8, 80, "big", red, 3),
            2 => f.styled_text(8, 80, "old", red, 700, 22.5),
            3 => f.rect(1, 2, 3, 4, red),
            4 => f.border(1, 2, 3, 4, red),
            5 => f.hline(-5, 6, 7, red),
            6 => f.vline(5, 6, 7, red),
            7 => f.meter(1, 2, 3, 4, 0.25, red, sky),
            8 => f.meter_v(1, 2, 3, 4, 1.0, red, sky),
            9 => f.arc(60, 70, 20, 0.75, red),
            10 => f.knob(60, 70, 20, k()),
            11 => f.knob_full(60, 70, 20, k()),
            12 => f.knob_arc(60, 70, 20, k()),
            13 => f.fader(
                1,
                2,
                30,
                100,
                Knob {
                    label: "VOL".into(),
                    ..Knob::default()
                },
            ),
            14 => f.list(
                ListView {
                    rows: vec![row("one", sky), row("two", Rgba::default())],
                    cursor: 1,
                    scroll: 0,
                    breadcrumb: "A > B".into(),
                    status: "ok".into(),
                    empty_text: "none".into(),
                },
                20,
                480,
                20,
                140,
            ),
            15 => f.hlist(
                HListView {
                    cols: vec![row("one", sky)],
                    empty_text: "none".into(),
                    ..HListView::default()
                },
                20,
                960,
                100,
                120,
                900,
            ),
            16 => f.header(0, 960, 20, "title"),
            17 => f.status_bar(140, 960, 20, "bad", true),
            18 => f.breadcrumb(0, 960, "A > B", "saved"),
            19 => f.kv_rows(
                20,
                480,
                20,
                100,
                140,
                &[
                    KvRow {
                        label: "BPM".into(),
                        value: "120".into(),
                        value_col: red,
                    },
                    KvRow {
                        label: "A".into(),
                        ..KvRow::default()
                    },
                ],
            ),
            20 => {
                let mut b: [SoftButton; 8] = Default::default();
                b[0] = SoftButton {
                    label: "On".into(),
                    state: State(SoftButtonState::On),
                    group: 1,
                    color: red,
                };
                b[1] = SoftButton {
                    label: "Sure?".into(),
                    state: State(SoftButtonState::Confirm),
                    ..SoftButton::default()
                };
                f.bot_strip(140, 960, 120, 20, b, "hint");
            }
            21 => f.touch_header(&[
                HeaderCol {
                    col: 2,
                    label: "Mute".into(),
                    toggle: true,
                    on: true,
                    name: "Vol".into(),
                    value: "-3 dB".into(),
                    value_color: sky,
                },
                HeaderCol {
                    col: 5,
                    ..HeaderCol::default()
                },
            ]),
            22 => f.pad_grid(700, 10, 16, &[vec![red, sky], vec![sky]]),
            23 => f.envelope(1, 2, 300, 100, &[0.0, 0.5, 1.0], red),
            24 => {
                // both are left out
                f.arc(1, 2, 3, f64::NAN, red);
                f.meter(1, 2, 3, 4, f64::INFINITY, red, sky);
                f.rect(0, 0, 9, 9, sky);
            }
            _ => {}
        }
        self.pictures += 1;
    }

    fn close(&mut self, push: &mut Push) {
        if self.mode == "much" {
            for n in 0..5000 {
                push.log(&format!("line {n}"));
            }
        }
        push.log("close");
        push.save(r#"{"name":"end"}"#).unwrap();
    }
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    if let Err(e) = run(Probe { mode, pictures: 0 }) {
        eprintln!("{e}");
    }
}
