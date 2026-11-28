# Decisions

Short architecture decision records for the Rust port. Each entry keeps the
context, the choice, and the consequence so a future session does not re-litigate
settled points without new evidence.

## D1 — Rust + egui rather than Electron
**Context:** The app is ~90% protocol + declarative parameter tables and 10% UI;
MIDI must work on Linux, macOS and Windows.
**Decision:** Rust workspace with an egui/eframe native GUI. No async runtime; a
worker thread + channels for MIDI.
**Consequences:** One language, single native binary, typed data model, safe
concurrency, simple packaging. UI polish is more work than HTML/CSS; eframe 0.37
requires Rust 1.95 and its API differs from older egui versions.

## D2 — All RP devices first, GNX deferred
**Context:** The C app covers RP150/155/250/255/355/500/1000, GNX4, GNX3000.
**Decision:** v1 ports all RP models at once; GNX GeNetX object paths are out of
scope until RP hardware verification is complete.
**Consequences:** `data/` contains GNX tables and preset parsing tolerates GeNetX,
but the app only offers RP layouts. GNX support is a separate roadmap phase.

## D3 — Port beside the C app, then archive it
**Decision:** The original C sources are archived unchanged under `reference/`; the
Rust workspace lives in `crates/`, data in `data/`, tooling in `tools/`.
**Consequences:** Easy side-by-side comparison and a fallback reference editor. ID
generation and table extraction still read the archived headers/tables. Moving
the registry to a language-neutral source is a later explicit step.

## D4 — IDs generated from the archived C headers
**Context:** ~870 protocol constants are scattered through `reference/gdigi.h` and
`reference/effects.h`.
**Decision:** `tools/gen_ids.py` emits `crates/rp-edit-proto/src/ids.rs`; the
module is committed, and CI checks it is current.
**Consequences:** Single source of truth and no hand-typed IDs. The Rust crates
still depend on the archived headers; moving the registry to a language-neutral
source is a cleanup item.

## D5 — Device tables in TOML, extracted from `reference/effects.c`
**Context:** The archived `reference/effects.c` is ~4,800 lines of static initializers.
**Decision:** A checked-in extractor produces human-readable `data/*.toml` with
symbolic IDs; `rp-edit-model` validates the tables at load and in tests.
**Consequences:** Reviewable/diffable data, no 228 KB C file needed to change a
label; a one-time extraction tool must be maintained while the C app exists.

## D6 — One merged metadata record per `(id, position)`
**Context:** The C app keeps labels/ranges in `EffectSettings`, XML names in
`xml_settings[]`, and assignable-parameter names in `modifiers[]`.
**Decision:** `ParamIndex` merges them into one `ParamMeta` per key at load, keeping
both the GUI label and the XML label plus modifier label.
**Consequences:** Callsites do one lookup; divergences become warnings instead of
silent duplicates.

## D7 — One formatting implementation, two presentations
**Context:** The C app formats values twice (`gui.c` and `preset_xml.c`) with
slightly different decimal/suffix rules.
**Decision:** Shared `ValueSpec` logic with `format_display` (GUI, `.decimal` and a
space before suffix) and `format_xml` (two decimals, no space) wrappers.
**Consequences:** No duplicated arithmetic; both behaviours preserved. Parsing
formatted text is unnecessary because XML/GUI carry numeric values.

## D8 — Transport trait with midir, Linux rawmidi, and a mock
**Decision:** `Transport` abstracts byte-level MIDI. midir is the primary backend;
a Linux-only ALSA rawmidi backend covers the C app's `hw:X,0,0` path; a scripted
mock drives tests.
**Consequences:** Cross-platform code stays backend-agnostic and testable without
hardware. The rawmidi path is compiled but not hardware-tested.

## D9 — Deadline-based request/reply, matched by message and parameter identity
**Context:** The C app waits on a condition variable with no timeout.
**Decision:** Every request has a deadline; replies match the expected procedure,
and parameter reads also match `(id, position)`. Typed `Timeout`/`Nack`/`Closed`
errors; unsolicited values become UI events.
**Consequences:** No indefinite hangs; interleaved replies cannot answer the wrong
request. Retry policy is deliberately simple (caller-driven) for now.

