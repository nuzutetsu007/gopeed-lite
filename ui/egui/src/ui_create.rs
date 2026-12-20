use egui::{CornerRadius, ScrollArea, Sense, Stroke, Ui, pos2, vec2};

use crate::app::{GopeedApp, ProxyMode};
use crate::theme::Palette;
use crate::widgets::*;

#[derive(Default)]
pub struct CreateOutcome {
    pub close: bool,
    pub submit: bool,
}

pub fn create_window(ctx: &egui::Context, app: &mut GopeedApp) {
    let title = format!("Gopeed Lite - {}", app.i18n.t("create"));
    let builder = egui::ViewportBuilder::default()
        .with_title(title.clone())
        .with_inner_size([820.0, 620.0])
        .with_min_inner_size([560.0, 440.0])
        .with_decorations(false)
        .with_resizable(true)
        .with_drag_and_drop(true)
        .with_app_id("gopeed-lite");
    let viewport_id = egui::ViewportId::from_hash_of("create-task-window");
    ctx.show_viewport_immediate(viewport_id, builder, |ui, _class| {
        let child_ctx = ui.ctx().clone();
        let palette = app.palette();
        palette.apply(&child_ctx);
        if child_ctx.input(|i| i.viewport().close_requested()) {
            if app.create.creating {
                child_ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            } else {
                app.create.open = false;
                return;
            }
        }
        let dropped: Vec<String> = child_ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_string_lossy().to_string())
                .collect()
        });
        if !dropped.is_empty() {
            if dropped.len() == 1 && dropped[0].to_lowercase().ends_with(".torrent") {
                app.create.url = dropped[0].clone();
            } else {
                app.toast(app.i18n.t("torrentOnly"));
            }
        }
        let maximized = child_ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let mut header_close = false;
        egui::Panel::top("create-window-titlebar")
            .exact_size(crate::ui_desktop::WINDOW_HEADER_HEIGHT)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(palette.bg))
            .show(ui, |ui| {
                let resp = crate::ui_desktop::window_header(
                    ui,
                    &child_ctx,
                    &palette,
                    Some(&title),
                    app.minimize_available,
                    true,
                    maximized,
                );
                header_close = resp.close_clicked;
            });
        if header_close {
            if app.create.creating {
                app.toast(if app.i18n.is_zh() {
                    "任务创建中，请稍候".to_string()
                } else {
                    "Creating task, please wait".to_string()
                });
            } else {
                app.create.open = false;
            }
        }
        if !app.create.open {
            return;
        }
        let width = (child_ctx.content_rect().width()).max(400.0);
        let mut outcome = CreateOutcome::default();
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(palette.side_bg))
            .show(ui, |ui| {
                let height = ui.available_height();
                outcome = create_body(ui, &child_ctx, app, &palette, width, height, false);
            });
        if outcome.submit {
            app.submit_create(&child_ctx);
        }
        if outcome.close && !app.create.creating {
            app.create.open = false;
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn create_body(
    ui: &mut Ui,
    ctx: &egui::Context,
    app: &mut GopeedApp,
    palette: &Palette,
    width: f32,
    height: f32,
    show_header: bool,
) -> CreateOutcome {
    let mut outcome = CreateOutcome::default();
    if show_header {
        // Header 44 px (embedded modal fallback only).
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(24, 12))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(app.i18n.t("create"))
                            .color(palette.text_primary)
                            .size(18.0)
                            .strong(),
                    );
                });
            });
    }
    let header_h = if show_header { 44.0 } else { 0.0 };
    let footer_h = 66.0;
    let scroll_h = (height - header_h - footer_h).max(120.0);
    ScrollArea::vertical()
        .id_salt("create-form-scroll")
        .max_height(scroll_h)
        .auto_shrink([false; 2])
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin {
                    left: 24,
                    right: 24,
                    top: 16,
                    bottom: 20,
                })
                .show(ui, |ui| {
                    draw_form(ui, app, palette, width);
                });
        });
    // Footer with top border.
    let footer_top = ui.cursor().top();
    ui.painter().line_segment(
        [
            egui::pos2(ui.min_rect().left() + 24.0, footer_top),
            egui::pos2(ui.min_rect().left() + width - 24.0, footer_top),
        ],
        Stroke::new(1.0, palette.border),
    );
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(24.0);
            let confirm_text = if app.create.creating {
                "…".to_string()
            } else {
                app.i18n.t("confirm")
            };
            let confirm = egui::Button::new(
                egui::RichText::new(confirm_text)
                    .color(palette.primary_action_fg)
                    .size(14.0),
            )
            .fill(palette.primary_action_bg)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(4))
            .min_size(vec2(100.0, 34.0));
            if ui.add_enabled(!app.create.creating, confirm).clicked() {
                outcome.submit = true;
            }
            ui.add_space(12.0);
            let cancel = egui::Button::new(
                egui::RichText::new(app.i18n.t("cancel"))
                    .color(palette.text_primary)
                    .size(14.0),
            )
            .fill(palette.card_bg)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(4))
            .min_size(vec2(100.0, 34.0));
            if ui.add_enabled(!app.create.creating, cancel).clicked() {
                outcome.close = true;
            }
        });
    });
    let _ = ctx;
    outcome
}

