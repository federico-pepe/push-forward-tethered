//! Sends the controls to other programs, as `thru`. But a rule can say for each control what it sends.
//!
//! Button 1 below the screen: choose a control, then turn encoders 1 to 5 to change its rule. Button 8
//! saves it, button 7 removes it.

use crate::parts::{BAR, Log, Rate, W, button_name, status, title};
use push_addon::{
    Addon, Bad, Event, Frame, KvRow, Push, Reader, SoftButton, SoftButtonState, State, object,
};
use push_draw::text;
use push_frame::json::quoted;
use push_map::buttons::{CC_ENCODER_1, CC_SCREEN_BOT_1, CC_SCREEN_BOT_7, CC_SCREEN_BOT_8};
use std::collections::BTreeMap;

const EDIT: u8 = CC_SCREEN_BOT_1;
const CLEAR: u8 = CC_SCREEN_BOT_7;
const SAVE: u8 = CC_SCREEN_BOT_8;
const START: i32 = 64;
const LINES: usize = 5;
/// Rules that fit on the screen.
const ROWS: usize = 5;

/// A control. A pad has no channel here: with MPE it has another one for each press.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Source {
    Cc(u8),
    Note(u8),
}

impl Source {
    fn key(self) -> String {
        match self {
            Source::Cc(n) => format!("cc:{n}"),
            Source::Note(n) => format!("note:{n}"),
        }
    }

    fn read(key: &str) -> Option<Source> {
        let (kind, n) = key.split_once(':')?;
        let n = n.parse().ok().filter(|n| *n < 128)?;
        match kind {
            "cc" => Some(Source::Cc(n)),
            "note" => Some(Source::Note(n)),
            _ => None,
        }
    }