## D10 — Preset XML parity with the C app
**Decision:** Emit the same per-device root element, SchemaVersion 1.2, namespace,
and `Name`/`Params/Param/{ID,Position,Value,Name,Text}`. Parse GeNetX sections for
GNX files. The writer omits GeNetX (same as `preset_xml.c`).
**Consequences:** Files interchange with X-Edit and the archived editor. Saving a
GNX preset drops GeNetX data until phase 3 of the roadmap implements it.

## D11 — Program name `Digitech_Editor`
**Decision:** The GUI binary, window title, About dialog and help output use
`Digitech_Editor`. Cargo packages/crates are `rp-edit-*`; the headless developer
tool is `rp-edit-cli`.
**Consequences:** User-facing name matches the product without tying crate names
to the legacy project name.

## D12 — Offline preview mode
**Context:** Without a pedal the editor previously stopped at the connect screen.
**Decision:** `--offline`/`--demo` loads a selected RP layout with a generated demo
preset, dummy preset names, and assignment options from the static modifier table.
**Consequences:** UI work and demos need no hardware. Offline edits are local; store
and device upload are disabled with clear messages.

## D13 — Explicit device ordering, RP1000 last
**Context:** Tables load from a sorted map, which made the picker start with RP1000.
**Decision:** Sort layouts by an explicit model order: RP150, RP155, RP250, RP255,
RP355, RP500, RP1000.
**Consequences:** Predictable picker on every platform; tests pin the order.

## D14 — Effect layout: vertical stacked blocks
**Context:** A 2×5 matrix was tried; blocks were tall, the second row could be
off-screen, and the UI felt unintuitive.
**Decision (user feedback):** One vertical column of full-width blocks, each
collapsible, with a painted triangle and a `::` drag handle.
*(The 2×5 matrix decision is superseded; the vertical column itself is superseded
by D20.)*
**Consequences:** All blocks are reachable by vertical scrolling; long chains are
manageable via collapse. Vertical density is lower than a grid; parameter rows use
a responsive 1–4-per-row grid inside each block.

## D15 — Block order persisted per device/page; collapse per session
**Decision:** Store effect-label order in a platform config file (`layout.tsv`,
tab-separated); provide **View → Reset block layout**. Collapse state lives in egui
memory for the session.
**Consequences:** Preferences survive restarts; no data-model coupling. Corrupt or
unwritable files degrade to defaults silently (known gap). *(Superseded by D21:
the order file and View menu item were removed.)*

## D16 — Test strategy: golden bytes, mock device, schema fixtures
**Decision:** Unit tests for framing/values/IDs, model data validation, XML
round-trips, and the full service against `MockTransport`. No hardware in CI.
**Consequences:** Fast, deterministic tests. The preset fixture is schema-derived,
not captured from a device; real captures are a hardware-phase task. The
archived HACKING example is corrected: its payload value is `0` (`0x07` is a
USB-MIDI CIN nibble).

## D17 — eframe 0.37 adaptation
**Context:** egui 0.37 uses `App::ui(&mut Ui, &mut Frame)`, `egui::Panel`, and
renamed style/id APIs.
**Decision:** Adapt the app to the installed API; declare MSRV 1.95 for the GUI crate
only; keep core crates at 1.75.
**Consequences:** The GUI can move with egui; a dependency update may require another
API pass.

## D18 — Data-driven UI, no per-device hard-coding
**Decision:** Pages, blocks, type groups, parameters and ranges all come from the
model; the UI only special-cases packed assignments and selector-only groups.
**Consequences:** Adding/fixing a device is a data change plus tests. Gaps in the C
tables surface immediately as empty/unknown blocks (with diagnostics).

## D19 — Use of painted shapes instead of glyphs
**Decision:** Chain tiles, connectors, endcaps and bypass LEDs are painted with the
egui painter rather than text characters or image assets.
**Consequences:** No dependency on font glyph coverage (important for platform
fonts); slightly more code.

