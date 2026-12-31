//! Central 3D viewport: offscreen wgpu scene, Blockbench camera navigation,
//! selection gizmo, orbit axis widget and optional HUD.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use glam::{Mat4, Vec3};

use crate::app::RustbenchApp;
use crate::model::Node;
use crate::render::scene::{node_world, OrbitCamera};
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

    // LMB click selects; double click focuses the selection.
    if response.double_clicked() {
        if let Some(center) = app.selection_world_center() {
            app.camera.target = center;
            app.bump_scene();
        } else if let Some(pos) = response.interact_pointer_pos() {
            // Double-click on an element: focus on the picked cube.
            let nx = (pos.x - rect.left()) / rect.width() * 2.0 - 1.0;
            let ny = 1.0 - (pos.y - rect.top()) / rect.height() * 2.0;
            let aspect = rect.width() / rect.height();
            let (o, d) = app.camera.ray_ndc(nx, ny, aspect);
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
            let mods = ui.input(|i| i.modifiers);
            app.click_viewport(pos, rect, mods);
        }
    } else if hovered && !response.dragged() {
        if let Some(pos) = response.hover_pos() {
            // Only recompute hover when the pointer moved or state is dirty.
            let mods = ui.input(|i| i.modifiers);
            app.hover_viewport(pos, rect, mods);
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
        if app.mode != crate::app::EditorMode::Paint {
            draw_selection_gizmo(app, &painter, rect);
        }
        draw_orbit_axis(&painter, rect, &app.camera);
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
    let node = app.selection.as_ref()?;
    let anim = if app.anim_overrides.is_empty() { None } else { Some(&app.anim_overrides) };
    let world = node_world(&app.project, node, anim);
    let local_origin = match node {
        Node::Cube(id) => Vec3::from_array(app.project.cube(id)?.origin),
        Node::Group(id) => Vec3::from_array(app.project.group(id)?.origin),
    };
    let pivot_world = world.transform_point3(local_origin);
    // Parent world-space rotation (identity for root nodes).
    let parent_basis = match app.project.parent_of(node) {
        Some(pid) => {
            let pw = node_world(&app.project, &Node::Group(pid), anim);
            let r = Mat4::from_mat3(glam::Mat3::from_mat4(pw));
            r
        }
        None => Mat4::IDENTITY,
    };
    Some((pivot_world, parent_basis))
}

fn world_to_screen(camera: &OrbitCamera, p: Vec3, rect: Rect) -> Option<Pos2> {
    let aspect = rect.width() / rect.height();
    camera
        .project(p, aspect, rect.width(), rect.height())
        .map(|(x, y)| Pos2::new(rect.left() + x, rect.top() + y))
}

fn draw_selection_gizmo(app: &RustbenchApp, painter: &egui::Painter, rect: Rect) {
    let Some((pivot, parent_basis)) = selection_pivot(app) else { return };
    let Some(center) = world_to_screen(&app.camera, pivot, rect) else { return };
    if !rect.contains(center) {
        return;
    }
    let len = (app.camera.distance * 0.15).clamp(8.0, 28.0);
    let basis = if app.ui.gizmo_world { Mat4::IDENTITY } else { parent_basis };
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
        let base = tip - n * 9.0;
        clip.line_segment([center, base], Stroke::new(2.6, color));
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
    clip.rect_filled(sq, CornerRadius::same(1), Color32::from_rgb(245, 246, 250));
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
