# Phase 5: Helpers and Examples Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Write an add-on in Python, Node, Go or Rust without writing the messages by hand. The same add-on in the four languages draws the same picture and answers the same presses.

**Architecture:** Each helper owns stdin and stdout and calls four functions of the add-on: `start`, `event`, `draw`, `close`. Rust gets the crate `push-addon`, built on `push-frame`. Python and Node get one file to copy, Go a small module, all three without other packages. One test starts add-ons in all four languages, sends them the same lines, and compares the answers.

**Tech Stack:** Rust 1.92.0. Python 3.9 or newer (macOS has 3.9.6), Node 18 or newer, Go 1.22 or newer. Standard libraries only.

**Spec:** [2026-12-29-roadmap.md](2026-12-29-roadmap.md), phase 5. The messages: `crates/push-frame/src/{wire,event,frame}.rs`. If a document says something else, that code is right.

**Needs:** phase 4 merged (done). A Push 3 or a Push 2 for Task 7.

**Built on 2026-12-31**, Task 1 to 6. The code differs from this plan in these points:
- Play lights up white, not green. On Push 3 it is a white button, and a color number there is only how bright.
- Go: `Addon` is a struct with four functions, not four interfaces. With interfaces, a function with a wrong argument would never be called, and nothing would say so.
- In Python, Node and Go, the kind of an `expression` is `what`. `kind` is taken.
- Calls of a helper always have the same id for the same method. So the helper knows which call was refused, without a list that grows.
- The GitHub build uses the oldest versions: Python 3.9, Node 18, Go 1.22.
- After the review: Node writes all that you said before a crash ends it, and refuses `async` functions. Programs that a Python add-on starts cannot read the app's messages. Fractions are cut in all numbers that must be whole, also in MIDI. The guide shows the parts of each operation.
- An add-on with `exec_platforms` needs a command for each system there: `exec` counts for nothing then, as in the Go app.

## Decisions for the owner

1. **Existing add-ons stay as they are.** `gridseq`, `bcaseq`, `knobs-js`, `arrangement` and the old `hello-py` and `hello-js` do not get a helper in this phase. They prove that add-ons without a helper run.
2. **The saved document is there before `start`.** The helper asks the app for it first. So no language needs code that waits for an answer. If the app cannot read the document, the add-on starts without it, and `save` does nothing in this run. Otherwise the add-on would write over a file that a person can still repair.
3. **The helper remembers the lights.** An add-on can set all pads for every picture: only changes go out. Every 30th picture sends all lights again, because `bcaseq` found that a Push can lose some. At the end, the helper turns off what it lit.
4. **A fault ends the add-on.** An exception in your code is not caught. The app shows the reason on the Push and turns off the lights (phase 4).
5. **Nothing is published yet.** The repo is private, so other people cannot load the Go module or the Rust crate. Python and Node only need their file. No package goes to PyPI, npm or crates.io, and no tag is made. We look at this again in phase 9.

## Global Constraints

- The messages do not change. All of them stay in `push-frame`; a recording is never edited.
- Existing add-ons run unchanged.
- stdout is only for messages. Python: `print` goes to stderr. Node: `console.log` goes to stderr. Go: `os.Stdout` becomes stderr after the helper took it. Rust cannot do this: the guide says to use `eprintln!`.
- Each message is one `\n` line, ASCII or UTF-8, written at once. On Windows too: Python uses `sys.stdin.buffer` and `sys.stdout.buffer`.
- An operation with a number that JSON does not have (NaN, infinite) is left out and counted in `failed`, as in `Frame`.
- Your functions run one after the other, never two at the same time. MIDI, `log` and lights can come from another thread too (Rust: MIDI and `log` through `push.midi()`).
- Text for the screen is ASCII. A light takes a number of the palette, the screen takes a color with R, G, B, A.
- `image` is not in the helpers: it cannot go over a pipe.
- No test opens the real settings folder, a MIDI port, port 7704 or `/tmp/push-hack.sock`.
- Comments in code: `caveman` skill. Documents: `simple-english` skill.

## What every helper has

Names are for Python. Node uses `camelCase`, Go `CamelCase`, Rust `snake_case`.

