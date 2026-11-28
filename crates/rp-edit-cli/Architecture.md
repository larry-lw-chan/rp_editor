# rp-edit-cli architecture

`rp-edit-cli` is the headless companion to the GUI. It exposes the MIDI service
and device model as small command-line tools for diagnostics, preset dumping and
parameter poking. It has no window, no theme and no widget code; every command is
a direct composition of `rp-edit-midi`, `rp-edit-model` and `rp-edit-proto`.

The binary is `rp-edit-cli` and is intended for developers, CI smoke tests and
hardware verification.

## Position in the workspace

```text
rp-edit-proto ──► rp-edit-midi ──┐
        │                        ├──► rp-edit-cli
        └────────► rp-edit-model ┘
```

- `rp-edit-midi` owns port opening, request/reply matching, timeouts and events.
- `rp-edit-model` provides device lookup, parameter labels and XML writing.
- `rp-edit-proto` supplies `Param`, `ids` and message IDs.

## Source map

The crate is a single binary at [`src/main.rs`](src/main.rs). There are no helper
modules and no unit tests; the reusable behavior lives in the libraries.

| Section | Responsibility |
| --- | --- |
| `main` | Parse global options/command and dispatch. |
| `usage` | Print command help. |
| `print_identity` | Format a `probe` result. |
| `dump_xml` / `preset_from_download` | Download the edit buffer and serialise it. |
| `monitor` | Print live parameter changes and notifications for a duration. |
| `parse_id_and_position` / `parse_id` | Accept numeric IDs or symbolic names. |

## Command-line grammar

```text
rp-edit-cli [--port <port>] <command> [arguments]
```

Global options:

- `-h`, `--help` — print usage and exit 0.
- `-d <port>`, `--device <port>`, `--port <port>` — choose a MIDI port (name
  substring or ALSA rawmidi name).
- `--port=<port>` — same, equals form.

`--port` is the only global option; it may appear before or after the command.
The first recognized command word is stored; non-option arguments after it are
command arguments. An unknown argument before a command is a hard error; after a
command it is passed through to the command parser.

Commands:

| Command | Arguments | What it does |
| --- | --- | --- |
| `ports` | none | List MIDI input port names. |
| `probe` | none | Open the device, perform the identity/configuration handshake and print details. |
| `dump-xml` | `[file]` | Download the edit buffer, build a `Preset`, write XML to `file` or stdout. |
| `monitor` | `[seconds]` | Open the device and print live parameter/notification events for N seconds (default 10). |
| `set-param` | `<id\|NAME> <position> <value>` | Send one parameter write. |
| `get-param` | `<id\|NAME> <position>` | Read one parameter and print raw + formatted value. |

If no command is given, usage is printed. `--help`/`-h` wins before a device is
opened, so it works without hardware.

### Parameter identifiers

`parse_id` first tries to parse the string as a decimal `u16`. If that fails it
looks the name up in `rp_edit_proto::ids::lookup` (the generated C-name registry,
for example `AMP_GAIN`) and rejects values that do not fit a parameter ID.
Position is always parsed as a decimal `u8`. This means both of these work:

```sh
rp-edit-cli get-param 2497 8
rp-edit-cli get-param AMP_GAIN 8
```

## Command details

### `ports`

Calls `rp_edit_midi::list_ports()` and prints one name per line. It does not open
a device or start the service.

```sh
cargo run -p rp-edit-cli -- ports
```

### `probe`

```sh
cargo run -p rp-edit-cli -- probe
cargo run -p rp-edit-cli -- --port hw:1,0,0 probe
```

`DeviceService::open(port)` performs the startup handshake. `print_identity`
then prints:

- the transport name;
- device ID, family, product and the `product_name` mapping;
- when the optional configuration reply arrived: OS major/minor, CPU major/minor
  and protocol version;
- active bank/preset and media-card flag;
- the matching model layout and page count, or “none”.

This is the primary “is the pedal visible and speaking?” diagnostic.

### `dump-xml`

```sh
cargo run -p rp-edit-cli -- dump-xml /tmp/preset.rp250p
cargo run -p rp-edit-cli -- dump-xml            # stdout
```

Flow:

1. Open the service and read its identity.
2. Load `Model::load_builtin()`.
3. Find the exact `(family_id, product_id)` layout. If the model is unknown, fall
   back to the first RP layout so a dump is still possible.
