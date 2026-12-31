//! What happened, for the window and in a file.

use serde::Serialize;
use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// Lines in memory.
const KEEP: usize = 500;
/// Then the file becomes the old one, at a start.
const FULL: u64 = 1 << 20;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Line {
    pub number: u64,
    /// Milliseconds since 1970.
    pub at: u64,
    pub text: String,
}

#[derive(Default)]
pub struct Log(Mutex<(VecDeque<Line>, u64)>);

impl Log {
    fn all(&self) -> MutexGuard<'_, (VecDeque<Line>, u64)> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Writes no file: threads of MIDI come here.
    pub fn add(&self, text: String) {
        let at = SystemTime::now().duration_since(UNIX_EPOCH);
        let mut all = self.all();
        all.1 += 1;
        let line = Line {
            number: all.1,
            at: at.map_or(0, |d| d.as_millis() as u64),
            text,
        };
        if all.0.len() == KEEP {
            all.0.pop_front();
        }
        all.0.push_back(line);
    }

    /// Those with a higher number than `seen`.
    pub fn after(&self, seen: u64) -> Vec<Line> {
        let all = self.all();
        all.0.iter().filter(|l| l.number > seen).cloned().collect()
    }

    pub fn last(&self) -> u64 {
        self.all().1
    }
}

pub fn file(folder: &Path) -> PathBuf {
    folder.join("logs/app.log")
}

/// None: then the window alone has the log.
pub fn open(folder: &Path) -> Option<File> {
    let file = file(folder);
    fs::create_dir_all(file.parent()?).ok()?;
    if file.metadata().is_ok_and(|m| m.len() > FULL) {
        let _ = fs::rename(&file, file.with_file_name("app.old.log"));
    }
    OpenOptions::new().create(true).append(true).open(file).ok()
}

pub fn write(file: &mut File, lines: &[Line]) {
    let mut text = String::new();
    for l in lines {
        for part in l.text.lines() {
            text += &format!("{} {part}\n", time(l.at / 1000));
        }
    }
    let _ = file.write_all(text.as_bytes());
}

/// UTC: the zone of the user is not to be had without more crates.
fn time(seconds: u64) -> String {
    let (days, rest) = ((seconds / 86400) as i64, seconds % 86400);
    // Howard Hinnant's days to date
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + (month <= 2) as i64;
    let (h, m, s) = (rest / 3600, rest / 60 % 60, rest % 60);
    format!("{year}-{month:02}-{day:02}T{h:02}:{m:02}:{s:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(time(0), "1970-01-01T00:00:00Z");
        assert_eq!(time(951_782_399), "2000-02-28T23:59:59Z");
        assert_eq!(time(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(time(1_798_761_599), "2026-12-31T23:59:59Z");
    }

    #[test]
    fn keeps_the_last_lines() {
        let log = Log::default();
        (0..KEEP + 3).for_each(|n| log.add(n.to_string()));
        assert_eq!(log.after(0).len(), KEEP);
        assert_eq!(log.after(log.last() - 1)[0].text, (KEEP + 2).to_string());
        assert!(log.after(log.last()).is_empty());
    }
}
