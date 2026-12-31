// Records what push-tethered-app draws and sends, for the tests of push-frame. How to run: README.md.
package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"hash/fnv"
	"image"
	"image/color"
	"image/png"
	"math/rand"
	"os"
	"path/filepath"
	"reflect"
	"sort"
	"strings"
	"sync"
	"time"

	"github.com/federico-pepe/ableton-push-hack/core/gfx/widgets"
	"github.com/federico-pepe/push-tethered-app/internal/host/procmod"
	"github.com/federico-pepe/push-tethered-app/internal/module"
	"github.com/federico-pepe/push-tethered-app/internal/pushmap"
	"github.com/federico-pepe/push-tethered-app/internal/renderframe"
)

func must(err error) {
	if err != nil {
		panic(err)
	}
}

type file struct {
	f *os.File
	w *bufio.Writer
}

func create(dir, name string) *file {
	f, err := os.Create(filepath.Join(dir, name))
	must(err)
	return &file{f, bufio.NewWriter(f)}
}

func (o *file) line(v ...any) {
	e := json.NewEncoder(o.w)
	e.SetEscapeHTML(false)
	must(e.Encode(v))
}

func (o *file) close() { must(o.w.Flush()); must(o.f.Close()) }

// ---- pictures

func picture() *image.NRGBA {
	img := image.NewNRGBA(image.Rect(0, 0, 960, 160))
	for i := 3; i < len(img.Pix); i += 4 {
		img.Pix[i] = 255
	}
	return img
}

func hash(img *image.NRGBA) string {
	h := fnv.New64a()
	h.Write(img.Pix)
	return fmt.Sprintf("%016x", h.Sum64())
}

func save(name string, img *image.NRGBA) {
	dir := os.Getenv("PICTURES")
	if dir == "" {
		return
	}
	f, err := os.Create(filepath.Join(dir, strings.ReplaceAll(name, "/", "_")+".png"))
	must(err)
	must(png.Encode(f, img))
	must(f.Close())
}

// Helvetica Neue is not on every computer, and Rust draws it in another font.
func styled(f *module.Frame) bool {
	for _, op := range f.Ops() {
		if op.Kind == "styledtext" {
			return true
		}
	}
	return false
}

// A crash of the Go app gives "panic" in place of the hash.
func draw(name string, f *module.Frame) (st renderframe.RenderStats, sum string) {
	defer func() {
		if recover() != nil {
			st, sum = renderframe.RenderStats{}, "panic"
		}
	}()
	img := picture()
	st = renderframe.Render(f, img, widgets.Default)
	save(name, img)
	if styled(f) {
		return st, ""
	}
	return st, hash(img)
}

// ---- ops

func gradient(alpha bool) *image.NRGBA {
	img := image.NewNRGBA(image.Rect(0, 0, 40, 30))
	for y := range 30 {
		for x := range 40 {
			a := uint8(255)
			if alpha {
				a = uint8(x * 6)
			}
			img.SetNRGBA(x, y, color.NRGBA{uint8(x * 6), uint8(y * 8), uint8(x ^ y), a})
		}
	}
	return img
}

var params = map[string]any{
	"rect": module.RectParams{}, "border": module.RectParams{}, "text": module.TextParams{},
	"styledtext": module.StyledTextParams{}, "hline": module.LineParams{}, "vline": module.LineParams{},
	"meter": module.MeterParams{}, "meterv": module.MeterVParams{}, "arc": module.ArcParams{},
	"padgrid": module.PadGridParams{}, "knob": module.KnobParams{}, "knobfull": module.KnobParams{},
	"knobarc": module.KnobParams{}, "fader": module.FaderParams{}, "envelope": module.EnvelopeParams{},
	"header": module.HeaderParams{}, "statusbar": module.StatusBarParams{}, "breadcrumb": module.BreadcrumbParams{},
	"kvrows": module.KVRowsParams{}, "list": module.ListParams{}, "hlist": module.HListParams{},
	"botstrip": module.BotStripParams{}, "touchheader": module.TouchHeaderParams{}, "image": module.ImageParams{},
}

