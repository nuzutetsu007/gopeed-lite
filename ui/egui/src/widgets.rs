use egui::{
    Color32, CornerRadius, FontId, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2,
};

use crate::theme::Palette;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconKind {
    Home,
    Settings,
    Download,
    Upload,
    CheckCircle,
    ErrorCircle,
    Pause,
    Play,
    Refresh,
    Delete,
    Folder,
    Plus,
    Search,
    CheckList,
    ChevronRight,
    ChevronDown,
    Close,
    File,
    Archive,
    Music,
    Video,
    Image,
    Torrent,
    Tune,
    Code,
    Check,
}

pub fn draw_icon(ui: &Ui, rect: Rect, kind: IconKind, color: Color32) {
    let painter = ui.painter();
    let c = rect.center();
    let size = rect.width().min(rect.height());
    let r = size * 0.5;
    let stroke = Stroke::new((size * 0.09).clamp(1.0, 2.0), color);
    match kind {
        IconKind::Home => {
            // download arrow into a tray
            let top = c.y - r * 0.75;
            let bottom = c.y + r * 0.25;
            painter.line_segment([pos2(c.x, top), pos2(c.x, bottom)], stroke);
            painter.line_segment(
                [pos2(c.x, bottom), pos2(c.x - r * 0.42, bottom - r * 0.42)],
                stroke,
            );
            painter.line_segment(
                [pos2(c.x, bottom), pos2(c.x + r * 0.42, bottom - r * 0.42)],
                stroke,
            );
            let y = c.y + r * 0.7;
            painter.line_segment([pos2(c.x - r * 0.75, y), pos2(c.x + r * 0.75, y)], stroke);
        }
        IconKind::Settings => {
            painter.circle_stroke(c, r * 0.42, stroke);
            painter.circle_filled(c, r * 0.16, color);
            for i in 0..8 {
                let a = std::f32::consts::TAU * (i as f32 / 8.0);
                let p1 = c + vec2(a.cos(), a.sin()) * (r * 0.62);
                let p2 = c + vec2(a.cos(), a.sin()) * (r * 0.9);
                painter.line_segment([p1, p2], stroke);
            }
        }
        IconKind::Download => {
            let top = c.y - r * 0.8;
            let bottom = c.y + r * 0.35;
            painter.line_segment([pos2(c.x, top), pos2(c.x, bottom)], stroke);
            painter.line_segment(
                [pos2(c.x, bottom), pos2(c.x - r * 0.45, bottom - r * 0.45)],
                stroke,
            );
            painter.line_segment(
                [pos2(c.x, bottom), pos2(c.x + r * 0.45, bottom - r * 0.45)],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(c.x - r * 0.75, c.y + r * 0.75),
                    pos2(c.x + r * 0.75, c.y + r * 0.75),
                ],
                stroke,
            );
        }
        IconKind::Upload => {
            let bottom = c.y + r * 0.8;
            let top = c.y - r * 0.35;
            painter.line_segment([pos2(c.x, bottom), pos2(c.x, top)], stroke);
            painter.line_segment(
                [pos2(c.x, top), pos2(c.x - r * 0.45, top + r * 0.45)],
                stroke,
            );
            painter.line_segment(
                [pos2(c.x, top), pos2(c.x + r * 0.45, top + r * 0.45)],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(c.x - r * 0.75, c.y - r * 0.75),
                    pos2(c.x + r * 0.75, c.y - r * 0.75),
                ],
                stroke,
            );
        }
        IconKind::CheckCircle => {
            painter.circle_stroke(c, r * 0.82, stroke);
            painter.line_segment(
                [c + vec2(-r * 0.38, 0.0), c + vec2(-r * 0.1, r * 0.28)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(-r * 0.1, r * 0.28), c + vec2(r * 0.42, -r * 0.28)],
                stroke,
            );
        }
        IconKind::ErrorCircle => {
            painter.circle_stroke(c, r * 0.82, stroke);
            painter.line_segment([pos2(c.x, c.y - r * 0.4), pos2(c.x, c.y + r * 0.1)], stroke);
            painter.circle_filled(pos2(c.x, c.y + r * 0.4), stroke.width * 0.7, color);
        }
        IconKind::Pause => {
            painter.line_segment(
                [
                    pos2(c.x - r * 0.35, c.y - r * 0.55),
                    pos2(c.x - r * 0.35, c.y + r * 0.55),
                ],
                Stroke::new(stroke.width * 1.3, color),
            );
            painter.line_segment(
                [
                    pos2(c.x + r * 0.35, c.y - r * 0.55),
                    pos2(c.x + r * 0.35, c.y + r * 0.55),
                ],
                Stroke::new(stroke.width * 1.3, color),
            );
        }
        IconKind::Play => {
            let pts = vec![
                pos2(c.x - r * 0.45, c.y - r * 0.6),
                pos2(c.x + r * 0.6, c.y),
                pos2(c.x - r * 0.45, c.y + r * 0.6),
            ];
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Refresh => {
            let radius = r * 0.72;
            let start = -std::f32::consts::FRAC_PI_2 + 0.4;
            let end = start + std::f32::consts::TAU - 0.9;
            let mut points = Vec::new();
            for i in 0..28 {
                let a = start + (end - start) * (i as f32 / 27.0);
                points.push(c + vec2(a.cos(), a.sin()) * radius);
            }
            for pair in points.windows(2) {
                painter.line_segment([pair[0], pair[1]], stroke);
            }
            let end_pt = *points.last().unwrap();
            let dir = (end_pt - c).normalized();
            let tangent = vec2(-dir.y, dir.x);
            painter.line_segment(
                [end_pt, end_pt + tangent * r * 0.45 - dir * r * 0.1],
                stroke,
            );
            painter.line_segment(
                [end_pt, end_pt - tangent * r * 0.45 - dir * r * 0.1],
                stroke,
            );
        }
        IconKind::Delete => {
            // trash can
            let top = c.y - r * 0.55;
            painter.line_segment(
                [pos2(c.x - r * 0.62, top), pos2(c.x + r * 0.62, top)],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(c.x - r * 0.22, top),
                    pos2(c.x - r * 0.22, top - r * 0.22),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(c.x + r * 0.22, top),
                    pos2(c.x + r * 0.22, top - r * 0.22),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(c.x - r * 0.22, top - r * 0.22),
                    pos2(c.x + r * 0.22, top - r * 0.22),
                ],
                stroke,
            );
            let body = Rect::from_min_max(
                pos2(c.x - r * 0.5, top),
                pos2(c.x + r * 0.5, c.y + r * 0.72),
            );
            painter.rect_stroke(body, CornerRadius::same(2), stroke, StrokeKind::Middle);
            painter.line_segment(
                [
                    pos2(c.x - r * 0.17, c.y - r * 0.2),
                    pos2(c.x - r * 0.17, c.y + r * 0.45),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(c.x + r * 0.17, c.y - r * 0.2),
                    pos2(c.x + r * 0.17, c.y + r * 0.45),
                ],
                stroke,
            );
        }
        IconKind::Folder => {
            let body = Rect::from_center_size(c + vec2(0.0, r * 0.12), vec2(r * 1.55, r * 1.05));
            painter.rect_stroke(body, CornerRadius::same(2), stroke, StrokeKind::Middle);
            painter.line_segment(
                [
                    pos2(body.left(), body.top()),
                    pos2(body.left() + r * 0.55, body.top()),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(body.left() + r * 0.55, body.top()),
                    pos2(body.left() + r * 0.7, body.top() - r * 0.2),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(body.left() + r * 0.7, body.top() - r * 0.2),
                    pos2(body.left() + r * 1.1, body.top() - r * 0.2),
                ],
                stroke,
            );
        }
        IconKind::Plus => {
            painter.line_segment(
                [pos2(c.x - r * 0.65, c.y), pos2(c.x + r * 0.65, c.y)],
                Stroke::new(stroke.width * 1.2, color),
            );
            painter.line_segment(
                [pos2(c.x, c.y - r * 0.65), pos2(c.x, c.y + r * 0.65)],
                Stroke::new(stroke.width * 1.2, color),
            );
        }
        IconKind::Search => {
            painter.circle_stroke(c + vec2(-r * 0.15, -r * 0.15), r * 0.5, stroke);
            painter.line_segment(
                [c + vec2(r * 0.22, r * 0.22), c + vec2(r * 0.68, r * 0.68)],
                stroke,
            );
        }
        IconKind::CheckList => {
            for i in 0..3 {
                let y = c.y + (i as f32 - 1.0) * r * 0.55;
                painter.line_segment(
                    [pos2(c.x - r * 0.75, y), pos2(c.x - r * 0.45, y + r * 0.18)],
                    stroke,
                );
                painter.line_segment(
                    [
                        pos2(c.x - r * 0.45, y + r * 0.18),
                        pos2(c.x - r * 0.12, y - r * 0.2),
                    ],
                    stroke,
                );
                painter.line_segment([pos2(c.x + r * 0.1, y), pos2(c.x + r * 0.75, y)], stroke);
            }
        }
        IconKind::ChevronRight => {
            painter.line_segment(
                [c + vec2(-r * 0.25, -r * 0.5), c + vec2(r * 0.25, 0.0)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(r * 0.25, 0.0), c + vec2(-r * 0.25, r * 0.5)],
                stroke,
            );
        }
        IconKind::ChevronDown => {
            painter.line_segment(
                [c + vec2(-r * 0.5, -r * 0.25), c + vec2(0.0, r * 0.25)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(0.0, r * 0.25), c + vec2(r * 0.5, -r * 0.25)],
                stroke,
            );
        }
        IconKind::Close => {
            painter.line_segment(
                [c + vec2(-r * 0.55, -r * 0.55), c + vec2(r * 0.55, r * 0.55)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(r * 0.55, -r * 0.55), c + vec2(-r * 0.55, r * 0.55)],
                stroke,
            );
        }
        IconKind::File => {
            let p = vec![
                c + vec2(-r * 0.55, -r * 0.75),
                c + vec2(r * 0.15, -r * 0.75),
                c + vec2(r * 0.6, -r * 0.3),
                c + vec2(r * 0.6, r * 0.75),
                c + vec2(-r * 0.55, r * 0.75),
            ];
            painter.add(Shape::closed_line(p, stroke));
            painter.line_segment(
                [c + vec2(r * 0.15, -r * 0.75), c + vec2(r * 0.15, -r * 0.3)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(r * 0.15, -r * 0.3), c + vec2(r * 0.6, -r * 0.3)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(-r * 0.28, r * 0.12), c + vec2(r * 0.32, r * 0.12)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(-r * 0.28, r * 0.42), c + vec2(r * 0.32, r * 0.42)],
                stroke,
            );
        }
        IconKind::Archive => {
            let body = Rect::from_center_size(c, vec2(r * 1.45, r * 1.25));
            painter.rect_stroke(body, CornerRadius::same(2), stroke, StrokeKind::Middle);
            painter.line_segment(
                [
                    pos2(body.left(), c.y - r * 0.25),
                    pos2(body.right(), c.y - r * 0.25),
                ],
                stroke,
            );
            painter.line_segment([pos2(c.x, body.top()), pos2(c.x, body.bottom())], stroke);
        }
        IconKind::Music => {
            painter.line_segment(
                [c + vec2(r * 0.15, -r * 0.7), c + vec2(r * 0.15, r * 0.35)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(r * 0.15, -r * 0.7), c + vec2(r * 0.6, -r * 0.5)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(r * 0.6, -r * 0.5), c + vec2(r * 0.6, r * 0.2)],
                stroke,
            );
            painter.circle_filled(c + vec2(-r * 0.08, r * 0.42), r * 0.25, color);
            painter.circle_filled(c + vec2(r * 0.37, r * 0.27), r * 0.25, color);
        }
        IconKind::Video => {
            let body = Rect::from_center_size(c + vec2(-r * 0.12, 0.0), vec2(r * 1.15, r * 1.05));
            painter.rect_stroke(body, CornerRadius::same(2), stroke, StrokeKind::Middle);
            let pts = vec![
                c + vec2(r * 0.45, -r * 0.35),
                c + vec2(r * 0.95, -r * 0.6),
                c + vec2(r * 0.95, r * 0.6),
                c + vec2(r * 0.45, r * 0.35),
            ];
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Image => {
            let body = Rect::from_center_size(c, vec2(r * 1.5, r * 1.25));
            painter.rect_stroke(body, CornerRadius::same(2), stroke, StrokeKind::Middle);
            painter.circle_filled(c + vec2(-r * 0.3, -r * 0.28), r * 0.18, color);
            let pts = vec![
                pos2(body.left() + r * 0.15, body.bottom() - r * 0.15),
                pos2(c.x - r * 0.05, c.y + r * 0.1),
                pos2(c.x + r * 0.28, c.y + r * 0.36),
                pos2(c.x + r * 0.45, c.y + r * 0.08),
                pos2(body.right() - r * 0.12, body.bottom() - r * 0.15),
            ];
            painter.add(Shape::line(pts, stroke));
        }
        IconKind::Torrent => {
            painter.circle_stroke(c, r * 0.8, stroke);
            painter.line_segment(
                [pos2(c.x, c.y + r * 0.45), pos2(c.x, c.y - r * 0.45)],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(c.x, c.y - r * 0.45),
                    pos2(c.x - r * 0.32, c.y - r * 0.1),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(c.x, c.y - r * 0.45),
                    pos2(c.x + r * 0.32, c.y - r * 0.1),
                ],
                stroke,
            );
        }
        IconKind::Tune => {
            for i in 0..3 {
                let y = c.y + (i as f32 - 1.0) * r * 0.52;
                painter.line_segment([pos2(c.x - r * 0.75, y), pos2(c.x + r * 0.75, y)], stroke);
                let knob_x = match i {
                    0 => c.x - r * 0.25,
                    1 => c.x + r * 0.35,
                    _ => c.x - r * 0.05,
                };
                painter.circle_filled(pos2(knob_x, y), r * 0.18, color);
            }
        }
        IconKind::Code => {
            painter.line_segment(
                [c + vec2(-r * 0.25, -r * 0.5), c + vec2(-r * 0.75, 0.0)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(-r * 0.75, 0.0), c + vec2(-r * 0.25, r * 0.5)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(r * 0.25, -r * 0.5), c + vec2(r * 0.75, 0.0)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(r * 0.75, 0.0), c + vec2(r * 0.25, r * 0.5)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(r * 0.15, -r * 0.65), c + vec2(-r * 0.15, r * 0.65)],
                stroke,
            );
        }
        IconKind::Check => {
            painter.line_segment(
                [c + vec2(-r * 0.6, 0.0), c + vec2(-r * 0.15, r * 0.45)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(-r * 0.15, r * 0.45), c + vec2(r * 0.65, -r * 0.45)],
                stroke,
            );
        }
    }
}

