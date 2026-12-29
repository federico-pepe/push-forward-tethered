# Prototype Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A small Rust program that draws on a tethered Push, reads its controls and lights its LEDs on macOS, Windows and Linux.

**Architecture:** One library crate, `push-tether`, holds the USB screen and the MIDI surface. We keep it for phase 2. A thin program, `proto`, joins the two and is thrown away later. Decisions without hardware (which interface, which port, what a message means) are plain functions with tests.

**Tech Stack:** Rust 1.92.0 (edition 2024), `nusb` 0.2.11, `midir` 0.11.2, `ctrlc` 3, `push-draw`.

**Spec:** [2026-12-29-roadmap.md](2026-12-29-roadmap.md), phase 0. Protocol facts: `~/Developer/push-tethered-app/docs/protocol/`.

## Global Constraints

- `push-draw = { git = "https://github.com/keremimo/push-forward", rev = "abe673d55d1d3bb9034c5483713f07263e52a09e" }`
- USB vendor `0x2982`. Push 2 = `0x1967`, Push 3 = `0x1969`. Screen: bulk OUT endpoint `0x01`.
- Claim only the display interface, with `claim_interface`. Never call `detach_and_claim_interface`, `reset`, `set_configuration` or any vendor control transfer. Never claim `xPort`.
- One frame = header `FF CC AA 88` + 12 zero bytes, then 327680 bytes. 30 frames a second.
- LEDs: pads `90 note colour`, buttons `B0 cc colour`. Pads are notes 36 to 99, 36 is bottom left. 0 is off.
- LEDs go dark on every way out. Screen text is ASCII only.
- `#![forbid(unsafe_code)]` in both crates.
- No commit without the owner's word. The commit steps below apply only once they have given it.

## Review Focus

1. Live is running and holds the screen: say so, go on with MIDI only. No crash, no retry loop. (Task 2, 5)
2. The cable is pulled out while it runs: the program ends by itself within 3 seconds. (Task 2, 5)
3. Two Pushes are connected and none is chosen: list both and stop. Never drive one at random. (Task 5)
4. Push sends Active Sensing (`FE`) about 37 times a second: it never shows up as an event. (Task 4)
5. Ctrl-C, or a panic in the draw loop: LEDs are dark after it. (Task 5)

## Files

```
Cargo.toml                         workspace
rust-toolchain.toml                1.92.0, clippy, rustfmt
.github/workflows/build.yml        only by hand: private repos pay for minutes
crates/push-tether/src/lib.rs      Model, exports
crates/push-tether/src/usb.rs      find, choose, claim, write
crates/push-tether/src/names.rs    MIDI port names
crates/push-tether/src/event.rs    bytes to events
crates/push-tether/src/surface.rs  open the ports, LEDs
apps/proto/src/main.rs             the program
docs/prototype-results.md          what we saw on each system
```

---

### Task 1: Workspace and build on all systems

**Files:** Create `Cargo.toml`, `rust-toolchain.toml`, `crates/push-tether/{Cargo.toml,src/lib.rs}`, `apps/proto/{Cargo.toml,src/main.rs}`, `.github/workflows/build.yml`

**Interfaces:**
- Produces: `pub enum Model { Push2, Push3 }` (`Copy`, `Eq`, `Debug`) with `Model::from_product(u16) -> Option<Model>` and `Model::name(self) -> &'static str`

- [ ] **Step 1: Write the test** in `lib.rs`

```rust
#[test]
fn model_from_product() {
    assert_eq!(Model::from_product(0x1967), Some(Model::Push2));
    assert_eq!(Model::from_product(0x1969), Some(Model::Push3));
    assert_eq!(Model::from_product(0x1234), None);
    assert_eq!(Model::Push3.name(), "Push 3");
}
```

- [ ] **Step 2:** `cargo test` fails: `Model` not found
- [ ] **Step 3:** Implement `Model`. `proto` prints its version
- [ ] **Step 4:** Workflow, `workflow_dispatch` only, on `macos-latest`, `ubuntu-24.04`, `ubuntu-24.04-arm`, `windows-latest`. Steps: on Linux `apt-get install libasound2-dev pkg-config`; `cargo fmt --check`; `cargo clippy --all-targets -- -D warnings`; `cargo test`; `cargo build --release`; upload `proto`
- [ ] **Step 5:** `cargo test && cargo clippy --all-targets -- -D warnings` passes here
- [ ] **Step 6:** Commit, push, start the workflow. All four are green

