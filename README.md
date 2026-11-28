# Digitech_Editor

A cross-platform editor for DigiTech RP guitar processors, written in Rust with
an egui desktop UI and MIDI via midir/ALSA. It provides X-Edit-style preset
editing without requiring Windows or the original vendor software.

The GUI binary is `Digitech_Editor`; the headless developer/diagnostic tool is
`rp-edit-cli`.

## Supported devices

- RP150
- RP155
- RP250
- RP255
- RP355
- RP500
- RP1000

GNX3000/GNX4 tables are present in `data/` but those layouts are not offered by
the app yet.

## Requirements

- Rust stable (the GUI crate uses eframe/egui and needs Rust 1.95+)
- Linux: ALSA headers plus X11/Wayland/GL development packages
- macOS: native CoreMIDI (standard Rust toolchain is enough)
- Windows: native WinMM (standard Rust toolchain is enough)

On Debian/Ubuntu:

```sh
sudo apt-get install build-essential libasound2-dev \
  libx11-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev
```

## Build and run

```sh
cargo test --workspace                 # unit/data/mock tests, no hardware needed
cargo run -p rp-edit-app -- --offline   # preview any RP layout without hardware
cargo run -p rp-edit-app                # auto-detect a DigiTech MIDI port
cargo run -p rp-edit-app -- --device hw:1,0,0
cargo run -p rp-edit-cli -- probe       # headless diagnostics
cargo run -p rp-edit-cli -- --help
```

CI builds release binaries for Linux, macOS and Windows and uploads one artifact
per OS from the `CI` workflow. Each artifact contains `Digitech_Editor`,
`rp-edit-cli`, `README.md`, `COPYING` and `AUTHORS`.

On Linux the GUI sets `DISABLE_LSFGVK=1` for its own process before creating the
wgpu/Vulkan instance. Some `lsfg-vk` builds fail to export the loader entry point
and print `Failed to find 'vkGetInstanceProcAddr'`; the variable makes the loader
skip that layer without affecting other applications. Set `DISABLE_LSFGVK=0` to
opt back in.

The workspace crates are `rp-edit-proto` (SysEx framing, packing and messages),
`rp-edit-model` (device/effect/parameter tables and preset XML), `rp-edit-midi`
(transports and device service), `rp-edit-app` (egui GUI) and `rp-edit-cli`
(headless tools).

## Downloading a release

Pushing a version tag (`git tag v0.2.0 && git push origin v0.2.0`) makes the
`Release` workflow build and publish the binaries for download from that tag's
GitHub Release:

| Platform | Archive |
| --- | --- |
| Linux x86_64 | `digitech-editor-<version>-linux-x86_64.tar.gz` |
| macOS (Intel + Apple Silicon) | `digitech-editor-<version>-macos-universal.tar.gz` |
| Windows x86_64 | `digitech-editor-<version>-windows-x86_64.zip` |

Every archive contains `Digitech_Editor`, `rp-edit-cli`, `README.md`, `COPYING`
and `AUTHORS`; checksums are published alongside them as `SHA256SUMS.txt`. The
tag must match `[workspace.package] version` in `Cargo.toml`, otherwise the
release fails before anything is built — bump the version, run `cargo build` so
`Cargo.lock` follows, commit, then tag. Re-publishing an existing tag is
possible from the `Release` workflow's `workflow_dispatch` input.

## Interface

The signal chain is laid out in a signal block style: a single horizontal row of
effect tiles at the top, each showing the block name, selected effect model and a
bypass LED. Tiles shrink as the chain grows so every RP layout fits the default
window without sideways scrolling; only very narrow windows scroll. Click a tile
to edit that block's parameters in the panel below; click its LED to enable/bypass
it. The tiles follow each unit's fixed hardware signal path; changing the
Chorus/FX **Position** parameter to Pre Amp or Post Amp moves that block before
or after the amplifier. Controller-only blocks (expression/LFO assignment, Tone
Library, Global Settings) are grouped after OUT. The device picker lists the RP
models in ascending order with RP1000 last.

Expression-pedal assignment and Min/Max controls are supported; the assignment
list is read from the device, with the static modifier table used in offline
previews. Block editors also expose a collapsed **Hidden parameters** section
for protocol controls at the block's signal position that the selected model
table omits (for example amp and EQ Presence).

## Documentation

- [docs/README.md](docs/README.md) — documentation index, including per-crate
  `Architecture.md` notes
- [docs/PROJECT_STATE.md](docs/PROJECT_STATE.md) — resume here: status, build/run,
  limitations, next steps
- [docs/UI_GUIDE.md](docs/UI_GUIDE.md) — interface and signal-chain behaviour
- [docs/ROADMAP.md](docs/ROADMAP.md) — remaining work (hardware verification first)
- [docs/DECISIONS.md](docs/DECISIONS.md) — architecture decisions and trade-offs
- [docs/TESTING.md](docs/TESTING.md) — test inventory, hardware checklist, fixtures
- [docs/SESSION_LOG.md](docs/SESSION_LOG.md) — chronological implementation log
- [docs/PORTING.md](docs/PORTING.md) — crate map, data pipeline, protocol notes

## Legacy C editor

The original GTK3 C application is archived under [reference/](reference/README.md). It is
kept for reference and because the ID/data extraction tools read its headers and
tables; it is not built by the Cargo workspace. The archived code is the original
C editor by Tomasz Moń and contributors; authorship and license notices are
preserved in [AUTHORS](AUTHORS) and [COPYING](COPYING).

The Rust editor is currently usable offline and mock-tested; hardware
verification is the next milestone.
