//! CPM animation list and transport controls (right panel tab).

use eframe::egui::{self, RichText};

use crate::app::RustbenchApp;
use crate::ui::theme;

struct AnimInfo {
    name: String,
    file: String,
    duration: f32,
    frames: usize,
    looping: bool,
    additive: bool,
}

fn describe(file: &str, v: &serde_json::Value) -> AnimInfo {
    let name = v.get("name").and_then(|n| n.as_str()).filter(|s| !s.is_empty()).map(|s| s.to_string()).unwrap_or_else(|| {
        let stem = file.rsplit('/').next().unwrap_or(file);
        let stem = stem.strip_suffix(".json").unwrap_or(stem);
        let stem = stem.trim_start_matches("v_global_").trim_start_matches("v_");
        stem.trim_end_matches('_').to_string()
    });
    AnimInfo {
        name,
        file: file.to_string(),
        duration: v.get("duration").and_then(|d| d.as_f64()).unwrap_or(1000.0).max(1.0) as f32,
        frames: v.get("frames").and_then(|f| f.as_array()).map(|a| a.len()).unwrap_or(0),
        looping: v.get("loop").and_then(|b| b.as_bool()).unwrap_or(false),
        additive: v.get("additive").and_then(|b| b.as_bool()).unwrap_or(false),
    }
}

pub fn tab(app: &mut RustbenchApp, ui: &mut egui::Ui) {
    ui.add_space(6.0);
    ui.label(RichText::new("CPM ANIMATIONS").strong().color(theme::ACCENT).size(12.0));
    let infos: Vec<AnimInfo> = app.project.cpm.animations.iter().map(|(f, v)| describe(f, v)).collect();
    if infos.is_empty() {
        ui.add_space(4.0);
        ui.label(RichText::new("No CPM animations in this project.").color(theme::TEXT_DIM).size(12.0));
        ui.label(
            RichText::new("CPM animations are read from the project's animations/ folder and exported back unchanged.")
                .color(theme::TEXT_DIM)
                .size(10.5),
        );
    } else {
        ui.label(RichText::new("Select an animation to preview it on the model.").color(theme::TEXT_DIM).size(11.0));
        ui.add_space(4.0);
        let mut select: Option<Option<usize>> = None;
        for (i, info) in infos.iter().enumerate() {
            let selected = app.anim.selected == Some(i);
            let resp = egui::Frame::new()
                .fill(if selected { theme::ACCENT_DIM } else { theme::BG_PANEL_ALT })
                .corner_radius(egui::CornerRadius::same(4))
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(if info.name.is_empty() { &info.file } else { &info.name }).strong().size(12.5));
                            ui.label(
                                RichText::new(format!("{:.0} ms  |  {} frames", info.duration, info.frames))
                                    .color(theme::TEXT_DIM)
                                    .size(10.5),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if info.additive {
                                theme::badge(ui, "ADD", theme::ACCENT_DIM);
                            }
                            if info.looping {
                                theme::badge(ui, "LOOP", theme::ACCENT_DIM);
                            }
                        });
                    });
                })
                .response;
            let resp = resp.interact(egui::Sense::click());
            if resp.clicked() {
                select = Some(if selected { None } else { Some(i) });
            }
            ui.add_space(3.0);
        }
        if let Some(sel) = select {
            app.select_animation(sel);
        }
    }

    if let Some(idx) = app.anim.selected {
        if let Some(info) = infos.get(idx) {
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(4.0);
            ui.label(RichText::new(format!("Preview: {}", if info.name.is_empty() { &info.file } else { &info.name })).strong().size(12.5));
            ui.horizontal(|ui| {
                let play_label = if app.anim.playing { "Pause" } else { "Play" };
                if ui.button(play_label).clicked() {
                    app.anim.playing = !app.anim.playing;
                    if app.anim.playing && app.anim.time_ms >= info.duration - 0.5 {
                        app.anim.time_ms = 0.0;
                        app.anim_rev += 1;
                    }
                }
                if ui.button("Stop").clicked() {
                    app.anim.playing = false;
                    app.anim.time_ms = 0.0;
                    app.anim_rev += 1;
                }
                ui.label(RichText::new("Speed").color(theme::TEXT_DIM).size(12.0));
                if ui.add(egui::DragValue::new(&mut app.anim.speed).speed(0.02).range(0.05..=4.0).max_decimals(2)).changed() {
                    // speed only affects playback
                }
            });
            let mut t = app.anim.time_ms.clamp(0.0, info.duration);
            if ui.add(egui::Slider::new(&mut t, 0.0..=info.duration).show_value(false).text("timeline")).changed() {
                app.anim.time_ms = t;
                app.anim_rev += 1;
            }
            ui.label(
                RichText::new(format!("{:.0} / {:.0} ms  |  {}  |  {}", app.anim.time_ms, info.duration, if info.additive { "additive" } else { "absolute" }, if info.looping { "looping" } else { "one-shot" }))
                    .color(theme::TEXT_DIM)
                    .size(10.5),
            );
            ui.label(RichText::new(format!("file: {}", info.file)).color(theme::TEXT_DIM).size(10.0).monospace());
            if ui.button("Clear preview").clicked() {
                app.select_animation(None);
            }
            ui.label(
                RichText::new("Preview applies frame deltas to CPM storeIDs. Colors use the CPM recolor channel.")
                    .color(theme::TEXT_DIM)
                    .size(10.5),
            );
        }
    }

    if !app.project.animations.is_empty() {
        ui.add_space(8.0);
        ui.separator();
        ui.label(RichText::new(format!("Blockbench animations: {}", app.project.animations.len())).color(theme::TEXT_DIM).size(11.0));
    }
}
