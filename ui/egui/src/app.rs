use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use egui::{Context, Id, Modal, Rect, pos2, vec2};

use crate::api::{
    ApiClient, Config, Info, Options, Request, Task, TaskRecord, TaskRuntimeStatus,
    aggregate_speeds, task_records_from_api,
};
use crate::desktop::{self, DesktopEvent};
use crate::i18n::I18n;
use crate::theme::Palette;
use crate::ui_desktop;
use crate::widgets::*;
use crate::{ui_create, ui_details, ui_home, ui_settings};

pub const RAIL_WIDTH: f32 = 78.0;
pub const SIDEBAR_WIDTH: f32 = 192.0;
pub const CONTENT_HEADER_HEIGHT: f32 = 48.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TaskFilter {
    Downloading,
    Completed,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsSection {
    Basic,
    Downloads,
    Advanced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProxyMode {
    Follow,
    None,
    Custom,
}

#[derive(Clone)]
pub struct CreateDialog {
    pub open: bool,
    pub url: String,
    pub rename: String,
    pub connections: String,
    pub directory: String,
    pub direct_download: bool,
    pub show_advanced: bool,
    pub http_method: String,
    pub headers: Vec<(String, String)>,
    pub http_body: String,
    pub skip_verify_cert: bool,
    pub proxy_mode: ProxyMode,
    pub proxy_scheme: String,
    pub proxy_host: String,
    pub proxy_port: String,
    pub proxy_user: String,
    pub proxy_pass: String,
    pub checksum_algorithm: String,
    pub checksum_hash: String,
    pub trackers: String,
    pub archive_password: String,
    pub delete_after_extract: bool,
    pub auto_extract: bool,
    pub auto_torrent: bool,
    pub as_default_path: bool,
    pub creating: bool,
    pub selected_files: HashSet<i64>,
    pub resolved_url: String,
}

impl Default for CreateDialog {
    fn default() -> Self {
        Self {
            open: false,
            url: String::new(),
            rename: String::new(),
            connections: "16".to_string(),
            directory: String::new(),
            direct_download: false,
            show_advanced: false,
            http_method: "GET".to_string(),
            headers: vec![("User-Agent".to_string(), String::new())],
            http_body: String::new(),
            skip_verify_cert: false,
            proxy_mode: ProxyMode::Follow,
            proxy_scheme: "http".to_string(),
            proxy_host: String::new(),
            proxy_port: String::new(),
            proxy_user: String::new(),
            proxy_pass: String::new(),
            checksum_algorithm: "md5".to_string(),
            checksum_hash: String::new(),
            trackers: String::new(),
            archive_password: String::new(),
            delete_after_extract: false,
            auto_extract: false,
            auto_torrent: false,
            as_default_path: false,
            creating: false,
            selected_files: HashSet::new(),
            resolved_url: String::new(),
        }
    }
}

pub struct DeleteConfirm {
    pub open: bool,
    pub ids: Vec<String>,
    pub delete_files: bool,
}

pub struct BootstrapData {
    pub info: Option<Info>,
    pub tasks: Vec<Task>,
    pub config: Config,
}

pub enum Msg {
    Bootstrap(Box<Result<BootstrapData, String>>),
    Tasks(Result<Vec<Task>, String>),
    ConfigSaved(Result<(), String>),
    ActionDone(Result<(), String>),
    CreateDone(Result<(), String>),
    UpdateUrlDone(Result<(), String>),
    TaskStatus {
        id: String,
        result: Result<TaskRuntimeStatus, String>,
    },
    TaskStats {
        id: String,
        result: Result<serde_json::Value, String>,
    },
    ProgressStats {
        id: String,
        result: Result<serde_json::Value, String>,
    },
    SystemTheme(bool),
}

/// Captures a notification request in tests without touching the desktop notification daemon.
/// (done, title, body, path, can_open_file)
pub type NotificationRecord = (bool, String, String, String, bool);

pub struct GopeedApp {
    pub api: ApiClient,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    pub info: Option<Info>,
    pub raw_tasks: Vec<Task>,
    pub tasks: Vec<TaskRecord>,
    pub download_speed: i64,
    pub upload_speed: i64,
    pub config: Option<Config>,
    pub i18n: I18n,
    pub page: Page,
    pub settings_section: SettingsSection,
    pub filter: TaskFilter,
    pub search: String,
    pub selected_task_id: Option<String>,
    pub details_tab: usize,
    pub edit_url: Option<String>,
    pub expanded_groups: HashSet<String>,
    pub batch_mode: bool,
    pub batch_selection: HashSet<String>,
    pub create: CreateDialog,
    pub connect_tab: usize,
    pub delete_confirm: DeleteConfirm,
    pub loaded: bool,
    pub tasks_in_flight: bool,
    pub last_poll: Instant,
    pub config_dirty: bool,
    pub config_dirty_at: Option<Instant>,
    pub config_saving: bool,
    pub toast: Option<(String, Instant)>,
    pub system_dark: bool,
    pub selected_task_status: Option<TaskRuntimeStatus>,
    pub selected_task_stats: Option<serde_json::Value>,
    /// Task id of the currently in-flight details status/stats request.
    pub status_in_flight: Option<String>,
    pub task_stats_in_flight: Option<String>,
    pub details_poll_at: Instant,
    pub details_task: Option<String>,
    pub base_ppp: f32,
    pub desktop_tx: Sender<DesktopEvent>,
    pub desktop_rx: Receiver<DesktopEvent>,
    /// False on compositors such as niri that do not implement minimize.
    pub minimize_available: bool,
    pub start_minimized: bool,
    pub startup_applied: bool,
    pub exiting: bool,
    pub window_maximized: bool,
    pub window_state_pending: Option<(f64, f64, bool, Instant)>,
    pub notifications_initialized: bool,
    pub previous_status: HashMap<String, String>,
    pub progress_windows: HashMap<String, bool>,
    pub progress_stats: HashMap<String, serde_json::Value>,
    pub progress_stats_in_flight: HashSet<String>,
    pub progress_poll_at: Instant,
    pub notification_sink: Option<Sender<NotificationRecord>>,
}

impl GopeedApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        api: ApiClient,
        initial_config: Option<Config>,
        initial_urls: Vec<String>,
        desktop_tx: Sender<DesktopEvent>,
        desktop_rx: Receiver<DesktopEvent>,
        start_minimized: bool,
    ) -> Self {
        let (tx, rx) = channel();
        let locale = initial_config
            .as_ref()
            .map(|c| c.extra.locale.clone())
            .unwrap_or_default();
        let i18n = I18n::new(&locale);
        let system_dark = detect_system_dark();
        let saved_maximized = initial_config
            .as_ref()
            .map(|c| c.extra.window_state.is_maximized)
            .unwrap_or(false);
        let minimize_available = desktop::compositor_supports_minimize();
        let app = Self {
            api,
            tx,
            rx,
            info: None,
            raw_tasks: Vec::new(),
            tasks: Vec::new(),
            download_speed: 0,
            upload_speed: 0,
            config: initial_config,
            i18n,
            page: Page::Home,
            settings_section: SettingsSection::Basic,
            filter: TaskFilter::Downloading,
            search: String::new(),
            selected_task_id: None,
            details_tab: 0,
            edit_url: None,
            expanded_groups: HashSet::new(),
            batch_mode: false,
            batch_selection: HashSet::new(),
            create: CreateDialog::default(),
            connect_tab: 0,
            delete_confirm: DeleteConfirm {
                open: false,
                ids: Vec::new(),
                delete_files: false,
            },
            loaded: false,
            tasks_in_flight: false,
            last_poll: Instant::now() - Duration::from_secs(2),
            config_dirty: false,
            config_dirty_at: None,
            config_saving: false,
            toast: None,
            system_dark,
            selected_task_status: None,
            selected_task_stats: None,
            status_in_flight: None,
            task_stats_in_flight: None,
            details_poll_at: Instant::now(),
            details_task: None,
            base_ppp: cc.egui_ctx.pixels_per_point(),
            desktop_tx,
            desktop_rx,
            minimize_available,
            start_minimized,
            startup_applied: false,
            exiting: false,
            window_maximized: saved_maximized,
            window_state_pending: None,
            notifications_initialized: false,
            previous_status: HashMap::new(),
            progress_windows: HashMap::new(),
            progress_stats: HashMap::new(),
            progress_stats_in_flight: HashSet::new(),
            progress_poll_at: Instant::now() - Duration::from_secs(2),
            notification_sink: None,
        };
        let mut app = app;
        if !initial_urls.is_empty() {
            app.open_create_dialog();
            app.create.url = initial_urls.join("\n");
        }
        cc.egui_ctx.request_repaint();
        // Initial bootstrap request.
        let tx = app.tx.clone();
        let api = app.api.clone();
        let ctx = cc.egui_ctx.clone();
        std::thread::spawn(move || {
            let result = (|| {
                let info = api.info().ok();
                let tasks = api.get_tasks()?;
                let config = api.get_config()?;
                Ok(BootstrapData {
                    info,
                    tasks,
                    config,
                })
            })();
            let _ = tx.send(Msg::Bootstrap(Box::new(result)));
            ctx.request_repaint();
        });
        // Follow system light/dark changes while the window stays open.
        let theme_tx = app.tx.clone();
        let theme_ctx = cc.egui_ctx.clone();
        std::thread::spawn(move || {
            let mut last = detect_system_dark();
            loop {
                std::thread::sleep(Duration::from_secs(5));
                let current = detect_system_dark();
                if current != last {
                    last = current;
                    if theme_tx.send(Msg::SystemTheme(current)).is_err() {
                        break;
                    }
                    theme_ctx.request_repaint();
                }
            }
        });
        app
    }

    pub fn spawn<F>(&self, ctx: &Context, f: F)
    where
        F: FnOnce(ApiClient) -> Msg + Send + 'static,
    {
        let tx = self.tx.clone();
        let api = self.api.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f(api));
            ctx.request_repaint();
        });
    }

    pub fn toast(&mut self, message: impl Into<String>) {
        self.toast = Some((message.into(), Instant::now()));
    }

    pub fn is_dark(&self) -> bool {
        let mode = self
            .config
            .as_ref()
            .map(|c| c.extra.theme_mode.as_str())
            .unwrap_or("");
        match mode {
            "dark" => true,
            "light" => false,
            _ => self.system_dark,
        }
    }

    pub fn palette(&self) -> Palette {
        let color_key = self
            .config
            .as_ref()
            .map(|c| c.extra.theme_color.as_str())
            .unwrap_or("green");
        Palette::new(self.is_dark(), color_key)
    }

    pub fn find_task(&self, id: &str) -> Option<TaskRecord> {
        for task in &self.tasks {
            if task.id == id {
                return Some(task.clone());
            }
            for member in &task.members {
                if member.id == id {
                    return Some(member.clone());
                }
            }
        }
        None
    }

    pub fn open_create_dialog(&mut self) {
        let mut dialog = CreateDialog::default();
        if let Some(config) = &self.config {
            dialog.directory = config.download_dir.clone();
            dialog.direct_download = config.extra.default_direct_download;
            if config.protocol_config.http.connections > 0 {
                dialog.connections = config.protocol_config.http.connections.to_string();
            }
            dialog.auto_extract = config.archive.auto_extract;
            dialog.delete_after_extract = config.archive.delete_after_extract;
            dialog.auto_torrent = config.auto_torrent.enable;
        }
        if dialog.url.trim().is_empty()
            && let Some(text) = clipboard_text()
        {
            let trimmed = text.trim();
            if is_clipboard_download_url(trimmed) {
                dialog.url = normalize_task_url(trimmed);
            }
        }
        dialog.open = true;
        self.connect_tab = 0;
        self.create = dialog;
    }

    pub fn open_create_dialog_with_urls(&mut self, urls: Vec<String>) {
        let existing = self.create.open;
        if !existing {
            self.open_create_dialog();
        }
        let mut all = Vec::new();
        if existing {
            all.extend(
                self.create
                    .url
                    .lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.is_empty()),
            );
        }
        for url in urls {
            if !url.trim().is_empty() && !all.iter().any(|u| u == url.trim()) {
                all.push(url.trim().to_string());
            }
        }
        self.create.url = all.join("\n");
        self.create.open = true;
    }

    pub fn request_close_window(&mut self, ctx: &Context) {
        // Closing the window exits only the GUI process. The resident service
        // keeps the backend and tray alive and spawns a new window on demand.
        self.exiting = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    pub fn show_main_window(&self, ctx: &Context) {
        ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus);
    }

    pub fn open_progress_window(&mut self, task_id: String) {
        self.progress_windows.entry(task_id).or_insert(false);
    }

    fn apply_startup_window(&mut self, ctx: &Context) {
        if self.startup_applied {
            return;
        }
        self.startup_applied = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        if self.start_minimized {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        if self.window_maximized {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        }
    }

    pub(crate) fn handle_desktop_events(&mut self, ctx: &Context) {
        let mut events = Vec::new();
        while let Ok(event) = self.desktop_rx.try_recv() {
            events.push(event);
        }
        for event in events {
            match event {
                DesktopEvent::ShowWindow => {
                    self.show_main_window(ctx);
                }
                DesktopEvent::CreateTask => {
                    self.show_main_window(ctx);
                    self.open_create_dialog();
                }
                DesktopEvent::StartAll => {
                    let empty: Vec<String> = Vec::new();
                    self.spawn(ctx, move |api| match api.continue_tasks(&empty) {
                        Ok(()) => Msg::ActionDone(Ok(())),
                        Err(e) => Msg::ActionDone(Err(e)),
                    });
                }
                DesktopEvent::PauseAll => {
                    let empty: Vec<String> = Vec::new();
                    self.spawn(ctx, move |api| match api.pause_tasks(&empty) {
                        Ok(()) => Msg::ActionDone(Ok(())),
                        Err(e) => Msg::ActionDone(Err(e)),
                    });
                }
                DesktopEvent::OpenFolder => {
                    let dir = self
                        .config
                        .as_ref()
                        .map(|c| c.download_dir.clone())
                        .unwrap_or_default();
                    if dir.is_empty() || !desktop::open_path(&dir) {
                        let msg = self.i18n.t_args("unableOpenPath", &[("path", &dir)]);
                        self.toast(msg);
                    }
                }
                DesktopEvent::OpenSettings => {
                    self.show_main_window(ctx);
                    self.page = Page::Settings;
                }
                DesktopEvent::Donate => {
                    desktop::launch_url("https://gopeed.com/docs/donate");
                }
                DesktopEvent::Exit => {
                    self.exiting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                DesktopEvent::IncomingUrls(args) => {
                    let (hidden, urls) = desktop::parse_cli_args(&args);
                    if urls.is_empty() {
                        if !hidden {
                            self.show_main_window(ctx);
                        }
                    } else {
                        self.show_main_window(ctx);
                        self.open_create_dialog_with_urls(urls);
                    }
                }
                DesktopEvent::NotificationAction { action, path } => {
                    let ok = if action == "open-folder" {
                        desktop::reveal_path(&path)
                    } else {
                        desktop::open_path(&path)
                    };
                    if !ok {
                        let key = if action == "open-folder" {
                            "unableLocatePath"
                        } else {
                            "unableOpenPath"
                        };
                        let msg = self.i18n.t_args(key, &[("path", &path)]);
                        self.toast(msg);
                    }
                }
            }
        }
    }

    fn track_window_state(&mut self, ctx: &Context, frame: &eframe::Frame) {
        let some_window = frame.winit_window().cloned();
        let viewport_minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if viewport_minimized {
            return;
        }
        let (width, height, maximized) = if let Some(window) = some_window {
            let size = window.inner_size();
            let scale = window.scale_factor().max(0.1);
            (
                size.width as f64 / scale,
                size.height as f64 / scale,
                window.is_maximized(),
            )
        } else {
            let vp = ctx.input(|i| {
                (
                    i.viewport().inner_rect.map(|r| r.width()).unwrap_or(0.0),
                    i.viewport().inner_rect.map(|r| r.height()).unwrap_or(0.0),
                    i.viewport().maximized.unwrap_or(false),
                )
            });
            if vp.0 <= 0.0 || vp.1 <= 0.0 {
                return;
            }
            (vp.0 as f64, vp.1 as f64, vp.2)
        };
        if width < 200.0 || height < 150.0 {
            return;
        }
        self.window_maximized = maximized;
        match self.window_state_pending {
            Some((pw, ph, pm, at))
                if (pw - width).abs() < 1.0 && (ph - height).abs() < 1.0 && pm == maximized =>
            {
                if at.elapsed() >= Duration::from_millis(500) {
                    if let Some(config) = &mut self.config {
                        let ws = &mut config.extra.window_state;
                        if ws.width != Some(width)
                            || ws.height != Some(height)
                            || ws.is_maximized != maximized
                        {
                            ws.width = Some(width);
                            ws.height = Some(height);
                            ws.is_maximized = maximized;
                            self.mark_config_dirty();
                        }
                    }
                    self.window_state_pending = None;
                }
            }
            _ => {
                self.window_state_pending = Some((width, height, maximized, Instant::now()));
            }
        }
    }

    pub fn submit_create(&mut self, ctx: &Context) {
        let d = self.create.clone();
        let urls: Vec<String> = d
            .url
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .map(|u| normalize_task_url(&u))
            .collect();
        if urls.is_empty() {
            self.toast(self.i18n.t("downloadLinkValid"));
            return;
        }
        if d.proxy_mode == ProxyMode::Custom && d.proxy_host.trim().is_empty() {
            self.toast(self.i18n.t("serverRequired"));
            return;
        }
        if !d.checksum_hash.trim().is_empty() && urls.len() <= 1 {
            let expected = match d.checksum_algorithm.as_str() {
                "md5" => 32,
                "sha1" => 40,
                "sha256" => 64,
                _ => 0,
            };
            let hash = d.checksum_hash.trim();
            if expected > 0 && hash.len() != expected {
                let msg = self.i18n.t_args(
                    "checksumInvalidLength",
                    &[
                        ("algorithm", d.checksum_algorithm.to_uppercase().as_str()),
                        ("length", &expected.to_string()),
                    ],
                );
                self.toast(msg);
                return;
            }
            if !hash.chars().all(|c| c.is_ascii_hexdigit()) {
                self.toast(self.i18n.t("checksumInvalidHex"));
                return;
            }
        }
        self.create.creating = true;
        let config = self.config.clone();
        self.spawn(ctx, move |api| {
            let result = (|| -> Result<(), String> {
                for url in &urls {
                    let protocol = task_protocol(url);
                    let mut headers = std::collections::HashMap::new();
                    for (k, v) in &d.headers {
                        let key = k.trim();
                        if !key.is_empty() && !v.trim().is_empty() {
                            headers.insert(key.to_string(), v.trim().to_string());
                        }
                    }
                    let extra = match protocol.as_deref() {
                        Some("http") => {
                            if !headers.is_empty() || d.http_method != "GET" || !d.http_body.is_empty() {
                                Some(serde_json::json!({
                                    "method": d.http_method,
                                    "header": headers,
                                    "body": d.http_body,
                                }))
                            } else {
                                None
                            }
                        }
                        Some("bt") => {
                            let trackers: Vec<String> = d
                                .trackers
                                .lines()
                                .map(|l| l.trim().to_string())
                                .filter(|l| !l.is_empty())
                                .collect();
                            if trackers.is_empty() {
                                None
                            } else {
                                Some(serde_json::json!({"trackers": trackers}))
                            }
                        }
                        _ => None,
                    };
                    let mut proxy = match d.proxy_mode {
                        ProxyMode::Follow => Some(serde_json::json!({"mode": "follow"})),
                        ProxyMode::None => Some(serde_json::json!({"mode": "none"})),
                        ProxyMode::Custom => {
                            let mut host = d.proxy_host.trim().to_string();
                            let port = d.proxy_port.trim();
                            if !port.is_empty() {
                                host = format!("{host}:{port}");
                            }
                            Some(serde_json::json!({
                                "mode": "custom",
                                "scheme": d.proxy_scheme,
                                "host": host,
                                "usr": d.proxy_user.trim(),
                                "pwd": d.proxy_pass,
                            }))
                        }
                    };
                    if d.proxy_mode == ProxyMode::Follow {
                        proxy = None;
                    }
                    let req = Request {
                        raw_url: String::new(),
                        url: url.to_string(),
                        extra,
                        labels: None,
                        proxy,
                        skip_verify_cert: d.skip_verify_cert,
                    };
                    let connections: i64 = d.connections.trim().parse().unwrap_or(0);
                    let checksum = if urls.len() <= 1 && !d.checksum_hash.trim().is_empty() {
                        Some(serde_json::json!({
                            "algorithm": d.checksum_algorithm,
                            "expected": d.checksum_hash.trim(),
                        }))
                    } else {
                        None
                    };
                    let opts_extra = serde_json::json!({
                        "connections": if protocol.as_deref() == Some("ftp") { connections.clamp(0, 4) } else { connections },
                        "autoTorrent": d.auto_torrent,
                        "deleteTorrentAfterDownload": false,
                        "autoExtract": d.auto_extract,
                        "archivePassword": d.archive_password,
                        "deleteAfterExtract": d.delete_after_extract,
                        "checksum": checksum,
                    });
                    let opts = Options {
                        size: 0,
                        name: if urls.len() == 1 { d.rename.trim().to_string() } else { String::new() },
                        path: d.directory.trim().to_string(),
                        as_default_path: d.as_default_path,
                        skip_auto_categorize: false,
                        select_files: if d.resolved_url == *url {
                            let mut files: Vec<i64> = d.selected_files.iter().copied().collect();
                            files.sort_unstable();
                            if files.is_empty() { Vec::new() } else { files }
                        } else {
                            Vec::new()
                        },
                        extra: Some(opts_extra),
                    };
                    if d.direct_download {
                        api.create_task("", &req, &opts)?;
                    } else {
                        let resolved = api.resolve(&req)?;
                        if resolved.id.is_empty() {
                            api.create_task("", &req, &opts)?;
                        } else {
                            api.create_task(&resolved.id, &req, &opts)?;
                        }
                    }
                }
                if d.as_default_path && !d.directory.trim().is_empty()
                    && let Some(mut config) = config
                        && config.download_dir != d.directory.trim() {
                            config.download_dir = d.directory.trim().to_string();
                            let _ = api.put_config(&config);
                        }
                Ok(())
            })();
            Msg::CreateDone(result)
        });
    }

    pub fn request_refresh(&mut self, ctx: &Context) {
        if !self.loaded || self.tasks_in_flight {
            return;
        }
        self.tasks_in_flight = true;
        self.spawn(ctx, |api| match api.get_tasks() {
            Ok(tasks) => Msg::Tasks(Ok(tasks)),
            Err(e) => Msg::Tasks(Err(e)),
        });
    }

    pub fn pause_task(&mut self, ctx: &Context, id: String) {
        self.spawn(ctx, move |api| match api.pause_task(&id) {
            Ok(()) => Msg::ActionDone(Ok(())),
            Err(e) => Msg::ActionDone(Err(e)),
        });
    }

    pub fn resume_task(&mut self, ctx: &Context, id: String) {
        self.spawn(ctx, move |api| match api.continue_task(&id) {
            Ok(()) => Msg::ActionDone(Ok(())),
            Err(e) => Msg::ActionDone(Err(e)),
        });
    }

    pub fn pause_many(&mut self, ctx: &Context, ids: Vec<String>) {
        if ids.is_empty() {
            return;
        }
        self.spawn(ctx, move |api| match api.pause_tasks(&ids) {
            Ok(()) => Msg::ActionDone(Ok(())),
            Err(e) => Msg::ActionDone(Err(e)),
        });
    }

    pub fn resume_many(&mut self, ctx: &Context, ids: Vec<String>) {
        if ids.is_empty() {
            return;
        }
        self.spawn(ctx, move |api| match api.continue_tasks(&ids) {
            Ok(()) => Msg::ActionDone(Ok(())),
            Err(e) => Msg::ActionDone(Err(e)),
        });
    }

    pub fn ask_delete(&mut self, ids: Vec<String>) {
        if ids.is_empty() {
            return;
        }
        self.delete_confirm = DeleteConfirm {
            open: true,
            ids,
            delete_files: !self
                .config
                .as_ref()
                .map(|c| c.extra.last_delete_task_keep)
                .unwrap_or(true),
        };
    }

    pub fn confirm_delete(&mut self, ctx: &Context) {
        let ids = self.delete_confirm.ids.clone();
        let force = self.delete_confirm.delete_files;
        self.delete_confirm.open = false;
        if let Some(config) = &mut self.config {
            config.extra.last_delete_task_keep = !force;
            self.config_dirty = true;
            self.config_dirty_at = Some(Instant::now());
        }
        self.spawn(ctx, move |api| {
            let result = if ids.len() == 1 {
                api.delete_task(&ids[0], force)
            } else {
                api.delete_tasks(&ids, force)
            };
            match result {
                Ok(()) => Msg::ActionDone(Ok(())),
                Err(e) => Msg::ActionDone(Err(e)),
            }
        });
    }

    pub fn update_task_url(&mut self, ctx: &Context, id: String, url: String) {
        let headers = self
            .find_task(&id)
            .map(|t| t.request_headers)
            .unwrap_or_default();
        let req = Request {
            url: url.clone(),
            raw_url: String::new(),
            extra: if headers.is_empty() {
                None
            } else {
                Some(serde_json::json!({"method": "GET", "header": headers, "body": ""}))
            },
            ..Request::default()
        };
        self.spawn(ctx, move |api| {
            match api
                .patch_task(&id, &req)
                .and_then(|_| api.continue_task(&id))
            {
                Ok(()) => Msg::UpdateUrlDone(Ok(())),
                Err(e) => Msg::UpdateUrlDone(Err(e)),
            }
        });
    }

    pub fn open_storage(&mut self, path: &str) {
        if path.is_empty() {
            return;
        }
        if !desktop::reveal_path(path) {
            let msg = self.i18n.t_args("unableLocatePath", &[("path", path)]);
            self.toast(msg);
        }
    }

    pub fn mark_config_dirty(&mut self) {
        self.config_dirty = true;
        self.config_dirty_at = Some(Instant::now());
    }

    pub fn maybe_save_config(&mut self, ctx: &Context) {
        if self.config_dirty
            && !self.config_saving
            && self
                .config_dirty_at
                .map(|t| t.elapsed() >= Duration::from_millis(450))
                .unwrap_or(false)
            && let Some(config) = self.config.clone()
        {
            self.config_saving = true;
            self.config_dirty = false;
            self.spawn(ctx, move |api| match api.put_config(&config) {
                Ok(()) => Msg::ConfigSaved(Ok(())),
                Err(e) => Msg::ConfigSaved(Err(e)),
            });
        }
    }

    pub fn visible_tasks(&self) -> Vec<TaskRecord> {
        let query = self.search.trim().to_lowercase();
        let mut list = Vec::new();
        for task in &self.tasks {
            let matches_filter = match self.filter {
                TaskFilter::Downloading => {
                    task.status == crate::api::TaskStatus::Downloading
                        || task.status == crate::api::TaskStatus::Paused
                }
                TaskFilter::Completed => task.status == crate::api::TaskStatus::Completed,
                TaskFilter::Failed => task.status == crate::api::TaskStatus::Failed,
            };
            if !matches_filter {
                continue;
            }
            if !task.matches_search(&query) {
                continue;
            }
            list.push(task.clone());
        }
        list
    }

    pub fn handle_messages(&mut self, ctx: &Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Bootstrap(result) => match *result {
                    Ok(data) => {
                        self.info = data.info;
                        self.apply_tasks(data.tasks);
                        let locale = data.config.extra.locale.clone();
                        self.i18n.set_locale(&locale);
                        self.config = Some(data.config);
                        self.loaded = true;
                        self.last_poll = Instant::now();
                    }
                    Err(e) => {
                        self.toast(e);
                    }
                },
                Msg::Tasks(result) => {
                    self.tasks_in_flight = false;
                    match result {
                        Ok(tasks) => self.apply_tasks(tasks),
                        Err(e) => {
                            if self.tasks.is_empty() {
                                self.toast(e);
                            }
                        }
                    }
                }
                Msg::ConfigSaved(result) => {
                    self.config_saving = false;
                    if let Err(e) = result {
                        self.toast(e);
                    }
                }
                Msg::ActionDone(result) => match result {
                    Ok(()) => {
                        self.request_refresh(ctx);
                    }
                    Err(e) => self.toast(e),
                },
                Msg::CreateDone(result) => {
                    self.create.creating = false;
                    match result {
                        Ok(()) => {
                            let directory = self.create.directory.trim().to_string();
                            if self.create.as_default_path
                                && !directory.is_empty()
                                && let Some(config) = &mut self.config
                            {
                                config.download_dir = directory;
                            }
                            if let Some(config) = &mut self.config {
                                for url in self.create.url.lines() {
                                    let url = url.trim().to_string();
                                    if url.is_empty() {
                                        continue;
                                    }
                                    config.extra.create_history.retain(|entry| entry != &url);
                                    config.extra.create_history.insert(0, url);
                                }
                                config.extra.create_history.truncate(30);
                            }
                            self.create.open = false;
                            self.filter = TaskFilter::Downloading;
                            self.page = Page::Home;
                            self.request_refresh(ctx);
                        }
                        Err(e) => self.toast(e),
                    }
                }
                Msg::UpdateUrlDone(result) => match result {
                    Ok(()) => {
                        self.edit_url = None;
                        self.request_refresh(ctx);
                    }
                    Err(e) => self.toast(e),
                },
                Msg::TaskStatus { id, result } => {
                    if self.status_in_flight.as_deref() == Some(id.as_str()) {
                        self.status_in_flight = None;
                    }
                    if self.selected_task_id.as_deref() == Some(id.as_str())
                        && let Ok(status) = result
                    {
                        self.selected_task_status = Some(status);
                    }
                }
                Msg::TaskStats { id, result } => {
                    if self.task_stats_in_flight.as_deref() == Some(id.as_str()) {
                        self.task_stats_in_flight = None;
                    }
                    if self.selected_task_id.as_deref() == Some(id.as_str())
                        && let Ok(stats) = result
                    {
                        self.selected_task_stats = Some(stats);
                    }
                }
                Msg::ProgressStats { id, result } => {
                    self.progress_stats_in_flight.remove(&id);
                    if let Ok(stats) = result {
                        self.progress_stats.insert(id, stats);
                    }
                }
                Msg::SystemTheme(dark) => {
                    self.system_dark = dark;
                }
            }
        }
    }

    pub(crate) fn apply_tasks(&mut self, tasks: Vec<Task>) {
        let (down, up) = aggregate_speeds(&tasks);
        self.download_speed = down;
        self.upload_speed = up;
        let records = task_records_from_api(&tasks);
        if self.notifications_initialized {
            let enabled = self
                .config
                .as_ref()
                .map(|c| c.extra.desktop_notification)
                .unwrap_or(false);
            if enabled {
                for task in &tasks {
                    let Some(prev) = self.previous_status.get(&task.id) else {
                        continue;
                    };
                    let changed_done = prev != "done" && task.status == "done";
                    let changed_error = prev != "error" && task.status == "error";
                    if !changed_done && !changed_error {
                        continue;
                    }
                    let record = records
                        .iter()
                        .find(|r| r.id == task.id)
                        .cloned()
                        .unwrap_or_else(|| TaskRecord::from_api(task));
                    let title = if changed_done {
                        self.i18n.t("notificationTaskDone")
                    } else {
                        self.i18n.t("notificationTaskError")
                    };
                    let name = if record.name.is_empty() {
                        task.name.clone()
                    } else {
                        record.name.clone()
                    };
                    let can_open_file = changed_done && !record.is_folder && !record.is_group;
                    if let Some(sink) = &self.notification_sink {
                        let _ = sink.send((
                            changed_done,
                            title,
                            name,
                            record.storage_path.clone(),
                            can_open_file,
                        ));
                    } else {
                        desktop::send_task_notification(
                            self.desktop_tx.clone(),
                            changed_done,
                            title,
                            name,
                            record.storage_path.clone(),
                            can_open_file,
                            desktop::NotificationLabels {
                                open_file: self.i18n.t("openFile"),
                                open_folder: self.i18n.t("openFolder"),
                                show: self.i18n.t("show"),
                            },
                        );
                    }
                }
            }
        }
        let mut statuses = HashMap::new();
        for task in &tasks {
            statuses.insert(task.id.clone(), task.status.clone());
        }
        self.previous_status = statuses;
        self.notifications_initialized = true;
        self.tasks = records;
        self.raw_tasks = tasks;
        if let Some(selected) = &self.selected_task_id
            && self.find_task(selected).is_none()
        {
            self.selected_task_id = None;
        }
        let ids: HashSet<String> = self.tasks.iter().map(|t| t.id.clone()).collect();
        self.progress_windows.retain(|id, _| ids.contains(id));
        self.progress_stats.retain(|id, _| ids.contains(id));
    }
}

