//! Blockbench project format (`.bbmodel`, format version 5.0).
//!
//! Mirrors `formats/bbmodel.js` from Blockbench 5.2.4 plus the CPM plugin
//! properties (`cpm_*`) so `.cpmproject` -> `.bbmodel` -> `.cpmproject`
//! conversions keep every CPM effect.

use std::collections::HashMap;

use anyhow::{Context, Result};
use base64::Engine;
use serde_json::{Map, Value, json};

use crate::io::LoadedProject;
use crate::model::{Cube, FACE_NAMES, Format, Group, Node, Project, Texture, new_uuid};

const FORMAT_VERSION: &str = "5.0";

fn f64_of(v: Option<&Value>, d: f64) -> f64 {
    v.and_then(|x| x.as_f64()).unwrap_or(d)
}

fn vec3_of(v: Option<&Value>, d: [f32; 3]) -> [f32; 3] {
    match v {
        Some(o) if o.is_object() || o.is_array() => {
            if let Some(a) = o.as_array() {
                [
                    a.first().and_then(|x| x.as_f64()).unwrap_or(d[0] as f64) as f32,
                    a.get(1).and_then(|x| x.as_f64()).unwrap_or(d[1] as f64) as f32,
                    a.get(2).and_then(|x| x.as_f64()).unwrap_or(d[2] as f64) as f32,
                ]
            } else {
                [
                    f64_of(o.get("x"), d[0] as f64) as f32,
                    f64_of(o.get("y"), d[1] as f64) as f32,
                    f64_of(o.get("z"), d[2] as f64) as f32,
                ]
            }
        }
        _ => d,
    }
}

fn vec3j(v: [f32; 3]) -> Value {
    json!([v[0], v[1], v[2]])
}

fn data_url_decode(url: &str) -> Option<Vec<u8>> {
    let idx = url.find("base64,")?;
    let b64 = &url[idx + 7..];
    base64::engine::general_purpose::STANDARD.decode(b64.trim()).ok()
}

fn data_url_encode(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))
}

fn face_key(idx: usize) -> &'static str {
    FACE_NAMES[idx]
}

// ---------------------------------------------------------------------------
// Import
// ---------------------------------------------------------------------------

