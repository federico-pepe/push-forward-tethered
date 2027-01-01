# CLAUDE.md

Shared facts for all Push repos:

@~/.claude/push-family.md

## Project

`push-forward-tethered` is the Rust rewrite of `push-tethered-app` (Go, `~/Developer/push-tethered-app`). A desktop app for macOS, Windows and Linux. It owns a Push 2 or Push 3 in controller mode and runs add-ons on it. Start with [plans/2026-12-29-roadmap.md](plans/2026-12-29-roadmap.md).

## GitHub account: always `federico-pepe`

- Remote: `git@github.com-federico-pepe:federico-pepe/push-forward-tethered.git`. Never a plain `github.com` remote.
- Commits: `Federico P. <6317270+federico-pepe@users.noreply.github.com>`, set in this repo's git config. In a new clone, set it before the first commit.
- Before any `gh` write: `gh api user --jq .login` must say `federico-pepe`.
- The repo is public since 2026-12-31. Everything pushed can be read by all, for good: no private data, also not in a commit message. Do not invite anyone without the owner's word.

## Shared code

Drawing comes from `push-draw` in `keremimo/push-forward`, named by git commit (`rev`). Never copy or fork a widget here: change it there, then take the newer commit. This replaces the `core/` rules in the family file for this repo.

## Hardware rules: never break

- Claim only the display interface. Find it by its name. Never claim MIDI or audio over USB: that takes them from the system and from Live.
- Never open or write to `xPort` (interface 6 of Push 3).
- No firmware operations, no vendor control transfers, no USB reset, no `set_configuration`.
- Never detach a kernel driver from the whole device.
- Clear the LEDs on every way out: normal end, Ctrl-C, error, panic.
- Never ask for a "press every button" sweep. The leftmost button above the screen can take Push 3 out of controller mode.
- Only ASCII in text for the Push's screen.
- A clean exit code proves nothing about the hardware. Ask what the Push showed.

## Add-on protocol

Add-ons in any language talk JSON lines over stdin and stdout. Existing add-ons must run unchanged. The Go code in `push-tethered-app/internal/host/procmod/` is the truth, not its docs.

`crates/push-frame` is this protocol in Rust. Its tests compare it with recordings of the Go app (`crates/push-frame/tests/rec`, made by `tools/record`). Never edit a recording. A wanted difference goes into the test and into the table of the [phase 3 plan](plans/2026-12-30-phase-3-protocol-drawing.md), with its reason.

## Host

`crates/push-host` runs add-ons, `apps/cli` is its command line. How it works and how it differs from the Go app: [phase 4 plan](plans/2026-12-30-phase-4-host.md). Rules:

- Never open anything in the old folder `push-tethered-app` for writing. Tests use their own folder, never the real old or new one.
- Never delete what is in an add-on's folder: add-ons save work of the user there. Replaced and uninstalled ones go to `old-add-ons`.
- The threads of the MIDI system and of an add-on never wait: no file, no pipe, no terminal. `Say` must return at once.
- Never hold the lock of the desk while an add-on closes: its last calls need it.
- An add-on can crash, hang, or write without end. For each such fault, `crates/push-host/src/bin/test-addon.rs` has a mode and a test.
- With real add-ons, but without a Push: `ADDONS=/one:/two cargo test -p push-host --test host -- --ignored --nocapture`. For `arrangement` set `ARRANGEMENT_ADDR=tcp:127.0.0.1:1`, else it looks for Live.

## Built-in modules

`crates/push-modules`, for users: [docs/modules.md](docs/modules.md). Rules:

- A module is a process: the app starts itself with `module ID`. Never run one inside the host. `apps/cli` says so before it reads any other word, and the app with windows must do the same before it opens one.
- The host knows no module by name. It gets the list (`BuiltIn`) and the reserved ids from the app.
- An id never changes: the saved settings have it in their file name.
- `tests/recorded.rs` replays the Go modules. A wanted difference goes there and into the table of the [phase 6 plan](plans/2026-12-31-phase-6-modules.md), with its reason.
- A module turns off exactly the notes that it turned on, also after a step, a rule or a page has changed.

## Catalog, mirror and recording

How they work: [phase 7 plan](plans/2026-12-31-phase-7-catalog-tools.md). For users and authors: [docs/catalog.md](docs/catalog.md). Rules:

- Only `crates/push-catalog` uses the internet, and only after a command of the user. One exception: the app with a window looks for newer versions at its start, and one checkbox switches this off. A request never has the name of the user, the computer or the Push in it.
- Text and ids from the internet are not to be trusted: an id goes through `good_id` before it is in a path, text goes through `show` before it is on the terminal.
- `crates/push-catalog` compiles for Windows on a Mac only without `rustls`. So `rustls` is for Linux alone.
- `catalog/catalog.json` on `main` is what users get, at once. A change there is a release: look at the add-on first.
- `crates/push-view` never holds up the Push: `show` does not wait for a browser, a disk or ffmpeg. The mirror listens on `127.0.0.1` only, and looks at `Host`.
- No test asks the internet. Only tests with `--ignored` do.

## App with a window

`crates/push-center` has all logic: connected Pushes, settings, add-ons. It knows nothing of windows. `apps/window` is thin: Tauri, one command for each question of the page, and a page in plain JavaScript. For users: [docs/app.md](docs/app.md). How it works: [phase 8 plan](plans/2026-12-31-phase-8-desktop-app.md). Rules:

- The app needs nothing that is not a part of the system. `tools/only-the-system.sh PROGRAM` checks it on each system.
- `modules::ran` comes first in `main`.
- On macOS, the first MIDI call of the process comes from the main thread, and its event loop runs. Else the app never sees a Push that is plugged in later (tried on 2026-12-31).
- The main thread never waits. Each command goes through `work`.
- Only `Shared::lock` guards the state, and nobody works with it: no file, no Push, no internet. Threads of MIDI take it too.
- Two Pushes of one model are never connected by a guess. If the cable of one Push is out, another one is no stand-in for it.
- The lights go off on each way out. After a change there: `tools/ways-out.sh` (macOS, opens windows for some seconds).
- The page: `calls.js` is the only file that knows Tauri. No `innerHTML`, no address of the internet. Text of others goes in as text.
- `rfd`, not `tauri-plugin-dialog`: its versions need another GTK or a newer Rust.
- Checks on a Mac for other systems: `tools/check-windows.sh`, `tools/linux.sh` (Docker). `tools/package.sh` builds and packs the app for this system into `dist/`.

## Packages and releases

`tools/package.sh` makes the packages, at home and on GitHub in the same way. For users: [docs/install.md](docs/install.md). Plan: [phase 9](plans/2026-12-31-phase-9-release.md). Rules:

- **Only the owner pushes a tag and publishes.** `release.yml` runs on a tag `v*` and ends with a draft. A published release is offered to all who have the app.
- To make one: the version in `[workspace.package]` of `Cargo.toml`, a part for it in `CHANGELOG.md` with its date, `cargo check` for `Cargo.lock`, merge, then the tag on `main`. `tools/release-text.sh VERSION` shows the text.
- After each change of `Cargo.lock`: `tools/licenses.sh`, and commit `apps/window/licenses.txt`. A release stops if it is old. A new license stops the script: read it, then add it to `about.toml`.
- Linux packages come from a container of Ubuntu 22.04: `UBUNTU=22.04 OUT=dist SHELL_CMD='tools/package.sh /out' tools/linux.sh`. Then `tools/test-linux-packages.sh`. A newer system would shut out Debian 12 and Mint 21.
- The `.deb` needs `libasound2t64 | libasound2`, in this order. With `libasound2` alone, Ubuntu 24.04 takes a stand-in without MIDI (seen on 2026-12-31).
- Tauri downloads the tools for the `.AppImage` itself. One of them has no fixed version (`linuxdeploy-plugin-appimage`, "continuous").
- The Windows installer closes a running app first, so that the lights go off (`apps/window/installer/hooks.nsh`). `tools/test-installer.sh` tests it, on GitHub only.
- No installer touches the folder with the add-ons and settings of the user.

## Hardware notes

[docs/hardware](docs/hardware/README.md) says what a Push does, with the date and how we know it. A new measurement goes there. If it differs from the code, look at a real Push again before you change either.

## Helpers for add-ons

`crates/push-addon` (Rust), `helpers/python`, `helpers/node` and `helpers/go` do the same. Guide: [docs/add-ons.md](docs/add-ons.md). Rules:

- Change one, change all (only `Addon::refused` is in Rust alone, by decision), and the probe of each (`crates/push-addon/src/bin/probe.rs`, `tests/probes`). `cargo test -p push-addon --test four` starts all four and compares each line. It needs Python, Node and Go. `WITHOUT=go,node` leaves languages out, `PYTHON=/usr/bin/python3` takes another one.
- No packages: Python 3.9, Node 18 and Go 1.22 with their standard libraries.
- The tables of colors and buttons, and the copies of the helpers in `examples/`, are made: `WRITE=1 cargo test -p push-addon --test tables`. Never edit them.
- A new operation or message goes into `push-frame`, all four helpers, [docs/protocol.md](docs/protocol.md) and [docs/add-ons.md](docs/add-ons.md).
