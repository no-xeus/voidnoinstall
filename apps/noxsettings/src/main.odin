// noxsettings: settings panel for the sway desktop.
//
// PROOF OF CONCEPT: only the look and feel. The Sound page uses sample data
// (device names copied from this machine) and changes nothing on the system.
// Sliders, mute buttons and device selection respond so it can be tried out.
package noxsettings

import "core:fmt"
import "core:os"
import rl "vendor:raylib"

WIN_W     :: 880
WIN_H     :: 680
SIDEBAR_W :: 210
CONTENT_MAX_W :: 640

// Dark palette, same greys as the swaybar (#323232) plus one accent.
BG        :: rl.Color{0x1e, 0x1e, 0x1e, 255}
SIDEBAR   :: rl.Color{0x27, 0x27, 0x27, 255}
CARD      :: rl.Color{0x2c, 0x2c, 0x2c, 255}
HOVER     :: rl.Color{0x36, 0x36, 0x36, 255}
DIVIDER   :: rl.Color{0x3a, 0x3a, 0x3a, 255}
TRACK     :: rl.Color{0x48, 0x48, 0x48, 255}
TEXT      :: rl.Color{0xf2, 0xf2, 0xf2, 255}
TEXT_DIM  :: rl.Color{0x9c, 0x9c, 0x9c, 255}
TEXT_OFF  :: rl.Color{0x5c, 0x5c, 0x5c, 255}
ACCENT    :: rl.Color{0x6c, 0xc8, 0xd8, 255}

ROW_H     :: 58  // device / app rows
VOL_ROW_H :: 60  // master volume row
CARD_R    :: 12  // card corner radius

// Font Awesome 6 codepoints
IC_VOL_HIGH :: 0xf028
IC_VOL_LOW  :: 0xf027
IC_VOL_OFF  :: 0xf026
IC_VOL_MUTE :: 0xf6a9
IC_MIC      :: 0xf130
IC_MIC_OFF  :: 0xf131
IC_WIFI     :: 0xf1eb
IC_DESKTOP  :: 0xf390
IC_SPEAKER  :: 0xf028 // volume-high (the "speaker" glyph is Pro-only)
IC_TV       :: 0xf26c
IC_GEAR     :: 0xf013
IC_HEADPH   :: 0xf025
SOLID_ICONS := [?]rune{IC_VOL_HIGH, IC_VOL_LOW, IC_VOL_OFF, IC_VOL_MUTE, IC_MIC, IC_MIC_OFF,
	IC_WIFI, IC_DESKTOP, IC_TV, IC_GEAR, IC_HEADPH}

BR_BLUETOOTH :: 0xf294
BR_DISCORD   :: 0xf392
BR_FIREFOX   :: 0xf269
BRAND_ICONS := [?]rune{BR_BLUETOOTH, BR_DISCORD, BR_FIREFOX}

Icon :: struct {
	cp:    rune,
	brand: bool,
}

Fonts :: struct {
	small, body, label, title: rl.Font,
	solid, brands:             rl.Font,
}
fonts: Fonts

Page :: enum {
	Sound,
	Network,
	Bluetooth,
	Displays,
}
PAGE_NAMES := [Page]string{.Sound = "Sound", .Network = "Network", .Bluetooth = "Bluetooth", .Displays = "Displays"}
PAGE_ICONS := [Page]Icon{
	.Sound     = {IC_VOL_HIGH, false},
	.Network   = {IC_WIFI, false},
	.Bluetooth = {BR_BLUETOOTH, true},
	.Displays  = {IC_DESKTOP, false},
}

Device :: struct {
	name, detail: string,
	icon:         Icon,
}

App :: struct {
	name, detail: string,
	icon:         Icon,
	volume:       f32,
	muted:        bool,
}

