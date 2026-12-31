//! Application state and eframe integration for the Rustbench editor.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use eframe::egui;
use eframe::egui_wgpu;
use glam::{Mat4, Vec3};

use crate::anim::{
    ChannelValues, CpmAnimKind, CpmAnimMeta, InterpKind, anim_meta, animated_regions, dynamic_step, sample_channel,
};
use crate::io;
use crate::model::{
    Cube, Face, Format, Group, Node, Project, Texture, new_store_id, new_uuid, parts,
};
use crate::render::gpu::SceneRenderer;
use crate::render::scene::{
    AnimOverrides, AnimPose, MeshStats, OrbitCamera, build_scene_mesh, node_world, pick_target,
};
use crate::update::UpdateManager;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintTool {
    None,
    Paint,
    Erase,
    Pick,
    Fill,
}

/// Top-level editor mode, mirroring Blockbench's Edit / Paint / Animate tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorMode {
    Edit,
    Paint,
    Animate,
}

impl EditorMode {
    pub fn label(self) -> &'static str {
        match self {
            EditorMode::Edit => "Edit",
            EditorMode::Paint => "Paint",
            EditorMode::Animate => "Animate",
        }
    }
}

/// Main tool of the Edit mode toolbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditTool {
    Move,
    Resize,
    Rotate,
    Pivot,
    Vertex,
}

#[derive(Clone, Debug)]
pub struct AnimPlayer {
    pub selected: Option<usize>,
    pub time_ms: f32,
    pub playing: bool,
    pub speed: f32,
    /// 0..1 state parameter for CPM value layers and dynamic vanilla poses.
    pub param: f32,
    /// Requests the animation list to scroll the selected row into view once.
    pub scroll_selected: bool,
}

impl Default for AnimPlayer {
    fn default() -> Self {
        Self { selected: None, time_ms: 0.0, playing: false, speed: 1.0, param: 0.0, scroll_selected: false }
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
    /// Last painted texture pixel when painting directly on the 3D model.
    pub last_world_paint: Option<(usize, i32, i32)>,
    /// Resize texture dialog state.
    pub show_resize_texture: bool,
    pub resize_texture_w: u32,
    pub resize_texture_h: u32,
    pub resize_texture_scale: bool,
    // ---- Blockbench-like editor state ------------------------------------
    pub left_split: f32,
    pub right_split: f32,
    /// Collapsed state for the side panel containers.
    pub left_top_collapsed: bool,
    pub left_bottom_collapsed: bool,
    pub right_top_collapsed: bool,
    pub outliner_collapsed: bool,
    pub outliner_search_open: bool,
    pub outliner_search: String,
    pub show_settings: bool,
    pub show_find: bool,
    pub find_text: String,
    pub replace_text: String,
    pub selected_keyframe: Option<(i64, usize)>,
    /// Nodes locked against accidental edits (UI-level, like Blockbench's lock).
    pub locked: HashSet<String>,
    pub tex_brush: u32,
    pub tex_alpha: f32,
    pub tex_show_grid: bool,
    pub tex_show_uv: bool,
    pub tex_mirror: bool,
    pub timeline_zoom: f32,
    pub paste_count: usize,
    /// Last applied Edit toolbar tool selection highlight.
    pub paint_color_popup: bool,
    pub gizmo_world: bool,
    pub show_close_confirm: bool,
    pub outliner_sort: bool,
    /// Text buffer for the CPM animation `group` field being edited.
    pub anim_group_buf: String,
    pub anim_group_idx: Option<usize>,
    /// Text buffer for the CPM animation raw `name` field being edited.
    pub anim_name_buf: String,
    pub anim_name_idx: Option<usize>,
    /// Animate-mode right panel: false = Keyframe tab, true = Animation tab.
    pub anim_show_settings: bool,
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
            tex_color: [0.929, 0.361, 0.424],
            selected_texture: None,
            rename: None,
            rename_focus: false,
            last_warnings_title: String::new(),
            right_tab: crate::ui::RightTab::Element,
            selected_face: 0,
            edit_base: None,
            last_paint_px: None,
            last_world_paint: None,
            show_resize_texture: false,
            resize_texture_w: 64,
            resize_texture_h: 64,
            resize_texture_scale: true,
            left_split: 0.50,
            right_split: 0.46,
            left_top_collapsed: false,
            left_bottom_collapsed: false,
            right_top_collapsed: false,
            outliner_collapsed: false,
            outliner_search_open: false,
            outliner_search: String::new(),
            show_settings: false,
            show_find: false,
            find_text: String::new(),
            replace_text: String::new(),
            selected_keyframe: None,
            locked: HashSet::new(),
            tex_brush: 4,
            tex_alpha: 1.0,
            tex_show_grid: false,
            tex_show_uv: true,
            tex_mirror: false,
            timeline_zoom: 1.0,
            paste_count: 0,
            paint_color_popup: false,
            gizmo_world: false,
            show_close_confirm: false,
            outliner_sort: false,
            anim_group_buf: String::new(),
            anim_group_idx: None,
            anim_name_buf: String::new(),
            anim_name_idx: None,
            anim_show_settings: false,
        }
    }
}

/// Snapshot of one element taken when a gizmo drag starts, so every frame can
/// be computed from the original values without accumulating error.
#[derive(Clone)]
struct GizmoBaseNode {
    node: Node,
    cube: Option<Cube>,
    group: Option<Group>,
    parent_rot: Mat4,
    parent_rot_inv: Mat4,
}

/// Active viewport gizmo drag (Move / Resize / Rotate on one axis or plane).
pub struct GizmoDrag {
    pub tool: EditTool,
    /// 0 = X, 1 = Y, 2 = Z, 3 = center handle (free move on the camera plane).
    pub axis: usize,
    /// Last applied value: world units for Move/Resize (free move uses the
    /// vector length) or degrees for Rotate.
    pub value: f32,
    plane_point: Vec3,
    plane_normal: Vec3,
    start_hit: Vec3,
    pivot: Vec3,
    axis_world: Vec3,
    angle_start: f32,
    angle_u: Vec3,
    angle_v: Vec3,
    bidirectional: bool,
    free_vec: Vec3,
    base: Vec<GizmoBaseNode>,
    undo_done: bool,
}

impl GizmoDrag {
    pub fn label(&self) -> String {
        let axis = ["X", "Y", "Z"];
        match self.tool {
            EditTool::Move => {
                if self.axis >= 3 {
                    format!("Move {:+.2}, {:+.2}, {:+.2}", self.free_vec.x, self.free_vec.y, self.free_vec.z)
                } else {
                    format!("Move {} {:+.2}", axis[self.axis.min(2)], self.value)
                }
            }
            EditTool::Resize => format!("Size {} {:+.2}{}", axis[self.axis.min(2)], self.value, if self.bidirectional { " (both sides)" } else { "" }),
            EditTool::Rotate => format!("Rotate {} {:+.0} deg", axis[self.axis.min(2)], self.value),
            _ => String::new(),
        }
    }
}

pub struct RustbenchApp {
    pub project: Project,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub selection: Option<Node>,
    /// Full selection (Blockbench supports multi-selection with Ctrl/Shift).
    pub selection_set: Vec<Node>,
    pub hovered: Option<Node>,
    pub mode: EditorMode,
    pub edit_tool: EditTool,
    /// Gizmo axis currently under the pointer (0..2, 3 = center handle).
    pub gizmo_hover: Option<usize>,
    /// Active gizmo drag, if any.
    pub gizmo_drag: Option<GizmoDrag>,
    pub clipboard: Option<(Project, Vec<Node>)>,
    pub camera: OrbitCamera,
    pub show_grid: bool,
    pub show_checker_bg: bool,
    pub show_fps: bool,
    pub show_hud: bool,
    pub show_gizmo: bool,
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
    /// Wall-clock milliseconds used to composite CPM animated textures.
    pub texture_anim_ms: f64,
    pub texture_anim_frozen: bool,
    pub ui: UiState,
    pub frame_count: u32,
    pub screenshot_path: Option<PathBuf>,
    pub screenshot_requested: bool,
    pub screenshot_done: Arc<AtomicBool>,
    pub viewport_rect: Option<egui::Rect>,
    pub viewport_tex: Option<egui::TextureId>,
    pub title_dirty: bool,
    /// Update checker/installer state (GitHub Releases).
    pub update: UpdateManager,
}

impl RustbenchApp {
    /// App state without a GPU/eframe context. Used by tests and headless tooling.
    pub fn headless(project: Project) -> Self {
        Self {
            project,
            path: None,
            dirty: false,
            selection: None,
            selection_set: Vec::new(),
            hovered: None,
            mode: EditorMode::Edit,
            edit_tool: EditTool::Move,
            gizmo_hover: None,
            gizmo_drag: None,
            clipboard: None,
            camera: OrbitCamera::default(),
            show_grid: true,
            show_checker_bg: true,
            show_fps: true,
            show_hud: false,
            show_gizmo: true,
            render_state: None,
            renderer: None,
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
            texture_anim_ms: 0.0,
            texture_anim_frozen: false,
            ui: UiState::default(),
            frame_count: 0,
            screenshot_path: std::env::var_os("RUSTBENCH_SCREENSHOT").map(PathBuf::from),
            screenshot_requested: false,
            screenshot_done: Arc::new(AtomicBool::new(false)),
            viewport_rect: None,
            viewport_tex: None,
            title_dirty: true,
            update: UpdateManager::new(),
        }
    }

