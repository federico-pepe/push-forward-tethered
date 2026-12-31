//! The pictures of the Push for others: a browser on this computer, or a file.
//!
//! `show` is called 30 times a second between two pictures for the Push. It never waits: not for a
//! browser, not for a disk, not for ffmpeg.
#![forbid(unsafe_code)]

mod mirror;
mod record;

pub use mirror::{Mirror, Pictures};
pub use record::{Recorded, Recorder};

use push_draw::Canvas;

/// Red, green, blue, as we draw it.
fn rgb(c: &Canvas, out: &mut Vec<u8>) {
    out.clear();
    out.extend(c.pixels().iter().flat_map(|p| [p.r, p.g, p.b]));
}
