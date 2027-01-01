# push-forward-tethered

An app for macOS, Windows and Linux that runs add-ons on an Ableton Push 2, or on a Push 3 in controller mode. An add-on is a small program that draws the screen, handles the controls and lights the pads: a sequencer, a pointer, a view of an arrangement. It works without Ableton Live, or beside it.

**This project is not approved, endorsed or supported by Ableton.**

Help: [Discord](https://discord.gg/8y6aYxy9nU). Code and faults: [GitHub](https://github.com/federico-pepe/push-forward-tethered).

## Get the app

Download it from the [releases](https://github.com/federico-pepe/push-forward-tethered/releases). It works by itself: you install nothing else.

**The app has no signature, so macOS and Windows warn you at the first start.** What they say and what to do: [install.md](docs/install.md). How to use the app: [app.md](docs/app.md).

It replaces [push-tethered-app](https://github.com/federico-pepe/push-tethered-app). Its add-ons and settings come along at the first start. For a Push 3 that runs without a computer, see [PushForward](https://github.com/keremimo/push-forward). The two share their drawing code.

| Guide | |
|---|---|
| [The app](docs/app.md) | Two Pushes, Live, MIDI, recording, and what to do if something does not work |
| [Built-in add-ons](docs/modules.md) | Seven that you have from the start |
| [Catalog](docs/catalog.md) | How to get more, and how to publish yours |
| [Write an add-on](docs/add-ons.md) | In Python, Node, Go or Rust |
| [How a Push works](docs/hardware/README.md) | What we measured: screen, lights, controls, Live |
| [Changes](CHANGELOG.md) | |

The rest of this page is for the terminal and for work on the app.

## Build it

With Rust 1.92: `cargo build --release`. The app is then `target/release/push-forward-tethered-app`, and the program for the terminal is `target/release/push-forward-tethered`. On Linux, install `libasound2-dev` and `libwebkit2gtk-4.1-dev` first. `tools/package.sh` makes the package for this system in `dist/`. The program for the terminal is not in the packages.

## Try it

Connect the Push. A Push 3 must be in controller mode. Then `push-forward-tethered run monitor` shows each control that you touch. Ctrl-C ends it. There are six more: [the built-in modules](docs/modules.md).

## Run an add-on

1. Connect the Push. A Push 3 must be in controller mode.
2. Look at [the catalog](docs/catalog.md): `push-forward-tethered catalog`. Then install an add-on: `push-forward-tethered install ADD-ON`.
3. Start it: `push-forward-tethered run ADD-ON`.
4. Press Ctrl-C to end it. The lights go off.

| Command | What it does |
|---|---|
| `push-forward-tethered run ADD-ON` | Runs an add-on or a built-in module. If only one add-on is installed, you do not need its name |
| `push-forward-tethered run ADD-ON --user-mode` | Runs it beside Live: Live does not light the pads or hear the buttons. To get the screen too, start this before Live. If Live's lights stay dark after it, press User twice |
| `push-forward-tethered add-ons` | Shows the built-in modules and what is installed |
| `push-forward-tethered install PATH` | Installs an add-on that is not in the catalog. `PATH` is a folder, a `.tar.gz` or a `.tgz` |
| `push-forward-tethered install PATH --replace` | Installs another version. Files that only the old one has, for example saved sequences, come along |
| `push-forward-tethered update` | Shows which add-ons have a newer version in the catalog. It changes nothing |
| `push-forward-tethered update ADD-ON` | Installs the newer version. Files that you or the add-on made stay. The version before goes to `old-add-ons` |
| `push-forward-tethered uninstall ADD-ON` | Moves the add-on to `old-add-ons`. Its settings stay |
| `push-forward-tethered devices` | Shows each connected Push |
| `push-forward-tethered version --check` | Asks GitHub if there is a newer version of this program |

`push-forward-tethered help` shows all options: which Push, and where MIDI goes.

**MIDI.** An add-on that sends MIDI uses the port `PushForward Tethered`. MIDI for an add-on goes to `PushForward Tethered In`. macOS and Linux make these ports. On Windows, make them with loopMIDI first.

**See the screen on the computer.** Add `--mirror` to `run`. Then open the address that the program shows in a browser. Only this computer can open it. If another program uses port 7790, give another one: `--mirror 8000`.

**Record the screen.** Add `--record FILE` to `run`. The name must end in `.gif`, `.mp4` or `.mov`. For `.mp4` and `.mov`, install [ffmpeg](https://ffmpeg.org) first. Press Ctrl-C to end the recording. If you close the window of the terminal, a video can be damaged. A `.gif` can become large: 20 MB or more for each minute with much movement. A file that exists is never written over.

**Internet.** Only `catalog`, `install ADD-ON`, `update` and `version --check` use the internet. The app with a window also looks for newer versions at its start. You can switch this off.

**Settings.** Add-ons and what they save are in the folder `push-forward-tethered`:

| System | Where |
|---|---|
| macOS | `~/Library/Application Support` |
| Linux | `~/.config`, or `$XDG_CONFIG_HOME` |
| Windows | `%AppData%` |

The first start copies the add-ons and settings of `push-tethered-app`. The old folder does not change.

**If an add-on stops**, the Push shows the reason, and the app goes on. If an add-on does not answer, its last picture stays with a message.

## Write an add-on

Use Python, Node, Go, Rust, or another language that reads and writes lines. Start with the [guide](docs/add-ons.md) and one of the [examples](examples). All messages: [protocol.md](docs/protocol.md).

## Programs that try the parts

| Command | What it does |
|---|---|
| `cargo run --release -p proto -- list` | Shows each Push, its id and its MIDI ports |
| `cargo run --release -p proto -- run` | Test picture, controls and lights. With `--user-mode` it runs beside Live |
| `cargo run --release -p proto -- flash --device ID` | The screen of this Push flashes. With `--out N`: the pads behind MIDI output N |
| `cargo run --release -p proto -- ports` | MIDI ports for other programs. With `--external`: the MIDI sockets of a Push 3 |
| `cargo run --release -p proto -- listen` | Each MIDI message that a Push sends, with its time. It sends nothing |
| `cargo run -p screensim -- -scene controls -out a.png` | Draws a test picture into a file. Needs no Push. `-list-scenes` shows the names, `-ops FILE` draws the answer of an add-on, and `-module ID -page N` a page of a built-in module |

What works where: [prototype](docs/prototype-results.md), [hardware layer](docs/hardware-results.md).

- [Roadmap](plans/2026-12-29-roadmap.md)
- [Plan of the hardware layer](plans/2026-12-29-phase-2-hardware.md)
- [Plan of the app with a window](plans/2026-12-31-phase-8-desktop-app.md)
- [Plan of the catalog and the tools](plans/2026-12-31-phase-7-catalog-tools.md)
- [Plan of the built-in modules](plans/2026-12-31-phase-6-modules.md)
- [Plan of the helpers and examples](plans/2026-12-31-phase-5-helpers.md)
- [Plan of the host and the add-ons](plans/2026-12-30-phase-4-host.md)
- [Plan of the messages and the drawing](plans/2026-12-30-phase-3-protocol-drawing.md)
- [Plan of the prototype](plans/2026-12-29-prototype.md)

## License

[MIT](LICENSE)
