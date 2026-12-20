mod api;
mod app;
mod desktop;
#[cfg(test)]
mod desktop_tests;
mod format;
mod i18n;
mod l10n_data;
mod theme;
mod ui_create;
mod ui_desktop;
mod ui_details;
mod ui_home;
mod ui_settings;
mod widgets;

use std::path::PathBuf;
use std::sync::Arc;

use api::{ApiClient, Sidecar};
use app::GopeedApp;
use desktop::DesktopEvent;

fn main() {
    let mut server_url: Option<String> = None;
    let mut storage_dir: Option<PathBuf> = None;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut forward_args: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--server" if i + 1 < args.len() => {
                server_url = Some(args[i + 1].clone());
                i += 2;
            }
            "--storage-dir" if i + 1 < args.len() => {
                storage_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--help" | "-h" => {
                println!(
                    "Usage: gopeed-desktop [--server http://127.0.0.1:9999] [--storage-dir PATH] [--hidden] [URL|magnet|.torrent]"
                );
                return;
            }
            other => {
                forward_args.push(other.to_string());
                i += 1;
            }
        }
    }

    // Single instance: forward URLs to the running instance and exit early,
    // before touching the backend storage lock.
    let single_instance = desktop::setup_single_instance(&forward_args);
    if !single_instance.primary {
        return;
    }

    let (sidecar, url) = match server_url {
        Some(url) => (None, url),
        None => match Sidecar::spawn(storage_dir) {
            Ok((sidecar, url)) => (Some(sidecar), url),
            Err(err) => {
                eprintln!("Failed to start Gopeed Lite backend: {err}");
                std::process::exit(1);
            }
        },
    };
    let api = ApiClient::new(url);
    let initial_config = api.get_config().ok();

    if let Some(config) = &initial_config {
        let default_torrent = config.extra.default_bt_client;
        std::thread::spawn(move || {
            desktop::register_url_scheme(default_torrent);
        });
    }

    let (desktop_tx, desktop_rx) = std::sync::mpsc::channel::<DesktopEvent>();
    if let Some(ipc_rx) = single_instance.rx {
        let tx = desktop_tx.clone();
        std::thread::spawn(move || {
            while let Ok(args) = ipc_rx.recv() {
                if tx.send(DesktopEvent::IncomingUrls(args)).is_err() {
                    break;
                }
            }
        });
    }

    let (hidden_arg, initial_urls) = desktop::parse_cli_args(&forward_args);
    let startup_mode = app::resolve_startup_mode(
        initial_config.as_ref(),
        hidden_arg,
        !initial_urls.is_empty(),
        true,
    )
    .to_string();
    let initial_visible = startup_mode == "normal";
    let saved_size = initial_config
        .as_ref()
        .map(|c| {
            let ws = &c.extra.window_state;
            match (ws.width, ws.height) {
                (Some(w), Some(h)) if w >= 900.0 && h >= 600.0 => [w as f32, h as f32],
                _ => [1280.0, 820.0],
            }
        })
        .unwrap_or([1280.0, 820.0]);

    let icon_rgba = desktop::icon_rgba(32);
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(saved_size)
            .with_min_inner_size([900.0, 600.0])
            .with_decorations(false)
            .with_resizable(true)
            .with_drag_and_drop(true)
            .with_visible(initial_visible)
            .with_title("Gopeed Lite")
            .with_app_id("gopeed-lite")
            .with_icon(egui::IconData {
                rgba: icon_rgba,
                width: 32,
                height: 32,
            }),
        centered: true,
        ..Default::default()
    };

    let result = eframe::run_native(
        "Gopeed Lite",
        native_options,
        Box::new(move |cc| {
            setup_fonts(&cc.egui_ctx);
            Ok(Box::new(GopeedApp::new(
                cc,
                api,
                sidecar,
                initial_config,
                initial_urls,
                hidden_arg,
                desktop_tx,
                desktop_rx,
            )))
        }),
    );
    if let Err(err) = result {
        eprintln!("Gopeed Lite desktop failed: {err}");
        std::process::exit(1);
    }
}

pub(crate) fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let candidates: [(&str, u32); 5] = [
        ("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", 2),
        ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 2),
        ("/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc", 2),
        ("/usr/share/fonts/wenquanyi/wqy-zenhei/wqy-zenhei.ttc", 0),
        ("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", 0),
    ];
    for (path, index) in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut data = egui::FontData::from_owned(bytes);
            data.index = index;
            fonts.font_data.insert("cjk".to_owned(), Arc::new(data));
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts
                    .families
                    .entry(family)
                    .or_default()
                    .push("cjk".to_owned());
            }
            break;
        }
    }
    ctx.set_fonts(fonts);
}
