//! Draws a test picture, or one of an add-on, into a PNG. Needs no Push.
#![forbid(unsafe_code)]

use push_draw::widgets::{Theme, draw_vline};
use push_draw::{Canvas, FRAME_H, FRAME_W, Rgba, decode, encode, layout, new_frame};
use push_frame::wire::{self, FromChild};
use push_frame::{Frame, Stats, render, scenes::SCENES};
use std::error::Error;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

const USAGE: &str = "usage: screensim -scene NAME -out FILE.png [-raw] [-grid]
       screensim -ops FILE.json -out FILE.png [-raw] [-grid]
       screensim -list-scenes

  -ops   draws what an add-on answered to \"draw\"
  -raw   skips the colors of the panel, which has fewer
  -grid  shows the borders of the 8 columns";

fn main() -> ExitCode {
    match run(std::env::args().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn run(mut args: impl Iterator<Item = String>) -> Result<(), Box<dyn Error>> {
    let (mut scene, mut ops, mut out, mut raw, mut grid) = (None, None, None, false, false);
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or(USAGE);
        // Go took one dash or two
        match a.trim_start_matches('-') {
            "scene" => scene = Some(value()?),
            "ops" => ops = Some(value()?),
            "out" => out = Some(value()?),
            "raw" => raw = true,
            "grid" => grid = true,
            "list-scenes" => {
                SCENES.iter().for_each(|(name, _)| println!("{name}"));
                return Ok(());
            }
            _ => return Err(USAGE.into()),
        }
    }
    let f = match (scene, ops) {
        (Some(name), None) => scene_of(&name)?,
        (None, Some(path)) => answer(&std::fs::read_to_string(path)?)?,
        _ => return Err(USAGE.into()),
    };
    let out = out.ok_or(USAGE)?;
    let (c, stats) = picture(&f, raw, grid);
    if stats != Stats::default() {
        eprintln!(
            "{} unknown, {} damaged operations",
            stats.unknown, stats.failed
        );
    }
    write(Path::new(&out), &c)
}

fn scene_of(name: &str) -> Result<Frame, String> {
    let Some((_, scene)) = SCENES.iter().find(|(n, _)| *n == name) else {
        let all = SCENES.map(|(n, _)| n).join(", ");
        return Err(format!("no scene \"{name}\". There are: {all}"));
    };
    let mut f = Frame::new();
    scene(&mut f);
    Ok(f)
}

/// The whole line of the add-on, or only its `result`.
fn answer(json: &str) -> Result<Frame, Box<dyn Error>> {
    let result = match wire::parse(json)? {
        FromChild::Answer { result, .. } => result?,
        FromChild::Call { .. } => return Err("this is a call, not an answer to \"draw\"".into()),
    };
    Ok(wire::picture(Some(result.as_deref().unwrap_or(json)))?.0)
}

fn picture(f: &Frame, raw: bool, grid: bool) -> (Canvas, Stats) {
    let mut c = Canvas::new(FRAME_W, FRAME_H);
    c.pixels_mut().fill(Theme::DEFAULT.black);
    let stats = render(f, &mut c, &Theme::DEFAULT, Duration::from_secs(60));
    if grid {
        let guide = Rgba {
            r: 150,
            g: 0,
            b: 150,
            a: 255,
        };
        for i in 1..layout::COLS {
            let x = i * layout::col_width(FRAME_W as i32);
            draw_vline(&mut c, x, 0, FRAME_H as i32, guide);
        }
    }
    if !raw {
        let mut frame = new_frame();
        encode(&c, &mut frame);
        decode(&frame, &mut c);
    }
    (c, stats)
}

fn write(path: &Path, c: &Canvas) -> Result<(), Box<dyn Error>> {
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut png = png::Encoder::new(file, c.width() as u32, c.height() as u32);
    png.set_color(png::ColorType::Rgb);
    let rgb: Vec<u8> = c.pixels().iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    let mut png = png.write_header()?;
    png.write_image_data(&rgb)?;
    Ok(png.finish()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Result<(), Box<dyn Error>> {
        run(a.iter().map(|s| s.to_string()))
    }

    #[test]
    fn every_scene_makes_a_picture() {
        let dir = std::env::temp_dir().join(format!("screensim-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, _) in SCENES {
            let out = dir.join(format!("{name}.png"));
            args(&["-scene", name, "-out", out.to_str().unwrap(), "-grid"]).unwrap();
            let file = std::io::BufReader::new(std::fs::File::open(&out).unwrap());
            let mut png = png::Decoder::new(file).read_info().unwrap();
            let mut px = vec![0; png.output_buffer_size().unwrap()];
            let info = png.next_frame(&mut px).unwrap();
            assert_eq!((info.width, info.height), (960, 160));
            assert!(px.chunks(3).any(|p| p != &px[..3]), "{name}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn says_what_is_wrong() {
        let e = args(&["-scene", "x", "-out", "y"]).unwrap_err().to_string();
        assert!(e.contains("kitchen-sink"), "{e}");
        for bad in [
            &[][..],
            &["-out", "y"],
            &["-scene"],
            &["-scene", "list"],
            &["-new"],
        ] {
            assert_eq!(args(bad).unwrap_err().to_string(), USAGE);
        }
    }

    #[test]
    fn reads_an_answer_and_its_result() {
        let ops = r#"{"ops":[{"kind":"rect","params":{"w":5,"h":5}}]}"#;
        let line = format!(r#"{{"id":3,"result":{ops}}}"#);
        for json in [ops, &line] {
            assert_eq!(answer(json).unwrap().ops().len(), 1);
        }
        assert!(answer(r#"{"id":3,"error":"it broke"}"#).is_err());
        assert!(answer(r#"{"method":"send_clock"}"#).is_err());
    }
}
