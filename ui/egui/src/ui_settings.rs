use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Layout, Rect, ScrollArea, Sense, Stroke,
    StrokeKind, Ui, UiBuilder, pos2, vec2,
};

use crate::api::{Config, DownloadCategory};
use crate::app::{GopeedApp, SIDEBAR_WIDTH, SettingsSection};
use crate::i18n::locale_label;
use crate::theme::{Palette, THEME_COLORS, theme_color};
use crate::widgets::*;

const CONTENT_MAX_WIDTH: f32 = 920.0;
const CONTROL_WIDTH: f32 = 420.0;
const NUMBER_WIDTH: f32 = 168.0;

pub fn settings_page(ui: &mut Ui, ctx: &egui::Context, app: &mut GopeedApp, palette: &Palette) {
    let full = ui.available_rect_before_wrap();
    let nav_rect = Rect::from_min_size(full.min, vec2(SIDEBAR_WIDTH, full.height()));
    let content_rect = Rect::from_min_max(pos2(full.left() + SIDEBAR_WIDTH, full.top()), full.max);
    ui.painter().rect_filled(nav_rect, 0, palette.side_bg);
    ui.painter().rect_filled(content_rect, 0, palette.bg);

    let mut selected_section = app.settings_section;
    ui.scope_builder(UiBuilder::new().max_rect(nav_rect), |ui| {
        draw_settings_nav(ui, app, palette, &mut selected_section);
    });
    if selected_section != app.settings_section {
        app.settings_section = selected_section;
    }

    let mut config = app.config.clone().unwrap_or_default();
    let original_config = config.clone();
    let mut open_log_dir = false;

    ui.scope_builder(UiBuilder::new().max_rect(content_rect), |ui| {
        // Header row 48px.
        let header_rect = Rect::from_min_size(content_rect.min, vec2(content_rect.width(), 48.0));
        let title_key = match app.settings_section {
            SettingsSection::Basic => "basicSettings",
            SettingsSection::Downloads => "downloadSettings",
            SettingsSection::Advanced => "advancedSettings",
        };
        let frame_w = content_rect.width().min(CONTENT_MAX_WIDTH + 48.0);
        let header_left = content_rect.left() + (content_rect.width() - frame_w) / 2.0 + 24.0;
        ui.painter().text(
            pos2(header_left, header_rect.center().y),
            Align2::LEFT_CENTER,
            app.i18n.t(title_key),
            FontId::proportional(22.0),
            palette.text_primary,
        );
        let body_rect = Rect::from_min_max(
            pos2(content_rect.left(), header_rect.bottom()),
            content_rect.max,
        );
        let mut body = ui.new_child(UiBuilder::new().max_rect(body_rect));
        ScrollArea::vertical()
            .id_salt("settings-scroll")
            .auto_shrink([false; 2])
            .show(&mut body, |ui| {
                let avail = ui.available_width();
                let content_w = (avail - 48.0).clamp(200.0, CONTENT_MAX_WIDTH);
                let side = ((avail - content_w) / 2.0).max(24.0);
                ui.horizontal(|ui| {
                    ui.add_space(side);
                    ui.vertical(|ui| {
                        ui.set_width(content_w);
                        ui.add_space(8.0);
                        match app.settings_section {
                            SettingsSection::Basic => {
                                draw_basic_settings(ui, ctx, &mut config, &app.i18n, palette);
                            }
                            SettingsSection::Downloads => {
                                draw_download_settings(ui, &mut config, &app.i18n, palette);
                            }
                            SettingsSection::Advanced => {
                                draw_advanced_settings(
                                    ui,
                                    &mut config,
                                    &app.i18n,
                                    palette,
                                    &mut open_log_dir,
                                );
                            }
                        }
                        ui.add_space(28.0);
                    });
                });
            });
    });

    if open_log_dir {
        let dir = data_dir().join("logs");
        let _ = open::that(dir);
    }
    if serde_json::to_value(&config).ok() != serde_json::to_value(&original_config).ok() {
        let locale_changed = config.extra.locale != original_config.extra.locale;
        let bt_client_changed =
            config.extra.default_bt_client != original_config.extra.default_bt_client;
        app.config = Some(config);
        app.mark_config_dirty();
        if bt_client_changed && let Some(config) = &app.config {
            crate::desktop::set_default_torrent_client(config.extra.default_bt_client);
        }
        if locale_changed && let Some(config) = &app.config {
            app.i18n.set_locale(&config.extra.locale);
        }
    }
}

fn data_dir() -> std::path::PathBuf {
    if let Ok(dir) = std::env::var("XDG_DATA_HOME")
        && !dir.is_empty()
    {
        return std::path::PathBuf::from(dir).join("gopeed");
    }
    if let Ok(home) = std::env::var("HOME") {
        return std::path::PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("gopeed");
    }
    std::path::PathBuf::from("./storage")
}

