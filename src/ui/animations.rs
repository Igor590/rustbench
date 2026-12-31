//! CPM animation UI: left animation list + keyframe list, right bone/keyframe
//! properties, right-panel tab and the bottom timeline dock.

use eframe::egui::{self, Align, Align2, Color32, CornerRadius, FontId, Layout, Pos2, Rect, Sense, Stroke, UiBuilder, Vec2};

use crate::anim::{CpmAnimKind, CpmAnimMeta, InterpKind, anim_meta, animated_regions};
use crate::app::{EditorMode, RustbenchApp};
use crate::model::{Node, Project};
use crate::ui::theme as t;

pub struct AnimInfo {
    pub name: String,
    pub file: String,
    pub duration: f32,
    pub frames: usize,
    pub looping: bool,
    pub additive: bool,
    pub meta: CpmAnimMeta,
}

/// Human-readable fallback name for CPM animation files without a `name`
/// field: strips the `v_` / `v_global_` prefix and the trailing UUID.
pub fn clean_file_stem(file: &str) -> String {
    crate::anim::clean_file_stem(file)
}

/// Parses a CPM animation into display info using the same classification as
/// the CPM editor (`v_` pose, `c_` custom pose, `g_` gesture/layer/value/setup/finish).
pub fn describe(file: &str, v: &serde_json::Value) -> AnimInfo {
    let meta = anim_meta(file, v);
    AnimInfo {
        name: meta.display_name.clone(),
        file: file.to_string(),
        duration: v.get("duration").and_then(|d| d.as_f64()).unwrap_or(1000.0).max(1.0) as f32,
        frames: v.get("frames").and_then(|f| f.as_array()).map(|a| a.len()).unwrap_or(0),
        looping: meta.looping,
        additive: meta.additive,
        meta,
    }
}

fn store_name(project: &Project, sid: i64) -> String {
    for g in &project.groups {
        if g.store_id == sid {
            return g.name.clone();
        }
    }
    for c in &project.cubes {
        if c.store_id == sid {
            return c.name.clone();
        }
    }
    format!("storeID {sid}")
}

/// Current selection's (storeID, display name).
fn selected_store(app: &RustbenchApp) -> Option<(i64, String)> {
    match app.selection.as_ref()? {
        Node::Cube(id) => app.project.cube(id).map(|c| (c.store_id, c.name.clone())),
        Node::Group(id) => app.project.group(id).map(|g| (g.store_id, g.name.clone())),
    }
}

/// Flattened list of keyframes `(storeID, frame)` of the selected animation.
pub fn keyframe_points(app: &RustbenchApp, anim_idx: usize) -> Vec<(i64, usize)> {
    let mut pts: Vec<(i64, usize)> = Vec::new();
    let Some((_, val)) = app.project.cpm.animations.get(anim_idx) else { return pts };
    let Some(frames) = val.get("frames").and_then(|f| f.as_array()) else { return pts };
    for (fi, fr) in frames.iter().enumerate() {
        if let Some(comps) = fr.get("components").and_then(|c| c.as_array()) {
            for comp in comps {
                if let Some(sid) = comp.get("storeID").and_then(|v| v.as_i64()) {
                    if !pts.contains(&(sid, fi)) {
                        pts.push((sid, fi));
                    }
                }
            }
        }
    }
    pts
}

// ---------------------------------------------------------------------------
// Animations tab (right panel properties -> Animations)
// ---------------------------------------------------------------------------

fn kind_color(kind: CpmAnimKind) -> Color32 {
    match kind {
        CpmAnimKind::Pose | CpmAnimKind::CustomPose => t::ACCENT,
        CpmAnimKind::ValueLayer | CpmAnimKind::Layer => Color32::from_rgb(196, 132, 46),
        CpmAnimKind::Gesture => Color32::from_rgb(58, 148, 104),
        CpmAnimKind::Setup | CpmAnimKind::Finish => Color32::from_rgb(132, 110, 190),
        CpmAnimKind::Unknown => Color32::from_rgb(110, 114, 126),
    }
}

pub fn tab(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    animations_view(app, ui, true);
}

/// Animation preview + CPM settings for the current selection only (used by
/// the Animate-mode ANIMATION side tab).
pub fn settings_panel(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    animations_view(app, ui, false);
}

