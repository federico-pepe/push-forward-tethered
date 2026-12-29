# Prototype: results

The checks and what "passes" means: [plan](../plans/2026-12-29-prototype.md), task 6. "ok" for something that is seen on the Push only after a person looked.

| System | Push | 1 Picture | 2 Speed | 3 Pads | 4 Encoders, buttons | 5 Ctrl-C | 6 Live open | 7 Cable out | 8 Sound, MIDI |
|---|---|---|---|---|---|---|---|---|---|
| macOS 15 (arm64) | 3 | ok | ok | ok | ok | ok | ok, but takes Live's lights (below) | ok | ok |
| macOS 15 (arm64) | 2 | ok | ok | ok | ok | ok | ok | ok | MIDI ok, has no audio |
| Linux Mint | 3 | ok* | ok* | ok* | ok* | ok* | no Live there | ok* | ok* |
| Windows (VM) | 3 | ok* | ok* | ok* | ok* | ok* | open | ok* | ok* |

\* The owner's report for the whole list: "it looks like everything works as expected". No single answers, no output of the program.

**Decision: go on.** `nusb` and `midir` stay. `rusb` is not needed.

## Linux Mint and Windows (VM), 2026-12-29

- Programs from GitHub build 52534043713, commit `31788c9`.
- The parser finds the unit and all three roles on both systems.
- Linux names, the same for in and out: `Ableton Push 3:Ableton Push 3 Live Port 28:0`, `... User Port 28:1`, `... External Port 28:2`.
- Windows names, in: `Ableton Push 3 MIDI`, `MIDIIN2 (Ableton Push 3 MIDI)`, `MIDIIN3 (Ableton Push 3 MIDI)`. Out: the same with `MIDIOUT2` and `MIDIOUT3`. `midir` puts no number at the end, unlike the Go library.
- `nusb` gives the serial number of the Push 3 on both.
- Not written down: the frame rate.

## macOS, Push 3, 2026-12-29

- 600 frames in 20 seconds: 30.0 a second, 0 failed, slowest 15 ms.
- 1395 events read in that run. The owner saw the right pads and the right bars.
- A second program that wants the screen gets `Busy`, and the first one goes on without a failed frame. With Live open: the same message, and the program goes on with MIDI only.
- After SIGINT the program ends with exit code 0, and the screen can be claimed again at once.
- While it runs, macOS still lists the Push as an audio device (16 in, 16 out) and all three MIDI ports.
- USB interfaces: 0 `Ableton Push 3 Display`, 1 to 3 audio, 4 and 5 MIDI, 6 `Ableton Push 3 xPort`. `nusb` gives the names without opening the Push.
- MIDI names, the same for in and out: `Ableton Push 3 Live Port`, `Ableton Push 3 User Port`, `Ableton Push 3 External Port`.
- Button lights work: the 16 at the screen stay blue (125), others are white (122) while pressed. All are dark after Ctrl-C.
- **With Live open, the program takes over the lights.** Live goes on working, but its lights are gone until something in Live changes and Live sends them again. The screen is protected by the USB claim, the lights are not: both programs write to the same MIDI port. What we do about it: roadmap, phase 2.

## macOS, Push 2, 2026-12-29

- 600 frames in 20 seconds: 30.0 a second, 0 failed, slowest 17 ms.
- The owner checked picture, pads, encoders with Swing, button lights, Ctrl-C and cable out: all as they should be.
- With Live open: the program says that another program has the screen, and goes on with MIDI only. Live's picture stays. Nothing was pressed in that run, so input next to Live is not tested on Push 2.
- MIDI names, the same for in and out: `Ableton Push 2 Live Port`, `Ableton Push 2 User Port`.
- `nusb` gives **no serial number** for this Push 2, so its id is `usb:01.5`. That can change when it is plugged in again. Settings and pairings that are saved for one Push need another way to know it (phase 2).
