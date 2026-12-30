//! From the list of operations to pixels.

use crate::frame::*;
use crate::json::{Wire, parse};
use push_draw::widgets::{self, Theme};
use push_draw::{Canvas, Rgba, text};
use std::time::{Duration, Instant};

/// All are 0 unless an add-on is newer than the app, or has a fault.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Stats {
    /// Operations that we do not know.
    pub unknown: usize,
    /// Operations with parameters that we cannot read.
    pub failed: usize,
    /// Operations left out because the time was over.
    pub late: usize,
}

/// A bad operation costs only itself. All others are drawn, as long as `limit` is not over: 4 MB of
/// operations can take a minute. One alone is short.
pub fn render(f: &Frame, c: &mut Canvas, t: &Theme, limit: Duration) -> Stats {
    let mut stats = Stats::default();
    let start = Instant::now();
    for (n, op) in f.ops().iter().enumerate() {
        if start.elapsed() > limit {
            stats.late = f.ops().len() - n;
            break;
        }
        if !KINDS.contains(&op.kind.as_str()) {
            stats.unknown += 1;
        } else if draw(op, f, c, t).is_none() {
            stats.failed += 1;
        }
    }
    stats
}

/// Not set: white. Else a forgotten color shows nothing at all.
fn white(c: Rgba) -> Rgba {
    if c == Rgba::default() {
        Theme::DEFAULT.white
    } else {
        c
    }
}

/// The font has only these letters.
fn ascii(mut s: String) -> String {
    if s.bytes().all(|c| matches!(c, b' '..=b'~')) {
        return s;
    }
    s = s
        .chars()
        .map(|c| match c {
            ' '..='~' => c,
            '\u{2026}' => '.', // some add-ons cut text with it
            _ => '?',
        })
        .collect();
    s
}

/// Height of the bitmap font. `styledtext` had a size in pixels.
const FONT_H: f64 = 13.0;

fn knob(k: &mut Knob) -> widgets::Knob<'_> {
    k.label = ascii(std::mem::take(&mut k.label));
    widgets::Knob {
        label: &k.label,
        value: k.value,
        min: k.min,
        max: k.max,
        color: k.color,
        value_scale: k.value_scale,
        bipolar: k.bipolar,
    }
}

fn rows(rows: &mut [ListRow]) -> Vec<widgets::ListRow<'_>> {
    rows.iter_mut()
        .map(|r| {
            r.text = ascii(std::mem::take(&mut r.text));
            widgets::ListRow {
                icon: None,
                text: &r.text,
                bg: r.bg,
                text_col: r.text_col,
            }
        })
        .collect()
}

