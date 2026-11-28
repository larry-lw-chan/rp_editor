//! Request/reply device service built on a [`Transport`].

use crate::transport::{MidiError, Transport};
use rp_edit_proto::{
    frame, ids, DeviceConfiguration, Header, Linkable, Message, MessageId, Notification, Param,
};
use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use thiserror::Error;

/// Default deadline for a single request/reply exchange.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(3);
/// How long the worker may sleep before re-checking deadlines.
const POLL_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Debug, Error)]
pub enum ServiceError {
    #[error("MIDI error: {0}")]
    Midi(#[from] MidiError),
    #[error("the MIDI service has stopped")]
    Closed,
    #[error("timed out waiting for {0}")]
    Timeout(&'static str),
    #[error("the device rejected the request (NACK)")]
    Nack,
    #[error("unexpected reply: {0}")]
    Unexpected(String),
    #[error("protocol error: {0}")]
    Protocol(#[from] rp_edit_proto::ProtoError),
}

/// Identity reported by the device during startup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceIdentity {
    pub device_id: u8,
    pub family_id: u8,
    pub product_id: u8,
    pub configuration: Option<DeviceConfiguration>,
}

impl DeviceIdentity {
    fn unknown() -> Self {
        Self {
            device_id: 0x7F,
            family_id: 0x7F,
            product_id: 0x7F,
            configuration: None,
        }
    }
}

/// Asynchronous messages produced by the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A parameter changed on the pedal (knob turned, preset loaded, …).
    Parameter(Param),
    /// A device notification (preset moved/stored, modifier group changed, …).
    Notification(Notification),
    /// The worker stopped.
    Disconnected,
}

/// Result of downloading the edit buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadedPreset {
    pub name: String,
    pub params: Vec<Param>,
}

enum Command {
    Request {
        message: Message,
        expected: MessageId,
        /// For parameter replies: the (id, position) this request is for.
        expect_param: Option<(u16, u8)>,
        timeout: Duration,
        reply: Sender<Result<Message, ServiceError>>,
    },
    Send {
        message: Message,
    },
    DownloadPreset {
        timeout: Duration,
        reply: Sender<Result<DownloadedPreset, ServiceError>>,
    },
    UploadPreset {
        name: String,
        params: Vec<Param>,
        reply: Sender<Result<(), ServiceError>>,
    },
    Shutdown,
}

struct Pending {
    expected: MessageId,
    expect_param: Option<(u16, u8)>,
    deadline: Instant,
    reply: Sender<Result<Message, ServiceError>>,
}

struct Collecting {
    deadline: Instant,
    reply: Sender<Result<DownloadedPreset, ServiceError>>,
    name: String,
    params: Vec<Param>,
}

/// Handle to the MIDI worker thread.
pub struct DeviceService {
    commands: Sender<Command>,
    events: Receiver<Event>,
    identity: DeviceIdentity,
    port_name: String,
    worker: Option<JoinHandle<()>>,
}

impl DeviceService {
    /// Open the first compatible MIDI port (or `port` substring) and identify
    /// the connected device.
    pub fn open(port: Option<&str>) -> Result<Self, ServiceError> {
        let transport = crate::transport::open_default(port)?;
        Self::with_transport(transport)
    }

