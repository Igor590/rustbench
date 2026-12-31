//! Blockbench (default dark) theme: palette, fonts, icons and reusable widgets.
//!
//! Colors are taken from Blockbench's `dark.bbtheme` and layout metrics from
//! `window.css`, `panels.css` and `general.css` so the editor keeps the same
//! visual language while staying a lightweight immediate-mode UI.

use std::ops::RangeInclusive;
use std::sync::Arc;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect,
    Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
};

// ---------------------------------------------------------------------------
// Palette (dark.bbtheme)
// ---------------------------------------------------------------------------

pub const FRAME: Color32 = Color32::from_rgb(15, 16, 18);
pub const BG_UI: Color32 = Color32::from_rgb(30, 33, 39);
pub const BG_BACK: Color32 = Color32::from_rgb(24, 27, 31);
pub const BG_DARK: Color32 = Color32::from_rgb(16, 19, 22);
pub const BG_SELECTED: Color32 = Color32::from_rgb(59, 62, 73);
pub const BG_ELEVATED: Color32 = Color32::from_rgb(39, 42, 49);
pub const BG_BUTTON: Color32 = Color32::from_rgb(51, 56, 63);
pub const BG_HOVER: Color32 = Color32::from_rgb(56, 61, 72);
pub const BORDER: Color32 = Color32::from_rgb(16, 19, 22);
pub const ACCENT: Color32 = Color32::from_rgb(62, 144, 255);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(92, 164, 255);
pub const ACCENT_TEXT: Color32 = Color32::from_rgb(0, 0, 6);
pub const TEXT: Color32 = Color32::from_rgb(202, 202, 212);
pub const TEXT_LIGHT: Color32 = Color32::from_rgb(244, 243, 255);
pub const TEXT_SUBTLE: Color32 = Color32::from_rgb(132, 136, 145);
pub const GRID: Color32 = Color32::from_rgb(48, 51, 61);
pub const CHECKER: Color32 = Color32::from_rgb(20, 23, 27);
pub const AXIS_X: Color32 = Color32::from_rgb(253, 48, 67);
pub const AXIS_Y: Color32 = Color32::from_rgb(38, 236, 69);
pub const AXIS_Z: Color32 = Color32::from_rgb(45, 94, 232);
pub const AXIS_U: Color32 = Color32::from_rgb(35, 212, 237);
pub const AXIS_V: Color32 = Color32::from_rgb(255, 18, 237);
pub const OK: Color32 = Color32::from_rgb(82, 196, 126);
pub const WARN: Color32 = Color32::from_rgb(235, 178, 76);
pub const ERROR: Color32 = Color32::from_rgb(240, 98, 98);
pub const FOLDER_BLUE: Color32 = Color32::from_rgb(126, 202, 255);
pub const CUBE_BLUE: Color32 = Color32::from_rgb(126, 194, 255);

// ---------------------------------------------------------------------------
// Fonts and icon families
// ---------------------------------------------------------------------------

pub const FONT_ASSISTANT: &str = "assistant";
pub const FONT_SEMIBOLD: &str = "assistant-semibold";
pub const FONT_FA: &str = "fa-solid";
pub const FONT_FA_REGULAR: &str = "fa-regular";
pub const FONT_MATERIAL: &str = "material-icons";

pub fn semibold() -> FontFamily {
    FontFamily::Name(Arc::from(FONT_SEMIBOLD))
}
pub fn fa() -> FontFamily {
    FontFamily::Name(Arc::from(FONT_FA))
}
pub fn fa_regular() -> FontFamily {
    FontFamily::Name(Arc::from(FONT_FA_REGULAR))
}
pub fn material() -> FontFamily {
    FontFamily::Name(Arc::from(FONT_MATERIAL))
}

