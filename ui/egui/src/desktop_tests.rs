use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::time::Duration;

use base64::Engine;
use egui::{Event, Modifiers, PointerButton, ViewportCommand, ViewportId, pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable};

use crate::api::Config;
use crate::app::ui_smoke_tests::{sample_app, sample_task};
use crate::app::{
    GopeedApp, NotificationRecord, Page, is_clipboard_download_url, resolve_startup_mode,
    set_clipboard_override,
};
use crate::desktop::{self, DesktopEvent, TrayLabels};

fn main_harness(app: GopeedApp) -> Harness<'static, GopeedApp> {
    Harness::builder()
        .with_size(vec2(936.0, 820.0))
        .with_max_steps(8)
        .with_accessibility_check(false)
        .allow_missing_glyphs()
        .build_ui_state(|ui, app: &mut GopeedApp| app.draw_ui(ui), app)
}

fn event_harness(app: GopeedApp) -> Harness<'static, GopeedApp> {
    Harness::builder()
        .with_size(vec2(936.0, 820.0))
        .with_max_steps(8)
        .with_accessibility_check(false)
        .allow_missing_glyphs()
        .build_ui_state(
            |ui, app: &mut GopeedApp| {
                app.handle_desktop_events(ui.ctx());
                app.draw_ui(ui);
            },
            app,
        )
}

fn root_commands<'a, 'b>(harness: &'a Harness<'b, GopeedApp>) -> &'a [ViewportCommand] {
    &harness
        .output()
        .viewport_output
        .get(&ViewportId::ROOT)
        .expect("root viewport output")
        .commands
}

fn all_commands(harness: &Harness<'_, GopeedApp>) -> Vec<ViewportCommand> {
    harness
        .output()
        .viewport_output
        .values()
        .flat_map(|viewport| viewport.commands.iter().cloned())
        .collect()
}

#[derive(Debug)]
struct TestDroppedFile {
    path: PathBuf,
}

impl egui::DroppedFile for TestDroppedFile {
    fn path(&self) -> &Path {
        &self.path
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.path).map_err(|e| e.to_string())
    }
}

#[test]
fn close_button_exits_when_window_hiding_is_unsupported() {
    let mut app = sample_app();
    app.tray_available = true;
    app.can_hide_window = false;
    let mut harness = main_harness(app);
    harness.get_by_label("Close window").click();
    harness.step();
    assert!(harness.state().exiting);
    assert!(
        root_commands(&harness)
            .iter()
            .any(|cmd| matches!(cmd, ViewportCommand::Close))
    );
}

#[test]
fn window_hiding_capability_detection() {
    assert!(!crate::desktop::compositor_supports_hide_window_for(
        true, None
    ));
    assert!(!crate::desktop::compositor_supports_hide_window_for(
        false,
        Some("wayland")
    ));
    assert!(crate::desktop::compositor_supports_hide_window_for(
        false,
        Some("x11")
    ));
    assert!(crate::desktop::compositor_supports_hide_window_for(
        false, None
    ));
}

#[test]
fn niri_hides_unsupported_minimize_button() {
    let mut app = sample_app();
    app.minimize_available = false;
    let harness = main_harness(app);
    assert!(harness.query_by_label("Minimize window").is_none());
    assert!(harness.query_by_label("Maximize window").is_some());
    assert!(harness.query_by_label("Close window").is_some());

    let mut app = sample_app();
    app.minimize_available = false;
    app.create.open = true;
    app.create.url = "https://example.com/a.zip".to_string();
    let harness = Harness::builder()
        .with_size(vec2(900.0, 700.0))
        .with_max_steps(8)
        .with_accessibility_check(false)
        .allow_missing_glyphs()
        .build_ui_state(
            |ui, app: &mut GopeedApp| crate::ui_create::create_window(ui.ctx(), app),
            app,
        );
    assert!(harness.query_by_label("Minimize window").is_none());
    assert!(harness.query_by_label("Maximize window").is_some());
    assert!(harness.query_by_label("Close window").is_some());
}

