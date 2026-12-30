//! Menu bar, toolbar and keyboard shortcuts.

use eframe::egui::{self, Button, RichText};

use crate::app::RustbenchApp;
use crate::ui::RightTab;
use crate::ui::theme;

pub fn handle_shortcuts(app: &mut RustbenchApp, ctx: &egui::Context) {
    let typing = ctx.egui_wants_keyboard_input();
    let (undo, redo_shift, redo_y, save, save_as, open, new, dup, del, focus, play, escape) = ctx.input_mut(|i| {
        let cmd = egui::Modifiers::COMMAND;
        let shift_cmd = egui::Modifiers { shift: true, ..egui::Modifiers::COMMAND };
        let none = egui::Modifiers::NONE;
        let edit_ok = !typing;
        (
            edit_ok && i.consume_key(cmd, egui::Key::Z),
            edit_ok && i.consume_key(shift_cmd, egui::Key::Z),
            edit_ok && i.consume_key(cmd, egui::Key::Y),
            i.consume_key(cmd, egui::Key::S) && !i.modifiers.shift,
            i.consume_key(shift_cmd, egui::Key::S),
            i.consume_key(cmd, egui::Key::O),
            i.consume_key(cmd, egui::Key::N),
            edit_ok && i.consume_key(cmd, egui::Key::D),
            edit_ok && i.consume_key(none, egui::Key::Delete),
            edit_ok && i.consume_key(none, egui::Key::F),
            edit_ok && i.consume_key(none, egui::Key::Space),
            edit_ok && i.consume_key(none, egui::Key::Escape),
        )
    });
    if save_as || save {
        if save_as {
            app.save_as_dialog();
        } else {
            app.save();
        }
    }
    if open {
        app.open_dialog();
    }
    if new {
        app.ui.show_new_dialog = true;
    }
    if undo {
        app.undo();
    }
    if redo_shift || redo_y {
        app.redo();
    }
    if dup {
        app.duplicate_selected();
    }
    if del {
        app.delete_selected();
    }
    if focus {
        if let Some(center) = app.selection_world_center() {
            app.camera.target = center;
            app.bump_scene();
        } else {
            app.reset_camera();
        }
    }
    if play && app.anim.selected.is_some() {
        app.anim.playing = !app.anim.playing;
    }
    if escape {
        app.ui.rename = None;
        app.selection = None;
    }
}

