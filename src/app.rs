//! Application state and eframe integration for the Rustbench editor.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use eframe::egui;
use eframe::egui_wgpu;
use glam::Vec3;

use crate::io;
use crate::model::{
    Cube, Face, Format, Group, Node, Project, Texture, new_store_id, new_uuid,
};
use crate::render::gpu::SceneRenderer;
use crate::render::scene::{
    AnimOverrides, AnimPose, MeshStats, OrbitCamera, build_scene_mesh, node_world, pick_target,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintTool {
    None,
    Paint,
    Erase,
    Pick,
}

#[derive(Clone, Debug)]
pub struct AnimPlayer {
    pub selected: Option<usize>,
    pub time_ms: f32,
    pub playing: bool,
    pub speed: f32,
}

impl Default for AnimPlayer {
    fn default() -> Self {
        Self { selected: None, time_ms: 0.0, playing: false, speed: 1.0 }
    }
}

pub struct FpsMeter {
    pub frames: u32,
    pub accum: f32,
    pub fps: f32,
    pub last_frame_ms: f32,
    last: Instant,
}

impl Default for FpsMeter {
    fn default() -> Self {
        Self { frames: 0, accum: 0.0, fps: 0.0, last_frame_ms: 0.0, last: Instant::now() }
    }
}

impl FpsMeter {
    pub fn tick(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32();
        self.last = now;
        self.last_frame_ms = dt * 1000.0;
        self.frames += 1;
        self.accum += dt;
        if self.accum >= 0.5 {
            self.fps = self.frames as f32 / self.accum;
            self.frames = 0;
            self.accum = 0.0;
        }
    }
}

pub struct UiState {
    pub status: String,
    pub warnings: Vec<String>,
    pub show_warnings: bool,
    pub show_about: bool,
    pub show_new_dialog: bool,
    pub new_resolution: [u32; 2],
    pub new_skin_type: String,
    pub error: Option<String>,
    pub collapsed: HashSet<String>,
    pub egui_textures: HashMap<String, (u64, egui::TextureHandle)>,
    pub tex_zoom: f32,
    pub tex_tool: PaintTool,
    pub tex_color: [f32; 3],
    pub selected_texture: Option<String>,
    pub rename: Option<(Node, String)>,
    pub rename_focus: bool,
    pub last_warnings_title: String,
    pub right_tab: crate::ui::RightTab,
    pub selected_face: usize,
    /// Snapshot of the project taken when the current interaction started.
    pub edit_base: Option<Project>,
    pub last_paint_px: Option<(i32, i32)>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            status: "Ready".into(),
            warnings: Vec::new(),
            show_warnings: false,
            show_about: false,
            show_new_dialog: false,
            new_resolution: [64, 64],
            new_skin_type: "default".into(),
            error: None,
            collapsed: HashSet::new(),
            egui_textures: HashMap::new(),
            tex_zoom: 0.0,
            tex_tool: PaintTool::None,
            tex_color: [0.92, 0.36, 0.42],
            selected_texture: None,
            rename: None,
            rename_focus: false,
            last_warnings_title: String::new(),
            right_tab: crate::ui::RightTab::Element,
            selected_face: 0,
            edit_base: None,
            last_paint_px: None,
        }
    }
}

pub struct RustbenchApp {
    pub project: Project,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub selection: Option<Node>,
    pub hovered: Option<Node>,
    pub camera: OrbitCamera,
    pub show_grid: bool,
    pub render_state: Option<egui_wgpu::RenderState>,
    pub renderer: Option<SceneRenderer>,
    pub undo_stack: Vec<Project>,
    pub redo_stack: Vec<Project>,
    /// Bumped whenever the scene mesh needs rebuilding.
    pub scene_rev: u64,
    pub mesh_built_rev: u64,
    pub texture_rev: u64,
    pub mesh_stats: MeshStats,
    pub fps: FpsMeter,
    pub anim: AnimPlayer,
    pub anim_overrides: AnimOverrides,
    pub anim_rev: u64,
    pub anim_built_rev: u64,
    pub ui: UiState,
    pub frame_count: u32,
    pub screenshot_path: Option<PathBuf>,
    pub screenshot_requested: bool,
    pub screenshot_done: Arc<AtomicBool>,
    pub viewport_rect: Option<egui::Rect>,
    pub viewport_tex: Option<egui::TextureId>,
    pub title_dirty: bool,
}

