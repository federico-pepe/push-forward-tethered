package main

import (
	"encoding/json"
	"fmt"
	"regexp"
	"strings"

	"github.com/federico-pepe/ableton-push-hack/core/gfx/text"
	"github.com/federico-pepe/push-tethered-app/internal/module"
	"github.com/federico-pepe/push-tethered-app/modules/beatcount"
	"github.com/federico-pepe/push-tethered-app/modules/monitor"
	"github.com/federico-pepe/push-tethered-app/modules/padpointer"
	"github.com/federico-pepe/push-tethered-app/modules/remap"
	"github.com/federico-pepe/push-tethered-app/modules/seq"
	"github.com/federico-pepe/push-tethered-app/modules/thru"
	"github.com/federico-pepe/push-tethered-app/modules/uidemo"
)

// nil in a script: only a picture.

func hold(note byte, ch int, vel byte) module.Event {
	return module.Pad{Note: note, Col: int(note-36) % 8, Row: int(note-36) / 8, Channel: ch, Velocity: vel, Pressed: true}
}

func release(note byte, ch int) module.Event {
	return module.Pad{Note: note, Col: int(note-36) % 8, Row: int(note-36) / 8, Channel: ch}
}

func twist(i, delta int) module.Event {
	return module.Encoder{CC: byte(71 + i), Index: i, Delta: delta, Name: fmt.Sprintf("encoder %d", i+1)}
}

func button(cc byte, name string) []module.Event {
	return []module.Event{module.Button{CC: cc, Name: name, Pressed: true}, module.Button{CC: cc, Name: name}}
}

func express(ch int, kind string, value int) module.Event {
	return module.Expression{Channel: ch, Kind: kind, Value: value}
}

func outside(raw ...byte) module.Event { return module.ExternalMIDI{Raw: raw} }

func join(all ...[]module.Event) (out []module.Event) {
	for _, a := range all {
		out = append(out, a...)
	}
	return
}

func times(n int, e ...module.Event) (out []module.Event) {
	for range n {
		out = append(out, e...)
	}
	return
}

func everything() []module.Event {
	s := []module.Event{hold(36, 1, 100), release(36, 1), hold(99, 5, 127), release(99, 5), hold(61, 16, 1), release(61, 16)}
	for i := range 8 {
		s = append(s, twist(i, 3), twist(i, -5))
	}
	return join(s, times(14, twist(0, 11)), times(14, twist(0, -11)),
		[]module.Event{module.Encoder{CC: 79, Index: -1, Delta: 1, Name: "Volume"}},
		button(85, "Play"), button(3, "Tap Tempo"), button(117, ""),
		[]module.Event{
			module.Touch{Note: 0, Name: "Encoder 1 touch", Touched: true}, module.Touch{Note: 0, Name: "Encoder 1 touch"},
			express(1, "pressure", 50), express(2, "slide", 100), express(2, "bend", 9000),
			outside(0x90, 60, 127), hold(40, 1, 90)})
}

func clocked() []module.Event {
	return join(times(30, outside(0xF8)), []module.Event{outside(0xFA)}, times(100, outside(0xF8)),
		[]module.Event{outside(0xFC), outside(0xFB)}, times(30, outside(0xF8)),
		[]module.Event{outside(0x90, 60, 127), outside(0xFC)})
}

func sequence() []module.Event {
	s := join(button(85, "Play"), []module.Event{outside(0xFC)}) // it plays from the start: stop it
	for _, n := range []byte{36, 37, 44, 53, 62, 71, 99, 62} {
		s = append(s, hold(n, 2, 80), release(n, 2))
	}
	s = append(s, twist(0, 7), twist(1, 7), twist(0, -11))
	return join(s, times(20, twist(0, 11)), times(25, twist(0, -11)), clocked(), []module.Event{outside(0xFA)})
}

func rules() []module.Event {
	edit, save, clear := button(20, "Screen Bottom 1"), button(27, "Screen Bottom 8"), button(26, "Screen Bottom 7")
	return join(everything(), []module.Event{release(40, 1)},
		// a pad to a note
		edit, []module.Event{hold(41, 1, 90), release(41, 1), twist(2, 4), twist(3, 20), twist(4, -27), twist(1, 2), twist(7, 9)},
		save, edit, []module.Event{hold(41, 9, 1), release(41, 9), hold(41, 9, 127), release(41, 9)},
		edit, []module.Event{hold(41, 1, 90)}, clear, save, edit, []module.Event{hold(41, 1, 90), release(41, 1)},
		// a button to a note, first a try that is not saved
		edit, button(21, "Screen Bottom 2"), []module.Event{twist(0, 1)}, edit,
		button(21, "Screen Bottom 2"), []module.Event{twist(0, 1), twist(2, 30)}, clear, save, edit, button(21, "Screen Bottom 2"),
		edit, button(21, "Screen Bottom 2"), clear, edit,
		// an encoder to a controller. -127: not every program starts with the same number
		edit, []module.Event{twist(4, 1), twist(2, -127), twist(2, 50), twist(3, 10), twist(4, -7)}, save, edit,
		times(3, twist(4, 11)), times(4, twist(4, -11)), times(12, twist(4, 11)), []module.Event{twist(5, 1), hold(50, 1, 64)})
}