var ints = map[string][2]int{
	"X": {-60, 1000}, "CX": {-20, 980}, "Y": {-20, 170}, "CY": {-10, 170}, "Baseline": {-5, 175},
	"W": {-3, 970}, "H": {-3, 120}, "R": {-2, 75}, "N": {-10, 970}, "Scale": {-1, 6}, "Weight": {0, 4},
	"RowH": {8, 26}, "LabelW": {0, 200}, "MaxY": {0, 175}, "MaxX": {0, 1000}, "ColW": {10, 240},
	"Cursor": {-1, 12}, "Scroll": {0, 9}, "State": {-1, 5}, "Group": {0, 7}, "Col": {-1, 9},
	"Cell": {-1, 22}, "ValueScale": {-1, 4}, "Ref": {0, 2},
}

var words = []string{
	"", "", "A", "Cutoff", "120.0", "-6.0 dB", "root / folder / deep", "a{b}|c~ \\ \"q\" <&>", "caf\u00e9",
	"cut\u2026", "tab\there", "\U0001f600 smile", "\u4e2d\u6587", strings.Repeat("long text ", 16),
}

func fill(r *rand.Rand, name string, v reflect.Value) {
	if v.Type() == reflect.TypeOf(color.NRGBA{}) {
		c := color.NRGBA{uint8(r.Intn(256)), uint8(r.Intn(256)), uint8(r.Intn(256)), 255}
		switch r.Intn(5) {
		case 0:
			c = color.NRGBA{}
		case 1:
			c.A = uint8(r.Intn(256))
		}
		v.Set(reflect.ValueOf(c))
		return
	}
	switch v.Kind() {
	case reflect.Struct:
		for i := range v.NumField() {
			fill(r, v.Type().Field(i).Name, v.Field(i))
		}
	case reflect.Array:
		for i := range v.Len() {
			if r.Intn(5) > 0 {
				fill(r, name, v.Index(i))
			}
		}
	case reflect.Slice:
		n := r.Intn(12)
		v.Set(reflect.MakeSlice(v.Type(), n, n))
		for i := range n {
			fill(r, name, v.Index(i))
		}
	case reflect.Int:
		b, ok := ints[name]
		if !ok {
			panic("no range for " + name)
		}
		v.SetInt(int64(b[0] + r.Intn(b[1]-b[0])))
	case reflect.Float64:
		switch name {
		case "Frac", "Points":
			v.SetFloat(float64(r.Float64()*1.5) - 0.25) // float64(): the same number on each processor
		case "Size":
			v.SetFloat(1 + float64(r.Float64()*40))
		default:
			f := float64(r.Float64()*300) - 150
			if r.Intn(2) == 0 {
				f = float64(int(f))
			}
			v.SetFloat(f)
		}
	case reflect.Bool:
		v.SetBool(r.Intn(2) == 0)
	case reflect.String:
		v.SetString(words[r.Intn(len(words))])
	case reflect.Pointer: // an icon: only for modules in the app
	default:
		panic(v.Kind())
	}
}

