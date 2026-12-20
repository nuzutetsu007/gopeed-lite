use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder,
    pos2, vec2,
};

use crate::api::{TaskRecord, TaskStatus};
use crate::app::{CONTENT_HEADER_HEIGHT, GopeedApp, RAIL_WIDTH, SIDEBAR_WIDTH, TaskFilter};
use crate::format::{byte_size, format_remaining, transfer_rate, transfer_rate_parts};
use crate::theme::Palette;
use crate::widgets::*;

pub fn primary_rail(ui: &mut Ui, app: &mut GopeedApp, palette: &Palette) {
    let rect = ui.max_rect();
    ui.painter()
        .rect_filled(rect, CornerRadius::same(0), palette.rail_bg);
    let mut y = rect.top();
    // Logo box, centered in a 48px header row.
    let logo_rect = Rect::from_center_size(
        pos2(rect.center().x, y + CONTENT_HEADER_HEIGHT / 2.0),
        vec2(26.0, 26.0),
    );
    draw_app_mark(ui, logo_rect, palette);
    let logo_click = ui.interact(
        logo_rect.expand(6.0),
        ui.scope_id().with("rail-logo"),
        Sense::click(),
    );
    if logo_click.clicked() {
        app.page = crate::app::Page::Home;
    }
    y += CONTENT_HEADER_HEIGHT + 8.0;
    let items: [(&str, IconKind, bool, crate::app::Page); 2] = [
        (
            "task",
            IconKind::Home,
            app.page == crate::app::Page::Home,
            crate::app::Page::Home,
        ),
        (
            "setting",
            IconKind::Settings,
            app.page == crate::app::Page::Settings,
            crate::app::Page::Settings,
        ),
    ];
    for (idx, (label_key, icon, active, page)) in items.into_iter().enumerate() {
        let item_rect = Rect::from_min_size(pos2(rect.left(), y), vec2(RAIL_WIDTH, 24.0));
        let resp = ui.interact(
            item_rect,
            ui.scope_id().with(("rail-item", idx)),
            Sense::click(),
        );
        if active {
            ui.painter().rect_filled(
                Rect::from_min_size(item_rect.min, vec2(2.0, 24.0)),
                CornerRadius::same(1),
                palette.text_primary,
            );
        }
        let icon_color = if active {
            palette.text_primary
        } else {
            palette.text_secondary
        };
        let icon_rect = Rect::from_center_size(item_rect.center(), vec2(18.0, 18.0));
        draw_icon(ui, icon_rect, icon, icon_color);
        if resp.hovered() {
            ui.painter().rect_stroke(
                item_rect,
                CornerRadius::same(4),
                Stroke::new(1.0, palette.border),
                StrokeKind::Inside,
            );
        }
        if resp.clicked() {
            app.page = page;
        }
        let _ = label_key;
        y += 52.0;
    }
}

pub fn draw_app_mark(ui: &Ui, rect: Rect, palette: &Palette) {
    let painter = ui.painter();
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.5;
    let white = Color32::WHITE;
    // Rounded badge with the Gopeed Lite download arrow and rounded tray,
    // mirroring ui/egui/assets/logo.svg.
    let radius = (r * 0.46).round().clamp(1.0, 255.0) as u8;
    painter.rect_filled(rect, CornerRadius::same(radius), palette.brand);
    painter.rect_stroke(
        rect.shrink(r * 0.04),
        CornerRadius::same(radius.saturating_sub(1)),
        Stroke::new((r * 0.035).max(0.7), Color32::from_white_alpha(67)),
        StrokeKind::Inside,
    );
    let stroke = Stroke::new((r * 0.155).max(1.3), white);
    painter.line_segment(
        [pos2(c.x, c.y - r * 0.48), pos2(c.x, c.y + r * 0.11)],
        stroke,
    );
    let tip = pos2(c.x, c.y + r * 0.20);
    painter.line_segment([pos2(c.x - r * 0.30, c.y - r * 0.10), tip], stroke);
    painter.line_segment([tip, pos2(c.x + r * 0.30, c.y - r * 0.10)], stroke);
    let tray = vec![
        pos2(c.x - r * 0.42, c.y + r * 0.41),
        pos2(c.x - r * 0.42, c.y + r * 0.48),
        pos2(c.x - r * 0.36, c.y + r * 0.55),
        pos2(c.x - r * 0.25, c.y + r * 0.61),
        pos2(c.x + r * 0.25, c.y + r * 0.61),
        pos2(c.x + r * 0.36, c.y + r * 0.55),
        pos2(c.x + r * 0.42, c.y + r * 0.48),
        pos2(c.x + r * 0.42, c.y + r * 0.41),
    ];
    painter.add(egui::Shape::line(
        tray,
        Stroke::new((r * 0.14).max(1.2), white),
    ));
}

pub fn home_page(ui: &mut Ui, ctx: &egui::Context, app: &mut GopeedApp, palette: &Palette) {
    let full = ui.available_rect_before_wrap();
    let side_rect = Rect::from_min_size(full.min, vec2(SIDEBAR_WIDTH, full.height()));
    let content_rect = Rect::from_min_max(pos2(full.left() + SIDEBAR_WIDTH, full.top()), full.max);
    ui.painter()
        .rect_filled(side_rect, CornerRadius::same(0), palette.side_bg);
    ui.painter()
        .rect_filled(content_rect, CornerRadius::same(0), palette.bg);

    // Filter sidebar.
    ui.scope_builder(UiBuilder::new().max_rect(side_rect), |ui| {
        draw_filter_sidebar(ui, app, palette);
    });

    // Content: top bar + list.
    let mut new_filter = None;
    let mut toggle_batch = false;
    ui.scope_builder(UiBuilder::new().max_rect(content_rect), |ui| {
        let top_rect = Rect::from_min_size(
            content_rect.min,
            vec2(content_rect.width(), CONTENT_HEADER_HEIGHT),
        );
        draw_top_bar(ui, ctx, app, palette, top_rect, &mut toggle_batch);

        let body_rect = Rect::from_min_max(
            pos2(content_rect.left(), top_rect.bottom()),
            content_rect.max,
        );
        ui.scope_builder(UiBuilder::new().max_rect(body_rect), |ui| {
            draw_task_list(ui, ctx, app, palette, body_rect, &mut new_filter);
        });
    });
    if let Some(filter) = new_filter {
        app.filter = filter;
        app.batch_selection.clear();
        app.selected_task_id = None;
    }
    if toggle_batch {
        app.batch_mode = !app.batch_mode;
        if !app.batch_mode {
            app.batch_selection.clear();
        } else {
            app.selected_task_id = None;
        }
    }
}

