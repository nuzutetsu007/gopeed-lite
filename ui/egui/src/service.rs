use std::collections::VecDeque;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use crate::api::{ApiClient, Config, Sidecar};
use crate::desktop::{self, DesktopEvent, GuiEnv, GuiRequest, TrayHandle};
use crate::i18n::I18n;
use crate::tray::{
    StartupGate, StartupMode, StartupWindowAction, TrayEffect, TrayFailure, TrayHandleLike,
    TrayLabelsKey, TrayMachine, TrayPolicy,
};

const CONFIG_POLL_INTERVAL: Duration = Duration::from_secs(2);
const STARTUP_TRAY_WAIT: Duration = Duration::from_secs(2);

type TrayAttemptResult = (u64, Result<TrayHandle, TrayFailure>);

/// Runs the resident background service. It owns the Go backend, the tray icon,
/// the single-instance socket, and spawns the optional egui window process.
pub fn run_service(server_url: Option<String>, storage_dir: Option<PathBuf>) -> i32 {
    // Capture the executable path now: a package upgrade may replace the file
    // while the service is running, after which `current_exe()` can report a
    // deleted suffix that cannot be spawned.
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("gopeed-desktop"));
    desktop::sync_autostart(&exe);
    let (sidecar, url) = match server_url {
        Some(url) => (None, url),
        None => match Sidecar::spawn(storage_dir) {
            Ok((sidecar, url)) => (Some(sidecar), url),
            Err(err) => {
                eprintln!("Failed to start Gopeed Lite backend: {err}");
                return 1;
            }
        },
    };
    let api = ApiClient::new(url.clone());
    let initial_config = api.get_config().ok();

    if let Some(config) = &initial_config {
        let default_torrent = config.extra.default_bt_client;
        std::thread::spawn(move || {
            desktop::register_url_scheme(default_torrent);
        });
    }

    let cli_rx = match desktop::bind_service_socket() {
        Some(rx) => rx,
        None => {
            // Another service instance is already running.
            return 0;
        }
    };

    let version = api
        .info()
        .ok()
        .map(|info| desktop::short_version(&info))
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
    let (desktop_tx, desktop_rx) = channel::<DesktopEvent>();
    let (tray_tx, tray_rx) = channel::<TrayAttemptResult>();
    let locale = initial_config
        .as_ref()
        .map(|config| config.extra.locale.clone())
        .unwrap_or_default();
    let now = Instant::now();
    let mut service = Service {
        api,
        server_url: url,
        exe,
        sidecar,
        tray: TrayMachine::new(version, locale, TrayPolicy::default()),
        tray_tx,
        tray_rx,
        desktop_tx,
        desktop_rx,
        cli_rx,
        gui_env: desktop::read_gui_env(),
        gui_child: None,
        pending_requests: VecDeque::new(),
        config: initial_config,
        startup_gate: StartupGate::new(STARTUP_TRAY_WAIT),
        last_config_poll: now,
        quit: false,
    };
    let effects = service.tray.start(Instant::now());
    service.apply_tray_effects(effects);
    service.run();
    0
}

struct Service {
    api: ApiClient,
    server_url: String,
    exe: PathBuf,
    sidecar: Option<Sidecar>,
    tray: TrayMachine<TrayHandle>,
    tray_tx: Sender<TrayAttemptResult>,
    tray_rx: Receiver<TrayAttemptResult>,
    desktop_tx: Sender<DesktopEvent>,
    desktop_rx: Receiver<DesktopEvent>,
    cli_rx: Receiver<Vec<String>>,
    gui_env: Option<GuiEnv>,
    gui_child: Option<Child>,
    pending_requests: VecDeque<GuiRequest>,
    config: Option<Config>,
    startup_gate: StartupGate,
    last_config_poll: Instant,
    quit: bool,
}

