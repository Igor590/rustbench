//! Menu bar, project tab bar, mode selector, per-mode toolbar and shortcuts.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};

use crate::app::{
    EditorMode, EditTool, PaintTool, RustbenchApp, node_id,
};
use crate::model::Node;
use crate::ui::{RightTab, theme as t};
use crate::update::UpdatePhase;

// ---------------------------------------------------------------------------
// Keyboard shortcuts
// ---------------------------------------------------------------------------

pub fn handle_shortcuts(app: &mut RustbenchApp, ctx: &egui::Context) {
    let typing = ctx.egui_wants_keyboard_input();
    let (undo, redo_shift, redo_y, save, save_as, open, new, dup, del, focus, play, escape, copy, cut, paste, select_all, find, rename, plus, k_key, mode1, mode2, mode3) =
        ctx.input_mut(|i| {
            let cmd = egui::Modifiers::COMMAND;
            let shift_cmd = egui::Modifiers { shift: true, ..egui::Modifiers::COMMAND };
            let none = egui::Modifiers::NONE;
            let edit_ok = !typing;
            let plain = edit_ok && i.modifiers == none;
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
                edit_ok && i.consume_key(cmd, egui::Key::C),
                edit_ok && i.consume_key(cmd, egui::Key::X),
                edit_ok && i.consume_key(cmd, egui::Key::V),
                edit_ok && i.consume_key(cmd, egui::Key::A),
                edit_ok && i.consume_key(cmd, egui::Key::F),
                edit_ok && i.consume_key(none, egui::Key::F2),
                plain && (i.consume_key(none, egui::Key::Plus) || i.consume_key(none, egui::Key::Equals)),
                plain && i.consume_key(none, egui::Key::K),
                plain && i.consume_key(none, egui::Key::Num1),
                plain && i.consume_key(none, egui::Key::Num2),
                plain && i.consume_key(none, egui::Key::Num3),
            )
        });

    if save_as {
        app.save_as_dialog();
    } else if save {
        app.save();
    }
    if open {
        app.open_dialog();
    }
    if new {
        app.ui.new_resolution = [app.project.texture_width.clamp(16, 2048), app.project.texture_height.clamp(16, 2048)];
        app.ui.show_new_dialog = true;
    }
    if undo {
        app.undo();
    }
    if redo_shift || redo_y {
        app.redo();
    }
    if copy {
        app.copy_selected();
    }
    if cut {
        app.cut_selected();
    }
    if paste {
        app.paste_clipboard();
    }
    if select_all {
        app.select_all();
    }
    if dup {
        app.duplicate_selected();
    }
    if del {
        app.delete_selected();
    }
    if find {
        app.ui.show_find = true;
    }
    if rename {
        app.begin_rename_selected();
    }
    if plus {
        app.add_cube();
    }
    if focus {
        if let Some(center) = app.selection_world_center() {
            app.camera.target = center;
            app.bump_scene();
        } else {
            app.reset_camera();
        }
    }
    if play {
        match app.mode {
            EditorMode::Animate => {
                if app.anim.selected.is_none() && !app.project.cpm.animations.is_empty() {
                    app.select_animation(Some(0));
                }
                if app.anim.selected.is_some() {
                    app.anim.playing = !app.anim.playing;
                }
            }
            EditorMode::Paint => {
                // Space is reserved for panning-like shortcuts in paint mode; ignore.
            }
            EditorMode::Edit => {
                if app.anim.selected.is_some() {
                    app.anim.playing = !app.anim.playing;
                }
            }
        }
    }
    if k_key && app.mode == EditorMode::Animate {
        app.anim_add_keyframe(None);
    }
    if mode1 {
        app.set_mode(EditorMode::Edit);
    }
    if mode2 {
        app.set_mode(EditorMode::Paint);
    }
    if mode3 {
        app.set_mode(EditorMode::Animate);
    }
    if escape {
        app.ui.rename = None;
        app.ui.show_find = false;
        app.ui.show_settings = false;
        app.ui.show_about = false;
        app.ui.show_close_confirm = false;
        if app.mode != EditorMode::Paint {
            app.unselect_all();
        }
    }
}

// ---------------------------------------------------------------------------
// Menu helpers
// ---------------------------------------------------------------------------

fn mi(ui: &mut egui::Ui, label: &str, shortcut: &str, enabled: bool) -> bool {
    let resp = t::menu_item(ui, label, shortcut, enabled);
    if enabled && resp.clicked() {
        ui.close();
        true
    } else {
        false
    }
}

fn sep(ui: &mut egui::Ui) {
    ui.add_space(3.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(150.0), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, Color32::from_white_alpha(18));
    ui.add_space(3.0);
}

fn submenu(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.menu_button(RichText::new(label).size(13.0).color(t::TEXT), add);
}

// ---------------------------------------------------------------------------
// Top menu bar
// ---------------------------------------------------------------------------