impl RustbenchApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial: Option<PathBuf>) -> Self {
        let render_state = cc.wgpu_render_state.clone();
        let renderer = render_state.as_ref().map(|rs| SceneRenderer::new(&rs.device, &rs.queue));
        let mut app = Self {
            project: Project::new_cpm("untitled"),
            path: None,
            dirty: false,
            selection: None,
            hovered: None,
            camera: OrbitCamera::default(),
            show_grid: true,
            render_state,
            renderer,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            scene_rev: 1,
            mesh_built_rev: 0,
            texture_rev: 1,
            mesh_stats: MeshStats::default(),
            fps: FpsMeter::default(),
            anim: AnimPlayer::default(),
            anim_overrides: AnimOverrides::new(),
            anim_rev: 0,
            anim_built_rev: 0,
            ui: UiState::default(),
            frame_count: 0,
            screenshot_path: std::env::var_os("RUSTBENCH_SCREENSHOT").map(PathBuf::from),
            screenshot_requested: false,
            screenshot_done: Arc::new(AtomicBool::new(false)),
            viewport_rect: None,
            viewport_tex: None,
            title_dirty: true,
        };
        crate::ui::theme::apply(&cc.egui_ctx);
        if let Some(path) = initial {
            app.open_path(&path);
        } else if let Some(env_path) = std::env::var_os("RUSTBENCH_OPEN") {
            app.open_path(Path::new(&env_path));
        }
        // Optional startup automation hooks (used by the screenshot regression script).
        if let Ok(sel) = std::env::var("RUSTBENCH_SELECT") {
            if let Some(c) = app.project.cubes.iter().find(|c| c.name == sel) {
                app.selection = Some(Node::Cube(c.uuid.clone()));
            } else if let Some(g) = app.project.groups.iter().find(|g| g.name == sel) {
                app.selection = Some(Node::Group(g.uuid.clone()));
            }
        }
        if let Ok(tab) = std::env::var("RUSTBENCH_TAB") {
            app.ui.right_tab = match tab.as_str() {
                "project" => crate::ui::RightTab::Project,
                "textures" => crate::ui::RightTab::Textures,
                "animations" => crate::ui::RightTab::Animations,
                _ => crate::ui::RightTab::Element,
            };
        }
        if let Ok(anim) = std::env::var("RUSTBENCH_ANIM") {
            let idx = anim.parse::<usize>().ok().or_else(|| {
                app.project
                    .cpm
                    .animations
                    .iter()
                    .position(|(f, v)| v.get("name").and_then(|n| n.as_str()) == Some(anim.as_str()) || f.contains(&anim))
            });
            if let Some(i) = idx {
                if i < app.project.cpm.animations.len() {
                    app.select_animation(Some(i));
                    if let Ok(t) = std::env::var("RUSTBENCH_ANIM_TIME") {
                        if let Ok(ms) = t.parse::<f32>() {
                            app.anim.time_ms = ms;
                            app.anim_rev += 1;
                        }
                    }
                }
            }
        }
        app
    }

    pub fn toast(&mut self, msg: impl Into<String>) {
        self.ui.status = msg.into();
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
        self.scene_rev += 1;
        self.title_dirty = true;
    }

    pub fn bump_scene(&mut self) {
        self.scene_rev += 1;
    }

    /// Marks the project dirty after an interactive property edit, turning the
    /// snapshot captured at interaction start into a single undo step.
    pub fn commit_change(&mut self) {
        if let Some(base) = self.ui.edit_base.take() {
            self.undo_stack.push(base);
            if self.undo_stack.len() > 64 {
                self.undo_stack.remove(0);
            }
            self.redo_stack.clear();
        }
        self.mark_dirty();
    }

    /// Replaces the project with a fresh vanilla six-part CPM rig (keeping textures).
    pub fn reset_to_vanilla_rig(&mut self) {
        self.push_undo();
        let textures = self.project.textures.clone();
        let name = self.project.name.clone();
        let skin_type = self.project.cpm.skin_type.clone();
        let mut p = Project::new_cpm(&name);
        p.cpm.skin_type = skin_type;
        if !textures.is_empty() {
            p.textures = textures;
            // Re-point the fresh rig cubes at the first texture.
            let tex_id = p.textures[0].uuid.clone();
            for c in &mut p.cubes {
                for f in &mut c.faces {
                    f.texture = Some(tex_id.clone());
                }
            }
        }
        self.project = p;
        self.selection = None;
        self.hovered = None;
        self.ui.collapsed.clear();
        self.anim_rev += 1;
        self.texture_rev += 1;
        self.mark_dirty();
        self.toast("Reset to vanilla rig");
    }

    /// Removes a texture and clears face references to it.
    pub fn remove_texture(&mut self, index: usize) {
        if self.project.textures.len() <= 1 || index >= self.project.textures.len() {
            return;
        }
        self.push_undo();
        let removed = self.project.textures.remove(index);
        for c in &mut self.project.cubes {
            for f in &mut c.faces {
                if f.texture.as_deref() == Some(removed.uuid.as_str()) {
                    f.texture = None;
                }
            }
        }
        if self.ui.selected_texture.as_deref() == Some(removed.uuid.as_str()) {
            self.ui.selected_texture = self.project.textures.first().map(|t| t.uuid.clone());
        }
        self.texture_rev += 1;
        self.mark_dirty();
        self.toast(format!("Removed texture '{}'", removed.name));
    }

    /// Re-encodes PNG bytes for textures whose pixels changed since last save.
    pub fn sync_dirty_pngs(&mut self) {
        for t in &mut self.project.textures {
            if t.dirty {
                if let Ok(png) = crate::model::encode_png(t.width, t.height, &t.rgba) {
                    t.png = png;
                    t.dirty = false;
                }
            }
        }
    }

    pub fn push_undo(&mut self) {
        self.undo_stack.push(self.project.clone());
        if self.undo_stack.len() > 64 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            let cur = std::mem::replace(&mut self.project, prev);
            self.redo_stack.push(cur);
            self.after_history_change();
            self.toast("Undo");
        }
    }

    pub fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            let cur = std::mem::replace(&mut self.project, next);
            self.undo_stack.push(cur);
            self.after_history_change();
            self.toast("Redo");
        }
    }

    fn after_history_change(&mut self) {
        self.dirty = true;
        if let Some(sel) = &self.selection {
            if !self.project.contains_node(sel) {
                self.selection = None;
            }
        }
        if self.anim.selected.map(|i| i >= self.project.cpm.animations.len()).unwrap_or(false) {
            self.anim.selected = None;
            self.anim.playing = false;
        }
        self.anim_rev += 1;
        self.scene_rev += 1;
        self.title_dirty = true;
    }

    // -----------------------------------------------------------------------
    // File operations
    // -----------------------------------------------------------------------

    pub fn set_project(&mut self, project: Project, path: Option<PathBuf>, warnings: Vec<String>) {
        self.project = project;
        self.path = path;
        self.dirty = false;
        self.selection = None;
        self.hovered = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.anim = AnimPlayer::default();
        self.anim_overrides.clear();
        self.anim_rev += 1;
        self.texture_rev += 1;
        self.scene_rev += 1;
        self.ui.collapsed.clear();
        self.ui.rename = None;
        self.ui.selected_texture = self.project.default_texture().map(|t| t.uuid.clone());
        self.camera = OrbitCamera::default();
        self.ui.warnings = warnings;
        self.ui.show_warnings = !self.ui.warnings.is_empty();
        self.title_dirty = true;
    }

    pub fn open_path(&mut self, path: &Path) {
        match io::load_project_file(path) {
            Ok(loaded) => {
                let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let wc = loaded.warnings.len();
                self.set_project(loaded.project, Some(path.to_path_buf()), loaded.warnings);
                self.toast(if wc > 0 { format!("Opened {name} with {wc} warning(s)") } else { format!("Opened {name}") });
            }
            Err(e) => {
                self.ui.error = Some(format!("Failed to open {}:\n{e}", path.display()));
                self.toast(format!("Failed to open {}", path.display()));
            }
        }
    }

    pub fn save_to(&mut self, path: &Path) {
        self.sync_dirty_pngs();
        match io::save_project_file(&self.project, path) {
            Ok(warnings) => {
                let is_export = self.path.as_deref() != Some(path);
                self.path = Some(path.to_path_buf());
                self.dirty = false;
                self.title_dirty = true;
                let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                self.toast(format!("{} {name}", if is_export { "Exported to" } else { "Saved" }));
                if !warnings.is_empty() {
                    self.ui.warnings = warnings;
                    self.ui.show_warnings = true;
                }
            }
            Err(e) => {
                self.ui.error = Some(format!("Failed to save {}:\n{e}", path.display()));
                self.toast(format!("Failed to save {}", path.display()));
            }
        }
    }

    pub fn save(&mut self) {
        match self.path.clone() {
            Some(p) => self.save_to(&p),
            None => self.save_as_dialog(),
        }
    }

    pub fn save_as_dialog(&mut self) {
        let default_name = format!("{}.cpmproject", self.project.name);
        let ext = if self.project.format == Format::Cpm { "cpmproject" } else { "bbmodel" };
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter(if ext == "cpmproject" { "CPM project" } else { "Blockbench model" }, &[ext])
            .save_file()
        {
            let path = ensure_extension(path, ext);
            self.save_to(&path);
        }
    }

    pub fn open_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Blockbench / CPM projects", &["cpmproject", "bbmodel", "json"])
            .pick_file()
        {
            self.open_path(&path);
        }
    }

    pub fn export_as_dialog(&mut self, ext: &str) {
        let default_name = format!("{}.{ext}", self.project.name);
        let label = if ext == "cpmproject" { "CPM project" } else { "Blockbench model" };
        if let Some(path) = rfd::FileDialog::new().set_file_name(&default_name).add_filter(label, &[ext]).save_file() {
            let path = ensure_extension(path, ext);
            self.save_to(&path);
        }
    }

    pub fn create_cpm_project(&mut self, width: u32, height: u32, skin_type: &str) {
        let mut p = Project::new_cpm("untitled");
        p.texture_width = width;
        p.texture_height = height;
        p.cpm.skin_type = skin_type.to_string();
        // Rebuild the rig with the requested resolution and skin type.
        p.cubes.clear();
        p.groups.clear();
        p.root.clear();
        p.textures.clear();
        let mut skin = Texture::blank("skin", "skin", width, height);
        skin.uv_width = width;
        skin.uv_height = height;
        p.textures.push(skin);
        p.build_default_cpm_rig();
        self.set_project(p, None, Vec::new());
        self.toast(format!("New CPM project ({width}x{height}, {skin_type})"));
    }

    pub fn create_free_project(&mut self) {
        let p = Project::new_free("untitled");
        self.set_project(p, None, Vec::new());
        self.toast("New free project");
    }

    // -----------------------------------------------------------------------
    // Editing operations
    // -----------------------------------------------------------------------

    fn unique_cube_name(&self, base: &str) -> String {
        let mut i = 0;
        loop {
            let name = if i == 0 { base.to_string() } else { format!("{base}{i}") };
            if !self.project.cubes.iter().any(|c| c.name == name) {
                return name;
            }
            i += 1;
        }
    }

    fn unique_group_name(&self, base: &str) -> String {
        let mut i = 0;
        loop {
            let name = if i == 0 { base.to_string() } else { format!("{base}{i}") };
            if !self.project.groups.iter().any(|g| g.name == name) {
                return name;
            }
            i += 1;
        }
    }

    fn insert_parent_for_new(&self) -> Option<String> {
        match &self.selection {
            Some(Node::Group(id)) => Some(id.clone()),
            Some(Node::Cube(id)) => self.project.parent_group_of_cube(id),
            None => None,
        }
    }

    pub fn add_cube(&mut self) {
        self.push_undo();
        let parent = self.insert_parent_for_new();
        let name = self.unique_cube_name("cube");
        let uuid = new_uuid();
        let mut cube = Cube::new(uuid.clone(), name, [-2.0, 16.0, -2.0], [2.0, 20.0, 2.0]);
        cube.origin = [0.0, 18.0, 0.0];
        let skin = self.project.default_texture().map(|t| t.uuid.clone());
        for f in &mut cube.faces {
            f.texture = skin.clone();
            f.enabled = true;
        }
        // Put new cubes at a UV spot that is unlikely to overlap the vanilla rig.
        cube.uv_offset = [0.0, 48.0];
        cube.store_id = new_store_id();
        self.project.cubes.push(cube);
        match parent {
            Some(pid) => {
                if let Some(g) = self.project.group_mut(&pid) {
                    g.children.push(Node::Cube(uuid.clone()));
                }
            }
            None => self.project.root.push(Node::Cube(uuid.clone())),
        }
        self.selection = Some(Node::Cube(uuid));
        self.mark_dirty();
        self.toast("Added cube");
    }

    pub fn add_group(&mut self) {
        self.push_undo();
        let parent = self.insert_parent_for_new();
        let name = self.unique_group_name("group");
        let uuid = new_uuid();
        let origin = parent
            .as_ref()
            .and_then(|pid| self.project.group(pid))
            .map(|g| g.origin)
            .unwrap_or([0.0, 16.0, 0.0]);
        let g = Group::new(uuid.clone(), name, origin);
        self.project.groups.push(g);
        match parent {
            Some(pid) => {
                if let Some(pg) = self.project.group_mut(&pid) {
                    pg.children.push(Node::Group(uuid.clone()));
                }
            }
            None => self.project.root.push(Node::Group(uuid.clone())),
        }
        self.selection = Some(Node::Group(uuid));
        self.mark_dirty();
        self.toast("Added group");
    }

    pub fn duplicate_selected(&mut self) {
        let Some(sel) = self.selection.clone() else { return };
        match sel.clone() {
            Node::Cube(id) => {
                let Some(orig) = self.project.cube(&id).cloned() else { return };
                self.push_undo();
                let mut copy = orig.clone();
                copy.uuid = new_uuid();
                copy.name = self.unique_cube_name(&orig.name);
                copy.store_id = new_store_id();
                copy.from[0] += 1.0;
                copy.to[0] += 1.0;
                copy.origin[0] += 1.0;
                let new_id = copy.uuid.clone();
                self.project.cubes.push(copy);
                insert_after(&mut self.project, &sel, Node::Cube(new_id.clone()));
                self.selection = Some(Node::Cube(new_id));
                self.mark_dirty();
                self.toast("Duplicated cube");
            }
            Node::Group(id) => {
                let Some(orig) = self.project.group(&id).cloned() else { return };
                self.push_undo();
                let mut id_map: HashMap<String, String> = HashMap::new();
                collect_group_ids(&orig, &mut id_map, &self.project);
                let new_root = self.clone_group_tree(&orig, &mut id_map);
                let new_id = new_root.uuid.clone();
                self.project.groups.push(new_root);
                insert_after(&mut self.project, &sel, Node::Group(new_id.clone()));
                self.selection = Some(Node::Group(new_id));
                self.mark_dirty();
                self.toast("Duplicated group");
            }
        }
    }

    fn clone_group_tree(&mut self, orig: &Group, id_map: &mut HashMap<String, String>) -> Group {
        let mut g = orig.clone();
        g.uuid = id_map.get(&orig.uuid).cloned().unwrap_or_else(new_uuid);
        g.name = self.unique_group_name(&format!("{}_copy", orig.name));
        g.store_id = new_store_id();
        let mut new_children = Vec::new();
        for ch in &orig.children {
            match ch {
                Node::Cube(cid) => {
                    if let Some(c) = self.project.cube(cid).cloned() {
                        let mut nc = c.clone();
                        nc.uuid = new_uuid();
                        nc.name = self.unique_cube_name(&c.name);
                        nc.store_id = new_store_id();
                        let nid = nc.uuid.clone();
                        self.project.cubes.push(nc);
                        new_children.push(Node::Cube(nid));
                    }
                }
                Node::Group(gid) => {
                    if let Some(cg) = self.project.group(gid).cloned() {
                        let ng = self.clone_group_tree(&cg, id_map);
                        let nid = ng.uuid.clone();
                        self.project.groups.push(ng);
                        new_children.push(Node::Group(nid));
                    }
                }
            }
        }
        g.children = new_children;
        g
    }

    pub fn delete_selected(&mut self) {
        let Some(sel) = self.selection.clone() else { return };
        if !self.project.contains_node(&sel) {
            self.selection = None;
            return;
        }
        self.push_undo();
        let parent = self.project.parent_of(&sel).map(Node::Group);
        self.project.remove_node(&sel);
        self.selection = parent.filter(|p| self.project.contains_node(p));
        self.anim_rev += 1;
        self.mark_dirty();
        self.toast("Deleted");
    }

    pub fn select(&mut self, node: Option<Node>) {
        if self.selection != node {
            self.selection = node;
            self.bump_scene();
        }
    }

    /// Moves the selected node one step up/down among its siblings.
    pub fn move_selected(&mut self, delta: i32) {
        let Some(sel) = self.selection.clone() else { return };
        let parent = self.project.parent_of(&sel);
        let siblings = match &parent {
            Some(pid) => self.project.group(pid).map(|g| g.children.clone()).unwrap_or_default(),
            None => self.project.root.clone(),
        };
        let Some(idx) = siblings.iter().position(|n| n == &sel) else { return };
        let target = idx as i32 + delta;
        if target < 0 || target as usize >= siblings.len() {
            return;
        }
        self.push_undo();
        let mut new_order = siblings.clone();
        new_order.swap(idx, target as usize);
        match &parent {
            Some(pid) => {
                if let Some(g) = self.project.group_mut(pid) {
                    g.children = new_order;
                }
            }
            None => self.project.root = new_order,
        }
        self.mark_dirty();
    }

    pub fn set_skin_type(&mut self, skin_type: &str) {
        if self.project.cpm.skin_type == skin_type {
            return;
        }
        self.push_undo();
        self.project.cpm.skin_type = skin_type.to_string();
        // Adjust arm widths when switching between classic and slim, like CPM.
        let slim = skin_type == "slim";
        let mut changed = Vec::new();
        for g in &self.project.groups {
            let is_root = self.project.parent_of(&Node::Group(g.uuid.clone())).is_none();
            if is_root && (g.name == "left_arm" || g.name == "right_arm") {
                changed.push((g.uuid.clone(), g.name.clone()));
            }
        }
        for (gid, name) in changed {
            let origin = match self.project.group(&gid) {
                Some(g) => g.origin,
                None => continue,
            };
            let part = crate::model::parts::player_part(&name, slim);
            if let Some(part) = part {
                let children: Vec<String> = self
                    .project
                    .group(&gid)
                    .map(|g| g.children.iter().filter_map(|n| match n { Node::Cube(id) => Some(id.clone()), _ => None }).collect())
                    .unwrap_or_default();
                // Only resize plain vanilla arm cubes (skip heavily customized ones).
                if let Some(cid) = children.first() {
                    if let Some(c) = self.project.cube_mut(cid) {
                        let width = part.size[0];
                        if (c.to[0] - c.from[0] - width).abs() > 1e-4 || (c.to[0] - c.from[0] - 4.0).abs() < 1e-4 || (c.to[0] - c.from[0] - 3.0).abs() < 1e-4 {
                            c.from[0] = origin[0] - part.offset[0] - width;
                            c.to[0] = c.from[0] + width;
                        }
                    }
                }
            }
        }
        self.mark_dirty();
        self.toast(format!("Skin type: {skin_type}"));
    }

    // -----------------------------------------------------------------------
    // Texture operations
    // -----------------------------------------------------------------------

    pub fn selected_texture_index(&self) -> Option<usize> {
        if let Some(id) = &self.ui.selected_texture {
            if let Some(i) = self.project.texture_index(id) {
                return Some(i);
            }
        }
        self.project.default_texture().and_then(|t| self.project.texture_index(&t.uuid))
    }

    pub fn load_texture_png(&mut self, path: &Path) {
        let Some(idx) = self.selected_texture_index() else { return };
        let Ok(bytes) = std::fs::read(path) else {
            self.ui.error = Some(format!("Cannot read {}", path.display()));
            return;
        };
        match Texture::from_png(self.project.textures[idx].uuid.clone(), self.project.textures[idx].name.clone(), bytes) {
            Ok(mut t) => {
                self.push_undo();
                t.uv_width = self.project.textures[idx].uv_width;
                t.uv_height = self.project.textures[idx].uv_height;
                self.project.textures[idx] = t;
                self.texture_rev += 1;
                self.mark_dirty();
                self.toast("Texture loaded");
            }
            Err(e) => self.ui.error = Some(e),
        }
    }

    pub fn save_texture_png(&mut self, path: &Path) {
        self.sync_dirty_pngs();
        let Some(idx) = self.selected_texture_index() else { return };
        match std::fs::write(path, &self.project.textures[idx].png) {
            Ok(()) => self.toast(format!("Texture saved to {}", path.display())),
            Err(e) => self.ui.error = Some(format!("Failed to save texture: {e}")),
        }
    }

    /// Paints one image pixel of the selected texture (called from the texture panel).
    pub fn paint_pixel(&mut self, tex_index: usize, x: i32, y: i32, color: [u8; 4]) {
        let Some(t) = self.project.textures.get_mut(tex_index) else { return };
        if x < 0 || y < 0 || x as u32 >= t.width || y as u32 >= t.height {
            return;
        }
        let off = ((y as u32 * t.width + x as u32) * 4) as usize;
        if off + 4 > t.rgba.len() {
            return;
        }
        if t.rgba[off..off + 4] == color {
            return;
        }
        t.rgba[off..off + 4].copy_from_slice(&color);
        // PNG bytes are re-encoded lazily by `sync_dirty_pngs` on save/export.
        t.dirty = true;
        self.texture_rev += 1;
        self.mark_dirty();
    }

    pub fn refresh_egui_textures(&mut self, ctx: &egui::Context) {
        for t in &self.project.textures {
            let need = match self.ui.egui_textures.get(&t.uuid) {
                Some((rev, _)) => *rev != self.texture_rev,
                None => true,
            };
            if !need {
                continue;
            }
            let img = egui::ColorImage::from_rgba_unmultiplied([t.width as usize, t.height as usize], &t.rgba);
            match self.ui.egui_textures.get_mut(&t.uuid) {
                Some((rev, handle)) => {
                    handle.set(img, egui::TextureOptions::NEAREST);
                    *rev = self.texture_rev;
                }
                None => {
                    let handle = ctx.load_texture(format!("tex-{}", t.name), img, egui::TextureOptions::NEAREST);
                    self.ui.egui_textures.insert(t.uuid.clone(), (self.texture_rev, handle));
                }
            }
        }
        let live: HashSet<String> = self.project.textures.iter().map(|t| t.uuid.clone()).collect();
        self.ui.egui_textures.retain(|k, _| live.contains(k));
    }

    // -----------------------------------------------------------------------
    // Animation preview
    // -----------------------------------------------------------------------

    pub fn select_animation(&mut self, index: Option<usize>) {
        self.anim.selected = index;
        self.anim.time_ms = 0.0;
        self.anim_rev += 1;
        self.scene_rev += 1;
    }

    /// Recomputes animation overrides for the current time; bumps scene rev on change.
    pub fn update_anim_overrides(&mut self, dt: f32) {
        if let Some(idx) = self.anim.selected {
            if self.anim.playing {
                let dur = self
                    .project
                    .cpm
                    .animations
                    .get(idx)
                    .and_then(|(_, v)| v.get("duration"))
                    .and_then(|v| v.as_f64())
                    .unwrap_or(1000.0)
                    .max(1.0) as f32;
                let looping = self
                    .project
                    .cpm
                    .animations
                    .get(idx)
                    .and_then(|(_, v)| v.get("loop"))
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                self.anim.time_ms += dt * 1000.0 * self.anim.speed.max(0.05);
                if self.anim.time_ms > dur {
                    if looping {
                        self.anim.time_ms = self.anim.time_ms.rem_euclid(dur);
                    } else {
                        self.anim.time_ms = dur;
                        self.anim.playing = false;
                    }
                }
                self.anim_rev += 1;
            }
        }
        if self.anim_rev != self.anim_built_rev {
            self.anim_overrides = match self.anim.selected {
                Some(idx) => self
                    .project
                    .cpm
                    .animations
                    .get(idx)
                    .map(|(_, v)| sample_cpm_animation(&self.project, v, self.anim.time_ms))
                    .unwrap_or_default(),
                None => AnimOverrides::new(),
            };
            self.anim_built_rev = self.anim_rev;
            self.scene_rev += 1;
        }
    }

    // -----------------------------------------------------------------------
    // Viewport helpers
    // -----------------------------------------------------------------------

    pub fn viewport_aspect(&self) -> f32 {
        match self.viewport_rect {
            Some(r) if r.height() > 0.0 => r.width() / r.height(),
            _ => 16.0 / 9.0,
        }
    }

    pub fn reset_camera(&mut self) {
        self.camera = OrbitCamera::default();
        self.bump_scene();
    }

    pub fn set_view(&mut self, yaw_deg: f32, pitch_deg: f32) {
        self.camera.yaw = yaw_deg.to_radians();
        self.camera.pitch = pitch_deg.to_radians();
        self.bump_scene();
    }

    /// Rebuilds + uploads the scene mesh if needed, renders, returns the egui
    /// texture id and pixel size.
    pub fn render_viewport(&mut self, size_px: [u32; 2]) -> Option<egui::TextureId> {
        let rs = self.render_state.clone()?;
        let renderer = self.renderer.as_mut()?;
        let aspect = size_px[0].max(1) as f32 / size_px[1].max(1) as f32;
        let eye = self.camera.eye();

        if self.scene_rev != self.mesh_built_rev {
            let mesh = build_scene_mesh(
                &self.project,
                if self.anim_overrides.is_empty() { None } else { Some(&self.anim_overrides) },
                self.selection.as_ref(),
                self.hovered.as_ref(),
                eye,
                self.show_grid,
            );
            self.mesh_stats = mesh.stats.clone();
            renderer.upload_mesh(&rs.device, &mesh, self.scene_rev);
            self.mesh_built_rev = self.scene_rev;
        }
        if renderer.uploaded_texture_rev != self.texture_rev {
            renderer.upload_textures(&rs.device, &rs.queue, &self.project, self.texture_rev);
        }
        let tex_id = {
            let mut egui_renderer = rs.renderer.write();
            renderer.ensure_target(&rs.device, &mut egui_renderer, size_px)
        };
        let vp = self.camera.view_proj(aspect);
        // Background: Blockbench-like dark blue-gray.
        renderer.render(&rs.device, &rs.queue, vp, eye, [0.086, 0.098, 0.122, 1.0]);
        Some(tex_id)
    }

    /// Handles a primary click at viewport-local position `pos` (in points).
    pub fn click_viewport(&mut self, pos: egui::Pos2, rect: egui::Rect, modifiers: egui::Modifiers) {
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            return;
        }
        let nx = (pos.x - rect.left()) / rect.width() * 2.0 - 1.0;
        let ny = 1.0 - (pos.y - rect.top()) / rect.height() * 2.0;
        let aspect = rect.width() / rect.height();
        let (o, d) = self.camera.ray_ndc(nx, ny, aspect);
        let anim = if self.anim_overrides.is_empty() { None } else { Some(&self.anim_overrides) };
        let prefer_group = modifiers.ctrl || modifiers.command;
        match pick_target(&self.project, anim, o, d, prefer_group) {
            Some(node) => {
                // Clicking an already selected cube selects its parent group.
                if !prefer_group {
                    if let Some(prev) = &self.selection {
                        if prev == &node {
                            if let Node::Cube(cid) = &node {
                                if let Some(pid) = self.project.parent_group_of_cube(cid) {
                                    self.select(Some(Node::Group(pid)));
                                    return;
                                }
                            }
                        }
                    }
                }
                self.select(Some(node));
            }
            None => self.select(None),
        }
    }

    pub fn hover_viewport(&mut self, pos: egui::Pos2, rect: egui::Rect, modifiers: egui::Modifiers) {
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            return;
        }
        let nx = (pos.x - rect.left()) / rect.width() * 2.0 - 1.0;
        let ny = 1.0 - (pos.y - rect.top()) / rect.height() * 2.0;
        let aspect = rect.width() / rect.height();
        let (o, d) = self.camera.ray_ndc(nx, ny, aspect);
        let anim = if self.anim_overrides.is_empty() { None } else { Some(&self.anim_overrides) };
        let hit = pick_target(&self.project, anim, o, d, modifiers.ctrl || modifiers.command);
        if hit != self.hovered {
            self.hovered = hit;
            self.bump_scene();
        }
    }

    pub fn selection_world_center(&self) -> Option<Vec3> {
        let sel = self.selection.as_ref()?;
        let cube_id = match sel {
            Node::Cube(id) => id.clone(),
            Node::Group(id) => {
                let cubes = crate::render::scene::group_cubes(&self.project, id);
                cubes.first().cloned()?
            }
        };
        let cube = self.project.cube(&cube_id)?;
        let node = Node::Cube(cube_id);
        let world = node_world(&self.project, &node, None);
        let c = Vec3::new(
            (cube.from[0] + cube.to[0]) * 0.5,
            (cube.from[1] + cube.to[1]) * 0.5,
            (cube.from[2] + cube.to[2]) * 0.5,
        );
        Some(world.transform_point3(c))
    }

    pub fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot_path.clone() else { return };
        let delay: u32 = std::env::var("RUSTBENCH_SCREENSHOT_FRAMES").ok().and_then(|s| s.parse().ok()).unwrap_or(10);
        if !self.screenshot_requested && self.frame_count >= delay {
            self.screenshot_requested = true;
            let done = self.screenshot_done.clone();
            ctx.request_screenshot(move |img| {
                let (w, h) = (img.width() as u32, img.height() as u32);
                let mut rgba = Vec::with_capacity((w * h * 4) as usize);
                for p in img.pixels() {
                    rgba.extend_from_slice(&p.to_array());
                }
                match crate::model::encode_png(w, h, &rgba) {
                    Ok(png) => {
                        let _ = std::fs::write(&path, png);
                    }
                    Err(e) => eprintln!("screenshot encode failed: {e}"),
                }
                done.store(true, Ordering::SeqCst);
            });
        }
        if self.screenshot_done.load(Ordering::SeqCst) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

