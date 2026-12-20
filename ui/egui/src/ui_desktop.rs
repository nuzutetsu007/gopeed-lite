use egui::{
    Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, StrokeKind, Ui, ViewportCommand,
    pos2, vec2,
};

use crate::theme::Palette;
use crate::widgets::{IconKind, draw_icon, truncate_end};

pub const WINDOW_HEADER_HEIGHT: f32 = 30.0;

#[allow(clippy::too_many_arguments)]
pub struct HeaderResponse {
    pub close_clicked: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn window_header(
    ui: &mut Ui,
    ctx: &egui::Context,
    palette: &Palette,
    title: Option<&str>,
    minimizable: bool,
    maximizable: bool,
    maximized: bool,
) -> HeaderResponse {
    let mut response = HeaderResponse {
        close_clicked: false,
    };
    let rect = ui.max_rect();
    ui.painter()
        .rect_filled(rect, CornerRadius::same(0), palette.bg);

    let button_size = 28.0;
    let gap = 8.0;
    let right_padding = 8.0;
    let button_y = rect.center().y - button_size / 2.0;

    // Linux caption controls are laid out left-to-right: minimize, maximize, close
    // (close is the rightmost, matching the original Flutter chrome).
    let mut right = rect.right() - right_padding;
    let mut take_button = || {
        let button = Rect::from_min_size(
            pos2(right - button_size, button_y),
            vec2(button_size, button_size),
        );
        right -= button_size + gap;
        button
    };
    let close_button = take_button();
    let max_rect = maximizable.then(&mut take_button);
    let min_rect = minimizable.then(&mut take_button);
    let close_rect = Some(close_button);
    let controls_left = right + gap;

    let drag_rect = Rect::from_min_max(rect.min, pos2(controls_left - 4.0, rect.max.y));
    let drag_resp = ui.interact(
        drag_rect,
        ui.scope_id().with("titlebar-drag"),
        Sense::click_and_drag(),
    );
    if drag_resp.drag_started() {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    let double_click = ui.input(|i| {
        i.pointer
            .button_double_clicked(egui::PointerButton::Primary)
            && i.pointer
                .interact_pos()
                .map(|p| drag_rect.contains(p))
                .unwrap_or(false)
    });
    if double_click && maximizable {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    }

    if let Some(title) = title {
        let icon_rect = Rect::from_center_size(
            pos2(rect.left() + 12.0 + 8.0, rect.center().y),
            vec2(16.0, 16.0),
        );
        crate::ui_home::draw_app_mark(ui, icon_rect, palette);
        let text_left = icon_rect.right() + 8.0;
        let text_max = (drag_rect.right() - text_left - 8.0).max(20.0);
        let shown = truncate_end(ui, title, FontId::proportional(14.0), text_max);
        ui.painter().text(
            pos2(text_left, rect.center().y),
            Align2::LEFT_CENTER,
            shown,
            FontId::proportional(14.0),
            palette.text_primary,
        );
    }

    // Linux caption controls use the original round orange/grey style.
    if let Some(button) = min_rect {
        let hovered = drag_hover(ui, button);
        let bg = if hovered {
            Color32::from_rgba_unmultiplied(0xE9, 0x54, 0x20, 0x1A)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 0x0D)
        };
        let fg = palette.text_secondary;
        ui.painter().rect_filled(button, CornerRadius::same(14), bg);
        let c = button.center();
        ui.painter().line_segment(
            [pos2(c.x - 7.0, c.y), pos2(c.x + 7.0, c.y)],
            Stroke::new(1.6, fg),
        );
        let resp = ui.interact(button, ui.scope_id().with("caption-min"), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Minimize window"));
        if resp.clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
    }
    if let Some(button) = max_rect {
        let hovered = drag_hover(ui, button);
        let bg = if hovered {
            Color32::from_rgba_unmultiplied(0xE9, 0x54, 0x20, 0x1A)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 0x0D)
        };
        let fg = palette.text_secondary;
        ui.painter().rect_filled(button, CornerRadius::same(14), bg);
        let c = button.center();
        if maximized {
            let a = Rect::from_center_size(c + vec2(-2.0, -2.0), vec2(10.0, 10.0));
            let b = Rect::from_center_size(c + vec2(2.0, 2.0), vec2(10.0, 10.0));
            ui.painter().rect_stroke(
                a,
                CornerRadius::same(1),
                Stroke::new(1.4, fg),
                StrokeKind::Middle,
            );
            ui.painter().rect_stroke(
                b,
                CornerRadius::same(1),
                Stroke::new(1.4, fg),
                StrokeKind::Middle,
            );
        } else {
            let r = Rect::from_center_size(c, vec2(10.0, 10.0));
            ui.painter().rect_stroke(
                r,
                CornerRadius::same(1),
                Stroke::new(1.4, fg),
                StrokeKind::Middle,
            );
        }
        let resp = ui.interact(button, ui.scope_id().with("caption-max"), Sense::click());
        resp.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                true,
                if maximized {
                    "Restore window"
                } else {
                    "Maximize window"
                },
            )
        });
        if resp.clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        }
    }
    if let Some(button) = close_rect {
        let hovered = drag_hover(ui, button);
        let bg = if hovered {
            Color32::from_rgb(0xE9, 0x54, 0x20)
        } else {
            Color32::from_rgba_unmultiplied(0xE9, 0x54, 0x20, 0x33)
        };
        let fg = if hovered {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xE9, 0x54, 0x20)
        };
        ui.painter().rect_filled(button, CornerRadius::same(14), bg);
        draw_icon(ui, button.shrink(4.0), IconKind::Close, fg);
        let resp = ui.interact(button, ui.scope_id().with("caption-close"), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Close window"));
        if resp.clicked() {
            response.close_clicked = true;
        }
    }
    response
}

