//! Stands in for ffmpeg in the tests. The name of the file says what goes wrong.

use std::io::Read;
use std::time::Duration;

fn main() {
    let file = std::env::args().next_back().unwrap_or_default();
    let mut from = std::io::stdin().lock();
    let mut picture = vec![0; 960 * 160 * 3];
    let mut count = 0;
    while from.read_exact(&mut picture).is_ok() {
        count += 1;
        if file.contains("slow") {
            std::thread::sleep(Duration::from_millis(60));
        }
        if file.contains("ends") && count == 3 {
            eprintln!("No space left on device");
            std::process::exit(1);
        }
        if file.contains("hangs") {
            std::thread::sleep(Duration::from_secs(60));
        }
    }
    // how many, and the first pixel of the last one
    let text = format!("{count} {:?}", &picture[..3]);
    let _ = std::fs::write(file, text);
}
