//! Dialogs: About, New project, Settings, Find & Replace, close confirmation,
//! import notes and error reporter.

use eframe::egui::{self, RichText};

use crate::app::RustbenchApp;
use crate::ui::theme as t;
use crate::update::UpdatePhase;

pub fn show(app: &mut RustbenchApp, ctx: &egui::Context) {
    about(app, ctx);
    new_project(app, ctx);
    settings(app, ctx);
    resize_texture(app, ctx);
    update_dialog(app, ctx);
    find_replace(app, ctx);
    close_confirm(app, ctx);
    warnings(app, ctx);
    error(app, ctx);
}

fn about(app: &mut RustbenchApp, ctx: &egui::Context) {
    if !app.ui.show_about {
        return;
    }
    let mut open = true;
    egui::Window::new("About Rustbench")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(420.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(t::fa::CUBES).family(t::fa()).size(26.0).color(t::ACCENT));
                ui.vertical(|ui| {
                    ui.label(RichText::new("Rustbench").family(t::semibold()).size(21.0).color(t::TEXT_LIGHT));
                    ui.label(RichText::new("Native Rust rebuild of Blockbench with full CPM plugin support.").color(t::TEXT_SUBTLE).size(12.5));
                });
            });
            ui.add_space(10.0);
            t::section(ui, "FEATURES");
            for line in [
                "Outliner with hierarchy, visibility, multi-selection, inline rename and context menu",
                "3D viewport rendered with wgpu: orbit/pan/zoom camera, draggable move/resize/rotate gizmo",
                "Blockbench-exact cube geometry, Box UV, per-face UV rotation and CPM blockbench UVs",
                "CPM properties: glow, recolor, extrude, hidden, copy transform, item renderer, storeID",
                "Edit / Paint / Animate modes with Blockbench-style menus and toolbars",
                "CPM animation editing: animation list, timeline scrubbing, keyframe editing",
                "3D painting on the model, Resize Texture, Brush, Eraser, Color Picker, Bucket Fill",
                "Undo / redo history, .cpmproject and .bbmodel import/export",
                "Built-in update checker: detects newer GitHub releases, downloads, verifies and installs",
            ] {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(t::fa::CHECK).family(t::fa()).size(11.0).color(t::OK));
                    ui.label(RichText::new(line).size(12.5).color(t::TEXT));
                });
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Version {}", crate::update::CURRENT_VERSION)).color(t::TEXT_SUBTLE).size(11.5));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Close").clicked() {
                        app.ui.show_about = false;
                    }
                    if ui.button("Check for Updates...").clicked() {
                        app.ui.show_about = false;
                        app.update.show_dialog = true;
                        app.update.start_check();
                    }
                });
            });
        });
    app.ui.show_about = open && app.ui.show_about;
}

fn new_project(app: &mut RustbenchApp, ctx: &egui::Context) {
    if !app.ui.show_new_dialog {
        return;
    }
    let mut open = true;
    let mut create = false;
    let mut cancel = false;
    egui::Window::new("New CPM project")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(360.0);
            ui.label(RichText::new("Creates a fresh project with the vanilla six-part player rig.").color(t::TEXT));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Texture resolution").color(t::TEXT_SUBTLE).size(12.5));
                let mut w = app.ui.new_resolution[0] as f32;
                let mut h = app.ui.new_resolution[1] as f32;
                if t::num_field(ui, &mut w, 72.0, 1.0, 16.0..=4096.0, 0, Some(t::AXIS_X)).changed() {
                    app.ui.new_resolution[0] = w.round().clamp(16.0, 4096.0) as u32;
                }
                if t::num_field(ui, &mut h, 72.0, 1.0, 16.0..=4096.0, 0, Some(t::AXIS_Y)).changed() {
                    app.ui.new_resolution[1] = h.round().clamp(16.0, 4096.0) as u32;
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Skin type").color(t::TEXT_SUBTLE).size(12.5));
                let current = if app.ui.new_skin_type.eq_ignore_ascii_case("slim") { "Slim (Alex)" } else { "Classic (Steve)" };
                egui::ComboBox::from_id_salt("new_skin_type")
                    .selected_text(current)
                    .width(170.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut app.ui.new_skin_type, "default".to_string(), "Classic (Steve)");
                        ui.selectable_value(&mut app.ui.new_skin_type, "slim".to_string(), "Slim (Alex)");
                    });
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if t::primary_button(ui, "Create project").clicked() {
                    create = true;
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });
    if create {
        let [w, h] = app.ui.new_resolution;
        let skin = app.ui.new_skin_type.clone();
        app.create_cpm_project(w, h, &skin);
        app.ui.show_new_dialog = false;
    } else if !open || cancel {
        app.ui.show_new_dialog = false;
    }
}

