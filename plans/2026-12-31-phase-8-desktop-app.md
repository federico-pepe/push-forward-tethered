# Phase 8: Desktop App Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An app with a window that does all that the terminal does: connect one or more Pushes, choose add-ons, see the screen, install and update add-ons, and keep the Push in User Mode.

**Architecture:** Three layers. `push-host` learns to take orders while it runs (start another add-on, User Mode on and off) and to say how it is. A new crate, `push-center`, holds all connected Pushes, the settings and the catalog. It knows nothing of windows, so tests need none. `apps/window` is thin: Tauri 2, one command for each thing that the page can ask, and a page in plain JavaScript.

**Tech Stack:** Rust 1.92.0. New: `tauri` 2.13, `tauri-build` 2.8, `rfd` 0.18, `tauri-plugin-single-instance` 2.5, `serde` (in `push-center` and `apps/window`). No Node, no npm, no bundler.

**Spec:** [2026-12-29-roadmap.md](2026-12-29-roadmap.md), phase 8, and `cmd/pushapp-ui` in `push-tethered-app` at `7fbeba7`.

**Needs:** phase 7. For Task 7: a Push 3, a Push 2, the Windows VM and Linux Mint.

## Tried before this plan (2026-12-31, on a Mac)

| Question | Answer |
|---|---|
| Does Tauri 2.13.1 build with Rust 1.92? | Yes. The program has 9 MB |
| Can the page get pictures fast enough without a server? | Yes: 150 pictures of 960x160 in 363 ms, as PNG through Tauri's own way. Two Pushes need 60 in a second |
| Does our Windows check on a Mac still work? | Only with a stand-in for the resource compiler `llvm-rc`, a script of 4 lines. Then clippy passes |
| Does an app from the Finder find `python3` and `node`? | It gets only the `PATH` of the system: no Homebrew, no nvm, no pyenv. The login shell of the user gives the right one in 0.6 s |
| Tauri on Linux and on a Raspberry Pi | Not tried. It needs WebKitGTK 4.1, the Go app needed 6.0 |

## Decisions for the owner

1. **The screen is always in the window.** The card of each connected Push shows its screen, live. There is no button for it, as decided on 2026-12-31. **Open in browser** shows it outside the app too: port 7790 for the first Push, 7791 for the second, and so on. If the window is hidden, it asks for no pictures.
2. **One Push connects by itself**, when the app starts and when you plug the Push in. With more than one, you choose. After **Disconnect**, the app waits until you connect again. The Go app connected only at its start.
3. **You choose a Push, not a port.** The Go app asked for a screen and a MIDI port, Live or User. Ours uses both ports, so there is no choice to make. The page shows pairs. Only if a pair is not clear, it shows both lists, with **Identify**.
4. **After a connection, the last add-on of this Push starts.** The first time: none, and the Push says "Choose an add-on in the app". The Go app always started `monitor`.
5. **Keep Push in User Mode** is a checkbox on the card and beside **Connect**. It is off at each start of the app. With it, no add-on starts by itself, as in the Go app. If you switch it off while Live runs and we have the screen, Live and the add-on share the lights, as in the terminal without `--user-mode`.
6. **The app asks GitHub at its start** for a newer app and for newer add-ons. One checkbox in the settings switches both off. It is on at first, as in the Go app. Until now, we used the internet only after a command. In the terminal this stays so.
7. **Recording gets a button** on the card: **Record**, then a file. The Go app had it only in the terminal.
8. **Closing the window ends the app**, on macOS too. A Push that plays without a window would be a surprise.
9. **One app at a time.** A second start shows the first window. The terminal program can still run for another Push.
10. **No installer yet.** This phase makes a program that runs. `.dmg`, the Windows installer, `.AppImage`, `.deb` and signing are phase 9.

## The app works by itself

The owner's rule of 2026-12-31: the app needs nothing else on the computer. What that means:

| Part | macOS | Windows | Linux |
|---|---|---|---|
| The page | WebKit is a part of the system | WebView2 is a part of Windows 11, and of Windows 10 with its updates. The installer of phase 9 brings it along for others | The `.AppImage` of phase 9 has WebKitGTK in it. The `.deb` names it, and the system installs it |
| Libraries | Only those of the system | The C runtime is in our program (`crt-static`) | Only those of the system, and WebKitGTK |
| USB and MIDI | In our program | In our program | In our program. The screen needs one rule of the system (udev): the `.deb` brings it. With the `.AppImage`, the app shows the line to add |
| Built-in modules | In our program | In our program | In our program |
| Recording | `.gif` always. `.mp4` and `.mov` are offered only if there is an `ffmpeg` | The same | The same |

Not in our hands, so the app says it where it matters:

- An add-on in Python or Node needs Python or Node. The app then says "This add-on needs Node.js", not an error of the system.
- Windows cannot make a MIDI port for us. Without loopMIDI all works, but no other program hears the notes of an add-on. The app says so only when an add-on wants to send.

A check for this is in Task 1 (`only_the_system`) and runs on each system: it lists the libraries that the program needs, and stops at one that we do not know.

## Differences from the Go app

| Part | Go app | Here | Why |
|---|---|---|---|
| Page asks for all every 2 seconds | Yes | The app tells the page what has changed | Faster, and less work with several Pushes |
| Page gets a list of modules for each Push | Yes | One list, and each card says what runs | The add-ons are the same for all |
| Install, uninstall and catalog | Only with a connected Push | Always | They do not need one |
| `python3`, `node`, `ffmpeg` in an app from the Finder | Only the `PATH` of the system | That of the login shell | Else add-ons work in the terminal and not in the app |
| Add-ons on Windows | A console window can open | None | `CREATE_NO_WINDOW` |
| Settings of the app | `settings.json` in the old folder | `app.json` in ours. `noUpdateCheck` is read once from the old one | |
| Log | Only a file | A file, and **Log** in the window | An error in an add-on is easy to find |

## Global Constraints

- All hardware rules in `CLAUDE.md`. Above all: the lights go off and Live Mode comes back on each way out. Here these are: Disconnect, close the window, Cmd-Q, log out, SIGTERM, a second start, a panic in one session, and a page that has crashed.
- `module ID` comes first: `apps/window` looks for it before it makes a window or reads anything else.
- The main thread never waits for a Push, a file, an add-on or the internet. Each command runs on another thread.
- One Push never holds up another one: a session has its own thread, and no lock is held while it works.
- `push-center` has no Tauri in it. `apps/window` has no logic: a command checks its words, calls `push-center`, and gives the answer.
- The page is ours alone: no script from the internet, `default-src 'self'`, no `innerHTML`. Text of add-ons and of the catalog goes in as `textContent`.
- The page can call only our commands. It opens only `https://github.com/` addresses, and the address of a mirror by the number of the Push, never by text.
- Text on the Push is ASCII.
- The app needs nothing that is not a part of the system. See the table above.
- No test opens a window, the real settings folder, a Push or the internet.
- Comments in code: `caveman` skill. Documents: `simple-english` skill.

## Files

- `crates/push-host/src/{session,host,desk}.rs`: orders, state, User Mode off. `src/child.rs`: `PATH`, no console window. `src/programs.rs` (new): the `PATH` of the login shell.
- `crates/push-tether/src/keeper.rs`: nothing new, `set_on(false)` is there.
- `crates/push-catalog/src/get.rs` (new): download and install in one step, from `apps/cli/src/catalog.rs`.
- `crates/push-view/src/mirror.rs`: pictures without the server.
- `crates/push-center/` (new): `src/lib.rs` (`Center`), `src/pairs.rs`, `src/settings.rs`, `src/addons.rs`, `src/log.rs`, `tests/center.rs`.
- `apps/window/` (new): `src/main.rs`, `src/commands.rs`, `build.rs`, `tauri.conf.json`, `capabilities/main.json`, `icons/`, `page/{index.html,style.css,app.js,calls.js}`.
- `tools/check-windows.sh` (new): clippy for Windows on a Mac, with the stand-in for `llvm-rc`.
- `.github/workflows/build.yml`: WebKitGTK 4.1 on Linux.
- `docs/app.md` (new: for users, from `MANUAL.md`), `README.md`, `CLAUDE.md`, roadmap, `docs/hardware-results.md`.

