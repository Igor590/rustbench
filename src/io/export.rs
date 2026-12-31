//! Mesh and image exporters: Wavefront OBJ (+MTL +PNG), binary STL, glTF 2.0
//! (embedded buffers and textures), Minecraft Java block/item JSON, Bedrock
//! geometry JSON and PNG texture export.
//!
//! Geometry comes from `render::scene::build_export_buffers`, i.e. the same
//! mesh builder the viewport uses (box UV, per-face UV, rotation, inflate,
//! extrude slabs, glow/recolor tints, texture batches). Cube/group `export`
//! flags are honoured; editor visibility (eye icon) does not hide geometry
//! from exports, matching Blockbench.

use std::path::Path;

use base64::Engine;
use serde_json::{Value, json};

use crate::model::{Cube, FACE_D, FACE_NAMES, FACE_U, Node, Project, Texture, encode_png};
use crate::render::scene::{build_export_buffers, node_exported};

use super::IoError;

/// Non-project export formats offered in the File > Export menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Obj,
    Stl,
    Gltf,
    JavaBlock,
    Bedrock,
    Image,
}

impl ExportFormat {
    pub const ALL: [ExportFormat; 6] = [
        ExportFormat::Obj,
        ExportFormat::Stl,
        ExportFormat::Gltf,
        ExportFormat::JavaBlock,
        ExportFormat::Bedrock,
        ExportFormat::Image,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ExportFormat::Obj => "Wavefront OBJ",
            ExportFormat::Stl => "STL Model (binary)",
            ExportFormat::Gltf => "glTF 2.0 (embedded)",
            ExportFormat::JavaBlock => "Java Block/Item JSON",
            ExportFormat::Bedrock => "Bedrock Geometry JSON",
            ExportFormat::Image => "Texture PNG",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Obj => "obj",
            ExportFormat::Stl => "stl",
            ExportFormat::Gltf => "gltf",
            ExportFormat::JavaBlock => "json",
            ExportFormat::Bedrock => "geo.json",
            ExportFormat::Image => "png",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            ExportFormat::Obj => "obj",
            ExportFormat::Stl => "stl",
            ExportFormat::Gltf => "gltf",
            ExportFormat::JavaBlock => "java_block",
            ExportFormat::Bedrock => "bedrock",
            ExportFormat::Image => "png",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim().to_ascii_lowercase().as_str() {
            "obj" => Some(ExportFormat::Obj),
            "stl" => Some(ExportFormat::Stl),
            "gltf" | "glb" => Some(ExportFormat::Gltf),
            "java" | "java_block" | "javablock" | "json" => Some(ExportFormat::JavaBlock),
            "bedrock" | "geo" | "geo.json" | "bedrock_geometry" => Some(ExportFormat::Bedrock),
            "png" | "image" => Some(ExportFormat::Image),
            _ => None,
        }
    }

    /// Finds a format from a file extension (`.geo.json` / `.json` both map to
    /// Java block, the Bedrock format is selected explicitly).
    pub fn from_path_ext(ext: &str) -> Option<Self> {
        match ext.trim_start_matches('.').to_ascii_lowercase().as_str() {
            "obj" => Some(ExportFormat::Obj),
            "stl" => Some(ExportFormat::Stl),
            "gltf" => Some(ExportFormat::Gltf),
            "png" => Some(ExportFormat::Image),
            _ => None,
        }
    }
}

/// Result of compiling an export: the main file contents and companion files
/// (relative file name plus bytes) written next to it.
#[derive(Clone, Debug)]
pub struct ExportOutput {
    pub main: Vec<u8>,
    pub extra: Vec<(String, Vec<u8>)>,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn round4(v: f32) -> f64 {
    let r = ((v as f64) * 10000.0).round() / 10000.0;
    if r == 0.0 { 0.0 } else { r }
}

fn n(v: f32) -> Value {
    json!(round4(v))
}

fn v3(v: [f32; 3]) -> Value {
    json!([n(v[0]), n(v[1]), n(v[2])])
}

fn safe_name(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch);
        } else if ch == ' ' || ch == '.' {
            out.push('_');
        }
    }
    if out.is_empty() {
        out.push_str("texture");
    }
    out
}

/// File stem of the output path, used for mtl names and default files.
pub fn base_stem(path: &Path) -> String {
    path.file_stem().and_then(|s| s.to_str()).map(safe_name).unwrap_or_else(|| "model".to_string())
}

