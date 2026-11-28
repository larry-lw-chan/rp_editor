//! MIDI transports: a real `midir` backend and an in-process mock used by the
//! service tests and by headless tools.

use midir::{MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
use rp_edit_proto::{frame, ids, Header, Message};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use thiserror::Error;

/// Name filter used when the caller does not specify a port.
pub const DEVICE_NAME_FILTER: &str = "DigiTech";

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const ACTIVE_SENSING: u8 = 0xFE;

#[derive(Debug, Error)]
pub enum MidiError {
    #[error("MIDI initialisation failed: {0}")]
    Init(String),
    #[error("no MIDI ports found; connect the pedal and check `amidi -l` (Linux) or Audio MIDI Setup (macOS)")]
    NoPorts,
    #[error("no MIDI port matching {filter:?}; available ports: {available:?}")]
    NoMatchingPort {
        filter: String,
        available: Vec<String>,
    },
    #[error("MIDI connection failed: {0}")]
    Connect(String),
    #[error("MIDI send failed: {0}")]
    Send(String),
}

/// Byte-level transport used by [`crate::service::DeviceService`].
///
/// Implementations exchange complete SysEx frames. Fragmentation of SysEx
/// messages across MIDI reads is handled inside each implementation.
pub trait Transport: Send {
    fn send(&mut self, frame: &[u8]) -> Result<(), MidiError>;
    /// Return the next complete SysEx frame, if one is available.
    fn try_recv(&mut self) -> Option<Vec<u8>>;
    fn name(&self) -> String;
}

/// Names of all MIDI input ports, for diagnostics and port pickers.
pub fn list_ports() -> Result<Vec<String>, MidiError> {
    let input =
        MidiInput::new("editor ports").map_err(|error| MidiError::Init(error.to_string()))?;
    Ok(input
        .ports()
        .iter()
        .filter_map(|port| input.port_name(port).ok())
        .collect())
}

/// `midir`-backed transport. On Linux this uses the ALSA sequencer, on macOS
/// CoreMIDI and on Windows WinMM.
pub struct MidiTransport {
    name: String,
    output: MidiOutputConnection,
    _input: MidiInputConnection<()>,
    raw: Receiver<Vec<u8>>,
    buffer: Vec<u8>,
}

impl MidiTransport {
    /// Open the first port whose name contains `filter` (default: "DigiTech").
    /// A single available port is used as a fallback so explicit `--port`
    /// strings such as `hw:1,0,0` keep working.
    pub fn open(filter: Option<&str>) -> Result<Self, MidiError> {
        let filter = filter.unwrap_or(DEVICE_NAME_FILTER);
        let input = MidiInput::new("editor input").map_err(|e| MidiError::Init(e.to_string()))?;
        let in_ports = input.ports();
        if in_ports.is_empty() {
            return Err(MidiError::NoPorts);
        }
        let names: Vec<String> = in_ports
            .iter()
            .map(|port| input.port_name(port).unwrap_or_default())
            .collect();
        let wanted = filter.to_lowercase();
        let index = names
            .iter()
            .position(|name| name.to_lowercase().contains(&wanted))
            .or(if names.len() == 1 { Some(0) } else { None })
            .ok_or_else(|| MidiError::NoMatchingPort {
                filter: filter.to_string(),
                available: names.clone(),
            })?;

        let (sender, receiver) = mpsc::channel();
        let connection = input
            .connect(
                &in_ports[index],
                "rp-edit-in",
                move |_stamp, message, _| {
                    let _ = sender.send(message.to_vec());
                },
                (),
            )
            .map_err(|error| MidiError::Connect(error.to_string()))?;

        let output =
            MidiOutput::new("editor output").map_err(|e| MidiError::Init(e.to_string()))?;
        let out_ports = output.ports();
        if out_ports.is_empty() {
            return Err(MidiError::NoPorts);
        }
        let out_port = out_ports.get(index).unwrap_or(&out_ports[0]);
        let output = output
            .connect(out_port, "rp-edit-out")
            .map_err(|error| MidiError::Connect(error.to_string()))?;

        Ok(Self {
            name: names[index].clone(),
            output,
            _input: connection,
            raw: receiver,
            buffer: Vec::new(),
        })
    }
}

impl Transport for MidiTransport {
    fn send(&mut self, frame: &[u8]) -> Result<(), MidiError> {
        self.output
            .send(frame)
            .map_err(|error| MidiError::Send(error.to_string()))
    }

    fn try_recv(&mut self) -> Option<Vec<u8>> {
        while let Ok(bytes) = self.raw.try_recv() {
            self.buffer.extend(bytes);
        }

        loop {
            // Drop anything before a SysEx start byte, including 0xFE active sensing.
            let start = self.buffer.iter().position(|byte| *byte == SYSEX_START)?;
            if start > 0 {
                self.buffer.drain(..start);
            }
            let end = self.buffer.iter().position(|byte| *byte == SYSEX_END)?;
            let frame: Vec<u8> = self.buffer.drain(..=end).collect();
            if frame.contains(&ACTIVE_SENSING) {
                continue;
            }
            return Some(frame);
        }
    }

    fn name(&self) -> String {
        self.name.clone()
    }
}

/// Shared record of what a mock device received and the header to reply with.
#[derive(Default)]
pub struct MockLog {
    sent: Mutex<Vec<Message>>,
    header: Mutex<Option<Header>>,
    incoming: Mutex<Option<Sender<Vec<u8>>>>,
}

impl MockLog {
    /// Messages received by the mock device, in order.
    pub fn sent(&self) -> Vec<Message> {
        self.sent.lock().expect("mock log").clone()
    }

    pub fn set_header(&self, header: Header) {
        *self.header.lock().expect("mock header") = Some(header);
    }

    /// Inject a message from the mock device at any time.
    pub fn inject(&self, message: Message) {
        let header = self.header.lock().expect("mock header").unwrap_or(Header {
            device_id: 0x7F,
            family_id: 0x7F,
            product_id: 0x7F,
        });
        if let Some(sender) = self.incoming.lock().expect("mock incoming").as_ref() {
            let _ = sender.send(message.to_frame(header));
        }
    }
}

/// A transport plus the log/recorder used by tests.
pub type MockPair = (Box<dyn Transport>, Arc<MockLog>);

/// Scripted reply generator used by [`MockTransport`].
pub type MockResponder = Box<dyn Fn(&Message, &MockLog) -> Vec<Message> + Send>;

/// In-process transport. `responder` is called for every message the service
/// sends and returns the replies to feed back (possibly none, for timeouts).
pub struct MockTransport {
    name: String,
    log: Arc<MockLog>,
    incoming: Receiver<Vec<u8>>,
    incoming_tx: Sender<Vec<u8>>,
    responder: MockResponder,
}

impl MockTransport {
    pub fn scripted(
        responder: impl Fn(&Message, &MockLog) -> Vec<Message> + Send + 'static,
    ) -> MockPair {
        let log = Arc::new(MockLog::default());
        let (incoming_tx, incoming) = mpsc::channel();
        *log.incoming.lock().expect("mock incoming") = Some(incoming_tx.clone());
        let transport = Box::new(Self {
            name: "mock".to_string(),
            log: log.clone(),
            incoming,
            incoming_tx,
            responder: Box::new(responder),
        });
        (transport, log)
    }
}

impl Transport for MockTransport {
    fn send(&mut self, bytes: &[u8]) -> Result<(), MidiError> {
        let frame = frame::decode(bytes).map_err(|error| MidiError::Send(error.to_string()))?;
        let message = Message::from_frame(frame);
        self.log
            .sent
            .lock()
            .expect("mock log")
            .push(message.clone());

        // Replies are encoded with the device's own header.
        if let Message::WhoAmI {
            device_id,
            family_id,
            product_id,
            ..
        } = message
        {
            self.log.set_header(Header {
                device_id,
                family_id,
                product_id,
            });
        }

        for reply in (self.responder)(&message, &self.log) {
            if let Message::WhoAmI {
                device_id,
                family_id,
                product_id,
                ..
            } = reply
            {
                self.log.set_header(Header {
                    device_id,
                    family_id,
                    product_id,
                });
            }
            let header = self
                .log
                .header
                .lock()
                .expect("mock header")
                .unwrap_or(Header {
                    device_id: 0x7F,
                    family_id: 0x7F,
                    product_id: 0x7F,
                });
            let _ = self.incoming_tx.send(reply.to_frame(header));
        }
        Ok(())
    }

    fn try_recv(&mut self) -> Option<Vec<u8>> {
        self.incoming.try_recv().ok()
    }

    fn name(&self) -> String {
        self.name.clone()
    }
}

/// Build the who-am-I reply a real device would send for the RP250.
pub fn mock_rp250_identity() -> Message {
    Message::WhoAmI {
        device_id: 0x00,
        family_id: 0x5E,
        product_id: ids::RP250 as u8,
        protocol: vec![2],
    }
}

/// Open a transport for a device: `midir` first, then (on Linux) ALSA rawmidi.
///
/// The C application opened `hw:X,0,0` directly through rawmidi. If the ALSA
/// sequencer does not expose the pedal as a MIDI port, the rawmidi backend
/// below provides the same access path under the same [`Transport`] trait.
pub fn open_default(filter: Option<&str>) -> Result<Box<dyn Transport>, MidiError> {
    let midir_error = match MidiTransport::open(filter) {
        Ok(transport) => return Ok(Box::new(transport)),
        Err(error) => error,
    };

    #[cfg(target_os = "linux")]
    {
        if let Ok(transport) = linux_rawmidi::RawMidiTransport::open(filter) {
            return Ok(Box::new(transport));
        }
    }

    Err(midir_error)
}

#[cfg(target_os = "linux")]
pub mod linux_rawmidi {
    //! ALSA rawmidi backend, mirroring the device access used by the C app.

    use super::{MidiError, Transport, ACTIVE_SENSING, DEVICE_NAME_FILTER, SYSEX_END, SYSEX_START};
    use alsa::rawmidi::Rawmidi;
    use alsa::Direction;
    use std::io::{Read, Write};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::sync::Arc;
    use std::thread::{self, JoinHandle};
    use std::time::Duration;

    pub struct RawMidiTransport {
        name: String,
        outgoing: Sender<Vec<u8>>,
        incoming: Receiver<Vec<u8>>,
        stop: Arc<AtomicBool>,
        worker: Option<JoinHandle<()>>,
    }

    impl RawMidiTransport {
        pub fn open(filter: Option<&str>) -> Result<Self, MidiError> {
            let name = resolve_device_name(filter)?;
            let input = Rawmidi::new(&name, Direction::Capture, true)
                .map_err(|error| MidiError::Connect(format!("{name}: {error}")))?;
            let output = Rawmidi::new(&name, Direction::Playback, true)
                .map_err(|error| MidiError::Connect(format!("{name}: {error}")))?;

            let (outgoing_tx, outgoing_rx) = mpsc::channel::<Vec<u8>>();
            let (incoming_tx, incoming_rx) = mpsc::channel::<Vec<u8>>();
            let stop = Arc::new(AtomicBool::new(false));
            let thread_stop = stop.clone();
            let worker = thread::Builder::new()
                .name("rp-edit-rawmidi".into())
                .spawn(move || run(input, output, outgoing_rx, incoming_tx, thread_stop))
                .map_err(|error| MidiError::Init(error.to_string()))?;

            Ok(Self {
                name,
                outgoing: outgoing_tx,
                incoming: incoming_rx,
                stop,
                worker: Some(worker),
            })
        }
    }

    impl Transport for RawMidiTransport {
        fn send(&mut self, frame: &[u8]) -> Result<(), MidiError> {
            self.outgoing
                .send(frame.to_vec())
                .map_err(|_| MidiError::Send("rawmidi worker stopped".to_string()))
        }

        fn try_recv(&mut self) -> Option<Vec<u8>> {
            self.incoming.try_recv().ok()
        }

        fn name(&self) -> String {
            self.name.clone()
        }
    }

    impl Drop for RawMidiTransport {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(worker) = self.worker.take() {
                let _ = worker.join();
            }
        }
    }

    fn resolve_device_name(filter: Option<&str>) -> Result<String, MidiError> {
        let filter = filter.unwrap_or(DEVICE_NAME_FILTER);
        if filter.starts_with("hw:") {
            return Ok(filter.to_string());
        }

        let needle = filter.to_lowercase();
        let mut available = Vec::new();
        for card in alsa::card::Iter::new().flatten() {
            if let Ok(longname) = card.get_longname() {
                available.push(longname.clone());
                if longname.to_lowercase().contains(&needle) {
                    return Ok(format!("hw:{},0,0", card.get_index()));
                }
            }
        }
        Err(MidiError::NoMatchingPort {
            filter: filter.to_string(),
            available,
        })
    }

    fn run(
        input: Rawmidi,
        output: Rawmidi,
        outgoing: Receiver<Vec<u8>>,
        incoming: Sender<Vec<u8>>,
        stop: Arc<AtomicBool>,
    ) {
        let mut buffer = Vec::new();
        let mut read_buffer = [0u8; 1024];

        while !stop.load(Ordering::Relaxed) {
            while let Ok(frame) = outgoing.try_recv() {
                let mut io = output.io();
                let mut written = 0;
                while written < frame.len() {
                    match io.write(&frame[written..]) {
                        Ok(0) => break,
                        Ok(count) => written += count,
                        Err(error)
                            if error.kind() == std::io::ErrorKind::WouldBlock
                                || error.kind() == std::io::ErrorKind::Interrupted =>
                        {
                            thread::sleep(Duration::from_millis(1));
                        }
                        Err(_) => break,
                    }
                }
                let _ = output.drain();
            }

            let mut io = input.io();
            match io.read(&mut read_buffer) {
                Ok(count) if count > 0 => {
                    buffer.extend_from_slice(&read_buffer[..count]);
                    while let Some(frame) = take_frame(&mut buffer) {
                        let _ = incoming.send(frame);
                    }
                }
                Ok(_) => thread::sleep(Duration::from_millis(2)),
                Err(error)
                    if error.kind() == std::io::ErrorKind::WouldBlock
                        || error.kind() == std::io::ErrorKind::Interrupted =>
                {
                    thread::sleep(Duration::from_millis(2));
                }
                Err(_) => break,
            }
        }
    }

    /// Extract one complete SysEx frame, discarding active sensing and other
    /// bytes outside a frame.
    fn take_frame(buffer: &mut Vec<u8>) -> Option<Vec<u8>> {
        loop {
            let start = buffer.iter().position(|byte| *byte == SYSEX_START)?;
            if start > 0 {
                buffer.drain(..start);
            }
            let end = buffer.iter().position(|byte| *byte == SYSEX_END)?;
            let frame: Vec<u8> = buffer.drain(..=end).collect();
            if frame.contains(&ACTIVE_SENSING) {
                continue;
            }
            return Some(frame);
        }
    }
}
