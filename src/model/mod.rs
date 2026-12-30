//! Core data model for Rustbench: cubes, groups, textures, CPM metadata.
//!
//! Coordinates follow Blockbench: X right, Y up, Z south, units in "pixels"
//! (16 px = 1 Minecraft block). UVs are stored in UV-pixel units of the
//! project resolution (`texture_width` × `texture_height`).

use std::collections::HashMap;

pub mod parts;

pub const FACE_NAMES: [&str; 6] = ["north", "east", "south", "west", "up", "down"];
pub const FACE_N: usize = 0;
pub const FACE_E: usize = 1;
pub const FACE_S: usize = 2;
pub const FACE_W: usize = 3;
pub const FACE_U: usize = 4;
pub const FACE_D: usize = 5;

pub fn face_index(name: &str) -> Option<usize> {
    FACE_NAMES.iter().position(|n| *n == name)
}

/// Face normal in model space, indexed like `FACE_NAMES`.
pub const FACE_NORMALS: [[f32; 3]; 6] = [
    [0.0, 0.0, -1.0],
    [1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0],
    [-1.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, -1.0, 0.0],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Customizable Player Models format (the CPM plugin).
    Cpm,
    /// Generic Blockbench project (`free` format).
    Free,
}

impl Format {
    pub fn id(self) -> &'static str {
        match self {
            Format::Cpm => "cpm",
            Format::Free => "free",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    /// UV rectangle in UV pixels: `[x1, y1, x2, y2]`, y grows downward.
    pub uv: [f32; 4],
    /// Texture uuid assigned to this face. `None` = untextured.
    pub texture: Option<String>,
    /// Texture rotation in degrees (0, 90, 180, 270, clockwise).
    pub rotation: i32,
    /// Whether the face is rendered / present (Blockbench `texture !== null`).
    pub enabled: bool,
}

impl Face {
    pub fn new(uv: [f32; 4]) -> Self {
        Self { uv, texture: None, rotation: 0, enabled: true }
    }
    pub fn is_empty(&self) -> bool {
        (self.uv[2] - self.uv[0]).abs() < 1e-4 && (self.uv[3] - self.uv[1]).abs() < 1e-4
    }
}

#[derive(Clone, Debug)]
pub struct Cube {
    pub uuid: String,
    pub name: String,
    pub from: [f32; 3],
    pub to: [f32; 3],
    /// Pivot used for rotation.
    pub origin: [f32; 3],
    /// Euler rotation in degrees around `origin`.
    pub rotation: [f32; 3],
    pub inflate: f32,
    /// Box-UV offset in UV pixels.
    pub uv_offset: [f32; 2],
    pub box_uv: bool,
    pub mirror_uv: bool,
    /// 0 = manual UV, >0 = auto UV (kept for round trips).
    pub autouv: i32,
    pub visibility: bool,
    pub export: bool,
    pub shade: bool,
    pub color: i32,
    pub faces: [Face; 6],
    // ---- CPM plugin properties -------------------------------------------
    pub glow: bool,
    /// `Some(rgb)` when the CPM recolor effect is active (0xRRGGBB).
    pub recolor: Option<i32>,
    pub extrude: bool,
    /// Extrude data (`cpm_data`): (u, v, texture scale).
    pub extrude_data: Option<(i32, i32, i32)>,
    /// CPM element store id (used by CPM animations and duplicates).
    pub store_id: i64,
    /// Original CPM `textureSize` for extruded/singleTex cubes.
    pub cpm_texture_size: f32,
    /// Original CPM `texture` flag (`false` = color cube when recolored).
    pub cpm_has_texture: bool,
    /// Preserved CPM-only fields for a faithful export (mesh scale etc.).
    pub cpm_raw: Option<serde_json::Value>,
}

impl Cube {
    pub fn new(uuid: impl Into<String>, name: impl Into<String>, from: [f32; 3], to: [f32; 3]) -> Self {
        let res_w = 64.0;
        let res_h = 64.0;
        let mut faces = [
            Face::new([0.0, 0.0, res_w, res_h]),
            Face::new([0.0, 0.0, res_w, res_h]),
            Face::new([0.0, 0.0, res_w, res_h]),
            Face::new([0.0, 0.0, res_w, res_h]),
            Face::new([0.0, 0.0, res_w, res_h]),
            Face::new([0.0, 0.0, res_w, res_h]),
        ];
        for f in &mut faces {
            f.enabled = true;
        }
        Self {
            uuid: uuid.into(),
            name: name.into(),
            from,
            to,
            origin: [0.0, 0.0, 0.0],
            rotation: [0.0, 0.0, 0.0],
            inflate: 0.0,
            uv_offset: [0.0, 0.0],
            box_uv: true,
            mirror_uv: false,
            autouv: 0,
            visibility: true,
            export: true,
            shade: true,
            color: 0,
            faces,
            glow: false,
            recolor: None,
            extrude: false,
            extrude_data: None,
            store_id: 0,
            cpm_texture_size: 1.0,
            cpm_has_texture: true,
            cpm_raw: None,
        }
    }

