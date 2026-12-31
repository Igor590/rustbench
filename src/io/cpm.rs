//! Customizable Player Models project (`.cpmproject`) codec.
//!
//! Import follows `BlockbenchImport.java` from the CPM Blockbench plugin and
//! export follows `BlockbenchExport.java`, so projects round-trip the same way
//! they do in Blockbench + CPM plugin.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};

use anyhow::{Context, Result, anyhow};
use serde_json::{Map, Value, json};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::io::LoadedProject;
use crate::model::parts;
use crate::model::{
    Cube, FACE_D, FACE_E, FACE_NAMES, FACE_N, FACE_S, FACE_U, FACE_W, Format, Group, Node, Project, Texture,
    new_store_id, new_uuid, round_dec, Face,
};

const SHEETS: [(&str, u32, u32); 6] = [
    ("skin", 64, 64),
    ("list_icon", 8, 8),
    ("cape", 64, 32),
    ("elytra", 64, 32),
    ("armor1", 64, 32),
    ("armor2", 64, 32),
];

fn jf(v: &Value, k: &str, d: f32) -> f32 {
    v.get(k).and_then(|x| x.as_f64()).map(|x| x as f32).unwrap_or(d)
}
fn ji(v: &Value, k: &str, d: i64) -> i64 {
    v.get(k)
        .and_then(|x| {
            x.as_i64().or_else(|| x.as_f64().map(|f| f.round() as i64)).or_else(|| x.as_str().and_then(|s| s.parse().ok()))
        })
        .unwrap_or(d)
}
fn jb(v: &Value, k: &str, d: bool) -> bool {
    v.get(k).and_then(|x| x.as_bool()).unwrap_or(d)
}
fn jvec3(v: Option<&Value>) -> [f32; 3] {
    match v {
        Some(o) => [jf(o, "x", 0.0), jf(o, "y", 0.0), jf(o, "z", 0.0)],
        None => [0.0; 3],
    }
}
fn jvec3_default(v: Option<&Value>, d: [f32; 3]) -> [f32; 3] {
    match v {
        Some(o) => [jf(o, "x", d[0]), jf(o, "y", d[1]), jf(o, "z", d[2])],
        None => d,
    }
}
fn jvec2(v: Option<&Value>) -> Option<[u32; 2]> {
    let o = v?;
    let x = o.get("x").and_then(|x| x.as_f64())?;
    let y = o.get("y").and_then(|y| y.as_f64())?;
    Some([x.max(1.0) as u32, y.max(1.0) as u32])
}
fn vec3_json(v: [f32; 3]) -> Value {
    json!({"x": v[0], "y": v[1], "z": v[2]})
}
fn parse_hex_color(v: &Value) -> i32 {
    match v {
        Value::String(s) => u32::from_str_radix(s.trim(), 16).map(|n| (n & 0xFFFFFF) as i32).unwrap_or(0),
        Value::Number(n) => (n.as_u64().unwrap_or(0) & 0xFFFFFF) as i32,
        _ => 0,
    }
}
fn sheet_for_root(name: &str) -> &'static str {
    let n = name.to_ascii_lowercase();
    match n.as_str() {
        "cape" => "cape",
        "elytra_left" | "elytra_right" => "elytra",
        "armor_left_leg" | "armor_right_leg" | "armor_leggings_body" => "armor2",
        a if a.starts_with("armor_") => "armor1",
        _ => "skin",
    }
}

// ---------------------------------------------------------------------------
// Import
// ---------------------------------------------------------------------------

struct ImportCtx<'a> {
    project: Project,
    warnings: Vec<String>,
    group_names: std::collections::HashMap<String, u32>,
    used_group_names: std::collections::HashSet<String>,
    pending_copy: Vec<(String, i64, Map<String, Value>)>,
    sheet_of_root: &'a str,
    sheet_tex: Option<String>,
}

fn unique_group_name(ctx: &mut ImportCtx, name: &str) -> String {
    if ctx.used_group_names.insert(name.to_string()) {
        return name.to_string();
    }
    // Suffix candidates must also avoid literal names that already exist
    // (`pupila`, `pupila` -> `pupila1`, then a literal `pupila1` must not
    // collide), otherwise the exported project has duplicate names and a
    // re-import is not idempotent.
    let mut n = *ctx.group_names.get(name).unwrap_or(&1);
    loop {
        let candidate = format!("{name}{n}");
        n += 1;
        if ctx.used_group_names.insert(candidate.clone()) {
            ctx.group_names.insert(name.to_string(), n);
            return candidate;
        }
    }
}

/// Decodes text that mixes valid UTF-8 sequences with stray legacy
/// single-byte characters (CPM for Windows writes player-made names with the
/// platform charset, e.g. a lone `0xE7` for `c`-cedilla inside a `.json`).
fn decode_mixed_utf8_latin1(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len());
    let mut rest = data;
    loop {
        match std::str::from_utf8(rest) {
            Ok(s) => {
                out.push_str(s);
                break;
            }
            Err(e) => {
                let good = e.valid_up_to();
                if let Ok(s) = std::str::from_utf8(&rest[..good]) {
                    out.push_str(s);
                }
                let bad = e.error_len().unwrap_or(rest.len() - good);
                for &b in &rest[good..good + bad] {
                    out.push(b as char);
                }
                rest = &rest[good + bad..];
            }
        }
    }
    out
}

/// Parses a JSON file written by CPM, retrying after a lenient charset decode
/// when the bytes are not valid UTF-8.
fn parse_json_lenient(data: &[u8]) -> Result<Value, serde_json::Error> {
    match serde_json::from_slice::<Value>(data) {
        Ok(v) => Ok(v),
        Err(first) => serde_json::from_str(&decode_mixed_utf8_latin1(data)).map_err(|_| first),
    }
}