/// None: cannot read it.
fn draw(op: &Op, f: &Frame, c: &mut Canvas, t: &Theme) -> Option<()> {
    fn read<T: Wire>(op: &Op) -> Option<T> {
        parse(op.params.as_deref()?).ok()
    }
    match op.kind.as_str() {
        "rect" => {
            let v: RectParams = read(op)?;
            c.fill(v.x, v.y, v.w, v.h, white(v.c));
        }
        "border" => {
            let v: RectParams = read(op)?;
            widgets::draw_border(c, v.x, v.y, v.w, v.h, white(v.c));
        }
        "text" => {
            let v: TextParams = read(op)?;
            text::draw_scaled(c, v.x, v.baseline, v.scale, &ascii(v.s), white(v.c));
        }
        "styledtext" => {
            let v: StyledTextParams = read(op)?;
            let scale = (v.size / FONT_H).round().clamp(1.0, 12.0) as i32;
            text::draw_scaled(c, v.x, v.baseline, scale, &ascii(v.s), white(v.c));
        }
        "hline" => {
            let v: LineParams = read(op)?;
            widgets::draw_hline(c, v.x, v.y, v.n, white(v.c));
        }
        "vline" => {
            let v: LineParams = read(op)?;
            widgets::draw_vline(c, v.x, v.y, v.n, white(v.c));
        }
        "meter" => {
            let v: MeterParams = read(op)?;
            widgets::draw_meter(c, v.x, v.y, v.w, v.h, v.frac, white(v.fg), white(v.bg));
        }
        "meterv" => {
            let v: MeterParams = read(op)?;
            widgets::draw_meter_v(c, v.x, v.y, v.w, v.h, v.frac, white(v.fg), white(v.bg));
        }
        "arc" => {
            let v: ArcParams = read(op)?;
            widgets::draw_arc(c, v.cx, v.cy, v.r, v.frac, white(v.c));
        }
        "padgrid" => pad_grid(c, &read(op)?),
        "knob" => {
            let mut v: KnobParams = read(op)?;
            widgets::draw_knob(c, t, v.cx, v.cy, v.r, &knob(&mut v.k));
        }
        "knobfull" => {
            let mut v: KnobParams = read(op)?;
            widgets::draw_knob_full(c, t, v.cx, v.cy, v.r, &knob(&mut v.k));
        }
        "knobarc" => {
            let mut v: KnobParams = read(op)?;
            widgets::draw_knob_arc(c, t, v.cx, v.cy, v.r, &knob(&mut v.k));
        }
        "fader" => {
            let mut v: FaderParams = read(op)?;
            widgets::draw_fader(c, t, v.x, v.y, v.w, v.h, &knob(&mut v.k));
        }
        "envelope" => {
            let v: EnvelopeParams = read(op)?;
            if v.points.len() > MAX_POINTS {
                return None;
            }
            widgets::draw_envelope(c, v.x, v.y, v.w, v.h, &v.points, white(v.c));
        }
        "header" => {
            let v: HeaderParams = read(op)?;
            widgets::draw_header(c, t, v.y, v.w, v.h, &ascii(v.s));
        }
        "statusbar" => {
            let v: StatusBarParams = read(op)?;
            widgets::draw_status_bar(c, t, v.y, v.w, v.h, &ascii(v.s), v.is_error);
        }
        "breadcrumb" => {
            let v: BreadcrumbParams = read(op)?;
            widgets::draw_breadcrumb_bar(c, t, v.y, v.w, &ascii(v.breadcrumb), &ascii(v.status));
        }
        "kvrows" => {
            let v: KvRowsParams = read(op)?;
            let text: Vec<_> = v
                .rows
                .into_iter()
                .map(|r| (ascii(r.label), ascii(r.value), r.value_col))
                .collect();
            let rows: Vec<_> = text
                .iter()
                .map(|(label, value, value_col)| widgets::KvRow {
                    label,
                    value,
                    value_col: *value_col,
                })
                .collect();
            widgets::draw_kv_rows(c, t, v.y, v.w, v.row_h, v.label_w, v.max_y, &rows);
        }
        "list" => {
            let mut v: ListParams = read(op)?;
            let view = widgets::ListView {
                rows: &rows(&mut v.view.rows),
                cursor: v.view.cursor,
                scroll: v.view.scroll,
                breadcrumb: &ascii(v.view.breadcrumb),
                status: &ascii(v.view.status),
                empty_text: &ascii(v.view.empty_text),
            };
            widgets::render_list(c, t, &view, v.y, v.w, v.row_h, v.max_y);
        }
        "hlist" => {
            let mut v: HListParams = read(op)?;
            let view = widgets::ListView {
                rows: &rows(&mut v.view.cols),
                cursor: v.view.cursor,
                scroll: v.view.scroll,
                breadcrumb: &ascii(v.view.breadcrumb),
                status: &ascii(v.view.status),
                empty_text: &ascii(v.view.empty_text),
            };
            widgets::render_list_h(c, t, &view, v.y, v.w, v.h, v.col_w, v.max_x);
        }
        "botstrip" => {
            let v: BotStripParams = read(op)?;
            let b = v
                .buttons
                .map(|b| (ascii(b.label), b.state.0, b.group, b.color));
            let b = b
                .each_ref()
                .map(|(label, state, group, color)| widgets::SoftButton {
                    label,
                    state: *state,
                    group: *group,
                    color: *color,
                });
            widgets::draw_bot_strip(c, t, v.y, v.w, v.col_w, v.h, &b, &ascii(v.hint));
        }
        "touchheader" => {
            let mut v: TouchHeaderParams = read(op)?;
            for h in &mut v.cols {
                for s in [&mut h.label, &mut h.name, &mut h.value] {
                    *s = ascii(std::mem::take(s));
                }
            }
            let cols: Vec<_> = v
                .cols
                .iter()
                .map(|h| widgets::HeaderCol {
                    col: h.col,
                    label: &h.label,
                    toggle: h.toggle,
                    on: h.on,
                    name: &h.name,
                    value: &h.value,
                    value_color: h.value_color,
                })
                .collect();
            widgets::draw_touch_header(c, t, &cols);
        }
        "image" => {
            let v: ImageParams = read(op)?;
            copy(c, f.image_ref(v.image)?, v.x, v.y);
        }
        _ => return None,
    }
    Some(())
}

/// Ten for each column of the screen. Each is a line to draw.
const MAX_POINTS: usize = 10_000;

/// Draws only the cells on the screen: a few bytes can ask for billions.
fn pad_grid(c: &mut Canvas, v: &PadGridParams) {
    if v.cell <= 2 {
        return; // cells have a gap of 2: nothing to see
    }
    let cell = i64::from(v.cell);
    // the cells from..to in one direction
    let seen = |at: i32, count: usize, size: usize| {
        let (at, count) = (i64::from(at), count as i64);
        let from = (-at / cell).clamp(0, count);
        let to = ((size as i64 - at) / cell + 1).clamp(from, count);
        (from, to)
    };
    let (rows, cols) = (v.colors.len(), v.colors.first().map_or(0, Vec::len));
    let (left, right) = seen(v.x, cols, c.width());
    let (top, bottom) = seen(v.y, rows, c.height()); // counted from the top, row 0 is the lowest
    let color = |col: i32, row: i32| {
        let row = rows as i64 - bottom + i64::from(row);
        let c = v.colors[row as usize].get((left + i64::from(col)) as usize);
        white(c.copied().unwrap_or_default())
    };
    let at = |at: i32, from: i64| (i64::from(at) + from * cell) as i32;
    let (cols, rows) = ((right - left) as i32, (bottom - top) as i32);
    widgets::draw_pad_grid(c, at(v.x, left), at(v.y, top), v.cell, cols, rows, color);
}

/// Replaces the pixels, also with see-through ones.
fn copy(c: &mut Canvas, img: &Canvas, x: i32, y: i32) {
    let w = img.width().max(1);
    for (row, line) in (0..).zip(img.pixels().chunks_exact(w)) {
        for (col, p) in (0..).zip(line) {
            c.set(x.saturating_add(col), y.saturating_add(row), *p);
        }
    }
}