State :: struct {
	page:       Page,
	outputs:    []Device,
	output_sel: int,
	out_vol:    f32,
	out_muted:  bool,
	inputs:     []Device,
	input_sel:  int,
	in_vol:     f32,
	in_muted:   bool,
	apps:       []App,
	scroll:     f32,
}

// Per-frame input, shared by the widgets
UI :: struct {
	mouse:   rl.Vector2,
	pressed: bool,   // left button went down this frame
	active:  rawptr, // slider being dragged (pointer to its value)
	hand:    bool,   // something clickable is hovered
}
ui: UI

main :: proc() {
	rl.SetConfigFlags({.WINDOW_RESIZABLE, .MSAA_4X_HINT, .VSYNC_HINT})
	rl.InitWindow(WIN_W, WIN_H, "noxsettings") // also the X11 class sway matches on
	defer rl.CloseWindow()
	rl.SetWindowMinSize(700, 420)
	rl.SetTargetFPS(60)

	load_fonts()

	outputs := []Device{
		{"Speakers", "Family 17h/19h HD Audio - Analog Stereo", {IC_SPEAKER, false}},
		{"HKC 24E3", "HDMI 3 - Radeon HDMI Audio", {IC_TV, false}},
	}
	inputs := []Device{
		{"Razer Seiren V3 Mini", "USB microphone", {IC_MIC, false}},
		{"Line in", "Family 17h/19h HD Audio - Analog Stereo", {IC_HEADPH, false}},
	}
	apps := []App{
		{"Discord", "Voice chat", {BR_DISCORD, true}, 0.85, false},
		{"Firefox", "YouTube", {BR_FIREFOX, true}, 0.60, false},
	}
	s := State {
		page    = .Sound,
		outputs = outputs,
		out_vol = 0.40,
		inputs  = inputs,
		in_vol  = 1.0,
		apps    = apps,
	}

	// Debug: NOX_SCREENSHOT=file.png saves the 10th frame there and exits.
	// NOX_PAGE=network|bluetooth|displays opens that page first.
	shot := os.get_env("NOX_SCREENSHOT", context.allocator) // not temp: freed every frame
	switch os.get_env("NOX_PAGE", context.temp_allocator) {
	case "network":   s.page = .Network
	case "bluetooth": s.page = .Bluetooth
	case "displays":  s.page = .Displays
	}
	frame := 0

	for !rl.WindowShouldClose() {
		ui.mouse = rl.GetMousePosition()
		ui.pressed = rl.IsMouseButtonPressed(.LEFT)
		ui.hand = false
		if !rl.IsMouseButtonDown(.LEFT) do ui.active = nil

		rl.BeginDrawing()
		rl.ClearBackground(BG)
		draw_content(&s)
		draw_sidebar(&s)
		rl.EndDrawing()

		frame += 1
		if shot != "" && frame == 10 {
			img := rl.LoadImageFromScreen()
			rl.ExportImage(img, fmt.ctprint(shot))
			rl.UnloadImage(img)
			break
		}

		rl.SetMouseCursor(.POINTING_HAND if ui.hand else .DEFAULT)
		free_all(context.temp_allocator)
	}
}

load_fonts :: proc() {
	text_font :: proc(path: cstring, size: i32) -> rl.Font {
		// Loaded at the exact drawing size so text stays sharp.
		return rl.LoadFontEx(path, size, nil, 0)
	}
	icon_font :: proc(path: cstring, cps: []rune) -> rl.Font {
		// Loaded big, then mipmapped so it scales down cleanly.
		f := rl.LoadFontEx(path, 64, raw_data(cps), i32(len(cps)))
		rl.GenTextureMipmaps(&f.texture)
		rl.SetTextureFilter(f.texture, .TRILINEAR)
		return f
	}
	REG  :: "/usr/share/fonts/noto/NotoSans-Regular.ttf"
	BOLD :: "/usr/share/fonts/noto/NotoSans-Bold.ttf"
	fonts.small = text_font(REG, 13)
	fonts.body = text_font(REG, 16)
	fonts.label = text_font(BOLD, 12)
	fonts.title = text_font(BOLD, 28)
	fonts.solid = icon_font("/usr/share/fonts/OTF/Font Awesome 6 Free-Solid-900.otf", SOLID_ICONS[:])
	fonts.brands = icon_font("/usr/share/fonts/OTF/Font Awesome 6 Brands-Regular-400.otf", BRAND_ICONS[:])
}