// Text that Go's own encoder never makes.
var odd = [][3]string{
	{"no params", "rect", ""},
	{"null", "rect", `null`},
	{"empty", "rect", `{}`},
	{"array", "rect", `[1,2]`},
	{"no color is white", "rect", `{"x":5,"y":5,"w":50,"h":50}`},
	{"null color is white", "rect", `{"x":5,"y":5,"w":50,"h":50,"c":null}`},
	{"clear color with red", "rect", `{"x":5,"y":5,"w":50,"h":50,"c":{"R":9}}`},
	{"other case", "rect", `{"X":5,"Y":5,"W":50,"H":50,"C":{"r":200,"g":30,"b":10,"a":255}}`},
	{"twice", "rect", `{"x":5,"x":90,"y":5,"w":50,"h":50}`},
	{"twice in two cases", "rect", `{"x":5,"X":90,"y":5,"w":50,"h":50}`},
	{"twice, last null", "rect", `{"x":5,"x":null,"y":5,"w":50,"h":50}`},
	{"two half colors", "rect", `{"w":50,"h":50,"c":{"R":200,"A":255},"c":{"G":100}}`},
	{"unknown name", "rect", `{"x":5,"y":5,"w":50,"h":50,"new":{"a":[1,{"b":null}]}}`},
	{"point zero", "rect", `{"x":5.0,"w":50,"h":50}`},
	{"exponent", "rect", `{"x":1e2,"w":50,"h":50}`},
	{"minus zero", "rect", `{"x":-0,"w":50,"h":50}`},
	{"text for a number", "rect", `{"x":"5","w":50,"h":50}`},
	{"number for text", "text", `{"x":5,"baseline":50,"s":12}`},
	{"color 256", "rect", `{"w":50,"h":50,"c":{"R":256,"A":255}}`},
	{"color -1", "rect", `{"w":50,"h":50,"c":{"R":-1,"A":255}}`},
	{"color as list", "rect", `{"w":50,"h":50,"c":[1,2,3,4]}`},
	{"too big for a float", "meter", `{"w":50,"h":50,"frac":1e400}`},
	{"too small for a float", "meter", `{"w":50,"h":50,"frac":1e-400}`},
	{"too big, unknown name", "rect", `{"w":50,"h":50,"new":1e400}`},
	{"too big for an int", "rect", `{"x":1,"w":99999999999999999999,"h":50}`},
	{"whole float", "meter", `{"w":50,"h":50,"frac":1}`},
	{"half a character", "text", `{"x":5,"baseline":50,"s":"a\ud83d"}`},
	{"other half", "text", `{"x":5,"baseline":50,"s":"\ude00b"}`},
	{"half and a letter", "text", `{"x":5,"baseline":50,"s":"\ud83d\u0041"}`},
	{"two first halves", "text", `{"x":5,"baseline":50,"s":"\ud83d\ud83d\ude00"}`},
	{"whole character", "text", `{"x":5,"baseline":50,"s":"\ud83d\ude00"}`},
	{"a backslash, no half", "text", `{"x":5,"baseline":50,"s":"\\ud83d"}`},
	{"half in a name", "rect", `{"w":50,"h":50,"\ud83d":1}`},
	{"name with an escape", "rect", `{"\u0077":50,"h":50}`},
	{"long s is s", "text", `{"x":5,"baseline":50,"` + "\u017f" + `":"abc"}`},
	{"scale 0", "text", `{"x":5,"baseline":50,"s":"abc","scale":0}`},
	{"small names in a knob", "knob", `{"cx":100,"cy":80,"r":30,"k":{"label":"a","value":5,"max":10,"valuescale":2}}`},
	{"one button", "botstrip", `{"y":140,"w":960,"col_w":120,"h":20,"buttons":[{"Label":"A"}]}`},
	{"nine buttons", "botstrip", `{"y":140,"w":960,"col_w":120,"h":20,"buttons":[{},{},{},{},{},{},{},{"Label":"H"},{"Label":"I"}]}`},
	{"nine buttons, last bad", "botstrip", `{"y":140,"w":960,"col_w":120,"h":20,"buttons":[{},{},{},{},{},{},{},{},7]}`},
	{"null button", "botstrip", `{"y":140,"w":960,"col_w":120,"h":20,"buttons":[null,{"Label":"B"}]}`},
	{"null rows", "kvrows", `{"y":10,"w":300,"row_h":14,"max_y":100,"rows":null}`},
	{"null row", "kvrows", `{"y":10,"w":300,"row_h":14,"max_y":100,"rows":[null,{"Label":"a"}]}`},
	{"ragged grid", "padgrid", `{"x":10,"y":10,"cell":14,"colors":[[{"R":255,"A":255},{},{"G":255,"A":255}],[{"B":255,"A":255}],[]]}`},
	{"empty grid", "padgrid", `{"x":10,"y":10,"cell":14,"colors":[]}`},
	{"grid, first row empty", "padgrid", `{"x":10,"y":10,"cell":14,"colors":[[],[{"R":255,"A":255}]]}`},
	{"null point", "envelope", `{"x":10,"y":10,"w":300,"h":100,"points":[0,null,1]}`},
	{"one point", "envelope", `{"x":10,"y":10,"w":300,"h":100,"points":[0.5]}`},
	{"unknown op", "sparkline", `{"x":1}`},
	{"kind in capitals", "RECT", `{"w":50,"h":50}`},
	{"no such image", "image", `{"ref":7}`},
	{"image mixes not", "image", `{"x":50,"y":20,"ref":1}`},
	{"image over the edge", "image", `{"x":-10,"y":140,"ref":0}`},
	{"group -1", "botstrip", `{"y":140,"w":960,"col_w":120,"h":20,"buttons":[{"Label":"A","Group":-1}]}`},
	{"scroll -1", "list", `{"y":0,"w":960,"row_h":14,"max_y":160,"view":{"Scroll":-1,"Rows":[{"Text":"a"}]}}`},
	{"scroll -1 across", "hlist", `{"y":0,"w":960,"h":100,"col_w":120,"max_x":960,"view":{"Scroll":-1,"Cols":[{"Text":"a"}]}}`},
	{"styled, no size", "styledtext", `{"x":5,"baseline":50,"s":"abc"}`},
}

