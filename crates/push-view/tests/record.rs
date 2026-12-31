use push_draw::{Canvas, Rgba};
use push_view::Recorder;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Temp(PathBuf);

impl Temp {
    fn new() -> Temp {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("push-record-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Temp(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

type Said = Arc<Mutex<Vec<String>>>;

fn open(file: &Path, ffmpeg: &str) -> (Result<Recorder, String>, Said) {
    let said = Said::default();
    let to = said.clone();
    let say = move |line| to.lock().unwrap().push(line);
    (Recorder::with(file, OsStr::new(ffmpeg), say), said)
}

const OURS: &str = env!("CARGO_BIN_EXE_test-ffmpeg");

fn all(r: u8, g: u8, b: u8) -> Canvas {
    let mut c = Canvas::new(960, 160);
    c.pixels_mut().fill(Rgba { r, g, b, a: 255 });
    c
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// Hundredths of a second, and the first pixel.
fn read(file: &Path) -> Vec<(u16, [u8; 3])> {
    let mut how = gif::DecodeOptions::new();
    how.set_color_output(gif::ColorOutput::RGBA);
    let mut from = how.read_info(std::fs::File::open(file).unwrap()).unwrap();
    assert_eq!((from.width(), from.height()), (960, 160));
    let mut got = Vec::new();
    while let Some(f) = from.read_next_frame().unwrap() {
        got.push((f.delay, [f.buffer[0], f.buffer[1], f.buffer[2]]));
    }
    got
}

#[test]
fn gif_can_be_read_back() {
    let t = Temp::new();
    let file = t.0.join("a.GIF");
    let mut r = open(&file, OURS).0.unwrap();
    // 10 is 8 on the panel, 250 is 255
    let (a, b) = (all(10, 0, 250), all(255, 255, 255));
    r.show_at(&a, ms(0));
    r.show_at(&a, ms(33));
    r.show_at(&a, ms(500));
    r.show_at(&b, ms(533));
    r.show_at(&a, ms(567)); // too soon
    r.show_at(&b, ms(600));
    r.show_at(&a, ms(700));
    let done = r.close().unwrap();
    assert_eq!(done.left_out, 0);
    let want = [(53, [8, 0, 255]), (17, [255, 255, 255]), (3, [8, 0, 255])];
    assert_eq!(read(&file), want);
    assert!((ms(730)..ms(740)).contains(&done.time), "{:?}", done.time);
}

#[test]
fn a_picture_that_stays_longer_than_a_gif_can_say() {
    let t = Temp::new();
    let file = t.0.join("a.gif");
    let mut r = open(&file, OURS).0.unwrap();
    for i in 0..=280 {
        r.show_at(&all(0, 0, 0), ms(i * 2500));
        std::thread::sleep(ms(2));
    }
    r.close().unwrap();
    let time: u64 = read(&file).iter().map(|f| u64::from(f.0)).sum();
    assert_eq!(time, 70_003);
}

/// Else a video of a night would be written while the user waits.
#[test]
fn the_sleep_of_a_computer_is_cut_out() {
    let t = Temp::new();
    for name in ["a.gif", "a.mp4"] {
        let mut r = open(&t.0.join(name), OURS).0.unwrap();
        r.show_at(&all(0, 0, 0), ms(0));
        r.show_at(&all(9, 9, 9), ms(8 * 3_600_000));
        r.show_at(&all(0, 0, 0), ms(8 * 3_600_000 + 1000));
        let time = r.close().unwrap().time;
        assert!((ms(6033)..ms(6034)).contains(&time), "{name}: {time:?}");
    }
}

#[test]
fn without_a_picture_the_name_is_free_again() {
    let t = Temp::new();
    for name in ["a.gif", "a.mp4"] {
        for _ in 0..2 {
            let (r, said) = open(&t.0.join(name), OURS);
            let why = r.unwrap().close().unwrap_err();
            assert!(why.contains("no picture"), "{why}");
            assert!(said.lock().unwrap().is_empty());
            assert!(!t.0.join(name).exists());
        }
    }
}

#[test]
fn an_existing_file_stays_and_other_endings_are_refused() {
    let t = Temp::new();
    for name in ["a.gif", "a.mp4"] {
        let file = t.0.join(name);
        std::fs::write(&file, "mine").unwrap();
        assert!(open(&file, OURS).0.is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"mine");
    }
    for name in ["a.avi", "a", "gif"] {
        assert!(open(&t.0.join(name), OURS).0.is_err(), "{name}");
        assert!(!t.0.join(name).exists());
    }
    assert!(open(&t.0.join("no/folder/a.gif"), OURS).0.is_err());
}

#[test]
fn without_ffmpeg_we_say_so() {
    let t = Temp::new();
    let why = open(&t.0.join("a.mp4"), "/no/such/ffmpeg").0.err().unwrap();
    assert!(why.contains("no ffmpeg"), "{why}");
}

#[test]
fn a_video_has_all_its_pictures() {
    let t = Temp::new();
    let file = t.0.join("a.mov");
    let mut r = open(&file, OURS).0.unwrap();
    r.show_at(&all(0, 0, 0), ms(0));
    r.show_at(&all(0, 0, 0), ms(1)); // two for one place
    // the ones between are missing: the last one stays
    r.show_at(&all(10, 20, 30), ms(1000));
    let done = r.close().unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "31 [8, 20, 24]");
    assert!((ms(1033)..ms(1034)).contains(&done.time));
}

#[test]
fn a_slow_ffmpeg_leaves_pictures_out() {
    let t = Temp::new();
    let mut r = open(&t.0.join("slow.mp4"), OURS).0.unwrap();
    let begin = Instant::now();
    for i in 0..60 {
        r.show_at(&all(i as u8, 0, 0), ms(i * 33));
    }
    assert!(begin.elapsed() < ms(500), "{:?}", begin.elapsed());
    assert!(r.close().unwrap().left_out > 10);
}

#[test]
fn an_ffmpeg_that_ends_ends_the_recording() {
    let t = Temp::new();
    let (r, said) = open(&t.0.join("ends.mp4"), OURS);
    let mut r = r.unwrap();
    let begin = Instant::now();
    let mut i = 0;
    while said.lock().unwrap().is_empty() {
        assert!(begin.elapsed().as_secs() < 10);
        r.show_at(&all(0, 0, 0), ms(i * 33));
        i += 1;
        std::thread::sleep(ms(5));
    }
    r.show_at(&all(0, 0, 0), ms(i * 33));
    assert!(r.close().is_err());
    let said = said.lock().unwrap();
    assert!(
        said.len() == 1 && said[0].contains("No space left"),
        "{said:?}"
    );
}

#[test]
fn an_ffmpeg_that_hangs_ends_by_force() {
    let t = Temp::new();
    let mut r = open(&t.0.join("hangs.mp4"), OURS).0.unwrap();
    r.show_at(&all(0, 0, 0), ms(0));
    let begin = Instant::now();
    assert!(r.close().unwrap_err().contains("in time"));
    assert!((10..13).contains(&begin.elapsed().as_secs()));
}

/// cargo test -p push-view --test record -- --ignored
#[test]
#[ignore = "needs ffmpeg and ffprobe"]
fn the_real_ffmpeg() {
    let t = Temp::new();
    let file = t.0.join("-a.mp4");
    let mut r = open(&file, "ffmpeg").0.unwrap();
    for i in 0..90 {
        r.show_at(&all(i as u8 * 2, 100, 0), ms(i * 1000 / 30));
        std::thread::sleep(ms(5));
    }
    assert_eq!(r.close().unwrap().left_out, 0);
    let entries = "stream=width,height,nb_frames,duration";
    let done = std::process::Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", entries, "-of", "csv=p=0"])
        .arg(&file)
        .output()
        .unwrap();
    let said = String::from_utf8(done.stdout).unwrap();
    assert_eq!(said.trim(), "960,160,3.000000,90");
}
