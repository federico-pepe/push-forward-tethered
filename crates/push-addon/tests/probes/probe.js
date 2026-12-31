// The same as src/bin/probe.rs.
"use strict";

const { execSync } = require("node:child_process");
const pf = require("../../../../helpers/node/pushforward.js");

const mode = process.argv[2] ?? "";
let pictures = 0;

pf.run({
  start(push) {
    const name = push.saved ? push.saved.name : "nothing";
    push.log(`start ${push.device} ${name} ${+push.supports("knob")} ${+push.supports("cube")}`);
    const { R, G, B, A } = push.theme.white;
    push.log(`white ${R} ${G} ${B} ${A}`);
    push.pad(0, 0, "green");
    push.pad(7, 7, 5);
    push.button("Play", 122);
    push.button(20, "red");
    if (mode === "refuse") throw new pf.Refused("needs a cat");
    if (mode === "crash") {
      push.save({ name: "x".repeat(400_000) });
      throw new Error("lost the cat");
    }
    if (mode === "async") return Promise.resolve();
    if (mode === "clock") setInterval(() => push.clock(), 1);
    if (mode === "print") {
      console.log("hello");
      execSync("echo hello", { stdio: ["ignore", process.stderr, process.stderr] });
    }
  },

  event(push, e) {
    switch (e.kind) {
      case "pad":
        push.log(`pad ${e.note} ${e.col} ${e.row} ${e.channel} ${e.velocity} ${+e.pressed}`);
        push.pad(e.col, e.row, e.pressed ? 9 : 0);
        if (e.pressed) push.note(1, e.note, e.velocity + 0.5);
        else push.noteOff(1, e.note);
        break;
      case "button":
        push.log(`button ${e.cc} ${e.name} ${+e.pressed}`);
        if (e.pressed) {
          push.cc(16, e.cc, 127);
          push.start();
          push.clock();
          push.stop();
          push.resume();
        } else {
          push.dark();
        }
        break;
      case "encoder":
        push.log(`encoder ${e.cc} ${e.index} ${e.delta} ${e.name}`);
        push.save({ name: `\u00fc "${e.name}"`, delta: e.delta });
        break;
      case "touch":
        push.log(`touch ${e.note} ${e.name} ${+e.touched}`);
        break;
      case "expression":
        push.log(`expression ${e.channel} ${e.what} ${e.value}`);
        break;
      case "external_midi":
        push.log(`external_midi ${[...e.raw].join(",")}`);
        break;
    }
  },

  draw(push, f) {
    push.pad(3, 3, Math.floor(pictures / 10));
    const red = pf.rgb("red"), sky = pf.rgb(16), white = push.theme.white;
    const k = { label: "CUT", value: 12.5, min: -50, max: 50, color: sky, valueScale: 2, bipolar: true };
    const all = [
      () => f.text(8, 80, 'a "b" <c> & \\', red),
      () => f.textScaled(8, 80, "big", red, 3),
      () => f.styledText(8, 80, "old", red, 700, 22.5),
      () => f.rect(1, 2, 3.7, 4, red),
      () => f.border(1, 2, 3, 4, red),
      () => f.hline(-5.5, 6, 7, red),
      () => f.vline(5, 6, 7, red),
      () => f.meter(1, 2, 3, 4, 0.25, red, sky),
      () => f.meterV(1, 2, 3, 4, 1, red, sky),
      () => f.arc(60, 70, 20, 0.75, red),
      () => f.knob(60, 70, 20, k),
      () => f.knobFull(60, 70, 20, k),
      () => f.knobArc(60, 70, 20, k),
      () => f.fader(1, 2, 30, 100, { label: "VOL" }),
      () => f.list({
        rows: [{ text: "one", bg: sky, textCol: white }, { text: "two", textCol: white }],
        cursor: 1.5, breadcrumb: "A > B", status: "ok", emptyText: "none",
      }, 20, 480, 20, 140),
      () => f.hlist({ cols: [{ text: "one", bg: sky, textCol: white }], emptyText: "none" }, 20, 960, 100, 120, 900),
      () => f.header(0, 960, 20, "title"),
      () => f.statusBar(140, 960, 20, "bad", true),
      () => f.breadcrumb(0, 960, "A > B", "saved"),
      () => f.kvRows(20, 480, 20, 100, 140, [{ label: "BPM", value: 120, valueCol: red }, { label: "A" }]),
      () => f.botStrip(140, 960, 120, 20, [
        { label: "On", state: pf.ON, group: 1.5, color: red },
        { label: "Sure?", state: pf.CONFIRM },
      ], "hint"),
      () => f.touchHeader([
        { col: 2.5, label: "Mute", toggle: true, on: true, name: "Vol", value: "-3 dB", valueColor: sky },
        { col: 5 },
      ]),
      () => f.padGrid(700, 10, 16, [[red, sky], [sky]]),
      () => f.envelope(1, 2, 300, 100, [0, 0.5, 1], red),
      () => {
        f.arc(1, 2, 3, NaN, red);
        f.meter(1, 2, 3, 4, Infinity, red, sky);
        f.rect(0, 0, 9, 9, sky);
      },
    ];
    all[pictures]?.();
    pictures += 1;
  },

  close(push) {
    if (mode === "much") {
      for (let n = 0; n < 5000; n++) push.log(`line ${n}`);
    }
    push.log("close");
    push.save({ name: "end" });
  },
});
