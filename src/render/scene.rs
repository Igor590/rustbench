//! CPU-side scene: transforms, mesh generation, picking and orbit camera.
//!
//! Mesh layout follows Blockbench's `three_custom.js` `setShape` vertex order,
//! `cube.js` UV layout/rotation and `Canvas.face_order` so textures land on
//! the exact same faces as in Blockbench.

use std::collections::HashMap;

use glam::{Mat3, Mat4, Vec3, Vec4};

use crate::model::{
    Cube, FACE_D, FACE_E, FACE_N, FACE_NAMES, FACE_S, FACE_U, FACE_W, Group, Node, Project,
};

/// Blockbench `Canvas.face_order`.
pub const FACE_ORDER: [usize; 6] = [FACE_E, FACE_W, FACE_U, FACE_D, FACE_S, FACE_N];

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 4],
    /// x = glow (0/1), y = shade (0/1), z/w unused.
    pub flags: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct LineVertex {
    pub pos: [f32; 3],
    pub color: [f32; 4],
}

/// Animation override applied on top of the rest pose (Blockbench-space deltas).
#[derive(Clone, Copy, Debug)]
pub struct AnimPose {
    /// Added to the element origin (Blockbench space).
    pub pos_delta: [f32; 3],
    /// Added to the element rotation in degrees (Blockbench space).
    pub rot_delta: [f32; 3],
    /// Multiplied into the element scale.
    pub scale: [f32; 3],
    pub visible: bool,
    /// Linear RGB tint override (`cpm_color` animation channel).
    pub color: Option<[f32; 3]>,
}

impl Default for AnimPose {
    fn default() -> Self {
        Self { pos_delta: [0.0; 3], rot_delta: [0.0; 3], scale: [1.0; 3], visible: true, color: None }
    }
}

pub type AnimOverrides = HashMap<i64, AnimPose>;

#[derive(Clone, Copy, Debug)]
pub struct OrbitCamera {
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub fov_y_deg: f32,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            target: Vec3::new(0.0, 16.0, 0.0),
            yaw: -28.0_f32.to_radians(),
            pitch: 16.0_f32.to_radians(),
            distance: 64.0,
            fov_y_deg: 42.0,
        }
    }
}

/// Right-handed look-at matrix (same convention as `glam::Mat4::look_at_rh`).
pub fn look_at_rh(eye: Vec3, target: Vec3, up: Vec3) -> Mat4 {
    let f = (target - eye).normalize_or_zero();
    let s = f.cross(up).normalize_or_zero();
    let u = s.cross(f);
    Mat4::from_cols(
        Vec4::new(s.x, u.x, -f.x, 0.0),
        Vec4::new(s.y, u.y, -f.y, 0.0),
        Vec4::new(s.z, u.z, -f.z, 0.0),
        Vec4::new(-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0),
    )
}

/// Right-handed perspective projection with a [0, 1] depth range (wgpu).
pub fn perspective_rh(fov_y: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    let f = 1.0 / (fov_y * 0.5).tan();
    let nf = 1.0 / (near - far);
    Mat4::from_cols(
        Vec4::new(f / aspect, 0.0, 0.0, 0.0),
        Vec4::new(0.0, f, 0.0, 0.0),
        Vec4::new(0.0, 0.0, far * nf, -1.0),
        Vec4::new(0.0, 0.0, far * near * nf, 0.0),
    )
}

impl OrbitCamera {
    pub fn eye(&self) -> Vec3 {
        let cp = self.pitch.cos();
        let dir = Vec3::new(self.yaw.sin() * cp, self.pitch.sin(), -self.yaw.cos() * cp);
        self.target + dir * self.distance
    }

    pub fn view_matrix(&self) -> Mat4 {
        look_at_rh(self.eye(), self.target, Vec3::Y)
    }

    pub fn proj_matrix(&self, aspect: f32) -> Mat4 {
        perspective_rh(self.fov_y_deg.to_radians(), aspect.max(0.01), 0.1, 4000.0)
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        self.proj_matrix(aspect) * self.view_matrix()
    }

    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx * 0.008;
        self.pitch = (self.pitch + dy * 0.008).clamp(-1.55, 1.55);
    }

    pub fn pan(&mut self, dx: f32, dy: f32) {
        let view = self.view_matrix();
        let right = Vec3::new(view.x_axis.x, view.y_axis.x, view.z_axis.x);
        let up = Vec3::new(view.x_axis.y, view.y_axis.y, view.z_axis.y);
        let k = self.distance * 0.0016;
        self.target += (-right * dx + up * dy) * k;
    }

    pub fn zoom(&mut self, scroll: f32) {
        self.distance = (self.distance * (1.0 - scroll * 0.0012)).clamp(4.0, 600.0);
    }

    /// Ray from the eye through a point in normalized device coordinates.
    pub fn ray_ndc(&self, ndc_x: f32, ndc_y: f32, aspect: f32) -> (Vec3, Vec3) {
        let inv = self.view_proj(aspect).inverse();
        let p0 = inv.project_point3(Vec3::new(ndc_x, ndc_y, 0.0));
        let p1 = inv.project_point3(Vec3::new(ndc_x, ndc_y, 1.0));
        (p0, (p1 - p0).normalize_or_zero())
    }

    /// Projects a world point to viewport pixel coordinates (origin top-left).
    pub fn project(&self, p: Vec3, aspect: f32, width: f32, height: f32) -> Option<(f32, f32)> {
        let clip = self.view_proj(aspect) * Vec4::new(p.x, p.y, p.z, 1.0);
        if clip.w <= 1e-5 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        Some(((ndc.x * 0.5 + 0.5) * width, (0.5 - ndc.y * 0.5) * height))
    }
}

