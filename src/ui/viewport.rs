//! Central 3D viewport: offscreen wgpu scene, Blockbench camera navigation,
//! selection gizmo, orbit axis widget and optional HUD.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use glam::{Mat4, Vec3};

use crate::app::{EditTool, EditorMode, PaintTool, RustbenchApp};
use crate::render::scene::OrbitCamera;
use crate::ui::theme as t;

pub fn show(app: &mut RustbenchApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    let avail = ui.available_size();
    let (rect, response) = ui.allocate_exact_size(avail, Sense::click_and_drag());
    app.viewport_rect = Some(rect);
    let ppp = ctx.pixels_per_point();
    let size_px = [
        (rect.width() * ppp).round().max(1.0) as u32,
        (rect.height() * ppp).round().max(1.0) as u32,
    ];

    let hovered = response.hovered() || response.dragged();
    if hovered {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.01 {
            app.camera.zoom(scroll);
        }
    }

    // Blockbench navigation: RMB drag = orbit, MMB drag = pan, wheel = zoom.
    let orbit_btn = response.dragged_by(egui::PointerButton::Secondary);
    if orbit_btn {
        let d = response.drag_delta();
        if d != Vec2::ZERO {
            app.camera.orbit(d.x, d.y);
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        }
    } else if response.dragged_by(egui::PointerButton::Middle) {
        let d = response.drag_delta();
        app.camera.pan(d.x, d.y);
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    }

    let modifiers = ui.input(|i| i.modifiers);
    let primary_down = ui.input(|i| i.pointer.primary_down());
    let paint_mode = app.mode == EditorMode::Paint;
    let edit_mode = app.mode == EditorMode::Edit;
    let gizmo_enabled = edit_mode && app.show_gizmo;

    // ---- interactive selection gizmo (Edit mode) ---------------------------
    if gizmo_enabled {
        if app.gizmo_drag.is_some() {
            if primary_down {
                if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                    app.update_gizmo_drag(pos, modifiers.ctrl || modifiers.command);
                }
            }
            if !primary_down || response.drag_stopped_by(egui::PointerButton::Primary) {
                app.end_gizmo_drag();
            }
            if app.gizmo_drag.is_some() {
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            }
        } else if response.drag_started_by(egui::PointerButton::Primary) {
            if let Some(press) = ui.input(|i| i.pointer.press_origin()) {
                if let Some(axis) = gizmo_hit(app, rect, press) {
                    app.begin_gizmo_drag(app.edit_tool, axis, press, rect, modifiers.alt);
                }
            }
        }
    }
    if gizmo_enabled && app.gizmo_drag.is_none() {
        app.gizmo_hover = if hovered && !response.dragged() {
            ui.input(|i| i.pointer.hover_pos()).and_then(|p| gizmo_hit(app, rect, p))
        } else {
            None
        };
    } else {
        app.gizmo_hover = None;
    }
    if app.gizmo_hover.is_some() {
        ctx.set_cursor_icon(egui::CursorIcon::Grab);
    }

    // ---- primary button actions --------------------------------------------
    if paint_mode {
        // Paint directly on the model: click & drag on a textured face.
        if primary_down && (response.is_pointer_button_down_on() || response.dragged()) {
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                if rect.contains(pos) && !overlay_button_at(rect, pos) {
                    app.paint_model_at(pos, rect);
                    ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                }
            }
        }
        if !primary_down {
            app.ui.last_world_paint = None;
        }
    } else if response.double_clicked() {
        // Double click focuses the selection (or the picked element).
        if let Some(center) = app.selection_world_center() {
            app.camera.target = center;
            app.bump_scene();
        } else if let Some(pos) = response.interact_pointer_pos() {
            let (o, d) = app.viewport_ray(pos, rect);
            if let Some(node) = crate::render::scene::pick_target(&app.project, None, o, d, false) {
                app.select(Some(node));
                if let Some(center) = app.selection_world_center() {
                    app.camera.target = center;
                    app.bump_scene();
                }
            }
        }
    } else if response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let on_gizmo = gizmo_enabled && gizmo_hit(app, rect, pos).is_some();
            if !on_gizmo {
                app.click_viewport(pos, rect, modifiers);
            }
        }
    } else if hovered && !response.dragged() {
        if let Some(pos) = response.hover_pos() {
            if app.gizmo_hover.is_none() {
                app.hover_viewport(pos, rect, modifiers);
            }
        }
    }

    // Render the scene offscreen and blit it into the viewport rect.
    let tex = app.render_viewport(size_px);
    let painter = ui.painter_at(rect);
    match tex {
        Some(tex_id) => {
            let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
            painter.image(tex_id, rect, uv, Color32::WHITE);
        }
        None => {
            painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(20, 23, 28));
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "wgpu renderer unavailable",
                FontId::proportional(16.0),
                t::TEXT_SUBTLE,
            );
        }
    }

    // ---- selection gizmo ---------------------------------------------------
    if app.show_gizmo {
        if app.mode == EditorMode::Edit {
            draw_selection_gizmo(app, &painter, rect);
        }
        draw_orbit_axis(&painter, rect, &app.camera);
    }

    // ---- active drag readout ------------------------------------------------
    if let Some(drag) = &app.gizmo_drag {
        let text = drag.label();
        if !text.is_empty() {
            let g = painter.layout_no_wrap(text, FontId::proportional(12.5), t::TEXT_LIGHT);
            let size = g.size() + egui::vec2(12.0, 8.0);
            let pointer = ui.input(|i| i.pointer.hover_pos()).unwrap_or(rect.center());
            let mut min = pointer + egui::vec2(16.0, 16.0);
            min.x = min.x.min(rect.right() - size.x - 4.0).max(rect.left() + 4.0);
            min.y = min.y.min(rect.bottom() - size.y - 4.0).max(rect.top() + 4.0);
            let bg = Rect::from_min_size(min, size);
            painter.rect_filled(bg, CornerRadius::same(4), Color32::from_black_alpha(190));
            painter.rect_stroke(bg, CornerRadius::same(4), Stroke::new(1.0, Color32::from_white_alpha(30)), StrokeKind::Inside);
            painter.galley(bg.min + egui::vec2(6.0, 4.0), g, t::TEXT_LIGHT);
        }
    }

    // ---- paint cursor (Paint mode) -----------------------------------------
    if paint_mode {
        let tool = app.ui.tex_tool;
        if matches!(tool, PaintTool::Paint | PaintTool::Erase | PaintTool::Fill | PaintTool::Pick) {
            if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
                if rect.contains(pos) && !overlay_button_at(rect, pos) {
                    painter.circle_stroke(pos, 7.0, Stroke::new(1.5, Color32::WHITE));
                    painter.circle_stroke(pos, 8.5, Stroke::new(1.0, Color32::from_black_alpha(170)));
                }
            }
        }
    }

    // ---- viewport overlay buttons (top-right) ------------------------------
    draw_overlay_buttons(app, ui, rect);

    // ---- optional performance HUD -----------------------------------------
    if app.show_hud {
        let stats = &app.mesh_stats;
        let lines = [
            format!("{:.0} FPS  |  frame {:.2} ms", app.fps.fps, app.fps.last_frame_ms),
            format!(
                "mesh {:.2} ms  |  render {:.2} ms",
                stats.build_us as f64 / 1000.0,
                app.renderer.as_ref().map(|r| r.last_render_us).unwrap_or(0.0) as f64 / 1000.0
            ),
            format!("{} cubes  |  {} faces  |  {} tris  |  {} verts", stats.cubes_drawn, stats.faces, stats.triangles, stats.vertices),
            format!("{}x{} px offscreen", size_px[0], size_px[1]),
        ];
        let box_rect = Rect::from_min_size(rect.min + egui::vec2(10.0, 44.0), egui::vec2(310.0, 16.0 + lines.len() as f32 * 15.0));
        painter.rect_filled(box_rect, CornerRadius::same(5), Color32::from_black_alpha(140));
        painter.rect_stroke(box_rect, CornerRadius::same(5), Stroke::new(1.0, Color32::from_white_alpha(22)), StrokeKind::Inside);
        for (i, line) in lines.iter().enumerate() {
            painter.text(
                box_rect.min + egui::vec2(8.0, 8.0 + i as f32 * 15.0),
                Align2::LEFT_TOP,
                line,
                FontId::monospace(11.0),
                if i == 0 { t::OK } else { t::TEXT },
            );
        }
    }
}