fn draw_filter_sidebar(ui: &mut Ui, app: &mut GopeedApp, palette: &Palette) {
    let rect = ui.max_rect();
    let child = ui.new_child(UiBuilder::new().max_rect(rect));
    // Header "TASKS"
    let header_rect = Rect::from_min_size(rect.min, vec2(rect.width(), CONTENT_HEADER_HEIGHT));
    let font_title = FontId::proportional(12.0);
    child.painter().text(
        pos2(header_rect.left() + 16.0, header_rect.center().y),
        Align2::LEFT_CENTER,
        app.i18n.t("task").to_uppercase(),
        font_title,
        palette.text_muted,
    );
    let mut y = header_rect.bottom() + 16.0;
    let pad = 16.0;
    let item_w = rect.width() - pad * 2.0;
    let downloading_count = app
        .tasks
        .iter()
        .filter(|t| t.status == TaskStatus::Downloading || t.status == TaskStatus::Paused)
        .count();
    let completed_count = app
        .tasks
        .iter()
        .filter(|t| t.status == TaskStatus::Completed)
        .count();
    let failed_count = app
        .tasks
        .iter()
        .filter(|t| t.status == TaskStatus::Failed)
        .count();
    let items: [(TaskFilter, &str, IconKind, usize); 3] = [
        (
            TaskFilter::Downloading,
            "downloading",
            IconKind::Download,
            downloading_count,
        ),
        (
            TaskFilter::Completed,
            "completed",
            IconKind::CheckCircle,
            completed_count,
        ),
        (
            TaskFilter::Failed,
            "failed",
            IconKind::ErrorCircle,
            failed_count,
        ),
    ];
    for (idx, (filter, key, icon, count)) in items.into_iter().enumerate() {
        let item_rect = Rect::from_min_size(pos2(rect.left() + pad, y), vec2(item_w, 36.0));
        let resp = child.interact(
            item_rect,
            child.scope_id().with(("filter", idx)),
            Sense::click(),
        );
        let active = app.filter == filter;
        if active {
            child
                .painter()
                .rect_filled(item_rect, CornerRadius::same(4), palette.item_active_bg);
        }
        let fg = if active {
            palette.text_primary
        } else {
            palette.text_secondary
        };
        let icon_rect = Rect::from_center_size(
            pos2(item_rect.left() + 12.0 + 8.0, item_rect.center().y),
            vec2(16.0, 16.0),
        );
        draw_icon(&child, icon_rect, icon, fg);
        // Count badge
        let count_text = count.to_string();
        let badge_w = 24.0f32.max(count_text.len() as f32 * 6.0 + 12.0);
        let badge_rect = Rect::from_center_size(
            pos2(
                item_rect.right() - 12.0 - badge_w / 2.0,
                item_rect.center().y,
            ),
            vec2(badge_w, 18.0),
        );
        let label_x = item_rect.left() + 12.0 + 16.0 + 12.0;
        let label = app.i18n.t(key);
        let max_label_w = (badge_rect.left() - 8.0 - label_x).max(0.0);
        let shown_label = truncate_end(&child, &label, FontId::proportional(14.0), max_label_w);
        let truncated = shown_label != label;
        child.painter().text(
            pos2(label_x, item_rect.center().y),
            Align2::LEFT_CENTER,
            shown_label,
            FontId::proportional(14.0),
            fg,
        );
        if truncated {
            resp.clone().on_hover_text(label);
        }
        child
            .painter()
            .rect_filled(badge_rect, CornerRadius::same(4), palette.card_hover_bg);
        child.painter().text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            count_text,
            FontId::proportional(10.0),
            fg,
        );
        if resp.clicked() {
            app.filter = filter;
            app.batch_selection.clear();
            app.selected_task_id = None;
        }
        y += 36.0 + 4.0;
    }
    // Speed monitor card at bottom.
    let card_w = rect.width() - 16.0;
    let card_h = 64.0;
    let card_rect = Rect::from_min_size(
        pos2(rect.left() + 8.0, rect.bottom() - 24.0 - card_h),
        vec2(card_w, card_h),
    );
    draw_speed_monitor(
        &child,
        card_rect,
        app.download_speed,
        app.upload_speed,
        palette,
    );
}

