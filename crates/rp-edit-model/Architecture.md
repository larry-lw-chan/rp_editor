# rp-edit-model architecture

`rp-edit-model` turns the declarative DigiTech device/effect/parameter tables
into a typed, validated, immutable model. It also owns X-Edit-compatible preset
XML import/export. It does not open MIDI ports or draw UI; both the GUI and CLI
consume the same model.

The crate embeds the extracted TOML tables at compile time, so no external data
files are needed at runtime.

## Position in the workspace

```text
rp-edit-proto
     │ ids, ParamKey constants
     ▼
rp-edit-model  ──────────────► rp-edit-app
     │                         (device picker, signal chain,
     │                          block editor, presets)
     └───────────────────────► rp-edit-cli
                               (labels, value formatting, XML dump)
```

`rp-edit-midi` deliberately does **not** depend on the model: it moves protocol
messages, not device semantics.

## Data pipeline

```text
reference/gdigi.h, reference/effects.h ──► tools/gen_ids.py ──► rp-edit-proto/src/ids.rs
reference/effects.c ─────────► tools/extract_legacy_tables.py ──► data/*.toml
                                                                    │
                                          include_str! at compile time
                                                                    ▼
                                       raw.rs (serde shapes)
                                                                    │
                                                                    ▼
                                       model.rs (typed + validated)
                                                                    │
                                                    ┌───────────────┴───────────────┐
                                                    ▼                               ▼
                                             Model + ParamIndex                 preset.rs XML
```

The archived C editor is the source of the tables. The extractor writes readable
TOML with C identifiers preserved as strings or numbers; the Rust loader resolves
those names through `rp_edit_proto::ids`, so a missing symbol is a load error,
not a silent zero.

## Embedded data files

| File | Size | Contents |
| --- | ---: | --- |
| [`data/values.toml`](../../data/values.toml) | 8 KB | 80 value specifications (`ValueSpec`): range, display mode, labels, offset, step, decimals, suffix, extra range. |
| [`data/params.toml`](../../data/params.toml) | 56 KB | 137 named parameter lists, 476 `ParameterDef` entries (label, ID, position, value-spec name). |
| [`data/effects.toml`](../../data/effects.toml) | 99 KB | 72 effect groups (926 types), 57 slot lists (84 slot entries), 10 effect lists, 9 pages, 3 banks, 9 devices. |
| [`data/modifiers.toml`](../../data/modifiers.toml) | 25 KB | 226 expression-pedal/LFO linkable parameters and their display names. |
| [`data/xml.toml`](../../data/xml.toml) | 68 KB | 268 preset-XML parameter records (XML name, value spec, label groups). |
| [`data/positions.toml`](../../data/positions.toml) | 1 KB | 30 signal-position numbers to human-readable names (`Amp A`, `Delay`, …). |

The nine devices are the seven RP models (RP150, RP155, RP250, RP255, RP355,
RP500, RP1000) plus GNX4 and GNX3000. The GUI only offers the RP family; GNX
tables are present for preset parsing and future work.

## Source map

| File | Responsibility |
| --- | --- |
| [`src/lib.rs`](src/lib.rs) | Embeds `data/*.toml` via `include_str!`, re-exports the public model, preset and value types. |
| [`src/raw.rs`](src/raw.rs) | One-to-one `serde` shapes for the TOML files: `Sym`, `RawValueSpec`, `RawParam`, `RawGroup`, `RawSlot`, `RawEffectList`, `RawPage`, `RawBank`, `RawDevice`, `RawModifier`, `RawXmlSetting`, `RawPositionsFile`. |
| [`src/value.rs`](src/value.rs) | `ValueSpec`, `Display`, raw-to-display formatting, label lookup, extra-range walking. |
| [`src/model.rs`](src/model.rs) | Typed model (`Device`, `Page`, `EffectList`, `EffectSlot`, `EffectType`, `ParameterDef`, `ParamIndex`, …), loading/validation, metadata merging, device lookup helpers. |
| [`src/preset.rs`](src/preset.rs) | `Preset`, `PresetParam`, `Genetx`, `read_preset_xml`, `write_preset_xml`. |
| [`tests/model_data.rs`](tests/model_data.rs) | Data completeness, ID resolution, index merging and warning checks. |
| [`tests/preset_xml.rs`](tests/preset_xml.rs) | XML parse/write round-trip, duplicate suppression, GeNetX parsing, malformed input. |

## Typed model hierarchy

