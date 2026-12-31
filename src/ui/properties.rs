//! Right sidebar top panel: Blockbench-style properties tabs (Transform /
//! Element, Project, Textures, Paint).

use std::ops::RangeInclusive;

use eframe::egui::{self, Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Response, Sense, Stroke, Vec2};

use crate::app::RustbenchApp;
use crate::model::{Cube, FACE_NAMES, Format, Group, Node, Texture, new_store_id, new_uuid};
use crate::ui::{RightTab, animations, theme as t};

#[derive(Clone, Copy)]
enum Ico {
    Mi(&'static str),
}

impl Ico {
    fn draw(self, ui: &mut egui::Ui, tip: &str) -> Response {
        match self {
            Ico::Mi(g) => t::icon_button_ex(ui, g, &t::material(), 16.0, tip, false, true, 26.0),
        }
    }
}

fn label_galley(ui: &mut egui::Ui, text: &str) {
    let color = if ui.is_enabled() { t::TEXT } else { t::TEXT_SUBTLE };
    ui.label(egui::RichText::new(text).color(color).size(12.5));
}

fn field_width(ui: &egui::Ui, icons: usize) -> f32 {
    let avail = ui.available_width();
    let icons_w = icons as f32 * 28.0;
    ((avail - icons_w - 10.0) / 3.0).clamp(44.0, 110.0)
}

/// One labelled vector row with optional action icons at the right of the
/// field line. Returns (changed, clicked icon index).
fn axis_row(
    ui: &mut egui::Ui,
    label: &str,
    v: &mut [f32; 3],
    speed: f64,
    range: RangeInclusive<f32>,
    decimals: usize,
    icons: &[Ico],
) -> (bool, Option<usize>) {
    ui.add_space(3.0);
    label_galley(ui, label);
    ui.add_space(1.0);
    let w = field_width(ui, icons.len());
    let mut changed = false;
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (i, axis) in [t::AXIS_X, t::AXIS_Y, t::AXIS_Z].into_iter().enumerate() {
            if t::num_field(ui, &mut v[i], w, speed, range.clone(), decimals, Some(axis)).changed() {
                changed = true;
            }
        }
        for (idx, ico) in icons.iter().enumerate() {
            if ico.draw(ui, "Action").clicked() {
                clicked = Some(idx);
            }
        }
    });
    (changed, clicked)
}

fn vec2_row(ui: &mut egui::Ui, label: &str, v: &mut [f32; 2], speed: f64, decimals: usize, icons: &[Ico]) -> (bool, Option<usize>) {
    ui.add_space(3.0);
    label_galley(ui, label);
    ui.add_space(1.0);
    let mut changed = false;
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let w = 88.0;
        if t::num_field(ui, &mut v[0], w, speed, -512.0..=512.0, decimals, Some(t::AXIS_U)).changed() {
            changed = true;
        }
        if t::num_field(ui, &mut v[1], w, speed, -512.0..=512.0, decimals, Some(t::AXIS_V)).changed() {
            changed = true;
        }
        for (idx, ico) in icons.iter().enumerate() {
            if ico.draw(ui, "Action").clicked() {
                clicked = Some(idx);
            }
        }
    });
    (changed, clicked)
}

fn toggle_chip(ui: &mut egui::Ui, label: &str, value: &mut bool, tip: &str) -> bool {
    let active = *value;
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), FontId::proportional(12.5), t::TEXT);
    let w = (galley.size().x + 18.0).max(30.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 25.0), Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter();
    if active {
        p.rect_filled(rect, CornerRadius::same(4), if hovered { t::ACCENT_HOVER } else { t::ACCENT });
    } else if hovered {
        p.rect_filled(rect, CornerRadius::same(4), t::BG_HOVER);
    } else {
        p.rect_filled(rect, CornerRadius::same(4), t::BG_ELEVATED);
    }
    let color = if active { t::ACCENT_TEXT } else { t::TEXT };
    p.text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(12.5), color);
    let resp = if tip.is_empty() { resp } else { resp.on_hover_text(tip) };
    if resp.clicked() {
        *value = !*value;
        return true;
    }
    false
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

