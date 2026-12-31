// Helper for add-ons of push-forward-tethered. Copy this file into your add-on.
//
//   const pf = require("./pushforward.js");
//
//   pf.run({
//     draw(push, frame) {
//       frame.text(8, 80, "hello", pf.rgb("white"));
//     },
//   });
//
// Guide: docs/add-ons.md. Node 18 or newer, nothing to install.
"use strict";

const { Console } = require("node:console");
const readline = require("node:readline");

/** States of a soft button. */
const NEUTRAL = 0, ON = 1, OFF = 2, CONFIRM = 3;

// BEGIN TABLES
// made by crates/push-addon/tests/tables.rs
const COLORS = [
  0x000000, 0xff4032, 0x800400, 0xc93c00, 0xac1f00, 0x8c5018, 0x491804, 0xfadc3b, 0xffc516,
  0xb6ff0e, 0x79ff18, 0x34c216, 0x4f8a04, 0x62ff55, 0x297d53, 0x269e72, 0x31adff, 0x3663fc,
  0x1a34ff, 0x1c0ce6, 0x153999, 0x3937ff, 0x5722ff, 0x972bff, 0x852178, 0xff1032, 0xff2bd4,
  0xa63421, 0x995628, 0x876700, 0x90821f, 0x4a8700, 0x007f12, 0x1853b2, 0x624bad, 0x733a67,
  0xf8bcaf, 0xff9b76, 0xffbf5f, 0xd9af71, 0xfff480, 0xbfba69, 0xbccc88, 0xaeff99, 0x7cdd9f,
  0x89b47d, 0x80f3ff, 0x7acefc, 0x68a1d3, 0x858fc2, 0xbbaaf2, 0xcdbbe4, 0xef8bb0, 0x859d8c,
  0x6b756e, 0x84909b, 0x6a7075, 0x88859d, 0x6c6a75, 0x9d859c, 0x746a74, 0x9c9d85, 0x74756a,
  0x9d8484, 0x756a6a, 0x661914, 0x210806, 0x460300, 0x280000, 0x5d1700, 0x200d00, 0x470c00,
  0x1c0800, 0x3b2b14, 0x1c130a, 0x250e05, 0x0d0602, 0x645817, 0x201c07, 0x664e08, 0x211902,
  0x486605, 0x172101, 0x306609, 0x0f2103, 0x144d08, 0x061902, 0x1f3701, 0x0a1100, 0x276622,
  0x0c210b, 0x143e29, 0x081910, 0x004d36, 0x00180e, 0x134566, 0x061621, 0x152764, 0x070c20,
  0x0a1466, 0x030621, 0x0b045c, 0x03011d, 0x0a1c4c, 0x040b1e, 0x161666, 0x070721, 0x220d66,
  0x0b0421, 0x3c1166, 0x130521, 0x350d30, 0x11040f, 0x660614, 0x210206, 0x661154, 0x21051b,
  0x000000, 0x595959, 0x1a1a1a, 0xffffff, 0x595959, 0xcccccc, 0x404040, 0x141414, 0x0000ff,
  0x00ff00, 0xff0000,
];
const COLOR_NAMES = {
  "amber": 8, "blue": 17, "blue_dark": 18, "blue_lt": 48, "brown": 5, "brown_dark": 6,
  "cobalt": 33, "crimson": 25, "cyan_lt": 46, "dgray": 124, "dim": 1, "dk_amber": 80,
  "dk_brown": 73, "dk_cobalt": 97, "dk_crimson": 113, "dk_emerald": 89, "dk_forest": 84,
  "dk_gold": 77, "dk_green": 86, "dk_indigo": 100, "dk_lime": 82, "dk_magenta": 109,
  "dk_maroon": 71, "dk_navy": 98, "dk_navy2": 104, "dk_ocean": 95, "dk_olive": 78, "dk_orange": 69,
  "dk_pine": 91, "dk_pink": 115, "dk_plum": 111, "dk_purple": 106, "dk_red": 68, "dk_sienna": 75,
  "dk_teal": 93, "dk_teal_g": 87, "dk_violet": 107, "dk_void": 102, "dk_wine": 66, "forest": 32,
  "full": 127, "gold_dark": 29, "gold_light": 38, "gray_blue": 58, "gray_dk2": 116,
  "gray_green": 62, "gray_mauve": 60, "gray_mid": 118, "gray_warm": 64, "green": 11,
  "green_dk": 31, "green_spec": 126, "green_vivid": 10, "green_vv": 13, "half": 63, "indigo": 21,
  "khaki": 30, "lavender": 51, "lgray": 122, "lime": 9, "magenta_dk": 24, "maroon": 27,
  "mauve": 57, "mint": 44, "navy": 19, "navy_dark": 20, "off": 0, "olive": 12, "orange": 3,
  "peach": 37, "periwinkle": 49, "pink": 36, "pink_hot": 26, "plum": 35, "pure_blue": 125,
  "pure_red": 127, "purple": 22, "purple_mid": 34, "red": 1, "red_brown": 4, "red_dark": 2,
  "sage": 42, "sage_dk": 53, "sienna": 28, "sky": 16, "steel": 55, "tan": 39, "teal": 15,
  "teal_dark": 14, "violet": 23, "white": 120, "white_btn": 122, "yellow": 7, "yellow_lt": 40,
};
const BUTTONS = {
  "Push 2": {
    "Tap Tempo": 3, "Metronome": 9, "Screen bottom 1": 20, "Screen bottom 2": 21,
    "Screen bottom 3": 22, "Screen bottom 4": 23, "Screen bottom 5": 24, "Screen bottom 6": 25,
    "Screen bottom 7": 26, "Screen bottom 8": 27, "Master": 28, "Stop Clip": 29, "Settings": 30,
    "Layout": 31, "Convert": 35, "Scene 1/4": 36, "Scene 1/4t": 37, "Scene 1/8": 38,
    "Scene 1/8t": 39, "Scene 1/16": 40, "Scene 1/16t": 41, "Scene 1/32": 42, "Scene 1/32t": 43,
    "D-Pad left": 44, "D-Pad right": 45, "D-Pad up": 46, "D-Pad down": 47, "Select": 48,
    "Shift": 49, "Note": 50, "Session": 51, "Add Device": 52, "Add Track": 53, "Octave Down": 54,
    "Octave Up": 55, "Repeat": 56, "Accent": 57, "Scale": 58, "User Mode": 59, "Mute": 60,
    "Solo": 61, "Page Left": 62, "Page Right": 63, "Play": 85, "Record": 86, "New": 87,
    "Duplicate": 88, "Automate": 89, "Fixed Length": 90, "Screen top 1": 102, "Screen top 2": 103,
    "Screen top 3": 104, "Screen top 4": 105, "Screen top 5": 106, "Screen top 6": 107,
    "Screen top 7": 108, "Screen top 8": 109, "Device View": 110, "Browse": 111, "Mixer View": 112,
    "Clip View": 113, "Quantize": 116, "Double Loop": 117, "Delete": 118, "Undo": 119,
  },
  "Push 3": {
    "Tap Tempo": 3, "Metronome": 9, "Tempo encoder press": 15, "Screen bottom 1": 20,
    "Screen bottom 2": 21, "Screen bottom 3": 22, "Screen bottom 4": 23, "Screen bottom 5": 24,
    "Screen bottom 6": 25, "Screen bottom 7": 26, "Screen bottom 8": 27, "Select (main)": 28,
    "Stop Clips": 29, "Settings": 30, "Layout": 31, "Add": 32, "Swap": 33, "Session View": 34,
    "Convert": 35, "Scene 1/4": 36, "Scene 1/4t": 37, "Scene 1/8": 38, "Scene 1/8t": 39,
    "Scene 1/16": 40, "Scene 1/16t": 41, "Scene 1/32": 42, "Scene 1/32t": 43, "D-Pad left": 44,
    "D-Pad right": 45, "D-Pad up": 46, "D-Pad down": 47, "Select": 48, "Shift": 49, "Note": 50,
    "Session": 51, "Octave Down": 54, "Octave Up": 55, "Repeat": 56, "Accent": 57, "Scale": 58,
    "User Mode": 59, "Mute": 60, "Solo": 61, "Page Left": 62, "Page Right": 63, "Capture": 65,
    "Set": 80, "Help": 81, "Save": 82, "Lock": 83, "Play": 85, "Record": 86, "Duplicate": 88,
    "Automate": 89, "Fixed Length": 90, "D-Pad center": 91, "New": 92, "Jog click left": 93,
    "Jog press": 94, "Jog click right": 95, "Screen top 1": 102, "Screen top 2": 103,
    "Screen top 3": 104, "Screen top 4": 105, "Screen top 5": 106, "Screen top 6": 107,
    "Screen top 7": 108, "Screen top 8": 109, "Device View": 110, "Volume encoder press": 111,
    "Mixer View": 112, "Clip View": 113, "Quantize": 116, "Double Loop": 117, "Delete": 118,
    "Undo": 119,
  },
};
// END TABLES