thread_local! {
    static CLIPBOARD_OVERRIDE: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
}

fn clipboard_text() -> Option<String> {
    #[cfg(test)]
    {
        CLIPBOARD_OVERRIDE.with(|value| value.borrow().clone())
    }
    #[cfg(not(test))]
    {
        let mut clipboard = arboard::Clipboard::new().ok()?;
        clipboard.get_text().ok()
    }
}

#[cfg(test)]
pub(crate) fn set_clipboard_override(text: Option<&str>) {
    CLIPBOARD_OVERRIDE.with(|value| {
        *value.borrow_mut() = text.map(|s| s.to_string());
    });
}

pub(crate) fn is_clipboard_download_url(text: &str) -> bool {
    if text.is_empty() || text.chars().any(|c| c.is_whitespace()) {
        // Local paths can contain spaces; validate below.
        if !std::path::Path::new(text).is_file() {
            return false;
        }
    }
    let lower = text.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("magnet:")
        || lower.starts_with("ed2k:")
        || lower.starts_with("ftp://")
        || lower.starts_with("ftps://")
        || lower.starts_with("ftp.es://")
    {
        return true;
    }
    if text.len() == 40 && text.chars().all(|c| c.is_ascii_hexdigit()) {
        return true;
    }
    std::path::Path::new(text).is_file() && text.to_lowercase().ends_with(".torrent")
}