## Review Focus

- The cable is pulled while an add-on plays, and comes back. Expected: the card says that the Push is gone, then it connects again with the same add-on. No old MIDI port stays.
- The computer sleeps and wakes. Expected: the same.
- Live starts or ends while we run, with and without User Mode. Expected: as in the terminal, and the page always shows the true mode.
- The user clicks fast: another add-on while one still starts, Disconnect during a start, close the window during an install. Expected: the last click counts, no half add-on, the lights go off.
- Two Pushes of one model. Expected: we cannot tell their MIDI ports apart, say so, and connect neither by a guess.

## What is different from this plan

| Plan | Built | Why |
|---|---|---|
| `tauri-plugin-dialog` | `rfd` 0.18 | Version 2.8 of the plugin has another GTK than `tauri` 2.13. Version 2.9 needs Rust 1.94 |
| `serde` only in `apps/window` | Also in `push-center` | The settings and the views are there |
| `order(number, Order)` | `start`, `stop`, `keep_user_mode`, `use_sockets` | Each one changes more than the order: settings, or a new session |
| MIDI sockets only at the start | Also while a Push is connected | It connects by itself, so there is no moment to choose before |
| Nothing about MIDI on macOS | The first MIDI call comes from the main thread | Else the app never sees a Push that is plugged in later. Tried with a small program: 3 ports before, 5 after, and 3 without this rule |
| One Push connects by itself | Not if the cable of another one is out | Else a pulled cable gives its place to a Push that Live can have. The stress test found it |

---

### Task 1: A bare window on each system

First, because Linux is the open risk.

**Files:** Create `apps/window/`, `tools/check-windows.sh`. Modify `Cargo.toml`, `.github/workflows/build.yml`.

- [x] **Step 1:** `apps/window` with a page that says its version. The program is `push-forward-tethered-app`. `module ID` runs before all else. `cargo test` with `runs_each_module_over_the_pipe` for this program too, as in `apps/cli/tests/module.rs`. Expected: passes.
- [x] **Step 2:** `tools/check-windows.sh`. Expected: clippy passes for the whole workspace.
- [x] **Step 3:** `cargo build -p push-forward-tethered` does not build Tauri. Expected: `cargo tree -p push-forward-tethered` has no `tauri`.
- [x] **Step 4:** `tools/only-the-system.sh PROGRAM`: `otool -L` on macOS, `dumpbin /dependents` on Windows, `readelf -d` on Linux, against a list. In the GitHub build too. Expected: passes.
- [x] **Step 5:** In Docker, Ubuntu 24.04 for ARM: `cargo clippy` and `cargo build` of `apps/window`. It is the same processor and nearly the same WebKitGTK as on a Raspberry Pi. **If it does not build, stop and choose again.** The rest of Linux comes with the GitHub build in Task 7.

### Task 2: Orders for a session that runs

**Files:** Modify `crates/push-host/src/{session,host,desk}.rs`, `apps/cli/src/main.rs`.

**Interfaces:**
- Produces: `enum Order { Start(String), Stop, UserMode(bool), End }`.
- Produces: `struct State { addon: Option<String>, stopped: Option<(String, String)>, keep_user_mode: bool, in_user_mode: bool, has_screen: bool }`: `stopped` is the name of an add-on and why it ended.
- Produces: `session::run(folder, built_in, &Options, orders: &Receiver<Order>, say, show, tell: &mut dyn FnMut(&State)) -> Result<Ended, Error>`, `enum Ended { Asked, Gone }`. `tell` gets the first state and each change. A closed channel is `End`.
- Produces: `Host::keep_user_mode(&mut self, on: bool)`, `Desk::keep_user_mode(&mut self, on: bool)`.

