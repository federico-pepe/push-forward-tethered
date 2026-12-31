"""Helper for add-ons of push-forward-tethered. Copy this file into your add-on.

    import pushforward as pf

    class Hello:
        def draw(self, push, frame):
            frame.text(8, 80, "hello", pf.rgb("white"))

    pf.run(Hello())

Guide: docs/add-ons.md. Python 3.9 or newer, nothing to install.
"""

import base64
import json
import math
import os
import sys
import threading
import time
from types import SimpleNamespace

NEUTRAL, ON, OFF, CONFIRM = 0, 1, 2, 3  # states of a SoftButton

# BEGIN TABLES
# made by crates/push-addon/tests/tables.rs
COLORS = (
    0x000000, 0xff4032, 0x800400, 0xc93c00, 0xac1f00, 0x8c5018, 0x491804, 0xfadc3b, 0xffc516,
    0xb6ff0e, 0x79ff18, 0x34c216, 0x4f8a04, 0x62ff55, 0x297d53, 0x269e72, 0x31adff, 0x3663fc,
    0x1a34ff, 0x1c0ce6, 0x153999, 0x3937ff, 0x5722ff, 0x972bff, 0x852178, 0xff1032, 0xff2bd4,
    0xa63421, 0x995628, 0x876700, 0x90821f, 0x4a8700, 0x007f12, 0x1853b2, 0x624bad, 0x733a67,
    0xf8bcaf, 0xff9b76, 0xffbf5f, 0xd9af71, 0xfff480, 0xbfba69, 0xbccc88, 0xaeff99, 0x7cdd9f,
    0x89b47d, 0x80f3ff, 0x7acefc, 0x68a1d3, 0x858fc2, 0xbbaaf2, 0xcdbbe4, 0xef8bb0, 0x859d8c,
    0x6b756e, 0x84909b, 0x6a7075, 0x88859d, 0x6c6a75, 0x9d859c, 0x746a74, 0x9c9d85, 0x74756a,
    0x9d8484, 0x756a6a, 0x661914, 0x210806, 0x460300, 0x280000, 0x5d1700, 0x200d00, 0x470c00,
    0x1c0800, 0x3b2b14, 0x1c130a, 0x250e05, 0x0d0602, 0x645817, 0x201c07, 0x664e08, 0x211902,
    0x486605, 0x172101, 0x306609, 0x0f2103, 0x144d08, 0x061902, 0x1f3701, 0x0a1100, 0x276622,
    0x0c210b, 0x143e29, 0x081910, 0x004d36, 0x00180e, 0x134566, 0x061621, 0x152764, 0x070c20,
    0x0a1466, 0x030621, 0x0b045c, 0x03011d, 0x0a1c4c, 0x040b1e, 0x161666, 0x070721, 0x220d66,
    0x0b0421, 0x3c1166, 0x130521, 0x350d30, 0x11040f, 0x660614, 0x210206, 0x661154, 0x21051b,
    0x000000, 0x595959, 0x1a1a1a, 0xffffff, 0x595959, 0xcccccc, 0x404040, 0x141414, 0x0000ff,
    0x00ff00, 0xff0000,
)
COLOR_NAMES = {
    "amber": 8, "blue": 17, "blue_dark": 18, "blue_lt": 48, "brown": 5, "brown_dark": 6,
    "cobalt": 33, "crimson": 25, "cyan_lt": 46, "dgray": 124, "dim": 1, "dk_amber": 80,
    "dk_brown": 73, "dk_cobalt": 97, "dk_crimson": 113, "dk_emerald": 89, "dk_forest": 84,
    "dk_gold": 77, "dk_green": 86, "dk_indigo": 100, "dk_lime": 82, "dk_magenta": 109,
    "dk_maroon": 71, "dk_navy": 98, "dk_navy2": 104, "dk_ocean": 95, "dk_olive": 78,
    "dk_orange": 69, "dk_pine": 91, "dk_pink": 115, "dk_plum": 111, "dk_purple": 106, "dk_red": 68,
    "dk_sienna": 75, "dk_teal": 93, "dk_teal_g": 87, "dk_violet": 107, "dk_void": 102,
    "dk_wine": 66, "forest": 32, "full": 127, "gold_dark": 29, "gold_light": 38, "gray_blue": 58,
    "gray_dk2": 116, "gray_green": 62, "gray_mauve": 60, "gray_mid": 118, "gray_warm": 64,
    "green": 11, "green_dk": 31, "green_spec": 126, "green_vivid": 10, "green_vv": 13, "half": 63,
    "indigo": 21, "khaki": 30, "lavender": 51, "lgray": 122, "lime": 9, "magenta_dk": 24,
    "maroon": 27, "mauve": 57, "mint": 44, "navy": 19, "navy_dark": 20, "off": 0, "olive": 12,
    "orange": 3, "peach": 37, "periwinkle": 49, "pink": 36, "pink_hot": 26, "plum": 35,
    "pure_blue": 125, "pure_red": 127, "purple": 22, "purple_mid": 34, "red": 1, "red_brown": 4,
    "red_dark": 2, "sage": 42, "sage_dk": 53, "sienna": 28, "sky": 16, "steel": 55, "tan": 39,
    "teal": 15, "teal_dark": 14, "violet": 23, "white": 120, "white_btn": 122, "yellow": 7,
    "yellow_lt": 40,
}
BUTTONS = {
    "Push 2": {
        "Tap Tempo": 3, "Metronome": 9, "Screen bottom 1": 20, "Screen bottom 2": 21,
        "Screen bottom 3": 22, "Screen bottom 4": 23, "Screen bottom 5": 24, "Screen bottom 6": 25,
        "Screen bottom 7": 26, "Screen bottom 8": 27, "Master": 28, "Stop Clip": 29,
        "Settings": 30, "Layout": 31, "Convert": 35, "Scene 1/4": 36, "Scene 1/4t": 37,
        "Scene 1/8": 38, "Scene 1/8t": 39, "Scene 1/16": 40, "Scene 1/16t": 41, "Scene 1/32": 42,
        "Scene 1/32t": 43, "D-Pad left": 44, "D-Pad right": 45, "D-Pad up": 46, "D-Pad down": 47,
        "Select": 48, "Shift": 49, "Note": 50, "Session": 51, "Add Device": 52, "Add Track": 53,
        "Octave Down": 54, "Octave Up": 55, "Repeat": 56, "Accent": 57, "Scale": 58,
        "User Mode": 59, "Mute": 60, "Solo": 61, "Page Left": 62, "Page Right": 63, "Play": 85,
        "Record": 86, "New": 87, "Duplicate": 88, "Automate": 89, "Fixed Length": 90,
        "Screen top 1": 102, "Screen top 2": 103, "Screen top 3": 104, "Screen top 4": 105,
        "Screen top 5": 106, "Screen top 6": 107, "Screen top 7": 108, "Screen top 8": 109,
        "Device View": 110, "Browse": 111, "Mixer View": 112, "Clip View": 113, "Quantize": 116,
        "Double Loop": 117, "Delete": 118, "Undo": 119,
    },
    "Push 3": {
        "Tap Tempo": 3, "Metronome": 9, "Tempo encoder press": 15, "Screen bottom 1": 20,
        "Screen bottom 2": 21, "Screen bottom 3": 22, "Screen bottom 4": 23, "Screen bottom 5": 24,
        "Screen bottom 6": 25, "Screen bottom 7": 26, "Screen bottom 8": 27, "Select (main)": 28,
        "Stop Clips": 29, "Settings": 30, "Layout": 31, "Add": 32, "Swap": 33, "Session View": 34,
        "Convert": 35, "Scene 1/4": 36, "Scene 1/4t": 37, "Scene 1/8": 38, "Scene 1/8t": 39,
        "Scene 1/16": 40, "Scene 1/16t": 41, "Scene 1/32": 42, "Scene 1/32t": 43, "D-Pad left": 44,
        "D-Pad right": 45, "D-Pad up": 46, "D-Pad down": 47, "Select": 48, "Shift": 49, "Note": 50,
        "Session": 51, "Octave Down": 54, "Octave Up": 55, "Repeat": 56, "Accent": 57, "Scale": 58,
        "User Mode": 59, "Mute": 60, "Solo": 61, "Page Left": 62, "Page Right": 63, "Capture": 65,
        "Set": 80, "Help": 81, "Save": 82, "Lock": 83, "Play": 85, "Record": 86, "Duplicate": 88,
        "Automate": 89, "Fixed Length": 90, "D-Pad center": 91, "New": 92, "Jog click left": 93,
        "Jog press": 94, "Jog click right": 95, "Screen top 1": 102, "Screen top 2": 103,
        "Screen top 3": 104, "Screen top 4": 105, "Screen top 5": 106, "Screen top 6": 107,
        "Screen top 7": 108, "Screen top 8": 109, "Device View": 110, "Volume encoder press": 111,
        "Mixer View": 112, "Clip View": 113, "Quantize": 116, "Double Loop": 117, "Delete": 118,
        "Undo": 119,
    },
}
# END TABLES

