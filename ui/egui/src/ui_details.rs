use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Ui, UiBuilder, pos2, vec2,
};
use serde_json::Value;

use crate::api::{TaskRecord, TaskStatus};
use crate::app::{GopeedApp, RAIL_WIDTH, SIDEBAR_WIDTH};
use crate::format::{byte_size, format_remaining, format_timestamp, transfer_rate};
use crate::theme::Palette;
use crate::widgets::*;

pub fn task_details_drawer(ctx: &egui::Context, app: &mut GopeedApp, palette: &Palette) {
    let task = match app
        .selected_task_id
        .as_ref()
        .and_then(|id| app.find_task(id))
    {
        Some(task) => task,
        None => return,
    };
    let screen = ctx.content_rect();
    let content_rect = Rect::from_min_max(
        pos2(
            screen.left() + RAIL_WIDTH + SIDEBAR_WIDTH,
            screen.top() + 48.0,
        ),
        screen.max,
    );
    let viewport_width = screen.width();
    let drawer_width = (viewport_width * 0.42)
        .clamp(440.0, 720.0)
        .min(content_rect.width());
    let area_size = content_rect.size();
    let mut close = false;

    egui::Area::new(egui::Id::unique("task-details-drawer-area"))
        .fixed_pos(content_rect.min)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.set_min_size(area_size);
            ui.set_max_size(area_size);
            let local = Rect::from_min_size(Pos2::ZERO, area_size);
            let backdrop_rect = Rect::from_min_max(
                local.min,
                pos2(local.right() - drawer_width, local.bottom()),
            );
            let backdrop_resp = ui.interact(
                backdrop_rect,
                ui.scope_id().with("drawer-backdrop"),
                Sense::click(),
            );
            ui.painter().rect_filled(
                backdrop_rect,
                CornerRadius::same(0),
                Color32::from_black_alpha(90),
            );
            if backdrop_resp.clicked() {
                close = true;
            }
            let drawer_rect =
                Rect::from_min_max(pos2(local.right() - drawer_width, local.top()), local.max);
            let bg = if palette.dark {
                palette.bg
            } else {
                palette.card_bg
            };
            ui.painter()
                .rect_filled(drawer_rect, CornerRadius::same(0), bg);
            ui.painter().line_segment(
                [drawer_rect.left_top(), drawer_rect.left_bottom()],
                Stroke::new(1.0, palette.header_divider),
            );
            ui.painter().line_segment(
                [drawer_rect.left_top(), drawer_rect.right_top()],
                Stroke::new(1.0, palette.header_divider),
            );

            // Header
            let header_rect = Rect::from_min_size(drawer_rect.min, vec2(drawer_rect.width(), 48.0));
            ui.painter().text(
                pos2(header_rect.left() + 24.0, header_rect.center().y),
                Align2::LEFT_CENTER,
                app.i18n.t("taskDetails"),
                FontId::proportional(16.0),
                palette.text_primary,
            );
            ui.painter().line_segment(
                [header_rect.left_bottom(), header_rect.right_bottom()],
                Stroke::new(1.0, palette.header_divider),
            );
            let close_rect = Rect::from_center_size(
                pos2(header_rect.right() - 16.0 - 14.0, header_rect.center().y),
                vec2(28.0, 28.0),
            );
            let close_resp = ui.interact(
                close_rect,
                ui.scope_id().with("drawer-close"),
                Sense::click(),
            );
            if close_resp.hovered() {
                ui.painter()
                    .rect_filled(close_rect, CornerRadius::same(4), palette.item_active_bg);
            }
            draw_icon(
                ui,
                close_rect.shrink(5.0),
                IconKind::Close,
                palette.text_secondary,
            );
            if close_resp.clicked() {
                close = true;
            }

            // Tabs row
            let tabs_rect = Rect::from_min_size(
                pos2(drawer_rect.left(), header_rect.bottom()),
                vec2(drawer_rect.width(), 48.0),
            );
            ui.painter().line_segment(
                [tabs_rect.left_bottom(), tabs_rect.right_bottom()],
                Stroke::new(1.0, palette.border),
            );
            let tabs: Vec<(usize, String)> = if task.is_group {
                vec![
                    (0, app.i18n.t("taskDetailsInfoTab")),
                    (1, app.i18n.t("taskDetailsFilesTab")),
                ]
            } else {
                vec![
                    (0, app.i18n.t("taskDetailsInfoTab")),
                    (1, app.i18n.t("taskDetailsFilesTab")),
                    (2, app.i18n.t("taskDetailsStatsTab")),
                ]
            };
            let mut tab_x = tabs_rect.left() + 24.0;
            for (idx, label) in tabs {
                let width = ui
                    .painter()
                    .layout_no_wrap(label.clone(), FontId::proportional(13.0), Color32::WHITE)
                    .size()
                    .x;
                let tab_rect = Rect::from_min_size(
                    pos2(tab_x, tabs_rect.top()),
                    vec2(width, tabs_rect.height()),
                );
                let resp = ui.interact(tab_rect, ui.scope_id().with(("tab", idx)), Sense::click());
                let active = app.details_tab == idx;
                if resp.clicked() {
                    app.details_tab = idx;
                    app.edit_url = None;
                }
                ui.painter().text(
                    pos2(tab_x, tabs_rect.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(13.0),
                    if active {
                        palette.text_primary
                    } else {
                        palette.text_secondary
                    },
                );
                if active {
                    ui.painter().line_segment(
                        [
                            pos2(tab_x, tabs_rect.bottom() - 1.0),
                            pos2(tab_x + width, tabs_rect.bottom() - 1.0),
                        ],
                        Stroke::new(2.0, palette.text_primary),
                    );
                }
                tab_x += width + 24.0;
            }

            let body_rect = Rect::from_min_max(
                pos2(drawer_rect.left(), tabs_rect.bottom()),
                drawer_rect.max,
            );
            ui.scope_builder(UiBuilder::new().max_rect(body_rect), |ui| {
                match app.details_tab {
                    0 => draw_info_tab(ui, ctx, app, &task, palette, body_rect),
                    1 => draw_files_tab(ui, ctx, app, &task, palette, body_rect),
                    _ => draw_stats_tab(ui, app, &task, palette, body_rect),
                }
            });
        });
    if close {
        app.selected_task_id = None;
        app.edit_url = None;
    }
}

