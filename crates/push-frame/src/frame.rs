//! The list of drawing operations for one picture. Add-ons send it, built-in modules fill it.
//! Names on the wire never change.

use crate::json::{Bad, Raw, Reader, Wire, wire_struct};
use push_draw::widgets::SoftButtonState;
use push_draw::{Canvas, Rgba};
use std::fmt;

/// All operations, sorted. Add-ons get this list at the start.
pub const KINDS: [&str; 24] = [
    "arc",
    "border",
    "botstrip",
    "breadcrumb",
    "envelope",
    "fader",
    "header",
    "hline",
    "hlist",
    "image",
    "knob",
    "knobarc",
    "knobfull",
    "kvrows",
    "list",
    "meter",
    "meterv",
    "padgrid",
    "rect",
    "statusbar",
    "styledtext",
    "text",
    "touchheader",
    "vline",
];

/// One operation, as it came: `params` is JSON, read when it is drawn. None: there was none.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Op {
    pub kind: String,
    pub params: Option<String>,
}

wire_struct! {
    pub(crate) struct WireOp {
        kind: String = "kind",
        params: Raw = "params",
    }
}

/// One picture. Draw it with [`render`](crate::render).
#[derive(Clone, Default, Debug)]
pub struct Frame {
    ops: Vec<Op>,
    images: Vec<Canvas>,
    failed: usize,
}

// ---- parts of operations. On the wire they have the names of Go's fields

wire_struct! {
    /// Label left, value right.
    pub struct KvRow {
        label: String = "Label",
        value: String = "Value",
        value_col: Rgba = "ValueCol",
    }
}

wire_struct! {
    /// Go also had `Icon`, only for modules in the app. It is ignored.
    pub struct ListRow {
        text: String = "Text",
        bg: Rgba = "Bg",
        text_col: Rgba = "TextCol",
    }
}

wire_struct! {
    pub struct ListView {
        rows: Vec<ListRow> = "Rows",
        cursor: i32 = "Cursor",
        scroll: i32 = "Scroll",
        breadcrumb: String = "Breadcrumb",
        /// Not empty: shown instead of `breadcrumb`.
        status: String = "Status",
        /// Shown if there are no rows.
        empty_text: String = "EmptyText",
    }
}

wire_struct! {
    /// As `ListView`, from left to right.
    pub struct HListView {
        cols: Vec<ListRow> = "Cols",
        cursor: i32 = "Cursor",
        scroll: i32 = "Scroll",
        breadcrumb: String = "Breadcrumb",
        status: String = "Status",
        empty_text: String = "EmptyText",
    }
}

wire_struct! {
    pub struct Knob {
        label: String = "Label",
        value: f64 = "Value",
        min: f64 = "Min",
        max: f64 = "Max",
        /// Not set: the theme's.
        color: Rgba = "Color",
        /// Size of the number. Below 1: 1.
        value_scale: i32 = "ValueScale",
        /// `knob_arc` only: fills from the middle.
        bipolar: bool = "Bipolar",
    }
}

wire_struct! {
    pub struct SoftButton {
        label: String = "Label",
        state: State = "State",
        /// Buttons with the same number get a line in the same color. 0: none.
        group: i32 = "Group",
        /// Not set: the color of `state`.
        color: Rgba = "Color",
    }
}

wire_struct! {
    pub struct HeaderCol {
        /// 0 to 7
        col: i32 = "Col",
        /// What the button above does.
        label: String = "Label",
        /// Shows an On/Off box after `label`.
        toggle: bool = "Toggle",
        on: bool = "On",
        /// Of the knob.
        name: String = "Name",
        value: String = "Value",
        /// Not set: white.
        value_color: Rgba = "ValueColor",
    }
}

/// 0 to 3 on the wire. Other numbers look like `Neutral`, as in Go.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct State(pub SoftButtonState);

impl Wire for State {
    fn read(&mut self, r: &mut Reader) -> Result<(), Bad> {
        let mut n = self.number();
        n.read(r)?;
        self.0 = match n {
            1 => SoftButtonState::On,
            2 => SoftButtonState::Off,
            3 => SoftButtonState::Confirm,
            _ => SoftButtonState::Neutral,
        };
        Ok(())
    }
    fn write(&self, out: &mut String) -> fmt::Result {
        self.number().write(out)
    }
}