#[test]
fn compositor_minimize_capability_detection() {
    assert!(!crate::desktop::compositor_supports_minimize_for(
        true, None
    ));
    assert!(!crate::desktop::compositor_supports_minimize_for(
        false,
        Some("niri")
    ));
    assert!(!crate::desktop::compositor_supports_minimize_for(
        false,
        Some("niri:wayland")
    ));
    assert!(crate::desktop::compositor_supports_minimize_for(
        false,
        Some("GNOME")
    ));
    assert!(crate::desktop::compositor_supports_minimize_for(
        false,
        Some("KDE")
    ));
}

#[test]
fn titlebar_controls_are_ordered_and_emit_viewport_commands() {
    let mut app = sample_app();
    app.tray_available = true;
    let mut harness = main_harness(app);

    let min_x = harness.get_by_label("Minimize window").rect().center().x;
    let max_x = harness.get_by_label("Maximize window").rect().center().x;
    let close_x = harness.get_by_label("Close window").rect().center().x;
    assert!(min_x < max_x, "minimize must be left of maximize");
    assert!(max_x < close_x, "close must be rightmost");

    harness.get_by_label("Minimize window").click();
    harness.step();
    assert!(
        root_commands(&harness)
            .iter()
            .any(|cmd| matches!(cmd, ViewportCommand::Minimized(true)))
    );

    harness.get_by_label("Maximize window").click();
    harness.step();
    assert!(
        root_commands(&harness)
            .iter()
            .any(|cmd| matches!(cmd, ViewportCommand::Maximized(true)))
    );

    harness.get_by_label("Close window").click();
    harness.step();
    assert!(
        root_commands(&harness)
            .iter()
            .any(|cmd| matches!(cmd, ViewportCommand::Visible(false)))
    );
    assert!(!harness.state().exiting);
}

#[test]
fn close_button_exits_when_tray_is_unavailable() {
    let mut app = sample_app();
    app.tray_available = false;
    let mut harness = main_harness(app);
    harness.get_by_label("Close window").click();
    harness.step();
    assert!(
        root_commands(&harness)
            .iter()
            .any(|cmd| matches!(cmd, ViewportCommand::Close))
    );
    assert!(harness.state().exiting);
}

#[test]
fn titlebar_drag_starts_window_drag() {
    let app = sample_app();
    let mut harness = main_harness(app);
    harness.event(Event::PointerMoved(pos2(400.0, 15.0)));
    harness.event(Event::PointerButton {
        pos: pos2(400.0, 15.0),
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::default(),
    });
    harness.event(Event::PointerMoved(pos2(450.0, 15.0)));
    harness.step();
    assert!(
        root_commands(&harness)
            .iter()
            .any(|cmd| matches!(cmd, ViewportCommand::StartDrag))
    );
}

#[test]
fn desktop_events_drive_window_navigation() {
    let mut app = sample_app();
    app.tray_available = true;
    let mut harness = event_harness(app);

    harness
        .state()
        .desktop_tx
        .send(DesktopEvent::ShowWindow)
        .unwrap();
    harness.step();
    assert!(
        root_commands(&harness)
            .iter()
            .any(|cmd| matches!(cmd, ViewportCommand::Visible(true)))
    );
    assert!(
        root_commands(&harness)
            .iter()
            .any(|cmd| matches!(cmd, ViewportCommand::Focus))
    );

    harness
        .state()
        .desktop_tx
        .send(DesktopEvent::CreateTask)
        .unwrap();
    harness.step();
    assert!(harness.state().create.open);

    harness.state_mut().create.open = false;
    harness
        .state()
        .desktop_tx
        .send(DesktopEvent::OpenSettings)
        .unwrap();
    harness.step();
    assert_eq!(harness.state().page, Page::Settings);

    harness
        .state()
        .desktop_tx
        .send(DesktopEvent::IncomingUrls(vec![
            "http://example.com/incoming.bin".to_string(),
        ]))
        .unwrap();
    harness.step();
    assert!(harness.state().create.open);
    assert!(
        harness
            .state()
            .create
            .url
            .contains("http://example.com/incoming.bin")
    );

    harness.state_mut().create.open = false;
    harness.state().desktop_tx.send(DesktopEvent::Exit).unwrap();
    harness.step();
    assert!(harness.state().exiting);
    assert!(
        root_commands(&harness)
            .iter()
            .any(|cmd| matches!(cmd, ViewportCommand::Close))
    );
}

