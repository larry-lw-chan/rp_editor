# Project state — Digitech_Editor

Last updated: **2026-11-27**
Status: **usable offline; protocol/data/model layers tested; hardware verification not yet performed.**

This is the resume document. It describes the Rust/egui editor for DigiTech RP
processors. The original C implementation is archived under `reference/` and is kept
for reference and for the ID/table extraction tools.

## 1. Quick start

Prerequisites on Linux: Rust stable (the GUI crate requires **1.95+**), ALSA headers,
X11/Wayland/GL development packages. On macOS/Windows the standard Rust toolchain and
a native GUI session are enough (midir uses CoreMIDI / WinMM).

```sh
cd /path/to/rp_editor

cargo test --workspace                 # 60 tests, no hardware needed
cargo run -p rp-edit-app -- --offline   # full editor preview, no MIDI device
cargo run -p rp-edit-app                # auto-detect a DigiTech MIDI port
cargo run -p rp-edit-app -- --device hw:1,0,0
cargo run -p rp-edit-app -- --help
```

The GUI binary is `target/debug/Digitech_Editor` (binary name **Digitech_Editor**;
the Cargo package/crate names are `rp-edit-*`).

Headless tools:

```sh
cargo run -p rp-edit-cli -- ports
cargo run -p rp-edit-cli -- probe
cargo run -p rp-edit-cli -- dump-xml /tmp/current.rp250p
cargo run -p rp-edit-cli -- monitor 30
cargo run -p rp-edit-cli -- get-param AMP_GAIN 8
cargo run -p rp-edit-cli -- set-param AMP_GAIN 8 40
```

## 2. What is implemented

### Protocol (`crates/rp-edit-proto`)
- SysEx frame encode/decode: `F0 00 00 10 device family product procedure … checksum F7`.
- 7-bit packing/unpacking (partial groups), XOR checksum, variable-length value codec.
- Typed `Message` model for the documented procedures, with `Raw` fallback for
  unmodelled messages (objects, tables, future IDs).
- `ids.rs`: 869 constants generated from the archived `reference/gdigi.h` +
  `reference/effects.h` (parameter IDs,
  positions, message IDs, product IDs, bank/notification codes).
- Golden tests: archived HACKING capture decodes to id `0x3009`, position `0`, value `0`;
  framing, packing, checksum rejection and value-width boundaries.

### Device model (`crates/rp-edit-model`)
- `data/*.toml` extracted from the archived `reference/effects.c`: 80 value specs, 137 parameter lists
  (476 parameters), 72 effect type groups, 57 slots, 10 effect lists, 9 pages,
  9 devices (7 RP + 2 GNX), 3 bank tables, 226 modifiers, 268 XML entries,
  30 position names.
- Validation: IDs resolve and fit the wire width, ranges ordered, labels cover
  their ranges, references exist, every page/list/slot/group resolves.
- Per-`(id, position)` `ParamIndex` merging parameter labels/ranges, XML labels and
  modifier (expression/LFO) display names.
- Preset XML read/write matching the C schema (`RP…Preset`, SchemaVersion 1.2,
  digitech xmlns, `Name` + `Params/Param/{ID,Position,Value,Name,Text}`); GeNetX
  sections are parsed for GNX files but not written.
- Shared value formatting (labels, offset, step, suffix, decimals, extra ranges,
  packed position/ID), with GUI and XML presentation variants.

### MIDI and device service (`crates/rp-edit-midi`)
- `Transport` trait with three implementations: midir (ALSA sequencer / CoreMIDI /
  WinMM), Linux ALSA rawmidi fallback (`hw:X,0,0`, ALSA card auto-discovery), and
  a scripted mock.
- Reader path reassembles SysEx frames, ignores `0xFE`, emits typed events.
- `DeviceService`: identification + device configuration, request/reply matching
  with deadlines, typed timeout/NACK errors, parameter get/set, globals, modifier
  linkable list, preset names/switch/store, edit-buffer download and upload,
  forwarding of parameter/notification events.

