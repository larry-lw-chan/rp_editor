# Archived legacy C editor

This directory contains the original GTK3 C implementation of the editor,
archived when the project moved to the Rust/egui workspace in `crates/`. It is
kept for reference and for the data-extraction tooling; it is not built by the
Cargo workspace.

Contents:

- `gdigi.c`, `gdigi.h`, `gdigi_xml.h` — MIDI/SysEx protocol, device tables and
  application entry point.
- `effects.c`, `effects.h` — device, effect and parameter tables. These are
  still the source for `tools/extract_legacy_tables.py` and
  `tools/gen_ids.py`, which read them from this directory.
- `gui.c`, `gui.h`, `gtkknob.c`, `gtkknob.h`, `knob.h`, `knob.png` — GTK3 UI.
- `preset.c`, `preset.h`, `preset_xml.c` — preset XML support.
- `Makefile`, `gdigi.1`, `gdigi.desktop`, `images/` — build, manual page,
  desktop entry and icons.
- `HACKING` — protocol notes and the original SysEx capture example.
- `TODO` — the legacy project's open items.

The archived code is the original `gdigi` project by Tomasz Moń and
contributors (see `../AUTHORS` and `../COPYING` at the repository root).

Build it from this directory if needed (GTK3, ALSA, expat and libxml2 required):

```sh
cd reference
make
./gdigi
```

Do not add new features here; the Rust workspace is the maintained editor.
