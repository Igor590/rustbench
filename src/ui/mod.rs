//! egui user interface: panels, dialogs, theme.

pub mod animations;
pub mod dialogs;
pub mod outliner;
pub mod properties;
pub mod texture_editor;
pub mod theme;
pub mod toolbar;
pub mod viewport;

use eframe::egui;

use crate::app::RustbenchApp;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RightTab {
    Element,
    Project,
    Textures,
    Animations,
}

fn panel_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(theme::BG_PANEL)
        .inner_margin(egui::Margin::symmetric(8, 4))
}

/// Draws the whole editor inside the root `ui` provided by eframe.
pub fn show(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    app.fps.tick();
    app.frame_count = app.frame_count.wrapping_add(1);
    let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);

    // Undo coalescing: keep a snapshot of the project taken when the current
    // pointer/keyboard interaction started; `commit_change` turns it into an
    // undo step the first time a property actually changes.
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
    // Continuous repaint keeps the 3D viewport live and the FPS meter honest.
    ctx.request_repaint();
    toolbar::handle_shortcuts(app, &ctx);

    egui::Panel::top("top_bar")
        .frame(panel_frame())
        .show(ui, |ui| toolbar::top_bar(app, ui));
    egui::Panel::bottom("uv_panel")
        .resizable(true)
        .default_size(282.0)
        .min_size(170.0)
        .max_size(620.0)
        .frame(panel_frame())
        .show(ui, |ui| texture_editor::show(app, ui, &ctx));
    egui::Panel::left("outliner_panel")
        .resizable(true)
        .default_size(256.0)
        .min_size(190.0)
        .max_size(460.0)
        .frame(panel_frame())
        .show(ui, |ui| outliner::show(app, ui, &ctx));
    egui::Panel::right("properties_panel")
        .resizable(true)
        .default_size(316.0)
        .min_size(250.0)
        .max_size(520.0)
        .frame(panel_frame())
        .show(ui, |ui| properties::show(app, ui, &ctx));
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ui, |ui| viewport::show(app, ui, &ctx));

    dialogs::show(app, &ctx);
    app.handle_screenshot(&ctx);
}