fn settings(app: &mut RustbenchApp, ctx: &egui::Context) {
    if !app.ui.show_settings {
        return;
    }
    let mut open = true;
    egui::Window::new("Settings")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(380.0);
            t::section(ui, "VIEWPORT");
            ui.checkbox(&mut app.show_grid, "Show ground grid");
            ui.checkbox(&mut app.show_checker_bg, "Checkerboard background");
            ui.checkbox(&mut app.show_gizmo, "Show selection gizmo");
            ui.checkbox(&mut app.show_hud, "Performance overlay (mesh / render timings)");
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Gizmo space").color(t::TEXT_SUBTLE).size(12.5));
                egui::ComboBox::from_id_salt("settings_gizmo_space")
                    .selected_text(if app.ui.gizmo_world { "World" } else { "Parent" })
                    .width(120.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut app.ui.gizmo_world, false, "Parent");
                        ui.selectable_value(&mut app.ui.gizmo_world, true, "World");
                    });
            });
            t::section(ui, "STATUS BAR");
            ui.checkbox(&mut app.show_fps, "Show FPS counter");
            t::section(ui, "PAINT");
            ui.checkbox(&mut app.ui.tex_show_grid, "Show pixel grid");
            ui.checkbox(&mut app.ui.tex_show_uv, "Show UV overlay");
            ui.checkbox(&mut app.ui.tex_mirror, "Mirror painting");
            t::section(ui, "UPDATES");
            if ui
                .checkbox(&mut app.update.auto_check, "Check for updates automatically on startup")
                .changed()
            {
                crate::update::save_auto_check(app.update.auto_check);
            }
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Current version: v{}", crate::update::CURRENT_VERSION))
                        .color(t::TEXT_SUBTLE)
                        .size(12.0),
                );
                if ui.button("Check now...").clicked() {
                    app.ui.show_settings = false;
                    app.update.show_dialog = true;
                    app.update.start_check();
                }
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if t::primary_button(ui, "Done").clicked() {
                    app.ui.show_settings = false;
                }
                if ui.button("Reset layout").clicked() {
                    app.ui.left_split = 0.50;
                    app.ui.right_split = 0.46;
                    app.ui.left_top_collapsed = false;
                    app.ui.left_bottom_collapsed = false;
                    app.ui.outliner_collapsed = false;
                }
            });
        });
    if !open {
        app.ui.show_settings = false;
    }
}

fn resize_texture(app: &mut RustbenchApp, ctx: &egui::Context) {
    if !app.ui.show_resize_texture {
        return;
    }
    let Some(ti) = app.selected_texture_index() else {
        app.ui.show_resize_texture = false;
        return;
    };
    let (cur_w, cur_h, name) = match app.project.textures.get(ti) {
        Some(t) => (t.width, t.height, t.name.clone()),
        None => {
            app.ui.show_resize_texture = false;
            return;
        }
    };
    let mut open = true;
    let mut apply = false;
    let mut cancel = false;
    egui::Window::new("Resize texture")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(360.0);
            ui.label(
                RichText::new(format!("Texture \"{name}\" — currently {cur_w} x {cur_h} px"))
                    .color(t::TEXT_SUBTLE)
                    .size(12.5),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Width").color(t::TEXT).size(12.5));
                ui.add(egui::DragValue::new(&mut app.ui.resize_texture_w).range(1..=4096).speed(1.0));
                ui.add_space(10.0);
                ui.label(RichText::new("Height").color(t::TEXT).size(12.5));
                ui.add(egui::DragValue::new(&mut app.ui.resize_texture_h).range(1..=4096).speed(1.0));
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (w, h, label) in [
                    (cur_w * 2, cur_h * 2, "2x"),
                    (cur_w.max(128), cur_h.max(128), "128+"),
                    (512, 512, "512"),
                    (1024, 1024, "1024"),
                ] {
                    let (cw, ch) = (w.min(4096).max(1), h.min(4096).max(1));
                    if ui.small_button(label).clicked() {
                        app.ui.resize_texture_w = cw;
                        app.ui.resize_texture_h = ch;
                    }
                }
            });
            ui.add_space(8.0);
            ui.checkbox(&mut app.ui.resize_texture_scale, "Scale image pixels (keep UVs)");
            ui.label(
                RichText::new(if app.ui.resize_texture_scale {
                    "Resamples the image to the new size (nearest neighbour). UVs stay the same, so the model looks identical with more pixels to paint on."
                } else {
                    "Changes only the canvas: existing pixels stay at the top-left, new area is transparent, UVs unchanged."
                })
                .color(t::TEXT_SUBTLE)
                .size(11.5),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if t::primary_button(ui, "Resize").clicked() {
                    apply = true;
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });
    if apply {
        let w = app.ui.resize_texture_w.clamp(1, 4096);
        let h = app.ui.resize_texture_h.clamp(1, 4096);
        if app.resize_texture(ti, w, h, app.ui.resize_texture_scale) {
            app.ui.show_resize_texture = false;
        }
    } else if cancel || !open {
        app.ui.show_resize_texture = false;
    }
}