pub fn truncate_to_width(ui: &Ui, text: &str, font: FontId, max_width: f32) -> String {
    if max_width <= 0.0 {
        return String::new();
    }
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE);
    if galley.size().x <= max_width {
        return text.to_string();
    }
    // Middle ellipsis: keep the beginning and the file extension.
    let ellipsis = "…";
    let ext = text
        .rfind('.')
        .filter(|i| *i > 0 && text.len() - *i <= 10)
        .map(|i| text[i..].to_string())
        .unwrap_or_default();
    let chars: Vec<char> = text.chars().collect();
    let mut keep = chars.len();
    let measure = |s: &str| {
        ui.painter()
            .layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE)
            .size()
            .x
    };
    while keep > 1 {
        keep -= 1;
        let tail_len = ext.chars().count().min(keep.saturating_sub(1));
        let head_len = keep.saturating_sub(tail_len);
        let head: String = chars[..head_len].iter().collect();
        let tail: String = if tail_len > 0 {
            let start = chars
                .len()
                .saturating_sub(ext.chars().count())
                .min(chars.len());
            chars[start..].iter().collect()
        } else {
            String::new()
        };
        let candidate = format!("{head}{ellipsis}{tail}");
        if measure(&candidate) <= max_width {
            return candidate;
        }
    }
    ellipsis.to_string()
}