    /// Start a service on an existing transport (used by tests and tools).
    pub fn with_transport(transport: Box<dyn Transport>) -> Result<Self, ServiceError> {
        let port_name = transport.name();
        let (command_tx, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("rp-edit-midi".into())
            .spawn(move || run(transport, command_rx, event_tx))
            .map_err(|error| ServiceError::Unexpected(error.to_string()))?;

        let mut service = Self {
            commands: command_tx,
            events: event_rx,
            identity: DeviceIdentity::unknown(),
            port_name,
            worker: Some(worker),
        };

        let who = service.request(
            Message::WhoAmIRequest {
                device_id: 0x7F,
                family_id: 0x7F,
                product_id: 0x7F,
            },
            MessageId::ReceiveWhoAmI,
            DEFAULT_TIMEOUT,
        )?;
        match who {
            Message::WhoAmI {
                device_id,
                family_id,
                product_id,
                ..
            } => {
                service.identity.device_id = device_id;
                service.identity.family_id = family_id;
                service.identity.product_id = product_id;
            }
            other => return Err(ServiceError::Unexpected(format!("{other:?}"))),
        }

        let configuration = service
            .request(
                Message::Raw {
                    procedure: MessageId::RequestDeviceConfiguration as u8,
                    payload: Vec::new(),
                },
                MessageId::ReceiveDeviceConfiguration,
                DEFAULT_TIMEOUT,
            )
            .ok()
            .and_then(|message| match message {
                Message::DeviceConfiguration(configuration) => Some(configuration),
                _ => None,
            });
        service.identity.configuration = configuration;

        Ok(service)
    }

    pub fn identity(&self) -> &DeviceIdentity {
        &self.identity
    }

    pub fn port_name(&self) -> &str {
        &self.port_name
    }

    /// Unsolicited device messages. Call `try_recv` from the UI loop.
    pub fn events(&self) -> &Receiver<Event> {
        &self.events
    }

    /// Send a message and wait for a reply of the expected type.
    pub fn request(
        &self,
        message: Message,
        expected: MessageId,
        timeout: Duration,
    ) -> Result<Message, ServiceError> {
        self.request_matching(message, expected, None, timeout)
    }

    fn request_matching(
        &self,
        message: Message,
        expected: MessageId,
        expect_param: Option<(u16, u8)>,
        timeout: Duration,
    ) -> Result<Message, ServiceError> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.commands
            .send(Command::Request {
                message,
                expected,
                expect_param,
                timeout,
                reply: reply_tx,
            })
            .map_err(|_| ServiceError::Closed)?;
        match reply_rx.recv_timeout(timeout + Duration::from_millis(500)) {
            Ok(result) => result,
            Err(_) => Err(ServiceError::Timeout(expected.name())),
        }
    }

    /// Send a message without waiting for a reply.
    pub fn send(&self, message: Message) -> Result<(), ServiceError> {
        self.commands
            .send(Command::Send { message })
            .map_err(|_| ServiceError::Closed)
    }

    /// Read one parameter from the device.
    pub fn read_parameter(&self, id: u16, position: u8) -> Result<u32, ServiceError> {
        match self.request_matching(
            Message::RequestParameter { id, position },
            MessageId::ReceiveParameterValue,
            Some((id, position)),
            DEFAULT_TIMEOUT,
        )? {
            Message::ParameterValue(param) => Ok(param.value),
            other => Err(ServiceError::Unexpected(format!("{other:?}"))),
        }
    }

    pub fn set_parameter(&self, id: u16, position: u8, value: u32) -> Result<(), ServiceError> {
        self.send(Message::ParameterValue(Param {
            id,
            position,
            value,
        }))
    }

    /// Read the global parameters (tuning, USB mix, stomp mode, …).
    pub fn read_globals(&self) -> Result<Vec<Param>, ServiceError> {
        match self.request(
            Message::Raw {
                procedure: MessageId::RequestGlobalParameters as u8,
                payload: vec![0x00, 0x01],
            },
            MessageId::ReceiveGlobalParameters,
            DEFAULT_TIMEOUT,
        )? {
            Message::GlobalParameters(params) => Ok(params),
            other => Err(ServiceError::Unexpected(format!("{other:?}"))),
        }
    }

    /// Read the parameters that can be assigned to the expression pedal / LFOs.
    pub fn read_modifier_linkable_list(&self) -> Result<Vec<Linkable>, ServiceError> {
        match self.request(
            Message::Raw {
                procedure: MessageId::RequestModifierLinkableList as u8,
                payload: vec![0x00, 0x01],
            },
            MessageId::ReceiveModifierLinkableList,
            DEFAULT_TIMEOUT,
        )? {
            Message::ModifierLinkableList { entries, .. } => Ok(entries),
            other => Err(ServiceError::Unexpected(format!("{other:?}"))),
        }
    }

    /// Names of the presets in `bank`.
    pub fn preset_names(&self, bank: u8) -> Result<Vec<String>, ServiceError> {
        match self.request(
            Message::RequestPresetNames { bank },
            MessageId::ReceivePresetNames,
            DEFAULT_TIMEOUT,
        )? {
            Message::PresetNames { names, .. } => Ok(names),
            other => Err(ServiceError::Unexpected(format!("{other:?}"))),
        }
    }

    /// Load a preset into the device edit buffer.
    pub fn switch_preset(&self, bank: u8, index: u8) -> Result<(), ServiceError> {
        self.send(Message::MovePreset {
            source_bank: bank,
            source_index: index,
            dest_bank: rp_edit_proto::message::BANK_EDIT_BUFFER,
            dest_index: 0,
            name: None,
            load: true,
        })
    }

