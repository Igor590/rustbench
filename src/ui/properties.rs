//! Right side panel: element properties, project settings, textures, animations.

use eframe::egui::{self, RichText};
use std::ops::RangeInclusive;

use crate::app::RustbenchApp;
use crate::model::{
    Cube, FACE_NAMES, Group, Node, Texture, new_store_id, new_uuid,
};
use crate::ui::{RightTab, animations, theme};

fn label(text: &str) -> RichText {
    RichText::new(text).color(theme::TEXT_DIM).size(12.0)
}

/// Turns negative zero into positive zero so DragValues never display "-0.0".
fn nz(v: &mut f32) {
    if *v == 0.0 {
        *v = 0.0;
    }
}

fn vec3_row(ui: &mut egui::Ui, text: &str, v: &mut [f32; 3], speed: f64, range: RangeInclusive<f32>) -> bool {
    ui.label(label(text));
    for x in v.iter_mut() {
        nz(x);
    }
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        for (i, prefix) in ["X ", "Y ", "Z "].iter().enumerate() {
            let r = ui.add_sized(
                [68.0, 20.0],
                egui::DragValue::new(&mut v[i])
                    .speed(speed)
                    .range(range.clone())
                    .prefix(*prefix)
                    .max_decimals(2),
            );
            changed |= r.changed();
        }
    });
    changed
}

fn face_letter(idx: usize) -> &'static str {
    match idx {
        0 => "N",
        1 => "E",
        2 => "S",
        3 => "W",
        4 => "U",
        _ => "D",
    }
}

pub fn show(app: &mut RustbenchApp, ui: &mut egui::Ui, _ctx: &egui::Context) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        for (tab, text) in [
            (RightTab::Element, "Element"),
            (RightTab::Project, "Project"),
            (RightTab::Textures, "Textures"),
            (RightTab::Animations, "Animations"),
        ] {
            if ui.selectable_label(app.ui.right_tab == tab, text).clicked() {
                app.ui.right_tab = tab;
            }
        }
    });
    ui.separator();
    egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| match app.ui.right_tab {
        RightTab::Element => element_tab(app, ui),
        RightTab::Project => project_tab(app, ui),
        RightTab::Textures => textures_tab(app, ui),
        RightTab::Animations => animations::tab(app, ui),
    });
}

// ---------------------------------------------------------------------------
// Element tab
// ---------------------------------------------------------------------------

fn element_tab(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    let Some(sel) = app.selection.clone() else {
        ui.add_space(10.0);
        ui.label(RichText::new("Nothing selected").color(theme::TEXT_DIM).size(14.0));
        ui.add_space(2.0);
        ui.label(RichText::new("Click a cube or group in the viewport or outliner to edit it.").color(theme::TEXT_DIM).size(12.0));
        ui.add_space(10.0);
        theme::section(ui, "PROJECT SUMMARY");
        let p = &app.project;
        egui::Grid::new("summary_grid").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
            ui.label(label("Name"));
            ui.label(&p.name);
            ui.end_row();
            ui.label(label("Format"));
            ui.label(if p.format == crate::model::Format::Cpm { "CPM project" } else { "Free project" });
            ui.end_row();
            ui.label(label("Resolution"));
            ui.label(format!("{} x {}", p.texture_width, p.texture_height));
            ui.end_row();
            ui.label(label("Cubes"));
            ui.label(p.cubes.len().to_string());
            ui.end_row();
            ui.label(label("Groups"));
            ui.label(p.groups.len().to_string());
            ui.end_row();
            ui.label(label("Root parts"));
            ui.label(p.root.len().to_string());
            ui.end_row();
            ui.label(label("Textures"));
            ui.label(p.textures.len().to_string());
            ui.end_row();
            ui.label(label("CPM animations"));
            ui.label(p.cpm.animations.len().to_string());
            ui.end_row();
            ui.label(label("Skin type"));
            ui.label(if p.cpm.skin_type.eq_ignore_ascii_case("slim") { "Slim (Alex)" } else { "Classic (Steve)" });
            ui.end_row();
        });
        ui.add_space(8.0);
        ui.label(RichText::new("Tip: press F to focus the selection, Ctrl+click in the viewport to select the parent group.").color(theme::TEXT_DIM).size(11.0));
        return;
    };
    match sel {
        Node::Cube(id) => cube_props(app, ui, &id),
        Node::Group(id) => group_props(app, ui, &id),
    }
}

