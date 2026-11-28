# Session log

Chronological record of the port so a future session can see how the current state
was reached and which feedback shaped it.

> Path note: entries before 2026-11-27 refer to `old/`; that directory was renamed
> to `reference/`. Historical wording is preserved as written.

## 2026-11-27 — Initial analysis

- Read the C implementation: `gdigi.c` (ALSA rawmidi, SysEx framing, packing,
  request/response queue), `gdigi.h` (protocol IDs/messages), `effects.c` (~4,800
  lines of device/effect/parameter tables), `gui.c` (GTK3 widget tree, presets,
  XML load/save), `preset.c`/`preset_xml.c` (expat/libxml2), `gtkknob.c`.
- Findings: no tests; deprecated GLib/GTK APIs; dead backup/restore code; the
  device tables dominate the codebase; the app is protocol-driven rather than
  algorithmically complex.

## 2026-11-27 — Stack decision and plan

- User decision: **Rust workspace + egui**, all RP devices at once, GNX deferred,
  hardware available.
- Approved layered plan: workspace/protocol/IDs/CI → model/data migration → MIDI
  service → egui app → hardware verification → docs/packaging.

## 2026-11-27 — Implementation wave 1: protocol and IDs

- Created the Cargo workspace (`gdigi-proto`, `gdigi-model`, `gdigi-midi`,
  `gdigi-app`, `gdigi-cli`), rustfmt/clippy config, README/CI updates.
- Implemented framing/packing/checksum/value codec and the typed message model;
  golden tests. **Correction:** the HACKING example decodes to value `0`, not `7`
  (`0x07` is the USB-MIDI CIN nibble).
- `tools/gen_ids.py` generates 869 constants from `gdigi.h`/`effects.h`; tests
  re-read the headers. Fixed hex parsing and non-upper-case constant lint.
- Deleted `.travis.yml`; added the three-OS CI workflow.

## 2026-11-27 — Implementation wave 2: model and data

- `tools/extract_legacy_tables.py` converts `effects.c` to TOML (values, params,
  effect groups/slots/lists/pages/devices/banks, modifiers, XML metadata,
  positions). Fixed brace-wrapped entries, two-pass references, symbolic IDs,
  mixed positional/designated values, and G_N_ELEMENTS verification.
- `gdigi-model`: typed tables, validation, merged `ParamIndex`, preset XML
  read/write, shared value formatting. Added an RP250 XML fixture and tests.
- Data volume: 80 value specs, 137 parameter lists (476 params), 72 groups,
  57 slots, 9 devices (7 RP), 226 modifiers, 268 XML entries.

## 2026-11-27 — Implementation wave 3: MIDI service

- `Transport` trait: midir backend, Linux ALSA rawmidi fallback, scripted mock.
- `DeviceService`: deadlines, typed errors, parameter identity matching, events,
  preset list/switch/store/download/upload, globals, modifier list.
- 10 mock-driven tests including timeouts, NACK, out-of-order replies, upload order.

## 2026-11-27 — Implementation wave 4: app, CLI, docs

- egui/eframe app (binary `Digitech_Editor`), adapted to the installed eframe 0.37
  API (`App::ui`, `egui::Panel`).
- Preset browser, store dialog, XML load/save, model-generated pages, knobs,
  toggles, type combos, error banner, About, GUI-mode on/off.
- `gdigi-cli`: ports, probe, dump-xml, monitor, get-param, set-param.
- Added `docs/PORTING.md`, README port section, CI Linux GUI dependencies.

## 2026-11-27 — User feedback: offline preview

- Added `--offline`/`--demo` so the full editor can be inspected without hardware
  (previously only the connect screen was reachable).

## 2026-11-27 — User feedback: look, device selection, name

- Restyled to an X-Edit-inspired dark/amber theme: charcoal panels, metallic knobs,
  card headers, painted collapse triangles.
- Added the RP layout selector in the toolbar and connect screen; explicit order
  RP150…RP1000.
- Renamed the GUI binary/window/About/help to **Digitech_Editor** (crates and the
  developer CLI keep their names).

## 2026-11-27 — User feedback: matrix and device order

- Effects were laid out as a 2×5 matrix; the device picker was sorted alphabetically
  (RP1000 first), so an explicit model order was added.
- *(Superseded by the vertical layout below.)*