    /// Store the edit buffer into a user preset slot.
    pub fn store_preset(&self, slot: u8, name: &str) -> Result<(), ServiceError> {
        self.send(Message::MovePreset {
            source_bank: rp_edit_proto::message::BANK_EDIT_BUFFER,
            source_index: 0,
            dest_bank: rp_edit_proto::message::BANK_USER,
            dest_index: slot,
            name: Some(name.to_string()),
            load: true,
        })
    }

    /// Read the complete edit buffer.
    pub fn download_preset(&self) -> Result<DownloadedPreset, ServiceError> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.commands
            .send(Command::DownloadPreset {
                timeout: DEFAULT_TIMEOUT,
                reply: reply_tx,
            })
            .map_err(|_| ServiceError::Closed)?;
        reply_rx
            .recv_timeout(DEFAULT_TIMEOUT + Duration::from_millis(500))
            .unwrap_or(Err(ServiceError::Timeout("RECEIVE_PRESET_END")))
    }

    /// Replace the edit buffer with `params`.
    pub fn upload_preset(&self, name: &str, params: &[Param]) -> Result<(), ServiceError> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.commands
            .send(Command::UploadPreset {
                name: name.to_string(),
                params: params.to_vec(),
                reply: reply_tx,
            })
            .map_err(|_| ServiceError::Closed)?;
        reply_rx
            .recv_timeout(DEFAULT_TIMEOUT)
            .unwrap_or(Err(ServiceError::Timeout("ACK")))
    }
}

impl Drop for DeviceService {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn run(mut transport: Box<dyn Transport>, commands: Receiver<Command>, events: Sender<Event>) {
    let mut header = Header {
        device_id: 0x7F,
        family_id: 0x7F,
        product_id: 0x7F,
    };
    let mut pending: Vec<Pending> = Vec::new();
    let mut backlog: VecDeque<Message> = VecDeque::new();
    let mut collecting: Option<Collecting> = None;