fn draw_overlay_buttons(app: &mut RustbenchApp, ui: &mut egui::Ui, rect: Rect) {
    // Two small transparent buttons at the top-right corner, like Blockbench's
    // viewport screenshot / view settings buttons.
    let btn_size = Vec2::new(28.0, 26.0);
    let gap = 4.0;
    let right = rect.right() - 12.0;
    let top = rect.top() + 10.0;
    let settings_rect = Rect::from_min_size(Pos2::new(right - btn_size.x, top), btn_size);
    let grid_rect = Rect::from_min_size(Pos2::new(right - btn_size.x * 2.0 - gap, top), btn_size);

    let p = ui.painter_at(rect);
    for (r, glyph) in [(grid_rect, t::mi::GRID_ON), (settings_rect, t::mi::TUNE)] {
        p.rect_filled(r, CornerRadius::same(4), Color32::from_black_alpha(70));
        p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, Color32::from_white_alpha(16)), StrokeKind::Inside);
        p.text(r.center(), Align2::CENTER_CENTER, glyph, FontId::new(16.0, t::material()), t::TEXT_LIGHT);
    }

    let grid_resp = ui.interact(grid_rect, ui.scope_id().with("vp_btn_grid"), Sense::click());
    let grid_resp = grid_resp.on_hover_text("Toggle ground grid");
    if grid_resp.hovered() || grid_resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(grid_rect, CornerRadius::same(4), t::ACCENT);
        ui.painter().text(grid_rect.center(), Align2::CENTER_CENTER, t::mi::GRID_ON, FontId::new(16.0, t::material()), t::ACCENT_TEXT);
    }
    if grid_resp.clicked() {
        app.show_grid = !app.show_grid;
        app.bump_scene();
    }
    let set_resp = ui.interact(settings_rect, ui.scope_id().with("vp_btn_tune"), Sense::click());
    let set_resp = set_resp.on_hover_text("Viewport settings");
    if set_resp.hovered() || set_resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(settings_rect, CornerRadius::same(4), t::ACCENT);
        ui.painter().text(settings_rect.center(), Align2::CENTER_CENTER, t::mi::TUNE, FontId::new(16.0, t::material()), t::ACCENT_TEXT);
    }
    if set_resp.clicked() {
        app.ui.show_settings = true;
    }
}

