// Package pushforward is the helper for add-ons of push-forward-tethered.
//
//	func main() {
//		pushforward.Run(pushforward.Addon{
//			Draw: func(push *pushforward.Push, frame *pushforward.Frame) {
//				frame.Text(8, 80, "hello", pushforward.RGB("white"))
//			},
//		})
//	}
//
// Guide: docs/add-ons.md.
package pushforward

import (
	"bufio"
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"os/signal"
	"slices"
	"sync"
	"syscall"
	"time"
)

const (
	// A Push can lose a light: all go out again after so many pictures.
	again = 30
	// A refused clock comes 48 times a second.
	complain = 5 * time.Second
)

// The app sends back the id of a call: its place here says which call was refused.
var calls = []string{
	"store_get", "store_set", "send_cc", "send_note", "note_off",
	"send_clock", "send_start", "send_continue", "send_stop",
}

// Addon is what your add-on does. Leave out what you do not need. Never two at the same time.
type Addon struct {
	// Start comes once, with push.Saved there. After an error the add-on does not start, and Push
	// shows the text.
	Start func(push *Push) error
	Event func(push *Push, e Event)
	// Draw comes many times a second. The frame is empty.
	Draw func(push *Push, frame *Frame)
	// Close is the last chance to save. The lights go off after it by themselves.
	Close func(push *Push)
}

// Event is something that happened. Kind says which fields are set.
type Event struct {
	Kind string // "pad", "button", "encoder", "touch", "expression" or "external_midi"

	Note     int // pad, touch
	Col, Row int // pad: from the bottom left, 0 to 7
	Channel  int // pad, expression: 1 to 16
	Velocity int // pad
	Pressed  bool
	CC       int    // button, encoder
	Name     string // button, encoder, touch
	Index    int    // encoder: 0 to 7 above the screen, -1 for the others
	Delta    int    // encoder: steps, can be more than 1
	Touched  bool
	What     string // expression: "pressure", "slide" or "bend"
	Value    int    // expression
	Raw      []byte // external_midi
}

// Theme has the colors of the app.
type Theme struct {
	Black, White, Gray, DarkGray, Select, DirColor, Accent, OnColor, OffColor Color
	CrumbBg, CrumbCol, StatusBg, StatusCol                                    Color
}

// Push is the Push, as your add-on sees it. All its functions can be called from any goroutine.
type Push struct {
	Device string // "Push 2" or "Push 3"
	Theme  Theme
	// Saved is what Save got the last time, or nil.
	Saved json.RawMessage

	ops     []string
	maySave bool
	pipe    *pipe

	mu       sync.Mutex
	lights   map[light]int
	pictures int
}

// light is a pad by its note or a button by its controller.
type light struct {
	button bool
	n      int
}

// Supports says if the app draws this operation, for example "knob".
func (p *Push) Supports(kind string) bool { return slices.Contains(p.ops, kind) }

// Pad lights a pad. col and row from the bottom left, 0 to 7. color: name or number of the palette, 0
// is off. Only changes go out: set all pads for each picture if you like.
func (p *Push) Pad(col, row int, color any) {
	if col < 0 || col > 7 || row < 0 || row > 7 {
		panic(fmt.Sprintf("no pad %d, %d", col, row))
	}
	p.mu.Lock()
	defer p.mu.Unlock()
	p.set(light{false, 36 + 8*row + col}, number(color))
}

// Button lights a button. button: name, for example "Play", or controller. Some buttons are white only:
// there color is how bright, 0 to 127.
func (p *Push) Button(button, color any) {
	all, ok := Buttons[p.Device]
	if !ok {
		all = Buttons["Push 3"]
	}
	cc, ok := pick(button, all)
	if !ok {
		panic(fmt.Sprintf("%s has no button %#v", p.Device, button))
	}
	p.mu.Lock()
	defer p.mu.Unlock()
	p.set(light{true, cc}, number(color))
}

// Dark turns off all lights of this add-on.
func (p *Push) Dark() {
	p.mu.Lock()
	defer p.mu.Unlock()
	for _, l := range p.sorted() {
		p.set(l, 0)
	}
}

// With the lock held.
func (p *Push) set(l light, color int) {
	now := p.lights[l]
	p.lights[l] = color
	if now != color {
		p.send(l, color)
	}
}

func (p *Push) send(l light, color int) {
	if l.button {
		p.pipe.call("set_button", setButton{l.n, color})
	} else {
		p.pipe.call("set_pad", setPad{l.n, color})
	}
}