- [x] **Step 1: Write the failing tests** in `crates/push-host/tests/host.rs` and `desk.rs`: `user_mode_off_gives_live_mode_back` (lamp off, then Live Mode, once), `then_our_lights_come_again` (after the Push has said Live Mode, and only if the lights are ours), `on_again_works`, `the_last_order_counts` (three `Start` that wait: only the last one starts), `without_an_addon_the_push_says_what_to_do`.
- [x] **Step 2:** `cargo test -p push-host`. Expected: they fail.
- [x] **Step 3:** Write it. The CLI sends `End` for Ctrl-C.
- [x] **Step 4:** Expected: all pass, also those of the CLI.

### Task 3: Center: all connected Pushes

**Files:** Create `crates/push-center/`. Modify `crates/push-host/src/child.rs`. Create `crates/push-host/src/programs.rs`.

**Interfaces:**
- Consumes: `session::run`, `Order`, `State` of Task 2.
- Produces: `trait Hardware { fn screens(&self) -> Vec<Unit>; fn controls(&self) -> Vec<MidiUnit>; fn run(...) -> ...; fn identify(...) -> ...; }`, with the real one and one for tests.
- Produces: `Center::new(folder, built_in, hardware, news: impl Fn() + Send + Sync)`. `news`: something has changed, ask again. `center.look() -> Overview { pushes, free, addons, notes }`.
- Produces: `connect(Pair, How { user_mode, midi_in: Way, midi_out: Way }) -> Result<u32, String>`, `disconnect(u32)`, `order(u32, Order)`, `identify(Which)`, `close(&self)`.
- Produces: `programs::path() -> Option<OsString>`: of the login shell, asked once, 3 seconds at most. `/opt/homebrew/bin` and `/usr/local/bin` if it does not answer. Nothing on Windows.

- [x] **Step 1: Write the failing tests**, with made-up hardware:
  - Pairs: `one_push_is_a_pair`, `push_2_and_push_3_are_two_pairs`, `two_of_one_model_are_no_pair`.
  - `connects_one_by_itself`, `but_not_after_disconnect`, `comes_back_after_the_cable`, `with_two_the_user_chooses`.
  - `the_last_addon_starts`, `with_user_mode_none_starts`.
  - `the_second_push_has_its_own_midi_port` (`PushForward Tethered 2`, and the number is free again after Disconnect), `the_same_push_twice_is_refused`.
  - `close_waits_for_all` (each has 6 seconds, all at the same time), `close_ends_an_identify`, `a_panic_in_one_leaves_the_other`.
  - `a_damaged_settings_file_is_the_usual_settings`, `the_old_switch_for_updates_is_taken_over`.
  - `an_addon_finds_a_program_of_the_login_shell`, `a_shell_that_hangs_does_not_hold_us`, `a_shell_that_prints_more_is_understood`.
- [x] **Step 2:** `cargo test -p push-center -p push-host`. Expected: does not compile.
- [x] **Step 3:** Write it. It looks for Pushes each second, on its own thread. On Windows, add-ons and `ffmpeg` start with `CREATE_NO_WINDOW`.
- [x] **Step 4:** Expected: all pass.

### Task 4: Center: add-ons, catalog, updates

**Files:** Create `crates/push-catalog/src/get.rs`, `crates/push-center/src/addons.rs`. Modify `apps/cli/src/catalog.rs`.

**Interfaces:**
- Produces: `push_catalog::get(folder, &Shop, &Entry, replace, reserved) -> Result<Got, String>`: what `apps/cli` does today, without its printing. Both use it.
- Produces: `center.shop() -> Result<Shelf, String>`, `center.install(Source, replace)`, `center.uninstall(id)`, `center.check()` (new app and new add-ons).

- [x] **Step 1: Write the failing tests:** `an_addon_that_runs_is_not_replaced` (also if it runs on another Push. The error names that Push), `one_change_at_a_time`, `an_installed_one_shows_up_at_once`, `the_check_can_be_off` (then no request), `offline_is_no_error_at_the_start`, `an_addon_without_its_language_says_which`.
- [x] **Step 2:** Expected: they fail.
- [x] **Step 3:** Write it. The tests of `apps/cli/tests/catalog.rs` do not change.
- [x] **Step 4:** Expected: all pass, old and new.