fn animations_view(app: &mut RustbenchApp, ui: &mut egui::Ui, show_list: bool) {
    if show_list {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button("+ New animation").clicked() {
                app.add_cpm_animation();
            }
        });
    }
    let infos: Vec<AnimInfo> = app.project.cpm.animations.iter().map(|(f, v)| describe(f, v)).collect();
    if infos.is_empty() {
        ui.add_space(8.0);
        ui.label(egui::RichText::new("No CPM animations in this project.").color(t::TEXT_SUBTLE).size(12.5));
        ui.label(
            egui::RichText::new("CPM animations are read from the project's animations/ folder and exported back unchanged.")
                .color(t::TEXT_SUBTLE)
                .size(11.0),
        );
        return;
    }
    if show_list {
    ui.add_space(4.0);
    let mut select: Option<Option<usize>> = None;
    // Bound the list height so the selected animation's preview and CPM
    // settings stay reachable on projects with many animations.
    let max_list_h = (ui.available_height() * 0.40).clamp(110.0, 300.0);
    egui::ScrollArea::vertical()
        .id_salt("animations_tab_list")
        .max_height(max_list_h)
        .auto_shrink([false, true])
        .show(ui, |ui| {
    for (i, info) in infos.iter().enumerate() {
        let selected = app.anim.selected == Some(i);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::click());
        let p = ui.painter().clone();
        if selected {
            p.rect_filled(rect, CornerRadius::same(4), t::BG_SELECTED);
        } else if resp.hovered() {
            p.rect_filled(rect, CornerRadius::same(4), Color32::from_white_alpha(8));
        }
        p.text(
            Pos2::new(rect.left() + 10.0, rect.center().y - 8.0),
            Align2::LEFT_CENTER,
            if info.name.is_empty() { &info.file } else { &info.name },
            FontId::proportional(13.5),
            t::TEXT_LIGHT,
        );
        p.text(
            Pos2::new(rect.left() + 10.0, rect.center().y + 9.0),
            Align2::LEFT_CENTER,
            format!("{} · {:.0} ms · {} fr", info.meta.badge(), info.duration, info.frames),
            FontId::proportional(10.5),
            t::TEXT_SUBTLE,
        );
        let mut bx = rect.right() - 8.0;
        if info.additive {
            bx -= 34.0;
            let r = Rect::from_min_size(Pos2::new(bx, rect.center().y - 8.0), Vec2::new(32.0, 16.0));
            p.rect_filled(r, CornerRadius::same(3), t::ACCENT);
            p.text(r.center(), Align2::CENTER_CENTER, "ADD", FontId::proportional(10.0), t::ACCENT_TEXT);
        }
        if info.looping {
            bx -= 40.0;
            let r = Rect::from_min_size(Pos2::new(bx, rect.center().y - 8.0), Vec2::new(36.0, 16.0));
            p.rect_filled(r, CornerRadius::same(3), t::BG_BUTTON);
            p.text(r.center(), Align2::CENTER_CENTER, "LOOP", FontId::proportional(10.0), t::TEXT);
        }
        if resp.clicked() {
            select = Some(if selected { None } else { Some(i) });
        }
        ui.add_space(2.0);
    }
        });
    if let Some(sel) = select {
        app.select_animation(sel);
    }
    }

    if let Some(idx) = app.anim.selected {
        if let Some(info) = infos.get(idx) {
            let meta = &info.meta;
            let dynamic = meta.is_dynamic();
            ui.add_space(8.0);
            t::section(ui, "PREVIEW");
            ui.horizontal(|ui| {
                t::badge(ui, &meta.badge(), kind_color(meta.kind));
                if meta.hidden {
                    t::badge(ui, "HIDDEN", Color32::from_rgb(110, 114, 126));
                }
                if meta.command {
                    t::badge(ui, "COMMAND", Color32::from_rgb(132, 110, 190));
                }
                if meta.is_property {
                    t::badge(ui, "PROPERTY", Color32::from_rgb(196, 132, 46));
                }
            });
            ui.add_space(2.0);
            ui.label(egui::RichText::new(&info.name).color(t::TEXT_LIGHT).size(14.0));
            ui.label(
                egui::RichText::new(format!(
                    "{:.0} ms  |  {} frames  |  {}",
                    info.duration,
                    info.frames,
                    if info.additive { "additive" } else { "absolute" }
                ))
                .color(t::TEXT_SUBTLE)
                .size(11.5),
            );
            ui.add_space(4.0);
            if dynamic {
                // CPM drives value layers and state-driven vanilla poses from a
                // 0..1 state parameter through `dynamic_step` (not the clock).
                let mut param = app.anim.param.clamp(0.0, 1.0);
                let slider = egui::Slider::new(&mut param, 0.0..=1.0).show_value(false).text(meta.dynamic_label());
                if ui.add(slider).changed() {
                    app.anim.param = param;
                    app.anim.playing = false;
                    app.anim_rev += 1;
                }
                let frame = app.anim_current_frame(idx);
                let txt = if meta.kind == CpmAnimKind::ValueLayer {
                    let max = meta.value_max();
                    format!(
                        "frame {} / {}  |  value {:.0} / {}  |  param {:.3}",
                        frame + 1,
                        info.frames.max(1),
                        param * max as f32,
                        max,
                        param
                    )
                } else {
                    format!("frame {} / {}  |  param {:.3}", frame + 1, info.frames.max(1), param)
                };
                ui.label(egui::RichText::new(txt).color(t::TEXT_SUBTLE).size(11.0).monospace());
                ui.label(
                    egui::RichText::new(if meta.kind == CpmAnimKind::ValueLayer {
                        "CPM value layer: driven by a runtime byte value / 256 (or the layer slider) remapped through (int)(v*1000) % 1001 / 1001 * frames."
                    } else {
                        "CPM state-driven vanilla pose: driven by the pose AnimationState value 0..1, remapped through (int)(v*1000) % 1001 / 1001 * frames."
                    })
                    .color(t::TEXT_SUBTLE)
                    .size(10.5),
                );
            } else {
                ui.horizontal(|ui| {
                    let play_label = if app.anim.playing { "Pause" } else { "Play" };
                    if t::primary_button(ui, play_label).clicked() {
                        app.anim.playing = !app.anim.playing;
                        if app.anim.playing && app.anim.time_ms >= info.duration - 0.5 {
                            app.anim_set_time(idx, 0.0, false);
                        }
                    }
                    if ui.button("Stop").clicked() {
                        app.anim_set_time(idx, 0.0, true);
                    }
                    ui.label(egui::RichText::new("Speed").color(t::TEXT_SUBTLE).size(12.0));
                    t::num_field(ui, &mut app.anim.speed, 52.0, 0.02, 0.05..=4.0, 2, None);
                });
                ui.add_space(2.0);
                let mut time = app.anim.time_ms.clamp(0.0, info.duration);
                if ui.add(egui::Slider::new(&mut time, 0.0..=info.duration).show_value(false)).changed() {
                    app.anim_set_time(idx, time, true);
                }
                ui.label(
                    egui::RichText::new(format!("{:.0} / {:.0} ms", app.anim.time_ms, info.duration))
                        .color(t::TEXT_SUBTLE)
                        .size(11.0)
                        .monospace(),
                );
            }

            // CPM editor animation settings, written back into the animation JSON.
            t::section(ui, "CPM SETTINGS");
            let mut changed: Vec<(&str, serde_json::Value)> = Vec::new();

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Duration").color(t::TEXT).size(12.0));
                let mut dur = info.duration;
                if t::num_field(ui, &mut dur, 70.0, 1.0, 1.0..=600_000.0, 0, None).changed() {
                    changed.push(("duration", serde_json::json!(dur.round() as i64)));
                }
                ui.label(egui::RichText::new("ms").color(t::TEXT_SUBTLE).size(11.0));
            });

            // Raw `name` field (the `$layer$`/`$value$`/`$pre$`/`$post$` prefixes
            // are what make a `g_` animation a layer/value layer/staged animation).
            if app.ui.anim_name_idx != Some(idx) {
                app.ui.anim_name_idx = Some(idx);
                app.ui.anim_name_buf = meta.raw_name.clone();
            }
            ui.add_space(3.0);
            ui.label(egui::RichText::new("Name").color(t::TEXT).size(12.0));
            let name_resp = ui.add(
                egui::TextEdit::singleline(&mut app.ui.anim_name_buf)
                    .desired_width(f32::INFINITY)
                    .hint_text("(empty)"),
            );
            if name_resp.lost_focus() && app.ui.anim_name_buf != meta.raw_name {
                changed.push(("name", serde_json::Value::String(app.ui.anim_name_buf.clone())));
            }
            if meta.kind != CpmAnimKind::Pose && meta.kind != CpmAnimKind::CustomPose && meta.kind != CpmAnimKind::Gesture {
                ui.label(
                    egui::RichText::new("CPM type prefixes: $layer$ layer, $value$ value layer, $pre$ setup, $post$ finish.")
                        .color(t::TEXT_SUBTLE)
                        .size(10.5),
                );
            }

            ui.add_space(4.0);
            let mut flag_changes: Vec<(&str, bool)> = Vec::new();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                let mut v = meta.looping;
                if toggle_chip(ui, "Loop", &mut v) {
                    flag_changes.push(("loop", v));
                }
                let mut v = meta.additive;
                if toggle_chip(ui, "Additive", &mut v) {
                    flag_changes.push(("additive", v));
                }
                let mut v = meta.hidden;
                if toggle_chip(ui, "Hidden", &mut v) {
                    flag_changes.push(("hidden", v));
                }
                let mut v = meta.command;
                if toggle_chip(ui, "Command", &mut v) {
                    flag_changes.push(("command", v));
                }
                let mut v = meta.layer_controlled;
                if toggle_chip(ui, "Layer controlled", &mut v) {
                    flag_changes.push(("layerControlled", v));
                }
                let mut v = meta.must_finish;
                if toggle_chip(ui, "Must finish", &mut v) {
                    flag_changes.push(("mustFinish", v));
                }
                let mut v = meta.is_property;
                if toggle_chip(ui, "Property", &mut v) {
                    flag_changes.push(("isProperty", v));
                }
                let mut v = meta.interpolate_value;
                if toggle_chip(ui, "Interpolate value", &mut v) {
                    flag_changes.push(("interpolateVal", v));
                }
            });
            for (k, v) in flag_changes {
                changed.push((k, serde_json::Value::Bool(v)));
            }

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Priority").color(t::TEXT).size(12.0));
                let mut prio = meta.priority as f32;
                if t::num_field(ui, &mut prio, 54.0, 0.05, -1000.0..=1000.0, 0, None).changed() {
                    changed.push(("priority", serde_json::json!(prio.round() as i64)));
                }
                ui.label(egui::RichText::new("Order").color(t::TEXT).size(12.0));
                let mut order = meta.order as f32;
                if t::num_field(ui, &mut order, 54.0, 0.05, -1000.0..=1000.0, 0, None).changed() {
                    changed.push(("order", serde_json::json!(order.round() as i64)));
                }
            });

            if meta.kind == CpmAnimKind::ValueLayer {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Max value").color(t::TEXT).size(12.0));
                    let mut mv = meta.max_value as f32;
                    if t::num_field(ui, &mut mv, 54.0, 0.2, 0.0..=255.0, 0, None).changed() {
                        changed.push(("maxValue", serde_json::json!(mv.round() as i64)));
                    }
                    ui.label(egui::RichText::new("Default").color(t::TEXT).size(12.0));
                    let mut ld = meta.layer_default;
                    if t::num_field(ui, &mut ld, 54.0, 0.005, 0.0..=1.0, 2, None).changed() {
                        changed.push(("layerDefault", serde_json::json!((ld * 1000.0).round() / 1000.0)));
                    }
                });
                ui.label(
                    egui::RichText::new("maxValue 0 behaves as 255; runtime byte / 256, interpolated over 50 ms when Interpolate value is on.")
                        .color(t::TEXT_SUBTLE)
                        .size(10.5),
                );
            }

            if app.ui.anim_group_idx != Some(idx) {
                app.ui.anim_group_idx = Some(idx);
                app.ui.anim_group_buf = meta.group.clone().unwrap_or_default();
            }
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Group").color(t::TEXT).size(12.0));
            let group_resp = ui.add(
                egui::TextEdit::singleline(&mut app.ui.anim_group_buf)
                    .desired_width(f32::INFINITY)
                    .hint_text("(none)"),
            );
            if group_resp.lost_focus() {
                let new_group = app.ui.anim_group_buf.trim().to_string();
                if new_group != meta.group.clone().unwrap_or_default() {
                    if new_group.is_empty() {
                        changed.push(("group", serde_json::Value::Null));
                    } else {
                        changed.push(("group", serde_json::Value::String(new_group)));
                    }
                }
            }

            ui.add_space(4.0);
            ui.label(egui::RichText::new("Interpolator").color(t::TEXT).size(12.0));
            let cur_kind = app.anim_interpolator(idx);
            egui::ComboBox::from_id_salt("anim_interp_combo")
                .width(ui.available_width().min(236.0))
                .selected_text(cur_kind.label())
                .show_ui(ui, |ui| {
                    for k in InterpKind::ALL {
                        if ui.selectable_label(cur_kind == k, k.label()).clicked() && k != cur_kind {
                            changed.push(("interpolator", serde_json::Value::String(k.json_name().to_string())));
                        }
                    }
                });
            ui.label(
                egui::RichText::new("CPM samples every channel across all frames (spline, linear, trigonometric or step).")
                    .color(t::TEXT_SUBTLE)
                    .size(10.5),
            );

            for (key, val) in changed {
                app.set_anim_property(idx, key, val);
            }

            ui.add_space(6.0);
            ui.label(egui::RichText::new(format!("file: {}", info.file)).color(t::TEXT_SUBTLE).size(10.5).monospace());
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button("Edit in Animate Mode").clicked() {
                    app.ui.right_tab = crate::ui::RightTab::Element;
                    app.set_mode(EditorMode::Animate);
                }
                if ui.button("Clear preview").clicked() {
                    app.select_animation(None);
                }
            });
        }
    } else if !show_list {
        ui.add_space(8.0);
        ui.label(egui::RichText::new("No animation selected").color(t::TEXT_LIGHT).size(14.0));
        ui.label(
            egui::RichText::new("Select an animation in the ANIMATIONS panel on the left, or create one.")
                .color(t::TEXT_SUBTLE)
                .size(11.5),
        );
        if t::primary_button(ui, "Create Animation").clicked() {
            app.add_cpm_animation();
        }
    }

    // CPM animated textures declared in config.json `textures.<sheet>.anim[]`.
    let regions = animated_regions(app.project.cpm.textures_section.as_ref());
    if !regions.is_empty() {
        ui.add_space(8.0);
        t::section(ui, "ANIMATED TEXTURES");
        let mut sheets: Vec<&String> = regions.keys().collect();
        sheets.sort();
        let mut total = 0usize;
        for sheet in sheets {
            for r in &regions[sheet] {
                total += 1;
                let axis = if r.an_x { "X" } else { "Y" };
                let interp = if r.interpolate { " · interpolated" } else { "" };
                ui.label(
                    egui::RichText::new(format!(
                        "{sheet}: {}× {} ms → ({},{}) {}×{} from ({},{}) {axis}{interp}",
                        r.frame_count, r.frame_time, r.start[0], r.start[1], r.size[0], r.size[1], r.from[0], r.from[1]
                    ))
                    .color(t::TEXT)
                    .size(11.0),
                );
            }
        }
        ui.label(
            egui::RichText::new(format!(
                "{total} region(s) composited live into the viewport texture from config.json (frame = floor(t / frameTime) % frameCount)."
            ))
            .color(t::TEXT_SUBTLE)
            .size(10.5),
        );
    }

    if !app.project.animations.is_empty() {
        ui.add_space(8.0);
        ui.label(egui::RichText::new(format!("Blockbench animations: {}", app.project.animations.len())).color(t::TEXT_SUBTLE).size(11.0));
    }
}