const AGAIN = 30; // pictures until all lights go out again: a Push can lose one
const COMPLAIN = 5000; // ms. A refused clock comes 48 times a second
// The app sends back the id of a call: its place here says which call was refused.
const CALLS = [
  "store_get", "store_set", "send_cc", "send_note", "note_off",
  "send_clock", "send_start", "send_continue", "send_stop",
];
const EVENTS = {
  pad: { note: 0, col: 0, row: 0, channel: 0, velocity: 0, pressed: false },
  button: { cc: 0, name: "", pressed: false },
  encoder: { cc: 0, index: 0, delta: 0, name: "" },
  touch: { note: 0, name: "", touched: false },
  expression: { channel: 0, value: 0 },
  external_midi: {},
};

/** Throw it in start: the add-on does not start, and Push shows the text. */
class Refused extends Error {}

const own = (table, name) => (Object.hasOwn(table, name) ? table[name] : undefined);

// ---- colors

/** Number of the palette from a number or a name. */
function number(color) {
  const n = typeof color === "string" ? own(COLOR_NAMES, color) : color;
  if (!Number.isInteger(n) || n < 0 || n > 127) throw new Error(`no color ${JSON.stringify(color)}`);
  return n;
}

/** A color of the palette for the screen, by number or name. */
function rgb(color) {
  const n = COLORS[number(color)];
  return { R: n >> 16, G: (n >> 8) & 255, B: n & 255, A: 255 };
}

