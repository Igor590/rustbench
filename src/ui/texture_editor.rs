//! Left sidebar texture panels:
//! - `uv_panel` (Edit mode): UV / texture view with face navigation and UV overlay.
//! - `paint_panel` (Paint mode): large texture canvas with painting tools.
//! - `textures_panel` (all modes): list of project textures.

use eframe::egui::{self, Align, Align2, Color32, CornerRadius, FontId, Layout, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

use crate::app::{EditorMode, PaintTool, RustbenchApp};
use crate::model::{FACE_NAMES, Node};
use crate::ui::theme as t;

const FACE_SHORT: [&str; 6] = ["North", "East", "South", "West", "Up", "Down"];

// ---------------------------------------------------------------------------
// UV panel (Edit mode, top-left)
// ---------------------------------------------------------------------------

pub fn uv_panel(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    let width = ui.available_width();
    let (hrect, _) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::hover());
    {
        let p = ui.painter().clone();
        let cy = hrect.center().y;
        p.text(
            Pos2::new(hrect.left() + 12.0, cy),
            Align2::LEFT_CENTER,
            "UV",
            FontId::proportional(15.0),
            t::TEXT,
        );
        p.text(
            Pos2::new(hrect.left() + 44.0, cy),
            Align2::CENTER_CENTER,
            t::mi::MORE_VERT,
            FontId::new(16.0, t::material()),
            t::TEXT_SUBTLE,
        );
        // Resolution label (project UV resolution).
        let res = format!("{} \u{00d7} {}", app.project.texture_width, app.project.texture_height);
        p.text(
            Pos2::new(hrect.right() - 44.0, cy),
            Align2::RIGHT_CENTER,
            res,
            FontId::proportional(14.5),
            t::TEXT,
        );
    }
    // Fullscreen / fit button on the far right.
    let full_rect = Rect::from_center_size(Pos2::new(hrect.right() - 20.0, hrect.center().y), Vec2::splat(28.0));
    let full_resp = ui.interact(full_rect, ui.scope_id().with("uv_fit"), Sense::click());
    if full_resp.hovered() {
        ui.painter().rect_filled(full_rect.shrink(1.0), CornerRadius::same(4), t::BG_ELEVATED);
    }
    ui.painter().text(
        full_rect.center(),
        Align2::CENTER_CENTER,
        t::mi::FULLSCREEN,
        FontId::new(17.0, t::material()),
        if full_resp.hovered() { t::TEXT_LIGHT } else { t::TEXT_SUBTLE },
    );
    if full_resp.on_hover_text("Fit texture to panel").clicked() {
        app.ui.tex_zoom = 0.0;
    }

    // ---- face navigation row ---------------------------------------------
    let (frect, _) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::hover());
    let mut fx = frect.left() + 6.0;
    for (i, label) in FACE_SHORT.iter().enumerate() {
        let selected = app.ui.selected_face == i;
        let gw = ui.painter().layout_no_wrap((*label).to_string(), FontId::proportional(13.5), t::TEXT).size().x;
        let w = gw + 20.0;
        let r = Rect::from_min_size(Pos2::new(fx, frect.top() + 3.0), Vec2::new(w, 28.0));
        let resp = ui.interact(r, ui.scope_id().with(("uv_face", i)), Sense::click());
        // Put North/East/South/West/Up/Down at fixed column positions like Blockbench.
        let p = ui.painter();
        if selected {
            p.rect_filled(r, CornerRadius::same(4), t::BG_SELECTED);
        } else if resp.hovered() {
            p.rect_filled(r, CornerRadius::same(4), Color32::from_white_alpha(10));
        }
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            *label,
            FontId::proportional(13.5),
            if selected { t::TEXT_LIGHT } else { t::TEXT },
        );
        let resp = resp.on_hover_text(FACE_NAMES[i]);
        if resp.clicked() {
            app.ui.selected_face = i;
        }
        fx += w + 2.0;
    }

    // ---- canvas + bottom tool row + readout -------------------------------
    let w = ui.available_width();
    let footer_h = 38.0 + 24.0;
    let canvas_h = (ui.available_height() - footer_h).max(130.0);
    let (crect, _) = ui.allocate_exact_size(Vec2::new(w, canvas_h), Sense::hover());
    texture_canvas(app, ui, crect, true);
    uv_tool_row(app, ui);
    uv_readout(app, ui);
}

