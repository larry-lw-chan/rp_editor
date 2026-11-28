//! Headless diagnostic and preset tools for DigiTech RP processors.
//!
//! Usage:
//!   rp-edit-cli [--port <port>] ports
//!   rp-edit-cli [--port <port>] probe
//!   rp-edit-cli [--port <port>] dump-xml [file]
//!   rp-edit-cli [--port <port>] monitor [seconds]
//!   rp-edit-cli [--port <port>] get-param <id|NAME> <position>
//!   rp-edit-cli [--port <port>] set-param <id|NAME> <position> <value>

use anyhow::{anyhow, Context, Result};
use rp_edit_midi::service::product_name;
use rp_edit_midi::{list_ports, DeviceService, Event};
use rp_edit_model::{write_preset_xml, Device, Model, ParamKey, Preset, PresetParam};
use rp_edit_proto::ids;
use rp_edit_proto::Param;
use std::time::{Duration, Instant};

fn main() -> Result<()> {
    env_logger::init();

    let mut port = None;
    let mut command: Option<String> = None;
    let mut rest: Vec<String> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                usage();
                return Ok(());
            }
            "-d" | "--device" | "--port" => {
                port = Some(args.next().context("--port needs a value")?);
            }
            other if other.starts_with("--port=") => {
                port = Some(other["--port=".len()..].to_string());
            }
            "ports" | "probe" | "dump-xml" | "monitor" | "get-param" | "set-param"
                if command.is_none() =>
            {
                command = Some(arg);
            }
            other if command.is_none() => {
                return Err(anyhow!("unknown command {other:?}; try --help"));
            }
            other => rest.push(other.to_string()),
        }
    }

    match command.as_deref() {
        Some("ports") => {
            for name in list_ports().context("listing MIDI ports")? {
                println!("{name}");
            }
            Ok(())
        }
        Some("probe") => {
            let service = DeviceService::open(port.as_deref())?;
            print_identity(&service);
            Ok(())
        }
        Some("dump-xml") => dump_xml(port.as_deref(), rest.first().map(String::as_str)),
        Some("monitor") => {
            let seconds = rest
                .first()
                .map(|value| value.parse::<u64>())
                .transpose()
                .context("monitor expects seconds")?
                .unwrap_or(10);
            monitor(port.as_deref(), seconds)
        }
        Some("get-param") => {
            let (id, position) = parse_id_and_position(&rest)?;
            let service = DeviceService::open(port.as_deref())?;
            let value = service
                .read_parameter(id, position)
                .with_context(|| format!("reading id {id} position {position}"))?;
            if let Ok(model) = Model::load_builtin() {
                let text = model
                    .index
                    .format_value(id, position, value)
                    .unwrap_or_else(|| value.to_string());
                println!("{id} {position} = {value} ({text})");
            } else {
                println!("{id} {position} = {value}");
            }
            Ok(())
        }
        Some("set-param") => {
            let (id, position) = parse_id_and_position(&rest)?;
            let value: u32 = rest
                .get(2)
                .context("set-param needs a value")?
                .parse()
                .context("value must be a number")?;
            let service = DeviceService::open(port.as_deref())?;
            service
                .set_parameter(id, position, value)
                .with_context(|| format!("setting id {id} position {position} to {value}"))?;
            println!("sent {id} {position} = {value}");
            Ok(())
        }
        _ => {
            usage();
            Ok(())
        }
    }
}

fn usage() {
    println!(
        "rp-edit-cli {}\n\
         \n\
         Usage: rp-edit-cli [--port <port>] <command>\n\
         \n\
         Commands:\n\
           ports                        list MIDI input ports\n\
           probe                        identify the connected device\n\
           dump-xml [file]              download the edit buffer as preset XML\n\
           monitor [seconds]            print parameter changes and notifications\n\
           get-param <id|NAME> <pos>    read one parameter\n\
           set-param <id|NAME> <pos> <value>\n\
         \n\
         --port accepts a MIDI port name substring or an ALSA rawmidi name (hw:1,0,0).",
        env!("CARGO_PKG_VERSION")
    );
}

