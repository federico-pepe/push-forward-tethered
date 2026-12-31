# Hardware layer: results

The checks: [plan of phase 2](../plans/2026-12-29-phase-2-hardware.md), task 7. "ok" for something that is seen on the Push only after a person looked.

| # | Check | Result |
|---|---|---|
| 1 | Push 2 and Push 3 together, 5 minutes | macOS: ok (2026-12-29). 312 seconds, 30.0 a second on both, no frame failed, slowest 54 ms |
| 2 | Pull the cable of one, the other goes on | macOS: ok (2026-12-29). Push 2 out: we say that it is gone. Push 3 goes on, no frame failed |
| 3 | `run` while Live is open: Live keeps its lights | macOS, Push 3: ok (2026-12-29, two runs). Picture and lights of Live stay, 103 and 34 events come in |
| 4 | `run --user-mode`, then start Live | macOS, Push 3: ok (2026-12-29). No black screen. After Live set Live Mode, one new request, and our lights are back. Pads and encoder work. 880 frames, 30.0 a second, none failed, slowest 18 ms |
| 5 | End it with Live open: Live has pads and lights again | macOS, Push 3 (2026-12-29, two runs): the pads play in Live at once. The lights stay dark until User is pressed twice, or Note Mode and then Session Mode. Not solved. When we had the screen, Live takes it back at once after Ctrl-C |
| 6 | `flash` finds the right Push | macOS, Push 2 and Push 3 together: ok (2026-12-29), screens and pads |
| 7 | `ports` with another program, both directions and clock | macOS, Live 12: ok (2026-12-29). Notes in both directions, and start, clock and stop from Live. At first Live was silent, because our notes carried the time 0 (`coremidi_send_timestamped` of midir) |
| 8 | Push 3, External port, cable from out to in | macOS: ok (2026-12-29), each direction through a MIDI interface (iConnectMIDI2+): 5 of 5 notes out, 5 of 5 in. With one cable from out to in, nothing came back. Cause not known |
| 9 | Linux Mint and Windows VM | Windows VM, Push 3: ok (2026-12-29). `list`, picture 29.9 a second, 5 presses of Shift are 11 events, `flash` and Ctrl-C, cable out. `ports` finds our two names, and notes arrive. Linux Mint, Push 3: ok (2026-12-29). `list`, picture 30.0 a second, 5 presses of Shift are 11 events, `flash` and Ctrl-C, cable out, `ports` |
| 10 | Push 2 in the same socket again: same id | macOS: ok (2026-12-29), `port:01-1.4` again |
| 11 | `run --user-mode`: one press of a normal button (for example Shift) shows once | macOS, Push 3, Live open: ok (2026-12-29). 5 presses are 11 events: 10 and the mode. The 16 buttons are blue, Shift lights up, the picture of Live stays. Push 2, Live open: ok too (2026-12-29), also 11 events. Pads were not pressed |
| 12 | Windows, Live open: `run --user-mode` starts, also if Live holds the Live port alone | Windows VM, Push 3: ok (2026-12-29). Live keeps its picture, and shares the Live port with us. 5 presses of Shift are 11 events. Pads were not pressed. At first we stopped with "failed to open device (error 5)": we did not see that Live has the screen |
| 13 | Ctrl-C during `flash --out N`: the pads are dark | macOS: ok (2026-12-29) |
| 14 | `run --user-mode` with the output in a pipe to `tee`, then Ctrl-C: Live Mode is back | macOS, Push 3: ok (2026-12-29). After it, the pads light over the Live port again |

## Add-ons (phase 4)

The checks: [plan of phase 4](../plans/2026-12-30-phase-4-host.md), task 7.

| Check | Result |
|---|---|
| `hello-py`, `hello-js`, `gridseq`, `bcaseq`, `knobs-js`, `arrangement`: picture, controls, dark after Ctrl-C | macOS, Push 3: ok (2026-12-30). `arrangement` reacts late to a press, the old app too |
| `gridseq`, `knobs-js` | macOS, Push 2: ok (2026-12-31) |
| `gridseq` plays a synth, Ctrl-C while it plays | macOS, Push 3: ok (2026-12-30). The note stops |
| `bcaseq` follows a clock from outside | macOS, Push 3: ok (2026-12-30) |
| End the process of an add-on while it plays | macOS, Push 3: ok (2026-12-30). The reason is on the screen |
| `--user-mode`, with Live open first | macOS, Push 3 (2026-12-30): Live keeps the screen. Its lights stay dark until you select another MIDI track in Live |
| `run gridseq --user-mode`, then start Live | macOS, Push 3: ok (2026-12-30). Live does not light the pads for the notes of the add-on |
| First start: the old folder does not change | macOS: ok (2026-12-30). 426 files with the same hash |
| Linux and Windows with a Push | Not tried yet. Phase 8 |