## D20 — Helix Native-style signal chain + docked editor
**Context:** The vertical collapsible column (D14) showed every block's controls at
once, which made long chains and parameter scanning slow and did not resemble the
editor users know from Line 6 Helix Native.
**Decision (user feedback):** Replace the vertical column with a single horizontal
signal chain of responsive block tiles at the top. Clicking a tile selects it and
opens that block's parameters in a docked editor panel below. The chain row
shrinks its tiles rather than wrapping (D24), and each tile carries a bypass LED.
The chain is ordered by the unit's hardware signal path (D21).
**Consequences:** Only one block's controls are shown at a time, which keeps the
editor shallow and focused; the chain is always visible while editing. Selection is
session-only and keyed by block label, so it follows the block when the chain
re-orders (e.g. Chorus/FX moving across the amp) and falls back to the first block.
The per-block collapse state and `::`/triangle header affordances are gone.

## D21 — Signal-chain order comes from the hardware path
**Context:** DigiTech RP units route effects in a fixed order around the amp.
Chorus/FX is the only block with a Position parameter (Pre Amp / Post Amp) on
RP355/RP1000; X-Edit shows it moving across the amp, and the pedals' manuals show
the other blocks in a fixed path. The user asked to mirror that instead of a
free-form user order.
**Decision:** Remove drag-to-reorder and `layout.tsv`. Compute the chain order from
a stage table in the app (`signal_stage`), derived from the block label and the
unit family:
`Pickup → Wah → Compressor → Chorus/FX (Pre) → Distortion → Amp → EQ → Noise Gate
→ Chorus/FX (Post) → Delay → Reverb`.
RP250/RP255 use a fixed pre-amp Chorus/FX; RP355/RP1000 follow their Position
value; RP150/RP155/RP500 are fixed post-amp. RP355's amp channels stay grouped
(`Select Amp → Amp A → EQ A → Amp B → EQ B`). Controller-only blocks (expression
assignment, LFOs, Tone Library, Global Settings) are not audio and are shown after
`OUT` under a `CTRL` cap. Unknown labels sort after Reverb and stay reachable.
**Consequences:** The chain matches the pedal and updates when the Position combo
changes (next frame). The order table is UI code rather than device data; adding a
new device means adding its labels to `signal_stage`, or it falls into the unknown
group. Users can no longer override the order.

## D22 — Archive the legacy C editor; rename crates to `editor-*`
**Context:** The Rust workspace is the maintained editor. The original C sources
were still at the repository root and every crate/folder was named `gdigi-*`,
which kept the legacy project name in the new codebase and made the root layout
ambiguous.
**Decision:** Move the C sources, headers, build files, man page, desktop entry,
images and protocol notes into `reference/` with a `reference/README.md`; keep the archived
C filenames unchanged so the archive and its generators stay faithful. Rename the
crates/folders/packages to `rp-edit-proto`, `rp-edit-model`, `rp-edit-midi`,
`rp-edit-app`, `rp-edit-cli`, and the CLI binary to `rp-edit-cli`. Point
`tools/gen_ids.py`, `tools/extract_legacy_tables.py` and the header-sync test at
`reference/`. Keep `AUTHORS`/`COPYING` at the root and a short history note in the
README.
**Consequences:** New code, docs and commands no longer use the legacy project
name; the only remaining `gdigi` references are archived C filenames, the
generator paths to them, and the historical attribution. The extraction pipeline
still depends on `reference/` until the ID/table registry moves into Rust/TOML.

## D23 — Rename crates to `rp-edit-*` and the app type to `RpeditApp`
**Context:** The active code still used an `editor-*` crate prefix and the old
application type name from the earlier project branding.
**Decision:** Rename the crates/folders/packages to `rp-edit-proto`,
`rp-edit-model`, `rp-edit-midi`, `rp-edit-app` and `rp-edit-cli`; rename the CLI
binary to `rp-edit-cli`; rename the application struct to `RpeditApp`. Rust
imports use `rp_edit_proto`, `rp_edit_model` and `rp_edit_midi`.
**Consequences:** Active code and current docs use the new names. The archived C
files under `reference/` keep their original filenames and historical attribution so
the archive and its generators stay faithful.

