//! Service behaviour, exercised through the scripted mock transport.

use rp_edit_midi::transport::mock_rp250_identity;
use rp_edit_midi::{DeviceService, Event, MockLog, MockTransport, ServiceError};
use rp_edit_proto::{DeviceConfiguration, Linkable, Message, MessageId, Notification, Param};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn configuration() -> Message {
    Message::DeviceConfiguration(DeviceConfiguration {
        os_major: 1,
        os_minor_bcd: 0x23,
        cpu_major: 2,
        cpu_minor: 0,
        protocol_version: 2,
        active_bank: 1,
        active_preset: 3,
        media_card: None,
        extra: vec![],
    })
}

/// Reply to the startup handshake every service performs.
fn base(message: &Message) -> Vec<Message> {
    match message {
        Message::WhoAmIRequest { .. } => vec![mock_rp250_identity()],
        Message::Raw { procedure, .. }
            if *procedure == MessageId::RequestDeviceConfiguration as u8 =>
        {
            vec![configuration()]
        }
        _ => vec![],
    }
}

fn service(
    extra: impl Fn(&Message) -> Vec<Message> + Send + 'static,
) -> (DeviceService, Arc<MockLog>) {
    let (transport, log) = MockTransport::scripted(move |message, _log| {
        let mut replies = base(message);
        replies.extend(extra(message));
        replies
    });
    let service = DeviceService::with_transport(transport).expect("service starts");
    (service, log)
}

fn param(id: u16, position: u8, value: u32) -> Param {
    Param {
        id,
        position,
        value,
    }
}

#[test]
fn identifies_the_device_during_startup() {
    let (service, _log) = service(|_| vec![]);
    let identity = service.identity();
    assert_eq!(identity.device_id, 0x00);
    assert_eq!(identity.family_id, 0x5E);
    assert_eq!(identity.product_id, 2);
    let configuration = identity.configuration.as_ref().expect("configuration");
    assert_eq!(configuration.os_minor(), 23);
    assert_eq!(configuration.active_preset, 3);
}

#[test]
fn reads_and_writes_parameters() {
    let (service, log) = service(|message| match message {
        Message::RequestParameter { id, position } if *id == 2497 => {
            vec![Message::ParameterValue(param(*id, *position, 42))]
        }
        _ => vec![],
    });

    assert_eq!(service.read_parameter(2497, 8).expect("read"), 42);
    service.set_parameter(2497, 8, 99).expect("write");
    // A following synchronous request guarantees the worker has processed the send.
    assert_eq!(service.read_parameter(2497, 8).expect("read"), 42);

    let sent = log.sent();
    assert!(sent
        .iter()
        .any(|message| matches!(message, Message::ParameterValue(value) if value.value == 99)));
    assert!(sent.iter().any(|message| matches!(
        message,
        Message::RequestParameter {
            id: 2497,
            position: 8
        }
    )));
}

#[test]
fn forwards_unsolicited_parameter_changes_and_notifications() {
    let (service, log) = service(|_| vec![]);

    log.inject(Message::ParameterValue(param(2497, 8, 12)));
    match service
        .events()
        .recv_timeout(Duration::from_secs(1))
        .expect("parameter event")
    {
        Event::Parameter(value) => assert_eq!(value, param(2497, 8, 12)),
        other => panic!("unexpected event: {other:?}"),
    }

    log.inject(Message::DeviceNotification(
        Notification::ModifierGroupChanged { group_id: 7 },
    ));
    match service
        .events()
        .recv_timeout(Duration::from_secs(1))
        .expect("notification event")
    {
        Event::Notification(Notification::ModifierGroupChanged { group_id }) => {
            assert_eq!(group_id, 7)
        }
        other => panic!("unexpected event: {other:?}"),
    }
}

#[test]
fn times_out_when_the_device_is_silent() {
    let (service, _log) = service(|_| vec![]);
    let started = Instant::now();
    let result = service.request(
        Message::RequestPresetNames { bank: 1 },
        MessageId::ReceivePresetNames,
        Duration::from_millis(100),
    );
    assert!(matches!(
        result,
        Err(ServiceError::Timeout("RECEIVE_PRESET_NAMES"))
    ));
    assert!(started.elapsed() >= Duration::from_millis(90));
}

#[test]
fn reports_nack_as_a_typed_error() {
    let (service, _log) = service(|message| match message {
        Message::RequestPresetNames { .. } => vec![Message::Nack],
        _ => vec![],
    });
    assert!(matches!(service.preset_names(1), Err(ServiceError::Nack)));
}