### GUI (`crates/rp-edit-app`, binary `Digitech_Editor`)
- X-Edit-inspired dark theme: charcoal panels, amber accents, metallic knobs.
- Toolbar: brand, File/Preset/Help menus, device layout selector, preset name,
  connection state, status.
- Connect screen: layout picker, offline preview, MIDI port field/list, connect.
- Preset browser per bank; click to load a preset from the device.
- Helix Native-style signal chain: one horizontal row of responsive block tiles
  (they narrow to fit the window; scrolling is a fallback for very narrow windows)
  with painted connectors, `IN`/`OUT` caps, block name, selected effect-model
  label and a bypass LED.
- Clicking a tile selects that block and opens a docked editor below it; the editor
  contains enable toggles, effect-type combos, parameter grids, expression-pedal
  assignment + Min/Max, and a collapsed **Hidden parameters** section for
  protocol controls at the block's positions that the selected model omits
  (for example amp/EQ Presence).
- Chain order follows each unit's hardware signal path instead of a user order;
  Chorus/FX moves before or after the amp when its Position is Pre Amp/Post Amp
  (RP355/RP1000). Controller-only blocks sit after OUT under a `CTRL` cap.
  Selection is session-only and falls back to the first block.
- Preset store dialog (user bank slot + name), XML load/save via native dialogs.
- Error/status banner, About dialog, GUI-mode parameter toggled on connect/exit.
- Offline mode uses the selected RP layout with a generated demo preset.

### CLI (`crates/rp-edit-cli`)
`ports`, `probe`, `dump-xml`, `monitor`, `get-param`, `set-param`; supports
`--port` substring or rawmidi name.

### Build/CI
- Cargo workspace: `rp-edit-proto`, `rp-edit-model`, `rp-edit-midi`, `rp-edit-app`,
  `rp-edit-cli`; edition 2021; core crates MSRV 1.75; GUI MSRV 1.95 (eframe/egui 0.37).
- `.github/workflows/ci.yml`: ubuntu/macos/windows matrix, ALSA/X11/Wayland deps,
  `gen_ids.py --check`, fmt, clippy `-D warnings`, tests, release builds of both
  binaries, and per-OS artifact uploads (`Digitech_Editor`, `rp-edit-cli`, docs).
  Runs on branch pushes, pull requests and manual dispatch; `v*` tag pushes are
  left to the release workflow.
- `.github/workflows/release.yml`: tag-driven (`v*`) or manual; verifies the tag
  against `[workspace.package] version` and `Cargo.lock`, reruns the checks,
  builds Linux (ubuntu-22.04 x86_64), macOS (universal aarch64+x86_64 via lipo)
  and Windows (x86_64) archives, and publishes them with `SHA256SUMS.txt` as
  assets of the GitHub Release for that tag. No release has been produced yet.
- `.travis.yml` removed; the original C app's Makefile is unchanged.

## 3. Verification status

