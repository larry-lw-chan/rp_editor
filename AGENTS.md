# AGENTS.md

Instructions for AI coding agents working in this repository. This file applies
to the whole tree. Read it before changing code, data, or documentation.

## 1. What this project is

`Digitech_Editor` is a Rust workspace that reimplements the archived GTK3 C
editor for DigiTech RP guitar processors:

- **GUI:** `crates/rp-edit-app`, binary `Digitech_Editor`, using eframe/egui.
- **Headless CLI:** `crates/rp-edit-cli`, binary `rp-edit-cli`.
- **Device model:** `crates/rp-edit-model`, loading committed TOML tables and
  handling preset XML.
- **MIDI service:** `crates/rp-edit-midi`, transports and a worker-thread
  request/reply service.
- **Protocol:** `crates/rp-edit-proto`, SysEx framing, packing and typed
  messages.
- **Original C implementation:** archived in `reference/` and used as the source
  for protocol IDs and extracted device tables.

The project is usable offline and mock-tested. **No real pedal has been
verified in this repository.** Do not claim hardware verification; follow
[`docs/TESTING.md`](docs/TESTING.md) for the hardware checklist.

Read these first, in order:

1. [`docs/PROJECT_STATE.md`](docs/PROJECT_STATE.md) — current resume file.
2. [`docs/UI_GUIDE.md`](docs/UI_GUIDE.md) — what the GUI is supposed to do.
3. The crate `Architecture.md` for the area you touch:
   [`proto`](crates/rp-edit-proto/Architecture.md),
   [`model`](crates/rp-edit-model/Architecture.md),
   [`midi`](crates/rp-edit-midi/Architecture.md),
   [`app`](crates/rp-edit-app/Architecture.md),
   [`cli`](crates/rp-edit-cli/Architecture.md).
4. [`docs/DECISIONS.md`](docs/DECISIONS.md) before re-litigating an architectural
   choice.

When documentation and code disagree, **the code and tests are authoritative**.
Fix stale documentation rather than coding around it.

## 2. Repository map

```text
Cargo.toml                 workspace, shared dependencies, version/license
crates/rp-edit-proto/      framing, packing, values, typed messages, generated ids.rs
crates/rp-edit-model/      data loader/validation, ParamIndex, value formatting, preset XML
crates/rp-edit-midi/       midir/rawmidi/mock transports + DeviceService
crates/rp-edit-app/        egui app, binary Digitech_Editor
crates/rp-edit-cli/        headless tools, binary rp-edit-cli
data/                      extracted TOML device tables (committed, embedded at build)
tools/gen_ids.py           C headers → rp-edit-proto/src/ids.rs
tools/extract_legacy_tables.py  reference/effects.c → data/*.toml
reference/                 archived C editor, headers and protocol notes
docs/                      project documentation
```

The default working directory is the repository root. The workspace has five
members and no build script.

## 3. Commands

