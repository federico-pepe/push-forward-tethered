//! The screen of the Push as a `.gif`, or as `.mp4` or `.mov` with the ffmpeg of the user.

use crate::rgb;
use push_draw::Canvas;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// One second.
const QUEUE: usize = 30;
const RATE: u32 = 30;
/// For ffmpeg to end the file.
const END: Duration = Duration::from_secs(10);
/// A GIF has no 30 pictures a second, and many programs show none faster than this.
const GIF: Duration = Duration::from_millis(100);
/// The computer slept, or our program did. A longer gap than this is cut out.
const GAP: Duration = Duration::from_secs(5);
const SIZE: (u32, u32) = (960, 160);

#[derive(PartialEq)]
struct Taken {
    rgb: Vec<u8>,
    /// Since the first one.
    at: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recorded {
    pub file: PathBuf,
    pub time: Duration,
    /// The computer was too slow for these. The time is right all the same.
    pub left_out: u64,
}

type Ending = Result<Duration, String>;
type Program = Arc<Mutex<Option<Child>>>;

pub struct Recorder {
    file: PathBuf,
    to: Option<SyncSender<Taken>>,
    done: Receiver<Ending>,
    ffmpeg: Program,
    begin: Option<Instant>,
    left_out: Arc<AtomicU64>,
}

impl Recorder {
    /// `say`: once, if it ends before you close it.
    pub fn open(file: &Path, say: impl Fn(String) + Send + 'static) -> Result<Recorder, String> {
        Recorder::with(file, OsStr::new("ffmpeg"), say)
    }

    /// `ffmpeg`: where it is. Any program in tests.
    pub fn with(
        file: &Path,
        ffmpeg: &OsStr,
        say: impl Fn(String) + Send + 'static,
    ) -> Result<Recorder, String> {
        let ending = file.extension().unwrap_or_default().to_string_lossy();
        let program = Program::default();
        let to: Box<dyn Film> = match ending.to_lowercase().as_str() {
            "gif" => Box::new(Gif::new(file)?),
            "mp4" | "mov" => {
                if file.exists() {
                    return Err(format!("{}: it is there already", file.display()));
                }
                let (film, child) = Video::new(file, ffmpeg)?;
                *lock(&program) = Some(child);
                Box::new(film)
            }
            _ => return Err(format!("{}: not .gif, .mp4 or .mov", file.display())),
        };
        let (send, pictures) = sync_channel(QUEUE);
        let (ended, done) = sync_channel(1);
        let (child, name) = (program.clone(), file.display().to_string());
        let path = file.to_owned();
        let work = move || {
            let mut end = film(to, &pictures, &child);
            if end == Ok(Duration::ZERO) {
                // only then it is surely ours: we or ffmpeg made it, and nothing is in it
                let _ = fs::remove_file(&path);
                end = Err("there was no picture".into());
            }
            if let Err(why) = &end {
                // the sender is gone if we were closed: then `close` says it
                pictures.try_iter().for_each(drop);
                if pictures.try_recv() != Err(TryRecvError::Disconnected) {
                    say(format!("{name}: the recording has ended: {why}"));
                }
            }
            let _ = ended.send(end);
        };
        thread::Builder::new()
            .name("recorder".into())
            .spawn(work)
            .map_err(|e| e.to_string())?;
        Ok(Recorder {
            file: file.into(),
            to: Some(send),
            done,
            ffmpeg: program,
            begin: None,
            left_out: Arc::default(),
        })
    }

    pub fn show(&mut self, c: &Canvas) {
        let now = Instant::now();
        let at = now - *self.begin.get_or_insert(now);
        self.show_at(c, at);
    }