fn cube_props(app: &mut RustbenchApp, ui: &mut egui::Ui, id: &str) {
    let Some(ci) = app.project.cubes.iter().position(|c| c.uuid == id) else {
        app.selection = None;
        return;
    };
    let mut c: Cube = app.project.cubes[ci].clone();
    let mut changed = false;
    let textures: Vec<(String, String)> = app.project.textures.iter().map(|t| (t.uuid.clone(), t.name.clone())).collect();

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        theme::badge(ui, "CUBE", theme::ACCENT_DIM);
        if ui.add(egui::TextEdit::singleline(&mut c.name).desired_width(f32::INFINITY)).changed() {
            changed = true;
        }
    });
    let short_id: String = c.uuid.chars().take(8).collect();
    ui.label(RichText::new(format!("uuid {short_id}  |  storeID {}", c.store_id)).color(theme::TEXT_DIM).size(10.0).monospace());

    theme::section(ui, "TRANSFORM");
    egui::Grid::new("cube_transform").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        changed |= vec3_row(ui, "Position", &mut c.from, 0.25, -512.0..=512.0);
        ui.end_row();
        let mut size = c.size();
        if vec3_row(ui, "Size", &mut size, 0.25, 0.0..=512.0) {
            c.to = [c.from[0] + size[0], c.from[1] + size[1], c.from[2] + size[2]];
            changed = true;
        }
        ui.end_row();
        changed |= vec3_row(ui, "Pivot", &mut c.origin, 0.25, -512.0..=512.0);
        ui.end_row();
        changed |= vec3_row(ui, "Rotation", &mut c.rotation, 1.0, -360.0..=360.0);
        ui.end_row();
        ui.label(label("Inflate"));
        nz(&mut c.inflate);
        if ui.add(egui::DragValue::new(&mut c.inflate).speed(0.05).range(-16.0..=16.0).max_decimals(3)).changed() {
            changed = true;
        }
        ui.end_row();
    });

    theme::section(ui, "UV");
    ui.horizontal(|ui| {
        if ui.checkbox(&mut c.box_uv, "Box UV").changed() {
            changed = true;
        }
        if ui.checkbox(&mut c.mirror_uv, "Mirror UV").changed() {
            changed = true;
        }
        if ui.checkbox(&mut c.visibility, "Visible").changed() {
            changed = true;
        }
    });
    egui::Grid::new("cube_uv").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(label("UV offset"));
        nz(&mut c.uv_offset[0]);
        nz(&mut c.uv_offset[1]);
        ui.horizontal(|ui| {
            if ui.add(egui::DragValue::new(&mut c.uv_offset[0]).speed(0.25).prefix("X ").max_decimals(3)).changed() {
                changed = true;
            }
            if ui.add(egui::DragValue::new(&mut c.uv_offset[1]).speed(0.25).prefix("Y ").max_decimals(3)).changed() {
                changed = true;
            }
        });
        ui.end_row();
        ui.label(label("Autouv"));
        if ui.add(egui::DragValue::new(&mut c.autouv).speed(0.1).range(0..=4)).changed() {
            changed = true;
        }
        ui.end_row();
    });

    theme::section(ui, "FACE");
    ui.horizontal(|ui| {
        for i in 0..6 {
            let sel = app.ui.selected_face == i;
            if ui.selectable_label(sel, face_letter(i)).on_hover_text(FACE_NAMES[i]).clicked() {
                app.ui.selected_face = i;
            }
        }
        ui.label(label(FACE_NAMES[app.ui.selected_face.min(5)]));
    });
    let fi = app.ui.selected_face.min(5);
    let eff = c.effective_uvs();
    let face = &mut c.faces[fi];
    egui::Grid::new("face_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(label("Texture"));
        let current = match &face.texture {
            Some(tid) => textures.iter().find(|(id, _)| id == tid).map(|(_, n)| n.clone()).unwrap_or_else(|| "(missing)".into()),
            None => "(none)".into(),
        };
        let before = face.texture.clone();
        egui::ComboBox::from_id_salt("face_texture_combo").selected_text(current).width(150.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut face.texture, None, "(none)");
            for (tid, tname) in &textures {
                ui.selectable_value(&mut face.texture, Some(tid.clone()), tname);
            }
        });
        if face.texture != before {
            changed = true;
        }
        ui.end_row();

        ui.label(label("Enabled"));
        if ui.checkbox(&mut face.enabled, "").changed() {
            changed = true;
        }
        ui.end_row();

        ui.label(label("Rotation"));
        let before_rot = face.rotation;
        egui::ComboBox::from_id_salt("face_rot_combo").selected_text(format!("{} deg", face.rotation)).width(150.0).show_ui(ui, |ui| {
            for r in [0, 90, 180, 270] {
                ui.selectable_value(&mut face.rotation, r, format!("{r} deg"));
            }
        });
        if face.rotation != before_rot {
            changed = true;
        }
        ui.end_row();

        ui.label(label("UV rect"));
        if c.box_uv {
            ui.label(RichText::new(format!("{:.1}, {:.1}, {:.1}, {:.1}", eff[fi][0], eff[fi][1], eff[fi][2], eff[fi][3])).monospace().size(11.5));
        } else {
            for x in face.uv.iter_mut() {
                nz(x);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for k in 0..4 {
                    if ui.add_sized([46.0, 20.0], egui::DragValue::new(&mut face.uv[k]).speed(0.25).max_decimals(2)).changed() {
                        changed = true;
                    }
                }
            });
        }
        ui.end_row();
    });
    if c.box_uv {
        ui.label(RichText::new("Box UV is computed from size + UV offset. Disable Box UV to edit per-face UV rects.").color(theme::TEXT_DIM).size(10.5));
    }

    theme::section(ui, "CPM");
    ui.horizontal(|ui| {
        if ui.checkbox(&mut c.glow, "Glow").on_hover_text("CPM glow effect: renders the cube full-bright").changed() {
            changed = true;
        }
        if ui.checkbox(&mut c.extrude, "Extrude").on_hover_text("CPM extrude effect: face pixels push out along the normal").changed() {
            changed = true;
        }
        if c.is_color_cube() {
            theme::badge(ui, "COLOR CUBE", theme::ACCENT_DIM);
        }
    });
    let mut recolored = c.recolor.is_some();
    ui.horizontal(|ui| {
        if ui.checkbox(&mut recolored, "Recolor").on_hover_text("CPM recolor effect").changed() {
            c.recolor = if recolored { Some(c.recolor.unwrap_or(0xFFFFFF)) } else { None };
            changed = true;
        }
        if let Some(rgb) = c.recolor {
            let mut col = [
                ((rgb >> 16) & 0xFF) as f32 / 255.0,
                ((rgb >> 8) & 0xFF) as f32 / 255.0,
                (rgb & 0xFF) as f32 / 255.0,
            ];
            if ui.color_edit_button_rgb(&mut col).changed() {
                let r = (col[0].clamp(0.0, 1.0) * 255.0).round() as i32;
                let g = (col[1].clamp(0.0, 1.0) * 255.0).round() as i32;
                let b = (col[2].clamp(0.0, 1.0) * 255.0).round() as i32;
                c.recolor = Some((r << 16) | (g << 8) | b);
                changed = true;
            }
            ui.label(RichText::new(format!("#{:06X}", c.recolor.unwrap_or(0))).monospace().size(11.0));
        }
    });
    if c.extrude {
        let mut ed = c.extrude_data.unwrap_or((0, 0, 1));
        egui::Grid::new("extrude_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label(label("Extrude UV"));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                let mut ch = false;
                ch |= ui.add_sized([64.0, 20.0], egui::DragValue::new(&mut ed.0).speed(0.25).prefix("U ")).changed();
                ch |= ui.add_sized([64.0, 20.0], egui::DragValue::new(&mut ed.1).speed(0.25).prefix("V ")).changed();
                ch |= ui.add_sized([72.0, 20.0], egui::DragValue::new(&mut ed.2).speed(0.05).prefix("S ").range(1..=64)).changed();
                if ch {
                    c.extrude_data = Some(ed);
                    changed = true;
                }
            });
            ui.end_row();
        });
    }
    ui.horizontal(|ui| {
        ui.label(label("Store ID"));
        ui.label(RichText::new(c.store_id.to_string()).monospace().size(11.0));
        if ui.small_button("Regenerate").on_hover_text("Assign a new CPM storeID (breaks animation links)").clicked() {
            c.store_id = new_store_id();
            changed = true;
        }
    });
    if !c.cpm_has_texture {
        ui.label(RichText::new("Exported without texture data (CPM color cube).").color(theme::TEXT_DIM).size(10.5));
    }

    if changed {
        app.commit_change();
        app.project.cubes[ci] = c;
        app.anim_rev += 1;
    }
}

