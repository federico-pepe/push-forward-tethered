package pushforward

import (
	"encoding/json"
	"fmt"
)

// Color is a color for the screen. The zero value is "not set": the app then takes its own.
type Color struct{ R, G, B, A uint8 }

// RGB gives a color of the palette for the screen, by number or name.
func RGB(color any) Color {
	n := Colors[number(color)]
	return Color{uint8(n >> 16), uint8(n >> 8), uint8(n), 255}
}

// number of the palette from a number or a name. Anything else is a mistake in your add-on.
func number(color any) int {
	n, ok := pick(color, ColorNames)
	if !ok {
		panic(fmt.Sprintf("no color %#v", color))
	}
	return n
}

func pick(v any, names map[string]int) (int, bool) {
	n, ok := 0, true
	switch v := v.(type) {
	case string:
		n, ok = names[v]
	case int:
		n = v
	case uint8:
		n = int(v)
	default:
		ok = false
	}
	return n, ok && n >= 0 && n < 128
}

// State of a SoftButton.
type State int

// The states of a SoftButton.
const (
	Neutral State = iota
	On
	Off
	Confirm
)

// Knob is for Knob, KnobFull, KnobArc and Fader.
type Knob struct {
	Label           string
	Value, Min, Max float64
	Color           Color
	ValueScale      int  // size of the number
	Bipolar         bool // KnobArc fills from the middle
}

// KvRow has a label left and a value right.
type KvRow struct {
	Label, Value string
	ValueCol     Color
}

// ListRow is one row of a list.
type ListRow struct {
	Text        string
	Bg, TextCol Color
}

// ListView is a list with a bar on top.
type ListView struct {
	Rows           []ListRow
	Cursor, Scroll int
	Breadcrumb     string
	Status         string // shown instead of Breadcrumb
	EmptyText      string // shown if there are no rows
}

// HListView goes from left to right.
type HListView struct {
	Cols           []ListRow
	Cursor, Scroll int
	Breadcrumb     string
	Status         string
	EmptyText      string
}

// SoftButton is the name of a button below the screen.
type SoftButton struct {
	Label string
	State State
	Group int // buttons with the same number get a line in the same color, 0 is none
	Color Color
}

// HeaderCol is one of the 8 columns of TouchHeader.
type HeaderCol struct {
	Col         int
	Label       string // what the button above does
	Toggle, On  bool   // shows an On/Off box after Label
	Name, Value string // of the knob
	ValueColor  Color
}

type op struct {
	Kind   string          `json:"kind"`
	Params json.RawMessage `json:"params"`
}

// Frame is one picture, 960 x 160. Text is ASCII only.
type Frame struct {
	ops    []op
	failed int
}

type dict map[string]any

func (f *Frame) add(kind string, params dict) {
	b, err := json.Marshal(params)
	if err != nil { // a number that JSON does not have
		f.failed++
		return
	}
	f.ops = append(f.ops, op{kind, b})
}

// Text draws text. baseline is the line that the letters stand on.
func (f *Frame) Text(x, baseline int, s string, c Color) {
	f.add("text", dict{"x": x, "baseline": baseline, "s": s, "c": c})
}

// TextScaled draws each pixel of the font as scale x scale pixels.
func (f *Frame) TextScaled(x, baseline int, s string, c Color, scale int) {
	f.add("text", dict{"x": x, "baseline": baseline, "s": s, "c": c, "scale": scale})
}

// StyledText is only for old add-ons.
func (f *Frame) StyledText(x, baseline int, s string, c Color, weight int, size float64) {
	f.add("styledtext", dict{"x": x, "baseline": baseline, "s": s, "c": c, "weight": weight, "size": size})
}

// Rect fills.
func (f *Frame) Rect(x, y, w, h int, c Color) {
	f.add("rect", dict{"x": x, "y": y, "w": w, "h": h, "c": c})
}

// Border is 1 pixel wide, inside.
func (f *Frame) Border(x, y, w, h int, c Color) {
	f.add("border", dict{"x": x, "y": y, "w": w, "h": h, "c": c})
}

// HLine goes n pixels to the right.
func (f *Frame) HLine(x, y, n int, c Color) {
	f.add("hline", dict{"x": x, "y": y, "n": n, "c": c})
}