enum UpdateAction {
    Close,
    Check,
    Download,
    Restart,
    OpenPage(String),
}

fn update_dialog(app: &mut RustbenchApp, ctx: &egui::Context) {
    if !app.update.show_dialog {
        return;
    }
    let mut open = true;
    let mut action: Option<UpdateAction> = None;
    let phase = app.update.phase.clone();
    let current = app.update.current_version.clone();
    let title = match &phase {
        UpdatePhase::Available(_) => "Update available",
        UpdatePhase::Downloading { .. } => "Installing update",
        UpdatePhase::Installed { .. } => "Update installed",
        UpdatePhase::Checking => "Checking for updates",
        UpdatePhase::UpToDate { .. } => "Rustbench is up to date",
        UpdatePhase::Error { release: Some(_), .. } => "Update failed",
        UpdatePhase::Error { release: None, .. } => "Update check failed",
        UpdatePhase::Idle => "Check for Updates",
    };
    egui::Window::new(title)
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(460.0);
            ui.set_max_width(460.0);
            match phase {
                UpdatePhase::Idle => {
                    ui.label(RichText::new(format!("Current version: v{current}")).color(t::TEXT).size(13.0));
                    ui.add_space(6.0);
                    ui.label(RichText::new("Check GitHub Releases for a newer version of Rustbench.").color(t::TEXT_SUBTLE).size(12.5));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if t::primary_button(ui, "Check now").clicked() {
                            action = Some(UpdateAction::Check);
                        }
                        if ui.button("Close").clicked() {
                            action = Some(UpdateAction::Close);
                        }
                    });
                }
                UpdatePhase::Checking => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new("Checking GitHub Releases for updates...").color(t::TEXT).size(13.5));
                    });
                    ui.add_space(4.0);
                    ui.label(RichText::new(format!("Current version: v{current}")).color(t::TEXT_SUBTLE).size(12.0));
                }
                UpdatePhase::UpToDate { latest } => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(t::fa::CHECK).family(t::fa()).size(17.0).color(t::OK));
                        ui.label(RichText::new("You're up to date").family(t::semibold()).size(16.0).color(t::TEXT_LIGHT));
                    });
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("Rustbench v{current} is the latest release (GitHub latest: v{latest})."))
                            .color(t::TEXT)
                            .size(13.0),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if t::primary_button(ui, "Close").clicked() {
                            action = Some(UpdateAction::Close);
                        }
                        if ui.button("Check again").clicked() {
                            action = Some(UpdateAction::Check);
                        }
                    });
                }
                UpdatePhase::Available(release) => {
                    ui.label(
                        RichText::new(format!("Rustbench v{} is available", release.version))
                            .family(t::semibold())
                            .size(17.0)
                            .color(t::TEXT_LIGHT),
                    );
                    let mut sub = format!("You are running v{current}.");
                    if !release.published_at.is_empty() {
                        let date: String = release.published_at.chars().take(10).collect();
                        sub.push_str(&format!(" Published {date}."));
                    }
                    ui.label(RichText::new(sub).color(t::TEXT_SUBTLE).size(12.5));
                    ui.add_space(8.0);
                    t::section(ui, "RELEASE NOTES");
                    let notes = if release.body.trim().is_empty() {
                        "(No release notes provided.)".to_string()
                    } else {
                        release.body.clone()
                    };
                    egui::ScrollArea::vertical()
                        .id_salt("update_notes_scroll")
                        .max_height(220.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.add(egui::Label::new(RichText::new(notes).size(12.0).color(t::TEXT)).wrap());
                        });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if release.exe.is_some() && t::primary_button(ui, "Download & Install").clicked() {
                            action = Some(UpdateAction::Download);
                        }
                        if ui.button("Open Release Page").clicked() {
                            action = Some(UpdateAction::OpenPage(release.html_url.clone()));
                        }
                        if ui.button("Later").clicked() {
                            action = Some(UpdateAction::Close);
                        }
                    });
                }
                UpdatePhase::Downloading { release } => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new(format!("Downloading and installing Rustbench v{}...", release.version))
                                .family(t::semibold())
                                .size(15.0)
                                .color(t::TEXT_LIGHT),
                        );
                    });
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Rustbench is downloading the new executable in the background, verifying its size and SHA-256, then placing it beside the current one. You can keep working while it runs.",
                        )
                        .color(t::TEXT_SUBTLE)
                        .size(12.0),
                    );
                    ui.add_space(4.0);
                    ui.label(RichText::new(format!("Current version: v{current}")).color(t::TEXT_SUBTLE).size(11.5));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Hide").clicked() {
                            action = Some(UpdateAction::Close);
                        }
                        if ui.button("Open Release Page").clicked() {
                            action = Some(UpdateAction::OpenPage(release.html_url.clone()));
                        }
                    });
                }
                UpdatePhase::Installed { release } => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(t::fa::CHECK).family(t::fa()).size(18.0).color(t::OK));
                        ui.label(
                            RichText::new(format!("Rustbench v{} is installed", release.version))
                                .family(t::semibold())
                                .size(17.0)
                                .color(t::TEXT_LIGHT),
                        );
                    });
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!(
                            "Restart Rustbench to start using v{} (you were running v{current}).",
                            release.version
                        ))
                        .color(t::TEXT)
                        .size(13.0),
                    );
                    if app.dirty {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!(
                                "Unsaved changes in \"{}\" will be lost if you restart now. Save your project first if you want to keep them.",
                                app.project.name
                            ))
                            .color(t::WARN)
                            .size(12.0),
                        );
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if t::primary_button(ui, "Restart now").clicked() {
                            action = Some(UpdateAction::Restart);
                        }
                        if ui.button("Later").clicked() {
                            action = Some(UpdateAction::Close);
                        }
                    });
                }
                UpdatePhase::Error { message, release } => {
                    let heading = if release.is_some() { "Update failed" } else { "Update check failed" };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(t::fa::EXCLAMATION).family(t::fa()).size(17.0).color(t::ERROR));
                        ui.label(RichText::new(heading).family(t::semibold()).size(16.0).color(t::TEXT_LIGHT));
                    });
                    ui.add_space(4.0);
                    ui.add(egui::Label::new(RichText::new(message).color(t::ERROR).size(12.5)).wrap());
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if let Some(r) = &release {
                            if r.exe.is_some() && t::primary_button(ui, "Retry download").clicked() {
                                action = Some(UpdateAction::Download);
                            }
                            if ui.button("Open Release Page").clicked() {
                                action = Some(UpdateAction::OpenPage(r.html_url.clone()));
                            }
                        } else if t::primary_button(ui, "Try again").clicked() {
                            action = Some(UpdateAction::Check);
                        }
                        if ui.button("Close").clicked() {
                            action = Some(UpdateAction::Close);
                        }
                    });
                }
            }
        });
    if !open {
        app.update.show_dialog = false;
    }
    // Optional automation hook used by the end-to-end update test: starts the
    // download as soon as an update is offered.
    let action = match action {
        Some(action) => Some(action),
        None if std::env::var_os("RUSTBENCH_UPDATE_AUTO_DOWNLOAD").is_some()
            && matches!(app.update.phase, UpdatePhase::Available(_)) =>
        {
            Some(UpdateAction::Download)
        }
        None => None,
    };
    let Some(action) = action else { return };
    match action {
        UpdateAction::Close => app.update.show_dialog = false,
        UpdateAction::Check => {
            app.update.show_dialog = true;
            app.update.start_check();
        }
        UpdateAction::Download => {
            if !app.update.start_download() {
                app.update.show_dialog = true;
            }
        }
        UpdateAction::OpenPage(url) => {
            if let Err(e) = crate::update::open_url(&url) {
                app.ui.error = Some(e);
            }
        }
        UpdateAction::Restart => {
            let reopen = if app.dirty { None } else { app.path.as_deref() };
            match crate::update::restart_with(reopen) {
                Ok(()) => {
                    app.update.show_dialog = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Err(e) => app.ui.error = Some(e),
            }
        }
    }
}