## 2026-11-27 — User feedback: missing RP1000 blocks and movable blocks

- Investigated the tables: RP1000 has 10 groups / 15 sections, matching the C app.
  The missing appearance came from per-slot cards making the first row very tall,
  mixed-per-device demo values, selector-only blocks looking empty, and column width.
- Changed to one cell per effect group, compact parameter layout, per-device demo
  values, selector-only notes, and an unknown-type diagnostic.
- Added drag-to-reorder with per-device persistence (`layout.tsv`) and
  **View → Reset block layout**.
- Added expression-pedal assignment choices (device linkable list; static modifier
  table offline) and Min/Max; demo assignment starts at `None`.

## 2026-11-27 — User feedback: vertical stacked blocks

- Replaced the matrix with a single vertical, full-width column of collapsible
  blocks ("hamburger" style); kept drag reordering and persistence.
- Parameter controls inside a block use a responsive 1–4-per-row grid.
- Updated documentation and tests (`RP1000 exposes ten stacked effect blocks`).

## 2026-11-27 — Documentation snapshot

- Added this docs set: PROJECT_STATE, UI_GUIDE, ROADMAP, DECISIONS, TESTING,
  SESSION_LOG, and an index. Updated PORTING/README links.
- No code changes in this step.

## 2026-11-27 — User feedback: Helix Native-style signal chain

- Replaced the vertical collapsible column with a single horizontal signal-chain
  row of fixed-size tiles, joined by painted arrows and muted `IN`/`OUT` caps.
- Tiles show the block name, current effect-model label, section count and a bypass
  LED; clicking a tile selects it, clicking the LED toggles the on/off parameter,
  and dragging a tile reorders the chain (persisted as before).
- Added a docked block editor below the chain that renders the selected block's
  sections, type combo and parameter grid; multi-section blocks stack their
  sections and the editor scrolls.
- Selection is keyed by block label (session-only) and falls back to the first
  block; removed the collapse memory, triangles and `::` handles.
- Added tests for selection fallback, the LED's on/off target and model-label
  resolution (app tests 7 → 10); updated README/UI_GUIDE/DECISIONS (D20).

## 2026-11-27 — User feedback: hardware signal path, no manual reorder

- Removed drag-to-reorder, `layout.tsv` persistence and **View → Reset block
  layout**; the chain order is now derived from each unit's hardware signal path.
- Added `signal_order`/`signal_stage`: `Pickup → Wah → Compressor → Chorus/FX
  (Pre) → Distortion → Amp → EQ → Noise Gate → Chorus/FX (Post) → Delay → Reverb`.
  RP250/RP255 use a fixed pre-amp Chorus/FX; RP150/RP155/RP500 fixed post-amp;
  RP355/RP1000 follow the Chorus/FX Position parameter. RP355's `Select Amp`,
  `Amplifier A/B` and `EQ A/B` stay grouped at the amp stage.
- Controller-only blocks (Expression Pedal/Pedal1 Assign, LFO1/2, Tone Library,
  Global Settings) render after OUT under a `CTRL` cap instead of in the audio path.
- Replaced the reorder tests with signal-path tests for RP1000 Pre/Post, RP250,
  RP355 and RP150/RP500 (app tests 10 → 12); updated README/UI_GUIDE/DECISIONS
  (D21) and the hardware checklist.
- The signal-chain panel now keeps at least 25% of the window height and centers
  the tiles vertically; added a layout test for the minimum height (app tests
  12 → 13).
