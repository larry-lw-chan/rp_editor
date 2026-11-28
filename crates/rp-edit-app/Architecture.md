# rp-edit-app architecture

`rp-edit-app` is the desktop GUI for DigiTech RP processors. It is the only crate
that draws a window. It composes the device model, MIDI service and protocol
constants into an X-Edit-inspired editor with a Helix-Native-style signal chain,
a docked block editor and a preset browser.

The binary is `Digitech_Editor`; the crate has no library target. The GUI can run
fully offline for layout preview, or attach to a real pedal over MIDI.

## Position in the workspace

```text
rp-edit-proto ──► rp-edit-model ──┐
        │             │            ├──► rp-edit-app (binary: Digitech_Editor)
        └────────────► rp-edit-midi ┘
```

`rp-edit-app` depends on all three libraries plus `eframe`/`egui`, `rfd` (native
file dialogs), `anyhow`, `env_logger` and `log`.

## Source map

The app is split into state/entry points, controllers, app-model helpers and
views. Controllers do not draw; views do not talk to the MIDI service directly.

| Module | Responsibility |
| --- | --- |
| [`src/main.rs`](src/main.rs) | CLI parsing, Linux lsfg-vk workaround, eframe window/theme setup. |
| [`src/app.rs`](src/app.rs) | `RpeditApp` state, `eframe::App` frame loop, panel orchestration, GUI-mode teardown. |
| [`src/controller/connection.rs`](src/controller/connection.rs) | Startup, offline seeding, layout switching, MIDI connect/disconnect, edit-buffer/global/bank/linkable downloads, event polling. |
| [`src/controller/files.rs`](src/controller/files.rs) | Preset XML save/load through native dialogs. |
| [`src/controller/presets.rs`](src/controller/presets.rs) | Preset switch/store, user bank lookup, name reload. |
| [`src/controller/values.rs`](src/controller/values.rs) | Applies edit-buffer changes locally and sends them to the device. |
| [`src/model/assignments.rs`](src/model/assignments.rs) | Expression/LFO assignment options, online and offline. |
| [`src/model/demo.rs`](src/model/demo.rs) | Midpoint demo values and placeholder banks for offline preview. |
| [`src/model/devices/`](src/model/devices/) | Per-model picker order and Chorus/FX placement rule. |
| [`src/model/hidden.rs`](src/model/hidden.rs) | Discovery of protocol parameters not rendered by the selected effect model. |
| [`src/model/signal.rs`](src/model/signal.rs) | Hardware signal-path ordering, control grouping, selection fallback, tile labels and LED targets. |
| [`src/model/state.rs`](src/model/state.rs) | `BankPresets` and `StoreDialog` state. |
| [`src/view/theme.rs`](src/view/theme.rs) | Dark theme, colours, spacing, framed bar style. |
| [`src/view/toolbar.rs`](src/view/toolbar.rs) | Brand, File/Preset/Help menus, device picker, connection badge, status. |
| [`src/view/connect.rs`](src/view/connect.rs) | Pre-connection layout picker, MIDI port controls, offline button. |
| [`src/view/presets.rs`](src/view/presets.rs) | Left-hand preset browser grouped by bank. |
| [`src/view/editor.rs`](src/view/editor.rs) | Signal-chain panel + central block editor orchestration. |
| [`src/view/signal_chain.rs`](src/view/signal_chain.rs) | Painted/responsive chain tiles, endcaps, connectors and bypass LEDs. |
| [`src/view/block_editor.rs`](src/view/block_editor.rs) | Block header, sections, type combos, parameter grid, assignments, hidden parameters. |
| [`src/view/dialogs.rs`](src/view/dialogs.rs) | Store-preset and About windows. |
| [`src/view/widgets.rs`](src/view/widgets.rs) | Painted rotary knob and muted note text. |
| [`src/tests.rs`](src/tests.rs) | 20 headless model/layout tests (no real MIDI or window). |

## Window layout

The default window is 1180×900. The frame is composed of:

```text
┌─────────────────────────────────────────────────────────────┐
│ toolbar (brand, menus, device picker, status)               │
├─────────────────────────────────────────────────────────────┤
│ optional error/status banner                                │
├───────────────┬─────────────────────────────────────────────┤
│ preset browser│ signal-chain panel (min 25% of content)     │
│ (left, 230 px,│  IN → blocks → OUT → CTRL                  │
│  resizable)   ├─────────────────────────────────────────────┤
│               │ block editor (vertical scroll)              │
└───────────────┴─────────────────────────────────────────────┘
```

