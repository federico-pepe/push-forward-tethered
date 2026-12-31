#!/usr/bin/env node
// Turn a knob: it is selected. Press a pad: it lights up in the color of that knob. Play is on or off.
//
// The same add-on is there in Python, Go and Rust. pushforward.js is a copy of helpers/node.
"use strict";

const pf = require("./pushforward.js");

const NAMES = ["red", "orange", "yellow_lt", "green", "sky", "blue", "violet", "pink_hot"];

let values = new Array(8).fill(50);
let selected = 0;
let last = null;
let playing = false;

pf.run({
  start(push) {
    const saved = push.saved?.values;
    if (Array.isArray(saved) && saved.length === 8 && saved.every(Number.isInteger)) values = saved;
  },

  event(push, e) {
    if (e.kind === "encoder" && e.index >= 0 && e.index < 8) {
      selected = e.index;
      values[e.index] = Math.min(100, Math.max(0, values[e.index] + e.delta));
    } else if (e.kind === "pad") {
      last = [e.col, e.row];
      push.pad(e.col, e.row, e.pressed ? NAMES[selected] : "off");
    } else if (e.kind === "button" && e.name === "Play" && e.pressed) {
      playing = !playing;
      push.button("Play", playing ? "white" : "off");
    }
  },

  draw(push, frame) {
    const white = pf.rgb("white");
    frame.header(0, 960, 20, "Example");
    NAMES.forEach((name, i) => {
      const x = i * 120;
      const color = pf.rgb(name);
      if (i === selected) frame.border(x + 2, 24, 116, 106, color);
      frame.knobArc(x + 60, 74, 26, { label: `KNOB ${i + 1}`, value: values[i], min: 0, max: 100, color });
    });
    frame.text(8, 150, last ? `pad ${last[0]}, ${last[1]}` : "press a pad", white);
    frame.text(848, 150, playing ? "playing" : "stopped", white);
  },

  close(push) {
    push.save({ values });
  },
});