fn group_props(app: &mut RustbenchApp, ui: &mut egui::Ui, id: &str) {
    let Some(gi) = app.project.groups.iter().position(|g| g.uuid == id) else {
        app.selection = None;
        return;
    };
    let mut g: Group = app.project.groups[gi].clone();
    let mut changed = false;

    // Candidate copy-transform sources: every other group, excluding descendants.
    let mut candidates: Vec<(String, String)> = Vec::new();
    for other in &app.project.groups {
        if other.uuid == g.uuid {
            continue;
        }
        if app.project.is_ancestor(&g.uuid, &Node::Group(other.uuid.clone())) {
            continue;
        }
        candidates.push((other.uuid.clone(), other.name.clone()));
    }
    let child_count = g.children.len();

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        theme::badge(ui, "GROUP", theme::WARN);
        if ui.add(egui::TextEdit::singleline(&mut g.name).desired_width(f32::INFINITY)).changed() {
            changed = true;
        }
    });
    let is_root = app.project.parent_of(&Node::Group(g.uuid.clone())).is_none();
    ui.label(
        RichText::new(format!(
            "{}  |  {} children  |  storeID {}",
            if is_root { "root part" } else { "nested group" },
            child_count,
            g.store_id
        ))
        .color(theme::TEXT_DIM)
        .size(10.0)
        .monospace(),
    );

    theme::section(ui, "TRANSFORM");
    egui::Grid::new("group_transform").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        changed |= vec3_row(ui, "Pivot", &mut g.origin, 0.25, -512.0..=512.0);
        ui.end_row();
        changed |= vec3_row(ui, "Rotation", &mut g.rotation, 1.0, -360.0..=360.0);
        ui.end_row();
        ui.label(label("Visible"));
        if ui.checkbox(&mut g.visibility, "").changed() {
            changed = true;
        }
        ui.end_row();
    });

    theme::section(ui, "CPM");
    ui.horizontal(|ui| {
        if ui.checkbox(&mut g.hidden, "Hidden").on_hover_text("CPM hidden effect (cpm_hidden)").changed() {
            changed = true;
        }
        if ui.checkbox(&mut g.disable_vanilla_anim, "Disable vanilla anim").on_hover_text("CPM disableVanillaAnim").changed() {
            changed = true;
        }
    });
    egui::Grid::new("group_cpm").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(label("Copy transform"));
        let current = match &g.copy_transform {
            Some(src) => candidates.iter().find(|(cid, _)| cid == src).map(|(_, n)| n.clone()).unwrap_or_else(|| "(missing)".into()),
            None => "(none)".into(),
        };
        let before = g.copy_transform.clone();
        egui::ComboBox::from_id_salt("copy_transform_combo").selected_text(current).width(160.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut g.copy_transform, None, "(none)");
            for (cid, cname) in &candidates {
                ui.selectable_value(&mut g.copy_transform, Some(cid.clone()), cname);
            }
        });
        if g.copy_transform != before {
            changed = true;
        }
        ui.end_row();

        ui.label(label("Item renderer"));
        let mut ir = g.item_renderer.clone().unwrap_or_default();
        let resp = ui.add(egui::TextEdit::singleline(&mut ir).hint_text("e.g. head, left_hand").desired_width(150.0));
        if resp.changed() {
            let trimmed = ir.trim().to_string();
            g.item_renderer = if trimmed.is_empty() { None } else { Some(trimmed) };
            changed = true;
        }
        ui.end_row();
    });
    ui.label(RichText::new("Copy transform copies the source part's position and rotation at runtime in CPM.").color(theme::TEXT_DIM).size(10.5));

    if changed {
        app.commit_change();
        app.project.groups[gi] = g;
        app.anim_rev += 1;
    }
}