fn draw_info_tab(
    ui: &mut Ui,
    ctx: &egui::Context,
    app: &mut GopeedApp,
    task: &TaskRecord,
    palette: &Palette,
    rect: Rect,
) {
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
    let mut content_ui = child.new_child(UiBuilder::new().max_rect(rect.shrink2(vec2(24.0, 24.0))));
    egui::ScrollArea::vertical()
        .id_salt(("task-info-scroll", &task.id))
        .auto_shrink([false; 2])
        .show(&mut content_ui, |ui| {
            let completed = task.status == TaskStatus::Completed;
            let status_text = match task.status {
                TaskStatus::Downloading => {
                    if task.waiting {
                        app.i18n.t("waiting")
                    } else {
                        app.i18n.t("downloading")
                    }
                }
                TaskStatus::Completed => app.i18n.t("completed"),
                TaskStatus::Paused => app.i18n.t("pause"),
                TaskStatus::Failed => app.i18n.t("failed"),
            };
            let size = match task.total_bytes {
                Some(total) => {
                    if completed {
                        byte_size(total)
                    } else {
                        format!(
                            "{} / {}",
                            byte_size(task.downloaded_bytes),
                            byte_size(total)
                        )
                    }
                }
                None => byte_size(task.downloaded_bytes),
            };
            info_row(ui, &app.i18n.t("name"), &task.name, palette, false);
            info_row(
                ui,
                &app.i18n.t("status"),
                &status_text,
                palette,
                task.status == TaskStatus::Failed,
            );
            if let Some(error) = &task.error
                && !error.detail.is_empty()
            {
                info_row(ui, &app.i18n.t("error"), &error.detail, palette, true);
            }
            info_row(ui, &app.i18n.t("size"), &size, palette, false);
            if task.speed_bytes > 0 || completed {
                info_row(
                    ui,
                    &app.i18n.t("speed"),
                    &transfer_rate(task.speed_bytes),
                    palette,
                    false,
                );
            }
            if task.uploading {
                info_row(
                    ui,
                    &app.i18n.t("uploadSpeed"),
                    &transfer_rate(task.upload_speed_bytes),
                    palette,
                    false,
                );
            }
            if completed {
                let dur = format_duration(task.used_ms, &app.i18n);
                info_row(ui, &app.i18n.t("downloadDuration"), &dur, palette, false);
            } else if task.status == TaskStatus::Paused {
                info_row(ui, &app.i18n.t("remaining"), "—", palette, false);
            } else if let Some(secs) = task.remaining_seconds {
                info_row(
                    ui,
                    &app.i18n.t("remaining"),
                    &format_remaining(secs, &app.i18n),
                    palette,
                    false,
                );
            }
            if !task.created_at.is_empty() {
                info_row(
                    ui,
                    &app.i18n.t("createdAt"),
                    &format_timestamp(&task.created_at),
                    palette,
                    false,
                );
            }
            if completed {
                let done = task
                    .done_at
                    .as_deref()
                    .map(format_timestamp)
                    .unwrap_or_else(|| "—".to_string());
                info_row(ui, &app.i18n.t("doneAt"), &done, palette, false);
            }
            ui.add_space(2.0);
            ui.separator();
            ui.add_space(6.0);

            // Download URL block
            if !task.is_group {
                if let Some(editing) = app.edit_url.as_mut() {
                    ui.label(
                        egui::RichText::new(app.i18n.t("downloadLink"))
                            .color(palette.text_muted)
                            .size(10.0)
                            .strong(),
                    );
                    ui.add_space(4.0);
                    ui.add(
                        egui::TextEdit::multiline(editing)
                            .desired_width(f32::INFINITY)
                            .desired_rows(2)
                            .text_color(palette.text_primary)
                            .background_color(palette.input_bg),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if secondary_button(ui, &app.i18n.t("save"), palette).clicked()
                            && let Some(url) = app.edit_url.clone()
                        {
                            let url = url.trim().to_string();
                            if !url.is_empty() {
                                app.update_task_url(ctx, task.id.clone(), url);
                            }
                        }
                        if secondary_button(ui, &app.i18n.t("cancel"), palette).clicked() {
                            app.edit_url = None;
                        }
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(app.i18n.t("downloadLink"))
                                .color(palette.text_muted)
                                .size(10.0)
                                .strong(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if task.can_update_url()
                                && small_button(ui, &app.i18n.t("edit"), palette).clicked()
                            {
                                app.edit_url = Some(task.url.clone());
                            }
                            if small_icon_button(ui, IconKind::File, palette, &app.i18n.t("copy"))
                                .clicked()
                            {
                                ctx.copy_text(task.url.clone());
                            }
                        });
                    });
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&task.url)
                                .color(palette.text_primary)
                                .size(12.0),
                        )
                        .wrap(),
                    );
                    ui.add_space(10.0);
                }
            }

            // Storage path block
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(app.i18n.t("storagePath"))
                        .color(palette.text_muted)
                        .size(10.0)
                        .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if small_icon_button(ui, IconKind::File, palette, &app.i18n.t("copy")).clicked()
                    {
                        ctx.copy_text(task.storage_path.clone());
                    }
                    if small_icon_button(ui, IconKind::Folder, palette, &app.i18n.t("open"))
                        .clicked()
                    {
                        app.open_storage(&task.storage_path);
                    }
                });
            });
            ui.add_space(2.0);
            ui.add(
                egui::Label::new(
                    egui::RichText::new(&task.storage_path)
                        .color(palette.text_primary)
                        .size(12.0),
                )
                .wrap(),
            );
        });
}

