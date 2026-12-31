//! egui user interface: window shell, panels, modes and dialogs.

pub mod animations;
pub mod dialogs;
pub mod outliner;
pub mod properties;
pub mod texture_editor;
pub mod theme;
pub mod toolbar;
pub mod viewport;

use eframe::egui::{self, Align, Align2, Color32, CornerRadius, FontId, Layout, Pos2, Rect, Sense, Ui, UiBuilder, Vec2};

use crate::app::{EditorMode, RustbenchApp};
use crate::ui::theme as t;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RightTab {
    Element,
    Project,
    Textures,
    Animations,
}

/// Draws the whole editor inside the root `ui` provided by eframe.
pub fn show(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    app.fps.tick();
    app.update.poll();
    app.frame_count = app.frame_count.wrapping_add(1);
    let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);

    // Undo coalescing: snapshot the project when an interaction starts and turn
    // it into a single undo step the first time a property actually changes.
    let press_event = ctx.input(|i| {
        i.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::PointerButton { pressed: true, .. } | egui::Event::Key { pressed: true, .. } | egui::Event::Text(_)
            )
        })
    });
    if press_event {
        app.ui.edit_base = Some(app.project.clone());
    } else if app.ui.edit_base.is_some() && !ctx.input(|i| i.pointer.any_down()) && !ctx.egui_wants_keyboard_input() {
        app.ui.edit_base = None;
    }

    app.refresh_egui_textures(&ctx);
    app.update_anim_overrides(dt);
    ctx.request_repaint();
    toolbar::handle_shortcuts(app, &ctx);

    // ---- Top chrome: menu bar + project tab bar ---------------------------
    egui::Panel::top("menu_bar")
        .exact_size(30.0)
        .frame(egui::Frame::new().fill(t::FRAME).inner_margin(egui::Margin::symmetric(6, 0)))
        .show(ui, |ui| toolbar::menu_bar(app, ui));
    egui::Panel::top("tab_bar")
        .exact_size(34.0)
        .frame(egui::Frame::new().fill(t::FRAME).inner_margin(egui::Margin::symmetric(4, 0)))
        .show(ui, |ui| toolbar::tab_bar(app, ui));

    // ---- Sidebars ---------------------------------------------------------
    egui::Panel::left("left_bar")
        .resizable(true)
        .default_size(332.0)
        .min_size(250.0)
        .max_size(470.0)
        .frame(egui::Frame::new().fill(t::BG_UI).inner_margin(egui::Margin::ZERO))
        .show(ui, |ui| left_bar(app, ui));

    egui::Panel::right("right_bar")
        .resizable(true)
        .default_size(314.0)
        .min_size(270.0)
        .max_size(460.0)
        .frame(egui::Frame::new().fill(t::BG_UI).inner_margin(egui::Margin::ZERO))
        .show(ui, |ui| right_bar(app, ui, &ctx));

    // ---- Center column: toolbar, viewport (+ timeline), status bar --------
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(t::BG_UI).inner_margin(egui::Margin::ZERO))
        .show(ui, |ui| center_column(app, ui, &ctx));

    dialogs::show(app, &ctx);
    app.handle_screenshot(&ctx);
    app.update_title(&ctx);
}

fn left_bar(app: &mut RustbenchApp, ui: &mut Ui) {
    match app.mode {
        EditorMode::Edit => {
            let mut frac = app.ui.left_split;
            vsplit(ui, "left_edit_split", &mut frac, 170.0, 130.0, app, |app, ui| texture_editor::uv_panel(app, ui), |app, ui| {
                texture_editor::textures_panel(app, ui)
            });
            app.ui.left_split = frac;
        }
        EditorMode::Paint => {
            let mut frac = (app.ui.left_split + 0.10).clamp(0.35, 0.72);
            vsplit(ui, "left_paint_split", &mut frac, 220.0, 130.0, app, |app, ui| texture_editor::paint_panel(app, ui), |app, ui| {
                texture_editor::textures_panel(app, ui)
            });
            app.ui.left_split = (frac - 0.10).clamp(0.30, 0.62);
        }
        EditorMode::Animate => {
            let mut frac = app.ui.left_split.max(0.45);
            vsplit(ui, "left_anim_split", &mut frac, 180.0, 150.0, app, |app, ui| animations::animations_panel(app, ui), |app, ui| {
                animations::keyframe_placeholder_panel(app, ui)
            });
            app.ui.left_split = frac;
        }
    }
}

