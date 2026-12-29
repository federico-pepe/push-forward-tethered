# Phase 2: Hardware Layer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `push-tether` drives several Pushes at once, next to Live when User Mode is on, and gives add-ons MIDI ports to other programs.

**Architecture:** All decisions are plain functions or small structs without I/O: which cables belong together (`cables.rs`), when to ask for User Mode (`keeper.rs`), who may light (`Surface`). Thin code around them talks to `nusb` and `midir`. Ports are opened by `midir`'s port object, never by name, so two Pushes with one name can be told apart.

**Tech Stack:** Rust 1.92.0, `nusb` 0.2.11, `midir` 0.11.2, `push-draw`, `push-map`.

**Spec:** [2026-12-29-roadmap.md](2026-12-29-roadmap.md), phase 2. What the Push does: `~/Developer/push-tethered-app/docs/protocol/midi-input.md` and `led-output.md`. Go code: `internal/display`, `midi`, `midiin`, `midiout`, `identify`, `host/usermode.go`.

**Needs:** phase 1 for `push_map::Model`. Tasks 1, 2, 3 and 5 can start before it is merged.

## Global Constraints

- The hardware rules in [CLAUDE.md](../CLAUDE.md) hold for every task. `#![forbid(unsafe_code)]` stays.
- Never pair or pick by a guess. Not clear: say so, and let the user choose by a flash.
- The only SysEx we send is the mode switch: `F0 00 21 1D 01 01 0A 01 F7` (User), `... 00 F7` (Live). There is no function that sends other bytes to a Push.
- Another program has the screen and User Mode is off: we send no light at all, not even "off".
- In User Mode, pads are read and lit over the User port only. For buttons, encoders and touch, our two measurements differ: on both ports (2026-08-20), or only on the port of the mode (2026-10-07). Take them from the port of the mode. This is correct in both cases.
- After Live sets Live Mode: wait 3 seconds of quiet before asking for User Mode again. At most 3 requests in 30 seconds. An answer within milliseconds once made a Push hang (2026-10-03).
- Port names we make: `PushForward Tethered` (out), `PushForward Tethered In` (in). They must never count as a Push.
- No commit without the owner's word.

## Review Focus

1. Two Push 3 with the same MIDI names: both are listed, neither is paired by itself, a flash finds the right one. (Task 2, 6)
2. A Push 2 without a serial number is unplugged and plugged into the same socket: its id is the same. (Task 1)
3. Live starts while User Mode is kept: no storm of messages, the Push does not hang. (Task 5)
4. Windows gives inputs and outputs different numbers: the User port still finds its output. (Task 2)
5. MIDI clock from another program gets through. The Go app once lost it in the MIDI library. (Task 4)

## Files

```
crates/push-tether/src/usb.rs      ids, double claim (exists)
crates/push-tether/src/names.rs    one name to unit and role (exists)
crates/push-tether/src/cables.rs   new: ins and outs to pairs, units
crates/push-tether/src/surface.rs  one Push's controls and lights (exists)
crates/push-tether/src/mode.rs     new: the mode switch message
crates/push-tether/src/keeper.rs   new: keeps User Mode
crates/push-tether/src/ports.rs    new: ports for other programs
crates/push-tether/src/identify.rs new: flash of screen and pads
apps/proto/src/main.rs             commands for the checks
```

---

### Task 1: Ids that survive a replug

**Files:** Modify `usb.rs`.

**Interfaces:**
- Produces: `Unit { model, serial: Option<String>, id: String, at: String }`, `at` is `usb:BUS.ADDRESS`, only for people to read. `open(id: &str) -> Result<Screen, UsbError>` as now. New: `UsbError::Ours`.

The id is `serial:S` if the Push has a serial number and no other connected one has the same. Else it is `port:BUS-1.4`, from `DeviceInfo::bus_id` and `port_chain`: the socket, not the device. `open` also accepts `usb:BUS.ADDRESS`, as in the Go app.

- [ ] **Step 1: Write the failing tests** on a plain function `ids(&[Found]) -> Vec<String>`, `Found { serial: Option<String>, bus: String, chain: Vec<u8> }`:

```rust
#[test]
fn serial_first_else_the_socket() {
    assert_eq!(ids(&[found(Some("AB12"), "01", &[1])]), ["serial:AB12"]);
    assert_eq!(ids(&[found(None, "01", &[1, 4])]), ["port:01-1.4"]);
}

#[test]
fn two_with_one_serial_are_named_by_socket() {
    let two = [found(Some("X"), "01", &[1]), found(Some("X"), "01", &[2])];
    assert_eq!(ids(&two), ["port:01-1", "port:01-2"]);
}

#[test]
fn opened_twice_by_us_is_not_live() {
    let first = Claim::take("serial:claim-test").unwrap();
    assert_eq!(Claim::take("serial:claim-test").err(), Some(UsbError::Ours));
    drop(first);
    assert!(Claim::take("serial:claim-test").is_ok());
}
```