fn insert_after(project: &mut Project, node: &Node, new_node: Node) {
    fn insert_in(list: &mut Vec<Node>, node: &Node, new_node: Node) -> bool {
        if let Some(i) = list.iter().position(|n| n == node) {
            list.insert(i + 1, new_node);
            return true;
        }
        false
    }
    if insert_in(&mut project.root, node, new_node.clone()) {
        return;
    }
    for g in &mut project.groups {
        if insert_in(&mut g.children, node, new_node.clone()) {
            return;
        }
    }
}

fn collect_group_ids(g: &Group, map: &mut HashMap<String, String>, _project: &Project) {
    map.insert(g.uuid.clone(), new_uuid());
    for ch in &g.children {
        if let Node::Group(gid) = ch {
            let _ = gid;
        }
    }
}

fn ensure_extension(path: PathBuf, ext: &str) -> PathBuf {
    match path.extension().and_then(|s| s.to_str()) {
        Some(e) if e.eq_ignore_ascii_case(ext) => path,
        Some(e) if e.eq_ignore_ascii_case("bbmodel") || e.eq_ignore_ascii_case("cpmproject") || e.eq_ignore_ascii_case("json") => {
            path.with_extension(ext)
        }
        _ => {
            let mut s = path.into_os_string();
            s.push(".");
            s.push(ext);
            PathBuf::from(s)
        }
    }
}