fn drag_hover(ui: &Ui, rect: Rect) -> bool {
    ui.ctx()
        .pointer_latest_pos()
        .map(|p| rect.contains(p))
        .unwrap_or(false)
}

// ---------------------------------------------------------------------------
// Download progress child windows
// ---------------------------------------------------------------------------

use crate::api::{TaskRecord, TaskStatus};
use crate::app::GopeedApp;
use crate::format::{byte_size, format_remaining, transfer_rate};

pub fn progress_windows(ctx: &egui::Context, app: &mut GopeedApp) {
    let ids: Vec<String> = app.progress_windows.keys().cloned().collect();
    for id in ids {
        progress_window(ctx, app, &id);
    }
}

fn progress_window(ctx: &egui::Context, app: &mut GopeedApp, task_id: &str) {
    let Some(task) = app.find_task(task_id) else {
        app.progress_windows.remove(task_id);
        return;
    };
    let expanded = app.progress_windows.get(task_id).copied().unwrap_or(false);
    let height = if expanded { 564.0 } else { 224.0 };
    let title = format!("Gopeed Lite - {}", app.i18n.t("downloadProgressTitle"));
    let builder = egui::ViewportBuilder::default()
        .with_title(title.clone())
        .with_inner_size([500.0, height])
        .with_min_inner_size([500.0, 224.0])
        .with_max_inner_size([500.0, 564.0])
        .with_decorations(false)
        .with_resizable(false)
        .with_app_id("gopeed-lite");
    let viewport_id = egui::ViewportId::from_hash_of(("download-progress-window", task_id));
    ctx.show_viewport_immediate(viewport_id, builder, |ui, _class| {
        let child_ctx = ui.ctx().clone();
        let palette = app.palette();
        palette.apply(&child_ctx);
        if child_ctx.input(|i| i.viewport().close_requested()) {
            app.progress_windows.remove(task_id);
            return;
        }
        let expanded_now = app
            .progress_windows
            .get(task_id)
            .copied()
            .unwrap_or(expanded);
        let maximized = child_ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let mut header_close = false;
        egui::Panel::top("progress-window-titlebar")
            .exact_size(WINDOW_HEADER_HEIGHT)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(palette.bg))
            .show(ui, |ui| {
                let resp = window_header(
                    ui,
                    &child_ctx,
                    &palette,
                    Some(&title),
                    app.minimize_available,
                    false,
                    maximized,
                );
                header_close = resp.close_clicked;
            });
        if header_close {
            app.progress_windows.remove(task_id);
            return;
        }
        let mut close_after_action = false;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(palette.bg)
                    .inner_margin(egui::Margin::symmetric(16, 12)),
            )
            .show(ui, |ui| {
                let width = ui.available_width();
                // Name + status.
                ui.horizontal(|ui| {
                    let status = status_text(app, &task);
                    let status_w = ui
                        .painter()
                        .layout_no_wrap(
                            status.clone(),
                            egui::FontId::proportional(12.0),
                            Color32::WHITE,
                        )
                        .size()
                        .x;
                    let name_w = (width - status_w - 12.0).max(40.0);
                    ui.label(
                        egui::RichText::new(truncate_end(
                            ui,
                            &task.name,
                            egui::FontId::proportional(15.0),
                            name_w,
                        ))
                        .size(15.0)
                        .color(palette.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let color = match task.status {
                            TaskStatus::Failed => palette.error,
                            TaskStatus::Completed => palette.success,
                            _ => palette.text_secondary,
                        };
                        ui.label(egui::RichText::new(status).size(12.0).color(color));
                    });
                });
                ui.add_space(6.0);
                // Size + speed + remaining.
                ui.horizontal(|ui| {
                    let size_text = summary_size_text(&task);
                    ui.label(
                        egui::RichText::new(size_text)
                            .size(12.0)
                            .color(palette.text_secondary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if task.status == TaskStatus::Downloading {
                            if task.uploading && task.upload_speed_bytes > 0 {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "↑ {}",
                                        transfer_rate(task.upload_speed_bytes)
                                    ))
                                    .size(12.0)
                                    .color(palette.text_secondary),
                                );
                                ui.add_space(8.0);
                            }
                            ui.label(
                                egui::RichText::new(format!(
                                    "↓ {}",
                                    transfer_rate(task.speed_bytes)
                                ))
                                .size(12.0)
                                .color(palette.text_secondary),
                            );
                            ui.add_space(8.0);
                            if let Some(secs) = task.remaining_seconds {
                                ui.label(
                                    egui::RichText::new(format_remaining(secs, &app.i18n))
                                        .size(12.0)
                                        .color(palette.text_secondary),
                                );
                            }
                        } else if let Some(p) = task.progress {
                            ui.label(
                                egui::RichText::new(format!("{:.1}%", p * 100.0))
                                    .size(12.0)
                                    .color(palette.text_secondary),
                            );
                        }
                    });
                });
                ui.add_space(10.0);
                // 3 px progress bar.
                let (bar_rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 3.0),
                    egui::Sense::hover(),
                );
                ui.painter()
                    .rect_filled(bar_rect, CornerRadius::same(1), palette.brand_track);
                let progress = if task.status == TaskStatus::Completed {
                    Some(1.0)
                } else {
                    task.progress
                };
                let fill_color = match task.status {
                    TaskStatus::Failed => palette.error,
                    TaskStatus::Paused => palette.text_muted,
                    _ => palette.brand_progress,
                };
                if task.is_indeterminate() {
                    let width = bar_rect.width().max(1.0);
                    let time = child_ctx.input(|i| i.time) as f32;
                    let phase = (time * 0.6).fract();
                    let seg_w = (width * 0.28).max(24.0);
                    let start = bar_rect.left() - seg_w + phase * (width + seg_w);
                    let seg = Rect::from_min_max(
                        pos2(start.max(bar_rect.left()), bar_rect.top()),
                        pos2((start + seg_w).min(bar_rect.right()), bar_rect.bottom()),
                    );
                    if seg.width() > 0.0 {
                        ui.painter()
                            .rect_filled(seg, CornerRadius::same(1), fill_color);
                    }
                } else if let Some(p) = progress {
                    let p = p.clamp(0.0, 1.0);
                    let filled = Rect::from_min_max(
                        bar_rect.min,
                        pos2(bar_rect.left() + bar_rect.width() * p, bar_rect.bottom()),
                    );
                    if filled.width() > 0.0 {
                        ui.painter()
                            .rect_filled(filled, CornerRadius::same(1), fill_color);
                    }
                }
                ui.add_space(8.0);
                // Actions row: details toggle on left, actions on right.
                // Reserve space for the localized action buttons first; the toggle
                // expands with its label when there is room and ellipsizes otherwise.
                let completed_task = task.status == TaskStatus::Completed;
                let action_labels: Vec<String> = if !completed_task {
                    let mut labels = Vec::new();
                    if task.can_pause() {
                        labels.push(app.i18n.t("pause"));
                    } else if task.can_resume() {
                        labels.push(app.i18n.t("continueAction"));
                    }
                    labels.push(app.i18n.t("cancel"));
                    labels
                } else {
                    let mut labels = Vec::new();
                    if !task.is_folder && !task.is_group {
                        labels.push(app.i18n.t("openFile"));
                    }
                    labels.push(app.i18n.t("openDirectory"));
                    labels
                };
                let button_pad = ui.spacing().button_padding.x * 2.0 + 4.0;
                let buttons_width: f32 = action_labels
                    .iter()
                    .map(|label| {
                        ui.painter()
                            .layout_no_wrap(
                                label.clone(),
                                FontId::proportional(13.0),
                                Color32::WHITE,
                            )
                            .size()
                            .x
                            + button_pad
                    })
                    .sum::<f32>()
                    + 8.0 * action_labels.len().saturating_sub(1) as f32;
                let toggle_label = app.i18n.t("connectionStatus");
                let toggle_text_w = ui
                    .painter()
                    .layout_no_wrap(
                        toggle_label.clone(),
                        FontId::proportional(12.0),
                        Color32::WHITE,
                    )
                    .size()
                    .x;
                let toggle_natural = (24.0 + toggle_text_w + 8.0).max(132.0);
                let row_width = ui.available_width();
                let toggle_max = (row_width - buttons_width - 8.0).max(80.0);
                let toggle_w = toggle_natural.min(toggle_max);
                ui.horizontal(|ui| {
                    let (toggle_rect, toggle_resp) =
                        ui.allocate_exact_size(egui::vec2(toggle_w, 28.0), egui::Sense::click());
                    toggle_resp.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, toggle_label.clone())
                    });
                    let hovered = toggle_resp.hovered();
                    let fg = if hovered {
                        palette.text_primary
                    } else {
                        palette.text_secondary
                    };
                    draw_icon(
                        ui,
                        Rect::from_center_size(
                            pos2(toggle_rect.left() + 10.0, toggle_rect.center().y),
                            egui::vec2(14.0, 14.0),
                        ),
                        if expanded_now {
                            IconKind::ChevronDown
                        } else {
                            IconKind::ChevronRight
                        },
                        fg,
                    );
                    let shown_toggle = truncate_end(
                        ui,
                        &toggle_label,
                        egui::FontId::proportional(12.0),
                        (toggle_rect.width() - 32.0).max(8.0),
                    );
                    ui.painter().text(
                        pos2(toggle_rect.left() + 24.0, toggle_rect.center().y),
                        Align2::LEFT_CENTER,
                        shown_toggle,
                        egui::FontId::proportional(12.0),
                        fg,
                    );
                    if toggle_resp.clicked() {
                        let new_expanded = !expanded_now;
                        app.progress_windows
                            .insert(task_id.to_string(), new_expanded);
                        let new_height = if new_expanded { 564.0 } else { 224.0 };
                        child_ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                            500.0, new_height,
                        )));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let completed = task.status == TaskStatus::Completed;
                        if !completed {
                            if task.can_pause() {
                                if small_button(ui, &app.i18n.t("pause"), true, &palette) {
                                    app.pause_task(&child_ctx, task.id.clone());
                                }
                            } else if task.can_resume()
                                && small_button(ui, &app.i18n.t("continueAction"), true, &palette)
                            {
                                app.resume_task(&child_ctx, task.id.clone());
                            }
                            ui.add_space(8.0);
                            if small_button(ui, &app.i18n.t("cancel"), false, &palette) {
                                app.ask_delete(vec![task.id.clone()]);
                                app.show_main_window(&child_ctx);
                            }
                        } else {
                            if !task.is_folder && !task.is_group {
                                if small_button(ui, &app.i18n.t("openFile"), true, &palette) {
                                    if crate::desktop::open_path(&task.storage_path) {
                                        close_after_action = true;
                                    } else {
                                        let msg = app.i18n.t_args(
                                            "unableOpenPath",
                                            &[("path", &task.storage_path)],
                                        );
                                        app.toast(msg);
                                    }
                                }
                                ui.add_space(8.0);
                            }
                            if small_button(ui, &app.i18n.t("openDirectory"), false, &palette) {
                                if crate::desktop::reveal_path(&task.storage_path) {
                                    close_after_action = true;
                                } else {
                                    let msg = app.i18n.t_args(
                                        "unableLocatePath",
                                        &[("path", &task.storage_path)],
                                    );
                                    app.toast(msg);
                                }
                            }
                        }
                    });
                });
                if expanded_now {
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(4.0);
                    draw_connections(ui, app, &task, &palette);
                }
            });
        if close_after_action {
            app.progress_windows.remove(task_id);
        }
    });
}