#[test]
fn downloads_the_edit_buffer() {
    let params = Arc::new(vec![param(2497, 8, 50), param(265, 8, 1)]);
    let replies = params.clone();
    let (service, _log) = service(move |message| match message {
        Message::RequestPreset { .. } => vec![
            Message::PresetStart {
                bank: 4,
                index: 0,
                name: "Test Preset".into(),
                modified: false,
                message_count: 2,
            },
            Message::PresetParameters((*replies).clone()),
            Message::PresetEnd,
        ],
        _ => vec![],
    });

    let preset = service.download_preset().expect("download");
    assert_eq!(preset.name, "Test Preset");
    assert_eq!(preset.params.len(), 2);
    assert_eq!(preset.params[0].id, 2497);
}

#[test]
fn uploads_a_preset_as_start_parameters_end() {
    let (service, log) = service(|_| vec![]);
    service
        .upload_preset("Stored", &[param(2497, 8, 50)])
        .expect("upload");

    let sequence: Vec<u8> = log
        .sent()
        .iter()
        .map(|message| message.procedure_byte())
        .filter(|procedure| [0x2B, 0x2D, 0x2C].contains(procedure))
        .collect();
    assert_eq!(sequence, vec![0x2B, 0x2D, 0x2C]);

    let sent = log.sent();
    let upload = sent
        .iter()
        .find_map(|message| match message {
            Message::PresetParameters(params) => Some(params.clone()),
            _ => None,
        })
        .expect("parameters were sent");
    assert_eq!(upload, vec![param(2497, 8, 50)]);
    assert!(sent.iter().any(|message| matches!(
        message,
        Message::PresetStart { name, .. } if name == "Stored"
    )));
}

#[test]
fn handles_out_of_order_replies() {
    let (service, _log) = service(|message| match message {
        Message::RequestParameter { id, position } if *id == 2 => vec![
            Message::ParameterValue(param(1, *position, 7)),
            Message::ParameterValue(param(2, *position, 9)),
        ],
        _ => vec![],
    });

    assert_eq!(service.read_parameter(2, 8).expect("read"), 9);
    match service
        .events()
        .recv_timeout(Duration::from_secs(1))
        .expect("stray value becomes an event")
    {
        Event::Parameter(value) => assert_eq!(value, param(1, 8, 7)),
        other => panic!("unexpected event: {other:?}"),
    }
}

#[test]
fn reads_preset_names_globals_and_modifier_list() {
    let (service, _log) = service(|message| match message {
        Message::RequestPresetNames { bank } => vec![Message::PresetNames {
            bank: *bank,
            names: vec!["Clean".into(), "Crunch".into()],
        }],
        Message::Raw { procedure, .. }
            if *procedure == MessageId::RequestGlobalParameters as u8 =>
        {
            vec![Message::GlobalParameters(vec![param(12288, 0, 440)])]
        }
        Message::Raw { procedure, .. }
            if *procedure == MessageId::RequestModifierLinkableList as u8 =>
        {
            vec![Message::ModifierLinkableList {
                group_id: 1,
                entries: vec![Linkable {
                    id: 2497,
                    position: 8,
                }],
            }]
        }
        _ => vec![],
    });

    assert_eq!(
        service.preset_names(1).expect("names"),
        vec!["Clean".to_string(), "Crunch".to_string()]
    );
    let globals = service.read_globals().expect("globals");
    assert_eq!(globals, vec![param(12288, 0, 440)]);
    let linkables = service.read_modifier_linkable_list().expect("linkables");
    assert_eq!(
        linkables,
        vec![Linkable {
            id: 2497,
            position: 8
        }]
    );
}

#[test]
fn switches_and_stores_presets() {
    let (service, log) = service(|_| vec![]);
    service.switch_preset(1, 3).expect("switch");
    service.store_preset(4, "Stored").expect("store");

    // Force a synchronous round trip so both sends are recorded.
    let _ = service.request(
        Message::RequestPresetNames { bank: 1 },
        MessageId::ReceivePresetNames,
        Duration::from_millis(50),
    );

    let moves: Vec<Message> = log
        .sent()
        .into_iter()
        .filter(|message| matches!(message, Message::MovePreset { .. }))
        .collect();
    assert_eq!(moves.len(), 2);
    assert!(matches!(
        &moves[0],
        Message::MovePreset {
            source_bank: 1,
            source_index: 3,
            dest_bank: 4,
            dest_index: 0,
            load: true,
            ..
        }
    ));
    assert!(matches!(
        &moves[1],
        Message::MovePreset {
            source_bank: 4,
            dest_bank: 1,
            dest_index: 4,
            name: Some(name),
            load: true,
            ..
        } if name == "Stored"
    ));
}