// Pads first, lowest number first.
func (p *Push) sorted() []light {
	all := make([]light, 0, len(p.lights))
	for l := range p.lights {
		all = append(all, l)
	}
	slices.SortFunc(all, func(a, b light) int {
		if a.button != b.button {
			if a.button {
				return 1
			}
			return -1
		}
		return a.n - b.n
	})
	return all
}

type setPad struct {
	Note   int `json:"note"`
	Colour int `json:"colour"`
}

type setButton struct {
	CC         int `json:"cc"`
	Brightness int `json:"brightness"`
}

func (p *Push) pictured() {
	p.pictures++
	if p.pictures < again {
		return
	}
	p.pictures = 0
	p.mu.Lock()
	defer p.mu.Unlock()
	for _, l := range p.sorted() {
		p.send(l, p.lights[l])
	}
}

// MIDI to other programs. Needs "needs_midi_out": true in manifest.json. Channels are 1 to 16.

// Note plays a note.
func (p *Push) Note(ch, note, vel int) {
	p.pipe.call("send_note", struct {
		Ch   int `json:"ch"`
		Note int `json:"note"`
		Vel  int `json:"vel"`
	}{ch, note, vel})
}

// NoteOff ends a note.
func (p *Push) NoteOff(ch, note int) {
	p.pipe.call("note_off", struct {
		Ch   int `json:"ch"`
		Note int `json:"note"`
	}{ch, note})
}

// CC sends a controller.
func (p *Push) CC(ch, cc, val int) {
	p.pipe.call("send_cc", struct {
		Ch  int `json:"ch"`
		CC  int `json:"cc"`
		Val int `json:"val"`
	}{ch, cc, val})
}

// Clock sends one of 24 clocks for each quarter note.
func (p *Push) Clock() { p.pipe.call("send_clock", nil) }

// Start sends MIDI Start.
func (p *Push) Start() { p.pipe.call("send_start", nil) }

// Resume goes on where Stop was: MIDI Continue.
func (p *Push) Resume() { p.pipe.call("send_continue", nil) }

// Stop sends MIDI Stop.
func (p *Push) Stop() { p.pipe.call("send_stop", nil) }

// Save keeps one document, for this add-on and this Push: all that json.Marshal takes.
func (p *Push) Save(doc any) error {
	b, err := json.Marshal(doc)
	if err != nil {
		return err
	}
	if p.maySave {
		p.pipe.call("store_set", map[string]json.RawMessage{"doc": b})
	}
	return nil
}

// Log shows a line to the user, in the terminal.
func (p *Push) Log(text string) {
	p.pipe.call("log", map[string]string{"message": text})
}

// ---- messages

type message struct {
	ID     int             `json:"id,omitempty"`
	Method string          `json:"method,omitempty"`
	Params json.RawMessage `json:"params,omitempty"`
	Result json.RawMessage `json:"result,omitempty"`
	Error  string          `json:"error,omitempty"`
}

// pipe goes to the app. A line is written as a whole. If the app is gone, nothing happens.
type pipe struct {
	mu sync.Mutex
	to io.Writer
}

func (p *pipe) send(m message) {
	b, err := json.Marshal(m)
	if err != nil {
		panic(err) // our own types only
	}
	p.mu.Lock()
	defer p.mu.Unlock()
	p.to.Write(append(b, '\n')) // failed: the end of stdin comes too, and ends us in order
}

func (p *pipe) call(method string, params any) {
	m := message{ID: slices.Index(calls, method) + 1, Method: method}
	if params != nil {
		b, err := json.Marshal(params)
		if err != nil {
			panic(err)
		}
		m.Params = b
	}
	p.send(m)
}

func (p *pipe) answer(id int, result string) {
	if id != 0 {
		p.send(message{ID: id, Result: json.RawMessage(result)})
	}
}

func (p *pipe) refuse(id int, why string) {
	if id != 0 {
		p.send(message{ID: id, Error: why})
	}
}

type ears struct {
	from *bufio.Reader
	// Came while we waited for the document.
	before []message
}

// hear gives the next message. A line that is none is left out. False: the app is gone.
func (e *ears) hear() (message, bool) {
	for {
		line, err := e.from.ReadBytes('\n')
		var m message
		if len(bytes.TrimSpace(line)) > 0 && json.Unmarshal(line, &m) == nil {
			return m, true
		}
		if err != nil {
			return message{}, false
		}
	}
}

func (e *ears) next() (message, bool) {
	if len(e.before) > 0 {
		m := e.before[0]
		e.before = e.before[1:]
		return m, true
	}
	return e.hear()
}

// document waits for the answer to store_get.
func (e *ears) document() (message, bool) {
	for {
		m, ok := e.hear()
		if !ok || m.Method == "" && m.ID == 1 {
			return m, ok
		}
		e.before = append(e.before, m)
	}
}

