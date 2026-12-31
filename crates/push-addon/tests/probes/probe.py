"""The same as src/bin/probe.rs."""

import os
import subprocess
import sys
import threading
import time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../../helpers/python"))
sys.dont_write_bytecode = True
import pushforward as pf  # noqa: E402

mode = sys.argv[1] if len(sys.argv) > 1 else ""


class Probe:
    pictures = 0

    def start(self, push):
        name = push.saved["name"] if push.saved else "nothing"
        push.log("start %s %s %d %d" % (push.device, name, push.supports("knob"), push.supports("cube")))
        w = push.theme.white
        push.log("white %d %d %d %d" % (w["R"], w["G"], w["B"], w["A"]))
        push.pad(0, 0, "green")
        push.pad(7, 7, 5)
        push.button("Play", 122)
        push.button(20, "red")
        if mode == "refuse":
            raise pf.Refused("needs a cat")
        if mode == "crash":
            push.save({"name": "x" * 400_000})
            raise RuntimeError("lost the cat")
        if mode == "program":
            subprocess.Popen([sys.executable, "-c", "import sys; sys.stdin.read()"])
            time.sleep(0.3)
        if mode == "clock":
            threading.Thread(target=self.clock, args=(push,), daemon=True).start()
        if mode == "print":
            print("hello")
            os.system("echo hello")

    def clock(self, push):
        while True:
            push.clock()
            time.sleep(0.001)

    def event(self, push, e):
        if e.kind == "pad":
            push.log("pad %d %d %d %d %d %d" % (e.note, e.col, e.row, e.channel, e.velocity, e.pressed))
            push.pad(e.col, e.row, 9 if e.pressed else 0)
            if e.pressed:
                push.note(1, e.note, e.velocity + 0.5)
            else:
                push.note_off(1, e.note)
        elif e.kind == "button":
            push.log("button %d %s %d" % (e.cc, e.name, e.pressed))
            if e.pressed:
                push.cc(16, e.cc, 127)
                push.start()
                push.clock()
                push.stop()
                push.resume()
            else:
                push.dark()
        elif e.kind == "encoder":
            push.log("encoder %d %d %d %s" % (e.cc, e.index, e.delta, e.name))
            push.save({"name": '\u00fc "%s"' % e.name, "delta": e.delta})
        elif e.kind == "touch":
            push.log("touch %d %s %d" % (e.note, e.name, e.touched))
        elif e.kind == "expression":
            push.log("expression %d %s %d" % (e.channel, e.what, e.value))
        elif e.kind == "external_midi":
            push.log("external_midi " + ",".join(map(str, e.raw)))

    def draw(self, push, f):
        push.pad(3, 3, self.pictures // 10)
        red, sky, white = pf.rgb("red"), pf.rgb(16), push.theme.white
        k = pf.Knob("CUT", 12.5, -50, 50, color=sky, value_scale=2, bipolar=True)
        pictures = [
            lambda: f.text(8, 80, 'a "b" <c> & \\', red),
            lambda: f.text_scaled(8, 80, "big", red, 3),
            lambda: f.styled_text(8, 80, "old", red, 700, 22.5),
            lambda: f.rect(1, 2, 3.7, 4, red),
            lambda: f.border(1, 2, 3, 4, red),
            lambda: f.hline(-5.5, 6, 7, red),
            lambda: f.vline(5, 6, 7, red),
            lambda: f.meter(1, 2, 3, 4, 0.25, red, sky),
            lambda: f.meter_v(1, 2, 3, 4, 1, red, sky),
            lambda: f.arc(60, 70, 20, 0.75, red),
            lambda: f.knob(60, 70, 20, k),
            lambda: f.knob_full(60, 70, 20, k),
            lambda: f.knob_arc(60, 70, 20, k),
            lambda: f.fader(1, 2, 30, 100, pf.Knob("VOL")),
            lambda: f.list(pf.ListView([pf.ListRow("one", sky, white), pf.ListRow("two", text_col=white)], 1.5, 0,
                                       "A > B", "ok", "none"), 20, 480, 20, 140),
            lambda: f.hlist(pf.HListView([pf.ListRow("one", sky, white)], empty_text="none"), 20, 960, 100, 120, 900),
            lambda: f.header(0, 960, 20, "title"),
            lambda: f.status_bar(140, 960, 20, "bad", True),
            lambda: f.breadcrumb(0, 960, "A > B", "saved"),
            lambda: f.kv_rows(20, 480, 20, 100, 140, [pf.KvRow("BPM", 120, red), pf.KvRow("A")]),
            lambda: f.bot_strip(140, 960, 120, 20, [pf.SoftButton("On", pf.ON, 1.5, red),
                                                    pf.SoftButton("Sure?", pf.CONFIRM)], "hint"),
            lambda: f.touch_header([pf.HeaderCol(2.5, "Mute", True, True, "Vol", "-3 dB", sky), pf.HeaderCol(5)]),
            lambda: f.pad_grid(700, 10, 16, [[red, sky], [sky]]),
            lambda: f.envelope(1, 2, 300, 100, [0, 0.5, 1], red),
            lambda: (f.arc(1, 2, 3, float("nan"), red), f.meter(1, 2, 3, 4, float("inf"), red, sky),
                     f.rect(0, 0, 9, 9, sky)),
        ]
        if self.pictures < len(pictures):
            pictures[self.pictures]()
        self.pictures += 1

    def close(self, push):
        if mode == "much":
            for n in range(5000):
                push.log("line %d" % n)
        push.log("close")
        push.save({"name": "end"})


pf.run(Probe())