// ---- parts of a picture. Your names start small, on the wire they start big

const UNSET = { R: 0, G: 0, B: 0, A: 0 };
const KNOB = { label: "", value: 0, min: 0, max: 0, color: UNSET, valueScale: 0, bipolar: false };
const KV_ROW = { label: "", value: "", valueCol: UNSET };
const LIST_ROW = { text: "", bg: UNSET, textCol: UNSET };
const VIEW = { cursor: 0, scroll: 0, breadcrumb: "", status: "", emptyText: "" };
const LIST_VIEW = { rows: [], ...VIEW };
const HLIST_VIEW = { cols: [], ...VIEW };
const SOFT_BUTTON = { label: "", state: NEUTRAL, group: 0, color: UNSET };
const HEADER_COL = { col: 0, label: "", toggle: false, on: false, name: "", value: "", valueColor: UNSET };

/** The app takes no 0.5 in these. */
const WHOLE = new Set(["valueScale", "cursor", "scroll", "state", "group", "col"]);

/** What is missing gets its value from `like`. A name that `like` does not have is a mistake. */
function part(from, like) {
  for (const name of Object.keys(from)) {
    if (!Object.hasOwn(like, name)) {
      throw new Error(`no field "${name}", there are: ${Object.keys(like).join(", ")}`);
    }
  }
  const out = {};
  for (const [name, zero] of Object.entries(like)) {
    let value = from[name] ?? zero;
    if (typeof zero === "string") value = String(value);
    else if (WHOLE.has(name)) value = Math.trunc(value);
    out[name[0].toUpperCase() + name.slice(1)] = value;
  }
  return out;
}

const parts = (all, like) => Array.from(all, (one) => part(one, like));

/** One picture, 960 x 160. Text is ASCII only. */
class Frame {
  constructor() {
    this._ops = [];
    this._failed = 0;
  }

  /** `whole`: the app takes no 0.5 there. A number that JSON does not have leaves the operation out. */
  _add(kind, whole, others) {
    const params = {};
    for (const [name, n] of Object.entries(whole)) params[name] = Math.trunc(n);
    Object.assign(params, others);
    let good = true;
    const text = JSON.stringify({ kind, params }, (_, v) => {
      good &&= typeof v !== "number" || Number.isFinite(v);
      return v;
    });
    if (good) this._ops.push(text);
    else this._failed += 1;
  }

  text(x, baseline, s, c) {
    this._add("text", { x, baseline }, { s: String(s), c });
  }

  textScaled(x, baseline, s, c, scale) {
    this._add("text", { x, baseline, scale }, { s: String(s), c });
  }