// ---------------------------------------------------------------------------
// Transforms
// ---------------------------------------------------------------------------

/// Three.js `Euler` with order `'XYZ'`: matrix = Rx * Ry * Rz.
pub fn euler_xyz_matrix(rot_deg: [f32; 3]) -> Mat4 {
    let (rx, ry, rz) = (rot_deg[0].to_radians(), rot_deg[1].to_radians(), rot_deg[2].to_radians());
    let mx = Mat4::from_rotation_x(rx);
    let my = Mat4::from_rotation_y(ry);
    let mz = Mat4::from_rotation_z(rz);
    mx * my * mz
}

/// `T(origin) * R(rot) * T(-origin)` — how Blockbench positions rotated groups/cubes.
pub fn origin_rotation(origin: [f32; 3], rot_deg: [f32; 3]) -> Mat4 {
    let o = Vec3::from_array(origin);
    Mat4::from_translation(o) * euler_xyz_matrix(rot_deg) * Mat4::from_translation(-o)
}

/// Local transform of a group (relative to its parent's space).
pub fn group_local(g: &Group, pose: Option<&AnimPose>) -> Mat4 {
    let (origin, rot) = match pose {
        Some(p) => (
            [g.origin[0] + p.pos_delta[0], g.origin[1] + p.pos_delta[1], g.origin[2] + p.pos_delta[2]],
            [g.rotation[0] + p.rot_delta[0], g.rotation[1] + p.rot_delta[1], g.rotation[2] + p.rot_delta[2]],
        ),
        None => (g.origin, g.rotation),
    };
    match pose {
        Some(p) if p.scale != [1.0, 1.0, 1.0] => {
            let o = Vec3::from_array(origin);
            Mat4::from_translation(o)
                * euler_xyz_matrix(rot)
                * Mat4::from_scale(Vec3::from_array(p.scale))
                * Mat4::from_translation(-o)
        }
        _ => origin_rotation(origin, rot),
    }
}

/// Local transform of a cube (relative to its parent group's space).
pub fn cube_local(c: &Cube, pose: Option<&AnimPose>) -> Mat4 {
    let (origin, rot) = match pose {
        Some(p) => (
            [c.origin[0] + p.pos_delta[0], c.origin[1] + p.pos_delta[1], c.origin[2] + p.pos_delta[2]],
            [c.rotation[0] + p.rot_delta[0], c.rotation[1] + p.rot_delta[1], c.rotation[2] + p.rot_delta[2]],
        ),
        None => (c.origin, c.rotation),
    };
    let m = origin_rotation(origin, rot);
    match pose {
        Some(p) if p.scale != [1.0, 1.0, 1.0] => {
            // Scale around the element origin.
            let o = Vec3::from_array(origin);
            Mat4::from_translation(o)
                * euler_xyz_matrix(rot)
                * Mat4::from_scale(Vec3::from_array(p.scale))
                * Mat4::from_translation(-o)
        }
        _ => m,
    }
}

/// World matrix of a node, following parents up to the root.
pub fn node_world(project: &Project, node: &Node, anim: Option<&AnimOverrides>) -> Mat4 {
    let mut chain: Vec<Node> = vec![node.clone()];
    let mut cur = node.clone();
    loop {
        let parent = project.parent_of(&cur);
        match parent {
            Some(pid) => {
                let pn = Node::Group(pid);
                chain.push(pn.clone());
                cur = pn;
            }
            None => break,
        }
    }
    let mut m = Mat4::IDENTITY;
    for n in chain.iter().rev() {
        match n {
            Node::Group(id) => {
                if let Some(g) = project.group(id) {
                    let pose = anim.and_then(|a| a.get(&g.store_id));
                    m = m * group_local(g, pose);
                }
            }
            Node::Cube(id) => {
                if let Some(c) = project.cube(id) {
                    let pose = anim.and_then(|a| a.get(&c.store_id));
                    m = m * cube_local(c, pose);
                }
            }
        }
    }
    m
}