| Part | What it does |
|---|---|
| `run(addon)` | Reads until `close` or the end of stdin, then returns. The end of stdin also calls `close` |
| `addon.start(push)` | Once, before the app gets the answer to `init`. An error text from it refuses the start |
| `addon.event(push, e)` | `e.kind` is `pad`, `button`, `encoder`, `touch`, `expression` or `external_midi`. The fields are those of the message; `raw` of `external_midi` is bytes, not base64 |
| `addon.draw(push, frame)` | Fills an empty frame |
| `addon.close(push)` | Last chance to save. After it: lights off, then the answer |
| `push.device`, `push.theme`, `push.saved` | `"Push 2"` or `"Push 3"`; colors by name; document or nothing |
| `push.supports(kind)` | From `supported_ops` |
| `push.pad(col, row, color)`, `push.button(name_or_cc, color)`, `push.dark()` | Lights. `col` and `row` from the bottom left, 0 to 7. `color`: name or number of the palette. An unknown name is an error, and so is a button that this Push does not have |
| `push.note(ch, note, vel)`, `note_off(ch, note)`, `cc(ch, cc, val)`, `clock()`, `start()`, `resume()`, `stop()` | MIDI. A refusal by the app is logged, once in 5 seconds at most for each method |
| `push.save(doc)`, `push.log(text)` | |
| `rgb(name_or_number)` | A color of the palette for the screen |
| `frame.rect(...)` and 22 more | One for each operation. Names and order of the arguments as in `push_frame::Frame` |

All functions are optional. An add-on without `draw` shows an empty picture.

## Files

- `crates/push-frame/src/{wire,event}.rs`: the add-on's side of the messages.
- `crates/push-addon/`: `src/lib.rs` (trait, `Push`, `run`), `src/bin/probe.rs`, `tests/tables.rs`, `tests/four.rs`, `tests/script.txt`, `tests/probes/{probe.py,probe.js,go/main.go}`.
- `helpers/python/pushforward.py`, `helpers/node/pushforward.js`, `helpers/go/{go.mod,pushforward.go,frame.go,tables.go}`.
- `examples/example-{python,node,go,rust}/` with `manifest.json`, `examples/build.sh`.
- `docs/add-ons.md` (guide), `docs/protocol.md` (all messages, for other languages).

## Review Focus

- The app closes the pipe while the add-on writes, for example from a clock thread. Expected: it ends quietly within 2 seconds, without a long error text.
- A press comes before the saved document has arrived. Expected: `start` runs first, then the press is handled, in order.
- A line of 1 MB (many list rows) or a line that ends in `\r\n`. Expected: read as a whole, and no line is lost.
- Text that is not ASCII in the saved document, on Windows with another code page. Expected: the same text after a restart.
- Node: much output directly before `close`. Expected: all of it arrives before the program ends.

---

### Task 1: The add-on's side of the messages

**Files:** Modify `crates/push-frame/src/{wire,event,lib}.rs`.

**Interfaces:**
- Produces, in `wire`:
  - `enum ToChild { Init { id: i64, device: String, theme: Theme, ops: Vec<String> }, Handle(Event), Draw { id: i64 }, Close { id: i64 }, Answer { id: i64, result: Result<Option<String>, String> }, Unknown { id: i64, method: String } }`
  - `fn heard(line: &str) -> Result<ToChild, Bad>`
  - `fn call(id: i64, call: &Call) -> String`: `id` 0 leaves it out
  - `fn drawn(id: i64, f: &Frame) -> String`
  - `fn document(result: Option<&str>) -> Result<Option<String>, Bad>`: the `doc` of an answer to `store_get`

- [x] **Step 1: Write the failing tests:** `hears_what_we_send` (each `to_child` line of `messages.txt`: `heard`, then written again with `init`, `handle`, `draw` or `close`, is `json::same`), `calls_come_back` (each `Call`: `parse(call(7, &c))` gives `c`, with id 7), `lights_and_log_have_no_id`, `a_picture_comes_back` (each scene of `SCENES` without `image`: `picture` of the result in `drawn` has the same ops), `midi_is_bytes_again` (0 to 5 bytes, and `"+A=="` is `[0xF8]`), `bad_base64_is_bad`.
- [x] **Step 2:** `cargo test -p push-frame`. Expected: does not compile.
- [x] **Step 3:** Write the functions. `Theme` starts as `Theme::DEFAULT`, so a missing color keeps its default.
- [x] **Step 4:** `cargo test -p push-frame`. Expected: all pass.
- [x] **Step 5: Commit** `push-frame: the side of the add-on`

### Task 2: Crate `push-addon`

**Files:** Create `crates/push-addon/{Cargo.toml,src/lib.rs}`. Modify `Cargo.toml` (member).

**Interfaces:**
- Consumes: Task 1.
- Produces (phase 6 uses the same trait for the built-in modules, without a pipe):