### Task 5: The page

**Files:** Create `apps/window/src/commands.rs`, `apps/window/page/`. Modify `crates/push-view/src/mirror.rs`.

**Interfaces:**
- Produces: `Mirror::pictures() -> Pictures`, `Pictures::after(&self, since: u64) -> Option<(u64, Vec<u8>)>`: a PNG, or None after 1 second. `Mirror::open` tries the ports 7790 to 7799. Without a free one, only the window shows the screen.
- Produces: the commands `look`, `connect`, `disconnect`, `order`, `identify`, `picture`, `open_mirror`, `record`, `stop_recording`, `choose_and_install`, `shop`, `install`, `update`, `uninstall`, `settings`, `set`, `log`, `open_page`. The event `news`.

- [x] **Step 1: Write the failing tests:** `pictures_without_a_server`, `the_next_port_if_one_is_taken`. In `apps/window/tests/page.rs`: `each_call_of_the_page_is_a_command` (reads `calls.js` and the list of commands), `the_page_has_no_inner_html_and_no_address_of_the_internet`.
- [x] **Step 2:** Expected: they fail.
- [x] **Step 3:** Write it. Layout and `style.css` come from the Go app. `calls.js` is the only file that knows Tauri.
- [x] **Step 4:** Expected: all pass.
- [x] **Step 5:** Start the app on the Mac without a Push, and look at each part of the page, with a small window too.

### Task 6: All ways out

**Files:** Modify `apps/window/src/main.rs`. Create `tools/ways-out.sh`.

- [x] **Step 1:** `RunEvent::ExitRequested` hides the window, closes the center on another thread, then the app ends. `RunEvent::Exit` closes it if nobody did: on macOS, Cmd-Q and log out can come here directly. SIGTERM and Ctrl-C go the same way.
- [x] **Step 2:** A test starts the real program with made-up hardware (a feature that a release does not have), ends it in each way that a script can do, and reads from a file if the lights went off. Expected: off in all.
- [x] **Step 3:** Measure with a real Push 3: processor time and memory with one Push, `ui-demo` and the window open, then hidden. Compare with the terminal program. Write both into `docs/hardware-results.md`.

### Task 7: Guide, review, build, and the Pushes

- [x] **Step 1:** `docs/app.md`, `README.md`, `CLAUDE.md`, roadmap.
- [x] **Step 2:** All tests, clippy with `-D warnings` for macOS and Windows, `cargo fmt --check`.
- [x] **Step 3:** One review of the whole branch by a fresh reviewer. Repair what is important.
- [x] **Step 4: On the Mac, with a Push 3.** The owner looks:

| Do | What must happen |
|---|---|
| Start the app from the Finder with the Push connected | It connects by itself. The card shows the screen of the Push |
| Click `ui-demo`, then `seq`, then an add-on in Python and one in Node | Each one runs. The window shows the same as the Push |
| Pull the cable, plug it in again | The card goes, then comes back with the same add-on |
| Check **Keep Push in User Mode**, start Live, clear it | As with `--user-mode`. After it is cleared, the pads play in Live |
| Install, update and uninstall an add-on from the catalog | The list changes at once |
| Record 10 seconds | The file plays at the right speed |
| Quit with Cmd-Q, then once with the red button | The Push goes dark each time |
| Push 2 and Push 3 together | Two cards, each with its own add-on and its own MIDI port |

- [x] **Step 5:** With the owner's word: commit, push, and **the GitHub build for Linux, Windows and macOS**, for phases 6, 7 and 8 (decided on 2026-12-31). Repair what it finds.
- [x] **Step 6: On Windows and Linux Mint, with a Push 3.** From the build: the app connects, `hello-py`, `hello-js` and `gridseq` run with sound, no console window opens, the lights go off at the end. With `gridseq`, a synth hears the notes.
- [ ] **Step 7:** Pull request, and merge after the owner's word.

**Done when:** the owner uses a Push 3 and a Push 2 with the app on a Mac, and a Push 3 on Windows and Linux, and the GitHub build passes on all systems.