/// Texture PNG bytes for export (always re-encoded from the RGBA pixels so
/// unsaved paint edits are included; PNG encoding is deferred until export).
fn texture_png(t: &Texture) -> Vec<u8> {
    encode_png(t.width.max(1), t.height.max(1), &t.rgba).unwrap_or_else(|_| t.png.clone())
}

/// Texture file names used by companion files (unique, sanitized).
fn texture_file_names(project: &Project) -> Vec<(String, String)> {
    let mut used: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for (i, t) in project.textures.iter().enumerate() {
        let mut base = safe_name(&t.name);
        if used.iter().any(|u| u == &base) || project.textures[..i].iter().any(|o| safe_name(&o.name) == base) {
            base = format!("{}_{}", base, i + 1);
        }
        used.push(base.clone());
        out.push((t.uuid.clone(), format!("{base}.png")));
    }
    out
}

// ---------------------------------------------------------------------------
// Wavefront OBJ
// ---------------------------------------------------------------------------

fn export_obj(project: &Project, stem: &str) -> ExportOutput {
    let buffers = build_export_buffers(project);
    let tex_files = texture_file_names(project);
    let mut material_names: Vec<(Option<String>, String)> = Vec::new();
    let mut materials_for = |tex: &Option<String>| -> String {
        if let Some(prev) = material_names.iter().find(|(t, _)| t == tex) {
            return prev.1.clone();
        }
        let name = match tex {
            Some(uuid) => match project.texture(uuid) {
                Some(t) => format!("mat_{}", safe_name(&t.name)),
                None => "mat_untextured".to_string(),
            },
            None => "mat_untextured".to_string(),
        };
        // Disambiguate duplicate material names.
        let mut unique = name.clone();
        let mut k = 2;
        while material_names.iter().any(|(_, m)| *m == unique) {
            unique = format!("{name}_{k}");
            k += 1;
        }
        material_names.push((tex.clone(), unique.clone()));
        unique
    };

    let mut obj = String::new();
    obj.push_str("# Made in Rustbench (Blockbench-compatible OBJ export)\n");
    obj.push_str(&format!("mtllib {stem}.mtl\n"));
    obj.push_str("o rustbench\n");
    for v in &buffers.vertices {
        obj.push_str(&format!("v {} {} {}\n", ff(v.pos[0]), ff(v.pos[1]), ff(v.pos[2])));
    }
    for v in &buffers.vertices {
        obj.push_str(&format!("vt {} {}\n", ff(v.uv[0]), ff(1.0 - v.uv[1])));
    }
    for v in &buffers.vertices {
        obj.push_str(&format!("vn {} {} {}\n", ff(v.normal[0]), ff(v.normal[1]), ff(v.normal[2])));
    }
    let mut current_mat = String::new();
    for batch in &buffers.batches {
        let mat = materials_for(&batch.texture);
        if mat != current_mat {
            obj.push_str(&format!("usemtl {mat}\n"));
            current_mat = mat;
        }
        let start = batch.first_index as usize;
        let end = (start + batch.index_count as usize).min(buffers.indices.len());
        let mut k = start;
        while k + 2 < end {
            let (a, b, c) = (buffers.indices[k] + 1, buffers.indices[k + 1] + 1, buffers.indices[k + 2] + 1);
            obj.push_str(&format!("f {a}/{a}/{a} {b}/{b}/{b} {c}/{c}/{c}\n"));
            k += 3;
        }
    }

    // Materials + texture files.
    let mut mtl = String::from("# Rustbench materials\n");
    let mut extra: Vec<(String, Vec<u8>)> = Vec::new();
    for (tex, mat) in &material_names {
        mtl.push_str(&format!("newmtl {mat}\n"));
        mtl.push_str("Ka 1.000 1.000 1.000\nKd 1.000 1.000 1.000\nKs 0.000 0.000 0.000\nd 1.0\nillum 1\n");
        if let Some(uuid) = tex {
            if let Some(t) = project.texture(uuid) {
                if let Some((_, file)) = tex_files.iter().find(|(u, _)| u == uuid) {
                    mtl.push_str(&format!("map_Kd {file}\n"));
                    if !extra.iter().any(|(f, _)| f == file) {
                        extra.push((file.clone(), texture_png(t)));
                    }
                }
            }
        } else {
            mtl.push_str("Kd 0.800 0.800 0.800\n");
        }
        mtl.push('\n');
    }
    extra.push((format!("{stem}.mtl"), mtl.into_bytes()));
    ExportOutput { main: obj.into_bytes(), extra }
}

