use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{Receiver, Sender};

/// Whether the running compositor implements xdg_toplevel.set_minimized.
///
/// niri deliberately does not support minimizing windows (it has no minimize
/// action and ignores set_minimized requests). xdg-shell asks clients not to
/// expose a minimize control when the compositor cannot honor it.
pub fn compositor_supports_minimize() -> bool {
    compositor_supports_minimize_for(
        std::env::var_os("NIRI_SOCKET").is_some(),
        std::env::var("XDG_CURRENT_DESKTOP").ok().as_deref(),
    )
}

pub(crate) fn compositor_supports_minimize_for(
    has_niri_socket: bool,
    xdg_current_desktop: Option<&str>,
) -> bool {
    if has_niri_socket {
        return false;
    }
    let desktop = xdg_current_desktop.unwrap_or("");
    !desktop
        .split(':')
        .any(|part| part.trim().eq_ignore_ascii_case("niri"))
}

/// Whether hiding the window and restoring it from the tray is possible.
///
/// winit's Wayland backend implements `set_visible` as a no-op, so
/// `ViewportCommand::Visible(false)` cannot hide a window on Wayland (niri,
/// GNOME, KDE, Sway, ...). In that case closing must really exit instead of
/// silently doing nothing.
pub fn compositor_supports_hide_window() -> bool {
    compositor_supports_hide_window_for(
        std::env::var_os("WAYLAND_DISPLAY").is_some(),
        std::env::var("XDG_SESSION_TYPE").ok().as_deref(),
    )
}

pub(crate) fn compositor_supports_hide_window_for(
    has_wayland_display: bool,
    xdg_session_type: Option<&str>,
) -> bool {
    if has_wayland_display {
        return false;
    }
    !xdg_session_type
        .map(|kind| kind.trim().eq_ignore_ascii_case("wayland"))
        .unwrap_or(false)
}

pub enum DesktopEvent {
    ShowWindow,
    CreateTask,
    StartAll,
    PauseAll,
    OpenFolder,
    OpenSettings,
    Donate,
    Exit,
    IncomingUrls(Vec<String>),
    NotificationAction { action: String, path: String },
}

#[derive(Clone, Debug)]
pub struct TrayLabels {
    pub show: String,
    pub create: String,
    pub start_all: String,
    pub pause_all: String,
    pub open_folder: String,
    pub settings: String,
    pub donate: String,
    pub version: String,
    pub exit: String,
}

pub fn open_path(path: &str) -> bool {
    open::that(path).is_ok()
}

pub fn reveal_path(path: &str) -> bool {
    let p = std::path::Path::new(path);
    let is_file = p.is_file();
    if is_file {
        let parent = p.parent().unwrap_or(p).to_string_lossy().to_string();
        let uri = file_uri(path);
        let status = Command::new("dbus-send")
            .args([
                "--session",
                "--print-reply",
                "--dest=org.freedesktop.FileManager1",
                "/org/freedesktop/FileManager1",
                "org.freedesktop.FileManager1.ShowItems",
                &format!("array:string:{uri}"),
                "string:",
            ])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        if matches!(status, Ok(s) if s.success()) {
            return true;
        }
        return open_path(&parent);
    }
    if p.exists() {
        return open_path(path);
    }
    if let Some(parent) = p.parent()
        && parent.exists()
    {
        return open_path(&parent.to_string_lossy());
    }
    false
}

fn file_uri(path: &str) -> String {
    let absolute = std::fs::canonicalize(path)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| path.to_string());
    let mut encoded = String::from("file://");
    for byte in absolute.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'/') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

pub fn launch_url(url: &str) {
    let _ = open::that(url);
}

fn desktop_file_path() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    Some(
        PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("applications")
            .join("gopeed-desktop.desktop"),
    )
}

fn write_desktop_entry(default_torrent: bool) -> Option<()> {
    let file = desktop_file_path()?;
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).ok()?;
    }
    let exe = std::env::current_exe().ok()?;
    let exec = exe.to_string_lossy();
    let quote = if exec.contains(' ') {
        format!("\"{exec}\"")
    } else {
        exec.to_string()
    };
    let mime = if default_torrent {
        "x-scheme-handler/gopeed;application/x-bittorrent;x-scheme-handler/magnet;"
    } else {
        "x-scheme-handler/gopeed;"
    };
    let content = format!(
        "[Desktop Entry]\nType=Application\nName=Gopeed Lite\nComment=Gopeed Lite download manager\nExec={quote} %U\nIcon=gopeed\nTerminal=false\nCategories=Network;FileTransfer;\nMimeType={mime}\n"
    );
    std::fs::write(file, content).ok()?;
    Some(())
}