/// Material Icons glyphs (codepoints from the font's codepoints table).
pub mod mi {
    pub const MORE_VERT: &str = "\u{e5d4}";
    pub const MORE_HORIZ: &str = "\u{e5d3}";
    pub const ADD: &str = "\u{e145}";
    pub const ADD_BOX: &str = "\u{e146}";
    pub const CREATE_NEW_FOLDER: &str = "\u{e2cc}";
    pub const FOLDER: &str = "\u{e2c7}";
    pub const SEARCH: &str = "\u{e8b6}";
    pub const FULLSCREEN: &str = "\u{e5d0}";
    pub const PHOTO_SIZE_SELECT_LARGE: &str = "\u{e433}";
    pub const EXPAND_MORE: &str = "\u{e5cf}";
    pub const EXPAND_LESS: &str = "\u{e5ce}";
    pub const CHEVRON_RIGHT: &str = "\u{e5cc}";
    pub const CHEVRON_LEFT: &str = "\u{e5cb}";
    pub const ARROW_DROP_DOWN: &str = "\u{e5c5}";
    pub const UNDO: &str = "\u{e166}";
    pub const REDO: &str = "\u{e15a}";
    pub const SAVE: &str = "\u{e161}";
    pub const DOWNLOAD: &str = "\u{f090}";
    pub const UPLOAD: &str = "\u{f09b}";
    pub const DELETE: &str = "\u{e872}";
    pub const DELETE_OUTLINE: &str = "\u{e92e}";
    pub const COPY: &str = "\u{e14d}";
    pub const CUT: &str = "\u{e14e}";
    pub const PASTE: &str = "\u{e14f}";
    pub const SELECT_ALL: &str = "\u{e162}";
    pub const DESELECT: &str = "\u{ebb6}";
    pub const FLIP: &str = "\u{e3e8}";
    pub const ROTATE_LEFT: &str = "\u{e419}";
    pub const ROTATE_RIGHT: &str = "\u{e41a}";
    pub const OPEN_WITH: &str = "\u{e89f}";
    pub const SYNC: &str = "\u{e627}";
    pub const GPS_FIXED: &str = "\u{e1b3}";
    pub const MOVIE: &str = "\u{e02c}";
    pub const BRUSH: &str = "\u{e3ae}";
    pub const FORMAT_PAINT: &str = "\u{e243}";
    pub const COLORIZE: &str = "\u{e3b8}";
    pub const FORMAT_FILL: &str = "\u{e23a}";
    pub const LAYERS: &str = "\u{e53b}";
    pub const TEXTURE: &str = "\u{e421}";
    pub const IMAGE: &str = "\u{e3f4}";
    pub const PHOTO_LIBRARY: &str = "\u{e413}";
    pub const PLAY: &str = "\u{e037}";
    pub const PAUSE: &str = "\u{e034}";
    pub const STOP: &str = "\u{e047}";
    pub const SKIP_NEXT: &str = "\u{e044}";
    pub const SKIP_PREV: &str = "\u{e045}";
    pub const FIRST_PAGE: &str = "\u{e5dc}";
    pub const LAST_PAGE: &str = "\u{e5dd}";
    pub const FLAG: &str = "\u{e153}";
    pub const TIMELINE: &str = "\u{e922}";
    pub const FILTER_LIST: &str = "\u{e152}";
    pub const SORT: &str = "\u{e164}";
    pub const SETTINGS: &str = "\u{e8b8}";
    pub const TUNE: &str = "\u{e429}";
    pub const PALETTE: &str = "\u{e40a}";
    pub const LIGHTBULB: &str = "\u{e0f0}";
    pub const LOCK: &str = "\u{e897}";
    pub const LOCK_OPEN: &str = "\u{e898}";
    pub const CHECK: &str = "\u{e5ca}";
    pub const CLOSE: &str = "\u{e5cd}";
    pub const DRAG: &str = "\u{e945}";
    pub const FIT_SCREEN: &str = "\u{ea10}";
    pub const ZOOM_IN: &str = "\u{e8ff}";
    pub const ZOOM_OUT: &str = "\u{e900}";
    pub const AMPECT_RATIO: &str = "\u{e85b}";
    pub const VIEW_IN_AR: &str = "\u{e9fe}";
    pub const VIEW_MODULE: &str = "\u{e8f0}";
    pub const WIDGETS: &str = "\u{e1bd}";
    pub const EXTENSION: &str = "\u{e87b}";
    pub const INVERT_COLORS: &str = "\u{e891}";
    pub const BRIGHTNESS: &str = "\u{e3ab}";
    pub const GRID_ON: &str = "\u{e3ec}";
    pub const GRID_OFF: &str = "\u{e3eb}";
    pub const CENTER_FOCUS: &str = "\u{e3b4}";
    pub const CROP_FREE: &str = "\u{e3c2}";
    pub const CROP_SQUARE: &str = "\u{e3c6}";
    pub const COMPARE_ARROWS: &str = "\u{e915}";
    pub const SWAP_HORIZ: &str = "\u{e8d4}";
    pub const STRAIGHTEN: &str = "\u{e41c}";
}