/// Imports a `.cpmproject` (zip archive). Mirrors `BlockbenchImport`.
pub fn import_cpmproject(bytes: &[u8], name_hint: &str) -> Result<LoadedProject> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).context("not a valid CPM project archive")?;
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for i in 0..archive.len() {
        let mut f = archive.by_index(i)?;
        if f.is_dir() {
            continue;
        }
        let name = f.name()?.trim_start_matches('/').to_string();
        let mut buf = Vec::with_capacity(f.size() as usize);
        f.read_to_end(&mut buf)?;
        files.insert(name, buf);
    }
    let config_bytes = files.get("config.json").ok_or_else(|| anyhow!("missing config.json in CPM project"))?;
    let cfg: Value = serde_json::from_slice(config_bytes).context("config.json is not valid JSON")?;

    let mut warnings: Vec<String> = Vec::new();
    let skin_size = jvec2(cfg.get("skinSize")).unwrap_or([64, 64]);

    let mut project = Project {
        name: name_hint.to_string(),
        format: Format::Cpm,
        texture_width: skin_size[0],
        texture_height: skin_size[1],
        box_uv: true,
        ..Default::default()
    };
    project.cpm.skin_type = cfg.get("skinType").and_then(|v| v.as_str()).unwrap_or("default").to_ascii_lowercase();
    project.cpm.hide_head_if_skull = jb(&cfg, "hideHeadIfSkull", true);
    project.cpm.remove_bed_offset = jb(&cfg, "removeBedOffset", false);
    project.cpm.invis_glow = jb(&cfg, "enableInvisGlow", false);
    project.cpm.remove_armor_offset = jb(&cfg, "removeArmorOffset", true);
    project.cpm.scaling = cfg.get("scaling").cloned();
    project.cpm.scaling_ex = cfg.get("scalingEx").cloned();
    project.cpm.first_person_hand = cfg.get("firstPersonHand").cloned();
    project.cpm.textures_section = cfg.get("textures").cloned();
    if let Some(d) = files.get("description.json") {
        if let Ok(v) = parse_json_lenient(d) {
            project.cpm.description = Some(v);
        }
    }
    if let Some(d) = files.get("anim_enc.json") {
        if let Ok(v) = parse_json_lenient(d) {
            project.cpm.anim_enc = Some(v);
        }
    }
    // Unknown top-level config keys survive a round trip.
    const KNOWN_KEYS: [&str; 13] = [
        "version", "elements", "skinType", "scaling", "hideHeadIfSkull", "removeArmorOffset", "scalingEx",
        "firstPersonHand", "removeBedOffset", "enableInvisGlow", "textures", "skinSize", "desc",
    ];
    if let Some(obj) = cfg.as_object() {
        for (k, v) in obj {
            if !KNOWN_KEYS.contains(&k.as_str()) && !k.ends_with("Size") && !k.ends_with("Tex") {
                project.cpm.config_extra.insert(k.clone(), v.clone());
            }
        }
    }

    // ---- textures ---------------------------------------------------------
    let mut extra_files: Vec<(String, Vec<u8>)> = Vec::new();
    for (sheet, dw, dh) in SHEETS {
        let png_name = format!("{sheet}.png");
        let uv = jvec2(cfg.get(&format!("{sheet}Size"))).unwrap_or_else(|| {
            if sheet == "skin" { [skin_size[0], skin_size[1]] } else { [dw, dh] }
        });
        if let Some(png) = files.get(&png_name) {
            match Texture::from_png(sheet, sheet, png.clone()) {
                Ok(mut t) => {
                    t.uv_width = uv[0];
                    t.uv_height = uv[1];
                    project.textures.push(t);
                }
                Err(e) => warnings.push(format!("Failed to decode {png_name}: {e}")),
            }
        } else if sheet == "skin" {
            let mut t = Texture::blank(sheet, sheet, uv[0], uv[1]);
            t.uv_width = uv[0];
            t.uv_height = uv[1];
            project.textures.push(t);
        }
    }

    // ---- files: animations & extras ---------------------------------------
    for (name, data) in &files {
        if let Some(rest) = name.strip_prefix("animations/") {
            if rest.ends_with(".json") {
                match parse_json_lenient(data) {
                    Ok(v) => project.cpm.animations.push((rest.to_string(), v)),
                    Err(e) => warnings.push(format!("Failed to parse animation {rest}: {e}")),
                }
                continue;
            }
        }
        let known = matches!(name.as_str(), "config.json" | "description.json" | "anim_enc.json")
            || SHEETS.iter().any(|(s, _, _)| *name == format!("{s}.png"));
        if !known {
            extra_files.push((name.clone(), data.clone()));
        }
    }
    project.cpm.extra_files = extra_files;

    // ---- elements ---------------------------------------------------------
    #[derive(Clone)]
    struct RawRoot {
        id: String,
        dup: bool,
        pos: [f32; 3],
        rot: [f32; 3],
        show: bool,
        show_in_editor: bool,
        disabled_va: bool,
        store_id: i64,
        name_color: i64,
        lock: bool,
        children: Value,
    }
    let mut raws: Vec<RawRoot> = Vec::new();
    if let Some(arr) = cfg.get("elements").and_then(|v| v.as_array()) {
        for e in arr {
            let id = e.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if id.is_empty() {
                continue;
            }
            raws.push(RawRoot {
                id,
                dup: jb(e, "dup", false),
                pos: jvec3(e.get("pos")),
                rot: jvec3(e.get("rotation")),
                show: jb(e, "show", true),
                show_in_editor: jb(e, "showInEditor", true),
                disabled_va: jb(e, "disableVanillaAnim", false),
                store_id: ji(e, "storeID", 0),
                name_color: ji(e, "nameColor", 0),
                lock: jb(e, "locked", false),
                children: e.get("children").cloned().unwrap_or(Value::Null),
            });
        }
    }
    // First non-duplicated occurrence of each id, used for copyFrom lookups.
    let base_raw: std::collections::HashMap<String, RawRoot> =
        raws.iter().filter(|r| !r.dup).map(|r| (r.id.to_ascii_lowercase(), r.clone())).collect();

    let slim = project.cpm.skin_type == "slim";
    let mut ctx = ImportCtx {
        project,
        warnings,
        group_names: Default::default(),
        used_group_names: Default::default(),
        pending_copy: Vec::new(),
        sheet_of_root: "skin",
        sheet_tex: None,
    };

    for raw in &raws {
        let part = parts::lookup_root(&raw.id, slim);
        let pv = part.unwrap_or(parts::PartDef {
            name: "",
            store_id: 0,
            pos: [0.0; 3],
            offset: [0.0; 3],
            size: [0.0; 3],
            uv: [0.0; 2],
            mcscale: 0.0,
            mirror: false,
            rotation: [0.0; 3],
            copy_from: None,
            is_custom_root: false,
        });
        let mut pos = [pv.pos[0] + raw.pos[0], pv.pos[1] + raw.pos[1], pv.pos[2] + raw.pos[2]];
        let mut rot = raw.rot;
        if let Some(copy_name) = pv.copy_from {
            if let Some(c) = base_raw.get(&copy_name.to_ascii_lowercase()) {
                pos = [pos[0] + c.pos[0], pos[1] + c.pos[1], pos[2] + c.pos[2]];
                rot = [rot[0] + c.rot[0], rot[1] + c.rot[1], rot[2] + c.rot[2]];
            }
        } else if pv.is_custom_root {
            rot = [rot[0] + pv.rotation[0], rot[1] + pv.rotation[1], rot[2] + pv.rotation[2]];
        }
        if part.is_none() {
            ctx.warnings.push(format!("Unknown root part '{}' imported as a plain group", raw.id));
        }
        let sheet = sheet_for_root(&raw.id);
        ctx.sheet_of_root = sheet;
        ctx.sheet_tex = ctx.project.textures.iter().find(|t| t.name == sheet).map(|t| t.uuid.clone());

        let gname = if part.is_some() {
            if raw.dup { format!("{}_dup", raw.id.to_ascii_lowercase()) } else { raw.id.to_ascii_lowercase() }
        } else {
            raw.id.clone()
        };
        let gid = new_uuid();
        let mut g = Group::new(gid.clone(), gname, [-pos[0], 24.0 - pos[1], pos[2]]);
        g.rotation = [-rot[0], -rot[1], rot[2]];
        g.visibility = raw.show_in_editor;
        g.hidden = !raw.show;
        g.disable_vanilla_anim = raw.disabled_va;
        g.store_id = if raw.dup || pv.is_custom_root { raw.store_id } else { pv.store_id };
        g.duplicated = raw.dup;
        let _ = raw.name_color;
        let _ = raw.lock;
        let root_origin = g.origin;
        ctx.project.groups.push(g);
        ctx.project.root.push(Node::Group(gid.clone()));
        import_children(&mut ctx, &raw.children, root_origin, &gid, 0);
    }

    // Resolve copy-transform effects (storeID -> uuid).
    let pending = std::mem::take(&mut ctx.pending_copy);
    for (group_uuid, target_store, mut map) in pending {
        let target_uuid = ctx
            .project
            .groups
            .iter()
            .find(|g| g.store_id == target_store && g.uuid != group_uuid)
            .map(|g| g.uuid.clone());
        if let Some(t) = target_uuid {
            map.remove("storeID");
            map.insert("uuid".into(), Value::String(t));
            if let Some(g) = ctx.project.group_mut(&group_uuid) {
                g.copy_transform = Some(Value::Object(map).to_string());
            }
        }
    }

    Ok(LoadedProject { project: ctx.project, warnings: ctx.warnings })
}