  /** Only for old add-ons. */
  styledText(x, baseline, s, c, weight, size) {
    this._add("styledtext", { x, baseline, weight }, { s: String(s), c, size });
  }

  rect(x, y, w, h, c) {
    this._add("rect", { x, y, w, h }, { c });
  }

  border(x, y, w, h, c) {
    this._add("border", { x, y, w, h }, { c });
  }

  hline(x, y, n, c) {
    this._add("hline", { x, y, n }, { c });
  }

  vline(x, y, n, c) {
    this._add("vline", { x, y, n }, { c });
  }

  /** frac: 0 to 1, from the left. */
  meter(x, y, w, h, frac, fg, bg) {
    this._add("meter", { x, y, w, h }, { frac, fg, bg });
  }

  /** From the bottom. */
  meterV(x, y, w, h, frac, fg, bg) {
    this._add("meterv", { x, y, w, h }, { frac, fg, bg });
  }

  /** frac of a full turn, from 12 o'clock. */
  arc(cx, cy, r, frac, c) {
    this._add("arc", { cx, cy, r }, { frac, c });
  }

  /** A ring that fills. k: { label, value, min, max, color, valueScale, bipolar } */
  knob(cx, cy, r, k) {
    this._add("knob", { cx, cy, r }, { k: part(k, KNOB) });
  }

  /** A circle with a pointer. */
  knobFull(cx, cy, r, k) {
    this._add("knobfull", { cx, cy, r }, { k: part(k, KNOB) });
  }

  /** Open at the bottom, from 7 to 5 o'clock. bipolar: fills from the middle. */
  knobArc(cx, cy, r, k) {
    this._add("knobarc", { cx, cy, r }, { k: part(k, KNOB) });
  }

  fader(x, y, w, h, k) {
    this._add("fader", { x, y, w, h }, { k: part(k, KNOB) });
  }

  /** view: { rows, cursor, scroll, breadcrumb, status, emptyText }, a row: { text, bg, textCol } */
  list(view, y, w, rowH, maxY) {
    const v = part(view, LIST_VIEW);
    v.Rows = parts(v.Rows, LIST_ROW);
    this._add("list", { y, w, row_h: rowH, max_y: maxY }, { view: v });
  }

  /** The same from left to right, with cols in place of rows. */
  hlist(view, y, w, h, colW, maxX) {
    const v = part(view, HLIST_VIEW);
    v.Cols = parts(v.Cols, LIST_ROW);
    this._add("hlist", { y, w, h, col_w: colW, max_x: maxX }, { view: v });
  }

  header(y, w, h, s) {
    this._add("header", { y, w, h }, { s: String(s) });
  }

  statusBar(y, w, h, s, isError) {
    this._add("statusbar", { y, w, h }, { s: String(s), is_error: Boolean(isError) });
  }

  /** status not empty: shown instead of breadcrumb. */
  breadcrumb(y, w, breadcrumb, status) {
    this._add("breadcrumb", { y, w }, { breadcrumb: String(breadcrumb), status: String(status) });
  }

  /** A row: { label, value, valueCol } */
  kvRows(y, w, rowH, labelW, maxY, rows) {
    this._add("kvrows", { y, w, row_h: rowH, label_w: labelW, max_y: maxY }, { rows: parts(rows, KV_ROW) });
  }

  /** The names of the eight buttons below the screen. A button: { label, state, group, color } */
  botStrip(y, w, colW, h, buttons, hint) {
    const eight = Array.from({ length: 8 }, (_, i) => part(buttons[i] ?? {}, SOFT_BUTTON));
    this._add("botstrip", { y, w, col_w: colW, h }, { buttons: eight, hint: String(hint) });
  }

  /** Dims the picture and shows the columns over it. Call it last.
   *  A column: { col, label, toggle, on, name, value, valueColor } */
  touchHeader(cols) {
    this._add("touchheader", {}, { cols: parts(cols, HEADER_COL) });
  }

  /** colors[row][col], row 0 at the bottom as on Push. */
  padGrid(x, y, cell, colors) {
    this._add("padgrid", { x, y, cell }, { colors });
  }

  /** A line through points, 0 (bottom) to 1. */
  envelope(x, y, w, h, points, c) {
    this._add("envelope", { x, y, w, h }, { points: Array.from(points), c });
  }
}

// ---- the Push