// ---------------------------------------------------------------------------
// Left top: animations list (Animate mode)
// ---------------------------------------------------------------------------

pub fn animations_panel(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    let header = t::panel_header_ex(ui, "ANIMATIONS", Some(if app.ui.left_top_collapsed { t::mi::EXPAND_MORE } else { t::mi::EXPAND_LESS }));
    if header.clicked() {
        app.ui.left_top_collapsed = !app.ui.left_top_collapsed;
    }
    if app.ui.left_top_collapsed {
        return;
    }

    // Toolbar.
    let width = ui.available_width();
    let (trect, _) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::hover());
    let mut child = ui.new_child(UiBuilder::new().max_rect(trect).layout(Layout::left_to_right(Align::Center)));
    child.add_space(6.0);
    child.spacing_mut().item_spacing.x = 2.0;
    if t::icon_button(&mut child, t::mi::ADD, &t::material(), 17.0, "Add CPM animation").clicked() {
        app.add_cpm_animation();
    }
    let has_sel = app.anim.selected.is_some();
    if t::icon_button_ex(&mut child, t::fa::TRASH, &t::fa(), 13.0, "Delete selected animation", false, has_sel, 28.0).clicked() {
        if let Some(i) = app.anim.selected {
            app.delete_cpm_animation(i);
        }
    }
    let playing = app.anim.playing;
    if t::icon_button_ex(&mut child, if playing { t::fa::PAUSE } else { t::fa::PLAY }, &t::fa(), 12.5, "Play / Pause (Space)", playing, has_sel, 28.0).clicked() {
        if app.anim.selected.is_some() {
            app.anim.playing = !app.anim.playing;
        }
    }
    // Count at the right.
    let count = format!("{} / {}", app.project.cpm.animations.len(), app.project.cpm.animations.len());
    ui.painter().text(
        Pos2::new(trect.right() - 10.0, trect.center().y),
        Align2::RIGHT_CENTER,
        count,
        FontId::proportional(12.0),
        t::TEXT_SUBTLE,
    );

    let infos: Vec<AnimInfo> = app.project.cpm.animations.iter().map(|(f, v)| describe(f, v)).collect();
    if infos.is_empty() {
        ui.add_space(14.0);
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new("No animations yet").color(t::TEXT_SUBTLE).size(13.0));
            ui.label(egui::RichText::new("Click + to create a CPM animation.").color(t::TEXT_SUBTLE).size(11.0));
        });
        return;
    }
    let mut select: Option<Option<usize>> = None;
    egui::ScrollArea::vertical()
        .id_salt("animations_left_scroll")
        .auto_shrink([false; 2])
        .show(ui, |ui| {
            for (i, info) in infos.iter().enumerate() {
                let selected = app.anim.selected == Some(i);
                let w = ui.available_width().max(160.0);
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 42.0), Sense::click());
                let p = ui.painter().clone();
                if selected {
                    p.rect_filled(rect, CornerRadius::same(3), t::BG_SELECTED);
                } else if resp.hovered() {
                    p.rect_filled(rect, CornerRadius::same(3), Color32::from_white_alpha(8));
                }
                p.text(
                    Pos2::new(rect.left() + 12.0, rect.center().y),
                    Align2::CENTER_CENTER,
                    t::mi::MOVIE,
                    FontId::new(17.0, t::material()),
                    if selected { t::ACCENT } else { t::TEXT_SUBTLE },
                );
                p.text(
                    Pos2::new(rect.left() + 32.0, rect.center().y - 7.5),
                    Align2::LEFT_CENTER,
                    if info.name.is_empty() { &info.file } else { &info.name },
                    FontId::proportional(13.5),
                    if selected { t::TEXT_LIGHT } else { t::TEXT },
                );
                let badge = info.meta.badge();
                let badge_color = kind_color(info.meta.kind);
                let galley = p.layout_no_wrap(badge, FontId::proportional(10.0), badge_color);
                let bw = galley.size().x;
                let bh = galley.size().y;
                p.galley(Pos2::new(rect.left() + 32.0, rect.center().y + 8.5 - bh * 0.5), galley, badge_color);
                let mut meta = format!("  ·  {:.0} ms  ·  {} fr", info.duration, info.frames);
                if info.looping {
                    meta.push_str("  ·  loop");
                }
                if info.additive {
                    meta.push_str("  ·  add");
                }
                if info.meta.hidden {
                    meta.push_str("  ·  hidden");
                }
                p.text(
                    Pos2::new(rect.left() + 32.0 + bw, rect.center().y + 8.5),
                    Align2::LEFT_CENTER,
                    meta,
                    FontId::proportional(10.5),
                    t::TEXT_SUBTLE,
                );
                if resp.clicked() {
                    select = Some(if selected { None } else { Some(i) });
                }
                if selected && app.anim.scroll_selected {
                    ui.scroll_to_rect(rect, Some(Align::Center));
                    app.anim.scroll_selected = false;
                }
                resp.context_menu(|ui| {
                    if t::menu_item(ui, "Delete animation", "", true).clicked() {
                        select = Some(None);
                        app.delete_cpm_animation(i);
                        ui.close();
                    }
                });
            }
        });
    if let Some(sel) = select {
        if app.anim.selected != sel || sel.is_none() {
            app.select_animation(sel);
        }
    }
}