fn right_bar(app: &mut RustbenchApp, ui: &mut Ui, ctx: &egui::Context) {
    let mut frac = app.ui.right_split;
    vsplit(
        ui,
        "right_split",
        &mut frac,
        190.0,
        180.0,
        app,
        |app, ui| match app.mode {
            EditorMode::Animate => animations::bone_panel(app, ui),
            _ => properties::show(app, ui, ctx),
        },
        |app, ui| outliner::show(app, ui, ctx),
    );
    app.ui.right_split = frac;
}

fn center_column(app: &mut RustbenchApp, ui: &mut Ui, ctx: &egui::Context) {
    // Toolbar (40px) styled like #main_toolbar.
    egui::Panel::top("mode_toolbar")
        .exact_size(40.0)
        .frame(egui::Frame::new().fill(t::BG_UI).inner_margin(egui::Margin::symmetric(6, 5)))
        .show(ui, |ui| toolbar::mode_toolbar(app, ui));
    // Status bar (26px).
    egui::Panel::bottom("status_bar")
        .exact_size(26.0)
        .frame(egui::Frame::new().fill(t::BG_UI).inner_margin(egui::Margin::ZERO))
        .show(ui, |ui| status_bar(app, ui));

    if app.mode == EditorMode::Animate {
        // Timeline dock at the bottom of the center column (~270px at 900px height).
        let timeline_h = 250.0_f32.min((ui.available_height() * 0.36).max(170.0));
        egui::Panel::bottom("timeline_dock")
            .exact_size(timeline_h)
            .frame(egui::Frame::new().fill(t::BG_UI).inner_margin(egui::Margin::ZERO))
            .show(ui, |ui| animations::timeline_panel(app, ui, ctx));
    }

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(t::BG_DARK).inner_margin(egui::Margin::ZERO))
        .show(ui, |ui| viewport::show(app, ui, ctx));
}

// ---------------------------------------------------------------------------
// Status bar
// ---------------------------------------------------------------------------