    loop {
        while let Some(bytes) = transport.try_recv() {
            match frame::decode(&bytes) {
                Ok(decoded) => {
                    let message = Message::from_frame(decoded);
                    if let Message::WhoAmI {
                        device_id,
                        family_id,
                        product_id,
                        ..
                    } = &message
                    {
                        header = Header {
                            device_id: *device_id,
                            family_id: *family_id,
                            product_id: *product_id,
                        };
                    }
                    dispatch(
                        message,
                        &mut pending,
                        &mut backlog,
                        &mut collecting,
                        &events,
                    );
                }
                Err(error) => log::warn!("dropping malformed SysEx frame: {error}"),
            }
        }

        expire(&mut pending, &mut collecting);

        match commands.recv_timeout(next_wait(&pending, collecting.as_ref())) {
            Ok(Command::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(command) => {
                handle_command(
                    command,
                    &mut transport,
                    header,
                    &mut pending,
                    &mut backlog,
                    &mut collecting,
                );
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }

    for pending in pending {
        let _ = pending.reply.send(Err(ServiceError::Closed));
    }
    if let Some(collecting) = collecting {
        let _ = collecting.reply.send(Err(ServiceError::Closed));
    }
    let _ = events.send(Event::Disconnected);
}

fn handle_command(
    command: Command,
    transport: &mut Box<dyn Transport>,
    header: Header,
    pending: &mut Vec<Pending>,
    backlog: &mut VecDeque<Message>,
    collecting: &mut Option<Collecting>,
) {
    match command {
        Command::Shutdown => {}
        Command::Send { message } => {
            if let Err(error) = transport.send(&message.to_frame(header)) {
                log::warn!("failed to send {message:?}: {error}");
            }
        }
        Command::Request {
            message,
            expected,
            expect_param,
            timeout,
            reply,
        } => {
            if let Some(index) = backlog
                .iter()
                .position(|queued| MessageId::from_byte(queued.procedure_byte()) == Some(expected))
            {
                if let Some(queued) = backlog.remove(index) {
                    let _ = reply.send(Ok(queued));
                    return;
                }
            }
            if let Err(error) = transport.send(&message.to_frame(header)) {
                let _ = reply.send(Err(ServiceError::Midi(error)));
                return;
            }
            pending.push(Pending {
                expected,
                expect_param,
                deadline: Instant::now() + timeout,
                reply,
            });
        }
        Command::DownloadPreset { timeout, reply } => {
            let request = Message::RequestPreset {
                bank: rp_edit_proto::message::BANK_EDIT_BUFFER,
                index: 0,
            };
            if let Err(error) = transport.send(&request.to_frame(header)) {
                let _ = reply.send(Err(ServiceError::Midi(error)));
                return;
            }
            *collecting = Some(Collecting {
                deadline: Instant::now() + timeout,
                reply,
                name: String::new(),
                params: Vec::new(),
            });
        }
        Command::UploadPreset {
            name,
            params,
            reply,
        } => {
            let frames = [
                Message::PresetStart {
                    bank: rp_edit_proto::message::BANK_EDIT_BUFFER,
                    index: 0,
                    name: name.clone(),
                    modified: false,
                    message_count: 2,
                },
                Message::PresetParameters(params),
                Message::PresetEnd,
            ];
            for message in frames {
                if let Err(error) = transport.send(&message.to_frame(header)) {
                    let _ = reply.send(Err(ServiceError::Midi(error)));
                    return;
                }
            }
            let _ = reply.send(Ok(()));
        }
    }
}

fn dispatch(
    message: Message,
    pending: &mut Vec<Pending>,
    backlog: &mut VecDeque<Message>,
    collecting: &mut Option<Collecting>,
    events: &Sender<Event>,
) {
    if let Some(collector) = collecting.as_mut() {
        match message {
            Message::PresetStart { name, .. } => {
                collector.name = name;
                return;
            }
            Message::PresetParameters(params) => {
                collector.params.extend(params);
                return;
            }
            Message::PresetEnd => {
                if let Some(collector) = collecting.take() {
                    let _ = collector.reply.send(Ok(DownloadedPreset {
                        name: collector.name,
                        params: collector.params,
                    }));
                }
                return;
            }
            _ => {}
        }
    }

    if matches!(message, Message::Nack) && !pending.is_empty() {
        let pending = pending.remove(0);
        let _ = pending.reply.send(Err(ServiceError::Nack));
        return;
    }

    if let Some(id) = MessageId::from_byte(message.procedure_byte()) {
        let index = pending.iter().position(|pending| {
            if pending.expected != id {
                return false;
            }
            match (pending.expect_param, &message) {
                (Some((want_id, want_position)), Message::ParameterValue(param)) => {
                    param.id == want_id && param.position == want_position
                }
                (Some(_), _) => false,
                (None, _) => true,
            }
        });
        if let Some(index) = index {
            let pending = pending.remove(index);
            let _ = pending.reply.send(Ok(message));
            return;
        }
    }

    match &message {
        Message::ParameterValue(param) => {
            let _ = events.send(Event::Parameter(*param));
            return;
        }
        Message::DeviceNotification(notification) => {
            let _ = events.send(Event::Notification(notification.clone()));
            return;
        }
        _ => {}
    }

    if !matches!(message, Message::Ack) {
        backlog.push_back(message);
        if backlog.len() > 64 {
            backlog.pop_front();
        }
    }
}

fn expire(pending: &mut Vec<Pending>, collecting: &mut Option<Collecting>) {
    let now = Instant::now();
    let mut index = 0;
    while index < pending.len() {
        if pending[index].deadline <= now {
            let pending = pending.remove(index);
            let _ = pending
                .reply
                .send(Err(ServiceError::Timeout(pending.expected.name())));
        } else {
            index += 1;
        }
    }
    if let Some(collector) = collecting.take() {
        if collector.deadline <= now {
            let _ = collector
                .reply
                .send(Err(ServiceError::Timeout("RECEIVE_PRESET_END")));
        } else {
            *collecting = Some(collector);
        }
    }
}

fn next_wait(pending: &[Pending], collecting: Option<&Collecting>) -> Duration {
    let now = Instant::now();
    let deadline = pending
        .iter()
        .map(|pending| pending.deadline)
        .chain(collecting.map(|collector| collector.deadline))
        .min();
    match deadline {
        Some(deadline) => deadline
            .saturating_duration_since(now)
            .clamp(Duration::from_millis(1), POLL_INTERVAL),
        None => POLL_INTERVAL,
    }
}

/// Convenience for tools: family/product lookup in the generated IDs table.
pub fn product_name(product_id: u8) -> Option<&'static str> {
    match product_id as i32 {
        ids::RP150 => Some("RP150"),
        ids::RP155 => Some("RP155"),
        ids::RP250 => Some("RP250"),
        ids::RP255 => Some("RP255"),
        ids::RP355 => Some("RP355"),
        ids::RP500 => Some("RP500"),
        ids::RP1000 => Some("RP1000"),
        ids::GNX4 => Some("GNX4"),
        ids::GNX3000 => Some("GNX3000"),
        _ => None,
    }
}