fn form_row<R>(ui: &mut Ui, label: &str, palette: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        ui.allocate_ui_with_layout(
            vec2(104.0, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.add_space(8.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(label)
                            .color(palette.text_primary)
                            .size(13.0),
                    )
                    .wrap(),
                );
            },
        );
        ui.vertical(|ui| add(ui)).inner
    })
    .inner
}

fn draw_form(ui: &mut Ui, app: &mut GopeedApp, palette: &Palette, width: f32) {
    let control_width = width - 24.0 * 2.0 - 104.0 - 12.0;

    // Download link (multiline, 120 px).
    form_row(ui, &app.i18n.t("downloadLink"), palette, |ui| {
        ui.add(
            egui::TextEdit::multiline(&mut app.create.url)
                .hint_text(
                    egui::RichText::new(app.i18n.t("pasteDownloadLinks"))
                        .color(palette.search_hint),
                )
                .text_color(palette.text_primary)
                .background_color(palette.card_bg)
                .desired_width(control_width)
                .desired_rows(5)
                .margin(egui::Margin::symmetric(12, 11)),
        );
    });
    ui.add_space(8.0);

    form_row(ui, &app.i18n.t("rename"), palette, |ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.create.rename)
                .hint_text(
                    egui::RichText::new(app.i18n.t("keepOriginalName")).color(palette.search_hint),
                )
                .text_color(palette.text_primary)
                .background_color(palette.card_bg)
                .desired_width(control_width)
                .margin(egui::Margin::symmetric(12, 9)),
        );
    });
    ui.add_space(4.0);

    form_row(ui, &app.i18n.t("connections"), palette, |ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.create.connections)
                .hint_text(egui::RichText::new(app.i18n.t("enterCount")).color(palette.search_hint))
                .text_color(palette.text_primary)
                .background_color(palette.card_bg)
                .desired_width(168.0)
                .margin(egui::Margin::symmetric(12, 9)),
        );
    });
    ui.add_space(4.0);

    form_row(ui, &app.i18n.t("directory"), palette, |ui| {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut app.create.directory)
                    .hint_text(
                        egui::RichText::new(app.i18n.t("chooseDownloadDirectory"))
                            .color(palette.search_hint),
                    )
                    .text_color(palette.text_primary)
                    .background_color(palette.card_bg)
                    .desired_width(control_width - 44.0)
                    .margin(egui::Margin::symmetric(12, 9)),
            );
            if outline_icon_button(ui, IconKind::Folder, palette, true).clicked()
                && let Some(folder) = rfd::FileDialog::new().pick_folder()
            {
                app.create.directory = folder.display().to_string();
            }
        });
    });
    ui.add_space(4.0);

    form_row(ui, &app.i18n.t("directDownload"), palette, |ui| {
        ui.horizontal(|ui| {
            toggle_switch(ui, &mut app.create.direct_download, palette);
            ui.label(
                egui::RichText::new(app.i18n.t("directDownloadDescription"))
                    .color(palette.text_secondary)
                    .size(12.0),
            );
        });
    });
    ui.add_space(8.0);

    // Advanced disclosure toggle (ghost button with drawn chevron so it never
    // depends on a Unicode arrow glyph being present in the CJK fallback font).
    ui.horizontal(|ui| {
        ui.add_space(104.0 + 12.0);
        let label = app.i18n.t("advanced");
        let text_color = palette.text_primary;
        let galley = ui.painter().layout_no_wrap(
            label.clone(),
            egui::FontId::proportional(14.0),
            text_color,
        );
        let text_size = galley.size();
        let arrow_w = 16.0;
        let gap = 8.0;
        let size = vec2(text_size.x + gap + arrow_w, 28.0);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
        if resp.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(4), palette.item_active_bg);
        }
        let text_pos = pos2(rect.left(), rect.center().y);
        ui.painter().galley(text_pos, galley, text_color);
        let arrow_center = pos2(rect.right() - arrow_w / 2.0, rect.center().y);
        let dir = if app.create.show_advanced { -1.0 } else { 1.0 };
        let stroke = Stroke::new(1.6, palette.text_secondary);
        let r = 4.0;
        ui.painter().line_segment(
            [
                pos2(arrow_center.x - r, arrow_center.y - dir * r * 0.5),
                pos2(arrow_center.x, arrow_center.y + dir * r * 0.5),
            ],
            stroke,
        );
        ui.painter().line_segment(
            [
                pos2(arrow_center.x, arrow_center.y + dir * r * 0.5),
                pos2(arrow_center.x + r, arrow_center.y - dir * r * 0.5),
            ],
            stroke,
        );
        if resp.clicked() {
            app.create.show_advanced = !app.create.show_advanced;
        }
    });
    ui.add_space(4.0);

    if !app.create.show_advanced {
        return;
    }

    // Protocol options tabs: HTTP / BitTorrent
    ui.horizontal(|ui| {
        ui.add_space(104.0 + 12.0);
        let tab = ui.selectable_value(&mut app.connect_tab, 0, "HTTP");
        let _ = tab;
        ui.selectable_value(&mut app.connect_tab, 1, "BitTorrent");
    });
    ui.add_space(8.0);
    if app.connect_tab == 1 {
        form_row(ui, &app.i18n.t("trackers"), palette, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut app.create.trackers)
                    .hint_text(
                        egui::RichText::new(app.i18n.t("oneTrackerPerLine"))
                            .color(palette.search_hint),
                    )
                    .text_color(palette.text_primary)
                    .background_color(palette.card_bg)
                    .desired_width(control_width)
                    .desired_rows(3),
            );
        });
        ui.add_space(8.0);
    } else {
        form_row(ui, &app.i18n.t("proxy"), palette, |ui| {
            ui.horizontal(|ui| {
                for (mode, key) in [
                    (ProxyMode::Follow, "followSettings"),
                    (ProxyMode::None, "noProxy"),
                    (ProxyMode::Custom, "customProxy"),
                ] {
                    let selected = app.create.proxy_mode == mode;
                    if ui.selectable_label(selected, app.i18n.t(key)).clicked() {
                        app.create.proxy_mode = mode;
                    }
                }
            });
        });
        ui.add_space(4.0);
        if app.create.proxy_mode == ProxyMode::Custom {
            form_row(ui, &app.i18n.t("proxyProtocol"), palette, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut app.create.proxy_scheme, "http".into(), "HTTP");
                    ui.selectable_value(&mut app.create.proxy_scheme, "https".into(), "HTTPS");
                    ui.selectable_value(&mut app.create.proxy_scheme, "socks5".into(), "SOCKS5");
                });
            });
            ui.add_space(4.0);
            form_row(ui, &app.i18n.t("server"), palette, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut app.create.proxy_host)
                            .hint_text(
                                egui::RichText::new(app.i18n.t("server"))
                                    .color(palette.search_hint),
                            )
                            .text_color(palette.text_primary)
                            .background_color(palette.card_bg)
                            .desired_width((control_width - 8.0) * 0.6),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut app.create.proxy_port)
                            .hint_text(
                                egui::RichText::new(app.i18n.t("port")).color(palette.search_hint),
                            )
                            .text_color(palette.text_primary)
                            .background_color(palette.card_bg)
                            .desired_width((control_width - 8.0) * 0.4),
                    );
                });
            });
            ui.add_space(4.0);
            form_row(ui, &app.i18n.t("username"), palette, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.create.proxy_user)
                        .text_color(palette.text_primary)
                        .background_color(palette.card_bg)
                        .desired_width(control_width),
                );
            });
            ui.add_space(4.0);
            form_row(ui, &app.i18n.t("password"), palette, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.create.proxy_pass)
                        .password(true)
                        .text_color(palette.text_primary)
                        .background_color(palette.card_bg)
                        .desired_width(control_width),
                );
            });
            ui.add_space(4.0);
        }
        // HTTP headers editor
        form_row(ui, &app.i18n.t("httpHeader"), palette, |ui| {
            let mut remove_idx = None;
            let rows = app.create.headers.len();
            for (idx, (key, value)) in app.create.headers.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(key)
                            .hint_text("User-Agent")
                            .text_color(palette.text_primary)
                            .background_color(palette.card_bg)
                            .desired_width((control_width - 70.0) * 0.45),
                    );
                    ui.add(
                        egui::TextEdit::singleline(value)
                            .hint_text("Value")
                            .text_color(palette.text_primary)
                            .background_color(palette.card_bg)
                            .desired_width((control_width - 70.0) * 0.55),
                    );
                    if outline_icon_button(ui, IconKind::Close, palette, true).clicked() {
                        remove_idx = Some(idx);
                    }
                });
                if idx + 1 < rows {
                    ui.add_space(2.0);
                }
            }
            if let Some(idx) = remove_idx {
                app.create.headers.remove(idx);
            }
            ui.add_space(2.0);
            let add = ui.add(
                egui::Button::new(
                    egui::RichText::new(format!("+ {}", app.i18n.t("add")))
                        .color(palette.text_primary)
                        .size(12.0),
                )
                .fill(palette.card_bg)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(4)),
            );
            if add.clicked() {
                app.create.headers.push((String::new(), String::new()));
            }
        });
        ui.add_space(6.0);
        form_row(ui, &app.i18n.t("skipVerifyCert"), palette, |ui| {
            toggle_switch(ui, &mut app.create.skip_verify_cert, palette);
        });
        ui.add_space(4.0);
        form_row(ui, &app.i18n.t("autoTorrentEnable"), palette, |ui| {
            toggle_switch(ui, &mut app.create.auto_torrent, palette);
        });
        ui.add_space(4.0);
        form_row(ui, &app.i18n.t("autoExtract"), palette, |ui| {
            toggle_switch(ui, &mut app.create.auto_extract, palette);
        });
        ui.add_space(4.0);
        form_row(ui, &app.i18n.t("archivePassword"), palette, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut app.create.archive_password)
                    .hint_text(
                        egui::RichText::new(app.i18n.t("archivePasswordHint"))
                            .color(palette.search_hint),
                    )
                    .text_color(palette.text_primary)
                    .background_color(palette.card_bg)
                    .desired_width(control_width),
            );
        });
        ui.add_space(4.0);
        form_row(ui, &app.i18n.t("deleteAfterExtract"), palette, |ui| {
            toggle_switch(ui, &mut app.create.delete_after_extract, palette);
        });
        ui.add_space(4.0);
        form_row(ui, &app.i18n.t("checksumAlgorithm"), palette, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut app.create.checksum_algorithm, "md5".into(), "MD5");
                ui.selectable_value(&mut app.create.checksum_algorithm, "sha1".into(), "SHA-1");
                ui.selectable_value(
                    &mut app.create.checksum_algorithm,
                    "sha256".into(),
                    "SHA-256",
                );
            });
        });
        ui.add_space(4.0);
        form_row(ui, &app.i18n.t("checksumHash"), palette, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut app.create.checksum_hash)
                    .hint_text(
                        egui::RichText::new(app.i18n.t("checksumExpectedHint"))
                            .color(palette.search_hint),
                    )
                    .text_color(palette.text_primary)
                    .background_color(palette.card_bg)
                    .desired_width(control_width),
            );
        });
        ui.add_space(8.0);
    }
}
