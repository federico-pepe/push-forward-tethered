# push-forward-tethered

PushForward for an Ableton Push 2 or Push 3 that is connected to a computer (controller mode). It runs add-ons on the Push: small programs that draw the screen, handle the controls and light the pads.

It replaces [push-tethered-app](https://github.com/federico-pepe/push-tethered-app), which is written in Go, and shares its drawing code with [PushForward](https://github.com/keremimo/push-forward).

**Status: phase 3 of 9, the messages and the drawing for add-ons, is built. There is no app yet, only programs that try the parts:**

| Command | What it does |
|---|---|
| `cargo run --release -p proto -- list` | Shows each Push, its id and its MIDI ports |
| `cargo run --release -p proto -- run` | Test picture, controls and lights. With `--user-mode` it runs beside Live |
| `cargo run --release -p proto -- flash --device ID` | The screen of this Push flashes. With `--out N`: the pads behind MIDI output N |
| `cargo run --release -p proto -- ports` | MIDI ports for other programs. With `--external`: the MIDI sockets of a Push 3 |
| `cargo run -p screensim -- -scene controls -out a.png` | Draws a test picture into a file. Needs no Push. `-list-scenes` shows the names, and `-ops FILE` draws the answer of an add-on |

What works where: [prototype](docs/prototype-results.md), [hardware layer](docs/hardware-results.md).

- [Roadmap](plans/2026-12-29-roadmap.md)
- [Plan of the hardware layer](plans/2026-12-29-phase-2-hardware.md)
- [Plan of the messages and the drawing](plans/2026-12-30-phase-3-protocol-drawing.md)
- [Plan of the prototype](plans/2026-12-29-prototype.md)