fn combo<T: PartialEq + Clone>(ui: &mut egui::Ui, id: &str, current: T, options: &[(T, &str)], width: f32) -> (T, bool) {
    let text = options
        .iter()
        .find(|(v, _)| v == &current)
        .map(|(_, l)| (*l).to_string())
        .unwrap_or_else(|| "-".to_string());
    let mut chosen = current.clone();
    let mut changed = false;
    egui::ComboBox::from_id_salt(id).selected_text(text).width(width).show_ui(ui, |ui| {
        for (v, l) in options {
            if ui.selectable_value(&mut chosen, v.clone(), *l).changed() {
                changed = true;
            }
        }
    });
    (chosen, changed)
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

pub fn show(app: &mut RustbenchApp, ui: &mut egui::Ui, _ctx: &egui::Context) {
    // ---- panel header tabs ------------------------------------------------
    let (elem_label, elem_width) = match app.mode {
        crate::app::EditorMode::Paint => ("PAINT", 62.0),
        _ => ("TRANSFORM", 98.0),
    };
    let header_h = 36.0;
    let full = ui.available_rect_before_wrap();
    let header_rect = Rect::from_min_size(full.min, Vec2::new(full.width(), header_h));
    ui.painter().rect_filled(header_rect, CornerRadius::ZERO, t::BG_BACK);
    let mut x = header_rect.left();
    // The selected tab gets the panel background so it visually connects to the body.
    let mut tabs = vec![(RightTab::Element, elem_label, elem_width), (RightTab::Project, "PROJECT", 78.0), (RightTab::Textures, "TEXTURES", 86.0)];
    if app.ui.right_tab == RightTab::Animations {
        tabs.push((RightTab::Animations, "ANIMATIONS", 96.0));
    }
    // Four tabs do not fit the default panel width at 13 px; shrink the strip
    // to the text widths so the last tab is not clipped by the panel edge.
    let compact = tabs.len() > 3;
    let (font_size, pad_left) = if compact { (11.5, 8.0) } else { (13.0, 10.0) };
    let natural: Vec<f32> = tabs
        .iter()
        .map(|(tab, label, w)| {
            if compact {
                let title = if app.ui.right_tab == *tab { label.chars().count() + 2 } else { label.chars().count() };
                (pad_left + title as f32 * font_size * 0.62 + 6.0).max(40.0)
            } else {
                *w
            }
        })
        .collect();
    let natural_sum: f32 = natural.iter().sum();
    let fit = if compact { ((header_rect.width() - 22.0) / natural_sum).min(1.0) } else { 1.0 };
    let widths: Vec<f32> = natural.iter().map(|w| w * fit).collect();
    for ((tab, label, _), w) in tabs.into_iter().zip(widths) {
        let r = Rect::from_min_size(Pos2::new(x, header_rect.top()), Vec2::new(w, header_h));
        let resp = ui.interact(r, ui.scope_id().with(("right_tab", label)), Sense::click());
        let selected = app.ui.right_tab == tab;
        let p = ui.painter();
        if selected {
            let rr = Rect::from_min_max(r.min, r.max + Vec2::new(0.0, 2.0));
            p.rect_filled(rr, CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 }, t::BG_UI);
            // Blockbench-style accent bar at the leading edge of the active tab.
            let bar = Rect::from_min_size(Pos2::new(r.left() + 3.0, r.top() + 6.0), Vec2::new(3.0, header_h - 12.0));
            p.rect_filled(bar, CornerRadius::same(2), t::ACCENT);
            p.text(
                Pos2::new(r.left() + pad_left, r.center().y),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(font_size),
                t::TEXT_LIGHT,
            );
            // Kebab menu next to the selected tab title.
            if !compact {
                p.text(
                    Pos2::new(r.left() + 12.0 + label.chars().count() as f32 * 7.8 + 9.0, r.center().y),
                    Align2::CENTER_CENTER,
                    t::mi::MORE_VERT,
                    FontId::new(15.0, t::material()),
                    t::TEXT_SUBTLE,
                );
            }
        } else {
            let col = if resp.hovered() { t::TEXT } else { t::TEXT_SUBTLE };
            p.text(
                Pos2::new(r.left() + pad_left, r.center().y),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(font_size),
                col,
            );
        }
        if resp.clicked() {
            app.ui.right_tab = tab;
        }
        x += w;
    }
    // Far right chevron.
    ui.painter().text(
        Pos2::new(header_rect.right() - 14.0, header_rect.center().y),
        Align2::CENTER_CENTER,
        t::mi::EXPAND_MORE,
        FontId::new(18.0, t::material()),
        t::TEXT_SUBTLE,
    );
    ui.allocate_rect(header_rect, Sense::hover());

    // ---- panel body -------------------------------------------------------
    egui::ScrollArea::vertical()
        .id_salt("right_props_scroll")
        .auto_shrink([false; 2])
        .show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: 10, right: 10, top: 6, bottom: 10 }).show(ui, |ui| match app.ui.right_tab {
                RightTab::Element => match app.mode {
                    crate::app::EditorMode::Paint => paint_tab(app, ui),
                    _ => element_tab(app, ui),
                },
                RightTab::Project => project_tab(app, ui),
                RightTab::Textures => textures_tab(app, ui),
                RightTab::Animations => animations::tab(app, ui),
            });
        });
}

// ---------------------------------------------------------------------------
// Element tab
// ---------------------------------------------------------------------------

fn element_tab(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    let Some(sel) = app.selection.clone() else {
        empty_element_tab(app, ui);
        return;
    };
    match sel {
        Node::Cube(id) => cube_props(app, ui, &id),
        Node::Group(id) => group_props(app, ui, &id),
    }
}