The preset browser is an `egui::Panel::left` with a resizable default width of
230 px. The signal-chain panel is an `egui::Panel::top` with a minimum height of
25% of the content rectangle. The block editor is the remaining central panel.

## Runtime state

`RpeditApp` is the single source of mutable UI state:

```rust
RpeditApp {
    model: Model,                       // immutable loaded tables
    offline: bool,
    port: String,
    available_devices: Vec<Device>,     // RP devices sorted for the picker
    connected_name: Option<String>,
    ports: Vec<String>,                 // scanned MIDI input names
    preview_device: usize,
    device: Option<Device>,             // current layout (live or preview)
    service: Option<DeviceService>,     // absent offline / on failure
    values: HashMap<ParamKey, u32>,     // current edit-buffer values
    assignments: Vec<AssignmentOption>,
    banks: Vec<BankPresets>,
    preset_name: String,
    selected_page: usize,
    selected_block: Option<String>,     // label, session-only
    selected_preset: Option<(u8, usize)>,
    store_dialog: Option<StoreDialog>,
    about: bool,
    error: Option<String>,
    status: String,
}
```

`values` is the central parameter store. Every widget, preset operation, MIDI
event and hidden-parameter edit reads or writes this map keyed by
`ParamKey { position, id }`.

## Startup and the frame loop

### `main`

1. Calls `disable_broken_frame_generation_layer()` on Linux.
   `lsfg-vk` builds that fail to export `vkGetInstanceProcAddr` are disabled for
   this process by setting the layer’s manifest variable `DISABLE_LSFGVK=1`
   before wgpu creates its Vulkan instance. `DISABLE_LSFGVK=0` opts back in.
2. Initialises `env_logger`.
3. Parses `-h/--help`, `--offline/--demo`, `-d/--device/--port`,
   `--device=…`, `--port=…`. Unknown arguments are warned about but ignored.
4. Creates a 1180×900 window with app ID `Digitech_Editor`.
5. Installs the theme on the egui context and constructs `RpeditApp`.

### `RpeditApp::new`

Loads `Model::load_builtin()`, clones the RP devices, sorts them by
`layout_rank`, selects the default preview product (RP250), and either seeds an
offline session (`--offline`) or immediately tries to connect.

### `eframe::App::ui`

The frame loop is intentionally thin:

```text
poll_events()
├── not offline and no service/device → show_connect_ui + about, return
├── show_menu()                       // top toolbar
├── if error/status → top banner
├── show_preset_panel()               // left browser
├── show_editor()                     // top chain + central block editor
├── show_store_dialog()
└── show_about()
```

`show_editor` is where the signal chain and the selected block editor are wired.
Selection, page changes and parameter edits are staged in local vectors and
applied after the panels are drawn (`apply_changes`), avoiding borrow conflicts.

On drop, a live service is told to write GUI-mode `0` so the pedal leaves its
remote-edit state.

## Connection and offline state machines

### Offline (`--offline` or “Preview without a device”)

`seed_offline(index)` clones the selected device, sets `preset_name = "Demo
Preset"`, calls `demo_values`, loads offline assignment options and demo banks,
and marks `offline = true`, `service = None`.

`demo_values` fills **every** `ParamIndex` entry with the midpoint of its value
range and then selects a valid type for every slot that has one. This makes the
offline preview exercise the full widget set, including hidden parameters.

### Connecting

`connect()` calls `DeviceService::open(port)`:

1. On success it reads `DeviceIdentity`, finds the matching layout through
   `Model::find_device(family_id, product_id)`, falls back to the first RP layout
   for unsupported models, records a compatibility warning if needed, and keeps
   the service.
2. It writes GUI-mode `1` to the pedal so the hardware knows an editor is
   attached.
3. `after_connect()` downloads, in order:
   - the edit buffer (`download_preset`) → `values` and `preset_name`;
   - globals (`read_globals`) → merged into `values`;
   - preset names for every device bank;
   - the modifier linkable list → assignment combo options.
4. Failures are surfaced through the top banner or `error`; identity mismatch
   does not prevent editing with the selected layout.

