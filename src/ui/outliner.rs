//! Left side panel: hierarchical outliner with selection, visibility, rename and context menu.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Vec2};

use crate::app::RustbenchApp;
use crate::model::Node;
use crate::ui::theme;

enum Action {
    Select(Node),
    ToggleVisible(Node),
    ToggleCollapse(String),
    StartRename(Node),
    CommitRename,
    CancelRename,
    Duplicate(Node),
    Delete(Node),
}

pub fn show(app: &mut RustbenchApp, ui: &mut egui::Ui, _ctx: &egui::Context) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("OUTLINER").strong().color(theme::ACCENT).size(12.5));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{} cubes / {} groups", app.project.cubes.len(), app.project.groups.len()))
                    .color(theme::TEXT_DIM)
                    .size(11.0),
            );
        });
    });
    ui.add_space(2.0);
    ui.horizontal_wrapped(|ui| {
        if ui.button("+ Cube").on_hover_text("Add a cube inside the selected group").clicked() {
            app.add_cube();
        }
        if ui.button("+ Group").on_hover_text("Add a group inside the selected group").clicked() {
            app.add_group();
        }
        if ui.add_enabled(app.selection.is_some(), egui::Button::new("Dup")).on_hover_text("Duplicate (Ctrl+D)").clicked() {
            app.duplicate_selected();
        }
        if ui.add_enabled(app.selection.is_some(), egui::Button::new("Del")).on_hover_text("Delete (Del)").clicked() {
            app.delete_selected();
        }
        if ui.add_enabled(app.selection.is_some(), egui::Button::new("Up")).on_hover_text("Move up").clicked() {
            app.move_selected(-1);
        }
        if ui.add_enabled(app.selection.is_some(), egui::Button::new("Down")).on_hover_text("Move down").clicked() {
            app.move_selected(1);
        }
    });
    ui.add_space(3.0);
    ui.separator();

    let roots = app.project.root.clone();
    egui::ScrollArea::both().auto_shrink([false; 2]).show(ui, |ui| {
        if roots.is_empty() {
            ui.add_space(16.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Empty project").color(theme::TEXT_DIM));
                ui.label(RichText::new("Use + Cube / + Group or open a .cpmproject").color(theme::TEXT_DIM).size(11.0));
            });
            return;
        }
        let mut actions: Vec<Action> = Vec::new();
        render_list(app, ui, &roots, 0, &mut actions);
        apply_actions(app, actions);
    });
}