// ---------------------------------------------------------------------------
// Left bottom: keyframes of the current frame (Animate mode)
// ---------------------------------------------------------------------------

pub fn keyframe_placeholder_panel(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    let header = t::panel_header_ex(ui, "KEYFRAMES", Some(if app.ui.left_bottom_collapsed { t::mi::EXPAND_MORE } else { t::mi::EXPAND_LESS }));
    if header.clicked() {
        app.ui.left_bottom_collapsed = !app.ui.left_bottom_collapsed;
    }
    if app.ui.left_bottom_collapsed {
        return;
    }
    let Some(ai) = app.anim.selected else {
        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new("No animation selected").color(t::TEXT_SUBTLE).size(12.5));
            ui.label(egui::RichText::new("Select or create an animation to see keyframes.").color(t::TEXT_SUBTLE).size(11.0));
        });
        return;
    };
    let frame = app.anim_current_frame(ai);
    let total = app.anim_frame_count(ai);
    let dynamic_anim = app.anim_is_dynamic(ai);

    // Toolbar: add keyframe for selection, delete selected keyframe.
    let width = ui.available_width();
    let (trect, _) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::hover());
    let mut child = ui.new_child(UiBuilder::new().max_rect(trect).layout(Layout::left_to_right(Align::Center)));
    child.add_space(6.0);
    child.spacing_mut().item_spacing.x = 2.0;
    if t::icon_button(&mut child, t::mi::ADD, &t::material(), 16.0, "Add keyframe for selection at playhead (K)").clicked() {
        app.anim_add_keyframe(None);
    }
    let can_del = app.ui.selected_keyframe.is_some();
    if t::icon_button_ex(&mut child, t::fa::TRASH, &t::fa(), 12.5, "Delete selected keyframe", false, can_del, 28.0).clicked() {
        if let Some((sid, fi)) = app.ui.selected_keyframe {
            app.anim_remove_keyframe(ai, fi, sid);
        }
    }
    ui.painter().text(
        Pos2::new(trect.right() - 10.0, trect.center().y),
        Align2::RIGHT_CENTER,
        if dynamic_anim {
            format!("Frame {} / {}  @ param {:.2}", frame + 1, total.max(1), app.anim.param)
        } else {
            format!("Frame {} / {}  @ {:.0} ms", frame + 1, total.max(1), app.anim.time_ms)
        },
        FontId::proportional(11.5),
        t::TEXT_SUBTLE,
    );

    // Collect components of the current frame.
    let comps: Vec<(i64, serde_json::Value)> = app
        .project
        .cpm
        .animations
        .get(ai)
        .and_then(|(_, v)| v.get("frames"))
        .and_then(|f| f.as_array())
        .and_then(|frames| frames.get(frame))
        .and_then(|fr| fr.get("components"))
        .and_then(|c| c.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|c| c.get("storeID").and_then(|v| v.as_i64()).map(|sid| (sid, c.clone())))
                .collect()
        })
        .unwrap_or_default();

    if comps.is_empty() {
        ui.add_space(10.0);
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new("No keyframes in this frame").color(t::TEXT_SUBTLE).size(12.0));
            ui.label(egui::RichText::new("Select a bone or cube and press K.").color(t::TEXT_SUBTLE).size(11.0));
        });
        return;
    }

    let mut select_kf: Option<(i64, usize)> = None;
    let mut select_node: Option<Node> = None;
    let mut delete_kf: Option<i64> = None;
    egui::ScrollArea::vertical()
        .id_salt("keyframes_left_scroll")
        .auto_shrink([false; 2])
        .show(ui, |ui| {
            for (sid, comp) in &comps {
                let name = store_name(&app.project, *sid);
                let selected = app.ui.selected_keyframe == Some((*sid, frame));
                let w = ui.available_width().max(160.0);
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::click());
                let p = ui.painter().clone();
                if selected {
                    p.rect_filled(rect, CornerRadius::same(3), t::BG_SELECTED);
                } else if resp.hovered() {
                    p.rect_filled(rect, CornerRadius::same(3), Color32::from_white_alpha(8));
                }
                p.text(
                    Pos2::new(rect.left() + 14.0, rect.center().y),
                    Align2::CENTER_CENTER,
                    t::fa::DIAMOND,
                    FontId::new(10.0, t::fa()),
                    if selected { t::WARN } else { t::ACCENT },
                );
                p.text(
                    Pos2::new(rect.left() + 28.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    &name,
                    FontId::proportional(13.0),
                    if selected { t::TEXT_LIGHT } else { t::TEXT },
                );
                // Compact summary of the keyframe values.
                let summary = summarize_comp(comp);
                p.text(
                    Pos2::new(rect.right() - 8.0, rect.center().y),
                    Align2::RIGHT_CENTER,
                    summary,
                    FontId::proportional(10.5),
                    t::TEXT_SUBTLE,
                );
                if resp.clicked() {
                    select_kf = Some((*sid, frame));
                    if let Some(g) = app.project.groups.iter().find(|g| g.store_id == *sid) {
                        select_node = Some(Node::Group(g.uuid.clone()));
                    } else if let Some(c) = app.project.cubes.iter().find(|c| c.store_id == *sid) {
                        select_node = Some(Node::Cube(c.uuid.clone()));
                    }
                }
                resp.context_menu(|ui| {
                    if t::menu_item(ui, "Delete keyframe", "", true).clicked() {
                        delete_kf = Some(*sid);
                        ui.close();
                    }
                });
            }
        });
    if let Some(kf) = select_kf {
        app.ui.selected_keyframe = Some(kf);
    }
    if let Some(n) = select_node {
        app.selection = Some(n.clone());
        if !app.selection_set.contains(&n) {
            app.selection_set = vec![n];
        }
    }
    if let Some(sid) = delete_kf {
        app.anim_remove_keyframe(ai, frame, sid);
    }
}