### Task 2: The screen over USB

**Files:** Create `crates/push-tether/src/usb.rs`

**Interfaces:**
- Consumes: `Model`, `push_draw::{Canvas, Frame, encode, to_wire, new_frame}`
- Produces:
  - `pub struct Unit { pub model: Model, pub serial: Option<String>, pub id: String }`
  - `pub fn list() -> Result<Vec<Unit>, UsbError>`
  - `pub fn open(id: &str) -> Result<Screen, UsbError>`
  - `impl Screen { pub fn show(&mut self, c: &Canvas) -> Result<(), UsbError> }`
  - `pub enum UsbError { NotFound, Busy, Denied, Gone, NoScreen(String), Other(String) }` (`Debug`, `PartialEq`, `Display`, `Error`)
  - inside the crate: `struct Iface { number: u8, class: u8, name: Option<String> }`, `fn pick_screen(&[Iface]) -> Result<u8, UsbError>`

- [ ] **Step 1: Write the tests.** `i(number, class, name)` makes an `Iface`

```rust
#[test]
fn takes_display_by_name_and_never_xport() {
    let push3 = [i(0, 255, Some("Ableton Push 3 Display")), i(1, 1, None), i(6, 255, Some("xPort"))];
    assert_eq!(pick_screen(&push3), Ok(0));
    let swapped = [i(0, 255, Some("xPort")), i(6, 255, Some("Display"))];
    assert_eq!(pick_screen(&swapped), Ok(6));
    assert!(pick_screen(&[i(6, 255, Some("xPort"))]).is_err());
}

#[test]
fn one_nameless_vendor_interface_is_the_screen_two_are_refused() {
    assert_eq!(pick_screen(&[i(0, 255, None), i(1, 1, None)]), Ok(0));
    assert!(pick_screen(&[i(0, 255, None), i(6, 255, None)]).is_err());
    assert!(pick_screen(&[i(1, 1, None)]).is_err());
}

#[test]
fn black_frame_on_the_wire() {
    let wire = wire_of(&Canvas::new(960, 160)); // fn wire_of(&Canvas) -> Box<Frame>
    assert_eq!(wire.len(), 327_680);
    assert_eq!(wire[..4], [0xE7, 0xF3, 0xE7, 0xFF]);
}

#[test]
fn errors_say_what_happened() {
    assert_eq!(UsbError::from_kind(ErrorKind::Busy), UsbError::Busy);
    assert_eq!(UsbError::from_kind(ErrorKind::PermissionDenied), UsbError::Denied);
    assert_eq!(UsbError::from_kind(ErrorKind::Disconnected), UsbError::Gone);
    assert_eq!(UsbError::from_transfer(TransferError::Disconnected), UsbError::Gone);
}
```

- [ ] **Step 2:** `cargo test -p push-tether usb` fails to compile
- [ ] **Step 3:** Implement.
  - `list` uses `nusb::list_devices()` and opens nothing. `id` is `serial:<serial>`, else `usb:<bus_id>.<address>`. Sorted by bus, then address.
  - Names come from `InterfaceInfo::interface_string()`. If a vendor interface has none, read its string descriptor from the opened device before `pick_screen`. That is a standard request, not a vendor one.
  - `show` sends the header, then the pixels, each with `transfer_blocking` and 2 seconds. A timeout (`Cancelled`) is `Other`. Keep the buffers between frames.
- [ ] **Step 4:** Tests pass
- [ ] **Step 5:** Commit

### Task 3: MIDI port names

**Files:** Create `crates/push-tether/src/names.rs`

**Interfaces:**
- Produces: `pub enum Role { Live, User, External }`; `pub struct Cable { pub unit: String, pub role: Role }`; `pub fn cable(name: &str) -> Option<Cable>`: `None` if it is not a port of a Push. (`Debug`, `Clone`, `PartialEq`)

- [ ] **Step 1: Write the tests** with names seen on real hardware

