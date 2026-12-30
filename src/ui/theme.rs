//! Dark theme inspired by Blockbench's default palette.

use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};

pub const BG_DARKEST: Color32 = Color32::from_rgb(22, 25, 30);
pub const BG_PANEL: Color32 = Color32::from_rgb(32, 36, 43);
pub const BG_PANEL_ALT: Color32 = Color32::from_rgb(38, 42, 51);
pub const BG_WIDGET: Color32 = Color32::from_rgb(46, 51, 62);
pub const BG_HOVER: Color32 = Color32::from_rgb(60, 66, 80);
pub const BORDER: Color32 = Color32::from_rgb(58, 64, 78);
pub const ACCENT: Color32 = Color32::from_rgb(76, 152, 236);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(50, 96, 156);
pub const TEXT: Color32 = Color32::from_rgb(222, 226, 233);
pub const TEXT_DIM: Color32 = Color32::from_rgb(142, 150, 164);
pub const WARN: Color32 = Color32::from_rgb(236, 178, 74);
pub const ERROR: Color32 = Color32::from_rgb(236, 98, 98);
pub const OK: Color32 = Color32::from_rgb(112, 200, 132);

pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    let mut v = Visuals::dark();
    v.panel_fill = BG_PANEL;
    v.window_fill = BG_PANEL;
    v.extreme_bg_color = BG_DARKEST;
    v.faint_bg_color = BG_PANEL_ALT;
    v.override_text_color = Some(TEXT);
    v.widgets.noninteractive.bg_fill = BG_PANEL;
    v.widgets.noninteractive.weak_bg_fill = BG_PANEL;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.inactive.bg_fill = BG_WIDGET;
    v.widgets.inactive.weak_bg_fill = BG_WIDGET;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.hovered.bg_fill = BG_HOVER;
    v.widgets.hovered.weak_bg_fill = BG_HOVER;
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.active.bg_fill = ACCENT_DIM;
    v.widgets.active.weak_bg_fill = ACCENT_DIM;
    v.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.open.bg_fill = BG_HOVER;
    v.widgets.open.weak_bg_fill = BG_HOVER;
    v.selection.bg_fill = ACCENT_DIM;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.window_corner_radius = CornerRadius::same(6);
    v.menu_corner_radius = CornerRadius::same(4);
    v.window_stroke = Stroke::new(1.0, BORDER);
    v.window_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(110),
    };
    v.popup_shadow = egui::epaint::Shadow {
        offset: [0, 4],
        blur: 12,
        spread: 0,
        color: Color32::from_black_alpha(90),
    };
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(7.0, 3.0);
        s.spacing.interact_size.y = 22.0;
        s.spacing.scroll.bar_width = 8.0;
    });
}

/// Section header used inside the side panels.
pub fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(2.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 20.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(3), BG_PANEL_ALT);
    ui.painter().text(
        rect.left_center() + egui::vec2(6.0, 0.0),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(12.5),
        ACCENT,
    );
    ui.add_space(2.0);
}

/// Small colored tag drawn next to a label.
pub fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(10.5), Color32::WHITE);
    let size = galley.size() + egui::vec2(10.0, 4.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(3), color);
    ui.painter().galley(rect.center() - galley.size() * 0.5, galley, Color32::WHITE);
}
