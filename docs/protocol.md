# Messages between the app and an add-on

You need this page only if you write an add-on without a helper, for example in another language. For Python, Node, Go and Rust, read [add-ons.md](add-ons.md).

The app starts your program in the folder of the add-on. It writes to your stdin and reads your stdout. Each message is one JSON object on one line, in UTF-8.

- A message with `method` is a call. A message without `method` is an answer.
- A call with an `id` wants an answer with the same `id`: `result` or `error`.
- Write each line at once. If your language keeps output in a buffer, flush it after each line.
- Write nothing else to stdout. What you write to stderr is shown to the user. If your program ends by itself, the app takes the reason from there.
- Ignore fields, methods and events that you do not know. If an unknown call has an `id`, answer with `error`.

## Limits

| What | Limit |
|---|---|
| Answer to `init` | 10 seconds |
| Answer to `close`, and then the end of your program | 2 seconds each. After that, the app ends your program |
| Answer to `draw` | None. After 2 seconds, the Push shows `NAME does not answer` |
| Length of a line from you | 4 MiB |
| Messages that wait because you do not read | 1024. After that, new ones are lost |

## From the app

`init` comes first. `supported_ops` are the drawing operations that the app knows.

```json app
{"id":1,"method":"init","params":{"device":"Push 3","theme":{"white":[255,255,255,255],"select":[24,83,178,255]},"supported_ops":["rect","text"]}}
```

`theme` has these colors: `black`, `white`, `gray`, `dark_gray`, `select`, `dir_color`, `accent`, `on_color`, `off_color`, `crumb_bg`, `crumb_col`, `status_bg`, `status_col`.

`handle` is an event. It has no `id`. Do not wait in it.

```json app
{"method":"handle","params":{"kind":"pad","data":{"note":36,"col":0,"row":0,"channel":1,"velocity":100,"pressed":true}}}
{"method":"handle","params":{"kind":"button","data":{"cc":85,"name":"Play","pressed":true}}}
{"method":"handle","params":{"kind":"encoder","data":{"cc":71,"index":0,"delta":-2,"name":"encoder 1"}}}
{"method":"handle","params":{"kind":"touch","data":{"note":0,"name":"Encoder 1 touch","touched":true}}}
{"method":"handle","params":{"kind":"expression","data":{"channel":1,"kind":"pressure","value":64}}}
{"method":"handle","params":{"kind":"external_midi","data":{"raw":"kDxk"}}}
```

- Pads: `col` and `row` count from the bottom left, 0 to 7. `note` is 36 to 99. With MPE, `channel` changes with each note.
- Encoders: `index` is 0 to 7 above the screen and -1 for the others. `delta` can be more than 1.
- A button without a name has no `name`. An encoder or a touch always has one.
- `expression`: `kind` is `pressure`, `slide` or `bend`. A setting of the Push 3 decides what comes. With MPE, all three come, on the channel of the pad. With Polyphonic Aftertouch, only `pressure` comes, on channel 1. It does not say which pad.
- `external_midi` comes from other programs. `raw` is base64. It needs `"needs_midi_in": true` in the manifest.

`draw` asks for one picture. The next `draw` comes after your answer.

```json app
{"id":2,"method":"draw"}
```

`close` is the last message. Turn off your lights, answer, and end.

```json app
{"id":3,"method":"close"}
```

If stdin ends without `close`, the app is gone. End too.

## From the add-on

Answers. `failed` is the number of operations that you could not make.

```json add-on
{"id":1,"result":{}}
{"id":2,"result":{"ops":[{"kind":"rect","params":{"x":0,"y":0,"w":960,"h":160,"c":{"R":255,"G":64,"B":50,"A":255}}}],"failed":0}}
{"id":1,"error":"needs a cat"}
```

Lights and lines for the user never get an answer. `colour` and `brightness` are both a number of the palette, 0 to 127. 0 is off. `brightness` has this name for old add-ons only.

```json add-on
{"method":"set_pad","params":{"note":36,"colour":11}}
{"method":"set_button","params":{"cc":85,"brightness":120}}
{"method":"log","params":{"message":"hello"}}
```

