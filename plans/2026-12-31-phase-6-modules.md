# Phase 6: Built-in Modules Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** The app has the modules of the Go app without an install: `monitor`, `thru`, `beatcount`, `seq`, `remap`, `padpointer` and `ui-demo`.

**Architecture:** One new crate, `push-modules`. Each module is an `Addon` of `push-addon`, as any add-on in Rust. The app starts itself a second time to run one: `push-forward-tethered module monitor`. The host then treats this process as an add-on: same messages, same limits, same way out. There is no second way to run code in the host.

**Tech Stack:** Rust 1.92.0. No new dependency in the app. Go only for the recording.

**Spec:** [2026-12-29-roadmap.md](2026-12-29-roadmap.md), phase 6, and the sources in `push-tethered-app/modules/` at `5bb4be8`. This plan lists each wanted difference from them.

**Built on 2026-12-31**, Task 1 to 7. The code differs from this plan in these points:
- `remap` keeps the whole rule for each control that is down, not only channel and note. So the release always fits to its press, also for a CC.
- `seq` shows a MIDI error for 5 seconds. It cannot know when the port works again.
- `-page` of `screensim` goes with `-module`. The simulator uses the modules directly, without a process.
- The Go tests are not copied one by one. The recording has their cases, and more: 1013 steps, each with picture, lights and MIDI. New tests are for the differences.

**Needs:** phase 5 merged. A Push 3 and a Push 2 for Task 8.

## Decisions for the owner

1. **Each module is a process of its own.** In the Go app the modules ran inside the app. There, a module that hangs or crashes took the app with it. Now the app ends it after a crash, says why on the Push, and turns off the lights (phase 4). The cost is one more small process while a module runs.
2. **`ui-text-demo` is not ported, and `ui-demo` loses its page "helvetica".** Both were there to tune Helvetica Neue. We draw all text in the bitmap font since phase 3, so face, weight and exact size do nothing. The page "fonts" stays and shows the sizes that exist. So there are seven modules, not the eight of the roadmap.
3. **The names of the modules are reserved.** An add-on with the id `monitor` cannot be installed. If such a folder is there already, `add-ons` lists it as not usable. The Go app had the same rule.
4. **`run` without a name does not change.** It starts an add-on only if exactly one is installed. Else it shows the list, now with the built-in modules in it. The Go app started its first module.
5. **Faults of the Go modules are fixed, not copied.** The table that follows lists them.
6. **An add-on can hear that a call was refused.** The trait gets one new function, `refused`. `thru`, `seq` and `remap` use it to show a MIDI error on the screen, as before. The helpers for Python, Node and Go do not get it in this phase.

## Differences from the Go modules

| Module | Go app | Here | Why |
|---|---|---|---|
| all | Title `pushapp - monitor` | Title `monitor` | The app has another name |
| `thru`, `remap`, `seq` | Counted a note as sent when the call returned | Counted when it goes to the app. A refusal adds to the errors | Calls do not wait for an answer |
| `seq` | A step that you turn off while it sounds never got its note-off | We turn off what we turned on | The note hung |
| `seq`, `beatcount` | After MIDI Start, every step came one clock too early | The first clock after Start is position 0 | MIDI says so. At 120 BPM the fault is 21 ms |
| `seq` | A new tempo made the playhead jump | The playhead stays where it is | Known fault, named in the Go source |
| `seq` | After a stop, the pads of the playhead stayed lit | They go dark | The screen showed no playhead |
| `seq` | Play was dark at the start, although the sequencer ran | Play is lit while it runs | The light was wrong |
| `seq` | Play was red (127) | Play is white (120) | One white for all lights that are on |
| `seq` | When the outside clock ended, the pattern began again at step 1 | It goes on with the next step | The beat goes on without a jump |
| `remap` | At the end, note-offs went to channel 1, also for a rule with another channel | Each note-off goes to the channel and note of its note-on | The note hung |
| `remap` | If you held a pad and then pressed REMAP, its release was lost | The release ends the note, in each state | The note hung |
| `remap` | A new rule for a pad began with the MPE channel of this press, 2 to 16 | It begins with channel 1 | The channel changes with each press |
| `remap` | A new rule for encoder 1 began with CC 71 | It begins with CC 1, as without a rule | To save without a change must change nothing |
| `remap` | More rules than lines: the others were not visible | The last line says how many more there are | |
| `remap` | A button held while you pressed REMAP never sent its 0 | It does | The same fault as with a pad |
| `remap` | You could make a rule for the volume knob, but it did nothing | It works. Without a rule, the knob sends nothing, as before | |
| `monitor` | Counters and list were still there when you came back to it | They start empty | It is a new process |
| `padpointer` | With Polyphonic Aftertouch (`A0`), a firm press did nothing | It selects | We did not read this message. Seen on a Push 3 on 2026-12-31. The repair is in `push-tether`, for all add-ons |
| `padpointer` | A pad that you held while you changed the page stayed held | A new page starts without a held pad | |