fn draw_settings_nav(
    ui: &mut Ui,
    app: &mut GopeedApp,
    palette: &Palette,
    selected: &mut SettingsSection,
) {
    let left = ui.max_rect().left();
    ui.painter().text(
        pos2(left + 16.0, ui.max_rect().top() + 24.0),
        Align2::LEFT_CENTER,
        app.i18n.t("setting").to_uppercase(),
        FontId::proportional(12.0),
        palette.text_muted,
    );
    let pad = 16.0;
    let mut y = 48.0 + 8.0;
    let items = [
        (SettingsSection::Basic, "basicSettings", IconKind::Tune),
        (
            SettingsSection::Downloads,
            "downloadSettings",
            IconKind::Download,
        ),
        (
            SettingsSection::Advanced,
            "advancedSettings",
            IconKind::Code,
        ),
    ];
    for (idx, (section, key, icon)) in items.into_iter().enumerate() {
        let item_rect = Rect::from_min_size(
            pos2(left + pad, ui.max_rect().top() + y),
            vec2(SIDEBAR_WIDTH - pad * 2.0, 34.0),
        );
        let active = *selected == section;
        let resp = ui.interact(
            item_rect,
            ui.scope_id().with(("settings-nav", idx)),
            Sense::click(),
        );
        if active {
            ui.painter()
                .rect_filled(item_rect, CornerRadius::same(4), palette.item_active_bg);
        }
        let fg = if active {
            palette.text_primary
        } else {
            palette.text_secondary
        };
        draw_icon(
            ui,
            Rect::from_center_size(
                pos2(item_rect.left() + 12.0 + 8.0, item_rect.center().y),
                vec2(16.0, 16.0),
            ),
            icon,
            fg,
        );
        let label_x = item_rect.left() + 12.0 + 16.0 + 12.0;
        let label = app.i18n.t(key);
        let shown = truncate_end(
            ui,
            &label,
            FontId::proportional(14.0),
            (item_rect.right() - label_x - 8.0).max(0.0),
        );
        ui.painter().text(
            pos2(label_x, item_rect.center().y),
            Align2::LEFT_CENTER,
            shown.clone(),
            FontId::proportional(14.0),
            fg,
        );
        if shown != label {
            resp.clone().on_hover_text(label);
        }
        if resp.clicked() {
            *selected = section;
        }
        y += 34.0 + 4.0;
    }
}

// ---------------------------------------------------------------------------
// Setting row helpers
// ---------------------------------------------------------------------------

fn item(
    ui: &mut Ui,
    palette: &Palette,
    title: &str,
    subtitle: Option<&str>,
    align_right: bool,
    control_width: f32,
    add: impl FnOnce(&mut Ui),
) {
    let avail = ui.available_width().max(0.0);
    let gap = 24.0;
    let min_label = 160.0;
    let min_control = 120.0;
    // Shrink the control column on narrow windows instead of overflowing the card.
    let control_w = control_width
        .min((avail - gap - min_label).max(min_control))
        .min(avail);
    let label_w = (avail - gap - control_w).max(0.0);
    let item_spacing_x = ui.spacing().item_spacing.x;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let label_response =
            ui.allocate_ui_with_layout(vec2(label_w, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(label_w);
                ui.add_space(2.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(title)
                            .color(palette.text_primary)
                            .size(14.0)
                            .strong(),
                    )
                    .wrap(),
                );
                if let Some(subtitle) = subtitle
                    && !subtitle.trim().is_empty()
                {
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(subtitle)
                                .color(palette.text_secondary)
                                .size(12.0),
                        )
                        .wrap(),
                    );
                }
            });
        // scope-based layouts only advance by their used content width; pad the
        // label column explicitly so every row shares the same control edge.
        let used_label_w = label_response.response.rect.width().min(label_w);
        ui.add_space((label_w - used_label_w).max(0.0) + gap);
        if align_right {
            ui.allocate_ui_with_layout(
                vec2(control_w, 0.0),
                Layout::right_to_left(Align::Center),
                |ui| {
                    ui.set_width(control_w);
                    ui.spacing_mut().item_spacing.x = item_spacing_x;
                    add(ui);
                },
            );
        } else {
            ui.allocate_ui_with_layout(vec2(control_w, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(control_w);
                ui.spacing_mut().item_spacing.x = item_spacing_x;
                add(ui);
            });
        }
    });
}

fn sep(ui: &mut Ui, palette: &Palette) {
    ui.add_space(12.0);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0, palette.border),
    );
    ui.add_space(12.0);
}

fn block_title(ui: &mut Ui, palette: &Palette, title: &str) {
    ui.add_space(2.0);
    ui.label(
        egui::RichText::new(title)
            .color(palette.text_secondary)
            .size(12.0)
            .strong(),
    );
    ui.add_space(8.0);
}