/// Effective visibility of a node, walking ancestors and animation `show`.
pub fn node_visible(project: &Project, node: &Node, anim: Option<&AnimOverrides>) -> bool {
    fn visible(p: &Project, n: &Node, anim: Option<&AnimOverrides>) -> bool {
        match n {
            Node::Cube(id) => match p.cube(id) {
                Some(c) => {
                    if !c.visibility {
                        return false;
                    }
                    if let Some(pose) = anim.and_then(|a| a.get(&c.store_id)) {
                        if !pose.visible {
                            return false;
                        }
                    }
                    true
                }
                None => false,
            },
            Node::Group(id) => match p.group(id) {
                Some(g) => {
                    if !g.visibility {
                        return false;
                    }
                    if let Some(pose) = anim.and_then(|a| a.get(&g.store_id)) {
                        if !pose.visible {
                            return false;
                        }
                    }
                    true
                }
                None => false,
            },
        }
    }
    let mut cur = node.clone();
    loop {
        if !visible(project, &cur, anim) {
            return false;
        }
        match project.parent_of(&cur) {
            Some(pid) => cur = Node::Group(pid),
            None => return true,
        }
    }
}

// ---------------------------------------------------------------------------
// Mesh generation
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Batch {
    /// Texture uuid; `None` = untextured white (color cubes).
    pub texture: Option<String>,
    pub first_index: u32,
    pub index_count: u32,
}

#[derive(Clone, Debug, Default)]
pub struct MeshBuffers {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub batches: Vec<Batch>,
}