Verified on this host (Linux, Rust 1.99, eframe/egui 0.37):

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace           # 60 tests
cargo build --workspace
python3 tools/gen_ids.py --check
cargo run -p rp-edit-cli -- --help
```

Test inventory: proto 14 (12 unit + 2 ID/header), model 16 (4 value + 6 data +
6 preset XML), midi 10, app 20. CI has **not** been run on GitHub yet.

**Not verified:** anything involving a physical pedal. The GUI, midir backend,
Linux rawmidi backend, preset store/download/upload, and live parameter sync have
only been exercised through the mock transport and fixtures. The preset XML
fixture is schema-derived, not captured from X-Edit or a device.

## 4. Repository map

```
/                       repository root (Rust workspace + docs)
reference/              archived original C app (gdigi.c, effects.c, gui.c, …)
Cargo.toml              workspace
crates/rp-edit-proto/    framing, packing, values, typed messages, generated ids.rs
crates/rp-edit-model/    data loader/validation, ParamIndex, preset XML, formatting
crates/rp-edit-midi/     transports + DeviceService + mock
crates/rp-edit-app/      egui app — binary Digitech_Editor
crates/rp-edit-cli/      headless tools (binary rp-edit-cli)
data/                   extracted TOML device tables (committed, embedded at build)
tools/gen_ids.py        archived headers → ids.rs
tools/extract_legacy_tables.py   reference/effects.c → data/*.toml
docs/                   project documentation (this set)
```

## 5. Important implementation notes

- **Protocol value correction:** the archived HACKING example decodes to value `0`, not `7`.
  The `0x07` in the raw USB capture is the USB-MIDI code-index nibble. The golden
  test asserts the real bytes and the `0x34` checksum.
- **No runtime data directory:** `data/*.toml` are embedded with `include_str!`.
- **Signal-path order:** the chain is sorted by a stage table in the app
  (`signal_stage`), not persisted. Chorus/FX follows its Position parameter on
  RP355/RP1000 (Pre before Distortion, Post after Noise Gate); RP250/RP255 are
  fixed pre-amp and RP150/RP155/RP500 fixed post-amp. Controller-only blocks
  (expression assignment, LFOs, Tone Library, Global Settings) are grouped after
  OUT; unknown labels sort after Reverb.
- **Device selector order** is explicit: RP150, RP155, RP250, RP255, RP355, RP500,
  RP1000. GNX devices exist in the data but are not offered by the app.
- **Compatibility mode:** an unrecognised family/product falls back to the first RP
  layout with a banner warning; the Device selector can override the layout while
  connected (status shows the connected model).
- **Expression assignment** uses the device's linkable list when connected and the
  static modifier table offline; Min/Max are implemented for the expression
  position. LFO min/max and V-switch assignment UI are not implemented.
- **Blocking calls:** connect/refresh (download preset, globals, names, linkables)
  run synchronously on the UI thread; expect a short freeze on slow devices.
- **Preset XML writer** emits name + parameters only (like `preset_xml.c`);
  GeNetX sections are dropped on save.
- **Parameterless groups** (cabinet, pre/post, tempo division, assignment) show
  “No extra parameters”; an unknown effect-type value shows a red diagnostic
  instead of silently rendering an empty block.
- **eframe 0.37** uses the newer `App::ui(&mut Ui, &mut Frame)` trait and unified
  `egui::Panel`; the app crate therefore declares Rust 1.95.

## 6. Known limitations / risks

1. No hardware verification yet (highest risk). See ROADMAP phase 1.
2. ALSA sequencer port visibility on Linux; rawmidi fallback compiles but is untested.
3. Windows SysEx fragmentation/large preset dumps untested; writer sends whole frames.
4. RP1000 parity with X-Edit is unconfirmed. The editor mirrors the archived C
   tables (10 blocks / 15 sections); X-Edit may expose more.
5. GNX4/GNX3000 GeNetX object paths are not sent or written; GNX layouts are not
   selectable in the app.
6. Preset XML fixtures are schema-derived; no real X-Edit/pedal captures committed.
7. No raw SysEx capture tool for regression fixtures (`monitor` decodes events only).
8. No installers or `.desktop`/icon installation for the Rust app; releases ship
   raw binaries inside `.tar.gz`/`.zip` archives, not packaged installers.
9. Block selection is session-only.
10. Data and IDs still depend on the archived C headers under `reference/` while the
    extraction pipeline remains in place.

## 7. Working tree status

Use `git status --short` for the current state; do not rely on a snapshot in this
document. Keep commits focused and leave `cargo test --workspace` passing. The
working tree may contain in-progress work while a feature is being developed; do
not commit or discard unrelated files.

## 8. Resume checklist

1. Read this file, [UI_GUIDE.md](UI_GUIDE.md) and [ROADMAP.md](ROADMAP.md).
2. Ensure the working tree is clean (or commit only your intended changes) to have a known-good baseline.
3. `cargo test --workspace` and `cargo run -p rp-edit-app -- --offline` — confirm the
   baseline still runs.
4. Connect the RP pedal and run the hardware checks in [TESTING.md](TESTING.md).
5. Continue with ROADMAP phase 1 (hardware), then phase 3 (packaging) or GNX as
   priorities dictate.