func recordOps(out *file) {
	one := func(name, kind string, p json.RawMessage) {
		f := module.NewFrame(960, 160)
		if kind == "image" { // refs 0 and 1, outside the picture
			f.Image(2000, 2000, gradient(false))
			f.Image(2000, 2000, gradient(true))
		}
		f.AppendRaw(kind, p)
		st, h := draw("op-"+name, f)
		out.line("op", name, kind, string(p), st.Unknown, st.Failed, h)
	}
	for _, o := range odd {
		var p json.RawMessage
		if o[2] != "" {
			p = json.RawMessage(o[2])
		}
		one(o[0], o[1], p)
	}
	kinds := make([]string, 0, len(params))
	for k := range params {
		kinds = append(kinds, k)
	}
	sort.Strings(kinds)
	if !reflect.DeepEqual(kinds, renderframe.SupportedOps()) {
		panic("the list of ops is not complete")
	}
	for n, k := range kinds {
		r := rand.New(rand.NewSource(int64(n + 1)))
		for i := range 100 {
			v := reflect.New(reflect.TypeOf(params[k])).Elem()
			fill(r, "", v)
			b, err := json.Marshal(v.Interface())
			must(err)
			one(fmt.Sprintf("%s %d", k, i), k, b)
		}
	}
}

func recordScenes(out *file) {
	names := make([]string, 0, len(frameScenes))
	for n := range frameScenes {
		names = append(names, n)
	}
	sort.Strings(names)
	for _, n := range names {
		f := module.NewFrame(960, 160)
		frameScenes[n](f)
		_, h := draw("scene-"+n, f)
		out.line("scene", n, f.Ops(), h)
	}
}

// ---- a host that writes down its calls

type host struct {
	mu    sync.Mutex
	calls [][]any
	doc   json.RawMessage
}

func (h *host) add(v ...any) error {
	h.mu.Lock()
	defer h.mu.Unlock()
	h.calls = append(h.calls, v)
	return nil
}

func (h *host) take() [][]any {
	h.mu.Lock()
	defer h.mu.Unlock()
	c := h.calls
	h.calls = nil
	return c
}

func (h *host) Device() pushmap.Device         { return pushmap.Push3 }
func (h *host) Theme() module.Theme            { return widgets.Default }
func (h *host) SetPad(n, c byte)               { h.add("set_pad", n, c) }
func (h *host) SetButton(cc, v byte)           { h.add("set_button", cc, v) }
func (h *host) SendCC(ch, cc, v byte) error    { return h.add("send_cc", ch, cc, v) }
func (h *host) SendNote(ch, n, v byte) error   { return h.add("send_note", ch, n, v) }
func (h *host) NoteOff(ch, n byte) error       { return h.add("note_off", ch, n) }
func (h *host) SendClock() error               { return h.add("send_clock") }
func (h *host) SendStart() error               { return h.add("send_start") }
func (h *host) SendContinue() error            { return h.add("send_continue") }
func (h *host) SendStop() error                { return h.add("send_stop") }
func (h *host) SupportedOps() []string         { return renderframe.SupportedOps() }
func (h *host) Log(format string, args ...any) { h.add("log", fmt.Sprintf(format, args...)) }
func (h *host) Store() module.Store            { return h }
func (h *host) Set(v any) error {
	b, err := json.Marshal(v)
	if err != nil {
		return err
	}
	h.doc = b
	return h.add("store_set", string(b))
}
func (h *host) Get(v any) error {
	h.add("store_get")
	if h.doc == nil {
		return nil
	}
	return json.Unmarshal(h.doc, v)
}

