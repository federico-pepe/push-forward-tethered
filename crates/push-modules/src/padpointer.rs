//! The pads as a pointer, on two pages. Menu: the row of a pad points at an item, a firm press selects
//! it. Crosshair: the whole grid is the screen. With MPE, also the place of the finger on its pad.

use crate::parts::{H, W, status, title};
use push_addon::{Addon, Event, Expression, Frame, Push, Rgba};
use push_map::buttons::{CC_DPAD_LEFT, CC_DPAD_RIGHT};

/// A light finger stays below 30.
const FIRM: i32 = 60;
const PAGES: [&str; 2] = ["menu", "crosshair"];
/// Pictures that the ring takes.
const RING: i32 = 10;
/// Pitch bend of a finger that does not move.
const MIDDLE: i32 = 8192;

/// A held pad on the crosshair page.
struct Finger {
    note: u8,
    channel: i32,
    pressed_firmly: bool,
}

pub struct PadPointer {
    page: usize,
    /// Item of the menu.
    cursor: Option<usize>,
    /// This pad can still select. Not again before it is released.
    menu_pad: Option<u8>,
    checked: [bool; 8],
    last: Option<String>,

    at: Option<(i32, i32)>,
    finger: Option<Finger>,
    /// Was the pad under the crosshair pressed with MPE?
    mpe: bool,
    bend: i32,
    /// 127 at the top edge of the pad, 0 at its bottom.
    slide: i32,
    /// The furthest bends so far. A finger never gets to the ends of the range, so these are the edges.
    bends: (i32, i32),
    ring: Option<i32>,
}

impl Default for PadPointer {
    fn default() -> Self {
        PadPointer {
            page: 0,
            cursor: None,
            menu_pad: None,
            checked: [false; 8],
            last: None,
            at: None,
            finger: None,
            mpe: false,
            bend: MIDDLE,
            slide: 64,
            bends: (MIDDLE, MIDDLE),
            ring: None,
        }
    }
}

impl PadPointer {
    fn turn_page(&mut self, by: usize) {
        self.page = (self.page + by) % PAGES.len();
        (self.menu_pad, self.finger) = (None, None);
    }

    fn menu(&mut self, event: &Event) {
        match event {
            Event::Pad {
                note,
                row,
                pressed: true,
                ..
            } => {
                self.cursor = usize::try_from(7 - row).ok();
                self.menu_pad = Some(*note);
            }
            Event::Pad { note, .. } if self.menu_pad == Some(*note) => self.menu_pad = None,
            Event::Expression {
                kind: Expression::Pressure,
                value: FIRM..,
                ..
            } if self.menu_pad.is_some() => {
                let Some(item) = self.cursor else { return };
                self.menu_pad = None;
                self.checked[item] = !self.checked[item];
                let state = if self.checked[item] { "" } else { "un" };
                self.last = Some(format!("Item {}: {state}checked", item + 1));
            }
            _ => {}
        }
    }

    fn crosshair(&mut self, event: &Event) {
        match (event, &mut self.finger) {
            (
                Event::Pad {
                    note,
                    col,
                    row,
                    channel,
                    pressed: true,
                    ..
                },
                _,
            ) => {
                self.at = Some((*col, *row));
                self.finger = Some(Finger {
                    note: *note,
                    channel: *channel,
                    pressed_firmly: false,
                });
                self.mpe = *channel != 1;
                (self.bend, self.slide) = (MIDDLE, 64);
            }
            (Event::Pad { note, .. }, Some(finger)) if finger.note == *note => self.finger = None,
            (
                Event::Expression {
                    channel,
                    kind,
                    value,
                },
                Some(finger),
            ) if finger.channel == *channel => match kind {
                Expression::Pressure if *value >= FIRM && !finger.pressed_firmly => {
                    finger.pressed_firmly = true;
                    self.ring = Some(0);
                }
                Expression::Bend if self.mpe => {
                    self.bend = (*value).clamp(0, 2 * MIDDLE - 1);
                    self.bends = (self.bends.0.min(self.bend), self.bends.1.max(self.bend));
                }
                Expression::Slide if self.mpe => self.slide = (*value).clamp(0, 127),
                _ => {}
            },
            _ => {}
        }
    }