pub(crate) fn resolve_startup_mode(
    config: Option<&Config>,
    hidden_arg: bool,
    has_urls: bool,
    tray_available: bool,
) -> &'static str {
    if hidden_arg {
        return if tray_available { "tray" } else { "normal" };
    }
    if has_urls {
        return "normal";
    }
    let configured = config.map(|c| c.extra.startup_mode()).unwrap_or("normal");
    match configured {
        "minimized" => "minimized",
        "tray" if tray_available => "tray",
        _ => "normal",
    }
}

pub fn normalize_task_url(url: &str) -> String {
    let trimmed = url.trim();
    if trimmed.len() == 40 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        return format!("magnet:?xt=urn:btih:{trimmed}");
    }
    trimmed.to_string()
}

pub fn task_protocol(url: &str) -> Option<String> {
    let upper = url.trim().to_uppercase();
    if upper.starts_with("HTTP:") || upper.starts_with("HTTPS:") {
        Some("http".to_string())
    } else if upper.starts_with("FTP:") || upper.starts_with("FTPS:") || upper.starts_with("FTPES:")
    {
        Some("ftp".to_string())
    } else if upper.starts_with("MAGNET:") || upper.ends_with(".TORRENT") {
        Some("bt".to_string())
    } else if upper.starts_with("ED2K:") {
        Some("ed2k".to_string())
    } else {
        None
    }
}