**These stay as they are:** `thru` sends encoders 3 and the button Tap Tempo both as CC 3. A `remap` rule from an encoder to a note sends no note-off until its value is 0 or the module ends. A `remap` rule with the minimum above the maximum turns a pad or a button round, but not an encoder. `seq` without an outside clock moves with the pictures, so a step can be up to 33 ms late.

## Global Constraints

- The messages do not change. A recording is never edited.
- The host knows no module by name. It gets a list from the app.
- Ids stay: `monitor`, `thru`, `beatcount`, `seq`, `remap`, `padpointer`, `ui-demo`. So the saved patterns and rules of the Go app are found (`seq-DEVICE.json`, `remap-DEVICE.json`).
- The format of these two documents does not change: `{"bpm":120,"steps":[[...8]...8]}` and `{"overrides":{"note:40":{"out_type","out_ch","out_num","out_min","out_max","name"}}}`.
- If a document is JSON but not in this format, the module starts with its defaults and saves nothing in this run. A person can still repair the file.
- Each note that a module turned on is turned off: on release, on stop, and in `close`.
- Text for the screen is ASCII. A button that only one Push has is never lit by name on the other.
- No test opens the real settings folder, a MIDI port, port 7704 or `/tmp/push-hack.sock`.
- Comments in code: `caveman` skill. Documents: `simple-english` skill.

## Files

- `crates/push-modules/`: `src/lib.rs` (the list, `run`), one file for each module, `src/parts.rs` (`Log` with the last lines, `Rate` for pictures a second), `tests/recorded.rs`, `tests/rec/modules.txt`.
- `crates/push-addon/src/{lib,run}.rs`: `refused`, `no_document` becomes public.
- `crates/push-host/src/{host,install,manifest}.rs`: built-in modules in the list.
- `apps/cli/src/main.rs`: `module ID`, `add-ons`, `run`. `apps/screensim/src/main.rs`: pictures of modules.
- `tools/record/`: records the Go modules.
- `docs/modules.md` (what each one does, how to use it), `docs/add-ons.md`, `README.md`, `CLAUDE.md`, roadmap.

## Review Focus

- The app file is replaced or moved while the app runs, and then a module starts. Expected: a clear error on the Push, no crash.
- The document of `remap` was written by hand: channel 0 or 17, number 200, minimum above maximum. Expected: no panic. Minimum above maximum turns a pad or a button around, not an encoder, as in the Go app. A wrong number makes the document unusable for this run.
- The outside clock stops in the middle of a step, and the cable is out. Expected: `seq` goes on by itself after 2 seconds, and no note hangs.
- Two fingers on two pads in `padpointer`, and the first one is released. Expected: the second pad keeps the pointer.
- `seq` or `remap` runs, and the user ends it with Ctrl-C in the terminal. Expected: only the app gets Ctrl-C, the module saves and turns off its notes.

