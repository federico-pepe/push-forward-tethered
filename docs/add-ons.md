# Write an add-on

An add-on is a folder with a `manifest.json` and a program. The app starts the program, gives it what happens on the Push, and shows its pictures and lights. You can write it in any language. For Python, Node, Go and Rust there is a helper that does the messages for you.

## Start

1. Copy the example of your language from [examples/](../examples): `example-python`, `example-node`, `example-go` or `example-rust`.
2. Change `id` and `name` in `manifest.json`.
3. For Go and Rust, build the program into the path that `exec_platforms` names. `sh examples/build.sh` does this for the examples.
4. Install it: `push-forward-tethered install PATH`. After a change, add `--replace`.
5. Run it: `push-forward-tethered run ID`. If Live is open, add `--user-mode`.

| Language | Needs | The helper |
|---|---|---|
| Python | 3.9 or newer | Copy [pushforward.py](../helpers/python/pushforward.py) into your add-on |
| Node | 18 or newer | Copy [pushforward.js](../helpers/node/pushforward.js) into your add-on |
| Go | 1.22 or newer | The module in [helpers/go](../helpers/go). The user needs no Go |
| Rust | 1.92 or newer | The crate [push-addon](../crates/push-addon). The user needs no Rust |

The helpers for Go and Rust are not published as packages yet. So Go and Rust find their helper only in a clone of it. In your copy of the example, change this:

- Go: in `go.mod`, the path after `=>` to the folder `helpers/go` of your clone.
- Rust: in `Cargo.toml`, the `path` to the folder `crates/push-addon` of your clone. Then add a line `[workspace]` at the end of the file, so that your add-on does not belong to the workspace of this repo.

Larger examples in Rust are the [built-in modules](modules.md).

## manifest.json

| Field | What it is |
|---|---|
| `id` | Letters, digits, `.`, `_`, `-`. At most 64. It is also the name of the folder. The ids of the [built-in modules](modules.md) are not free |
| `name`, `version`, `description`, `author` | Shown to the user. `name` must be there |
| `exec` | How to start it, for example `python3 run.py` or `node run.js` |
| `exec_platforms` | One command for each system: `darwin/arm64`, `darwin/amd64`, `linux/amd64`, `linux/arm64`, `windows/amd64`. If you use it, `exec` counts for nothing, and the add-on does not start on a system that is not there |
| `needs_midi_out` | `true`: you send MIDI. Without a port, the add-on does not start |
| `needs_midi_in` | `true`: you get `external_midi` |

On Windows, Python is often `python`, without a `python3`. So the manifest of `example-python` names a command for each system.

## The four functions

Leave out what you do not need. They never run at the same time.

| Function | When |
|---|---|
| `start(push)` | Once. `push.saved` is there already |
| `event(push, e)` | For each event |
| `draw(push, frame)` | Up to 30 times a second. `frame` is empty, 960 x 160 |
| `close(push)` | At the end. Save here. The lights go off after it by themselves |

Do not wait in them: while you wait, no picture and no event gets through. For a clock, start a thread, a goroutine or a timer. In Python, the thread must have `daemon=True`, or your program does not end. In Node, none of the four can be `async`.

To refuse the start, for example because a device is missing, give a text that says why:

- Python: `raise pf.Refused("...")`
- Node: `throw new pf.Refused("...")`
- Go: return an error
- Rust: return `Err("...".into())`

Do not catch your own mistakes. If your program ends with an error, the Push shows the reason and turns off the lights.

## Events

| `e.kind` | Fields |
|---|---|
| `pad` | `col`, `row` (from the bottom left, 0 to 7), `pressed`, `velocity`, `note`, `channel` |
| `button` | `name`, `cc`, `pressed` |
| `encoder` | `index` (0 to 7 above the screen, -1 for the others), `delta`, `name`, `cc` |
| `touch` | `name`, `note`, `touched` |
| `expression` | `what` (`pressure`, `slide`, `bend`), `channel`, `value`. Many a second |
| `external_midi` | `raw`: the bytes |

Go has the same fields with a big letter, and `CC`. Rust has the enum `Event`.

## Lights

- `push.pad(col, row, color)` and `push.button(name, color)`. `color` is a name or a number of the palette. `"off"` and 0 turn it off.
- Only changes go to the Push. So you can set all 64 pads in each `draw`.
- `push.dark()` turns off all of them.
- The names of colors and buttons are at the top of each helper, in the tables. A name that is not there ends your add-on with an error.
- Push 2 and Push 3 do not have the same buttons. `push.device` is `"Push 2"` or `"Push 3"`.
- **Many buttons are white only.** There the number says how bright. `"white"` works on all buttons. On Push 3, only the 16 buttons at the screen and the 8 at the right of the pads have colors. Push 2 has them on Play, Record, Automate, Mute, Solo and Stop Clip too.

## Pictures

The functions of `frame` have the same arguments in the same order in each language. Node writes them as `knobArc`, Go as `KnobArc`, Python and Rust as `knob_arc`.