fn detect_system_dark() -> bool {
    if let Ok(theme) = std::env::var("GTK_THEME") {
        let lower = theme.to_lowercase();
        if lower.contains("dark") {
            return true;
        }
        if lower.contains("light") {
            return false;
        }
    }
    if let Some(value) = command_stdout(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "color-scheme"],
    ) && let Some(dark) = parse_color_scheme_preference(&value)
    {
        return dark;
    }
    if let Some(value) = command_stdout(
        "gdbus",
        &[
            "call",
            "--session",
            "--dest",
            "org.freedesktop.portal.Desktop",
            "--object-path",
            "/org/freedesktop/portal/desktop",
            "--method",
            "org.freedesktop.portal.Settings.Read",
            "org.freedesktop.appearance",
            "color-scheme",
        ],
    ) && let Some(dark) = parse_portal_color_scheme(&value)
    {
        return dark;
    }
    if let Some(value) = command_stdout(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "gtk-theme"],
    ) && let Some(dark) = gtk_theme_is_dark(&value)
    {
        return dark;
    }
    gtk_settings_files_dark().unwrap_or(false)
}

fn command_stdout(program: &str, args: &[&str]) -> Option<String> {
    let output = std::process::Command::new(program)
        .args(args)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).to_string())
}

pub(crate) fn parse_color_scheme_preference(value: &str) -> Option<bool> {
    let lower = value.to_lowercase();
    if lower.contains("prefer-dark") {
        Some(true)
    } else if lower.contains("prefer-light") {
        Some(false)
    } else {
        None
    }
}