```rust
pub trait Addon {
    fn start(&mut self, push: &mut Push) -> Result<(), String> { Ok(()) }
    fn event(&mut self, push: &mut Push, event: &Event) {}
    fn draw(&mut self, push: &mut Push, frame: &mut Frame) {}
    fn close(&mut self, push: &mut Push) {}
}

/// Where calls go: a pipe here, the host itself for a built-in module. Never waits.
pub type Out = Arc<dyn Fn(Call) + Send + Sync>;

impl Push {
    pub fn new(device: Model, theme: Theme, ops: Vec<String>, saved: Option<String>, out: Out) -> Push;
    pub fn midi(&self) -> Midi; // Clone + Send: MIDI and log from another thread
}

pub fn run(addon: impl Addon) -> io::Result<()>;
pub fn run_on(from: impl Read, to: impl Write + Send + 'static, addon: impl Addon) -> io::Result<()>;
```

  It exports `Event`, `Expression`, `Frame` and its parts, `Rgba`, `Theme`, `palette`, `Model`. `saved` and `save` are JSON text: the add-on picks its own JSON crate. A color is `u8` or `&str` (`trait IntoColor`), a button `u8` or `&str` (`trait IntoButton`). A wrong name panics with `no color "x"` or `Push 2 has no button "x"`.

- [x] **Step 1: Write the failing tests** with `run_on` and made-up pipes: `asks_for_the_document_before_start`, `a_press_before_the_document_waits` (order: start, press), `a_refused_document_is_not_written_over` (`save` sends nothing, one log line), `only_changes_go_out`, `the_30th_picture_sends_all_lights`, `close_turns_off_what_was_lit` (before the answer, nothing else), `the_end_of_stdin_closes_too`, `a_start_can_refuse`, `an_unknown_method_gets_an_error`, `a_refused_note_is_logged_once_in_5_seconds`, `a_pipe_that_is_gone_ends_it` (returns `Ok` within 2 s, also with a thread that sends clock).
- [x] **Step 2:** `cargo test -p push-addon`. Expected: does not compile.
- [x] **Step 3:** Write `lib.rs`. One lock around the writer; each line is one `write_all` and a `flush`.
- [x] **Step 4:** `cargo test -p push-addon`. Expected: all pass.
- [x] **Step 5: Commit** `push-addon: write an add-on in Rust`

### Task 3: One source for colors and controls

Python, Node and Go need the 128 colors, their names, and the names of the buttons of both Pushes. They must not be typed by hand.

**Files:** Create `crates/push-addon/tests/tables.rs`. It writes a part between the lines `BEGIN TABLES` and `END TABLES` in `pushforward.py` and `pushforward.js`, and the whole of `tables.go`.

**Interfaces:**
- Produces: `COLORS` (128 numbers `0xRRGGBB`), `COLOR_NAMES` (name to number), `BUTTONS` (`"Push 2"` and `"Push 3"`, each name to controller number, from `Model::lights` and `Model::control`).

- [x] **Step 1: Write the test** `tables_are_fresh`: makes the text from `push_draw::palette` and `push_map::Model` and compares it with the files. With `WRITE=1` it writes them. If they differ, the message says `run WRITE=1 cargo test -p push-addon --test tables`.
- [x] **Step 2:** Run it. Expected: fails, the files do not exist.
- [x] **Step 3:** Make the three files with the marks, then `WRITE=1`. Compare `COLORS` with the old `palette.json` once: 128 of 128 the same.
- [x] **Step 4:** Run it without `WRITE`. Expected: passes.
- [x] **Step 5: Commit** `Tables of colors and buttons for the helpers`

### Task 4: Python, Node and Go, compared with Rust

**Files:** Create the three helpers, the four probes, `tests/four.rs`, `tests/script.txt`.

**Interfaces:**
- Consumes: Tasks 2 and 3, the table "What every helper has".
- Produces: `fn answers(command: &[OsString], script: &str) -> Vec<String>` in `tests/four.rs`. It plays the script as the app does, answers the calls of the add-on, and collects its lines.

A probe is an add-on that uses everything: each picture draws the next one of the 23 operations with all arguments. Each kind of event makes calls: lights by name and by number, every MIDI call, `log` with the fields of the event, `save`. It has the same name and does the same in each language.