impl MeshBuffers {
    fn set_texture(&mut self, tex: Option<&str>) {
        let key = tex.map(|s| s.to_string());
        if let Some(last) = self.batches.last() {
            if last.texture == key {
                return;
            }
        }
        self.batches.push(Batch { texture: key, first_index: self.indices.len() as u32, index_count: 0 });
    }
    fn push_quad(&mut self, verts: [Vertex; 4]) {
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&verts);
        // Same triangulation as Blockbench: (0, 2, 1) and (2, 3, 1).
        self.indices.extend_from_slice(&[base, base + 2, base + 1, base + 2, base + 3, base + 1]);
        if let Some(last) = self.batches.last_mut() {
            last.index_count += 6;
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MeshStats {
    pub cubes_drawn: usize,
    pub faces: usize,
    pub vertices: usize,
    pub triangles: usize,
    pub build_us: u128,
}

#[derive(Clone, Debug, Default)]
pub struct SceneMesh {
    pub opaque: MeshBuffers,
    pub translucent: MeshBuffers,
    /// Grid + selection/hover outlines.
    pub lines: Vec<LineVertex>,
    pub stats: MeshStats,
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

pub fn rgb_hex_to_linear(rgb: i32) -> [f32; 3] {
    let r = ((rgb >> 16) & 0xFF) as f32 / 255.0;
    let g = ((rgb >> 8) & 0xFF) as f32 / 255.0;
    let b = (rgb & 0xFF) as f32 / 255.0;
    [srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b)]
}

/// Texture UV dimensions lookup for mesh generation.
pub struct UvSizes<'a> {
    pub project: &'a Project,
}

impl<'a> UvSizes<'a> {
    pub fn size_for(&self, tex: Option<&str>) -> (f32, f32) {
        match tex.and_then(|id| self.project.texture(id)) {
            Some(t) => (t.uv_width.max(1) as f32, t.uv_height.max(1) as f32),
            None => (self.project.texture_width.max(1) as f32, self.project.texture_height.max(1) as f32),
        }
    }
}

/// Appends the CPM extrude slab for a cube: textured front/back faces plus
/// four walls that stretch the edge texels of the texture rect across the
/// thickness (`BoxRender.ExtrudedMesh`). Texture rect coordinates are in UV
/// pixels; `b` is `[x0, y0, z0, x1, y1, z1]`.
#[allow(clippy::too_many_arguments)]
fn push_extruded_slab(
    acc: &mut MeshBuffers,
    world: Mat4,
    b: [f32; 6],
    tx0: f32,
    ty0: f32,
    tx1: f32,
    ty1: f32,
    pw: f32,
    ph: f32,
    tint: [f32; 3],
    flags: [f32; 4],
) {
    let [x0, y0, z0, x1, y1, z1] = b;
    let rot_part = Mat3::from_mat4(world);
    let mut emit = |positions: [[f32; 3]; 4], uv_px: [[f32; 2]; 4], normal_local: Vec3| {
        let n = (rot_part * normal_local).normalize_or_zero();
        let mut verts = [Vertex { pos: [0.0; 3], normal: [0.0; 3], uv: [0.0; 2], color: [1.0; 4], flags }; 4];
        for k in 0..4 {
            let p = world.transform_point3(Vec3::from_array(positions[k]));
            verts[k] = Vertex {
                pos: p.to_array(),
                normal: n.to_array(),
                uv: [uv_px[k][0] / pw, uv_px[k][1] / ph],
                color: [tint[0], tint[1], tint[2], 1.0],
                flags,
            };
        }
        acc.push_quad(verts);
    };
    // Front (south, +Z): image as authored, upright.
    emit(
        [[x0, y1, z1], [x1, y1, z1], [x0, y0, z1], [x1, y0, z1]],
        [[tx0, ty0], [tx1, ty0], [tx0, ty1], [tx1, ty1]],
        Vec3::new(0.0, 0.0, 1.0),
    );
    // Back (north, -Z): mirrored horizontally.
    emit(
        [[x1, y1, z0], [x0, y1, z0], [x1, y0, z0], [x0, y0, z0]],
        [[tx1, ty0], [tx0, ty0], [tx1, ty1], [tx0, ty1]],
        Vec3::new(0.0, 0.0, -1.0),
    );
    let col_l = tx0 + 0.5;
    let col_r = (tx1 - 0.5).max(col_l);
    let row_t = ty0 + 0.5;
    let row_b = (ty1 - 0.5).max(row_t);
    // West wall (x0, -X): left texture column stretched across the depth.
    emit(
        [[x0, y1, z0], [x0, y1, z1], [x0, y0, z0], [x0, y0, z1]],
        [[col_l, ty0], [col_l, ty0], [col_l, ty1], [col_l, ty1]],
        Vec3::new(-1.0, 0.0, 0.0),
    );
    // East wall (x1, +X): right texture column.
    emit(
        [[x1, y1, z1], [x1, y1, z0], [x1, y0, z1], [x1, y0, z0]],
        [[col_r, ty0], [col_r, ty0], [col_r, ty1], [col_r, ty1]],
        Vec3::new(1.0, 0.0, 0.0),
    );
    // Up wall (y1, +Y): top texture row stretched across the depth.
    emit(
        [[x0, y1, z0], [x1, y1, z0], [x0, y1, z1], [x1, y1, z1]],
        [[tx0, row_t], [tx1, row_t], [tx0, row_t], [tx1, row_t]],
        Vec3::new(0.0, 1.0, 0.0),
    );
    // Down wall (y0, -Y): bottom texture row.
    emit(
        [[x0, y0, z1], [x1, y0, z1], [x0, y0, z0], [x1, y0, z0]],
        [[tx0, row_b], [tx1, row_b], [tx0, row_b], [tx1, row_b]],
        Vec3::new(0.0, -1.0, 0.0),
    );
}

/// Local-space corner positions of the six cube faces in `FACE_ORDER` slot
/// order (east, west, up, down, south, north), matching Blockbench `setShape()`.
/// Includes the cube inflate and the degenerate-size epsilon used by the mesh.
fn cube_face_positions(cube: &Cube) -> [[[f32; 3]; 4]; 6] {
    let [fx, fy, fz] = cube.from;
    let [tx, ty, tz] = cube.to;
    let center = [(fx + tx) * 0.5, (fy + ty) * 0.5, (fz + tz) * 0.5];
    let half = [(tx - fx) * 0.5, (ty - fy) * 0.5, (tz - fz) * 0.5];
    let inf = cube.inflate;
    let mut lf = [0.0f32; 3];
    let mut lt = [0.0f32; 3];
    for i in 0..3 {
        let a = center[i] - (half[i] + inf);
        let mut b = center[i] + (half[i] + inf);
        if (b - a).abs() < 1e-7 {
            b += 0.001;
        }
        // Geometry stays in absolute model space; `world` already rotates
        // around the cube origin via `T(origin) * R * T(-origin)`.
        lf[i] = a;
        lt[i] = b;
    }
    let (x0, y0, z0) = (lf[0], lf[1], lf[2]);
    let (x1, y1, z1) = (lt[0], lt[1], lt[2]);
    [
        // east
        [[x1, y1, z1], [x1, y1, z0], [x1, y0, z1], [x1, y0, z0]],
        // west
        [[x0, y1, z0], [x0, y1, z1], [x0, y0, z0], [x0, y0, z1]],
        // up
        [[x0, y1, z0], [x1, y1, z0], [x0, y1, z1], [x1, y1, z1]],
        // down
        [[x0, y0, z1], [x1, y0, z1], [x0, y0, z0], [x1, y0, z0]],
        // south
        [[x0, y1, z1], [x1, y1, z1], [x0, y0, z1], [x1, y0, z1]],
        // north
        [[x1, y1, z0], [x0, y1, z0], [x1, y0, z0], [x0, y0, z0]],
    ]
}

/// Normalized UV corners of one face, with the face's 90-degree rotation steps
/// applied the same way as the mesh builder (and Blockbench's cube UV layout).
fn face_uv_corners(rect: [f32; 4], rotation: i32, pw: f32, ph: f32) -> [[f32; 2]; 4] {
    let mut arr = [
        [rect[0] / pw, rect[1] / ph],
        [rect[2] / pw, rect[1] / ph],
        [rect[0] / pw, rect[3] / ph],
        [rect[2] / pw, rect[3] / ph],
    ];
    let mut rot = rotation.rem_euclid(360);
    while rot >= 90 {
        let a = arr[0];
        arr[0] = arr[2];
        arr[2] = arr[3];
        arr[3] = arr[1];
        arr[1] = a;
        rot -= 90;
    }
    arr
}

/// Appends the six faces of a cube (already positioned in local space around
/// its origin) into `acc`.
#[allow(clippy::too_many_arguments)]
fn push_cube_geometry(
    acc: &mut MeshBuffers,
    cube: &Cube,
    world: Mat4,
    anim_pose: Option<&AnimPose>,
    uv_sizes: &UvSizes,
) {
    let [fx, fy, fz] = cube.from;
    let [tx, ty, tz] = cube.to;
    let center = [(fx + tx) * 0.5, (fy + ty) * 0.5, (fz + tz) * 0.5];
    let half = [(tx - fx) * 0.5, (ty - fy) * 0.5, (tz - fz) * 0.5];
    let inf = cube.inflate;
    let mut lf = [0.0f32; 3];
    let mut lt = [0.0f32; 3];
    for i in 0..3 {
        let a = center[i] - (half[i] + inf);
        let mut b = center[i] + (half[i] + inf);
        if (b - a).abs() < 1e-7 {
            b += 0.001;
        }
        // Geometry stays in absolute model space; `world` already rotates
        // around the cube origin via `T(origin) * R * T(-origin)`.
        lf[i] = a;
        lt[i] = b;
    }
    let (x0, y0, z0) = (lf[0], lf[1], lf[2]);
    let (x1, y1, z1) = (lt[0], lt[1], lt[2]);
    let positions = cube_face_positions(cube);

    let uvs = cube.effective_uvs();
    let color_cube = cube.is_color_cube();
    let anim_color = anim_pose.and_then(|p| p.color);
    let tint_lin: [f32; 3] = match (anim_color, cube.recolor) {
        (Some(c), _) => c,
        (None, Some(rgb)) => rgb_hex_to_linear(rgb),
        (None, None) => [1.0, 1.0, 1.0],
    };
    let color_only = color_cube && (cube.recolor.is_some() || anim_color.is_some());
    let flags = [if cube.glow { 1.0 } else { 0.0 }, if cube.shade { 1.0 } else { 0.0 }, 0.0, 0.0];
    let rot_part = Mat3::from_mat4(world);

    // CPM extrude effect: the cube becomes a texture slab whose front face
    // shows the 2D texture and whose four side walls stretch the adjacent
    // edge texels across the slab thickness (CPM `BoxRender.ExtrudedMesh`).
    if cube.extrude && !color_only {
        if let Some((u, v, ts)) = cube.extrude_data {
            let ts = ts.abs() as f32;
            if ts > 0.0 {
                let main_tex = FACE_ORDER
                    .iter()
                    .filter(|fi| cube.faces[**fi].enabled)
                    .find_map(|fi| cube.faces[*fi].texture.clone());
                if let Some(tex) = main_tex.as_deref().and_then(|id| uv_sizes.project.texture(id)) {
                    acc.set_texture(Some(&tex.uuid));
                    // The extrude rect lives in texture-file pixel space.
                    let (pw, ph) = (tex.width.max(1) as f32, tex.height.max(1) as f32);
                    let dx = ((x1 - x0).abs() * ts).ceil().max(1.0);
                    let dy = ((y1 - y0).abs() * ts).ceil().max(1.0);
                    let tx0 = u as f32 * ts;
                    let ty0 = v as f32 * ts;
                    let tx1 = tx0 + dx;
                    let ty1 = ty0 + dy;
                    push_extruded_slab(
                        acc, world, [x0, y0, z0, x1, y1, z1], tx0, ty0, tx1, ty1, pw, ph, tint_lin, flags,
                    );
                    return;
                }
            }
        }
    }

    for (slot, face_idx) in FACE_ORDER.iter().enumerate() {
        let face = &cube.faces[*face_idx];
        let (tex_id, use_tex) = if color_only {
            (None, true)
        } else {
            match (&face.texture, face.enabled) {
                (Some(id), true) => (Some(id.as_str()), true),
                _ => (None, false),
            }
        };
        if !use_tex {
            continue;
        }
        // Texture bind key: a missing texture falls back to white.
        let bind = tex_id.filter(|id| uv_sizes.project.texture(id).is_some());
        acc.set_texture(bind);
        let (pw, ph) = uv_sizes.size_for(bind);
        let arr = face_uv_corners(uvs[*face_idx], face.rotation, pw, ph);
        let normal_local = Vec3::from_array(crate::model::FACE_NORMALS[*face_idx]);
        let n = (rot_part * normal_local).normalize_or_zero();
        let mut verts = [Vertex { pos: [0.0; 3], normal: [0.0; 3], uv: [0.0; 2], color: [1.0; 4], flags }; 4];
        for k in 0..4 {
            let p = world.transform_point3(Vec3::from_array(positions[slot][k]));
            verts[k] = Vertex {
                pos: p.to_array(),
                normal: n.to_array(),
                uv: arr[k],
                color: [tint_lin[0], tint_lin[1], tint_lin[2], 1.0],
                flags,
            };
        }
        acc.push_quad(verts);
    }
}

/// Builds the complete scene mesh for a project.
pub fn build_scene_mesh(
    project: &Project,
    anim: Option<&AnimOverrides>,
    selected: Option<&Node>,
    hovered: Option<&Node>,
    camera_eye: Vec3,
    show_grid: bool,
) -> SceneMesh {
    let t0 = std::time::Instant::now();
    let mut mesh = SceneMesh::default();
    let uv_sizes = UvSizes { project };

    // Collect visible cubes with their world matrices.
    struct Item<'a> {
        cube: &'a Cube,
        world: Mat4,
        pose: Option<AnimPose>,
        dist: f32,
    }
    let mut items: Vec<Item> = Vec::new();
    for cube in &project.cubes {
        let node = Node::Cube(cube.uuid.clone());
        if !node_visible(project, &node, anim) {
            continue;
        }
        let world = node_world(project, &node, anim);
        let pose = anim.and_then(|a| if cube.store_id != 0 { a.get(&cube.store_id).copied() } else { None });
        let c = world.transform_point3(Vec3::new(
            (cube.from[0] + cube.to[0]) * 0.5,
            (cube.from[1] + cube.to[1]) * 0.5,
            (cube.from[2] + cube.to[2]) * 0.5,
        ));
        items.push(Item { cube, world, pose, dist: c.distance_squared(camera_eye) });
    }