// ---- add-ons

func press(cc byte) []module.Event {
	return []module.Event{module.Button{CC: cc, Pressed: true}, module.Button{CC: cc}}
}

func pad(note byte) []module.Event {
	p := module.Pad{Note: note, Col: int(note-36) % 8, Row: int(note-36) / 8, Channel: 1, Velocity: 100, Pressed: true}
	q := p
	q.Pressed, q.Velocity = false, 0
	return []module.Event{p, q}
}

func turn(i, by int) []module.Event {
	t := module.Touch{Note: byte(i), Touched: true}
	return []module.Event{t, module.Encoder{CC: byte(71 + i), Index: i, Delta: by}}
}

// Buttons: above and below the screen, arrows, pages. Not Play: then the picture follows the clock.
func steps() [][]module.Event {
	s := [][]module.Event{nil, pad(36), pad(63), pad(99)}
	for i := range 8 {
		s = append(s, turn(i, 3), turn(i, -1))
	}
	for i := range 8 {
		s = append(s, press(byte(102+i)), press(byte(20+i)))
	}
	for _, cc := range []byte{44, 45, 46, 47, 62, 63, 110, 112, 113, 58, 59, 48, 50, 51, 35} {
		s = append(s, press(cc), turn(1, 2), pad(40))
	}
	return s
}

func recordAddons(out *file, dirs []string) {
	for _, dir := range dirs {
		name := filepath.Base(dir)
		p, err := procmod.New(dir)
		must(err)
		h := &host{}
		must(p.Init(h))
		time.Sleep(300 * time.Millisecond)
		last := ""
		for i, evs := range steps() {
			for _, e := range evs {
				p.Handle(e)
			}
			f := module.NewFrame(960, 160)
			p.Draw(f)
			st, sum := draw(fmt.Sprintf("addon-%s-%d", name, i), f)
			if st.Unknown+st.Failed > 0 {
				panic(fmt.Sprint(name, i, st))
			}
			if sum != last { // the same picture again tests nothing
				out.line("addon", name, i, f.Ops(), sum)
			}
			last = sum
		}
		p.Close()
	}
}

// ---- messages