fn uv_tool_row(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 38.0), Sense::hover());
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(Layout::left_to_right(Align::Center)));
    child.add_space(6.0);
    child.spacing_mut().item_spacing.x = 2.0;
    let paint_active = matches!(app.ui.tex_tool, PaintTool::Paint | PaintTool::Erase | PaintTool::Fill);
    // Draw / paint toggle.
    if t::icon_button_ex(&mut child, t::fa::PAINTBRUSH, &t::fa(), 14.0, "Paint pixels (pencil)", paint_active, true, 30.0).clicked() {
        app.ui.tex_tool = if paint_active { PaintTool::None } else { PaintTool::Paint };
    }
    // Eyedropper.
    if t::icon_button_ex(&mut child, t::fa::EYEDROPPER, &t::fa(), 13.5, "Pick color from texture", app.ui.tex_tool == PaintTool::Pick, true, 30.0).clicked() {
        app.ui.tex_tool = PaintTool::Pick;
    }
    // Fit.
    if t::icon_button(&mut child, t::mi::CROP_FREE, &t::material(), 16.0, "Fit texture (reset zoom)").clicked() {
        app.ui.tex_zoom = 0.0;
    }
    // Zoom controls.
    if t::icon_button(&mut child, t::mi::ZOOM_IN, &t::material(), 16.0, "Zoom in").clicked() {
        let z = if app.ui.tex_zoom <= 0.0 { 2.0 } else { app.ui.tex_zoom };
        app.ui.tex_zoom = (z * 1.25).min(64.0);
    }
    if t::icon_button(&mut child, t::mi::ZOOM_OUT, &t::material(), 16.0, "Zoom out").clicked() {
        let z = if app.ui.tex_zoom <= 0.0 { 2.0 } else { app.ui.tex_zoom };
        app.ui.tex_zoom = (z / 1.25).max(0.2);
    }
    // Image ops.
    if t::icon_button(&mut child, t::fa::ARROWS_ALT, &t::fa(), 13.0, "Flip texture X").clicked() {
        app.apply_texture_operation("flip_x");
    }
    if t::icon_button(&mut child, t::fa::ROTATE_RIGHT, &t::fa(), 13.5, "Rotate texture 90 deg CW").clicked() {
        app.apply_texture_operation("rotate_cw");
    }
    if t::icon_button(&mut child, t::mi::LAYERS, &t::material(), 16.0, "Toggle pixel grid").clicked() {
        // Overlay is always drawn for the selection; this toggles the grid.
        app.ui.tex_show_grid = !app.ui.tex_show_grid;
    }
    // Current paint color swatch on the right.
    let sw = Rect::from_center_size(Pos2::new(rect.right() - 22.0, rect.center().y), Vec2::splat(22.0));
    child.allocate_rect(sw, Sense::hover());
    let c = app.ui.tex_color;
    ui.painter().circle_filled(sw.center(), 8.5, Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8));
    ui.painter().circle_stroke(sw.center(), 9.5, Stroke::new(1.5, Color32::from_rgb(180, 184, 196)));
}