```rust
#[test]
fn reads_the_names_of_all_systems() {
    for (name, unit, role) in [
        ("Ableton Push 3 Live Port", "Ableton Push 3", Role::Live),                                  // macOS
        ("Ableton Push 3 External Port", "Ableton Push 3", Role::External),
        ("Ableton Push 2:Ableton Push 2 Live Port 28:0", "Ableton Push 2:Ableton Push 2", Role::Live), // Linux
        ("Ableton Push 2:Ableton Push 2 User Port 28:1", "Ableton Push 2:Ableton Push 2", Role::User),
        ("Ableton Push 3 MIDI", "Ableton Push 3 MIDI", Role::Live),                                  // Windows
        ("Ableton Push 3 MIDI 0", "Ableton Push 3 MIDI", Role::Live),
        ("Ableton Push 2", "Ableton Push 2", Role::Live),
        ("MIDIIN2 (Ableton Push 3 MIDI) 1", "Ableton Push 3 MIDI", Role::User),
        ("MIDIOUT3 (Ableton Push 3 MIDI)", "Ableton Push 3 MIDI", Role::External),
    ] {
        assert_eq!(cable(name), Some(Cable { unit: unit.into(), role }), "{name}");
    }
}

#[test]
fn other_ports_are_not_a_push() {
    for name in ["Push Tethered App", "PushForward", "IAC Driver Bus 1", ""] {
        assert_eq!(cable(name), None, "{name}");
    }
}
```

- [ ] **Step 2:** They fail
- [ ] **Step 3:** Implement without a regex crate, in this order: a Push's name contains `Ableton Push`; cut ` <n>:<n>` from the end; look for the role words; unwrap `MIDIIN<n> (...)` and `MIDIOUT<n> (...)`, 2 = User, 3 = External; else Live. Cut a last ` <n>` only after `MIDI`, after `)`, or when the word before it is a digit: the 2 in `Ableton Push 2` is part of the name
- [ ] **Step 4:** They pass
- [ ] **Step 5:** Commit

### Task 4: Events and LEDs

**Files:** Create `crates/push-tether/src/event.rs`, `crates/push-tether/src/surface.rs`

**Interfaces:**
- Consumes: `Model`, `names::cable`
- Produces:

```rust
pub enum Event {
    Pad { note: u8, col: u8, row: u8, channel: u8, velocity: u8, pressed: bool },
    Button { cc: u8, pressed: bool },
    Encoder { cc: u8, delta: i32 },
    Touch { note: u8, touched: bool },
    Expression { channel: u8, kind: Expr, value: u16 },
}
pub enum Expr { Pressure, Slide, Bend }
pub fn decode(model: Model, bytes: &[u8]) -> Option<Event>;

pub fn units() -> Result<Vec<String>, MidiError>;                 // units with a Live port
impl Surface {
    pub fn open(unit: &str, on_event: impl FnMut(Event) + Send + 'static) -> Result<Surface, MidiError>;
    pub fn pad(&mut self, note: u8, colour: u8) -> Result<(), MidiError>;
    pub fn button(&mut self, cc: u8, colour: u8) -> Result<(), MidiError>;
    pub fn clear(&mut self);                                       // Drop calls it too
}
pub enum MidiError { NotFound, Ambiguous(String), Other(String) }
```

- [ ] **Step 1: Write the tests.** `channel` counts from 1

```rust
#[test]
fn reads_controls() {
    let d = |b: &[u8]| decode(Model::Push3, b);
    assert_eq!(d(&[0x90, 36, 100]), Some(Event::Pad { note: 36, col: 0, row: 0, channel: 1, velocity: 100, pressed: true }));
    assert_eq!(d(&[0x95, 99, 0]), Some(Event::Pad { note: 99, col: 7, row: 7, channel: 6, velocity: 0, pressed: false }));
    assert_eq!(d(&[0xB0, 85, 127]), Some(Event::Button { cc: 85, pressed: true }));
    assert_eq!(d(&[0xB0, 71, 127]), Some(Event::Encoder { cc: 71, delta: -1 }));
    assert_eq!(d(&[0x90, 0, 127]), Some(Event::Touch { note: 0, touched: true }));
}

#[test]
fn channel_decides_before_the_number() {
    // 74 is encoder 4 on channel 1, and the slide of a finger on channels 2 to 16
    assert_eq!(decode(Model::Push3, &[0xB0, 74, 1]), Some(Event::Encoder { cc: 74, delta: 1 }));
    assert_eq!(decode(Model::Push3, &[0xB1, 74, 64]), Some(Event::Expression { channel: 2, kind: Expr::Slide, value: 64 }));
    assert_eq!(decode(Model::Push3, &[0xE1, 0, 64]), Some(Event::Expression { channel: 2, kind: Expr::Bend, value: 8192 }));
}

#[test]
fn controller_15_differs() {
    assert_eq!(decode(Model::Push2, &[0xB0, 15, 1]), Some(Event::Encoder { cc: 15, delta: 1 }));
    assert_eq!(decode(Model::Push3, &[0xB0, 15, 127]), Some(Event::Button { cc: 15, pressed: true }));
}

#[test]
fn noise_and_cut_messages_are_nothing() {
    for b in [&[0xFE][..], &[0xF8], &[], &[0x90], &[0x90, 36], &[0xD0], &[0xB0, 71], &[0xF0, 0, 0x21, 0x1D, 0xF7]] {
        assert_eq!(decode(Model::Push3, b), None, "{b:?}");
    }
}
```