fn group<R>(ui: &mut Ui, palette: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    let width = ui.available_width();
    const INNER_MARGIN: f32 = 16.0;
    const STROKE_WIDTH: f32 = 1.0;
    let frame = egui::Frame::new()
        .fill(palette.card_bg)
        .stroke(Stroke::new(STROKE_WIDTH, palette.border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::same(INNER_MARGIN as i8));
    ui.scope(|ui| {
        ui.set_width(width);
        frame.show(ui, |ui| {
            // Frame::outer_rect adds both the inner margin and the stroke width;
            // reserve the stroke here so the card never grows wider than its column.
            ui.set_width((width - INNER_MARGIN * 2.0 - STROKE_WIDTH * 2.0).max(100.0));
            add(ui)
        })
    })
    .inner
    .inner
}

fn block_gap(ui: &mut Ui) {
    ui.add_space(18.0);
}

fn text_edit(ui: &mut Ui, value: &mut String, hint: &str, palette: &Palette, width: f32) -> bool {
    ui.add_sized(
        vec2(width, 34.0),
        egui::TextEdit::singleline(value)
            .hint_text(egui::RichText::new(hint).color(palette.search_hint))
            .text_color(palette.text_primary)
            .background_color(palette.input_bg)
            .margin(egui::Margin::symmetric(12, 8)),
    )
    .changed()
}

fn number(ui: &mut Ui, value: &mut i64, min: i64, max: i64, width: f32) {
    ui.add_sized(
        vec2(width, 32.0),
        egui::DragValue::new(value).range(min..=max).speed(1.0),
    );
}

fn switch_item(
    ui: &mut Ui,
    palette: &Palette,
    title: &str,
    subtitle: Option<&str>,
    value: &mut bool,
) {
    item(ui, palette, title, subtitle, true, CONTROL_WIDTH, |ui| {
        toggle_switch(ui, value, palette);
    });
}

fn text_item(
    ui: &mut Ui,
    palette: &Palette,
    title: &str,
    subtitle: Option<&str>,
    value: &mut String,
    hint: &str,
) {
    item(ui, palette, title, subtitle, false, CONTROL_WIDTH, |ui| {
        let width = ui.available_width();
        text_edit(ui, value, hint, palette, width);
    });
}

fn num_item(
    ui: &mut Ui,
    palette: &Palette,
    title: &str,
    subtitle: Option<&str>,
    value: &mut i64,
    min: i64,
    max: i64,
) {
    item(ui, palette, title, subtitle, true, CONTROL_WIDTH, |ui| {
        ui.allocate_ui_with_layout(
            vec2(NUMBER_WIDTH, 34.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                number(ui, value, min, max, NUMBER_WIDTH);
            },
        );
    });
}

// ---------------------------------------------------------------------------
// Basic settings
// ---------------------------------------------------------------------------

fn draw_basic_settings(
    ui: &mut Ui,
    ctx: &egui::Context,
    config: &mut Config,
    i18n: &crate::i18n::I18n,
    palette: &Palette,
) {
    // UI block
    block_title(ui, palette, &i18n.t("ui"));
    group(ui, palette, |ui| {
        item(
            ui,
            palette,
            &i18n.t("theme"),
            None,
            true,
            CONTROL_WIDTH,
            |ui| {
                theme_mode_selector(ui, config, palette, i18n);
            },
        );
        sep(ui, palette);
        item(
            ui,
            palette,
            &i18n.t("themeColor"),
            Some(&i18n.t("themeColorDescription")),
            true,
            CONTROL_WIDTH,
            |ui| {
                theme_color_selector(ui, config, palette);
            },
        );
        sep(ui, palette);
        item(
            ui,
            palette,
            &i18n.t("locale"),
            None,
            true,
            CONTROL_WIDTH,
            |ui| {
                let mut value = if config.extra.locale.is_empty() {
                    "system".to_string()
                } else {
                    config.extra.locale.clone()
                };
                let label = if value == "system" {
                    i18n.t("themeSystem")
                } else {
                    locale_label(&value).to_string()
                };
                egui::ComboBox::from_id_salt("language-select")
                    .width(220.0)
                    .selected_text(label)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(
                                &mut value,
                                "system".to_string(),
                                i18n.t("themeSystem"),
                            )
                            .clicked()
                        {
                            config.extra.locale = String::new();
                        }
                        for locale in [
                            "en", "zh", "zh_TW", "ja", "ko", "fr", "de", "es", "ru", "vi", "pt",
                            "it", "id", "tr", "uk", "pl", "ar", "ca", "fa", "hu", "sk", "ta", "az",
                            "sv",
                        ] {
                            if ui
                                .selectable_value(
                                    &mut value,
                                    locale.to_string(),
                                    locale_label(locale),
                                )
                                .clicked()
                            {
                                config.extra.locale = locale.to_string();
                            }
                        }
                    });
            },
        );
        sep(ui, palette);
        item(
            ui,
            palette,
            &i18n.t("uiScale"),
            Some(&i18n.t("uiScaleDescription")),
            true,
            CONTROL_WIDTH,
            |ui| {
                let mut scale = config.extra.ui_scale_percent;
                egui::ComboBox::from_id_salt("ui-scale")
                    .width(140.0)
                    .selected_text(format!("{scale}%"))
                    .show_ui(ui, |ui| {
                        for v in [80i64, 90, 100, 110, 125, 150] {
                            ui.selectable_value(&mut scale, v, format!("{v}%"));
                        }
                    });
                config.extra.ui_scale_percent = scale;
            },
        );
    });
    block_gap(ui);

    // General block
    block_title(ui, palette, &i18n.t("general"));
    group(ui, palette, |ui| {
        item(
            ui,
            palette,
            &i18n.t("startupWindow"),
            None,
            true,
            CONTROL_WIDTH,
            |ui| {
                let mut mode = config.extra.startup_mode().to_string();
                let selected = match mode.as_str() {
                    "minimized" => i18n.t("startupWindowMinimized"),
                    "tray" => i18n.t("startupWindowTray"),
                    _ => i18n.t("startupWindowNormal"),
                };
                let selected_w = ui
                    .painter()
                    .layout_no_wrap(selected.clone(), FontId::proportional(14.0), Color32::WHITE)
                    .size()
                    .x;
                let max_combo = CONTROL_WIDTH.min(ui.available_width()).max(200.0);
                let combo_w = (selected_w + 64.0).clamp(200.0, max_combo);
                egui::ComboBox::from_id_salt("startup-window-mode")
                    .width(combo_w)
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut mode,
                            "normal".to_string(),
                            i18n.t("startupWindowNormal"),
                        );
                        ui.selectable_value(
                            &mut mode,
                            "minimized".to_string(),
                            i18n.t("startupWindowMinimized"),
                        );
                        ui.selectable_value(
                            &mut mode,
                            "tray".to_string(),
                            i18n.t("startupWindowTray"),
                        );
                    });
                if config.extra.startup_mode() != mode {
                    config.extra.startup_window_mode = Some(mode);
                }
            },
        );
        sep(ui, palette);
        switch_item(
            ui,
            palette,
            &i18n.t("downloadProgressWindow"),
            Some(&i18n.t("downloadProgressWindowDescription")),
            &mut config.extra.show_download_progress_window,
        );
        sep(ui, palette);
        switch_item(
            ui,
            palette,
            &i18n.t("desktopNotification"),
            Some(&i18n.t("desktopNotificationDescription")),
            &mut config.extra.desktop_notification,
        );
        sep(ui, palette);
        item(
            ui,
            palette,
            &i18n.t("launchAtStartup"),
            None,
            true,
            CONTROL_WIDTH,
            |ui| {
                let mut v = autostart_enabled();
                if toggle_switch(ui, &mut v, palette).clicked() {
                    set_autostart(v);
                }
            },
        );
    });
    block_gap(ui);

    // About block
    block_title(ui, palette, &i18n.t("about"));
    group(ui, palette, |ui| {
        item(
            ui,
            palette,
            &i18n.t("homepage"),
            None,
            true,
            CONTROL_WIDTH,
            |ui| {
                if secondary_button(ui, &i18n.t("open"), palette).clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab("https://gopeed.com"));
                }
            },
        );
        sep(ui, palette);
        item(ui, palette, "GitHub", None, true, CONTROL_WIDTH, |ui| {
            if secondary_button(ui, &i18n.t("open"), palette).clicked() {
                ctx.open_url(egui::OpenUrl::new_tab(
                    "https://github.com/GopeedLab/gopeed",
                ));
            }
        });
        sep(ui, palette);
        switch_item(
            ui,
            palette,
            &i18n.t("analyticsEnabled"),
            Some(&i18n.t("analyticsEnabledDesc")),
            &mut config.extra.analytics_enabled,
        );
        sep(ui, palette);
        switch_item(
            ui,
            palette,
            &i18n.t("notifyWhenNewVersion"),
            None,
            &mut config.extra.notify_when_new_version,
        );
        sep(ui, palette);
        item(
            ui,
            palette,
            &i18n.t("version"),
            Some(&i18n.t_args("currentVersion", &[("version", env!("CARGO_PKG_VERSION"))])),
            false,
            CONTROL_WIDTH,
            |_ui| {},
        );
    });
}