// Lines from an add-on. The host's calls and the answers are recorded.
var lines = []string{
	`{"method":"set_pad","params":{"note":36,"colour":11}}`,
	`{"method":"set_pad","params":{"NOTE":36,"Colour":11}}`,
	`{"method":"set_pad","params":{"note":300,"colour":11}}`,
	`{"method":"set_pad","params":{"note":36.0,"colour":11}}`,
	`{"method":"set_pad","params":null}`,
	`{"method":"set_pad","params":{}}`,
	`{"method":"set_pad"}`,
	`{"id":7,"method":"set_pad","params":{"note":36,"colour":11}}`,
	`{"method":"set_button","params":{"cc":85,"brightness":127}}`,
	`{"id":1,"method":"send_cc","params":{"ch":1,"cc":74,"val":127}}`,
	`{"method":"send_cc","params":{"ch":1,"cc":74,"val":127}}`,
	`{"id":2,"method":"send_cc","params":{"ch":-1}}`,
	`{"id":2,"method":"send_cc"}`,
	`{"id":2,"method":"send_cc","params":null}`,
	`{"id":3,"method":"send_note","params":{"ch":16,"note":60,"vel":100}}`,
	`{"id":4,"method":"note_off","params":{"ch":16,"note":60}}`,
	`{"id":5,"method":"send_clock"}`,
	`{"method":"send_clock","params":{"any":1}}`,
	`{"id":5,"method":"send_start"}`,
	`{"id":5,"method":"send_continue"}`,
	`{"id":5,"method":"send_stop"}`,
	`{"method":"log","params":{"message":"hello \u00e9 \ud83d <b>"}}`,
	`{"id":6,"method":"log","params":{"message":"no answer"}}`,
	`{"method":"log","params":{"message":5}}`,
	`{"id":8,"method":"store_get"}`,
	`{"id":9,"method":"store_set","params":{"doc":{"a":[1,2.50,1e400,"x"],"Z":null}}}`,
	`{"id":10,"method":"store_set","params":{"doc":{"a":[1,2.50],"Z":null, "b" : 1}}}`,
	`{"id":11,"method":"store_get","params":{}}`,
	`{"id":12,"method":"store_set","params":{"doc":null}}`,
	`{"id":13,"method":"store_get"}`,
	`{"id":14,"method":"store_set","params":{}}`,
	`{"id":14,"method":"store_set"}`,
	`{"method":"store_set","params":{"doc":5}}`,
	`{"id":15,"method":"explode","params":{}}`,
	`{"id":15,"method":"say \"hi\" \u00e9\n"}`,
	`{"method":"explode"}`,
	`{"ID":16,"Method":"send_clock"}`,
	`{"id":17.0,"method":"send_clock"}`,
	`{"id":"18","method":"send_clock"}`,
	`{"id":null,"method":"send_clock"}`,
	`{"id":-3,"method":"send_clock"}`,
	`{"id":19,"method":"send_clock","result":{},"error":"x"}`,
	`{"id":20,"method":"send_clock","new":[1e400]}`,
	`{"id":21,"method":"SEND_CLOCK"}`,
	`{"id":22,"method":""}`,
	`{"id":999,"result":{}}`,
	`{"id":23,"method":"send_clock"} x`,
	`   {"id":24,"method":"send_clock"}   `,
	`{"id":25,"method":"send_clock"`,
	`not json`,
	`null`,
	`[]`,
	`5`,
	``,
	"{\"method\":\"log\",\"params\":{\"message\":\"bad \xff\xfe\xe2\x82 bytes\"}}",
	"{\"id\":26,\"method\":\"send_clock\"}\r",
}

// Answers to "draw". ID stands for the number of the request.
var answers = []string{
	`{"id":ID,"result":{"ops":[{"kind":"rect","params":{"x":1,"y":2,"w":3,"h":4}}],"failed":0}}`,
	`{"id":ID,"result":{"ops":[{"kind":"rect","params":{"x":1e400}},{"kind":"new"},{"params":{}},{"kind":"rect","params":null}]}}`,
	`{"id":ID,"result":{"Ops":[{"Kind":"rect","Params":{"X":1}}],"Failed":3}}`,
	`{"id":ID,"result":{"ops":null}}`,
	`{"id":ID,"result":{}}`,
	`{"id":ID,"result":null}`,
	`{"id":ID}`,
	`{"id":ID,"result":[]}`,
	`{"id":ID,"result":{"ops":{}}}`,
	`{"id":ID,"result":{"ops":[5]}}`,
	`{"id":ID,"result":{"ops":[null]}}`,
	`{"id":ID,"result":{"ops":[{"kind":5}]}}`,
	`{"id":ID,"error":"it broke"}`,
	`{"id":ID,"error":"it broke","result":{"ops":[]}}`,
	`{"id":ID,"error":"","result":{"ops":[{"kind":"a","params":{"b":"\ud83d"}}]}}`,
}