pub(crate) fn parse_portal_color_scheme(value: &str) -> Option<bool> {
    let rest = value.split("uint32").nth(1)?;
    let number: u32 = rest
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .parse()
        .ok()?;
    match number {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

pub(crate) fn gtk_theme_is_dark(value: &str) -> Option<bool> {
    let lower = value.trim().trim_matches('\'').to_lowercase();
    if lower.contains("dark") {
        Some(true)
    } else if lower.contains("light") {
        Some(false)
    } else {
        None
    }
}

fn gtk_settings_files_dark() -> Option<bool> {
    let config_dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".config"))
        })?;
    let mut saw_settings = false;
    let mut explicit_light = false;
    for rel in ["gtk-4.0/settings.ini", "gtk-3.0/settings.ini"] {
        let Ok(text) = std::fs::read_to_string(config_dir.join(rel)) else {
            continue;
        };
        saw_settings = true;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim().to_ascii_lowercase().as_str() {
                "gtk-theme-name" => {
                    if let Some(dark) = gtk_theme_is_dark(value) {
                        if dark {
                            return Some(true);
                        }
                        explicit_light = true;
                    }
                }
                "gtk-application-prefer-dark-theme" => match value.to_ascii_lowercase().as_str() {
                    "1" | "true" | "yes" | "on" => return Some(true),
                    "0" | "false" | "no" | "off" => explicit_light = true,
                    _ => {}
                },
                _ => {}
            }
        }
    }
    if saw_settings && explicit_light {
        Some(false)
    } else {
        None
    }
}