    fn draw_menu(&self, push: &Push, f: &mut Frame) {
        const ROW: i32 = 15;
        let t = &push.theme;
        for (i, checked) in self.checked.iter().enumerate() {
            let y = 22 + i as i32 * ROW;
            if self.cursor == Some(i) {
                f.rect(0, y, W, ROW, t.dark_gray);
            }
            let mark = if *checked { 'x' } else { ' ' };
            let label = format!("{mark} Item {}", i + 1);
            f.text(6, y + ROW - 4, &label, t.white);
        }
        let help = "press and hold a pad to point, press firmly to select";
        status(f, self.last.as_deref().unwrap_or(help), false);
    }

    /// The crosshair, on the screen.
    fn place(&self, (col, row): (i32, i32)) -> (i32, i32) {
        const TOP: i32 = 30;
        const WIDE: i32 = W - 2 * TOP;
        const HIGH: i32 = H - TOP - 20;
        let (x, y) = (TOP + col * WIDE / 7, TOP + (7 - row) * HIGH / 7);
        if !self.mpe {
            return (x, y);
        }
        let down = (1.0 - f64::from(self.slide) / 127.0) * f64::from(HIGH / 7);
        // from the pad to the edge of the screen: the most we have seen is the whole way
        let (least, most) = self.bends;
        let (reach, room) = match self.bend >= MIDDLE {
            true => (most - MIDDLE, 7 - col),
            false => (MIDDLE - least, col),
        };
        let part = f64::from(self.bend - MIDDLE) / f64::from(reach.max(1));
        let aside = part.clamp(-1.0, 1.0) * f64::from(room * (WIDE / 7));
        (
            (x + aside as i32).clamp(TOP, TOP + WIDE),
            (y + down as i32).clamp(TOP, TOP + HIGH),
        )
    }

    fn draw_crosshair(&mut self, push: &Push, f: &mut Frame) {
        let t = &push.theme;
        let mut help = "move: touch any pad - press firmly to trigger the animation";
        let Some(at) = self.at else {
            return status(f, help, false);
        };
        if self.mpe {
            help = "MPE: slide/bend refine position - press firmly to trigger the animation";
        }
        let (x, y) = self.place(at);
        f.hline(x - 8, y, 16, t.white);
        f.vline(x, y - 8, 16, t.white);
        if let Some(n) = self.ring {
            help = "press detected!";
            let light = 1.0 - f64::from(n) / f64::from(RING);
            f.arc(x, y, 4 + n * 4, 1.0, darker(t.on_color, light));
            self.ring = (n + 1 < RING).then_some(n + 1);
        }
        status(f, help, false);
    }
}

/// `light`: 1 is the color itself, 0 is black. An arc takes no half clear color.
fn darker(c: Rgba, light: f64) -> Rgba {
    let part = |v: u8| (f64::from(v) * light) as u8;
    Rgba {
        r: part(c.r),
        g: part(c.g),
        b: part(c.b),
        a: 255,
    }
}

impl Addon for PadPointer {
    fn event(&mut self, _: &mut Push, event: &Event) {
        match event {
            Event::Button {
                cc: CC_DPAD_LEFT,
                pressed: true,
                ..
            } => self.turn_page(PAGES.len() - 1),
            Event::Button {
                cc: CC_DPAD_RIGHT,
                pressed: true,
                ..
            } => self.turn_page(1),
            _ if self.page == 0 => self.menu(event),
            _ => self.crosshair(event),
        }
    }

    fn draw(&mut self, push: &mut Push, f: &mut Frame) {
        let page = format!(
            "padpointer  [{}/{}] {}  (D-Pad left/right to change page)",
            self.page + 1,
            PAGES.len(),
            PAGES[self.page]
        );
        title(f, &push.theme, &page);
        match self.page {
            0 => self.draw_menu(push, f),
            _ => self.draw_crosshair(push, f),
        }
    }
}