```text
Model
├── devices: Vec<Device>
│   └── Device { name, family_id, product_id, pages, banks }
│       ├── Page { name, lists, rows }
│       │   └── EffectList { label, slots }
│       │       └── EffectSlot { label, on_off, type_id, position, types }
│       │           └── EffectType { type_id, label, settings }
│       │               └── ParameterDef { id, position, label, values }
│       ├── Bank { name, bank }
│       └── helpers: preset_root(), preset_extension(), is_rp()
├── values: BTreeMap<String, Arc<ValueSpec>>
├── params: BTreeMap<String, Arc<Vec<ParameterDef>>>
├── groups / slots / lists / pages / banks (named shared tables)
├── modifiers: Vec<Modifier>
├── xml_settings: Vec<XmlSetting>
├── index: ParamIndex
└── warnings: Vec<String>
```

`EffectType::settings` is an `Arc<Vec<ParameterDef>>`, shared by every effect
model that uses the same parameter set. `EffectList::slots` is likewise an `Arc`.
This keeps the 926 effect types and 84 slot definitions cheap to clone and share.

`ParamKey { position: u8, id: u16 }` is the key used everywhere a concrete
parameter value is stored. A `ValueSpec` can be shared by many parameters.

## Loading phases

`Model::from_sources` parses and builds in dependency order:

1. **TOML parse** — each file into its `Raw*` shape. Parse failures become
   `ModelError::Toml`.
2. **Values** — build `ValueSpec`s, including recursive `extra` ranges. Detect
   invalid `min > max`, circular `extra` references and missing value names.
   Warn about label lists that do not cover the range.
3. **Parameter lists** — resolve each `id` and `position` symbol through
   `ids::lookup`, attach the value spec, and build `ParameterDef`s. A missing
   value spec produces a warning and a plain `ValueSpec`.
4. **Groups** — resolve each effect type’s optional `settings` list name.
5. **Slots** — resolve `group`, `on_off`, `type` and `position`; store shared
   type and slot vectors.
6. **Lists** — resolve each list’s `slots` table.
7. **Pages** — resolve each page’s `lists` table.
8. **Banks** — resolve bank numbers.
9. **Devices** — resolve pages/banks and validate that the page list is not
   empty.
10. **Modifiers and XML metadata** — resolve value specs and label groups.
11. **Positions** — resolve `positions.toml` keys to numbers.
12. **Index** — merge parameter definitions, XML records and modifier records by
    `(position, id)` into `ParamIndex`.
13. **Model** — return the immutable model plus non-fatal `warnings`.

`Model::load_builtin()` is the convenience wrapper over the six embedded files.
`Model::find_device(family_id, product_id)`, `device_by_name` and `rp_devices`
are the normal lookup entry points.

### Validation and warnings

`ModelError` distinguishes malformed TOML, unknown IDs, out-of-range values,
unknown references, inverted ranges, circular extra ranges, empty tables and XML
errors. Non-fatal issues (a missing value spec, a label-count mismatch, conflicting
labels for the same parameter key) are collected in `Model::warnings` rather
than failing the load. The data tests assert that no warning contains
`"unknown"`, so unresolved references cannot silently enter the model.

## `ParamIndex`: one merged record per parameter

The C implementation keeps parameter metadata in three places: effect settings,
preset-XML settings, and the modifier/LFO list. `ParamIndex` merges them:

```rust
ParamMeta {
    key: ParamKey,
    label: String,              // GUI label from effect settings
    values: Option<Arc<ValueSpec>>,
    xml_label: Option<String>,  // X-Edit name, e.g. "Amp A Gain"
    xml_labels: Vec<(i64, String)>, // label-valued XML parameters
    modifier_label: Option<String>,
}
```

Merge order is parameter lists → XML settings → modifiers. Existing fields are
not overwritten when a later source has less information; missing fields are
filled in. `ParamIndex::get(id, position)` is the lookup used by the GUI, CLI and
hidden-parameter discovery.

Two formatting methods preserve the two different display conventions:

- `format_value` — GUI display: uses the value spec’s `display`, `decimal`,
  `offset`, `step` and suffix (space before suffix).
- `format_xml` — X-Edit XML: prefers `xml_labels`, falls back to the value spec,
  uses two decimal places when the spec is decimal, and no space before suffix.

`position_name(u8)` exposes the `positions.toml` labels.

## `ValueSpec` semantics

A `ValueSpec` describes a raw integer range and how to render it:

```rust
ValueSpec {
    min: f64, max: f64,
    display: Display,          // Plain, Label, PackedPosId, None
    labels: Vec<String>,       // indexed by value - min
    offset: f64, step: f64,
    decimals: Option<u8>, suffix: Option<String>,
    extra: Option<Arc<ValueSpec>>,
}
```

Key rules:

- `Display::Plain` prints `(value + offset) * step`, optionally with decimals and
  a suffix.
- `Display::Label` indexes `labels[value - min]`; if the label list is missing,
  the XML label table or the raw number is used.
- `Display::PackedPosId` is for assignment selectors: the value is a packed
  `(position << 16) | id`.
- `Display::None` prints nothing.
- `effective(value)` follows the `extra` chain when the value is outside the
  primary range; formatting always uses the effective spec.
- `format_display` adds a space before the suffix, `format_xml` does not, matching
  the legacy GUI/XML writers.

## Preset XML

[`src/preset.rs`](src/preset.rs) reads and writes the X-Edit schema:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<RP250Preset SchemaVersion="1.2"
             xmlns="http://www.digitech.com/xml/preset">
  <Name>Test Preset</Name>
  <Params>
    <Param>
      <ID>2497</ID><Position>8</Position><Value>50</Value>
      <Name>Amp A Gain</Name><Text>50</Text>
    </Param>
  </Params>
</RP250Preset>
```

### Reading

`read_preset_xml` is a streaming `quick-xml` parser with a tag stack. It records:

- the root-level `<Name>` (not GeNetX names);
- each `<Param>`’s `ID`, `Position`, `Value`;
- `<GenetxModel>` records (`Version`, `Type`, `Channel`, `Name`, `Data`) under
  `Preset::genetxs`.

It rejects unterminated documents and invalid numeric fields with
`ModelError::Xml`. Unknown elements are ignored. GNX GeNetX data is parsed into
strings but not interpreted.

### Writing

`write_preset_xml(preset, device, index)`:

- chooses the device-specific root element (`RP250Preset`, `RP1000Preset`, …)
  with `SchemaVersion="1.2"` and the DigiTech namespace;
- writes `<Name>`, then `<Params>`;
- skips only consecutive duplicate `(id, position)` entries, mirroring
  `preset_xml.c`;
- writes `Name`/`Text` when `ParamIndex::format_xml` knows the parameter, and
  omits them for unknown parameters;
- does not write GeNetX sections yet.

The output is intended to be parseable by the C editor and X-Edit, not
byte-identical to their output.

## Device-specific helpers

`Device::preset_root()` and `preset_extension()` map product IDs to the X-Edit
root element and file extension (`RP250Preset` / `rp250p`, etc.). `is_rp()` is
true for family `0x5E`; `Model::rp_devices()` filters to that family. GNX4 and
GNX3000 are loaded but intentionally not offered by the GUI.

## Threading and mutability

The model is built once and then shared immutably. Internal collections use
`Arc` for shared lists and `HashMap` for the merged index. There is no interior
mutability, no global state and no I/O in the model; file reading and MIDI
belong to the caller.

## Testing

| Suite | Count | Coverage |
| --- | --- | --- |
| Value unit tests (`value.rs`) | 4 | label indexing, offset/step/suffix differences, extra ranges, none/posid display. |
| Model data tests (`tests/model_data.rs`) | 6 | all devices/pages/slots load, RP250 identity, metadata merge, modifier/XML index sharing, every parameter resolves, warnings actionable. |
| Preset XML tests (`tests/preset_xml.rs`) | 6 | C-style fixture parse, write→parse round-trip, duplicate suppression, unknown parameters, GeNetX parse, malformed input. |

```sh
cargo test -p rp-edit-model
```

## Extension points and limits

- **Add a device/effect/parameter:** change the archived data (or the extractor),
  regenerate `data/*.toml`, and run the model tests. The loader validates
  references at startup.
- **Add preset metadata:** extend `xml.toml`/`modifiers.toml`; the merged
  `ParamIndex` picks it up automatically.
- **Add a value format:** extend `Display` and `ValueSpec`, then add tests for
  both GUI and XML rendering.
- **GNX GeNetX writing** is intentionally not implemented; only parsing exists.
- The XML writer only removes consecutive duplicates; it does not canonicalize
  arbitrary parameter order or unknown parameter names.
- The model does not enforce device-specific parameter support beyond the tables;
  a parameter present in `params.toml` can be referenced by a device whose
  hardware may ignore it. The GUI’s hidden-parameter section relies on this.