- Fixed the Pickup/Misc “First Use of Widget ID” warning: the three fixed level
  groups no longer render duplicate type combos (matching gdigi's GTK UI), and
  type-combo IDs include the slot index. Added regression tests for the fixed
  levels and per-block combo-ID uniqueness (app tests 13 → 15).

## 2026-11-27 — Archive legacy C editor and rename crates

- Moved the C sources, headers, Makefile, man page, desktop entry, images, knob
  assets, HACKING and TODO into `old/` with `old/README.md`; updated `.gitignore`
  and the extraction/tool paths.
- Renamed the workspace crates and folders to `rp-edit-proto`, `rp-edit-model`,
  `rp-edit-midi`, `rp-edit-app` and `rp-edit-cli`; the CLI binary is now
  `rp-edit-cli`, and all Rust imports/strings were updated.
- Regenerated `ids.rs` and `Cargo.lock`; the header-sync test now reads the
  archived `old/gdigi.h`/`old/effects.h`.
- Updated README and current docs/commands; added D22. Historical gdigi
  references remain only in the archive, AUTHORS/COPYING, the SESSION_LOG and a
  short README history note.

## 2026-11-27 — Split the app crate into model, controller and view

- Broke the ~2,500-line `main.rs` into `app.rs`, `model/`, `controller/` and
  `view/` modules; `main.rs` now only handles CLI arguments and eframe startup.
- Device-specific picker order and Chorus/FX routing now live in
  `model/devices/rp150.rs` … `rp1000.rs` behind a small profile type; shared
  signal-path ordering remains in `model/signal.rs`.
- Moved egui rendering into `view/` (theme, toolbar, connect, presets, editor,
  signal chain, block editor, dialogs, widgets), device/file/preset actions into
  `controller/`, and pure data helpers into `model/`.
- No UI or protocol behavior changed. Tests moved to `src/tests.rs`; the full
  suite still passes (15 app tests, 55 workspace tests).

## 2026-11-27 — Rename crates to `rp-edit-*` and app type to `RpeditApp`

- Renamed the crate folders, packages and imports to `rp-edit-*` /
  `rp_edit_*`; the CLI binary is now `rp-edit-cli`.
- Renamed the application type to `RpeditApp` and updated the generator output
  path to `crates/rp-edit-proto/src/ids.rs`.
- Updated current docs and commands; added D23. The archived C files under
  `old/` retain their original filenames and attribution.

## 2026-11-27 — User feedback: compact signal-chain tiles

- The fixed 132×62 tiles plus painted connectors overflowed the default 1180 px
  window (the preset browser leaves about 932 px for the chain), so the row showed
  a horizontal scrollbar even for RP250.
- Tile width is now derived from the available row width and clamped to 34–132 px;
  the IN/OUT/CTRL endcaps, controller gap and 5 px spacing are subtracted first.
  Connectors are painted into the spacing instead of allocating 16 px each, and
  tiles are 56 px tall.
- Narrow tiles shorten labels (`Amp A`, `Comp`, `FX`), elide what still does not
  fit, and drop the model/count lines below 56 px; the hover tooltip always has
  the full block name, model and section count.
- Every RP layout now fits the default window (RP250: 11 blocks at ~70 px; RP355:
  18 blocks at ~41 px). The horizontal scroll area remains a fallback for very
  narrow windows.
- Added a test that renders every supported chain in the real preset-browser
  layout at 1180×900 and asserts the scroll content stays within the viewport,
  plus a tile-width shrink test (app tests 15 → 17; workspace 55 → 57).
- Updated README/UI_GUIDE/DECISIONS (D20, D24) and TESTING.

## 2026-11-27 — User feedback: hidden effect parameters

- The block editor only rendered the parameters listed in the selected effect
  type's settings, so protocol controls at the same signal position — such as
  `AMP_PRESENCE` (2506) — could not be edited.
- Added `model::hidden_parameters`: it collects merged `ParamIndex` entries at
  the block's settings-bearing slot positions that no type in the block renders.
  On/off switches, packed assignment selectors, XML label selectors and entries
  without a value range are skipped; results are grouped by position, sorted by
  parameter ID, and duplicate labels get the ID appended.
- The block editor header now shows `N hidden`, and a collapsed **Hidden
  parameters** section at the bottom renders the extra controls with the normal
  knob grid. Edits use the usual change path (local offline, SysEx when
  connected).
- Examples: RP500/RP1000 amplifier exposes Presence; RP250/RP355 amplifier
  exposes Bass/Mid/Treble/Presence; RP500 Equalizer exposes Presence.
- Added tests for amp and EQ Presence, hidden-parameter uniqueness/ranges, and
  the LFO1 block having no hidden section (app tests 17 → 20; workspace 57 → 60).
- Updated README/UI_GUIDE/DECISIONS (D25)/PROJECT_STATE/TESTING.

## 2026-11-27 — Suppress broken lsfg-vk Vulkan layer at startup

- `cargo run -p rp-edit-app` printed `Failed to find 'vkGetInstanceProcAddr' in
  layer "liblsfg-vk-layer.so"` before the window opened. The installed
  `lsfg-vk 1:2.0.0-1` layer exports `vkNegotiateLoaderLayerInterfaceVersion` but
  not the entry point this loader looks for.
- `main` now sets `DISABLE_LSFGVK=1` (the layer manifest's
  `disable_environment`) before eframe creates the Vulkan instance, unless the
  user already set it. Other applications can keep using the layer;
  `DISABLE_LSFGVK=0` opts back in.
- Added a README note and D26. No behavior or data changes; tests stay at 60.

## 2026-11-27 — Fix reference paths, generators and CI

- Updated `tools/gen_ids.py` and `tools/extract_legacy_tables.py` to read the C
  archive from `reference/` (previously `old/`), and updated the generated header
  comment plus code comments that still named the old directory.
- Regenerated `ids.rs`; only the provenance comment changed. `gen_ids.py
  --check` now passes, and `extract_legacy_tables.py` runs cleanly without changing
  `data/*.toml`.
- Replaced stale `old/` paths with `reference/` across the README and current
  docs; added a historical note to this log rather than rewriting old entries.
- Added `.github/workflows/ci.yml`: Linux/macOS/Windows matrix with Linux
  ALSA/X11/Wayland/GL dependencies, generated-ID check, fmt, clippy, tests and
  build.
- Refreshed `PROJECT_STATE` quick-start path, app test count (15 → 20) and the
  stale working-tree section.
- Removed the resolved “known inconsistencies” section from `AGENTS.md`.

## 2026-11-27 — CI release build matrix and artifacts

- Reworked `.github/workflows/ci.yml` into a single Linux/macOS/Windows matrix
  job that runs the checks, builds `--release`, packages both binaries with the
  project docs, and uploads a per-OS artifact via `actions/upload-artifact@v4`.
- Added `workflow_dispatch` so the binaries can be rebuilt manually.
- Artifacts: `digitech-editor-linux-x86_64`, `digitech-editor-windows-x86_64`
  and `digitech-editor-macos`, each containing `Digitech_Editor`, `rp-edit-cli`,
  `README.md`, `COPYING` and `AUTHORS`.
- Marked the roadmap release-build item done and updated the CI notes in
  README/PROJECT_STATE/TESTING/AGENTS.

## 2026-11-28 — Tag-driven releases

- Added `.github/workflows/release.yml`: pushing a `v*` tag builds release
  binaries and publishes them as assets of the GitHub Release for that tag.
  Jobs: `version` (tag/`Cargo.toml`/`Cargo.lock` guard), `checks`
  (`gen_ids.py --check`, fmt, clippy, tests on Linux), `build`
  (linux-x86_64 on ubuntu-22.04 for glibc 2.35, `macos-universal` via
  `lipo`-merged aarch64+x86_64, windows-x86_64 zip) and `publish`
  (`SHA256SUMS.txt` + `gh release create`, or asset/notes replacement when the
  release already exists). `workflow_dispatch` re-publishes an existing tag.
- Release archives are versioned and unpack into a single directory, e.g.
  `digitech-editor-0.1.0-linux-x86_64.tar.gz` → `digitech-editor-0.1.0/`.
- `ci.yml` now triggers on `branches: ["**"]` so a tag push runs the release
  workflow only; branch/PR behavior is unchanged.
- Release notes are generated from the tag range (`git log prev..tag`) and note
  the glibc requirement, macOS Gatekeeper quarantine and unsigned Windows
  binaries, plus that no physical pedal is verified.
- Updated README (download section), PROJECT_STATE, TESTING, ROADMAP and
  AGENTS.md. The workflow was validated with `actionlint` and by running the
  packaging/version-guard shell snippets locally; it has not run on GitHub yet.

## Verification at end of log

```sh
cargo fmt --all -- --check                                  # clean
cargo clippy --workspace --all-targets -- -D warnings        # clean
cargo test --workspace                                       # 60 tests
cargo build --workspace                                      # builds
python3 tools/gen_ids.py --check                             # 869 constants current
cargo run -p rp-edit-cli -- --help                             # CLI smoke
```

## Known state at handoff

- Working tree is **uncommitted** (crate rename, comments and docs updates
  pending). See PROJECT_STATE §7 for a suggested commit.
- No hardware verification has been performed; no real device captures are in the
  repository. Preset fixture is schema-derived.
- CI has been written but not executed on GitHub.