/// Font Awesome solid glyphs (free 6.x).
pub mod fa {
    pub const EYE: &str = "\u{f06e}";
    pub const EYE_SLASH: &str = "\u{f070}";
    pub const FOLDER: &str = "\u{f07b}";
    pub const FOLDER_OPEN: &str = "\u{f07c}";
    pub const CUBE: &str = "\u{f1b2}";
    pub const CUBES: &str = "\u{f1b3}";
    pub const CARET_RIGHT: &str = "\u{f0da}";
    pub const CARET_DOWN: &str = "\u{f0d7}";
    pub const PLUS: &str = "\u{2b}";
    pub const MINUS: &str = "\u{f068}";
    pub const XMARK: &str = "\u{f00d}";
    pub const CHECK: &str = "\u{f00c}";
    pub const TRASH: &str = "\u{f2ed}";
    pub const COPY: &str = "\u{f0c5}";
    pub const PASTE: &str = "\u{f0ea}";
    pub const SCISSORS: &str = "\u{f0c4}";
    pub const ROTATE: &str = "\u{f2f1}";
    pub const ROTATE_LEFT: &str = "\u{f2ea}";
    pub const ROTATE_RIGHT: &str = "\u{f2f9}";
    pub const ARROWS_ALT: &str = "\u{f0b2}";
    pub const PAINTBRUSH: &str = "\u{f1fc}";
    pub const ERASER: &str = "\u{f12d}";
    pub const EYEDROPPER: &str = "\u{f1fb}";
    pub const FILL_DRIP: &str = "\u{f576}";
    pub const BORDER_ALL: &str = "\u{f84c}";
    pub const VECTOR_SQUARE: &str = "\u{f5cb}";
    pub const CROSSHAIRS: &str = "\u{f05b}";
    pub const LOCK: &str = "\u{f023}";
    pub const UNLOCK: &str = "\u{f09c}";
    pub const PEN: &str = "\u{f304}";
    pub const MAGIC: &str = "\u{f0d0}";
    pub const CLONE: &str = "\u{f24d}";
    pub const OBJECT_GROUP: &str = "\u{f247}";
    pub const FOLDER_PLUS: &str = "\u{f65e}";
    pub const FILE_EXPORT: &str = "\u{f56e}";
    pub const FILE_IMPORT: &str = "\u{f56f}";
    pub const CAMERA: &str = "\u{f030}";
    pub const IMAGE: &str = "\u{f03e}";
    pub const LAYER_GROUP: &str = "\u{f5fd}";
    pub const UP_DOWN_LEFT_RIGHT: &str = "\u{f0b2}";
    pub const COMPASS: &str = "\u{f14e}";
    pub const GLOBE: &str = "\u{f0ac}";
    pub const FONT: &str = "\u{f031}";
    pub const SQUARE: &str = "\u{f0c8}";
    pub const CHECK_SQUARE: &str = "\u{f14a}";
    pub const CIRCLE: &str = "\u{f111}";
    pub const CIRCLE_DOT: &str = "\u{f192}";
    pub const DIAMOND: &str = "\u{f219}";
    pub const TAGS: &str = "\u{f02c}";
    pub const ARROW_POINTER: &str = "\u{f245}";
    pub const ARROW_UP: &str = "\u{f062}";
    pub const ARROW_DOWN: &str = "\u{f063}";
    pub const ARROW_LEFT: &str = "\u{f060}";
    pub const ARROW_RIGHT: &str = "\u{f061}";
    pub const CARET_UP: &str = "\u{f0d8}";
    pub const CARET_LEFT: &str = "\u{f0d9}";
    pub const SORT_AMOUNT_DOWN: &str = "\u{f160}";
    pub const OUTDENT: &str = "\u{f03b}";
    pub const INDENT: &str = "\u{f03c}";
    pub const BORDER_NONE: &str = "\u{f08e}";
    pub const PLAY: &str = "\u{f04b}";
    pub const PAUSE: &str = "\u{f04c}";
    pub const STOP: &str = "\u{f04d}";
    pub const BACKWARD: &str = "\u{f048}";
    pub const FORWARD: &str = "\u{f051}";
    pub const STEP_BACKWARD: &str = "\u{f048}";
    pub const STEP_FORWARD: &str = "\u{f051}";
    pub const CUBE_ICON: &str = "\u{f1b2}";
    pub const SHAPES: &str = "\u{f61f}";
    pub const VECTOR_POLYGON: &str = "\u{f5cb}";
    pub const SLASH: &str = "\u{f715}";
    pub const SUN: &str = "\u{f185}";
    pub const MOON: &str = "\u{f186}";
    pub const INFO: &str = "\u{f129}";
    pub const EXCLAMATION: &str = "\u{f12a}";
    pub const BUG: &str = "\u{f188}";
    pub const KEYBOARD: &str = "\u{f11c}";
    pub const CUBES_STACK: &str = "\u{f1b3}";
}