fn draw_speed_monitor(ui: &Ui, rect: Rect, down_bps: i64, up_bps: i64, palette: &Palette) {
    let painter = ui.painter();
    let bg = palette.card_bg.gamma_multiply(1.0);
    painter.rect_filled(rect, CornerRadius::same(6), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0, palette.border),
        StrokeKind::Inside,
    );
    // Arc gauge, 60x32 on the left.
    let gauge_rect = Rect::from_min_size(
        pos2(rect.left() + 8.0, rect.center().y - 16.0),
        vec2(60.0, 32.0),
    );
    let center = pos2(gauge_rect.center().x, gauge_rect.center().y + 8.0);
    let radius = 18.0;
    let fg = palette.text_primary;
    let track = fg.gamma_multiply(0.15);
    let ticks = fg.gamma_multiply(0.22);
    painter.circle_stroke(center, radius, Stroke::new(3.0, track));
    // Only draw the upper half by clipping via segments.
    for i in 0..=24 {
        let t = i as f32 / 24.0;
        let a = std::f32::consts::PI + std::f32::consts::PI * t;
        let p1 = center + vec2(a.cos(), a.sin()) * (radius - 1.5);
        let p2 = center + vec2(a.cos(), a.sin()) * (radius + 1.5);
        painter.line_segment([p1, p2], Stroke::new(3.0, track));
    }
    // Mask lower half by painting the card fill over it.
    painter.rect_filled(
        Rect::from_min_max(
            pos2(gauge_rect.left() - 2.0, center.y + 2.0),
            pos2(gauge_rect.right() + 2.0, gauge_rect.bottom()),
        ),
        0,
        bg,
    );
    for i in 0..5 {
        let t = i as f32 / 4.0;
        let a = std::f32::consts::PI + std::f32::consts::PI * t;
        let p1 = center + vec2(a.cos(), a.sin()) * (radius - 5.0);
        let p2 = center + vec2(a.cos(), a.sin()) * (radius - 1.0);
        painter.line_segment([p1, p2], Stroke::new(1.2, ticks));
    }
    let scale = (down_bps.max(0) as f32 / (1024.0 * 1024.0 * 100.0)).clamp(0.0, 1.0);
    let mut last: Option<Pos2> = None;
    for i in 0..=24 {
        let t = i as f32 / 24.0;
        if t > scale.max(0.02) {
            break;
        }
        let a = std::f32::consts::PI + std::f32::consts::PI * t;
        let p = center + vec2(a.cos(), a.sin()) * radius;
        if let Some(prev) = last {
            painter.line_segment([prev, p], Stroke::new(3.0, fg));
        }
        last = Some(p);
    }
    let needle_angle = std::f32::consts::PI + std::f32::consts::PI * scale;
    let needle_end = center + vec2(needle_angle.cos(), needle_angle.sin()) * (radius - 6.0);
    painter.line_segment([center, needle_end], Stroke::new(1.6, fg));
    painter.circle_filled(center, 2.4, fg);

    // Speed values right aligned.
    let (dv, du) = transfer_rate_parts(down_bps);
    let (uv, uu) = transfer_rate_parts(up_bps);
    let line_x = rect.right() - 8.0;
    let down_y = rect.center().y - 9.0;
    let up_y = rect.center().y + 11.0;
    // Upload line.
    let u_font = FontId::proportional(11.0);
    let u_unit = FontId::proportional(9.0);
    let u_unit_w = ui
        .painter()
        .layout_no_wrap(uu.to_string(), u_unit.clone(), Color32::WHITE)
        .size()
        .x;
    let u_val_w = ui
        .painter()
        .layout_no_wrap(uv.clone(), FontId::proportional(11.0), Color32::WHITE)
        .size()
        .x;
    painter.text(
        pos2(line_x, up_y),
        Align2::RIGHT_CENTER,
        uu,
        u_unit,
        palette.text_muted,
    );
    painter.text(
        pos2(line_x - u_unit_w - 4.0, up_y),
        Align2::RIGHT_CENTER,
        uv,
        u_font,
        palette.text_secondary,
    );
    draw_icon(
        ui,
        Rect::from_center_size(
            pos2(line_x - u_unit_w - u_val_w - 10.0, up_y),
            vec2(9.0, 9.0),
        ),
        IconKind::Upload,
        palette.text_secondary,
    );
    // Download line.
    let d_font = FontId::proportional(13.0);
    let d_unit = FontId::proportional(9.0);
    let d_unit_w = ui
        .painter()
        .layout_no_wrap(du.to_string(), d_unit.clone(), Color32::WHITE)
        .size()
        .x;
    let d_val_w = ui
        .painter()
        .layout_no_wrap(dv.clone(), FontId::proportional(13.0), Color32::WHITE)
        .size()
        .x;
    painter.text(
        pos2(line_x, down_y),
        Align2::RIGHT_CENTER,
        du,
        d_unit,
        palette.text_secondary,
    );
    painter.text(
        pos2(line_x - d_unit_w - 4.0, down_y),
        Align2::RIGHT_CENTER,
        dv,
        d_font,
        palette.text_primary,
    );
    draw_icon(
        ui,
        Rect::from_center_size(
            pos2(line_x - d_unit_w - d_val_w - 10.0, down_y),
            vec2(10.0, 10.0),
        ),
        IconKind::Download,
        palette.text_primary,
    );
}

fn draw_top_bar(
    ui: &mut Ui,
    ctx: &egui::Context,
    app: &mut GopeedApp,
    palette: &Palette,
    rect: Rect,
    toggle_batch: &mut bool,
) {
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
    // Right side: create button (width follows the localized label) and action icons.
    let actions_w = 4.0 * 30.0 + 3.0 * 4.0;
    let create_label = format!("+  {}", app.i18n.t("create"));
    let create_text_w = child
        .painter()
        .layout_no_wrap(
            create_label.clone(),
            FontId::proportional(14.0),
            Color32::WHITE,
        )
        .size()
        .x;
    let actions_x = rect.right() - 32.0 - actions_w;
    let preferred_create_w = (create_text_w + 32.0).max(132.0);
    let max_create_w = (actions_x - 16.0 - (rect.left() + 32.0) - 120.0).max(132.0);
    let create_w = preferred_create_w.min(max_create_w);
    let create_x = actions_x - 16.0 - create_w;
    let search_available = (create_x - 16.0 - (rect.left() + 32.0)).max(0.0);
    let search_w = 240.0f32.min(rect.width() * 0.3).min(search_available);
    let search_rect = Rect::from_min_size(
        pos2(rect.left() + 32.0, rect.center().y - 20.0),
        vec2(search_w, 40.0),
    );
    // Search field
    let mut search = app.search.clone();
    let search_resp = child.put(
        search_rect,
        egui::TextEdit::singleline(&mut search)
            .hint_text(
                egui::RichText::new(app.i18n.t("searchDownloads")).color(palette.search_hint),
            )
            .text_color(palette.text_primary)
            .background_color(palette.input_bg)
            .margin(egui::Margin {
                left: 32,
                right: 10,
                top: 8,
                bottom: 8,
            })
            .align(Align2::LEFT_CENTER),
    );
    if search != app.search {
        app.search = search;
        app.batch_selection.clear();
    }
    child.painter().rect_stroke(
        search_rect,
        CornerRadius::same(4),
        Stroke::new(1.0, palette.border),
        StrokeKind::Inside,
    );
    draw_icon(
        &child,
        Rect::from_center_size(
            pos2(search_rect.left() + 15.0, search_rect.center().y),
            vec2(14.0, 14.0),
        ),
        IconKind::Search,
        palette.text_muted,
    );
    let _ = ctx;
    let _ = search_resp;

    // Create button and action icon buttons.
    let create_rect =
        Rect::from_min_size(pos2(create_x, rect.center().y - 18.0), vec2(create_w, 36.0));
    let create_resp = child.put(
        create_rect,
        egui::Button::new(
            egui::RichText::new(create_label)
                .color(palette.primary_action_fg)
                .size(14.0),
        )
        .fill(palette.primary_action_bg)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(4)),
    );
    if create_resp.clicked() {
        app.open_create_dialog();
    }

    // Batch availability
    let mut can_pause = false;
    let mut can_resume = false;
    let selected: Vec<TaskRecord> = app
        .tasks
        .iter()
        .flat_map(|t| std::iter::once(t).chain(t.members.iter()))
        .filter(|t| app.batch_selection.contains(&t.id))
        .cloned()
        .collect();
    for task in &selected {
        can_pause = can_pause || task.can_pause();
        can_resume = can_resume || task.can_resume();
    }
    let selected_count = app.batch_selection.len();
    let pause_enabled = !app.batch_mode || can_pause;
    let resume_enabled = !app.batch_mode || can_resume;
    let delete_enabled = selected_count > 0;
    let buttons: [(IconKind, bool, u8); 4] = [
        (IconKind::Pause, pause_enabled, 0),
        (IconKind::Play, resume_enabled, 1),
        (IconKind::Delete, delete_enabled, 2),
        (IconKind::CheckList, true, 3),
    ];
    for (i, (icon, enabled, id)) in buttons.into_iter().enumerate() {
        let bx = actions_x + i as f32 * 34.0;
        let brect = Rect::from_min_size(pos2(bx, rect.center().y - 15.0), vec2(30.0, 30.0));
        let resp = child.interact(
            brect,
            child.scope_id().with(("top-action", id)),
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let color = if !enabled {
            palette.text_muted.gamma_multiply(0.5)
        } else if resp.hovered() {
            palette.text_primary
        } else {
            palette.text_secondary
        };
        child
            .painter()
            .rect_filled(brect, CornerRadius::same(4), palette.card_bg);
        child.painter().rect_stroke(
            brect,
            CornerRadius::same(4),
            Stroke::new(1.0, palette.border),
            StrokeKind::Inside,
        );
        draw_icon(&child, brect.shrink(6.0), icon, color);
        if enabled && resp.clicked() {
            match id {
                0 => {
                    if app.batch_mode {
                        let ids: Vec<String> = selected
                            .iter()
                            .filter(|t| t.can_pause())
                            .map(|t| t.id.clone())
                            .collect();
                        app.pause_many(ctx, ids);
                    } else {
                        app.pause_many(ctx, Vec::new());
                    }
                }
                1 => {
                    if app.batch_mode {
                        let ids: Vec<String> = selected
                            .iter()
                            .filter(|t| t.can_resume())
                            .map(|t| t.id.clone())
                            .collect();
                        app.resume_many(ctx, ids);
                    } else {
                        app.resume_many(ctx, Vec::new());
                    }
                }
                2 => {
                    if !selected.is_empty() {
                        let ids = selected.iter().map(|t| t.id.clone()).collect();
                        app.ask_delete(ids);
                    }
                }
                _ => *toggle_batch = true,
            }
        }
    }
}