    pub fn size(&self) -> [f32; 3] {
        [self.to[0] - self.from[0], self.to[1] - self.from[1], self.to[2] - self.from[2]]
    }

    /// Integer size used by box UV (matches Blockbench's floored box UV sizes).
    pub fn box_size(&self) -> [f32; 3] {
        let s = self.size();
        [(s[0] + 1e-6).floor().max(0.0), (s[1] + 1e-6).floor().max(0.0), (s[2] + 1e-6).floor().max(0.0)]
    }

    /// Effective UV rectangles for all six faces (computed for box UV).
    pub fn effective_uvs(&self) -> [[f32; 4]; 6] {
        if !self.box_uv {
            return [
                self.faces[0].uv,
                self.faces[1].uv,
                self.faces[2].uv,
                self.faces[3].uv,
                self.faces[4].uv,
                self.faces[5].uv,
            ];
        }
        let [dx, dy, dz] = self.box_size();
        // [face index, from.x, from.y, size.x, size.y] relative to uv_offset
        let mut list: [[f32; 5]; 6] = [
            [FACE_E as f32, 0.0, dz, dz, dy],
            [FACE_W as f32, dz + dx, dz, dz, dy],
            [FACE_U as f32, dz + dx, dz, -dx, -dz],
            [FACE_D as f32, dz + dx * 2.0, 0.0, -dx, dz],
            [FACE_S as f32, dz * 2.0 + dx, dz, dx, dy],
            [FACE_N as f32, dz, dz, dx, dy],
        ];
        if self.mirror_uv {
            for f in &mut list {
                f[1] += f[3];
                f[3] *= -1.0;
            }
            list.swap(0, 1);
        }
        let mut out = [[0.0f32; 4]; 6];
        for f in list {
            let idx = f[0] as usize;
            let x1 = f[1] + self.uv_offset[0];
            let y1 = f[2] + self.uv_offset[1];
            out[idx] = [x1, y1, x1 + f[3], y1 + f[4]];
        }
        out
    }

    /// CPM color cube: box UV cube with no textured face.
    pub fn is_color_cube(&self) -> bool {
        self.box_uv && self.faces.iter().all(|f| f.texture.is_none())
    }

    /// Whether the cube can be recolored (CPM `canRecolor`).
    pub fn can_recolor(&self) -> bool {
        self.recolor.is_some() || self.is_color_cube()
    }