// ---------------------------------------------------------------------------
// Font installation
// ---------------------------------------------------------------------------

fn full_family(name: &str) -> FontFamily {
    FontFamily::Name(Arc::from(name))
}

pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    ctx.set_theme(egui::ThemePreference::Dark);
    let mut v = egui::Visuals::dark();
    v.dark_mode = true;
    v.panel_fill = BG_UI;
    v.window_fill = BG_UI;
    v.window_stroke = Stroke::new(1.0, BORDER);
    v.extreme_bg_color = BG_BACK;
    v.faint_bg_color = BG_ELEVATED;
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = ACCENT;
    v.warn_fg_color = WARN;
    v.error_fg_color = ERROR;
    v.selection.bg_fill = ACCENT;
    v.selection.stroke = Stroke::new(1.0, TEXT_LIGHT);
    v.widgets.noninteractive.bg_fill = BG_UI;
    v.widgets.noninteractive.weak_bg_fill = BG_UI;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.inactive.bg_fill = BG_BUTTON;
    v.widgets.inactive.weak_bg_fill = BG_BUTTON;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.hovered.bg_fill = BG_HOVER;
    v.widgets.hovered.weak_bg_fill = BG_HOVER;
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_LIGHT);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.active.bg_fill = ACCENT;
    v.widgets.active.weak_bg_fill = ACCENT;
    v.widgets.active.fg_stroke = Stroke::new(1.0, ACCENT_TEXT);
    v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.open.bg_fill = BG_ELEVATED;
    v.widgets.open.weak_bg_fill = BG_ELEVATED;
    v.widgets.open.bg_stroke = Stroke::new(1.0, BORDER);
    v.window_corner_radius = CornerRadius::same(6);
    v.menu_corner_radius = CornerRadius::same(6);
    v.window_shadow = egui::epaint::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(140) };
    v.popup_shadow = egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(130) };
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(9.0, 4.0);
        s.spacing.interact_size.y = 24.0;
        s.spacing.interact_size.x = 28.0;
        s.spacing.scroll.bar_width = 8.0;
        s.spacing.scroll.floating = true;
        s.spacing.menu_margin = egui::Margin::same(6);
        s.visuals.menu_corner_radius = CornerRadius::same(6);
        s.text_styles.insert(egui::TextStyle::Body, FontId::new(13.5, FontFamily::Proportional));
        s.text_styles.insert(egui::TextStyle::Button, FontId::new(13.0, FontFamily::Proportional));
        s.text_styles.insert(egui::TextStyle::Small, FontId::new(11.5, FontFamily::Proportional));
        s.text_styles.insert(egui::TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace));
    });
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    };
    add(FONT_ASSISTANT, include_bytes!("../../assets/fonts/Assistant-Regular.ttf"));
    add(FONT_SEMIBOLD, include_bytes!("../../assets/fonts/Assistant-SemiBold.ttf"));
    add(FONT_FA, include_bytes!("../../assets/fonts/fa-solid-900.ttf"));
    add(FONT_FA_REGULAR, include_bytes!("../../assets/fonts/fa-regular-400.ttf"));
    add(FONT_MATERIAL, include_bytes!("../../assets/fonts/MaterialIcons-Regular.ttf"));

    if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
        list.insert(0, FONT_ASSISTANT.to_owned());
    }
    if let Some(list) = fonts.families.get_mut(&FontFamily::Monospace) {
        list.push(FONT_ASSISTANT.to_owned());
    }
    let mut semibold_list = vec![FONT_SEMIBOLD.to_owned(), FONT_ASSISTANT.to_owned()];
    semibold_list.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(full_family(FONT_SEMIBOLD), semibold_list);
    fonts.families.insert(full_family(FONT_FA), vec![FONT_FA.to_owned()]);
    fonts.families.insert(full_family(FONT_FA_REGULAR), vec![FONT_FA_REGULAR.to_owned()]);
    fonts.families.insert(full_family(FONT_MATERIAL), vec![FONT_MATERIAL.to_owned()]);
    ctx.set_fonts(fonts);
}