pub fn menu_bar(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    let mut vis = ui.visuals().clone();
    vis.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    vis.widgets.inactive.bg_fill = Color32::TRANSPARENT;
    vis.widgets.inactive.fg_stroke = Stroke::new(1.0, t::TEXT_LIGHT);
    vis.widgets.hovered.weak_bg_fill = t::BG_ELEVATED;
    vis.widgets.hovered.bg_fill = t::BG_ELEVATED;
    vis.widgets.hovered.bg_stroke = Stroke::NONE;
    vis.widgets.hovered.fg_stroke = Stroke::new(1.0, t::TEXT_LIGHT);
    vis.widgets.open.weak_bg_fill = t::BG_ELEVATED;
    vis.widgets.open.bg_fill = t::BG_ELEVATED;
    vis.widgets.open.bg_stroke = Stroke::NONE;
    vis.widgets.open.fg_stroke = Stroke::new(1.0, t::TEXT_LIGHT);
    ui.scope(|ui| {
        *ui.visuals_mut() = vis;
        ui.spacing_mut().button_padding = Vec2::new(9.0, 4.0);
        ui.spacing_mut().item_spacing = Vec2::new(1.0, 2.0);
        ui.horizontal_centered(|ui| {
            // Logo block (Blockbench has its white logo + wordmark here).
            let (logo_rect, _) = ui.allocate_exact_size(Vec2::new(104.0, 28.0), Sense::hover());
            let p = ui.painter();
            p.text(
                Pos2::new(logo_rect.left() + 14.0, logo_rect.center().y),
                Align2::CENTER_CENTER,
                t::fa::CUBES,
                FontId::new(19.0, t::fa()),
                t::TEXT_LIGHT,
            );
            p.text(
                Pos2::new(logo_rect.left() + 31.0, logo_rect.center().y - 0.5),
                Align2::LEFT_CENTER,
                "Rustbench",
                FontId::new(16.5, t::semibold()),
                t::TEXT_LIGHT,
            );
            ui.add_space(4.0);

            let menu_label = |s: &str| RichText::new(s).size(13.5).color(t::TEXT_LIGHT);
            ui.menu_button(menu_label("File"), |ui| file_menu(ui, app));
            ui.menu_button(menu_label("Edit"), |ui| edit_menu(ui, app));
            match app.mode {
                EditorMode::Edit => {
                    ui.menu_button(menu_label("Transform"), |ui| transform_menu(ui, app));
                    ui.menu_button(menu_label("UV"), |ui| uv_menu(ui, app));
                }
                EditorMode::Paint => {
                    ui.menu_button(menu_label("Image"), |ui| image_menu(ui, app));
                    ui.menu_button(menu_label("Paint"), |ui| paint_menu(ui, app));
                    ui.menu_button(menu_label("UV"), |ui| uv_menu(ui, app));
                }
                EditorMode::Animate => {
                    ui.menu_button(menu_label("Animation"), |ui| animation_menu(ui, app));
                    ui.menu_button(menu_label("Keyframe"), |ui| keyframe_menu(ui, app));
                    ui.menu_button(menu_label("Timeline"), |ui| timeline_menu(ui, app));
                }
            }
            ui.menu_button(menu_label("Tools"), |ui| tools_menu(ui, app));
            ui.menu_button(menu_label("View"), |ui| view_menu(ui, app));
            ui.menu_button(menu_label("Help"), |ui| help_menu(ui, app));
            ui.menu_button(menu_label("CPM"), |ui| cpm_menu(ui, app));
        });
    });
}

fn file_menu(ui: &mut egui::Ui, app: &mut RustbenchApp) {
    if mi(ui, "New CPM Project...", "Ctrl+N", true) {
        app.ui.new_resolution = [app.project.texture_width.clamp(16, 2048), app.project.texture_height.clamp(16, 2048)];
        app.ui.new_skin_type = app.project.cpm.skin_type.clone();
        app.ui.show_new_dialog = true;
    }
    if mi(ui, "New Free Project", "", true) {
        app.create_free_project();
    }
    sep(ui);
    if mi(ui, "Open...", "Ctrl+O", true) {
        app.open_dialog();
    }
    if mi(ui, "Save", "Ctrl+S", true) {
        app.save();
    }
    if mi(ui, "Save As...", "Ctrl+Shift+S", true) {
        app.save_as_dialog();
    }
    sep(ui);
    submenu(ui, "Import", |ui| {
        if mi(ui, "Open CPM Project (.cpmproject)...", "", true) {
            app.open_dialog();
        }
        if mi(ui, "Open Blockbench Model (.bbmodel)...", "", true) {
            app.open_dialog();
        }
        sep(ui);
        let _ = t::menu_item(ui, "Java Block/Item Model", "", false);
        let _ = t::menu_item(ui, "Bedrock Geometry", "", false);
    });
    submenu(ui, "Export", |ui| {
        if mi(ui, "Export CPM Project (.cpmproject)...", "", true) {
            app.export_as_dialog("cpmproject");
        }
        if mi(ui, "Export Blockbench Model (.bbmodel)...", "", true) {
            app.export_as_dialog("bbmodel");
        }
        sep(ui);
        for fmt in crate::io::export::ExportFormat::ALL {
            let label = format!("Export {} (.{})...", fmt.label(), fmt.extension());
            if mi(ui, &label, "", true) {
                app.export_format_dialog(fmt);
            }
        }
        sep(ui);
        if mi(ui, "Save Texture as PNG...", "", true) {
            save_texture_dialog(app);
        }
    });
    sep(ui);
    submenu(ui, "Preferences", |ui| {
        if mi(ui, "Settings...", "", true) {
            app.ui.show_settings = true;
        }
        let _ = t::menu_item(ui, "Keybindings", "", false);
        let _ = t::menu_item(ui, "Theme", "", false);
    });
    sep(ui);
    if mi(ui, "Close Project", "", true) {
        app.ui.show_close_confirm = true;
    }
    if mi(ui, "Quit", "", true) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

fn save_texture_dialog(app: &mut RustbenchApp) {
    if app.selected_texture_index().is_none() {
        app.toast("No texture to save");
        return;
    }
    let default_name = app
        .selected_texture_index()
        .and_then(|i| app.project.textures.get(i))
        .map(|t| format!("{}.png", t.name))
        .unwrap_or_else(|| "texture.png".to_string());
    if let Some(path) = rfd::FileDialog::new().set_file_name(&default_name).add_filter("PNG image", &["png"]).save_file() {
        let path = if path.extension().is_none() { path.with_extension("png") } else { path };
        app.save_texture_png(&path);
    }
}

fn edit_menu(ui: &mut egui::Ui, app: &mut RustbenchApp) {
    let can_undo = !app.undo_stack.is_empty();
    let can_redo = !app.redo_stack.is_empty();
    if mi(ui, "Undo", "Ctrl+Z", can_undo) {
        app.undo();
    }
    if mi(ui, "Redo", "Ctrl+Shift+Z", can_redo) {
        app.redo();
    }
    sep(ui);
    if mi(ui, "Copy", "Ctrl+C", app.selection.is_some()) {
        app.copy_selected();
    }
    if mi(ui, "Cut", "Ctrl+X", app.selection.is_some()) {
        app.cut_selected();
    }
    if mi(ui, "Paste", "Ctrl+V", app.clipboard.is_some()) {
        app.paste_clipboard();
    }
    sep(ui);
    if mi(ui, "Add Cube", "+", true) {
        app.add_cube();
    }
    if mi(ui, "Add Group", "", true) {
        app.add_group();
    }
    if mi(ui, "Duplicate", "Ctrl+D", app.selection.is_some()) {
        app.duplicate_selected();
    }
    if mi(ui, "Rename", "F2", app.selection.is_some()) {
        app.begin_rename_selected();
    }
    if mi(ui, "Delete", "Del", app.selection.is_some()) {
        app.delete_selected();
    }
    if mi(ui, "Find and Replace...", "Ctrl+F", true) {
        app.ui.show_find = true;
    }
    if mi(ui, "Unlock Everything", "", !app.ui.locked.is_empty()) {
        app.unlock_everything();
    }
    sep(ui);
    submenu(ui, "Selection", |ui| {
        if mi(ui, "Select All", "Ctrl+A", true) {
            app.select_all();
        }
        if mi(ui, "Unselect All", "", true) {
            app.unselect_all();
        }
        if mi(ui, "Invert Selection", "", true) {
            app.invert_selection();
        }
    });
    sep(ui);
    submenu(ui, "Editing Mode", |ui| {
        for mode in [EditorMode::Edit, EditorMode::Paint, EditorMode::Animate] {
            if mi(ui, mode.label(), mode_shortcut(mode), true) {
                app.set_mode(mode);
            }
        }
    });
}

fn mode_shortcut(mode: EditorMode) -> &'static str {
    match mode {
        EditorMode::Edit => "1",
        EditorMode::Paint => "2",
        EditorMode::Animate => "3",
    }
}