fn summarize_comp(comp: &serde_json::Value) -> String {
    let g = |k: &str| comp.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
    let rot = (g("rotX"), g("rotY"), g("rotZ"));
    // CPM component JSON stores rotation under "rotation": {x,y,z}.
    let r = comp.get("rotation");
    let rv = |k: &str| r.and_then(|o| o.get(k)).and_then(|v| v.as_f64()).unwrap_or(0.0);
    let _ = rot;
    if rv("x").abs() + rv("y").abs() + rv("z").abs() > 0.01 {
        return format!("rot {:.0}, {:.0}, {:.0}", rv("x"), rv("y"), rv("z"));
    }
    let p = comp.get("pos");
    let pv = |k: &str| p.and_then(|o| o.get(k)).and_then(|v| v.as_f64()).unwrap_or(0.0);
    if pv("x").abs() + pv("y").abs() + pv("z").abs() > 0.01 {
        return format!("pos {:.1}, {:.1}, {:.1}", pv("x"), pv("y"), pv("z"));
    }
    if comp.get("show").and_then(|v| v.as_bool()) == Some(false) {
        return "hidden".into();
    }
    String::new()
}

// ---------------------------------------------------------------------------
// Right top: bone / keyframe properties (Animate mode)
// ---------------------------------------------------------------------------

pub fn bone_panel(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    // Header strip with two tabs: KEYFRAME (bone/keyframe editing) and
    // ANIMATION (CPM animation preview, flags and animated textures).
    let width = ui.available_width();
    let (hrect, _) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::hover());
    let tab_w = 104.0;
    let kf_rect = Rect::from_min_size(hrect.min, Vec2::new(tab_w, hrect.height()));
    let an_rect = Rect::from_min_size(Pos2::new(hrect.left() + tab_w, hrect.top()), Vec2::new(tab_w, hrect.height()));
    let kf_resp = ui.interact(kf_rect, ui.scope_id().with("anim_right_tab_keyframe"), Sense::click());
    let an_resp = ui.interact(an_rect, ui.scope_id().with("anim_right_tab_animation"), Sense::click());
    if kf_resp.clicked() {
        app.ui.anim_show_settings = false;
    }
    if an_resp.clicked() {
        app.ui.anim_show_settings = true;
    }
    {
        let p = ui.painter().clone();
        p.rect_filled(hrect, CornerRadius::ZERO, t::BG_BACK);
        for (rect, label, active, hovered) in [
            (kf_rect, "KEYFRAME", !app.ui.anim_show_settings, kf_resp.hovered()),
            (an_rect, "ANIMATION", app.ui.anim_show_settings, an_resp.hovered()),
        ] {
            if active {
                p.rect_filled(rect, CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 }, t::BG_UI);
                p.rect_filled(Rect::from_min_size(Pos2::new(rect.left() + 3.0, rect.top() + 6.0), Vec2::new(3.0, 24.0)), CornerRadius::same(2), t::ACCENT);
                p.text(Pos2::new(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, label, FontId::proportional(13.0), t::TEXT_LIGHT);
            } else {
                let color = if hovered { t::TEXT } else { t::TEXT_SUBTLE };
                p.text(Pos2::new(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, label, FontId::proportional(12.5), color);
            }
        }
        p.text(
            Pos2::new(kf_rect.left() + 86.0, kf_rect.center().y),
            Align2::CENTER_CENTER,
            t::mi::MORE_VERT,
            FontId::new(15.0, t::material()),
            t::TEXT_SUBTLE,
        );
        p.text(Pos2::new(hrect.right() - 14.0, hrect.center().y), Align2::CENTER_CENTER, t::mi::EXPAND_MORE, FontId::new(18.0, t::material()), t::TEXT_SUBTLE);
    }

    egui::ScrollArea::vertical()
        .id_salt("bone_panel_scroll")
        .auto_shrink([false; 2])
        .show(ui, |ui| {
            if app.ui.anim_show_settings {
                egui::Frame::new()
                    .inner_margin(egui::Margin { left: 10, right: 10, top: 4, bottom: 10 })
                    .show(ui, |ui| settings_panel(app, ui));
                return;
            }
            egui::Frame::new().inner_margin(egui::Margin { left: 10, right: 10, top: 8, bottom: 10 }).show(ui, |ui| {
                let Some((sid, name)) = selected_store(app) else {
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("No bone selected").color(t::TEXT_LIGHT).size(15.0));
                    ui.add_space(2.0);
                    ui.label(egui::RichText::new("Select a group or cube in the viewport or outliner to keyframe its transform.").color(t::TEXT_SUBTLE).size(12.0));
                    return;
                };
                ui.horizontal(|ui| {
                    t::badge(ui, "STORE ID", t::ACCENT);
                    ui.label(egui::RichText::new(sid.to_string()).monospace().size(12.5).color(t::TEXT_LIGHT));
                });
                ui.add_space(2.0);
                ui.label(egui::RichText::new(&name).color(t::TEXT_LIGHT).size(17.0));
                if let Some(ai) = app.anim.selected {
                    let frame = app.anim_current_frame(ai);
                    let total = app.anim_frame_count(ai);
                    let frame_txt = if app.anim_is_dynamic(ai) {
                        format!("Frame {} / {}  @ param {:.2}", frame + 1, total.max(1), app.anim.param)
                    } else {
                        format!("Frame {} / {}  @ {:.0} ms", frame + 1, total.max(1), app.anim.time_ms)
                    };
                    ui.label(egui::RichText::new(frame_txt).color(t::TEXT_SUBTLE).size(12.0));
                    if let Some((file, v)) = app.project.cpm.animations.get(ai) {
                        let info = describe(file, v);
                        ui.horizontal(|ui| {
                            t::badge(ui, &info.meta.badge(), kind_color(info.meta.kind));
                            if info.additive {
                                t::badge(ui, "ADDITIVE", t::ACCENT);
                            }
                        });
                    }
                    ui.add_space(6.0);
                    if t::primary_button(ui, "Add / Update Keyframe at Playhead").clicked() {
                        app.anim_add_keyframe(Some(sid));
                    }

                    // Locate component for this bone at the current frame.
                    let comp_opt: Option<serde_json::Value> = app
                        .project
                        .cpm
                        .animations
                        .get(ai)
                        .and_then(|(_, v)| v.get("frames"))
                        .and_then(|f| f.as_array())
                        .and_then(|frames| frames.get(frame))
                        .and_then(|fr| fr.get("components"))
                        .and_then(|c| c.as_array())
                        .and_then(|arr| arr.iter().find(|c| c.get("storeID").and_then(|v| v.as_i64()) == Some(sid)))
                        .cloned();

                    t::section(ui, "KEYFRAME");
                    if let Some(comp0) = comp_opt {
                        let mut comp = comp0.clone();
                        let mut changed = false;
                        let mut remove = false;

                        ui.add_space(2.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                            let mut show = comp.get("show").and_then(|v| v.as_bool()).unwrap_or(true);
                            let label = if show { "Visible" } else { "Hidden" };
                            let mut vis_bool = show;
                            if toggle_chip(ui, label, &mut vis_bool) {
                                show = vis_bool;
                                set_json_f64(&mut comp, "show", if show { 1.0 } else { 0.0 }, true);
                                changed = true;
                            }
                            let _ = show;
                        });

                        // Position.
                        let mut pos = [
                            json_xyz(&comp, "pos", "x"),
                            json_xyz(&comp, "pos", "y"),
                            json_xyz(&comp, "pos", "z"),
                        ];
                        if vec3_block(ui, "Position", &mut pos, 0.25) {
                            set_json_xyz(&mut comp, "pos", pos);
                            changed = true;
                        }
                        // Rotation.
                        let mut rot = [
                            json_xyz(&comp, "rotation", "x"),
                            json_xyz(&comp, "rotation", "y"),
                            json_xyz(&comp, "rotation", "z"),
                        ];
                        if vec3_block(ui, "Rotation", &mut rot, 1.0) {
                            set_json_xyz(&mut comp, "rotation", rot);
                            changed = true;
                        }
                        // Scale.
                        let mut scale = [
                            json_xyz(&comp, "scale", "x"),
                            json_xyz(&comp, "scale", "y"),
                            json_xyz(&comp, "scale", "z"),
                        ];
                        if scale == [0.0, 0.0, 0.0] {
                            scale = [1.0, 1.0, 1.0];
                        }
                        if vec3_block(ui, "Scale", &mut scale, 0.02) {
                            set_json_xyz(&mut comp, "scale", scale);
                            changed = true;
                        }

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if t::primary_button(ui, "Update Keyframe").clicked() {
                                app.commit_change();
                                app.anim_write_component(ai, frame, sid, &comp);
                                app.ui.selected_keyframe = Some((sid, frame));
                                app.toast("Keyframe updated");
                            }
                            if ui.button("Delete").clicked() {
                                remove = true;
                            }
                        });
                        ui.label(
                            egui::RichText::new("Values are saved into the CPM animation frame's\ncomponent for this store ID.")
                                .color(t::TEXT_SUBTLE)
                                .size(11.0),
                        );
                        let _ = changed;
                        if remove {
                            app.anim_remove_keyframe(ai, frame, sid);
                        }
                    } else {
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new("No keyframe for this bone in the current frame.").color(t::TEXT_SUBTLE).size(12.0));
                        ui.label(
                            egui::RichText::new("Use 'Add / Update Keyframe at Playhead' (or press K) to create one; it will store the rest pose, then you can edit the values here.")
                                .color(t::TEXT_SUBTLE)
                                .size(11.0),
                        );
                    }
                } else {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("No animation selected. Pick one in the ANIMATIONS panel on the left, or click + to create a new CPM animation.").color(t::TEXT_SUBTLE).size(12.0));
                    if t::primary_button(ui, "Create Animation").clicked() {
                        app.add_cpm_animation();
                    }
                }
            });
        });
}

