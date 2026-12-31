//! Outliner panel (right sidebar bottom): hierarchical element tree with
//! Blockbench-style rows, visibility toggles, inline rename and search.

use eframe::egui::{self, Align, Align2, Color32, CornerRadius, FontId, Layout, Pos2, Rect, Sense, Stroke, StrokeKind, UiBuilder, Vec2};

use crate::app::RustbenchApp;
use crate::model::Node;
use crate::ui::theme as t;

enum Action {
    Select { node: Node, toggle: bool, range: bool },
    ToggleVisible(Node),
    ToggleCollapse(String),
    StartRename(Node),
    CommitRename,
    CancelRename,
    Duplicate(Node),
    Copy(Node),
    Cut(Node),
    Delete(Node),
    ToggleLock(Node),
    AddCubeIn(Node),
    AddGroupIn(Node),
    CenterPivot(Node),
}

struct Row {
    node: Node,
    name: String,
    depth: usize,
    is_group: bool,
    /// Own visibility flag (eye icon).
    visibility: bool,
    /// Effective visibility including parents.
    effective: bool,
    locked: bool,
    group_collapsed: bool,
    has_children: bool,
}

fn group_contains_filter(app: &RustbenchApp, gid: &str, q: &str) -> bool {
    let Some(g) = app.project.group(gid) else { return false };
    if g.name.to_lowercase().contains(q) {
        return true;
    }
    g.children.iter().any(|ch| match ch {
        Node::Cube(id) => app
            .project
            .cube(id)
            .map(|c| c.name.to_lowercase().contains(q))
            .unwrap_or(false),
        Node::Group(id) => group_contains_filter(app, id, q),
    })
}

fn flatten(app: &RustbenchApp, nodes: &[Node], depth: usize, q: &str, out: &mut Vec<Row>) {
    for node in nodes {
        let (name, is_group, visibility, locked) = match node {
            Node::Cube(id) => match app.project.cube(id) {
                Some(c) => (c.name.clone(), false, c.visibility, app.ui.locked.contains(id)),
                None => continue,
            },
            Node::Group(id) => match app.project.group(id) {
                Some(g) => (g.name.clone(), true, g.visibility, app.ui.locked.contains(id)),
                None => continue,
            },
        };
        let id = match node {
            Node::Cube(id) | Node::Group(id) => id.clone(),
        };
        let mut has_children = false;
        let mut child_nodes: Vec<Node> = Vec::new();
        if is_group {
            if let Some(g) = app.project.group(&id) {
                child_nodes = g.children.clone();
                has_children = !child_nodes.is_empty();
            }
        }
        let self_matches = q.is_empty() || name.to_lowercase().contains(q);
        let descendants_match = !q.is_empty() && is_group && group_contains_filter(app, &id, q);
        if !self_matches && !descendants_match {
            continue;
        }
        let collapsed_flag = app.ui.collapsed.contains(&id);
        let effectively_collapsed = if q.is_empty() { collapsed_flag } else { false };
        let effective = crate::render::scene::node_visible(&app.project, node, None);
        out.push(Row {
            node: node.clone(),
            name,
            depth,
            is_group,
            visibility,
            effective,
            locked,
            group_collapsed: effectively_collapsed,
            has_children,
        });
        if is_group && has_children && !effectively_collapsed {
            if q.is_empty() {
                flatten(app, &child_nodes, depth + 1, q, out);
            } else {
                // While filtering, only descend into branches that contain matches.
                flatten(app, &child_nodes, depth + 1, q, out);
            }
        }
    }
}