impl eframe::App for GopeedApp {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.apply_startup_window(ctx);
        self.handle_desktop_events(ctx);
        self.handle_messages(ctx);

        // Poll tasks once per second, matching the original client.
        if self.loaded && self.last_poll.elapsed() >= Duration::from_secs(1) {
            self.last_poll = Instant::now();
            self.request_refresh(ctx);
        }
        // Poll runtime status and stats while the statistics tab is open.
        // The original client refreshes these every 2 seconds; gate both
        // requests with a timer and per-request in-flight guards so the peers
        // list is not re-fetched on every repaint.
        const DETAILS_POLL_INTERVAL: Duration = Duration::from_secs(2);
        if self.details_task != self.selected_task_id {
            self.details_task = self.selected_task_id.clone();
            self.selected_task_status = None;
            self.selected_task_stats = None;
            self.status_in_flight = None;
            self.task_stats_in_flight = None;
            self.details_poll_at = Instant::now() - DETAILS_POLL_INTERVAL;
        }
        if let Some(id) = self.selected_task_id.clone() {
            if self.details_tab == 2 && self.details_poll_at.elapsed() >= DETAILS_POLL_INTERVAL {
                self.details_poll_at = Instant::now();
                if self.status_in_flight.is_none() {
                    self.status_in_flight = Some(id.clone());
                    let id2 = id.clone();
                    self.spawn(ctx, move |api| {
                        let result = api.get_task_status(&id2);
                        Msg::TaskStatus { id: id2, result }
                    });
                }
                if self.task_stats_in_flight.is_none() {
                    self.task_stats_in_flight = Some(id.clone());
                    let id2 = id.clone();
                    self.spawn(ctx, move |api| {
                        let result = api.get_task_stats(&id2);
                        Msg::TaskStats { id: id2, result }
                    });
                }
            }
        } else {
            self.selected_task_status = None;
            self.selected_task_stats = None;
        }

        if !self.progress_windows.is_empty()
            && self.progress_poll_at.elapsed() >= Duration::from_secs(1)
        {
            self.progress_poll_at = Instant::now();
            for id in self.progress_windows.keys().cloned().collect::<Vec<_>>() {
                if self.progress_stats_in_flight.insert(id.clone()) {
                    let id2 = id.clone();
                    self.spawn(ctx, move |api| {
                        let result = api.get_task_stats(&id2);
                        Msg::ProgressStats { id: id2, result }
                    });
                }
            }
        }

        self.maybe_save_config(ctx);
        self.track_window_state(ctx, frame);
        ctx.request_repaint_after(Duration::from_millis(200));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw_ui(ui);
    }
}

impl GopeedApp {
    pub fn draw_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let ctx = &ctx;

        // Apply the configured interface scale relative to the platform DPI.
        if let Some(config) = &self.config {
            let percent = config.extra.ui_scale_percent.clamp(50, 200) as f32;
            let target = self.base_ppp * percent / 100.0;
            if (ctx.pixels_per_point() - target).abs() > 0.01 {
                ctx.set_pixels_per_point(target);
            }
        }

        let palette = self.palette();
        palette.apply(ctx);

