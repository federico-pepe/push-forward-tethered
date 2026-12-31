// Turn a knob: it is selected. Press a pad: it lights up in the color of that knob. Play is on or off.
//
// The same add-on is there in Python, Node and Rust.
package main

import (
	"encoding/json"
	"fmt"

	pf "github.com/federico-pepe/push-forward-tethered/helpers/go"
)

var names = [8]string{"red", "orange", "yellow_lt", "green", "sky", "blue", "violet", "pink_hot"}

type example struct {
	Values   [8]int `json:"values"` // the only part that is saved
	selected int
	last     string
	playing  bool
}

func main() {
	x := &example{Values: [8]int{50, 50, 50, 50, 50, 50, 50, 50}, last: "press a pad"}
	pf.Run(pf.Addon{
		Start: func(push *pf.Push) error {
			var saved struct{ Values []int }
			if json.Unmarshal(push.Saved, &saved) == nil && len(saved.Values) == 8 {
				copy(x.Values[:], saved.Values)
			}
			return nil
		},
		Event: x.event,
		Draw:  x.draw,
		Close: func(push *pf.Push) { push.Save(x) },
	})
}

func (x *example) event(push *pf.Push, e pf.Event) {
	switch {
	case e.Kind == "encoder" && e.Index >= 0 && e.Index < 8:
		x.selected = e.Index
		x.Values[e.Index] = min(100, max(0, x.Values[e.Index]+e.Delta))
	case e.Kind == "pad":
		x.last = fmt.Sprintf("pad %d, %d", e.Col, e.Row)
		color := "off"
		if e.Pressed {
			color = names[x.selected]
		}
		push.Pad(e.Col, e.Row, color)
	case e.Kind == "button" && e.Name == "Play" && e.Pressed:
		x.playing = !x.playing
		color := "off"
		if x.playing {
			color = "white"
		}
		push.Button("Play", color)
	}
}

func (x *example) draw(push *pf.Push, frame *pf.Frame) {
	white := pf.RGB("white")
	frame.Header(0, 960, 20, "Example")
	for i, name := range names {
		left, color := i*120, pf.RGB(name)
		if i == x.selected {
			frame.Border(left+2, 24, 116, 106, color)
		}
		frame.KnobArc(left+60, 74, 26, pf.Knob{
			Label: fmt.Sprintf("KNOB %d", i+1), Value: float64(x.Values[i]), Max: 100, Color: color,
		})
	}
	frame.Text(8, 150, x.last, white)
	state := "stopped"
	if x.playing {
		state = "playing"
	}
	frame.Text(848, 150, state, white)
}