fn ff(v: f32) -> String {
    let r = (v as f64 * 1_000_000.0).round() / 1_000_000.0;
    let r = if r == 0.0 { 0.0 } else { r };
    let s = format!("{r}");
    s
}

// ---------------------------------------------------------------------------
// Binary STL
// ---------------------------------------------------------------------------

fn export_stl(project: &Project) -> ExportOutput {
    let buffers = build_export_buffers(project);
    let tris = buffers.indices.len() / 3;
    let mut out = Vec::with_capacity(84 + tris * 50);
    let mut header = [0u8; 80];
    let text = b"Rustbench binary STL export";
    header[..text.len()].copy_from_slice(text);
    out.extend_from_slice(&header);
    out.extend_from_slice(&(tris as u32).to_le_bytes());
    for tri in buffers.indices.chunks_exact(3) {
        let p = |i: u32| -> [f32; 3] {
            buffers.vertices.get(i as usize).map(|v| v.pos).unwrap_or([0.0; 3])
        };
        let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
        let u = glam::Vec3::from_array(b) - glam::Vec3::from_array(a);
        let v = glam::Vec3::from_array(c) - glam::Vec3::from_array(a);
        let normal = u.cross(v).normalize_or_zero();
        for x in [normal.x, normal.y, normal.z] {
            out.extend_from_slice(&x.to_le_bytes());
        }
        for pt in [a, b, c] {
            for x in pt {
                out.extend_from_slice(&x.to_le_bytes());
            }
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    ExportOutput { main: out, extra: Vec::new() }
}

// ---------------------------------------------------------------------------
// glTF 2.0 (single file, base64 embedded buffer + images)
// ---------------------------------------------------------------------------

struct GltfBuilder {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl GltfBuilder {
    fn new() -> Self {
        Self { bin: Vec::new(), views: Vec::new(), accessors: Vec::new() }
    }

    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        while self.bin.len() % 4 != 0 {
            self.bin.push(0);
        }
        let offset = self.bin.len();
        self.bin.extend_from_slice(bytes);
        let mut v = json!({ "buffer": 0, "byteOffset": offset, "byteLength": bytes.len() });
        if let Some(t) = target {
            v["target"] = json!(t);
        }
        self.views.push(v);
        self.views.len() - 1
    }

    fn accessor(&mut self, accessor: Value) -> usize {
        self.accessors.push(accessor);
        self.accessors.len() - 1
    }
}

fn export_gltf(project: &Project) -> ExportOutput {
    let buffers = build_export_buffers(project);
    let mut gb = GltfBuilder::new();
    let mut primitives: Vec<Value> = Vec::new();
    let mut materials: Vec<Value> = Vec::new();
    let mut images: Vec<Value> = Vec::new();
    let mut textures: Vec<Value> = Vec::new();
    // texture uuid -> glTF texture index
    let mut tex_index: Vec<(String, usize)> = Vec::new();

    for batch in &buffers.batches {
        let start = batch.first_index as usize;
        let end = (start + batch.index_count as usize).min(buffers.indices.len());
        if end <= start {
            continue;
        }
        let slice = &buffers.indices[start..end];
        let Some(min_i) = slice.iter().copied().min() else { continue };
        let Some(max_i) = slice.iter().copied().max() else { continue };
        let count = (max_i - min_i + 1) as usize;
        // POSITION
        let mut pos_bytes = Vec::with_capacity(count * 12);
        let (mut mn, mut mx) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for v in &buffers.vertices[min_i as usize..=max_i as usize] {
            for k in 0..3 {
                mn[k] = mn[k].min(v.pos[k]);
                mx[k] = mx[k].max(v.pos[k]);
                pos_bytes.extend_from_slice(&v.pos[k].to_le_bytes());
            }
        }
        let pos_view = gb.view(&pos_bytes, Some(34962));
        let pos_acc = gb.accessor(json!({
            "bufferView": pos_view, "componentType": 5126, "count": count, "type": "VEC3",
            "min": [mn[0], mn[1], mn[2]], "max": [mx[0], mx[1], mx[2]],
        }));
        // NORMAL
        let mut nrm_bytes = Vec::with_capacity(count * 12);
        for v in &buffers.vertices[min_i as usize..=max_i as usize] {
            for k in 0..3 {
                nrm_bytes.extend_from_slice(&v.normal[k].to_le_bytes());
            }
        }
        let nrm_view = gb.view(&nrm_bytes, Some(34962));
        let nrm_acc = gb.accessor(json!({
            "bufferView": nrm_view, "componentType": 5126, "count": count, "type": "VEC3",
        }));
        // TEXCOORD_0
        let mut uv_bytes = Vec::with_capacity(count * 8);
        for v in &buffers.vertices[min_i as usize..=max_i as usize] {
            for k in 0..2 {
                uv_bytes.extend_from_slice(&v.uv[k].to_le_bytes());
            }
        }
        let uv_view = gb.view(&uv_bytes, Some(34962));
        let uv_acc = gb.accessor(json!({
            "bufferView": uv_view, "componentType": 5126, "count": count, "type": "VEC2",
        }));
        // Indices (u32, local to the batch vertex range)
        let mut idx_bytes = Vec::with_capacity(slice.len() * 4);
        for i in slice {
            idx_bytes.extend_from_slice(&(i - min_i).to_le_bytes());
        }
        let idx_view = gb.view(&idx_bytes, Some(34963));
        let idx_acc = gb.accessor(json!({
            "bufferView": idx_view, "componentType": 5125, "count": slice.len(), "type": "SCALAR",
        }));

        // Material (one per texture / untextured).
        let mat_key = batch.texture.clone().unwrap_or_default();
        let mat_idx = if let Some(i) = materials.iter().position(|m| m.get("__key").and_then(|v| v.as_str()) == Some(mat_key.as_str())) {
            i
        } else {
            let (material, tex_slot) = match (&batch.texture, batch.texture.as_ref().and_then(|u| project.texture(u))) {
                (Some(uuid), Some(t)) => {
                    let ti = if let Some(i) = tex_index.iter().find(|(u, _)| u == uuid).map(|(_, i)| *i) {
                        i
                    } else {
                        let img_idx = images.len();
                        let png = texture_png(t);
                        images.push(json!({
                            "name": t.name,
                            "mimeType": "image/png",
                            "uri": format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)),
                        }));
                        textures.push(json!({ "sampler": 0, "source": img_idx, "name": t.name }));
                        tex_index.push((uuid.clone(), textures.len() - 1));
                        textures.len() - 1
                    };
                    (
                        json!({
                            "name": t.name,
                            "pbrMetallicRoughness": {
                                "baseColorTexture": { "index": ti },
                                "metallicFactor": 0.0,
                                "roughnessFactor": 1.0,
                            },
                            "alphaMode": "MASK",
                            "alphaCutoff": 0.5,
                            "doubleSided": true,
                        }),
                        Some(ti),
                    )
                }
                _ => (
                    json!({
                        "name": "untextured",
                        "pbrMetallicRoughness": {
                            "baseColorFactor": [0.8, 0.8, 0.8, 1.0],
                            "metallicFactor": 0.0,
                            "roughnessFactor": 1.0,
                        },
                        "doubleSided": true,
                    }),
                    None,
                ),
            };
            let _ = tex_slot;
            let mut material = material;
            material["__key"] = json!(mat_key);
            materials.push(material);
            materials.len() - 1
        };
        primitives.push(json!({
            "attributes": { "POSITION": pos_acc, "NORMAL": nrm_acc, "TEXCOORD_0": uv_acc },
            "indices": idx_acc,
            "material": mat_idx,
            "mode": 4,
        }));
    }
    for m in &mut materials {
        if let Some(o) = m.as_object_mut() {
            o.remove("__key");
        }
    }

    let bin_len = gb.bin.len();
    let bin_uri = format!("data:application/octet-stream;base64,{}", base64::engine::general_purpose::STANDARD.encode(&gb.bin));
    let mut root = json!({
        "asset": { "version": "2.0", "generator": "Rustbench (Blockbench-compatible glTF export)" },
        "scene": 0,
        "scenes": [ { "name": project.name, "nodes": [0] } ],
        "nodes": [ { "name": project.name, "mesh": 0 } ],
        "meshes": [ { "name": project.name, "primitives": primitives } ],
        "accessors": gb.accessors,
        "bufferViews": gb.views,
        "buffers": [ { "byteLength": bin_len, "uri": bin_uri } ],
    });
    if !materials.is_empty() {
        root["materials"] = json!(materials);
    }
    if !images.is_empty() {
        root["images"] = json!(images);
        root["textures"] = json!(textures);
        root["samplers"] = json!([{
            "magFilter": 9728, "minFilter": 9728, "wrapS": 33071, "wrapT": 33071,
        }]);
    }
    let text = serde_json::to_string(&root).unwrap_or_else(|_| "{}".to_string());
    ExportOutput { main: text.into_bytes(), extra: Vec::new() }
}