fn empty_element_tab(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Nothing selected").color(t::TEXT_LIGHT).size(16.0));
    ui.add_space(2.0);
    ui.label(egui::RichText::new("Click a cube or group in the viewport or outliner to edit it.").color(t::TEXT_SUBTLE).size(12.5));
    ui.add_space(12.0);
    t::section(ui, "PROJECT SUMMARY");
    let p = &app.project;
    let rows: Vec<(&str, String)> = vec![
        ("Name", p.name.clone()),
        ("Format", if p.format == Format::Cpm { "CPM project".into() } else { "Free project".into() }),
        ("Resolution", format!("{} x {}", p.texture_width, p.texture_height)),
        ("Cubes", p.cubes.len().to_string()),
        ("Groups", p.groups.len().to_string()),
        ("Root parts", p.root.len().to_string()),
        ("Textures", p.textures.len().to_string()),
        ("CPM animations", p.cpm.animations.len().to_string()),
        ("Skin type", if p.cpm.skin_type.eq_ignore_ascii_case("slim") { "Slim (Alex)".into() } else { "Classic (Steve)".into() }),
    ];
    for (k, v) in rows {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(k).color(t::TEXT_SUBTLE).size(12.5));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(egui::RichText::new(v).color(t::TEXT_LIGHT).size(12.5));
            });
        });
        ui.add_space(2.0);
    }
    ui.add_space(10.0);
    ui.label(
        egui::RichText::new("Tip: press F to focus the selection. Ctrl+click toggles elements in a multi-selection.")
            .color(t::TEXT_SUBTLE)
            .size(11.5),
    );
}

