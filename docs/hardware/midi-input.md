# Controls

The Push sends its controls as MIDI, as soon as you open the port. Measured on macOS on 2026-08-20 and 2026-08-25, on all systems on 2026-12-29. Code: `crates/push-tether/src/event.rs` and `mode.rs`. All numbers with their names: `push-map` in PushForward, and [push3-button-map.md](https://github.com/keremimo/push-forward/blob/main/docs/push3-button-map.md).

## Ports

| Port | macOS and Linux | Windows, in | Windows, out |
|---|---|---|---|
| Live | `Ableton Push 3 Live Port` | `Ableton Push 3 MIDI` | `Ableton Push 3 MIDI` |
| User | `Ableton Push 3 User Port` | `MIDIIN2 (Ableton Push 3 MIDI)` | `MIDIOUT2 (Ableton Push 3 MIDI)` |
| External, only Push 3 | `Ableton Push 3 External Port` | `MIDIIN3 (Ableton Push 3 MIDI)` | `MIDIOUT3 (Ableton Push 3 MIDI)` |

- Linux (ALSA) puts the name of the device before it and an address after it: `Ableton Push 3:Ableton Push 3 Live Port 28:0`. The address can change.
- Windows keeps only 31 characters of a name, so the end can be missing. Some libraries put a number after it.
- Two Pushes of the same model have the same names.
- The External port is the MIDI sockets of the Push 3, and has nothing to do with [xPort](xport.md).

## Messages

All on channel 1, but for MPE:

| Control | Message | Values |
|---|---|---|
| Pad | Note 36 to 99, from bottom left to top right | Velocity |
| Button | Controller | 127 pressed, 0 released |
| Encoder 1 to 8, volume, tempo, jog wheel | Controller 71 to 78, 79, 14, 70 | 1 is one step to the right, 127 is one step to the left. A fast turn gives up to 11 steps in one message |
| Finger on an encoder | Note 0 to 7, volume 8, tempo 10 | 127 on, 0 off |
| Finger on the jog wheel, touch strip, center of the D-pad | Note 11, 12, 13 | 127 on, 0 off |
| Position on the touch strip | Pitch bend | |

The Push also sends Active Sensing (`FE`) about 37 times in a second. Drop it before you look at the rest of a byte. Else it looks like SysEx.

## Pressure and MPE

The user chooses this in the settings of the Push 3. No message tells you the choice, and Live has no part in it (2026-08-25). So an add-on must work with both. A Push 2 has no MPE.

| Setting | A pad sends |
|---|---|
| MPE | Its note on one of the channels 2 to 16. On this channel also pressure (`D0`), slide (controller 74) and pitch bend |
| Polyphonic Aftertouch | Its note on channel 1, and pressure for this note (`A0`) (2026-12-31) |

- Look at the channel first, then at the number. Controller 74 on channel 1 is encoder 4, and on the other channels it is slide.
- Slide is the position in one pad, not in the grid. At the edge to the next pad it starts again.
- Pitch bend uses only a small part of its range when a finger stays in one pad. The numbers are not measured.
- Pressure on channel 1 as `D0` was also seen (2026-08-25). It does not say which pad it is for.

## Live Mode and User Mode

The Push is in one of two modes. The pads and lights are only on the port of the mode.

| | Bytes |
|---|---|
| To User Mode | `F0 00 21 1D 01 01 0A 01 F7` |
| To Live Mode | `F0 00 21 1D 01 01 0A 00 F7` |

- Send it on the Live port or the User port. The Push answers with the same bytes on both.
- The button **User** changes nothing by itself. It sends controller 59, and a program must send the message.
- Our notes on buttons differ. On 2026-08-20 they came on both ports in each mode. On 2026-10-07 they came only on the port of the mode. The app takes them from the port of the mode, which is right in both cases.
- Send no other command of this kind. The ones beside it switch the power and the host mode.