// ---------------------------------------------------------------------------
// Minecraft Java block/item JSON
// ---------------------------------------------------------------------------

fn export_java_block(project: &Project) -> ExportOutput {
    let mut elements: Vec<Value> = Vec::new();
    let mut used_textures: Vec<String> = Vec::new();
    let res_w = project.texture_width.max(1) as f32;
    let res_h = project.texture_height.max(1) as f32;
    for cube in &project.cubes {
        if !node_exported(project, &Node::Cube(cube.uuid.clone())) {
            continue;
        }
        let e = java_element(cube, project, res_w, res_h, &mut used_textures);
        if let Some(e) = e {
            elements.push(e);
        }
    }
    let mut textures = serde_json::Map::new();
    if let Some(first) = project.textures.first() {
        textures.insert("particle".into(), json!(safe_name(&first.name)));
    } else if let Some(name) = used_textures.first() {
        textures.insert("particle".into(), json!(name));
    }
    for name in &used_textures {
        textures.insert(name.clone(), json!(name));
    }
    let mut root = serde_json::Map::new();
    root.insert("credit".into(), json!("Made with Rustbench (Blockbench-compatible Java block model)"));
    root.insert("texture_size".into(), json!([project.texture_width.max(1), project.texture_height.max(1)]));
    root.insert("textures".into(), Value::Object(textures));
    root.insert("elements".into(), json!(elements));
    let text = serde_json::to_string_pretty(&Value::Object(root)).unwrap_or_else(|_| "{}".to_string());
    // Companion textures keep the model usable next to the JSON.
    let tex_files = texture_file_names(project);
    let extra: Vec<(String, Vec<u8>)> = project
        .textures
        .iter()
        .filter_map(|t| tex_files.iter().find(|(u, _)| u == &t.uuid).map(|(_, f)| (f.clone(), texture_png(t))))
        .collect();
    ExportOutput { main: text.into_bytes(), extra }
}