fn toggle_chip(ui: &mut egui::Ui, label: &str, value: &mut bool) -> bool {
    let active = *value;
    let w = (ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(12.5), t::TEXT).size().x + 18.0).max(40.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 25.0), Sense::click());
    let p = ui.painter();
    if active {
        p.rect_filled(rect, CornerRadius::same(4), if resp.hovered() { t::ACCENT_HOVER } else { t::ACCENT });
    } else {
        p.rect_filled(rect, CornerRadius::same(4), if resp.hovered() { t::BG_HOVER } else { t::BG_ELEVATED });
    }
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(12.5),
        if active { t::ACCENT_TEXT } else { t::TEXT },
    );
    if resp.clicked() {
        *value = !*value;
        return true;
    }
    false
}

fn vec3_block(ui: &mut egui::Ui, label: &str, v: &mut [f32; 3], speed: f64) -> bool {
    ui.add_space(4.0);
    ui.label(egui::RichText::new(label).color(t::TEXT).size(12.5));
    ui.add_space(1.0);
    let mut changed = false;
    let w = ((ui.available_width() - 10.0) / 3.0).clamp(48.0, 110.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (i, axis) in [t::AXIS_X, t::AXIS_Y, t::AXIS_Z].into_iter().enumerate() {
            if t::num_field(ui, &mut v[i], w, speed, -2048.0..=2048.0, 2, Some(axis)).changed() {
                changed = true;
            }
        }
    });
    changed
}

fn json_xyz(comp: &serde_json::Value, group: &str, axis: &str) -> f32 {
    comp.get(group)
        .and_then(|g| g.get(axis))
        .and_then(|v| v.as_f64())
        .unwrap_or(if group == "scale" { 1.0 } else { 0.0 }) as f32
}

fn set_json_xyz(comp: &mut serde_json::Value, group: &str, v: [f32; 3]) {
    if let Some(obj) = comp.as_object_mut() {
        let entry = obj.entry(group.to_string()).or_insert_with(|| serde_json::json!({"x":0.0,"y":0.0,"z":0.0}));
        if let Some(o) = entry.as_object_mut() {
            o.insert("x".into(), serde_json::json!(round3(v[0])));
            o.insert("y".into(), serde_json::json!(round3(v[1])));
            o.insert("z".into(), serde_json::json!(round3(v[2])));
        }
    }
}

fn set_json_f64(comp: &mut serde_json::Value, key: &str, v: f64, is_bool: bool) {
    if let Some(obj) = comp.as_object_mut() {
        if is_bool {
            obj.insert(key.to_string(), serde_json::json!(v != 0.0));
        } else {
            obj.insert(key.to_string(), serde_json::json!(v));
        }
    }
}

fn round3(v: f32) -> f64 {
    ((v * 1000.0).round() / 1000.0) as f64
}

// ---------------------------------------------------------------------------
// Bottom timeline dock (Animate mode)
// ---------------------------------------------------------------------------