// ---------------------------------------------------------------------------
// Text & icon helpers
// ---------------------------------------------------------------------------

pub fn text_light(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).color(TEXT_LIGHT).size(size)
}
pub fn text_subtle(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).color(TEXT_SUBTLE).size(size)
}
pub fn text_bold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).family(semibold()).color(TEXT_LIGHT).size(size)
}
pub fn icon_glyph(glyph: &str, family: FontFamily, size: f32, color: Color32) -> RichText {
    RichText::new(glyph).family(family).size(size).color(color)
}

/// Paints a Material/FontAwesome icon centered in `rect`.
pub fn paint_icon(ui: &Ui, rect: Rect, glyph: &str, family: &FontFamily, size: f32, color: Color32) {
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, FontId::new(size, family.clone()), color);
}

/// Small borderless icon button used for toolbars and inline panel actions.
pub fn icon_button(ui: &mut Ui, glyph: &str, family: &FontFamily, size: f32, tip: &str) -> Response {
    icon_button_ex(ui, glyph, family, size, tip, false, true, 28.0)
}

pub fn icon_button_ex(
    ui: &mut Ui,
    glyph: &str,
    family: &FontFamily,
    size: f32,
    tip: &str,
    active: bool,
    enabled: bool,
    width: f32,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 27.0), if enabled { Sense::click() } else { Sense::hover() });
    let hovered = enabled && resp.hovered();
    let held = enabled && resp.is_pointer_button_down_on();
    if active {
        ui.painter().rect_filled(rect.shrink2(Vec2::new(1.0, 1.0)), CornerRadius::same(4), ACCENT);
    } else if held {
        ui.painter().rect_filled(rect.shrink2(Vec2::new(1.0, 1.0)), CornerRadius::same(4), BG_SELECTED);
    } else if hovered {
        ui.painter().rect_filled(rect.shrink2(Vec2::new(1.0, 1.0)), CornerRadius::same(4), BG_ELEVATED);
    }
    let color = if !enabled {
        Color32::from_rgb(82, 86, 96)
    } else if active {
        ACCENT_TEXT
    } else if hovered {
        TEXT_LIGHT
    } else {
        TEXT
    };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, FontId::new(size, family.clone()), color);
    let mut resp = resp;
    if !tip.is_empty() && enabled {
        resp = resp.on_hover_text(tip);
    }
    resp
}