_AGAIN = 30  # pictures until all lights go out again: a Push can lose one
_COMPLAIN = 5.0  # seconds. A refused clock comes 48 times a second
# The app sends back the id of a call: its place here says which call was refused.
_CALLS = ("store_get", "store_set", "send_cc", "send_note", "note_off",
          "send_clock", "send_start", "send_continue", "send_stop")
_EVENTS = {
    "pad": {"note": 0, "col": 0, "row": 0, "channel": 0, "velocity": 0, "pressed": False},
    "button": {"cc": 0, "name": "", "pressed": False},
    "encoder": {"cc": 0, "index": 0, "delta": 0, "name": ""},
    "touch": {"note": 0, "name": "", "touched": False},
    "expression": {"channel": 0, "value": 0},
    "external_midi": {},
}


class Refused(Exception):
    """Raise it in start: the add-on does not start, and Push shows the text."""


# -- colors

def _color(color):
    """Number of the palette from a number or a name."""
    n = COLOR_NAMES.get(color) if isinstance(color, str) else color
    if not _within(n, 128):
        raise ValueError("no color %r" % (color,))
    return int(n)


def _within(n, end):
    """A whole number from 0 to before end. 3.0 is one, 3.5 is none."""
    return isinstance(n, (int, float)) and 0 <= n < end and n == int(n)