fn transform_menu(ui: &mut egui::Ui, app: &mut RustbenchApp) {
    let any = app.selection.is_some();
    submenu(ui, "Rotate", |ui| {
        for (label, axis, angle) in [
            ("Rotate X Clockwise (90 deg)", 0, 90.0),
            ("Rotate X Counter-Clockwise (90 deg)", 0, -90.0),
            ("Rotate Y Clockwise (90 deg)", 1, 90.0),
            ("Rotate Y Counter-Clockwise (90 deg)", 1, -90.0),
            ("Rotate Z Clockwise (90 deg)", 2, 90.0),
            ("Rotate Z Counter-Clockwise (90 deg)", 2, -90.0),
        ] {
            if mi(ui, label, "", any) {
                app.rotate_selected(axis, angle);
            }
        }
    });
    submenu(ui, "Flip", |ui| {
        for (label, axis, in_place) in [
            ("Flip X (around origin)", 0, false),
            ("Flip Y (around origin)", 1, false),
            ("Flip Z (around origin)", 2, false),
            ("Flip X In Place", 0, true),
            ("Flip Y In Place", 1, true),
            ("Flip Z In Place", 2, true),
        ] {
            if mi(ui, label, "", any) {
                app.flip_selected(axis, in_place);
            }
        }
    });
    submenu(ui, "Center Pivot Point", |ui| {
        if mi(ui, "Center X", "", any) {
            app.center_selected_pivots([true, false, false]);
        }
        if mi(ui, "Center Y", "", any) {
            app.center_selected_pivots([false, true, false]);
        }
        if mi(ui, "Center Z", "", any) {
            app.center_selected_pivots([false, false, true]);
        }
        if mi(ui, "Center Lateral (X/Z)", "", any) {
            app.center_selected_pivots([true, false, true]);
        }
        if mi(ui, "Center All", "", any) {
            app.center_selected_pivots([true, true, true]);
        }
    });
    sep(ui);
    submenu(ui, "Properties", |ui| {
        if mi(ui, "Toggle Visibility", "", any) {
            app.toggle_selected_flag("visibility");
        }
        if mi(ui, "Toggle Export", "", any) {
            app.toggle_selected_flag("export");
        }
        if mi(ui, "Toggle Shade", "", any) {
            app.toggle_selected_flag("shade");
        }
        if mi(ui, "Toggle Mirror UV", "", any) {
            app.toggle_selected_flag("mirror_uv");
        }
        if mi(ui, "Toggle Lock", "", any) {
            app.toggle_selected_flag("lock");
        }
    });
}

fn uv_menu(ui: &mut egui::Ui, app: &mut RustbenchApp) {
    let any = app.selection.is_some();
    submenu(ui, "Zoom", |ui| {
        if mi(ui, "Zoom In", "", true) {
            app.ui.tex_zoom = if app.ui.tex_zoom <= 0.0 { 1.25 } else { (app.ui.tex_zoom * 1.25).min(32.0) };
        }
        if mi(ui, "Zoom Out", "", true) {
            app.ui.tex_zoom = if app.ui.tex_zoom <= 0.0 { 0.8 } else { (app.ui.tex_zoom / 1.25).max(0.2) };
        }
        if mi(ui, "Reset Zoom", "", true) {
            app.ui.tex_zoom = 0.0;
        }
    });
    sep(ui);
    submenu(ui, "Select Face", |ui| {
        for (label, i) in [("North", 0usize), ("East", 1), ("South", 2), ("West", 3), ("Up", 4), ("Down", 5)] {
            if mi(ui, label, "", true) {
                app.ui.selected_face = i;
            }
        }
    });
    if mi(ui, "Toggle Box UV", "", any) {
        app.toggle_box_uv_selected();
    }
    if mi(ui, "Toggle Mirror UV", "", any) {
        app.toggle_selected_flag("mirror_uv");
    }
    sep(ui);
    if mi(ui, "Rotate Face UV 90 CW", "", any) {
        app.rotate_selected_face_uv(90);
    }
    if mi(ui, "Rotate Face UV 90 CCW", "", any) {
        app.rotate_selected_face_uv(-90);
    }
    sep(ui);
    let mut show_uv = app.ui.tex_show_uv;
    let mut show_grid = app.ui.tex_show_grid;
    if mi(ui, if show_uv { "Hide UV Overlay" } else { "Show UV Overlay" }, "", true) {
        show_uv = !show_uv;
        app.ui.tex_show_uv = show_uv;
    }
    if mi(ui, if show_grid { "Hide Pixel Grid" } else { "Show Pixel Grid" }, "", true) {
        show_grid = !show_grid;
        app.ui.tex_show_grid = show_grid;
    }
    let _ = t::menu_item(ui, "Auto UV", "", false);
    let _ = t::menu_item(ui, "UV Project from View", "", false);
}