    // Opaque pass: project order.
    for it in &items {
        push_cube_geometry(&mut mesh.opaque, it.cube, it.world, it.pose.as_ref(), &uv_sizes);
    }
    // Translucent pass: far to near.
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by(|&a, &b| items[b].dist.partial_cmp(&items[a].dist).unwrap_or(std::cmp::Ordering::Equal));
    for &i in &order {
        let it = &items[i];
        push_cube_geometry(&mut mesh.translucent, it.cube, it.world, it.pose.as_ref(), &uv_sizes);
    }

    mesh.stats.cubes_drawn = items.len();
    mesh.stats.faces = (mesh.opaque.indices.len() + mesh.translucent.indices.len()) / 6;
    mesh.stats.vertices = mesh.opaque.vertices.len() + mesh.translucent.vertices.len();
    mesh.stats.triangles = mesh.stats.faces * 2;

    // ---- lines ------------------------------------------------------------
    if show_grid {
        push_grid(&mut mesh.lines);
    }
    // Outline helper for a node (recursively for groups).
    fn outline_node(project: &Project, node: &Node, anim: Option<&AnimOverrides>, color: [f32; 4], out: &mut Vec<LineVertex>, depth: usize) {
        match node {
            Node::Cube(id) => {
                if let Some(c) = project.cube(id) {
                    if !node_visible(project, node, anim) {
                        return;
                    }
                    let world = node_world(project, node, anim);
                    push_box_outline(c, world, color, out);
                }
            }
            Node::Group(id) => {
                if let Some(g) = project.group(id) {
                    if depth > 32 || !node_visible(project, node, anim) {
                        return;
                    }
                    for ch in &g.children {
                        outline_node(project, ch, anim, color, out, depth + 1);
                    }
                }
            }
        }
    }
    if let Some(sel) = selected {
        outline_node(project, sel, anim, [1.0, 0.68, 0.16, 1.0], &mut mesh.lines, 0);
    }
    if let Some(hov) = hovered {
        if Some(hov) != selected {
            outline_node(project, hov, anim, [0.95, 0.95, 1.0, 0.65], &mut mesh.lines, 0);
        }
    }
    mesh.stats.build_us = t0.elapsed().as_micros();
    mesh
}

