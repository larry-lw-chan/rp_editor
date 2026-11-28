# Roadmap / remaining work

Status of this document: planning aid, not a contract. Phases are ordered by risk
and dependency; hardware verification comes first because it can change the data
model and UI.

## Phase 0 — Baseline

- [ ] Commit the current working tree (see PROJECT_STATE §7).
- [ ] Confirm on a clean checkout: `cargo test --workspace`, `cargo clippy --workspace
      --all-targets -- -D warnings`, `cargo run -p rp-edit-app -- --offline`.
- [ ] Run the GitHub Actions workflow once (it has not executed on GitHub yet).

**Done when:** CI is green and a tagged/committed baseline exists.

## Phase 1 — Hardware verification (blocking)

Needs: the physical pedal model, firmware, OS and connection details.

- [ ] Linux: `amidi -l`, `aconnect -l`, `rp-edit-cli ports`, `rp-edit-cli probe`;
      confirm the pedal appears via midir (sequencer) and via rawmidi fallback
      (`--port hw:X,0,0`).
- [ ] Verify `rp-edit-cli dump-xml` produces a preset whose values match the pedal.
- [ ] GUI: every RP1000 block is present (Wah, Amplifier, Equalizer, Compressor,
      Distortion, Noisegate, Chorus/FX, Delay, Reverb, Expression Pedal) and the
      type combos resolve without red “Type N is not in this layout” notes.
- [ ] Live sync both ways: GUI knob → pedal display/LEDs; pedal knob → GUI.
- [ ] On RP355/RP1000, verify the chain order and the Chorus/FX Position
      (Pre Amp/Post Amp) reordering against the pedal's routing diagram.
- [ ] Preset switch, store to user slot, load an X-Edit-saved file, save a file and
      reload it.
- [ ] Record real preset files (X-Edit/pedal) and SysEx captures as fixtures.
- [ ] Repeat the essential checks on macOS and Windows builds.

**Done when:** a checklist of pass/fail exists for at least one RP model per OS
available, and any protocol/table fixes are committed. Capture fixtures before
fixing so regressions can be replayed.

## Phase 2 — Protocol robustness

- [ ] Timeout/retry policy for preset download and upload (currently single attempt).
- [ ] Verify Windows SysEx framing for large preset dumps (single-buffer sends are
      implemented; not tested on hardware).
- [ ] Verify Linux rawmidi fallback (compiles, untested).
- [ ] Handle multi-message preset parameter replies and device NACKs consistently.
- [ ] Device notifications beyond PresetMoved/ModifierGroupChanged (preset renamed,
      index table changed, media card inserted, all globals changed).
- [ ] Media-card banks (GNX4) and artist banks if present on hardware.

## Phase 3 — GNX / GeNetX support

- [ ] Send and write GeNetX section objects (`RECEIVE_OBJECT`, sections 0/1/7/8),
      including the custom-channel duplication done by the C app.
- [ ] Offer GNX3000/GNX4 layouts in the device selector.
- [ ] Parse/write GeNetX in preset XML without dropping it on save.
- [ ] GNX-specific amp/cab/channel UI pages.

## Phase 4 — Expression / LFO / V-switch completeness

- [ ] LFO Min/Max and waveform controls (currently only the assignment combo).
- [ ] V-switch assignment/type/min/max.
- [ ] Refresh assignment options when the device reports a modifier-group change.
- [ ] Validate packed assignment values against the device's linkable list.

## Phase 5 — UX polish

- [ ] Persist the selected chain block per device/page; add reset-per-page.
- [ ] Move blocking device calls off the UI thread (progress indicator while
      downloading presets/names).
- [ ] Dirty-state indicator and a prompt before switching presets.
- [ ] Search/filter effect blocks; keyboard navigation; tooltips on parameters.
- [ ] Small-screen behaviour and DPI scaling; consider a compact one-line mode.
- [ ] Optional: stage labels (Pre Amp / Post Amp) or group hints in the chain.

## Phase 6 — Packaging / release

- [x] Release builds for Linux/macOS/Windows (CI build matrix and artifacts).
- [x] Tag-driven releases: `v*` tag → GitHub Release with per-OS archives and
      `SHA256SUMS.txt` (`release.yml`), tag/version guard included.
- [ ] App icon, `.desktop` file, install locations for the Rust binary.
- [ ] Release notes curation and a CI badge in README.
- [ ] Smoke-test packaged apps on clean machines.

## Phase 7 — Cleanup

- [x] Archive the original C editor under `reference/` and rename crates to `rp-edit-*`.
- [ ] Move the ID source out of the archived C headers (`reference/gdigi.h`/`reference/effects.h`)
      into a TOML/YAML ID registry with the same `ids::lookup` interface.
- [ ] Remove the extractor's dependency on `reference/effects.c` when the committed data
      becomes the source of truth.
- [ ] Add regression fixtures to CI (mock transport replays real captures).

## Known non-goals for the near term

- Supporting non-DigiTech devices.
- Async runtime or web UI.
- Audio processing: this is an editor, not a signal processor.