pub fn show(app: &mut RustbenchApp, ui: &mut egui::Ui, _ctx: &egui::Context) {
    // Panel header (click to fold the outliner).
    let title = "OUTLINER";
    let header = t::panel_header_ex(ui, title, Some(if app.ui.outliner_collapsed { t::mi::EXPAND_MORE } else { t::mi::EXPAND_LESS }));
    if header.clicked() {
        app.ui.outliner_collapsed = !app.ui.outliner_collapsed;
    }
    if app.ui.outliner_collapsed {
        return;
    }

    let mut vis = ui.visuals().clone();
    vis.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    vis.widgets.inactive.bg_fill = Color32::TRANSPARENT;
    vis.widgets.hovered.weak_bg_fill = t::BG_ELEVATED;
    vis.widgets.hovered.bg_fill = t::BG_ELEVATED;
    vis.widgets.hovered.bg_stroke = Stroke::NONE;
    vis.widgets.active.weak_bg_fill = t::BG_SELECTED;
    vis.widgets.active.bg_fill = t::BG_SELECTED;
    ui.scope(|ui| {
        *ui.visuals_mut() = vis;
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 2.0);
        ui.spacing_mut().button_padding = Vec2::new(5.0, 2.0);

        // ---- toolbar -------------------------------------------------------
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            // "+" dropdown.
            ui.scope(|ui| {
                let mut v = ui.visuals().clone();
                v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                v.widgets.inactive.bg_fill = Color32::TRANSPARENT;
                v.widgets.hovered.weak_bg_fill = t::BG_ELEVATED;
                v.widgets.hovered.bg_fill = t::BG_ELEVATED;
                v.widgets.hovered.bg_stroke = Stroke::NONE;
                v.widgets.open.weak_bg_fill = t::BG_ELEVATED;
                v.widgets.open.bg_fill = t::BG_ELEVATED;
                v.widgets.open.bg_stroke = Stroke::NONE;
                *ui.visuals_mut() = v;
                ui.spacing_mut().button_padding = Vec2::new(4.0, 3.0);
                ui.menu_button(
                    t::icon_glyph(t::fa::PLUS, t::fa(), 14.0, t::TEXT),
                    |ui| {
                        ui.set_min_width(190.0);
                        if t::menu_item(ui, "Add Cube", "", true).clicked() {
                            ui.close();
                            app.add_cube();
                        }
                        if t::menu_item(ui, "Add Group", "", true).clicked() {
                            ui.close();
                            app.add_group();
                        }
                        if t::menu_item(ui, "Add CPM Part: Cape", "", true).clicked() {
                            ui.close();
                            app.add_cpm_part("cape");
                        }
                        if t::menu_item(ui, "Add CPM Part: Elytra", "", true).clicked() {
                            ui.close();
                            app.add_cpm_part("elytra");
                        }
                        if t::menu_item(ui, "Add CPM Part: Armor", "", true).clicked() {
                            ui.close();
                            app.add_cpm_part("armor");
                        }
                        if t::menu_item(ui, "Add CPM Part: Second Layer", "", true).clicked() {
                            ui.close();
                            app.add_cpm_part("layer2");
                        }
                    },
                );
            });
            if t::icon_button(ui, t::fa::FOLDER_PLUS, &t::fa(), 14.0, "Add group").clicked() {
                app.add_group();
            }
            let sort_col = if app.ui.outliner_sort { t::ACCENT } else { t::TEXT };
            let sort_resp = t::icon_button(ui, t::fa::SORT_AMOUNT_DOWN, &t::fa(), 13.0, "Sort by name (A-Z)");
            if app.ui.outliner_sort {
                ui.painter().rect_filled(sort_resp.rect.shrink(1.0), CornerRadius::same(4), t::BG_SELECTED);
                t::paint_icon(ui, sort_resp.rect, t::fa::SORT_AMOUNT_DOWN, &t::fa(), 13.0, sort_col);
            }
            if sort_resp.clicked() {
                app.ui.outliner_sort = !app.ui.outliner_sort;
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(2.0);
                if t::icon_button(ui, t::mi::MORE_VERT, &t::material(), 16.0, "Outliner options").clicked() {
                    // Collapse/expand helpers handled through the menu below.
                }
                // The count label is painted after we know the row count; reserve
                // a slot and draw it later. For now show selected / rows.
                let total = app.project.cubes.len() + app.project.groups.len();
                let sel = app.selection_set.len();
                let count = format!("{sel} / {total}");
                ui.add_space(2.0);
                ui.label(egui::RichText::new(count).size(12.0).color(t::TEXT_SUBTLE));
                ui.add_space(4.0);
                let search_active = app.ui.outliner_search_open || !app.ui.outliner_search.is_empty();
                let search_resp = t::icon_button_ex(ui, t::mi::SEARCH, &t::material(), 17.0, "Search outliner", search_active, true, 26.0);
                if search_resp.clicked() {
                    app.ui.outliner_search_open = !app.ui.outliner_search_open;
                    if !app.ui.outliner_search_open {
                        app.ui.outliner_search.clear();
                    }
                }
            });
        });

        // Expand/collapse-all menu under the kebab button is handled by the
        // small row of options when the search is open.
        if app.ui.outliner_search_open || !app.ui.outliner_search.is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                let w = ui.available_width() - 8.0;
                t::text_input(ui, &mut app.ui.outliner_search, w, "Search elements...");
            });
        }

        ui.add_space(2.0);

        // ---- rows ----------------------------------------------------------
        let roots = app.project.root.clone();
        let query = app.ui.outliner_search.trim().to_lowercase();
        let mut rows: Vec<Row> = Vec::new();
        if app.ui.outliner_sort {
            let mut sorted = roots.clone();
            sorted.sort_by_key(|n| node_name(app, n).to_lowercase());
            flatten(app, &sorted, 0, &query, &mut rows);
        } else {
            flatten(app, &roots, 0, &query, &mut rows);
        }
        let row_index: std::collections::HashMap<String, usize> = rows
            .iter()
            .enumerate()
            .map(|(i, r)| (crate::app::node_id(&r.node).to_string(), i))
            .collect();

        egui::ScrollArea::both()
            .id_salt("outliner_scroll")
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                if rows.is_empty() {
                    ui.add_space(24.0);
                    ui.vertical_centered(|ui| {
                        if query.is_empty() {
                            ui.label(egui::RichText::new("Empty project").color(t::TEXT_SUBTLE).size(13.0));
                            ui.label(egui::RichText::new("Use the + button to add cubes or groups.").color(t::TEXT_SUBTLE).size(11.0));
                        } else {
                            ui.label(egui::RichText::new("No matching elements").color(t::TEXT_SUBTLE).size(13.0));
                        }
                    });
                    return;
                }
                let mut actions: Vec<Action> = Vec::new();
                let full_w = ui.available_width().max(200.0);
                for row in &rows {
                    let id = match &row.node {
                        Node::Cube(id) | Node::Group(id) => id.clone(),
                    };
                    let row_h = 28.0;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(full_w, row_h), Sense::click());
                    let painter = ui.painter().clone();
                    let selected = app.is_selected(&row.node);
                    if selected {
                        painter.rect_filled(rect, CornerRadius::same(3), t::BG_SELECTED);
                    } else if resp.hovered() {
                        painter.rect_filled(rect, CornerRadius::same(3), Color32::from_white_alpha(8));
                    }

                    let cy = rect.center().y;
                    let x = rect.left() + 10.0 + row.depth as f32 * 14.0;

                    // chevron / spacer
                    let arrow_rect = Rect::from_min_size(Pos2::new(x - 4.0, rect.top()), Vec2::splat(18.0));
                    if row.is_group && row.has_children {
                        let glyph = if row.group_collapsed { t::mi::CHEVRON_RIGHT } else { t::mi::EXPAND_MORE };
                        painter.text(
                            arrow_rect.center(),
                            Align2::CENTER_CENTER,
                            glyph,
                            FontId::new(16.0, t::material()),
                            if selected { t::TEXT } else { t::TEXT_SUBTLE },
                        );
                    }
                    // icon
                    let icon_pos = Pos2::new(x + 16.0, cy);
                    let icon_color = if !row.effective {
                        Color32::from_rgb(84, 102, 128)
                    } else if row.is_group {
                        t::FOLDER_BLUE
                    } else {
                        t::CUBE_BLUE
                    };
                    if row.is_group {
                        let glyph = if row.group_collapsed || !row.has_children { t::fa::FOLDER } else { t::fa::FOLDER_OPEN };
                        painter.text(icon_pos, Align2::CENTER_CENTER, glyph, FontId::new(13.0, t::fa()), icon_color);
                    } else {
                        painter.text(icon_pos, Align2::CENTER_CENTER, t::fa::CUBE, FontId::new(12.0, t::fa()), icon_color);
                    }

                    // right side: eye + lock
                    let eye_rect = Rect::from_min_size(Pos2::new(rect.right() - 26.0, rect.top()), Vec2::new(24.0, row_h));
                    if row.locked {
                        painter.text(
                            Pos2::new(eye_rect.left() - 10.0, cy),
                            Align2::CENTER_CENTER,
                            t::fa::LOCK,
                            FontId::new(10.5, t::fa()),
                            t::WARN,
                        );
                    }
                    let eye_color = if row.visibility {
                        if selected { t::TEXT } else { t::TEXT_SUBTLE }
                    } else {
                        Color32::from_rgb(90, 94, 104)
                    };
                    let eye_glyph = if row.visibility { t::fa::EYE } else { t::fa::EYE_SLASH };
                    painter.text(eye_rect.center(), Align2::CENTER_CENTER, eye_glyph, FontId::new(12.5, t::fa()), eye_color);

                    let text_x = x + 30.0;
                    let renaming = matches!(&app.ui.rename, Some((n, _)) if n == &row.node);
                    if renaming {
                        let edit_rect = Rect::from_min_max(
                            Pos2::new(text_x - 2.0, rect.top() + 2.0),
                            Pos2::new(eye_rect.left() - 16.0, rect.bottom() - 2.0),
                        );
                        let mut child = ui.new_child(
                            UiBuilder::new()
                                .max_rect(edit_rect)
                                .layout(Layout::left_to_right(Align::Center)),
                        );
                        let mut commit = false;
                        let mut cancel = false;
                        if let Some((_, buf)) = app.ui.rename.as_mut() {
                            let te = child.add(
                                egui::TextEdit::singleline(buf)
                                    .desired_width(f32::INFINITY)
                                    .margin(egui::Margin::symmetric(4, 2)),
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
                        let text_color = if selected {
                            t::TEXT_LIGHT
                        } else if !row.effective {
                            Color32::from_rgb(120, 124, 134)
                        } else {
                            t::TEXT
                        };
                        // Clip long names before the eye icon.
                        let max_w = (eye_rect.left() - 22.0 - text_x).max(20.0);
                        let galley = painter.layout(
                            row.name.clone(),
                            FontId::proportional(13.5),
                            text_color,
                            max_w,
                        );
                        let pos = Pos2::new(text_x, cy - galley.size().y * 0.5);
                        painter.galley(pos, galley, text_color);
                    }

                    if !renaming {
                        let mods = ui.input(|i| i.modifiers);
                        let toggle = mods.ctrl || mods.command;
                        let range = mods.shift;
                        if resp.double_clicked() {
                            if let Some(pos) = resp.interact_pointer_pos() {
                                if !eye_rect.contains(pos) {
                                    actions.push(Action::StartRename(row.node.clone()));
                                }
                            }
                        } else if resp.clicked() {
                            if let Some(pos) = resp.interact_pointer_pos() {
                                if eye_rect.contains(pos) {
                                    actions.push(Action::ToggleVisible(row.node.clone()));
                                } else if row.is_group && row.has_children && arrow_rect.contains(pos) {
                                    actions.push(Action::ToggleCollapse(id.clone()));
                                } else {
                                    actions.push(Action::Select { node: row.node.clone(), toggle, range });
                                }
                            }
                        }
                        let node_for_menu = row.node.clone();
                        let is_group = row.is_group;
                        resp.context_menu(|ui| {
                            if t::menu_item(ui, "Rename", "F2", true).clicked() {
                                actions.push(Action::StartRename(node_for_menu.clone()));
                                ui.close();
                            }
                            if t::menu_item(ui, "Duplicate", "Ctrl+D", true).clicked() {
                                actions.push(Action::Duplicate(node_for_menu.clone()));
                                ui.close();
                            }
                            if t::menu_item(ui, "Copy", "Ctrl+C", true).clicked() {
                                actions.push(Action::Copy(node_for_menu.clone()));
                                ui.close();
                            }
                            if t::menu_item(ui, "Cut", "Ctrl+X", true).clicked() {
                                actions.push(Action::Cut(node_for_menu.clone()));
                                ui.close();
                            }
                            if is_group {
                                if t::menu_item(ui, "Add Cube Inside", "", true).clicked() {
                                    actions.push(Action::AddCubeIn(node_for_menu.clone()));
                                    ui.close();
                                }
                                if t::menu_item(ui, "Add Group Inside", "", true).clicked() {
                                    actions.push(Action::AddGroupIn(node_for_menu.clone()));
                                    ui.close();
                                }
                            }
                            ui.separator();
                            if t::menu_item(ui, "Toggle Visibility", "", true).clicked() {
                                actions.push(Action::ToggleVisible(node_for_menu.clone()));
                                ui.close();
                            }
                            if t::menu_item(ui, "Toggle Lock", "", true).clicked() {
                                actions.push(Action::ToggleLock(node_for_menu.clone()));
                                ui.close();
                            }
                            if t::menu_item(ui, "Center Pivot Point", "", true).clicked() {
                                actions.push(Action::CenterPivot(node_for_menu.clone()));
                                ui.close();
                            }
                            ui.separator();
                            if t::menu_item(ui, "Delete", "Del", true).clicked() {
                                actions.push(Action::Delete(node_for_menu.clone()));
                                ui.close();
                            }
                        });
                    }
                    let _ = StrokeKind::Inside;
                }
                apply_actions(app, actions, &row_index, &rows);
            });
    });
}