/// Parses a `.bbmodel` file.
pub fn import_bbmodel(bytes: &[u8], name_hint: &str) -> Result<LoadedProject> {
    let root: Value = serde_json::from_slice(bytes).context("bbmodel is not valid JSON")?;
    let meta = root.get("meta").cloned().unwrap_or(Value::Null);
    let model_format = meta.get("model_format").and_then(|v| v.as_str()).unwrap_or("free");
    let format = if model_format.eq_ignore_ascii_case("cpm") { Format::Cpm } else { Format::Free };
    let box_uv = meta.get("box_uv").and_then(|v| v.as_bool()).unwrap_or(true);

    let mut warnings = Vec::new();
    let mut project = Project {
        name: name_hint.to_string(),
        format,
        box_uv,
        ..Default::default()
    };
    if let Some(res) = root.get("resolution") {
        project.texture_width = res.get("width").and_then(|v| v.as_u64()).unwrap_or(16).max(1) as u32;
        project.texture_height = res.get("height").and_then(|v| v.as_u64()).unwrap_or(16).max(1) as u32;
    }

    // ---- textures ---------------------------------------------------------
    let mut tex_index: HashMap<String, String> = HashMap::new();
    let mut tex_list: Vec<Value> = Vec::new();
    if let Some(arr) = root.get("textures").and_then(|v| v.as_array()) {
        for (i, t) in arr.iter().enumerate() {
            let uuid = t
                .get("uuid")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("tex-{i}"));
            let name = t
                .get("name")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .or_else(|| t.get("id").and_then(|v| v.as_str()))
                .unwrap_or("texture")
                .to_string();
            let w = t.get("width").and_then(|v| v.as_u64()).unwrap_or(16).max(1) as u32;
            let h = t.get("height").and_then(|v| v.as_u64()).unwrap_or(16).max(1) as u32;
            let uvw = t.get("uv_width").and_then(|v| v.as_u64()).unwrap_or(w as u64).max(1) as u32;
            let uvh = t.get("uv_height").and_then(|v| v.as_u64()).unwrap_or(h as u64).max(1) as u32;
            let png = t.get("source").and_then(|v| v.as_str()).and_then(data_url_decode);
            let mut texture = match png {
                Some(bytes) => match Texture::from_png(uuid.clone(), name.clone(), bytes) {
                    Ok(tex) => tex,
                    Err(e) => {
                        warnings.push(format!("Failed to decode embedded texture '{name}': {e}"));
                        Texture::blank(uuid.clone(), name.clone(), w, h)
                    }
                },
                None => Texture::blank(uuid.clone(), name.clone(), w, h),
            };
            texture.uv_width = uvw;
            texture.uv_height = uvh;
            tex_index.insert(i.to_string(), uuid.clone());
            tex_index.insert(uuid.clone(), uuid.clone());
            project.textures.push(texture);
            tex_list.push(t.clone());
        }
    }
    let _ = tex_list;

    // ---- CPM project data -------------------------------------------------
    if let Some(data) = root.get("cpm_data").and_then(|v| v.as_str()) {
        project.cpm_data = Some(data.to_string());
        if let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(data) {
            apply_cpm_project_data(&mut project, &obj);
        }
    } else if let Some(obj) = root.get("cpm_data").and_then(|v| v.as_object()) {
        apply_cpm_project_data(&mut project, obj);
    }
    if let Some(v) = root.get("cpm_hideHeadIfSkull").and_then(|v| v.as_bool()) {
        project.cpm.hide_head_if_skull = v;
    }
    if let Some(v) = root.get("cpm_removeBedOffset").and_then(|v| v.as_bool()) {
        project.cpm.remove_bed_offset = v;
    }
    if let Some(v) = root.get("cpm_invisGlow").and_then(|v| v.as_bool()) {
        project.cpm.invis_glow = v;
    }
    if let Some(v) = root.get("cpm_removeArmorOffset").and_then(|v| v.as_bool()) {
        project.cpm.remove_armor_offset = v;
    }
    if let Some(v) = root.get("cpm_skinType").and_then(|v| v.as_str()) {
        project.cpm.skin_type = v.to_ascii_lowercase();
    }

    // ---- elements (cubes) -------------------------------------------------
    if let Some(arr) = root.get("elements").and_then(|v| v.as_array()) {
        for el in arr {
            let etype = el.get("type").and_then(|v| v.as_str()).unwrap_or("cube");
            if etype != "cube" {
                warnings.push(format!("Skipped unsupported element type '{etype}'"));
                continue;
            }
            let uuid = el
                .get("uuid")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(new_uuid);
            let name = el.get("name").and_then(|v| v.as_str()).unwrap_or("cube").to_string();
            let from = vec3_of(el.get("from"), [0.0; 3]);
            let to = vec3_of(el.get("to"), [0.0; 3]);
            let mut cube = Cube::new(uuid.clone(), name, from, to);
            cube.origin = vec3_of(el.get("origin"), [0.0, 0.0, 0.0]);
            cube.rotation = vec3_of(el.get("rotation"), [0.0; 3]);
            cube.inflate = el.get("inflate").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            cube.uv_offset = match el.get("uv_offset") {
                Some(Value::Array(a)) => [
                    a.first().and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                    a.get(1).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                ],
                _ => [0.0, 0.0],
            };
            cube.box_uv = el.get("box_uv").and_then(|v| v.as_bool()).unwrap_or(box_uv);
            cube.mirror_uv = el.get("mirror_uv").and_then(|v| v.as_bool()).unwrap_or(false);
            cube.autouv = el.get("autouv").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            cube.visibility = el.get("visibility").and_then(|v| v.as_bool()).unwrap_or(true);
            cube.export = el.get("export").and_then(|v| v.as_bool()).unwrap_or(true);
            cube.shade = el.get("shade").and_then(|v| v.as_bool()).unwrap_or(true);
            cube.color = el.get("color").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            if let Some(faces) = el.get("faces").and_then(|v| v.as_object()) {
                for (idx, fname) in FACE_NAMES.iter().enumerate() {
                    let Some(fv) = faces.get(*fname) else { continue };
                    let face = &mut cube.faces[idx];
                    if let Some(uv) = fv.get("uv").and_then(|v| v.as_array()) {
                        for k in 0..4 {
                            face.uv[k] = uv.get(k).and_then(|x| x.as_f64()).unwrap_or(face.uv[k] as f64) as f32;
                        }
                    }
                    face.rotation = fv.get("rotation").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                    face.enabled = fv.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
                    match fv.get("texture") {
                        Some(Value::Number(n)) => {
                            let key = n.as_u64().map(|v| v.to_string()).unwrap_or_default();
                            face.texture = tex_index.get(&key).cloned();
                        }
                        Some(Value::String(s)) => {
                            face.texture = tex_index.get(s).cloned().or_else(|| {
                                if project.textures.iter().any(|t| &t.uuid == s) { Some(s.clone()) } else { None }
                            });
                        }
                        _ => face.texture = None,
                    }
                    if face.texture.is_none() && !face.enabled {
                        // Disabled faces carry no texture.
                    }
                }
            }
            // CPM properties.
            cube.glow = el.get("cpm_glow").and_then(|v| v.as_bool()).unwrap_or(false);
            cube.recolor = el
                .get("cpm_recolor")
                .and_then(|v| v.as_i64())
                .filter(|v| *v >= 0)
                .map(|v| (v & 0xFFFFFF) as i32);
            cube.extrude = el.get("cpm_extrude").and_then(|v| v.as_bool()).unwrap_or(false);
            if let Some(data) = el.get("cpm_data").and_then(|v| v.as_str()) {
                if let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(data) {
                    if let Some(ex) = obj.get("extrude").and_then(|v| v.as_object()) {
                        let u = ex.get("u").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                        let v = ex.get("v").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                        let ts = ex.get("ts").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
                        cube.extrude_data = Some((u, v, ts));
                        cube.extrude = true;
                    }
                    cube.cpm_raw = Some(Value::Object(obj));
                }
            }
            if cube.recolor.is_some() {
                cube.cpm_has_texture = !cube.is_color_cube();
            }
            project.cubes.push(cube);
        }
    }

    // ---- groups -----------------------------------------------------------
    if let Some(arr) = root.get("groups").and_then(|v| v.as_array()) {
        for gv in arr {
            let g = group_from_value(gv);
            project.groups.push(g);
        }
    }

    // ---- outliner ---------------------------------------------------------
    let mut cube_ids: HashMap<String, ()> = project.cubes.iter().map(|c| (c.uuid.clone(), ())).collect();
    if let Some(outliner) = root.get("outliner").and_then(|v| v.as_array()) {
        load_outliner(&mut project, outliner, None, &mut cube_ids);
    }
    // Append any element not referenced by the outliner.
    for c in &project.cubes {
        if cube_ids.contains_key(&c.uuid) {
            project.root.push(Node::Cube(c.uuid.clone()));
        }
    }
    let _ = cube_ids;

    // ---- animations -------------------------------------------------------
    if let Some(arr) = root.get("animations").and_then(|v| v.as_array()) {
        project.animations = arr.clone();
    }

    Ok(LoadedProject { project, warnings })
}