---

### Task 1: Record the Go modules

**Files:** Modify `tools/record/{main.go,README.md}`. Create `crates/push-modules/tests/rec/modules.txt`.

**Interfaces:**
- Produces: one line for each step: `["module", id, step, event, ops, lights, midi]`. `event` is the text of the `handle` message, or `null` for the first picture. `lights` has all pads and buttons that are lit after the step. `midi` has the calls of this step in their order.

- [x] **Step 1:** Record the seven modules in a temporary clone at `5bb4be8`, with the fake host of `moduletest`. Events: pads (channel 1 and 5), all encoders in both directions and beyond their limits, buttons with and without a name, D-Pad through all pages, touch, expression, Start, 60 clocks, Continue, Stop. For `remap` also: make, save and clear a rule. At most one held pad and one rule at a time, because Go has no fixed order for more.
- [x] **Step 2:** Pictures a second change from run to run. The recorder writes `NN fps` for them. For `seq`, the recorder leaves out all that depends on the clock of the computer: it is stopped, or follows the recorded clock.
- [x] **Step 3:** Run the recorder twice. Expected: the same bytes. `ops.txt`, `scenes.txt`, `addons.txt` and `messages.txt` do not change.

### Task 2: `refused` in `push-addon`

**Files:** Modify `crates/push-addon/src/{lib,run}.rs`, `tests/run.rs`.

**Interfaces:**
- Produces:
  - in `trait Addon`: `fn refused(&mut self, push: &mut Push, method: &str, why: &str) {}`. Called for every refusal. The log line, once in 5 seconds, stays.
  - `Push::no_document(&mut self, why: &str)`, public: nothing is saved in this run, and a log line says why.

- [x] **Step 1: Write the failing tests:** `an_addon_hears_each_refusal` (3 refused `send_note`: `refused` called 3 times with `"send_note"` and the reason, 1 log line), `an_addon_can_give_up_its_document` (`no_document` in `start`, then `save`: no `store_set`).
- [x] **Step 2:** `cargo test -p push-addon --test run`. Expected: does not compile.
- [x] **Step 3:** Write it.
- [x] **Step 4:** `cargo test -p push-addon`. Expected: all pass, `four.rs` without a change.

### Task 3: The crate, `monitor`, and the way to start it

**Files:** Create `crates/push-modules/{Cargo.toml,src/{lib,parts,monitor}.rs,tests/recorded.rs}`. Modify `Cargo.toml`, `crates/push-host/src/{host,install,manifest}.rs`, `crates/push-host/tests/host.rs`, `apps/cli/src/main.rs`.

**Interfaces:**
- Produces in `push-modules`:

```rust
pub struct Module {
    pub id: &'static str,
    pub name: &'static str,
    pub version: &'static str,
    pub description: &'static str,
    pub needs_midi_out: bool,
    pub needs_midi_in: bool,
    make: fn() -> Box<dyn Addon>,
}
pub const ALL: &[Module];                       // in the order of the list for the user
pub fn find(id: &str) -> Option<&'static Module>;
impl Module {
    pub fn addon(&self) -> Box<dyn Addon>;      // for tests and screensim
    pub fn run(&self) -> std::io::Result<()>;   // stdin and stdout, until the app closes it
}
```

  `push-addon` gets `impl<A: Addon + ?Sized> Addon for Box<A>`.
- Produces in `push-host`:
  - `Manifest::built_in(id, name, version, description: &str, out: bool, input: bool) -> Manifest`
  - `struct BuiltIn { pub manifest: Manifest, pub command: Vec<OsString> }`
  - `Host::new` and `session::run` get `built_in: Vec<BuiltIn>`. `Host::start` looks there first.
  - `installed(&Folder, reserved: &[&str])` and `install(&Folder, &Path, replace, reserved: &[&str])`