def rgb(color):
    """A color of the palette for the screen, by number or name."""
    n = COLORS[_color(color)]
    return {"R": n >> 16, "G": n >> 8 & 255, "B": n & 255, "A": 255}


_UNSET = {"R": 0, "G": 0, "B": 0, "A": 0}


# -- parts of a picture

def Knob(label="", value=0, min=0, max=0, color=None, value_scale=0, bipolar=False):
    """bipolar: knob_arc fills from the middle."""
    return {"Label": str(label), "Value": value, "Min": min, "Max": max, "Color": color or _UNSET,
            "ValueScale": _whole(value_scale), "Bipolar": bool(bipolar)}


def KvRow(label="", value="", value_col=None):
    return {"Label": str(label), "Value": str(value), "ValueCol": value_col or _UNSET}


def ListRow(text="", bg=None, text_col=None):
    return {"Text": str(text), "Bg": bg or _UNSET, "TextCol": text_col or _UNSET}


def ListView(rows=(), cursor=0, scroll=0, breadcrumb="", status="", empty_text=""):
    """status: shown instead of breadcrumb. empty_text: shown if there are no rows."""
    return {"Rows": list(rows), "Cursor": _whole(cursor), "Scroll": _whole(scroll),
            "Breadcrumb": str(breadcrumb), "Status": str(status), "EmptyText": str(empty_text)}


def HListView(cols=(), cursor=0, scroll=0, breadcrumb="", status="", empty_text=""):
    view = ListView((), cursor, scroll, breadcrumb, status, empty_text)
    del view["Rows"]
    return dict(view, Cols=list(cols))


def SoftButton(label="", state=NEUTRAL, group=0, color=None):
    return {"Label": str(label), "State": _whole(state), "Group": _whole(group), "Color": color or _UNSET}


def HeaderCol(col=0, label="", toggle=False, on=False, name="", value="", value_color=None):
    return {"Col": _whole(col), "Label": str(label), "Toggle": bool(toggle), "On": bool(on),
            "Name": str(name), "Value": str(value), "ValueColor": value_color or _UNSET}


def _whole(n):
    """The app takes whole numbers only. One that is none stays: Frame leaves the operation out."""
    return n if isinstance(n, float) and not math.isfinite(n) else int(n)