fn small_button(ui: &mut Ui, text: &str, primary: bool, palette: &Palette) -> bool {
    let (fill, fg, stroke) = if primary {
        (
            palette.primary_action_bg,
            palette.primary_action_fg,
            Stroke::NONE,
        )
    } else {
        (
            palette.card_bg,
            palette.text_primary,
            Stroke::new(1.0, palette.border),
        )
    };
    ui.add(
        egui::Button::new(egui::RichText::new(text).size(13.0).color(fg))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(4))
            .min_size(egui::vec2(0.0, 28.0)),
    )
    .clicked()
}

fn status_text(app: &GopeedApp, task: &TaskRecord) -> String {
    match task.status {
        TaskStatus::Downloading => {
            if task.waiting {
                app.i18n.t("waiting")
            } else {
                app.i18n.t("downloading")
            }
        }
        TaskStatus::Paused => app.i18n.t("pause"),
        TaskStatus::Completed => app.i18n.t("completed"),
        TaskStatus::Failed => app.i18n.t("failed"),
    }
}

fn summary_size_text(task: &TaskRecord) -> String {
    match task.total_bytes {
        Some(total) if task.status == TaskStatus::Completed => byte_size(total),
        Some(total) => format!(
            "{} / {}",
            byte_size(task.downloaded_bytes),
            byte_size(total)
        ),
        None if task.downloaded_bytes == 0 => String::from("-"),
        None => byte_size(task.downloaded_bytes),
    }
}

