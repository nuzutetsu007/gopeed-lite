use egui::Color32;

#[derive(Clone, Copy)]
pub struct ThemeColor {
    pub key: &'static str,
    pub light: u32,
    pub dark: u32,
    pub light_fg: u32,
    pub dark_fg: u32,
}

pub const THEME_COLORS: &[ThemeColor] = &[
    ThemeColor {
        key: "green",
        light: 0x79C476,
        dark: 0xA7F5A2,
        light_fg: 0xFFFFFF,
        dark_fg: 0x07310B,
    },
    ThemeColor {
        key: "red",
        light: 0xE5484D,
        dark: 0xFF8A8E,
        light_fg: 0xFFFFFF,
        dark_fg: 0x3B0507,
    },
    ThemeColor {
        key: "rose",
        light: 0xE93D82,
        dark: 0xFF8AB7,
        light_fg: 0xFFFFFF,
        dark_fg: 0x3B071B,
    },
    ThemeColor {
        key: "orange",
        light: 0xF76B15,
        dark: 0xFFA45B,
        light_fg: 0xFFFFFF,
        dark_fg: 0x3A1600,
    },
    ThemeColor {
        key: "cyan",
        light: 0x0CA678,
        dark: 0x5EE0B5,
        light_fg: 0xFFFFFF,
        dark_fg: 0x003829,
    },
    ThemeColor {
        key: "blue",
        light: 0x2563EB,
        dark: 0x73A7FF,
        light_fg: 0xFFFFFF,
        dark_fg: 0x061B3F,
    },
    ThemeColor {
        key: "amber",
        light: 0xD99A00,
        dark: 0xFFD166,
        light_fg: 0x211800,
        dark_fg: 0x302300,
    },
    ThemeColor {
        key: "purple",
        light: 0x8B5CF6,
        dark: 0xB794F6,
        light_fg: 0xFFFFFF,
        dark_fg: 0x261052,
    },
];

pub fn theme_color(key: &str) -> ThemeColor {
    THEME_COLORS
        .iter()
        .copied()
        .find(|c| c.key == key)
        .unwrap_or(THEME_COLORS[0])
}

fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn rgba(hex: u32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, alpha)
}

#[derive(Clone)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub rail_bg: Color32,
    pub side_bg: Color32,
    pub card_bg: Color32,
    pub card_hover_bg: Color32,
    pub surface_soft: Color32,
    pub input_bg: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub primary_action_bg: Color32,
    pub primary_action_fg: Color32,
    pub brand: Color32,
    pub brand_fg: Color32,
    pub brand_soft: Color32,
    pub brand_track: Color32,
    pub brand_progress: Color32,
    pub error: Color32,
    pub success: Color32,
    pub item_active_bg: Color32,
    pub filter_active_bg: Color32,
    pub toggle_bg: Color32,
    pub toggle_icon: Color32,
    pub task_card_selected_border: Color32,
    pub task_card_hover_bg: Color32,
    pub task_card_action: Color32,
    pub task_card_icon_bg: Color32,
    pub task_card_failed_icon_bg: Color32,
    pub task_meta: Color32,
    pub search_hint: Color32,
    pub header_divider: Color32,
}

