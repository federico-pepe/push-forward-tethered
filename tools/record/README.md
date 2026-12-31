# The recorder

This program writes down what the Go app `push-tethered-app` draws and sends. The tests of `crates/push-frame` compare the Rust code with these files. The files are in `crates/push-frame/tests/rec/`.

Do not edit the files. If Rust must do something else on purpose, write that and the reason into the test.

## Make the files again

The recorder uses internal packages of the Go app. Thus it must run in a clone of that app, at commit `5bb4be8`.

1. Clone `push-tethered-app` into a temporary folder and check out `5bb4be8`.
2. Copy `main.go`, `modules.go`, and `cmd/screensim/scenes.go` of the clone, into the new folder `cmd/record` of the clone.
3. Copy the add-ons `hello-py`, `hello-js`, `pta-module-bcaseq`, `pta-module-gridseq`, `pta-module-knobs` and `pta-module-arrangement` into another temporary folder.
4. Set `ARRANGEMENT_ADDR=tcp:127.0.0.1:1`. Then that add-on cannot connect to Live.
5. Run `go run ./cmd/record OUT_DIR SCRIPT_DIR ADDON_DIR...`. `SCRIPT_DIR` is this folder.
6. For `ops.txt` and `scenes.txt`, build with `GOARCH=amd64`. The next section gives the reason.

`go run ./cmd/record OUT_DIR modules` makes only `modules.txt`, for `crates/push-modules/tests/rec/`. It needs no add-ons and no Intel build.

If you set `PICTURES` to a folder, the recorder also writes each picture there as a PNG.

## Intel and ARM

The Go compiler joins a multiplication and an addition into one step on ARM, but not on Intel. The result can differ in the last bit. Six of the recorded pictures differ because of this, all with an `envelope`. The Rust code gives the pictures of Intel on each processor.

## The files

Each line is one JSON array. A hash is FNV-1a with 64 bits, over red, green, blue and alpha of each pixel. Each picture is 960 x 160 and starts black.

| Line | Meaning |
|---|---|
| `["op", NAME, KIND, PARAMS, UNKNOWN, FAILED, HASH]` | One operation. The hash is empty for `styledtext`, because its font differs between computers. `panic`: the Go app ended here |
| `["scene", NAME, OPS, HASH]` | A test picture of `screensim` |
| `["addon", NAME, STEP, OPS, HASH]` | A picture of a real add-on after some presses and turns. Only pictures that differ from the one before |
| `["to_child", LINE]` | A line to an add-on |
| `["from_child", BYTES, LINE, CALLS, ANSWERS]` | A line from an add-on, its bytes as hex, what the app did, and what it answered |
| `["drawn", LINE, OPS, LOGS]` | An answer to `draw`, and the operations that the app got |
| `["module", NAME, STEP, EVENT, OPS, LIGHTS, SENT]` | A built-in module after one event. `EVENT` is the line of the message, `null` for only a picture, or `"close"`. `OPS` and `LIGHTS` are `null` if they are as before. `LIGHTS` has the lit pads and the lit buttons. `NN fps` stands for the pictures a second |

The recorder does not press Play, because the picture then changes with the time. `pta-module-arrangement` shows only its picture without Live.