fn uv_readout(app: &RustbenchApp, ui: &mut egui::Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, CornerRadius::ZERO, t::BG_UI);
    let fi = app.ui.selected_face.min(5);
    let cube = match &app.selection {
        Some(Node::Cube(id)) => app.project.cube(id),
        Some(Node::Group(id)) => crate::render::scene::group_cubes(&app.project, id).first().and_then(|id| app.project.cube(id)),
        None => None,
    };
    if let Some(c) = cube {
        let eff = c.effective_uvs();
        let r = eff[fi];
        let vals = [r[0], r[1], r[2], r[3]];
        let labels = ["U", "V", "W", "H"];
        let mut x = rect.left() + 12.0;
        for i in 0..4 {
            let lg = p.layout_no_wrap(labels[i].to_string(), FontId::proportional(11.0), t::TEXT_SUBTLE);
            let lw = lg.size().x;
            p.galley(Pos2::new(x, rect.center().y - lg.size().y * 0.5), lg, t::TEXT_SUBTLE);
            x += lw + 4.0;
            // Values can be fractional; show up to 2 decimals cleanly.
            let text = if (vals[i] - vals[i].round()).abs() < 0.005 { format!("{:.0}", vals[i]) } else { format!("{:.2}", vals[i]) };
            let vg = p.layout_no_wrap(text, FontId::proportional(12.5), t::TEXT);
            let vw = vg.size().x.max(22.0);
            p.galley(Pos2::new(x, rect.center().y - vg.size().y * 0.5), vg, t::TEXT);
            x += vw + 12.0;
        }
    } else {
        p.text(
            Pos2::new(rect.left() + 12.0, rect.center().y),
            Align2::LEFT_CENTER,
            "No element selected",
            FontId::proportional(11.5),
            t::TEXT_SUBTLE,
        );
    }
}

// ---------------------------------------------------------------------------
// Paint panel (Paint mode, top-left)
// ---------------------------------------------------------------------------

pub fn paint_panel(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    let width = ui.available_width();
    let (hrect, _) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::hover());
    {
        let p = ui.painter().clone();
        let cy = hrect.center().y;
        p.text(Pos2::new(hrect.left() + 12.0, cy), Align2::LEFT_CENTER, "PAINT", FontId::proportional(15.0), t::TEXT);
        p.text(
            Pos2::new(hrect.left() + 64.0, cy),
            Align2::CENTER_CENTER,
            t::mi::MORE_VERT,
            FontId::new(16.0, t::material()),
            t::TEXT_SUBTLE,
        );
        let label = match app.selected_texture_index().map(|i| &app.project.textures[i]) {
            Some(tex) => format!("{} \u{00d7} {}", tex.width, tex.height),
            None => "no texture".to_string(),
        };
        p.text(Pos2::new(hrect.right() - 44.0, cy), Align2::RIGHT_CENTER, label, FontId::proportional(14.5), t::TEXT);
    }
    let full_rect = Rect::from_center_size(Pos2::new(hrect.right() - 20.0, hrect.center().y), Vec2::splat(28.0));
    let full_resp = ui.interact(full_rect, ui.scope_id().with("paint_fit"), Sense::click());
    if full_resp.hovered() {
        ui.painter().rect_filled(full_rect.shrink(1.0), CornerRadius::same(4), t::BG_ELEVATED);
    }
    ui.painter().text(
        full_rect.center(),
        Align2::CENTER_CENTER,
        t::mi::FULLSCREEN,
        FontId::new(17.0, t::material()),
        if full_resp.hovered() { t::TEXT_LIGHT } else { t::TEXT_SUBTLE },
    );
    if full_resp.on_hover_text("Fit texture to panel").clicked() {
        app.ui.tex_zoom = 0.0;
    }

    let w = ui.available_width();
    let h = ui.available_height().max(160.0);
    let (crect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    texture_canvas(app, ui, crect, true);
}

// ---------------------------------------------------------------------------
// Textures list panel (bottom-left, all modes)
// ---------------------------------------------------------------------------