fn java_element(cube: &Cube, project: &Project, res_w: f32, res_h: f32, used: &mut Vec<String>) -> Option<Value> {
    let mut faces = serde_json::Map::new();
    let mut has_texture = false;
    for fi in 0..6 {
        let face = &cube.faces[fi];
        let Some(tex_uuid) = &face.texture else { continue };
        let Some(tex) = project.texture(tex_uuid) else { continue };
        let mut tag = serde_json::Map::new();
        if face.enabled {
            let uv = [
                n(face.uv[0] * 16.0 / res_w),
                n(face.uv[1] * 16.0 / res_h),
                n(face.uv[2] * 16.0 / res_w),
                n(face.uv[3] * 16.0 / res_h),
            ];
            tag.insert("uv".into(), json!(uv));
        }
        if face.rotation.rem_euclid(360) != 0 {
            tag.insert("rotation".into(), json!(face.rotation.rem_euclid(360)));
        }
        let tname = safe_name(&tex.name);
        if !used.contains(&tname) {
            used.push(tname.clone());
        }
        tag.insert("texture".into(), json!(format!("#{tname}")));
        has_texture = true;
        faces.insert(FACE_NAMES[fi].to_string(), Value::Object(tag));
    }
    if faces.is_empty() {
        return None;
    }
    let inf = cube.inflate;
    let mut e = serde_json::Map::new();
    if !cube.name.is_empty() && cube.name != "cube" {
        e.insert("name".into(), json!(cube.name));
    }
    e.insert(
        "from".into(),
        json!([n(cube.from[0] - inf), n(cube.from[1] - inf), n(cube.from[2] - inf)]),
    );
    e.insert("to".into(), json!([n(cube.to[0] + inf), n(cube.to[1] + inf), n(cube.to[2] + inf)]));
    if !cube.shade {
        e.insert("shade".into(), json!(false));
    }
    let rot = cube.rotation;
    let any_rot = rot.iter().any(|v| v.abs() > 1e-4);
    let any_pivot = cube.origin.iter().any(|v| v.abs() > 1e-4);
    if any_rot || any_pivot {
        let mut r = serde_json::Map::new();
        // Single-axis vanilla rotation: dominant axis; multi-axis or > 45 deg
        // angles additionally store the Blockbench `"rotated"` extension.
        let mut axis = 0usize;
        for k in 1..3 {
            if rot[k].abs() > rot[axis].abs() {
                axis = k;
            }
        }
        let nonzero = rot.iter().filter(|v| v.abs() > 1e-4).count();
        let angle = rot[axis];
        let needs_rotated = nonzero > 1 || angle.abs() > 45.0 + 1e-4;
        r.insert("origin".into(), v3(cube.origin));
        r.insert("axis".into(), json!(["x", "y", "z"][axis]));
        r.insert("angle".into(), n(angle));
        if needs_rotated {
            e.insert("rotated".into(), v3(rot));
        }
        e.insert("rotation".into(), Value::Object(r));
    }
    if !has_texture && cube.color != 0 {
        e.insert("color".into(), json!(cube.color));
    }
    e.insert("faces".into(), Value::Object(faces));
    Some(Value::Object(e))
}