fn small_button(ui: &mut Ui, text: &str, palette: &Palette) -> egui::Response {
    ui.add(
        egui::Button::new(
            egui::RichText::new(text)
                .color(palette.text_primary)
                .size(11.0),
        )
        .fill(palette.card_bg)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(CornerRadius::same(4))
        .min_size(vec2(0.0, 24.0)),
    )
}

fn small_icon_button(
    ui: &mut Ui,
    icon: IconKind,
    palette: &Palette,
    tooltip: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(4), palette.item_active_bg);
    }
    draw_icon(ui, rect.shrink(6.0), icon, palette.text_secondary);
    resp.on_hover_text(tooltip)
}

fn info_row(ui: &mut Ui, label: &str, value: &str, palette: &Palette, error: bool) {
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            vec2(88.0, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.add_space(2.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(label)
                            .color(palette.text_muted)
                            .size(10.0)
                            .strong(),
                    )
                    .wrap(),
                );
            },
        );
        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(value)
                        .color(if error {
                            palette.error
                        } else {
                            palette.text_primary
                        })
                        .size(12.0),
                )
                .wrap(),
            );
        });
    });
    ui.add_space(14.0);
}

fn draw_files_tab(
    ui: &mut Ui,
    ctx: &egui::Context,
    app: &mut GopeedApp,
    task: &TaskRecord,
    palette: &Palette,
    rect: Rect,
) {
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect.shrink2(vec2(24.0, 24.0))));
    let completed = task.status == TaskStatus::Completed;
    let progress = if completed { Some(1.0) } else { task.progress };
    let progress_label = match progress {
        Some(p) => format!("{:.0}%", p * 100.0),
        None => "--".to_string(),
    };
    let transferred = match task.total_bytes {
        Some(total) if !completed => format!(
            "{} / {}",
            byte_size(task.downloaded_bytes),
            byte_size(total)
        ),
        Some(total) => byte_size(total),
        None => byte_size(task.downloaded_bytes),
    };
    child.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(app.i18n.t("progress"))
                        .color(palette.text_primary)
                        .size(12.0)
                        .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(progress_label.clone())
                            .color(palette.text_primary)
                            .size(11.0)
                            .strong(),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(transferred.clone())
                            .color(palette.text_secondary)
                            .size(11.0),
                    );
                });
            });
            ui.add_space(7.0);
            let width = ui.available_width();
            let (bar_rect, _) = ui.allocate_exact_size(vec2(width, 4.0), Sense::hover());
            ui.painter()
                .rect_filled(bar_rect, CornerRadius::same(2), palette.brand_track);
            if let Some(p) = progress {
                let filled = Rect::from_min_max(
                    bar_rect.min,
                    pos2(
                        bar_rect.left() + bar_rect.width() * p.clamp(0.0, 1.0),
                        bar_rect.bottom(),
                    ),
                );
                ui.painter()
                    .rect_filled(filled, CornerRadius::same(2), palette.brand_progress);
            }
        });
        ui.add_space(12.0);
        if small_icon_button(ui, IconKind::Folder, palette, &app.i18n.t("browseFiles")).clicked() {
            app.open_storage(&task.storage_path);
        }
    });
    child.add_space(12.0);
    child.separator();
    child.add_space(4.0);
    if task.files.is_empty() {
        child.label(
            egui::RichText::new(app.i18n.t("unknown"))
                .color(palette.text_muted)
                .size(12.0),
        );
        return;
    }
    let scroll_max = child.max_rect().bottom() - 8.0;
    let list_rect = Rect::from_min_max(
        pos2(child.min_rect().left(), child.min_rect().bottom()),
        pos2(child.max_rect().right(), scroll_max),
    );
    let mut list_ui = child.new_child(UiBuilder::new().max_rect(list_rect));
    egui::ScrollArea::vertical()
        .id_salt(("task-files", &task.id))
        .auto_shrink([false; 2])
        .show(&mut list_ui, |ui| {
            for file in &task.files {
                let (row_rect, resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 27.0), Sense::hover());
                if resp.hovered() {
                    ui.painter().rect_filled(
                        row_rect,
                        CornerRadius::same(3),
                        palette.card_hover_bg,
                    );
                }
                let depth = file.path.matches('/').count();
                let icon_rect = Rect::from_center_size(
                    pos2(
                        row_rect.left() + 8.0 + depth as f32 * 14.0 + 7.0,
                        row_rect.center().y,
                    ),
                    vec2(15.0, 15.0),
                );
                draw_icon(ui, icon_rect, IconKind::File, palette.text_secondary);
                let name_x = icon_rect.right() + 6.0;
                let path_text = if file.path.is_empty() {
                    file.name.clone()
                } else {
                    format!("{}/{}", file.path, file.name)
                };
                let size_text = byte_size(file.size_bytes);
                let size_w = ui
                    .painter()
                    .layout_no_wrap(
                        size_text.clone(),
                        FontId::proportional(11.0),
                        Color32::WHITE,
                    )
                    .size()
                    .x;
                let name_max = row_rect.width() - (name_x - row_rect.left()) - size_w - 20.0;
                let name = truncate_end(ui, &path_text, FontId::proportional(11.0), name_max);
                ui.painter().text(
                    pos2(name_x, row_rect.center().y),
                    Align2::LEFT_CENTER,
                    name,
                    FontId::proportional(11.0),
                    palette.text_primary,
                );
                ui.painter().text(
                    pos2(row_rect.right() - 4.0, row_rect.center().y),
                    Align2::RIGHT_CENTER,
                    size_text,
                    FontId::proportional(11.0),
                    palette.text_secondary,
                );
            }
        });
    let _ = ctx;
}