var events = []module.Event{
	module.Pad{Note: 36, Col: 0, Row: 0, Channel: 1, Velocity: 100, Pressed: true},
	module.Pad{Note: 99, Col: 7, Row: 7, Channel: 16},
	module.Button{CC: 85, Name: "Play", Pressed: true},
	module.Button{CC: 1},
	module.Encoder{CC: 71, Index: 0, Delta: -11, Name: "Encoder 1"},
	module.Encoder{CC: 70, Index: -1, Delta: 1},
	module.Touch{Note: 0, Name: "Encoder 1", Touched: true},
	module.Touch{Note: 12},
	module.Expression{Channel: 2, Kind: "pressure", Value: 127},
	module.Expression{Channel: 3, Kind: "slide", Value: 64},
	module.Expression{Channel: 4, Kind: "bend", Value: -8192},
	module.ExternalMIDI{Raw: []byte{0xF8}},
	module.ExternalMIDI{Raw: []byte{0x90, 60, 100}},
	module.ExternalMIDI{Raw: []byte{0xF0, 0, 0x21, 0x1D, 0xF7}},
}

func recordMessages(out *file, here string) {
	dir, err := os.MkdirTemp("", "record")
	must(err)
	defer os.RemoveAll(dir)
	manifest := `{"id":"script","name":"Script","version":"1.0.0","exec":"python3 script.py"}`
	must(os.WriteFile(filepath.Join(dir, "manifest.json"), []byte(manifest), 0o644))
	src, err := os.ReadFile(filepath.Join(here, "script.py"))
	must(err)
	must(os.WriteFile(filepath.Join(dir, "script.py"), src, 0o644))
	var all []string
	for _, l := range append(append([]string{}, lines...), answers...) {
		all = append(all, fmt.Sprintf("%x", l))
	}
	must(os.WriteFile(filepath.Join(dir, "lines.txt"), []byte(strings.Join(all, "\n")), 0o644))
	must(os.WriteFile(filepath.Join(dir, "count.txt"), fmt.Append(nil, len(lines)), 0o644))

	p, err := procmod.New(dir)
	must(err)
	h := &host{}
	must(p.Init(h))
	calls := make([][][]any, len(lines))
	for i := range lines {
		h.take()
		p.Handle(module.Button{CC: byte(i)})
		p.Draw(module.NewFrame(960, 160))
		calls[i] = [][]any{}
		for _, c := range h.take() {
			if c[0] == "log" && c[1] == "<<end>>" {
				break
			}
			calls[i] = append(calls[i], c)
		}
	}
	type drawn struct {
		ops  []module.Op
		logs [][]any
	}
	var draws []drawn
	for range answers {
		h.take()
		f := module.NewFrame(960, 160)
		p.Draw(f)
		ops := append([]module.Op{}, f.Ops()...)
		draws = append(draws, drawn{ops, h.take()})
	}
	for _, e := range events {
		p.Handle(e)
	}
	p.Close()

	raw, err := os.ReadFile(filepath.Join(dir, "got.json"))
	must(err)
	var got struct {
		ToChild []string   `json:"to_child"`
		Answers [][]string `json:"answers"`
	}
	must(json.Unmarshal(raw, &got))
	for _, l := range got.ToChild {
		out.line("to_child", l)
	}
	for i, l := range lines {
		// bytes that are no text would get lost in JSON
		out.line("from_child", fmt.Sprintf("%x", l), l, calls[i], got.Answers[i])
	}
	for i, l := range answers {
		ops := [][]any{}
		for _, op := range draws[i].ops {
			var p any
			if op.Params != nil {
				p = string(op.Params)
			}
			ops = append(ops, []any{op.Kind, p})
		}
		out.line("drawn", l, ops, draws[i].logs)
	}
}

func main() {
	if len(os.Args) < 3 {
		fmt.Fprintln(os.Stderr, "usage: record OUT_DIR SCRIPT_DIR [ADDON_DIR...]\n       record OUT_DIR modules")
		os.Exit(2)
	}
	dir := os.Args[1]
	if os.Args[2] == "modules" {
		f := create(dir, "modules.txt")
		recordModules(f)
		f.close()
		return
	}
	run := func(name string, fn func(*file)) {
		f := create(dir, name)
		fn(f)
		f.close()
	}
	run("ops.txt", recordOps)
	run("scenes.txt", recordScenes)
	run("messages.txt", func(f *file) { recordMessages(f, os.Args[2]) })
	run("addons.txt", func(f *file) { recordAddons(f, os.Args[3:]) })
}