/// Text button with tooltip that blends into toolbars (no box until hovered).
pub fn flat_button(ui: &mut Ui, text: &str, tip: &str, active: bool, enabled: bool) -> Response {
    let enabled = enabled;
    let text_color = if !enabled {
        Color32::from_rgb(82, 86, 96)
    } else if active {
        ACCENT_TEXT
    } else {
        TEXT
    };
    let galley = ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(13.0), text_color);
    let w = (galley.size().x + 16.0).max(26.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 27.0), if enabled { Sense::click() } else { Sense::hover() });
    let hovered = enabled && resp.hovered();
    if active {
        ui.painter().rect_filled(rect.shrink2(Vec2::new(1.0, 1.0)), CornerRadius::same(4), ACCENT);
    } else if hovered {
        ui.painter().rect_filled(rect.shrink2(Vec2::new(1.0, 1.0)), CornerRadius::same(4), BG_ELEVATED);
    }
    let color = if active {
        ACCENT_TEXT
    } else if hovered {
        TEXT_LIGHT
    } else {
        text_color
    };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(13.0), color);
    if !tip.is_empty() {
        resp.on_hover_text(tip)
    } else {
        resp
    }
}

// ---------------------------------------------------------------------------
// Panel chrome
// ---------------------------------------------------------------------------

/// Blockbench panel header: uppercase title, kebab dots, far-right chevron.
/// Returns the full-width click response so callers can toggle collapse.
pub fn panel_header(ui: &mut Ui, title: &str) -> Response {
    panel_header_ex(ui, title, Some(mi::EXPAND_MORE))
}

pub fn panel_header_ex(ui: &mut Ui, title: &str, chevron: Option<&str>) -> Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::click());
    let painter = ui.painter().clone();
    let color = if resp.hovered() { TEXT_LIGHT } else { TEXT_SUBTLE };
    let galley = painter.layout_no_wrap(title.to_uppercase(), FontId::proportional(14.0), color);
    let tw = galley.size().x;
    painter.galley(Pos2::new(rect.left() + 10.0, rect.center().y - galley.size().y * 0.5), galley, color);
    if resp.hovered() {
        // Subtle affordance that the panel can be folded.
        painter.circle_filled(Pos2::new(rect.left() + 10.0 + tw + 10.0, rect.center().y), 10.0, Color32::from_white_alpha(6));
    }
    painter.text(
        Pos2::new(rect.left() + 10.0 + tw + 10.0, rect.center().y),
        Align2::CENTER_CENTER,
        mi::MORE_VERT,
        FontId::new(15.0, material()),
        color,
    );
    if let Some(ch) = chevron {
        painter.text(
            Pos2::new(rect.right() - 12.0, rect.center().y),
            Align2::CENTER_CENTER,
            ch,
            FontId::new(18.0, material()),
            TEXT_SUBTLE,
        );
    }
    resp
}

/// Panel tab (Blockbench `.panel_handle`): uppercase, subtle text, selected tab
/// shares the panel background with a small accent bar on its right edge.
pub fn panel_tab(ui: &mut Ui, label: &str, selected: bool, width: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::click());
    let p = ui.painter().clone();
    if selected {
        let r = Rect::from_min_max(rect.min, rect.max + Vec2::new(0.0, 2.0));
        p.rect_filled(r, CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 }, BG_UI);
        // 3px accent marker on the right edge like Blockbench's selected panel tab.
        let bar = Rect::from_min_size(Pos2::new(rect.right() - 3.0, rect.top() + 4.0), Vec2::new(3.0, rect.height() - 8.0));
        p.rect_filled(bar, CornerRadius::same(2), ACCENT);
    }
    let color = if selected {
        TEXT_LIGHT
    } else if resp.hovered() {
        TEXT
    } else {
        TEXT_SUBTLE
    };
    p.text(
        rect.left_center() + Vec2::new(9.0, 0.0),
        Align2::LEFT_CENTER,
        label.to_uppercase(),
        FontId::proportional(13.0),
        color,
    );
    resp
}