fn autostart_enabled() -> bool {
    let Some(home) = std::env::var("HOME").ok() else {
        return false;
    };
    std::path::Path::new(&home)
        .join(".config")
        .join("autostart")
        .join("gopeed-desktop.desktop")
        .is_file()
}

fn set_autostart(enabled: bool) {
    let Some(home) = std::env::var("HOME").ok() else {
        return;
    };
    let dir = std::path::Path::new(&home)
        .join(".config")
        .join("autostart");
    let file = dir.join("gopeed-desktop.desktop");
    if enabled {
        let _ = std::fs::create_dir_all(&dir);
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "gopeed-desktop".to_string());
        let content = format!(
            "[Desktop Entry]\nType=Application\nName=Gopeed Lite\nExec={exe}\nX-GNOME-Autostart-enabled=true\n"
        );
        let _ = std::fs::write(file, content);
    } else {
        let _ = std::fs::remove_file(file);
    }
}

fn theme_mode_selector(
    ui: &mut Ui,
    config: &mut Config,
    palette: &Palette,
    i18n: &crate::i18n::I18n,
) {
    let modes: [(&str, String); 3] = [
        ("system", i18n.t("themeSystem")),
        ("light", i18n.t("themeLight")),
        ("dark", i18n.t("themeDark")),
    ];
    let current = if config.extra.theme_mode.is_empty() {
        "system".to_string()
    } else {
        config.extra.theme_mode.clone()
    };
    let gap = 8.0;
    let button_w = ((ui.available_width() - gap * 2.0) / 3.0).clamp(72.0, 104.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (mode, key) in modes {
            let selected = current == mode;
            let accent = theme_color(&config.extra.theme_color);
            let (rect, resp) = ui.allocate_exact_size(vec2(button_w, 74.0), Sense::click());
            if resp.clicked() {
                config.extra.theme_mode = if mode == "system" {
                    String::new()
                } else {
                    mode.to_string()
                };
            }
            let preview = Rect::from_min_size(rect.min, vec2(button_w, 52.0));
            ui.painter()
                .rect_filled(preview, CornerRadius::same(6), palette.card_bg);
            ui.painter().rect_stroke(
                preview,
                CornerRadius::same(6),
                Stroke::new(
                    if selected { 2.0 } else { 1.0 },
                    if selected {
                        palette.brand
                    } else {
                        palette.border
                    },
                ),
                StrokeKind::Inside,
            );
            // Preview surface
            let inner = preview.shrink(4.0);
            let (bg, side, line, accent_c) = match mode {
                "light" => (
                    Color32::from_rgb(0xF7, 0xF8, 0xF8),
                    Color32::from_rgb(0xE5, 0xE8, 0xE7),
                    Color32::from_rgb(0xB8, 0xBE, 0xBC),
                    Color32::from_rgb(
                        (accent.light >> 16) as u8,
                        (accent.light >> 8) as u8,
                        accent.light as u8,
                    ),
                ),
                "dark" => (
                    Color32::from_rgb(0x11, 0x13, 0x18),
                    Color32::from_rgb(0x20, 0x24, 0x2C),
                    Color32::from_rgb(0x67, 0x6D, 0x78),
                    Color32::from_rgb(
                        (accent.dark >> 16) as u8,
                        (accent.dark >> 8) as u8,
                        accent.dark as u8,
                    ),
                ),
                _ => (
                    Color32::from_rgb(0xF7, 0xF8, 0xF8),
                    Color32::from_rgb(0xE5, 0xE8, 0xE7),
                    Color32::from_rgb(0xB8, 0xBE, 0xBC),
                    Color32::from_rgb(
                        (accent.light >> 16) as u8,
                        (accent.light >> 8) as u8,
                        accent.light as u8,
                    ),
                ),
            };
            ui.painter().rect_filled(inner, CornerRadius::same(3), bg);
            if mode == "system" {
                let half = Rect::from_min_max(pos2(inner.center().x, inner.top()), inner.max);
                ui.painter().rect_filled(
                    half,
                    CornerRadius::same(3),
                    Color32::from_rgb(0x11, 0x13, 0x18),
                );
            }
            let side_rect = Rect::from_min_size(inner.min, vec2(14.0, inner.height()));
            ui.painter()
                .rect_filled(side_rect, CornerRadius::same(3), side);
            let line_x = inner.left() + 22.0;
            ui.painter().line_segment(
                [
                    pos2(line_x, inner.top() + 8.0),
                    pos2(line_x + 30.0, inner.top() + 8.0),
                ],
                Stroke::new(3.0, line),
            );
            ui.painter().line_segment(
                [
                    pos2(line_x, inner.top() + 16.0),
                    pos2(line_x + 20.0, inner.top() + 16.0),
                ],
                Stroke::new(3.0, line.gamma_multiply(0.65)),
            );
            ui.painter().line_segment(
                [
                    pos2(line_x, inner.bottom() - 6.0),
                    pos2(inner.right() - 6.0, inner.bottom() - 6.0),
                ],
                Stroke::new(3.0, accent_c),
            );
            ui.painter().text(
                pos2(rect.center().x, rect.bottom() - 8.0),
                Align2::CENTER_CENTER,
                &key,
                FontId::proportional(10.0),
                if selected {
                    palette.text_primary
                } else {
                    palette.text_secondary
                },
            );
        }
    });
}