fn image_menu(ui: &mut egui::Ui, app: &mut RustbenchApp) {
    if mi(ui, "Flip Texture X", "", true) {
        app.apply_texture_operation("flip_x");
    }
    if mi(ui, "Flip Texture Y", "", true) {
        app.apply_texture_operation("flip_y");
    }
    sep(ui);
    if mi(ui, "Rotate Texture 90 CW", "", true) {
        app.apply_texture_operation("rotate_cw");
    }
    if mi(ui, "Rotate Texture 90 CCW", "", true) {
        app.apply_texture_operation("rotate_ccw");
    }
    sep(ui);
    if mi(ui, "Resize Texture...", "", app.selected_texture_index().is_some()) {
        app.open_resize_texture_dialog();
    }
    sep(ui);
    if mi(ui, "Invert Colors", "", true) {
        app.apply_texture_operation("invert");
    }
    if mi(ui, "Desaturate (Grayscale)", "", true) {
        app.apply_texture_operation("grayscale");
    }
    sep(ui);
    if mi(ui, "Pack Texture Atlas", "", app.project.textures.len() >= 2) {
        app.pack_atlas();
    }
    sep(ui);
    if mi(ui, "Clear Texture", "", true) {
        app.apply_texture_operation("clear");
    }
}

fn paint_menu(ui: &mut egui::Ui, app: &mut RustbenchApp) {
    submenu(ui, "Tools", |ui| {
        for (label, tool) in [
            ("Pencil", PaintTool::Paint),
            ("Eraser", PaintTool::Erase),
            ("Color Picker", PaintTool::Pick),
            ("Bucket Fill", PaintTool::Fill),
        ] {
            let mark = if app.ui.tex_tool == tool { "* " } else { "  " };
            if mi(ui, &format!("{mark}{label}"), "", true) {
                app.ui.tex_tool = tool;
                app.set_mode(EditorMode::Paint);
            }
        }
    });
    sep(ui);
    let mirror = app.ui.tex_mirror;
    if mi(ui, if mirror { "Disable Mirror Painting" } else { "Enable Mirror Painting" }, "", true) {
        app.ui.tex_mirror = !mirror;
    }
    let grid = app.ui.tex_show_grid;
    if mi(ui, if grid { "Hide Pixel Grid" } else { "Show Pixel Grid" }, "", true) {
        app.ui.tex_show_grid = !grid;
    }
    let uv = app.ui.tex_show_uv;
    if mi(ui, if uv { "Hide UV Overlay" } else { "Show UV Overlay" }, "", true) {
        app.ui.tex_show_uv = !uv;
    }
    sep(ui);
    submenu(ui, "Brush Size", |ui| {
        for size in [1u32, 2, 3, 4, 6, 8, 12] {
            let mark = if app.ui.tex_brush == size { "* " } else { "  " };
            if mi(ui, &format!("{mark}{size} px"), "", true) {
                app.ui.tex_brush = size;
            }
        }
    });
}

fn new_keyframe(ui: &mut egui::Ui, app: &mut RustbenchApp) -> bool {
    if mi(ui, "Add Keyframe at Playhead", "K", app.anim.selected.is_some()) {
        app.anim_add_keyframe(None);
        true
    } else {
        false
    }
}

fn delete_keyframe(ui: &mut egui::Ui, app: &mut RustbenchApp) -> bool {
    let Some((sid, frame)) = app.ui.selected_keyframe else {
        let _ = t::menu_item(ui, "Delete Selected Keyframe", "", false);
        return false;
    };
    let Some(ai) = app.anim.selected else { return false };
    if mi(ui, "Delete Selected Keyframe", "", true) {
        app.anim_remove_keyframe(ai, frame, sid);
        true
    } else {
        false
    }
}

fn animation_menu(ui: &mut egui::Ui, app: &mut RustbenchApp) {
    if mi(ui, "Add CPM Animation", "", true) {
        app.add_cpm_animation();
    }
    if mi(ui, "Add Frame (Duplicate Last)", "", app.anim.selected.is_some()) {
        if let Some(ai) = app.anim.selected {
            app.anim_add_frame(ai);
        }
    }
    if mi(ui, "Delete Current Animation", "", app.anim.selected.is_some()) {
        if let Some(ai) = app.anim.selected {
            app.delete_cpm_animation(ai);
        }
    }
    sep(ui);
    new_keyframe(ui, app);
    delete_keyframe(ui, app);
    sep(ui);
    if mi(ui, "Play / Pause", "Space", app.anim.selected.is_some()) {
        app.anim.playing = !app.anim.playing;
    }
    submenu(ui, "Playback Speed", |ui| {
        for (label, speed) in [("0.25x", 0.25f32), ("0.5x", 0.5), ("1x", 1.0), ("2x", 2.0)] {
            let mark = if (app.anim.speed - speed).abs() < 0.01 { "* " } else { "  " };
            if mi(ui, &format!("{mark}{label}"), "", true) {
                app.anim.speed = speed;
            }
        }
    });
}