class Frame:
    """One picture, 960 x 160. Text is ASCII only."""

    def __init__(self):
        self._ops = []
        self._failed = 0

    def _add(self, kind, **params):
        try:
            params = json.dumps(params, allow_nan=False)
        except ValueError:  # a number that JSON does not have
            self._failed += 1
            return
        self._ops.append('{"kind":"%s","params":%s}' % (kind, params))

    def text(self, x, baseline, s, c):
        self._add("text", x=_whole(x), baseline=_whole(baseline), s=str(s), c=c)

    def text_scaled(self, x, baseline, s, c, scale):
        self._add("text", x=_whole(x), baseline=_whole(baseline), s=str(s), c=c, scale=_whole(scale))

    def styled_text(self, x, baseline, s, c, weight, size):
        """Only for old add-ons."""
        self._add("styledtext", x=_whole(x), baseline=_whole(baseline), s=str(s), c=c,
                  weight=_whole(weight), size=size)

    def rect(self, x, y, w, h, c):
        self._add("rect", x=_whole(x), y=_whole(y), w=_whole(w), h=_whole(h), c=c)

    def border(self, x, y, w, h, c):
        self._add("border", x=_whole(x), y=_whole(y), w=_whole(w), h=_whole(h), c=c)

    def hline(self, x, y, n, c):
        self._add("hline", x=_whole(x), y=_whole(y), n=_whole(n), c=c)

    def vline(self, x, y, n, c):
        self._add("vline", x=_whole(x), y=_whole(y), n=_whole(n), c=c)

    def meter(self, x, y, w, h, frac, fg, bg):
        """frac: 0 to 1, from the left."""
        self._add("meter", x=_whole(x), y=_whole(y), w=_whole(w), h=_whole(h), frac=frac, fg=fg, bg=bg)

    def meter_v(self, x, y, w, h, frac, fg, bg):
        """From the bottom."""
        self._add("meterv", x=_whole(x), y=_whole(y), w=_whole(w), h=_whole(h), frac=frac, fg=fg, bg=bg)

    def arc(self, cx, cy, r, frac, c):
        """frac of a full turn, from 12 o'clock."""
        self._add("arc", cx=_whole(cx), cy=_whole(cy), r=_whole(r), frac=frac, c=c)

    def knob(self, cx, cy, r, k):
        """A ring that fills."""
        self._add("knob", cx=_whole(cx), cy=_whole(cy), r=_whole(r), k=k)

    def knob_full(self, cx, cy, r, k):
        """A circle with a pointer."""
        self._add("knobfull", cx=_whole(cx), cy=_whole(cy), r=_whole(r), k=k)

    def knob_arc(self, cx, cy, r, k):
        """Open at the bottom, from 7 to 5 o'clock."""
        self._add("knobarc", cx=_whole(cx), cy=_whole(cy), r=_whole(r), k=k)

    def fader(self, x, y, w, h, k):
        self._add("fader", x=_whole(x), y=_whole(y), w=_whole(w), h=_whole(h), k=k)

    def list(self, view, y, w, row_h, max_y):
        self._add("list", view=view, y=_whole(y), w=_whole(w), row_h=_whole(row_h), max_y=_whole(max_y))

    def hlist(self, view, y, w, h, col_w, max_x):
        self._add("hlist", view=view, y=_whole(y), w=_whole(w), h=_whole(h), col_w=_whole(col_w),
                  max_x=_whole(max_x))

    def header(self, y, w, h, s):
        self._add("header", y=_whole(y), w=_whole(w), h=_whole(h), s=str(s))

    def status_bar(self, y, w, h, s, is_error):
        self._add("statusbar", y=_whole(y), w=_whole(w), h=_whole(h), s=str(s), is_error=bool(is_error))

    def breadcrumb(self, y, w, breadcrumb, status):
        self._add("breadcrumb", y=_whole(y), w=_whole(w), breadcrumb=str(breadcrumb), status=str(status))

    def kv_rows(self, y, w, row_h, label_w, max_y, rows):
        self._add("kvrows", y=_whole(y), w=_whole(w), row_h=_whole(row_h), label_w=_whole(label_w),
                  max_y=_whole(max_y), rows=[*rows])

    def bot_strip(self, y, w, col_w, h, buttons, hint):
        """The names of the eight buttons below the screen."""
        buttons = ([*buttons] + [SoftButton()] * 8)[:8]
        self._add("botstrip", y=_whole(y), w=_whole(w), col_w=_whole(col_w), h=_whole(h),
                  buttons=buttons, hint=str(hint))

    def touch_header(self, cols):
        """Dims the picture and shows the columns over it. Call it last."""
        self._add("touchheader", cols=[*cols])

    def pad_grid(self, x, y, cell, colors):
        """colors[row][col], row 0 at the bottom as on Push."""
        self._add("padgrid", x=_whole(x), y=_whole(y), cell=_whole(cell), colors=[[*row] for row in colors])

    def envelope(self, x, y, w, h, points, c):
        """A line through points, 0 (bottom) to 1."""
        self._add("envelope", x=_whole(x), y=_whole(y), w=_whole(w), h=_whole(h), points=[*points], c=c)