/// Section header inside the properties panel (small, uppercase, subtle).
pub fn section(ui: &mut Ui, title: &str) {
    ui.add_space(6.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 18.0), Sense::hover());
    ui.painter().text(
        Pos2::new(rect.left() + 6.0, rect.center().y),
        Align2::LEFT_CENTER,
        title.to_uppercase(),
        FontId::proportional(11.5),
        TEXT_SUBTLE,
    );
    let line_y = rect.center().y;
    let start = rect.left() + 12.0 + title.chars().count() as f32 * 7.2;
    if start < rect.right() - 6.0 {
        ui.painter().line_segment(
            [Pos2::new(start, line_y), Pos2::new(rect.right() - 6.0, line_y)],
            Stroke::new(1.0, Color32::from_white_alpha(8)),
        );
    }
    ui.add_space(1.0);
}

/// Small colored tag.
pub fn badge(ui: &mut Ui, text: &str, color: Color32) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(10.0), Color32::WHITE);
    let size = galley.size() + Vec2::new(10.0, 4.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(3), color);
    ui.painter().galley(rect.center() - galley.size() * 0.5, galley, Color32::WHITE);
}

// ---------------------------------------------------------------------------
// Form controls
// ---------------------------------------------------------------------------

/// Turns negative zero into positive zero so fields never display "-0.0".
pub fn nz(v: &mut f32) {
    if *v == 0.0 {
        *v = 0.0;
    }
}

/// Blockbench-style numeric field: dark elevated box, centered value, rounded,
/// and an optional colored corner triangle identifying X / Y / Z.
pub fn num_field(
    ui: &mut Ui,
    value: &mut f32,
    width: f32,
    speed: f64,
    range: RangeInclusive<f32>,
    decimals: usize,
    axis: Option<Color32>,
) -> Response {
    nz(value);
    let resp = ui
        .scope(|ui| {
            let mut vis = ui.visuals().clone();
            vis.widgets.inactive.weak_bg_fill = BG_ELEVATED;
            vis.widgets.inactive.bg_fill = BG_ELEVATED;
            vis.widgets.inactive.bg_stroke = Stroke::NONE;
            vis.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_LIGHT);
            vis.widgets.hovered.weak_bg_fill = Color32::from_rgb(49, 53, 62);
            vis.widgets.hovered.bg_fill = Color32::from_rgb(49, 53, 62);
            vis.widgets.hovered.bg_stroke = Stroke::NONE;
            vis.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_LIGHT);
            vis.widgets.active.weak_bg_fill = Color32::from_rgb(55, 60, 70);
            vis.widgets.active.bg_fill = Color32::from_rgb(55, 60, 70);
            vis.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
            vis.widgets.active.fg_stroke = Stroke::new(1.0, TEXT_LIGHT);
            vis.extreme_bg_color = BG_BACK;
            vis.selection.bg_fill = ACCENT;
            *ui.visuals_mut() = vis;
            ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            ui.add(
                egui::DragValue::new(value)
                    .speed(speed)
                    .range(range)
                    .max_decimals(decimals)
                    .min_size(Vec2::new(width, 26.0)),
            )
        })
        .inner;
    if let Some(color) = axis {
        paint_corner_mark(ui, resp.rect, color);
    }
    resp
}

/// Small colored triangle at the top-right corner of an input box.
pub fn paint_corner_mark(ui: &Ui, rect: Rect, color: Color32) {
    let rt = Pos2::new(rect.right(), rect.top());
    let pts = vec![Pos2::new(rt.x - 8.0, rt.y), rt, Pos2::new(rt.x, rt.y + 8.0)];
    ui.painter().add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

/// Styled single-line text input.
pub fn text_input(ui: &mut Ui, value: &mut String, width: f32, hint: &str) -> Response {
    ui.scope(|ui| {
        let mut vis = ui.visuals().clone();
        vis.extreme_bg_color = BG_BACK;
        vis.widgets.inactive.bg_stroke = Stroke::NONE;
        vis.widgets.hovered.bg_stroke = Stroke::NONE;
        vis.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_LIGHT);
        *ui.visuals_mut() = vis;
        let mut te = egui::TextEdit::singleline(value)
            .desired_width(width)
            .margin(egui::Margin::symmetric(7, 5))
            .hint_text(RichText::new(hint).color(TEXT_SUBTLE).size(12.5));
        if width <= 0.0 {
            te = te.desired_width(f32::INFINITY);
        }
        ui.add(te)
    })
    .inner
}