fn draw_task_list(
    ui: &mut Ui,
    ctx: &egui::Context,
    app: &mut GopeedApp,
    palette: &Palette,
    rect: Rect,
    _new_filter: &mut Option<TaskFilter>,
) {
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
    let mut y = rect.top() + 8.0;
    // Batch row
    if app.batch_mode {
        let row_rect =
            Rect::from_min_size(pos2(rect.left() + 32.0, y), vec2(rect.width() - 64.0, 44.0));
        child
            .painter()
            .rect_filled(row_rect, CornerRadius::same(0), palette.card_bg);
        child.painter().rect_stroke(
            Rect::from_min_max(
                pos2(row_rect.left(), row_rect.bottom()),
                pos2(row_rect.right(), row_rect.bottom() + 1.0),
            ),
            0,
            Stroke::new(1.0, palette.border),
            StrokeKind::Inside,
        );
        let visible = app.visible_tasks();
        let all_ids: Vec<String> = visible
            .iter()
            .flat_map(|t| {
                std::iter::once(t.id.clone()).chain(t.members.iter().map(|m| m.id.clone()))
            })
            .collect();
        let all_selected =
            !all_ids.is_empty() && all_ids.iter().all(|id| app.batch_selection.contains(id));
        let cb_rect = Rect::from_center_size(
            pos2(row_rect.left() + 10.0, row_rect.center().y),
            vec2(20.0, 20.0),
        );
        let cb_resp = child.interact(cb_rect, child.scope_id().with("select-all"), Sense::click());
        let _ = cb_resp;
        let painter = child.painter();
        painter.rect_filled(cb_rect, CornerRadius::same(3), palette.card_bg);
        painter.rect_stroke(
            cb_rect,
            CornerRadius::same(3),
            Stroke::new(
                1.0,
                if all_selected {
                    palette.brand
                } else {
                    palette.border
                },
            ),
            StrokeKind::Inside,
        );
        if all_selected {
            painter.rect_filled(cb_rect.shrink(3.0), CornerRadius::same(2), palette.brand);
            draw_icon(
                &child,
                cb_rect.shrink(4.0),
                IconKind::Check,
                palette.brand_fg,
            );
        }
        child.painter().text(
            pos2(row_rect.left() + 34.0, row_rect.center().y),
            Align2::LEFT_CENTER,
            app.i18n.t("selectAll").to_uppercase(),
            FontId::proportional(11.0),
            palette.text_muted,
        );
        let selected_text = app.i18n.t_args(
            "selectedCount",
            &[
                ("selected", &app.batch_selection.len().to_string()),
                ("total", &all_ids.len().to_string()),
            ],
        );
        child.painter().text(
            pos2(row_rect.right() - 16.0, row_rect.center().y),
            Align2::RIGHT_CENTER,
            selected_text.to_uppercase(),
            FontId::proportional(11.0),
            palette.text_muted,
        );
        if child
            .interact(
                row_rect,
                child.scope_id().with("batch-row-click"),
                Sense::click(),
            )
            .clicked()
        {
            if all_selected {
                app.batch_selection.clear();
            } else {
                app.batch_selection = all_ids.into_iter().collect();
            }
        }
        y += 44.0 + 4.0;
    }

    let visible = app.visible_tasks();
    if visible.is_empty() {
        draw_empty_state(&mut child, app, palette, rect, y);
        return;
    }
    let mut actions: Vec<CardAction> = Vec::new();
    let list_rect = Rect::from_min_max(pos2(rect.left(), y), rect.max);
    let padded_rect = Rect::from_min_max(
        pos2(list_rect.left() + 32.0, list_rect.top()),
        pos2(list_rect.right() - 32.0, list_rect.bottom()),
    );
    let mut list_ui = child.new_child(UiBuilder::new().max_rect(padded_rect));
    egui::ScrollArea::vertical()
        .id_salt("task-list")
        .auto_shrink([false; 2])
        .show(&mut list_ui, |ui| {
            let width = ui.available_width();
            if width <= 40.0 {
                return;
            }
            ui.set_width(width);
            for task in &visible {
                let mut rows: Vec<(TaskRecord, bool)> = vec![(task.clone(), false)];
                if task.is_group && app.expanded_groups.contains(&task.id) {
                    for member in &task.members {
                        rows.push((member.clone(), true));
                    }
                }
                for (row_task, nested) in rows {
                    let expanded = app.expanded_groups.contains(&row_task.id);
                    let selected = app.selected_task_id.as_deref() == Some(&row_task.id);
                    let selected_batch = app.batch_selection.contains(&row_task.id);
                    let (full_rect, resp) =
                        ui.allocate_exact_size(vec2(width, 72.0), Sense::click());
                    resp.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, &row_task.name)
                    });
                    let rect_card = if nested {
                        Rect::from_min_max(
                            pos2(full_rect.left() + 24.0, full_rect.top()),
                            full_rect.max,
                        )
                    } else {
                        full_rect
                    };
                    if let Some(action) = draw_task_card(
                        ui,
                        &rect_card,
                        &row_task,
                        palette,
                        &app.i18n,
                        expanded,
                        selected,
                        app.batch_mode,
                        selected_batch,
                        resp.hovered(),
                        ctx.input(|i| i.time) as f32,
                    ) {
                        actions.push(action);
                    }
                    resp.context_menu(|ui| {
                        task_context_menu(ui, ctx, app, &row_task);
                    });
                    ui.add_space(8.0);
                }
            }
            ui.add_space(8.0);
        });
    for action in actions {
        match action {
            CardAction::None => {}
            CardAction::Pause(id) => app.pause_task(ctx, id),
            CardAction::Resume(id) => app.resume_task(ctx, id),
            CardAction::Delete(id) => app.ask_delete(vec![id]),
            CardAction::Reveal(path) => app.open_storage(&path),
            CardAction::ToggleGroup(id) => {
                if !app.expanded_groups.remove(&id) {
                    app.expanded_groups.insert(id);
                }
            }
            CardAction::ToggleSelect(id) => {
                if !app.batch_selection.remove(&id) {
                    app.batch_selection.insert(id);
                }
            }
            CardAction::OpenDetails(id) => {
                app.selected_task_id = Some(id);
                app.details_tab = 0;
                app.edit_url = None;
            }
        }
    }
}