fn theme_color_selector(ui: &mut Ui, config: &mut Config, palette: &Palette) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        for color in THEME_COLORS {
            let selected = config.extra.theme_color == color.key;
            let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
            if resp.clicked() {
                config.extra.theme_color = color.key.to_string();
            }
            let center = rect.center();
            ui.painter().circle_stroke(
                center,
                14.0,
                Stroke::new(
                    if selected { 2.0 } else { 1.0 },
                    if selected {
                        palette.text_primary
                    } else {
                        Color32::TRANSPARENT
                    },
                ),
            );
            let hex = if palette.dark {
                color.dark
            } else {
                color.light
            };
            ui.painter().circle_filled(
                center,
                10.0,
                Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8),
            );
            ui.painter()
                .circle_stroke(center, 10.0, Stroke::new(1.0, palette.border));
        }
    });
}

// ---------------------------------------------------------------------------
// Download settings
// ---------------------------------------------------------------------------

fn draw_download_settings(
    ui: &mut Ui,
    config: &mut Config,
    i18n: &crate::i18n::I18n,
    palette: &Palette,
) {
    block_title(ui, palette, &i18n.t("general"));
    group(ui, palette, |ui| {
        item(
            ui,
            palette,
            &i18n.t("downloadDir"),
            None,
            false,
            CONTROL_WIDTH,
            |ui| {
                let spacing = ui.spacing().item_spacing.x;
                let edit_w = (ui.available_width() - 30.0 - spacing).max(100.0);
                ui.horizontal(|ui| {
                    text_edit(
                        ui,
                        &mut config.download_dir,
                        &i18n.t("chooseDownloadDirectory"),
                        palette,
                        edit_w,
                    );
                    if outline_icon_button(ui, IconKind::Folder, palette, true).clicked()
                        && let Some(folder) = rfd::FileDialog::new().pick_folder()
                    {
                        config.download_dir = folder.display().to_string();
                    }
                });
            },
        );
        sep(ui, palette);
        item(
            ui,
            palette,
            &i18n.t("downloadCategories"),
            None,
            false,
            CONTROL_WIDTH,
            |ui| {
                categories_editor(ui, config, i18n, palette);
            },
        );
        sep(ui, palette);
        switch_item(
            ui,
            palette,
            &i18n.t("autoCategorizeByExtension"),
            Some(&i18n.t("autoCategorizeByExtensionDescription")),
            &mut config.auto_categorize,
        );
        sep(ui, palette);
        num_item(
            ui,
            palette,
            &i18n.t("maxRunning"),
            Some(&i18n.t("maxRunningDescription")),
            &mut config.max_running,
            1,
            256,
        );
        sep(ui, palette);
        switch_item(
            ui,
            palette,
            &i18n.t("defaultDirectDownload"),
            None,
            &mut config.extra.default_direct_download,
        );
        sep(ui, palette);
        switch_item(
            ui,
            palette,
            &i18n.t("autoStartTasks"),
            None,
            &mut config.auto_start_tasks,
        );
        sep(ui, palette);
        switch_item(
            ui,
            palette,
            &i18n.t("autoTorrentEnable"),
            None,
            &mut config.auto_torrent.enable,
        );
        sep(ui, palette);
        switch_item(
            ui,
            palette,
            &i18n.t("autoTorrentDeleteAfterDownload"),
            None,
            &mut config.auto_torrent.delete_after_download,
        );
        sep(ui, palette);
        switch_item(
            ui,
            palette,
            &i18n.t("autoDeleteMissingFileTasks"),
            None,
            &mut config.auto_delete_missing_file_tasks,
        );
    });
    block_gap(ui);

    block_title(ui, palette, "HTTP");
    group(ui, palette, |ui| {
        text_item(
            ui,
            palette,
            "User-Agent",
            Some(&i18n.t("defaultUserAgentDescription")),
            &mut config.protocol_config.http.user_agent,
            "",
        );
        sep(ui, palette);
        num_item(
            ui,
            palette,
            &i18n.t("connections"),
            None,
            &mut config.protocol_config.http.connections,
            1,
            256,
        );
        sep(ui, palette);
        switch_item(
            ui,
            palette,
            &i18n.t("useServerCtime"),
            None,
            &mut config.protocol_config.http.use_server_ctime,
        );
        sep(ui, palette);
        switch_item(
            ui,
            palette,
            &i18n.t("autoExtract"),
            None,
            &mut config.archive.auto_extract,
        );
        sep(ui, palette);
        switch_item(
            ui,
            palette,
            &i18n.t("deleteAfterExtract"),
            None,
            &mut config.archive.delete_after_extract,
        );
        sep(ui, palette);
        let mut unlimited = config.protocol_config.http.max_retries < 0;
        item(
            ui,
            palette,
            &i18n.t("unlimitedRetries"),
            Some(&i18n.t("httpRetriesDescription")),
            true,
            CONTROL_WIDTH,
            |ui| {
                if toggle_switch(ui, &mut unlimited, palette).clicked() {
                    config.protocol_config.http.max_retries = if unlimited { -1 } else { 5 };
                }
            },
        );
        if !unlimited {
            sep(ui, palette);
            num_item(
                ui,
                palette,
                &i18n.t("maxRetriesPerConnection"),
                None,
                &mut config.protocol_config.http.max_retries,
                0,
                100,
            );
        }
    });
    block_gap(ui);

    block_title(ui, palette, "FTP");
    group(ui, palette, |ui| {
        num_item(
            ui,
            palette,
            &i18n.t("connections"),
            None,
            &mut config.protocol_config.ftp.connections,
            1,
            4,
        );
    });
    block_gap(ui);

    block_title(ui, palette, "BitTorrent");
    group(ui, palette, |ui| {
        switch_item(
            ui,
            palette,
            &i18n.t("setAsDefaultBtClient"),
            None,
            &mut config.extra.default_bt_client,
        );
        sep(ui, palette);
        num_item(
            ui,
            palette,
            &i18n.t("listenPort"),
            None,
            &mut config.protocol_config.bt.listen_port,
            0,
            65535,
        );
        sep(ui, palette);
        let mut dht = !config.protocol_config.bt.disable_dht;
        item(
            ui,
            palette,
            &i18n.t("enableDht"),
            None,
            true,
            CONTROL_WIDTH,
            |ui| {
                if toggle_switch(ui, &mut dht, palette).clicked() {
                    config.protocol_config.bt.disable_dht = !dht;
                }
            },
        );
        sep(ui, palette);
        let mut pex = !config.protocol_config.bt.disable_pex;
        item(
            ui,
            palette,
            &i18n.t("enablePex"),
            None,
            true,
            CONTROL_WIDTH,
            |ui| {
                if toggle_switch(ui, &mut pex, palette).clicked() {
                    config.protocol_config.bt.disable_pex = !pex;
                }
            },
        );
        sep(ui, palette);
        switch_item(
            ui,
            palette,
            &i18n.t("seedKeep"),
            None,
            &mut config.protocol_config.bt.seed_keep,
        );
        sep(ui, palette);
        item(
            ui,
            palette,
            &i18n.t("seedRatio"),
            None,
            true,
            CONTROL_WIDTH,
            |ui| {
                ui.add_sized(
                    vec2(NUMBER_WIDTH, 32.0),
                    egui::DragValue::new(&mut config.protocol_config.bt.seed_ratio)
                        .range(0.0..=100.0)
                        .speed(0.1),
                );
            },
        );
        sep(ui, palette);
        num_item(
            ui,
            palette,
            &i18n.t("seedTime"),
            None,
            &mut config.protocol_config.bt.seed_time,
            0,
            100000,
        );
        sep(ui, palette);
        item(
            ui,
            palette,
            &i18n.t("subscribeTracker"),
            Some(&i18n.t("trackerSubscriptionsDescription")),
            false,
            CONTROL_WIDTH,
            |ui| {
                string_list_editor(
                    ui,
                    palette,
                    &mut config.protocol_config.bt.tracker_subscribe_urls,
                    "https://...",
                );
            },
        );
        sep(ui, palette);
        item(
            ui,
            palette,
            &i18n.t("addTracker"),
            Some(&i18n.t("onePerLine")),
            false,
            CONTROL_WIDTH,
            |ui| {
                let mut text = config.protocol_config.bt.custom_trackers.join("\n");
                let resp = ui.add(
                    egui::TextEdit::multiline(&mut text)
                        .desired_width(ui.available_width())
                        .desired_rows(3)
                        .hint_text(
                            egui::RichText::new(i18n.t("onePerLine")).color(palette.search_hint),
                        )
                        .text_color(palette.text_primary)
                        .background_color(palette.input_bg),
                );
                if resp.changed() {
                    config.protocol_config.bt.custom_trackers = text
                        .lines()
                        .map(|l| l.trim().to_string())
                        .filter(|l| !l.is_empty())
                        .collect();
                }
            },
        );
    });
    block_gap(ui);

    block_title(ui, palette, "HLS");
    group(ui, palette, |ui| {
        num_item(
            ui,
            palette,
            &i18n.t("connections"),
            None,
            &mut config.protocol_config.hls.segment_connections,
            1,
            256,
        );
        sep(ui, palette);
        num_item(
            ui,
            palette,
            &i18n.t("maxRetries"),
            None,
            &mut config.protocol_config.hls.max_retries,
            0,
            100,
        );
        sep(ui, palette);
        num_item(
            ui,
            palette,
            &i18n.t("timeout"),
            None,
            &mut config.protocol_config.hls.timeout_seconds,
            0,
            3600,
        );
        sep(ui, palette);
        switch_item(
            ui,
            palette,
            &i18n.t("prefetchContentLength"),
            None,
            &mut config.protocol_config.hls.prefetch_content_length,
        );
    });
    block_gap(ui);

    block_title(ui, palette, "ED2K");
    group(ui, palette, |ui| {
        num_item(
            ui,
            palette,
            &i18n.t("ed2kTcpPort"),
            None,
            &mut config.protocol_config.ed2k.listen_port,
            0,
            65535,
        );
        sep(ui, palette);
        num_item(
            ui,
            palette,
            &i18n.t("ed2kUdpPort"),
            None,
            &mut config.protocol_config.ed2k.udp_port,
            0,
            65535,
        );
        sep(ui, palette);
        text_item(
            ui,
            palette,
            &i18n.t("ed2kServerList"),
            Some(&i18n.t("onePerLine")),
            &mut config.protocol_config.ed2k.server_addr,
            "",
        );
        sep(ui, palette);
        text_item(
            ui,
            palette,
            &i18n.t("ed2kServerMet"),
            Some(&i18n.t("onePerLine")),
            &mut config.protocol_config.ed2k.server_met,
            "",
        );
        sep(ui, palette);
        text_item(
            ui,
            palette,
            &i18n.t("ed2kNodesDat"),
            Some(&i18n.t("onePerLine")),
            &mut config.protocol_config.ed2k.nodes_dat,
            "",
        );
    });
}

