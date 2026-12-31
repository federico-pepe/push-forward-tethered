#!/usr/bin/env python3
"""Turn a knob: it is selected. Press a pad: it lights up in the color of that knob. Play is on or off.

The same add-on is there in Node, Go and Rust. pushforward.py is a copy of helpers/python.
"""

import pushforward as pf

NAMES = ["red", "orange", "yellow_lt", "green", "sky", "blue", "violet", "pink_hot"]


class Example:
    def __init__(self):
        self.values = [50] * 8
        self.selected = 0
        self.last = None
        self.playing = False

    def start(self, push):
        values = push.saved.get("values") if isinstance(push.saved, dict) else None
        if isinstance(values, list) and len(values) == 8 and all(isinstance(v, int) for v in values):
            self.values = values

    def event(self, push, e):
        if e.kind == "encoder" and 0 <= e.index < 8:
            self.selected = e.index
            self.values[e.index] = min(100, max(0, self.values[e.index] + e.delta))
        elif e.kind == "pad":
            self.last = (e.col, e.row)
            if e.pressed:
                push.pad(e.col, e.row, NAMES[self.selected])
            else:
                push.pad(e.col, e.row, "off")
        elif e.kind == "button" and e.name == "Play" and e.pressed:
            self.playing = not self.playing
            push.button("Play", "white" if self.playing else "off")

    def draw(self, push, frame):
        white = pf.rgb("white")
        frame.header(0, 960, 20, "Example")
        for i, name in enumerate(NAMES):
            x = i * 120
            if i == self.selected:
                frame.border(x + 2, 24, 116, 106, pf.rgb(name))
            knob = pf.Knob("KNOB %d" % (i + 1), self.values[i], 0, 100, color=pf.rgb(name))
            frame.knob_arc(x + 60, 74, 26, knob)
        pad = "press a pad" if self.last is None else "pad %d, %d" % self.last
        frame.text(8, 150, pad, white)
        frame.text(848, 150, "playing" if self.playing else "stopped", white)

    def close(self, push):
        push.save({"values": self.values})


pf.run(Example())