fn cube_props(app: &mut RustbenchApp, ui: &mut egui::Ui, id: &str) {
    let Some(ci) = app.project.cubes.iter().position(|c| c.uuid == id) else {
        app.selection = None;
        return;
    };
    let mut c: Cube = app.project.cubes[ci].clone();
    let mut changed = false;
    let textures: Vec<(String, String)> = app.project.textures.iter().map(|t| (t.uuid.clone(), t.name.clone())).collect();

    // ---- name / identity ---------------------------------------------------
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        t::badge(ui, "CUBE", t::ACCENT);
        if t::text_input(ui, &mut c.name, 0.0, "Cube name").changed() {
            changed = true;
        }
    });
    ui.add_space(4.0);

    // ---- transform ---------------------------------------------------------
    let kebab = [Ico::Mi(t::mi::MORE_VERT)];
    let (ch, _) = axis_row(ui, "Position", &mut c.from, 0.25, -512.0..=512.0, 2, &kebab);
    changed |= ch;

    let mut size = c.size();
    let (ch, _) = axis_row(ui, "Size", &mut size, 0.25, 0.0..=512.0, 2, &kebab);
    if ch {
        c.to = [c.from[0] + size[0], c.from[1] + size[1], c.from[2] + size[2]];
        changed = true;
    }

    let pivot_icons = [Ico::Mi(t::mi::CENTER_FOCUS), Ico::Mi(t::mi::MORE_VERT)];
    let (ch, ico) = axis_row(ui, "Pivot Point", &mut c.origin, 0.25, -512.0..=512.0, 2, &pivot_icons);
    changed |= ch;
    if ico == Some(0) {
        c.origin = [(c.from[0] + c.to[0]) * 0.5, (c.from[1] + c.to[1]) * 0.5, (c.from[2] + c.to[2]) * 0.5];
        changed = true;
    }

    let (ch, _) = axis_row(ui, "Rotation", &mut c.rotation, 1.0, -360.0..=360.0, 2, &kebab);
    changed |= ch;

    // Inflate single field.
    ui.add_space(3.0);
    label_galley(ui, "Inflate");
    ui.add_space(1.0);
    ui.horizontal(|ui| {
        let mut inflate = c.inflate;
        if t::num_field(ui, &mut inflate, 90.0, 0.05, -16.0..=16.0, 3, None).changed() {
            c.inflate = inflate;
            changed = true;
        }
    });

    // ---- toggles -----------------------------------------------------------
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        if toggle_chip(ui, "Box UV", &mut c.box_uv, "Use Box UV mapping") {
            if c.box_uv {
                // Convert per-face UVs to a matching box UV offset.
                let eff = c.effective_uvs();
                c.faces[0].uv = eff[0];
            }
            changed = true;
        }
        if toggle_chip(ui, "Mirror UV", &mut c.mirror_uv, "Mirror the UV layout") {
            changed = true;
        }
        if toggle_chip(ui, "Visible", &mut c.visibility, "Show this cube in the editor and game") {
            changed = true;
        }
        if toggle_chip(ui, "Export", &mut c.export, "Include in exported project") {
            changed = true;
        }
        if toggle_chip(ui, "Shade", &mut c.shade, "Directional shading") {
            changed = true;
        }
        let mut locked = app.ui.locked.contains(id);
        if toggle_chip(ui, "Locked", &mut locked, "Prevent editing this cube") {
            if locked {
                app.ui.locked.insert(id.to_string());
            } else {
                app.ui.locked.remove(id);
            }
        }
    });

    // ---- UV ----------------------------------------------------------------
    t::section(ui, "UV");
    let (ch, _) = vec2_row(ui, "UV Offset", &mut c.uv_offset, 0.25, 2, &kebab);
    changed |= ch;
    ui.horizontal(|ui| {
        label_galley(ui, "Autouv");
        let mut au = c.autouv as f32;
        if t::num_field(ui, &mut au, 60.0, 0.1, 0.0..=4.0, 0, None).changed() {
            c.autouv = au.round() as i32;
            changed = true;
        }
    });

    ui.add_space(4.0);
    label_galley(ui, "Face");
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for i in 0..6 {
            let sel = app.ui.selected_face == i;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(38.0, 25.0), Sense::click());
            let p = ui.painter();
            if sel {
                p.rect_filled(rect, CornerRadius::same(4), t::ACCENT);
            } else if resp.hovered() {
                p.rect_filled(rect, CornerRadius::same(4), t::BG_HOVER);
            } else {
                p.rect_filled(rect, CornerRadius::same(4), t::BG_ELEVATED);
            }
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                face_letter(i),
                FontId::proportional(13.0),
                if sel { t::ACCENT_TEXT } else { t::TEXT },
            );
            let resp = resp.on_hover_text(FACE_NAMES[i]);
            if resp.clicked() {
                app.ui.selected_face = i;
            }
        }
    });
    ui.add_space(4.0);
    let fi = app.ui.selected_face.min(5);
    let eff = c.effective_uvs();
    {
        let face = &mut c.faces[fi];
        ui.horizontal(|ui| {
            label_galley(ui, "Texture");
            let options: Vec<(Option<String>, &str)> = std::iter::once((None, "(none)"))
                .chain(textures.iter().map(|(tid, name)| (Some(tid.clone()), name.as_str())))
                .collect();
            let (nv, ch) = combo(ui, "face_texture_combo", face.texture.clone(), &options, 150.0);
            if ch {
                face.texture = nv;
                changed = true;
            }
        });
        ui.horizontal(|ui| {
            let mut enabled = face.enabled;
            if toggle_chip(ui, "Face Enabled", &mut enabled, "Render this face") {
                face.enabled = enabled;
                changed = true;
            }
            let rot_opts = [(0, "0 deg"), (90, "90 deg"), (180, "180 deg"), (270, "270 deg")];
            let (nv, ch) = combo(ui, "face_rot_combo", face.rotation, &rot_opts, 84.0);
            if ch {
                face.rotation = nv;
                changed = true;
            }
        });
        ui.add_space(2.0);
        if c.box_uv {
            ui.label(
                egui::RichText::new(format!(
                    "UV rect: {:.1}, {:.1}, {:.1}, {:.1} (computed from Box UV)",
                    eff[fi][0], eff[fi][1], eff[fi][2], eff[fi][3]
                ))
                .color(t::TEXT_SUBTLE)
                .size(11.0)
                .monospace(),
            );
        } else {
            label_galley(ui, "UV Rect");
            ui.add_space(1.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                let cols = [t::AXIS_X, t::AXIS_Y, t::AXIS_Z, t::AXIS_Y];
                let mut rect_v = face.uv;
                let w = ((ui.available_width() - 12.0) / 4.0).clamp(40.0, 80.0);
                for k in 0..4 {
                    if t::num_field(ui, &mut rect_v[k], w, 0.25, -512.0..=512.0, 2, Some(cols[k])).changed() {
                        changed = true;
                    }
                }
                face.uv = rect_v;
            });
        }
    }

    // ---- CPM ---------------------------------------------------------------
    t::section(ui, "CPM");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        if toggle_chip(ui, "Glow", &mut c.glow, "CPM glow effect: renders full-bright") {
            changed = true;
        }
        if toggle_chip(ui, "Extrude", &mut c.extrude, "CPM extrude effect") {
            changed = true;
        }
        let mut recolor = c.recolor.is_some();
        if toggle_chip(ui, "Recolor", &mut recolor, "CPM recolor effect") {
            c.recolor = if recolor { Some(c.recolor.unwrap_or(0xFFFFFF)) } else { None };
            changed = true;
        }
        if c.is_color_cube() {
            t::badge(ui, "COLOR CUBE", t::ACCENT);
        }
    });
    if let Some(rgb) = c.recolor {
        ui.horizontal(|ui| {
            let mut col = [
                ((rgb >> 16) & 0xFF) as f32 / 255.0,
                ((rgb >> 8) & 0xFF) as f32 / 255.0,
                (rgb & 0xFF) as f32 / 255.0,
            ];
            ui.label(egui::RichText::new("Filter color").color(t::TEXT_SUBTLE).size(12.0));
            if ui.color_edit_button_rgb(&mut col).changed() {
                let r = (col[0].clamp(0.0, 1.0) * 255.0).round() as i32;
                let g = (col[1].clamp(0.0, 1.0) * 255.0).round() as i32;
                let b = (col[2].clamp(0.0, 1.0) * 255.0).round() as i32;
                c.recolor = Some((r << 16) | (g << 8) | b);
                changed = true;
            }
            ui.label(egui::RichText::new(format!("#{:06X}", c.recolor.unwrap_or(0))).monospace().size(11.0).color(t::TEXT_SUBTLE));
        });
    }
    if c.extrude {
        let mut ed = c.extrude_data.unwrap_or((0, 0, 1));
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Extrude UV").color(t::TEXT_SUBTLE).size(12.0));
            let mut ch = false;
            let mut u = ed.0 as f32;
            let mut v = ed.1 as f32;
            let mut s = ed.2 as f32;
            ch |= t::num_field(ui, &mut u, 54.0, 0.25, -256.0..=256.0, 2, Some(t::AXIS_U)).changed();
            ch |= t::num_field(ui, &mut v, 54.0, 0.25, -256.0..=256.0, 2, Some(t::AXIS_V)).changed();
            ch |= t::num_field(ui, &mut s, 54.0, 0.05, 1.0..=64.0, 2, None).changed();
            if ch {
                ed = (u.round() as i32, v.round() as i32, s.round() as i32);
                c.extrude_data = Some(ed);
                changed = true;
            }
        });
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Store ID").color(t::TEXT_SUBTLE).size(12.0));
        ui.label(egui::RichText::new(c.store_id.to_string()).monospace().size(11.5).color(t::TEXT));
        if ui.small_button("Regenerate").on_hover_text("Assign a new CPM storeID (breaks animation links)").clicked() {
            c.store_id = new_store_id();
            changed = true;
        }
    });
    if !c.cpm_has_texture {
        ui.label(egui::RichText::new("Exported without texture data (CPM color cube).").color(t::TEXT_SUBTLE).size(11.0));
    }

    if changed {
        app.commit_change();
        app.project.cubes[ci] = c;
        app.anim_rev += 1;
        app.scene_rev += 1;
    }
}