/// Row of three axis fields (X/Y/Z) with colored corner marks.
pub fn vec3_fields(ui: &mut Ui, v: &mut [f32; 3], field_w: f32, speed: f64, range: RangeInclusive<f32>, decimals: usize) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (i, axis) in [AXIS_X, AXIS_Y, AXIS_Z].into_iter().enumerate() {
            let resp = num_field(ui, &mut v[i], field_w, speed, range.clone(), decimals, Some(axis));
            changed |= resp.changed();
        }
    });
    changed
}

/// Blockbench-like Standard button.
pub fn button(ui: &mut Ui, text: &str) -> Response {
    ui.add(egui::Button::new(RichText::new(text).size(13.0).color(TEXT_LIGHT)))
}

/// Primary accent button.
pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    ui.scope(|ui| {
        let mut vis = ui.visuals().clone();
        vis.widgets.inactive.weak_bg_fill = ACCENT;
        vis.widgets.inactive.bg_fill = ACCENT;
        vis.widgets.inactive.fg_stroke = Stroke::new(1.0, ACCENT_TEXT);
        vis.widgets.hovered.weak_bg_fill = ACCENT_HOVER;
        vis.widgets.hovered.bg_fill = ACCENT_HOVER;
        vis.widgets.hovered.fg_stroke = Stroke::new(1.0, ACCENT_TEXT);
        vis.widgets.active.weak_bg_fill = ACCENT;
        vis.widgets.active.bg_fill = ACCENT;
        vis.widgets.active.fg_stroke = Stroke::new(1.0, ACCENT_TEXT);
        *ui.visuals_mut() = vis;
        ui.add(egui::Button::new(RichText::new(text).size(13.0).color(ACCENT_TEXT)))
    })
    .inner
}

/// Draws a rounded dark container frame with subtle border (used in dialogs/cards).
pub fn outlined(ui: &Ui, rect: Rect) {
    ui.painter().rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0, BORDER), StrokeKind::Inside);
}

/// Custom menu entry with optional icon + shortcut text.
pub fn menu_item(ui: &mut Ui, label: &str, shortcut: &str, enabled: bool) -> Response {
    let text_color = if enabled { TEXT } else { Color32::from_rgb(92, 96, 106) };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(13.0), text_color);
    let shortcut_galley = if shortcut.is_empty() {
        None
    } else {
        Some(ui.painter().layout_no_wrap(shortcut.to_owned(), FontId::proportional(11.5), TEXT_SUBTLE))
    };
    let sc_w = shortcut_galley.as_ref().map(|g| g.size().x + 24.0).unwrap_or(0.0);
    let width = (galley.size().x + sc_w + 32.0).max(170.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 25.0), if enabled { Sense::click() } else { Sense::hover() });
    if enabled && resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(4), ACCENT);
        let g = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(13.0), ACCENT_TEXT);
        ui.painter().galley(Pos2::new(rect.left() + 10.0, rect.center().y - g.size().y * 0.5), g, ACCENT_TEXT);
        if !shortcut.is_empty() {
            let sc = ui.painter().layout_no_wrap(shortcut.to_owned(), FontId::proportional(11.5), ACCENT_TEXT);
            let w = sc.size().x;
            ui.painter().galley(Pos2::new(rect.right() - w - 10.0, rect.center().y - sc.size().y * 0.5), sc, ACCENT_TEXT);
        }
    } else {
        ui.painter().galley(Pos2::new(rect.left() + 10.0, rect.center().y - galley.size().y * 0.5), galley, text_color);
        if let Some(sc) = shortcut_galley {
            let w = sc.size().x;
            ui.painter().galley(Pos2::new(rect.right() - w - 10.0, rect.center().y - sc.size().y * 0.5), sc, TEXT_SUBTLE);
        }
    }
    resp
}