impl Service {
    fn run(&mut self) {
        loop {
            while let Ok(args) = self.cli_rx.try_recv() {
                self.handle_cli_args(args);
            }
            while let Ok(event) = self.desktop_rx.try_recv() {
                self.handle_desktop_event(event);
            }
            while let Ok((attempt, result)) = self.tray_rx.try_recv() {
                let effects = self
                    .tray
                    .on_attempt_finished(attempt, result, Instant::now());
                self.apply_tray_effects(effects);
            }
            self.reap_gui();
            self.flush_pending_requests();
            let now = Instant::now();
            let effects = self.tray.tick(now);
            self.apply_tray_effects(effects);
            self.poll_startup(now);
            if self.last_config_poll.elapsed() >= CONFIG_POLL_INTERVAL {
                self.last_config_poll = Instant::now();
                self.refresh_config();
            }
            if self.quit {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        self.shutdown();
    }

    fn handle_cli_args(&mut self, args: Vec<String>) {
        if let Some(env) = desktop::read_gui_env() {
            self.gui_env = Some(env);
        }
        if args.iter().any(|arg| arg == "--quit") {
            self.quit = true;
            return;
        }
        let (hidden, urls) = desktop::parse_cli_args(&args);
        if !urls.is_empty() {
            self.startup_gate.resolve_silently();
            self.ensure_gui(GuiRequest::IncomingUrls(args.clone()), args);
            return;
        }
        if hidden {
            self.startup_gate.resolve_silently();
            // A hidden launch only needs the resident service/tray.
            return;
        }
        let mode = self
            .config
            .as_ref()
            .map(|config| StartupMode::parse(config.extra.startup_mode()))
            .unwrap_or(StartupMode::Normal);
        if let Some(action) =
            self.startup_gate
                .handle_normal_launch(Instant::now(), mode, self.tray.is_active())
        {
            self.apply_startup_action(action);
        }
    }

    fn handle_desktop_event(&mut self, event: DesktopEvent) {
        match event {
            DesktopEvent::ShowWindow => {
                self.startup_gate.resolve_silently();
                self.ensure_gui(GuiRequest::Show, Vec::new());
            }
            DesktopEvent::CreateTask => {
                self.startup_gate.resolve_silently();
                self.ensure_gui(GuiRequest::CreateTask, Vec::new());
            }
            DesktopEvent::OpenSettings => {
                self.startup_gate.resolve_silently();
                self.ensure_gui(GuiRequest::OpenSettings, Vec::new());
            }
            DesktopEvent::StartAll => {
                let api = self.api.clone();
                std::thread::spawn(move || {
                    let _ = api.continue_tasks(&[]);
                });
            }
            DesktopEvent::PauseAll => {
                let api = self.api.clone();
                std::thread::spawn(move || {
                    let _ = api.pause_tasks(&[]);
                });
            }
            DesktopEvent::OpenFolder => {
                if let Some(config) = &self.config
                    && !config.download_dir.is_empty()
                {
                    let _ = desktop::open_path(&config.download_dir);
                } else {
                    let api = self.api.clone();
                    std::thread::spawn(move || {
                        if let Ok(config) = api.get_config()
                            && !config.download_dir.is_empty()
                        {
                            let _ = desktop::open_path(&config.download_dir);
                        }
                    });
                }
            }
            DesktopEvent::Donate => {
                desktop::launch_url("https://gopeed.com/docs/donate");
            }
            DesktopEvent::Exit => {
                self.quit = true;
            }
            DesktopEvent::IncomingUrls(args) => self.handle_cli_args(args),
            DesktopEvent::NotificationAction { action, path } => {
                let ok = if action == "open-folder" {
                    desktop::reveal_path(&path)
                } else {
                    desktop::open_path(&path)
                };
                let _ = ok;
            }
        }
    }

    fn ensure_gui(&mut self, request: GuiRequest, initial_args: Vec<String>) {
        if self.gui_alive() {
            if desktop::send_gui_request(&request) {
                return;
            }
            self.pending_requests.push_back(request);
            return;
        }
        self.pending_requests.clear();
        match self.spawn_gui(&initial_args) {
            Ok(()) => match request {
                GuiRequest::CreateTask | GuiRequest::OpenSettings => {
                    self.pending_requests.push_back(request);
                }
                GuiRequest::Show | GuiRequest::IncomingUrls(_) | GuiRequest::Exit => {}
            },
            Err(err) => eprintln!("Failed to launch Gopeed Lite window: {err}"),
        }
    }

    fn gui_alive(&mut self) -> bool {
        let Some(child) = &mut self.gui_child else {
            return false;
        };
        match child.try_wait() {
            Ok(Some(_)) | Err(_) => {
                self.gui_child = None;
                self.pending_requests.clear();
                false
            }
            Ok(None) => true,
        }
    }

    fn reap_gui(&mut self) {
        if self.gui_child.is_some() {
            let _ = self.gui_alive();
        }
    }

    fn spawn_gui(&mut self, initial_args: &[String]) -> Result<(), String> {
        let mut command = Command::new(&self.exe);
        command
            .arg("--gui")
            .arg("--server")
            .arg(&self.server_url)
            .args(initial_args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(env) = &self.gui_env {
            desktop::apply_gui_env(&mut command, env);
        }
        let child = command
            .spawn()
            .map_err(|e| format!("failed to spawn window process: {e}"))?;
        self.gui_child = Some(child);
        Ok(())
    }

    fn flush_pending_requests(&mut self) {
        if self.pending_requests.is_empty() {
            return;
        }
        if !self.gui_alive() {
            self.pending_requests.clear();
            return;
        }
        let Some(request) = self.pending_requests.front().cloned() else {
            return;
        };
        if desktop::send_gui_request(&request) {
            self.pending_requests.pop_front();
        }
    }

    fn apply_startup_action(&mut self, action: StartupWindowAction) {
        match action {
            StartupWindowAction::Show => self.ensure_gui(GuiRequest::Show, Vec::new()),
            StartupWindowAction::ShowMinimized => {
                self.ensure_gui(GuiRequest::Show, vec!["--minimized".to_string()]);
            }
        }
    }

    fn poll_startup(&mut self, now: Instant) {
        if let Some(action) = self.startup_gate.poll(now, self.tray.is_active()) {
            self.apply_startup_action(action);
        }
    }

    fn apply_tray_effects(&mut self, effects: Vec<TrayEffect<TrayHandle>>) {
        for effect in effects {
            match effect {
                TrayEffect::Spawn { attempt, labels } => {
                    spawn_tray_attempt(
                        attempt,
                        labels,
                        self.tray_tx.clone(),
                        self.desktop_tx.clone(),
                    );
                }
                TrayEffect::UpdateLabels { labels } => self.update_tray_labels(labels),
                TrayEffect::LogRegistered => eprintln!("Gopeed Lite tray icon registered"),
                TrayEffect::LogFailure { message } => {
                    eprintln!("Failed to register tray icon: {message}; will retry");
                }
                TrayEffect::Dispose(handle) => handle.shutdown(),
            }
        }
    }

    fn update_tray_labels(&mut self, labels_key: TrayLabelsKey) {
        let i18n = I18n::new(&labels_key.locale);
        let labels = desktop::tray_labels(&i18n, &labels_key.version);
        let ok = self
            .tray
            .active_handle()
            .map(|handle| handle.update_labels(labels))
            .unwrap_or(false);
        if !ok {
            let effects = self.tray.handle_closed(Instant::now());
            self.apply_tray_effects(effects);
        }
    }

    fn refresh_config(&mut self) {
        let Ok(config) = self.api.get_config() else {
            return;
        };
        let locale = config.extra.locale.clone();
        self.config = Some(config);
        let effects = self.tray.set_locale(locale);
        self.apply_tray_effects(effects);
    }

    fn shutdown(&mut self) {
        self.pending_requests.clear();
        if let Some(mut child) = self.gui_child.take() {
            let _ = desktop::send_gui_request(&GuiRequest::Exit);
            let deadline = Instant::now() + Duration::from_millis(1500);
            loop {
                match child.try_wait() {
                    Ok(Some(_)) | Err(_) => break,
                    Ok(None) => {
                        if Instant::now() >= deadline {
                            let _ = child.kill();
                            let _ = child.wait();
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(30));
                    }
                }
            }
        }
        // Shut the tray down first, then the backend (kills the Go sidecar).
        let effects = self.tray.shutdown();
        self.apply_tray_effects(effects);
        self.sidecar.take();
        let _ = std::fs::remove_file(desktop::service_socket_path());
        let _ = std::fs::remove_file(desktop::gui_socket_path());
        let _ = std::fs::remove_file(desktop::gui_env_path());
    }
}

fn spawn_tray_attempt(
    attempt: u64,
    labels_key: TrayLabelsKey,
    result_tx: Sender<TrayAttemptResult>,
    desktop_tx: Sender<DesktopEvent>,
) {
    std::thread::spawn(move || {
        let i18n = I18n::new(&labels_key.locale);
        let labels = desktop::tray_labels(&i18n, &labels_key.version);
        let result = desktop::spawn_tray(desktop_tx, labels);
        let _ = result_tx.send((attempt, result));
    });
}
