# Phase 3: Protocol and Drawing Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Rust crate reads and writes the same messages as the Go app and draws the same pictures, without a Push and without starting an add-on.

**Architecture:** One new crate, `push-frame`, with no I/O and no hardware: JSON as Go reads it (`json.rs`), the display list (`frame.rs`), drawing with `push-draw` (`render.rs`), events (`event.rs`) and messages (`wire.rs`). The host (phase 4) uses it. The Rust helper for add-ons (phase 5) adds its side. The Go app is recorded once, and the recordings are the tests.

**Tech Stack:** Rust 1.92.0, `push-draw`. `png` in `screensim` and in the tests, `serde_json` only in the tests. Go only for the recording.

**Spec:** [2026-12-29-roadmap.md](2026-12-29-roadmap.md), phase 3. Go code at commit `5bb4be8` of `push-tethered-app`: `internal/module/frame.go`, `event.go`, `internal/renderframe/render.go`, `internal/host/procmod/protocol.go`, `proc.go`, `cmd/screensim`. If a document there says something else, the code is right.

**Needs:** pull request 2 of this repo (shared map) merged.

**Built on 2026-12-30.** The code differs from this plan in these points:
- The JSON reader is our own (`json.rs`), not `serde_json`. Go merges a name that comes twice, and accepts half a character and `1e400` in a field that nobody reads. `serde_json` refuses all of this.
- A type implements one trait, `Wire`, for both directions. There is no `Read` and no `Serialize`.
- `done`, `refused` and `stored` replace `answer`. `stored` puts the document on one line, because the files of the Go app have many. An answer without a result is `Ok(None)`.
- `render` has a time limit, and `Stats` counts what was left out (`late`). The host of phase 4 sets the limit.
- The crate has only the side of the host. The other side, for add-ons in Rust, comes in phase 5: read `init`, `handle` and `draw`, write a frame and calls.
- `styledtext` keeps `weight` on the wire, but it has no effect.
- Go gives other pixels on ARM than on Intel for some `envelope` pictures. We match Intel ([why](../tools/record/README.md)).

## Global Constraints

- The wire format does not change. This includes `brightness`, which is really a palette index.
- All 24 operations: `rect text styledtext border hline vline meter meterv arc padgrid knob knobfull knobarc fader envelope header statusbar breadcrumb kvrows list hlist botstrip touchheader image`.
- One bad operation costs that operation only. An unknown one is skipped and counted in `unknown`, a damaged one in `failed`.
- Text on the screen is ASCII. `U+2026` becomes `.`, each other character outside `0x20` to `0x7E` becomes `?`.
- `#![forbid(unsafe_code)]`. No widget is copied from `push-draw`: a fault there is fixed there, with a pull request.
- Recordings are never edited. A wanted difference is written in the test that reads the recording, with its reason.
- `push-tethered-app` is only read. The recorder runs in a temporary clone.
- No commit without the owner's word.

## Known differences from the Go app

| What | Go | Rust | Why |
|---|---|---|---|
| `styledtext` | Helvetica Neue, or another font if it is missing | Bitmap font. Scale = size / 13, rounded, 1 to 12. The weight has no effect | Decided in the roadmap. The Go picture differs between computers |
| `Icon` in a row of `list` and `hlist` | A Go picture as JSON | Not shown | No add-on uses it |
| `Group` or `Scroll` below 0 | The app ends | Drawn, or left out | A fault in Go: one add-on could end the app |
| `envelope` with more than 10000 points | Drawn, slowly | Counts as damaged | One could block the screen for seconds. The screen has 960 columns |
| The same list twice in one object | Old parts can shine through | The last one counts | No add-on sends this |
| Lists deeper than 200 levels | Up to 10000 | Damaged line | Protects our stack. No add-on sends this |
| Words of an error in a message | Go's own | Ours | Add-ons only log them. `unknown method "x"` is the same |
| Numbers outside 32 bits | 64 bits | Cut to the largest or smallest 32-bit number | Far outside the screen in both cases |

More differences go into this table only with a reason, and only if the owner agrees.

## Review Focus

1. A Node add-on cuts a text in the middle of an emoji, so the JSON has half a character (`\ud83d`). Go shows `?`. `serde_json` refuses the whole line. (Task 2)
2. An add-on writes `label` where Go's field is `Label`, or `X` for `x`. Go accepts both. (Task 2)
3. One operation has the number `1e400`. Only this operation is lost, not the picture. (Task 2, 4)
4. A radius, scale or width of two billion. No panic and no hang. (Task 4)
5. A line is longer than 4 MiB, empty, or ends in `\r\n`. The reader says "too long", skips it, or reads it. It never grows without a limit. (Task 5)

