# UI guide — Digitech_Editor

This describes the current interface so the behaviour and intent survive a break.

## Launch

```sh
cargo run -p rp-edit-app -- --offline           # preview, no MIDI device
cargo run -p rp-edit-app                        # auto-detect a DigiTech port
cargo run -p rp-edit-app -- --device hw:1,0,0   # substring or ALSA rawmidi name
cargo run -p rp-edit-app -- --help
```

The window is `Digitech_Editor`; the default size is 1180×900 and the layout is
implemented with eframe/egui 0.37 (dark theme, no native widgets).

## Connect screen

Shown until a device is connected (offline mode skips it).

- **Device layout** combo: every RP layout, in the order RP150, RP155, RP250,
  RP255, RP355, RP500, RP1000 (RP1000 last).
- **Preview without a device**: enters offline mode using the selected layout.
- **Port**: empty means auto-detect; accepts a name substring (`DigiTech`) or a
  rawmidi name (`hw:1,0,0`). **Scan ports** fills a clickable list.
- **Connect**: opens MIDI, identifies the device, downloads the edit buffer,
  globals, preset names and the assignable-parameter list.
- Errors/status are shown under the form. An unsupported family/product opens the
  first RP layout in compatibility mode with a warning.

## Main window

### Toolbar
- Brand: `DIGITECH EDITOR` (amber/white).
- Menus:
  - **File → Quit**
  - **Preset → Store to device… / Load from file… / Save to file…**
  - **Help → About Digitech_Editor**
- **Device** combo: switches the layout.
  - Offline: reloads the demo preset and banks for that layout.
  - Connected: acts as a layout override (status says
    `Layout override: X (connected: Y)`); it does not change the pedal.
- Preset name, mode indicator (`OFFLINE`, or `LIVE <model>`), and right-aligned
  status text.
- A dismissible banner sits under the toolbar for errors/status.

### Preset browser (left)
- One collapsible bank per device bank, with counts.
- Click a slot to load it into the device edit buffer; the GUI refreshes when the
  device reports the move.
- Offline: dummy slots `User Patch 01…` are shown; selection only updates the
  label/status.

### Signal chain (top)

The chain mimics Line 6 Helix Native: a single horizontal row of effect tiles
above the parameter editor.

- Page tabs (RP devices have one page; GNX layouts have more but are not offered).
- Hint: `click a block to edit · ordered by the unit's signal path`.
- One responsive tile per signal-chain block, joined by painted arrows, with
  muted `IN` / `OUT` endcaps. Tile width comes from the available row width, so
  every RP layout (RP355 has 18 blocks) fits the default window; only a window
  too narrow for the minimum tile width scrolls. The row never wraps.
- Each tile shows the block name (e.g. `Amplifier`), the currently selected
  effect-model label (e.g. the amp model), the section count, and a bypass LED
  when the block has an enable parameter. Narrow tiles drop the model/count lines
  and abbreviate the name (e.g. `Amp A`); hover for the full details.
- **Click** a tile to select it; its parameters appear in the editor below.
  **Click the LED** to enable/bypass the block (green = enabled, grey = bypassed).
- The selected tile has an amber border and brighter fill; bypassed tiles are
  dimmed. Hovering shows an accent border.
- The order is not editable: it follows the unit's fixed hardware signal path.
  The selected block is session-only and falls back to the first tile.

#### Signal-path order

- Audio blocks use the unit's real path, e.g.
  `Wah → Compressor → Distortion → Amp/Cabinet → EQ → Noise Gate → Chorus/FX →
  Delay → Reverb`; `Pickup`/`Pickup/Misc` comes first where the model has it.
- **Chorus/FX Position** is dynamic: on RP355 and RP1000, setting its `Position`
  to **Pre Amp** places the block between Compressor and Distortion; **Post Amp**
  places it after Noise Gate. RP250/RP255 have a fixed pre-amp Chorus/FX;
  RP150/RP155/RP500 have a fixed post-amp Chorus/FX.
- Multi-amp RP355 blocks stay together at the amp stage
  (`Select Amp → Amplifier A → EQ A → Amplifier B → EQ B`).
- Controller-only blocks (Expression Pedal assignments, `Pedal1 Assign`, `LFO1`,
  `LFO2`, `Tone Library`, `Global Settings`) are not audio-path blocks; they sit
  after `OUT` under a muted `CTRL` cap.
- Unknown/new blocks whose label is not in the path map are placed after Reverb,
  before the controller group, so data additions remain reachable.

### Block editor (below)

The lower panel edits the selected chain block.

- **Header**: block name, current effect-model label, and number of sections.
- **Sections**: some blocks contain several controls (e.g. Amplifier has Amp Loop,
  Amp/Cab Bypass, Amp A, Cab A). Sections are stacked with thin separators and
  muted labels; the panel scrolls if they do not fit.
- **Enable** checkboxes send on/off parameters (the same state as the tile LED).
- **Type** combo selects the effect model (e.g. amp, stompbox, delay type) and
  swaps the parameter set below it. Groups with no labelled models (for example
  the fixed Preset/Pre-FX/Post-FX levels in Pickup/Misc) render their controls
  directly without a combo.
- **Parameters**: responsive grid (1–4 per row) with a label, metallic knob,
  numeric field, and formatted value. Drag the knob vertically; type into the field
  for exact values. Changes are sent immediately when connected, and stay local
  offline.
- **Selector-only groups** (cabinet, pre/post, tempo division) show
  “No extra parameters”.
- **Unknown type values** show a red "Type N is not in this layout" diagnostic.
- **Hidden parameters**: a collapsed section at the bottom lists additional
  protocol parameters known for the block's signal position but absent from the
  selected effect model (for example `Presence` in the amplifier or equalizer).
  The block header shows `N hidden` when any exist; edits use the normal change
  path, and a device may ignore controls it does not implement.
- **Expression pedal**: assignment combo (linkable parameters; `None` included)
  plus Min/Max knobs. The list comes from the device when connected and from the
  static modifier table in offline mode. LFO min/max and V-switch UI are not done.
- With no selected block the panel shows `Select a block in the signal chain`
  (selection falls back to the first block, so this is mainly an empty-page state).

### Presets

- **Store to device**: choose a user-bank slot and a name; sends an edit-buffer
  move to that slot.
- **Save to file**: writes the current values as X-Edit-compatible XML using the
  device's root element and extension (`.rp150p` … `.rp1000p`). Offline save works.
- **Load from file**: parses XML; connected → uploads to the edit buffer; offline →
  updates the local values only.
- No dirty-state tracking or undo yet.

## Theme and sizes

- Background `#151619`, panels `#1F2125`, cards `#282B30`, headers `#33373D`,
  borders `#3F434A`, text `#E2E3E5`, muted `#9499A0`, amber `#E8922A`.
- Metallic knobs are painted (gradient discs, ticks, amber pointer, hover ring).
- Chain tiles, connectors, endcaps and bypass LEDs are painted shapes, so no font
  glyph coverage is required. Tiles are 56 px tall and 34–132 px wide; the width
  adapts to the chain length and window width.
- The window can be resized; the signal chain panel keeps at least 25% of the
  window height, and the block editor below scrolls vertically.