fn keyframe_menu(ui: &mut egui::Ui, app: &mut RustbenchApp) {
    new_keyframe(ui, app);
    delete_keyframe(ui, app);
    sep(ui);
    let _ = t::menu_item(ui, "Copy Keyframe Values", "", false);
    let _ = t::menu_item(ui, "Paste Keyframe Values", "", false);
    if mi(ui, "Reset Selected Keyframe to Rest Pose", "", app.ui.selected_keyframe.is_some()) {
        if let Some((sid, frame)) = app.ui.selected_keyframe {
            let _ = (sid, frame);
            app.anim_add_keyframe(Some(sid));
        }
    }
}

fn timeline_menu(ui: &mut egui::Ui, app: &mut RustbenchApp) {
    if mi(ui, "Play / Pause", "Space", app.anim.selected.is_some()) {
        app.anim.playing = !app.anim.playing;
    }
    if mi(ui, "Jump to Start", "", app.anim.selected.is_some()) {
        app.anim.time_ms = 0.0;
        app.anim_rev += 1;
        app.scene_rev += 1;
    }
    if mi(ui, "Jump to End", "", app.anim.selected.is_some()) {
        if let Some(ai) = app.anim.selected {
            app.anim.time_ms = app.anim_duration(ai);
            app.anim_rev += 1;
            app.scene_rev += 1;
        }
    }
    sep(ui);
    submenu(ui, "Zoom", |ui| {
        if mi(ui, "Zoom In", "", true) {
            app.ui.timeline_zoom = (app.ui.timeline_zoom * 1.25).clamp(0.25, 8.0);
        }
        if mi(ui, "Zoom Out", "", true) {
            app.ui.timeline_zoom = (app.ui.timeline_zoom / 1.25).clamp(0.25, 8.0);
        }
        if mi(ui, "Reset Zoom", "", true) {
            app.ui.timeline_zoom = 1.0;
        }
    });
}

fn tools_menu(ui: &mut egui::Ui, app: &mut RustbenchApp) {
    submenu(ui, "Main Tools", |ui| {
        for (label, tool, shortcut) in [
            ("Move", EditTool::Move, ""),
            ("Resize", EditTool::Resize, ""),
            ("Rotate", EditTool::Rotate, ""),
            ("Pivot Tool", EditTool::Pivot, ""),
            ("Vertex Snap", EditTool::Vertex, ""),
        ] {
            let mark = if app.edit_tool == tool { "* " } else { "  " };
            if mi(ui, &format!("{mark}{label}"), shortcut, true) {
                app.edit_tool = tool;
                if app.mode == EditorMode::Paint {
                    app.set_mode(EditorMode::Edit);
                }
            }
        }
    });
    sep(ui);
    if mi(ui, "Remove Blank Faces", "", app.selection.is_some()) {
        let ids = app.selected_cube_ids();
        if !ids.is_empty() {
            app.push_undo();
            for cid in ids {
                if let Some(c) = app.project.cube_mut(&cid) {
                    for f in &mut c.faces {
                        if f.is_empty() {
                            f.enabled = false;
                            f.texture = None;
                        }
                    }
                }
            }
            app.anim_rev += 1;
            app.mark_dirty();
            app.toast("Removed blank faces");
        }
    }
    let _ = t::menu_item(ui, "Auto Set Cullfaces", "", false);
    let _ = t::menu_item(ui, "Convert to Mesh (not part of CPM format)", "", false);
    let _ = t::menu_item(ui, "Loop Cut (mesh only)", "", false);
}

fn view_menu(ui: &mut egui::Ui, app: &mut RustbenchApp) {
    submenu(ui, "Camera", |ui| {
        for (label, yaw, pitch) in [
            ("Front", 0.0, 0.0),
            ("Back", 180.0, 0.0),
            ("Left", -90.0, 0.0),
            ("Right", 90.0, 0.0),
            ("Top", 0.0, 89.0),
            ("Bottom", 0.0, -89.0),
        ] {
            if mi(ui, label, "", true) {
                app.set_view(yaw, pitch);
            }
        }
        sep(ui);
        if mi(ui, "Reset View (Perspective)", "", true) {
            app.reset_camera();
        }
        if mi(ui, "Focus on Selection", "F", app.selection.is_some()) {
            if let Some(center) = app.selection_world_center() {
                app.camera.target = center;
                app.bump_scene();
            }
        }
    });
    sep(ui);
    let grid = app.show_grid;
    if mi(ui, if grid { "Hide Ground Grid" } else { "Show Ground Grid" }, "", true) {
        app.show_grid = !grid;
        app.bump_scene();
    }
    let checker = app.show_checker_bg;
    if mi(ui, if checker { "Hide Checkerboard Background" } else { "Show Checkerboard Background" }, "", true) {
        app.show_checker_bg = !checker;
        app.bump_scene();
    }
    let gizmo = app.show_gizmo;
    if mi(ui, if gizmo { "Hide Selection Gizmo" } else { "Show Selection Gizmo" }, "", true) {
        app.show_gizmo = !gizmo;
        app.bump_scene();
    }
    sep(ui);
    let fps = app.show_fps;
    if mi(ui, if fps { "Hide FPS Counter" } else { "Show FPS Counter" }, "", true) {
        app.show_fps = !fps;
    }
    let hud = app.show_hud;
    if mi(ui, if hud { "Hide Performance Overlay" } else { "Show Performance Overlay" }, "", true) {
        app.show_hud = !hud;
    }
    if mi(ui, "Reset Layout", "", true) {
        app.ui.left_split = 0.50;
        app.ui.right_split = 0.46;
        app.ui.left_top_collapsed = false;
        app.ui.left_bottom_collapsed = false;
        app.ui.right_top_collapsed = false;
        app.ui.outliner_collapsed = false;
        app.toast("Layout reset");
    }
}