pub fn textures_panel(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    let header = t::panel_header_ex(ui, "TEXTURES", Some(if app.ui.left_bottom_collapsed { t::mi::EXPAND_MORE } else { t::mi::EXPAND_LESS }));
    if header.clicked() {
        app.ui.left_bottom_collapsed = !app.ui.left_bottom_collapsed;
    }
    if app.ui.left_bottom_collapsed {
        return;
    }

    // Toolbar.
    let width = ui.available_width();
    let (trect, _) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::hover());
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(trect).layout(Layout::left_to_right(Align::Center)));
    child.add_space(6.0);
    child.spacing_mut().item_spacing.x = 2.0;
    if t::icon_button(&mut child, t::mi::ADD, &t::material(), 17.0, "Add blank texture").clicked() {
        let w = app.project.texture_width.max(16);
        let h = app.project.texture_height.max(16);
        let uuid = crate::model::new_uuid();
        let tex = crate::model::Texture::blank(uuid.clone(), format!("texture{}", app.project.textures.len() + 1), w, h);
        app.push_undo();
        app.project.textures.push(tex);
        app.ui.selected_texture = Some(uuid);
        app.texture_rev += 1;
        app.mark_dirty();
        app.toast("Added blank texture");
    }
    if t::icon_button(&mut child, t::fa::IMAGE, &t::fa(), 14.0, "Load texture from PNG...").clicked() {
        if let Some(path) = rfd::FileDialog::new().add_filter("PNG image", &["png"]).pick_file() {
            app.load_texture_png(&path);
        }
    }
    let has_tex = app.selected_texture_index().is_some();
    if t::icon_button_ex(
        &mut child,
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
    if t::icon_button_ex(&mut child, t::fa::TRASH, &t::fa(), 13.0, "Remove selected texture", false, can_remove, 28.0).clicked() {
        if let Some(i) = app.selected_texture_index() {
            app.remove_texture(i);
        }
    }
    // Right side: jump to paint mode.
    let paint_rect = Rect::from_center_size(Pos2::new(trect.right() - 20.0, trect.center().y), Vec2::splat(28.0));
    let paint_resp = ui.interact(paint_rect, ui.scope_id().with("tex_paint_btn"), Sense::click());
    if paint_resp.hovered() {
        ui.painter().rect_filled(paint_rect.shrink(1.0), CornerRadius::same(4), t::BG_ELEVATED);
    }
    ui.painter().text(
        paint_rect.center(),
        Align2::CENTER_CENTER,
        t::fa::PAINTBRUSH,
        FontId::new(13.5, t::fa()),
        if paint_resp.hovered() { t::TEXT_LIGHT } else { t::TEXT },
    );
    let paint_resp = paint_resp.on_hover_text("Switch to Paint mode");
    if paint_resp.clicked() {
        app.set_mode(EditorMode::Paint);
    }

    let mut select: Option<String> = None;
    let mut remove: Option<usize> = None;
    let mut save_req: Option<String> = None;
    let mut resize_req = false;
    egui::ScrollArea::vertical()
        .id_salt("textures_left_scroll")
        .auto_shrink([false; 2])
        .show(ui, |ui| {
            for (i, tex) in app.project.textures.iter().enumerate() {
                let selected = app.ui.selected_texture.as_deref() == Some(tex.uuid.as_str());
                let w = ui.available_width().max(160.0);
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 46.0), Sense::click());
                let p = ui.painter().clone();
                if selected {
                    p.rect_filled(rect, CornerRadius::same(3), t::BG_SELECTED);
                } else if resp.hovered() {
                    p.rect_filled(rect, CornerRadius::same(3), Color32::from_white_alpha(8));
                }
                let thumb = Rect::from_min_size(Pos2::new(rect.left() + 8.0, rect.top() + 7.0), Vec2::splat(32.0));
                crate::ui::properties::draw_checker(&p, thumb, 8.0);
                if let Some((_, handle)) = app.ui.egui_textures.get(&tex.uuid) {
                    p.image(handle.id(), thumb, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                }
                p.text(
                    Pos2::new(rect.left() + 50.0, rect.center().y - 8.0),
                    Align2::LEFT_CENTER,
                    &tex.name,
                    FontId::proportional(13.5),
                    if selected { t::TEXT_LIGHT } else { t::TEXT },
                );
                let scale = (tex.width / tex.uv_width.max(1)).max(1);
                p.text(
                    Pos2::new(rect.left() + 50.0, rect.center().y + 9.0),
                    Align2::LEFT_CENTER,
                    format!("{} x {}px ({}x)", tex.width, tex.height, scale),
                    FontId::proportional(11.0),
                    t::TEXT_SUBTLE,
                );
                // Right-side small image glyph (texture is the active skin sheet).
                p.text(
                    Pos2::new(rect.right() - 18.0, rect.center().y),
                    Align2::CENTER_CENTER,
                    t::fa::IMAGE,
                    FontId::new(12.5, t::fa()),
                    if selected { t::TEXT_LIGHT } else { t::TEXT_SUBTLE },
                );
                if resp.clicked() {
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
                ui.add_space(1.0);
            }
        });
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
}

