//! Central 3D viewport: draws the offscreen scene texture and handles camera input.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Stroke, StrokeKind};

use crate::app::RustbenchApp;
use crate::ui::theme;

pub fn show(app: &mut RustbenchApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    let avail = ui.available_size();
    let (rect, response) = ui.allocate_exact_size(avail, egui::Sense::click_and_drag());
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

    let orbit_btn = response.dragged_by(egui::PointerButton::Primary) || response.dragged_by(egui::PointerButton::Secondary);
    if orbit_btn {
        let d = response.drag_delta();
        app.camera.orbit(d.x, d.y);
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if response.dragged_by(egui::PointerButton::Middle) {
        let d = response.drag_delta();
        app.camera.pan(d.x, d.y);
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    }

    if response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let mods = ui.input(|i| i.modifiers);
            app.click_viewport(pos, rect, mods);
        }
    } else if response.double_clicked() {
        if let Some(center) = app.selection_world_center() {
            app.camera.target = center;
            app.bump_scene();
        }
    }

    if hovered && !response.dragged() && !response.clicked() {
        if let Some(pos) = response.hover_pos() {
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
            painter.text(rect.center(), Align2::CENTER_CENTER, "wgpu renderer unavailable", FontId::proportional(16.0), theme::TEXT_DIM);
        }
    }

    // ---- HUD ----------------------------------------------------------------
    // Stats box (top-left).
    let stats = &app.mesh_stats;
    let lines = [
        format!("{:.0} FPS  |  frame {:.2} ms", app.fps.fps, app.fps.last_frame_ms),
        format!("mesh {:.2} ms  |  render {:.2} ms", stats.build_us as f64 / 1000.0, app.renderer.as_ref().map(|r| r.last_render_us).unwrap_or(0.0) as f64 / 1000.0),
        format!("{} cubes  |  {} faces  |  {} tris  |  {} verts", stats.cubes_drawn, stats.faces, stats.triangles, stats.vertices),
        format!("{}x{} px offscreen", size_px[0], size_px[1]),
    ];
    let box_rect = Rect::from_min_size(rect.min + egui::vec2(10.0, 10.0), egui::vec2(300.0, 16.0 + lines.len() as f32 * 15.0));
    painter.rect_filled(box_rect, CornerRadius::same(5), Color32::from_black_alpha(140));
    painter.rect_stroke(box_rect, CornerRadius::same(5), Stroke::new(1.0, Color32::from_white_alpha(22)), StrokeKind::Inside);
    for (i, line) in lines.iter().enumerate() {
        painter.text(
            box_rect.min + egui::vec2(8.0, 8.0 + i as f32 * 15.0),
            Align2::LEFT_TOP,
            line,
            FontId::monospace(11.0),
            if i == 0 { theme::OK } else { theme::TEXT },
        );
    }

    // Hint (bottom-left).
    let hint = "LMB: select (drag orbits)  |  RMB drag: orbit  |  MMB drag: pan  |  Wheel: zoom  |  Ctrl+click: select group  |  Double-click: focus";
    let hint_pos = rect.left_bottom() + egui::vec2(10.0, -8.0);
    painter.text(hint_pos, Align2::LEFT_BOTTOM, hint, FontId::proportional(11.0), Color32::from_white_alpha(110));

    // Selected element label (bottom-right).
    if let Some(sel) = &app.selection {
        let (kind, name) = match sel {
            crate::model::Node::Cube(id) => ("cube", app.project.cube(id).map(|c| c.name.clone()).unwrap_or_default()),
            crate::model::Node::Group(id) => ("group", app.project.group(id).map(|g| g.name.clone()).unwrap_or_default()),
        };
        let text = format!("Selected {kind}: {name}");
        painter.text(rect.right_bottom() + egui::vec2(-10.0, -8.0), Align2::RIGHT_BOTTOM, text, FontId::proportional(11.5), theme::WARN);
    }
}
