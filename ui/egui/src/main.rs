mod api;
mod app;
mod desktop;
#[cfg(test)]
mod desktop_tests;
mod format;
mod i18n;
mod l10n_data;
mod service;
mod theme;
mod tray;
mod ui_create;
mod ui_desktop;
mod ui_details;
mod ui_home;
mod ui_settings;
mod widgets;

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use api::ApiClient;
use app::GopeedApp;
use desktop::{DesktopEvent, GuiIpcInit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RunMode {
    Launcher,
    Service,
    Gui,
}

struct ParsedArgs {
    mode: RunMode,
    server_url: Option<String>,
    storage_dir: Option<PathBuf>,
    forward_args: Vec<String>,
    quit: bool,
    start_minimized: bool,
}

fn parse_args() -> Result<Option<ParsedArgs>, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut parsed = ParsedArgs {
        mode: RunMode::Launcher,
        server_url: None,
        storage_dir: None,
        forward_args: Vec::new(),
        quit: false,
        start_minimized: false,
    };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--service" => {
                parsed.mode = RunMode::Service;
                i += 1;
            }
            "--gui" => {
                parsed.mode = RunMode::Gui;
                i += 1;
            }
            "--server" if i + 1 < args.len() => {
                parsed.server_url = Some(args[i + 1].clone());
                i += 2;
            }
            "--storage-dir" if i + 1 < args.len() => {
                parsed.storage_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--quit" => {
                parsed.quit = true;
                i += 1;
            }
            "--minimized" => {
                parsed.start_minimized = true;
                i += 1;
            }
            "--help" | "-h" => {
                println!(
                    "Usage: gopeed-desktop [--server http://127.0.0.1:9999] [--storage-dir PATH] [--hidden] [--quit] [URL|magnet|.torrent]"
                );
                return Ok(None);
            }
            other => {
                parsed.forward_args.push(other.to_string());
                i += 1;
            }
        }
    }
    Ok(Some(parsed))
}

fn main() {
    let parsed = match parse_args() {
        Ok(Some(parsed)) => parsed,
        Ok(None) => return,
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(2);
        }
    };

    let code = match parsed.mode {
        RunMode::Launcher if parsed.quit => quit_service(),
        RunMode::Launcher => {
            run_launcher(parsed.server_url, parsed.storage_dir, parsed.forward_args)
        }
        RunMode::Service => service::run_service(parsed.server_url, parsed.storage_dir),
        RunMode::Gui => match parsed.server_url {
            Some(server_url) => run_gui(server_url, parsed.forward_args, parsed.start_minimized),
            None => {
                eprintln!("--gui requires --server");
                2
            }
        },
    };
    if code != 0 {
        std::process::exit(code);
    }
}

fn quit_service() -> i32 {
    if !desktop::send_service_args(&["--quit".to_string()]) {
        return 0;
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if std::os::unix::net::UnixStream::connect(desktop::service_socket_path()).is_err() {
            return 0;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    eprintln!("Timed out waiting for Gopeed Lite background service to quit");
    1
}

fn run_launcher(
    server_url: Option<String>,
    storage_dir: Option<PathBuf>,
    forward_args: Vec<String>,
) -> i32 {
    // Refresh the GUI environment snapshot before every launch/forward. The
    // service is long-lived, so its own environment may be from an older shell
    // or desktop session.
    let _ = desktop::write_gui_env(&desktop::capture_gui_env());
    // Fast path: forward to the running background service.
    if desktop::send_service_args(&forward_args) {
        return 0;
    }

    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(err) => {
            eprintln!("Failed to locate gopeed-desktop executable: {err}");
            return 1;
        }
    };
    let mut command = Command::new(exe);
    command.arg("--service");
    if let Some(url) = server_url {
        command.arg("--server").arg(url);
    }
    if let Some(dir) = storage_dir {
        command.arg("--storage-dir").arg(dir);
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Detach the resident service into its own session so closing the
    // launching terminal does not terminate background downloads.
    use std::os::unix::process::CommandExt;
    // SAFETY: `setsid` is async-signal-safe and only detaches the child from
    // the launcher's controlling terminal/session.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                Err(std::io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(err) => {
            eprintln!("Failed to start Gopeed Lite background service: {err}");
            return 1;
        }
    };
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if desktop::send_service_args(&forward_args) {
            return 0;
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                eprintln!("Gopeed Lite background service exited during startup: {status}");
                return 1;
            }
            Ok(None) => {}
            Err(err) => {
                eprintln!("Failed to wait for Gopeed Lite background service: {err}");
                return 1;
            }
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            eprintln!("Timed out waiting for Gopeed Lite background service");
            return 1;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn run_gui(server_url: String, forward_args: Vec<String>, start_minimized: bool) -> i32 {
    // One window process per service: forward the request to an existing window.
    let ipc = match desktop::init_gui_ipc(&forward_args) {
        Ok(GuiIpcInit::Forwarded) => return 0,
        Ok(GuiIpcInit::Primary(ipc)) => ipc,
        Err(err) => {
            eprintln!("Failed to initialize Gopeed Lite window IPC: {err}");
            return 1;
        }
    };
    let _gui_socket_guard = ipc.guard;

    let (desktop_tx, desktop_rx) = std::sync::mpsc::channel::<DesktopEvent>();
    let tx = desktop_tx.clone();
    let gui_rx = ipc.rx;
    std::thread::spawn(move || {
        while let Ok(request) = gui_rx.recv() {
            if tx.send(request.to_desktop_event()).is_err() {
                break;
            }
        }
    });

    let api = ApiClient::new(server_url);
    let initial_config = api.get_config().ok();
    let (_, initial_urls) = desktop::parse_cli_args(&forward_args);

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
            .with_visible(true)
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
                initial_config,
                initial_urls,
                desktop_tx,
                desktop_rx,
                start_minimized,
            )))
        }),
    );
    match result {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("Gopeed Lite desktop failed: {err}");
            1
        }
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