// ---------------------------------------------------------------------------
// CPM animation sampling
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct RawComp {
    pos: [f32; 3],
    rot: [f32; 3],
    scale: [f32; 3],
    show: bool,
    color: Option<[f32; 3]>,
}

fn parse_color(s: &str) -> Option<[f32; 3]> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let v = u32::from_str_radix(t, 16).ok()? & 0xFFFFFF;
    if v == 0 {
        return None;
    }
    let r = ((v >> 16) & 0xFF) as f32 / 255.0;
    let g = ((v >> 8) & 0xFF) as f32 / 255.0;
    let b = (v & 0xFF) as f32 / 255.0;
    let lin = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    Some([lin(r), lin(g), lin(b)])
}

fn parse_components(frame: &serde_json::Value) -> HashMap<i64, RawComp> {
    let mut out = HashMap::new();
    let Some(arr) = frame.get("components").and_then(|v| v.as_array()) else { return out };
    for c in arr {
        let Some(sid) = c.get("storeID").and_then(|v| v.as_i64()) else { continue };
        let v3 = |key: &str, d: [f32; 3]| -> [f32; 3] {
            match c.get(key) {
                Some(o) => [
                    o.get("x").and_then(|v| v.as_f64()).unwrap_or(d[0] as f64) as f32,
                    o.get("y").and_then(|v| v.as_f64()).unwrap_or(d[1] as f64) as f32,
                    o.get("z").and_then(|v| v.as_f64()).unwrap_or(d[2] as f64) as f32,
                ],
                None => d,
            }
        };
        let color = c.get("color").and_then(|v| v.as_str()).and_then(parse_color);
        out.insert(
            sid,
            RawComp {
                pos: v3("pos", [0.0; 3]),
                rot: v3("rotation", [0.0; 3]),
                scale: v3("scale", [1.0; 3]),
                show: c.get("show").and_then(|v| v.as_bool()).unwrap_or(true),
                color,
            },
        );
    }
    out
}