## Files

```
tools/record/main.go, README.md        the Go recorder, and how to run it
crates/push-frame/tests/rec/*.txt      what the Go app did
crates/push-frame/tests/recorded.rs    replays it
crates/push-frame/src/json.rs          JSON by Go's rules
crates/push-frame/src/frame.rs         Op, Frame, the parameters of the 24 operations
crates/push-frame/src/render.rs        a frame to a canvas
crates/push-frame/src/event.rs         events for add-ons
crates/push-frame/src/wire.rs          messages and the line reader
crates/push-frame/src/scenes.rs        the test pictures
apps/screensim/src/main.rs             test pictures as PNG
```

---

### Task 1: Record the Go app

**Files:** Create `tools/record/main.go`, `tools/record/README.md`, `crates/push-frame/tests/rec/{ops,scenes,addons,messages}.txt`.

**Interfaces:**
- Produces: one JSON array a line. `["op", NAME, KIND, PARAMS, UNKNOWN, FAILED, HASH]`, `["scene", NAME, OPS, HASH]`, `["addon", NAME, STEP, OPS, HASH]`, `["to_child", NAME, LINE]`, `["from_child", LINE, CALLS, ANSWER]`. `LINE` is the exact text. `HASH` is FNV-1a, 64 bits, 16 hex digits, over R, G, B, A of all pixels, as in `crates/compare` of `push-forward`. Each picture starts as 960 x 160, black, not transparent.

The recorder needs Go's internal packages, so it runs as `cmd/record` in a clone at `5bb4be8`. Its source stays here, because the Go app will go away.