/// True when `node` and every ancestor group carry the `export` flag.
pub fn node_exported(project: &Project, node: &Node) -> bool {
    let mut cur = node.clone();
    loop {
        let ok = match &cur {
            Node::Cube(id) => project.cube(id).map(|c| c.export).unwrap_or(false),
            Node::Group(id) => project.group(id).map(|g| g.export).unwrap_or(false),
        };
        if !ok {
            return false;
        }
        match project.parent_of(&cur) {
            Some(pid) => cur = Node::Group(pid),
            None => return true,
        }
    }
}

/// Collects the rest-pose geometry of every export-enabled cube into texture
/// batches. Used by the mesh exporters so they share the viewport's UV,
/// rotation and extrude math. Visibility (eye) and selection are ignored.
pub fn build_export_buffers(project: &Project) -> MeshBuffers {
    let mut out = MeshBuffers::default();
    let uv_sizes = UvSizes { project };
    for cube in &project.cubes {
        let node = Node::Cube(cube.uuid.clone());
        if !node_exported(project, &node) {
            continue;
        }
        let world = node_world(project, &node, None);
        push_cube_geometry(&mut out, cube, world, None, &uv_sizes);
    }
    out
}

fn push_line(out: &mut Vec<LineVertex>, a: Vec3, b: Vec3, color: [f32; 4]) {
    out.push(LineVertex { pos: a.to_array(), color });
    out.push(LineVertex { pos: b.to_array(), color });
}