`select_layout(index)` switches the layout at runtime. Offline it reseeds demo
data; connected it keeps live values and reports a “Layout override” status.

### Disconnecting

`poll_events()` drains the service event channel:

- `Event::Parameter(param)` updates `values`;
- `Event::Notification(PresetMoved)` triggers a full edit-buffer refresh;
- `Event::Notification(ModifierGroupChanged)` updates the status line;
- `Event::Disconnected` drops the service and shows an error.

If the service is absent and `offline` is false, the next frame returns to the
connect screen.

## Signal-chain model

[`model/signal.rs`](src/model/signal.rs) turns the static `EffectList` order into
the hardware path:

```text
Pickup → Wah → Compressor → Chorus/FX (Pre) → Distortion →
Amp/Select Amp → Amp A/EQ A/Amp B/EQ B → Noisegate →
Chorus/FX (Post) → Delay → Reverb → controllers
```

- `signal_stage` maps block labels to stage numbers. `CONTROL_STAGE = 200`;
  expression pedal, Pedal1 Assign, LFO1/2, Tone Library and Global Settings sit
  after `OUT` under a `CTRL` cap.
- `Chorus/FX` is dynamic: RP250/RP255 use `FixedPre`; RP355/RP1000 read the
  `CHORUSFX_PRE_POST` position parameter; RP150/RP155/RP500 have no Position
  control and default to post.
- Unknown labels sort after Reverb but before controllers, so new data remains
  reachable.
- `resolve_selection` finds the selected label in the ordered list and falls back
  to the first block.
- `block_model_label` returns the selected type label for tiles/headers;
  `block_toggle_target` returns the first on/off parameter for the bypass LED.

The per-device profiles in [`model/devices/`](src/model/devices/) only carry the
picker rank and the Chorus/FX rule. The heavy tables stay in `rp-edit-model`.

## Signal-chain view

[`view/signal_chain.rs`](src/view/signal_chain.rs) draws a single horizontal row
of responsive tiles between `IN` and `OUT`, followed by a `CTRL` group.

Layout constants:

- row height 56 px;
- endcap width 26 px;
- inter-element spacing 5 px;
- extra control-group gap 10 px;
- tile width 34–132 px.

`chain_tile_width(available_width, audio, controls)` subtracts endcaps, the
control gap and spacing, divides by the number of tiles, floors and clamps. The
caller (`view/editor.rs`) passes the chain panel’s available width, so chains fit
the current window instead of forcing a scrollbar. The horizontal scroll area
remains a fallback for very narrow windows.

Connectors are painted into the spacing rather than allocated as widgets. Tiles
show the block name, selected model, section count and a bypass LED; narrow tiles
use short labels (`Amp A`, `Comp`, `FX`), elide text and drop model/count lines.
Hovering shows the full name, model, section count and LED action. Clicking a
tile selects it; clicking the LED toggles the block’s on/off parameter.

The panel header shows page tabs (RP devices have one page) and the hint copy.
Changing the page updates `selected_page` and clears `selected_block`. The chain
panel keeps at least 25% of the content height (`min_size`), and the block editor
below scrolls independently.

## Block editor

[`view/block_editor.rs`](src/view/block_editor.rs) edits the selected
`EffectList`:

- **Header** — block name, selected model, `N section(s)`, and `M hidden` when
  advanced parameters exist.
- **Sections** — one per `EffectSlot`. A slot can show a label, an Enable
  checkbox (`on_off`), a type combo, and the selected type’s parameter grid.
  Slots with no type choices render their single settings list directly.
- **Type combo** — choices are the slot’s `EffectType` labels; changing it stages
  a `(type_id, position)` change and swaps the parameter set.
- **Assignments** — packed-position parameters (`Display::PackedPosId`) render an
  assignment combo plus Min/Max knobs for the expression position.
- **Parameter grid** — 1–4 columns depending on available width. Each parameter
  has a label, 24 px painted knob (vertical drag), numeric `DragValue`, and
  formatted value. Values are staged in `Vec<(ParamKey, u32)>`.
- **Hidden parameters** — a collapsed section at the bottom lists additional
  `ParamIndex` entries at the block’s settings-bearing positions that no type in
  the block renders. On/off switches, packed selectors, XML label selectors and
  entries without ranges are skipped. Results are grouped by position, sorted by
  ID, and duplicate labels get an ID suffix. This is how, for example,
  `AMP_PRESENCE` becomes editable when the effect table omits it.