fn status_bar(app: &mut RustbenchApp, ui: &mut Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, CornerRadius::ZERO, t::BG_UI);
    let cy = rect.center().y;

    // Left: back chevron, project icon, project name.
    let mut x = rect.left() + 6.0;
    p.text(Pos2::new(x + 6.0, cy), Align2::CENTER_CENTER, t::mi::CHEVRON_LEFT, FontId::new(18.0, t::material()), t::TEXT);
    x += 20.0;
    p.text(Pos2::new(x + 8.0, cy), Align2::CENTER_CENTER, t::fa::CUBE, FontId::new(14.0, t::fa()), t::TEXT_LIGHT);
    x += 24.0;
    let name = format!("{}{}", app.project.name, if app.dirty { " *" } else { "" });
    p.text(Pos2::new(x, cy), Align2::LEFT_CENTER, &name, FontId::proportional(12.5), t::TEXT);

    // Center: mode-specific modifier hints drawn as key chips.
    let hints: &[(&str, &str)] = match app.mode {
        EditorMode::Edit => &[("Drag", "Gizmo move / resize / rotate"), ("Alt", "Resize both sides"), ("Ctrl", "Select multiple")],
        EditorMode::Paint => &[("Drag", "Paint on model"), ("Shift", "Draw line"), ("Alt", "Color Picker")],
        EditorMode::Animate => &[("Space", "Play / Pause"), ("K", "Add keyframe"), ("F", "Focus")],
    };
    let mut hx = rect.center().x - 190.0;
    for (key, label) in hints {
        let kg = p.layout_no_wrap((*key).to_owned(), FontId::proportional(11.0), t::TEXT);
        let chip = Rect::from_min_size(Pos2::new(hx, cy - 8.0), Vec2::new(kg.size().x + 12.0, 16.0));
        p.rect_filled(chip, CornerRadius::same(4), t::BG_BUTTON);
        p.text(chip.center(), Align2::CENTER_CENTER, *key, FontId::proportional(11.0), t::TEXT);
        hx = chip.right() + 5.0;
        let lg = p.layout_no_wrap((*label).to_owned(), FontId::proportional(11.5), t::TEXT_SUBTLE);
        let lw = lg.size().x;
        p.galley(Pos2::new(hx, cy - lg.size().y * 0.5), lg, t::TEXT_SUBTLE);
        hx += lw + 18.0;
    }

    // Right: FPS + chevron.
    let mut rx = rect.right() - 8.0;
    p.text(Pos2::new(rx - 4.0, cy), Align2::CENTER_CENTER, t::mi::CHEVRON_RIGHT, FontId::new(18.0, t::material()), t::TEXT_SUBTLE);
    rx -= 24.0;
    if app.show_fps {
        let fps = app.fps.fps;
        let text = format!("{fps:.0} FPS");
        let fg = if fps < 1.0 { t::TEXT_SUBTLE } else if fps >= 55.0 { t::TEXT } else if fps >= 30.0 { t::WARN } else { t::ERROR };
        p.text(Pos2::new(rx, cy), Align2::RIGHT_CENTER, text, FontId::proportional(12.5), fg);
        if app.mode == EditorMode::Paint {
            rx -= 64.0;
            p.text(Pos2::new(rx, cy), Align2::RIGHT_CENTER, format!("{:.0}%", app.ui.tex_alpha * 100.0), FontId::proportional(12.0), t::TEXT);
        }
    }
}

// ---------------------------------------------------------------------------
// Vertical split helper (two stacked panels with a draggable 4px splitter)
// ---------------------------------------------------------------------------

fn vsplit<S>(
    ui: &mut Ui,
    id_source: &str,
    frac: &mut f32,
    min_top: f32,
    min_bottom: f32,
    state: &mut S,
    top: impl FnOnce(&mut S, &mut Ui),
    bottom: impl FnOnce(&mut S, &mut Ui),
) {
    let full = ui.available_rect_before_wrap();
    if full.width() <= 1.0 || full.height() <= 1.0 {
        return;
    }
    let handle = 4.0;
    let usable = (full.height() - handle).max(1.0);
    let max_top = (usable - min_bottom).max(min_top.min(usable));
    let top_h = (usable * *frac).clamp(min_top.min(max_top), max_top);
    let top_rect = Rect::from_min_size(full.min, Vec2::new(full.width(), top_h));
    let handle_rect = Rect::from_min_size(Pos2::new(full.left(), top_rect.bottom()), Vec2::new(full.width(), handle));
    let bottom_rect = Rect::from_min_max(Pos2::new(full.left(), handle_rect.bottom()), full.max);

    {
        let mut top_ui = ui.new_child(UiBuilder::new().max_rect(top_rect).layout(Layout::top_down(Align::Min)));
        top_ui.set_clip_rect(top_rect.intersect(ui.clip_rect()));
        top(state, &mut top_ui);
    }

    let resp = ui.interact(handle_rect, ui.scope_id().with(id_source), Sense::drag());
    if resp.dragged() {
        let new_h = (top_h + resp.drag_delta().y).clamp(min_top.min(max_top), max_top);
        *frac = (new_h / usable).clamp(0.0, 1.0);
    }
    let drag_or_hover = resp.hovered() || resp.dragged();
    if drag_or_hover {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        ui.painter().rect_filled(handle_rect, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(62, 144, 255, 90));
    }

    {
        let mut bottom_ui = ui.new_child(UiBuilder::new().max_rect(bottom_rect).layout(Layout::top_down(Align::Min)));
        bottom_ui.set_clip_rect(bottom_rect.intersect(ui.clip_rect()));
        bottom(state, &mut bottom_ui);
    }

    ui.allocate_rect(full, Sense::hover());
}