function send(message) {
  process.stdout.write(JSON.stringify(message) + "\n");
}

function answer(id, result = {}) {
  if (id) send({ id, result });
}

function refuse(id, error) {
  if (id) send({ id, error });
}

function call(method, params) {
  const at = CALLS.indexOf(method);
  send(at < 0 ? { method, params } : { id: at + 1, method, params });
}

/** A number that is missing is a mistake, not 0. */
function midi(method, params) {
  for (const [name, n] of Object.entries(params)) {
    if (!Number.isFinite(n)) throw new Error(`${method}: ${name} is ${n}`);
    params[name] = Math.trunc(n);
  }
  call(method, params);
}

const camel = (name) => name.replace(/_(.)/g, (_, c) => c.toUpperCase());

/** The Push, as your add-on sees it. */
class Push {
  constructor(params, saved) {
    this.device = params.device || "Push 3";
    /** Colors for the screen, for example theme.select and theme.darkGray. */
    this.theme = {};
    for (const [name, [R, G, B, A]] of Object.entries(params.theme ?? {})) {
      this.theme[camel(name)] = { R, G, B, A };
    }
    /** What save got the last time, or null. */
    this.saved = saved;
    this._ops = params.supported_ops ?? [];
    this._maySave = true;
    this._pads = new Map(); // by note
    this._buttons = new Map(); // by controller
    this._pictures = 0;
  }

  /** Does the app draw this operation, for example "knob"? */
  supports(kind) {
    return this._ops.includes(kind);
  }

  /** col and row from the bottom left, 0 to 7. color: name or number of the palette, 0 is off.
   *  Only changes go out: set all pads for each picture if you like. */
  pad(col, row, color) {
    const good = (n) => Number.isInteger(n) && n >= 0 && n < 8;
    if (!good(col) || !good(row)) throw new Error(`no pad ${col}, ${row}`);
    this._set(this._pads, 36 + 8 * row + col, number(color));
  }

  /** button: name, for example "Play", or controller. Some buttons are white only: there color is how
   *  bright, 0 to 127. */
  button(button, color) {
    const all = own(BUTTONS, this.device) ?? BUTTONS["Push 3"];
    const cc = typeof button === "string" ? own(all, button) : button;
    if (!Number.isInteger(cc) || cc < 0 || cc > 127) {
      throw new Error(`${this.device} has no button ${JSON.stringify(button)}`);
    }
    this._set(this._buttons, cc, number(color));
  }

  /** Turns off all lights of this add-on. */
  dark() {
    this._each((lights, n) => this._set(lights, n, 0));
  }

  _each(what) {
    for (const lights of [this._pads, this._buttons]) {
      for (const n of [...lights.keys()].sort((a, b) => a - b)) what(lights, n);
    }
  }

  _set(lights, n, color) {
    const now = lights.get(n) ?? 0;
    lights.set(n, color);
    if (now !== color) this._light(lights, n);
  }

  _light(lights, n) {
    const color = lights.get(n);
    if (lights === this._pads) call("set_pad", { note: n, colour: color });
    else call("set_button", { cc: n, brightness: color });
  }

  _pictured() {
    this._pictures += 1;
    if (this._pictures < AGAIN) return;
    this._pictures = 0;
    this._each((lights, n) => this._light(lights, n));
  }

  // MIDI to other programs. Needs "needs_midi_out": true in manifest.json. Channels are 1 to 16

  note(ch, note, vel) {
    midi("send_note", { ch, note, vel });
  }

  noteOff(ch, note) {
    midi("note_off", { ch, note });
  }

  cc(ch, cc, val) {
    midi("send_cc", { ch, cc, val });
  }

  /** One of 24 for each quarter note. */
  clock() {
    call("send_clock");
  }

  start() {
    call("send_start");
  }

  /** Goes on where stop was: MIDI Continue. */
  resume() {
    call("send_continue");
  }

  stop() {
    call("send_stop");
  }

  /** Keeps one document, for this add-on and this Push: all that JSON.stringify takes. */
  save(doc) {
    JSON.stringify(doc, (name, v) => {
      if (typeof v === "number" && !Number.isFinite(v)) throw new Error(`save: ${name} is ${v}`);
      return v;
    });
    if (this._maySave) call("store_set", { doc: doc ?? null });
  }

  /** A line for the user, in the terminal. */
  log(text) {
    call("log", { message: String(text) });
  }
}