fn group_props(app: &mut RustbenchApp, ui: &mut egui::Ui, id: &str) {
    let Some(gi) = app.project.groups.iter().position(|g| g.uuid == id) else {
        app.selection = None;
        return;
    };
    let mut g: Group = app.project.groups[gi].clone();
    let mut changed = false;

    let mut candidates: Vec<(Option<String>, String)> = vec![(None, "(none)".to_string())];
    for other in &app.project.groups {
        if other.uuid == g.uuid {
            continue;
        }
        if app.project.is_ancestor(&g.uuid, &Node::Group(other.uuid.clone())) {
            continue;
        }
        candidates.push((Some(other.uuid.clone()), other.name.clone()));
    }
    let child_count = g.children.len();
    let is_root = app.project.parent_of(&Node::Group(g.uuid.clone())).is_none();

    ui.add_space(2.0);
    ui.horizontal(|ui| {
        t::badge(ui, if is_root { "ROOT PART" } else { "GROUP" }, t::WARN);
        if t::text_input(ui, &mut g.name, 0.0, "Group name").changed() {
            changed = true;
        }
    });
    ui.label(
        egui::RichText::new(format!("{child_count} children  |  storeID {}", g.store_id))
            .color(t::TEXT_SUBTLE)
            .size(10.5)
            .monospace(),
    );
    ui.add_space(6.0);

    let kebab = [Ico::Mi(t::mi::MORE_VERT)];
    let (ch, _) = axis_row(ui, "Pivot Point", &mut g.origin, 0.25, -512.0..=512.0, 2, &kebab);
    changed |= ch;
    let (ch, _) = axis_row(ui, "Rotation", &mut g.rotation, 1.0, -360.0..=360.0, 2, &kebab);
    changed |= ch;

    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        if toggle_chip(ui, "Visible", &mut g.visibility, "Show in editor") {
            changed = true;
        }
        if toggle_chip(ui, "Export", &mut g.export, "Include in exported project") {
            changed = true;
        }
        if toggle_chip(ui, "Hidden", &mut g.hidden, "CPM hidden effect (cpm_hidden)") {
            changed = true;
        }
        if toggle_chip(ui, "No vanilla anim", &mut g.disable_vanilla_anim, "CPM disableVanillaAnim") {
            changed = true;
        }
        let mut locked = app.ui.locked.contains(id);
        if toggle_chip(ui, "Locked", &mut locked, "Prevent editing this group") {
            if locked {
                app.ui.locked.insert(id.to_string());
            } else {
                app.ui.locked.remove(id);
            }
        }
    });

    t::section(ui, "CPM");
    ui.horizontal(|ui| {
        label_galley(ui, "Copy transform");
        let opts: Vec<(Option<String>, &str)> = candidates.iter().map(|(u, n)| (u.clone(), n.as_str())).collect();
        let (nv, ch) = combo(ui, "copy_transform_combo", g.copy_transform.clone(), &opts, 150.0);
        if ch {
            g.copy_transform = nv;
            changed = true;
        }
    });
    ui.horizontal(|ui| {
        label_galley(ui, "Item renderer");
        let mut ir = g.item_renderer.clone().unwrap_or_default();
        if t::text_input(ui, &mut ir, 150.0, "e.g. head, left_hand").changed() {
            let trimmed = ir.trim().to_string();
            g.item_renderer = if trimmed.is_empty() { None } else { Some(trimmed) };
            changed = true;
        }
    });
    ui.label(
        egui::RichText::new("Copy transform copies the source part's position and rotation at runtime in CPM.")
            .color(t::TEXT_SUBTLE)
            .size(11.0),
    );
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Store ID").color(t::TEXT_SUBTLE).size(12.0));
        ui.label(egui::RichText::new(g.store_id.to_string()).monospace().size(11.5));
        if ui.small_button("Regenerate").clicked() {
            g.store_id = new_store_id();
            changed = true;
        }
    });

    if changed {
        app.commit_change();
        app.project.groups[gi] = g;
        app.anim_rev += 1;
        app.scene_rev += 1;
    }
}

// ---------------------------------------------------------------------------
// Paint tab
// ---------------------------------------------------------------------------