fn import_children(ctx: &mut ImportCtx, children: &Value, parent_origin: [f32; 3], parent_group: &str, depth: usize) {
    let Some(arr) = children.as_array() else { return };
    for node in arr {
        let raw_name = node.get("name").and_then(|v| v.as_str()).unwrap_or("cube").to_string();
        let name = unique_group_name(ctx, &raw_name);
        let pos = jvec3(node.get("pos"));
        let rot = jvec3(node.get("rotation"));
        let origin = [parent_origin[0] - pos[0], parent_origin[1] - pos[1], parent_origin[2] + pos[2]];

        let gid = new_uuid();
        let mut g = Group::new(gid.clone(), name.clone(), origin);
        g.rotation = [-rot[0], -rot[1], rot[2]];
        g.visibility = jb(node, "show", true);
        g.hidden = jb(node, "hidden", false);
        g.store_id = ji(node, "storeID", 0);
        g.item_renderer = node.get("itemRenderer").and_then(|v| v.as_str()).map(|s| s.to_ascii_lowercase());
        if let Some(ct) = node.get("copyTransform").and_then(|v| v.as_object()) {
            let target = ct.get("storeID").and_then(|v| v.as_i64()).unwrap_or(-1);
            ctx.pending_copy.push((gid.clone(), target, ct.clone()));
        }
        ctx.project.groups.push(g);
        if let Some(pg) = ctx.project.group_mut(parent_group) {
            pg.children.push(Node::Group(gid.clone()));
        }

        // ---- cube ----------------------------------------------------------
        let size_raw = jvec3(node.get("size"));
        let mesh_scale = jvec3_default(node.get("scale"), [1.0, 1.0, 1.0]);
        let size = [size_raw[0] * mesh_scale[0], size_raw[1] * mesh_scale[1], size_raw[2] * mesh_scale[2]];
        let offset = jvec3(node.get("offset"));
        let from = [
            origin[0] - offset[0] - size[0],
            origin[1] - offset[1] - size[1],
            origin[2] + offset[2],
        ];
        let to = [from[0] + size[0], from[1] + size[1], from[2] + size[2]];
        let cid = new_uuid();
        let mut cube = Cube::new(cid.clone(), name, from, to);
        cube.origin = origin;
        cube.inflate = jf(node, "mcScale", 0.0);
        cube.mirror_uv = jb(node, "mirror", false);
        cube.uv_offset = [ji(node, "u", 0) as f32, ji(node, "v", 0) as f32];
        cube.visibility = jb(node, "show", true);
        cube.glow = jb(node, "glow", false);
        cube.extrude = jb(node, "extrude", false);
        cube.store_id = ji(node, "storeID", 0);
        let has_tex = jb(node, "texture", true);
        cube.cpm_has_texture = has_tex;
        let recolor_flag = jb(node, "recolor", false);
        let rgb = node.get("color").map(parse_hex_color).unwrap_or(0);
        cube.recolor = if !has_tex || recolor_flag { Some(rgb) } else { None };
        let ts = jf(node, "textureSize", 1.0);
        cube.cpm_texture_size = ts;
        let single_tex = jb(node, "singleTex", false);
        for f in &mut cube.faces {
            f.texture = if has_tex { ctx.sheet_tex.clone() } else { None };
            f.enabled = true;
        }
        import_cube_uv(&mut cube, node, size, mesh_scale, ts, single_tex, has_tex);
        let cube_uuid = cube.uuid.clone();
        ctx.project.cubes.push(cube);
        if let Some(pg) = ctx.project.group_mut(&gid) {
            pg.children.push(Node::Cube(cube_uuid));
        }

        if depth < 64 {
            import_children(ctx, node.get("children").unwrap_or(&Value::Null), origin, &gid, depth + 1);
        }
    }
}

fn cpm_ceil(v: f32) -> f32 {
    (v - 0.01).ceil()
}
fn cpm_floor(v: f32) -> f32 {
    (v + 0.01).floor()
}
fn rot_from_str(s: &str) -> i32 {
    match s.trim() {
        "90" => 90,
        "180" => 180,
        "270" => 270,
        _ => 0,
    }
}