pub fn truncate_end(ui: &Ui, text: &str, font: FontId, max_width: f32) -> String {
    if max_width <= 0.0 {
        return String::new();
    }
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE);
    if galley.size().x <= max_width {
        return text.to_string();
    }
    let measure = |s: &str| {
        ui.painter()
            .layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE)
            .size()
            .x
    };
    let chars: Vec<char> = text.chars().collect();
    let mut keep = chars.len();
    while keep > 1 {
        keep -= 1;
        let mut candidate: String = chars[..keep].iter().collect();
        candidate.push('…');
        if measure(&candidate) <= max_width {
            return candidate;
        }
    }
    "…".to_string()
}

pub fn secondary_button(ui: &mut Ui, text: &str, palette: &Palette) -> Response {
    ui.add(
        egui::Button::new(
            egui::RichText::new(text)
                .color(palette.text_primary)
                .size(14.0),
        )
        .fill(palette.card_bg)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(CornerRadius::same(4))
        .min_size(vec2(0.0, 34.0)),
    )
}

pub fn outline_icon_button(
    ui: &mut Ui,
    kind: IconKind,
    palette: &Palette,
    enabled: bool,
) -> Response {
    let size = vec2(30.0, 30.0);
    let (rect, response) = ui.allocate_exact_size(
        size,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let color = if !enabled {
        palette.text_muted.gamma_multiply(0.6)
    } else if response.hovered() {
        palette.text_primary
    } else {
        palette.text_secondary
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(4), palette.card_bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, palette.border),
        StrokeKind::Inside,
    );
    draw_icon(ui, rect.shrink(5.0), kind, color);
    let _ = painter;
    response
}

pub fn toggle_switch(ui: &mut Ui, checked: &mut bool, palette: &Palette) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(40.0, 22.0), Sense::click());
    if response.clicked() {
        *checked = !*checked;
    }
    let painter = ui.painter();
    let track = if *checked {
        palette.brand
    } else {
        palette.toggle_bg
    };
    painter.rect_filled(rect, CornerRadius::same(11), track);
    painter.rect_stroke(
        rect,
        CornerRadius::same(11),
        Stroke::new(
            1.0,
            if *checked {
                Color32::TRANSPARENT
            } else {
                palette.border
            },
        ),
        StrokeKind::Inside,
    );
    let knob_x = if *checked {
        rect.right() - 11.0
    } else {
        rect.left() + 11.0
    };
    let knob_color = if *checked {
        palette.brand_fg
    } else {
        palette.toggle_icon
    };
    painter.circle_filled(pos2(knob_x, rect.center().y), 7.5, knob_color);
    response
}