// ---------------------------------------------------------------------------
// Bedrock geometry JSON
// ---------------------------------------------------------------------------

fn export_bedrock(project: &Project) -> ExportOutput {
    let tex_w = project.texture_width.max(1);
    let tex_h = project.texture_height.max(1);
    let mut bones: Vec<Value> = Vec::new();

    // Loose root cubes go into a synthetic `bb_main` bone like Blockbench.
    let mut root_cubes: Vec<Value> = Vec::new();
    for node in &project.root {
        if let Node::Cube(id) = node {
            if let Some(c) = project.cube(id) {
                if c.export {
                    root_cubes.push(bedrock_cube(c));
                }
            }
        }
    }
    for g in &project.groups {
        if !g.export {
            continue;
        }
        // Blockbench skips groups without export-enabled children.
        let has_export_child = g.children.iter().any(|ch| match ch {
            Node::Cube(id) => project.cube(id).map(|c| c.export).unwrap_or(false),
            Node::Group(id) => project.group(id).map(|gr| gr.export).unwrap_or(false),
        });
        if !has_export_child {
            continue;
        }
        let mut bone = serde_json::Map::new();
        bone.insert("name".into(), json!(g.name));
        if let Some(pid) = project.parent_group_of_group(&g.uuid) {
            if let Some(parent) = project.group(&pid) {
                bone.insert("parent".into(), json!(parent.name));
            }
        }
        bone.insert("pivot".into(), json!([n(-g.origin[0]), n(g.origin[1]), n(g.origin[2])]));
        if g.rotation.iter().any(|r| r.abs() > 1e-4) {
            bone.insert(
                "rotation".into(),
                json!([n(-g.rotation[0]), n(-g.rotation[1]), n(g.rotation[2])]),
            );
        }
        let cubes: Vec<Value> = g
            .children
            .iter()
            .filter_map(|ch| match ch {
                Node::Cube(id) => project.cube(id).filter(|c| c.export).map(bedrock_cube),
                Node::Group(_) => None,
            })
            .collect();
        if !cubes.is_empty() {
            bone.insert("cubes".into(), json!(cubes));
        }
        bones.push(Value::Object(bone));
    }
    if !root_cubes.is_empty() {
        bones.insert(
            0,
            json!({ "name": "bb_main", "pivot": [0, 0, 0], "cubes": root_cubes }),
        );
    }

    let identifier = format!("geometry.{}", safe_name(&project.name).to_ascii_lowercase());
    let mut geo = serde_json::Map::new();
    geo.insert(
        "description".into(),
        json!({
            "identifier": identifier,
            "texture_width": tex_w,
            "texture_height": tex_h,
        }),
    );
    geo.insert("bones".into(), json!(bones));
    let root = json!({
        "format_version": "1.12.0",
        "minecraft:geometry": [ Value::Object(geo) ],
    });
    let text = serde_json::to_string_pretty(&root).unwrap_or_else(|_| "{}".to_string());
    ExportOutput { main: text.into_bytes(), extra: Vec::new() }
}