- [x] **Step 1:** Record `ops.txt`: for each of the 24 kinds, chosen cases (all fields, no fields, `null`, wrong type, other case of the keys, half a character, off the screen) and 100 random ones with a fixed seed. For `styledtext` the hash is empty.
- [x] **Step 2:** Record `scenes.txt`: the 11 frame scenes of `cmd/screensim`.
- [x] **Step 3:** Record `addons.txt`: `hello-py`, `hello-js`, `pta-module-bcaseq`, `pta-module-gridseq`, `pta-module-knobs` and `pta-module-arrangement`, each started by the real `procmod`, with a fixed list of presses and turns, and a picture after each step. A picture that changes with the time is left out, and the README names it.
- [x] **Step 4:** Record `messages.txt`: each message to an add-on, and for each line from an add-on the calls that the host gets and the answer. Include damaged lines, an unknown method and missing parameters.
- [x] **Step 5:** Run the recorder twice.
Expected: `diff -r` shows nothing.
- [x] **Step 6: Commit** (with the owner's word) `Record what the Go app draws and sends`

### Task 2: JSON as Go reads it

**Files:** Create `crates/push-frame/{Cargo.toml,src/lib.rs,src/json.rs}`. Modify `Cargo.toml`.

**Interfaces:**
- Produces: `pub fn parse(raw: &str) -> Result<Value, Bad>`, `pub trait Read: Default { fn read(v: &Value) -> Result<Self, Bad>; }` for `i32 u8 f64 bool String Rgba Vec<T>`, and the macro `wire_struct!`, which makes a struct with `Read` and `Serialize` from fields and their names on the wire.

Rules: names match without regard to case, the last one wins, an unknown name is ignored, a missing one and `null` are zero, a whole number refuses `1.0` and `1e2`, `u8` refuses 256. Half a character (`\ud800` to `\udfff` without its other half) becomes `U+FFFD` before the text is parsed.

- [x] **Step 1: Write the failing tests** (`P` is `{ x: i32 = "x", label: String = "Label", c: Rgba = "c" }`):

```rust
#[test]
fn names_in_any_case_and_the_last_wins() {
    assert_eq!(p(r#"{"X":1,"label":"a"}"#).unwrap(), P { x: 1, label: "a".into(), ..P::default() });
    assert_eq!(p(r#"{"x":1,"X":2}"#).unwrap().x, 2);
}

#[test]
fn missing_null_and_unknown() {
    assert_eq!(p(r#"{"x":null,"new":[1]}"#).unwrap(), P::default());
}

#[test]
fn whole_numbers_only() {
    for bad in [r#"{"x":1.0}"#, r#"{"x":1e2}"#, r#"{"x":"1"}"#, r#"{"c":{"R":256}}"#, r#"{"x":1e400}"#] {
        assert!(p(bad).is_err(), "{bad}");
    }
    assert_eq!(p(r#"{"x":9000000000}"#).unwrap().x, i32::MAX);
}

#[test]
fn half_an_emoji_is_one_unknown_character() {
    assert_eq!(p(r#"{"Label":"a\ud83d"}"#).unwrap().label, "a\u{fffd}");
    assert_eq!(p(r#"{"Label":"\ud83d\ude00"}"#).unwrap().label, "\u{1f600}");
    assert_eq!(p(r#"{"Label":"\\ud83d"}"#).unwrap().label, "\\ud83d");
}
```

- [x] **Step 2:** Run `cargo test -p push-frame json`. Expected: FAIL, `json` is missing.
- [x] **Step 3:** Implement `json.rs` with the interface above.
- [x] **Step 4:** Run it again. Expected: PASS.
- [x] **Step 5: Commit** `Read JSON by the rules of the Go app`

### Task 3: The frame

**Files:** Create `crates/push-frame/src/frame.rs`.

**Interfaces:**
- Consumes: `wire_struct!`, `Read`.
- Produces: `Op { kind: String, params: Box<RawValue> }`; `Frame` with `new()`, `ops() -> &[Op]`, `push(Op)`, `image_ref(usize) -> Option<&Canvas>` and one method for each of the 24 kinds, with the names and the order of arguments of `module.Frame` in snake case (`rect(x, y, w, h, c)`, `kv_rows(..)`, `bot_strip(..)`); `KINDS: [&str; 24]`, sorted, for `supported_ops`; the parameter structs (`RectParams` to `ImageParams`) and owned `KvRow`, `ListRow`, `ListView`, `HListView`, `Knob`, `SoftButton`, `HeaderCol` with Go's field names.

- [x] **Step 1: Write the failing tests** in `tests/recorded.rs`: `scene_json_is_the_same` builds the 11 scenes and compares each operation with `scenes.txt` as `serde_json::Value`. `kinds_are_the_recorded_ones` compares `KINDS` with the `supported_ops` in `messages.txt`.
- [x] **Step 2:** Run `cargo test -p push-frame --test recorded`. Expected: FAIL, `Frame` is missing.
- [x] **Step 3:** Implement `frame.rs`. Put the scenes in `crates/push-frame/src/scenes.rs` as `pub fn scenes() -> [(&'static str, fn(&mut Frame)); 11]`, because `screensim` shows the same ones.
- [x] **Step 4:** Run it again. Expected: PASS.
- [x] **Step 5: Commit** `Port the display list`

### Task 4: Drawing

**Files:** Create `crates/push-frame/src/render.rs`.

**Interfaces:**
- Consumes: `Frame`, the parameter structs, `push_draw::widgets`, `push_draw::knobs`, `push_draw::text`.
- Produces: `render(f: &Frame, c: &mut Canvas, t: &Theme) -> Stats`, `Stats { unknown: usize, failed: usize }`.

A color of an operation itself that is all zero means white. A zero color inside `Knob`, `SoftButton`, `HeaderCol` and the rows goes to `push-draw` as it is, because the widgets have their own meaning for it. `scale` of 0 or less is 1. A cell that a short row of `padgrid` does not have is white. `image` copies the pixels and does not mix them. If its `ref` is unknown, it counts as failed.

- [x] **Step 1: Write the failing tests:** `ops_draw_the_same`, `scenes_draw_the_same` and `addons_draw_the_same` replay the recordings and compare hash, `unknown` and `failed`. A difference writes the picture to `target/compare/NAME.png` and names the case. In addition:

```rust
#[test]
fn styled_text_is_the_bitmap_font() {
    for (size, scale) in [(0.0, 1), (9.0, 1), (16.0, 1), (20.0, 2), (39.0, 3), (1e9, 12)] {
        assert_eq!(drawn(|f| f.styled_text(4, 60, "Aa", RED, 1, size)), drawn(|f| f.text_scaled(4, 60, "Aa", RED, scale)));
    }
}

#[test]
fn huge_numbers_do_not_hang() {
    // each kind, each number field at i32::MAX, i32::MIN and 1e308
    let start = Instant::now();
    for op in extremes() { render_one(&op); }
    assert!(start.elapsed() < Duration::from_secs(20));
}

#[test]
fn one_bad_op_costs_one_op() {
    let s = render_ops(r#"[{"kind":"rect","params":{"x":1e400}},{"kind":"new","params":{}},{"kind":"rect","params":{"w":5,"h":5}}]"#);
    assert_eq!((s.stats.failed, s.stats.unknown, s.canvas.get(2, 2)), (1, 1, WHITE));
}
```

- [x] **Step 2:** Run `cargo test -p push-frame`. Expected: FAIL, `render` is missing.
- [x] **Step 3:** Implement `render.rs`: one `match` on the kind.
- [x] **Step 4:** Run it again. Expected: PASS. If a hash differs, look at the picture and find the cause. Fix it here or in `push-draw`. Do not add it to the table of differences to make the test pass.
- [x] **Step 5: Commit** `Draw the display list with push-draw`

### Task 5: Events and messages

**Files:** Create `crates/push-frame/src/event.rs`, `crates/push-frame/src/wire.rs`.

**Interfaces:**
- Produces: `Event` (`Pad`, `Button`, `Encoder`, `Touch`, `Expression`, `ExternalMidi`) with `kind() -> &'static str` and `Serialize`. This is what add-ons see. `push_tether::Event` stays the hardware side, and phase 4 joins them.
- `wire::init(id, device, &Theme)`, `handle(&Event)`, `draw(id)`, `close(id)`, `answer(id, Result<Value, String>)`, each `-> String`, one line with `\n`.
- `wire::parse(line: &str) -> Result<FromChild, Bad>`, `FromChild::{Answer { id, result: Result<Option<Box<RawValue>>, String> }, Call { id, call: Result<Call, String> }}`.
- `Call::{SetPad, SetButton, SendCc, SendNote, NoteOff, SendClock, SendStart, SendContinue, SendStop, Log, StoreGet, StoreSet}` with the fields of `protocol.go`. `wire::picture(&RawValue) -> Result<(Frame, i32), Bad>` reads the answer to `draw`.
- `Lines::new(impl Read)`, `next() -> Option<Result<String, LineError>>`, `LineError::{TooLong, Io}`. The limit is 4 MiB. After `TooLong` the reader ends, as in Go: phase 4 then stops the add-on and says why.

- [x] **Step 1: Write the failing tests:** `lines_to_the_child_are_the_same` (as `Value`, against `messages.txt`), `lines_from_the_child_mean_the_same` (calls and answers). For `Lines`: `a\r\n\nb` gives `a`, `b`; the last line needs no line end; bytes that are not UTF-8 become `U+FFFD`; exactly at the limit is read, one byte more is `TooLong`, and the buffer never holds more than the limit and one block.
- [x] **Step 2:** Run `cargo test -p push-frame`. Expected: FAIL, `wire` is missing.
- [x] **Step 3:** Implement both files.
- [x] **Step 4:** Run it again. Expected: PASS.
- [x] **Step 5: Commit** `Port the events and messages for add-ons`

### Task 6: `screensim`

**Files:** Create `apps/screensim/{Cargo.toml,src/main.rs}`. Modify `Cargo.toml`, `README.md`, `CLAUDE.md`, the roadmap.

**Interfaces:**
- Consumes: `scenes()`, `render`, `push_draw::{encode, decode}`.
- Produces: `screensim -scene NAME -out FILE [-raw] [-grid]`, `-list-scenes`, and new `-ops FILE`, which draws a saved answer to `draw`. Without `-raw` the picture goes through the color format of the panel. The pictures of the built-in modules (`-scene monitor` and more) come in phase 6 with the modules.

The three Go scenes that draw without a frame (`meter-arc`, `grid-splits`, `meterv`) are not ported: `meter`, `arc` and `meterv` are in `ops.txt`.

- [x] **Step 1: Write the failing test** `every_scene_makes_a_picture`: for each name, the PNG is 960 x 160 and has more than one color. An unknown name ends with an error that lists the names.
- [x] **Step 2:** Run `cargo test -p screensim`. Expected: FAIL.
- [x] **Step 3:** Implement it.
- [x] **Step 4:** Run `cargo test` and `cargo clippy --all-targets -- -D warnings`, for macOS and for `x86_64-pc-windows-msvc`. Expected: PASS, no warnings.
- [x] **Step 5:** Show the owner the scenes `kitchen-sink`, `controls` and `fonts`, Go and Rust next to each other.
- [x] **Step 6: Commit** `Add screensim`

## Done when

All recordings pass, the table above lists every wanted difference, and the build on GitHub passes on Linux x86-64, Linux ARM and Windows. No check on a Push is needed: nothing here reaches the hardware before phase 4.