func newPush(p *pipe, params json.RawMessage) *Push {
	var init struct {
		Device string            `json:"device"`
		Theme  map[string][4]int `json:"theme"`
		Ops    []string          `json:"supported_ops"`
	}
	json.Unmarshal(params, &init) // what is missing stays empty
	if init.Device == "" {
		init.Device = "Push 3"
	}
	color := func(name string) Color {
		c := init.Theme[name]
		return Color{uint8(c[0]), uint8(c[1]), uint8(c[2]), uint8(c[3])}
	}
	return &Push{
		Device: init.Device,
		Theme: Theme{
			Black: color("black"), White: color("white"), Gray: color("gray"), DarkGray: color("dark_gray"),
			Select: color("select"), DirColor: color("dir_color"), Accent: color("accent"),
			OnColor: color("on_color"), OffColor: color("off_color"),
			CrumbBg: color("crumb_bg"), CrumbCol: color("crumb_col"),
			StatusBg: color("status_bg"), StatusCol: color("status_col"),
		},
		ops: init.Ops, maySave: true, pipe: p, lights: map[light]int{},
	}
}

// False: from a newer app, or damaged.
func eventOf(params json.RawMessage) (Event, bool) {
	var h struct {
		Kind string `json:"kind"`
		Data struct {
			Event
			Kind string `json:"kind"`
			CC   int    `json:"cc"`
		} `json:"data"`
	}
	if json.Unmarshal(params, &h) != nil {
		return Event{}, false
	}
	e := h.Data.Event
	e.Kind, e.CC, e.What = h.Kind, h.Data.CC, h.Data.Kind
	known := []string{"pad", "button", "encoder", "touch", "expression", "external_midi"}
	return e, slices.Contains(known, h.Kind)
}

// Run runs your add-on until the app closes it. Then let main end. From now on os.Stdout is stderr:
// fmt.Println must not write between the messages.
func Run(addon Addon) {
	to := os.Stdout
	os.Stdout = os.Stderr
	signal.Ignore(syscall.SIGPIPE) // else a clock ends us before Close, when the app is gone
	run(os.Stdin, to, addon)
}

func run(from io.Reader, to io.Writer, addon Addon) {
	p := &pipe{to: to}
	in := &ears{from: bufio.NewReader(from)}
	var push *Push
	complained := map[int]time.Time{}
	closed := 0

loop:
	for {
		m, ok := in.next()
		if !ok {
			break
		}
		switch {
		case m.Method == "":
			if push == nil || m.Error == "" || m.ID < 1 || m.ID > len(calls) {
				continue
			}
			if at, ok := complained[m.ID]; !ok || time.Since(at) >= complain {
				complained[m.ID] = time.Now()
				push.Log(calls[m.ID-1] + ": " + m.Error)
			}
		case m.Method == "init" && push == nil:
			p.call("store_get", nil)
			doc, ok := in.document()
			if !ok {
				return
			}
			push = newPush(p, m.Params)
			var result struct {
				Doc json.RawMessage `json:"doc"`
			}
			json.Unmarshal(doc.Result, &result)
			if string(result.Doc) != "null" {
				push.Saved = result.Doc
			}
			if doc.Error != "" {
				// a person can still repair the file: nothing is written over it
				push.maySave = false
				push.Log("nothing is saved in this run: " + doc.Error)
			}
			if addon.Start != nil {
				if err := addon.Start(push); err != nil {
					push.Dark()
					p.refuse(m.ID, err.Error())
					return
				}
			}
			p.answer(m.ID, "{}")
		case m.Method == "close":
			closed = m.ID
			break loop
		case m.Method == "handle":
			if e, ok := eventOf(m.Params); ok && push != nil && addon.Event != nil {
				addon.Event(push, e)
			}
		case m.Method == "draw" && push != nil:
			frame := &Frame{ops: []op{}}
			if addon.Draw != nil {
				addon.Draw(push, frame)
			}
			push.pictured()
			b, err := json.Marshal(struct {
				Ops    []op `json:"ops"`
				Failed int  `json:"failed"`
			}{frame.ops, frame.failed})
			if err != nil {
				panic(err)
			}
			p.answer(m.ID, string(b))
		case m.Method == "init" || m.Method == "draw":
			p.refuse(m.ID, "init must come first, and once")
		default:
			p.refuse(m.ID, fmt.Sprintf("unknown method %q", m.Method))
		}
	}
	if push != nil {
		if addon.Close != nil {
			addon.Close(push)
		}
		push.Dark()
	}
	p.answer(closed, "{}")
}