4. `download_preset()` collects `PresetStart`/`PresetParameters`/`PresetEnd` from
   the edit buffer.
5. Convert `Param` records to `PresetParam`, sort by `(position, id)`, and use
   the device name if the preset name is empty.
6. `write_preset_xml` uses the device root element and parameter metadata.
7. Write to the path (status on stderr) or stdout.

The result is the same X-Edit-compatible schema the GUI uses.

### `monitor`

```sh
cargo run -p rp-edit-cli -- monitor 30
```

After opening the service, `monitor` loads the model (best effort) and prints any
`Event::Parameter` or `Event::Notification` received before the deadline.
For parameters it resolves the position name, parameter label and formatted
value through `ParamIndex`, printing:

```text
Amp A: Gain = 50 (id 2497 position 8)
```

It uses a 200 ms `recv_timeout` so the loop wakes regularly to check the deadline
and exit. A `Disconnected` event or a disconnected channel stops early.
Notifications are printed with their `Debug` representation.

### `get-param` / `set-param`

```sh
rp-edit-cli get-param AMP_GAIN 8
rp-edit-cli set-param AMP_GAIN 8 50
```

- `get-param` calls `read_parameter(id, position)` and, when the model loads,
  formats the value with `ParamIndex::format_value`. It prints
  `id position = raw (formatted)`.
- `set-param` parses a `u32`, calls `set_parameter`, and prints `sent …`. It does
  not wait for an ACK; the service sends fire-and-forget.

These commands are useful for verifying parameter IDs and display ranges without
the GUI.

## Error and output conventions

`main` returns `anyhow::Result<()>`. Library errors are wrapped with context
(`reading id …`, `downloading preset`, `writing path`), so a failed command
exits non-zero with a readable chain. Successful textual output goes to stdout;
diagnostics such as “wrote …” and monitor progress go to stderr. `env_logger`
honours `RUST_LOG`, so the MIDI service’s warnings (malformed frames, send
failures) can be enabled without changing code.

## Threading and data flow

The CLI is single-threaded from its own perspective. `DeviceService` owns the
MIDI worker; `get-param`/`probe`/`dump-xml` are synchronous request/reply calls,
`set-param`/`switch_preset`-style calls are queued sends, and `monitor` polls the
event receiver. The CLI exits when `DeviceService` is dropped, which sends
`Shutdown` and joins the worker.

## Dependencies

| Dependency | Use |
| --- | --- |
| `rp-edit-midi` | `DeviceService`, `Event`, `list_ports`, `product_name`. |
| `rp-edit-model` | `Model`, `Preset`, `PresetParam`, `write_preset_xml`, `ParamKey`. |
| `rp-edit-proto` | `Param`, generated `ids`, message constants. |
| `anyhow` | Error context and `Result`. |
| `env_logger` / `log` | `RUST_LOG` diagnostics. |

There are no GUI, filesystem-dialog or platform-specific dependencies.

## Testing and verification

The crate has no unit tests of its own. It is covered by:

- the project’s `cargo build --workspace` / `cargo test --workspace`;
- a `--help` smoke run in the verification checklist;
- the hardware checklist in [`docs/TESTING.md`](../../docs/TESTING.md) for
  `ports`, `probe`, `dump-xml`, `get-param` and `set-param`.

The reusable logic behind the commands is tested in `rp-edit-midi` (mock service
tests) and `rp-edit-model` (data/XML tests).

## Extension points

To add a command:

1. Add the command word to the parser’s recognized set.
2. Add a `Some("name")` arm in `main` that parses its `rest` arguments.
3. Use `DeviceService` methods where possible; add a new service method if the
   exchange is reusable.
4. Use `Model::load_builtin()` only for labels/formatting, or `write_preset_xml`
   for serialisation.
5. Document it in `usage`, the README, and the hardware checklist if it talks to
   hardware.

Limits:

- One device/port per process; no reconnect loop.
- `dump-xml` writes XML but `rp-edit-cli` has no XML import command (the GUI does).
- `monitor` has no ID/label filter and prints raw `Debug` notifications.
- The CLI does not expose preset store/switch commands; those are GUI features
  and are available through the service API if needed later.
