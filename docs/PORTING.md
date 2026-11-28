# Porting notes

> **Resuming?** Start with [PROJECT_STATE.md](PROJECT_STATE.md). UI behaviour is in
> [UI_GUIDE.md](UI_GUIDE.md), remaining work in [ROADMAP.md](ROADMAP.md), decisions
> in [DECISIONS.md](DECISIONS.md), and test/hardware procedures in
> [TESTING.md](TESTING.md).

This repository contains the original C/GTK application at the root and a
cross-platform Rust port under `crates/`. The C sources are intentionally left
untouched so both implementations can be compared until hardware verification
is complete.

## Layout

| Path | Purpose |
| --- | --- |
| `crates/rp-edit-proto` | SysEx framing, 7-bit packing, checksum, variable-length values, typed messages, generated ID constants |
| `crates/rp-edit-model` | Device/effect/parameter model loaded from `data/`, preset XML import/export, value formatting |
| `crates/rp-edit-midi` | `Transport` trait, midir backend, Linux ALSA rawmidi backend, mock transport, `DeviceService` |
| `crates/rp-edit-app` | egui/eframe desktop application (binary `Digitech_Editor`) |
| `crates/rp-edit-cli` | Headless tools (`rp-edit-cli ports/probe/dump-xml/monitor/get-param/set-param`) |
| `reference/` | Archived original C editor, headers and tables used by the generators |
| `data/` | Extracted, human-readable device tables (TOML) |
| `tools/` | Generator/extractor scripts (Python) |

### `rp-edit-app` module layout

The GUI crate is split by responsibility:

- `src/main.rs` — argument parsing and eframe bootstrap.
- `src/app.rs` — `RpeditApp` state and the `eframe::App`/`Drop` implementation.
- `src/model/` — state structs, assignment options, demo data, signal-chain
  ordering, and per-device profiles in `model/devices/rp150.rs` … `rp1000.rs`.
- `src/controller/` — connection/device sync, preset browser/store actions,
  XML file I/O and parameter-change application.
- `src/view/` — theme, toolbar, connect screen, preset panel, signal-chain
  strip, block editor, dialogs and painted widgets.

## Where the data comes from

There is a two-stage pipeline; both stages have committed output and tests:

1. `tools/gen_ids.py` parses the archived `reference/gdigi.h` and `reference/effects.h`
   (defines and enums) into `crates/rp-edit-proto/src/ids.rs`. The archived
   headers stay the single source of truth for numeric IDs. The generated file
   is checked in and CI runs `gen_ids.py --check`.
2. `tools/extract_legacy_tables.py` parses the static initializers in
   `reference/effects.c` into `data/values.toml`, `params.toml`, `effects.toml`,
   `modifiers.toml`, `xml.toml` and `positions.toml`. IDs are written as
   symbolic names; unknown names and `G_N_ELEMENTS` references that cannot be
   resolved are reported. Run it again after changing the archived tables.

`rp-edit-model` loads the data at compile time (`include_str!`) and validates it:
IDs must resolve and fit their wire width, ranges must be ordered, label lists
must cover their range, every page/list/slot/group reference must exist, and
every `xml_settings`/`modifiers` entry is merged into one `ParamMeta` per
`(id, position)`.

There is no runtime data directory to install: the tables are embedded in the
binary.

## Adding or fixing a device

1. Update the parameter/position constants. While the archived C editor is the
   ID source, add them to `reference/gdigi.h` and run `python3 tools/gen_ids.py`. A
   future cleanup can move the registry to a Rust/TOML source and keep the same
   `ids::lookup` interface.
2. Add or edit the tables in `data/` (a device references a page list; pages
   reference effect lists; lists reference slots; slots reference type groups;
   groups reference parameter lists; parameter lists reference value specs).
3. `cargo test -p rp-edit-model` checks the schema and cross-references.
4. Add a preset XML fixture when the device has XML quirks.

## Testing without hardware

Preview the GUI without hardware. Offline mode opens an X-Edit-inspired editor
with a demo preset; choose RP150/RP155/RP250/RP255/RP355/RP500/RP1000 from the
Device selector in the toolbar (or pick a layout on the connect screen). Edits
and Save-to-file work; Store/Load-to-device do not.

```sh
cargo run -p rp-edit-app -- --offline
```

`cargo test --workspace` exercises the protocol, model and service entirely in
process: the `MockTransport` replays scripted replies and records what the app
sent. Preset XML has a round-trip fixture under
`crates/rp-edit-model/tests/fixtures/`.

With a pedal connected:

```sh
cargo run -p rp-edit-cli -- ports
cargo run -p rp-edit-cli -- probe
cargo run -p rp-edit-cli -- dump-xml /tmp/current.rp250p
cargo run -p rp-edit-cli -- monitor 30
```

## Desktop UI (short version)

`Digitech_Editor` is a dark, X-Edit-inspired egui app. Effect groups form a
single horizontal signal chain of clickable tiles (Helix Native style), ordered by
the unit's hardware signal path: clicking a tile edits that block in the docked
panel below, the tile LED toggles bypass, and Chorus/FX moves before or after the
amp when its Position is Pre Amp/Post Amp. Controller-only blocks appear after OUT
under a `CTRL` cap. The toolbar selects the RP layout, the left panel browses
presets, and the menus handle store/load/save. Full interaction details are in
[UI_GUIDE.md](UI_GUIDE.md).

## MIDI backends and ports

- Linux: `midir` uses the ALSA sequencer. If the pedal does not appear there,
  `open_default` falls back to ALSA rawmidi. Pass an explicit port such as
  `--port hw:1,0,0`; without a port the ALSA cards are scanned for a longname
  containing "DigiTech".
- macOS: CoreMIDI; the port is matched by name ("DigiTech" by default).
- Windows: WinMM; SysEx frames are written as single buffers, which matters
  for preset dumps.

## Known gaps

- The application, transports and CLI have not yet been verified against a
  physical pedal in this port. That is the next step (see ROADMAP phase 1).
- RP1000/X-Edit parity is unconfirmed: the editor mirrors the archived C tables
  (10 blocks, 15 sections). X-Edit may expose more.
- GNX4/GNX3000 GeNetX section objects are parsed from preset XML but not sent
  or written; the RP family is the v1 target and GNX layouts are not selectable.
- Expression-pedal assignment and Min/Max exist; LFO Min/Max and V-switch UI do not.
- No raw SysEx capture tool for fixtures (`monitor` prints decoded events only).
- No installers (`.desktop`/icon installation) yet; CI produces raw release
  binaries/artifacts, and `cargo build --release -p rp-edit-app` produces the
  binary, but no packaged installers.
- IDs still depend on the C headers; the selected chain block is session-only and
  the signal-path stage table lives in the app rather than the device data.
- CI has not yet run on GitHub.