- [x] **Step 1: Write `script.txt` and the probe in Rust.** The script has: `init`, an answer with a saved document that has `"\u00fc"` in it, each kind of event, 30 pictures, a refused note, an unknown method, a line that is no JSON, a line with `\r\n`, `close`. Keep the answers of the Rust probe in the test as the measure, and look at them once by hand.
- [x] **Step 2: Write the failing test** `all_four_say_the_same`: as many lines, in the same order, each `json::same`. The message names the language and the first line that differs. Also `print_does_no_harm` (Python, Node, Go: one `print` in `start`), `a_long_line_is_read` (1 MB), `much_output_before_close_arrives` (5,000 log lines), `a_pipe_that_is_gone_ends_it` (all four, within 2 s), `not_a_number_is_left_out`.
- [x] **Step 3:** A missing `python3`, `node` or `go` fails the test and is named. `WITHOUT=go,node` leaves languages out and prints that. Nothing is left out silently. The probes of the languages run at the same time.
- [x] **Step 4:** Run. Expected: fails for Python, Node and Go.
- [x] **Step 5:** Write `pushforward.py`, then `pushforward.js`, then the Go module. Node ends with `process.exit` only in the callback of its last write. Go: package `pushforward`, module `github.com/federico-pepe/push-forward-tethered/helpers/go`, one interface for each optional function.
- [x] **Step 6:** Run. Expected: all pass, 20 times. Also with `/usr/bin/python3` (3.9.6). `go vet ./...` and `gofmt -l .` say nothing.
- [x] **Step 7: Commit** `Helpers for Python, Node and Go`

### Task 5: The four examples

**Files:** Create `examples/example-*`, `examples/build.sh`. Modify `Cargo.toml` (member `examples/example-rust`), `.gitignore` (`examples/*/bin/`), `tests/four.rs`.

The example, the same in each language and less than 100 lines without comments:
- 8 knobs above, one for each encoder, 0 to 100, each in its own color. Turning one selects it.
- A pressed pad lights up in the color of the selected knob, and goes off when released. The screen says which pad.
- Play lights green and changes between on and off.
- The values of the knobs are saved at the end and are back at the next start.
- It needs no MIDI port, so it also starts on Windows without loopMIDI.

Ids: `example-python`, `example-node`, `example-go`, `example-rust`. Python and Node carry a copy of the helper file, because an installed add-on is one folder.

- [x] **Step 1: Write the failing tests:** `the_four_examples_are_the_same` (a script with presses, turns past both ends, Play, a restart with the saved document; for each picture also the same pixels with `render`), `copies_of_the_helpers_are_fresh` (byte for byte, `WRITE=1` copies).
- [x] **Step 2:** Run. Expected: fails, no examples.
- [x] **Step 3:** Write the examples. `sh examples/build.sh` builds Go and Rust for this system into `bin/OS-ARCH/`, the path in `exec_platforms`.
- [x] **Step 4:** Run. Expected: all pass. Then run the four through the real host: `ADDONS=... cargo test -p push-host --test host -- --ignored --nocapture`. Expected: each closes without force.
- [x] **Step 5: Commit** `One example add-on in four languages`

### Task 6: Guides, build, review

**Files:** Create `docs/add-ons.md`, `docs/protocol.md`. Modify `README.md`, `CLAUDE.md`, `.github/workflows/build.yml`.

- [x] **Step 1:** `docs/add-ons.md`: start with the example of your language, `manifest.json`, the table of the helper, each operation with its arguments, colors, lights, MIDI, saving, how to try it (`install`, `run`, and `screensim` without a Push), mistakes that are easy to make. For Go and Rust, say that the repo is private for now.
- [x] **Step 2:** `docs/protocol.md`: every message both ways, limits (10 s to start, 2 s to close, 4 MiB a line), for people who use another language. Each JSON example in it is read by a test (`the_examples_in_the_document_are_right`).
- [x] **Step 3:** The GitHub build must have Python, Node and Go on all its systems. If an image lacks one, add the pinned setup action. No `WITHOUT` there.
- [x] **Step 4:** `cargo fmt --check`, clippy with `-D warnings` for macOS and Windows, all tests.
- [x] **Step 5:** One review of the whole branch by a fresh reviewer, with the Review Focus. Fix what is real, each with a test that failed first.
- [x] **Step 6: Commit** `Guides for authors of add-ons`

### Task 7: On a Push, with the owner

- [x] **Step 1:** macOS, Push 3 or Push 2: install and run the four examples. Look: same picture in all four, knobs turn, pads light in the color of the knob, Play lights green, dark after Ctrl-C.
- [x] **Step 2:** Turn a knob, Ctrl-C, start again. Look: the value is back.
- [x] **Step 3:** GitHub build (Linux x86, Linux ARM, Windows), when the owner says so. All pass on 2026-12-31.
- [x] **Step 4:** Write the results into `docs/hardware-results.md`, and mark phase 5 in the roadmap as done. Linux and Windows with a Push wait for phase 8, as in phase 4.

**Done when:** the four examples draw the same picture and answer the same presses, in the test and on a Push.