fn categories_editor(
    ui: &mut Ui,
    config: &mut Config,
    i18n: &crate::i18n::I18n,
    palette: &Palette,
) {
    let mut remove: Option<usize> = None;
    let count = config.categories.len();
    for (idx, category) in config.categories.iter_mut().enumerate() {
        if category.is_deleted {
            continue;
        }
        let avail = ui.available_width();
        let gap = ui.spacing().item_spacing.x;
        let delete_w = 30.0;
        let max_name_w = (avail - delete_w - gap * 2.0 - 100.0).max(80.0);
        let name_w = (avail * 0.3).clamp(100.0, 150.0).min(max_name_w);
        let path_w = (avail - name_w - delete_w - gap * 2.0).max(80.0);
        ui.horizontal(|ui| {
            let display_name = if category.name.is_empty() && !category.name_key.is_empty() {
                i18n.t(&category.name_key)
            } else {
                category.name.clone()
            };
            text_edit(ui, &mut category.name, &display_name, palette, name_w);
            text_edit(ui, &mut category.path, "", palette, path_w);
            if outline_icon_button(ui, IconKind::Delete, palette, true).clicked() {
                remove = Some(idx);
            }
        });
        let mut ext_text = category.extensions.join(", ");
        let changed = text_edit(
            ui,
            &mut ext_text,
            &i18n.t("categoryExtensionsEmptyHint"),
            palette,
            ui.available_width(),
        );
        if changed {
            category.extensions = ext_text
                .split(|c: char| c == ',' || c.is_whitespace())
                .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
                .filter(|s| !s.is_empty())
                .collect();
        }
        if idx + 1 < count {
            ui.add_space(8.0);
        }
    }
    if let Some(idx) = remove {
        if config.categories[idx].is_built_in {
            config.categories[idx].is_deleted = true;
        } else {
            config.categories.remove(idx);
        }
    }
    ui.add_space(8.0);
    let add = ui.add(
        egui::Button::new(
            egui::RichText::new(format!("+ {}", i18n.t("add")))
                .color(palette.text_primary)
                .size(12.0),
        )
        .fill(palette.card_bg)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(CornerRadius::same(4)),
    );
    if add.clicked() {
        let path = format!("{}/New Category", config.download_dir.trim_end_matches('/'));
        config.categories.push(DownloadCategory {
            name: "New Category".to_string(),
            path,
            name_key: String::new(),
            is_built_in: false,
            is_deleted: false,
            extensions: Vec::new(),
        });
    }
}