/// Blockbench `compileCube`.
fn bedrock_cube(c: &Cube) -> Value {
    let s = c.size();
    let mut cube = serde_json::Map::new();
    cube.insert(
        "origin".into(),
        json!([n(-(c.from[0] + s[0])), n(c.from[1]), n(c.from[2])]),
    );
    cube.insert("size".into(), v3(s));
    if c.inflate.abs() > 1e-4 {
        cube.insert("inflate".into(), n(c.inflate));
    }
    if c.rotation.iter().any(|r| r.abs() > 1e-4) {
        cube.insert(
            "pivot".into(),
            json!([n(-c.origin[0]), n(c.origin[1]), n(c.origin[2])]),
        );
        cube.insert(
            "rotation".into(),
            json!([n(-c.rotation[0]), n(-c.rotation[1]), n(c.rotation[2])]),
        );
    }
    if c.box_uv {
        cube.insert("uv".into(), json!([n(c.uv_offset[0]), n(c.uv_offset[1])]));
        if c.mirror_uv {
            cube.insert("mirror".into(), json!(true));
        }
    } else {
        let mut uv = serde_json::Map::new();
        for fi in 0..6 {
            let f = &c.faces[fi];
            if f.texture.is_none() {
                continue;
            }
            let mut w = f.uv[2] - f.uv[0];
            let mut h = f.uv[3] - f.uv[1];
            let mut u0 = f.uv[0];
            let mut v0 = f.uv[1];
            // Blockbench flips the up/down face UV origin (Bedrock quirk).
            if fi == FACE_U || fi == FACE_D {
                u0 += w;
                v0 += h;
                w = -w;
                h = -h;
            }
            let mut face = serde_json::Map::new();
            face.insert("uv".into(), json!([n(u0), n(v0)]));
            face.insert("uv_size".into(), json!([n(w), n(h)]));
            let rot = f.rotation.rem_euclid(360);
            if rot != 0 {
                face.insert("uv_rotation".into(), json!(rot));
            }
            uv.insert(FACE_NAMES[fi].to_string(), Value::Object(face));
        }
        cube.insert("uv".into(), Value::Object(uv));
    }
    Value::Object(cube)
}

// ---------------------------------------------------------------------------
// PNG texture export
// ---------------------------------------------------------------------------

/// Exports a single texture as PNG (the selected one when `which` is `Some`).
pub fn export_image(project: &Project, which: Option<usize>) -> Result<(String, ExportOutput), String> {
    let idx = which.or(if project.textures.is_empty() { None } else { Some(0) }).ok_or_else(|| "project has no textures".to_string())?;
    let t = project.textures.get(idx).ok_or_else(|| "texture index out of range".to_string())?;
    let name = format!("{}.png", safe_name(&t.name));
    Ok((name, ExportOutput { main: texture_png(t), extra: Vec::new() }))
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Compiles an export in memory. `stem` is the output file stem (without
/// extension) used for companion file names such as `<stem>.mtl`.
pub fn export_format(project: &Project, fmt: ExportFormat, stem: &str, image_index: Option<usize>) -> Result<(String, ExportOutput), String> {
    match fmt {
        ExportFormat::Obj => Ok((format!("{stem}.obj"), export_obj(project, stem))),
        ExportFormat::Stl => Ok((format!("{stem}.stl"), export_stl(project))),
        ExportFormat::Gltf => Ok((format!("{stem}.gltf"), export_gltf(project))),
        ExportFormat::JavaBlock => Ok((format!("{stem}.json"), export_java_block(project))),
        ExportFormat::Bedrock => Ok((format!("{stem}.geo.json"), export_bedrock(project))),
        ExportFormat::Image => {
            let (name, out) = export_image(project, image_index)?;
            Ok((name, out))
        }
    }
}

/// Writes an export to `path` plus companion files in the same directory.
pub fn write_export(project: &Project, fmt: ExportFormat, path: &Path, image_index: Option<usize>) -> Result<(), IoError> {
    let stem = base_stem(path);
    let (_, out) = export_format(project, fmt, &stem, image_index).map_err(IoError::Format)?;
    std::fs::write(path, &out.main)?;
    if let Some(dir) = path.parent() {
        for (name, bytes) in &out.extra {
            std::fs::write(dir.join(name), bytes)?;
        }
    }
    Ok(())
}