/// Pivot (world position + parent rotation basis) of the primary selection.
fn selection_pivot(app: &RustbenchApp) -> Option<(Vec3, Mat4)> {
    app.selection_pivot()
}

/// True when the pointer is over one of the two overlay buttons at the
/// viewport top-right corner (so painting there does not fire).
fn overlay_button_at(rect: Rect, pos: Pos2) -> bool {
    let right = rect.right() - 12.0;
    let top = rect.top() + 10.0;
    let r = Rect::from_min_size(Pos2::new(right - 60.0, top), Vec2::new(60.0, 26.0));
    r.contains(pos)
}

/// Screen-space distance from a point to a segment.
fn point_segment_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    if len2 < 1e-6 {
        return (p - a).length();
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}

/// Visual/hit length of the gizmo axes at the current camera distance.
fn gizmo_len(app: &RustbenchApp) -> f32 {
    (app.camera.distance * 0.15).clamp(8.0, 28.0) * 1.6
}

/// Hit-tests the gizmo handles at viewport-local `pos`. Returns the axis
/// index (0..2) or 3 for the free-move center handle.
fn gizmo_hit(app: &RustbenchApp, rect: Rect, pos: Pos2) -> Option<usize> {
    if !matches!(app.edit_tool, EditTool::Move | EditTool::Resize | EditTool::Rotate) {
        return None;
    }
    let (pivot, parent_basis) = selection_pivot(app)?;
    let center = world_to_screen(&app.camera, pivot, rect)?;
    if !rect.contains(center) {
        return None;
    }
    let len = gizmo_len(app);
    let basis = if app.ui.gizmo_world { Mat4::IDENTITY } else { parent_basis };
    let mut best: Option<(usize, f32)> = None;
    for (i, axis) in [Vec3::X, Vec3::Y, Vec3::Z].into_iter().enumerate() {
        let dir = basis.transform_vector3(axis).normalize_or_zero();
        if dir == Vec3::ZERO {
            continue;
        }
        let Some(tip) = world_to_screen(&app.camera, pivot + dir * len, rect) else { continue };
        let d = point_segment_dist(pos, center, tip);
        if d <= 10.0 && best.map(|(_, bd)| d < bd).unwrap_or(true) {
            best = Some((i, d));
        }
    }
    if app.edit_tool == EditTool::Move && (pos - center).length() <= 9.0 && best.is_none() {
        return Some(3);
    }
    best.map(|(i, _)| i)
}

fn world_to_screen(camera: &OrbitCamera, p: Vec3, rect: Rect) -> Option<Pos2> {
    let aspect = rect.width() / rect.height();
    camera
        .project(p, aspect, rect.width(), rect.height())
        .map(|(x, y)| Pos2::new(rect.left() + x, rect.top() + y))
}

