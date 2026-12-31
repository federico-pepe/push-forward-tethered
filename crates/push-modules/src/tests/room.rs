//! A made-up Push that only writes down.

use push_addon::{Addon, Call, Event, Frame, Model, Push, Theme};
use push_frame::{KINDS, Stats, render};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub struct Room<A> {
    pub addon: A,
    pub push: Push,
    did: Arc<Mutex<Vec<Call>>>,
}

pub fn room<A: Addon>(addon: A, saved: Option<&str>) -> Room<A> {
    let did = Arc::new(Mutex::new(Vec::new()));
    let to = did.clone();
    let ops = KINDS.map(String::from).to_vec();
    let out = Arc::new(move |call| to.lock().unwrap().push(call));
    let saved = saved.map(String::from);
    let mut push = Push::new(Model::Push3, Theme::DEFAULT, ops, saved, out);
    let mut addon = addon;
    addon.start(&mut push).unwrap();
    Room { addon, push, did }
}

pub fn pad(note: u8, channel: i32, velocity: u8) -> Event {
    let at = i32::from(note) - 36;
    Event::Pad {
        note,
        col: at % 8,
        row: at / 8,
        channel,
        velocity,
        pressed: velocity > 0,
    }
}

pub fn button(cc: u8, pressed: bool) -> Event {
    let name = String::new();
    Event::Button { cc, name, pressed }
}

pub fn turn(index: i32, delta: i32) -> Event {
    Event::Encoder {
        cc: (71 + index) as u8,
        index,
        delta,
        name: format!("encoder {}", index + 1),
    }
}

pub fn midi(bytes: &[u8]) -> Event {
    Event::ExternalMidi(bytes.into())
}

impl<A: Addon> Room<A> {
    pub fn hear(&mut self, event: Event) {
        self.addon.event(&mut self.push, &event);
    }

    pub fn press(&mut self, cc: u8) {
        self.hear(button(cc, true));
        self.hear(button(cc, false));
    }

    /// All since the last look.
    pub fn did(&self) -> Vec<Call> {
        std::mem::take(&mut self.did.lock().unwrap())
    }

    /// MIDI since the last look, without lights, log and settings.
    pub fn sent(&self) -> Vec<String> {
        let word = |call| match call {
            Call::SendNote { ch, note, vel } => Some(format!("on {ch} {note} {vel}")),
            Call::NoteOff { ch, note } => Some(format!("off {ch} {note}")),
            Call::SendCc { ch, cc, val } => Some(format!("cc {ch} {cc} {val}")),
            _ => None,
        };
        self.did().into_iter().filter_map(word).collect()
    }

    pub fn saved(&self) -> Vec<String> {
        let doc = |call| match call {
            Call::StoreSet(doc) => Some(doc),
            _ => None,
        };
        self.did().into_iter().filter_map(doc).collect()
    }

    /// All text in a picture. Each operation must be known, and all text ASCII.
    pub fn draw(&mut self) -> String {
        let mut f = Frame::new();
        self.addon.draw(&mut self.push, &mut f);
        assert_eq!(f.failed(), 0);
        let mut c = push_draw::Canvas::new(960, 160);
        let stats = render(&f, &mut c, &Theme::DEFAULT, Duration::from_secs(60));
        assert_eq!(stats, Stats::default());
        let params: Vec<_> = f.ops().iter().filter_map(|op| op.params.clone()).collect();
        let all = params.join("\n");
        assert!(all.is_ascii() && !all.contains("\\u"), "{all}");
        all
    }

    /// Color by note, from all since the last look.
    pub fn lights(&self) -> BTreeMap<u8, u8> {
        let mut lit = BTreeMap::new();
        for call in self.did() {
            if let Call::SetPad { note, color } = call {
                lit.insert(note, color);
            }
        }
        lit
    }
}