fn render_list(app: &mut RustbenchApp, ui: &mut egui::Ui, nodes: &[Node], depth: usize, actions: &mut Vec<Action>) {
    for node in nodes {
        let (name, visible, is_group, node_id, icon_color) = match node {
            Node::Cube(id) => match app.project.cube(id) {
                Some(c) => (c.name.clone(), c.visibility, false, id.clone(), theme::ACCENT),
                None => continue,
            },
            Node::Group(id) => match app.project.group(id) {
                Some(g) => (g.name.clone(), g.visibility, true, id.clone(), theme::WARN),
                None => continue,
            },
        };
        let selected = app.selection.as_ref() == Some(node);
        let collapsed = is_group && app.ui.collapsed.contains(&node_id);
        let row_h = 22.0;
        let width = ui.available_width().max(140.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::click());
        let painter = ui.painter().clone();
        if selected {
            painter.rect_filled(rect, CornerRadius::same(3), theme::ACCENT_DIM);
        } else if resp.hovered() {
            painter.rect_filled(rect, CornerRadius::same(3), theme::BG_WIDGET);
        }

        let x = rect.left() + 4.0 + depth as f32 * 13.0;
        let arrow_rect = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::splat(row_h));
        if is_group {
            let c = arrow_rect.center();
            let pts: Vec<Pos2> = if collapsed {
                vec![Pos2::new(c.x - 2.5, c.y - 4.0), Pos2::new(c.x + 3.5, c.y), Pos2::new(c.x - 2.5, c.y + 4.0)]
            } else {
                vec![Pos2::new(c.x - 4.0, c.y - 2.5), Pos2::new(c.x + 4.0, c.y - 2.5), Pos2::new(c.x, c.y + 3.5)]
            };
            let col = if selected { Color32::WHITE } else { theme::TEXT_DIM };
            painter.add(egui::Shape::convex_polygon(pts, col, egui::Stroke::NONE));
        }
        let icon_center = Pos2::new(x + 22.0, rect.center().y);
        let icon_rect = Rect::from_center_size(icon_center, Vec2::new(9.0, 9.0));
        if is_group {
            painter.rect_stroke(icon_rect, CornerRadius::same(2), egui::Stroke::new(1.6, icon_color), egui::StrokeKind::Inside);
        } else {
            painter.rect_filled(icon_rect, CornerRadius::same(2), icon_color);
        }

        let eye_rect = Rect::from_min_size(Pos2::new(rect.right() - 26.0, rect.top()), Vec2::new(22.0, row_h));
        let text_x = x + 34.0;
        let renaming = matches!(&app.ui.rename, Some((n, _)) if n == node);

        if renaming {
            let edit_rect = Rect::from_min_max(Pos2::new(text_x, rect.top() + 1.0), Pos2::new(eye_rect.left() - 2.0, rect.bottom() - 1.0));
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(edit_rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            let mut commit = false;
            let mut cancel = false;
            if let Some((_, buf)) = app.ui.rename.as_mut() {
                let te = child.add(
                    egui::TextEdit::singleline(buf)
                        .desired_width(f32::INFINITY)
                        .margin(egui::Margin::symmetric(3, 1)),
                );
                if app.ui.rename_focus {
                    te.request_focus();
                    app.ui.rename_focus = false;
                }
                let enter = child.input(|i| i.key_pressed(egui::Key::Enter));
                let esc = child.input(|i| i.key_pressed(egui::Key::Escape));
                if esc {
                    cancel = true;
                } else if enter || te.lost_focus() {
                    commit = true;
                }
            }
            if commit {
                actions.push(Action::CommitRename);
            } else if cancel {
                actions.push(Action::CancelRename);
            }
        } else {
            painter.text(
                Pos2::new(text_x, rect.center().y),
                Align2::LEFT_CENTER,
                &name,
                FontId::proportional(13.0),
                if visible { theme::TEXT } else { theme::TEXT_DIM },
            );
            let eye_c = eye_rect.center();
            if visible {
                painter.circle_filled(eye_c, 4.5, if selected { Color32::WHITE } else { theme::TEXT_DIM });
            } else {
                painter.circle_stroke(eye_c, 4.0, egui::Stroke::new(1.4, Color32::from_rgb(96, 102, 116)));
            }
        }

        if !renaming {
            if resp.double_clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    if !eye_rect.contains(pos) && !(is_group && arrow_rect.contains(pos)) {
                        actions.push(Action::StartRename(node.clone()));
                    }
                }
            } else if resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    if eye_rect.contains(pos) {
                        actions.push(Action::ToggleVisible(node.clone()));
                    } else if is_group && arrow_rect.contains(pos) {
                        actions.push(Action::ToggleCollapse(node_id.clone()));
                    } else {
                        actions.push(Action::Select(node.clone()));
                    }
                }
            }
            let node_for_menu = node.clone();
            let group_for_menu = is_group;
            resp.context_menu(|ui| {
                if ui.button("Rename").clicked() {
                    actions.push(Action::StartRename(node_for_menu.clone()));
                    ui.close();
                }
                if ui.button("Duplicate").clicked() {
                    actions.push(Action::Duplicate(node_for_menu.clone()));
                    ui.close();
                }
                if ui.button("Toggle visibility").clicked() {
                    actions.push(Action::ToggleVisible(node_for_menu.clone()));
                    ui.close();
                }
                if group_for_menu && ui.button("Add cube inside").clicked() {
                    actions.push(Action::Select(node_for_menu.clone()));
                    ui.close();
                }
                ui.separator();
                if ui.button("Delete").clicked() {
                    actions.push(Action::Delete(node_for_menu.clone()));
                    ui.close();
                }
            });
        }

        if is_group && !collapsed {
            if let Some(g) = app.project.group(&node_id) {
                let children = g.children.clone();
                if !children.is_empty() {
                    render_list(app, ui, &children, depth + 1, actions);
                }
            }
        }
    }
}

fn apply_actions(app: &mut RustbenchApp, actions: Vec<Action>) {
    for action in actions {
        match action {
            Action::Select(n) => app.select(Some(n)),
            Action::ToggleVisible(n) => match &n {
                Node::Cube(id) => {
                    if let Some(c) = app.project.cube_mut(id) {
                        c.visibility = !c.visibility;
                        app.commit_change();
                    }
                }
                Node::Group(id) => {
                    if let Some(g) = app.project.group_mut(id) {
                        g.visibility = !g.visibility;
                        app.commit_change();
                    }
                }
            },
            Action::ToggleCollapse(id) => {
                if !app.ui.collapsed.remove(&id) {
                    app.ui.collapsed.insert(id);
                }
            }
            Action::StartRename(n) => {
                let name = match &n {
                    Node::Cube(id) => app.project.cube(id).map(|c| c.name.clone()),
                    Node::Group(id) => app.project.group(id).map(|g| g.name.clone()),
                }
                .unwrap_or_default();
                app.ui.rename = Some((n.clone(), name));
                app.ui.rename_focus = true;
                app.select(Some(n));
            }
            Action::CommitRename => {
                if let Some((n, text)) = app.ui.rename.take() {
                    let trimmed = text.trim().to_string();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let current = match &n {
                        Node::Cube(id) => app.project.cube(id).map(|c| c.name.clone()),
                        Node::Group(id) => app.project.group(id).map(|g| g.name.clone()),
                    };
                    if current.as_deref() == Some(trimmed.as_str()) {
                        continue;
                    }
                    app.push_undo();
                    match &n {
                        Node::Cube(id) => {
                            if let Some(c) = app.project.cube_mut(id) {
                                c.name = trimmed;
                            }
                        }
                        Node::Group(id) => {
                            if let Some(g) = app.project.group_mut(id) {
                                g.name = trimmed;
                            }
                        }
                    }
                    app.mark_dirty();
                }
            }
            Action::CancelRename => {
                app.ui.rename = None;
            }
            Action::Duplicate(n) => {
                app.select(Some(n));
                app.duplicate_selected();
            }
            Action::Delete(n) => {
                app.select(Some(n));
                app.delete_selected();
            }
        }
    }
}