fn print_identity(service: &DeviceService) {
    let identity = service.identity();
    println!("Port: {}", service.port_name());
    println!(
        "Device: id {} family 0x{:02X} product 0x{:02X} ({})",
        identity.device_id,
        identity.family_id,
        identity.product_id,
        product_name(identity.product_id).unwrap_or("unknown")
    );
    if let Some(configuration) = &identity.configuration {
        println!(
            "OS {} {}  CPU {}.{}  protocol {}",
            configuration.os_major,
            configuration.os_minor(),
            configuration.cpu_major,
            configuration.cpu_minor,
            configuration.protocol_version
        );
        println!(
            "Active bank {} preset {}  media card {}",
            configuration.active_bank,
            configuration.active_preset,
            configuration.media_card.unwrap_or(0)
        );
    }
    if let Ok(model) = Model::load_builtin() {
        if let Some(device) = model.find_device(identity.family_id, identity.product_id) {
            println!("Layout: {} ({} pages)", device.name, device.pages.len());
        } else {
            println!("Layout: none (device tables do not cover this model yet)");
        }
    }
}

fn dump_xml(port: Option<&str>, path: Option<&str>) -> Result<()> {
    let service = DeviceService::open(port)?;
    let identity = service.identity();
    let model = Model::load_builtin().context("loading the device model")?;
    let device = model
        .find_device(identity.family_id, identity.product_id)
        .or_else(|| model.rp_devices().next())
        .context("no device layout available")?;

    let downloaded = service.download_preset().context("downloading preset")?;
    let preset = preset_from_download(device, &downloaded.name, &downloaded.params);
    let xml = write_preset_xml(&preset, device, &model.index)?;
    match path {
        Some(path) => {
            std::fs::write(path, xml).with_context(|| format!("writing {path}"))?;
            eprintln!("wrote {path}");
        }
        None => println!("{xml}"),
    }
    Ok(())
}

fn preset_from_download(device: &Device, name: &str, params: &[Param]) -> Preset {
    let mut params: Vec<PresetParam> = params
        .iter()
        .map(|param| PresetParam {
            id: param.id,
            position: param.position,
            value: param.value,
        })
        .collect();
    params.sort_by_key(|param| (param.position, param.id));
    Preset {
        name: if name.is_empty() {
            device.name.clone()
        } else {
            name.to_string()
        },
        params,
        genetxs: Vec::new(),
    }
}

fn monitor(port: Option<&str>, seconds: u64) -> Result<()> {
    let service = DeviceService::open(port)?;
    let model = Model::load_builtin().ok();
    let identity = service.identity().clone();
    let position_names = model.as_ref().map(|model| model.index.clone());
    let deadline = Instant::now() + Duration::from_secs(seconds);
    eprintln!(
        "monitoring for {seconds}s (device family 0x{:02X} product 0x{:02X})",
        identity.family_id, identity.product_id
    );

    while Instant::now() < deadline {
        match service.events().recv_timeout(Duration::from_millis(200)) {
            Ok(Event::Parameter(param)) => {
                let key = ParamKey {
                    position: param.position,
                    id: param.id,
                };
                let position = position_names
                    .as_ref()
                    .and_then(|index| index.position_name(param.position))
                    .unwrap_or("?");
                let label = position_names
                    .as_ref()
                    .and_then(|index| index.get(key.id, key.position))
                    .map(|meta| meta.label.clone())
                    .unwrap_or_else(|| "unknown".to_string());
                let text = position_names
                    .as_ref()
                    .and_then(|index| index.format_value(key.id, key.position, param.value))
                    .unwrap_or_else(|| param.value.to_string());
                println!(
                    "{position}: {label} = {text} (id {} position {})",
                    param.id, param.position
                );
            }
            Ok(Event::Notification(notification)) => {
                println!("notification: {notification:?}");
            }
            Ok(Event::Disconnected) => {
                eprintln!("device disconnected");
                break;
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    Ok(())
}

fn parse_id_and_position(rest: &[String]) -> Result<(u16, u8)> {
    let id = rest.first().context("expected a parameter ID or NAME")?;
    let position = rest.get(1).context("expected a position")?;
    Ok((
        parse_id(id)?,
        position.parse().context("position must be a number")?,
    ))
}

fn parse_id(text: &str) -> Result<u16> {
    if let Ok(value) = text.parse::<u16>() {
        return Ok(value);
    }
    let value = ids::lookup(text).ok_or_else(|| anyhow!("unknown parameter name {text:?}"))?;
    u16::try_from(value).map_err(|_| anyhow!("{text} is not a parameter ID"))
}