/// Rest pose of an element in CPM space (position relative to parent, rotation)
/// keyed by `store_id`.
fn rest_pose_for_store(project: &Project, store_id: i64) -> Option<([f32; 3], [f32; 3])> {
    for g in &project.groups {
        if g.store_id == store_id {
            let parent = project.parent_group_of_group(&g.uuid).and_then(|pid| project.group(&pid));
            let (pos, rot) = match parent {
                Some(p) => (
                    [-(g.origin[0] - p.origin[0]), -(g.origin[1] - p.origin[1]), g.origin[2] - p.origin[2]],
                    [-g.rotation[0], -g.rotation[1], g.rotation[2]],
                ),
                None => ([-g.origin[0], 24.0 - g.origin[1], g.origin[2]], [-g.rotation[0], -g.rotation[1], g.rotation[2]]),
            };
            return Some((pos, rot));
        }
    }
    for c in &project.cubes {
        if c.store_id == store_id {
            let parent = project.parent_group_of_cube(&c.uuid).and_then(|pid| project.group(&pid));
            let po = parent.map(|p| p.origin).unwrap_or([0.0, 0.0, 0.0]);
            return Some((
                [-(c.origin[0] - po[0]), -(c.origin[1] - po[1]), c.origin[2] - po[2]],
                [-c.rotation[0], -c.rotation[1], c.rotation[2]],
            ));
        }
    }
    None
}

