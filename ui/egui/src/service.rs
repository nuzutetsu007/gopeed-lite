use std::collections::VecDeque;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use crate::api::{ApiClient, Config, Sidecar};
use crate::app::resolve_startup_mode;
use crate::desktop::{self, DesktopEvent, GuiEnv, GuiRequest, TrayHandle};
use crate::i18n::I18n;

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
    let locale = initial_config
        .as_ref()
        .map(|config| config.extra.locale.clone())
        .unwrap_or_default();
    let i18n = I18n::new(&locale);
    let now = Instant::now();
    let (tray, tray_error, tray_error_logged_at) =
        match desktop::spawn_tray(desktop_tx.clone(), desktop::tray_labels(&i18n, &version)) {
            Ok(handle) => (Some(handle), None, None),
            Err(err) => {
                eprintln!("Failed to register tray icon: {err}; will retry");
                (None, Some(err), Some(now))
            }
        };
    let tray_available = tray.is_some();
    let tray_key = format!("{locale}|{version}");

    let mut service = Service {
        api,
        server_url: url,
        exe,
        sidecar,
        tray,
        tray_available,
        desktop_tx,
        desktop_rx,
        cli_rx,
        gui_env: desktop::read_gui_env(),
        gui_child: None,
        pending_requests: VecDeque::new(),
        config: initial_config,
        version,
        tray_key,
        first_cli_request: true,
        last_config_poll: now,
        last_tray_attempt: now,
        tray_error,
        tray_error_logged_at,
        quit: false,
    };
    service.run();
    0
}

const TRAY_RETRY_INTERVAL: Duration = Duration::from_secs(1);
const TRAY_ERROR_LOG_INTERVAL: Duration = Duration::from_secs(30);

/// Whether a tray spawn failure should be logged now: always for the first
/// error, immediately when the error text changes, and otherwise at most once
/// per `log_interval` to avoid flooding the journal on every retry.
fn should_log_tray_error(
    last_error: Option<&str>,
    last_logged_at: Option<Instant>,
    error: &str,
    now: Instant,
    log_interval: Duration,
) -> bool {
    match last_error {
        None => true,
        Some(previous) if previous != error => true,
        Some(_) => last_logged_at.is_none_or(|at| now.duration_since(at) >= log_interval),
    }
}

struct Service {
    api: ApiClient,
    server_url: String,
    exe: PathBuf,
    sidecar: Option<Sidecar>,
    tray: Option<TrayHandle>,
    tray_available: bool,
    desktop_tx: Sender<DesktopEvent>,
    desktop_rx: Receiver<DesktopEvent>,
    cli_rx: Receiver<Vec<String>>,
    gui_env: Option<GuiEnv>,
    gui_child: Option<Child>,
    pending_requests: VecDeque<GuiRequest>,
    config: Option<Config>,
    version: String,
    tray_key: String,
    first_cli_request: bool,
    last_config_poll: Instant,
    last_tray_attempt: Instant,
    tray_error: Option<String>,
    tray_error_logged_at: Option<Instant>,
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
            self.reap_gui();
            self.flush_pending_requests();
            if self.tray.is_none() && self.last_tray_attempt.elapsed() >= TRAY_RETRY_INTERVAL {
                self.try_spawn_tray();
            }
            if self.last_config_poll.elapsed() >= Duration::from_secs(2) {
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
            self.first_cli_request = false;
            self.ensure_gui(GuiRequest::IncomingUrls(args.clone()), args);
            return;
        }
        if hidden {
            self.first_cli_request = false;
            // A hidden launch only needs the resident service/tray.
            return;
        }
        if self.first_cli_request {
            self.first_cli_request = false;
            let mode =
                resolve_startup_mode(self.config.as_ref(), false, false, self.tray_available);
            if mode == "tray" {
                return;
            }
            if mode == "minimized" {
                self.ensure_gui(GuiRequest::Show, vec!["--minimized".to_string()]);
                return;
            }
        }
        self.ensure_gui(GuiRequest::Show, Vec::new());
    }

    fn handle_desktop_event(&mut self, event: DesktopEvent) {
        match event {
            DesktopEvent::ShowWindow => self.ensure_gui(GuiRequest::Show, Vec::new()),
            DesktopEvent::CreateTask => self.ensure_gui(GuiRequest::CreateTask, Vec::new()),
            DesktopEvent::OpenSettings => self.ensure_gui(GuiRequest::OpenSettings, Vec::new()),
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

    fn try_spawn_tray(&mut self) {
        let now = Instant::now();
        self.last_tray_attempt = now;
        let locale = self
            .config
            .as_ref()
            .map(|config| config.extra.locale.clone())
            .unwrap_or_default();
        let i18n = I18n::new(&locale);
        let labels = desktop::tray_labels(&i18n, &self.version);
        match desktop::spawn_tray(self.desktop_tx.clone(), labels) {
            Ok(tray) => {
                self.tray = Some(tray);
                self.tray_available = true;
                self.tray_key = format!("{locale}|{}", self.version);
                self.tray_error = None;
                self.tray_error_logged_at = None;
                eprintln!("Gopeed Lite tray icon registered");
            }
            Err(err) => {
                if should_log_tray_error(
                    self.tray_error.as_deref(),
                    self.tray_error_logged_at,
                    &err,
                    now,
                    TRAY_ERROR_LOG_INTERVAL,
                ) {
                    eprintln!("Failed to register tray icon: {err}; will retry");
                    self.tray_error_logged_at = Some(now);
                }
                self.tray_error = Some(err);
            }
        }
    }

    fn refresh_config(&mut self) {
        let Ok(config) = self.api.get_config() else {
            return;
        };
        let locale = config.extra.locale.clone();
        self.config = Some(config);
        let key = format!("{locale}|{}", self.version);
        if key == self.tray_key {
            return;
        }
        if let Some(tray) = &self.tray {
            let i18n = I18n::new(&locale);
            tray.update_labels(desktop::tray_labels(&i18n, &self.version));
        }
        self.tray_key = key;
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
        // Drop the tray first, then the backend (kills the Go sidecar).
        self.tray.take();
        self.sidecar.take();
        let _ = std::fs::remove_file(desktop::service_socket_path());
        let _ = std::fs::remove_file(desktop::gui_socket_path());
        let _ = std::fs::remove_file(desktop::gui_env_path());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_error_logging_logs_first_and_changed_errors_immediately() {
        let start = Instant::now();
        let interval = Duration::from_secs(30);

        assert!(should_log_tray_error(
            None,
            None,
            "ServiceUnknown",
            start,
            interval
        ));
        assert!(should_log_tray_error(
            Some("ServiceUnknown"),
            Some(start),
            "NoReply",
            start + Duration::from_millis(500),
            interval,
        ));
        assert!(should_log_tray_error(
            Some("NoReply"),
            None,
            "NoReply",
            start + Duration::from_millis(500),
            interval,
        ));
    }

    #[test]
    fn tray_error_logging_throttles_repeated_errors() {
        let start = Instant::now();
        let interval = Duration::from_secs(30);
        let error = "ServiceUnknown";

        assert!(!should_log_tray_error(
            Some(error),
            Some(start),
            error,
            start + Duration::from_secs(29),
            interval,
        ));
        assert!(should_log_tray_error(
            Some(error),
            Some(start),
            error,
            start + Duration::from_secs(30),
            interval,
        ));
        assert!(should_log_tray_error(
            Some(error),
            Some(start),
            error,
            start + Duration::from_secs(60),
            interval,
        ));
    }
}