| Function | What it draws |
|---|---|
| `text(x, baseline, s, c)`, `text_scaled(..., scale)` | Text. The letters stand on `baseline` |
| `rect(x, y, w, h, c)`, `border(x, y, w, h, c)` | Filled, or 1 pixel wide |
| `hline(x, y, n, c)`, `vline(x, y, n, c)` | `n` pixels to the right, or down |
| `meter(x, y, w, h, frac, fg, bg)`, `meter_v(...)` | `frac` 0 to 1, from the left, or from the bottom |
| `arc(cx, cy, r, frac, c)` | A part of a circle, from 12 o'clock |
| `knob(cx, cy, r, k)`, `knob_full`, `knob_arc` | A ring that fills, a circle with a pointer, a ring that is open at the bottom |
| `fader(x, y, w, h, k)` | A bar with a handle |
| `header(y, w, h, s)`, `status_bar(y, w, h, s, is_error)` | A bar with a title, or with a message |
| `breadcrumb(y, w, breadcrumb, status)` | Where you are. `status` is shown in its place |
| `list(view, y, w, row_h, max_y)`, `hlist(view, y, w, h, col_w, max_x)` | A list with a cursor, from the top, or from the left |
| `kv_rows(y, w, row_h, label_w, max_y, rows)` | Rows with a label and a value |
| `bot_strip(y, w, col_w, h, buttons, hint)` | The names of the 8 buttons below the screen |
| `touch_header(cols)` | Dims the picture and shows columns over it. Call it last |
| `pad_grid(x, y, cell, colors)` | `colors[row][col]`, row 0 at the bottom |
| `envelope(x, y, w, h, points, c)` | A line through points, 0 to 1 |
| `styled_text(...)` | Only for old add-ons |

Some arguments have parts. Leave out what you do not need. A color that is missing is the one of the app.

| Part | For | Fields |
|---|---|---|
| Knob | `knob`, `knob_full`, `knob_arc`, `fader` | `label`, `value`, `min`, `max`, `color`, `value_scale` (size of the number), `bipolar` (`knob_arc` fills from the middle) |
| ListView | `list` | `rows`, `cursor`, `scroll`, `breadcrumb`, `status` (shown in place of `breadcrumb`), `empty_text` (shown without rows) |
| HListView | `hlist` | The same, with `cols` in place of `rows` |
| ListRow | One of `rows` or `cols` | `text`, `bg`, `text_col` |
| KvRow | One row of `kv_rows` | `label`, `value`, `value_col` |
| SoftButton | One of 8 in `bot_strip` | `label`, `state` (neutral, on, off, confirm), `group` (the same number: a line in the same color), `color` |
| HeaderCol | One column of `touch_header` | `col` (0 to 7), `label`, `toggle` and `on` (shows an On/Off box), `name`, `value`, `value_color` |

The same knob in each language:

```python
frame.knob(60, 70, 26, pf.Knob("CUT", 30, 0, 100, color=pf.rgb("sky")))
```

```js
frame.knob(60, 70, 26, { label: "CUT", value: 30, min: 0, max: 100, color: pf.rgb("sky") });
```

```go
frame.Knob(60, 70, 26, pf.Knob{Label: "CUT", Value: 30, Max: 100, Color: pf.RGB("sky")})
```

```rust
let k = Knob { label: "CUT".into(), value: 30.0, max: 100.0, color: rgb("sky"), ..Knob::default() };
frame.knob(60, 70, 26, k);
```

Node writes the fields as `valueScale`, Go as `ValueScale`. The states are `pf.ON` in Python and Node, `pf.On` in Go, and `State(SoftButtonState::On)` in Rust.

- `rgb("sky")` gives a color of the palette for the screen. `push.theme` has the colors of the app, for example `push.theme.select`.
- Text is ASCII only. The font has no other letters.
- Each of the 8 encoders and buttons at the screen has 120 pixels below or above it.
- To see a picture without a Push, write the answer to `draw` into a file: `cargo run -p screensim -- -ops FILE.json -out FILE.png`.

## MIDI

| Function | What it sends |
|---|---|
| `note(ch, note, vel)`, `note_off(ch, note)`, `cc(ch, cc, val)` | `ch` is 1 to 16 |
| `clock()`, `start()`, `resume()`, `stop()` | MIDI clock, 24 for each quarter note, and Start, Continue, Stop |

They are functions of `push`. In Rust, `push.midi()` gives them, and you can take that to another thread. If the app refuses a call, the reason is in the log, at most once in 5 seconds. In Rust, your add-on also hears of each one in `refused(push, method, why)`, for example to show it on the screen. The other helpers do not have this yet.

## Save

`push.save(doc)` keeps one JSON document for this add-on and this Push. At the next start it is in `push.saved`. The first time, `push.saved` is empty.

If the file is damaged, the add-on starts without it, and `save` does nothing in this run. A line in the log says so. So a person can still repair the file.

A document can have at most 4 MiB. A longer one ends the add-on.

Another version of your add-on can have saved something else. So look at the shape of `push.saved` before you use it, as the examples do.

In Rust, `saved` and `save` are JSON text. The example uses `serde_json` for it. If the text is JSON but not what you expect, call `push.no_document(why)`: then nothing is written over it in this run.

Do not keep your own files outside your folder. An update keeps files that only the old version has.

## Mistakes that are easy to make

| What you see | Why |
|---|---|
| Lines `not a message` in the log | A print to stdout in Rust, or from a program that Node, Go or Rust started. Use `eprintln!`, and give the other program another stdout. In Python, Node and Go, a print goes to stderr after `run` has started, but not before |
| Presses or pictures are missing | A program that you started in Rust reads your stdin. Give it `Stdio::null()` |
| A button lights up white, not in your color | It is white only. See "Lights" |
| Boxes in the text | Letters that are not ASCII |
| Pads show the notes of a Live track | The Push is in Live Mode. Use `--user-mode` |
| `NAME does not answer` | One of your functions waits |

Another language? Read [protocol.md](protocol.md).