#[allow(clippy::too_many_arguments)]
fn import_cube_uv(cube: &mut Cube, node: &Value, size: [f32; 3], mesh_scale: [f32; 3], ts: f32, single_tex: bool, has_tex: bool) {
    if !has_tex {
        cube.box_uv = true;
        return;
    }
    let force_pf = size[0] < 1.0 || size[1] < 1.0 || size[2] < 1.0;
    let scale_nonunit = (mesh_scale[0] - 1.0).abs() > 1e-6
        || (mesh_scale[1] - 1.0).abs() > 1e-6
        || (mesh_scale[2] - 1.0).abs() > 1e-6;
    let face_uv = node.get("faceUV").and_then(|v| v.as_object());
    let has_face_uv = face_uv.is_some();
    if has_face_uv || force_pf || ts > 1.0 + 1e-6 || single_tex || cube.extrude || scale_nonunit {
        cube.box_uv = false;
        cube.autouv = 0;
        if let Some(fuv) = face_uv {
            for f in &mut cube.faces {
                f.uv = [0.0, 0.0, 0.0, 0.0];
                f.rotation = 0;
            }
            for (idx, fname) in FACE_NAMES.iter().enumerate() {
                if let Some(fm) = fuv.get(*fname) {
                    let uv = [
                        jf(fm, "sx", 0.0),
                        jf(fm, "sy", 0.0),
                        jf(fm, "ex", 0.0),
                        jf(fm, "ey", 0.0),
                    ];
                    let mut r = rot_from_str(fm.get("rot").and_then(|v| v.as_str()).unwrap_or("0"));
                    if idx == FACE_U || idx == FACE_D {
                        r = (r + 180) % 360;
                    }
                    cube.faces[idx].uv = uv;
                    cube.faces[idx].rotation = r;
                }
            }
        } else if single_tex || cube.extrude {
            let [sx, sy, sz] = size;
            let u = cube.uv_offset[0];
            let v = cube.uv_offset[1];
            if (cube.inflate == 0.0 || cube.extrude) && (sx == 0.0 || sy == 0.0 || sz == 0.0) {
                let tex_u = u * ts;
                let tex_v = v * ts;
                for f in &mut cube.faces {
                    f.uv = [0.0, 0.0, 0.0, 0.0];
                    f.rotation = 0;
                }
                if sx == 0.0 {
                    let tu = tex_u + cpm_ceil(sz * ts);
                    let tv = tex_v + cpm_ceil(sy * ts);
                    cube.faces[FACE_W].uv = [tex_u, tex_v, tu, tv];
                    cube.faces[FACE_E].uv = [tu, tex_v, tex_u, tv];
                } else if sy == 0.0 {
                    let tu = tex_u + cpm_ceil(sx * ts);
                    let tv = tex_v + cpm_ceil(sz * ts);
                    cube.faces[FACE_U].uv = [tu, tex_v, tex_u, tv];
                    cube.faces[FACE_D].uv = [tex_u, tex_v, tu, tv];
                } else if sz == 0.0 {
                    let tu = tex_u + cpm_ceil(sx * ts);
                    let tv = tex_v + cpm_ceil(sy * ts);
                    cube.faces[FACE_N].uv = [tex_u, tex_v, tu, tv];
                    cube.faces[FACE_S].uv = [tu, tex_v, tex_u, tv];
                }
            } else {
                let size_max = size[0].max(size[1]).max(size[2]);
                for f in &mut cube.faces {
                    f.uv = [u * ts, v * ts, (u + size_max) * ts, (v + size_max) * ts];
                    f.rotation = 0;
                }
            }
            if cube.mirror_uv {
                for f in &mut cube.faces {
                    let t = f.uv[0];
                    f.uv[0] = f.uv[2];
                    f.uv[2] = t;
                }
                let e = cube.faces[FACE_E].uv;
                cube.faces[FACE_E].uv = cube.faces[FACE_W].uv;
                cube.faces[FACE_W].uv = e;
            }
        } else {
            box_to_pf_uv(cube, ts, mesh_scale);
        }
    } else {
        cube.box_uv = true;
    }
}

/// Port of `BlockbenchImport.boxToPFUV`.
fn box_to_pf_uv(cube: &mut Cube, tex_sc: f32, mesh_scale: [f32; 3]) {
    let raw = cube.size();
    let mut d = [raw[0] * tex_sc, raw[1] * tex_sc, raw[2] * tex_sc];
    for i in 0..3 {
        if mesh_scale[i] != 0.0 {
            d[i] /= mesh_scale[i];
        }
    }
    let dx = cpm_ceil(d[0]);
    let dy = cpm_ceil(d[1]);
    let dz = cpm_ceil(d[2]);
    let u = cpm_floor(cube.uv_offset[0] * tex_sc);
    let v = cpm_floor(cube.uv_offset[1] * tex_sc);
    let (f4, f5, f6, f7, f8, f9) = (u, u + dz, u + dz + dx, u + dz + dx + dx, u + dz + dx + dz, u + dz + dx + dz + dx);
    let (f10, f11, f12) = (v, v + dz, v + dz + dy);
    cube.faces[FACE_U].uv = [f6, f11, f5, f10];
    cube.faces[FACE_D].uv = [f7, f10, f6, f11];
    cube.faces[FACE_E].uv = [f4, f11, f5, f12];
    cube.faces[FACE_N].uv = [f5, f11, f6, f12];
    cube.faces[FACE_W].uv = [f6, f11, f8, f12];
    cube.faces[FACE_S].uv = [f8, f11, f9, f12];
    for f in &mut cube.faces {
        f.rotation = 0;
    }
    if cube.mirror_uv {
        for f in &mut cube.faces {
            let t = f.uv[0];
            f.uv[0] = f.uv[2];
            f.uv[2] = t;
        }
        let e = cube.faces[FACE_E].uv;
        cube.faces[FACE_E].uv = cube.faces[FACE_W].uv;
        cube.faces[FACE_W].uv = e;
    }
    cube.autouv = 0;
}

// ---------------------------------------------------------------------------
// Export
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct RootExport {
    base: String,
    dup: bool,
    custom: bool,
    pos: [f32; 3],
    rot: [f32; 3],
    store_id: i64,
}

struct ExportCtx<'a> {
    project: &'a Project,
    warnings: Vec<String>,
    roots: std::collections::HashMap<String, RootExport>,
    store_by_uuid: std::collections::HashMap<String, i64>,
}

impl<'a> ExportCtx<'a> {
    fn sheet_tex(&self, sheet: &str) -> Option<&'a Texture> {
        if self.project.textures.len() == 1 {
            return self.project.textures.first();
        }
        self.project.texture_by_name(sheet)
    }
}

fn is_int_size(v: f32) -> bool {
    (v - v.floor()).abs() <= 0.01
}

fn cpm_round(v: f32) -> i64 {
    v.round() as i64
}

fn int_to_rot(r: i32) -> &'static str {
    match r.rem_euclid(360) {
        0 => "0",
        90 => "90",
        180 => "180",
        270 => "270",
        _ => "0",
    }
}

fn color_hex(rgb: i32) -> String {
    format!("{:x}", rgb & 0xFFFFFF)
}