// ---------------------------------------------------------------------------
// Shared texture canvas
// ---------------------------------------------------------------------------

fn texture_canvas(app: &mut RustbenchApp, ui: &mut egui::Ui, rect: Rect, allow_paint: bool) {
    let Some(ti) = app.selected_texture_index() else {
        ui.painter().rect_filled(rect, CornerRadius::ZERO, t::BG_DARK);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            "No texture in this project",
            FontId::proportional(14.0),
            t::TEXT_SUBTLE,
        );
        return;
    };
    let tex_uuid = app.project.textures[ti].uuid.clone();
    let (tw, th) = (app.project.textures[ti].width.max(1), app.project.textures[ti].height.max(1));
    let (uvw, uvh) = (app.project.textures[ti].uv_width.max(1), app.project.textures[ti].uv_height.max(1));

    let resp = ui.interact(rect, ui.scope_id().with("texture_canvas"), Sense::click_and_drag());

    // Wheel zoom while hovering.
    if resp.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.01 {
            let fit = ((rect.width() - 24.0) / tw as f32).min((rect.height() - 24.0) / th as f32).max(0.05);
            let cur = if app.ui.tex_zoom <= 0.0 { fit } else { app.ui.tex_zoom };
            let next = (cur * (scroll * 0.0016).exp()).clamp(0.1, 96.0);
            app.ui.tex_zoom = next;
        }
    }

    let fit = ((rect.width() - 24.0) / tw as f32).min((rect.height() - 24.0) / th as f32).max(0.05);
    let zoom = if app.ui.tex_zoom <= 0.0 { fit } else { app.ui.tex_zoom };
    let img_size = Vec2::new(tw as f32 * zoom, th as f32 * zoom);
    let origin = rect.min + ((rect.size() - img_size) * 0.5);
    let img_rect = Rect::from_min_size(origin, img_size);

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::ZERO, t::BG_DARK);

    // Checkerboard clipped to the visible canvas ∩ texture area.
    let vis = rect.intersect(img_rect);
    if vis.is_positive() {
        let cell = 10.0;
        painter.rect_filled(vis, CornerRadius::ZERO, Color32::from_rgb(24, 27, 32));
        let x0 = ((vis.left() - img_rect.left()) / cell).floor() as i32;
        let y0 = ((vis.top() - img_rect.top()) / cell).floor() as i32;
        let x1 = ((vis.right() - img_rect.left()) / cell).ceil() as i32;
        let y1 = ((vis.bottom() - img_rect.top()) / cell).ceil() as i32;
        for ry in y0..y1 {
            for cx in x0..x1 {
                if (cx + ry) % 2 != 0 {
                    continue;
                }
                let min = img_rect.min + Vec2::new(cx as f32 * cell, ry as f32 * cell);
                let max = min + Vec2::splat(cell);
                let r = Rect::from_min_max(min, max).intersect(vis);
                if r.is_positive() {
                    painter.rect_filled(r, CornerRadius::ZERO, Color32::from_rgb(33, 37, 44));
                }
            }
        }
    }

    // Texture image.
    if let Some((_, handle)) = app.ui.egui_textures.get(&tex_uuid) {
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        let clip = painter.with_clip_rect(rect);
        clip.image(handle.id(), img_rect, uv, Color32::WHITE);
    } else {
        painter.rect_filled(img_rect, CornerRadius::ZERO, Color32::from_rgb(60, 64, 74));
    }
    painter.rect_stroke(img_rect, CornerRadius::ZERO, Stroke::new(1.0, Color32::from_black_alpha(160)), StrokeKind::Outside);

    // Pixel grid (only when close enough to distinguish pixels or explicitly enabled).
    let show_grid = app.ui.tex_show_grid && zoom >= 2.0;
    if show_grid || zoom >= 10.0 {
        let step = 1usize.max((10.0 / zoom).ceil() as usize);
        let line = Color32::from_white_alpha(if zoom >= 10.0 { 18 } else { 12 });
        let clip = painter.with_clip_rect(vis);
        let mut x = 0usize;
        while x <= tw as usize {
            let px = img_rect.left() + x as f32 * zoom;
            clip.line_segment([Pos2::new(px, vis.top()), Pos2::new(px, vis.bottom())], Stroke::new(1.0, line));
            x += step;
        }
        let mut y = 0usize;
        while y <= th as usize {
            let py = img_rect.top() + y as f32 * zoom;
            clip.line_segment([Pos2::new(vis.left(), py), Pos2::new(vis.right(), py)], Stroke::new(1.0, line));
            y += step;
        }
    }

    // UV overlay for selected cubes.
    if app.ui.tex_show_uv {
        draw_uv_overlay(app, &painter, &img_rect, tw, th, uvw, uvh, zoom);
    }

    // Coordinate mapping helpers.
    let px_x = img_rect.width() / tw as f32;
    let px_y = img_rect.height() / th as f32;
    let to_texel = |pos: Pos2| -> Option<(i32, i32)> {
        let x = ((pos.x - img_rect.left()) / px_x).floor() as i32;
        let y = ((pos.y - img_rect.top()) / px_y).floor() as i32;
        if x >= 0 && y >= 0 && (x as u32) < tw && (y as u32) < th {
            Some((x, y))
        } else {
            None
        }
    };

    let mods = ui.input(|i| i.modifiers);
    let pointer_pos = ui.input(|i| i.pointer.interact_pos());
    let primary_down = ui.input(|i| i.pointer.primary_down());
    let stroke_down = allow_paint && primary_down && (resp.is_pointer_button_down_on() || resp.dragged());

    let mut active_tool = app.ui.tex_tool;
    if allow_paint && mods.alt {
        active_tool = PaintTool::Pick;
    }

    // ---- painting / picking -----------------------------------------------
    if allow_paint {
        if stroke_down {
            if let (Some(pos), Some((x, y))) = (pointer_pos, pointer_pos.and_then(to_texel)) {
                let _ = pos;
                match active_tool {
                    PaintTool::Pick => {
                        if let Some(t) = app.project.textures.get(ti) {
                            let off = ((y as u32 * tw + x as u32) * 4) as usize;
                            if off + 4 <= t.rgba.len() {
                                app.ui.tex_color = [
                                    t.rgba[off] as f32 / 255.0,
                                    t.rgba[off + 1] as f32 / 255.0,
                                    t.rgba[off + 2] as f32 / 255.0,
                                ];
                            }
                        }
                    }
                    PaintTool::Fill => {
                        if app.ui.last_paint_px.is_none() {
                            app.push_undo();
                            let color = paint_rgba(app, false);
                            app.flood_fill_pixel(ti, x, y, color);
                            let mirror = app.ui.tex_mirror;
                            if mirror {
                                app.flood_fill_pixel(ti, tw as i32 - 1 - x, y, color);
                            }
                            app.ui.last_paint_px = Some((x, y));
                        }
                    }
                    PaintTool::Paint | PaintTool::Erase => {
                        if app.ui.last_paint_px.is_none() {
                            app.push_undo();
                        }
                        let color = paint_rgba(app, active_tool == PaintTool::Erase);
                        let brush = app.ui.tex_brush;
                        let mirror = app.ui.tex_mirror;
                        let from = app.ui.last_paint_px.unwrap_or((x, y));
                        if let Some(last) = app.ui.last_paint_px {
                            if last != (x, y) {
                                for (lx, ly) in line_pixels(last, (x, y)).into_iter().skip(1) {
                                    stamp(app, ti, lx, ly, color, brush, mirror, tw);
                                }
                            } else {
                                stamp(app, ti, x, y, color, brush, mirror, tw);
                            }
                        } else {
                            stamp(app, ti, x, y, color, brush, mirror, tw);
                        }
                        let _ = from;
                        app.ui.last_paint_px = Some((x, y));
                    }
                    PaintTool::None => {}
                }
            }
        }
        if !primary_down {
            app.ui.last_paint_px = None;
        }
    }

    // ---- cursor / brush preview -------------------------------------------
    if let Some(pos) = pointer_pos {
        if rect.contains(pos) && (resp.hovered() || resp.dragged()) && allow_paint {
            if let Some((x, y)) = to_texel(pos) {
                if matches!(active_tool, PaintTool::Paint | PaintTool::Erase) {
                    let b = app.ui.tex_brush.max(1) as f32;
                    let r = (b - 1.0) * 0.5;
                    let x0 = img_rect.left() + (x as f32 - r) * px_x;
                    let y0 = img_rect.top() + (y as f32 - r) * px_y;
                    let preview = Rect::from_min_size(Pos2::new(x0, y0), Vec2::new(b * px_x, b * px_y));
                    stroke_rect(&painter, preview, Stroke::new(1.5, Color32::from_black_alpha(180)));
                    painter.rect_stroke(preview, CornerRadius::ZERO, Stroke::new(1.0, Color32::WHITE), StrokeKind::Middle);
                } else if active_tool == PaintTool::Pick {
                    painter.circle_stroke(pos, 8.0, Stroke::new(1.5, Color32::WHITE));
                    painter.circle_stroke(pos, 9.5, Stroke::new(1.0, Color32::from_black_alpha(160)));
                } else if active_tool == PaintTool::Fill {
                    painter.circle_stroke(pos, 7.0, Stroke::new(1.5, t::ACCENT));
                }
            }
        }
        // ---- readout -------------------------------------------------------
        if rect.contains(pos) && allow_paint {
            if let Some(t) = app.project.textures.get(ti) {
                let text = match to_texel(pos) {
                    Some((x, y)) => {
                        let off = ((y as u32 * tw + x as u32) * 4) as usize;
                        if off + 4 <= t.rgba.len() {
                            let p = &t.rgba[off..off + 4];
                            format!("texel {x}, {y}   rgba({}, {}, {}, {})", p[0], p[1], p[2], p[3])
                        } else {
                            format!("texel {x}, {y}")
                        }
                    }
                    None => "outside texture".to_string(),
                };
                let g = painter.layout_no_wrap(text, FontId::proportional(11.5), t::TEXT);
                let bg = Rect::from_min_size(
                    Pos2::new(rect.left() + 8.0, rect.bottom() - g.size().y - 12.0),
                    Vec2::new(g.size().x + 14.0, g.size().y + 8.0),
                );
                painter.rect_filled(bg, CornerRadius::same(4), Color32::from_black_alpha(150));
                painter.galley(bg.min + Vec2::new(7.0, 4.0), g, t::TEXT);
            }
        }
    }

    // Top-left hint when no texture is shown clearly.
    let _ = resp.clicked();
}