func pointer() []module.Event {
	next, back := button(45, "D-Pad Right"), button(44, "D-Pad Left")
	return join([]module.Event{express(1, "pressure", 90), hold(92, 1, 80), express(1, "pressure", 30), express(1, "pressure", 60),
		express(1, "pressure", 100), release(92, 1), hold(43, 3, 80), express(3, "pressure", 70), release(43, 3),
		hold(43, 3, 80), express(3, "pressure", 127), release(43, 3)},
		next, []module.Event{hold(36, 1, 80), express(1, "slide", 10), express(1, "bend", 16000), express(1, "pressure", 59), express(1, "pressure", 61)},
		times(12, nil), []module.Event{express(1, "pressure", 90), release(36, 1), express(1, "pressure", 90),
			hold(65, 5, 80), express(6, "slide", 3), express(5, "slide", 0), express(5, "slide", 127), express(5, "bend", 9000),
			express(5, "bend", 8600), express(5, "bend", 5000), express(5, "bend", 7000), release(65, 5),
			hold(99, 6, 80), express(6, "bend", 9000), express(6, "slide", 20), release(99, 6),
			hold(36, 7, 80), express(7, "bend", 100), release(36, 7)},
		next, back, back)
}

func pages() (s []module.Event) {
	for range uidemo.NumPages {
		for i := range 8 {
			s = append(s, twist(i, 7+3*i))
		}
		s = append(s, hold(byte(36+len(s)%64), 1, 100))
		for i := range byte(8) {
			s = join(s, button(20+i, ""))
		}
		s = append(s, twist(0, 200), twist(1, -200))
		s = join(s, button(45, "D-Pad Right"))
	}
	return join(s, button(44, "D-Pad Left"), button(44, "D-Pad Left"))
}

var rate = regexp.MustCompile(`\d+ fps`)

// The rate changes from run to run, and with it the place of the text.
func steady(op module.Op) module.Op {
	if op.Kind != "text" || !rate.Match(op.Params) {
		return op
	}
	var p module.TextParams
	must(json.Unmarshal(op.Params, &p))
	p.S = rate.ReplaceAllString(p.S, "NN fps")
	p.X = 960 - 8 - text.Width(p.S)
	b, err := json.Marshal(p)
	must(err)
	return module.Op{Kind: op.Kind, Params: b}
}

func recordModules(out *file) {
	for _, r := range []struct {
		m      module.Module
		script []module.Event
	}{
		{monitor.New(), everything()}, {thru.New(), everything()}, {beatcount.New(), clocked()},
		{seq.New(), sequence()}, {remap.New(), rules()}, {padpointer.New(), pointer()}, {uidemo.New(), pages()},
	} {
		id, h := r.m.Meta().ID, &host{}
		pads, buttons := map[string]any{}, map[string]any{}
		var before, lit string
		step := func(n int, event any) {
			f := module.NewFrame(960, 160)
			if event != "close" {
				r.m.Draw(f)
			}
			sent := [][]any{}
			for _, c := range h.take() {
				switch c[0] {
				case "log", "store_get":
				case "set_pad", "set_button":
					to := pads
					if c[0] == "set_button" {
						to = buttons
					}
					if k := fmt.Sprint(c[1]); c[2] == byte(0) {
						delete(to, k)
					} else {
						to[k] = c[2]
					}
				default:
					sent = append(sent, c)
				}
			}
			ops := []module.Op{}
			for _, op := range f.Ops() {
				ops = append(ops, steady(op))
			}
			b, err := json.Marshal(ops)
			must(err)
			l, err := json.Marshal([]any{pads, buttons})
			must(err)
			var picture, lights any
			if s := string(b); s != before && event != "close" {
				picture, before = ops, s
			}
			if s := string(l); s != lit {
				lights, lit = []any{pads, buttons}, s
			}
			out.line("module", id, n, event, picture, lights, sent)
		}
		must(r.m.Init(h))
		step(0, nil)
		for i, e := range r.script {
			var line any
			if e != nil {
				r.m.Handle(e)
				b, err := json.Marshal(map[string]any{"method": "handle", "params": map[string]any{"kind": e.EventKind(), "data": e}})
				must(err)
				line = strings.TrimSpace(string(b))
			}
			step(i+1, line)
		}
		must(r.m.Close())
		step(len(r.script)+1, "close")
	}
}