impl State {
    fn number(self) -> i32 {
        match self.0 {
            SoftButtonState::Neutral => 0,
            SoftButtonState::On => 1,
            SoftButtonState::Off => 2,
            SoftButtonState::Confirm => 3,
        }
    }
}

// ---- parameters

wire_struct! {
    pub(crate) struct RectParams { x: i32 = "x", y: i32 = "y", w: i32 = "w", h: i32 = "h", c: Rgba = "c", }
}
wire_struct! {
    pub(crate) struct TextParams {
        x: i32 = "x",
        baseline: i32 = "baseline",
        s: String = "s",
        c: Rgba = "c",
        scale: i32 = "scale" omit,
    }
}
wire_struct! {
    pub(crate) struct StyledTextParams {
        x: i32 = "x",
        baseline: i32 = "baseline",
        s: String = "s",
        c: Rgba = "c",
        weight: i32 = "weight",
        size: f64 = "size",
    }
}
wire_struct! {
    pub(crate) struct LineParams { x: i32 = "x", y: i32 = "y", n: i32 = "n", c: Rgba = "c", }
}
wire_struct! {
    pub(crate) struct MeterParams {
        x: i32 = "x",
        y: i32 = "y",
        w: i32 = "w",
        h: i32 = "h",
        frac: f64 = "frac",
        fg: Rgba = "fg",
        bg: Rgba = "bg",
    }
}
wire_struct! {
    pub(crate) struct ArcParams { cx: i32 = "cx", cy: i32 = "cy", r: i32 = "r", frac: f64 = "frac", c: Rgba = "c", }
}
wire_struct! {
    pub(crate) struct HeaderParams { y: i32 = "y", w: i32 = "w", h: i32 = "h", s: String = "s", }
}
wire_struct! {
    pub(crate) struct StatusBarParams {
        y: i32 = "y",
        w: i32 = "w",
        h: i32 = "h",
        s: String = "s",
        is_error: bool = "is_error" omit,
    }
}
wire_struct! {
    pub(crate) struct BreadcrumbParams {
        y: i32 = "y",
        w: i32 = "w",
        breadcrumb: String = "breadcrumb",
        status: String = "status",
    }
}
wire_struct! {
    pub(crate) struct KvRowsParams {
        y: i32 = "y",
        w: i32 = "w",
        row_h: i32 = "row_h",
        label_w: i32 = "label_w",
        max_y: i32 = "max_y",
        rows: Vec<KvRow> = "rows",
    }
}
wire_struct! {
    pub(crate) struct ListParams {
        view: ListView = "view",
        y: i32 = "y",
        w: i32 = "w",
        row_h: i32 = "row_h",
        max_y: i32 = "max_y",
    }
}
wire_struct! {
    pub(crate) struct HListParams {
        view: HListView = "view",
        y: i32 = "y",
        w: i32 = "w",
        h: i32 = "h",
        col_w: i32 = "col_w",
        max_x: i32 = "max_x",
    }
}
wire_struct! {
    pub(crate) struct BotStripParams {
        y: i32 = "y",
        w: i32 = "w",
        col_w: i32 = "col_w",
        h: i32 = "h",
        buttons: [SoftButton; 8] = "buttons",
        hint: String = "hint",
    }
}
wire_struct! {
    pub(crate) struct TouchHeaderParams { cols: Vec<HeaderCol> = "cols", }
}
wire_struct! {
    pub(crate) struct PadGridParams {
        x: i32 = "x",
        y: i32 = "y",
        cell: i32 = "cell",
        colors: Vec<Vec<Rgba>> = "colors",
    }
}
wire_struct! {
    pub(crate) struct KnobParams { cx: i32 = "cx", cy: i32 = "cy", r: i32 = "r", k: Knob = "k", }
}
wire_struct! {
    pub(crate) struct FaderParams { x: i32 = "x", y: i32 = "y", w: i32 = "w", h: i32 = "h", k: Knob = "k", }
}
wire_struct! {
    pub(crate) struct EnvelopeParams {
        x: i32 = "x",
        y: i32 = "y",
        w: i32 = "w",
        h: i32 = "h",
        points: Vec<f64> = "points",
        c: Rgba = "c",
    }
}
wire_struct! {
    pub(crate) struct ImageParams { x: i32 = "x", y: i32 = "y", image: i32 = "ref", }
}