fn draw_selection_gizmo(app: &RustbenchApp, painter: &egui::Painter, rect: Rect) {
    if !matches!(app.edit_tool, EditTool::Move | EditTool::Resize | EditTool::Rotate) {
        return;
    }
    let Some((pivot, parent_basis)) = selection_pivot(app) else { return };
    let Some(center) = world_to_screen(&app.camera, pivot, rect) else { return };
    if !rect.contains(center) {
        return;
    }
    let len = gizmo_len(app);
    let basis = if app.ui.gizmo_world { Mat4::IDENTITY } else { parent_basis };
    let active_axis = app.gizmo_drag.as_ref().map(|d| d.axis).or(app.gizmo_hover);
    let axes = [
        (Vec3::X, t::AXIS_X, "X"),
        (Vec3::Y, t::AXIS_Y, "Y"),
        (Vec3::Z, t::AXIS_Z, "Z"),
    ];
    // Draw axes ordered from far to near relative to camera for nicer overlap.
    let mut order: Vec<(usize, f32)> = axes
        .iter()
        .enumerate()
        .map(|(i, (a, _, _))| {
            let dir = basis.transform_vector3(*a);
            let tip = pivot + dir * len;
            let depth = (tip - app.camera.eye()).length_squared();
            (i, depth)
        })
        .collect();
    order.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    let clip = painter.with_clip_rect(rect);
    for (i, _) in order {
        let (axis, color, label) = axes[i];
        let dir = basis.transform_vector3(axis);
        let tip_world = pivot + dir * len;
        let Some(tip) = world_to_screen(&app.camera, tip_world, rect) else { continue };
        let d = tip - center;
        let l = d.length();
        if l < 2.0 {
            continue;
        }
        let n = d / l;
        let highlight = active_axis == Some(i);
        let color = if highlight { Color32::WHITE } else { color };
        let width = if highlight { 3.6 } else { 2.6 };
        let base = tip - n * 9.0;
        clip.line_segment([center, base], Stroke::new(width, color));
        // Arrow head triangle.
        let perp = Vec2::new(-n.y, n.x);
        let head = vec![tip, base + perp * 4.2, base - perp * 4.2];
        clip.add(egui::Shape::convex_polygon(head, color, Stroke::NONE));
        // Axis letter slightly past the tip.
        let lp = tip + n * 10.0;
        clip.text(lp, Align2::CENTER_CENTER, label, FontId::proportional(11.0), color);
    }

    // Center handle.
    let sq = Rect::from_center_size(center, Vec2::splat(9.0));
    let center_active = active_axis == Some(3);
    clip.rect_filled(
        sq,
        CornerRadius::same(1),
        if center_active { Color32::from_rgb(255, 212, 92) } else { Color32::from_rgb(245, 246, 250) },
    );
    clip.rect_stroke(sq, CornerRadius::same(1), Stroke::new(1.0, Color32::from_rgb(30, 32, 38)), StrokeKind::Inside);
}

fn draw_orbit_axis(painter: &egui::Painter, rect: Rect, camera: &OrbitCamera) {
    let center = Pos2::new(rect.right() - 44.0, rect.bottom() - 46.0);
    let radius = 22.0;
    painter.circle_filled(center, 32.0, Color32::from_black_alpha(70));
    painter.circle_stroke(center, 32.0, Stroke::new(1.0, Color32::from_white_alpha(20)));

    let view = camera.view_matrix();
    // For each axis: view-space direction and facing depth (+z = toward camera).
    let mut axes: Vec<(Vec3, Color32, &'static str, Vec3)> = vec![
        (Vec3::X, t::AXIS_X, "X", view.transform_vector3(Vec3::X)),
        (Vec3::Y, t::AXIS_Y, "Y", view.transform_vector3(Vec3::Y)),
        (Vec3::Z, t::AXIS_Z, "Z", view.transform_vector3(Vec3::Z)),
    ];
    axes.sort_by(|a, b| a.3.z.partial_cmp(&b.3.z).unwrap_or(std::cmp::Ordering::Equal));
    // Negative (back) halves first.
    for (_, color, _, v) in &axes {
        let p = center + Vec2::new(-v.x, v.y) * radius;
        let c = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 120);
        painter.line_segment([center, p], Stroke::new(2.0, c));
        painter.circle_filled(p, 3.5, c);
    }
    for (_, color, label, v) in &axes {
        let p = center + Vec2::new(v.x, -v.y) * radius;
        let facing = ((v.z + 1.0) * 0.5).clamp(0.0, 1.0);
        let r = 7.5 + facing * 2.0;
        let c = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), (150.0 + facing * 105.0) as u8);
        painter.line_segment([center, p], Stroke::new(2.6, c));
        painter.circle_filled(p, r, color.gamma_multiply(0.75 + 0.25 * facing));
        let txt_col = Color32::from_rgb(12, 14, 18);
        painter.text(p, Align2::CENTER_CENTER, *label, FontId::proportional(10.5), txt_col);
    }
    // Center dot.
    painter.circle_filled(center, 4.0, Color32::from_rgb(210, 214, 224));
    painter.circle_stroke(center, 4.0, Stroke::new(1.0, Color32::from_black_alpha(120)));
}