# -- the Push

class _Pipe:
    """The pipes to the app. A line is written as a whole. If the app is gone, nothing happens."""

    def __init__(self):
        sys.stdout.flush()
        self._fd = os.dup(1)
        # print, and programs that you start, must not write between the messages, or read them
        os.dup2(2, 1)
        sys.stdout = sys.stderr
        self.lines = os.fdopen(os.dup(0), "rb")
        nothing = os.open(os.devnull, os.O_RDONLY)
        os.dup2(nothing, 0)
        os.close(nothing)
        self._lock = threading.Lock()

    def send(self, line):
        rest = memoryview(line.encode() + b"\n")
        with self._lock:
            try:
                while rest:
                    rest = rest[os.write(self._fd, rest):]
            except OSError:
                pass  # the end of stdin comes too, and ends us in order

    def answer(self, id_, result="{}"):
        if id_:
            self.send('{"id":%d,"result":%s}' % (id_, result))

    def refuse(self, id_, why):
        if id_:
            self.send(json.dumps({"id": id_, "error": why}))


class Push:
    """The Push, as your add-on sees it. Lights, MIDI and log can come from any thread."""

    def __init__(self, pipe, params, saved):
        self.device = params.get("device") or "Push 3"
        self.theme = SimpleNamespace(**{name: dict(zip("RGBA", c))
                                        for name, c in (params.get("theme") or {}).items()})
        self.saved = saved  # what save got the last time, or None
        self._ops = params.get("supported_ops") or []
        self._may_save = True
        self._pipe = pipe
        self._lock = threading.RLock()
        self._lights = {}  # (0, note) of a pad or (1, cc) of a button -> color
        self._pictures = 0

    def supports(self, kind):
        """Does the app draw this operation, for example "knob"?"""
        return kind in self._ops

    # lights

    def pad(self, col, row, color):
        """col and row from the bottom left, 0 to 7. color: name or number of the palette, 0 is off.
        Only changes go out: set all pads for each picture if you like."""
        if not (_within(col, 8) and _within(row, 8)):
            raise ValueError("no pad %r, %r" % (col, row))
        self._set((0, 36 + 8 * int(row) + int(col)), _color(color))

    def button(self, button, color):
        """button: name, for example "Play", or controller. Some buttons are white only: there color is
        how bright, 0 to 127."""
        cc = BUTTONS.get(self.device, BUTTONS["Push 3"]).get(button) if isinstance(button, str) else button
        if not _within(cc, 128):
            raise ValueError("%s has no button %r" % (self.device, button))
        self._set((1, int(cc)), _color(color))

    def dark(self):
        """Turns off all lights of this add-on."""
        with self._lock:
            for light in sorted(self._lights):
                self._set(light, 0)

    def _set(self, light, color):
        with self._lock:
            if self._lights.get(light, 0) != color:
                self._light(light, color)
            self._lights[light] = color

    def _light(self, light, color):
        kind, n = light
        if kind == 0:
            self._call("set_pad", note=n, colour=color)
        else:
            self._call("set_button", cc=n, brightness=color)

    def _pictured(self):
        self._pictures += 1
        if self._pictures == _AGAIN:
            self._pictures = 0
            with self._lock:
                for light in sorted(self._lights):
                    self._light(light, self._lights[light])

    # MIDI to other programs. Needs "needs_midi_out": true in manifest.json. Channels are 1 to 16

    def note(self, ch, note, vel):
        self._call("send_note", ch=int(ch), note=int(note), vel=int(vel))

    def note_off(self, ch, note):
        self._call("note_off", ch=int(ch), note=int(note))

    def cc(self, ch, cc, val):
        self._call("send_cc", ch=int(ch), cc=int(cc), val=int(val))

    def clock(self):
        """One of 24 for each quarter note."""
        self._call("send_clock")

    def start(self):
        self._call("send_start")

    def resume(self):
        """Goes on where stop was: MIDI Continue."""
        self._call("send_continue")

    def stop(self):
        self._call("send_stop")

    # the rest

    def save(self, doc):
        """Keeps one document, for this add-on and this Push: all that json.dumps takes."""
        doc = json.dumps(doc, allow_nan=False)
        if self._may_save:
            self._pipe.send('{"id":2,"method":"store_set","params":{"doc":%s}}' % doc)

    def log(self, text):
        """A line for the user, in the terminal."""
        self._call("log", message=str(text))

    def _call(self, method, **params):
        call = {"id": _CALLS.index(method) + 1} if method in _CALLS else {}
        call["method"] = method
        if params:
            call["params"] = params
        self._pipe.send(json.dumps(call))