- In the app: `module ID` runs a module over the pipe. `help` does not show it: a person has no use for it. Its folder is the temporary folder of the system. The command is `[current_exe, "module", id]`.

- [x] **Step 1: Write the failing tests.**
  - `push-modules`: the Go tests of `monitor` (each name in `modules/monitor/monitor_test.go`), and `recorded::monitor`: all steps give the same ops, lights and MIDI, but for the wanted differences. The list of these is in the test, each with its reason.
  - `ids_are_good_and_different`: `good_id` for each, no id twice.
  - `push-host`: `a_built_in_module_runs` (the probe as its command), `an_addon_cannot_take_a_reserved_name` (install refused, and a folder that is there is listed as not usable), `a_module_that_crashes_is_said_on_the_push`.
  - `apps/cli`: `the_list_has_the_modules`, `without_a_name_modules_do_not_count` (one add-on installed: it starts; none: the list), `runs_a_module_over_the_pipe` (starts the built program with `module monitor`, sends `init`, `draw`, `close`, and it ends with code 0), `module_without_a_known_name_is_an_error`.
- [x] **Step 2:** `cargo test -p push-modules -p push-host -p push-forward-tethered`. Expected: does not compile.
- [x] **Step 3:** Write it. `Rate` takes a time as an argument, so that a test needs no clock.
- [x] **Step 4:** The same command. Expected: all pass.
- [x] **Step 5:** Start and end it 20 times in a test through the real host. Expected: none is closed by force, none is left over.

### Task 4: `thru` and `beatcount`

**Files:** Create `src/{thru,beatcount}.rs`.

- [x] **Step 1: Write the failing tests:** the Go tests of both, the recordings, and:
  - `thru`: `a_refused_note_is_on_the_screen` (`refused` with `"send_note"`: the status bar says `1 send error(s): ` and the reason), `sounding_notes_are_in_order`.
  - `beatcount`: `the_first_clock_after_start_is_the_first_beat` (Start and 24 clocks: still beat 1. The 25th: beat 2), `without_start_the_first_clock_is_the_first_beat`.
- [x] **Step 2:** `cargo test -p push-modules`. Expected: does not compile.
- [x] **Step 3:** Write them.
- [x] **Step 4:** Expected: all pass.

### Task 5: `seq`

**Files:** Create `src/seq.rs`.

**Interfaces:** `Seq::tick(&mut self, push: &mut Push, now: Instant)`. All that needs the time takes it as an argument. `draw` and `event` read the clock once.

- [x] **Step 1: Write the failing tests:** the Go tests, the recording, and:
  - `a_step_turned_off_while_it_sounds_ends` (tick to a step with a note, press its pad, tick to the next step: one `note_off` for this note)
  - `the_second_step_comes_with_the_thirteenth_clock` (Start, 12 clocks: only step 1. The 13th: step 2)
  - `continue_goes_on_from_the_same_clock` (stop after 5 clocks of a step, Continue: the next step after the 7 that are left)
  - `a_new_tempo_keeps_the_step` (at step 3, half over, 120 to 60 BPM: still step 3, half over)
  - `goes_on_alone_when_the_clock_is_gone` (no clock for 2 s: the held notes end, steps go on)
  - `play_is_lit_while_it_runs`
  - `reads_the_document_of_the_go_app` (text of a file that the Go app wrote), `a_document_of_another_shape_is_not_overwritten` (`steps` with 7 rows, `bpm` as text)
- [x] **Step 2:** `cargo test -p push-modules seq`. Expected: does not compile.
- [x] **Step 3:** Write it. Keep the list of notes that sound, and turn off exactly these.
- [x] **Step 4:** Expected: all pass.

### Task 6: `remap`

**Files:** Create `src/remap.rs`.

**Interfaces:** `held: BTreeMap<Source, (u8, u8)>`: for each control, channel and note of its note-on. `Source` is a note or a controller. `overrides` is a `BTreeMap`, so the list on the screen has a fixed order.