/// Text is ASCII only: the font has no other letters. A color that is not set is white.
#[allow(clippy::too_many_arguments)] // the names and their order are those of the Go app
impl Frame {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ops(&self) -> &[Op] {
        &self.ops
    }

    /// An operation as it came from an add-on.
    pub fn push(&mut self, op: Op) {
        self.ops.push(op);
    }

    /// Operations with a number that JSON does not have (no number, or without end). They are left out.
    pub fn failed(&self) -> usize {
        self.failed
    }

    pub(crate) fn image_ref(&self, n: i32) -> Option<&Canvas> {
        self.images.get(usize::try_from(n).ok()?)
    }

    fn add(&mut self, kind: &str, params: &impl Wire) {
        let mut s = String::new();
        if params.write(&mut s).is_err() {
            self.failed += 1;
            return;
        }
        self.push(Op {
            kind: kind.into(),
            params: Some(s),
        });
    }

    /// `baseline`: the line that the letters stand on.
    pub fn text(&mut self, x: i32, baseline: i32, s: &str, c: Rgba) {
        self.text_scaled(x, baseline, s, c, 0);
    }

    /// Each pixel of the font as `scale` x `scale` pixels.
    pub fn text_scaled(&mut self, x: i32, baseline: i32, s: &str, c: Rgba, scale: i32) {
        let s = s.into();
        self.add(
            "text",
            &TextParams {
                x,
                baseline,
                s,
                c,
                scale,
            },
        );
    }

    /// Only for old add-ons. Shows the same font as `text`, at the nearest whole size.
    pub fn styled_text(&mut self, x: i32, baseline: i32, s: &str, c: Rgba, weight: i32, size: f64) {
        let s = s.into();
        self.add(
            "styledtext",
            &StyledTextParams {
                x,
                baseline,
                s,
                c,
                weight,
                size,
            },
        );
    }