fn push_box_outline(c: &Cube, world: Mat4, color: [f32; 4], out: &mut Vec<LineVertex>) {
    let e = c.inflate + 0.002;
    let x0 = c.from[0] - e;
    let y0 = c.from[1] - e;
    let z0 = c.from[2] - e;
    let x1 = c.to[0] + e;
    let y1 = c.to[1] + e;
    let z1 = c.to[2] + e;
    let corners = [
        Vec3::new(x0, y0, z0),
        Vec3::new(x1, y0, z0),
        Vec3::new(x0, y1, z0),
        Vec3::new(x1, y1, z0),
        Vec3::new(x0, y0, z1),
        Vec3::new(x1, y0, z1),
        Vec3::new(x0, y1, z1),
        Vec3::new(x1, y1, z1),
    ]
    .map(|p| world.transform_point3(p));
    const EDGES: [(usize, usize); 12] = [
        (0, 1), (0, 2), (1, 3), (2, 3), (4, 5), (4, 6), (5, 7), (6, 7), (0, 4), (1, 5), (2, 6), (3, 7),
    ];
    for (a, b) in EDGES {
        push_line(out, corners[a], corners[b], color);
    }
}

fn push_grid(out: &mut Vec<LineVertex>) {
    let faint = [1.0, 1.0, 1.0, 0.055];
    let mid = [1.0, 1.0, 1.0, 0.10];
    let strong = [1.0, 1.0, 1.0, 0.18];
    let ext = 48.0f32;
    let mut i = -ext as i32;
    while i <= ext as i32 {
        let c = if i % 16 == 0 {
            strong
        } else if i % 8 == 0 {
            mid
        } else if i.abs() <= 16 {
            faint
        } else {
            i += 1;
            continue;
        };
        let f = i as f32;
        // Lines along Z (varying x) and along X (varying z), skipping the axes.
        if i != 0 {
            push_line(out, Vec3::new(f, 0.0, -ext), Vec3::new(f, 0.0, ext), c);
            push_line(out, Vec3::new(-ext, 0.0, f), Vec3::new(ext, 0.0, f), c);
        }
        i += 1;
    }
    // Subtle axis lines.
    push_line(out, Vec3::new(-ext, 0.0, 0.0), Vec3::new(ext, 0.0, 0.0), [0.85, 0.3, 0.3, 0.35]);
    push_line(out, Vec3::new(0.0, 0.0, -ext), Vec3::new(0.0, 0.0, ext), [0.3, 0.45, 0.9, 0.35]);
}

// ---------------------------------------------------------------------------
// Picking
// ---------------------------------------------------------------------------

/// Ray vs AABB slab test in the AABB's own space. Returns entry distance or None.
fn ray_aabb(origin: Vec3, dir: Vec3, min: Vec3, max: Vec3) -> Option<f32> {
    let mut tmin = f32::NEG_INFINITY;
    let mut tmax = f32::INFINITY;
    for i in 0..3 {
        let o = origin[i];
        let d = dir[i];
        if d.abs() < 1e-8 {
            if o < min[i] || o > max[i] {
                return None;
            }
        } else {
            let mut t1 = (min[i] - o) / d;
            let mut t2 = (max[i] - o) / d;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            tmin = tmin.max(t1);
            tmax = tmax.min(t2);
            if tmin > tmax {
                return None;
            }
        }
    }
    if tmax < 0.0 {
        return None;
    }
    Some(if tmin >= 0.0 { tmin } else { tmax })
}

/// Picks the closest visible cube under a ray. Returns `(cube_uuid, distance)`.
pub fn pick_cube(project: &Project, anim: Option<&AnimOverrides>, ray_origin: Vec3, ray_dir: Vec3) -> Option<(String, f32)> {
    let mut best: Option<(String, f32)> = None;
    for cube in &project.cubes {
        let node = Node::Cube(cube.uuid.clone());
        if !node_visible(project, &node, anim) {
            continue;
        }
        let world = node_world(project, &node, anim);
        let inv = world.inverse();
        let o = inv.transform_point3(ray_origin);
        let d = inv.transform_vector3(ray_dir);
        let (lo, hi) = cube.inflated_bounds();
        let e = 0.0;
        let min = Vec3::new(lo[0] - e, lo[1] - e, lo[2] - e);
        let max = Vec3::new(hi[0] + e, hi[1] + e, hi[2] + e);
        if let Some(t) = ray_aabb(o, d, min, max) {
            if t >= 0.0 && best.as_ref().map(|(_, bt)| t < *bt).unwrap_or(true) {
                best = Some((cube.uuid.clone(), t));
            }
        }
    }
    best
}