        // Drag & drop .torrent files / links onto the window.
        let dropped: Vec<String> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_string_lossy().to_string())
                .collect()
        });
        if !dropped.is_empty() {
            if dropped.len() == 1 && dropped[0].to_lowercase().ends_with(".torrent") {
                if !self.create.open {
                    self.open_create_dialog();
                }
                self.create.url = dropped[0].clone();
            } else {
                self.open_create_dialog_with_urls(dropped);
            }
        }

        // Global keyboard shortcut: Esc closes dialogs / drawer.
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.delete_confirm.open {
                self.delete_confirm.open = false;
            } else if self.create.open {
                self.create.open = false;
            } else if self.selected_task_id.is_some() {
                self.selected_task_id = None;
            }
        }

        // Desktop window title bar (custom frameless chrome).
        egui::Panel::top("window_titlebar")
            .exact_size(ui_desktop::WINDOW_HEADER_HEIGHT)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(palette.bg))
            .show(ui, |ui| {
                let header = ui_desktop::window_header(
                    ui,
                    ctx,
                    &palette,
                    None,
                    self.minimize_available,
                    true,
                    self.window_maximized,
                );
                if header.close_clicked {
                    self.request_close_window(ctx);
                }
            });

        // Primary rail: 78 px wide, full height below the title bar.
        egui::Panel::left("primary_rail")
            .exact_size(RAIL_WIDTH)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(palette.rail_bg))
            .show(ui, |ui| {
                ui_home::primary_rail(ui, self, &palette);
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(palette.bg))
            .show(ui, |ui| match self.page {
                Page::Home => ui_home::home_page(ui, ctx, self, &palette),
                Page::Settings => ui_settings::settings_page(ui, ctx, self, &palette),
            });

        // Task details drawer overlays the right side of the home content area.
        if self.page == Page::Home && self.selected_task_id.is_some() {
            ui_details::task_details_drawer(ctx, self, &palette);
        }

        // Create task child window (desktop).
        if self.create.open {
            ui_create::create_window(ctx, self);
        }

        // Download progress child windows (desktop).
        if !self.progress_windows.is_empty() {
            ui_desktop::progress_windows(ctx, self);
        }

        // Delete confirmation modal.
        if self.delete_confirm.open {
            self.show_delete_confirm(ctx, &palette);
        }

        // Toast message.
        if let Some((message, at)) = &self.toast {
            if at.elapsed() > Duration::from_secs(3) {
                self.toast = None;
            } else {
                let screen = ctx.content_rect();
                let rect = Rect::from_center_size(
                    pos2(screen.center().x, screen.bottom() - 48.0),
                    vec2(360.0, 36.0),
                );
                let painter = ctx.layer_painter(egui::LayerId::new(
                    egui::Order::Tooltip,
                    Id::unique("toast"),
                ));
                painter.rect_filled(rect, egui::CornerRadius::same(8), palette.primary_action_bg);
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    message.clone(),
                    egui::FontId::proportional(13.0),
                    palette.primary_action_fg,
                );
            }
        }

        ctx.request_repaint_after(Duration::from_millis(120));
    }
}

impl GopeedApp {
    fn show_delete_confirm(&mut self, ctx: &Context, palette: &Palette) {
        let count = self.delete_confirm.ids.len();
        let title = if count <= 1 {
            if self.i18n.is_zh() {
                "删除任务？".to_string()
            } else {
                "Delete task?".to_string()
            }
        } else if self.i18n.is_zh() {
            format!("删除 {count} 个任务？")
        } else {
            format!("Delete {count} tasks?")
        };
        let mut open = true;
        let modal = Modal::new(Id::unique("delete_confirm")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(
                egui::RichText::new(title)
                    .size(16.0)
                    .strong()
                    .color(palette.text_primary),
            );
            ui.add_space(10.0);
            egui::Frame::new()
                .fill(if self.delete_confirm.delete_files {
                    palette.error.gamma_multiply(0.08)
                } else {
                    palette.surface_soft
                })
                .stroke(egui::Stroke::new(
                    1.0,
                    if self.delete_confirm.delete_files {
                        palette.error.gamma_multiply(0.35)
                    } else {
                        palette.border
                    },
                ))
                .corner_radius(egui::CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(self.i18n.t("deleteTaskTip"))
                                .color(palette.text_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            toggle_switch(ui, &mut self.delete_confirm.delete_files, palette);
                        });
                    });
                });
            ui.add_space(14.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let delete = egui::Button::new(
                    egui::RichText::new(self.i18n.t("delete")).color(egui::Color32::WHITE),
                )
                .fill(palette.error)
                .stroke(egui::Stroke::NONE)
                .corner_radius(egui::CornerRadius::same(4))
                .min_size(vec2(100.0, 34.0));
                if ui.add(delete).clicked() {
                    self.confirm_delete(ctx);
                    open = false;
                }
                if secondary_button(ui, &self.i18n.t("cancel"), palette).clicked() {
                    open = false;
                }
            });
        });
        if !open || modal.backdrop_response.clicked() {
            self.delete_confirm.open = false;
        }
    }
}

#[cfg(test)]
pub(crate) mod ui_smoke_tests {
    use super::*;
    use crate::api::{FileInfo, Meta, Progress, Resource, Sidecar, TaskError, TaskGroup};

    pub(crate) fn sample_task(
        id: &str,
        name: &str,
        status: &str,
        downloaded: i64,
        total: i64,
    ) -> Task {
        Task {
            id: id.to_string(),
            name: name.to_string(),
            protocol: "http".to_string(),
            meta: Meta {
                req: Request {
                    url: format!("https://example.com/{name}"),
                    raw_url: format!("https://example.com/{name}"),
                    ..Request::default()
                },
                res: Some(Resource {
                    name: String::new(),
                    size: total,
                    files: vec![FileInfo {
                        name: name.to_string(),
                        path: String::new(),
                        size: total,
                        req: None,
                    }],
                    ..Resource::default()
                }),
                opts: Options {
                    path: "/tmp".to_string(),
                    ..Options::default()
                },
            },
            status: status.to_string(),
            error: if status == "error" {
                Some(TaskError {
                    code: "test".to_string(),
                    detail: "simulated failure".to_string(),
                })
            } else {
                None
            },
            progress: Progress {
                downloaded,
                speed: if status == "running" { 1024 } else { 0 },
                ..Progress::default()
            },
            created_at: "2026-01-01T00:00:00Z".to_string(),
            updated_at: "2026-01-01T00:00:01Z".to_string(),
            ..Task::default()
        }
    }