    /// `at`: since the first picture.
    #[doc(hidden)]
    pub fn show_at(&mut self, c: &Canvas, at: Duration) {
        let mut all = Vec::with_capacity(c.pixels().len() * 3);
        rgb(c, &mut all);
        let Some(to) = &self.to else { return };
        // Disconnected: it has ended, and said so
        if let Err(TrySendError::Full(_)) = to.try_send(Taken { rgb: all, at }) {
            self.left_out.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Waits until the file is whole, but not for ever.
    pub fn close(mut self) -> Result<Recorded, String> {
        drop(self.to.take());
        let end = self.done.recv_timeout(END).unwrap_or_else(|_| {
            if let Some(ffmpeg) = &mut *lock(&self.ffmpeg) {
                let _ = ffmpeg.kill();
            }
            Err("it did not end in time".into())
        });
        let time = end.map_err(|why| format!("{}: {why}", self.file.display()))?;
        Ok(Recorded {
            file: self.file.clone(),
            time,
            left_out: self.left_out.load(Ordering::Relaxed),
        })
    }
}

fn lock(program: &Program) -> std::sync::MutexGuard<'_, Option<Child>> {
    program.lock().unwrap_or_else(PoisonError::into_inner)
}

trait Film: Send {
    /// Pictures come in order.
    fn add(&mut self, picture: Taken) -> io::Result<()>;
    /// How long it is. Zero: there was no picture, and the file can go.
    fn end(self: Box<Self>, ffmpeg: &Program) -> io::Result<Duration>;
    /// Why did `add` fail?
    fn why(&mut self, e: io::Error) -> String {
        e.to_string()
    }
}

fn film(mut to: Box<dyn Film>, pictures: &Receiver<Taken>, ffmpeg: &Program) -> Ending {
    let (mut before, mut cut) = (Duration::ZERO, Duration::ZERO);
    while let Ok(mut picture) = pictures.recv() {
        let gap = picture.at.saturating_sub(before);
        cut += gap.saturating_sub(GAP);
        before = picture.at;
        picture.at -= cut;
        // the panel has 5, 6 and 5 bits
        for p in picture.rgb.chunks_exact_mut(3) {
            p[0] = p[0] >> 3 << 3 | p[0] >> 5;
            p[1] = p[1] >> 2 << 2 | p[1] >> 6;
            p[2] = p[2] >> 3 << 3 | p[2] >> 5;
        }
        to.add(picture).map_err(|e| to.why(e))?;
    }
    to.end(ffmpeg).map_err(|e| e.to_string())
}

/// Written as it goes. A picture that stays takes no room.
struct Gif {
    to: gif::Encoder<BufWriter<File>>,
    /// Not written yet: its time is known when the next one comes.
    last: Option<Taken>,
    /// Hundredths of a second that are written.
    written: u64,
    newest: Duration,
}

fn hundredths(t: Duration) -> u64 {
    (t.as_millis() as u64 + 5) / 10
}

fn bad(e: gif::EncodingError) -> io::Error {
    io::Error::other(e.to_string())
}

impl Gif {
    fn new(path: &Path) -> Result<Gif, String> {
        let say = |e: io::Error| format!("{}: {e}", path.display());
        let file = BufWriter::new(File::create_new(path).map_err(say)?);
        let (w, h) = (SIZE.0 as u16, SIZE.1 as u16);
        let mut to = gif::Encoder::new(file, w, h, &[]).map_err(|e| say(bad(e)))?;
        to.set_repeat(gif::Repeat::Infinite)
            .map_err(|e| say(bad(e)))?;
        Ok(Gif {
            to,
            last: None,
            written: 0,
            newest: Duration::ZERO,
        })
    }

    fn write(&mut self, picture: &Taken, until: Duration) -> io::Result<()> {
        let (w, h) = (SIZE.0 as u16, SIZE.1 as u16);
        let mut frame = gif::Frame::from_rgb_speed(w, h, &picture.rgb, 10);
        let mut rest = hundredths(until).saturating_sub(self.written).max(1);
        self.written += rest;
        while rest > 0 {
            let part = rest.min(u16::MAX.into());
            frame.delay = part as u16;
            self.to.write_frame(&frame).map_err(bad)?;
            rest -= part;
        }
        Ok(())
    }
}

impl Film for Gif {
    fn add(&mut self, picture: Taken) -> io::Result<()> {
        self.newest = picture.at;
        match self.last.take() {
            Some(last) if last.rgb == picture.rgb || picture.at < last.at + GIF => {
                self.last = Some(last);
            }
            Some(last) => {
                self.write(&last, picture.at)?;
                self.last = Some(picture);
            }
            None => self.last = Some(picture),
        }
        Ok(())
    }