// VLine goes n pixels down.
func (f *Frame) VLine(x, y, n int, c Color) {
	f.add("vline", dict{"x": x, "y": y, "n": n, "c": c})
}

// Meter fills from the left. frac is 0 to 1.
func (f *Frame) Meter(x, y, w, h int, frac float64, fg, bg Color) {
	f.add("meter", dict{"x": x, "y": y, "w": w, "h": h, "frac": frac, "fg": fg, "bg": bg})
}

// MeterV fills from the bottom.
func (f *Frame) MeterV(x, y, w, h int, frac float64, fg, bg Color) {
	f.add("meterv", dict{"x": x, "y": y, "w": w, "h": h, "frac": frac, "fg": fg, "bg": bg})
}

// Arc draws frac of a full turn, from 12 o'clock.
func (f *Frame) Arc(cx, cy, r int, frac float64, c Color) {
	f.add("arc", dict{"cx": cx, "cy": cy, "r": r, "frac": frac, "c": c})
}

// Knob is a ring that fills.
func (f *Frame) Knob(cx, cy, r int, k Knob) {
	f.add("knob", dict{"cx": cx, "cy": cy, "r": r, "k": k})
}

// KnobFull is a circle with a pointer.
func (f *Frame) KnobFull(cx, cy, r int, k Knob) {
	f.add("knobfull", dict{"cx": cx, "cy": cy, "r": r, "k": k})
}

// KnobArc is open at the bottom, from 7 to 5 o'clock.
func (f *Frame) KnobArc(cx, cy, r int, k Knob) {
	f.add("knobarc", dict{"cx": cx, "cy": cy, "r": r, "k": k})
}

// Fader is a bar with a handle.
func (f *Frame) Fader(x, y, w, h int, k Knob) {
	f.add("fader", dict{"x": x, "y": y, "w": w, "h": h, "k": k})
}

// List shows rows, a bar on top and a scrollbar.
func (f *Frame) List(view ListView, y, w, rowH, maxY int) {
	f.add("list", dict{"view": view, "y": y, "w": w, "row_h": rowH, "max_y": maxY})
}

// HList is the same from left to right.
func (f *Frame) HList(view HListView, y, w, h, colW, maxX int) {
	f.add("hlist", dict{"view": view, "y": y, "w": w, "h": h, "col_w": colW, "max_x": maxX})
}

// Header is a bar with a title.
func (f *Frame) Header(y, w, h int, s string) {
	f.add("header", dict{"y": y, "w": w, "h": h, "s": s})
}

// StatusBar is a bar with a message.
func (f *Frame) StatusBar(y, w, h int, s string, isError bool) {
	f.add("statusbar", dict{"y": y, "w": w, "h": h, "s": s, "is_error": isError})
}

// Breadcrumb shows status in its place if that is not empty.
func (f *Frame) Breadcrumb(y, w int, breadcrumb, status string) {
	f.add("breadcrumb", dict{"y": y, "w": w, "breadcrumb": breadcrumb, "status": status})
}

// KvRows draws rows until maxY.
func (f *Frame) KvRows(y, w, rowH, labelW, maxY int, rows []KvRow) {
	f.add("kvrows", dict{"y": y, "w": w, "row_h": rowH, "label_w": labelW, "max_y": maxY, "rows": rows})
}

// BotStrip shows the names of the eight buttons below the screen.
func (f *Frame) BotStrip(y, w, colW, h int, buttons [8]SoftButton, hint string) {
	f.add("botstrip", dict{"y": y, "w": w, "col_w": colW, "h": h, "buttons": buttons, "hint": hint})
}

// TouchHeader dims the picture and shows the columns over it. Call it last.
func (f *Frame) TouchHeader(cols []HeaderCol) {
	f.add("touchheader", dict{"cols": cols})
}

// PadGrid draws colors[row][col], row 0 at the bottom as on Push.
func (f *Frame) PadGrid(x, y, cell int, colors [][]Color) {
	f.add("padgrid", dict{"x": x, "y": y, "cell": cell, "colors": colors})
}

// Envelope is a line through points, 0 (bottom) to 1.
func (f *Frame) Envelope(x, y, w, h int, points []float64, c Color) {
	f.add("envelope", dict{"x": x, "y": y, "w": w, "h": h, "points": points, "c": c})
}