The editor scrolls vertically and keeps all edits local until the frame’s
`apply_changes` call.

## Values, presets and files

### Editing values

Widgets push `(ParamKey, u32)` into `changes`. At the end of `show_editor`,
`apply_changes`:

1. skips values that are already current;
2. updates `self.values`;
3. if connected, calls `DeviceService::set_parameter(id, position, value)`.

The same path is used by normal parameters, assignment min/max, type changes and
hidden parameters. Offline edits stay local.

### Preset browser

The left panel lists `self.banks`; the user bank opens by default. Clicking a
preset calls `switch_to(bank, index)`:

- connected → `DeviceService::switch_preset` and wait for the `PresetMoved`
  notification to refresh;
- offline → only the selected slot/status changes.

### Store preset

`open_store_dialog` opens a window with the user-bank slot list and name. Store
calls `DeviceService::store_preset` and reloads bank names. Offline store is
refused with an error.

### Save/load XML

- **Save** (`controller/files.rs`) serialises the current `values` into a
  `Preset`, sorts parameters by `(position, id)`, and writes XML using the device
  root/extension from `rp-edit-model`.
- **Load** parses the file, then uploads it to the edit buffer when connected or
  replaces local `values` when offline. It accepts `.rp150p` … `.rp1000p`, `.g4p`
  and `.g3kp`.

### Device picker

The toolbar combo switches layouts at runtime. The preset browser and block
editor are rebuilt from the new device’s pages; `selected_block` is reset.

## Theming and widgets

[`view/theme.rs`](src/view/theme.rs) installs a forced dark theme:

- background `#151619`, panel `#1F2125`, card `#282B30`, header `#33373D`,
  border `#3F434A`, text `#E2E3E5`, muted `#9499A0`, amber `#E8922A`.
- 6×4 item spacing, 8×3 button padding, 6 px menu margin.
- `theme::bar()` provides the bordered, padded strip used by the toolbar, preset
  panel, banners and signal-chain panel.

The rotary knob in [`view/widgets.rs`](src/view/widgets.rs) is painted from
gradient discs, tick marks and an amber pointer; vertical drag accumulates
sub-step movement.

## Threading and lifetimes

All egui drawing and app state live on the main thread. The only background work
is `rp-edit-midi`’s worker (and, on Linux rawmidi, its I/O thread). Communication
is via channels; the GUI polls `DeviceService::events()` once per frame and sends
commands through `DeviceService` methods. The model is immutable and shared.

## Testing

[`src/tests.rs`](src/tests.rs) contains 20 headless tests:

- device data and signal-path order for RP150/RP250/RP355/RP500/RP1000;
- Chorus/FX Pre/Post placement and RP355 multi-amp grouping;
- chain fit at 1180×900 (real preset-browser layout) and tile-width shrink;
- chain panel minimum height;
- selection fallback, LED target, model label resolution;
- offline assignment options and demo initial state;
- Pickup/Misc fixed levels and unique type-combo IDs;
- hidden amp/EQ Presence discovery, uniqueness/ranges, empty LFO case, and
  protection against position-0 global leakage.

```sh
cargo test -p rp-edit-app
```

Not covered automatically: real MIDI I/O, real hardware preset transfer, native
file dialogs, pointer interaction and visual rendering. Those are in the hardware
checklist and manual UI tests.

## Extension points and current limits

- **New device layout:** add tables in `rp-edit-model`, then a profile in
  `model/devices/` for picker rank/Chorus rule if it is an RP model.
- **New view:** add a `view/*.rs` method on `RpeditApp`; keep device/MIDI work in
  controllers and pure helpers in `model/`.
- **New block behaviour:** signal order is a label→stage table; unknown labels
  stay reachable, but new special routing needs a `signal_stage` arm.
- **Hidden parameters:** discovery is data-driven; data fixes can move a hidden
  parameter into the normal settings list by adding it to an effect type.
- **GNX devices** are loaded by the model but not offered by this app; the UI
  warns that GeNetX support is deferred.
- No undo, dirty-state tracking, drag-to-reorder or V-switch UI yet.
- The lsfg-vk environment workaround is a pragmatic Linux-only startup fix, not
  a project feature; it can be removed when the layer is fixed upstream.