fn paint_tab(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    use crate::app::PaintTool;

    ui.add_space(4.0);
    ui.label(egui::RichText::new("PAINT BRUSH").color(t::TEXT_SUBTLE).size(12.0));
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        for (tool, glyph, fam, tip) in [
            (PaintTool::Paint, t::fa::PAINTBRUSH, t::fa(), "Pencil"),
            (PaintTool::Erase, t::fa::ERASER, t::fa(), "Eraser"),
            (PaintTool::Fill, t::fa::FILL_DRIP, t::fa(), "Bucket Fill"),
            (PaintTool::Pick, t::fa::EYEDROPPER, t::fa(), "Color Picker"),
        ] {
            if t::icon_button_ex(ui, glyph, &fam, 15.0, tip, app.ui.tex_tool == tool, true, 44.0).clicked() {
                app.ui.tex_tool = tool;
            }
        }
    });

    t::section(ui, "COLOR");
    ui.horizontal(|ui| {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(64.0, 34.0), Sense::click());
        let c = app.ui.tex_color;
        let col = Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8);
        ui.painter().rect_filled(rect, CornerRadius::same(5), col);
        ui.painter().rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0, t::BORDER), egui::StrokeKind::Inside);
        if resp.clicked() {
            app.ui.paint_color_popup = !app.ui.paint_color_popup;
        }
        ui.color_edit_button_rgb(&mut app.ui.tex_color).on_hover_text("Open color picker");
        if app.ui.paint_color_popup {
            ui.label(egui::RichText::new("Use the swatch to pick a color").color(t::TEXT_SUBTLE).size(11.0));
        }
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let mut rgb = [
            (app.ui.tex_color[0] * 255.0).round() as i32,
            (app.ui.tex_color[1] * 255.0).round() as i32,
            (app.ui.tex_color[2] * 255.0).round() as i32,
        ];
        let before = rgb;
        for (i, axis) in [t::AXIS_X, t::AXIS_Y, t::AXIS_Z].into_iter().enumerate() {
            let mut f = rgb[i] as f32;
            if t::num_field(ui, &mut f, 80.0, 0.5, 0.0..=255.0, 0, Some(axis)).changed() {
                rgb[i] = f.round().clamp(0.0, 255.0) as i32;
            }
        }
        if rgb != before {
            app.ui.tex_color = [rgb[0] as f32 / 255.0, rgb[1] as f32 / 255.0, rgb[2] as f32 / 255.0];
        }
    });

    t::section(ui, "BRUSH");
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Size").color(t::TEXT_SUBTLE).size(12.0));
        let mut brush = app.ui.tex_brush as f32;
        if t::num_field(ui, &mut brush, 68.0, 0.25, 1.0..=64.0, 0, None).changed() {
            app.ui.tex_brush = brush.round().clamp(1.0, 64.0) as u32;
        }
        ui.label(egui::RichText::new("px").color(t::TEXT_SUBTLE).size(12.0));
    });
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Opacity").color(t::TEXT_SUBTLE).size(12.0));
        let mut alpha = app.ui.tex_alpha * 100.0;
        if t::num_field(ui, &mut alpha, 68.0, 0.5, 0.0..=100.0, 0, None).changed() {
            app.ui.tex_alpha = (alpha / 100.0).clamp(0.0, 1.0);
        }
        ui.label(egui::RichText::new("%").color(t::TEXT_SUBTLE).size(12.0));
    });
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        if toggle_chip(ui, "Mirror Painting", &mut app.ui.tex_mirror, "Mirror brush strokes across the texture") {}
        if toggle_chip(ui, "Pixel Grid", &mut app.ui.tex_show_grid, "Show pixel grid on the canvas") {}
        if toggle_chip(ui, "UV Overlay", &mut app.ui.tex_show_uv, "Show UV layout overlay") {}
    });

    t::section(ui, "IMAGE");
    ui.horizontal_wrapped(|ui| {
        if ui.button("Flip X").clicked() {
            app.apply_texture_operation("flip_x");
        }
        if ui.button("Flip Y").clicked() {
            app.apply_texture_operation("flip_y");
        }
        if ui.button("Rotate CW").clicked() {
            app.apply_texture_operation("rotate_cw");
        }
        if ui.button("Rotate CCW").clicked() {
            app.apply_texture_operation("rotate_ccw");
        }
        if ui.button("Invert").clicked() {
            app.apply_texture_operation("invert");
        }
        if ui.button("Grayscale").clicked() {
            app.apply_texture_operation("grayscale");
        }
        if ui.button("Clear").clicked() {
            app.apply_texture_operation("clear");
        }
    });
    if app.project.textures.len() >= 2 && ui.button("Pack Atlas (merge all textures)").clicked() {
        app.pack_atlas();
    }
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new("Left click paints, Alt picks a color, Shift draws straight lines. Mirror painting mirrors across the texture center.")
            .color(t::TEXT_SUBTLE)
            .size(11.5),
    );
}

// ---------------------------------------------------------------------------
// Project tab
// ---------------------------------------------------------------------------