fn draw_stats_tab(
    ui: &mut Ui,
    app: &mut GopeedApp,
    task: &TaskRecord,
    palette: &Palette,
    rect: Rect,
) {
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect.shrink2(vec2(24.0, 24.0))));
    let stats = app.selected_task_stats.clone();
    egui::ScrollArea::vertical()
        .id_salt(("task-stats", &task.id))
        .auto_shrink([false; 2])
        .show(&mut child, |ui| {
            let Some(stats) = stats else {
                ui.label(
                    egui::RichText::new(app.i18n.t("readingRuntimeStatus"))
                        .color(palette.text_muted)
                        .size(12.0),
                );
                return;
            };
            let snapshot = stats.get("snapshot").cloned().unwrap_or(Value::Null);
            let runtime = stats.get("runtime").cloned().unwrap_or(Value::Null);
            if snapshot.is_null() && runtime.is_null() {
                ui.label(
                    egui::RichText::new(app.i18n.t("unknown"))
                        .color(palette.text_muted)
                        .size(12.0),
                );
                return;
            }
            match task.protocol.as_str() {
                "http" | "ftp" => {
                    if let Some(connections) = snapshot.get("connections").and_then(Value::as_array)
                    {
                        if connections.is_empty() {
                            ui.label(
                                egui::RichText::new(app.i18n.t("unknown"))
                                    .color(palette.text_muted)
                                    .size(12.0),
                            );
                        }
                        for (idx, conn) in connections.iter().enumerate() {
                            let downloaded =
                                conn.get("downloaded").and_then(Value::as_i64).unwrap_or(0);
                            let total = conn.get("total").and_then(Value::as_i64).unwrap_or(0);
                            let completed = conn
                                .get("completed")
                                .and_then(Value::as_bool)
                                .unwrap_or(false);
                            let failed =
                                conn.get("failed").and_then(Value::as_bool).unwrap_or(false);
                            let retries =
                                conn.get("retryTimes").and_then(Value::as_i64).unwrap_or(0);
                            let (row, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 32.0),
                                Sense::hover(),
                            );
                            ui.painter().line_segment(
                                [
                                    pos2(row.left(), row.bottom()),
                                    pos2(row.right(), row.bottom()),
                                ],
                                Stroke::new(1.0, palette.border),
                            );
                            let color = if failed {
                                palette.error
                            } else if completed {
                                palette.success
                            } else {
                                palette.text_secondary
                            };
                            draw_icon(
                                ui,
                                Rect::from_center_size(
                                    pos2(row.left() + 12.0, row.center().y),
                                    vec2(14.0, 14.0),
                                ),
                                if failed {
                                    IconKind::ErrorCircle
                                } else if completed {
                                    IconKind::CheckCircle
                                } else {
                                    IconKind::Download
                                },
                                color,
                            );
                            ui.painter().text(
                                pos2(row.left() + 28.0, row.center().y),
                                Align2::LEFT_CENTER,
                                format!("#{}", idx + 1),
                                FontId::proportional(11.5),
                                palette.text_primary,
                            );
                            let text = if total > 0 {
                                format!("{} / {}", byte_size(downloaded), byte_size(total))
                            } else {
                                byte_size(downloaded)
                            };
                            ui.painter().text(
                                pos2(row.center().x + 30.0, row.center().y),
                                Align2::LEFT_CENTER,
                                text,
                                FontId::proportional(11.0),
                                palette.text_secondary,
                            );
                            if retries > 0 {
                                ui.painter().text(
                                    pos2(row.right() - 4.0, row.center().y),
                                    Align2::RIGHT_CENTER,
                                    format!("retry {retries}"),
                                    FontId::proportional(10.5),
                                    palette.text_muted,
                                );
                            }
                        }
                    }
                }
                "bt" | "ed2k" => {
                    let pairs = [
                        (
                            "totalPeers",
                            runtime.get("totalPeers").and_then(Value::as_i64),
                        ),
                        (
                            "activePeers",
                            runtime.get("activePeers").and_then(Value::as_i64),
                        ),
                        (
                            "connectedSeeders",
                            runtime.get("connectedSeeders").and_then(Value::as_i64),
                        ),
                        (
                            "connectedLeechers",
                            runtime.get("connectedLeechers").and_then(Value::as_i64),
                        ),
                        (
                            "seedBytes",
                            snapshot.get("seedBytes").and_then(Value::as_i64),
                        ),
                    ];
                    for (label, value) in pairs {
                        if let Some(value) = value {
                            info_row(ui, label, &value.to_string(), palette, false);
                        }
                    }
                    if let Some(peers) = runtime.get("peers").and_then(Value::as_array) {
                        ui.separator();
                        ui.add_space(4.0);
                        // Sort by address so refreshing live stats never shuffles
                        // the IP column while speeds change.
                        let mut peers: Vec<&Value> = peers.iter().collect();
                        peers.sort_by(|a, b| {
                            let addr_a = a.get("address").and_then(Value::as_str).unwrap_or("");
                            let addr_b = b.get("address").and_then(Value::as_str).unwrap_or("");
                            addr_a.cmp(addr_b)
                        });
                        for peer in peers {
                            let addr = peer.get("address").and_then(Value::as_str).unwrap_or("");
                            let client = peer.get("client").and_then(Value::as_str).unwrap_or("");
                            let dl = peer
                                .get("downloadSpeed")
                                .and_then(Value::as_i64)
                                .unwrap_or(0);
                            let ul = peer.get("uploadSpeed").and_then(Value::as_i64).unwrap_or(0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(addr)
                                        .color(palette.text_primary)
                                        .size(11.0),
                                );
                                ui.label(
                                    egui::RichText::new(client)
                                        .color(palette.text_muted)
                                        .size(10.0),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "↓ {} ↑ {}",
                                                transfer_rate(dl),
                                                transfer_rate(ul)
                                            ))
                                            .color(palette.text_secondary)
                                            .size(10.0),
                                        );
                                    },
                                );
                            });
                        }
                    }
                }
                _ => {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(
                                serde_json::to_string_pretty(&stats).unwrap_or_default(),
                            )
                            .color(palette.text_secondary)
                            .size(11.0),
                        )
                        .wrap(),
                    );
                }
            }
        });
}

fn format_duration(used_ms: i64, i18n: &crate::i18n::I18n) -> String {
    let seconds = ((used_ms + 999) / 1000).max(0);
    if seconds < 60 {
        if i18n.is_zh() {
            format!("{seconds} 秒")
        } else if seconds == 1 {
            "1 second".to_string()
        } else {
            format!("{seconds} seconds")
        }
    } else if seconds < 3600 {
        let minutes = (seconds + 59) / 60;
        if i18n.is_zh() {
            format!("{minutes} 分钟")
        } else if minutes == 1 {
            "1 minute".to_string()
        } else {
            format!("{minutes} minutes")
        }
    } else {
        let hours = (seconds + 3599) / 3600;
        if i18n.is_zh() {
            format!("{hours} 小时")
        } else if hours == 1 {
            "1 hour".to_string()
        } else {
            format!("{hours} hours")
        }
    }
}