pub fn timeline_panel(app: &mut RustbenchApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    let width = ui.available_width();

    // ---- toolbar strip -----------------------------------------------------
    let (trect, _) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::hover());
    ui.painter().rect_filled(trect, CornerRadius::ZERO, t::BG_UI);
    {
        let mut child = ui.new_child(UiBuilder::new().max_rect(trect).layout(Layout::left_to_right(Align::Center)));
        child.add_space(6.0);
        child.spacing_mut().item_spacing.x = 2.0;
        let has_anim = app.anim.selected.is_some();
        let duration = app.anim.selected.map(|ai| app.anim_duration(ai)).unwrap_or(1000.0);
        let frames = app.anim.selected.map(|ai| app.anim_frame_count(ai)).unwrap_or(0);
        let dynamic_anim = app.anim.selected.map(|ai| app.anim_is_dynamic(ai)).unwrap_or(false);

        if t::icon_button_ex(&mut child, t::fa::BACKWARD, &t::fa(), 12.0, "Jump to start", false, has_anim, 28.0).clicked() {
            if let Some(ai) = app.anim.selected {
                app.anim_set_time(ai, 0.0, true);
            } else {
                app.anim.time_ms = 0.0;
                app.anim.playing = false;
                app.anim_rev += 1;
            }
        }
        if t::icon_button_ex(&mut child, t::fa::STEP_BACKWARD, &t::fa(), 12.0, "Previous frame", false, has_anim, 28.0).clicked() {
            if let Some(ai) = app.anim.selected {
                let f = app.anim_current_frame(ai);
                let n = app.anim_frame_count(ai).max(1);
                let pf = if f == 0 { n - 1 } else { f - 1 };
                app.anim_set_time(ai, (pf as f32 + 0.5) / n as f32 * duration, true);
            }
        }
        let playing = app.anim.playing;
        if t::icon_button_ex(&mut child, if playing { t::fa::PAUSE } else { t::fa::PLAY }, &t::fa(), 13.0, "Play / Pause (Space)", playing, has_anim && !dynamic_anim, 30.0).clicked() {
            if app.anim.selected.is_some() {
                app.anim.playing = !app.anim.playing;
            }
        }
        if t::icon_button_ex(&mut child, t::fa::STEP_FORWARD, &t::fa(), 12.0, "Next frame", false, has_anim, 28.0).clicked() {
            if let Some(ai) = app.anim.selected {
                let f = app.anim_current_frame(ai);
                let n = app.anim_frame_count(ai).max(1);
                let nf = (f + 1) % n;
                app.anim_set_time(ai, (nf as f32 + 0.5) / n as f32 * duration, true);
            }
        }
        if t::icon_button_ex(&mut child, t::fa::FORWARD, &t::fa(), 12.0, "Jump to end", false, has_anim, 28.0).clicked() {
            if let Some(ai) = app.anim.selected {
                let t = if dynamic_anim { duration } else { (duration - 0.01).max(0.0) };
                app.anim_set_time(ai, t, true);
            } else {
                app.anim.time_ms = (duration - 0.01).max(0.0);
                app.anim.playing = false;
                app.anim_rev += 1;
            }
        }
        child.add_space(6.0);
        if dynamic_anim {
            let time_text = format!("param {:.2}  (value layer / state pose)", app.anim.param);
            child.label(egui::RichText::new(time_text).size(12.0).color(t::TEXT).monospace());
        } else {
            let time_text = format!("{:.2}s / {:.2}s", app.anim.time_ms / 1000.0, duration / 1000.0);
            child.label(egui::RichText::new(time_text).size(12.5).color(t::TEXT).monospace());
        }
        if let Some(ai) = app.anim.selected {
            let frame = app.anim_current_frame(ai);
            child.add_space(6.0);
            child.label(egui::RichText::new(format!("frame {} / {}", frame + 1, frames.max(1))).size(12.0).color(t::TEXT_SUBTLE));
        }

        // Right-aligned tools: add frame, remove frame, add keyframe, zoom.
        let right_start = trect.right() - 250.0;
        if trect.width() > 420.0 {
            let mut right_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(Rect::from_min_max(Pos2::new(right_start, trect.top()), trect.max))
                    .layout(Layout::right_to_left(Align::Center)),
            );
            right_ui.add_space(6.0);
            if t::icon_button_ex(&mut right_ui, t::fa::TRASH, &t::fa(), 12.5, "Remove current frame", false, has_anim && frames > 1, 26.0).clicked() {
                if let Some(ai) = app.anim.selected {
                    let f = app.anim_current_frame(ai);
                    app.anim_remove_frame(ai, f);
                }
            }
            if t::icon_button_ex(&mut right_ui, t::fa::PLUS, &t::fa(), 13.0, "Add frame (duplicate last)", false, has_anim, 26.0).clicked() {
                if let Some(ai) = app.anim.selected {
                    app.anim_add_frame(ai);
                }
            }
            let can_k = has_anim && app.selection.is_some();
            if t::icon_button_ex(&mut right_ui, t::fa::DIAMOND, &t::fa(), 12.0, "Add keyframe for selection (K)", false, can_k, 28.0).clicked() {
                app.anim_add_keyframe(None);
            }
            if t::icon_button_ex(&mut right_ui, t::mi::ZOOM_IN, &t::material(), 16.0, "Zoom in timeline (Ctrl+Wheel)", false, true, 26.0).clicked() {
                app.ui.timeline_zoom = (app.ui.timeline_zoom * 1.25).clamp(0.25, 16.0);
            }
            if t::icon_button_ex(&mut right_ui, t::mi::ZOOM_OUT, &t::material(), 16.0, "Zoom out timeline", false, true, 26.0).clicked() {
                app.ui.timeline_zoom = (app.ui.timeline_zoom / 1.25).clamp(0.25, 16.0);
            }
        }
    }

    // ---- timeline body -----------------------------------------------------
    let body_rect = ui.available_rect_before_wrap();
    if body_rect.width() < 20.0 || body_rect.height() < 20.0 {
        return;
    }
    let painter = ui.painter_at(body_rect);
    painter.rect_filled(body_rect, CornerRadius::ZERO, t::BG_DARK);
    let Some(ai) = app.anim.selected else {
        painter.text(
            body_rect.center(),
            Align2::CENTER_CENTER,
            "Select or create an animation to edit its timeline",
            FontId::proportional(13.0),
            t::TEXT_SUBTLE,
        );
        // Clicking the empty timeline can create the first animation.
        let resp = ui.interact(body_rect, ui.scope_id().with("timeline_empty"), Sense::click());
        if resp.clicked() {
            app.add_cpm_animation();
        }
        return;
    };
    let duration = app.anim_duration(ai).max(1.0);
    let frames = app.anim_frame_count(ai).max(1);
    let dynamic_anim = app.anim_is_dynamic(ai);
    // Dynamic CPM animations (value layers / state poses) have no clock: the
    // timeline maps 0..duration onto the 0..1 state parameter.
    let playhead_ms = if dynamic_anim { app.anim.param.clamp(0.0, 1.0) * duration } else { app.anim.time_ms };

    let left_pad = 12.0;
    let label_w = 96.0;
    let ruler_h = 24.0;
    let ruler_rect = Rect::from_min_size(Pos2::new(body_rect.left() + label_w, body_rect.top()), Vec2::new(body_rect.width() - label_w - 8.0, ruler_h));
    let track_rect = Rect::from_min_max(Pos2::new(body_rect.left() + label_w, body_rect.top() + ruler_h), Pos2::new(body_rect.right() - 8.0, body_rect.bottom() - 8.0));
    let _ = left_pad;

    // Visible time window (zoom around the playhead).
    let zoom = app.ui.timeline_zoom.clamp(0.25, 16.0);
    let base_px_per_ms = track_rect.width() / duration;
    let px_per_ms = base_px_per_ms * zoom;
    let win_ms = duration / zoom;
    let center = playhead_ms;
    let win_start = (center - win_ms * 0.5).clamp(0.0, (duration - win_ms).max(0.0));
    let win_end = (win_start + win_ms).min(duration);
    let x_of = |ms: f32| -> f32 { track_rect.left() + (ms.clamp(win_start, win_end) - win_start) * px_per_ms };
    let time_of = |x: f32| -> f32 { (win_start + (x - track_rect.left()) / px_per_ms).clamp(0.0, duration) };

    // Wheel: Ctrl = zoom, otherwise scrub-free horizontal scroll isn't stored, so
    // plain wheel also zooms gently.
    if ui.rect_contains_pointer(body_rect) {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.01 {
            app.ui.timeline_zoom = (app.ui.timeline_zoom * (scroll * 0.0015).exp()).clamp(0.25, 16.0);
        }
    }

    // Left label column.
    painter.rect_filled(Rect::from_min_size(body_rect.min, Vec2::new(label_w, body_rect.height())), CornerRadius::ZERO, t::BG_UI);
    painter.text(
        Pos2::new(body_rect.left() + 10.0, ruler_rect.center().y),
        Align2::LEFT_CENTER,
        "TIMELINE",
        FontId::proportional(12.5),
        t::TEXT_SUBTLE,
    );
    painter.text(
        Pos2::new(body_rect.left() + 10.0, track_rect.top() + 16.0),
        Align2::LEFT_CENTER,
        if dynamic_anim { format!("{frames} frames · state") } else { format!("{frames} frames") },
        FontId::proportional(11.5),
        t::TEXT_SUBTLE,
    );
    if let Some((sid, name)) = selected_store(app) {
        painter.text(
            Pos2::new(body_rect.left() + 10.0, track_rect.top() + 36.0),
            Align2::LEFT_CENTER,
            truncate(&name, 12),
            FontId::proportional(12.5),
            t::TEXT_LIGHT,
        );
        painter.text(
            Pos2::new(body_rect.left() + 10.0, track_rect.top() + 53.0),
            Align2::LEFT_CENTER,
            format!("storeID {sid}"),
            FontId::proportional(10.5),
            t::TEXT_SUBTLE,
        );
    }

    // Ruler ticks.
    painter.rect_filled(ruler_rect, CornerRadius::ZERO, Color32::from_rgb(20, 23, 28));
    let candidates = [10.0f32, 25.0, 50.0, 100.0, 200.0, 250.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0];
    let mut tick = candidates[0];
    for c in candidates {
        if c * px_per_ms >= 64.0 {
            tick = c;
            break;
        }
        tick = c;
    }
    let first_tick = (win_start / tick).ceil() * tick;
    let mut ms = first_tick;
    while ms <= win_end + 0.001 {
        let x = x_of(ms);
        painter.line_segment([Pos2::new(x, ruler_rect.bottom() - 7.0), Pos2::new(x, ruler_rect.bottom())], Stroke::new(1.0, t::TEXT_SUBTLE));
        let label = if tick >= 1000.0 { format!("{:.1}s", ms / 1000.0) } else { format!("{:.0}ms", ms) };
        painter.text(Pos2::new(x + 4.0, ruler_rect.top() + 8.0), Align2::LEFT_CENTER, label, FontId::proportional(10.5), t::TEXT_SUBTLE);
        ms += tick;
    }

    // Frame bands.
    let mut f = 0usize;
    while f < frames {
        let t0 = f as f32 / frames as f32 * duration;
        let t1 = (f + 1) as f32 / frames as f32 * duration;
        if t1 < win_start || t0 > win_end {
            f += 1;
            continue;
        }
        let x0 = track_rect.left() + (t0.max(win_start) - win_start) * px_per_ms;
        let x1 = track_rect.left() + (t1.min(win_end) - win_start) * px_per_ms;
        if x1 - x0 < 0.5 {
            f += 1;
            continue;
        }
        let band = Rect::from_min_max(Pos2::new(x0, track_rect.top()), Pos2::new(x1, track_rect.bottom()));
        let base = if f % 2 == 0 { Color32::from_rgb(24, 28, 34) } else { Color32::from_rgb(28, 32, 39) };
        painter.rect_filled(band, CornerRadius::ZERO, base);
        painter.line_segment([Pos2::new(x0, track_rect.top()), Pos2::new(x0, track_rect.bottom())], Stroke::new(1.0, Color32::from_white_alpha(24)));
        if x1 - x0 >= 30.0 {
            painter.text(
                Pos2::new((x0 + x1) * 0.5, track_rect.top() + 11.0),
                Align2::CENTER_CENTER,
                format!("{}", f + 1),
                FontId::proportional(11.0),
                Color32::from_rgb(120, 126, 138),
            );
        }
        f += 1;
    }
    painter.line_segment([Pos2::new(track_rect.left(), track_rect.bottom()), Pos2::new(track_rect.right(), track_rect.bottom())], Stroke::new(1.0, Color32::from_white_alpha(14)));

    // Current row highlight for the selected bone.
    let sel_store = selected_store(app).map(|(s, _)| s);
    if sel_store.is_some() {
        let row = Rect::from_min_max(Pos2::new(track_rect.left(), track_rect.top() + 22.0), Pos2::new(track_rect.right(), track_rect.top() + 46.0));
        painter.rect_filled(row, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(62, 144, 255, 16));
    }

    // Keyframe diamonds: all keyframes of the animation, brighter for the selected bone.
    let pts = keyframe_points(app, ai);
    let mut diamond_hit: Option<(i64, usize)> = None;
    let resp = ui.interact(track_rect.union(ruler_rect), ui.scope_id().with("timeline_scrub"), Sense::click_and_drag());
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let mut hover_diamond: Option<(i64, usize)> = None;
    if let Some(pos) = pointer {
        for (sid, fi) in &pts {
            let cx = x_of((*fi as f32 + 0.5) / frames as f32 * duration);
            let cy = if sel_store == Some(*sid) { track_rect.top() + 34.0 } else { track_rect.top() + 50.0 };
            let d = Rect::from_center_size(Pos2::new(cx, cy), Vec2::splat(14.0));
            if d.contains(pos) {
                hover_diamond = Some((*sid, *fi));
            }
        }
    }
    for (sid, fi) in &pts {
        let cx = x_of((*fi as f32 + 0.5) / frames as f32 * duration);
        let is_sel_bone = sel_store == Some(*sid);
        let cy = if is_sel_bone { track_rect.top() + 34.0 } else { track_rect.top() + 50.0 };
        let c = Pos2::new(cx, cy);
        let r = if is_sel_bone { 6.5 } else { 4.5 };
        let active = app.ui.selected_keyframe == Some((*sid, *fi));
        let hovered = hover_diamond == Some((*sid, *fi));
        let fill = if active {
            t::ACCENT
        } else if is_sel_bone {
            if hovered { t::ACCENT_HOVER } else { Color32::from_rgb(230, 236, 248) }
        } else if hovered {
            t::TEXT_LIGHT
        } else {
            Color32::from_rgb(120, 126, 140)
        };
        let pts_d = vec![Pos2::new(c.x, c.y - r), Pos2::new(c.x + r, c.y), Pos2::new(c.x, c.y + r), Pos2::new(c.x - r, c.y)];
        painter.add(egui::Shape::convex_polygon(pts_d, fill, Stroke::new(1.0, Color32::from_black_alpha(120))));
    }

    // Scrub interaction.
    let mut scrub_to: Option<f32> = None;
    if resp.clicked() || resp.drag_started() {
        if let Some(pos) = resp.interact_pointer_pos() {
            if let Some((sid, fi)) = hover_diamond {
                // Select keyframe and move playhead to that frame center.
                diamond_hit = Some((sid, fi));
                scrub_to = Some((fi as f32 + 0.5) / frames as f32 * duration);
            } else if pos.x >= track_rect.left() {
                scrub_to = Some(time_of(pos.x));
            }
        }
    } else if resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let over_diamond = hover_diamond.is_some() && resp.drag_started();
            if !over_diamond && pos.x >= track_rect.left() - 4.0 {
                scrub_to = Some(time_of(pos.x));
            }
        }
    }
    if let Some(tms) = scrub_to {
        app.anim_set_time(ai, tms, true);
    }
    if let Some((sid, fi)) = diamond_hit {
        app.ui.selected_keyframe = Some((sid, fi));
        if let Some(g) = app.project.groups.iter().find(|g| g.store_id == sid) {
            let n = Node::Group(g.uuid.clone());
            app.selection = Some(n.clone());
            app.selection_set = vec![n];
            app.bump_scene();
        } else if let Some(c) = app.project.cubes.iter().find(|c| c.store_id == sid) {
            let n = Node::Cube(c.uuid.clone());
            app.selection = Some(n.clone());
            app.selection_set = vec![n];
            app.bump_scene();
        }
    }

    // Playhead.
    let px = x_of(if dynamic_anim { app.anim.param.clamp(0.0, 1.0) * duration } else { app.anim.time_ms });
    painter.line_segment([Pos2::new(px, ruler_rect.top()), Pos2::new(px, track_rect.bottom())], Stroke::new(2.0, t::ACCENT));
    let tri = vec![Pos2::new(px - 6.0, ruler_rect.top()), Pos2::new(px + 6.0, ruler_rect.top()), Pos2::new(px, ruler_rect.top() + 9.0)];
    painter.add(egui::Shape::convex_polygon(tri, t::ACCENT, Stroke::NONE));
    let _ = ctx;
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() > max {
        format!("{}...", s.chars().take(max.saturating_sub(3)).collect::<String>())
    } else {
        s.to_string()
    }
}