fn project_tab(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    ui.add_space(6.0);
    let mut p = app.project.clone();
    let mut changed = false;
    let mut resize_req = false;
    t::section(ui, "PROJECT");
    ui.horizontal(|ui| {
        label_galley(ui, "Name");
        if t::text_input(ui, &mut p.name, 170.0, "Project name").changed() {
            changed = true;
        }
    });
    ui.horizontal(|ui| {
        label_galley(ui, "Format");
        ui.label(
            egui::RichText::new(if p.format == Format::Cpm { "CPM (.cpmproject)" } else { "Free (.bbmodel)" })
                .color(t::TEXT_LIGHT)
                .size(12.5),
        );
    });
    ui.horizontal(|ui| {
        label_galley(ui, "Resolution");
        ui.label(egui::RichText::new(format!("{} x {}", p.texture_width, p.texture_height)).color(t::TEXT_LIGHT).size(12.5));
        if ui.small_button("Resize...").on_hover_text("Resize the project texture (skin)").clicked() {
            resize_req = true;
        }
    });
    ui.horizontal(|ui| {
        label_galley(ui, "Box UV");
        if toggle_chip(ui, if p.box_uv { "Enabled" } else { "Disabled" }, &mut p.box_uv, "Default Box UV for new cubes") {}
        // keep bool round-trip
    });
    ui.label(
        egui::RichText::new("Use Resize to change the texture resolution (scale keeps UVs aligned, canvas keeps UVs).")
            .color(t::TEXT_SUBTLE)
            .size(11.0),
    );
    if resize_req {
        // Select the default/skin texture, then open the resize dialog.
        let default_idx = app
            .project
            .textures
            .iter()
            .position(|t| t.name.eq_ignore_ascii_case("skin"))
            .or(if app.project.textures.is_empty() { None } else { Some(0) });
        if let Some(ti) = default_idx {
            app.ui.selected_texture = Some(app.project.textures[ti].uuid.clone());
            app.open_resize_texture_dialog();
        }
    }

    ui.add_space(8.0);
    t::section(ui, "CPM SETTINGS");
    let before_skin = app.project.cpm.skin_type.clone();
    let mut cpm = app.project.cpm.clone();
    ui.horizontal(|ui| {
        label_galley(ui, "Skin type");
        let (nv, ch) = combo(
            ui,
            "skin_type_combo",
            if cpm.skin_type.eq_ignore_ascii_case("slim") { "slim".to_string() } else { "default".to_string() },
            &[("default".to_string(), "Classic (Steve)"), ("slim".to_string(), "Slim (Alex)")],
            150.0,
        );
        if ch {
            cpm.skin_type = nv;
        }
    });
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        toggle_chip(ui, "Hide head if skull", &mut cpm.hide_head_if_skull, "cpm_hide_head_if_skull");
        toggle_chip(ui, "Remove armor offset", &mut cpm.remove_armor_offset, "cpm_remove_armor_offset");
        toggle_chip(ui, "Remove bed offset", &mut cpm.remove_bed_offset, "cpm_remove_bed_offset");
        toggle_chip(ui, "Invisible glow", &mut cpm.invis_glow, "cpm_invis_glow");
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
        app.title_dirty = true;
    }

    ui.add_space(8.0);
    t::section(ui, "STATISTICS");
    let p = &app.project;
    let stats: [(&str, String); 8] = [
        ("Cubes", p.cubes.len().to_string()),
        ("Groups", p.groups.len().to_string()),
        ("Root parts", p.root.len().to_string()),
        ("Textures", p.textures.len().to_string()),
        ("CPM animations", p.cpm.animations.len().to_string()),
        ("Blockbench animations", p.animations.len().to_string()),
        ("Preserved extra files", p.cpm.extra_files.len().to_string()),
        ("Undo steps", app.undo_stack.len().to_string()),
    ];
    for (k, v) in stats {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(k).color(t::TEXT_SUBTLE).size(12.5));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(egui::RichText::new(v).color(t::TEXT_LIGHT).size(12.5));
            });
        });
        ui.add_space(1.0);
    }
}

// ---------------------------------------------------------------------------
// Textures tab
// ---------------------------------------------------------------------------