fn frame_pose(project: &Project, comps: &HashMap<i64, RawComp>, additive: bool) -> HashMap<i64, AnimPose> {
    let mut out = HashMap::new();
    for (sid, c) in comps {
        let Some((rest_pos, rest_rot)) = rest_pose_for_store(project, *sid) else { continue };
        let (dpos, drot) = if additive {
            (c.pos, c.rot)
        } else {
            (
                [c.pos[0] - rest_pos[0], c.pos[1] - rest_pos[1], c.pos[2] - rest_pos[2]],
                [c.rot[0] - rest_rot[0], c.rot[1] - rest_rot[1], c.rot[2] - rest_rot[2]],
            )
        };
        out.insert(
            *sid,
            AnimPose {
                pos_delta: [-dpos[0], -dpos[1], dpos[2]],
                rot_delta: [-drot[0], -drot[1], drot[2]],
                scale: c.scale,
                visible: c.show,
                color: c.color,
            },
        );
    }
    out
}

/// Samples a CPM animation JSON at `time_ms` and returns Blockbench-space poses.
pub fn sample_cpm_animation(project: &Project, anim: &serde_json::Value, time_ms: f32) -> AnimOverrides {
    let duration = anim.get("duration").and_then(|v| v.as_f64()).unwrap_or(1000.0).max(1.0) as f32;
    let additive = anim.get("additive").and_then(|v| v.as_bool()).unwrap_or(false);
    let looping = anim.get("loop").and_then(|v| v.as_bool()).unwrap_or(false);
    let Some(frames) = anim.get("frames").and_then(|v| v.as_array()) else { return HashMap::new() };
    if frames.is_empty() {
        return HashMap::new();
    }
    let n = frames.len();
    let t = if looping { time_ms.rem_euclid(duration) } else { time_ms.clamp(0.0, duration) };
    let fpos = t / duration * n as f32;
    let i0 = (fpos.floor() as usize).min(n - 1);
    let i1 = if looping { (i0 + 1) % n } else { (i0 + 1).min(n - 1) };
    let frac = if i0 == i1 { 0.0 } else { (fpos - i0 as f32).clamp(0.0, 1.0) };
    let p0 = frame_pose(project, &parse_components(&frames[i0]), additive);
    let p1 = frame_pose(project, &parse_components(&frames[i1]), additive);
    let mut out = HashMap::new();
    let lerp = |a: f32, b: f32| a + (b - a) * frac;
    for (sid, a) in &p0 {
        match p1.get(sid) {
            Some(b) => {
                out.insert(
                    *sid,
                    AnimPose {
                        pos_delta: [lerp(a.pos_delta[0], b.pos_delta[0]), lerp(a.pos_delta[1], b.pos_delta[1]), lerp(a.pos_delta[2], b.pos_delta[2])],
                        rot_delta: [lerp(a.rot_delta[0], b.rot_delta[0]), lerp(a.rot_delta[1], b.rot_delta[1]), lerp(a.rot_delta[2], b.rot_delta[2])],
                        scale: [lerp(a.scale[0], b.scale[0]), lerp(a.scale[1], b.scale[1]), lerp(a.scale[2], b.scale[2])],
                        visible: a.visible,
                        color: a.color.or(b.color),
                    },
                );
            }
            None => {
                // Element disappears in the next frame: fade deltas back to rest.
                out.insert(
                    *sid,
                    AnimPose {
                        pos_delta: [lerp(a.pos_delta[0], 0.0), lerp(a.pos_delta[1], 0.0), lerp(a.pos_delta[2], 0.0)],
                        rot_delta: [lerp(a.rot_delta[0], 0.0), lerp(a.rot_delta[1], 0.0), lerp(a.rot_delta[2], 0.0)],
                        scale: [lerp(a.scale[0], 1.0), lerp(a.scale[1], 1.0), lerp(a.scale[2], 1.0)],
                        visible: a.visible,
                        color: a.color,
                    },
                );
            }
        }
    }
    for (sid, b) in &p1 {
        if !p0.contains_key(sid) {
            out.insert(
                *sid,
                AnimPose {
                    pos_delta: [lerp(0.0, b.pos_delta[0]), lerp(0.0, b.pos_delta[1]), lerp(0.0, b.pos_delta[2])],
                    rot_delta: [lerp(0.0, b.rot_delta[0]), lerp(0.0, b.rot_delta[1]), lerp(0.0, b.rot_delta[2])],
                    scale: [lerp(1.0, b.scale[0]), lerp(1.0, b.scale[1]), lerp(1.0, b.scale[2])],
                    visible: b.visible,
                    color: b.color,
                },
            );
        }
    }
    out
}

/// Builds a blank face list for a new cube (helper used by tests/UI).
pub fn default_faces(uv: [f32; 4]) -> [Face; 6] {
    [
        Face::new(uv),
        Face::new(uv),
        Face::new(uv),
        Face::new(uv),
        Face::new(uv),
        Face::new(uv),
    ]
}

impl eframe::App for RustbenchApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        crate::ui::show(self, ui);
        if self.title_dirty {
            self.title_dirty = false;
            let title = format!("{}{} - Rustbench", if self.dirty { "* " } else { "" }, self.project.name);
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Title(title));
        }
    }
}