fn apply_cpm_project_data(project: &mut Project, obj: &Map<String, Value>) {
    if let Some(Value::Object(anims)) = obj.get("anims") {
        for (fname, val) in anims {
            project.cpm.animations.push((fname.clone(), val.clone()));
        }
    } else if let Some(anims) = obj.get("anims") {
        project.cpm.config_extra.insert("anims".into(), anims.clone());
    }
    if let Some(scaling) = obj.get("scaling") {
        project.cpm.scaling_ex = Some(scaling.clone());
    }
    if let Some(desc) = obj.get("desc") {
        project.cpm.description = Some(desc.clone());
    }
    if let Some(v) = obj.get("skinType").and_then(|v| v.as_str()) {
        project.cpm.skin_type = v.to_ascii_lowercase();
    }
    if let Some(v) = obj.get("removeArmorOffset").and_then(|v| v.as_bool()) {
        project.cpm.remove_armor_offset = v;
    }
    if let Some(v) = obj.get("hideHeadIfSkull").and_then(|v| v.as_bool()) {
        project.cpm.hide_head_if_skull = v;
    }
    if let Some(v) = obj.get("removeBedOffset").and_then(|v| v.as_bool()) {
        project.cpm.remove_bed_offset = v;
    }
    if let Some(v) = obj.get("enableInvisGlow").and_then(|v| v.as_bool()) {
        project.cpm.invis_glow = v;
    }
    if let Some(v) = obj.get("textures") {
        project.cpm.textures_section = Some(v.clone());
    }
    if let Some(v) = obj.get("firstPersonHand") {
        project.cpm.first_person_hand = Some(v.clone());
    }
}

