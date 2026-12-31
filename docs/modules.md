# The built-in modules

These seven add-ons are a part of the app. You do not install them: `push-forward-tethered run monitor`. `push-forward-tethered add-ons` shows the list.

Each one runs as a program of its own, as an add-on does. If it stops, the app goes on, and the Push shows the reason. Their source is also the example for an add-on in Rust: [crates/push-modules/src](../crates/push-modules/src).

An add-on that you install cannot have the id of a module.

| Id | What it is for | Needs |
|---|---|---|
| `monitor` | See all that the Push sends | |
| `thru` | Test the way to other programs | MIDI out |
| `remap` | Choose what each control sends | MIDI out |
| `seq` | A small step sequencer | MIDI out. A clock from outside, if you like |
| `beatcount` | Test a MIDI clock from outside | MIDI in |
| `padpointer` | The pads as a pointer | For fine moves: a Push 3 with its pads in MPE |
| `ui-demo` | See what an add-on can draw | |

## monitor

Shows pads, buttons, encoders and touches as they arrive. A held pad lights up. The data of a finger that moves on a pad (MPE) is only counted, because there is too much of it. Each start begins with an empty list.

## thru

- A pad sends its note, 36 to 99, on channel 1. This is also so with MPE.
- Encoders 1 to 8 send CC 1 to 8. Each has a position from 0 to 127 and starts at 64.
- A button sends its own CC number: 127 when you press it, 0 when you release it.

Encoder 3 and the button Tap Tempo both send CC 3.

If a message cannot be sent, the bar at the bottom shows the reason.

## remap

Without rules, it sends the same as `thru`. To make a rule:

1. Press button 1 below the screen (REMAP).
2. Touch the control: press a pad or a button, or turn an encoder.
3. Turn encoders 1 to 5: type (CC or note), channel, number, minimum, maximum.
4. Press button 8 (SAVE). Button 7 (CLEAR) removes the rule. Button 1 (CANCEL) changes nothing.
5. Choose the next control, or press button 1 to stop.

If the minimum is above the maximum, a pad or a button works the other way round. An encoder keeps its direction. Buttons 1, 7 and 8 below the screen belong to the editor and send nothing.

You can also write the rules by hand. End the module first. The file is `remap-DEVICE.json` in the folder `modules` of the settings:

```json
{"overrides":{"note:40":{"out_type":"note","out_ch":1,"out_num":45,"out_min":20,"out_max":100}}}
```

`note:40` is a pad, `cc:71` an encoder or a button. If a value is not allowed, the module starts without rules and saves nothing, so that you can repair the file. The terminal shows what is wrong.

An encoder with a rule for a note sends a note for each turn. The note ends at the value 0, or when the module ends.

## seq

Each column is a step, each row a note, from C (60) at the bottom. A pad turns its step on or off. Play starts and stops. Encoder 1 is the tempo, 40 to 240 BPM. The pattern and the tempo are there after a restart.

If a MIDI clock comes from another program, `seq` follows it, and its Start, Continue and Stop. The title then shows `EXT CLOCK`. If no clock comes for 2 seconds, `seq` goes on with its own tempo.

Its own clock moves with the pictures. A step can thus be up to 33 ms late. A clock from outside does not have this limit.

## beatcount

Shows the beat, 1 to 4, on the pads. It counts 24 clocks for each beat. MIDI Start begins again at 1. In Live, select our port `PushForward Tethered In` as an output with Sync.

## padpointer

D-Pad left and right change the page.

- **menu**: the row of the pad points at an item. A firm press selects it.
- **crosshair**: the pads are the screen. With MPE, the pointer also follows the finger on its pad. A firm press shows a ring.

## ui-demo

Eight pages. D-Pad left and right change the page, the encoders change the values. To see a page without a Push: `cargo run -p screensim -- -module ui-demo -page 3 -out a.png`.