- [x] **Step 1: Write the failing tests:** the Go tests, the recording, and:
  - `a_note_ends_on_its_own_channel` (rule to channel 5, press, `close`: `note_off(5, ...)`)
  - `a_pad_released_after_remap_was_pressed_ends`, `a_pad_released_after_its_rule_changed_ends_the_old_note`
  - `two_pads_to_one_note` (both to note 45: the release of the first sends nothing, the release of the second sends the note-off)
  - `a_new_rule_changes_nothing` (encoder 1, a pad on channel 7, a button: save without a change sends the same MIDI as before)
  - `minimum_above_maximum` (100 to 20: value 0 gives 100, 127 gives 20, an encoder stays between 20 and 100)
  - `a_wrong_number_in_the_document` (`out_ch` 0, 17 and `out_num` 200: starts without rules, a log line, no `store_set` after a save)
  - `more_rules_than_lines` (20 rules: the last line is `and N more`)
- [x] **Step 2:** `cargo test -p push-modules remap`. Expected: does not compile.
- [x] **Step 3:** Write it.
- [x] **Step 4:** Expected: all pass.

### Task 7: `padpointer`, `ui-demo`, and pictures without a Push

**Files:** Create `src/{padpointer,ui_demo}.rs`. Modify `apps/screensim/src/main.rs`.

**Interfaces:** `screensim -module ID [-page N] -out FILE.png`. `N` is how many times it presses D-Pad right first.

- [x] **Step 1: Write the failing tests:** the Go tests of both, the recordings (`ui-demo` without the page "helvetica", the page "fonts" with its new text), and:
  - `padpointer`: `a_new_page_has_no_held_pad`, `the_second_pad_keeps_the_pointer`
  - `ui-demo`: `each_operation_is_shown` lists the operations that no page draws. Expected list: the one that the test names, so a new operation must be decided on.
  - `screensim`: `every_module_makes_a_picture`, for each page.
- [x] **Step 2:** `cargo test -p push-modules -p screensim`. Expected: does not compile.
- [x] **Step 3:** Write them.
- [x] **Step 4:** Expected: all pass. Look at the pictures of all modules and pages: no text over other text, nothing off the screen.

### Task 8: Guide, review, build, and the Push

- [x] **Step 1:** Write `docs/modules.md`. Update `docs/add-ons.md` (`refused`, and the modules as examples in Rust), `README.md`, `CLAUDE.md` and the roadmap.
- [x] **Step 2:** All tests, clippy with `-D warnings` for macOS and Windows, `cargo fmt --check`.
- [x] **Step 3:** One review of the whole branch by a fresh reviewer. Repair what is important.
- [x] **Step 4: On a Push 3.** The owner looks. One module at a time:

| Module | What to do | What must happen |
|---|---|---|
| `monitor` | Press a pad, turn an encoder, press a button | The pad lights up, each event is in the list |
| `thru` | Press pads with an instrument that listens to our port | Notes sound and end |
| `seq` | Set some steps, change the tempo, turn off a step while it sounds, press Play, end with Ctrl-C, start again | Steady steps, no note hangs, the pattern is still there |
| `seq`, `beatcount` | Live sends its clock to our port, press Play in Live | The first step and beat 1 come with Live's first beat |
| `remap` | Make a rule for one pad, save, press it, end and start again | The pad plays the new note, also after the restart |
| `padpointer` | Both pages, with the pads in MPE | The pointer follows the finger, a firm press selects |
| `ui-demo` | All 8 pages | The picture follows the encoders |

- [ ] **Step 5: On a Push 2.** `monitor`, `seq` and `padpointer`.
- [ ] **Step 6:** With the owner's word: commit, push, pull request, GitHub build for Linux and Windows.

**Done when:** all recordings match but for the differences in this plan, the tests pass on macOS, Linux and Windows, and the owner has seen all seven modules on a Push 3.