// ---------------------------------------------------------------- drawing

rrect :: proc(r: rl.Rectangle, radius: f32, color: rl.Color) {
	m := min(r.width, r.height)
	if m <= 0 do return
	rl.DrawRectangleRounded(r, min(1, 2 * radius / m), 16, color)
}

// Text with its top-left corner at (x, y)
text :: proc(font: rl.Font, s: string, x, y: f32, color: rl.Color) {
	rl.DrawTextEx(font, fmt.ctprint(s), {x, y}, f32(font.baseSize), 0, color)
}

// Text vertically centred on cy
text_v :: proc(font: rl.Font, s: string, x, cy: f32, color: rl.Color) {
	text(font, s, x, cy - f32(font.baseSize) / 2 - 1, color)
}

text_width :: proc(font: rl.Font, s: string) -> f32 {
	return rl.MeasureTextEx(font, fmt.ctprint(s), f32(font.baseSize), 0).x
}

// Icon centred on (cx, cy)
icon :: proc(ic: Icon, cx, cy, size: f32, color: rl.Color) {
	font := fonts.brands if ic.brand else fonts.solid
	scale := size / f32(font.baseSize)
	gi := rl.GetGlyphInfo(font, ic.cp)
	w := f32(gi.advanceX) * scale
	rl.DrawTextCodepoint(font, ic.cp, {cx - w / 2, cy - size / 2}, size, color)
}

// ---------------------------------------------------------------- widgets

hovered :: proc(r: rl.Rectangle) -> bool {
	return rl.CheckCollisionPointRec(ui.mouse, r)
}

clicked :: proc(r: rl.Rectangle) -> bool {
	h := hovered(r)
	if h do ui.hand = true
	return h && ui.pressed && ui.active == nil
}

// Round icon button; returns true when clicked
icon_button :: proc(cx, cy: f32, ic: Icon, color: rl.Color) -> bool {
	r := rl.Rectangle{cx - 18, cy - 18, 36, 36}
	if hovered(r) do rl.DrawCircleV({cx, cy}, 18, HOVER)
	icon(ic, cx, cy, 17, color)
	return clicked(r)
}

// Horizontal slider for v in [0, 1]. The pointer to v is its identity.
slider :: proc(r: rl.Rectangle, v: ^f32, dim: bool) {
	id := rawptr(v)
	hit := rl.Rectangle{r.x - 10, r.y - 12, r.width + 20, r.height + 24}
	hov := hovered(hit)
	if hov do ui.hand = true
	if hov && ui.pressed && ui.active == nil do ui.active = id
	if ui.active == id {
		v^ = clamp((ui.mouse.x - r.x) / r.width, 0, 1)
		ui.hand = true
	}
	// Mouse wheel over a slider nudges it by 5 %
	if hov && ui.active == nil {
		wheel := rl.GetMouseWheelMove()
		if wheel != 0 do v^ = clamp(v^ + wheel * 0.05, 0, 1)
	}

	cy := r.y + r.height / 2
	track := rl.Rectangle{r.x, cy - 2, r.width, 4}
	col := TEXT_OFF if dim else ACCENT
	rrect(track, 2, TRACK)
	fill := track
	fill.width = r.width * v^
	if fill.width > 1 do rrect(fill, 2, col)
	knob := rl.Vector2{r.x + r.width * v^, cy}
	rl.DrawCircleV(knob, 9 if (hov || ui.active == id) else 8, TEXT_DIM if dim else TEXT)
}