    pub fn new(cc: &eframe::CreationContext<'_>, initial: Option<PathBuf>) -> Self {
        let render_state = cc.wgpu_render_state.clone();
        let renderer = render_state.as_ref().map(|rs| SceneRenderer::new(&rs.device, &rs.queue));
        let mut app = Self::headless(Project::new_cpm("untitled"));
        app.render_state = render_state;
        app.renderer = renderer;
        if let Ok(t) = std::env::var("RUSTBENCH_TEXTURE_ANIM_TIME") {
            if let Ok(ms) = t.parse::<f64>() {
                app.texture_anim_ms = ms;
                app.texture_anim_frozen = true;
            }
        }
        crate::ui::theme::apply(&cc.egui_ctx);
        // Remove the previous executable left behind by an installed update.
        crate::update::cleanup_old_executable();
        // Check GitHub Releases silently on startup. Automation screenshots and
        // RUSTBENCH_NO_UPDATE_CHECK opt out (unless a mock API is configured).
        let screenshot_run =
            std::env::var_os("RUSTBENCH_SCREENSHOT").is_some() && std::env::var_os("RUSTBENCH_UPDATE_API_URL").is_none();
        if app.update.auto_check && !screenshot_run && std::env::var_os("RUSTBENCH_NO_UPDATE_CHECK").is_none() {
            app.update.start_check();
        }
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
            app.selection_set = app.selection.iter().cloned().collect();
        }
        if let Ok(mode) = std::env::var("RUSTBENCH_MODE") {
            app.set_mode(match mode.as_str() {
                "paint" => EditorMode::Paint,
                "animate" => EditorMode::Animate,
                _ => EditorMode::Edit,
            });
        }
        if let Ok(tool) = std::env::var("RUSTBENCH_TEXTOOL") {
            app.ui.tex_tool = match tool.as_str() {
                "paint" => PaintTool::Paint,
                "erase" => PaintTool::Erase,
                "pick" => PaintTool::Pick,
                "fill" => PaintTool::Fill,
                _ => PaintTool::None,
            };
        }
        if let Ok(tab) = std::env::var("RUSTBENCH_TAB") {
            app.ui.right_tab = match tab.as_str() {
                "project" => crate::ui::RightTab::Project,
                "textures" => crate::ui::RightTab::Textures,
                "animations" => crate::ui::RightTab::Animations,
                _ => crate::ui::RightTab::Element,
            };
            if app.ui.right_tab == crate::ui::RightTab::Project {
                // The project tab is long; give it room in automated captures.
                app.ui.right_split = 0.62;
            }
        }
        if std::env::var("RUSTBENCH_ANIM_TAB").map(|v| v == "animation").unwrap_or(false) {
            app.ui.anim_show_settings = true;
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
    /// Adds one CPM root part (cape, elytra, armor, duplicate player parts)
    /// built from the vanilla `parts` tables. Returns false when a root with
    /// the same name is already present.
    fn add_part_def(&mut self, def: &crate::model::parts::PartDef, duplicate: bool) -> bool {
        let base_name = def.name;
        let name = if duplicate { format!("{base_name}_dup") } else { base_name.to_string() };
        let exists = self
            .project
            .root
            .iter()
            .filter_map(|n| match n {
                Node::Group(id) => self.project.group(id),
                Node::Cube(_) => None,
            })
            .any(|g| g.name == name);
        if exists {
            return false;
        }
        let slim = self.project.cpm.skin_type.eq_ignore_ascii_case("slim");
        let part = parts::player_part(base_name, slim).unwrap_or(*def);
        let origin = [-part.pos[0], 24.0 - part.pos[1], part.pos[2]];
        let gid = new_uuid();
        let mut g = Group::new(gid.clone(), name.clone(), origin);
        g.store_id = if duplicate { new_store_id() } else { part.store_id };
        g.duplicated = duplicate;

        let size = part.size;
        let from = [
            origin[0] - part.offset[0] - size[0],
            origin[1] - part.offset[1] - size[1],
            origin[2] + part.offset[2],
        ];
        let to = [from[0] + size[0], from[1] + size[1], from[2] + size[2]];
        let mut cube = Cube::new(new_uuid(), &name, from, to);
        cube.origin = origin;
        cube.box_uv = true;
        cube.uv_offset = [part.uv[0] as f32, part.uv[1] as f32];
        cube.store_id = new_store_id();
        cube.cpm_has_texture = true;
        let tex_uuid = self
            .project
            .default_texture()
            .map(|t| t.uuid.clone());
        for f in &mut cube.faces {
            f.texture = tex_uuid.clone();
            f.enabled = true;
        }
        if part.mirror {
            cube.mirror_uv = true;
        }
        g.children.push(Node::Cube(cube.uuid.clone()));
        self.project.cubes.push(cube);
        self.project.groups.push(g);
        self.project.root.push(Node::Group(gid));
        true
    }

    /// Adds CPM plugin parts by group kind (see `CPM > Add Parts`).
    pub fn add_cpm_part(&mut self, kind: &str) {
        use crate::model::parts;
        let slim = self.project.cpm.skin_type.eq_ignore_ascii_case("slim");
        let mut defs: Vec<(parts::PartDef, bool)> = Vec::new();
        match kind {
            "cape" => {
                if let Some(d) = parts::lookup_root("cape", slim) {
                    defs.push((d, false));
                }
            }
            "elytra" => {
                for n in ["elytra_left", "elytra_right"] {
                    if let Some(d) = parts::lookup_root(n, slim) {
                        defs.push((d, false));
                    }
                }
            }
            "armor" => {
                for d in parts::ROOT_TYPES.iter().filter(|d| d.name.starts_with("armor_")) {
                    defs.push((*d, false));
                }
            }
            "layer2" => {
                for n in ["head", "body", "left_arm", "right_arm", "left_leg", "right_leg"] {
                    if let Some(d) = parts::player_part(n, slim) {
                        defs.push((d, true));
                    }
                }
            }
            _ => {}
        }
        if defs.is_empty() {
            return;
        }
        self.push_undo();
        let mut added = 0usize;
        for (def, dup) in &defs {
            if self.add_part_def(def, *dup) {
                added += 1;
            }
        }
        if added == 0 {
            self.undo_stack.pop();
            self.toast("Part already present");
            return;
        }
        self.anim_rev += 1;
        self.scene_rev += 1;
        self.mark_dirty();
        self.toast(format!("Added {added} CPM parts ({kind})"));
    }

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
        self.selection_set.clear();
        self.ui.locked.clear();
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
        self.retain_valid_selection();
        if self.anim.selected.map(|i| i >= self.project.cpm.animations.len()).unwrap_or(false) {
            self.anim.selected = None;
            self.anim.playing = false;
        }
        self.ui.selected_keyframe = None;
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
        self.selection_set.clear();
        self.ui.selected_keyframe = None;
        self.ui.locked.clear();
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

    /// Export dialog for the mesh/image exporters (OBJ, STL, glTF, Java
    /// block/item, Bedrock geometry, PNG texture).
    pub fn export_format_dialog(&mut self, fmt: crate::io::export::ExportFormat) {
        let default_name = match fmt {
            crate::io::export::ExportFormat::Image => {
                let tex = self
                    .selected_texture_index()
                    .and_then(|i| self.project.textures.get(i))
                    .or_else(|| self.project.default_texture())
                    .map(|t| crate::io::export::base_stem(Path::new(&t.name)))
                    .unwrap_or_else(|| "texture".to_string());
                format!("{}.png", tex)
            }
            _ => format!("{}.{}", self.project.name, fmt.extension()),
        };
        let ext = fmt.extension();
        if let Some(path) = rfd::FileDialog::new().set_file_name(&default_name).add_filter(fmt.label(), &[ext]).save_file() {
            let path = ensure_export_ext(path, fmt);
            self.export_format_to(&path, fmt);
        }
    }

    /// Writes an export to `path` and reports the result in the toast line.
    pub fn export_format_to(&mut self, path: &Path, fmt: crate::io::export::ExportFormat) {
        let image_index = self.selected_texture_index().or(if self.project.textures.is_empty() { None } else { Some(0) });
        match io::export::write_export(&self.project, fmt, path, image_index) {
            Ok(()) => {
                let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("file").to_string();
                self.toast(format!("Exported {name}"));
            }
            Err(e) => self.toast(format!("Export failed: {e}")),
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
        let nodes = self.top_level_selection();
        if nodes.is_empty() {
            return;
        }
        self.push_undo();
        let mut new_nodes = Vec::new();
        let mut last_id: Option<Node> = None;
        for sel in nodes {
            match sel.clone() {
                Node::Cube(id) => {
                    let Some(orig) = self.project.cube(&id).cloned() else { continue };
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
                    new_nodes.push(Node::Cube(new_id));
                }
                Node::Group(id) => {
                    let Some(orig) = self.project.group(&id).cloned() else { continue };
                    let mut id_map: HashMap<String, String> = HashMap::new();
                    collect_group_ids(&orig, &mut id_map, &self.project);
                    let new_root = self.clone_group_tree(&orig, &mut id_map);
                    let new_id = new_root.uuid.clone();
                    self.project.groups.push(new_root);
                    insert_after(&mut self.project, &sel, Node::Group(new_id.clone()));
                    new_nodes.push(Node::Group(new_id));
                }
            }
            last_id = Some(sel);
        }
        let _ = last_id;
        if new_nodes.is_empty() {
            self.undo_stack.pop();
            return;
        }
        let count = new_nodes.len();
        self.select_many(new_nodes);
        self.anim_rev += 1;
        self.mark_dirty();
        self.toast(if count == 1 { "Duplicated".to_string() } else { format!("Duplicated {count} elements") });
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

    /// Removes nodes whose ancestor group is also in the list (so deleting a
    /// group does not try to delete its children twice).
    fn top_level_selection(&self) -> Vec<Node> {
        let selected: Vec<Node> = self.selected_nodes().into_iter().filter(|n| self.project.contains_node(n)).collect();
        selected
            .iter()
            .filter(|n| {
                !selected.iter().any(|a| match a {
                    Node::Group(gid) => self.project.is_ancestor(gid, n),
                    Node::Cube(_) => false,
                })
            })
            .cloned()
            .collect()
    }

    pub fn delete_selected(&mut self) {
        let nodes: Vec<Node> = self
            .top_level_selection()
            .into_iter()
            .filter(|n| !self.ui.locked.contains(node_id(n)))
            .collect();
        if nodes.is_empty() {
            if !self.selection_set.is_empty() {
                // Everything selected is locked: keep the selection so the user
                // can unlock it (or check the lock badge).
                self.toast("Selection is locked");
                return;
            }
            self.selection = None;
            self.selection_set.clear();
            return;
        }
        self.push_undo();
        let parent = self.project.parent_of(&nodes[0]).map(Node::Group);
        for n in &nodes {
            self.project.remove_node(n);
        }
        self.selection_set.clear();
        self.retain_valid_selection();
        self.selection = parent.filter(|p| self.project.contains_node(p));
        if let Some(p) = &self.selection {
            self.selection_set.push(p.clone());
        }
        self.anim_rev += 1;
        self.mark_dirty();
        self.toast(if nodes.len() == 1 { "Deleted".to_string() } else { format!("Deleted {} elements", nodes.len()) });
    }

    pub fn copy_selected(&mut self) {
        let nodes = self.top_level_selection();
        if nodes.is_empty() {
            self.toast("Nothing to copy");
            return;
        }
        self.clipboard = Some((self.project.clone(), nodes));
        self.ui.paste_count = 0;
        self.toast("Copied to clipboard");
    }

    pub fn cut_selected(&mut self) {
        let nodes: Vec<Node> = self
            .top_level_selection()
            .into_iter()
            .filter(|n| !self.ui.locked.contains(node_id(n)))
            .collect();
        if nodes.is_empty() {
            return;
        }
        self.clipboard = Some((self.project.clone(), nodes.clone()));
        self.ui.paste_count = 0;
        self.delete_selected();
        self.toast("Cut to clipboard");
    }

    fn unique_cube_name_in(project: &Project, base: &str) -> String {
        let mut i = 0;
        loop {
            let name = if i == 0 { base.to_string() } else { format!("{base}{i}") };
            if !project.cubes.iter().any(|c| c.name == name) {
                return name;
            }
            i += 1;
        }
    }

    fn unique_group_name_in(project: &Project, base: &str) -> String {
        let mut i = 0;
        loop {
            let name = if i == 0 { base.to_string() } else { format!("{base}{i}") };
            if !project.groups.iter().any(|g| g.name == name) {
                return name;
            }
            i += 1;
        }
    }

    fn clone_cube_from_snapshot(&mut self, orig: &Cube, shift: [f32; 3]) -> Node {
        let mut c = orig.clone();
        c.uuid = new_uuid();
        c.name = Self::unique_cube_name_in(&self.project, &orig.name);
        c.store_id = new_store_id();
        for i in 0..3 {
            c.from[i] += shift[i];
            c.to[i] += shift[i];
            c.origin[i] += shift[i];
        }
        let id = c.uuid.clone();
        self.project.cubes.push(c);
        Node::Cube(id)
    }

    fn clone_group_from_snapshot(&mut self, src: &Project, gid: &str, shift: [f32; 3]) -> Option<Node> {
        let orig = src.group(gid)?.clone();
        let mut g = orig.clone();
        g.uuid = new_uuid();
        // Reserve the unique name immediately so sibling clones cannot collide
        // with each other while the subtree is built.
        g.name = Self::unique_group_name_in(&self.project, &orig.name);
        g.store_id = new_store_id();
        for i in 0..3 {
            g.origin[i] += shift[i];
        }
        g.children = Vec::new();
        let id = g.uuid.clone();
        self.project.groups.push(g);
        let mut children = Vec::new();
        for ch in &orig.children {
            match ch {
                Node::Cube(cid) => {
                    if let Some(c) = src.cube(cid) {
                        children.push(self.clone_cube_from_snapshot(c, shift));
                    }
                }
                Node::Group(sub) => {
                    if let Some(node) = self.clone_group_from_snapshot(src, sub, shift) {
                        children.push(node);
                    }
                }
            }
        }
        if let Some(g) = self.project.group_mut(&id) {
            g.children = children;
        }
        Some(Node::Group(id))
    }

    pub fn paste_clipboard(&mut self) {
        let Some((src, nodes)) = self.clipboard.clone() else {
            self.toast("Clipboard is empty");
            return;
        };
        let parent = match &self.selection {
            Some(Node::Group(id)) => Some(id.clone()),
            Some(Node::Cube(id)) => self.project.parent_group_of_cube(id),
            None => None,
        };
        let shift = [1.0, 0.0, 0.0];
        self.push_undo();
        let mut new_nodes = Vec::new();
        for n in &nodes {
            match n {
                Node::Cube(cid) => {
                    if let Some(c) = src.cube(cid) {
                        new_nodes.push(self.clone_cube_from_snapshot(c, shift));
                    }
                }
                Node::Group(gid) => {
                    if let Some(node) = self.clone_group_from_snapshot(&src, gid, shift) {
                        new_nodes.push(node);
                    }
                }
            }
        }
        if new_nodes.is_empty() {
            self.undo_stack.pop();
            return;
        }
        for n in &new_nodes {
            match (&parent, n) {
                (Some(pid), _) => {
                    if let Some(pg) = self.project.group_mut(pid) {
                        pg.children.push(n.clone());
                    } else {
                        self.project.root.push(n.clone());
                    }
                }
                (None, Node::Group(_)) => self.project.root.push(n.clone()),
                (None, Node::Cube(cid)) => {
                    // Append to the root group of the first cube's root part when possible,
                    // otherwise place at root level.
                    let home = self
                        .project
                        .groups
                        .iter()
                        .filter(|g| self.project.parent_of(&Node::Group(g.uuid.clone())).is_none())
                        .find(|g| g.children.iter().any(|c| matches!(c, Node::Cube(id) if id == cid)))
                        .map(|g| g.uuid.clone());
                    match home {
                        Some(gid) => {
                            if let Some(g) = self.project.group_mut(&gid) {
                                g.children.push(n.clone());
                            }
                        }
                        None => self.project.root.push(n.clone()),
                    }
                }
            }
        }
        self.select_many(new_nodes);
        self.ui.paste_count += 1;
        self.anim_rev += 1;
        self.mark_dirty();
        self.toast("Pasted");
    }

    // -----------------------------------------------------------------------
    // Select / transform actions (Blockbench Edit + Transform menus)
    // -----------------------------------------------------------------------

    pub fn select_all(&mut self) {
        let nodes: Vec<Node> = self
            .project
            .all_nodes()
            .into_iter()
            .filter(|n| !self.ui.locked.contains(node_id(n)))
            .collect();
        self.select_many(nodes);
        self.toast("Selected all elements");
    }

    pub fn unselect_all(&mut self) {
        self.selection = None;
        self.selection_set.clear();
        self.ui.selected_keyframe = None;
        self.bump_scene();
    }

    pub fn invert_selection(&mut self) {
        let current = self.selection_set.clone();
        let nodes: Vec<Node> = self
            .project
            .all_nodes()
            .into_iter()
            .filter(|n| !current.contains(n) && !self.ui.locked.contains(node_id(n)))
            .collect();
        self.select_many(nodes);
    }

    /// Cube UUIDs of every cube touched by the current selection (including
    /// cubes nested inside selected groups), without duplicates.
    pub fn selected_cube_ids(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for node in self.selected_nodes() {
            match node {
                Node::Cube(id) => {
                    if self.project.cube(&id).is_some() && !out.contains(&id) {
                        out.push(id);
                    }
                }
                Node::Group(id) => {
                    for cid in crate::render::scene::group_cubes(&self.project, &id) {
                        if !out.contains(&cid) {
                            out.push(cid);
                        }
                    }
                }
            }
        }
        out
    }

    fn selection_bounds(&self) -> Option<(glam::Vec3, glam::Vec3)> {
        let ids = self.selected_cube_ids();
        if ids.is_empty() {
            return None;
        }
        let mut min = glam::Vec3::splat(f32::INFINITY);
        let mut max = glam::Vec3::splat(f32::NEG_INFINITY);
        for cid in ids {
            if let Some(c) = self.project.cube(&cid) {
                let (a, b) = c.inflated_bounds();
                for i in 0..3 {
                    min[i] = min[i].min(a[i]);
                    max[i] = max[i].max(b[i]);
                }
            }
        }
        if min.is_finite() && max.is_finite() {
            Some((min, max))
        } else {
            None
        }
    }

    /// Rotates the current selection by `angle_deg` around a world axis
    /// (0 = X, 1 = Y, 2 = Z), centered on the selection bounds.
    pub fn rotate_selected(&mut self, axis: usize, angle_deg: f32) {
        let nodes = self.top_level_selection();
        if nodes.is_empty() || self.selected_cube_ids().is_empty() {
            return;
        }
        let Some((min, max)) = self.selection_bounds() else { return };
        let center = (min + max) * 0.5;
        let rot = match axis {
            0 => glam::Mat4::from_rotation_x(angle_deg.to_radians()),
            1 => glam::Mat4::from_rotation_y(angle_deg.to_radians()),
            _ => glam::Mat4::from_rotation_z(angle_deg.to_radians()),
        };
        self.push_undo();
        for node in &nodes {
            match node {
                Node::Cube(id) => {
                    if let Some(c) = self.project.cube_mut(id) {
                        let mut lo = glam::Vec3::splat(f32::INFINITY);
                        let mut hi = glam::Vec3::splat(f32::NEG_INFINITY);
                        for mask in 0..8 {
                            let p = glam::Vec3::new(
                                if mask & 1 == 0 { c.from[0] } else { c.to[0] },
                                if mask & 2 == 0 { c.from[1] } else { c.to[1] },
                                if mask & 4 == 0 { c.from[2] } else { c.to[2] },
                            );
                            let q = rot.transform_point3(p - center) + center;
                            lo = lo.min(q);
                            hi = hi.max(q);
                        }
                        c.from = [clean_float(lo.x), clean_float(lo.y), clean_float(lo.z)];
                        c.to = [clean_float(hi.x), clean_float(hi.y), clean_float(hi.z)];
                        let o = rot.transform_point3(glam::Vec3::from_array(c.origin) - center) + center;
                        c.origin = [clean_float(o.x), clean_float(o.y), clean_float(o.z)];
                        let m = rot * crate::render::scene::euler_xyz_matrix(c.rotation);
                        c.rotation = euler_xyz_from_matrix(m);
                    }
                }
                Node::Group(id) => {
                    if let Some(g) = self.project.group_mut(id) {
                        let o = rot.transform_point3(glam::Vec3::from_array(g.origin) - center) + center;
                        g.origin = [clean_float(o.x), clean_float(o.y), clean_float(o.z)];
                        let m = rot * crate::render::scene::euler_xyz_matrix(g.rotation);
                        g.rotation = euler_xyz_from_matrix(m);
                    }
                }
            }
        }
        self.anim_rev += 1;
        self.mark_dirty();
        self.toast(format!("Rotated {:.0} deg", angle_deg));
    }

    /// Mirrors the selection across an axis plane. `in_place` mirrors around the
    /// selection center; otherwise the mirror plane passes through world origin.
    pub fn flip_selected(&mut self, axis: usize, in_place: bool) {
        let nodes = self.top_level_selection();
        if nodes.is_empty() || self.selected_cube_ids().is_empty() {
            return;
        }
        let Some((min, max)) = self.selection_bounds() else { return };
        let center = if in_place { (min + max) * 0.5 } else { glam::Vec3::ZERO };
        let mut mirror = glam::Mat4::IDENTITY;
        mirror.x_axis[axis] = -1.0;
        self.push_undo();
        for node in &nodes {
            match node {
                Node::Cube(id) => {
                    if let Some(c) = self.project.cube_mut(id) {
                        let a = 2.0 * center[axis] - c.from[axis];
                        let b = 2.0 * center[axis] - c.to[axis];
                        c.from[axis] = clean_float(a.min(b));
                        c.to[axis] = clean_float(a.max(b));
                        c.origin[axis] = clean_float(2.0 * center[axis] - c.origin[axis]);
                        let r = crate::render::scene::euler_xyz_matrix(c.rotation);
                        let m = mirror * r * mirror;
                        c.rotation = euler_xyz_from_matrix(m);
                        match axis {
                            0 => c.faces.swap(1, 3),
                            1 => c.faces.swap(4, 5),
                            _ => c.faces.swap(0, 2),
                        }
                        if c.box_uv {
                            c.mirror_uv = !c.mirror_uv;
                        }
                    }
                }
                Node::Group(id) => {
                    if let Some(g) = self.project.group_mut(id) {
                        g.origin[axis] = clean_float(2.0 * center[axis] - g.origin[axis]);
                        let r = crate::render::scene::euler_xyz_matrix(g.rotation);
                        let m = mirror * r * mirror;
                        g.rotation = euler_xyz_from_matrix(m);
                    }
                }
            }
        }
        self.anim_rev += 1;
        self.mark_dirty();
        self.toast(if in_place { "Flipped in place" } else { "Flipped" });
    }

    /// Moves pivots of the selection to the center of its bounds.
    /// `axes` selects which coordinates to center (X/Y/Z).
    pub fn center_selected_pivots(&mut self, axes: [bool; 3]) {
        let nodes = self.top_level_selection();
        let Some((min, max)) = self.selection_bounds() else { return };
        let center = (min + max) * 0.5;
        self.push_undo();
        for node in &nodes {
            match node {
                Node::Cube(id) => {
                    if let Some(c) = self.project.cube_mut(id) {
                        for i in 0..3 {
                            if axes[i] {
                                c.origin[i] = clean_float(center[i]);
                            }
                        }
                    }
                }
                Node::Group(id) => {
                    if let Some(g) = self.project.group_mut(id) {
                        for i in 0..3 {
                            if axes[i] {
                                g.origin[i] = clean_float(center[i]);
                            }
                        }
                    }
                }
            }
        }
        self.anim_rev += 1;
        self.mark_dirty();
        self.toast("Centered pivot point");
    }

    /// Toggles one of the per-element properties exposed by the Transform menu.
    pub fn toggle_selected_flag(&mut self, flag: &str) {
        let nodes = self.top_level_selection();
        if nodes.is_empty() {
            return;
        }
        self.push_undo();
        let mut any_change = false;
        for node in &nodes {
            match (node, flag) {
                (Node::Cube(id), "visibility") => {
                    if let Some(c) = self.project.cube_mut(id) {
                        c.visibility = !c.visibility;
                        any_change = true;
                    }
                }
                (Node::Cube(id), "export") => {
                    if let Some(c) = self.project.cube_mut(id) {
                        c.export = !c.export;
                        any_change = true;
                    }
                }
                (Node::Cube(id), "shade") => {
                    if let Some(c) = self.project.cube_mut(id) {
                        c.shade = !c.shade;
                        any_change = true;
                    }
                }
                (Node::Cube(id), "mirror_uv") => {
                    if let Some(c) = self.project.cube_mut(id) {
                        c.mirror_uv = !c.mirror_uv;
                        any_change = true;
                    }
                }
                (Node::Cube(id), "lock") => {
                    if self.ui.locked.contains(id) {
                        self.ui.locked.remove(id);
                    } else {
                        self.ui.locked.insert(id.clone());
                    }
                    any_change = true;
                }
                (Node::Group(id), "visibility") => {
                    if let Some(g) = self.project.group_mut(id) {
                        g.visibility = !g.visibility;
                        any_change = true;
                    }
                }
                (Node::Group(id), "export") => {
                    if let Some(g) = self.project.group_mut(id) {
                        g.export = !g.export;
                        any_change = true;
                    }
                }
                (Node::Group(id), "lock") => {
                    if self.ui.locked.contains(id) {
                        self.ui.locked.remove(id);
                    } else {
                        self.ui.locked.insert(id.clone());
                    }
                    any_change = true;
                }
                _ => {}
            }
        }
        if any_change {
            self.anim_rev += 1;
            self.mark_dirty();
        }
    }

    pub fn unlock_everything(&mut self) {
        if !self.ui.locked.is_empty() {
            self.ui.locked.clear();
            self.mark_dirty();
            self.toast("Unlocked all elements");
        }
    }

    /// Find & replace cube/group names (Edit > Find and Replace).
    pub fn find_replace_names(&mut self, find: &str, replace: &str) -> usize {
        if find.is_empty() {
            return 0;
        }
        let mut count = 0;
        for c in &mut self.project.cubes {
            if c.name.contains(find) {
                c.name = c.name.replace(find, replace);
                count += 1;
            }
        }
        for g in &mut self.project.groups {
            if g.name.contains(find) {
                g.name = g.name.replace(find, replace);
                count += 1;
            }
        }
        if count > 0 {
            self.mark_dirty();
            self.toast(format!("Replaced names in {count} element(s)"));
        }
        count
    }

    pub fn update_title(&mut self, ctx: &egui::Context) {
        if self.title_dirty {
            self.title_dirty = false;
            let mark = if self.dirty { "* " } else { "" };
            let title = format!("{mark}{} - Rustbench", self.project.name);
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }
    }

    /// Starts inline renaming of the primary selected node (F2 / context menu).
    pub fn begin_rename_selected(&mut self) {
        let Some(node) = self.selection.clone() else { return };
        let name = match &node {
            Node::Cube(id) => self.project.cube(id).map(|c| c.name.clone()),
            Node::Group(id) => self.project.group(id).map(|g| g.name.clone()),
        }
        .unwrap_or_default();
        self.ui.rename = Some((node, name));
        self.ui.rename_focus = true;
        self.ui.right_tab = crate::ui::RightTab::Element;
    }

    /// Toggles Blockbench's "Box UV" mode on every selected cube, converting the
    /// UVs so switching between modes preserves the current mapping.
    pub fn toggle_box_uv_selected(&mut self) {
        let ids = self.selected_cube_ids();
        if ids.is_empty() {
            return;
        }
        self.push_undo();
        for cid in ids {
            if let Some(c) = self.project.cube_mut(&cid) {
                if c.box_uv {
                    let eff = c.effective_uvs();
                    for i in 0..6 {
                        c.faces[i].uv = eff[i];
                    }
                    c.box_uv = false;
                } else {
                    c.box_uv = true;
                }
            }
        }
        self.anim_rev += 1;
        self.mark_dirty();
        self.toast("Toggled Box UV");
    }

    /// Rotates the selected face's texture by 90 degrees steps on selected cubes.
    pub fn rotate_selected_face_uv(&mut self, delta: i32) {
        let ids = self.selected_cube_ids();
        if ids.is_empty() {
            return;
        }
        let fi = self.ui.selected_face.min(5);
        self.push_undo();
        for cid in ids {
            if let Some(c) = self.project.cube_mut(&cid) {
                c.faces[fi].rotation = (c.faces[fi].rotation + delta / 90).rem_euclid(4);
            }
        }
        self.anim_rev += 1;
        self.mark_dirty();
    }

    pub fn select(&mut self, node: Option<Node>) {
        if self.selection != node || self.selection_set.len() > usize::from(node.is_some()) {
            self.selection = node.clone();
            self.selection_set = node.into_iter().collect();
            self.ui.selected_keyframe = None;
            self.bump_scene();
        }
    }

    /// Switches top-level editor mode, matching Blockbench's Edit/Paint/Animate tabs.
    pub fn set_mode(&mut self, mode: EditorMode) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        match mode {
            EditorMode::Edit => {
                if self.ui.right_tab == crate::ui::RightTab::Animations {
                    self.ui.right_tab = crate::ui::RightTab::Element;
                }
            }
            EditorMode::Paint => {
                if self.ui.tex_tool == PaintTool::None {
                    self.ui.tex_tool = PaintTool::Paint;
                }
            }
            EditorMode::Animate => {
                self.ui.selected_keyframe = None;
            }
        }
        self.bump_scene();
    }

    /// Ctrl+click selection: toggles a node in the multi-selection.
    pub fn toggle_select(&mut self, node: Node) {
        if let Some(pos) = self.selection_set.iter().position(|n| n == &node) {
            self.selection_set.remove(pos);
            if self.selection.as_ref() == Some(&node) {
                self.selection = self.selection_set.last().cloned();
            }
        } else {
            self.selection_set.push(node.clone());
            self.selection = Some(node);
        }
        self.ui.selected_keyframe = None;
        self.bump_scene();
    }

    pub fn select_many(&mut self, nodes: Vec<Node>) {
        self.selection_set = nodes;
        self.selection = self.selection_set.last().cloned();
        self.bump_scene();
    }

    pub fn is_selected(&self, node: &Node) -> bool {
        self.selection_set.iter().any(|n| n == node)
    }

    /// All selected nodes (falls back to the primary selection).
    pub fn selected_nodes(&self) -> Vec<Node> {
        if !self.selection_set.is_empty() {
            return self.selection_set.clone();
        }
        self.selection.iter().cloned().collect()
    }

    fn retain_valid_selection(&mut self) {
        self.selection_set.retain(|n| self.project.contains_node(n));
        if let Some(sel) = &self.selection {
            if !self.project.contains_node(sel) {
                self.selection = self.selection_set.last().cloned();
            }
        } else {
            self.selection = self.selection_set.last().cloned();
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

    /// Paints a square brush footprint centered on a texture pixel.
    pub fn paint_brush(&mut self, tex_index: usize, x: i32, y: i32, color: [u8; 4], brush: u32) {
        let r = (brush.max(1) as i32 - 1) / 2;
        for oy in -r..=r {
            for ox in -r..=r {
                self.paint_pixel(tex_index, x + ox, y + oy, color);
            }
        }
    }

    /// Bucket fill (flood fill) on the selected texture.
    pub fn flood_fill_pixel(&mut self, tex_index: usize, x: i32, y: i32, color: [u8; 4]) -> bool {
        let Some(t) = self.project.textures.get_mut(tex_index) else { return false };
        let (w, h) = (t.width as i32, t.height as i32);
        if x < 0 || y < 0 || x >= w || y >= h {
            return false;
        }
        let off = |px: i32, py: i32| ((py as u32 * t.width + px as u32) * 4) as usize;
        let start = off(x, y);
        if start + 4 > t.rgba.len() {
            return false;
        }
        let target = [t.rgba[start], t.rgba[start + 1], t.rgba[start + 2], t.rgba[start + 3]];
        if target == color {
            return false;
        }
        let mut stack = vec![(x, y)];
        let mut visited = vec![false; (w as usize) * (h as usize)];
        let mut painted = false;
        while let Some((px, py)) = stack.pop() {
            if px < 0 || py < 0 || px >= w || py >= h {
                continue;
            }
            let vi = (py as usize) * (w as usize) + px as usize;
            if visited[vi] {
                continue;
            }
            visited[vi] = true;
            let o = off(px, py);
            if o + 4 > t.rgba.len() {
                continue;
            }
            if [t.rgba[o], t.rgba[o + 1], t.rgba[o + 2], t.rgba[o + 3]] != target {
                continue;
            }
            t.rgba[o..o + 4].copy_from_slice(&color);
            painted = true;
            stack.push((px + 1, py));
            stack.push((px - 1, py));
            stack.push((px, py + 1));
            stack.push((px, py - 1));
        }
        if painted {
            t.dirty = true;
            self.texture_rev += 1;
            self.mark_dirty();
        }
        painted
    }

    /// Packs every project texture into a single power-of-two atlas and remaps
    /// cube UVs (Blockbench "Create Texture Atlas"). Undoable. Returns true on
    /// success.
    pub fn pack_atlas(&mut self) -> bool {
        if self.project.textures.len() < 2 {
            self.toast("Atlas packing needs at least 2 textures");
            return false;
        }
        let backup = self.project.clone();
        match io::atlas::pack_project_atlas(&mut self.project, 4096) {
            Some(info) => {
                self.undo_stack.push(backup);
                if self.undo_stack.len() > 64 {
                    self.undo_stack.remove(0);
                }
                self.redo_stack.clear();
                self.ui.selected_texture = self.project.textures.first().map(|t| t.uuid.clone());
                self.texture_rev += 1;
                self.mark_dirty();
                self.toast(format!(
                    "Packed {} textures into a {}x{} atlas ({} cubes remapped)",
                    info.texture_count, info.width, info.height, info.cube_count
                ));
                true
            }
            None => {
                self.toast("Textures do not fit into a 4096 px atlas");
                false
            }
        }
    }

    /// Image-level operations (Image menu): flip, rotate, invert, desaturate.
    pub fn apply_texture_operation(&mut self, op: &str) -> bool {
        let Some(ti) = self.selected_texture_index() else {
            self.toast("No texture selected");
            return false;
        };
        self.push_undo();
        let changed = {
            let t = &mut self.project.textures[ti];
            let w = t.width as usize;
            let h = t.height as usize;
            if t.rgba.len() != w * h * 4 {
                return false;
            }
            match op {
                "flip_x" => {
                    for y in 0..h {
                        for x in 0..w / 2 {
                            let a = (y * w + x) * 4;
                            let b = (y * w + (w - 1 - x)) * 4;
                            for k in 0..4 {
                                t.rgba.swap(a + k, b + k);
                            }
                        }
                    }
                    true
                }
                "flip_y" => {
                    for y in 0..h / 2 {
                        for x in 0..w {
                            let a = (y * w + x) * 4;
                            let b = ((h - 1 - y) * w + x) * 4;
                            for k in 0..4 {
                                t.rgba.swap(a + k, b + k);
                            }
                        }
                    }
                    true
                }
                "rotate_cw" | "rotate_ccw" => {
                    let mut out = vec![0u8; w * h * 4];
                    let (nw, nh) = (h, w);
                    let cw = op == "rotate_cw";
                    for y in 0..h {
                        for x in 0..w {
                            let nx = if cw { h - 1 - y } else { y };
                            let ny = if cw { x } else { w - 1 - x };
                            let src = (y * w + x) * 4;
                            let dst = (ny * nw + nx) * 4;
                            out[dst..dst + 4].copy_from_slice(&t.rgba[src..src + 4]);
                        }
                    }
                    t.rgba = out;
                    t.width = nw as u32;
                    t.height = nh as u32;
                    true
                }
                "invert" => {
                    for px in t.rgba.chunks_exact_mut(4) {
                        px[0] = 255 - px[0];
                        px[1] = 255 - px[1];
                        px[2] = 255 - px[2];
                    }
                    true
                }
                "grayscale" => {
                    for px in t.rgba.chunks_exact_mut(4) {
                        let l = ((px[0] as u32 * 30 + px[1] as u32 * 59 + px[2] as u32 * 11) / 100) as u8;
                        px[0] = l;
                        px[1] = l;
                        px[2] = l;
                    }
                    true
                }
                "clear" => {
                    t.rgba.fill(0);
                    true
                }
                _ => false,
            }
        };
        if changed {
            if let Some(t) = self.project.textures.get_mut(ti) {
                t.dirty = true;
            }
            self.texture_rev += 1;
            self.mark_dirty();
            self.toast(format!("Texture: {}", op.replace('_', " ")));
        } else {
            self.undo_stack.pop();
        }
        changed
    }

    /// Opens the Resize Texture dialog for the currently selected texture.
    pub fn open_resize_texture_dialog(&mut self) {
        let Some(ti) = self.selected_texture_index() else {
            self.toast("No texture selected");
            return;
        };
        let Some(t) = self.project.textures.get(ti) else { return };
        self.ui.resize_texture_w = t.width;
        self.ui.resize_texture_h = t.height;
        self.ui.resize_texture_scale = true;
        self.ui.show_resize_texture = true;
    }

    /// Resizes a texture, matching Blockbench's Resize Texture dialog.
    /// `scale = true` rescales the pixels (nearest neighbour) into the new
    /// dimensions while UV data stays untouched, so the model keeps its look
    /// with more pixels to paint on. `scale = false` only changes the canvas:
    /// existing pixels stay in the top-left corner, new area is transparent.
    pub fn resize_texture(&mut self, ti: usize, new_w: u32, new_h: u32, scale: bool) -> bool {
        const MAX_DIM: u32 = 4096;
        if new_w == 0 || new_h == 0 || new_w > MAX_DIM || new_h > MAX_DIM {
            self.ui.error = Some(format!("Texture size must be between 1 and {MAX_DIM} px."));
            return false;
        }
        let Some(old) = self.project.textures.get(ti).cloned() else { return false };
        let (ow, oh) = (old.width, old.height);
        if (new_w, new_h) == (ow, oh) {
            self.toast("Texture size unchanged");
            return false;
        }
        if ow == 0 || oh == 0 || old.rgba.len() != (ow as usize) * (oh as usize) * 4 {
            self.ui.error = Some("Texture pixel data is inconsistent; cannot resize.".into());
            return false;
        }
        let mut out = vec![0u8; (new_w as usize) * (new_h as usize) * 4];
        if scale {
            // Nearest-neighbour resample keeps pixel-art crisp.
            for y in 0..new_h {
                let sy = ((y as u64 * oh as u64) / new_h as u64).min(oh as u64 - 1) as u32;
                for x in 0..new_w {
                    let sx = ((x as u64 * ow as u64) / new_w as u64).min(ow as u64 - 1) as u32;
                    let src = ((sy * ow + sx) * 4) as usize;
                    let dst = ((y * new_w + x) * 4) as usize;
                    out[dst..dst + 4].copy_from_slice(&old.rgba[src..src + 4]);
                }
            }
        } else {
            let cw = ow.min(new_w);
            let ch = oh.min(new_h);
            for y in 0..ch {
                let src = ((y * ow) * 4) as usize;
                let dst = ((y * new_w) * 4) as usize;
                let n = (cw * 4) as usize;
                out[dst..dst + n].copy_from_slice(&old.rgba[src..src + n]);
            }
        }
        self.push_undo();
        if let Some(t) = self.project.textures.get_mut(ti) {
            t.width = new_w;
            t.height = new_h;
            t.rgba = out;
            t.dirty = true;
        }
        self.texture_rev += 1;
        self.mark_dirty();
        self.toast(if scale {
            format!("Scaled texture pixels to {new_w} x {new_h} (UVs unchanged)")
        } else {
            format!("Resized texture canvas to {new_w} x {new_h}")
        });
        true
    }

    fn paint_color_rgba(&self) -> [u8; 4] {
        let c = self.ui.tex_color;
        [
            (c[0].clamp(0.0, 1.0) * 255.0).round() as u8,
            (c[1].clamp(0.0, 1.0) * 255.0).round() as u8,
            (c[2].clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.ui.tex_alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
        ]
    }

    fn stamp_texture(&mut self, ti: usize, x: i32, y: i32, color: [u8; 4]) {
        let brush = self.ui.tex_brush.max(1);
        self.paint_brush(ti, x, y, color, brush);
        if self.ui.tex_mirror {
            if let Some(t) = self.project.textures.get(ti) {
                let tw = t.width as i32;
                if tw > 0 {
                    let mx = (tw - 1 - x).clamp(0, tw - 1);
                    self.paint_brush(ti, mx, y, color, brush);
                }
            }
        }
    }

    /// Paints (or picks / fills / erases) directly on the 3D model under a
    /// viewport pointer position, using the active Paint tool and brush.
    /// Returns true when a textured face was hit and the tool did something.
    pub fn paint_model_at(&mut self, pos: egui::Pos2, rect: egui::Rect) -> bool {
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            return false;
        }
        let tool = self.ui.tex_tool;
        if tool == PaintTool::None {
            return false;
        }
        let (o, d) = self.viewport_ray(pos, rect);
        let anim = if self.anim_overrides.is_empty() { None } else { Some(&self.anim_overrides) };
        let Some(hit) = crate::render::scene::pick_surface(&self.project, anim, o, d) else {
            self.ui.last_world_paint = None;
            return false;
        };
        let Some(ti) = self.project.texture_index(&hit.texture) else {
            self.ui.last_world_paint = None;
            return false;
        };
        let (x, y) = hit.texel;
        self.ui.selected_texture = Some(hit.texture.clone());
        self.ui.selected_face = hit.face;
        match tool {
            PaintTool::None => false,
            PaintTool::Pick => {
                if let Some(t) = self.project.textures.get(ti) {
                    let off = ((y as u32 * t.width + x as u32) * 4) as usize;
                    if off + 4 <= t.rgba.len() && x >= 0 && y >= 0 && (x as u32) < t.width && (y as u32) < t.height {
                        self.ui.tex_color = [
                            t.rgba[off] as f32 / 255.0,
                            t.rgba[off + 1] as f32 / 255.0,
                            t.rgba[off + 2] as f32 / 255.0,
                        ];
                        self.ui.last_world_paint = None;
                        return true;
                    }
                }
                false
            }
            PaintTool::Fill => {
                if self.ui.last_world_paint == Some((ti, x, y)) {
                    return true;
                }
                self.push_undo();
                let color = self.paint_color_rgba();
                let filled = self.flood_fill_pixel(ti, x, y, color);
                if filled && self.ui.tex_mirror {
                    if let Some(tw) = self.project.textures.get(ti).map(|t| t.width as i32) {
                        if tw > 0 {
                            let mx = (tw - 1 - x).clamp(0, tw - 1);
                            self.flood_fill_pixel(ti, mx, y, color);
                        }
                    }
                }
                if !filled {
                    self.undo_stack.pop();
                    return false;
                }
                self.ui.last_world_paint = Some((ti, x, y));
                self.texture_rev += 1;
                self.mark_dirty();
                true
            }
            PaintTool::Paint | PaintTool::Erase => {
                if let Some((lti, _, _)) = self.ui.last_world_paint {
                    if lti != ti {
                        self.ui.last_world_paint = None;
                    }
                }
                // Holding the button on the same texel must not redo work or
                // bump revisions every frame.
                if self.ui.last_world_paint == Some((ti, x, y)) {
                    return true;
                }
                let color = if tool == PaintTool::Erase { [0, 0, 0, 0] } else { self.paint_color_rgba() };
                if let Some((_, lx, ly)) = self.ui.last_world_paint {
                    for (px, py) in crate::ui::texture_editor::line_pixels((lx, ly), (x, y)).into_iter().skip(1) {
                        self.stamp_texture(ti, px, py, color);
                    }
                } else {
                    self.push_undo();
                    self.stamp_texture(ti, x, y, color);
                }
                self.ui.last_world_paint = Some((ti, x, y));
                self.texture_rev += 1;
                self.mark_dirty();
                true
            }
        }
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
        self.anim.scroll_selected = true;
        let meta = index.and_then(|i| self.anim_meta(i));
        self.anim.param = meta
            .as_ref()
            .map(|m| if m.kind == CpmAnimKind::ValueLayer { m.layer_default.clamp(0.0, 1.0) } else { 0.0 })
            .unwrap_or(0.0);
        if meta.as_ref().map(|m| m.is_dynamic()).unwrap_or(false) {
            self.anim.playing = false;
        }
        self.ui.selected_keyframe = None;
        self.ui.anim_group_idx = None;
        self.ui.anim_name_idx = None;
        self.anim_rev += 1;
        self.scene_rev += 1;
    }

    /// Parsed CPM metadata of an animation in the project's `animations/` list.
    pub fn anim_meta(&self, idx: usize) -> Option<CpmAnimMeta> {
        self.project.cpm.animations.get(idx).map(|(file, value)| anim_meta(file, value))
    }

    /// True when the animation is a value layer or a state-driven vanilla pose.
    pub fn anim_is_dynamic(&self, idx: usize) -> bool {
        self.anim_meta(idx).map(|m| m.is_dynamic()).unwrap_or(false)
    }

    /// Frame under the playhead (or the remapped parameter frame for dynamic
    /// CPM animations such as value layers and bow/punch poses).
    pub fn anim_current_frame(&self, idx: usize) -> usize {
        let n = self.anim_frame_count(idx);
        if n == 0 {
            return 0;
        }
        if self.anim_is_dynamic(idx) {
            let step = dynamic_step(self.anim.param, n);
            return (step.floor() as usize).min(n - 1);
        }
        self.anim_frame_at_time(idx, self.anim.time_ms)
    }

    /// Moves the playhead and keeps the 0..1 parameter of dynamic animations
    /// in sync with it.
    pub fn anim_set_time(&mut self, idx: usize, time_ms: f32, stop: bool) {
        self.anim.time_ms = time_ms;
        if stop {
            self.anim.playing = false;
        }
        if self.anim_is_dynamic(idx) {
            let dur = self.anim_duration(idx).max(1.0);
            self.anim.param = (time_ms / dur).clamp(0.0, 1.0);
        }
        self.anim_rev += 1;
    }

    pub fn anim_duration(&self, idx: usize) -> f32 {
        self.project
            .cpm
            .animations
            .get(idx)
            .and_then(|(_, v)| v.get("duration"))
            .and_then(|v| v.as_f64())
            .unwrap_or(1000.0)
            .max(1.0) as f32
    }

    pub fn anim_frame_count(&self, idx: usize) -> usize {
        self.project
            .cpm
            .animations
            .get(idx)
            .and_then(|(_, v)| v.get("frames"))
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0)
    }

    /// Nearest frame index for a time in milliseconds.
    pub fn anim_frame_at_time(&self, idx: usize, time_ms: f32) -> usize {
        let n = self.anim_frame_count(idx);
        if n == 0 {
            return 0;
        }
        let dur = self.anim_duration(idx);
        let fpos = (time_ms.clamp(0.0, dur - 0.001) / dur * n as f32).floor();
        (fpos as usize).min(n - 1)
    }

    /// Creates a new empty CPM animation and selects it.
    pub fn add_cpm_animation(&mut self) {
        self.push_undo();
        let n = self.project.cpm.animations.len() + 1;
        let file = format!("v_global_animation_{}.json", uuid::Uuid::new_v4().simple());
        let value = serde_json::json!({
            "name": format!("animation{n}"),
            "duration": 1000,
            "loop": true,
            "additive": false,
            "interpolator": "poly_loop",
            "interpolateVal": true,
            "priority": 0,
            "mustFinish": false,
            "hidden": false,
            "frames": [{ "components": [] }],
        });
        self.project.cpm.animations.push((file, value));
        let last = self.project.cpm.animations.len() - 1;
        self.ui.anim_name_idx = None;
        self.ui.anim_group_idx = None;
        self.select_animation(Some(last));
        self.mark_dirty();
        self.toast("Added CPM animation");
    }

    pub fn delete_cpm_animation(&mut self, idx: usize) {
        if idx >= self.project.cpm.animations.len() {
            return;
        }
        self.push_undo();
        self.project.cpm.animations.remove(idx);
        self.ui.anim_name_idx = None;
        self.ui.anim_group_idx = None;
        self.select_animation(None);
        self.mark_dirty();
        self.toast("Deleted animation");
    }

    /// Interpolator kind of a CPM animation (CPM default: `poly_loop`).
    pub fn anim_interpolator(&self, idx: usize) -> InterpKind {
        let raw = self
            .project
            .cpm
            .animations
            .get(idx)
            .and_then(|(_, v)| v.get("interpolator"))
            .and_then(|v| v.as_str());
        InterpKind::from_json(raw)
    }

    /// Updates a top-level property of a CPM animation JSON (`interpolator`,
    /// `loop`, `additive`, `name`, `duration`, CPM flags...), pushing an undo
    /// snapshot. Passing `Value::Null` removes the key (CPM's default).
    pub fn set_anim_property(&mut self, idx: usize, key: &str, value: serde_json::Value) {
        let current = self.project.cpm.animations.get(idx).and_then(|(_, v)| v.get(key));
        let same = match (&value, current) {
            (serde_json::Value::Null, None) => true,
            (serde_json::Value::Null, Some(cur)) => cur.is_null(),
            (_, Some(cur)) => *cur == value,
            (_, None) => false,
        };
        if same {
            return;
        }
        self.push_undo();
        if let Some((_, v)) = self.project.cpm.animations.get_mut(idx) {
            if let Some(o) = v.as_object_mut() {
                if value.is_null() {
                    o.remove(key);
                } else {
                    o.insert(key.to_string(), value);
                }
            }
        }
        self.anim_rev += 1;
        self.mark_dirty();
    }

    pub fn set_anim_interpolator(&mut self, idx: usize, kind: InterpKind) {
        self.set_anim_property(idx, "interpolator", serde_json::Value::String(kind.json_name().to_string()));
    }

    /// Adds (or selects) a keyframe for `store_id` at the frame nearest to the
    /// playhead. When `store_id` is `None` the selected bone/cube's storeID is used.
    pub fn anim_add_keyframe(&mut self, store_id: Option<i64>) -> bool {
        let Some(ai) = self.anim.selected else {
            self.toast("Select an animation first");
            return false;
        };
        let sid = store_id.or_else(|| match &self.selection {
            Some(Node::Cube(id)) => self.project.cube(id).map(|c| c.store_id),
            Some(Node::Group(id)) => self.project.group(id).map(|g| g.store_id),
            None => None,
        });
        let Some(sid) = sid else {
            self.toast("Select a bone or cube to keyframe");
            return false;
        };
        let frame = self.anim_current_frame(ai);
        let n = self.anim_frame_count(ai);
        if frame >= n {
            self.toast("Animation has no frames");
            return false;
        }
        let additive = self
            .project
            .cpm
            .animations
            .get(ai)
            .and_then(|(_, v)| v.get("additive"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let (rest_pos, rest_rot) = if additive {
            ([0.0; 3], [0.0; 3])
        } else {
            rest_pose_for_store(&self.project, sid).unwrap_or(([0.0; 3], [0.0; 3]))
        };
        let rest_color = rest_color_hex_for_store(&self.project, sid).unwrap_or_else(|| "ffffff".to_string());
        let Some(frames) = self
            .project
            .cpm
            .animations
            .get_mut(ai)
            .and_then(|(_, v)| v.get_mut("frames"))
            .and_then(|f| f.as_array_mut())
        else {
            return false;
        };
        let Some(fr) = frames.get_mut(frame) else { return false };
        if !fr.get("components").map(|c| c.is_array()).unwrap_or(false) {
            if let Some(obj) = fr.as_object_mut() {
                obj.insert("components".into(), serde_json::json!([]));
            }
        }
        let Some(comps) = fr.get_mut("components").and_then(|c| c.as_array_mut()) else { return false };
        let existing = comps.iter().position(|c| c.get("storeID").and_then(|v| v.as_i64()) == Some(sid));
        if let Some(i) = existing {
            // Ensure the keyframe is reset to the rest pose when re-created.
            let comp = &mut comps[i];
            if let Some(o) = comp.as_object_mut() {
                o.insert("pos".into(), vec3_json(rest_pos));
                o.insert("rotation".into(), vec3_json(rest_rot));
                o.insert("scale".into(), vec3_json([1.0, 1.0, 1.0]));
                o.insert("show".into(), serde_json::json!(true));
                o.insert("color".into(), serde_json::json!(rest_color));
            }
        } else {
            comps.push(serde_json::json!({
                "storeID": sid,
                "pos": { "x": rest_pos[0], "y": rest_pos[1], "z": rest_pos[2] },
                "rotation": { "x": rest_rot[0], "y": rest_rot[1], "z": rest_rot[2] },
                "scale": { "x": 1.0, "y": 1.0, "z": 1.0 },
                "show": true,
                "color": rest_color,
            }));
        }
        self.ui.selected_keyframe = Some((sid, frame));
        self.anim_rev += 1;
        self.mark_dirty();
        self.anim.playing = false;
        self.toast(format!("Keyframe at frame {} for storeID {}", frame + 1, sid));
        true
    }

    /// Removes a keyframe component from an animation frame.
    pub fn anim_remove_keyframe(&mut self, anim_idx: usize, frame_idx: usize, store_id: i64) {
        self.push_undo();
        let Some(frames) = self
            .project
            .cpm
            .animations
            .get_mut(anim_idx)
            .and_then(|(_, v)| v.get_mut("frames"))
            .and_then(|f| f.as_array_mut())
        else {
            return;
        };
        let Some(fr) = frames.get_mut(frame_idx) else { return };
        let Some(comps) = fr.get_mut("components").and_then(|c| c.as_array_mut()) else { return };
        comps.retain(|c| c.get("storeID").and_then(|v| v.as_i64()) != Some(store_id));
        self.ui.selected_keyframe = None;
        self.anim_rev += 1;
        self.mark_dirty();
    }

    /// Writes an edited keyframe component back into the animation JSON.
    pub fn anim_write_component(&mut self, anim_idx: usize, frame_idx: usize, store_id: i64, comp: &serde_json::Value) {
        let Some(frames) = self
            .project
            .cpm
            .animations
            .get_mut(anim_idx)
            .and_then(|(_, v)| v.get_mut("frames"))
            .and_then(|f| f.as_array_mut())
        else {
            return;
        };
        let Some(fr) = frames.get_mut(frame_idx) else { return };
        let Some(comps) = fr.get_mut("components").and_then(|c| c.as_array_mut()) else { return };
        if let Some(slot) = comps.iter_mut().find(|c| c.get("storeID").and_then(|v| v.as_i64()) == Some(store_id)) {
            *slot = comp.clone();
        } else {
            comps.push(comp.clone());
        }
        self.anim_rev += 1;
        self.scene_rev += 1;
        self.mark_dirty();
    }

    /// Duplicates the current frame at the end of the animation.
    pub fn anim_add_frame(&mut self, anim_idx: usize) {
        let new_frame = self
            .project
            .cpm
            .animations
            .get(anim_idx)
            .and_then(|(_, val)| val.get("frames"))
            .and_then(|f| f.as_array())
            .and_then(|frames| frames.last().cloned())
            .map(|mut f| {
                if let Some(o) = f.as_object_mut() {
                    o.insert("time".into(), serde_json::json!(0));
                }
                f
            })
            .unwrap_or_else(|| serde_json::json!({ "components": [] }));
        self.push_undo();
        let Some(frames) = self
            .project
            .cpm
            .animations
            .get_mut(anim_idx)
            .and_then(|(_, val)| val.get_mut("frames"))
            .and_then(|f| f.as_array_mut())
        else {
            self.undo_stack.pop();
            return;
        };
        frames.push(new_frame);
        self.anim_rev += 1;
        self.mark_dirty();
        self.toast("Added frame");
    }

    /// Removes a frame from a CPM animation (always keeps at least one frame).
    pub fn anim_remove_frame(&mut self, anim_idx: usize, frame_idx: usize) {
        let count = self.anim_frame_count(anim_idx);
        if count <= 1 {
            self.toast("An animation needs at least one frame");
            return;
        }
        if frame_idx >= count {
            return;
        }
        self.push_undo();
        let Some(frames) = self
            .project
            .cpm
            .animations
            .get_mut(anim_idx)
            .and_then(|(_, v)| v.get_mut("frames"))
            .and_then(|f| f.as_array_mut())
        else {
            return;
        };
        if frame_idx < frames.len() {
            frames.remove(frame_idx);
        }
        self.ui.selected_keyframe = None;
        self.anim_rev += 1;
        self.mark_dirty();
    }

    /// Recomputes animation overrides for the current time; bumps scene rev on change.
    pub fn update_anim_overrides(&mut self, dt: f32) {
        if !self.texture_anim_frozen {
            self.texture_anim_ms = (self.texture_anim_ms + dt.max(0.0) as f64 * 1000.0) % 3_600_000.0;
        }
        if let Some(idx) = self.anim.selected {
            let dynamic = self.anim_is_dynamic(idx);
            if dynamic {
                // Value layers and state-driven poses ignore clock playback.
                self.anim.playing = false;
            }
            if self.anim.playing && !dynamic {
                let dur = self.anim_duration(idx);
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
                    .map(|(file, v)| {
                        if anim_meta(file, v).is_dynamic() {
                            sample_cpm_animation_with_param(&self.project, v, self.anim.param)
                        } else {
                            sample_cpm_animation(&self.project, v, self.anim.time_ms)
                        }
                    })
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
        let regions = animated_regions(self.project.cpm.textures_section.as_ref());
        let has_animated = !regions.is_empty();
        if has_animated || renderer.uploaded_texture_rev != self.texture_rev {
            renderer.upload_textures(&rs.device, &rs.queue, &self.project, self.texture_rev, &regions, self.texture_anim_ms);
        }
        let tex_id = {
            let mut egui_renderer = rs.renderer.write();
            renderer.ensure_target(&rs.device, &mut egui_renderer, size_px)
        };
        let vp = self.camera.view_proj(aspect);
        // Background: Blockbench-like dark blue-gray, with optional checkerboard.
        renderer.render(&rs.device, &rs.queue, vp, eye, [0.063, 0.075, 0.086, 1.0], self.show_checker_bg);
        Some(tex_id)
    }

    /// Pivot (world position + parent rotation basis) of the primary selection.
    pub fn selection_pivot(&self) -> Option<(Vec3, Mat4)> {
        let node = self.selection.as_ref()?;
        let anim = if self.anim_overrides.is_empty() { None } else { Some(&self.anim_overrides) };
        let world = node_world(&self.project, node, anim);
        let local_origin = match node {
            Node::Cube(id) => Vec3::from_array(self.project.cube(id)?.origin),
            Node::Group(id) => Vec3::from_array(self.project.group(id)?.origin),
        };
        let pivot_world = world.transform_point3(local_origin);
        let parent_basis = match self.project.parent_of(node) {
            Some(pid) => {
                let pw = node_world(&self.project, &Node::Group(pid), anim);
                Mat4::from_mat3(glam::Mat3::from_mat4(pw))
            }
            None => Mat4::IDENTITY,
        };
        Some((pivot_world, parent_basis))
    }

    /// Ray from the camera eye through a viewport-local pointer position.
    pub fn viewport_ray(&self, pos: egui::Pos2, rect: egui::Rect) -> (Vec3, Vec3) {
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            return (Vec3::ZERO, Vec3::NEG_Z);
        }
        let nx = (pos.x - rect.left()) / rect.width() * 2.0 - 1.0;
        let ny = 1.0 - (pos.y - rect.top()) / rect.height() * 2.0;
        let aspect = rect.width() / rect.height();
        self.camera.ray_ndc(nx, ny, aspect)
    }

    fn anim_opt(&self) -> Option<&AnimOverrides> {
        if self.anim_overrides.is_empty() { None } else { Some(&self.anim_overrides) }
    }

    fn gizmo_parent_rot(&self, node: &Node) -> Mat4 {
        match self.project.parent_of(node) {
            Some(pid) => {
                let pw = node_world(&self.project, &Node::Group(pid), self.anim_opt());
                Mat4::from_mat3(glam::Mat3::from_mat4(pw))
            }
            None => Mat4::IDENTITY,
        }
    }

    fn gizmo_base_node(&self, node: Node) -> Option<GizmoBaseNode> {
        if self.ui.locked.contains(node_id(&node)) {
            return None;
        }
        let parent_rot = self.gizmo_parent_rot(&node);
        let (cube, group) = match &node {
            Node::Cube(id) => (Some(self.project.cube(id)?.clone()), None),
            Node::Group(id) => (None, Some(self.project.group(id)?.clone())),
        };
        Some(GizmoBaseNode { node, cube, group, parent_rot, parent_rot_inv: parent_rot.inverse() })
    }

    /// Starts an interactive gizmo drag for the Edit tool on `axis`
    /// (0..2 = X/Y/Z, 3 = center handle). `bidirectional` makes Resize grow
    /// both sides around the base bounds (Alt).
    pub fn begin_gizmo_drag(&mut self, tool: EditTool, axis: usize, pointer: egui::Pos2, rect: egui::Rect, bidirectional: bool) -> bool {
        if self.mode != EditorMode::Edit || self.gizmo_drag.is_some() {
            return false;
        }
        if !matches!(tool, EditTool::Move | EditTool::Resize | EditTool::Rotate) {
            return false;
        }
        if tool != EditTool::Move && axis > 2 {
            return false;
        }
        let Some((pivot, parent_basis)) = self.selection_pivot() else { return false };
        let eye = self.camera.eye();
        let view = (pivot - eye).normalize_or_zero();
        if view == Vec3::ZERO {
            return false;
        }
        let unit = match axis {
            0 => Vec3::X,
            1 => Vec3::Y,
            2 => Vec3::Z,
            _ => Vec3::ZERO,
        };
        // Collect the elements affected by this drag.
        let mut base: Vec<GizmoBaseNode> = Vec::new();
        if tool == EditTool::Resize {
            for cid in self.selected_cube_ids() {
                if let Some(b) = self.gizmo_base_node(Node::Cube(cid)) {
                    base.push(b);
                }
            }
        } else {
            for node in self.top_level_selection() {
                if let Some(b) = self.gizmo_base_node(node) {
                    base.push(b);
                }
            }
        }
        if base.is_empty() {
            self.toast("Selection is locked");
            return false;
        }
        let axis_world = if tool == EditTool::Resize {
            parent_basis.transform_vector3(unit).normalize_or_zero()
        } else if axis >= 3 {
            Vec3::ZERO
        } else if self.ui.gizmo_world {
            unit
        } else {
            parent_basis.transform_vector3(unit).normalize_or_zero()
        };
        let (o, d) = self.viewport_ray(pointer, rect);
        let (plane_point, plane_normal) = if axis >= 3 {
            (pivot, view)
        } else if tool == EditTool::Rotate {
            if axis_world == Vec3::ZERO {
                return false;
            }
            (pivot, axis_world)
        } else {
            if axis_world == Vec3::ZERO {
                return false;
            }
            // Plane containing the axis that faces the camera as much as possible.
            let n = view - axis_world * view.dot(axis_world);
            if n.length() < 0.05 {
                return false;
            }
            (pivot, n.normalize())
        };
        let Some(start_hit) = ray_plane(o, d, plane_point, plane_normal) else { return false };
        let (angle_u, angle_v, angle_start) = if tool == EditTool::Rotate {
            let helper = if axis_world.x.abs() < 0.9 { Vec3::X } else { Vec3::Y };
            let u = axis_world.cross(helper).normalize_or_zero();
            let v = axis_world.cross(u);
            let dv = start_hit - pivot;
            (u, v, dv.dot(v).atan2(dv.dot(u)))
        } else {
            (Vec3::X, Vec3::Y, 0.0)
        };
        self.gizmo_drag = Some(GizmoDrag {
            tool,
            axis,
            value: 0.0,
            plane_point,
            plane_normal,
            start_hit,
            pivot,
            axis_world,
            angle_start,
            angle_u,
            angle_v,
            bidirectional: bidirectional && tool == EditTool::Resize,
            free_vec: Vec3::ZERO,
            base,
            undo_done: false,
        });
        true
    }

    /// Updates the active gizmo drag from the pointer position (viewport-local).
    /// `fine` disables the 15 degree rotation snap.
    pub fn update_gizmo_drag(&mut self, pointer: egui::Pos2, fine: bool) {
        let Some(mut drag) = self.gizmo_drag.take() else { return };
        let Some(rect) = self.viewport_rect else {
            self.gizmo_drag = Some(drag);
            return;
        };
        let (o, d) = self.viewport_ray(pointer, rect);
        let mut changed = false;
        match drag.tool {
            EditTool::Move if drag.axis >= 3 => {
                if let Some(p) = ray_plane(o, d, drag.plane_point, drag.plane_normal) {
                    let vec = p - drag.start_hit;
                    if vec != drag.free_vec {
                        drag.free_vec = vec;
                        drag.value = vec.length();
                        changed = true;
                    }
                }
            }
            EditTool::Move | EditTool::Resize => {
                if let Some(p) = ray_plane(o, d, drag.plane_point, drag.plane_normal) {
                    let mut delta = (p - drag.start_hit).dot(drag.axis_world);
                    if !delta.is_finite() {
                        delta = 0.0;
                    }
                    delta = clean_float(delta);
                    if (delta - drag.value).abs() > 1e-6 {
                        drag.value = delta;
                        changed = true;
                    }
                }
            }
            EditTool::Rotate => {
                if let Some(p) = ray_plane(o, d, drag.pivot, drag.plane_normal) {
                    let dv = p - drag.pivot;
                    if dv.length_squared() > 1e-8 {
                        let ang = dv.dot(drag.angle_v).atan2(dv.dot(drag.angle_u));
                        let mut deg = (ang - drag.angle_start).to_degrees();
                        deg = ((deg + 180.0).rem_euclid(360.0)) - 180.0;
                        let snap = if fine { 1.0 } else { 15.0 };
                        let snapped = (deg / snap).round() * snap;
                        if (snapped - drag.value).abs() > 1e-6 {
                            drag.value = snapped;
                            changed = true;
                        }
                    }
                }
            }
            _ => {}
        }
        if changed {
            if !drag.undo_done {
                self.push_undo();
                drag.undo_done = true;
            }
            apply_gizmo_to_project(&mut self.project, &drag);
            self.anim_rev += 1;
            self.mark_dirty();
        }
        self.gizmo_drag = Some(drag);
    }

    /// Ends the active gizmo drag, dropping the undo step when nothing moved.
    pub fn end_gizmo_drag(&mut self) {
        let Some(drag) = self.gizmo_drag.take() else { return };
        if drag.undo_done {
            let moved = drag.value.abs() > 1e-4 || drag.free_vec.length() > 1e-4;
            if !moved {
                self.undo_stack.pop();
            } else {
                self.toast(match drag.tool {
                    EditTool::Move => "Moved selection",
                    EditTool::Resize => "Resized selection",
                    EditTool::Rotate => "Rotated selection",
                    _ => "Updated selection",
                });
            }
        }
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
        match pick_target(&self.project, anim, o, d, false) {
            Some(node) => {
                if prefer_group {
                    // Ctrl+click toggles the hovered element in the multi-selection.
                    self.toggle_select(node);
                    return;
                }
                // Clicking an already selected cube selects its parent group.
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
                self.select(Some(node));
            }
            None => {
                if !prefer_group {
                    self.select(None);
                }
            }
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

/// Intersects a ray with a plane. Returns `None` for parallel rays or hits behind.
fn ray_plane(o: Vec3, d: Vec3, p: Vec3, n: Vec3) -> Option<Vec3> {
    let denom = d.dot(n);
    if denom.abs() < 1e-6 {
        return None;
    }
    let t = (p - o).dot(n) / denom;
    if t <= 0.0 || !t.is_finite() {
        return None;
    }
    Some(o + d * t)
}

/// Re-applies the gizmo drag on top of the snapshots taken at drag start.
fn apply_gizmo_to_project(project: &mut Project, drag: &GizmoDrag) {
    for b in &drag.base {
        match &b.node {
            Node::Cube(id) => {
                let Some(base) = &b.cube else { continue };
                let Some(c) = project.cube_mut(id) else { continue };
                match drag.tool {
                    EditTool::Move => {
                        let local = if drag.axis >= 3 {
                            b.parent_rot_inv.transform_vector3(drag.free_vec)
                        } else {
                            b.parent_rot_inv.transform_vector3(drag.axis_world * drag.value)
                        };
                        for i in 0..3 {
                            c.from[i] = clean_float(base.from[i] + local[i]);
                            c.to[i] = clean_float(base.to[i] + local[i]);
                            c.origin[i] = clean_float(base.origin[i] + local[i]);
                        }
                        c.rotation = base.rotation;
                    }
                    EditTool::Resize => {
                        let dir = b.parent_rot_inv.transform_vector3(drag.axis_world);
                        let mut from = base.from;
                        let mut to = base.to;
                        if drag.bidirectional {
                            for i in 0..3 {
                                from[i] -= dir[i] * drag.value * 0.5;
                                to[i] += dir[i] * drag.value * 0.5;
                                if from[i] > to[i] {
                                    let mid = (from[i] + to[i]) * 0.5;
                                    from[i] = mid;
                                    to[i] = mid;
                                }
                            }
                        } else {
                            for i in 0..3 {
                                to[i] += dir[i] * drag.value;
                                if to[i] < from[i] {
                                    to[i] = from[i];
                                }
                            }
                        }
                        for i in 0..3 {
                            c.from[i] = clean_float(from[i]);
                            c.to[i] = clean_float(to[i]);
                        }
                        c.origin = base.origin;
                        c.rotation = base.rotation;
                    }
                    EditTool::Rotate => {
                        if drag.axis_world != Vec3::ZERO {
                            let r_world = Mat4::from_quat(glam::Quat::from_axis_angle(drag.axis_world, drag.value.to_radians()));
                            let r_delta = b.parent_rot_inv * r_world * b.parent_rot;
                            let r_old = crate::render::scene::euler_xyz_matrix(base.rotation);
                            c.rotation = euler_xyz_from_matrix(r_delta * r_old);
                        }
                        c.from = base.from;
                        c.to = base.to;
                        c.origin = base.origin;
                    }
                    _ => {}
                }
            }
            Node::Group(id) => {
                let Some(base) = &b.group else { continue };
                let Some(g) = project.group_mut(id) else { continue };
                match drag.tool {
                    EditTool::Move => {
                        let local = if drag.axis >= 3 {
                            b.parent_rot_inv.transform_vector3(drag.free_vec)
                        } else {
                            b.parent_rot_inv.transform_vector3(drag.axis_world * drag.value)
                        };
                        for i in 0..3 {
                            g.origin[i] = clean_float(base.origin[i] + local[i]);
                        }
                        g.rotation = base.rotation;
                    }
                    EditTool::Rotate => {
                        if drag.axis_world != Vec3::ZERO {
                            let r_world = Mat4::from_quat(glam::Quat::from_axis_angle(drag.axis_world, drag.value.to_radians()));
                            let r_delta = b.parent_rot_inv * r_world * b.parent_rot;
                            let r_old = crate::render::scene::euler_xyz_matrix(base.rotation);
                            g.rotation = euler_xyz_from_matrix(r_delta * r_old);
                        }
                        g.origin = base.origin;
                    }
                    _ => {}
                }
            }
        }
    }
}

fn vec3_json(v: [f32; 3]) -> serde_json::Value {
    serde_json::json!({ "x": v[0], "y": v[1], "z": v[2] })
}

pub fn node_id(node: &Node) -> &str {
    match node {
        Node::Cube(id) | Node::Group(id) => id,
    }
}

/// Rounds away floating point noise after transforms and normalizes -0.
fn clean_float(v: f32) -> f32 {
    let r = (v * 10000.0).round() / 10000.0;
    if r == 0.0 { 0.0 } else { r }
}

fn snap_angle(deg: f32) -> f32 {
    let snapped = (deg / 90.0).round() * 90.0;
    if (deg - snapped).abs() < 1e-3 {
        let n = ((snapped as i64 % 360) + 360) % 360;
        if n > 180 { (n - 360) as f32 } else { n as f32 }
    } else {
        clean_float(deg)
    }
}

/// Extracts Three.js-style XYZ Euler angles (degrees) from a rotation matrix.
fn euler_xyz_from_matrix(m: glam::Mat4) -> [f32; 3] {
    let m11 = m.x_axis.x;
    let m12 = m.y_axis.x;
    let m13 = m.z_axis.x;
    let m22 = m.y_axis.y;
    let m23 = m.z_axis.y;
    let m32 = m.y_axis.z;
    let m33 = m.z_axis.z;
    let y = m13.clamp(-1.0, 1.0).asin();
    let (x, z) = if m13.abs() < 0.9999999 {
        ((-m23).atan2(m33), (-m12).atan2(m11))
    } else {
        (m32.atan2(m22), 0.0)
    };
    [snap_angle(x.to_degrees()), snap_angle(y.to_degrees()), snap_angle(z.to_degrees())]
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

fn ensure_export_ext(path: PathBuf, fmt: crate::io::export::ExportFormat) -> PathBuf {
    let ext = fmt.extension();
    match path.extension().and_then(|s| s.to_str()) {
        Some(e) if e.eq_ignore_ascii_case(ext) || e.eq_ignore_ascii_case("geo.json") => path,
        Some(_) => path.with_extension(ext),
        None => {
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

/// Parses a CPM colour string ("rrggbb" hex, "0" = unset) into sRGB 0..255.
fn parse_color(s: &str) -> Option<[f32; 3]> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let v = u32::from_str_radix(t, 16).ok()? & 0xFFFFFF;
    if v == 0 {
        return None;
    }
    Some([((v >> 16) & 0xFF) as f32, ((v >> 8) & 0xFF) as f32, (v & 0xFF) as f32])
}

fn srgb_to_linear(c: f32) -> f32 {
    let c = (c / 255.0).clamp(0.0, 1.0);
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn rest_color_for_store(project: &Project, store_id: i64) -> Option<[f32; 3]> {
    let c = project.cubes.iter().find(|c| c.store_id == store_id)?;
    let rgb = c.recolor?;
    Some([((rgb >> 16) & 0xFF) as f32, ((rgb >> 8) & 0xFF) as f32, (rgb & 0xFF) as f32])
}

/// CPM hex colour string for a new keyframe of `store_id`: the cube's recolor
/// value, or white (identity) for textured cubes and groups.
fn rest_color_hex_for_store(project: &Project, store_id: i64) -> Option<String> {
    let c = project.cubes.iter().find(|c| c.store_id == store_id)?;
    Some(format!("{:06x}", c.recolor.unwrap_or(0xFFFFFF) & 0xFFFFFF))
}

fn rest_visible_for_store(project: &Project, store_id: i64) -> bool {
    if let Some(g) = project.groups.iter().find(|g| g.store_id == store_id) {
        return g.visibility;
    }
    if let Some(c) = project.cubes.iter().find(|c| c.store_id == store_id) {
        return c.visibility;
    }
    true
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

/// Samples a CPM animation JSON at `time_ms` and returns Blockbench-space poses.
///
/// Mirrors CPM's runtime (`Animation` + `InterpolatorChannel`): every channel
/// is sampled over the whole per-frame array through the animation's
/// `interpolator` (default `poly_loop`), rotations are converted to radians
/// and unwrapped so turns take the short way around, visibility is evaluated
/// at `floor(step)`, and missing components fall back to the element rest pose
/// (absolute animations) or channel defaults (additive animations).
pub fn sample_cpm_animation(project: &Project, anim: &serde_json::Value, time_ms: f32) -> AnimOverrides {
    let duration = anim.get("duration").and_then(|v| v.as_f64()).unwrap_or(1000.0).max(1.0) as f32;
    let looping = anim.get("loop").and_then(|v| v.as_bool()).unwrap_or(false);
    let n = anim.get("frames").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
    if n == 0 {
        return HashMap::new();
    }
    let t = if looping { time_ms.rem_euclid(duration) } else { time_ms.clamp(0.0, duration) };
    let step = (t / duration * n as f32) as f64;
    sample_cpm_animation_step(project, anim, step)
}

/// Samples a value-layer or state-driven CPM animation with its 0..1
/// parameter (`EditorAnim.animate` remaps it through `dynamic_step` first).
pub fn sample_cpm_animation_with_param(project: &Project, anim: &serde_json::Value, param: f32) -> AnimOverrides {
    let n = anim.get("frames").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
    if n == 0 {
        return HashMap::new();
    }
    let step = dynamic_step(param, n);
    sample_cpm_animation_step(project, anim, step)
}

fn sample_cpm_animation_step(project: &Project, anim: &serde_json::Value, step: f64) -> AnimOverrides {
    let additive = anim.get("additive").and_then(|v| v.as_bool()).unwrap_or(false);
    let Some(frames) = anim.get("frames").and_then(|v| v.as_array()) else { return HashMap::new() };
    if frames.is_empty() {
        return HashMap::new();
    }
    let n = frames.len();
    let kind = InterpKind::from_json(anim.get("interpolator").and_then(|v| v.as_str()));
    // CPM reads visibility at `(int) step`; clamp the exact end of a one-shot.
    let vis_idx = (step.floor() as usize).min(n - 1);

    let parsed: Vec<HashMap<i64, RawComp>> = frames.iter().map(parse_components).collect();
    let mut ids: Vec<i64> = Vec::new();
    for map in &parsed {
        for sid in map.keys() {
            if !ids.contains(sid) {
                ids.push(*sid);
            }
        }
    }
    ids.sort_unstable();

    let mut out = HashMap::new();
    for sid in ids {
        let Some((rest_pos, rest_rot)) = rest_pose_for_store(project, sid) else { continue };
        // CPM `AnimFrame.toArray` fallback for frames without the component.
        let def_pos = if additive { [0.0f32; 3] } else { rest_pos };
        let def_rot = if additive { [0.0f32; 3] } else { rest_rot };
        let rest_vis = rest_visible_for_store(project, sid);
        let mut pos: [Vec<f64>; 3] = [vec![0.0; n], vec![0.0; n], vec![0.0; n]];
        let mut rot: [Vec<f64>; 3] = [vec![0.0; n], vec![0.0; n], vec![0.0; n]];
        let mut scl: [Vec<f64>; 3] = [vec![1.0; n], vec![1.0; n], vec![1.0; n]];
        let mut vis = vec![rest_vis; n];
        let mut any_color = false;
        for (fi, map) in parsed.iter().enumerate() {
            match map.get(&sid) {
                Some(c) => {
                    for k in 0..3 {
                        pos[k][fi] = c.pos[k] as f64;
                        rot[k][fi] = c.rot[k] as f64;
                        scl[k][fi] = c.scale[k] as f64;
                    }
                    vis[fi] = c.show;
                    any_color |= c.color.is_some();
                }
                None => {
                    for k in 0..3 {
                        pos[k][fi] = def_pos[k] as f64;
                        rot[k][fi] = def_rot[k] as f64;
                    }
                }
            }
        }
        let mut sp = [0.0f32; 3];
        let mut sr = [0.0f32; 3];
        let mut ss = [0.0f32; 3];
        for k in 0..3 {
            sp[k] = sample_channel(&ChannelValues::Plain(pos[k].clone()), kind, step) as f32;
            sr[k] = sample_channel(&ChannelValues::Rotation(rot[k].clone()), kind, step) as f32;
            ss[k] = sample_channel(&ChannelValues::Plain(scl[k].clone()), kind, step) as f32;
        }
        let (dpos, drot) = if additive {
            (sp, sr)
        } else {
            (
                [sp[0] - rest_pos[0], sp[1] - rest_pos[1], sp[2] - rest_pos[2]],
                [sr[0] - rest_rot[0], sr[1] - rest_rot[1], sr[2] - rest_rot[2]],
            )
        };
        let color = if any_color {
            let rest_rgb = rest_color_for_store(project, sid).unwrap_or([255.0, 255.0, 255.0]);
            let mut rgb = [0.0f32; 3];
            for k in 0..3 {
                let arr: Vec<f64> = (0..n)
                    .map(|fi| match parsed[fi].get(&sid).and_then(|c| c.color) {
                        Some(c) => c[k] as f64,
                        None if additive => 0.0,
                        None => rest_rgb[k] as f64,
                    })
                    .collect();
                rgb[k] = (sample_channel(&ChannelValues::Plain(arr), kind, step) as f32).clamp(0.0, 255.0);
            }
            Some([srgb_to_linear(rgb[0]), srgb_to_linear(rgb[1]), srgb_to_linear(rgb[2])])
        } else {
            None
        };
        out.insert(
            sid,
            AnimPose {
                pos_delta: [-dpos[0], -dpos[1], dpos[2]],
                rot_delta: [-drot[0], -drot[1], drot[2]],
                scale: ss,
                visible: vis[vis_idx],
                color,
            },
        );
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