# -- the loop

def _messages(lines):
    """From the app. A line that is none is left out."""
    for line in lines:
        try:
            message = json.loads(line.decode("utf-8", "replace"))
        except ValueError:
            continue
        if isinstance(message, dict):
            yield message


def _event(params):
    kind, data = params.get("kind"), params.get("data") or {}
    if kind not in _EVENTS:
        return None  # from a newer app
    fields = {name: data.get(name, zero) for name, zero in _EVENTS[kind].items()}
    if kind == "expression":
        fields["what"] = data.get("kind", "")  # "pressure", "slide" or "bend"
    if kind == "external_midi":
        fields["raw"] = base64.b64decode(data.get("raw") or "")
    return SimpleNamespace(kind=kind, **fields)


def run(addon):
    """Runs your add-on until the app closes it. Then let the program end.

    addon has these functions, leave out what you do not need. Never two at the same time:
      start(push)        once, with push.saved there
      event(push, e)     e.kind is "pad", "button", "encoder", "touch", "expression" or "external_midi"
      draw(push, frame)  many times a second, frame is empty
      close(push)        last chance to save. The lights go off after it by themselves
    """
    pipe = _Pipe()
    messages = _messages(pipe.lines)
    push = None
    before = []  # came while we waited for the document
    complained = {}

    def do(name, *args):
        function = getattr(addon, name, None)
        if function:
            function(push, *args)

    def hear():
        while True:
            message = before.pop(0) if before else next(messages, None)
            if message is None:
                return
            yield message

    closed = 0
    for message in hear():
        method, id_, params = message.get("method"), message.get("id") or 0, message.get("params") or {}
        if not method:
            why = message.get("error")
            now = time.monotonic()
            if push and why and 1 <= id_ <= len(_CALLS) and now - complained.get(id_, -_COMPLAIN) >= _COMPLAIN:
                complained[id_] = now
                push.log("%s: %s" % (_CALLS[id_ - 1], why))
        elif method == "init" and not push:
            pipe.send('{"id":1,"method":"store_get"}')
            for answer in messages:
                if not answer.get("method") and answer.get("id") == 1:
                    break
                before.append(answer)
            else:
                return  # the app is gone
            push = Push(pipe, params, (answer.get("result") or {}).get("doc"))
            if answer.get("error"):
                # a person can still repair the file: nothing is written over it
                push._may_save = False
                push.log("nothing is saved in this run: %s" % answer["error"])
            try:
                do("start")
            except Refused as why:
                push.dark()
                pipe.refuse(id_, str(why) or "it does not start")
                return
            pipe.answer(id_)
        elif method == "close":
            closed = id_
            break
        elif method == "handle" and push:
            event = _event(params)
            if event:
                do("event", event)
        elif method == "draw" and push:
            frame = Frame()
            do("draw", frame)
            push._pictured()
            pipe.answer(id_, '{"ops":[%s],"failed":%d}' % (",".join(frame._ops), frame._failed))
        elif method in ("init", "draw"):
            pipe.refuse(id_, "init must come first, and once")
        elif method != "handle":
            pipe.refuse(id_, 'unknown method "%s"' % method)
    if push:
        do("close")
        push.dark()
    pipe.answer(closed)