fn help_menu(ui: &mut egui::Ui, app: &mut RustbenchApp) {
    let update_label = app.update.phase.menu_label();
    let update_busy = app.update.phase.is_busy();
    if mi(ui, &update_label, "", !update_busy) {
        app.update.show_dialog = true;
        if !matches!(
            app.update.phase,
            UpdatePhase::Available(_) | UpdatePhase::Downloading { .. } | UpdatePhase::Installed { .. }
        ) {
            app.update.start_check();
        }
    }
    sep(ui);
    if mi(ui, "About Rustbench", "", true) {
        app.ui.show_about = true;
    }
    if mi(ui, "Import Notes", "", !app.ui.warnings.is_empty()) {
        app.ui.show_warnings = true;
    }
    sep(ui);
    let _ = t::menu_item(ui, "Quickstart / Documentation", "", false);
    let _ = t::menu_item(ui, "Report an Issue", "", false);
}

fn cpm_menu(ui: &mut egui::Ui, app: &mut RustbenchApp) {
    submenu(ui, "Skin Type", |ui| {
        for (id, label) in [("default", "Classic (Steve)"), ("slim", "Slim (Alex)")] {
            let mark = if app.project.cpm.skin_type.eq_ignore_ascii_case(id) { "* " } else { "  " };
            if mi(ui, &format!("{mark}{label}"), "", true) {
                app.set_skin_type(id);
            }
        }
    });
    if mi(ui, "Project Settings", "", true) {
        app.ui.right_tab = RightTab::Project;
        if app.mode == EditorMode::Animate {
            app.set_mode(EditorMode::Edit);
        }
    }
    if mi(ui, "Animations...", "", true) {
        app.set_mode(EditorMode::Animate);
    }
    sep(ui);
    submenu(ui, "Effects", |ui| {
        if mi(ui, "Toggle Glow", "", app.selection.is_some()) {
            let ids = app.selected_cube_ids();
            if !ids.is_empty() {
                app.push_undo();
                for cid in ids {
                    if let Some(c) = app.project.cube_mut(&cid) {
                        c.glow = !c.glow;
                    }
                }
                app.anim_rev += 1;
                app.mark_dirty();
            }
        }
        if mi(ui, "Toggle Recolor (Color Filter)", "", app.selection.is_some()) {
            let ids = app.selected_cube_ids();
            if !ids.is_empty() {
                app.push_undo();
                for cid in ids {
                    if let Some(c) = app.project.cube_mut(&cid) {
                        c.recolor = if c.recolor.is_some() { None } else { Some(0xFFFFFF) };
                    }
                }
                app.anim_rev += 1;
                app.mark_dirty();
            }
        }
        if mi(ui, "Toggle Hidden (Groups)", "", app.selection.is_some()) {
            let nodes = app.selected_nodes();
            let mut changed = false;
            for n in nodes {
                if let Node::Group(gid) = n {
                    if let Some(g) = app.project.group_mut(&gid) {
                        g.hidden = !g.hidden;
                        changed = true;
                    }
                }
            }
            if changed {
                app.anim_rev += 1;
                app.mark_dirty();
            }
        }
    });
    submenu(ui, "Add Parts", |ui| {
        for (label, kind) in [
            ("Second Layer (Hat/Jacket/Sleeves/Pants)", "layer2"),
            ("Cape", "cape"),
            ("Elytra", "elytra"),
            ("Armor", "armor"),
        ] {
            if mi(ui, label, "", true) {
                app.add_cpm_part(kind);
            }
        }
    });
    sep(ui);
    if mi(ui, "Reset Vanilla Rig", "", true) {
        app.reset_to_vanilla_rig();
    }
}

// ---------------------------------------------------------------------------
// Project tab bar + mode selector
// ---------------------------------------------------------------------------