// ---------------------------------------------------------------------------
// Project tab
// ---------------------------------------------------------------------------

fn project_tab(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    ui.add_space(6.0);
    ui.label(RichText::new("PROJECT").strong().color(theme::ACCENT).size(12.0));
    let mut p = app.project.clone();
    let mut changed = false;
    egui::Grid::new("project_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(label("Name"));
        if ui.add(egui::TextEdit::singleline(&mut p.name).desired_width(170.0)).changed() {
            changed = true;
        }
        ui.end_row();
        ui.label(label("Format"));
        ui.label(if p.format == crate::model::Format::Cpm { "CPM (.cpmproject)" } else { "Free (.bbmodel)" });
        ui.end_row();
        ui.label(label("Resolution"));
        ui.label(format!("{} x {}", p.texture_width, p.texture_height));
        ui.end_row();
        ui.label(label("Box UV"));
        if ui.checkbox(&mut p.box_uv, "").changed() {
            changed = true;
        }
        ui.end_row();
    });
    ui.label(RichText::new("Resolution is fixed when the project is created (use File > New CPM project to change it).").color(theme::TEXT_DIM).size(10.5));

    ui.add_space(8.0);
    ui.label(RichText::new("CPM SETTINGS").strong().color(theme::ACCENT).size(12.0));
    let before_skin = app.project.cpm.skin_type.clone();
    let mut cpm = app.project.cpm.clone();
    egui::Grid::new("cpm_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(label("Skin type"));
        let current = if cpm.skin_type.eq_ignore_ascii_case("slim") { "Slim (Alex)" } else { "Classic (Steve)" };
        egui::ComboBox::from_id_salt("skin_type_combo").selected_text(current).width(150.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut cpm.skin_type, "default".to_string(), "Classic (Steve)");
            ui.selectable_value(&mut cpm.skin_type, "slim".to_string(), "Slim (Alex)");
        });
        ui.end_row();
        ui.label(label("Hide head if skull"));
        ui.checkbox(&mut cpm.hide_head_if_skull, "");
        ui.end_row();
        ui.label(label("Remove armor offset"));
        ui.checkbox(&mut cpm.remove_armor_offset, "");
        ui.end_row();
        ui.label(label("Remove bed offset"));
        ui.checkbox(&mut cpm.remove_bed_offset, "");
        ui.end_row();
        ui.label(label("Invisible glow"));
        ui.checkbox(&mut cpm.invis_glow, "");
        ui.end_row();
    });
    let skin_changed = cpm.skin_type != before_skin;
    if skin_changed {
        app.set_skin_type(&cpm.skin_type);
        app.project.cpm = cpm;
    } else {
        let cpm_changed = cpm.hide_head_if_skull != app.project.cpm.hide_head_if_skull
            || cpm.remove_armor_offset != app.project.cpm.remove_armor_offset
            || cpm.remove_bed_offset != app.project.cpm.remove_bed_offset
            || cpm.invis_glow != app.project.cpm.invis_glow;
        if cpm_changed {
            app.project.cpm = cpm;
            app.commit_change();
        }
    }
    if changed {
        app.commit_change();
        app.project.name = p.name;
        app.project.box_uv = p.box_uv;
    }

    ui.add_space(8.0);
    ui.label(RichText::new("STATISTICS").strong().color(theme::ACCENT).size(12.0));
    let p = &app.project;
    egui::Grid::new("stats_grid").num_columns(2).spacing([12.0, 3.0]).show(ui, |ui| {
        ui.label(label("Cubes"));
        ui.label(p.cubes.len().to_string());
        ui.end_row();
        ui.label(label("Groups"));
        ui.label(p.groups.len().to_string());
        ui.end_row();
        ui.label(label("Root parts"));
        ui.label(p.root.len().to_string());
        ui.end_row();
        ui.label(label("Textures"));
        ui.label(p.textures.len().to_string());
        ui.end_row();
        ui.label(label("CPM animations"));
        ui.label(p.cpm.animations.len().to_string());
        ui.end_row();
        ui.label(label("Blockbench animations"));
        ui.label(p.animations.len().to_string());
        ui.end_row();
        ui.label(label("Preserved extra files"));
        ui.label(p.cpm.extra_files.len().to_string());
        ui.end_row();
        ui.label(label("Undo steps"));
        ui.label(app.undo_stack.len().to_string());
        ui.end_row();
    });
}

