# rp-edit-midi architecture

`rp-edit-midi` is the device-communication layer. It opens a MIDI port, sends
DigiTech SysEx frames, waits for replies with deadlines, reassembles incoming
SysEx from the byte stream, and forwards unsolicited parameter changes and
notifications to its caller. It has no GUI, no device tables and no preset
semantics; it works with `rp-edit-proto` messages and raw transport bytes.

The crate is built around one service worker thread per device (plus an extra
rawmidi I/O thread when the Linux fallback is used), so the GUI never blocks on
MIDI I/O and every request has a bounded timeout.

## Position in the workspace

```text
rp-edit-proto (frames/messages/ids)
        │
        ▼
rp-edit-midi
├── rp-edit-app  (DeviceService, Event)
└── rp-edit-cli  (DeviceService, Event, list_ports)
```

`rp-edit-model` is intentionally not a dependency: the MIDI layer moves
parameters, not effect semantics.

## Source map

| File | Responsibility |
| --- | --- |
| [`src/lib.rs`](src/lib.rs) | Re-exports the service and transport API. |
| [`src/transport.rs`](src/transport.rs) | `Transport` trait, `MidiTransport` (midir), Linux `RawMidiTransport`, `list_ports`, mock transport and test log. |
| [`src/service.rs`](src/service.rs) | `DeviceService`, worker command loop, request/reply matching, timeouts, preset download/upload, events, `product_name`. |
| [`tests/service.rs`](tests/service.rs) | Ten behaviour tests using the scripted mock transport. |

## Transport abstraction

[`Transport`](src/transport.rs) is deliberately small:

```rust
pub trait Transport: Send {
    fn send(&mut self, frame: &[u8]) -> Result<(), MidiError>;
    fn try_recv(&mut self) -> Option<Vec<u8>>; // complete SysEx frame
    fn name(&self) -> String;
}
```

The contract is **complete frames**, not arbitrary MIDI packets. Reassembly of
fragmented SysEx, filtering of active sensing (`0xFE`) and discarding bytes
outside `F0…F7` are the transport’s responsibility. This keeps the service free
of MIDI-framing details and makes the mock transport trivial.

### `MidiTransport` (midir)

`MidiTransport::open(filter)`:

1. Creates a `midir` input and enumerates input ports.
2. Chooses the first port whose name case-insensitively contains the filter. If
   there is exactly one input port and no name match, it uses that port. When
   multiple ports exist and the filter is an explicit rawmidi name such as
   `hw:1,0,0`, this lookup fails and `open_default` falls back to the rawmidi
   backend.
3. Connects an input callback that pushes complete byte chunks into an
   `mpsc` channel.
4. Opens an output, using the same index as the selected input (or the first
   output if the index is missing) and connects it.
5. `try_recv` appends all pending chunks to a buffer, finds `F0`, drains
   everything before it, finds `F7`, drains one complete frame, and rejects any
   frame containing active sensing.

Errors are `MidiError::Init`, `NoPorts`, `NoMatchingPort { filter, available }`,
`Connect` and `Send`. `list_ports()` only lists input ports; the CLI uses it for
the `ports` command and the GUI for the connect screen.

### Linux ALSA rawmidi fallback

Some setups expose the pedal on a rawmidi device but not through the ALSA
sequencer. [`linux_rawmidi::RawMidiTransport`](src/transport.rs) mirrors the C
application’s access path:

- `resolve_device_name` accepts `hw:X,Y,Z` directly, otherwise scans ALSA cards
  for a long name containing the filter and returns `hw:<card>,0,0`;
- opens capture and playback `Rawmidi` handles in non-blocking mode;
- spawns a worker named `rp-edit-rawmidi` with an outgoing channel and incoming
  channel;
- the worker polls both directions, writes framing bytes, drains output, reads
  up to 1 KB at a time, and extracts complete SysEx frames with the same
  `F0/F7`/active-sensing rules;
- `Drop` sets a stop flag and joins the worker.

The `Transport` trait keeps both backends interchangeable; `open_default()` tries
`MidiTransport` first and falls back to rawmidi on Linux.

### Mock transport

[`MockTransport`](src/transport.rs) is an in-process device used by the service
tests and headless tools:

```rust
let (transport, log) = MockTransport::scripted(|message, log| {
    // return Vec<Message> replies for each sent message
});
```

`MockLog` records every sent `Message`, tracks the reply header (updated by
`WhoAmI` exchanges), and allows asynchronous injection of messages via
`inject`. The responder receives the message and log and returns any replies; an
empty vector models a silent device and therefore a timeout.

`mock_rp250_identity()` provides the standard RP250 `WhoAmI` reply.

## Service architecture

`DeviceService` is a handle to a worker thread plus an event receiver:

```text
caller (GUI/CLI)
   │ Command::{Request, Send, DownloadPreset, UploadPreset, Shutdown}
   ▼
command mpsc ──► worker thread ──► Transport (real or mock) ──► device
   ▲                  │
   │ reply oneshot    ├── pending queue (deadline + expected MessageId)
   └──────────────────┘
   ◄── event mpsc ── unsolicited ParameterValue / DeviceNotification / Disconnected
```

Public surface (selected):

| Method | Behavior |
| --- | --- |
| `open(port)` | Opens a real transport and starts the service. |
| `with_transport(transport)` | Starts a service on an existing transport (tests/tools). |
| `identity()` | Device ID/family/product plus optional configuration. |
| `port_name()` | Name of the opened transport. |
| `events()` | Receiver for `Event::Parameter`, `Event::Notification`, `Event::Disconnected`. |
| `request(message, expected, timeout)` | Send and wait for a typed reply. |
| `send(message)` | Fire-and-forget send. |
| `read_parameter(id, position)` | Request one parameter and match the `(id, position)` reply. |
| `set_parameter(id, position, value)` | Send a `ParameterValue`. |
| `read_globals()` | Request global parameters. |
| `read_modifier_linkable_list()` | Request expression/LFO-linkable parameters. |
| `preset_names(bank)` | Request a bank’s preset names. |
| `switch_preset(bank, index)` | `MovePreset` into the edit buffer with `load = true`. |
| `store_preset(slot, name)` | `MovePreset` from the edit buffer to a user slot. |
| `download_preset()` | Collect the complete edit buffer. |
| `upload_preset(name, params)` | Send start/parameters/end to the edit buffer. |

`DEFAULT_TIMEOUT` is 3 seconds. `ServiceError` wraps MIDI errors, `Closed`,
`Timeout(&'static str)`, `Nack`, `Unexpected` and protocol errors.

### Startup handshake

`with_transport` spawns the worker, then sends:

1. `WhoAmIRequest { device_id: 0x7F, family_id: 0x7F, product_id: 0x7F }` and
   waits for `ReceiveWhoAmI`. The reply’s IDs are stored in `identity`. A missing
   reply fails `open`.
2. A raw `RequestDeviceConfiguration` and waits for
   `ReceiveDeviceConfiguration`. This request is best-effort: failure leaves
   `identity.configuration = None` and the service still starts.

The worker updates its outgoing frame header whenever it sees a `WhoAmI` reply,
so subsequent messages address the actual device rather than `0x7F`.

### Worker loop

The worker owns the transport and these state machines:

- `pending: Vec<Pending>` — outstanding requests, each with expected
  `MessageId`, optional expected `(id, position)`, deadline and reply sender;
- `backlog: VecDeque<Message>` — replies that arrived before a matching request
  (bounded to 64; oldest dropped);
- `collecting: Option<Collecting>` — active preset download (deadline, name,
  accumulated params, reply sender).

Each iteration:

1. Drain `transport.try_recv()`; decode frames; update the header on `WhoAmI`;
   dispatch each message.
2. Expire pending requests and a stalled download; reply with `Timeout`.
3. Wait on the command channel up to the nearest deadline (clamped to the
   50 ms poll interval).
4. Handle one command: send a message, register a pending request (first trying
   the backlog for an already-arrived reply), start a download, or upload a
   preset.

On `Shutdown`/channel disconnect, all pending/collecting callers get `Closed`
and the event channel gets a final `Disconnected`.

### Reply matching and ordering

`dispatch` follows a strict priority:

1. **Active preset download** — `PresetStart` stores the name, `PresetParameters`
   appends parameters, `PresetEnd` completes the download. Other messages fall
   through.