fn find_replace(app: &mut RustbenchApp, ctx: &egui::Context) {
    if !app.ui.show_find {
        return;
    }
    let mut open = true;
    egui::Window::new("Find and Replace")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(360.0);
            ui.label(RichText::new("Replace text in cube and group names.").color(t::TEXT_SUBTLE).size(12.0));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Find").color(t::TEXT_SUBTLE).size(12.5));
                t::text_input(ui, &mut app.ui.find_text, 200.0, "text to find");
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("Replace").color(t::TEXT_SUBTLE).size(12.5));
                t::text_input(ui, &mut app.ui.replace_text, 180.0, "replacement");
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if t::primary_button(ui, "Replace All").clicked() {
                    let find = app.ui.find_text.clone();
                    let repl = app.ui.replace_text.clone();
                    if find.is_empty() {
                        app.toast("Enter text to find");
                    } else {
                        app.push_undo();
                        let n = app.find_replace_names(&find, &repl);
                        if n == 0 {
                            app.undo_stack.pop();
                            app.toast("No matching names");
                        }
                    }
                }
                if ui.button("Close").clicked() {
                    app.ui.show_find = false;
                }
            });
        });
    if !open {
        app.ui.show_find = false;
    }
}

fn close_confirm(app: &mut RustbenchApp, ctx: &egui::Context) {
    if !app.ui.show_close_confirm {
        return;
    }
    let mut open = true;
    let mut save_then_close = false;
    let mut discard = false;
    let mut cancel = false;
    egui::Window::new("Close project")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(360.0);
            if app.dirty {
                ui.label(RichText::new(format!("Save changes to \"{}\" before closing?", app.project.name)).color(t::TEXT).size(13.5));
            } else {
                ui.label(RichText::new(format!("Close \"{}\"?", app.project.name)).color(t::TEXT).size(13.5));
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if t::primary_button(ui, "Save").clicked() {
                    save_then_close = true;
                }
                if ui.button(if app.dirty { "Don't Save" } else { "Close" }).clicked() {
                    discard = true;
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });
    if save_then_close {
        app.save();
        if !app.dirty {
            app.create_free_project();
            app.ui.show_close_confirm = false;
        }
    } else if discard {
        app.create_free_project();
        app.ui.show_close_confirm = false;
    } else if cancel || !open {
        app.ui.show_close_confirm = false;
    }
}

fn warnings(app: &mut RustbenchApp, ctx: &egui::Context) {
    if !app.ui.show_warnings {
        return;
    }
    let mut open = true;
    egui::Window::new("Import notes")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_size([460.0, 260.0])
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label(RichText::new(format!("{} note(s) while loading the project:", app.ui.warnings.len())).color(t::WARN));
            ui.separator();
            egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                for w in &app.ui.warnings {
                    ui.label(w);
                }
            });
            ui.add_space(6.0);
            if t::primary_button(ui, "Dismiss").clicked() {
                app.ui.show_warnings = false;
            }
        });
    if !open {
        app.ui.show_warnings = false;
    }
}

fn error(app: &mut RustbenchApp, ctx: &egui::Context) {
    let Some(msg) = app.ui.error.clone() else { return };
    let mut open = true;
    let mut dismiss = false;
    egui::Window::new("Error")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_max_width(520.0);
            ui.label(RichText::new(msg).color(t::ERROR));
            ui.add_space(8.0);
            if t::primary_button(ui, "OK").clicked() {
                dismiss = true;
            }
        });
    if dismiss || !open {
        app.ui.error = None;
    }
}
