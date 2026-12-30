//! Modal-ish dialogs: About, New project, load warnings, error reporter.

use eframe::egui::{self, RichText};

use crate::app::RustbenchApp;
use crate::ui::theme;

pub fn show(app: &mut RustbenchApp, ctx: &egui::Context) {
    about(app, ctx);
    new_project(app, ctx);
    warnings(app, ctx);
    error(app, ctx);
}

fn about(app: &mut RustbenchApp, ctx: &egui::Context) {
    if !app.ui.show_about {
        return;
    }
    let mut open = true;
    egui::Window::new("About Rustbench")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(360.0);
            ui.label(RichText::new("Rustbench").strong().size(20.0).color(theme::ACCENT));
            ui.label(RichText::new("Native Rust rebuild of Blockbench with full CPM plugin support.").color(theme::TEXT_DIM));
            ui.add_space(8.0);
            ui.label("Editor:");
            for line in [
                "Outliner with hierarchy, visibility, rename and context menu",
                "3D viewport rendered with wgpu (offscreen target sampled by egui)",
                "Blockbench-exact cube geometry, box UV and per-face UV rotation",
                "CPM properties: glow, recolor, extrude, hidden, copy transform, storeID",
                "CPM animation preview with timeline and playback controls",
                "Texture / UV editor with pixel painting and UV overlay",
                "Undo / redo history, .cpmproject and .bbmodel import/export",
            ] {
                ui.label(format!("  - {line}"));
            }
            ui.add_space(8.0);
            ui.label(RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION"))).color(theme::TEXT_DIM).size(11.0));
        });
    app.ui.show_about = open;
}

fn new_project(app: &mut RustbenchApp, ctx: &egui::Context) {
    if !app.ui.show_new_dialog {
        return;
    }
    let mut open = true;
    let mut create = false;
    egui::Window::new("New CPM project")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(320.0);
            ui.label("Creates a fresh project with the vanilla six-part player rig.");
            ui.add_space(6.0);
            egui::Grid::new("new_proj_grid").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                ui.label(RichText::new("Texture resolution").color(theme::TEXT_DIM));
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut app.ui.new_resolution[0]).range(16..=1024).prefix("W "));
                    ui.add(egui::DragValue::new(&mut app.ui.new_resolution[1]).range(16..=1024).prefix("H "));
                });
                ui.end_row();
                ui.label(RichText::new("Skin type").color(theme::TEXT_DIM));
                egui::ComboBox::from_id_salt("new_skin_type").selected_text(if app.ui.new_skin_type.eq_ignore_ascii_case("slim") { "Slim (Alex)" } else { "Classic (Steve)" }).width(160.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut app.ui.new_skin_type, "default".to_string(), "Classic (Steve)");
                    ui.selectable_value(&mut app.ui.new_skin_type, "slim".to_string(), "Slim (Alex)");
                });
                ui.end_row();
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Create project").clicked() {
                    create = true;
                }
                if ui.button("Cancel").clicked() {
                    app.ui.show_new_dialog = false;
                }
            });
        });
    if create {
        let [w, h] = app.ui.new_resolution;
        let skin = app.ui.new_skin_type.clone();
        app.create_cpm_project(w, h, &skin);
        app.ui.show_new_dialog = false;
    } else if !open {
        app.ui.show_new_dialog = false;
    }
}

fn warnings(app: &mut RustbenchApp, ctx: &egui::Context) {
    if !app.ui.show_warnings {
        return;
    }
    let mut open = true;
    egui::Window::new("Import notes")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_size([460.0, 260.0])
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label(RichText::new(format!("{} note(s) while loading the project:", app.ui.warnings.len())).color(theme::WARN));
            ui.separator();
            egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                for w in &app.ui.warnings {
                    ui.label(w);
                }
            });
            ui.add_space(6.0);
            if ui.button("Dismiss").clicked() {
                app.ui.show_warnings = false;
            }
        });
    if !open {
        app.ui.show_warnings = false;
    }
}

fn error(app: &mut RustbenchApp, ctx: &egui::Context) {
    let Some(msg) = app.ui.error.clone() else { return };
    let mut open = true;
    let mut dismiss = false;
    egui::Window::new("Error")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_max_width(520.0);
            ui.label(RichText::new(msg).color(theme::ERROR));
            ui.add_space(8.0);
            if ui.button("OK").clicked() {
                dismiss = true;
            }
        });
    if dismiss || !open {
        app.ui.error = None;
    }
}
