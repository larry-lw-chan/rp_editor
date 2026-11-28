//! egui front end for DigiTech RP processors.

mod app;
mod controller;
mod model;
#[cfg(test)]
mod tests;
mod view;

use app::RpeditApp;
use eframe::egui;

/// Parses CLI arguments, installs the theme and starts the eframe application.
fn main() -> eframe::Result<()> {
    disable_broken_frame_generation_layer();
    env_logger::init();

    let mut port = None;
    let mut offline = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print_usage();
                return Ok(());
            }
            "--offline" | "--demo" => offline = true,
            "-d" | "--device" | "--port" => port = args.next(),
            other if other.starts_with("--device=") => {
                port = Some(other["--device=".len()..].to_string());
            }
            other if other.starts_with("--port=") => {
                port = Some(other["--port=".len()..].to_string());
            }
            other => eprintln!("ignoring unknown argument {other:?} (see --help)"),
        }
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 900.0])
            .with_app_id("Digitech_Editor"),
        ..Default::default()
    };

    eframe::run_native(
        "Digitech_Editor",
        options,
        Box::new(move |cc| {
            view::theme::install(&cc.egui_ctx);
            Ok(Box::new(RpeditApp::new(port, offline)))
        }),
    )
}

/// Disables the lsfg-vk Vulkan layer for this process on Linux.
///
/// Some lsfg-vk builds do not export the loader entry point newer Vulkan
/// loaders expect, so the loader reports `Failed to find 'vkGetInstanceProcAddr'`
/// and may skip GPU enumeration. The layer manifest defines `DISABLE_LSFGVK=1`;
/// setting it before eframe creates the wgpu instance keeps the layer available
/// to games while this editor starts with a clean Vulkan instance. Set
/// `DISABLE_LSFGVK=0` to opt back in.
fn disable_broken_frame_generation_layer() {
    #[cfg(target_os = "linux")]
    if std::env::var_os("DISABLE_LSFGVK").is_none() {
        std::env::set_var("DISABLE_LSFGVK", "1");
    }
}

/// Prints the accepted command-line arguments.
fn print_usage() {
    println!(
        "Digitech_Editor {}\n\n\
         Usage: Digitech_Editor [--device <port>] [--offline]\n\n\
         \x20 --device <port>  MIDI port name substring or ALSA rawmidi name (hw:1,0,0);\n\
         \x20                  empty = auto-detect a DigiTech port\n\
         \x20 --offline        preview the GUI and save presets without MIDI hardware\n\
         \x20 --help           show this message",
        env!("CARGO_PKG_VERSION")
    );
}