2. **NACK** — rejects the oldest pending request with `ServiceError::Nack`.
3. **Pending request** — matches by expected `MessageId`; parameter requests also
   require the reply’s id/position to match. The first matching pending entry is
   resolved.
4. **Unsolicited events** — unmatched `ParameterValue` and `DeviceNotification`
   go to the event channel.
5. **Backlog** — other messages (except `Ack`) are queued for a future matching
   request; this handles replies that arrive before the request is registered.

This is how out-of-order replies work: the test mock can answer a request for
parameter 2 with parameter 1 first; parameter 1 becomes a `Parameter` event,
parameter 2 resolves the request.

### Preset download and upload

A download sends `RequestPreset { bank: EDIT_BUFFER, index: 0 }` and sets
`collecting`. The device is expected to reply:

```text
PresetStart { name, ... } → PresetParameters([...]) → PresetEnd
```

The service returns `DownloadedPreset { name, params }`. If `PresetEnd` does not
arrive before the deadline, the reply is `Timeout("RECEIVE_PRESET_END")`.

An upload sends three frames in order:

```text
PresetStart { bank: EDIT_BUFFER, index: 0, name, modified: false, message_count: 2 }
PresetParameters(params)
PresetEnd
```

It returns `Ok(())` after the transport accepts all three writes; it does not
wait for a post-upload ACK. `switch_preset` and `store_preset` are thin
`MovePreset` wrappers.

### Timeouts and closing

`DeviceService::request_matching` waits on the reply channel for `timeout +
500 ms`, while the worker independently enforces the true deadline. This outer
slack prevents a caller from hanging if the worker is briefly descheduled. On
service drop, `Shutdown` is sent and the worker is joined; the worker closes all
pending replies and emits `Disconnected`.

## Threading model

- One `DeviceService` per transport/port.
- The handle is used from the UI/CLI thread; the service worker owns the mutable
  transport. The Linux rawmidi backend adds a second thread for blocking device
  I/O but keeps the same public `Transport` contract.
- All cross-thread communication uses `std::sync::mpsc` channels; there are no
  shared locks and no async runtime.
- `DeviceService` is not cloned by the application; the GUI keeps one optional
  service for the lifetime of a connection.
- `MockLog` is `Arc<Mutex<…>>` because tests inspect it from another thread.

## Testing

[`tests/service.rs`](tests/service.rs) exercises the service entirely through
`MockTransport`:

| Test | Behavior |
| --- | --- |
| `identifies_the_device_during_startup` | Handshake identity and configuration BCD. |
| `reads_and_writes_parameters` | Parameter request/reply and fire-and-forget writes. |
| `forwards_unsolicited_parameter_changes_and_notifications` | Async events. |
| `times_out_when_the_device_is_silent` | Deadline enforcement. |
| `reports_nack_as_a_typed_error` | NACK handling. |
| `downloads_the_edit_buffer` | Start/parameters/end collection. |
| `uploads_a_preset_as_start_parameters_end` | Upload frame order and payload. |
| `handles_out_of_order_replies` | Matching and stray-event behaviour. |
| `reads_preset_names_globals_and_modifier_list` | Bank/global/linkable reads. |
| `switches_and_stores_presets` | `MovePreset` source/destination fields. |

```sh
cargo test -p rp-edit-midi
```

No test talks to real hardware; the hardware checklist in
[`docs/TESTING.md`](../../docs/TESTING.md) covers that path.

## Extension points and limits

- **New transport:** implement `Transport`, returning complete SysEx frames and
  filtering framing bytes; the service needs no changes.
- **New request type:** add a command or use `request`/`send` with the appropriate
  `Message` and expected `MessageId`. Parameter requests that need exact matching
  can use the private `request_matching`.
- **New preset workflow:** add a `Command` and a `Collecting`-style state machine
  if it is a multi-message exchange; a single request/reply can use the generic
  path.
- The service connects one port/device at a time and does not auto-reconnect.
- `upload_preset` returns after the writes are queued, not after an ACK.
- Device configuration is optional; unsupported or older devices simply leave it
  `None`.
- `product_name` is a convenience mapping for diagnostics, not a model lookup;
  the model’s `find_device` is authoritative for layouts.
