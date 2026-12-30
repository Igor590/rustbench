//! Bottom panel: texture / UV editor with checkerboard, UV overlay and pixel painting.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};

use crate::app::{PaintTool, RustbenchApp};
use crate::model::{FACE_NAMES, Node};
use crate::ui::theme;

pub fn show(app: &mut RustbenchApp, ui: &mut egui::Ui, _ctx: &egui::Context) {
    ui.add_space(3.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("UV / TEXTURE").strong().color(theme::ACCENT).size(12.5));
        ui.separator();
        for (tool, text, tip) in [
            (PaintTool::None, "View", "Only view the texture and UV layout"),
            (PaintTool::Paint, "Paint", "Paint pixels with the current color"),
            (PaintTool::Erase, "Erase", "Erase pixels (transparent)"),
            (PaintTool::Pick, "Pick", "Pick a color from the texture"),
        ] {
            if ui.selectable_label(app.ui.tex_tool == tool, text).on_hover_text(tip).clicked() {
                app.ui.tex_tool = tool;
            }
        }
        if app.ui.tex_tool == PaintTool::Paint {
            ui.color_edit_button_rgb(&mut app.ui.tex_color).on_hover_text("Paint color");
        }
        ui.separator();
        ui.label(RichText::new("Zoom").color(theme::TEXT_DIM).size(11.5));
        if ui.small_button("-").clicked() {
            app.ui.tex_zoom = (app.ui.tex_zoom / 1.25).clamp(0.25, 24.0);
        }
        if ui.small_button("Fit").clicked() {
            app.ui.tex_zoom = 0.0;
        }
        if ui.small_button("+").clicked() {
            app.ui.tex_zoom = (app.ui.tex_zoom * 1.25).clamp(0.25, 24.0);
        }
        ui.separator();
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
        ui.separator();
        if let Some(t) = app.selected_texture_index().map(|i| &app.project.textures[i]) {
            ui.label(
                RichText::new(format!(
                    "{}  |  {}x{} px  |  uv {}x{}  |  {} textures",
                    t.name,
                    t.width,
                    t.height,
                    t.uv_width,
                    t.uv_height,
                    app.project.textures.len()
                ))
                .color(theme::TEXT_DIM)
                .size(11.0),
            );
        }
    });
    ui.separator();

    let Some(ti) = app.selected_texture_index() else {
        ui.centered_and_justified(|ui| {
            ui.label(RichText::new("No texture in this project").color(theme::TEXT_DIM));
        });
        return;
    };
    let tex_uuid = app.project.textures[ti].uuid.clone();
    let (tw, th) = (app.project.textures[ti].width.max(1), app.project.textures[ti].height.max(1));
    let (uvw, uvh) = (app.project.textures[ti].uv_width.max(1), app.project.textures[ti].uv_height.max(1));

    let avail = ui.available_size();
    let (rect, resp) = ui.allocate_exact_size(avail, Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::ZERO, theme::BG_DARKEST);

    // Effective zoom (0 = fit to panel).
    let fit = ((rect.width() - 28.0) / tw as f32).min((rect.height() - 28.0) / th as f32).max(0.1);
    let zoom = if app.ui.tex_zoom <= 0.0 {
        app.ui.tex_zoom = fit;
        fit
    } else {
        app.ui.tex_zoom
    };
    let img_size = Vec2::new(tw as f32 * zoom, th as f32 * zoom);
    let origin = rect.min + ((rect.size() - img_size) * 0.5).max(Vec2::splat(14.0));
    let img_rect = Rect::from_min_size(origin, img_size);

    // Checkerboard backdrop.
    let cell = 14.0;
    let cols = (img_rect.width() / cell).ceil() as i32;
    let rows = (img_rect.height() / cell).ceil() as i32;
    for ry in 0..rows {
        for cx in 0..cols {
            let c = if (cx + ry) % 2 == 0 { Color32::from_rgb(52, 56, 66) } else { Color32::from_rgb(40, 44, 52) };
            let min = img_rect.min + Vec2::new(cx as f32 * cell, ry as f32 * cell);
            let max = (min + Vec2::splat(cell)).min(img_rect.max);
            painter.rect_filled(Rect::from_min_max(min, max), CornerRadius::ZERO, c);
        }
    }
    painter.rect_stroke(img_rect, CornerRadius::ZERO, Stroke::new(1.0, theme::BORDER), StrokeKind::Outside);

    // Texture image.
    if let Some((_, handle)) = app.ui.egui_textures.get(&tex_uuid) {
        let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
        painter.image(handle.id(), img_rect, uv, Color32::WHITE);
    }

    // UV overlay for the selected cube (or first cube of the selected group).
    let cube_id: Option<String> = match &app.selection {
        Some(Node::Cube(id)) => Some(id.clone()),
        Some(Node::Group(id)) => crate::render::scene::group_cubes(&app.project, id).into_iter().next(),
        None => None,
    };
    if let Some(cid) = cube_id {
        if let Some(cube) = app.project.cube(&cid) {
            let eff = cube.effective_uvs();
            let sx = tw as f32 / uvw as f32;
            let sy = th as f32 / uvh as f32;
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
                let selected_face = fi == app.ui.selected_face.min(5);
                let color = if selected_face { theme::WARN } else { Color32::from_rgba_unmultiplied(90, 200, 255, 210) };
                let fill = if selected_face { Color32::from_rgba_unmultiplied(236, 178, 74, 34) } else { Color32::from_rgba_unmultiplied(90, 200, 255, 18) };
                painter.rect_filled(rr, CornerRadius::ZERO, fill);
                painter.rect_stroke(rr, CornerRadius::ZERO, Stroke::new(if selected_face { 2.0 } else { 1.2 }, color), StrokeKind::Inside);
                if rr.width() > 16.0 && rr.height() > 12.0 {
                    let letter = match fi {
                        0 => "N",
                        1 => "E",
                        2 => "S",
                        3 => "W",
                        4 => "U",
                        _ => "D",
                    };
                    painter.text(rr.min + Vec2::new(3.0, 2.0), Align2::LEFT_TOP, letter, FontId::monospace(10.5), color);
                }
            }
        }
    }

    // Painting / picking.
    let pointer = if resp.dragged() || resp.clicked() { resp.interact_pointer_pos() } else { None };
    let down = ui.input(|i| i.pointer.primary_down());
    let px_per_texel_x = img_rect.width() / tw as f32;
    let px_per_texel_y = img_rect.height() / th as f32;

    if let Some(pos) = pointer {
        if app.ui.tex_tool == PaintTool::Pick {
            if resp.clicked() || resp.drag_started() || resp.dragged() {
                let x = ((pos.x - img_rect.left()) / px_per_texel_x).floor() as i32;
                let y = ((pos.y - img_rect.top()) / px_per_texel_y).floor() as i32;
                if x >= 0 && y >= 0 && (x as u32) < tw && (y as u32) < th {
                    let off = ((y as u32 * tw + x as u32) * 4) as usize;
                    if let Some(t) = app.project.textures.get(ti) {
                        if off + 4 <= t.rgba.len() {
                            app.ui.tex_color = [
                                t.rgba[off] as f32 / 255.0,
                                t.rgba[off + 1] as f32 / 255.0,
                                t.rgba[off + 2] as f32 / 255.0,
                            ];
                        }
                    }
                }
            }
        } else if app.ui.tex_tool == PaintTool::Paint || app.ui.tex_tool == PaintTool::Erase {
            if down && (resp.dragged() || resp.clicked() || resp.is_pointer_button_down_on()) {
                let x = ((pos.x - img_rect.left()) / px_per_texel_x).floor() as i32;
                let y = ((pos.y - img_rect.top()) / px_per_texel_y).floor() as i32;
                let color = if app.ui.tex_tool == PaintTool::Paint {
                    [
                        (app.ui.tex_color[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                        (app.ui.tex_color[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                        (app.ui.tex_color[2].clamp(0.0, 1.0) * 255.0).round() as u8,
                        255,
                    ]
                } else {
                    [0, 0, 0, 0]
                };
                let from = app.ui.last_paint_px.unwrap_or((x, y));
                for (px, py) in line_pixels(from, (x, y)) {
                    app.paint_pixel(ti, px, py, color);
                }
                app.ui.last_paint_px = Some((x, y));
            }
        }
    }
    if !down {
        app.ui.last_paint_px = None;
    }

    // Hover pixel readout (bottom-right of the panel).
    if let Some(pos) = resp.hover_pos() {
        let x = ((pos.x - img_rect.left()) / px_per_texel_x).floor() as i32;
        let y = ((pos.y - img_rect.top()) / px_per_texel_y).floor() as i32;
        if x >= 0 && y >= 0 && (x as u32) < tw && (y as u32) < th {
            if let Some(t) = app.project.textures.get(ti) {
                let off = ((y as u32 * tw + x as u32) * 4) as usize;
                if off + 4 <= t.rgba.len() {
                    let p = &t.rgba[off..off + 4];
                    let text = format!("texel {x}, {y}  rgba({}, {}, {}, {})", p[0], p[1], p[2], p[3]);
                    let g = painter.layout_no_wrap(text, FontId::monospace(11.0), theme::TEXT);
                    let bg = Rect::from_min_size(rect.right_bottom() - Vec2::new(g.size().x + 14.0, 24.0), Vec2::new(g.size().x + 10.0, 20.0));
                    painter.rect_filled(bg, CornerRadius::same(4), Color32::from_black_alpha(160));
                    painter.galley(bg.min + Vec2::new(5.0, 3.0), g, theme::TEXT);
                }
            }
        }
    }

    // Legend (top-right of panel).
    if let Some(cid) = match &app.selection {
        Some(Node::Cube(id)) => Some(id.clone()),
        Some(Node::Group(id)) => crate::render::scene::group_cubes(&app.project, id).into_iter().next(),
        None => None,
    } {
        if let Some(cube) = app.project.cube(&cid) {
            let text = format!("UV overlay: {} ({} face highlighted)", cube.name, FACE_NAMES[app.ui.selected_face.min(5)]);
            let g = painter.layout_no_wrap(text, FontId::proportional(11.0), theme::TEXT_DIM);
            let pos = rect.left_top() + Vec2::new(10.0, 8.0);
            painter.galley(pos, g, theme::TEXT_DIM);
        }
    }
}

/// Bresenham line between two texture pixels (inclusive).
fn line_pixels(a: (i32, i32), b: (i32, i32)) -> Vec<(i32, i32)> {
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