    /// What it sends without a rule.
    fn usual(self) -> Rule {
        let (note, num) = match self {
            Source::Note(n) => (true, n),
            Source::Cc(cc @ CC_ENCODER_1..=78) => (false, cc - CC_ENCODER_1 + 1),
            Source::Cc(cc) => (false, cc),
        };
        Rule {
            note,
            ch: 1,
            num,
            min: 0,
            max: 127,
            name: String::new(),
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
struct Rule {
    /// Else a controller.
    note: bool,
    ch: u8,
    num: u8,
    /// Above `max`: the other way round.
    min: u8,
    max: u8,
    /// Only for people who write the file by hand.
    name: String,
}

impl Rule {
    fn kind(&self) -> &'static str {
        if self.note { "note" } else { "cc" }
    }

    /// `v`: 0 to 127.
    fn scale(&self, v: u8) -> u8 {
        let (min, max) = (i32::from(self.min), i32::from(self.max));
        (min + i32::from(v.min(127)) * (max - min) / 127) as u8
    }

    fn read(r: &mut Reader) -> Result<Rule, Bad> {
        let (mut note, mut name, mut n) = (false, String::new(), [0; 4]);
        r.object(|r, field| {
            let at = match field.to_ascii_lowercase().as_str() {
                "out_type" => {
                    note = match r.string()?.as_str() {
                        "note" => true,
                        "cc" => false,
                        _ => return r.bad("\"out_type\" is \"cc\" or \"note\""),
                    };
                    return Ok(());
                }
                "name" => {
                    name = r.string()?;
                    return Ok(());
                }
                "out_ch" => 0,
                "out_num" => 1,
                "out_min" => 2,
                "out_max" => 3,
                _ => return r.skip().map(drop),
            };
            n[at] = match r.number()?.parse() {
                Ok(v @ 0..=127) => v,
                _ => return r.bad("numbers are 0 to 127"),
            };
            Ok(())
        })?;
        let [ch, num, min, max] = n;
        if !(1..=16).contains(&ch) {
            return r.bad("\"out_ch\" is 1 to 16");
        }
        Ok(Rule {
            note,
            ch,
            num,
            min,
            max,
            name,
        })
    }
}

type Rules = BTreeMap<Source, Rule>;

fn read(doc: &str) -> Result<Rules, Bad> {
    let mut rules = Rules::new();
    object(doc, |r, name| {
        if !name.eq_ignore_ascii_case("overrides") {
            return r.skip().map(drop);
        }
        if r.null() {
            return Ok(());
        }
        r.object(|r, key| {
            let Some(source) = Source::read(key) else {
                return r.bad("a control is \"cc:N\" or \"note:N\"");
            };
            rules.insert(source, Rule::read(r)?);
            Ok(())
        })
    })?;
    Ok(rules)
}

fn write(rules: &Rules) -> String {
    let one = |(source, r): (&Source, &Rule)| {
        let name = match r.name.as_str() {
            "" => String::new(),
            name => format!(r#","name":{}"#, quoted(name)),
        };
        format!(
            r#""{}":{{"out_type":"{}","out_ch":{},"out_num":{},"out_min":{},"out_max":{}{name}}}"#,
            source.key(),
            r.kind(),
            r.ch,
            r.num,
            r.min,
            r.max
        )
    };
    let all: Vec<String> = rules.iter().map(one).collect();
    format!(r#"{{"overrides":{{{}}}}}"#, all.join(","))
}

#[derive(Default)]
enum Screen {
    #[default]
    Rules,
    /// The next control that you touch is chosen.
    Choose,
    Edit(Source, Rule),
}

/// A control that is down, with what its press sent: the release must fit to that.
struct Down {
    rule: Rule,
    /// There was a rule. Else `rule` is what it always sends.
    ruled: bool,
}

#[derive(Default)]
pub struct Remap {
    rules: Rules,
    screen: Screen,
    down: BTreeMap<Source, Down>,
    /// Notes from encoders, by channel and note: an encoder has no release.
    turned: BTreeMap<Source, (u8, u8)>,
    /// Position of each encoder, by its rule or without.
    positions: BTreeMap<(Source, bool), i32>,
    log: Log,
    last: Option<String>,
    sent: u64,
    error: Option<String>,
    rate: Rate,
}

impl Remap {
    fn sent(&mut self, line: String) {
        self.sent += 1;
        self.log.add(LINES, line.clone());
        self.last = Some(line);
    }

    /// Does another control hold this note?
    fn sounds(&self, note: (u8, u8)) -> bool {
        let down = |d: &Down| d.rule.note && (d.rule.ch, d.rule.num) == note;
        self.down.values().any(down) || self.turned.values().any(|n| *n == note)
    }

    fn press(&mut self, push: &Push, source: Source, value: u8, name: &str) {
        let ruled = self.rules.get(&source).cloned();
        let down = Down {
            ruled: ruled.is_some(),
            rule: ruled.unwrap_or_else(|| source.usual()),
        };
        let (rule, value) = (&down.rule, down.rule.scale(value));
        let line = match (down.ruled, rule.note) {
            (true, _) => arrow(source, rule, value),
            (false, true) => format!("note {} on  vel {value}", rule.num),
            (false, false) => format!("cc   {} = {value}  ({name})", rule.num),
        };
        if rule.note {
            push.midi().note(rule.ch, rule.num, value);
        } else {
            push.midi().cc(rule.ch, rule.num, value);
        }
        self.down.insert(source, down);
        self.sent(line);
    }

    /// Only what this control began: a press for the editor has no release.
    fn release(&mut self, push: &Push, source: Source, name: &str) {
        let Some(Down { rule, ruled }) = self.down.remove(&source) else {
            return;
        };
        if rule.note {
            if !self.sounds((rule.ch, rule.num)) {
                push.midi().note_off(rule.ch, rule.num);
            }
            let from = match ruled {
                true => format!("{} -> ", source.key()),
                false => String::new(),
            };
            return self.sent(format!("{from}note {} off", rule.num));
        }
        let value = rule.scale(0);
        push.midi().cc(rule.ch, rule.num, value);
        self.sent(match ruled {
            true => arrow(source, &rule, value),
            false => format!("cc   {} = {value}  ({name})", rule.num),
        });
    }

    fn turn(&mut self, push: &Push, source: Source, index: i32, delta: i32) {
        let ruled = self.rules.get(&source).cloned();
        let on_screen = (0..8).contains(&index);
        let (rule, start) = match &ruled {
            Some(rule) => (rule.clone(), 0),
            None if on_screen => (source.usual(), START),
            None => return,
        };
        let position = self
            .positions
            .entry((source, ruled.is_some()))
            .or_insert(start);
        let (min, max) = (rule.min.min(rule.max), rule.min.max(rule.max));
        *position = position.saturating_add(delta).clamp(min.into(), max.into());
        let value = *position as u8;
        let line = match ruled {
            Some(_) => arrow(source, &rule, value),
            None => format!("cc   {} = {value}  (enc {})", rule.num, index + 1),
        };
        if !rule.note {
            push.midi().cc(rule.ch, rule.num, value);
            return self.sent(line);
        }
        let note = (rule.ch, rule.num);
        if self.turned.get(&source) != Some(&note) || value == 0 {
            self.end_turned(push, source);
        }
        if value > 0 {
            push.midi().note(rule.ch, rule.num, value);
            self.turned.insert(source, note);
        }
        self.sent(line);
    }

    fn end_turned(&mut self, push: &Push, source: Source) {
        if let Some(note) = self.turned.remove(&source)
            && !self.sounds(note)
        {
            push.midi().note_off(note.0, note.1);
        }
    }

    fn choose(&mut self, source: Source) {
        let rule = self.rules.get(&source).cloned();
        self.screen = Screen::Edit(source, rule.unwrap_or_else(|| source.usual()));
    }

    /// True: this button belongs to the editor, always.
    fn editor_button(&mut self, push: &mut Push, cc: u8, pressed: bool) -> bool {
        if ![EDIT, CLEAR, SAVE].contains(&cc) {
            return false;
        }
        if !pressed {
            return true;
        }
        match (cc, std::mem::take(&mut self.screen)) {
            (EDIT, Screen::Rules) => {
                self.screen = Screen::Choose;
                push.button(EDIT, 127);
            }
            (EDIT, Screen::Choose) => push.button(EDIT, 0),
            (EDIT, Screen::Edit(..)) => self.screen = Screen::Choose,
            (SAVE, Screen::Edit(source, rule)) => {
                self.rules.insert(source, rule);
                self.changed(push, source);
            }
            (CLEAR, Screen::Edit(source, _)) if self.rules.contains_key(&source) => {
                self.rules.remove(&source);
                self.changed(push, source);
            }
            (_, screen) => self.screen = screen,
        }
        true
    }

    fn changed(&mut self, push: &mut Push, source: Source) {
        self.screen = Screen::Choose;
        self.end_turned(push, source);
        if let Err(e) = push.save(&write(&self.rules)) {
            push.log(&format!("not saved: {e}"));
        }
    }

    fn draw_rules(&self, push: &Push, f: &mut Frame) {
        let t = &push.theme;
        f.text(10, 34, "OVERRIDES", t.gray);
        if self.rules.is_empty() {
            f.text(10, 50, "(none - passthrough, same as thru)", t.gray);
        } else {
            let shown = match self.rules.len() {
                n if n > ROWS => ROWS - 1,
                n => n,
            };
            let mut rows: Vec<KvRow> = self
                .rules
                .iter()
                .take(shown)
                .map(|(s, r)| KvRow {
                    label: s.key(),
                    value: format!("-> {} {} [{}-{}]", r.kind(), r.num, r.min, r.max),
                    value_col: t.accent,
                })
                .collect();
            if self.rules.len() > shown {
                rows.push(KvRow {
                    label: format!("and {} more", self.rules.len() - shown),
                    ..KvRow::default()
                });
            }
            f.kv_rows(40, 400, 14, 100, BAR - 20, &rows);
        }
        self.log.draw(f, t, 420, "SENT", 60);

        let choosing = matches!(self.screen, Screen::Choose);
        if let (Some(why), false) = (&self.error, choosing) {
            let why = text::truncate(why, 90);
            return status(f, &format!("send error: {why}"), true);
        }
        let mut buttons: [SoftButton; 8] = Default::default();
        buttons[0].label = "REMAP".into();
        let mut hint = "press a pad, turn an encoder, or press a button";
        if choosing {
            buttons[0].state = State(SoftButtonState::On);
            hint = "pick a pad, button, or encoder to map";
        } else if let Some(last) = &self.last {
            hint = last;
        }
        let hint = text::truncate(hint, 60);
        f.bot_strip(BAR, W, W / 8, 18, buttons, &hint);
    }

    fn draw_editor(&self, push: &Push, f: &mut Frame, source: Source, rule: &Rule) {
        let t = &push.theme;
        const WIDE: i32 = W / 8;
        let fields = [
            ("TYPE", rule.kind().to_ascii_uppercase()),
            ("CHAN", rule.ch.to_string()),
            ("VALUE", rule.num.to_string()),
            ("MIN", rule.min.to_string()),
            ("MAX", rule.max.to_string()),
        ];
        for (i, (label, value)) in fields.iter().enumerate() {
            let x = i as i32 * WIDE;
            let middle = |wide| x + (WIDE - wide) / 2;
            f.text(middle(text::width(label)), 44, label, t.gray);
            f.text_scaled(middle(text::width_scaled(value, 2)), 76, value, t.white, 2);
        }
        let button = |label: &str, state| SoftButton {
            label: label.into(),
            state: State(state),
            ..SoftButton::default()
        };
        let mut buttons: [SoftButton; 8] = Default::default();
        buttons[0] = button("CANCEL", SoftButtonState::Neutral);
        let clear = match self.rules.contains_key(&source) {
            true => SoftButtonState::Neutral,
            false => SoftButtonState::Off,
        };
        buttons[6] = button("CLEAR", clear);
        buttons[7] = button("SAVE", SoftButtonState::On);
        f.bot_strip(BAR, W, WIDE, 18, buttons, "");
    }
}

fn arrow(source: Source, rule: &Rule, value: u8) -> String {
    let (from, kind) = (source.key(), rule.kind());
    format!("{from} -> {kind} {} = {value}", rule.num)
}

fn edit(rule: &mut Rule, encoder: i32, delta: i32) {
    let add = |v: &mut u8, min, max| {
        *v = i32::from(*v).saturating_add(delta).clamp(min, max) as u8;
    };
    match encoder {
        0 if delta != 0 => rule.note = delta > 0,
        1 => add(&mut rule.ch, 1, 16),
        2 => add(&mut rule.num, 0, 127),
        3 => add(&mut rule.min, 0, 127),
        4 => add(&mut rule.max, 0, 127),
        _ => {}
    }
}

impl Addon for Remap {
    fn start(&mut self, push: &mut Push) -> Result<(), String> {
        match push.saved.as_deref().map(read) {
            Some(Ok(rules)) => self.rules = rules,
            Some(Err(why)) => push.no_document(&format!("its settings are no rules: {why}")),
            None => {}
        }
        push.log(&format!("{} override(s)", self.rules.len()));
        Ok(())
    }

    fn event(&mut self, push: &mut Push, event: &Event) {
        let (source, name) = match event {
            Event::Pad { note, .. } => (Source::Note(*note), String::new()),
            Event::Button { cc, name, pressed } => {
                if self.editor_button(push, *cc, *pressed) {
                    return;
                }
                (Source::Cc(*cc), button_name(*cc, name, "CC unmapped"))
            }
            Event::Encoder { cc, .. } => (Source::Cc(*cc), String::new()),
            _ => return,
        };
        match (event, &mut self.screen) {
            // in each state: what was pressed before must end
            (Event::Pad { pressed: false, .. } | Event::Button { pressed: false, .. }, _) => {
                self.release(push, source, &name);
            }
            (Event::Encoder { index, delta, .. }, Screen::Edit(_, rule)) => {
                edit(rule, *index, *delta);
            }
            (_, Screen::Edit(..)) | (Event::Encoder { delta: 0, .. }, _) => {}
            (_, Screen::Choose) => self.choose(source),
            (Event::Pad { velocity, .. }, _) => self.press(push, source, *velocity, &name),
            (Event::Encoder { index, delta, .. }, _) => self.turn(push, source, *index, *delta),
            _ => self.press(push, source, 127, &name),
        }
    }

    fn refused(&mut self, _: &mut Push, method: &str, why: &str) {
        if method != "store_set" {
            self.error = Some(why.into());
            self.log.add(LINES, format!("ERR  {method}"));
        }
    }

    fn draw(&mut self, push: &mut Push, f: &mut Frame) {
        let name = match &self.screen {
            Screen::Rules => format!("remap  ({} override(s))", self.rules.len()),
            Screen::Choose => "remap  [ARMED - pick a control]".into(),
            Screen::Edit(Source::Cc(n), _) => format!("remap  EDITING CC {n}"),
            Screen::Edit(Source::Note(n), _) => format!("remap  EDITING NOTE {n}"),
        };
        title(f, &push.theme, &name);
        let sent = format!("{} sent", self.sent);
        self.rate.draw(f, &push.theme, &sent);
        match &self.screen {
            Screen::Edit(source, rule) => self.draw_editor(push, f, *source, rule),
            _ => self.draw_rules(push, f),
        }
    }

    fn close(&mut self, push: &mut Push) {
        let down = std::mem::take(&mut self.down).into_values();
        let mut notes: Vec<(u8, u8)> = down
            .filter(|d| d.rule.note)
            .map(|d| (d.rule.ch, d.rule.num))
            .chain(std::mem::take(&mut self.turned).into_values())
            .collect();
        notes.sort_unstable();
        notes.dedup();
        for (ch, note) in notes {
            push.midi().note_off(ch, note);
        }
    }
}

#[cfg(test)]
#[path = "tests/remap.rs"]
mod tests;