pub fn top_bar(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    egui::MenuBar::new().ui(ui, |ui| {
        ui.menu_button("File", |ui| {
            if ui.add(Button::new("New CPM project").shortcut_text("Ctrl+N")).clicked() {
                app.ui.new_resolution = [app.project.texture_width.clamp(16, 1024), app.project.texture_height.clamp(16, 1024)];
                app.ui.new_skin_type = app.project.cpm.skin_type.clone();
                app.ui.show_new_dialog = true;
                ui.close();
            }
            if ui.button("New free project").clicked() {
                app.create_free_project();
                ui.close();
            }
            ui.separator();
            if ui.add(Button::new("Open...").shortcut_text("Ctrl+O")).clicked() {
                app.open_dialog();
                ui.close();
            }
            if ui.add(Button::new("Save").shortcut_text("Ctrl+S")).clicked() {
                app.save();
                ui.close();
            }
            if ui.add(Button::new("Save as...").shortcut_text("Ctrl+Shift+S")).clicked() {
                app.save_as_dialog();
                ui.close();
            }
            ui.separator();
            if ui.button("Export as CPM (.cpmproject)...").clicked() {
                app.export_as_dialog("cpmproject");
                ui.close();
            }
            if ui.button("Export as bbmodel (.bbmodel)...").clicked() {
                app.export_as_dialog("bbmodel");
                ui.close();
            }
            ui.separator();
            if ui.button("Quit").clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
        ui.menu_button("Edit", |ui| {
            let can_undo = !app.undo_stack.is_empty();
            let can_redo = !app.redo_stack.is_empty();
            if ui.add_enabled(can_undo, Button::new("Undo").shortcut_text("Ctrl+Z")).clicked() {
                app.undo();
                ui.close();
            }
            if ui.add_enabled(can_redo, Button::new("Redo").shortcut_text("Ctrl+Shift+Z")).clicked() {
                app.redo();
                ui.close();
            }
            ui.separator();
            if ui.add(Button::new("Add cube").shortcut_text("+")).clicked() {
                app.add_cube();
                ui.close();
            }
            if ui.button("Add group").clicked() {
                app.add_group();
                ui.close();
            }
            if ui.add_enabled(app.selection.is_some(), Button::new("Duplicate").shortcut_text("Ctrl+D")).clicked() {
                app.duplicate_selected();
                ui.close();
            }
            if ui.add_enabled(app.selection.is_some(), Button::new("Delete").shortcut_text("Del")).clicked() {
                app.delete_selected();
                ui.close();
            }
            ui.separator();
            if ui.add_enabled(app.selection.is_some(), Button::new("Move up")).clicked() {
                app.move_selected(-1);
                ui.close();
            }
            if ui.add_enabled(app.selection.is_some(), Button::new("Move down")).clicked() {
                app.move_selected(1);
                ui.close();
            }
        });
        ui.menu_button("View", |ui| {
            if ui.button("Front").clicked() {
                app.set_view(0.0, 0.0);
                ui.close();
            }
            if ui.button("Back").clicked() {
                app.set_view(180.0, 0.0);
                ui.close();
            }
            if ui.button("Left").clicked() {
                app.set_view(-90.0, 0.0);
                ui.close();
            }
            if ui.button("Right").clicked() {
                app.set_view(90.0, 0.0);
                ui.close();
            }
            if ui.button("Top").clicked() {
                app.set_view(0.0, 89.0);
                ui.close();
            }
            if ui.button("Perspective").clicked() {
                app.reset_camera();
                ui.close();
            }
            ui.separator();
            if ui.checkbox(&mut app.show_grid, "Ground grid").changed() {
                app.bump_scene();
            }
        });
        ui.menu_button("CPM", |ui| {
            ui.menu_button("Skin type", |ui| {
                for (id, label) in [("default", "Classic (Steve)"), ("slim", "Slim (Alex)")] {
                    let selected = app.project.cpm.skin_type.eq_ignore_ascii_case(id);
                    if ui.radio(selected, label).clicked() {
                        app.set_skin_type(id);
                        ui.close();
                    }
                }
            });
            if ui.button("Project settings...").clicked() {
                app.ui.right_tab = RightTab::Project;
                ui.close();
            }
            if ui.button("Animations...").clicked() {
                app.ui.right_tab = RightTab::Animations;
                ui.close();
            }
            ui.separator();
            if ui.button("Reset vanilla rig").clicked() {
                app.reset_to_vanilla_rig();
                ui.close();
            }
        });
        ui.menu_button("Help", |ui| {
            if ui.button("About Rustbench").clicked() {
                app.ui.show_about = true;
                ui.close();
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let fps = app.fps.fps;
            let color = if fps >= 55.0 {
                theme::OK
            } else if fps >= 30.0 {
                theme::WARN
            } else {
                theme::ERROR
            };
            ui.label(RichText::new(format!("{fps:.0} FPS")).color(color).monospace().size(11.5));
        });
    });

    ui.separator();

    ui.horizontal_wrapped(|ui| {
        if ui.button("New").on_hover_text("New CPM project (Ctrl+N)").clicked() {
            app.ui.show_new_dialog = true;
        }
        if ui.button("Open").on_hover_text("Open .cpmproject or .bbmodel (Ctrl+O)").clicked() {
            app.open_dialog();
        }
        if ui.button("Save").on_hover_text("Save project (Ctrl+S)").clicked() {
            app.save();
        }
        ui.separator();
        if ui.add_enabled(!app.undo_stack.is_empty(), Button::new("Undo")).on_hover_text("Undo (Ctrl+Z)").clicked() {
            app.undo();
        }
        if ui.add_enabled(!app.redo_stack.is_empty(), Button::new("Redo")).on_hover_text("Redo (Ctrl+Shift+Z)").clicked() {
            app.redo();
        }
        ui.separator();
        if ui.button("+ Cube").on_hover_text("Add a cube inside the selected group").clicked() {
            app.add_cube();
        }
        if ui.button("+ Group").on_hover_text("Add a group").clicked() {
            app.add_group();
        }
        if ui.add_enabled(app.selection.is_some(), Button::new("Duplicate")).on_hover_text("Duplicate selection (Ctrl+D)").clicked() {
            app.duplicate_selected();
        }
        if ui.add_enabled(app.selection.is_some(), Button::new("Delete")).on_hover_text("Delete selection (Del)").clicked() {
            app.delete_selected();
        }
        ui.separator();
        for (label, yaw, pitch) in [("Front", 0.0, 0.0), ("Back", 180.0, 0.0), ("Left", -90.0, 0.0), ("Right", 90.0, 0.0), ("Top", 0.0, 89.0)] {
            if ui.button(label).clicked() {
                app.set_view(yaw, pitch);
            }
        }
        if ui.button("Reset view").on_hover_text("Reset camera (F focuses selection)").clicked() {
            app.reset_camera();
        }
        if ui.selectable_label(app.show_grid, "Grid").clicked() {
            app.show_grid = !app.show_grid;
            app.bump_scene();
        }
        ui.separator();
        ui.label(RichText::new(format!("{} cubes / {} groups", app.project.cubes.len(), app.project.groups.len())).color(theme::TEXT_DIM).size(11.5));
    });
}