These commands are expected to pass on a clean checkout:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                 # 60 tests as of the current tree
cargo build --workspace
python3 tools/gen_ids.py --check
cargo run -p rp-edit-app -- --offline   # requires a graphical session
cargo run -p rp-edit-cli -- --help
```

Useful focused commands:

```sh
cargo test -p rp-edit-proto
cargo test -p rp-edit-model
cargo test -p rp-edit-midi
cargo test -p rp-edit-app
cargo test -p rp-edit-midi --test service -- --nocapture
RUST_LOG=debug cargo run -p rp-edit-cli -- probe
RUST_LOG=debug cargo run -p rp-edit-app -- --offline
```

Regenerate the committed data only when the task requires it:

```sh
python3 tools/gen_ids.py              # reference headers -> ids.rs
python3 tools/gen_ids.py --check      # verify ids.rs is current
python3 tools/extract_legacy_tables.py  # reference/effects.c -> data/*.toml
```

The repository ships two GitHub Actions workflows:

- [`.github/workflows/ci.yml`](.github/workflows/ci.yml) — branch pushes, pull
  requests and manual dispatch. Mirrors the local commands, builds release
  binaries on Linux/macOS/Windows, and uploads one artifact per OS
  (`Digitech_Editor` + `rp-edit-cli`).
- [`.github/workflows/release.yml`](.github/workflows/release.yml) — `v*` tag
  pushes and manual dispatch. Fails unless the tag matches
  `[workspace.package] version` and `Cargo.lock`, reruns the checks, then
  publishes versioned per-OS archives plus `SHA256SUMS.txt` on the GitHub
  Release for the tag. Never tag before bumping the version and refreshing
  `Cargo.lock` (`cargo build`).

Neither has necessarily been exercised on GitHub; always run the local checks
before declaring a change done.

## 4. Crate boundaries and invariants

Respect these boundaries. Changes that cross them should be deliberate and
documented.

### `rp-edit-proto`

- Owns bytes on the wire: `F0 00 00 10 device family product procedure … F7`,
  XOR checksum, 7-bit packing and variable-length values.
- `Frame.payload` is always **unpacked**; `Frame` is only produced/consumed at
  the transport/service boundary.
- `Message` decode is best-effort: known procedures become typed variants,
  everything else is `Message::Raw` and must round-trip unchanged. Do not turn
  unknown messages into hard errors.
- `ids.rs` is generated from the archived C headers. Never hand-edit it. If you
  need a new ID, update `reference/gdigi.h`/`reference/effects.h` and rerun
  `python3 tools/gen_ids.py`.
- Values are `u32`; the variable-length codec supports that width.

### `rp-edit-model`

- Owns device/effect/parameter semantics and preset XML. It must not open MIDI
  ports, draw UI, or block on I/O.
- `data/*.toml` are committed and embedded with `include_str!`; there is no
  runtime data directory. Do not read model data from disk at runtime.
- Preserve `ParamKey { position: u8, id: u16 }` as the value-store key.
- `ParamIndex` merges parameter settings, XML metadata and modifier labels.
  Keep the merge and both formatting conventions (`format_value` for GUI,
  `format_xml` for preset files) intact.
- Preset XML must remain X-Edit-compatible: device-specific root,
  `SchemaVersion="1.2"`, DigiTech namespace, `Name` + `Params/Param/...`,
  duplicate-consecutive suppression, and no GeNetX writing (parsing is supported).
- Load-time validation and `Model::warnings` are intentional. Do not silence
  unresolved-reference warnings; fix the data.

### `rp-edit-midi`

- Owns transports, SysEx reassembly, the worker thread, deadlines, request/reply
  matching and event forwarding. It must not depend on the model or UI.
- `Transport` implementations exchange **complete SysEx frames**; active sensing
  (`0xFE`) is filtered there.
- Every request has a deadline. Do not add an unbounded `recv()`/wait in the
  service.
- Keep the scripted `MockTransport` usable for tests; new service behavior should
  be testable without hardware.
- `DeviceService` owns the worker. Dropping it must send `Shutdown` and join.
- `upload_preset` intentionally returns after the start/parameters/end writes; it
  does not wait for an ACK.

### `rp-edit-app`

- Owns egui state, controllers and views. Do not put device/protocol logic in
  view modules; do not put egui calls in controllers.
- All parameter edits should be staged as `(ParamKey, u32)` changes and passed
  through `apply_changes`. Do not call MIDI directly from a widget.
- Keep offline mode working: `--offline` must render every RP layout with demo
  values and no `DeviceService`.
- The signal chain is a single horizontal row with responsive tiles (56 px high,
  34–132 px wide). Do not reintroduce a horizontal scrollbar at the default
  1180×900 window; see [`crates/rp-edit-app/Architecture.md`](crates/rp-edit-app/Architecture.md).
- The block editor’s collapsed **Hidden parameters** section is part of the
  feature set. Do not remove it or hard-code per-device Presence knobs when the
  data-driven path can handle it.
- GUI MSRV is Rust 1.95 (eframe/egui 0.37). Core crates stay at Rust 1.75.
- `main.rs` deliberately sets `DISABLE_LSFGVK=1` before Vulkan initialization to
  skip a broken `lsfg-vk` layer. Keep this workaround unless the layer issue is
  fixed upstream; `DISABLE_LSFGVK=0` is the documented opt-out.
- `connect()` and refresh operations are synchronous on the UI thread; if you
  change that, account for the existing freeze/status behavior.

### `rp-edit-cli`

- Thin composition of model + service + protocol. No GUI dependencies.
- Preserve command names and output formats (`ports`, `probe`, `dump-xml`,
  `monitor`, `get-param`, `set-param`).
- `dump-xml` must keep using the device’s preset root/extension and
  `write_preset_xml`; do not invent a separate schema.
- Parameter IDs accept a decimal number or a generated C-style name; positions
  are decimal `u8`.

## 5. Data and protocol change workflow

For a new device, effect, type, parameter or value range:

1. Prefer changing the source data/tooling over hard-coding in Rust.
2. If the C reference is the source, update `reference/effects.c` or the headers
   only when the archive is intentionally being corrected; otherwise fix the
   extractor/tables.
3. Regenerate `data/*.toml` (and `ids.rs` if constants changed) with the tools
   in `tools/`; review the diff instead of blind regeneration.
4. Run the model/data tests. A new unresolved reference must be fixed, not
   suppressed.
5. If the device needs UI behavior (picker order, Chorus/FX placement), add a
   profile in `crates/rp-edit-app/src/model/devices/`, not a special case in a
   view.
6. Update the relevant docs: `docs/PORTING.md`, `docs/PROJECT_STATE.md`,
   `docs/TESTING.md`, and a decision record if the architecture changes.

Do not hand-edit `crates/rp-edit-proto/src/ids.rs` or `data/*.toml` as a
short-term workaround unless the task explicitly requires it and the generated
provenance is preserved.

## 6. Testing rules

- Add a regression test for every bug fix and a focused test for new behavior.
- Protocol changes: add/extend round-trip tests and ID/header checks.
- Model changes: extend data validation or fixture tests.
- MIDI service changes: use `MockTransport` and the service tests; never require
  a physical pedal.
- GUI logic/layout changes: use headless egui tests where possible. Do not open a
  real window in automated tests.
- Data changes: run `cargo test -p rp-edit-model`; the model validates on every
  `Model::load_builtin()`.
- After a change, run at least:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
```

If you touch the GUI, also run `cargo run -p rp-edit-app -- --offline` in a
graphical session and verify the signal chain still fits, the block editor
scrolls, and offline preset actions do not panic. Hardware checks are manual and
belong in `docs/TESTING.md`.

## 7. Coding conventions

- Rust edition 2021; `rustfmt.toml` sets `max_width = 100`,
  field-init/try shorthand and MSRV 1.75.
- Clippy is enforced with `-D warnings`; no `unsafe` is currently used in the
  workspace.
- Prefer small modules and named functions over long inline closures, matching
  the existing `model`/`controller`/`view` split.
- Use `thiserror` for library errors (`ProtoError`, `ModelError`, `MidiError`,
  `ServiceError`) and `anyhow` only in the CLI.
- Use `log`/`env_logger` for diagnostics; avoid `println!` in library code.
- Keep comments about protocol quirks and C-parity behavior; they are part of the
  project’s value. Update them when behavior changes.
- Workspace dependencies live in the root `Cargo.toml`. Avoid adding a new
  dependency for a small utility if the standard library suffices.

## 8. Documentation rules

- Update documentation in the same change as behavior.
- Every crate keeps `Architecture.md`; update the relevant one when module
  boundaries, public behavior or invariants change.
- Update `docs/UI_GUIDE.md` for user-visible UI changes.
- Update `docs/DECISIONS.md` for architectural choices, including reversals.
- Update `docs/PROJECT_STATE.md` for status/test counts, and `docs/TESTING.md`
  for test inventory.
- Append a dated entry to `docs/SESSION_LOG.md` for user-visible features and
  significant fixes.
- Keep `README.md` commands and feature descriptions current.
- Do not add a new top-level document without linking it from
  `docs/README.md` if it is meant to be discoverable.

## 9. Definition of done

A change is complete when:

- the code builds on the workspace;
- `cargo fmt --all -- --check` passes;
- `cargo clippy --workspace --all-targets -- -D warnings` passes;
- `cargo test --workspace` passes (or the failing test is explicitly unrelated
  and reported);
- any touched GUI path has been smoke-tested offline if a graphical session is
  available;
- the behavior is covered by a focused test where practical;
- the relevant docs and the crate `Architecture.md` are updated;
- no hardware-dependent claim is made without a real device run;
- the diff contains no generated artifacts, screenshots, PDFs or temporary files.

If you cannot run the GUI or a hardware check, say so explicitly in the final
summary and describe what remains unverified.