// ---------------------------------------------------------------------------
// Textures tab
// ---------------------------------------------------------------------------

fn textures_tab(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("TEXTURES").strong().color(theme::ACCENT).size(12.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Add blank").clicked() {
                let w = app.project.texture_width.max(16);
                let h = app.project.texture_height.max(16);
                let uuid = new_uuid();
                let tex = Texture::blank(uuid.clone(), format!("texture{}", app.project.textures.len() + 1), w, h);
                app.push_undo();
                app.project.textures.push(tex);
                app.ui.selected_texture = Some(uuid);
                app.texture_rev += 1;
                app.mark_dirty();
                app.toast("Added blank texture");
            }
        });
    });
    ui.add_space(4.0);
    let mut select: Option<String> = None;
    let mut remove: Option<usize> = None;
    for (i, t) in app.project.textures.iter().enumerate() {
        let selected = app.ui.selected_texture.as_deref() == Some(t.uuid.as_str());
        egui::Frame::new()
            .fill(if selected { theme::ACCENT_DIM } else { theme::BG_PANEL_ALT })
            .corner_radius(egui::CornerRadius::same(4))
            .inner_margin(egui::Margin::same(6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&t.name).strong().size(12.5));
                        ui.label(RichText::new(format!("{}x{} px  |  uv {}x{}", t.width, t.height, t.uv_width, t.uv_height)).color(theme::TEXT_DIM).size(10.5));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if app.project.textures.len() > 1 && ui.small_button("Remove").clicked() {
                            remove = Some(i);
                        }
                        if ui.small_button("Select").clicked() {
                            select = Some(t.uuid.clone());
                        }
                    });
                });
            });
        ui.add_space(3.0);
    }
    if let Some(uuid) = select {
        app.ui.selected_texture = Some(uuid);
    }
    if let Some(i) = remove {
        app.remove_texture(i);
    }

    ui.add_space(6.0);
    ui.separator();
    ui.horizontal(|ui| {
        if ui.button("Load PNG...").clicked() {
            if let Some(path) = rfd::FileDialog::new().add_filter("PNG image", &["png"]).pick_file() {
                app.load_texture_png(&path);
            }
        }
        if ui.button("Save PNG...").clicked() {
            if let Some(path) = rfd::FileDialog::new().add_filter("PNG image", &["png"]).save_file() {
                let path = if path.extension().is_none() { path.with_extension("png") } else { path };
                app.save_texture_png(&path);
            }
        }
    });
    ui.label(RichText::new("Use the UV / texture panel below the viewport to paint and pick colors.").color(theme::TEXT_DIM).size(10.5));
    ui.add_space(6.0);
    ui.label(RichText::new("EXPORT").strong().color(theme::ACCENT).size(12.0));
    ui.horizontal(|ui| {
        if ui.button("Export .cpmproject").clicked() {
            app.export_as_dialog("cpmproject");
        }
        if ui.button("Export .bbmodel").clicked() {
            app.export_as_dialog("bbmodel");
        }
    });
    ui.label(RichText::new("Exporting keeps every CPM property, animation, description and extra file intact.").color(theme::TEXT_DIM).size(10.5));
}