// ---- the loop

/** Null: from a newer app. */
function eventOf({ kind, data }) {
  const like = own(EVENTS, kind);
  if (!like) return null;
  const e = { kind };
  for (const [name, zero] of Object.entries(like)) e[name] = data?.[name] ?? zero;
  if (kind === "expression") e.what = data?.kind ?? ""; // "pressure", "slide" or "bend"
  if (kind === "external_midi") e.raw = Buffer.from(data?.raw ?? "", "base64");
  return e;
}

/**
 * Runs your add-on until the app closes it, then ends the program.
 *
 * addon has these functions, leave out what you do not need. Never two at the same time, and none is
 * async:
 *   start(push)        once, with push.saved there
 *   event(push, e)     e.kind is "pad", "button", "encoder", "touch", "expression" or "external_midi"
 *   draw(push, frame)  many times a second, frame is empty
 *   close(push)        last chance to save. The lights go off after it by themselves
 */
function run(addon) {
  // console.log must not write between the messages
  globalThis.console = new Console(process.stderr, process.stderr);
  process.stdout.on("error", () => {}); // the end of stdin comes too, and ends us in order

  const complained = new Map();
  let push = null;
  let init = null; // the message, while we wait for the document
  let before = []; // came in this time
  let over = false;

  // Node writes to a pipe later: only the last write knows when all is out
  const end = (code) => {
    over = true;
    process.stdout.write("", () => process.exit(code));
    setTimeout(() => process.exit(code), 1000); // the app does not read any more
  };

  // Node itself would drop what is not out yet, for example what you saved
  process.on("uncaughtException", (e) => {
    process.stderr.write(`${e?.stack ?? `Error: ${e}`}\n`);
    end(1);
  });

  const your = (name, ...args) => {
    const done = addon[name]?.(push, ...args);
    if (typeof done?.then === "function") {
      throw new Error(`${name} must not be async: nothing waits for it`);
    }
  };

  const close = (id) => {
    if (push) {
      your("close");
      push.dark();
    }
    answer(id);
    end(0);
  };

  const start = (message) => {
    const { id, params } = init;
    init = null;
    push = new Push(params ?? {}, message.result?.doc ?? null);
    if (message.error) {
      // a person can still repair the file: nothing is written over it
      push._maySave = false;
      push.log(`nothing is saved in this run: ${message.error}`);
    }
    try {
      your("start");
    } catch (e) {
      if (!(e instanceof Refused)) throw e;
      push.dark();
      refuse(id, e.message || "it does not start");
      end(0);
      return;
    }
    answer(id);
    const all = before;
    before = [];
    for (const one of all) hear(one);
  };

  const hear = (message) => {
    if (over) return;
    const { method, id, params } = message;
    if (init) {
      if (!method && id === 1) start(message);
      else before.push(message);
    } else if (!method) {
      const now = performance.now();
      if (push && message.error && CALLS[id - 1] && now - (complained.get(id) ?? -COMPLAIN) >= COMPLAIN) {
        complained.set(id, now);
        push.log(`${CALLS[id - 1]}: ${message.error}`);
      }
    } else if (method === "init" && !push) {
      init = message;
      call("store_get");
    } else if (method === "close") {
      close(id);
    } else if (method === "handle") {
      const e = push && eventOf(params ?? {});
      if (e) your("event", e);
    } else if (method === "draw" && push) {
      const frame = new Frame();
      your("draw", frame);
      push._pictured();
      if (id) {
        const ops = frame._ops.join(",");
        process.stdout.write(`{"id":${id},"result":{"ops":[${ops}],"failed":${frame._failed}}}\n`);
      }
    } else if (method === "init" || method === "draw") {
      refuse(id, "init must come first, and once");
    } else {
      refuse(id, `unknown method "${method}"`);
    }
  };

  const lines = readline.createInterface({ input: process.stdin, terminal: false, crlfDelay: Infinity });
  lines.on("line", (line) => {
    let message;
    try {
      message = JSON.parse(line);
    } catch {
      return; // not a message: the next one can be good
    }
    if (message !== null && typeof message === "object") hear(message);
  });
  lines.on("close", () => {
    if (!over) close(0);
  });
}

module.exports = { run, rgb, Refused, Frame, Push, COLORS, COLOR_NAMES, BUTTONS, NEUTRAL, ON, OFF, CONFIRM };