## Examples for add-on authors (phase 5)

| Check | Result |
|---|---|
| `example-python`, `example-node`, `example-go`, `example-rust`: same picture, pads in the color of the knob, Play, dark after Ctrl-C, values back after a restart | macOS: ok (2026-12-31) |
| Linux and Windows with a Push | Not tried yet. Phase 8 |

## Built-in modules (phase 6)

The checks: [plan of phase 6](../plans/2026-12-31-phase-6-modules.md), task 8.

| Check | Result |
|---|---|
| `monitor`, `thru`, `remap`, `beatcount`, `ui-demo` | macOS, Push 3: ok (2026-12-31) |
| `seq` | macOS, Push 3: ok (2026-12-31). In a first run, the pads turned no step on or off. Cause not known. It did not happen again |
| `padpointer`, both pages, with MPE | macOS, Push 3: ok (2026-12-31) |
| `padpointer` with Polyphonic Aftertouch: a firm press selects | macOS, Push 3: ok (2026-12-31). At first it did nothing, because we did not read the message `A0` |
| `monitor`, `seq`, `padpointer` on a Push 2 | Not tried yet |
| Linux and Windows with a Push | Not tried yet. Phase 8 |

## Catalog, mirror and recording (phase 7)

The checks: [plan of phase 7](../plans/2026-12-31-phase-7-catalog-tools.md), task 6.

| Check | Result |
|---|---|
| `catalog`, `install knobs-js`, `run knobs-js` | macOS, Push 3: ok (2026-12-31) |
| `run ui-demo --mirror`: the browser shows the same as the Push, at once | macOS, Push 3: ok (2026-12-31) |
| Close the browser and open it again | macOS, Push 3: ok (2026-12-31). Nothing changes on the Push |
| `run seq --record` with `.mp4` and `.gif` | macOS, Push 3: ok (2026-12-31). Both play at the right speed |
| Linux and Windows with a Push | Not tried yet. Phase 8 |

## Known limits

- Without `--user-mode`, Live and an add-on share the Push. Live lights the pads for notes that arrive on its track, and a press of Play goes to both (seen with `gridseq` and `bcaseq` on 2026-12-30). Use `--user-mode`. We did not try `bcaseq` with it yet.
- Windows: if you close the console window, the lights and User Mode stay on, and notes of an add-on can sound on. Windows ends the program before it can clean up. Use Ctrl-C.
- Windows: `ports` needs ports with our names, because Windows cannot make them for us.
  - loopMIDI: two ports, `PushForward Tethered` and `PushForward Tethered In`.
  - Windows MIDI Services: two pairs, `PushForward Tethered (A)` with `(B)`, and `PushForward Tethered In (A)` with `(B)`. We use the ends `(A)`, other programs use the ends `(B)`. Do not give our two names to the two ends of one pair: then we hear our own notes.
- After User Mode, the lights of Live stay dark until you press User twice. Live sends a light only when it changes, and it does not know that another program changed the mode. Push Hack on the device solves this with button presses that it sends to the Push app. On a computer, we cannot write to the MIDI input that Live reads. We also tried the MIDI identity request (`F0 7E 7F 06 01 F7`) one time, with Live open (2026-12-29). The lights stayed dark, so we removed it.

## App with a window (2026-12-31, macOS, Push 3)

One Push, `ui-demo` with a picture that does not move, 15 seconds:

| Process | Processor time | Memory |
|---|---|---|
| The app | 2 to 2.5 % | 78 to 84 MB |
| `ui-demo` | 0.2 % | 3 to 4 MB |
| The three processes of WebKit | 0 % | 72 MB |

Not measured: a picture that moves all the time, and the program for the terminal beside it.

Windows (virtual machine) and Linux Mint with a Push 3, from GitHub build 52988682375 (2026-12-31): the app worked as expected on both. `knobs-js` did not start on either. The app said that it needs Node.js, and that Node.js is not on this computer.