fn task_context_menu(ui: &mut Ui, ctx: &egui::Context, app: &mut GopeedApp, task: &TaskRecord) {
    ui.set_min_width(200.0);
    let i18n = &app.i18n;
    let mut pause = false;
    let mut resume = false;
    let mut delete = false;
    let mut open_file = false;
    let mut open_folder = false;
    let mut details = false;
    let mut progress_window = false;
    let mut update_url = false;
    let mut toggle_select = false;
    let mut select_all = false;
    let mut copy_link = false;
    let completed = task.status == TaskStatus::Completed;
    let is_group = task.is_group;
    let is_folder = task.is_folder;
    let can_pause = task.can_pause();
    let can_resume = task.can_resume();
    let can_update_url = task.can_update_url();
    let batch_mode = app.batch_mode;
    let selected_batch = app.batch_selection.contains(&task.id);

    if !completed && !is_group {
        if can_pause && ui.button(i18n.t("pause")).clicked() {
            pause = true;
        }
        if can_resume && ui.button(i18n.t("continueAction")).clicked() {
            resume = true;
        }
    }
    if completed {
        if !is_group && !is_folder && ui.button(i18n.t("openFile")).clicked() {
            open_file = true;
        }
        if ui.button(i18n.t("openFolder")).clicked() {
            open_folder = true;
        }
        if ui.button(i18n.t("browseFiles")).clicked() {
            open_folder = true;
        }
    }
    if !is_group && ui.button(i18n.t("taskDetails")).clicked() {
        details = true;
    }
    if ui.button(i18n.t("downloadProgressWindow")).clicked() {
        progress_window = true;
    }
    if can_update_url && ui.button(i18n.t("updateUrl")).clicked() {
        update_url = true;
    }
    if ui.button(i18n.t("copy")).clicked() {
        copy_link = true;
    }
    ui.separator();
    if batch_mode {
        let label = if selected_batch {
            i18n.t("deselectTask")
        } else {
            i18n.t("selectTask")
        };
        if ui.button(label).clicked() {
            toggle_select = true;
        }
        let all_label = if !app.tasks.is_empty()
            && app
                .visible_tasks()
                .iter()
                .all(|t| app.batch_selection.contains(&t.id))
        {
            i18n.t("clearSelection")
        } else {
            i18n.t("selectAll")
        };
        if ui.button(all_label).clicked() {
            select_all = true;
        }
    } else if ui.button(i18n.t("selectTask")).clicked() {
        toggle_select = true;
    }
    ui.separator();
    if ui.button(i18n.t("delete")).clicked() {
        delete = true;
    }

    if pause {
        app.pause_task(ctx, task.id.clone());
    }
    if resume {
        app.resume_task(ctx, task.id.clone());
    }
    if delete {
        app.ask_delete(vec![task.id.clone()]);
    }
    if open_file && !task.storage_path.is_empty() && !crate::desktop::open_path(&task.storage_path)
    {
        let msg = app
            .i18n
            .t_args("unableOpenPath", &[("path", &task.storage_path)]);
        app.toast(msg);
    }
    if open_folder
        && !task.storage_path.is_empty()
        && !crate::desktop::reveal_path(&task.storage_path)
    {
        let msg = app
            .i18n
            .t_args("unableLocatePath", &[("path", &task.storage_path)]);
        app.toast(msg);
    }
    if details {
        app.page = crate::app::Page::Home;
        app.selected_task_id = Some(task.id.clone());
        app.details_tab = 0;
        app.edit_url = None;
    }
    if progress_window {
        app.open_progress_window(task.id.clone());
    }
    if update_url {
        app.page = crate::app::Page::Home;
        app.selected_task_id = Some(task.id.clone());
        app.details_tab = 0;
        app.edit_url = Some(task.url.clone());
    }
    if copy_link {
        let text = if task.url.is_empty() {
            task.storage_path.clone()
        } else {
            task.url.clone()
        };
        if let Ok(mut clipboard) = arboard::Clipboard::new() {
            let _ = clipboard.set_text(text);
            app.toast(app.i18n.t("copied"));
        }
    }
    if toggle_select {
        if !batch_mode {
            app.batch_mode = true;
            app.batch_selection.insert(task.id.clone());
        } else if !app.batch_selection.remove(&task.id) {
            app.batch_selection.insert(task.id.clone());
        }
    }
    if select_all {
        let all_ids: Vec<String> = app
            .visible_tasks()
            .iter()
            .flat_map(|t| {
                std::iter::once(t.id.clone()).chain(t.members.iter().map(|m| m.id.clone()))
            })
            .collect();
        let all_selected =
            !all_ids.is_empty() && all_ids.iter().all(|id| app.batch_selection.contains(id));
        if all_selected {
            app.batch_selection.clear();
        } else {
            app.batch_selection = all_ids.into_iter().collect();
        }
    }
}