fn group_from_value(gv: &Value) -> Group {
    let uuid = gv
        .get("uuid")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(new_uuid);
    let name = gv.get("name").and_then(|v| v.as_str()).unwrap_or("group").to_string();
    let origin = vec3_of(gv.get("origin"), [0.0; 3]);
    let mut g = Group::new(uuid, name, origin);
    g.rotation = vec3_of(gv.get("rotation"), [0.0; 3]);
    g.visibility = gv.get("visibility").and_then(|v| v.as_bool()).unwrap_or(true);
    g.export = gv.get("export").and_then(|v| v.as_bool()).unwrap_or(true);
    g.hidden = gv.get("cpm_hidden").and_then(|v| v.as_bool()).unwrap_or(false);
    g.disable_vanilla_anim = gv.get("cpm_dva").and_then(|v| v.as_bool()).unwrap_or(false);
    g.copy_transform = gv.get("cpm_copy_transform").and_then(|v| v.as_str()).map(|s| s.to_string());
    if let Some(data) = gv.get("cpm_data").and_then(|v| v.as_str()) {
        if let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(data) {
            if let Some(item) = obj.get("item").and_then(|v| v.as_str()) {
                g.item_renderer = Some(item.to_ascii_lowercase());
            }
            g.cpm_raw = Some(Value::Object(obj));
        }
    }
    if g.name.ends_with("_dup") {
        g.duplicated = true;
    }
    g
}

fn load_outliner(project: &mut Project, list: &[Value], parent: Option<&str>, seen: &mut HashMap<String, ()>) {
    let mut children: Vec<Node> = Vec::new();
    for item in list {
        match item {
            Value::String(id) => {
                if project.cubes.iter().any(|c| &c.uuid == id) && seen.remove(id).is_some() {
                    children.push(Node::Cube(id.clone()));
                }
            }
            Value::Object(obj) => {
                let Some(uuid) = obj.get("uuid").and_then(|v| v.as_str()) else { continue };
                // Legacy inline groups carry a `name`.
                if !project.groups.iter().any(|g| g.uuid == uuid) {
                    if let Some(name) = obj.get("name").and_then(|v| v.as_str()) {
                        let mut g = group_from_value(item);
                        g.name = name.to_string();
                        g.uuid = uuid.to_string();
                        project.groups.push(g);
                    } else {
                        continue;
                    }
                }
                seen.remove(uuid);
                let sub = obj
                    .get("children")
                    .or_else(|| obj.get("content"))
                    .and_then(|v| v.as_array())
                    .cloned()
                    .unwrap_or_default();
                // Recurse into the group.
                load_outliner_into(project, &sub, uuid, seen);
                children.push(Node::Group(uuid.to_string()));
            }
            _ => {}
        }
    }
    match parent {
        None => project.root = children,
        Some(pid) => {
            if let Some(pg) = project.group_mut(pid) {
                pg.children = children;
            }
        }
    }
}

fn load_outliner_into(project: &mut Project, list: &[Value], parent: &str, seen: &mut HashMap<String, ()>) {
    let mut children: Vec<Node> = Vec::new();
    for item in list {
        match item {
            Value::String(id) => {
                if project.cubes.iter().any(|c| &c.uuid == id) && seen.remove(id).is_some() {
                    children.push(Node::Cube(id.clone()));
                }
            }
            Value::Object(obj) => {
                let Some(uuid) = obj.get("uuid").and_then(|v| v.as_str()) else { continue };
                if uuid == parent {
                    continue;
                }
                if !project.groups.iter().any(|g| g.uuid == uuid) {
                    if let Some(name) = obj.get("name").and_then(|v| v.as_str()) {
                        let mut g = group_from_value(item);
                        g.name = name.to_string();
                        g.uuid = uuid.to_string();
                        project.groups.push(g);
                    } else {
                        continue;
                    }
                }
                seen.remove(uuid);
                let sub = obj
                    .get("children")
                    .or_else(|| obj.get("content"))
                    .and_then(|v| v.as_array())
                    .cloned()
                    .unwrap_or_default();
                load_outliner_into(project, &sub, uuid, seen);
                children.push(Node::Group(uuid.to_string()));
            }
            _ => {}
        }
    }
    if let Some(pg) = project.group_mut(parent) {
        pg.children = children;
    }
}

// ---------------------------------------------------------------------------
// Export
// ---------------------------------------------------------------------------