/// Builds the CPM child element for a Blockbench cube (with the cube's own
/// rotation ignored — rotated cubes are wrapped by the caller).
fn cube_to_cpm(cube: &Cube, parent_origin: [f32; 3], ctx: &mut ExportCtx) -> Value {
    let raw_size = cube.size();
    let raw_offset = [
        parent_origin[0] - cube.to[0],
        -cube.from[1] - raw_size[1] + parent_origin[1],
        cube.from[2] - parent_origin[2],
    ];
    let size = [round_dec(raw_size[0], 1), round_dec(raw_size[1], 1), round_dec(raw_size[2], 1)];
    let offset = [round_dec(raw_offset[0], 2), round_dec(raw_offset[1], 2), round_dec(raw_offset[2], 2)];

    let mut map = Map::new();
    map.insert("name".into(), Value::String(cube.name.clone()));
    map.insert("show".into(), Value::Bool(cube.visibility));
    let is_color_cube = cube.is_color_cube() && cube.recolor.is_some();
    map.insert("texture".into(), Value::Bool(!is_color_cube));
    map.insert("singleTex".into(), Value::Bool(false));
    map.insert("offset".into(), vec3_json(offset));
    map.insert("pos".into(), vec3_json([0.0, 0.0, 0.0]));
    map.insert("rotation".into(), vec3_json([0.0, 0.0, 0.0]));
    map.insert("size".into(), vec3_json(size));
    map.insert("rscale".into(), json!({"x": 1.0, "y": 1.0, "z": 1.0}));
    map.insert("scale".into(), json!({"x": 1.0, "y": 1.0, "z": 1.0}));
    map.insert("color".into(), Value::String(color_hex(cube.recolor.unwrap_or(0))));
    map.insert("mirror".into(), Value::Bool(false));
    map.insert("mcScale".into(), json!(round_dec(cube.inflate, 2)));
    map.insert("glow".into(), Value::Bool(cube.glow));
    map.insert("recolor".into(), Value::Bool(cube.recolor.is_some()));
    map.insert("hidden".into(), Value::Bool(false));
    map.insert("extrude".into(), Value::Bool(cube.extrude));
    map.insert("locked".into(), Value::Bool(false));
    map.insert("nameColor".into(), json!(0));
    map.insert("storeID".into(), json!(cube.store_id));
    map.insert("u".into(), json!(0));
    map.insert("v".into(), json!(0));
    map.insert("textureSize".into(), json!(1));

    // UV conversion
    let box_ok = cube.box_uv && is_int_size(raw_size[0]) && is_int_size(raw_size[1]) && is_int_size(raw_size[2]);
    if box_ok {
        map.insert("u".into(), json!(cpm_round(cube.uv_offset[0])));
        map.insert("v".into(), json!(cpm_round(cube.uv_offset[1])));
        map.insert("textureSize".into(), json!(1));
        map.insert("mirror".into(), Value::Bool(cube.mirror_uv));
    } else {
        let uvs = cube.effective_uvs();
        let mut fam = Map::new();
        for (idx, fname) in FACE_NAMES.iter().enumerate() {
            let uv = uvs[idx];
            // The CPM plugin treats a face as empty only when all four UV
            // values are zero (`FaceUV.isEmpty`); degenerate rects are kept.
            if uv.iter().all(|v| v.abs() < 1e-4) {
                continue;
            }
            let mut r = cube.faces[idx].rotation.rem_euclid(360);
            if idx == FACE_U || idx == FACE_D {
                r = (r + 180) % 360;
            }
            fam.insert(
                (*fname).into(),
                json!({
                    "sx": cpm_round(uv[0]),
                    "sy": cpm_round(uv[1]),
                    "ex": cpm_round(uv[2]),
                    "ey": cpm_round(uv[3]),
                    "rot": int_to_rot(r),
                    "autoUV": cube.autouv != 0,
                }),
            );
        }
        map.insert("faceUV".into(), Value::Object(fam));
        if cube.cpm_texture_size > 0.0 {
            map.insert("textureSize".into(), json!(round_dec(cube.cpm_texture_size, 2)));
        }
    }

    // Verify that the cube's faces point at the texture sheet of this root.
    let root_sheet = {
        // Determine which sheet the faces use via the first textured face, if any.
        cube.faces
            .iter()
            .find_map(|f| f.texture.as_deref())
            .and_then(|tuid| ctx.project.texture(tuid))
            .map(|t| t.name.to_ascii_lowercase())
    };
    if let Some(sheet) = &root_sheet {
        if !cube.faces.iter().filter(|f| f.enabled).all(|f| f.texture.is_none()) {
            // Faces without a texture on a textured cube are exported anyway.
            if ctx.sheet_tex(sheet).is_none() && !ctx.project.textures.is_empty() {
                ctx.warnings.push(format!(
                    "Cube '{}' uses texture sheet '{}' which is not exported to CPM",
                    cube.name, sheet
                ));
            }
        }
    }

    // Extrude effect data overrides UV.
    if cube.extrude {
        if let Some((u, v, ts)) = cube.extrude_data {
            map.insert("extrude".into(), Value::Bool(true));
            map.insert("u".into(), json!(u));
            map.insert("v".into(), json!(v));
            map.insert("textureSize".into(), json!(ts));
            map.remove("faceUV");
        }
    }

    Value::Object(map)
}

fn group_props_into(map: &mut Map<String, Value>, props: &Group, ctx: &ExportCtx) {
    map.insert("hidden".into(), Value::Bool(props.hidden));
    map.insert("disableVanillaAnim".into(), Value::Bool(props.disable_vanilla_anim));
    if let Some(item) = &props.item_renderer {
        map.insert("itemRenderer".into(), Value::String(item.clone()));
    }
    if let Some(ct) = &props.copy_transform {
        if let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(ct) {
            let mut out = obj.clone();
            let target_uuid = out.remove("uuid").and_then(|v| v.as_str().map(|s| s.to_string()));
            if let Some(tu) = target_uuid {
                if let Some(store) = ctx.store_by_uuid.get(&tu) {
                    out.insert("storeID".into(), json!(store));
                    map.insert("copyTransform".into(), Value::Object(out));
                }
            }
        }
    }
}

