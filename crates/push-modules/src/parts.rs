//! What several modules draw.

use push_addon::{Frame, Theme};
use push_draw::text;
use std::collections::VecDeque;
use std::time::Instant;

pub const W: i32 = 960;
pub const H: i32 = 160;
/// Top of the bar at the bottom, 18 high.
pub const BAR: i32 = H - 18;
/// Color number of a pad that is on.
pub const WHITE: u8 = 120;
pub const GREEN: u8 = 11;

pub fn title(f: &mut Frame, t: &Theme, s: &str) {
    f.rect(0, 0, W, H, t.black);
    f.header(0, W, 20, s);
}

pub fn status(f: &mut Frame, s: &str, is_error: bool) {
    f.status_bar(BAR, W, 18, s, is_error);
}

/// The last lines, the newest one bright.
#[derive(Default)]
pub struct Log(VecDeque<String>);

impl Log {
    pub fn add(&mut self, keep: usize, line: String) {
        self.0.push_back(line);
        while self.0.len() > keep {
            self.0.pop_front();
        }
    }

    pub fn draw(&self, f: &mut Frame, t: &Theme, x: i32, name: &str, wide: usize) {
        f.text(x, 34, name, t.gray);
        for (i, line) in self.0.iter().enumerate() {
            let last = i + 1 == self.0.len();
            let color = if last { t.white } else { t.gray };
            f.text(x, 50 + i as i32 * 15, &text::truncate(line, wide), color);
        }
    }
}

/// Pictures a second, since the first one.
#[derive(Default)]
pub struct Rate {
    first: Option<Instant>,
    pictures: u32,
}

impl Rate {
    pub fn count(&mut self, now: Instant) -> f64 {
        self.pictures += 1;
        let first = *self.first.get_or_insert(now);
        let seconds = now.saturating_duration_since(first).as_secs_f64();
        // the first picture is at the start, not after a picture's time
        f64::from(self.pictures - 1) / seconds.max(0.001)
    }

    /// `text` and the rate, at the right of the title.
    pub fn draw(&mut self, f: &mut Frame, t: &Theme, text: &str) {
        let all = format!("{text}   {:.0} fps", self.count(Instant::now()));
        f.text(W - 8 - text::width(&all), 14, &all, t.gray);
    }
}

pub fn button_name(cc: u8, name: &str, unknown: &str) -> String {
    match name {
        "" => unknown.replace("CC", &format!("CC {cc}")),
        name => name.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_rate_is_what_it_was_since_the_start() {
        let (mut rate, start) = (Rate::default(), Instant::now());
        assert_eq!(rate.count(start), 0.0);
        for n in 1..=60 {
            let fps = rate.count(start + Duration::from_millis(50) * n);
            assert!((fps - 20.0).abs() < 0.001, "{fps}");
        }
    }

    #[test]
    fn the_log_keeps_the_newest() {
        let mut log = Log::default();
        for n in 0..20 {
            log.add(6, n.to_string());
        }
        assert_eq!(log.0, ["14", "15", "16", "17", "18", "19"]);
    }
}