#[test]
fn task_context_menu_opens_progress_window() {
    let app = sample_app();
    let mut harness = main_harness(app);
    harness.get_by_label("alpha.bin").click_secondary();
    harness.step();
    // The context menu is rendered on the frame after the secondary click.
    harness.step();
    harness.get_by_label("Download progress window").click();
    harness.step();
    assert!(harness.state().progress_windows.contains_key("t1"));
}

#[test]
fn progress_window_expands_and_closes() {
    let mut app = sample_app();
    app.progress_windows.insert("t1".to_string(), false);
    app.progress_stats.insert(
        "t1".to_string(),
        serde_json::json!({
            "snapshot": {"connections": [
                {"downloaded": 10, "total": 20, "completed": false, "failed": false, "retryTimes": 0},
                {"downloaded": 20, "total": 20, "completed": true, "failed": false, "retryTimes": 1}
            ]},
            "runtime": {}
        }),
    );
    let mut harness = Harness::builder()
        .with_size(vec2(500.0, 224.0))
        .with_max_steps(8)
        .with_accessibility_check(false)
        .allow_missing_glyphs()
        .build_ui_state(
            |ui, app: &mut GopeedApp| crate::ui_desktop::progress_windows(ui.ctx(), app),
            app,
        );
    assert!(harness.get_by_label("Pause").rect().width() > 0.0);
    assert!(harness.get_by_label("Cancel").rect().width() > 0.0);

    harness.get_by_label("Connection Status").click();
    harness.step();
    assert_eq!(harness.state().progress_windows.get("t1"), Some(&true));
    assert!(all_commands(&harness).iter().any(|cmd| {
        matches!(cmd, ViewportCommand::InnerSize(size) if (size.x - 500.0).abs() < 0.1 && (size.y - 564.0).abs() < 0.1)
    }));

    harness.get_by_label("Close window").click();
    harness.step();
    assert!(!harness.state().progress_windows.contains_key("t1"));
}

#[test]
fn completed_progress_window_offers_open_actions() {
    let mut app = sample_app();
    app.progress_windows.insert("t2".to_string(), false);
    let harness = Harness::builder()
        .with_size(vec2(500.0, 224.0))
        .with_max_steps(8)
        .with_accessibility_check(false)
        .allow_missing_glyphs()
        .build_ui_state(
            |ui, app: &mut GopeedApp| crate::ui_desktop::progress_windows(ui.ctx(), app),
            app,
        );
    assert!(harness.get_by_label("Open File").rect().width() > 0.0);
    assert!(harness.get_by_label("Open Directory").rect().width() > 0.0);
}

#[test]
fn create_window_renders_and_closes_from_custom_chrome() {
    let mut app = sample_app();
    app.create.open = true;
    app.create.url = "http://example.com/create-window.bin".to_string();
    let mut harness = Harness::builder()
        .with_size(vec2(900.0, 700.0))
        .with_max_steps(8)
        .with_accessibility_check(false)
        .allow_missing_glyphs()
        .build_ui_state(
            |ui, app: &mut GopeedApp| crate::ui_create::create_window(ui.ctx(), app),
            app,
        );
    assert!(harness.get_by_label("Confirm").rect().width() > 0.0);
    assert!(harness.get_by_label("Cancel").rect().width() > 0.0);
    harness.get_by_label("Close window").click();
    harness.step();
    assert!(!harness.state().create.open);
}