- [ ] **Step 2:** Run `cargo test -p push-tether`. Expected: does not compile.
- [ ] **Step 3:** Implement. `Claim` is a private guard over a process-wide `Mutex<HashSet<String>>`, held by `Screen`. Its key is bus and port chain, not the id, so two ids of one Push cannot both claim it. Characters of the serial number outside ASCII 0x20 to 0x7E are dropped.
- [ ] **Step 4:** Run the tests. Expected: pass.
- [ ] **Step 5: On the Push 2:** note the id, pull the cable, plug it into the same socket. Expected: the same id, and `at` may differ.

### Task 2: Cables and units

**Files:** Create `cables.rs`. Modify `names.rs`: `Cable { unit, role }` stays.

**Interfaces:**
- Produces:

```rust
pub struct Named { pub name: String, pub port: usize }    // port: place in midir's list
pub struct Pair {
    pub unit: String, pub role: Role, pub model: Model,
    pub input: Named,
    pub output: Option<Named>,   // None: not found, or not clear
    pub ambiguous: bool,
}
pub fn pair(inputs: &[Named], outputs: &[Named]) -> Vec<Pair>;
pub fn units() -> Result<Vec<MidiUnit>, MidiError>;      // MidiUnit { unit, model, cables: Vec<Pair> }
```

Rules, in this order, as `groupPorts` in `internal/midi/ports.go`:
1. A unit and role that is there twice on one side: `ambiguous`, no output. The other cables of that unit are paired only by rule 2, never by rule 3.
2. Same full name on both sides: a pair.
3. Only on Windows, where names have no words: what is left of a unit: the first free input with the first free output, in the order of their own numbers. Windows counts the two sides apart.

`cable()` must not refuse `MIDIOUT4` and `MIDIOUT5`: another device can move the numbers. For outputs, only their order counts.

- [ ] **Step 1: Write the failing tests.** Port every case of `internal/midi/ports_test.go` and `hardwarename_test.go`, with the same names in and the same pairs out. The two that matter most:

```rust
#[test]
fn windows_counts_outputs_apart() {
    let pairs = pair(
        &named(&["Ableton Push 3 MIDI", "MIDIIN2 (Ableton Push 3 MIDI)", "MIDIIN3 (Ableton Push 3 MIDI)"]),
        &named(&["Some Other Synth", "MIDIOUT2 (Some Other Synth)", "Ableton Push 3 MIDI",
                 "MIDIOUT4 (Ableton Push 3 MIDI)", "MIDIOUT5 (Ableton Push 3 MIDI)"]),
    );
    let outs: Vec<_> = pairs.iter().map(|p| (p.role, p.output.as_ref().unwrap().port)).collect();
    assert_eq!(outs, [(Role::Live, 2), (Role::User, 3), (Role::External, 4)]);
}

#[test]
fn two_of_one_name_are_never_paired() {
    let same = named(&["Ableton Push 3 Live Port", "Ableton Push 3 Live Port"]);
    let pairs = pair(&same, &same);
    assert_eq!(pairs.len(), 2);
    assert!(pairs.iter().all(|p| p.ambiguous && p.output.is_none()));
}
```

- [ ] **Step 2:** Run the tests. Expected: does not compile.
- [ ] **Step 3:** Implement `pair`, then `units` around `midir`.
- [ ] **Step 4:** Run the tests. Expected: pass.
- [x] **Step 5:** The real names from Linux Mint and the Windows VM (2026-12-29) are in the tests of `names.rs`. Use the same lists as cases for `pair`.

### Task 3: The mode switch as an event

**Files:** Create `mode.rs`. Modify `event.rs`.

**Interfaces:**
- Produces: `pub enum Mode { Live, User }`, `Mode::message(self) -> [u8; 9]`, `Mode::read(&[u8]) -> Option<Mode>`, `Event::Mode(Mode)`.

- [ ] **Step 1: Write the failing tests:** `message` gives exactly the bytes of the constraints. `read` takes both back, and refuses: 8 bytes, 10 bytes, the mode 2, another last byte, an empty slice. `decode` gives `Event::Mode` for them, and still nothing for other SysEx, `FE` and `F8`.
- [ ] **Step 2:** Run. Expected: does not compile.
- [ ] **Step 3:** Implement. In `decode`, look for the mode before the line that drops everything from `F0` up.
- [ ] **Step 4:** Run. Expected: pass.