fn draw_empty_state(ui: &mut Ui, app: &mut GopeedApp, palette: &Palette, rect: Rect, _y: f32) {
    let center = pos2(rect.center().x, rect.center().y);
    let icon_rect = Rect::from_center_size(pos2(center.x, center.y - 60.0), vec2(72.0, 72.0));
    let painter = ui.painter();
    painter.circle_filled(icon_rect.center(), 44.0, palette.surface_soft);
    painter.rect_stroke(
        Rect::from_center_size(icon_rect.center(), vec2(38.0, 30.0)),
        CornerRadius::same(4),
        Stroke::new(2.0, palette.text_muted),
        StrokeKind::Middle,
    );
    painter.line_segment(
        [
            pos2(icon_rect.center().x - 14.0, icon_rect.center().y - 4.0),
            pos2(icon_rect.center().x + 14.0, icon_rect.center().y - 4.0),
        ],
        Stroke::new(2.0, palette.text_muted),
    );
    let message = if app.search.trim().is_empty() {
        app.i18n.t("emptyTaskList")
    } else {
        app.i18n.t("noMatchingTasks")
    };
    ui.painter().text(
        pos2(center.x, center.y + 6.0),
        Align2::CENTER_CENTER,
        message,
        FontId::proportional(17.0),
        palette.text_primary,
    );
    if app.search.trim().is_empty() {
        let hint = app.i18n.t("emptyTaskCreateHint");
        let parts: Vec<&str> = hint.split("{action}").collect();
        let (left_text, right_text) = if parts.len() == 2 {
            (
                parts[0].trim_end().to_string(),
                parts[1].trim_start().to_string(),
            )
        } else {
            (hint, String::new())
        };
        let font = FontId::proportional(13.0);
        let left_w = ui
            .painter()
            .layout_no_wrap(left_text.clone(), font.clone(), Color32::WHITE)
            .size()
            .x;
        let right_w = ui
            .painter()
            .layout_no_wrap(right_text.clone(), font.clone(), Color32::WHITE)
            .size()
            .x;
        let button_w = 30.0;
        let gap = 8.0;
        let total = left_w + gap + button_w + gap + right_w;
        let start_x = center.x - total / 2.0;
        let row_y = center.y + 42.0;
        ui.painter().text(
            pos2(start_x, row_y),
            Align2::LEFT_CENTER,
            left_text,
            font.clone(),
            palette.text_muted,
        );
        let button_rect = Rect::from_center_size(
            pos2(start_x + left_w + gap + button_w / 2.0, row_y),
            vec2(button_w, 30.0),
        );
        let resp = ui.interact(
            button_rect,
            ui.scope_id().with("empty-create"),
            Sense::click(),
        );
        ui.painter()
            .rect_filled(button_rect, CornerRadius::same(4), palette.card_bg);
        ui.painter().rect_stroke(
            button_rect,
            CornerRadius::same(4),
            Stroke::new(
                1.0,
                if resp.hovered() {
                    palette.brand
                } else {
                    palette.border
                },
            ),
            StrokeKind::Inside,
        );
        draw_icon(
            ui,
            Rect::from_center_size(button_rect.center(), vec2(16.0, 16.0)),
            IconKind::Plus,
            palette.text_primary,
        );
        if !right_text.is_empty() {
            ui.painter().text(
                pos2(button_rect.right() + gap, row_y),
                Align2::LEFT_CENTER,
                right_text,
                font,
                palette.text_muted,
            );
        }
        if resp.clicked() {
            app.open_create_dialog();
        }
    }
}

#[derive(Debug)]
enum CardAction {
    None,
    Pause(String),
    Resume(String),
    Delete(String),
    Reveal(String),
    ToggleGroup(String),
    ToggleSelect(String),
    OpenDetails(String),
}