    fn end(mut self: Box<Self>, _: &Program) -> io::Result<Duration> {
        let Some(last) = self.last.take() else {
            return Ok(Duration::ZERO);
        };
        let time = self.newest + Duration::from_secs(1) / RATE;
        self.write(&last, time)?;
        self.to.into_inner().map_err(bad)?.flush()?;
        Ok(time)
    }
}

struct Video {
    to: Option<ChildStdin>,
    /// The end of what ffmpeg says.
    said: Arc<Mutex<String>>,
    pictures: u64,
    last: Vec<u8>,
}

impl Video {
    fn new(file: &Path, ffmpeg: &OsStr) -> Result<(Video, Child), String> {
        let size = format!("{}x{}", SIZE.0, SIZE.1);
        let rate = RATE.to_string();
        let mut command = Command::new(ffmpeg);
        command
            .args(["-hide_banner", "-loglevel", "error", "-n"])
            .args(["-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &size])
            .args(["-r", &rate, "-i", "-"])
            .args(["-c:v", "libx264", "-preset", "veryfast", "-pix_fmt"])
            .arg("yuv420p");
        // a name with - at its start is no option
        command.arg(std::path::absolute(file).map_err(|e| e.to_string())?);
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        // Ctrl-C is for us: it ends the file when we close it
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        // and no console window
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0200);
        let mut child = command.spawn().map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => {
                "there is no ffmpeg on this computer. It is needed for .mp4 and .mov, not for .gif"
                    .into()
            }
            _ => format!("ffmpeg does not start: {e}"),
        })?;
        let said = Arc::new(Mutex::new(String::new()));
        if let Some(from) = child.stderr.take() {
            let said = said.clone();
            thread::spawn(move || listen(from, &said));
        }
        let video = Video {
            to: child.stdin.take(),
            said,
            pictures: 0,
            last: Vec::new(),
        };
        Ok((video, child))
    }

    fn write(&mut self) -> io::Result<()> {
        self.pictures += 1;
        match &mut self.to {
            Some(to) => to.write_all(&self.last),
            None => Ok(()),
        }
    }

    fn said(&self) -> String {
        // its last words come on another thread
        thread::sleep(Duration::from_millis(100));
        let said = self.said.lock().unwrap_or_else(PoisonError::into_inner);
        said.trim().to_owned()
    }
}

/// Reads all, or ffmpeg would wait. Keeps the first 2000 bytes: the cause comes first.
fn listen(mut from: impl Read, said: &Mutex<String>) {
    let mut part = [0; 1024];
    while let Ok(n @ 1..) = from.read(&mut part) {
        let mut said = said.lock().unwrap_or_else(PoisonError::into_inner);
        if said.len() < 2000 {
            said.push_str(&String::from_utf8_lossy(&part[..n]));
        }
    }
}

impl Film for Video {
    /// Always 30 pictures for a second: where some are missing, the one before stays.
    fn add(&mut self, picture: Taken) -> io::Result<()> {
        let place = (picture.at.as_secs_f64() * f64::from(RATE)).round() as u64;
        while self.pictures > 0 && self.pictures < place {
            self.write()?;
        }
        if self.pictures <= place {
            self.last = picture.rgb;
            self.write()?;
        }
        Ok(())
    }

    fn end(mut self: Box<Self>, ffmpeg: &Program) -> io::Result<Duration> {
        drop(self.to.take());
        loop {
            // not `wait`: `close` must get to it too
            if let Some(child) = &mut *lock(ffmpeg)
                && let Some(status) = child.try_wait()?
            {
                if status.success() {
                    break;
                }
                let why = format!("ffmpeg failed: {}", self.said());
                return Err(io::Error::other(why));
            }
            thread::sleep(Duration::from_millis(10));
        }
        Ok(Duration::from_secs(self.pictures) / RATE)
    }

    fn why(&mut self, e: io::Error) -> String {
        match self.said() {
            said if said.is_empty() => format!("ffmpeg has ended ({e})"),
            said => format!("ffmpeg has ended: {said}"),
        }
    }
}