### Task 4: Ports for other programs

**Files:** Create `ports.rs`.

**Interfaces:**
- Produces:

```rust
pub const OUT: &str = "PushForward Tethered";
pub const IN: &str = "PushForward Tethered In";
pub enum Made { Ours, Attached }                      // attached: another program owns the port
impl Out { pub fn open(name: Option<&str>) -> Result<Out, MidiError>;
           pub fn external(pair: &Pair) -> Result<Out, MidiError>;
           pub fn send(&mut self, bytes: &[u8]) -> Result<(), MidiError>;
           pub fn name(&self) -> &str; pub fn made(&self) -> Made; }
impl In  { pub fn open(name: Option<&str>, on: impl FnMut(&[u8]) + Send + 'static) -> Result<In, MidiError>;
           pub fn external(pair: &Pair, on: impl FnMut(&[u8]) + Send + 'static) -> Result<In, MidiError>;
           pub fn name(&self) -> &str; pub fn made(&self) -> Made; }
pub fn note(ch: u8, note: u8, velocity: u8) -> Result<[u8; 3], MidiError>;   // ch 1 to 16
pub fn note_off(ch: u8, note: u8) -> Result<[u8; 3], MidiError>;
pub fn cc(ch: u8, cc: u8, value: u8) -> Result<[u8; 3], MidiError>;
```

On macOS and Linux, make a virtual port (`midir::os::unix`, only in `#[cfg(unix)]`). On Windows, attach to the port with this name, or else to the first one that contains it, upper and lower case the same. Without a name: `OUT` or `IN`, never another port. The first port on Windows is usually the Microsoft synth. `external` takes only a pair with the role `External`.

- [ ] **Step 1: Write the failing tests:** channel 1 gives `90`, 16 gives `9F`, 0 and 17 are errors, data bytes keep only 7 bits (`note(1, 200, 255)` gives `90 48 7F`). `pick(names, wanted) -> Option<usize>` (plain function) never picks a name with `Ableton Push`, does pick `PushForward Tethered`, and finds `loopMIDI Port` for `loopmidi`.
- [ ] **Step 2:** Run. Expected: does not compile.
- [ ] **Step 3:** Implement. If nothing fits on Windows, the error says: which port is missing, and that loopMIDI can make it.
- [ ] **Step 4:** Add a test for macOS and Linux, `#[ignore]` as it needs a MIDI system: open `In`, connect a second `midir` client to it, send `F8`, `FA`, `FC` and a note. All four arrive, in order. Run it on the Mac with `cargo test -p push-tether -- --ignored`.
- [ ] **Step 5:** Run all tests. Expected: pass.

### Task 5: Keep User Mode

**Files:** Create `keeper.rs`.

**Interfaces:**
- Consumes: `Mode`.
- Produces: a struct without I/O and without a clock of its own:

```rust
pub enum Act { Send(Mode), LampOff, Entered, TooOften }   // Entered: light everything again
impl Keeper {
    pub fn new() -> Keeper;
    pub fn set_on(&mut self, on: bool, now: Instant) -> Vec<Act>;
    pub fn seen(&mut self, mode: Mode, now: Instant) -> Vec<Act>;
    pub fn tick(&mut self, now: Instant) -> Vec<Act>;
    pub fn release(&mut self) -> Vec<Act>;                 // on the way out
    pub fn in_user_mode(&self) -> bool;                    // on, and the Push has said so
}
```

- [ ] **Step 1: Write the failing tests.** Port the eleven keeper tests of `internal/host/usermode_test.go` (from `TestTurningOnAsksForUserMode` to `TestSendErrorIsLoggedNotFatal`; the last one becomes: `Send` that failed is not repeated before the next `Live` announcement). The one that guards the hardware:

```rust
#[test]
fn live_mode_is_not_answered_at_once() {
    let (mut k, t) = (Keeper::new(), Instant::now());
    let ms = |n| t + Duration::from_millis(n);
    assert_eq!(k.set_on(true, t), [Act::Send(Mode::User)]);
    assert_eq!(k.seen(Mode::User, ms(1)), [Act::Entered]);
    assert_eq!(k.seen(Mode::Live, ms(1000)), []);
    assert_eq!(k.tick(ms(3999)), []);
    assert_eq!(k.tick(ms(4000)), [Act::Send(Mode::User)]);
    assert_eq!(k.tick(ms(4001)), []);
}
```

- [ ] **Step 2:** Run. Expected: does not compile.
- [ ] **Step 3:** Implement with the numbers of the constraints. `TooOften` comes once until the next `set_on(true)`.
- [ ] **Step 4:** Run. Expected: pass.

### Task 6: Surface and flash

**Files:** Modify `surface.rs`. Create `identify.rs`.