#[allow(clippy::too_many_arguments)]
fn draw_task_card(
    ui: &mut Ui,
    rect: &Rect,
    task: &TaskRecord,
    palette: &Palette,
    i18n: &crate::i18n::I18n,
    expanded: bool,
    selected: bool,
    batch_mode: bool,
    selected_in_batch: bool,
    hovered: bool,
    time: f32,
) -> Option<CardAction> {
    let painter = ui.painter().clone();
    let card_rect = *rect;
    let base = palette.card_bg;
    let fill = if hovered {
        palette.task_card_hover_bg
    } else {
        base
    };
    painter.rect_filled(card_rect, CornerRadius::same(4), fill);
    let border_color = if palette.dark {
        palette.border
    } else {
        palette.border.gamma_multiply(0.6)
    };
    painter.rect_stroke(
        card_rect,
        CornerRadius::same(4),
        Stroke::new(
            1.0,
            if selected {
                palette.task_card_selected_border
            } else {
                border_color
            },
        ),
        StrokeKind::Inside,
    );
    let mut x = card_rect.left() + 17.0;
    let mut action: Option<CardAction> = None;
    let pointer = ui.ctx().pointer_interact_pos();
    let hover_pos = ui.ctx().pointer_latest_pos();
    let clicked = ui.input(|i| i.pointer.primary_clicked())
        && hover_pos.map(|p| card_rect.contains(p)).unwrap_or(false);

    if batch_mode {
        let cb_rect =
            Rect::from_center_size(pos2(x + 10.0, card_rect.center().y), vec2(20.0, 20.0));
        let hit = hover_pos.map(|p| cb_rect.contains(p)).unwrap_or(false);
        painter.rect_filled(cb_rect, CornerRadius::same(3), palette.card_bg);
        painter.rect_stroke(
            cb_rect,
            CornerRadius::same(3),
            Stroke::new(
                1.0,
                if selected_in_batch {
                    palette.brand
                } else {
                    palette.border
                },
            ),
            StrokeKind::Inside,
        );
        if selected_in_batch {
            painter.rect_filled(cb_rect.shrink(3.0), CornerRadius::same(2), palette.brand);
            draw_icon(ui, cb_rect.shrink(4.0), IconKind::Check, palette.brand_fg);
        }
        if clicked && hit {
            action = Some(CardAction::ToggleSelect(task.id.clone()));
        }
        x += 36.0;
    }
    // Icon
    let icon_box = Rect::from_min_size(pos2(x, card_rect.center().y - 24.0), vec2(48.0, 48.0));
    painter.rect_filled(
        icon_box,
        CornerRadius::same(4),
        if task.status == TaskStatus::Failed {
            palette.task_card_failed_icon_bg
        } else {
            palette.task_card_icon_bg
        },
    );
    let glyph = task_glyph(task);
    draw_icon(ui, icon_box.shrink(11.0), glyph, palette.text_secondary);
    let icon_hit = hover_pos.map(|p| icon_box.contains(p)).unwrap_or(false);
    if task.is_group {
        let chevron_rect = Rect::from_center_size(
            pos2(icon_box.left() - 12.0, card_rect.center().y),
            vec2(18.0, 18.0),
        );
        draw_icon(
            ui,
            chevron_rect,
            if expanded {
                IconKind::ChevronDown
            } else {
                IconKind::ChevronRight
            },
            palette.text_secondary,
        );
        if clicked && hover_pos.map(|p| chevron_rect.contains(p)).unwrap_or(false) {
            action = Some(CardAction::ToggleGroup(task.id.clone()));
        }
    }
    let _ = icon_hit;
    x += 48.0 + 16.0;
    let right_inner = card_rect.right() - 12.0;

    // Action buttons at top right.
    let actions: Vec<(IconKind, u8)> = if task.is_group && task.status != TaskStatus::Completed {
        let mut v = Vec::new();
        if task.can_pause() {
            v.push((IconKind::Pause, 0));
        }
        if task.can_resume() {
            v.push((IconKind::Play, 1));
        }
        v.push((IconKind::Close, 2));
        v
    } else {
        match task.status {
            TaskStatus::Downloading => vec![(IconKind::Pause, 0), (IconKind::Close, 2)],
            TaskStatus::Paused => vec![(IconKind::Play, 1), (IconKind::Close, 2)],
            TaskStatus::Failed => vec![(IconKind::Refresh, 1), (IconKind::Delete, 2)],
            TaskStatus::Completed => vec![(IconKind::Folder, 3), (IconKind::Delete, 2)],
        }
    };
    let top_row_y = card_rect.top() + 6.0;
    let action_size = 28.0;
    let action_y = top_row_y + 14.0;
    let mut action_x = right_inner - action_size;
    let mut action_rects: Vec<(u8, Rect)> = Vec::new();
    for (icon, id) in actions.iter().rev() {
        let arect = Rect::from_min_size(
            pos2(action_x, action_y - action_size / 2.0),
            vec2(action_size, action_size),
        );
        let ahover = hover_pos.map(|p| arect.contains(p)).unwrap_or(false);
        if ahover {
            painter.rect_filled(
                arect,
                CornerRadius::same(4),
                if palette.dark {
                    palette.border
                } else {
                    palette.border.gamma_multiply(0.3)
                },
            );
        }
        draw_icon(ui, arect.shrink(6.0), *icon, palette.task_card_action);
        action_rects.push((*id, arect));
        action_x -= action_size + 4.0;
    }
    if clicked {
        let mut handled = action.is_some();
        if !handled && let Some(pos) = pointer.or(hover_pos) {
            for (id, arect) in &action_rects {
                if arect.contains(pos) {
                    action = Some(match id {
                        0 => CardAction::Pause(task.id.clone()),
                        1 => CardAction::Resume(task.id.clone()),
                        2 => CardAction::Delete(task.id.clone()),
                        3 => CardAction::Reveal(reveal_path(task)),
                        _ => CardAction::None,
                    });
                    handled = true;
                    break;
                }
            }
        }
        if !handled {
            action = Some(if batch_mode {
                CardAction::ToggleSelect(task.id.clone())
            } else if task.is_group {
                CardAction::ToggleGroup(task.id.clone())
            } else {
                CardAction::OpenDetails(task.id.clone())
            });
        }
    }

    // Name (middle ellipsis).
    let name_max = (action_x - x - 8.0).max(20.0);
    let name = truncate_to_width(ui, &task.name, FontId::proportional(15.0), name_max);
    painter.text(
        pos2(x, action_y),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(15.0),
        palette.text_primary,
    );

    // Footer layout.
    let meta_font = FontId::proportional(12.0);
    let meta_y = card_rect.bottom() - 10.0 - 7.0;

    let mut right_values: Vec<(Option<IconKind>, String, Color32)> = Vec::new();
    let completed = task.status == TaskStatus::Completed;
    let size_text = match task.total_bytes {
        Some(total) if completed => byte_size(total),
        Some(total) => format!(
            "{} / {}",
            byte_size(task.downloaded_bytes),
            byte_size(total)
        ),
        None if task.downloaded_bytes == 0 => i18n.t("unknownSize"),
        None => byte_size(task.downloaded_bytes),
    };
    match task.status {
        TaskStatus::Downloading => {
            if task.speed_bytes > 0 || task.total_bytes.is_some() {
                right_values.push((
                    Some(IconKind::Download),
                    transfer_rate(task.speed_bytes),
                    palette.task_meta,
                ));
            }
            if task.uploading && task.upload_speed_bytes > 0 {
                right_values.push((
                    Some(IconKind::Upload),
                    transfer_rate(task.upload_speed_bytes),
                    palette.task_meta,
                ));
            }
            let status = if task.waiting {
                i18n.t("waiting")
            } else if let Some(secs) = task.remaining_seconds {
                format_remaining(secs, i18n)
            } else {
                i18n.t("downloading")
            };
            right_values.push((None, status, palette.task_meta));
        }
        TaskStatus::Paused => {
            let status = if let Some(secs) = task.remaining_seconds {
                format_remaining(secs, i18n)
            } else {
                i18n.t("pause")
            };
            right_values.push((None, status, palette.task_meta));
        }
        TaskStatus::Completed => {
            if task.speed_bytes > 0 {
                right_values.push((
                    Some(IconKind::Download),
                    transfer_rate(task.speed_bytes),
                    palette.task_meta,
                ));
            }
            right_values.push((None, i18n.t("completed"), palette.task_meta));
        }
        TaskStatus::Failed => {
            right_values.push((None, i18n.t("failed"), palette.error));
        }
    }
    // Fit the meta line to the card width. Localized captions can be much longer
    // than English, so drop lower-priority values instead of letting the groups
    // overlap (same priority as the original Flutter meta planner).
    let available = (right_inner - x).max(20.0);
    let meta_gap = 12.0;
    let measure_text = |text: &str| {
        painter
            .layout_no_wrap(text.to_string(), meta_font.clone(), Color32::WHITE)
            .size()
            .x
    };
    let group_width = |vals: &[(Option<IconKind>, String, Color32)]| {
        let mut total = 0.0;
        for (i, (icon, text, _)) in vals.iter().enumerate() {
            if i > 0 {
                total += 20.0;
            }
            total += measure_text(text) + if icon.is_some() { 14.0 } else { 0.0 };
        }
        total
    };
    let compact_size = task
        .progress
        .map(|p| format!("{:.0}%", (p.clamp(0.0, 1.0) * 100.0).round()));
    let mut size_opt = Some(size_text);
    let mut values = right_values;
    let fits = |size: &Option<String>, vals: &[(Option<IconKind>, String, Color32)]| {
        let sw = size.as_deref().map(measure_text).unwrap_or(0.0);
        let gw = group_width(vals);
        let gap_w = if sw > 0.0 && !vals.is_empty() {
            meta_gap
        } else {
            0.0
        };
        sw + gap_w + gw <= available + 0.01
    };
    // 1. Secondary speed (upload) goes first.
    if !fits(&size_opt, &values)
        && let Some(pos) = values
            .iter()
            .position(|(icon, _, _)| icon.is_some_and(|i| i == IconKind::Upload))
    {
        values.remove(pos);
    }
    // 2. Shrink the byte pair to a percentage.
    if !fits(&size_opt, &values)
        && let Some(compact) = compact_size
        && size_opt.as_deref() != Some(compact.as_str())
    {
        size_opt = Some(compact);
    }
    // 3. Drop the status (or remaining) value.
    while !fits(&size_opt, &values) && values.len() > 1 {
        values.pop();
    }
    // 4. Finally drop the byte count.
    if !fits(&size_opt, &values) {
        size_opt = None;
    }
    // 5. Even the primary speed alone can be too long: ellipsize its text.
    if !fits(&size_opt, &values)
        && let Some((icon, text, _)) = values.first_mut()
    {
        let icon_w = if icon.is_some() { 14.0 } else { 0.0 };
        let max_text = (available - icon_w).max(8.0);
        *text = truncate_end(ui, text, meta_font.clone(), max_text);
    }
    if let Some(size_text) = &size_opt {
        let gw = group_width(&values);
        let max_size = if values.is_empty() {
            available
        } else {
            (available - gw - meta_gap).max(0.0)
        };
        let shown_size = truncate_end(ui, size_text, meta_font.clone(), max_size);
        painter.text(
            pos2(x, meta_y),
            Align2::LEFT_CENTER,
            shown_size,
            meta_font.clone(),
            palette.task_meta,
        );
    }
    // Paint the right group from right to left. The text's right edge is anchored
    // at `rx`; the icon sits to its left, then a 20px separator slot before the
    // next value (matching the Flutter meta line).
    let mut rx = right_inner;
    for (idx, (icon, text, color)) in values.iter().rev().enumerate() {
        let w = painter
            .layout_no_wrap(text.clone(), meta_font.clone(), Color32::WHITE)
            .size()
            .x;
        painter.text(
            pos2(rx, meta_y),
            Align2::RIGHT_CENTER,
            text.clone(),
            meta_font.clone(),
            *color,
        );
        let mut left = rx - w;
        if let Some(icon) = icon {
            let icon_rect = Rect::from_min_size(pos2(left - 14.0, meta_y - 6.0), vec2(12.0, 12.0));
            draw_icon(ui, icon_rect, *icon, *color);
            left -= 14.0;
        }
        if idx + 1 < values.len() {
            painter.text(
                pos2(left - 10.0, meta_y),
                Align2::CENTER_CENTER,
                "·",
                meta_font.clone(),
                palette.task_meta,
            );
            rx = left - 20.0;
        }
    }

    // Progress bar.
    let bar_y = meta_y - 7.0 - 8.0;
    let bar_rect = Rect::from_min_max(pos2(x, bar_y), pos2(right_inner, bar_y + 2.0));
    let track = palette.brand_track;
    painter.rect_filled(bar_rect, CornerRadius::same(1), track);
    let fill_color = match task.status {
        TaskStatus::Failed => palette.error,
        TaskStatus::Paused => palette.text_muted,
        _ => palette.brand_progress,
    };
    if task.is_indeterminate() {
        let width = bar_rect.width().max(1.0);
        let phase = (time * 0.6).fract();
        let seg_w = (width * 0.28).max(24.0);
        let start = bar_rect.left() - seg_w + phase * (width + seg_w);
        let seg = Rect::from_min_max(
            pos2(start.max(bar_rect.left()), bar_rect.top()),
            pos2((start + seg_w).min(bar_rect.right()), bar_rect.bottom()),
        );
        if seg.width() > 0.0 {
            painter.rect_filled(seg, CornerRadius::same(1), fill_color);
        }
    } else if let Some(progress) = task.progress {
        let p = progress.clamp(0.0, 1.0);
        let filled = Rect::from_min_max(
            bar_rect.min,
            pos2(bar_rect.left() + bar_rect.width() * p, bar_rect.bottom()),
        );
        painter.rect_filled(filled, CornerRadius::same(1), fill_color);
    }
    action
}

fn task_glyph(task: &TaskRecord) -> IconKind {
    if task.is_group || task.is_folder {
        return if task.protocol == "bt" {
            IconKind::Torrent
        } else {
            IconKind::Folder
        };
    }
    let name = task.name.to_lowercase();
    let ext = name.rsplit('.').next().unwrap_or("");
    match ext {
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "zst" | "tgz" => IconKind::Archive,
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" | "m4v" | "mpg" | "mpeg" | "3gp" => {
            IconKind::Video
        }
        "mp3" | "flac" | "wav" | "aac" | "ogg" | "m4a" | "wma" | "ape" => IconKind::Music,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" => IconKind::Image,
        "exe" | "msi" | "apk" | "dmg" | "deb" | "rpm" | "pkg" | "appimage" => IconKind::Tune,
        "html" | "htm" => IconKind::Code,
        "torrent" => IconKind::Torrent,
        _ => {
            if task.protocol == "bt" {
                IconKind::Torrent
            } else {
                IconKind::File
            }
        }
    }
}

fn reveal_path(task: &TaskRecord) -> String {
    task.storage_path.clone()
}