fn paint_rgba(app: &RustbenchApp, erase: bool) -> [u8; 4] {
    if erase {
        return [0, 0, 0, 0];
    }
    [
        (app.ui.tex_color[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (app.ui.tex_color[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (app.ui.tex_color[2].clamp(0.0, 1.0) * 255.0).round() as u8,
        (app.ui.tex_alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

fn stamp(app: &mut RustbenchApp, ti: usize, x: i32, y: i32, color: [u8; 4], brush: u32, mirror: bool, tw: u32) {
    app.paint_brush(ti, x, y, color, brush);
    if mirror {
        let mx = (tw as i32 - 1 - x).clamp(0, tw as i32 - 1);
        app.paint_brush(ti, mx, y, color, brush);
    }
}

fn stroke_rect(painter: &egui::Painter, rect: Rect, stroke: Stroke) {
    painter.rect_stroke(rect.expand(0.8), CornerRadius::ZERO, stroke, StrokeKind::Middle);
}

fn draw_uv_overlay(app: &RustbenchApp, painter: &egui::Painter, img_rect: &Rect, tw: u32, th: u32, uvw: u32, uvh: u32, zoom: f32) {
    let ids = app.selected_cube_ids();
    if ids.is_empty() {
        return;
    }
    let active_cube: Option<&str> = match &app.selection {
        Some(Node::Cube(id)) => Some(id.as_str()),
        Some(Node::Group(_)) => ids.first().map(|s| s.as_str()),
        None => None,
    };
    let sx = tw as f32 / uvw.max(1) as f32;
    let sy = th as f32 / uvh.max(1) as f32;
    let clip = painter.with_clip_rect(*img_rect);
    for cid in ids.iter().take(32) {
        let Some(cube) = app.project.cube(cid) else { continue };
        let eff = cube.effective_uvs();
        let is_active = active_cube == Some(cid.as_str());
        for (fi, r) in eff.iter().enumerate() {
            let x0 = r[0].min(r[2]) * sx;
            let x1 = r[0].max(r[2]) * sx;
            let y0 = r[1].min(r[3]) * sy;
            let y1 = r[1].max(r[3]) * sy;
            let a = img_rect.min + Vec2::new(x0 * zoom, y0 * zoom);
            let b = img_rect.min + Vec2::new(x1 * zoom, y1 * zoom);
            let rr = Rect::from_min_max(a, b);
            if rr.width() < 0.5 || rr.height() < 0.5 {
                continue;
            }
            let selected_face = is_active && fi == app.ui.selected_face.min(5);
            if selected_face {
                clip.rect_filled(rr, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(255, 186, 74, 40));
                clip.rect_stroke(rr, CornerRadius::ZERO, Stroke::new(2.0, t::WARN), StrokeKind::Inside);
            } else {
                clip.rect_filled(rr, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(120, 195, 255, 16));
                let col = if is_active {
                    Color32::from_rgba_unmultiplied(140, 205, 255, 220)
                } else {
                    Color32::from_rgba_unmultiplied(140, 205, 255, 110)
                };
                clip.rect_stroke(rr, CornerRadius::ZERO, Stroke::new(1.2, col), StrokeKind::Inside);
            }
            if rr.width() > 22.0 && rr.height() > 15.0 {
                let (letter, col) = match fi {
                    0 => ("N", t::AXIS_Z),
                    1 => ("E", t::AXIS_X),
                    2 => ("S", t::AXIS_Z),
                    3 => ("W", t::AXIS_X),
                    4 => ("U", t::AXIS_Y),
                    _ => ("D", t::AXIS_Y),
                };
                let col = if is_active { col } else { col.gamma_multiply(0.6) };
                clip.text(rr.min + Vec2::new(3.0, 2.0), Align2::LEFT_TOP, letter, FontId::proportional(11.5), col);
            }
        }
    }
}

/// Bresenham line between two texture pixels (inclusive).
pub(crate) fn line_pixels(a: (i32, i32), b: (i32, i32)) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    let (mut x0, mut y0) = a;
    let (x1, y1) = b;
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        out.push((x0, y0));
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
        if out.len() > 4096 {
            break;
        }
    }
    out
}