/// Serializes the project as a `.bbmodel` JSON string (format version 5.0).
pub fn export_bbmodel(project: &Project) -> Result<String> {
    let mut root = Map::new();
    let mut meta = Map::new();
    meta.insert("format_version".into(), Value::String(FORMAT_VERSION.into()));
    meta.insert("model_format".into(), Value::String(project.format.id().into()));
    meta.insert("box_uv".into(), Value::Bool(project.box_uv));
    root.insert("meta".into(), Value::Object(meta));
    root.insert("name".into(), Value::String(project.name.clone()));
    root.insert(
        "resolution".into(),
        json!({"width": project.texture_width, "height": project.texture_height}),
    );

    // ---- textures ---------------------------------------------------------
    let mut textures = Vec::new();
    for (i, t) in project.textures.iter().enumerate() {
        textures.push(json!({
            "path": "",
            "name": t.name,
            "id": t.name,
            "group": "",
            "width": t.width,
            "height": t.height,
            "uv_width": t.uv_width,
            "uv_height": t.uv_height,
            "particle": false,
            "use_as_default": false,
            "layers_enabled": false,
            "sync_to_project": "",
            "render_mode": "default",
            "render_sides": "auto",
            "frame_time": 1,
            "frame_order_type": "loop",
            "frame_order": "",
            "frame_interpolate": false,
            "visible": true,
            "internal": true,
            "saved": false,
            "uuid": t.uuid,
            "relative_path": "",
            "source": data_url_encode(&t.png),
        }));
        let _ = i;
    }
    root.insert("textures".into(), Value::Array(textures));

    // ---- elements ---------------------------------------------------------
    let tex_idx: HashMap<&str, usize> = project.textures.iter().enumerate().map(|(i, t)| (t.uuid.as_str(), i)).collect();
    let mut elements = Vec::new();
    for c in &project.cubes {
        let mut el = Map::new();
        el.insert("name".into(), Value::String(c.name.clone()));
        el.insert("box_uv".into(), Value::Bool(c.box_uv));
        el.insert("rescale".into(), Value::Bool(false));
        el.insert("locked".into(), Value::Bool(false));
        el.insert("light_emission".into(), json!(0));
        el.insert("render_order".into(), Value::String("default".into()));
        el.insert("allow_mirror_modeling".into(), Value::Bool(true));
        el.insert("from".into(), vec3j(c.from));
        el.insert("to".into(), vec3j(c.to));
        el.insert("autouv".into(), json!(c.autouv));
        el.insert("color".into(), json!(c.color));
        el.insert("origin".into(), vec3j(c.origin));
        if c.rotation.iter().any(|v| v.abs() > 1e-6) {
            el.insert("rotation".into(), vec3j(c.rotation));
        }
        el.insert("inflate".into(), json!(c.inflate));
        el.insert("mirror_uv".into(), Value::Bool(c.mirror_uv));
        if c.uv_offset[0].abs() > 1e-6 || c.uv_offset[1].abs() > 1e-6 {
            el.insert("uv_offset".into(), json!([c.uv_offset[0], c.uv_offset[1]]));
        }
        el.insert("visibility".into(), Value::Bool(c.visibility));
        el.insert("export".into(), Value::Bool(c.export));
        el.insert("shade".into(), Value::Bool(c.shade));
        let mut faces = Map::new();
        for (idx, f) in c.faces.iter().enumerate() {
            let mut fj = Map::new();
            fj.insert("uv".into(), json!([f.uv[0], f.uv[1], f.uv[2], f.uv[3]]));
            let tex = if f.enabled { f.texture.as_deref().and_then(|id| tex_idx.get(id)).copied() } else { None };
            match tex {
                Some(i) => fj.insert("texture".into(), json!(i)),
                None => fj.insert("texture".into(), Value::Null),
            };
            if f.rotation != 0 {
                fj.insert("rotation".into(), json!(f.rotation));
            }
            if !f.enabled {
                fj.insert("enabled".into(), Value::Bool(false));
            }
            faces.insert(face_key(idx).to_string(), Value::Object(fj));
        }
        el.insert("faces".into(), Value::Object(faces));
        el.insert("type".into(), Value::String("cube".into()));
        el.insert("uuid".into(), Value::String(c.uuid.clone()));
        // CPM plugin properties.
        if c.glow {
            el.insert("cpm_glow".into(), Value::Bool(true));
        }
        if let Some(rgb) = c.recolor {
            el.insert("cpm_recolor".into(), json!(rgb));
        }
        if c.extrude {
            el.insert("cpm_extrude".into(), Value::Bool(true));
        }
        if let Some((u, v, ts)) = c.extrude_data {
            el.insert(
                "cpm_data".into(),
                Value::String(json!({"extrude": {"u": u, "v": v, "ts": ts}}).to_string()),
            );
        } else if let Some(raw) = &c.cpm_raw {
            el.insert("cpm_data".into(), Value::String(raw.to_string()));
        }
        elements.push(Value::Object(el));
    }
    root.insert("elements".into(), Value::Array(elements));

    // ---- groups -----------------------------------------------------------
    let mut groups = Vec::new();
    for g in &project.groups {
        let mut gj = Map::new();
        gj.insert("name".into(), Value::String(g.name.clone()));
        gj.insert("origin".into(), vec3j(g.origin));
        gj.insert("rotation".into(), vec3j(g.rotation));
        gj.insert("color".into(), json!(0));
        gj.insert("bedrock_binding".into(), Value::String(String::new()));
        gj.insert("visibility".into(), Value::Bool(g.visibility));
        gj.insert("export".into(), Value::Bool(g.export));
        gj.insert("locked".into(), Value::Bool(false));
        gj.insert("autouv".into(), json!(0));
        gj.insert("shade".into(), Value::Bool(true));
        gj.insert("mirror_uv".into(), Value::Bool(false));
        gj.insert("isOpen".into(), Value::Bool(true));
        gj.insert("uuid".into(), Value::String(g.uuid.clone()));
        if g.hidden {
            gj.insert("cpm_hidden".into(), Value::Bool(true));
        }
        if g.disable_vanilla_anim {
            gj.insert("cpm_dva".into(), Value::Bool(true));
        }
        if let Some(ct) = &g.copy_transform {
            gj.insert("cpm_copy_transform".into(), Value::String(ct.clone()));
        }
        let cpm_data = match (&g.item_renderer, &g.cpm_raw) {
            (Some(item), _) => Some(json!({"item": item}).to_string()),
            (None, Some(raw)) => Some(raw.to_string()),
            _ => None,
        };
        if let Some(d) = cpm_data {
            gj.insert("cpm_data".into(), Value::String(d));
        }
        groups.push(Value::Object(gj));
    }
    root.insert("groups".into(), Value::Array(groups));

    // ---- outliner ---------------------------------------------------------
    fn outliner_json(project: &Project, nodes: &[Node]) -> Vec<Value> {
        let mut out = Vec::new();
        for n in nodes {
            match n {
                Node::Cube(id) => out.push(Value::String(id.clone())),
                Node::Group(id) => {
                    if let Some(g) = project.group(id) {
                        out.push(json!({
                            "uuid": id,
                            "isOpen": true,
                            "children": outliner_json(project, &g.children),
                        }));
                    }
                }
            }
        }
        out
    }
    root.insert("outliner".into(), Value::Array(outliner_json(project, &project.root)));

    // ---- animations -------------------------------------------------------
    if !project.animations.is_empty() {
        root.insert("animations".into(), Value::Array(project.animations.clone()));
    }

    // ---- CPM project-level properties -------------------------------------
    if project.format == Format::Cpm || project.cpm_data.is_some() {
        root.insert("cpm_hideHeadIfSkull".into(), Value::Bool(project.cpm.hide_head_if_skull));
        root.insert("cpm_removeBedOffset".into(), Value::Bool(project.cpm.remove_bed_offset));
        root.insert("cpm_invisGlow".into(), Value::Bool(project.cpm.invis_glow));
        let mut pd = Map::new();
        pd.insert("skinType".into(), Value::String(project.cpm.skin_type.clone()));
        pd.insert("removeArmorOffset".into(), Value::Bool(project.cpm.remove_armor_offset));
        if let Some(v) = &project.cpm.scaling_ex {
            pd.insert("scaling".into(), v.clone());
        }
        if let Some(v) = &project.cpm.description {
            pd.insert("desc".into(), v.clone());
        }
        if let Some(v) = &project.cpm.textures_section {
            pd.insert("textures".into(), v.clone());
        }
        if let Some(v) = &project.cpm.first_person_hand {
            pd.insert("firstPersonHand".into(), v.clone());
        }
        if !project.cpm.animations.is_empty() {
            let mut anims = Map::new();
            for (fname, val) in &project.cpm.animations {
                anims.insert(fname.clone(), val.clone());
            }
            pd.insert("anims".into(), Value::Object(anims));
        } else if let Some(anims) = project.cpm.config_extra.get("anims") {
            pd.insert("anims".into(), anims.clone());
        }
        root.insert("cpm_data".into(), Value::String(Value::Object(pd).to_string()));
    }

    serde_json::to_string(&Value::Object(root)).context("failed to serialize bbmodel")
}