pct :: proc(v: f32) -> string {
	return fmt.tprintf("%d%%", int(v * 100 + 0.5))
}

// Radio indicator: filled ring when selected
radio :: proc(cx, cy: f32, on: bool) {
	if on {
		rl.DrawCircleV({cx, cy}, 9, ACCENT)
		rl.DrawCircleV({cx, cy}, 4, CARD)
	} else {
		rl.DrawRing({cx, cy}, 7.5, 9, 0, 360, 32, TEXT_OFF)
	}
}

section_label :: proc(s: string, x, y: f32) -> f32 {
	text(fonts.label, s, x + 4, y, TEXT_DIM)
	return y + 24
}

divider :: proc(x, y, w: f32) {
	rl.DrawRectangleRec({x + 16, y, w - 32, 1}, DIVIDER)
}

// Selectable device row inside a card; returns true when clicked
device_row :: proc(r: rl.Rectangle, d: Device, selected: bool) -> bool {
	cy := r.y + r.height / 2
	if hovered(r) do rrect({r.x + 4, r.y + 4, r.width - 8, r.height - 8}, 8, HOVER)
	icon(d.icon, r.x + 30, cy, 18, ACCENT if selected else TEXT_DIM)
	text(fonts.body, d.name, r.x + 56, cy - 19, TEXT)
	text(fonts.small, d.detail, r.x + 56, cy + 2, TEXT_DIM)
	radio(r.x + r.width - 30, cy, selected)
	return clicked(r)
}

// Volume row: mute button, slider, percentage
volume_row :: proc(r: rl.Rectangle, v: ^f32, muted: ^bool, mic: bool) {
	cy := r.y + r.height / 2
	ic: rune
	switch {
	case mic && muted^: ic = IC_MIC_OFF
	case mic:           ic = IC_MIC
	case muted^:        ic = IC_VOL_MUTE
	case v^ == 0:       ic = IC_VOL_OFF
	case v^ < 0.5:      ic = IC_VOL_LOW
	case:               ic = IC_VOL_HIGH
	}
	if icon_button(r.x + 30, cy, {ic, false}, TEXT_OFF if muted^ else TEXT) do muted^ = !muted^
	slider({r.x + 64, cy - 8, r.width - 64 - 76, 16}, v, muted^)
	label := "Muted" if muted^ else pct(v^)
	text_v(fonts.body, label, r.x + r.width - 20 - text_width(fonts.body, label), cy, TEXT_DIM if muted^ else TEXT)
}

// ---------------------------------------------------------------- layout

draw_sidebar :: proc(s: ^State) {
	h := f32(rl.GetScreenHeight())
	rl.DrawRectangleRec({0, 0, SIDEBAR_W, h}, SIDEBAR)

	icon({IC_GEAR, false}, 34, 38, 18, TEXT)
	text_v(fonts.body, "Settings", 56, 38, TEXT)

	y: f32 = 76
	for p in Page {
		r := rl.Rectangle{10, y, SIDEBAR_W - 20, 40}
		active := p == s.page
		if active {
			rrect(r, 8, rl.ColorAlpha(ACCENT, 0.16))
		} else if hovered(r) {
			rrect(r, 8, HOVER)
		}
		col := ACCENT if active else TEXT
		if p != .Sound && !active do col = TEXT_DIM // not built yet
		icon(PAGE_ICONS[p], r.x + 24, r.y + 20, 16, col)
		text_v(fonts.body, PAGE_NAMES[p], r.x + 48, r.y + 20, col)
		if clicked(r) {
			s.page = p
			s.scroll = 0
		}
		y += 44
	}

	text(fonts.small, "Proof of concept", 24, h - 30, TEXT_OFF)
}