**Interfaces:**
- Consumes: `MidiUnit`, `Pair`, `Mode`, `Keeper`, `Model::lights`.
- Produces:

```rust
pub enum Lights { Ours, NotOurs }                      // NotOurs: another program has the screen
impl Surface {
    pub fn open(unit: &MidiUnit, lights: Lights, on: impl FnMut(Event) + Send + 'static) -> Result<Surface, MidiError>;
    pub fn pad(&mut self, note: u8, colour: u8) -> Result<(), MidiError>;
    pub fn button(&mut self, cc: u8, colour: u8) -> Result<(), MidiError>;
    pub fn clear(&mut self);
    pub fn set_lights(&mut self, lights: Lights);
    pub fn mode(&self) -> Mode;                        // as the Push said it, or as its pads show it
    pub fn ask_for(&mut self, mode: Mode) -> Result<(), MidiError>;
}
pub fn flash_pads(output: &Named, colour: u8, time: Duration, stop: &AtomicBool) -> Result<(), MidiError>;
pub fn marker(canvas: &mut Canvas, label: &str, colour: Rgba, phase: u32);
```

`Surface` listens on the Live and the User port. A plain function decides what goes on, so it can be tested: `passes(role, lead, mode, &Event) -> bool`. Pads pass from both ports, because the Push sends them on one only, and so they show the mode. The mode announcement passes only from the lead port: the Live port, or the User port if another program holds the Live port. Everything else passes from the port of the mode. With `NotOurs` and the mode Live, `pad`, `button`, `clear` and `Drop` send nothing. `ask_for` works in both cases.

`flash_pads` opens one output alone, so it also works for an `ambiguous` pair, and leaves the pads dark. `marker` fills the screen in turns with the colour and black, label in the middle, at most 40 ASCII characters.

- [ ] **Step 1: Write the failing tests:** a table for `passes` (pad from Live and User in both modes, a button from both ports passes once, the mode announcement passes once). `Surface` over a made-up output that records bytes: with `NotOurs`, open, `pad`, `clear` and drop record nothing. In User Mode, `pad` goes to the User port. With `Ours`, drop darkens 64 pads and all `Model::lights`. `marker`: corner is the colour in phase 0 and black in phase 1, a label with 300 characters does not panic.
- [ ] **Step 2:** Run. Expected: fails.
- [ ] **Step 3:** Implement. The outputs are behind a small private trait `Send3 { fn send(&mut self, bytes: &[u8]) -> Result<(), MidiError>; }`, for the tests.
- [ ] **Step 4:** Run. Expected: pass.

### Task 7: Commands and checks on the hardware

**Files:** Modify `apps/proto/src/main.rs`, `README.md`. Create `docs/hardware-results.md`.

- `proto list`: each USB unit with id, each MIDI unit with its cables (role, input, output, or "not clear, use flash").
- `proto flash --device ID` and `proto flash --out N`.
- `proto run` as now, plus `--user-mode`. Several `--device ID --midi UNIT` pairs in one call run together, each on its own thread.
- `proto ports`: opens both ports for other programs, prints what comes in, sends a note each second.

- [ ] **Step 1:** Write tests for the options: two pairs, a pair with half missing is refused.
- [ ] **Step 2:** Implement. `Screen` is `Busy` and `--user-mode` is off: `Lights::NotOurs`.
- [ ] **Step 3:** Run `cargo test && cargo clippy --all-targets -- -D warnings`. Expected: pass.
- [ ] **Step 4: With the owner, one at a time.** Ask what the Push showed, never take the exit code for it.

| # | Check | Passes when |
|---|---|---|
| 1 | Push 2 and Push 3 together, 5 minutes | Both pictures right, 30 a second each, the controls reach the right one |
| 2 | Pull the cable of one | The other goes on without a gap |
| 3 | `run` while Live is open, no User Mode | Live's lights stay as they are, also after the end |
| 4 | `run --user-mode`, then start Live | Within 25 seconds we have pads and lights back, the Push does not hang, the picture stays |
| 5 | End it with Live open | Live has its pads and lights again |
| 6 | `flash` for each unit and each output | The right Push flashes and is dark after it |
| 7 | `ports`, with Live or another program | Notes arrive in both directions, clock too |
| 8 | Push 3, External port, a cable from MIDI out to MIDI in | What we send comes back |
| 9 | `list` and `run` on Linux Mint and in the Windows VM | As on macOS. On Windows, check 7 with loopMIDI |

- [ ] **Step 5:** Write the results into `docs/hardware-results.md`.

**Done when:** `proto list` shows all units and ports like `pushapp -devices`, and checks 1 to 9 pass or are written down with a reason.