/// Builds the CPM elements for the children of a container (group, rotation
/// subgroup, or root part). `rot_cpm` is the CPM-convention rotation
/// `(-x, -y, z)` of the container.
fn build_nodes(
    ctx: &mut ExportCtx,
    nodes: &[Node],
    origin: [f32; 3],
    is_rotation_subgroup: bool,
) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    // Rotation subgroups are keyed by rotation + origin, like the plugin.
    let mut rot_buckets: Vec<([f32; 3], [f32; 3], Vec<String>)> = Vec::new();
    for n in nodes {
        match n {
            Node::Cube(id) => {
                let Some(cube) = ctx.project.cube(id) else { continue };
                if !cube.export {
                    continue;
                }
                let rotated = !is_rotation_subgroup
                    && (cube.rotation[0].abs() > 1e-4 || cube.rotation[1].abs() > 1e-4 || cube.rotation[2].abs() > 1e-4);
                if rotated {
                    let pos = rot_buckets.iter().position(|(r, o, _)| {
                        let same_rot = (r[0] - cube.rotation[0]).abs() < 1e-4
                            && (r[1] - cube.rotation[1]).abs() < 1e-4
                            && (r[2] - cube.rotation[2]).abs() < 1e-4;
                        let has_unit = cube.rotation.iter().any(|v| (v.abs() - 1.0).abs() < 1e-4);
                        if !same_rot {
                            return false;
                        }
                        if has_unit {
                            (o[0] - cube.origin[0]).abs() < 1e-4 && (o[1] - cube.origin[1]).abs() < 1e-4 && (o[2] - cube.origin[2]).abs() < 1e-4
                        } else {
                            (cube.rotation[0] == 0.0 || (o[0] - cube.origin[0]).abs() < 1e-4)
                                && (cube.rotation[1] == 0.0 || (o[1] - cube.origin[1]).abs() < 1e-4)
                                && (cube.rotation[2] == 0.0 || (o[2] - cube.origin[2]).abs() < 1e-4)
                        }
                    });
                    if let Some(i) = pos {
                        rot_buckets[i].2.push(cube.uuid.clone());
                    } else {
                        rot_buckets.push((cube.rotation, cube.origin, vec![cube.uuid.clone()]));
                    }
                } else {
                    out.push(cube_to_cpm(cube, origin, ctx));
                }
            }
            Node::Group(id) => {
                let Some(g) = ctx.project.group(id) else { continue };
                if !g.export || g.is_rotation_subgroup {
                    continue;
                }
                out.push(build_group_elem(ctx, g));
            }
        }
    }
    for (rot, origin_b, cube_ids) in rot_buckets {
        // Synthetic rotation subgroup wrapping the rotated cubes.
        let name = {
            let cn = cube_ids.first().and_then(|id| ctx.project.cube(id)).map(|c| c.name.clone()).unwrap_or_default();
            format!("{cn}_r1")
        };
        let mut children: Vec<Value> = Vec::new();
        for cid in &cube_ids {
            if let Some(c) = ctx.project.cube(cid) {
                children.push(cube_to_cpm(c, origin_b, ctx));
            }
        }
        let parent_pos = [
            -(origin_b[0] - origin[0]),
            -(origin_b[1] - origin[1]),
            origin_b[2] - origin[2],
        ];
        let mut map = Map::new();
        map.insert("name".into(), Value::String(name));
        map.insert("show".into(), Value::Bool(true));
        map.insert("texture".into(), Value::Bool(true));
        map.insert("singleTex".into(), Value::Bool(false));
        map.insert("offset".into(), vec3_json([0.0; 3]));
        map.insert("pos".into(), vec3_json([round_dec(parent_pos[0], 2), round_dec(parent_pos[1], 2), round_dec(parent_pos[2], 2)]));
        map.insert(
            "rotation".into(),
            vec3_json([round_dec(-rot[0], 1), round_dec(-rot[1], 1), round_dec(rot[2], 1)]),
        );
        map.insert("size".into(), vec3_json([0.0; 3]));
        map.insert("rscale".into(), json!({"x": 1.0, "y": 1.0, "z": 1.0}));
        map.insert("scale".into(), json!({"x": 1.0, "y": 1.0, "z": 1.0}));
        map.insert("u".into(), json!(0));
        map.insert("v".into(), json!(0));
        map.insert("color".into(), Value::String("0".into()));
        map.insert("mirror".into(), Value::Bool(false));
        map.insert("mcScale".into(), json!(0.0));
        map.insert("glow".into(), Value::Bool(false));
        map.insert("recolor".into(), Value::Bool(false));
        map.insert("hidden".into(), Value::Bool(false));
        map.insert("extrude".into(), Value::Bool(false));
        map.insert("locked".into(), Value::Bool(false));
        map.insert("nameColor".into(), json!(0));
        map.insert("storeID".into(), json!(new_store_id()));
        map.insert("children".into(), Value::Array(children));
        out.push(Value::Object(map));
    }
    out
}

/// Builds the CPM element for a Blockbench group (merged into a single cube
/// when the group holds exactly one unrotated cube, like the plugin does).
fn build_group_elem(ctx: &mut ExportCtx, g: &Group) -> Value {
    let parent_origin = ctx
        .project
        .parent_group_of_group(&g.uuid)
        .and_then(|pid| ctx.project.group(&pid))
        .map(|p| p.origin)
        .unwrap_or([0.0, 0.0, 0.0]);
    let origin = g.origin;
    let pos = [
        round_dec(-(origin[0] - parent_origin[0]), 2),
        round_dec(-(origin[1] - parent_origin[1]), 2),
        round_dec(origin[2] - parent_origin[2], 2),
    ];
    let rot = [round_dec(-g.rotation[0], 1), round_dec(-g.rotation[1], 1), round_dec(g.rotation[2], 1)];

    // Count direct unrotated cubes and build the child elements.
    let direct_cubes: Vec<&Cube> = g
        .children
        .iter()
        .filter_map(|n| match n {
            Node::Cube(id) => ctx.project.cube(id),
            _ => None,
        })
        .filter(|c| {
            c.export && c.rotation[0].abs() < 1e-4 && c.rotation[1].abs() < 1e-4 && c.rotation[2].abs() < 1e-4
        })
        .collect();
    let child_elems = build_nodes(ctx, &g.children, origin, false);

    let mut map = Map::new();
    if direct_cubes.len() == 1 {
        // Merge group into the single cube element: reuse the first cube elem.
        if let Some(Value::Object(mut cube_map)) = child_elems.first().cloned() {
            let others: Vec<Value> = child_elems.into_iter().skip(1).collect();
            cube_map.insert("pos".into(), vec3_json(pos));
            cube_map.insert("rotation".into(), vec3_json(rot));
            group_props_into(&mut cube_map, g, ctx);
            if !others.is_empty() {
                cube_map.insert("children".into(), Value::Array(others));
            }
            return Value::Object(cube_map);
        }
    }
    map.insert("name".into(), Value::String(g.name.clone()));
    map.insert("show".into(), Value::Bool(true));
    map.insert("texture".into(), Value::Bool(true));
    map.insert("singleTex".into(), Value::Bool(false));
    map.insert("offset".into(), vec3_json([0.0; 3]));
    map.insert("pos".into(), vec3_json(pos));
    map.insert("rotation".into(), vec3_json(rot));
    map.insert("size".into(), vec3_json([0.0; 3]));
    map.insert("rscale".into(), json!({"x": 1.0, "y": 1.0, "z": 1.0}));
    map.insert("scale".into(), json!({"x": 1.0, "y": 1.0, "z": 1.0}));
    map.insert("u".into(), json!(0));
    map.insert("v".into(), json!(0));
    map.insert("color".into(), Value::String("0".into()));
    map.insert("mirror".into(), Value::Bool(false));
    map.insert("mcScale".into(), json!(0.0));
    map.insert("glow".into(), Value::Bool(false));
    map.insert("recolor".into(), Value::Bool(false));
    map.insert("extrude".into(), Value::Bool(false));
    map.insert("locked".into(), Value::Bool(false));
    map.insert("nameColor".into(), json!(0));
    map.insert("storeID".into(), json!(g.store_id));
    group_props_into(&mut map, g, ctx);
    if !child_elems.is_empty() {
        map.insert("children".into(), Value::Array(child_elems));
    }
    Value::Object(map)
}