- [ ] **Step 2:** They fail
- [ ] **Step 3:** Implement `decode`. Encoders are 71 to 79, 14 and 70, on Push 2 also 15 but not 70. A value from 64 up is `value - 128`
- [ ] **Step 4:** Implement `Surface` on the Live port, input and output of the same unit. If more than one port fits: `Ambiguous`. `clear` darkens notes 36 to 99 and the buttons 20 to 27 and 102 to 109, and ignores errors, because the Push can be gone
- [ ] **Step 5:** Tests pass
- [ ] **Step 6:** Commit

### Task 5: The program

**Files:** Modify `apps/proto/src/main.rs`

**Interfaces:**
- Consumes: all of the above
- Produces: `proto list` (units, all MIDI port names as the system gives them) and `proto run [--device ID] [--midi UNIT] [--seconds N]`; `fn choose(found: &[String], wanted: Option<&str>) -> Result<String, String>`

- [ ] **Step 1: Write the tests**

```rust
#[test]
fn never_guesses_between_two() {
    let two = ["serial:A".to_string(), "serial:B".to_string()];
    let err = choose(&two, None).unwrap_err();
    assert!(err.contains("serial:A") && err.contains("serial:B"));
    assert_eq!(choose(&two, Some("serial:B")), Ok("serial:B".into()));
    assert!(choose(&two, Some("serial:C")).is_err());
    assert_eq!(choose(&two[..1], None), Ok("serial:A".into()));
    assert!(choose(&[], None).is_err());
}
```

- [ ] **Step 2:** It fails
- [ ] **Step 3:** Implement `run`.
  - Screen: left third pure red, middle green, right blue, and over it the last event, eight bars that the encoders move, and the measured frames a second. Swapped colours are easy to see this way.
  - A pressed pad is green (11), and dark when let go. The buttons at the screen light (120) while pressed.
  - The MIDI callback only sends events into a channel. The main thread draws and lights.
  - `Busy` or `Denied` for the screen: print `Another program has the screen (is Live open?), going on with MIDI only` or, on Linux and `Denied`, the udev rule. `Gone`: stop.
  - Ctrl-C sets a flag, so the loop ends and `Surface` is dropped. Release builds unwind on panic, so `Drop` runs then too.
  - At the end, print frames shown, frames failed, frames a second, events.
- [ ] **Step 4:** `cargo test` and clippy pass
- [ ] **Step 5:** Commit

### Task 6: On the hardware, then decide

**Files:** Create `docs/prototype-results.md`

The owner runs this and says what the Push shows. Quit Live first, but for check 6. Do not run it while the Push updates.

- [ ] **Step 1:** `proto list` on each system. Copy the raw port names into the results, and add each new form to the test in Task 3
- [ ] **Step 2:** `proto run --seconds 60` on each system, with these checks:

| # | Check | Passes if |
|---|---|---|
| 1 | Picture | red, green, blue from left to right, text sharp, no flicker |
| 2 | Speed | at least 29 frames a second, 0 failed |
| 3 | Pads | the right pad lights at once, all four corners |
| 4 | Encoders and buttons | bars follow in the right direction. Not the leftmost button above the screen |
| 5 | Ctrl-C | all LEDs dark, Push shows its own screen again |
| 6 | Live is open | clear message, no crash, Live still works |
| 7 | Cable out | program ends within 3 seconds, and works again after plugging in |
| 8 | Sound and MIDI | Push 3 is still there as audio and MIDI device in other programs while `proto` runs |

- [ ] **Step 3:** Fill in this table. Push 3 on macOS, Windows and Linux is a must. Push 2 on one system is a must. Two Pushes together is good to have

| System | Push | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|---|

- [ ] **Step 4:** Decide, and write it into the results and the roadmap:
  - All must-haves pass: write the plan for phases 1 and 2.
  - USB fails on one system: try `rusb` in `usb.rs` only, behind the same functions, and run the checks again.
  - MIDI fails on one system: find out if it is the names or the library before changing anything.