draw_content :: proc(s: ^State) {
	sw := f32(rl.GetScreenWidth())
	sh := f32(rl.GetScreenHeight())
	w := min(sw - SIDEBAR_W - 64, CONTENT_MAX_W)
	x := SIDEBAR_W + (sw - SIDEBAR_W - w) / 2
	top := 28 - s.scroll

	bottom: f32
	switch s.page {
	case .Sound:
		bottom = draw_sound(s, x, top, w)
	case .Network, .Bluetooth, .Displays:
		bottom = draw_placeholder(s, x, top, w)
	}

	// Scroll when the window is shorter than the page.
	// Sliders take the wheel while hovered, so only scroll elsewhere.
	content_h := bottom + s.scroll + 28
	if ui.active == nil && !ui.hand {
		s.scroll -= rl.GetMouseWheelMove() * 48
	}
	s.scroll = clamp(s.scroll, 0, max(0, content_h - sh))
}

draw_sound :: proc(s: ^State, x, y0, w: f32) -> f32 {
	y := y0
	text(fonts.title, "Sound", x + 2, y, TEXT)
	y += 56

	// Output
	y = section_label("OUTPUT", x, y)
	h := f32(len(s.outputs)) * ROW_H + VOL_ROW_H
	rrect({x, y, w, h}, CARD_R, CARD)
	volume_row({x, y, w, VOL_ROW_H}, &s.out_vol, &s.out_muted, false)
	yy := y + VOL_ROW_H
	for d, i in s.outputs {
		divider(x, yy, w)
		if device_row({x, yy, w, ROW_H}, d, i == s.output_sel) do s.output_sel = i
		yy += ROW_H
	}
	y += h + 28

	// Input
	y = section_label("INPUT", x, y)
	h = f32(len(s.inputs)) * ROW_H + VOL_ROW_H
	rrect({x, y, w, h}, CARD_R, CARD)
	volume_row({x, y, w, VOL_ROW_H}, &s.in_vol, &s.in_muted, true)
	yy = y + VOL_ROW_H
	for d, i in s.inputs {
		divider(x, yy, w)
		if device_row({x, yy, w, ROW_H}, d, i == s.input_sel) do s.input_sel = i
		yy += ROW_H
	}
	y += h + 28

	// Applications
	y = section_label("APPLICATIONS", x, y)
	h = f32(len(s.apps)) * ROW_H
	rrect({x, y, w, h}, CARD_R, CARD)
	yy = y
	for &a, i in s.apps {
		if i > 0 do divider(x, yy, w)
		cy := yy + ROW_H / 2
		icon(a.icon, x + 30, cy, 20, TEXT_OFF if a.muted else TEXT)
		text(fonts.body, a.name, x + 56, cy - 19, TEXT)
		text(fonts.small, a.detail, x + 56, cy + 2, TEXT_DIM)
		sx := x + 200
		slider({sx, cy - 8, w - 200 - 120, 16}, &a.volume, a.muted)
		label := pct(a.volume)
		text_v(fonts.body, label, x + w - 66 - text_width(fonts.body, label), cy, TEXT_OFF if a.muted else TEXT)
		ic: rune = IC_VOL_MUTE if a.muted else IC_VOL_HIGH
		if icon_button(x + w - 34, cy, {ic, false}, TEXT_OFF if a.muted else TEXT_DIM) do a.muted = !a.muted
		yy += ROW_H
	}
	y += h + 20

	text(fonts.small, "Sample data - changes here don't affect the system yet.", x + 4, y, TEXT_OFF)
	return y + 20
}

draw_placeholder :: proc(s: ^State, x, y0, w: f32) -> f32 {
	y := y0
	text(fonts.title, PAGE_NAMES[s.page], x + 2, y, TEXT)
	y += 56
	h: f32 = 140
	rrect({x, y, w, h}, CARD_R, CARD)
	icon(PAGE_ICONS[s.page], x + w / 2, y + 50, 30, TEXT_OFF)
	msg := "Not built yet - this proof of concept only has the Sound page."
	text(fonts.body, msg, x + (w - text_width(fonts.body, msg)) / 2, y + 86, TEXT_DIM)
	return y + h
}