fn string_list_editor(ui: &mut Ui, palette: &Palette, list: &mut Vec<String>, hint: &str) {
    let mut remove: Option<usize> = None;
    let avail = ui.available_width();
    let gap = ui.spacing().item_spacing.x;
    let entry_w = (avail - 30.0 - gap).max(80.0);
    for (idx, value) in list.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            text_edit(ui, value, hint, palette, entry_w);
            if outline_icon_button(ui, IconKind::Delete, palette, true).clicked() {
                remove = Some(idx);
            }
        });
    }
    if let Some(idx) = remove {
        list.remove(idx);
    }
    let add = ui.add(
        egui::Button::new(
            egui::RichText::new(format!("+ {}", "Add / 添加"))
                .color(palette.text_primary)
                .size(12.0),
        )
        .fill(palette.card_bg)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(CornerRadius::same(4)),
    );
    if add.clicked() {
        list.push(String::new());
    }
}

// ---------------------------------------------------------------------------
// Advanced settings
// ---------------------------------------------------------------------------

fn draw_advanced_settings(
    ui: &mut Ui,
    config: &mut Config,
    i18n: &crate::i18n::I18n,
    palette: &Palette,
    open_log_dir: &mut bool,
) {
    block_title(ui, palette, "REST API");
    group(ui, palette, |ui| {
        item(
            ui,
            palette,
            &i18n.t("apiServerRuntimeStatus"),
            Some(if config.api.enable {
                "Enabled"
            } else {
                "Disabled"
            }),
            false,
            CONTROL_WIDTH,
            |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{}: {} ({})",
                        i18n.t("protocol"),
                        config.api.network,
                        config.api.address
                    ))
                    .color(palette.text_secondary)
                    .size(12.0),
                );
            },
        );
        sep(ui, palette);
        item(
            ui,
            palette,
            &i18n.t("listenAddress"),
            None,
            false,
            CONTROL_WIDTH,
            |ui| {
                let (mut host, mut port) = split_host_port(&config.api.address);
                let gap = ui.spacing().item_spacing.x;
                let port_w = 110.0;
                let host_w = (ui.available_width() - port_w - gap).max(80.0);
                ui.horizontal(|ui| {
                    let h = text_edit(ui, &mut host, "127.0.0.1", palette, host_w);
                    let p = text_edit(ui, &mut port, "9999", palette, port_w);
                    if h || p {
                        config.api.address = join_host_port(&host, &port);
                    }
                });
            },
        );
        sep(ui, palette);
        text_item(
            ui,
            palette,
            &i18n.t("apiToken"),
            None,
            &mut config.api.token,
            "",
        );
        sep(ui, palette);
        switch_item(ui, palette, "MCP", None, &mut config.api.mcp_enable);
    });
    block_gap(ui);

    block_title(ui, palette, &i18n.t("network"));
    group(ui, palette, |ui| {
        item(
            ui,
            palette,
            &i18n.t("proxy"),
            None,
            false,
            CONTROL_WIDTH,
            |ui| {
                let mut mode = if !config.proxy.enable {
                    0
                } else if config.proxy.system {
                    1
                } else {
                    2
                };
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut mode, 0, i18n.t("noProxy"));
                    ui.selectable_value(&mut mode, 1, i18n.t("systemProxy"));
                    ui.selectable_value(&mut mode, 2, i18n.t("customProxy"));
                });
                match mode {
                    0 => {
                        config.proxy.enable = false;
                        config.proxy.system = false;
                    }
                    1 => {
                        config.proxy.enable = true;
                        config.proxy.system = true;
                    }
                    _ => {
                        config.proxy.enable = true;
                        config.proxy.system = false;
                    }
                }
            },
        );
        if config.proxy.enable && !config.proxy.system {
            sep(ui, palette);
            item(
                ui,
                palette,
                &i18n.t("proxyProtocol"),
                None,
                false,
                CONTROL_WIDTH,
                |ui| {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut config.proxy.scheme, "http".into(), "HTTP");
                        ui.selectable_value(&mut config.proxy.scheme, "https".into(), "HTTPS");
                        ui.selectable_value(&mut config.proxy.scheme, "socks5".into(), "SOCKS5");
                    });
                },
            );
            sep(ui, palette);
            item(
                ui,
                palette,
                &i18n.t("server"),
                None,
                false,
                CONTROL_WIDTH,
                |ui| {
                    let (mut host, mut port) = split_host_port(&config.proxy.host);
                    let gap = ui.spacing().item_spacing.x;
                    let port_w = 130.0;
                    let host_w = (ui.available_width() - port_w - gap).max(80.0);
                    ui.horizontal(|ui| {
                        let h =
                            text_edit(ui, &mut host, i18n.t("server").as_str(), palette, host_w);
                        let p = text_edit(ui, &mut port, "8080", palette, port_w);
                        if h || p {
                            config.proxy.host = join_host_port(&host, &port);
                        }
                    });
                },
            );
            sep(ui, palette);
            text_item(
                ui,
                palette,
                &i18n.t("username"),
                None,
                &mut config.proxy.usr,
                "",
            );
            sep(ui, palette);
            item(
                ui,
                palette,
                &i18n.t("password"),
                None,
                false,
                CONTROL_WIDTH,
                |ui| {
                    let width = ui.available_width();
                    ui.add_sized(
                        vec2(width, 34.0),
                        egui::TextEdit::singleline(&mut config.proxy.pwd)
                            .password(true)
                            .text_color(palette.text_primary)
                            .background_color(palette.input_bg)
                            .margin(egui::Margin::symmetric(12, 8)),
                    );
                },
            );
        }
        sep(ui, palette);
        switch_item(
            ui,
            palette,
            &i18n.t("githubMirrorEnable"),
            Some(&i18n.t("githubMirrorDesc")),
            &mut config.github_mirror.enabled,
        );
        sep(ui, palette);
        item(
            ui,
            palette,
            &i18n.t("githubMirror"),
            None,
            false,
            CONTROL_WIDTH,
            |ui| {
                let avail = ui.available_width();
                let gap = ui.spacing().item_spacing.x;
                let combo_w = 90.0;
                let delete_w = 30.0;
                let url_w = (avail - combo_w - delete_w - gap * 2.0).max(80.0);
                let mut remove: Option<usize> = None;
                for (idx, mirror) in config.github_mirror.mirrors.iter_mut().enumerate() {
                    if mirror.is_deleted {
                        continue;
                    }
                    ui.horizontal(|ui| {
                        text_edit(ui, &mut mirror.url, "", palette, url_w);
                        let mut kind = mirror.mirror_type.clone();
                        egui::ComboBox::from_id_salt(("mirror-type", idx))
                            .width(combo_w)
                            .selected_text(kind.clone())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut kind, "ghProxy".into(), "ghProxy");
                                ui.selectable_value(&mut kind, "jsdelivr".into(), "jsdelivr");
                            });
                        mirror.mirror_type = kind;
                        if outline_icon_button(ui, IconKind::Delete, palette, true).clicked() {
                            remove = Some(idx);
                        }
                    });
                }
                if let Some(idx) = remove {
                    config.github_mirror.mirrors.remove(idx);
                }
                ui.add_space(4.0);
                let add = ui.add(
                    egui::Button::new(egui::RichText::new("+ Add / 添加").size(12.0))
                        .fill(palette.card_bg)
                        .stroke(Stroke::new(1.0, palette.border)),
                );
                if add.clicked() {
                    config.github_mirror.mirrors.push(crate::api::GithubMirror {
                        mirror_type: "ghProxy".to_string(),
                        url: String::new(),
                        is_built_in: false,
                        is_deleted: false,
                    });
                }
            },
        );
    });
    block_gap(ui);

    block_title(ui, palette, &i18n.t("developer"));
    group(ui, palette, |ui| {
        switch_item(
            ui,
            palette,
            &i18n.t("webhookEnable"),
            Some(&i18n.t("webhookDesc")),
            &mut config.webhook.enable,
        );
        sep(ui, palette);
        item(
            ui,
            palette,
            &i18n.t("webhookPush"),
            Some(&i18n.t("webhookPushDescription")),
            false,
            CONTROL_WIDTH,
            |ui| {
                string_list_editor(ui, palette, &mut config.webhook.urls, "https://...");
            },
        );
        sep(ui, palette);
        switch_item(
            ui,
            palette,
            &i18n.t("scriptEnable"),
            Some(&i18n.t("scriptDesc")),
            &mut config.script.enable,
        );
        sep(ui, palette);
        item(
            ui,
            palette,
            &i18n.t("scriptExecution"),
            Some(&i18n.t("scriptExecutionDescription")),
            false,
            CONTROL_WIDTH,
            |ui| {
                string_list_editor(ui, palette, &mut config.script.paths, "/path/to/script.sh");
            },
        );
        sep(ui, palette);
        item(
            ui,
            palette,
            &i18n.t("logDirectory"),
            None,
            true,
            CONTROL_WIDTH,
            |ui| {
                if secondary_button(ui, &i18n.t("open"), palette).clicked() {
                    *open_log_dir = true;
                }
            },
        );
    });
}

fn split_host_port(raw: &str) -> (String, String) {
    if let Some((host, port)) = raw.rsplit_once(':')
        && !host.contains(':')
    {
        return (host.to_string(), port.to_string());
    }
    (raw.to_string(), String::new())
}

fn join_host_port(host: &str, port: &str) -> String {
    if port.trim().is_empty() {
        host.trim().to_string()
    } else {
        format!("{}:{}", host.trim(), port.trim())
    }
}