fn textures_tab(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if t::icon_button(ui, t::mi::ADD, &t::material(), 17.0, "Add blank texture").clicked() {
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
        if t::icon_button(ui, t::fa::IMAGE, &t::fa(), 14.0, "Load texture from PNG...").clicked() {
            if let Some(path) = rfd::FileDialog::new().add_filter("PNG image", &["png"]).pick_file() {
                app.load_texture_png(&path);
            }
        }
        let has_tex = app.selected_texture_index().is_some();
        if t::icon_button_ex(
            ui,
            t::mi::PHOTO_SIZE_SELECT_LARGE,
            &t::material(),
            15.0,
            "Resize texture...",
            false,
            has_tex,
            28.0,
        )
        .clicked()
        {
            app.open_resize_texture_dialog();
        }
        let can_remove = app.project.textures.len() > 1 && app.selected_texture_index().is_some();
        if t::icon_button_ex(ui, t::fa::TRASH, &t::fa(), 13.0, "Remove selected texture", false, can_remove, 28.0).clicked() {
            if let Some(i) = app.selected_texture_index() {
                app.remove_texture(i);
            }
        }
    });
    ui.add_space(4.0);
    let mut select: Option<String> = None;
    let mut remove: Option<usize> = None;
    let mut save_req: Option<String> = None;
    let mut resize_req = false;
    for (i, tex) in app.project.textures.iter().enumerate() {
        let selected = app.ui.selected_texture.as_deref() == Some(tex.uuid.as_str());
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 48.0), Sense::click());
        let p = ui.painter().clone();
        if selected {
            p.rect_filled(rect, CornerRadius::same(4), t::BG_SELECTED);
        } else if resp.hovered() {
            p.rect_filled(rect, CornerRadius::same(4), Color32::from_white_alpha(8));
        }
        // Thumbnail.
        let thumb = Rect::from_min_size(Pos2::new(rect.left() + 8.0, rect.top() + 8.0), Vec2::splat(32.0));
        draw_checker(&p, thumb, 8.0);
        if let Some((_, handle)) = app.ui.egui_textures.get(&tex.uuid) {
            p.image(handle.id(), thumb, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        } else {
            p.rect_filled(thumb, CornerRadius::same(2), Color32::from_rgb(60, 64, 74));
        }
        p.text(
            Pos2::new(rect.left() + 50.0, rect.center().y - 8.0),
            Align2::LEFT_CENTER,
            &tex.name,
            FontId::proportional(13.5),
            t::TEXT_LIGHT,
        );
        let scale = (tex.width / tex.uv_width.max(1)).max(1);
        p.text(
            Pos2::new(rect.left() + 50.0, rect.center().y + 9.0),
            Align2::LEFT_CENTER,
            format!("{} x {}px ({}x)", tex.width, tex.height, scale),
            FontId::proportional(11.0),
            t::TEXT_SUBTLE,
        );
        // Right icons.
        if app.project.textures.len() > 1 {
            let del_rect = Rect::from_center_size(Pos2::new(rect.right() - 18.0, rect.center().y), Vec2::splat(24.0));
            p.text(
                del_rect.center(),
                Align2::CENTER_CENTER,
                t::fa::TRASH,
                FontId::new(12.0, t::fa()),
                t::TEXT_SUBTLE,
            );
            if resp.clicked() && resp.interact_pointer_pos().map(|pos| del_rect.contains(pos)).unwrap_or(false) {
                remove = Some(i);
            }
        }
        if resp.clicked() && remove != Some(i) {
            select = Some(tex.uuid.clone());
        }
        resp.context_menu(|ui| {
            if t::menu_item(ui, "Select", "", true).clicked() {
                select = Some(tex.uuid.clone());
                ui.close();
            }
            if t::menu_item(ui, "Resize Texture...", "", true).clicked() {
                select = Some(tex.uuid.clone());
                resize_req = true;
                ui.close();
            }
            if t::menu_item(ui, "Save as PNG...", "", true).clicked() {
                save_req = Some(format!("{}.png", tex.name));
                ui.close();
            }
            if app.project.textures.len() > 1 && t::menu_item(ui, "Remove", "", true).clicked() {
                remove = Some(i);
                ui.close();
            }
        });
        ui.add_space(2.0);
    }
    if let Some(name) = save_req {
        if let Some(path) = rfd::FileDialog::new().set_file_name(name).add_filter("PNG image", &["png"]).save_file() {
            let path = if path.extension().is_none() { path.with_extension("png") } else { path };
            app.save_texture_png(&path);
        }
    }
    if let Some(uuid) = select {
        app.ui.selected_texture = Some(uuid);
    }
    if resize_req {
        app.open_resize_texture_dialog();
    }
    if let Some(i) = remove {
        app.remove_texture(i);
    }

    ui.add_space(8.0);
    t::section(ui, "EXPORT");
    ui.horizontal_wrapped(|ui| {
        if ui.button("Save PNG...").clicked() {
            if let Some(path) = rfd::FileDialog::new().add_filter("PNG image", &["png"]).save_file() {
                let path = if path.extension().is_none() { path.with_extension("png") } else { path };
                app.save_texture_png(&path);
            }
        }
        if ui.button("Export .cpmproject").clicked() {
            app.export_as_dialog("cpmproject");
        }
        if ui.button("Export .bbmodel").clicked() {
            app.export_as_dialog("bbmodel");
        }
    });
    ui.label(
        egui::RichText::new("Exporting keeps every CPM property, animation, description and extra file intact.")
            .color(t::TEXT_SUBTLE)
            .size(11.0),
    );
}

pub fn draw_checker(painter: &egui::Painter, rect: Rect, cell: f32) {
    painter.rect_filled(rect, CornerRadius::same(2), Color32::from_rgb(38, 42, 50));
    let cols = (rect.width() / cell).ceil() as i32;
    let rows = (rect.height() / cell).ceil() as i32;
    for ry in 0..rows {
        for cx in 0..cols {
            if (cx + ry) % 2 == 0 {
                continue;
            }
            let min = rect.min + Vec2::new(cx as f32 * cell, ry as f32 * cell);
            let max = (min + Vec2::splat(cell)).min(rect.max);
            painter.rect_filled(Rect::from_min_max(min, max), CornerRadius::ZERO, Color32::from_rgb(52, 57, 68));
        }
    }
}

// Keep clippy quiet about unused imports when features move between helpers.
#[allow(dead_code)]
fn _unused(_: FontFamily) {}
