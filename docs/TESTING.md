# Testing

## Commands

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
python3 tools/gen_ids.py --check
cargo test -p rp-edit-model          # data + XML only
cargo test -p rp-edit-midi           # service/mock only
cargo test -p rp-edit-app            # signal-path/demo/assignment tests
```

Debug logging for the app/CLI uses `env_logger`:

```sh
RUST_LOG=debug cargo run -p rp-edit-cli -- probe
RUST_LOG=debug cargo run -p rp-edit-app
```

## Test inventory (60 tests)

| Suite | Count | Covers |
| --- | --- | --- |
| `rp-edit-proto` unit | 12 | frame encode/decode, packing, checksum, value widths, typed message round-trips, archived HACKING golden capture |
| `rp-edit-proto` integration | 2 | generated `ids.rs` matches the archived C headers; registry sorted/unique |
| `rp-edit-model` unit | 4 | `ValueSpec` labels, decimal/suffix styles, extra ranges, none/posid |
| `rp-edit-model` data | 6 | all devices load; RP pages/blocks resolve; RP250 identity; merged `ParamIndex`; modifier/XML merge; no unresolved references |
| `rp-edit-model` preset XML | 6 | fixture parse; parse→write→parse; duplicates suppressed; unknown params; GeNetX parsing; malformed input rejection |
| `rp-edit-midi` service | 10 | startup identity/config; parameter read/write; unsolicited events; timeout; NACK; preset names/globals/modifiers; download; upload frame order; switch/store; out-of-order replies |
| `rp-edit-app` | 20 | RP1000 chain block count; demo values cover all RP1000 type slots; device ordering (RP1000 last); signal-path order for RP150/RP250/RP355/RP500/RP1000; Chorus/FX Pre/Post placement; controller grouping; offline assignment options; demo assignment starts at `None`; selection fallback; LED on/off target; chain model-label resolution; chain panel minimum height; every chain fits the default window width; tile widths shrink for long chains; amp/EQ Presence hidden-parameter discovery; hidden parameter uniqueness/ranges and empty LFO case; Pickup/Misc fixed-level rendering; unique type-combo IDs |

Not covered automatically: real MIDI I/O, GUI rendering/interaction, file dialogs,
preset transfer against a pedal, I2C/OS-specific behavior.

## Data checks

- `python3 tools/gen_ids.py --check` — generated IDs are current.
- `python3 tools/extract_legacy_tables.py` — regenerates `data/*.toml`; prints an
  extraction report if any reference is unresolved (currently none). Run only when
  intentionally re-extracting from `reference/effects.c`.
- Model validation runs on every test that calls `Model::load_builtin()`.

## Hardware checklist

Prepare: pedal model/firmware, OS, connection (USB), and a way to observe the pedal
display. Record results in the project log.

### Common (all OSes)

1. `rp-edit-cli ports` lists the interface.
2. `rp-edit-cli probe` reports the expected family/product, OS/CPU/protocol versions,
   active bank/preset and layout name.
3. `rp-edit-cli dump-xml /tmp/preset.xml` succeeds; spot-check values on the pedal.
4. Start the GUI. Every effect block appears as a chain tile; clicking one shows
   its parameters below. No red “Type N is not in this layout”.
5. Turn a GUI knob: the pedal value/display changes. Turn a pedal knob: the GUI
   updates.
6. Switch presets from the preset browser; names match the pedal.
7. On RP355/RP1000, change Chorus/FX **Position** between Pre Amp and Post Amp:
   the chain tile moves before/after the Amplifier and the pedal routing matches.
8. Store the edit buffer to a user slot; verify on the pedal.
9. Save to XML, reload the file, compare; load an X-Edit-saved file and verify.
10. Exit the GUI; confirm the pedal leaves GUI/editor mode (GUI-mode parameter reset).

### Linux

```sh
amidi -l
aconnect -l
cargo run -p rp-edit-cli -- ports
cargo run -p rp-edit-cli -- probe
cargo run -p rp-edit-cli -- probe --port hw:1,0,0   # rawmidi fallback
```

- If no port is visible in the sequencer, test the rawmidi fallback explicitly and
  note the ALSA card name (`/proc/asound/cards`).
- Check for dropped frames/latency on large preset transfers.

### macOS

- Confirm the interface in Audio MIDI Setup; run `probe` and the GUI.
- Note whether a MIDI permission prompt appears (CoreMIDI).

### Windows

- Confirm the WinMM port name and `probe`.
- Exercise preset download/upload and file save/load (large SysEx path).

### Acceptance

Hardware verification is complete when the checklist passes for at least one RP
model, on the OSes available, with real preset files and (ideally) raw SysEx
captures committed as fixtures.

## Capturing fixtures

- Preset XML: save from the pedal/app and from X-Edit for the same preset; commit
  both under a fixtures directory and add a parse/round-trip test.
- Raw SysEx: **not implemented yet**. The CLI `monitor` prints decoded parameter
  changes/notifications only. A `capture` command that records raw frames should be
  added before broad protocol changes (roadmap phase 1/2).

## CI

`.github/workflows/ci.yml` runs on branch pushes, pull requests and manual
dispatch for ubuntu/macos/windows: ALSA/X11/Wayland/GL packages on Linux,
`gen_ids.py --check`, fmt, clippy `-D warnings`, tests, then a release build of
both binaries. Each OS uploads a `digitech-editor-*` artifact containing
`Digitech_Editor`, `rp-edit-cli`, `README.md`, `COPYING` and `AUTHORS`. It
mirrors the local commands above but has not run on GitHub yet.

`.github/workflows/release.yml` handles `v*` tag pushes (ci.yml deliberately
ignores tags). It fails fast unless the tag equals `[workspace.package] version`
and `Cargo.lock` agrees, reruns fmt/clippy/tests on Linux, then builds the
release archives and publishes them plus `SHA256SUMS.txt` on the GitHub Release
for the tag. The workflow only packages binaries; it still cannot exercise a
real pedal, so a tag `vX.Y.Z` is **not** evidence of hardware support. Manual
re-publication of an existing tag uses its `workflow_dispatch` input.

## Troubleshooting

- **No window:** a graphical session is required (`DISPLAY` or Wayland).
- **No MIDI ports:** check `amidi -l`/Audio MIDI Setup/Device Manager; try
  `--device` with a substring or `hw:X,0,0`.
- **Timeouts in the GUI/CLI:** default request timeout is 3 s; check device mode and
  cable, and use `RUST_LOG=debug` to see sent/received messages.
- **Empty blocks:** if a red “Type N is not in this layout” appears, the device
  reported a type the extracted tables do not contain; record the type and the
  affected block before changing data.
- **Unexpected chain order:** order follows the built-in hardware-path table
  (`signal_stage`). Only RP355/RP1000 move Chorus/FX with its Position parameter;
  other labels fall after Reverb and controller blocks after `OUT`. Compare the
  tile order with the unit's manual path diagram before changing the table.