MIDI to other programs. It needs `"needs_midi_out": true` in the manifest. `ch` is 1 to 16. With an `id`, you get an answer and see when a call was refused.

```json add-on
{"id":10,"method":"send_note","params":{"ch":1,"note":60,"vel":100}}
{"id":11,"method":"note_off","params":{"ch":1,"note":60}}
{"id":12,"method":"send_cc","params":{"ch":1,"cc":74,"val":64}}
{"id":13,"method":"send_clock"}
{"id":14,"method":"send_start"}
{"id":15,"method":"send_continue"}
{"id":16,"method":"send_stop"}
```

One JSON document for each add-on and each Push. You can ask for it before you answer `init`.

```json add-on
{"id":20,"method":"store_get"}
{"id":21,"method":"store_set","params":{"doc":{"values":[1,2,3]}}}
```

The answer to `store_get` has no `doc` if nothing was saved. It is an `error` if the file is damaged. In this case, do not call `store_set`: a person can still repair the file.

```json app
{"id":20,"result":{"doc":{"values":[1,2,3]}}}
{"id":20,"result":{}}
{"id":20,"error":"the saved document is damaged"}
```

## Drawing operations

The screen is 960 x 160. An operation is `{"kind": ..., "params": {...}}`. They are drawn in order. Text is ASCII only.

- Positions and sizes are whole numbers: `120`, not `120.0`.
- A color is `{"R":255,"G":64,"B":50,"A":255}`.
- A number that JSON does not have (NaN, infinite) makes the whole message bad. Leave such an operation out, and count it in `failed`.

| Kind | Parameters |
|---|---|
| `rect`, `border` | `x`, `y`, `w`, `h`, `c` |
| `hline`, `vline` | `x`, `y`, `n`, `c` |
| `text` | `x`, `baseline`, `s`, `c`, `scale` (you can leave it out) |
| `styledtext` | `x`, `baseline`, `s`, `c`, `weight`, `size`. Only for old add-ons |
| `meter`, `meterv` | `x`, `y`, `w`, `h`, `frac`, `fg`, `bg` |
| `arc` | `cx`, `cy`, `r`, `frac`, `c` |
| `knob`, `knobfull`, `knobarc` | `cx`, `cy`, `r`, `k` |
| `fader` | `x`, `y`, `w`, `h`, `k` |
| `header` | `y`, `w`, `h`, `s` |
| `statusbar` | `y`, `w`, `h`, `s`, `is_error` |
| `breadcrumb` | `y`, `w`, `breadcrumb`, `status` |
| `list` | `view`, `y`, `w`, `row_h`, `max_y` |
| `hlist` | `view`, `y`, `w`, `h`, `col_w`, `max_x` |
| `kvrows` | `y`, `w`, `row_h`, `label_w`, `max_y`, `rows` |
| `botstrip` | `y`, `w`, `col_w`, `h`, `buttons` (8), `hint` |
| `touchheader` | `cols` |
| `padgrid` | `x`, `y`, `cell`, `colors` (rows of colors, row 0 at the bottom) |
| `envelope` | `x`, `y`, `w`, `h`, `points`, `c` |

`image` is in `supported_ops` too, but no add-on can use it. The built-in modules cannot either: they use these messages too.

The parts have names that start with a big letter. You can leave out each of them.

| Part | Fields |
|---|---|
| `k` | `Label`, `Value`, `Min`, `Max`, `Color`, `ValueScale`, `Bipolar` |
| `view` | `Rows` (`list`) or `Cols` (`hlist`), `Cursor`, `Scroll`, `Breadcrumb`, `Status`, `EmptyText` |
| One of `Rows` or `Cols` | `Text`, `Bg`, `TextCol` |
| One of `rows` in `kvrows` | `Label`, `Value`, `ValueCol` |
| One of `buttons` | `Label`, `State` (0 neutral, 1 on, 2 off, 3 confirm), `Group`, `Color` |
| One of `cols` in `touchheader` | `Col`, `Label`, `Toggle`, `On`, `Name`, `Value`, `ValueColor` |