pub fn tab_bar(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    let full = ui.available_rect_before_wrap();
    if full.width() <= 1.0 {
        return;
    }
    let painter = ui.painter().clone();
    let cy = full.center().y;

    // Selected project tab (rounded top corners, shares panel background).
    let tab_w = 232.0_f32.min(full.width() * 0.36);
    let tab_rect = Rect::from_min_max(Pos2::new(full.left(), full.top() + 2.0), Pos2::new(full.left() + tab_w, full.bottom() + 4.0));
    painter.rect_filled(tab_rect, CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, t::BG_UI);
    let tab_id = ui.scope_id().with("project_tab");
    let tab_resp = ui.interact(Rect::from_min_max(Pos2::new(full.left(), full.top()), Pos2::new(full.left() + tab_w, full.bottom())), tab_id, Sense::click());
    let icon_col = t::CUBE_BLUE;
    painter.text(Pos2::new(tab_rect.left() + 17.0, cy), Align2::CENTER_CENTER, t::fa::CUBE, FontId::new(15.0, t::fa()), icon_col);
    let mut name = app.project.name.clone();
    if name.is_empty() {
        name = "untitled".into();
    }
    if name.chars().count() > 23 {
        name = format!("{}...", name.chars().take(20).collect::<String>());
    }
    painter.text(Pos2::new(tab_rect.left() + 31.0, cy - 0.5), Align2::LEFT_CENTER, name, FontId::proportional(13.5), t::TEXT);

    // Close (X) button on the tab.
    let close_rect = Rect::from_center_size(Pos2::new(tab_rect.right() - 18.0, cy), Vec2::splat(22.0));
    let close_resp = ui.interact(close_rect, ui.scope_id().with("tab_close"), Sense::click());
    painter.text(
        close_rect.center(),
        Align2::CENTER_CENTER,
        t::fa::XMARK,
        FontId::new(13.0, t::fa()),
        if close_resp.hovered() { t::TEXT_LIGHT } else { t::TEXT },
    );
    if close_resp.clicked() {
        app.ui.show_close_confirm = true;
    }
    let _ = tab_resp;

    // "+" new tab button.
    let plus_rect = Rect::from_center_size(Pos2::new(tab_rect.right() + 18.0, cy), Vec2::splat(26.0));
    let plus_resp = ui.interact(plus_rect, ui.scope_id().with("tab_new"), Sense::click());
    if plus_resp.hovered() {
        painter.rect_filled(plus_rect, CornerRadius::same(4), t::BG_ELEVATED);
    }
    painter.text(
        plus_rect.center(),
        Align2::CENTER_CENTER,
        t::mi::ADD,
        FontId::new(20.0, t::material()),
        if plus_resp.hovered() { t::TEXT_LIGHT } else { t::TEXT },
    );
    if plus_resp.clicked() {
        app.ui.new_resolution = [app.project.texture_width.clamp(16, 2048), app.project.texture_height.clamp(16, 2048)];
        app.ui.new_skin_type = app.project.cpm.skin_type.clone();
        app.ui.show_new_dialog = true;
    }

    // Mode selector on the right (Edit / Paint / Animate).
    let modes: [(EditorMode, &str, FontId, f32); 3] = [
        (EditorMode::Edit, t::fa::CUBE, FontId::new(15.0, t::fa()), 66.0),
        (EditorMode::Paint, t::fa::PAINTBRUSH, FontId::new(14.5, t::fa()), 76.0),
        (EditorMode::Animate, t::mi::MOVIE, FontId::new(18.0, t::material()), 98.0),
    ];
    // Compute rects right-to-left, paint left-to-right.
    let mut rects: Vec<(EditorMode, &str, FontId, Rect)> = Vec::new();
    let mut right = full.right() - 2.0;
    for (mode, glyph, font, w) in modes.iter().rev() {
        let r = Rect::from_min_size(Pos2::new(right - *w, cy - 15.0), Vec2::new(*w, 30.0));
        rects.push((*mode, *glyph, font.clone(), r));
        right -= *w + 2.0;
    }
    rects.reverse();
    for (mode, glyph, font, r) in rects {
        let resp = ui.interact(r, ui.scope_id().with(("mode_btn", mode.label())), Sense::click());
        let selected = app.mode == mode;
        if selected {
            painter.rect_filled(r, CornerRadius::same(5), t::ACCENT);
        } else if resp.hovered() {
            painter.rect_filled(r, CornerRadius::same(5), t::BG_ELEVATED);
        }
        let label_col = if selected { t::ACCENT_TEXT } else { t::TEXT_LIGHT };
        let icon_col = if selected { t::ACCENT_TEXT } else { t::ACCENT };
        let label = mode.label();
        let text_w = painter.layout_no_wrap(label.to_owned(), FontId::proportional(13.5), label_col).size().x;
        let total = 20.0 + 5.0 + text_w;
        let start = r.center().x - total * 0.5;
        painter.text(Pos2::new(start + 9.0, r.center().y - 0.5), Align2::CENTER_CENTER, glyph, font, icon_col);
        painter.text(Pos2::new(start + 23.0, r.center().y - 0.5), Align2::LEFT_CENTER, label, FontId::proportional(13.5), label_col);
        if resp.clicked() {
            app.set_mode(mode);
        }
    }
}

// ---------------------------------------------------------------------------
// Per-mode toolbar
// ---------------------------------------------------------------------------

fn toolbar_sep(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(9.0, 26.0), Sense::hover());
    ui.painter().line_segment(
        [Pos2::new(rect.center().x, rect.top() + 3.0), Pos2::new(rect.center().x, rect.bottom() - 3.0)],
        Stroke::new(1.0, Color32::from_rgb(12, 14, 17)),
    );
}

fn tool_btn(ui: &mut egui::Ui, glyph: &str, family: &egui::FontFamily, tip: &str, active: bool) -> bool {
    t::icon_button_ex(ui, glyph, family, 17.0, tip, active, true, 34.0).clicked()
}

fn space_dropdown(ui: &mut egui::Ui, app: &mut RustbenchApp) {
    let mut vis = ui.visuals().clone();
    vis.widgets.inactive.weak_bg_fill = t::BG_ELEVATED;
    vis.widgets.inactive.bg_fill = t::BG_ELEVATED;
    vis.widgets.hovered.weak_bg_fill = t::BG_HOVER;
    vis.widgets.hovered.bg_fill = t::BG_HOVER;
    vis.widgets.hovered.bg_stroke = Stroke::NONE;
    vis.widgets.open.weak_bg_fill = t::BG_ELEVATED;
    vis.widgets.open.bg_fill = t::BG_ELEVATED;
    vis.widgets.open.bg_stroke = Stroke::NONE;
    ui.scope(|ui| {
        *ui.visuals_mut() = vis;
        ui.spacing_mut().button_padding = Vec2::new(10.0, 4.0);
        let label = if app.ui.gizmo_world { "World" } else { "Parent" };
        ui.menu_button(RichText::new(label).size(13.0).color(t::TEXT_LIGHT), |ui| {
            if t::menu_item(ui, "Parent", "", true).clicked() {
                app.ui.gizmo_world = false;
                ui.close();
            }
            if t::menu_item(ui, "World", "", true).clicked() {
                app.ui.gizmo_world = true;
                ui.close();
            }
        });
    });
}

pub fn mode_toolbar(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
        match app.mode {
            EditorMode::Edit => edit_tools(app, ui),
            EditorMode::Paint => paint_tools(app, ui),
            EditorMode::Animate => animate_tools(app, ui),
        }
    });
}