    /// Size of the cube including inflate (used for AABB / picking).
    pub fn inflated_bounds(&self) -> ([f32; 3], [f32; 3]) {
        let e = self.inflate;
        (
            [self.from[0] - e, self.from[1] - e, self.from[2] - e],
            [self.to[0] + e, self.to[1] + e, self.to[2] + e],
        )
    }
}

#[derive(Clone, Debug)]
pub struct Group {
    pub uuid: String,
    pub name: String,
    pub origin: [f32; 3],
    pub rotation: [f32; 3],
    pub visibility: bool,
    pub export: bool,
    // ---- CPM plugin properties -------------------------------------------
    /// CPM hidden effect (`cpm_hidden`).
    pub hidden: bool,
    /// CPM disable vanilla animations (`cpm_dva`).
    pub disable_vanilla_anim: bool,
    /// CPM copy transform effect: uuid of the source group.
    pub copy_transform: Option<String>,
    /// CPM item renderer slot (`cpm_data` -> item).
    pub item_renderer: Option<String>,
    pub store_id: i64,
    /// `_dup` root part.
    pub duplicated: bool,
    /// Rotation helper group created by the CPM exporter.
    pub is_rotation_subgroup: bool,
    pub children: Vec<Node>,
    pub cpm_raw: Option<serde_json::Value>,
}

impl Group {
    pub fn new(uuid: impl Into<String>, name: impl Into<String>, origin: [f32; 3]) -> Self {
        Self {
            uuid: uuid.into(),
            name: name.into(),
            origin,
            rotation: [0.0, 0.0, 0.0],
            visibility: true,
            export: true,
            hidden: false,
            disable_vanilla_anim: false,
            copy_transform: None,
            item_renderer: None,
            store_id: 0,
            duplicated: false,
            is_rotation_subgroup: false,
            children: Vec::new(),
            cpm_raw: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Cube(String),
    Group(String),
}

#[derive(Clone, Debug)]
pub struct Texture {
    pub uuid: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub uv_width: u32,
    pub uv_height: u32,
    /// Encoded PNG bytes of the current texture content.
    pub png: Vec<u8>,
    /// Decoded RGBA pixels, kept in sync with `png` (used by the renderer).
    pub rgba: Vec<u8>,
    /// True when the file bytes are identical to what was loaded.
    pub dirty: bool,
}

impl Texture {
    pub fn from_png(uuid: impl Into<String>, name: impl Into<String>, png: Vec<u8>) -> Result<Self, String> {
        let img = image::load_from_memory(&png).map_err(|e| format!("invalid PNG: {e}"))?;
        let rgba = img.to_rgba8();
        let (w, h) = (rgba.width(), rgba.height());
        Ok(Self {
            uuid: uuid.into(),
            name: name.into(),
            width: w,
            height: h,
            uv_width: w,
            uv_height: h,
            png,
            rgba: rgba.into_raw(),
            dirty: false,
        })
    }

    pub fn blank(uuid: impl Into<String>, name: impl Into<String>, w: u32, h: u32) -> Self {
        let mut png = Vec::new();
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        // Opaque white placeholder when no skin file exists.
        for px in rgba.chunks_exact_mut(4) {
            px[0] = 200;
            px[1] = 200;
            px[2] = 205;
            px[3] = 255;
        }
        if let Ok(enc) = encode_png(w, h, &rgba) {
            png = enc;
        }
        Self { uuid: uuid.into(), name: name.into(), width: w, height: h, uv_width: w, uv_height: h, png, rgba, dirty: false }
    }
}

pub fn encode_png(w: u32, h: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let enc = image::codecs::png::PngEncoder::new(&mut out);
        use image::ImageEncoder;
        enc.write_image(rgba, w, h, image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// CPM-specific project metadata preserved across import/export.
#[derive(Clone, Debug, Default)]
pub struct CpmMeta {
    pub skin_type: String,
    pub hide_head_if_skull: bool,
    pub remove_bed_offset: bool,
    pub invis_glow: bool,
    pub remove_armor_offset: bool,
    /// Raw `description.json` root object.
    pub description: Option<serde_json::Value>,
    /// Unknown top-level keys of `config.json` preserved verbatim.
    pub config_extra: serde_json::Map<String, serde_json::Value>,
    /// CPM animation files (`animations/<name>.json` contents) preserved verbatim.
    pub animations: Vec<(String, serde_json::Value)>,
    /// `anim_enc.json` if present.
    pub anim_enc: Option<serde_json::Value>,
    /// Extra files in the zip archive (name → bytes) that we do not interpret.
    pub extra_files: Vec<(String, Vec<u8>)>,
    /// `anim_te` / `textures` section of config.json.
    pub textures_section: Option<serde_json::Value>,
    /// `firstPersonHand` section of config.json.
    pub first_person_hand: Option<serde_json::Value>,
    /// `scaling` section of config.json.
    pub scaling: Option<serde_json::Value>,
    /// `scalingEx` section of config.json.
    pub scaling_ex: Option<serde_json::Value>,
}

#[derive(Clone, Debug)]
pub struct Project {
    pub name: String,
    pub format: Format,
    pub texture_width: u32,
    pub texture_height: u32,
    pub box_uv: bool,
    pub cubes: Vec<Cube>,
    pub groups: Vec<Group>,
    /// Root-level outliner entries in order.
    pub root: Vec<Node>,
    pub textures: Vec<Texture>,
    /// Blockbench animations (bbmodel `animations` array), kept verbatim.
    pub animations: Vec<serde_json::Value>,
    pub cpm: CpmMeta,
    /// Project-level CPM data string (`cpm_data`).
    pub cpm_data: Option<String>,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            name: "untitled".into(),
            format: Format::Cpm,
            texture_width: 64,
            texture_height: 64,
            box_uv: true,
            cubes: Vec::new(),
            groups: Vec::new(),
            root: Vec::new(),
            textures: Vec::new(),
            animations: Vec::new(),
            cpm: CpmMeta::default(),
            cpm_data: None,
        }
    }
}

impl Project {
    pub fn new_cpm(name: &str) -> Self {
        let mut p = Project { name: name.into(), format: Format::Cpm, ..Default::default() };
        p.cpm.skin_type = "default".into();
        p.cpm.hide_head_if_skull = true;
        p.cpm.remove_armor_offset = true;
        let skin = Texture::blank("skin", "skin", 64, 64);
        p.textures.push(skin);
        p.build_default_cpm_rig();
        p
    }

    pub fn new_free(name: &str) -> Self {
        let mut p = Project { name: name.into(), format: Format::Free, ..Default::default() };
        let tex = Texture::blank(new_uuid(), "texture", 16, 16);
        p.textures.push(tex);
        p
    }

    /// Builds the vanilla six-part CPM rig (matches the plugin's preset).
    pub fn build_default_cpm_rig(&mut self) {
        let skin_uuid = self.textures.first().map(|t| t.uuid.clone()).unwrap_or_default();
        let slim = self.cpm.skin_type.eq_ignore_ascii_case("slim");
        for base in parts::PLAYER_PARTS {
            let part = parts::player_part(base.name, slim).unwrap_or(*base);
            let gid = new_uuid();
            let origin = [-part.pos[0], 24.0 - part.pos[1], part.pos[2]];
            let mut g = Group::new(gid.clone(), part.name, origin);
            g.store_id = part.store_id;

            let size = part.size;
            let from = [
                origin[0] - part.offset[0] - size[0],
                origin[1] - part.offset[1] - size[1],
                origin[2] + part.offset[2],
            ];
            let to = [from[0] + size[0], from[1] + size[1], from[2] + size[2]];
            let mut cube = Cube::new(new_uuid(), part.name, from, to);
            cube.origin = origin;
            cube.uv_offset = [part.uv[0] as f32, part.uv[1] as f32];
            cube.box_uv = true;
            cube.store_id = new_store_id();
            cube.cpm_has_texture = true;
            for f in &mut cube.faces {
                f.texture = Some(skin_uuid.clone());
                f.enabled = true;
            }
            if part.mirror {
                cube.mirror_uv = true;
            }
            g.children.push(Node::Cube(cube.uuid.clone()));
            self.cubes.push(cube);

            self.groups.push(g);
            self.root.push(Node::Group(gid));
        }
    }

    pub fn cube(&self, uuid: &str) -> Option<&Cube> {
        self.cubes.iter().find(|c| c.uuid == uuid)
    }
    pub fn cube_mut(&mut self, uuid: &str) -> Option<&mut Cube> {
        self.cubes.iter_mut().find(|c| c.uuid == uuid)
    }
    pub fn group(&self, uuid: &str) -> Option<&Group> {
        self.groups.iter().find(|g| g.uuid == uuid)
    }
    pub fn group_mut(&mut self, uuid: &str) -> Option<&mut Group> {
        self.groups.iter_mut().find(|g| g.uuid == uuid)
    }
    pub fn texture(&self, uuid: &str) -> Option<&Texture> {
        self.textures.iter().find(|t| t.uuid == uuid)
    }
    pub fn texture_by_name(&self, name: &str) -> Option<&Texture> {
        self.textures.iter().find(|t| t.name.eq_ignore_ascii_case(name))
    }
    pub fn texture_index(&self, uuid: &str) -> Option<usize> {
        self.textures.iter().position(|t| t.uuid == uuid)
    }

    /// Default texture (the first one, or the "skin" texture for CPM).
    pub fn default_texture(&self) -> Option<&Texture> {
        self.textures.iter().find(|t| t.name.eq_ignore_ascii_case("skin")).or_else(|| self.textures.first())
    }

    /// Parent group uuid of a node (root → None).
    pub fn parent_of(&self, node: &Node) -> Option<String> {
        let id = match node {
            Node::Cube(id) | Node::Group(id) => id,
        };
        for g in &self.groups {
            for c in &g.children {
                if c == node {
                    return Some(g.uuid.clone());
                }
            }
        }
        let _ = id;
        None
    }

    /// Finds the owning group uuid of a child node.
    pub fn parent_group_of_cube(&self, cube_uuid: &str) -> Option<String> {
        for g in &self.groups {
            if g.children.iter().any(|n| matches!(n, Node::Cube(id) if id == cube_uuid)) {
                return Some(g.uuid.clone());
            }
        }
        None
    }
    pub fn parent_group_of_group(&self, group_uuid: &str) -> Option<String> {
        for g in &self.groups {
            if g.children.iter().any(|n| matches!(n, Node::Group(id) if id == group_uuid)) {
                return Some(g.uuid.clone());
            }
        }
        None
    }

    /// Depth-first list of nodes with their ancestor group chain (root first).
    pub fn walk(&self) -> Vec<(Node, Vec<String>)> {
        let mut out = Vec::new();
        fn rec(p: &Project, nodes: &[Node], chain: &mut Vec<String>, out: &mut Vec<(Node, Vec<String>)>) {
            for n in nodes {
                out.push((n.clone(), chain.clone()));
                if let Node::Group(id) = n {
                    if let Some(g) = p.group(id) {
                        chain.push(id.clone());
                        rec(p, &g.children, chain, out);
                        chain.pop();
                    }
                }
            }
        }
        rec(self, &self.root, &mut Vec::new(), &mut out);
        out
    }

    /// All ancestor groups (root-first) of every node, keyed by node key.
    pub fn ancestor_map(&self) -> HashMap<String, Vec<String>> {
        let mut map = HashMap::new();
        for (n, chain) in self.walk() {
            let id = match n {
                Node::Cube(id) | Node::Group(id) => id,
            };
            map.insert(id, chain);
        }
        map
    }

    pub fn all_nodes(&self) -> Vec<Node> {
        self.walk().into_iter().map(|(n, _)| n).collect()
    }

    /// Removes a node (cube or group, recursively) from the project.
    pub fn remove_node(&mut self, node: &Node) {
        fn detach(p: &mut Project, node: &Node) {
            p.root.retain(|n| n != node);
            for g in &mut p.groups {
                g.children.retain(|n| n != node);
            }
        }
        fn remove_rec(p: &mut Project, node: &Node) {
            detach(p, node);
            match node {
                Node::Cube(id) => p.cubes.retain(|c| &c.uuid != id),
                Node::Group(id) => {
                    let children = p.group(id).map(|g| g.children.clone()).unwrap_or_default();
                    for ch in &children {
                        remove_rec(p, ch);
                    }
                    p.groups.retain(|g| &g.uuid != id);
                }
            }
        }
        remove_rec(self, node);
    }

    pub fn contains_node(&self, node: &Node) -> bool {
        self.all_nodes().iter().any(|n| n == node)
    }

    /// Is `ancestor` an ancestor of `node`?
    pub fn is_ancestor(&self, ancestor_group: &str, node: &Node) -> bool {
        let id = match node {
            Node::Cube(id) | Node::Group(id) => id.clone(),
        };
        self.ancestor_map().get(&id).map(|chain| chain.iter().any(|c| c == ancestor_group)).unwrap_or(false)
    }

    /// Total number of cubes in the project (including nested).
    pub fn cube_count(&self) -> usize {
        self.cubes.len()
    }
}

pub fn new_uuid() -> String {
    uuid::Uuid::new_v4().to_string()
}

pub fn new_store_id() -> i64 {
    // 53-bit positive random integer, like CPM's StoreIDGen.
    let v = uuid::Uuid::new_v4().as_u128();
    ((v & 0x001F_FFFF_FFFF_FFFF) as i64).max(1)
}

/// Rounds to `decimals` digits half-up (approximating the CPM plugin's BigDecimal fixer).
pub fn round_dec(v: f32, decimals: i32) -> f32 {
    let m = 10f32.powi(decimals);
    (v * m).round() / m
}