/// Picks the top-most group under a ray for selection priority (deepest group
/// that contains the hit cube, or the cube itself when `prefer_groups` is set).
pub fn pick_target(project: &Project, anim: Option<&AnimOverrides>, ray_origin: Vec3, ray_dir: Vec3, prefer_group: bool) -> Option<Node> {
    let (cube_id, _) = pick_cube(project, anim, ray_origin, ray_dir)?;
    if prefer_group {
        let chain = project.ancestor_map();
        if let Some(groups) = chain.get(&cube_id) {
            if let Some(g) = groups.last() {
                return Some(Node::Group(g.clone()));
            }
        }
    }
    Some(Node::Cube(cube_id))
}

/// Exact surface hit used by Paint mode: the cube, face, texture and the
/// texture pixel under the ray (nearest triangle hit across all textured faces).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceHit {
    pub cube: String,
    pub face: usize,
    pub texture: String,
    pub texel: (i32, i32),
}

/// Möller–Trumbore ray/triangle intersection. Returns `(t, u, v)` where `u`
/// and `v` are the barycentric weights of `b` and `c`.
fn ray_triangle(origin: Vec3, dir: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Option<(f32, f32, f32)> {
    let e1 = b - a;
    let e2 = c - a;
    let p = dir.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-9 {
        return None;
    }
    let inv = 1.0 / det;
    let tvec = origin - a;
    let bu = tvec.dot(p) * inv;
    if !(-1e-5..=1.0 + 1e-5).contains(&bu) {
        return None;
    }
    let q = tvec.cross(e1);
    let bv = dir.dot(q) * inv;
    if bv < -1e-5 || bu + bv > 1.0 + 1e-5 {
        return None;
    }
    let t = e2.dot(q) * inv;
    if t <= 1e-5 {
        return None;
    }
    Some((t, bu, bv))
}

/// Casts a ray against the actual textured triangles of every visible cube and
/// returns the nearest surface hit with its texture pixel. Used to paint
/// directly on the 3D model (Blockbench Paint mode).
pub fn pick_surface(project: &Project, anim: Option<&AnimOverrides>, ray_origin: Vec3, ray_dir: Vec3) -> Option<SurfaceHit> {
    let uv_sizes = UvSizes { project };
    let mut best: Option<(SurfaceHit, f32)> = None;
    for cube in &project.cubes {
        let node = Node::Cube(cube.uuid.clone());
        if !node_visible(project, &node, anim) {
            continue;
        }
        let world = node_world(project, &node, anim);
        let positions = cube_face_positions(cube);
        let uvs = cube.effective_uvs();
        for (slot, &face_idx) in FACE_ORDER.iter().enumerate() {
            let face = &cube.faces[face_idx];
            if !face.enabled {
                continue;
            }
            let Some(tex_id) = face.texture.as_deref() else { continue };
            let Some(tex) = uv_sizes.project.texture(tex_id) else { continue };
            let (pw, ph) = uv_sizes.size_for(Some(tex_id));
            let arr = face_uv_corners(uvs[face_idx], face.rotation, pw, ph);
            let pts: [Vec3; 4] = std::array::from_fn(|k| world.transform_point3(Vec3::from_array(positions[slot][k])));
            for (ia, ib, ic) in [(0usize, 2usize, 1usize), (2usize, 3usize, 1usize)] {
                if let Some((t, bu, bv)) = ray_triangle(ray_origin, ray_dir, pts[ia], pts[ib], pts[ic]) {
                    if best.as_ref().map(|(_, bt)| t < *bt).unwrap_or(true) {
                        let bw = 1.0 - bu - bv;
                        let uv = [arr[ia][0] * bw + arr[ib][0] * bu + arr[ic][0] * bv, arr[ia][1] * bw + arr[ib][1] * bu + arr[ic][1] * bv];
                        let tw = tex.width.max(1) as f32;
                        let th = tex.height.max(1) as f32;
                        let px = (uv[0] * tw).floor().clamp(0.0, tw - 1.0) as i32;
                        let py = (uv[1] * th).floor().clamp(0.0, th - 1.0) as i32;
                        best = Some((
                            SurfaceHit { cube: cube.uuid.clone(), face: face_idx, texture: tex.uuid.clone(), texel: (px, py) },
                            t,
                        ));
                    }
                }
            }
        }
    }
    best.map(|(hit, _)| hit)
}

/// Convenience: all cube uuids inside a group (recursively).
pub fn group_cubes(project: &Project, group_uuid: &str) -> Vec<String> {
    let mut out = Vec::new();
    fn rec(p: &Project, gid: &str, out: &mut Vec<String>, depth: usize) {
        if depth > 64 {
            return;
        }
        if let Some(g) = p.group(gid) {
            for ch in &g.children {
                match ch {
                    Node::Cube(id) => out.push(id.clone()),
                    Node::Group(id) => rec(p, id, out, depth + 1),
                }
            }
        }
    }
    rec(project, group_uuid, &mut out, 0);
    out
}

pub fn face_name(idx: usize) -> &'static str {
    FACE_NAMES[idx]
}