pub fn register_url_scheme(default_torrent: bool) {
    if write_desktop_entry(default_torrent).is_none() {
        return;
    }
    let _ = Command::new("xdg-mime")
        .args([
            "default",
            "gopeed-desktop.desktop",
            "x-scheme-handler/gopeed",
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    if default_torrent {
        for mime in ["application/x-bittorrent", "x-scheme-handler/magnet"] {
            let _ = Command::new("xdg-mime")
                .args(["default", "gopeed-desktop.desktop", mime])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
        }
    }
    let _ = Command::new("update-desktop-database")
        .arg(
            desktop_file_path()
                .and_then(|p| p.parent().map(|p| p.to_path_buf()))
                .unwrap_or_default(),
        )
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

pub fn set_default_torrent_client(enabled: bool) {
    register_url_scheme(enabled);
}

pub fn is_silent_wake_arg(arg: &str) -> bool {
    if let Some(rest) = arg.strip_prefix("gopeed://") {
        let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
        let path_is_root = path.is_empty() || path == "/";
        let hidden = query.split('&').any(|part| part == "hidden=true");
        return path_is_root && hidden;
    }
    false
}

pub fn arg_to_url(arg: &str) -> Option<String> {
    let trimmed = arg.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("gopeed:") {
        return parse_gopeed_uri(trimmed);
    }
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("magnet:")
        || lower.starts_with("ed2k:")
        || lower.starts_with("ftp://")
        || lower.starts_with("ftps://")
        || lower.starts_with("ftp.es://")
    {
        return Some(trimmed.to_string());
    }
    if let Some(rest) = trimmed.strip_prefix("file://") {
        return Some(percent_decode(rest));
    }
    let p = std::path::Path::new(trimmed);
    if p.is_file() {
        return Some(p.to_string_lossy().to_string());
    }
    if trimmed.len() == 40 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        return Some(format!("magnet:?xt=urn:btih:{trimmed}"));
    }
    None
}

fn parse_gopeed_uri(uri: &str) -> Option<String> {
    let rest = uri
        .strip_prefix("gopeed://")
        .or_else(|| uri.strip_prefix("gopeed:/"))?;
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let path = format!("/{}", path.trim_matches('/'));
    if path == "/create"
        && let Some(params) = query_param(query, "params")
    {
        let decoded = base64::Engine::decode(
            &base64::engine::general_purpose::STANDARD,
            percent_decode(&params).replace(' ', "+"),
        )
        .or_else(|_| {
            base64::Engine::decode(
                &base64::engine::general_purpose::URL_SAFE_NO_PAD,
                percent_decode(&params),
            )
        })
        .ok()?;
        let text = String::from_utf8(decoded).ok()?;
        let value: serde_json::Value = serde_json::from_str(&text).ok()?;
        if let Some(url) = value
            .get("req")
            .and_then(|r| r.get("url"))
            .and_then(|u| u.as_str())
        {
            return Some(url.to_string());
        }
    }
    None
}

fn query_param(query: &str, name: &str) -> Option<String> {
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=')?;
        if k == name {
            return Some(v.to_string());
        }
    }
    None
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(v) = u8::from_str_radix(&input[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

pub fn parse_cli_args(args: &[String]) -> (bool, Vec<String>) {
    let mut hidden = false;
    let mut urls = Vec::new();
    for arg in args {
        if arg == "--hidden" || is_silent_wake_arg(arg) {
            hidden = true;
            continue;
        }
        if let Some(url) = arg_to_url(arg) {
            urls.push(url);
        }
    }
    (hidden, urls)
}

// ---------------------------------------------------------------------------
// Single instance
// ---------------------------------------------------------------------------

pub struct SingleInstance {
    pub primary: bool,
    pub rx: Option<Receiver<Vec<String>>>,
}

pub fn setup_single_instance(args: &[String]) -> SingleInstance {
    setup_single_instance_at(args, &ipc_socket_path())
}

pub fn setup_single_instance_at(args: &[String], path: &std::path::Path) -> SingleInstance {
    let path = path.to_path_buf();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut stream) = std::os::unix::net::UnixStream::connect(&path) {
        use std::io::Write;
        let line = serde_json::to_string(args).unwrap_or_else(|_| "[]".to_string());
        let _ = writeln!(stream, "{line}");
        let _ = stream.flush();
        return SingleInstance {
            primary: false,
            rx: None,
        };
    }
    let _ = std::fs::remove_file(&path);
    let listener = match std::os::unix::net::UnixListener::bind(&path) {
        Ok(l) => l,
        Err(_) => {
            return SingleInstance {
                primary: true,
                rx: None,
            };
        }
    };
    let (tx, rx) = std::sync::mpsc::channel::<Vec<String>>();
    std::thread::spawn(move || {
        use std::io::{BufRead, BufReader};
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let reader = BufReader::new(stream);
            for line in reader.lines().map_while(Result::ok) {
                if let Ok(args) = serde_json::from_str::<Vec<String>>(&line)
                    && tx.send(args).is_err()
                {
                    return;
                }
            }
        }
    });
    SingleInstance {
        primary: true,
        rx: Some(rx),
    }
}

fn ipc_socket_path() -> PathBuf {
    if let Ok(dir) = std::env::var("XDG_RUNTIME_DIR")
        && !dir.is_empty()
    {
        return PathBuf::from(dir).join("gopeed-desktop.sock");
    }
    let user = std::env::var("USER").unwrap_or_else(|_| "user".to_string());
    PathBuf::from("/tmp").join(format!("gopeed-desktop-{user}.sock"))
}

// ---------------------------------------------------------------------------
// Tray (Linux StatusNotifierItem via ksni)
// ---------------------------------------------------------------------------

pub struct TrayHandle {
    handle: ksni::blocking::Handle<TrayObject>,
}

impl TrayHandle {
    pub fn update_labels(&self, labels: TrayLabels) {
        self.handle.update(|tray| {
            tray.labels = labels;
        });
    }
}

#[derive(Debug)]
pub struct TrayObject {
    tx: Sender<DesktopEvent>,
    labels: TrayLabels,
}

impl ksni::Tray for TrayObject {
    fn id(&self) -> String {
        "gopeed".to_string()
    }

    fn title(&self) -> String {
        "Gopeed Lite".to_string()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![tray_icon()]
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.tx.send(DesktopEvent::ShowWindow);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;
        let tx = self.tx.clone();
        let item = |label: String, event: DesktopEvent| {
            let tx = self.tx.clone();
            StandardItem {
                label,
                activate: Box::new(move |_this: &mut Self| {
                    let _ = tx.send(match &event {
                        DesktopEvent::ShowWindow => DesktopEvent::ShowWindow,
                        DesktopEvent::CreateTask => DesktopEvent::CreateTask,
                        DesktopEvent::StartAll => DesktopEvent::StartAll,
                        DesktopEvent::PauseAll => DesktopEvent::PauseAll,
                        DesktopEvent::OpenFolder => DesktopEvent::OpenFolder,
                        DesktopEvent::OpenSettings => DesktopEvent::OpenSettings,
                        DesktopEvent::Donate => DesktopEvent::Donate,
                        DesktopEvent::Exit => DesktopEvent::Exit,
                        _ => DesktopEvent::ShowWindow,
                    });
                }),
                ..Default::default()
            }
            .into()
        };
        let _ = tx;
        vec![
            item(self.labels.show.clone(), DesktopEvent::ShowWindow),
            MenuItem::Separator,
            item(self.labels.create.clone(), DesktopEvent::CreateTask),
            item(self.labels.start_all.clone(), DesktopEvent::StartAll),
            item(self.labels.pause_all.clone(), DesktopEvent::PauseAll),
            item(self.labels.open_folder.clone(), DesktopEvent::OpenFolder),
            item(self.labels.settings.clone(), DesktopEvent::OpenSettings),
            MenuItem::Separator,
            item(self.labels.donate.clone(), DesktopEvent::Donate),
            StandardItem {
                label: self.labels.version.clone(),
                enabled: false,
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            item(self.labels.exit.clone(), DesktopEvent::Exit),
        ]
    }
}

#[cfg(test)]
pub(crate) fn tray_object_for_test(tx: Sender<DesktopEvent>, labels: TrayLabels) -> TrayObject {
    TrayObject { tx, labels }
}

pub fn spawn_tray(tx: Sender<DesktopEvent>, labels: TrayLabels) -> Option<TrayHandle> {
    use ksni::blocking::TrayMethods;
    let tray = TrayObject { tx, labels };
    match tray.spawn() {
        Ok(handle) => Some(TrayHandle { handle }),
        Err(_) => None,
    }
}

const ICON_32_RGBA: &[u8] = include_bytes!("../assets/icon-32.rgba");

/// Window/tray icon rendered from `assets/logo.svg` at 32x32.
pub fn icon_rgba(size: usize) -> Vec<u8> {
    if size == 32 {
        return ICON_32_RGBA.to_vec();
    }
    let mut data = vec![0u8; size * size * 4];
    if size == 0 {
        return data;
    }
    for y in 0..size {
        for x in 0..size {
            let sx = (x * 32 / size).min(31);
            let sy = (y * 32 / size).min(31);
            let src = (sy * 32 + sx) * 4;
            let dst = (y * size + x) * 4;
            data[dst..dst + 4].copy_from_slice(&ICON_32_RGBA[src..src + 4]);
        }
    }
    data
}

fn tray_icon() -> ksni::Icon {
    const SIZE: usize = 32;
    let rgba = icon_rgba(SIZE);
    let mut argb = Vec::with_capacity(rgba.len());
    for pixel in rgba.as_chunks::<4>().0 {
        argb.push(pixel[3]);
        argb.push(pixel[0]);
        argb.push(pixel[1]);
        argb.push(pixel[2]);
    }
    ksni::Icon {
        width: SIZE as i32,
        height: SIZE as i32,
        data: argb,
    }
}

// ---------------------------------------------------------------------------
// Desktop notifications (Linux freedesktop notifications via notify-rust)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct NotificationLabels {
    pub open_file: String,
    pub open_folder: String,
    pub show: String,
}

pub struct NotificationRequest {
    pub tx: Sender<DesktopEvent>,
    pub title: String,
    pub body: String,
    pub path: Option<String>,
    pub can_open_file: bool,
    pub labels: NotificationLabels,
}

fn send_notification(request: NotificationRequest) {
    let NotificationRequest {
        tx,
        title,
        body,
        path,
        can_open_file,
        labels,
    } = request;
    std::thread::spawn(move || {
        let mut notification = notify_rust::Notification::new();
        notification
            .appname("Gopeed Lite")
            .summary(&title)
            .body(&body)
            .icon("gopeed")
            .timeout(notify_rust::Timeout::Milliseconds(8000));
        let has_target = path.is_some();
        if has_target {
            if can_open_file {
                notification.action("open-file", &labels.open_file);
            }
            notification.action("open-folder", &labels.open_folder);
        }
        notification.action("default", &labels.show);
        if let Ok(handle) = notification.show() {
            let path = path.unwrap_or_default();
            handle.wait_for_action(move |action| match action {
                "open-file" if !path.is_empty() => {
                    let _ = tx.send(DesktopEvent::NotificationAction {
                        action: "open-file".to_string(),
                        path: path.clone(),
                    });
                }
                "open-folder" if !path.is_empty() => {
                    let _ = tx.send(DesktopEvent::NotificationAction {
                        action: "open-folder".to_string(),
                        path: path.clone(),
                    });
                }
                _ => {
                    let _ = tx.send(DesktopEvent::ShowWindow);
                }
            });
        }
    });
}

pub fn send_task_notification(
    tx: Sender<DesktopEvent>,
    done: bool,
    title: String,
    task_name: String,
    storage_path: String,
    can_open_file: bool,
    labels: NotificationLabels,
) {
    let (path, can_open_file) = if done {
        (Some(storage_path), can_open_file)
    } else {
        (None, false)
    };
    send_notification(NotificationRequest {
        tx,
        title,
        body: task_name,
        path,
        can_open_file,
        labels,
    });
}

pub fn tray_labels(i18n: &crate::i18n::I18n, version: &str) -> TrayLabels {
    TrayLabels {
        show: i18n.t("show"),
        create: i18n.t("create"),
        start_all: i18n.t("startAll"),
        pause_all: i18n.t("pauseAll"),
        open_folder: i18n.t("openFolder"),
        settings: i18n.t("setting"),
        donate: i18n.t("donate"),
        version: format!("{}（{}）", i18n.t("version"), version),
        exit: i18n.t("exit"),
    }
}

pub fn short_version(info: &crate::api::Info) -> String {
    if info.version.is_empty() {
        "2.0.0".to_string()
    } else {
        info.version.clone()
    }
}