#[test]
fn create_dialog_clipboard_and_torrent_drop() {
    set_clipboard_override(Some("https://example.com/clipboard.bin"));
    let mut app = sample_app();
    app.open_create_dialog();
    assert_eq!(app.create.url, "https://example.com/clipboard.bin");

    set_clipboard_override(Some("not a download link"));
    let mut app = sample_app();
    app.open_create_dialog();
    assert!(app.create.url.is_empty());

    let hash = "a".repeat(40);
    set_clipboard_override(Some(&hash));
    let mut app = sample_app();
    app.open_create_dialog();
    assert_eq!(app.create.url, format!("magnet:?xt=urn:btih:{hash}"));
    set_clipboard_override(None);

    assert!(is_clipboard_download_url("magnet:?xt=urn:btih:abc"));
    assert!(is_clipboard_download_url("https://example.com/a"));
    assert!(is_clipboard_download_url(&hash));
    assert!(!is_clipboard_download_url("hello world"));
    assert!(!is_clipboard_download_url("https://example.com/a b"));

    let dir = std::env::temp_dir().join(format!(
        "gopeed-drop-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let torrent = dir.join("sample.torrent");
    std::fs::write(&torrent, b"d8:announce4:teste").unwrap();

    let app = sample_app();
    let mut harness = main_harness(app);
    harness
        .input_mut()
        .dropped_files
        .push(std::sync::Arc::new(TestDroppedFile {
            path: torrent.clone(),
        }));
    harness.step();
    assert!(harness.state().create.open);
    assert_eq!(
        harness.state().create.url,
        torrent.to_string_lossy().to_string()
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn task_notifications_fire_once_on_done_or_error() {
    let mut app = sample_app();
    app.config.as_mut().unwrap().extra.desktop_notification = true;
    app.notifications_initialized = false;
    let (ntx, nrx) = channel::<NotificationRecord>();
    app.notification_sink = Some(ntx);

    app.apply_tasks(vec![
        sample_task("t1", "alpha.bin", "running", 512, 1024),
        sample_task("tx", "broken.bin", "running", 0, 100),
    ]);
    assert!(nrx.try_recv().is_err(), "initial snapshot must be silent");

    app.apply_tasks(vec![
        sample_task("t1", "alpha.bin", "done", 1024, 1024),
        sample_task("tx", "broken.bin", "error", 0, 100),
    ]);
    let mut records = Vec::new();
    while let Ok(record) = nrx.try_recv() {
        records.push(record);
    }
    assert_eq!(records.len(), 2);
    let done = records.iter().find(|r| r.0).expect("done notification");
    assert_eq!(done.1, "Task completed");
    assert_eq!(done.2, "alpha.bin");
    assert!(done.4, "single completed file can be opened");
    let error = records.iter().find(|r| !r.0).expect("error notification");
    assert_eq!(error.1, "Task error");
    assert_eq!(error.2, "broken.bin");
    assert!(!error.4);

    app.apply_tasks(vec![
        sample_task("t1", "alpha.bin", "done", 1024, 1024),
        sample_task("tx", "broken.bin", "error", 0, 100),
    ]);
    assert!(nrx.try_recv().is_err(), "no duplicate notifications");
}

#[test]
fn window_state_config_and_startup_mode_resolution() {
    let mut config = Config::default();
    config.extra.startup_window_mode = Some("tray".to_string());
    config.extra.window_state.is_maximized = true;
    config.extra.window_state.width = Some(1200.0);
    config.extra.window_state.height = Some(760.0);
    let json = serde_json::to_string(&config).unwrap();
    let back: Config = serde_json::from_str(&json).unwrap();
    assert_eq!(back.extra.startup_mode(), "tray");
    assert_eq!(back.extra.window_state.width, Some(1200.0));
    assert_eq!(back.extra.window_state.height, Some(760.0));
    assert!(back.extra.window_state.is_maximized);

    assert_eq!(
        resolve_startup_mode(Some(&config), false, false, true),
        "tray"
    );
    assert_eq!(
        resolve_startup_mode(Some(&config), false, false, false),
        "normal"
    );
    assert_eq!(
        resolve_startup_mode(Some(&config), true, false, true),
        "tray"
    );
    assert_eq!(
        resolve_startup_mode(Some(&config), true, false, false),
        "normal"
    );
    assert_eq!(
        resolve_startup_mode(Some(&config), false, true, true),
        "normal"
    );

    let mut minimized = Config::default();
    minimized.extra.startup_window_mode = Some("minimized".to_string());
    assert_eq!(
        resolve_startup_mode(Some(&minimized), false, false, true),
        "minimized"
    );
}

#[test]
fn deep_links_and_cli_arguments_parse() {
    let params = serde_json::json!({"req": {"url": "https://example.com/deep.bin"}}).to_string();
    let encoded = base64::engine::general_purpose::STANDARD.encode(params);
    let deep = format!("gopeed:///create?params={encoded}");
    assert_eq!(
        desktop::arg_to_url(&deep).as_deref(),
        Some("https://example.com/deep.bin")
    );
    assert!(desktop::is_silent_wake_arg("gopeed://?hidden=true"));
    assert!(desktop::is_silent_wake_arg("gopeed:///?hidden=true"));
    assert!(!desktop::is_silent_wake_arg("gopeed:///?hidden=false"));
    assert_eq!(
        desktop::arg_to_url("magnet:?xt=urn:btih:abcdef").as_deref(),
        Some("magnet:?xt=urn:btih:abcdef")
    );
    assert!(desktop::arg_to_url("--unknown").is_none());

    let dir = std::env::temp_dir().join(format!(
        "gopeed-args-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let local = dir.join("local.torrent");
    std::fs::write(&local, b"test").unwrap();
    let args = vec![
        "--hidden".to_string(),
        "https://example.com/a".to_string(),
        "gopeed://?hidden=true".to_string(),
        local.to_string_lossy().to_string(),
    ];
    let (hidden, urls) = desktop::parse_cli_args(&args);
    assert!(hidden);
    assert_eq!(
        urls,
        vec![
            "https://example.com/a".to_string(),
            local.to_string_lossy().to_string()
        ]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn single_instance_forwards_arguments_over_unix_socket() {
    let dir = std::env::temp_dir().join(format!(
        "gopeed-ipc-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let socket = dir.join("gopeed-test.sock");

    let primary = desktop::setup_single_instance_at(
        &[
            "--hidden".to_string(),
            "http://example.com/initial".to_string(),
        ],
        &socket,
    );
    assert!(primary.primary);
    assert!(primary.rx.is_some());
    let rx = primary.rx.unwrap();

    let secondary =
        desktop::setup_single_instance_at(&["http://example.com/forward".to_string()], &socket);
    assert!(!secondary.primary);
    let forwarded = rx
        .recv_timeout(Duration::from_secs(2))
        .expect("forwarded args");
    assert_eq!(forwarded, vec!["http://example.com/forward".to_string()]);

    let _ = std::fs::remove_file(&socket);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tray_menu_builds_expected_items_and_events() {
    let (tx, rx) = channel();
    let labels = TrayLabels {
        show: "Show".to_string(),
        create: "Create Task".to_string(),
        start_all: "Start All".to_string(),
        pause_all: "Pause All".to_string(),
        open_folder: "Open Folder".to_string(),
        settings: "Settings".to_string(),
        donate: "Donate".to_string(),
        version: "Version".to_string(),
        exit: "Exit".to_string(),
    };
    let mut tray = desktop::tray_object_for_test(tx, labels);
    let menu = ksni::Tray::menu(&tray);
    let menu_labels: Vec<String> = menu
        .iter()
        .filter_map(|item| match item {
            ksni::MenuItem::Standard(item) => Some(item.label.clone()),
            _ => None,
        })
        .collect();
    for expected in [
        "Show",
        "Create Task",
        "Start All",
        "Pause All",
        "Open Folder",
        "Settings",
        "Donate",
        "Version",
        "Exit",
    ] {
        assert!(
            menu_labels.iter().any(|label| label == expected),
            "missing tray item {expected}"
        );
    }
    for item in menu {
        if let ksni::MenuItem::Standard(item) = item {
            if item.label == "Show" {
                (item.activate)(&mut tray);
            }
            if item.label == "Exit" {
                (item.activate)(&mut tray);
            }
        }
    }
    assert!(matches!(rx.try_recv(), Ok(DesktopEvent::ShowWindow)));
    assert!(matches!(rx.try_recv(), Ok(DesktopEvent::Exit)));
}

#[test]
fn desktop_icon_has_expected_size_and_pixels() {
    let rgba = desktop::icon_rgba(32);
    assert_eq!(rgba.len(), 32 * 32 * 4);
    assert!(rgba.as_chunks::<4>().0.iter().any(|pixel| pixel[3] == 255));
}

// ---------------------------------------------------------------------------
// Offscreen visual inspection (egui_kittest + wgpu, no real window / Wayland)
// ---------------------------------------------------------------------------

#[test]
#[ignore = "visual inspection helper; run explicitly with --ignored"]
fn render_visual_check_screenshots() {
    let out_dir =
        std::env::var("GOPEED_SCREENSHOT_DIR").unwrap_or_else(|_| "/tmp/gopeed-visual".to_string());
    std::fs::create_dir_all(&out_dir).unwrap();

    let main_cases = [
        (
            "main_zh_100_dark",
            "zh",
            100,
            true,
            1280.0,
            820.0,
            Page::Home,
            None,
        ),
        (
            "main_zh_80_light",
            "zh",
            80,
            false,
            1280.0,
            820.0,
            Page::Home,
            None,
        ),
        (
            "main_zh_150_dark",
            "zh",
            150,
            true,
            1280.0,
            820.0,
            Page::Home,
            None,
        ),
        (
            "main_ja_100_dark_min",
            "ja",
            100,
            true,
            900.0,
            600.0,
            Page::Home,
            None,
        ),
        (
            "main_en_100_light",
            "en",
            100,
            false,
            1280.0,
            820.0,
            Page::Home,
            None,
        ),
        (
            "main_de_100_dark",
            "de",
            100,
            true,
            1280.0,
            820.0,
            Page::Home,
            None,
        ),
        (
            "main_de_100_dark_min",
            "de",
            100,
            true,
            900.0,
            600.0,
            Page::Home,
            None,
        ),
        (
            "main_ru_100_dark_min",
            "ru",
            100,
            true,
            900.0,
            600.0,
            Page::Home,
            None,
        ),
        (
            "main_fr_150_dark",
            "fr",
            150,
            true,
            1280.0,
            820.0,
            Page::Home,
            None,
        ),
        (
            "settings_zh_100_dark",
            "zh",
            100,
            true,
            1280.0,
            820.0,
            Page::Settings,
            None,
        ),
        (
            "settings_de_100_dark",
            "de",
            100,
            true,
            1280.0,
            820.0,
            Page::Settings,
            None,
        ),
        (
            "settings_ru_100_dark",
            "ru",
            100,
            true,
            1280.0,
            820.0,
            Page::Settings,
            None,
        ),
        (
            "details_zh_100_dark",
            "zh",
            100,
            true,
            1280.0,
            820.0,
            Page::Home,
            Some("t1"),
        ),
        (
            "details_de_100_dark",
            "de",
            100,
            true,
            1280.0,
            820.0,
            Page::Home,
            Some("t1"),
        ),
        (
            "details_ru_100_dark",
            "ru",
            100,
            true,
            1280.0,
            820.0,
            Page::Home,
            Some("t1"),
        ),
    ];
    for (name, locale, scale, dark, w, h, page, selected) in main_cases {
        let mut app = sample_app();
        app.i18n.set_locale(locale);
        if let Some(config) = &mut app.config {
            config.extra.locale = locale.to_string();
            config.extra.ui_scale_percent = scale;
            config.extra.theme_mode = if dark { "dark" } else { "light" }.to_string();
        }
        app.system_dark = dark;
        app.page = page;
        app.selected_task_id = selected.map(|s| s.to_string());
        let mut harness = Harness::builder()
            .with_size(vec2(w, h))
            .with_max_steps(8)
            .with_accessibility_check(false)
            .with_context_setup(crate::setup_fonts)
            .build_ui_state(|ui, app: &mut GopeedApp| app.draw_ui(ui), app);
        harness.step();
        harness.step();
        let image = harness.render().expect("render main");
        let path = format!("{out_dir}/{name}.png");
        image.save(&path).unwrap();
        println!("saved {} {}x{}", path, image.width(), image.height());
    }

    // Create task child window
    for locale in ["zh", "de", "ru"] {
        let mut app = sample_app();
        app.i18n.set_locale(locale);
        if let Some(config) = &mut app.config {
            config.extra.locale = locale.to_string();
            config.extra.theme_mode = "dark".to_string();
        }
        app.system_dark = true;
        app.create.open = true;
        app.create.url = "https://example.com/download/gopeed-linux-x86_64.tar.gz".to_string();
        app.create.directory = "/home/hashira/Downloads".to_string();
        let mut harness = Harness::builder()
            .with_size(vec2(820.0, 620.0))
            .with_max_steps(8)
            .with_accessibility_check(false)
            .with_context_setup(crate::setup_fonts)
            .build_ui_state(
                |ui, app: &mut GopeedApp| crate::ui_create::create_window(ui.ctx(), app),
                app,
            );
        harness.step();
        let image = harness.render().expect("render create");
        let path = format!("{out_dir}/create_{locale}_100_dark.png");
        image.save(&path).unwrap();
        println!("saved {} {}x{}", path, image.width(), image.height());
    }

    // Progress window with connections panel expanded
    for locale in ["zh", "de", "ru", "fr"] {
        let mut app = sample_app();
        app.i18n.set_locale(locale);
        if let Some(config) = &mut app.config {
            config.extra.locale = locale.to_string();
            config.extra.theme_mode = "dark".to_string();
        }
        app.system_dark = true;
        app.progress_windows.insert("t1".to_string(), true);
        app.progress_stats.insert(
            "t1".to_string(),
            serde_json::json!({
                "snapshot": {"connections": [
                    {"downloaded": 1048576, "total": 4194304, "completed": false, "failed": false, "retryTimes": 0},
                    {"downloaded": 2097152, "total": 4194304, "completed": false, "failed": false, "retryTimes": 1},
                    {"downloaded": 4194304, "total": 4194304, "completed": true, "failed": false, "retryTimes": 0}
                ]},
                "runtime": {}
            }),
        );
        let mut harness = Harness::builder()
            .with_size(vec2(500.0, 564.0))
            .with_max_steps(8)
            .with_accessibility_check(false)
            .with_context_setup(crate::setup_fonts)
            .build_ui_state(
                |ui, app: &mut GopeedApp| crate::ui_desktop::progress_windows(ui.ctx(), app),
                app,
            );
        harness.step();
        let image = harness.render().expect("render progress");
        let path = format!("{out_dir}/progress_{locale}_100_dark.png");
        image.save(&path).unwrap();
        println!("saved {} {}x{}", path, image.width(), image.height());
    }
}

#[test]
fn real_fonts_render_cjk_and_symbols_without_missing_glyphs() {
    let make_app = || {
        let mut app = sample_app();
        app.i18n.set_locale("zh");
        if let Some(config) = &mut app.config {
            config.extra.locale = "zh".to_string();
            config.extra.theme_mode = "dark".to_string();
        }
        app.system_dark = true;
        app
    };

    let mut app = make_app();
    app.selected_task_id = Some("t1".to_string());
    let mut main = Harness::builder()
        .with_size(vec2(1280.0, 820.0))
        .with_max_steps(8)
        .with_accessibility_check(false)
        .with_context_setup(crate::setup_fonts)
        .build_ui_state(|ui, app: &mut GopeedApp| app.draw_ui(ui), app);
    main.step();
    main.step();

    let mut app = make_app();
    app.create.open = true;
    app.create.url = "https://example.com/download/long-name.tar.gz".to_string();
    let mut create = Harness::builder()
        .with_size(vec2(820.0, 620.0))
        .with_max_steps(8)
        .with_accessibility_check(false)
        .with_context_setup(crate::setup_fonts)
        .build_ui_state(
            |ui, app: &mut GopeedApp| crate::ui_create::create_window(ui.ctx(), app),
            app,
        );
    create.step();
    assert!(create.get_by_label("确认").rect().width() > 0.0);

    let mut app = make_app();
    app.progress_windows.insert("t1".to_string(), true);
    app.progress_stats.insert(
        "t1".to_string(),
        serde_json::json!({
            "snapshot": {"connections": [
                {"downloaded": 1024, "total": 4096, "completed": false, "failed": false, "retryTimes": 0}
            ]},
            "runtime": {}
        }),
    );
    let mut progress = Harness::builder()
        .with_size(vec2(500.0, 564.0))
        .with_max_steps(8)
        .with_accessibility_check(false)
        .with_context_setup(crate::setup_fonts)
        .build_ui_state(
            |ui, app: &mut GopeedApp| crate::ui_desktop::progress_windows(ui.ctx(), app),
            app,
        );
    progress.step();
    assert!(progress.get_by_label("取消").rect().width() > 0.0);
}

#[test]
fn remaining_time_text_uses_localized_strings() {
    let en = crate::i18n::I18n::new("en");
    let ja = crate::i18n::I18n::new("ja");
    let zh = crate::i18n::I18n::new("zh");
    assert_eq!(
        crate::format::format_remaining(1, &en),
        "1 second remaining"
    );
    assert_eq!(
        crate::format::format_remaining(2, &en),
        "2 seconds remaining"
    );
    assert_eq!(crate::format::format_remaining(5, &ja), "5秒残っている");
    assert_eq!(crate::format::format_remaining(90, &zh), "剩余 2 分钟");
}