    /// Fills. Replaces what is below.
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgba) {
        self.add("rect", &RectParams { x, y, w, h, c });
    }

    /// 1 pixel wide, inside.
    pub fn border(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgba) {
        self.add("border", &RectParams { x, y, w, h, c });
    }

    /// `n` pixels to the right.
    pub fn hline(&mut self, x: i32, y: i32, n: i32, c: Rgba) {
        self.add("hline", &LineParams { x, y, n, c });
    }

    /// `n` pixels down.
    pub fn vline(&mut self, x: i32, y: i32, n: i32, c: Rgba) {
        self.add("vline", &LineParams { x, y, n, c });
    }

    /// `frac`: 0 to 1, from the left.
    pub fn meter(&mut self, x: i32, y: i32, w: i32, h: i32, frac: f64, fg: Rgba, bg: Rgba) {
        self.add(
            "meter",
            &MeterParams {
                x,
                y,
                w,
                h,
                frac,
                fg,
                bg,
            },
        );
    }

    /// From the bottom.
    pub fn meter_v(&mut self, x: i32, y: i32, w: i32, h: i32, frac: f64, fg: Rgba, bg: Rgba) {
        self.add(
            "meterv",
            &MeterParams {
                x,
                y,
                w,
                h,
                frac,
                fg,
                bg,
            },
        );
    }

    /// `frac` of a full turn, from 12 o'clock.
    pub fn arc(&mut self, cx: i32, cy: i32, r: i32, frac: f64, c: Rgba) {
        self.add("arc", &ArcParams { cx, cy, r, frac, c });
    }

    /// A ring that fills.
    pub fn knob(&mut self, cx: i32, cy: i32, r: i32, k: Knob) {
        self.add("knob", &KnobParams { cx, cy, r, k });
    }

    /// A circle with a pointer.
    pub fn knob_full(&mut self, cx: i32, cy: i32, r: i32, k: Knob) {
        self.add("knobfull", &KnobParams { cx, cy, r, k });
    }

    /// Open at the bottom, from 7 to 5 o'clock.
    pub fn knob_arc(&mut self, cx: i32, cy: i32, r: i32, k: Knob) {
        self.add("knobarc", &KnobParams { cx, cy, r, k });
    }

    /// A bar with a handle.
    pub fn fader(&mut self, x: i32, y: i32, w: i32, h: i32, k: Knob) {
        self.add("fader", &FaderParams { x, y, w, h, k });
    }

    /// Rows, a bar on top, a scrollbar.
    pub fn list(&mut self, view: ListView, y: i32, w: i32, row_h: i32, max_y: i32) {
        self.add(
            "list",
            &ListParams {
                view,
                y,
                w,
                row_h,
                max_y,
            },
        );
    }

    /// The same from left to right.
    pub fn hlist(&mut self, view: HListView, y: i32, w: i32, h: i32, col_w: i32, max_x: i32) {
        self.add(
            "hlist",
            &HListParams {
                view,
                y,
                w,
                h,
                col_w,
                max_x,
            },
        );
    }

    /// A bar with a title.
    pub fn header(&mut self, y: i32, w: i32, h: i32, s: &str) {
        let s = s.into();
        self.add("header", &HeaderParams { y, w, h, s });
    }

    pub fn status_bar(&mut self, y: i32, w: i32, h: i32, s: &str, is_error: bool) {
        let s = s.into();
        self.add(
            "statusbar",
            &StatusBarParams {
                y,
                w,
                h,
                s,
                is_error,
            },
        );
    }

    /// `status` not empty: shown instead of `breadcrumb`.
    pub fn breadcrumb(&mut self, y: i32, w: i32, breadcrumb: &str, status: &str) {
        let (breadcrumb, status) = (breadcrumb.into(), status.into());
        self.add(
            "breadcrumb",
            &BreadcrumbParams {
                y,
                w,
                breadcrumb,
                status,
            },
        );
    }

    pub fn kv_rows(
        &mut self,
        y: i32,
        w: i32,
        row_h: i32,
        label_w: i32,
        max_y: i32,
        rows: &[KvRow],
    ) {
        let rows = rows.to_vec();
        self.add(
            "kvrows",
            &KvRowsParams {
                y,
                w,
                row_h,
                label_w,
                max_y,
                rows,
            },
        );
    }

    /// The names of the eight buttons below the screen.
    pub fn bot_strip(
        &mut self,
        y: i32,
        w: i32,
        col_w: i32,
        h: i32,
        buttons: [SoftButton; 8],
        hint: &str,
    ) {
        let hint = hint.into();
        self.add(
            "botstrip",
            &BotStripParams {
                y,
                w,
                col_w,
                h,
                buttons,
                hint,
            },
        );
    }

    /// Dims the picture and shows the columns over it. Call it last.
    pub fn touch_header(&mut self, cols: &[HeaderCol]) {
        let cols = cols.to_vec();
        self.add("touchheader", &TouchHeaderParams { cols });
    }

    /// `colors[row][col]`, row 0 at the bottom as on Push.
    pub fn pad_grid(&mut self, x: i32, y: i32, cell: i32, colors: &[Vec<Rgba>]) {
        let colors = colors.to_vec();
        self.add("padgrid", &PadGridParams { x, y, cell, colors });
    }

    /// A line through `points`, 0 (bottom) to 1.
    pub fn envelope(&mut self, x: i32, y: i32, w: i32, h: i32, points: &[f64], c: Rgba) {
        let points = points.to_vec();
        self.add(
            "envelope",
            &EnvelopeParams {
                x,
                y,
                w,
                h,
                points,
                c,
            },
        );
    }

    /// Only for modules in the app: pixels do not go over the wire.
    pub fn image(&mut self, x: i32, y: i32, img: Canvas) {
        let image = self.images.len() as i32;
        self.images.push(img);
        self.add("image", &ImageParams { x, y, image });
    }
}