fn draw_connections(ui: &mut Ui, app: &mut GopeedApp, task: &TaskRecord, palette: &Palette) {
    let stats = app.progress_stats.get(&task.id).cloned();
    let available = ui.available_height().max(80.0);
    egui::ScrollArea::vertical()
        .id_salt(("progress-connections", &task.id))
        .max_height(available)
        .auto_shrink([false; 2])
        .show(ui, |ui| {
            let Some(stats) = stats else {
                ui.label(
                    egui::RichText::new(app.i18n.t("readingRuntimeStatus"))
                        .color(palette.text_muted)
                        .size(12.0),
                );
                return;
            };
            let snapshot = stats
                .get("snapshot")
                .cloned()
                .unwrap_or(serde_json::Value::Null);
            let runtime = stats
                .get("runtime")
                .cloned()
                .unwrap_or(serde_json::Value::Null);
            match task.protocol.as_str() {
                "http" | "ftp" => {
                    if let Some(connections) = snapshot
                        .get("connections")
                        .and_then(serde_json::Value::as_array)
                    {
                        if connections.is_empty() {
                            ui.label(
                                egui::RichText::new(app.i18n.t("unknown"))
                                    .color(palette.text_muted)
                                    .size(12.0),
                            );
                        }
                        for (idx, conn) in connections.iter().enumerate() {
                            let downloaded = conn
                                .get("downloaded")
                                .and_then(serde_json::Value::as_i64)
                                .unwrap_or(0);
                            let total = conn
                                .get("total")
                                .and_then(serde_json::Value::as_i64)
                                .unwrap_or(0);
                            let completed = conn
                                .get("completed")
                                .and_then(serde_json::Value::as_bool)
                                .unwrap_or(false);
                            let failed = conn
                                .get("failed")
                                .and_then(serde_json::Value::as_bool)
                                .unwrap_or(false);
                            let (row, _) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 28.0),
                                egui::Sense::hover(),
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
                                    egui::vec2(14.0, 14.0),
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
                                egui::FontId::proportional(11.5),
                                palette.text_primary,
                            );
                            let text = if total > 0 {
                                format!("{} / {}", byte_size(downloaded), byte_size(total))
                            } else {
                                byte_size(downloaded)
                            };
                            ui.painter().text(
                                pos2(row.left() + 70.0, row.center().y),
                                Align2::LEFT_CENTER,
                                text,
                                egui::FontId::proportional(11.0),
                                palette.text_secondary,
                            );
                        }
                    }
                }
                "bt" | "ed2k" => {
                    let pairs = [
                        (
                            "totalPeers",
                            runtime
                                .get("totalPeers")
                                .and_then(serde_json::Value::as_i64),
                        ),
                        (
                            "activePeers",
                            runtime
                                .get("activePeers")
                                .and_then(serde_json::Value::as_i64),
                        ),
                        (
                            "connectedSeeders",
                            runtime
                                .get("connectedSeeders")
                                .and_then(serde_json::Value::as_i64),
                        ),
                        (
                            "connectedLeechers",
                            runtime
                                .get("connectedLeechers")
                                .and_then(serde_json::Value::as_i64),
                        ),
                    ];
                    ui.horizontal_wrapped(|ui| {
                        for (label, value) in pairs {
                            if let Some(value) = value {
                                ui.label(
                                    egui::RichText::new(format!("{label}: {value}"))
                                        .size(11.0)
                                        .color(palette.text_secondary),
                                );
                                ui.add_space(10.0);
                            }
                        }
                    });
                    if let Some(peers) = runtime.get("peers").and_then(serde_json::Value::as_array)
                    {
                        ui.add_space(4.0);
                        for peer in peers {
                            let addr = peer
                                .get("address")
                                .and_then(serde_json::Value::as_str)
                                .unwrap_or("");
                            let client = peer
                                .get("client")
                                .and_then(serde_json::Value::as_str)
                                .unwrap_or("");
                            let dl = peer
                                .get("downloadSpeed")
                                .and_then(serde_json::Value::as_i64)
                                .unwrap_or(0);
                            let ul = peer
                                .get("uploadSpeed")
                                .and_then(serde_json::Value::as_i64)
                                .unwrap_or(0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(addr)
                                        .size(11.0)
                                        .color(palette.text_primary),
                                );
                                ui.label(
                                    egui::RichText::new(client)
                                        .size(10.0)
                                        .color(palette.text_muted),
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
                                            .size(10.5)
                                            .color(palette.text_secondary),
                                        );
                                    },
                                );
                            });
                        }
                    }
                }
                _ => {
                    ui.label(
                        egui::RichText::new(app.i18n.t("unknown"))
                            .size(12.0)
                            .color(palette.text_muted),
                    );
                }
            }
        });
}