    pub(crate) fn sample_app() -> GopeedApp {
        let (tx, rx) = channel();
        let (desktop_tx, desktop_rx) = channel::<DesktopEvent>();
        let raw_tasks = vec![
            sample_task("t1", "alpha.bin", "running", 512, 1024),
            sample_task("t2", "beta.zip", "done", 2048, 2048),
            sample_task("t3", "gamma.iso", "error", 0, 4096),
            {
                let mut child = sample_task("g1-child", "movie.mp4", "running", 100, 1000);
                child.parent_id = "g1".to_string();
                child.group = Some(TaskGroup {
                    id: "g1".to_string(),
                    name: "folder".to_string(),
                    path: "/tmp/folder".to_string(),
                    created_at: "2026-01-01T00:00:00Z".to_string(),
                });
                child
            },
        ];
        let tasks = task_records_from_api(&raw_tasks);
        let mut config = Config {
            max_running: 5,
            download_dir: "/tmp/downloads".to_string(),
            ..Config::default()
        };
        config.protocol_config.http.connections = 16;
        config.extra.theme_color = "green".to_string();
        config.webhook.urls = vec!["https://example.com/hook".to_string()];
        config.script.paths = vec!["/tmp/hook.sh".to_string()];
        config.github_mirror.mirrors.push(crate::api::GithubMirror {
            mirror_type: "ghProxy".to_string(),
            url: "https://mirror.example.com".to_string(),
            is_built_in: false,
            is_deleted: false,
        });
        GopeedApp {
            api: ApiClient::new("http://127.0.0.1:1".to_string()),
            tx,
            rx,
            info: None,
            raw_tasks,
            tasks,
            download_speed: 2048,
            upload_speed: 128,
            config: Some(config),
            i18n: I18n::new("en"),
            page: Page::Home,
            settings_section: SettingsSection::Basic,
            filter: TaskFilter::Downloading,
            search: String::new(),
            selected_task_id: None,
            details_tab: 0,
            edit_url: None,
            expanded_groups: HashSet::from(["g1".to_string()]),
            batch_mode: false,
            batch_selection: HashSet::new(),
            create: CreateDialog::default(),
            connect_tab: 0,
            delete_confirm: DeleteConfirm {
                open: false,
                ids: Vec::new(),
                delete_files: false,
            },
            loaded: true,
            tasks_in_flight: false,
            last_poll: Instant::now(),
            config_dirty: false,
            config_dirty_at: None,
            config_saving: false,
            toast: None,
            system_dark: true,
            selected_task_status: Some(TaskRuntimeStatus::default()),
            selected_task_stats: Some(
                serde_json::json!({"snapshot": {"connections": [{"downloaded": 10, "total": 20, "completed": false, "failed": false, "retryTimes": 0}]}, "runtime": {}}),
            ),
            status_in_flight: None,
            task_stats_in_flight: None,
            details_poll_at: Instant::now(),
            details_task: None,
            base_ppp: 1.0,
            desktop_tx,
            desktop_rx,
            minimize_available: true,
            start_minimized: false,
            startup_applied: true,
            exiting: false,
            window_maximized: false,
            window_state_pending: None,
            notifications_initialized: true,
            previous_status: HashMap::new(),
            progress_windows: HashMap::new(),
            progress_stats: HashMap::new(),
            progress_stats_in_flight: HashSet::new(),
            progress_poll_at: Instant::now(),
            notification_sink: None,
        }
    }

    fn render(app: &mut GopeedApp, width: f32, height: f32) {
        let mut harness = egui_kittest::Harness::builder()
            .with_size(vec2(width, height))
            .with_max_steps(8)
            .with_accessibility_check(false)
            .allow_missing_glyphs()
            .build_ui_state(|ui, app: &mut &mut GopeedApp| app.draw_ui(ui), app);
        harness.step();
    }

    #[test]
    fn create_dialog_submits_resolved_download() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                let payload = b"ui create flow payload";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
                    payload.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.write_all(payload);
            }
        });

        let storage =
            std::env::temp_dir().join(format!("gopeed-ui-create-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&storage);
        let (_sidecar, url) = Sidecar::spawn(Some(storage.clone())).expect("spawn backend");
        let api = ApiClient::new(url.clone());
        let result = (|| -> Result<(), String> {
            let mut app = sample_app();
            app.api = api.clone();
            app.tasks.clear();
            app.raw_tasks.clear();
            let mut config = api.get_config()?;
            config.download_dir = storage.display().to_string();
            config.max_running = 3;
            api.put_config(&config)?;
            app.config = Some(config);
            app.loaded = true;
            app.open_create_dialog();
            app.create.url = format!("http://{addr}/created.bin");
            app.create.directory = storage.display().to_string();
            app.create.rename = "created-download.bin".to_string();
            app.create.direct_download = false;
            let ctx = egui::Context::default();
            app.submit_create(&ctx);
            let deadline = Instant::now() + Duration::from_secs(10);
            while app.create.open {
                app.handle_messages(&ctx);
                if Instant::now() > deadline {
                    return Err("create flow timed out".to_string());
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            let file = storage.join("created-download.bin");
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                if let Ok(data) = std::fs::read(&file)
                    && data == b"ui create flow payload"
                {
                    break;
                }
                if Instant::now() > deadline {
                    return Err(format!("download file missing: {file:?}"));
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let tasks = api.get_tasks()?;
            if !tasks.iter().any(|t| t.name == "created-download.bin") {
                return Err(format!("created task not listed: {tasks:?}"));
            }
            Ok(())
        })();
        let _ = std::fs::remove_dir_all(&storage);
        result.expect("create flow");
    }

    #[test]
    fn ui_renders_all_pages_without_panicking() {
        let mut app = sample_app();
        // Home: downloading list with an expanded group.
        render(&mut app, 1280.0, 820.0);
        render(&mut app, 900.0, 600.0);
        // Home: completed and failed filters, batch mode, search.
        app.filter = TaskFilter::Completed;
        app.batch_mode = true;
        app.batch_selection.insert("t2".to_string());
        render(&mut app, 1280.0, 820.0);
        app.filter = TaskFilter::Failed;
        app.search = "gamma".to_string();
        render(&mut app, 1280.0, 820.0);
        app.filter = TaskFilter::Downloading;
        app.batch_mode = false;
        app.search.clear();
        // Details drawer tabs.
        app.selected_task_id = Some("t1".to_string());
        for tab in 0..3 {
            app.details_tab = tab;
            render(&mut app, 1280.0, 820.0);
        }
        app.edit_url = Some("https://example.com/new-url".to_string());
        app.details_tab = 0;
        render(&mut app, 1280.0, 820.0);
        app.selected_task_id = None;
        app.edit_url = None;
        // Delete confirm modal.
        app.delete_confirm = DeleteConfirm {
            open: true,
            ids: vec!["t1".to_string()],
            delete_files: false,
        };
        render(&mut app, 1280.0, 820.0);
        app.delete_confirm.open = false;
        // Create dialog, basic and advanced.
        app.open_create_dialog();
        render(&mut app, 1280.0, 820.0);
        app.create.show_advanced = true;
        app.connect_tab = 0;
        render(&mut app, 1280.0, 820.0);
        app.connect_tab = 1;
        render(&mut app, 1280.0, 820.0);
        app.create.open = false;
        // Settings sections.
        app.page = Page::Settings;
        for section in [
            SettingsSection::Basic,
            SettingsSection::Downloads,
            SettingsSection::Advanced,
        ] {
            app.settings_section = section;
            render(&mut app, 1280.0, 820.0);
            render(&mut app, 900.0, 600.0);
        }
        // Toast.
        app.toast("test message".to_string());
        render(&mut app, 1280.0, 820.0);
    }

    #[test]
    fn stale_task_stats_are_ignored_and_in_flight_resets() {
        let mut app = sample_app();
        app.selected_task_id = Some("t1".to_string());
        app.selected_task_stats = None;
        app.task_stats_in_flight = Some("t1".to_string());
        let ctx = egui::Context::default();
        app.tx
            .send(Msg::TaskStats {
                id: "t1".to_string(),
                result: Ok(serde_json::json!({
                    "snapshot": {"connections": []},
                    "runtime": {"peers": []}
                })),
            })
            .unwrap();
        app.handle_messages(&ctx);
        assert!(app.selected_task_stats.is_some());
        assert!(app.task_stats_in_flight.is_none());

        let before = app.selected_task_stats.clone();
        app.task_stats_in_flight = Some("t2".to_string());
        app.tx
            .send(Msg::TaskStats {
                id: "t2".to_string(),
                result: Ok(serde_json::json!({
                    "snapshot": {"connections": [{"downloaded": 1}]},
                    "runtime": {"peers": []}
                })),
            })
            .unwrap();
        app.handle_messages(&ctx);
        assert_eq!(app.selected_task_stats, before);
        assert!(app.task_stats_in_flight.is_none());
    }
}
