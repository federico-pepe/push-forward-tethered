// The same as src/bin/probe.rs.
package main

import (
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"os"
	"strings"
	"time"

	pf "github.com/federico-pepe/push-forward-tethered/helpers/go"
)

func one(b bool) int {
	if b {
		return 1
	}
	return 0
}

func main() {
	mode := ""
	if len(os.Args) > 1 {
		mode = os.Args[1]
	}
	pictures := 0

	pf.Run(pf.Addon{
		Start: func(push *pf.Push) error {
			doc := struct{ Name string }{"nothing"}
			if push.Saved != nil {
				if err := json.Unmarshal(push.Saved, &doc); err != nil {
					return err
				}
			}
			push.Log(fmt.Sprintf("start %s %s %d %d", push.Device, doc.Name, one(push.Supports("knob")), one(push.Supports("cube"))))
			w := push.Theme.White
			push.Log(fmt.Sprintf("white %d %d %d %d", w.R, w.G, w.B, w.A))
			push.Pad(0, 0, "green")
			push.Pad(7, 7, 5)
			push.Button("Play", 122)
			push.Button(20, "red")
			switch mode {
			case "refuse":
				return errors.New("needs a cat")
			case "crash":
				push.Save(map[string]string{"name": strings.Repeat("x", 400_000)})
				panic("lost the cat")
			case "clock":
				go func() {
					for {
						push.Clock()
						time.Sleep(time.Millisecond)
					}
				}()
			case "print":
				fmt.Println("hello")
			}
			return nil
		},
		Event: func(push *pf.Push, e pf.Event) {
			switch e.Kind {
			case "pad":
				push.Log(fmt.Sprintf("pad %d %d %d %d %d %d", e.Note, e.Col, e.Row, e.Channel, e.Velocity, one(e.Pressed)))
				push.Pad(e.Col, e.Row, 9*one(e.Pressed))
				if e.Pressed {
					push.Note(1, e.Note, e.Velocity)
				} else {
					push.NoteOff(1, e.Note)
				}
			case "button":
				push.Log(fmt.Sprintf("button %d %s %d", e.CC, e.Name, one(e.Pressed)))
				if e.Pressed {
					push.CC(16, e.CC, 127)
					push.Start()
					push.Clock()
					push.Stop()
					push.Resume()
				} else {
					push.Dark()
				}
			case "encoder":
				push.Log(fmt.Sprintf("encoder %d %d %d %s", e.CC, e.Index, e.Delta, e.Name))
				push.Save(map[string]any{"name": fmt.Sprintf("\u00fc \"%s\"", e.Name), "delta": e.Delta})
			case "touch":
				push.Log(fmt.Sprintf("touch %d %s %d", e.Note, e.Name, one(e.Touched)))
			case "expression":
				push.Log(fmt.Sprintf("expression %d %s %d", e.Channel, e.What, e.Value))
			case "external_midi":
				raw := []string{}
				for _, b := range e.Raw {
					raw = append(raw, fmt.Sprint(b))
				}
				push.Log("external_midi " + strings.Join(raw, ","))
			}
		},
		Draw: func(push *pf.Push, f *pf.Frame) {
			push.Pad(3, 3, pictures/10)
			draw(f, pictures, push.Theme.White)
			pictures++
		},
		Close: func(push *pf.Push) {
			if mode == "much" {
				for n := range 5000 {
					push.Log(fmt.Sprintf("line %d", n))
				}
			}
			push.Log("close")
			push.Save(map[string]string{"name": "end"})
		},
	})
}

func draw(f *pf.Frame, n int, white pf.Color) {
	red, sky := pf.RGB("red"), pf.RGB(16)
	k := pf.Knob{Label: "CUT", Value: 12.5, Min: -50, Max: 50, Color: sky, ValueScale: 2, Bipolar: true}
	switch n {
	case 0:
		f.Text(8, 80, `a "b" <c> & \`, red)
	case 1:
		f.TextScaled(8, 80, "big", red, 3)
	case 2:
		f.StyledText(8, 80, "old", red, 700, 22.5)
	case 3:
		f.Rect(1, 2, 3, 4, red)
	case 4:
		f.Border(1, 2, 3, 4, red)
	case 5:
		f.HLine(-5, 6, 7, red)
	case 6:
		f.VLine(5, 6, 7, red)
	case 7:
		f.Meter(1, 2, 3, 4, 0.25, red, sky)
	case 8:
		f.MeterV(1, 2, 3, 4, 1, red, sky)
	case 9:
		f.Arc(60, 70, 20, 0.75, red)
	case 10:
		f.Knob(60, 70, 20, k)
	case 11:
		f.KnobFull(60, 70, 20, k)
	case 12:
		f.KnobArc(60, 70, 20, k)
	case 13:
		f.Fader(1, 2, 30, 100, pf.Knob{Label: "VOL"})
	case 14:
		f.List(pf.ListView{
			Rows:   []pf.ListRow{{Text: "one", Bg: sky, TextCol: white}, {Text: "two", TextCol: white}},
			Cursor: 1, Breadcrumb: "A > B", Status: "ok", EmptyText: "none",
		}, 20, 480, 20, 140)
	case 15:
		f.HList(pf.HListView{Cols: []pf.ListRow{{Text: "one", Bg: sky, TextCol: white}}, EmptyText: "none"}, 20, 960, 100, 120, 900)
	case 16:
		f.Header(0, 960, 20, "title")
	case 17:
		f.StatusBar(140, 960, 20, "bad", true)
	case 18:
		f.Breadcrumb(0, 960, "A > B", "saved")
	case 19:
		f.KvRows(20, 480, 20, 100, 140, []pf.KvRow{{Label: "BPM", Value: "120", ValueCol: red}, {Label: "A"}})
	case 20:
		f.BotStrip(140, 960, 120, 20, [8]pf.SoftButton{
			{Label: "On", State: pf.On, Group: 1, Color: red},
			{Label: "Sure?", State: pf.Confirm},
		}, "hint")
	case 21:
		f.TouchHeader([]pf.HeaderCol{{Col: 2, Label: "Mute", Toggle: true, On: true, Name: "Vol", Value: "-3 dB", ValueColor: sky}, {Col: 5}})
	case 22:
		f.PadGrid(700, 10, 16, [][]pf.Color{{red, sky}, {sky}})
	case 23:
		f.Envelope(1, 2, 300, 100, []float64{0, 0.5, 1}, red)
	case 24:
		// both are left out
		f.Arc(1, 2, 3, math.NaN(), red)
		f.Meter(1, 2, 3, 4, math.Inf(1), red, sky)
		f.Rect(0, 0, 9, 9, sky)
	}
}