## D24 — Signal-chain tiles shrink to fit the window
**Context:** The fixed 132×62 tiles plus 16 px connectors overflowed the default
1180 px window. With the 230 px preset browser open the chain has about 932 px, so
even RP250 showed a horizontal scrollbar.
**Decision (user feedback):** Derive the tile width from the available row width
after subtracting the IN/OUT/CTRL endcaps, the controller gap and the 5 px
spacing. Clamp tiles to 34–132 px and paint connectors into the spacing instead of
allocating width for them. Short tiles use abbreviated labels and drop the
model/count lines; the hover tooltip keeps the full block name, model and section
count. The horizontal scroll area stays as a fallback for very narrow windows.
**Consequences:** Every RP layout fits the default window without sideways
scrolling (RP250 uses ~70 px tiles; the 18-block RP355 uses ~41 px). Tiles are
smaller than the original design and long-chain labels are abbreviated, but the
chain stays a single row and the row does not wrap.

## D25 — Hidden parameters for each effect block
**Context:** The effect-model tables list only the controls a model exposes, but
the parameter map has more entries at the same signal position. For example
`AMP_PRESENCE` (2506) exists at the amp position while the RP500/RP1000 amp
settings stop at Gain/Level/Bass/Mid/Treble, so Presence was unreachable. The
user asked to be able to edit such hidden controls.
**Decision (user feedback):** Add `model::hidden_parameters`, which collects
`ParamIndex` entries at each settings-bearing slot position of the selected
block that no type in that block renders. On/off switches, packed assignment
selectors, XML label selectors and entries without a value range are skipped;
entries are grouped by position, sorted by parameter ID, and duplicate labels get
the ID appended. The block editor header reports `N hidden`, and a collapsed
**Hidden parameters** section renders them with the normal knob grid and change
path.
**Consequences:** Controls missing from the C-derived tables (notably amp/EQ
Presence) are reachable without per-device table edits or waiting for hardware
verification. The section is advanced: it can include parameters another effect
model uses at the same position, and a device may ignore unsupported values.
The list can be long for positions with many effect models (Chorus/FX), which is
why it stays collapsed by default.

## D26 — Skip the lsfg-vk layer for the editor
**Context:** Some `lsfg-vk` builds (the installed CachyOS `lsfg-vk 1:2.0.0-1`)
do not export `vkGetInstanceProcAddr`, so the Vulkan loader prints
`Failed to find 'vkGetInstanceProcAddr' in layer "liblsfg-vk-layer.so"` whenever
the editor starts. The layer exists for frame generation in games, not for a
desktop editor UI.
**Decision:** On Linux, `main` sets `DISABLE_LSFGVK=1` before eframe creates the
wgpu/Vulkan instance, unless the user already set the variable. The layer's
manifest declares that variable as its `disable_environment` switch.
**Consequences:** The editor starts without the loader error while other
processes can keep using lsfg-vk; `DISABLE_LSFGVK=0` opts back in. This is a
workaround for a third-party package and should be removed once that layer ships
a loader-compatible build.

## D27 — Tag-driven releases with a tag/version guard
**Context:** CI proved the build on three platforms and uploaded per-OS
artifacts, but artifacts expire and require a GitHub account to download, so
there was no stable place for users to get binaries.
**Decision:** A separate `release.yml` runs on `v*` tags and publishes
versioned archives (`digitech-editor-<version>-<platform>.tar.gz|zip`) plus
`SHA256SUMS.txt` on the GitHub Release for the tag. The tag must equal
`[workspace.package] version`, and `Cargo.lock` must agree, or the workflow
fails before building. macOS ships one `lipo`-merged universal binary; Linux
builds on `ubuntu-22.04` to keep the glibc floor at 2.35; `ci.yml` ignores tags
(`branches: ["**"]`) so a tag only triggers the release path.
**Consequences:** A release cannot be mislabelled or produced from a commit
whose binaries were never checked — the cost is that a forgotten version bump
rejects the tag instead of publishing, and it must be re-pushed after the fix.
Cross-compiling the Intel half of the macOS binary roughly doubles that job.
`ubuntu-22.04` is used deliberately: moving to `ubuntu-latest` raises the glibc
requirement and drops older LTS desktops.