fn default_scaling_ex() -> Value {
    json!({
        "eye_height": 1, "hitbox_width": 1, "hitbox_height": 1, "third_person": 1, "view_bobbing": 1,
        "motion": 1, "step_height": 1, "flight_speed": 1, "fall_damage": 1, "reach": 1, "mining_speed": 1,
        "attack_speed": 1, "attack_knockback": 1, "attack_dmg": 1, "defense": 1, "health": 1,
        "mob_visibility": 1, "width": 1, "height": 1, "jump_height": 1, "projectile_dmg": 1,
        "explosion_dmg": 1, "knockback_resist": 1, "safe_fall_distance": 1,
        "render_position": {"x": 0, "y": 0, "z": 0},
        "render_rotation": {"x": 0, "y": 0, "z": 0},
        "render_scale": {"x": 0, "y": 0, "z": 0}
    })
}

fn default_first_person_hand() -> Value {
    let z = json!({"x": 0, "y": 0, "z": 0});
    json!({
        "left": {"position": z, "rotation": z, "scale": z},
        "right": {"position": z, "rotation": z, "scale": z}
    })
}

/// Exports the project as a `.cpmproject` archive. Returns (zip bytes, warnings).
pub fn export_cpmproject(project: &Project) -> (Vec<u8>, Vec<String>) {
    let slim = project.cpm.skin_type.eq_ignore_ascii_case("slim");
    let mut warnings: Vec<String> = Vec::new();
    let mut ctx = ExportCtx {
        project,
        warnings: Vec::new(),
        roots: Default::default(),
        store_by_uuid: Default::default(),
    };

    // Store-id lookup for copy-transform targets (all groups).
    for g in &project.groups {
        let sid = if project.parent_group_of_group(&g.uuid).is_none() && !g.uuid.is_empty() {
            // Root part: store id is determined by its part (unless dup/custom).
            let base = g.name.strip_suffix("_dup").unwrap_or(&g.name);
            let gname = if g.duplicated { g.name.clone() } else { base.to_string() };
            let _ = gname;
            match parts::lookup_root(base, slim) {
                Some(pv) if !g.duplicated && !pv.is_custom_root => pv.store_id,
                _ => {
                    if g.store_id != 0 { g.store_id } else { new_store_id() }
                }
            }
        } else if g.store_id != 0 {
            g.store_id
        } else {
            new_store_id()
        };
        ctx.store_by_uuid.insert(g.uuid.clone(), sid);
    }

    // ---- root parts -------------------------------------------------------
    let mut root_order: Vec<String> = Vec::new();
    for n in &project.root {
        let Node::Group(gid) = n else { continue };
        let Some(g) = project.group(gid) else { continue };
        if !g.export {
            continue;
        }
        let (base, dup) = match g.name.strip_suffix("_dup") {
            Some(b) => (b.to_string(), true),
            None => (g.name.clone(), false),
        };
        let Some(pv) = parts::lookup_root(&base, slim) else {
            ctx.warnings.push(format!("Unknown root part '{}' — skipped during CPM export", g.name));
            continue;
        };
        let mut o = [-g.origin[0], -g.origin[1] + 24.0, g.origin[2]];
        let mut rot = [-g.rotation[0], -g.rotation[1], g.rotation[2]];
        o = [o[0] - pv.pos[0], o[1] - pv.pos[1], o[2] - pv.pos[2]];
        if let Some(copy_name) = pv.copy_from {
            // Subtract the copied part's position and rotation (plugin: `o.sub(e.pos)`,
            // `me.rotation.sub(e.rotation)`).
            let (cpos, crot) = match ctx.roots.get(copy_name) {
                Some(cref) => (cref.pos, cref.rot),
                None => match parts::lookup_root(copy_name, slim) {
                    Some(cpv) => (cpv.pos, [-cpv.rotation[0], -cpv.rotation[1], cpv.rotation[2]]),
                    None => ([0.0; 3], [0.0; 3]),
                },
            };
            o = [o[0] - cpos[0], o[1] - cpos[1], o[2] - cpos[2]];
            rot = [rot[0] - crot[0], rot[1] - crot[1], rot[2] - crot[2]];
        } else if pv.is_custom_root {
            rot = [rot[0] - pv.rotation[0], rot[1] - pv.rotation[1], rot[2] - pv.rotation[2]];
        }
        let pos = [round_dec(o[0], 2), round_dec(o[1], 2), round_dec(o[2], 2)];
        let rot = [round_dec(rot[0], 1), round_dec(rot[1], 1), round_dec(rot[2], 1)];
        let store_id = if dup || pv.is_custom_root {
            if g.store_id != 0 { g.store_id } else { new_store_id() }
        } else {
            pv.store_id
        };
        ctx.roots.insert(
            base.clone(),
            RootExport { base: base.clone(), dup, custom: pv.is_custom_root, pos, rot, store_id },
        );
        let _ = &base;
        root_order.push(gid.clone());
        let _ = dup;
    }

    let mut elements_json: Vec<Value> = Vec::new();
    for gid in &root_order {
        let Some(g) = project.group(gid) else { continue };
        let base = g.name.strip_suffix("_dup").unwrap_or(&g.name).to_string();
        let Some(re) = ctx.roots.get(&base).cloned() else { continue };
        let sheet = sheet_for_root(&base);
        if ctx.sheet_tex(sheet).is_none() && !project.textures.is_empty() {
            ctx.warnings.push(format!("Texture sheet '{sheet}' is missing for root '{base}'"));
        }
        let mut children = build_nodes(&mut ctx, &g.children, g.origin, false);

        // Loose cubes sitting directly at project root are thrown into the body.
        if base == "body" {
            for n in &project.root {
                if let Node::Cube(cid) = n {
                    if let Some(cube) = project.cube(cid) {
                        if !cube.export {
                            continue;
                        }
                        let size = cube.size();
                        let pos = [cube.origin[0], cube.origin[1] + 24.0, cube.origin[2]];
                        let rot = [-cube.rotation[0], -cube.rotation[1], cube.rotation[2]];
                        let offset = [
                            round_dec(cube.origin[0] - size[0] - cube.from[0], 2),
                            round_dec(cube.origin[1] - size[1] - cube.from[1], 2),
                            round_dec(cube.from[2] - cube.origin[2], 2),
                        ];
                        let mut elem = cube_to_cpm(cube, cube.origin, &mut ctx);
                        if let Value::Object(m) = &mut elem {
                            m.insert("pos".into(), vec3_json([round_dec(pos[0], 2), round_dec(pos[1], 2), round_dec(pos[2], 2)]));
                            m.insert("rotation".into(), vec3_json([round_dec(rot[0], 1), round_dec(rot[1], 1), round_dec(rot[2], 1)]));
                            m.insert("offset".into(), vec3_json(offset));
                            m.insert("size".into(), vec3_json([round_dec(size[0], 1), round_dec(size[1], 1), round_dec(size[2], 1)]));
                        }
                        children.push(elem);
                    }
                }
            }
        }

        let mut e = Map::new();
        e.insert("id".into(), Value::String(re.base.clone()));
        if re.custom {
            e.insert("customPart".into(), Value::Bool(true));
        }
        e.insert("show".into(), Value::Bool(false));
        e.insert("showInEditor".into(), Value::Bool(g.visibility));
        e.insert("locked".into(), Value::Bool(false));
        e.insert("children".into(), Value::Array(children));
        e.insert("pos".into(), vec3_json(re.pos));
        e.insert("rotation".into(), vec3_json(re.rot));
        e.insert("dup".into(), Value::Bool(re.dup));
        e.insert("disableVanillaAnim".into(), Value::Bool(g.disable_vanilla_anim));
        e.insert("name".into(), Value::String(String::new()));
        e.insert("nameColor".into(), json!(0));
        if re.dup || re.custom {
            e.insert("storeID".into(), json!(re.store_id));
        }
        elements_json.push(Value::Object(e));
    }

    // ---- config.json ------------------------------------------------------
    let mut cfg = Map::new();
    cfg.insert("version".into(), json!(1));
    cfg.insert("elements".into(), Value::Array(elements_json));
    cfg.insert("skinType".into(), Value::String(if slim { "slim".into() } else { "default".into() }));
    cfg.insert("scaling".into(), project.cpm.scaling.clone().unwrap_or(json!(0)));
    cfg.insert("hideHeadIfSkull".into(), Value::Bool(project.cpm.hide_head_if_skull));
    cfg.insert("removeArmorOffset".into(), Value::Bool(project.cpm.remove_armor_offset));
    cfg.insert(
        "scalingEx".into(),
        project.cpm.scaling_ex.clone().unwrap_or_else(default_scaling_ex),
    );
    cfg.insert(
        "firstPersonHand".into(),
        project.cpm.first_person_hand.clone().unwrap_or_else(default_first_person_hand),
    );
    cfg.insert("removeBedOffset".into(), Value::Bool(project.cpm.remove_bed_offset));
    cfg.insert("enableInvisGlow".into(), Value::Bool(project.cpm.invis_glow));
    cfg.insert(
        "textures".into(),
        project.cpm.textures_section.clone().unwrap_or_else(|| json!({"skin": {"customGridSize": false, "anim": []}})),
    );
    for (k, v) in &project.cpm.config_extra {
        if !cfg.contains_key(k) {
            cfg.insert(k.clone(), v.clone());
        }
    }
    cfg.insert("skinSize".into(), json!({"x": project.texture_width, "y": project.texture_height}));
    for (sheet, _, _) in SHEETS {
        if sheet == "skin" {
            continue;
        }
        if let Some(t) = project.texture_by_name(sheet) {
            cfg.insert(format!("{sheet}Size"), json!({"x": t.uv_width, "y": t.uv_height}));
            if sheet == "armor1" || sheet == "armor2" {
                cfg.insert(format!("{sheet}Tex"), Value::Bool(true));
            }
        }
    }
    let config_value = Value::Object(cfg);

    // ---- description.json -------------------------------------------------
    let desc_value = project.cpm.description.clone().unwrap_or_else(|| {
        json!({
            "name": project.name,
            "desc": "",
            "cam": {
                "pos": {"x": 0.804, "y": 1.58, "z": 0.463},
                "zoom": 240.0,
                "copyProt": "normal",
                "look": {"x": 0.0, "y": 0.035, "z": 1.0}
            }
        })
    });

    // ---- zip --------------------------------------------------------------
    let mut out = Vec::new();
    {
        let mut zw = ZipWriter::new(Cursor::new(&mut out));
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let put = |zw: &mut ZipWriter<Cursor<&mut Vec<u8>>>, name: &str, data: &[u8]| -> Result<()> {
            zw.start_file(name, opts)?;
            zw.write_all(data)?;
            Ok(())
        };
        let _ = put(&mut zw, "config.json", serde_json::to_string(&config_value).unwrap_or_default().as_bytes());
        let _ = put(&mut zw, "description.json", serde_json::to_string(&desc_value).unwrap_or_default().as_bytes());
        for (sheet, _, _) in SHEETS {
            if let Some(t) = project.texture_by_name(sheet) {
                let _ = put(&mut zw, &format!("{sheet}.png"), &t.png);
            }
        }
        for (fname, val) in &project.cpm.animations {
            let _ = put(&mut zw, &format!("animations/{fname}"), serde_json::to_string(val).unwrap_or_default().as_bytes());
        }
        if let Some(enc) = &project.cpm.anim_enc {
            let _ = put(&mut zw, "anim_enc.json", serde_json::to_string(enc).unwrap_or_default().as_bytes());
        }
        for (name, data) in &project.cpm.extra_files {
            let _ = put(&mut zw, name, data);
        }
        let _ = zw.finish();
    }
    warnings.extend(std::mem::take(&mut ctx.warnings));
    (out, warnings)
}

/// Placeholder helper retained for API symmetry: parses a `.cpmproject` and
/// returns just the project (warnings discarded).
#[allow(dead_code)]
pub fn import_cpmproject_simple(bytes: &[u8], name_hint: &str) -> Result<Project> {
    import_cpmproject(bytes, name_hint).map(|l| l.project)
}

#[allow(dead_code)]
fn _unused_face_ctor() -> Face {
    Face::new([0.0; 4])
}