impl Palette {
    pub fn new(dark: bool, color_key: &str) -> Self {
        let tc = theme_color(color_key);
        let mut p = if dark {
            Palette {
                dark: true,
                bg: rgb(0x09090B),
                rail_bg: rgb(0x000000),
                side_bg: rgb(0x111111),
                card_bg: rgb(0x0F0F11),
                card_hover_bg: rgb(0x121215),
                surface_soft: rgb(0x1F1F24),
                input_bg: rgb(0x111111),
                border: rgb(0x1B1B1D),
                text_primary: rgb(0xFFFFFF),
                text_secondary: rgb(0xA1A1AA),
                text_muted: rgb(0x71717A),
                primary_action_bg: rgb(0xFAFAFA),
                primary_action_fg: rgb(0x18181B),
                brand: rgb(tc.dark),
                brand_fg: rgb(tc.dark_fg),
                brand_soft: rgba(tc.dark, 26),
                brand_track: rgba(tc.dark, 44),
                brand_progress: rgb(tc.dark),
                error: rgb(0xFFB4AB),
                success: rgb(0x81C784),
                item_active_bg: rgba(0xFFFFFF, 20),
                filter_active_bg: rgba(tc.dark, 61),
                toggle_bg: rgba(0xFFFFFF, 20),
                toggle_icon: rgb(0xA1A1AA),
                task_card_selected_border: rgb(0x3F3F41),
                task_card_hover_bg: rgb(0x171719),
                task_card_action: rgb(0xC6C6C6),
                task_card_icon_bg: rgb(0x1B1B1E),
                task_card_failed_icon_bg: rgb(0x272020),
                task_meta: rgb(0x8F8F90),
                search_hint: rgb(0x52525B),
                header_divider: rgba(0xFFFFFF, 26),
            }
        } else {
            Palette {
                dark: false,
                bg: rgb(0xF6F8F7),
                rail_bg: rgb(0xE8EEEA),
                side_bg: rgb(0xF0F4F1),
                card_bg: rgb(0xFFFFFF),
                card_hover_bg: rgb(0xF5F7F5),
                surface_soft: rgb(0xEDF0EE),
                input_bg: rgb(0xE7E8E9),
                border: rgba(0xC0C9BA, 0x66),
                text_primary: rgb(0x191C1D),
                text_secondary: rgb(0x5F6368),
                text_muted: rgb(0x707A6D),
                primary_action_bg: rgb(0x191C1D),
                primary_action_fg: rgb(0xFFFFFF),
                brand: rgb(tc.light),
                brand_fg: rgb(tc.light_fg),
                brand_soft: rgba(tc.light, 20),
                brand_track: rgba(tc.light, 38),
                brand_progress: rgb(tc.light),
                error: rgb(0xBA1A1A),
                success: rgb(0x2E7D32),
                item_active_bg: rgba(0x191C1D, 15),
                filter_active_bg: rgba(tc.light, 51),
                toggle_bg: rgb(0xFFFFFF),
                toggle_icon: rgb(0x5F6368),
                task_card_selected_border: rgba(0x191C1D, 0x24),
                task_card_hover_bg: rgb(0xEAF0EC),
                task_card_action: rgb(0x5F6368),
                task_card_icon_bg: rgb(0xF5F7F5),
                task_card_failed_icon_bg: rgba(0xBA1A1A, 20),
                task_meta: rgb(0x5F6368),
                search_hint: rgb(0x707A6D),
                header_divider: rgba(0xC0C9BA, 0xA3),
            }
        };
        // Green uses the hand-tuned alpha values from the original palette.
        if color_key == "green" && dark {
            p.brand_soft = rgba(0xA7F5A2, 0x1A);
            p.brand_track = rgba(0xA7F5A2, 0x2C);
            p.filter_active_bg = rgba(0xA7F5A2, 0x3D);
        } else if color_key == "green" && !dark {
            p.brand_soft = rgba(0x79C476, 0x14);
            p.brand_track = rgba(0x79C476, 0x26);
            p.filter_active_bg = rgba(0x79C476, 0x33);
        }
        p
    }

    pub fn apply(&self, ctx: &egui::Context) {
        let mut visuals = if self.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.panel_fill = self.bg;
        visuals.window_fill = self.card_bg;
        visuals.extreme_bg_color = self.input_bg;
        visuals.faint_bg_color = self.surface_soft;
        visuals.override_text_color = Some(self.text_primary);
        visuals.widgets.noninteractive.bg_fill = self.card_bg;
        visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, self.border);
        visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, self.text_primary);
        visuals.widgets.inactive.bg_fill = self.card_bg;
        visuals.widgets.inactive.weak_bg_fill = self.surface_soft;
        visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, self.border);
        visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, self.text_primary);
        visuals.widgets.hovered.bg_fill = self.card_hover_bg;
        visuals.widgets.hovered.weak_bg_fill = self.surface_soft;
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, self.border);
        visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, self.text_primary);
        visuals.widgets.active.bg_fill = self.surface_soft;
        visuals.widgets.active.weak_bg_fill = self.surface_soft;
        visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, self.brand);
        visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, self.text_primary);
        visuals.selection.bg_fill = self.filter_active_bg;
        visuals.selection.stroke = egui::Stroke::new(1.0, self.brand);
        visuals.window_stroke = egui::Stroke::new(1.0, self.border);
        visuals.window_corner_radius = egui::CornerRadius::same(8);
        visuals.popup_shadow = egui::Shadow::NONE;
        visuals.window_shadow = egui::Shadow::NONE;
        ctx.set_theme(if self.dark {
            egui::ThemePreference::Dark
        } else {
            egui::ThemePreference::Light
        });
        ctx.set_visuals(visuals);
        ctx.all_styles_mut(|style| {
            style.spacing.item_spacing = egui::vec2(8.0, 6.0);
            style.spacing.button_padding = egui::vec2(10.0, 6.0);
            style.spacing.interact_size.y = 28.0;
            style
                .text_styles
                .insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
            style
                .text_styles
                .insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
            style
                .text_styles
                .insert(egui::TextStyle::Small, egui::FontId::proportional(12.0));
            style
                .text_styles
                .insert(egui::TextStyle::Heading, egui::FontId::proportional(22.0));
        });
    }
}