fn node_name(app: &RustbenchApp, node: &Node) -> String {
    match node {
        Node::Cube(id) => app.project.cube(id).map(|c| c.name.clone()).unwrap_or_default(),
        Node::Group(id) => app.project.group(id).map(|g| g.name.clone()).unwrap_or_default(),
    }
}

fn apply_actions(app: &mut RustbenchApp, actions: Vec<Action>, row_index: &std::collections::HashMap<String, usize>, rows: &[Row]) {
    for action in actions {
        match action {
            Action::Select { node, toggle, range } => {
                if toggle {
                    app.toggle_select(node);
                } else if range {
                    if let (Some(cur), Some(&to)) = (&app.selection, row_index.get(crate::app::node_id(&node))) {
                        if let Some(&from) = row_index.get(crate::app::node_id(cur)) {
                            let (a, b) = if from <= to { (from, to) } else { (to, from) };
                            let nodes: Vec<Node> = rows[a..=b].iter().map(|r| r.node.clone()).collect();
                            app.select_many(nodes);
                            app.select(Some(node));
                        } else {
                            app.select(Some(node));
                        }
                    } else {
                        app.select(Some(node));
                    }
                } else {
                    app.select(Some(node));
                }
            }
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
            Action::ToggleLock(n) => {
                let id = match &n {
                    Node::Cube(id) | Node::Group(id) => id.clone(),
                };
                if !app.ui.locked.remove(&id) {
                    app.ui.locked.insert(id);
                }
            }
            Action::ToggleCollapse(id) => {
                if !app.ui.collapsed.remove(&id) {
                    app.ui.collapsed.insert(id);
                }
            }
            Action::StartRename(n) => {
                let name = node_name(app, &n);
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
                    let current = node_name(app, &n);
                    if current == trimmed {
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
                    app.anim_rev += 1;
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
            Action::Copy(n) => {
                app.select(Some(n));
                app.copy_selected();
            }
            Action::Cut(n) => {
                app.select(Some(n));
                app.cut_selected();
            }
            Action::Delete(n) => {
                app.select(Some(n));
                app.delete_selected();
            }
            Action::AddCubeIn(n) => {
                app.select(Some(n));
                app.add_cube();
            }
            Action::AddGroupIn(n) => {
                app.select(Some(n));
                app.add_group();
            }
            Action::CenterPivot(n) => {
                app.select(Some(n));
                app.center_selected_pivots([true, true, true]);
            }
        }
    }
}