fn edit_tools(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    ui.add_space(4.0);
    if tool_btn(ui, t::mi::OPEN_WITH, &t::material(), "Move / Select tool", app.edit_tool == EditTool::Move) {
        app.edit_tool = EditTool::Move;
    }
    if tool_btn(ui, t::fa::UP_DOWN_LEFT_RIGHT, &t::fa(), "Resize tool", app.edit_tool == EditTool::Resize) {
        app.edit_tool = EditTool::Resize;
    }
    if tool_btn(ui, t::mi::SYNC, &t::material(), "Rotate tool", app.edit_tool == EditTool::Rotate) {
        app.edit_tool = EditTool::Rotate;
    }
    if tool_btn(ui, t::mi::GPS_FIXED, &t::material(), "Pivot tool", app.edit_tool == EditTool::Pivot) {
        app.edit_tool = EditTool::Pivot;
    }
    if tool_btn(ui, t::fa::CROSSHAIRS, &t::fa(), "Vertex Snap tool", app.edit_tool == EditTool::Vertex) {
        app.edit_tool = EditTool::Vertex;
    }
    toolbar_sep(ui);
    space_dropdown(ui, app);
    toolbar_sep(ui);
    if tool_btn(ui, t::mi::FLIP, &t::material(), "Flip selection in place (X)", false) {
        app.flip_selected(0, true);
    }
    if tool_btn(ui, t::mi::MORE_VERT, &t::material(), "More edit actions", false) {
        // Icon button click is mostly decorative; actions live in the menus.
    }
    let _ = ui.available_width();
}

fn paint_tools(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    ui.add_space(4.0);
    if tool_btn(ui, t::fa::PAINTBRUSH, &t::fa(), "Pencil (paint pixels)", app.ui.tex_tool == PaintTool::Paint) {
        app.ui.tex_tool = PaintTool::Paint;
    }
    if tool_btn(ui, t::fa::ERASER, &t::fa(), "Eraser", app.ui.tex_tool == PaintTool::Erase) {
        app.ui.tex_tool = PaintTool::Erase;
    }
    if tool_btn(ui, t::fa::EYEDROPPER, &t::fa(), "Color Picker", app.ui.tex_tool == PaintTool::Pick) {
        app.ui.tex_tool = PaintTool::Pick;
    }
    if tool_btn(ui, t::fa::FILL_DRIP, &t::fa(), "Bucket Fill", app.ui.tex_tool == PaintTool::Fill) {
        app.ui.tex_tool = PaintTool::Fill;
    }
    toolbar_sep(ui);
    ui.label(RichText::new("Size").size(12.5).color(t::TEXT_SUBTLE));
    let mut brush = app.ui.tex_brush as f32;
    if t::num_field(ui, &mut brush, 46.0, 0.25, 1.0..=64.0, 0, None).changed() {
        app.ui.tex_brush = brush.round().clamp(1.0, 64.0) as u32;
    }
    ui.add_space(4.0);
    ui.label(RichText::new("Alpha").size(12.5).color(t::TEXT_SUBTLE));
    let mut alpha = app.ui.tex_alpha;
    if t::num_field(ui, &mut alpha, 46.0, 0.25, 0.0..=1.0, 2, None).changed() {
        app.ui.tex_alpha = alpha.clamp(0.0, 1.0);
    }
    toolbar_sep(ui);
    let mut color = app.ui.tex_color;
    if ui.color_edit_button_rgb(&mut color).on_hover_text("Current paint color").changed() {
        app.ui.tex_color = color;
    }
    toolbar_sep(ui);
    let grid = app.ui.tex_show_grid;
    if tool_btn(ui, t::mi::GRID_ON, &t::material(), "Toggle pixel grid", grid) {
        app.ui.tex_show_grid = !grid;
    }
    let uv = app.ui.tex_show_uv;
    if tool_btn(ui, t::fa::VECTOR_SQUARE, &t::fa(), "Toggle UV overlay", uv) {
        app.ui.tex_show_uv = !uv;
    }
    let mirror = app.ui.tex_mirror;
    if tool_btn(ui, t::mi::COMPARE_ARROWS, &t::material(), "Mirror painting", mirror) {
        app.ui.tex_mirror = !mirror;
    }
}

fn animate_tools(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    ui.add_space(4.0);
    if tool_btn(ui, t::mi::OPEN_WITH, &t::material(), "Move tool", app.edit_tool == EditTool::Move) {
        app.edit_tool = EditTool::Move;
    }
    if tool_btn(ui, t::fa::UP_DOWN_LEFT_RIGHT, &t::fa(), "Resize tool", app.edit_tool == EditTool::Resize) {
        app.edit_tool = EditTool::Resize;
    }
    if tool_btn(ui, t::mi::SYNC, &t::material(), "Rotate tool", app.edit_tool == EditTool::Rotate) {
        app.edit_tool = EditTool::Rotate;
    }
    if tool_btn(ui, t::mi::GPS_FIXED, &t::material(), "Pivot tool", app.edit_tool == EditTool::Pivot) {
        app.edit_tool = EditTool::Pivot;
    }
    toolbar_sep(ui);
    space_dropdown(ui, app);
    toolbar_sep(ui);
    if tool_btn(ui, t::fa::PLUS, &t::fa(), "Add keyframe at playhead (K)", false) {
        app.anim_add_keyframe(None);
    }
    let playing = app.anim.playing;
    let glyph = if playing { t::fa::PAUSE } else { t::fa::PLAY };
    if tool_btn(ui, glyph, &t::fa(), "Play / Pause animation (Space)", playing) {
        if app.anim.selected.is_none() && !app.project.cpm.animations.is_empty() {
            app.select_animation(Some(0));
        }
        if app.anim.selected.is_some() {
            app.anim.playing = !app.anim.playing;
        }
    }
    if let Some(ai) = app.anim.selected {
        if let Some((file, val)) = app.project.cpm.animations.get(ai) {
            let info = crate::ui::animations::describe(file, val);
            ui.add_space(8.0);
            ui.label(RichText::new(info.name).size(12.5).color(t::TEXT));
            ui.label(RichText::new(format!("·  {:.0} ms", app.anim.time_ms)).size(12.0).color(t::TEXT_SUBTLE).monospace());
        }
    }
    let _ = node_id;
}
