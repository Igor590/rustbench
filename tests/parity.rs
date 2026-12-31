//! Parity tests for the CPM interpolation kernels, extrude slab geometry and
//! the mesh/texture exporters (OBJ, STL, glTF, Java block, Bedrock, PNG).

use rustbench::anim::{ChannelValues, InterpKind, NaturalSpline, RotationUnwrap, sample_channel};
use rustbench::app::sample_cpm_animation;
use rustbench::io;
use rustbench::io::export::{ExportFormat, export_format};
use rustbench::io::{atlas::pack_project_atlas, atlas::plan_shelf};
use rustbench::model::{Cube, Face, Node, Project, Texture, new_uuid};
use rustbench::render::scene::{build_export_buffers, build_scene_mesh};

fn fixture(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("missing fixture {}: {e}", path.display()))
}

fn approx(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn plain(v: &[f64]) -> ChannelValues {
    ChannelValues::Plain(v.to_vec())
}

fn rot(v: &[f64]) -> ChannelValues {
    ChannelValues::Rotation(v.to_vec())
}

#[test]
fn linear_interpolators_match_cpm_kernels() {
    let vals = [0.0, 10.0, 20.0];
    // Loop: operand is in frame space [0, N), wrapping around.
    assert!(approx(sample_channel(&plain(&vals), InterpKind::LinearLoop, 0.0), 0.0, 1e-9));
    assert!(approx(sample_channel(&plain(&vals), InterpKind::LinearLoop, 0.5), 5.0, 1e-9));
    assert!(approx(sample_channel(&plain(&vals), InterpKind::LinearLoop, 1.5), 15.0, 1e-9));
    assert!(approx(sample_channel(&plain(&vals), InterpKind::LinearLoop, 2.5), 10.0, 1e-9));
    // Single: v = operand / N * (N - 1), so the last frame sits at the end.
    assert!(approx(sample_channel(&plain(&vals), InterpKind::LinearSingle, 0.0), 0.0, 1e-9));
    assert!(approx(sample_channel(&plain(&vals), InterpKind::LinearSingle, 1.5), 10.0, 1e-9));
    assert!(approx(sample_channel(&plain(&vals), InterpKind::LinearSingle, 3.0), 20.0, 1e-9));
}

#[test]
fn trig_interpolators_follow_sine_easing() {
    let vals = [0.0, 100.0];
    // trigInt(t, a, b) = a + sin(t * PI/2) * (b - a).
    let half = sample_channel(&plain(&vals), InterpKind::TrigLoop, 0.5);
    assert!(approx(half, 100.0 * std::f64::consts::FRAC_1_SQRT_2, 1e-6), "got {half}");
    let half_single = sample_channel(&plain(&vals), InterpKind::TrigSingle, 1.0);
    // v = 1/2 * 1 = 0.5 -> sin(45 deg) * 100.
    assert!(approx(half_single, 100.0 * std::f64::consts::FRAC_1_SQRT_2, 1e-6), "got {half_single}");
    // Looping wraps from 100 back to 0 after the last frame.
    assert!(approx(sample_channel(&plain(&vals), InterpKind::TrigLoop, 1.5), 100.0 * (1.0 - std::f64::consts::FRAC_1_SQRT_2), 1e-6));
}

#[test]
fn no_interpolate_steps_and_wraps_like_cpm() {
    let vals = [5.0, 15.0, 25.0];
    assert!(approx(sample_channel(&plain(&vals), InterpKind::NoInterpolate, 0.0), 5.0, 1e-9));
    assert!(approx(sample_channel(&plain(&vals), InterpKind::NoInterpolate, 0.99), 5.0, 1e-9));
    assert!(approx(sample_channel(&plain(&vals), InterpKind::NoInterpolate, 1.0), 15.0, 1e-9));
    assert!(approx(sample_channel(&plain(&vals), InterpKind::NoInterpolate, 2.7), 25.0, 1e-9));
    // (int) 3 % 3 == 0 in CPM.
    assert!(approx(sample_channel(&plain(&vals), InterpKind::NoInterpolate, 3.0), 5.0, 1e-9));
}

#[test]
fn spline_interpolators_pass_through_frames_and_wrap() {
    // Natural cubic spline through 4 points with zero end curvature.
    for kind in [InterpKind::PolySingle, InterpKind::PolyLoop] {
        let vals = [0.0, 10.0, 4.0, 7.0];
        if kind == InterpKind::PolySingle {
            // Single: frames are placed at operand = i / N * (N-1)... but the
            // spline is built at x = -1..N, so frame j lives at x = j.
            for (j, v) in vals.iter().enumerate() {
                let got = sample_channel(&plain(&vals), kind, j as f64);
                assert!(approx(got, *v, 1e-6), "PolySingle frame {j}: {got} vs {v}");
            }
            assert!(approx(sample_channel(&plain(&vals), kind, 0.0), vals[0], 1e-6));
        } else {
            // Loop: frames sit at x = j in the padded spline too (x = -2..N+2
            // with wrapped values), so frame j evaluates to vals[j].
            for (j, v) in vals.iter().enumerate() {
                let got = sample_channel(&plain(&vals), kind, j as f64);
                assert!(approx(got, *v, 1e-6), "PolyLoop frame {j}: {got} vs {v}");
            }
            // Periodicity: sample at N equals sample at 0.
            let a = sample_channel(&plain(&vals), kind, 0.0);
            let b = sample_channel(&plain(&vals), kind, vals.len() as f64);
            assert!(approx(a, b, 1e-6), "loop not periodic: {a} vs {b}");
        }
    }
    // Constant channels are reproduced exactly by every spline.
    let flat = [3.0; 5];
    for kind in [InterpKind::PolySingle, InterpKind::PolyLoop] {
        let got = sample_channel(&plain(&flat), kind, 1.3);
        assert!(approx(got, 3.0, 1e-9), "flat data {kind:?}: {got}");
    }
    // NaturalSpline directly: zero second derivative at the ends.
    let s = NaturalSpline::new(0.0, &[0.0, 1.0, 0.0]);
    let h = 1e-3;
    let second = (s.eval(0.0 + 2.0 * h) - 2.0 * s.eval(0.0 + h) + s.eval(0.0)) / (h * h);
    assert!(second.abs() < 0.05, "second derivative at start = {second}");
}

#[test]
fn rotation_channels_unwrap_and_take_the_short_way() {
    // 350 deg -> 10 deg must pass through 360 deg, not 180.
    let vals = [350.0, 10.0];
    let mid = sample_channel(&rot(&vals), InterpKind::LinearLoop, 0.5);
    let mid = ((mid % 360.0) + 360.0) % 360.0;
    assert!(approx(mid, 0.0, 1e-6), "expected 0/360 deg at midpoint, got {mid}");

    // Direct unwrap operator, matching RotationInterpolator.createRad().
    let mut unwrap = RotationUnwrap::radians();
    let a = unwrap.apply(350f64.to_radians());
    let b = unwrap.apply(10f64.to_radians());
    assert!(approx(a, 350f64.to_radians(), 1e-9));
    assert!(approx(b, 370f64.to_radians(), 1e-9));
    // Reverse direction: 10 -> 350 takes the short way through 0.
    let mut unwrap2 = RotationUnwrap::radians();
    let a2 = unwrap2.apply(10f64.to_radians());
    let b2 = unwrap2.apply(350f64.to_radians());
    assert!(approx(a2, 10f64.to_radians(), 1e-9));
    assert!(approx(b2, -10f64.to_radians(), 1e-9));

    // Spline loop over rotation frames stays continuous as well.
    let loop_vals = [350.0, 0.0, 10.0, 0.0];
    let at_end = sample_channel(&rot(&loop_vals), InterpKind::PolyLoop, 4.0);
    let at_start = sample_channel(&rot(&loop_vals), InterpKind::PolyLoop, 0.0);
    assert!(approx(at_end, at_start, 1e-4), "rotation loop not periodic: {at_end} vs {at_start}");
}

#[test]
fn sampled_animation_respects_interpolator_field() {
    let mut p = Project::new_cpm("test");
    let cube = p.cubes.iter().find(|c| c.name == "head").expect("head cube").clone();
    let sid = cube.store_id;
    let make = |interp: &str| {
        serde_json::json!({
            "name": "test", "duration": 1000.0, "loop": false, "additive": true,
            "interpolator": interp,
            "frames": [
                { "components": [ { "storeID": sid, "pos": {"x": 0.0, "y": 0.0, "z": 0.0}, "rotation": {"x": 0.0, "y": 0.0, "z": 0.0}, "show": true } ] },
                { "components": [ { "storeID": sid, "pos": {"x": 0.0, "y": 0.0, "z": 8.0}, "rotation": {"x": 0.0, "y": 0.0, "z": 0.0}, "show": true } ] }
            ]
        })
    };
    // 250 ms = step 0.5 of 2 frames.
    let lin = sample_cpm_animation(&p, &make("linear_single"), 250.0);
    let lin_z = lin.get(&sid).expect("pose").pos_delta[2];
    // linear_single: v = 0.5 / 2 * 1 = 0.25 -> 25% of 8 = 2.
    assert!(approx(lin_z as f64, 2.0, 1e-3), "linear_single z = {lin_z}");
    let step = sample_cpm_animation(&p, &make("no_interpolate"), 250.0);
    assert!(approx(step.get(&sid).expect("pose").pos_delta[2] as f64, 0.0, 1e-4), "step must hold frame 0");
    let trig = sample_cpm_animation(&p, &make("trig_single"), 250.0);
    let tz = trig.get(&sid).expect("pose").pos_delta[2];
    // trig_single: v = 0.5 / 2 * 1 = 0.25 -> sin(0.25 * PI/2) * 8.
    assert!(approx(tz as f64, 8.0 * (0.25 * std::f64::consts::FRAC_PI_2).sin(), 1e-3), "trig_single z = {tz}");
    // Default interpolator when the field is absent is poly_loop.
    let mut missing = make("linear_single");
    missing.as_object_mut().expect("object").remove("interpolator");
    let dflt = sample_cpm_animation(&p, &missing, 250.0);
    let poly = sample_cpm_animation(&p, &make("poly_loop"), 250.0);
    assert!(approx(
        dflt.get(&sid).expect("pose").pos_delta[2] as f64,
        poly.get(&sid).expect("pose").pos_delta[2] as f64,
        1e-5
    ));
    let _ = &mut p;
}

fn extrude_project() -> (Project, String) {
    let mut p = Project::default();
    p.texture_width = 64;
    p.texture_height = 64;
    p.textures.push(Texture::blank("skin", "skin", 64, 64));
    let tid = p.textures[0].uuid.clone();
    let cid = new_uuid();
    let mut cube = Cube::new(cid.clone(), "slab", [0.0, 0.0, 0.0], [4.0, 2.0, 1.0]);
    cube.extrude = true;
    cube.extrude_data = Some((1, 2, 64));
    for f in &mut cube.faces {
        *f = Face { texture: Some(tid.clone()), enabled: true, ..Face::new([0.0; 4]) };
    }
    p.cubes.push(cube);
    p.root.push(Node::Cube(cid.clone()));
    (p, cid)
}

#[test]
fn extrude_cube_renders_six_quad_slab_with_edge_uvs() {
    let (p, _) = extrude_project();
    let mesh = build_scene_mesh(&p, None, None, None, glam::Vec3::new(0.0, 0.0, 10.0), false);
    // The extruded cube replaces the six regular faces with a 6-quad slab:
    // 24 vertices / 36 indices in each of the opaque and translucent buffers.
    assert_eq!(mesh.opaque.vertices.len(), 24);
    assert_eq!(mesh.opaque.indices.len(), 36);
    assert_eq!(mesh.translucent.vertices.len(), 24);
    let v = &mesh.opaque.vertices;
    // Front (south, +Z): rect = u*ts .. +ceil(w*ts), v*ts .. +ceil(h*ts) in pixels,
    // normalised by the texture pixel size (64).
    let dx = 4.0 * 64.0f32; // 256 px
    let dy = 2.0 * 64.0f32; // 128 px
    let tx0 = 64.0f32;
    let ty0 = 128.0f32;
    assert!((v[0].uv[0] - tx0 / 64.0).abs() < 1e-5 && (v[0].uv[1] - ty0 / 64.0).abs() < 1e-5);
    assert!((v[1].uv[0] - (tx0 + dx) / 64.0).abs() < 1e-5 && (v[1].uv[1] - ty0 / 64.0).abs() < 1e-5);
    assert!((v[2].uv[0] - tx0 / 64.0).abs() < 1e-5 && (v[2].uv[1] - (ty0 + dy) / 64.0).abs() < 1e-5);
    assert!((v[3].uv[0] - (tx0 + dx) / 64.0).abs() < 1e-5 && (v[3].uv[1] - (ty0 + dy) / 64.0).abs() < 1e-5);
    assert_eq!(v[0].pos, [0.0, 2.0, 1.0]);
    assert_eq!(v[3].pos, [4.0, 0.0, 1.0]);
    // Back (-Z) is mirrored horizontally.
    assert!((v[4].uv[0] - (tx0 + dx) / 64.0).abs() < 1e-5);
    assert!((v[5].uv[0] - tx0 / 64.0).abs() < 1e-5);
    assert!((v[4].normal[2] + 1.0).abs() < 1e-6);
    // West wall: constant u at the first texel column centre, normal -X.
    for k in 0..4 {
        assert!((v[8 + k].uv[0] - (tx0 + 0.5) / 64.0).abs() < 1e-5, "west uv u");
        assert!((v[8 + k].normal[0] + 1.0).abs() < 1e-6);
    }
    // East wall: last texel column centre, normal +X.
    for k in 0..4 {
        assert!((v[12 + k].uv[0] - (tx0 + dx - 0.5) / 64.0).abs() < 1e-5, "east uv u");
        assert!((v[12 + k].normal[0] - 1.0).abs() < 1e-6);
    }
    // Top wall: top texel row centre, normal +Y.
    for k in 0..4 {
        assert!((v[16 + k].uv[1] - (ty0 + 0.5) / 64.0).abs() < 1e-5, "up uv v");
        assert!((v[16 + k].normal[1] - 1.0).abs() < 1e-6);
    }
    // Bottom wall: bottom texel row centre, normal -Y.
    for k in 0..4 {
        assert!((v[20 + k].uv[1] - (ty0 + dy - 0.5) / 64.0).abs() < 1e-5, "down uv v");
        assert!((v[20 + k].normal[1] + 1.0).abs() < 1e-6);
    }
}

#[test]
fn extrude_uses_texture_pixel_size_not_uv_resolution() {
    // Regression: when the UV resolution differs from the texture file size
    // (CPM skinSize != png size, e.g. 4096 UV over 512 px), the slab UVs must
    // still be normalised by the PNG size.
    let (mut p, _) = extrude_project();
    p.textures[0].uv_width = 4096;
    p.textures[0].uv_height = 4096;
    let mesh = build_scene_mesh(&p, None, None, None, glam::Vec3::new(0.0, 0.0, 10.0), false);
    let v = &mesh.opaque.vertices;
    assert!((v[0].uv[0] - 64.0 / 64.0).abs() < 1e-5);
    assert!((v[0].uv[1] - 128.0 / 64.0).abs() < 1e-5);
}

#[test]
fn export_buffers_respect_export_flag_and_extrude() {
    let (mut p, cid) = extrude_project();
    let all = build_export_buffers(&p);
    assert_eq!(all.indices.len(), 36);
    assert_eq!(all.vertices.len(), 24);
    p.cube_mut(&cid).expect("cube").export = false;
    let none = build_export_buffers(&p);
    assert!(none.indices.is_empty());
    assert!(rustbench::render::scene::node_exported(&p, &Node::Cube(cid)).eq(&false));
}

fn parse_json(bytes: &[u8]) -> serde_json::Value {
    serde_json::from_slice(bytes).expect("valid JSON export")
}

#[test]
fn mesh_exporters_produce_consistent_files() {
    let bytes = fixture("red_base.cpmproject");
    let loaded = io::cpm::import_cpmproject(&bytes, "red_base").expect("import red_base");
    let p = &loaded.project;

    // OBJ + MTL + PNG.
    let (name, out) = export_format(p, ExportFormat::Obj, "red_base", None).expect("obj export");
    assert_eq!(name, "red_base.obj");
    let obj = String::from_utf8(out.main.clone()).expect("obj utf8");
    let nv = obj.lines().filter(|l| l.starts_with("v ")).count();
    let nt = obj.lines().filter(|l| l.starts_with("vt ")).count();
    let nn = obj.lines().filter(|l| l.starts_with("vn ")).count();
    let nf = obj.lines().filter(|l| l.starts_with("f ")).count();
    assert!(nv > 0 && nv == nt && nt == nn, "v={nv} vt={nt} vn={nn}");
    assert_eq!(nf, nv / 2, "two triangles per quad-quad vertex group");
    assert!(obj.contains("mtllib red_base.mtl"));
    assert!(obj.contains("usemtl mat_skin"));
    for line in obj.lines().filter(|l| l.starts_with("f ")) {
        for tok in line.split_whitespace().skip(1) {
            let idx: usize = tok.split('/').next().and_then(|s| s.parse().ok()).expect("face index");
            assert!(idx >= 1 && idx <= nv, "face index {idx} out of range 1..={nv}");
        }
    }
    let mtl = out.extra.iter().find(|(n, _)| n == "red_base.mtl").expect("mtl companion");
    assert!(String::from_utf8_lossy(&mtl.1).contains("map_Kd skin.png"));
    let png = out.extra.iter().find(|(n, _)| n == "skin.png").expect("png companion");
    assert_eq!(&png.1[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);

    // Binary STL.
    let (name, out) = export_format(p, ExportFormat::Stl, "red_base", None).expect("stl export");
    assert_eq!(name, "red_base.stl");
    assert!(out.extra.is_empty());
    let tris = u32::from_le_bytes([out.main[80], out.main[81], out.main[82], out.main[83]]) as usize;
    assert_eq!(out.main.len(), 84 + tris * 50);
    assert_eq!(tris, nf);

    // glTF 2.0 embedded.
    let (name, out) = export_format(p, ExportFormat::Gltf, "red_base", None).expect("gltf export");
    assert_eq!(name, "red_base.gltf");
    let gltf = parse_json(&out.main);
    assert_eq!(gltf["asset"]["version"], "2.0");
    assert_eq!(gltf["buffers"].as_array().map(|a| a.len()), Some(1));
    let uri = gltf["buffers"][0]["uri"].as_str().expect("buffer uri");
    let b64 = uri.strip_prefix("data:application/octet-stream;base64,").expect("embedded buffer");
    use base64::Engine;
    let bin = base64::engine::general_purpose::STANDARD.decode(b64).expect("base64 buffer");
    assert_eq!(bin.len() as u64, gltf["buffers"][0]["byteLength"].as_u64().expect("byteLength"));
    let views = gltf["bufferViews"].as_array().expect("bufferViews");
    for vw in views {
        let off = vw["byteOffset"].as_u64().unwrap_or(0) as usize;
        let len = vw["byteLength"].as_u64().expect("view length") as usize;
        assert!(off + len <= bin.len(), "bufferView out of bounds");
    }
    for acc in gltf["accessors"].as_array().expect("accessors") {
        let vi = acc["bufferView"].as_u64().expect("bufferView ref") as usize;
        assert!(vi < views.len());
        assert!(acc["count"].as_u64().unwrap_or(0) > 0);
    }
    let prims = gltf["meshes"][0]["primitives"].as_array().expect("primitives");
    assert!(!prims.is_empty());
    for pr in prims {
        for attr in ["POSITION", "NORMAL", "TEXCOORD_0"] {
            assert!(pr["attributes"][attr].as_u64().is_some(), "missing {attr}");
        }
        assert!(pr["material"].as_u64().is_some());
    }
    let images = gltf["images"].as_array().expect("images");
    assert_eq!(images.len(), 1);
    assert!(images[0]["uri"].as_str().unwrap_or("").starts_with("data:image/png;base64,"));
    assert_eq!(gltf["samplers"][0]["magFilter"], 9728);
    assert_eq!(gltf["textures"].as_array().map(|a| a.len()), Some(1));

    // Java Block/Item JSON.
    let (name, out) = export_format(p, ExportFormat::JavaBlock, "red_base", None).expect("java export");
    assert_eq!(name, "red_base.json");
    let java = parse_json(&out.main);
    assert_eq!(java["texture_size"], serde_json::json!([256, 256]));
    assert_eq!(java["textures"]["skin"], "skin");
    assert!(java["textures"]["particle"].is_string());
    let elements = java["elements"].as_array().expect("elements");
    assert_eq!(elements.len(), p.cubes.len());
    for el in elements {
        let from = el["from"].as_array().expect("from");
        let to = el["to"].as_array().expect("to");
        for k in 0..3 {
            assert!(from[k].as_f64().unwrap_or(1.0) <= to[k].as_f64().unwrap_or(0.0));
        }
        let faces = el["faces"].as_object().expect("faces");
        for (_, f) in faces {
            let tex = f["texture"].as_str().expect("face texture");
            assert!(tex.starts_with('#'));
            if let Some(uv) = f["uv"].as_array() {
                assert_eq!(uv.len(), 4);
            }
        }
    }

    // Bedrock geometry JSON.
    let (name, out) = export_format(p, ExportFormat::Bedrock, "red_base", None).expect("bedrock export");
    assert_eq!(name, "red_base.geo.json");
    let geo = parse_json(&out.main);
    assert_eq!(geo["format_version"], "1.12.0");
    let g = &geo["minecraft:geometry"][0];
    assert_eq!(g["description"]["identifier"], "geometry.red_base");
    assert_eq!(g["description"]["texture_width"], 256);
    let bones = g["bones"].as_array().expect("bones");
    let bcubes: usize = bones
        .iter()
        .map(|b| b["cubes"].as_array().map(|c| c.len()).unwrap_or(0))
        .sum();
    assert_eq!(bcubes, p.cubes.len());
    for b in bones {
        assert!(b["name"].as_str().map(|s| !s.is_empty()).unwrap_or(false));
        if let Some(cubes) = b["cubes"].as_array() {
            for c in cubes {
                let origin = c["origin"].as_array().expect("origin");
                let size = c["size"].as_array().expect("size");
                assert_eq!(origin.len(), 3);
                assert_eq!(size.len(), 3);
                assert!(size.iter().all(|v| v.as_f64().unwrap_or(-1.0) >= 0.0));
            }
        }
    }

    // PNG texture export.
    let (name, out) = export_format(p, ExportFormat::Image, "red_base", Some(0)).expect("png export");
    assert_eq!(name, "skin.png");
    assert_eq!(&out.main[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
}

#[test]
fn atlas_plan_shelf_packs_into_power_of_two() {
    let plan = plan_shelf(&[(32, 32), (64, 16), (16, 16)], 4096).expect("fits");
    assert!(plan.width.is_power_of_two() && plan.height.is_power_of_two());
    assert!(plan.width >= 64 && plan.width <= 128);
    // Every placement stays inside the atlas and no two rectangles overlap.
    let sizes = [(32u32, 32u32), (64, 16), (16, 16)];
    for (i, &(x, y)) in plan.placements.iter().enumerate() {
        assert!(x + sizes[i].0 <= plan.width, "rect {i} exceeds width");
        assert!(y + sizes[i].1 <= plan.height, "rect {i} exceeds height");
    }
    for i in 0..sizes.len() {
        for j in (i + 1)..sizes.len() {
            let (ax, ay) = plan.placements[i];
            let (bx, by) = plan.placements[j];
            let overlap = ax < bx + sizes[j].0
                && bx < ax + sizes[i].0
                && ay < by + sizes[j].1
                && by < ay + sizes[i].1;
            assert!(!overlap, "rects {i} and {j} overlap");
        }
    }
    // Impossible layouts fail cleanly.
    assert!(plan_shelf(&[(8192, 8192)], 4096).is_none());
    assert!(plan_shelf(&[], 4096).is_none());
}

fn solid_texture(name: &str, size: u32, color: [u8; 4]) -> Texture {
    let mut t = Texture::blank(name, name, size, size);
    t.uv_width = size;
    t.uv_height = size;
    t.rgba = color.iter().copied().cycle().take((size * size * 4) as usize).collect();
    t
}

#[test]
fn atlas_packing_blits_pixels_and_remaps_box_and_face_uvs() {
    let mut p = Project::default();
    p.texture_width = 16;
    p.texture_height = 16;
    let t1 = solid_texture("one", 16, [255, 0, 0, 255]);
    let t2 = solid_texture("two", 16, [0, 255, 0, 255]);
    let (id1, id2) = (t1.uuid.clone(), t2.uuid.clone());
    p.textures.push(t1);
    p.textures.push(t2);

    // Box-UV cube sampling texture 1, with a mirrored box UV.
    let cid1 = new_uuid();
    let mut box_cube = Cube::new(cid1.clone(), "box", [0.0, 0.0, 0.0], [2.0, 2.0, 2.0]);
    box_cube.box_uv = true;
    box_cube.uv_offset = [1.0, 2.0];
    for f in &mut box_cube.faces {
        f.texture = Some(id1.clone());
        f.enabled = true;
    }
    let old_box_uvs = box_cube.effective_uvs();
    p.cubes.push(box_cube);
    p.root.push(Node::Cube(cid1.clone()));

    // Per-face cube sampling texture 2 on the north face.
    let cid2 = new_uuid();
    let mut pf_cube = Cube::new(cid2.clone(), "pf", [4.0, 0.0, 0.0], [6.0, 2.0, 2.0]);
    pf_cube.box_uv = false;
    pf_cube.faces[0].uv = [1.0, 2.0, 5.0, 6.0];
    pf_cube.faces[0].texture = Some(id2.clone());
    pf_cube.faces[0].enabled = true;
    p.cubes.push(pf_cube);
    p.root.push(Node::Cube(cid2.clone()));

    let info = pack_project_atlas(&mut p, 4096).expect("atlas packs");
    assert_eq!(info.texture_count, 2);
    assert_eq!(info.cube_count, 2);
    assert_eq!(p.textures.len(), 1);
    let atlas = &p.textures[0];
    assert_eq!(atlas.name, "atlas");
    assert!(atlas.width.is_power_of_two() && atlas.height.is_power_of_two());
    assert_eq!(atlas.rgba.len(), (atlas.width * atlas.height * 4) as usize);
    assert_eq!(p.texture_width, atlas.width);
    assert_eq!(p.texture_height, atlas.height);
    // The atlas contains both source colours (red from texture 1, green from 2).
    let has_px = |rgba: &[u8], c: [u8; 4]| rgba.chunks_exact(4).any(|px| px == c);
    assert!(has_px(&atlas.rgba, [255, 0, 0, 255]), "red pixels blitted");
    assert!(has_px(&atlas.rgba, [0, 255, 0, 255]), "green pixels blitted");

    // The box-UV cube became a per-face cube pointing at the atlas. Its UV
    // rects equal the old rects shifted by the placement of texture 1.
    let plan = plan_shelf(&[(16, 16), (16, 16)], 4096).expect("plan");
    let (ox1, oy1) = plan.placements[0];
    let (ox2, oy2) = plan.placements[1];
    let bc = p.cube(&cid1).expect("box cube");
    assert!(!bc.box_uv);
    assert!(!bc.mirror_uv);
    for fi in 0..6 {
        assert_eq!(bc.faces[fi].texture.as_deref(), Some(atlas.uuid.as_str()));
        let old = old_box_uvs[fi];
        let want = [ox1 as f32 + old[0], oy1 as f32 + old[1], ox1 as f32 + old[2], oy1 as f32 + old[3]];
        for k in 0..4 {
            assert!((bc.faces[fi].uv[k] - want[k]).abs() < 1e-4, "face {fi} uv[{k}]");
        }
    }
    let pc = p.cube(&cid2).expect("pf cube");
    assert_eq!(pc.faces[0].texture.as_deref(), Some(atlas.uuid.as_str()));
    let want = [ox2 as f32 + 1.0, oy2 as f32 + 2.0, ox2 as f32 + 5.0, oy2 as f32 + 6.0];
    for k in 0..4 {
        assert!((pc.faces[0].uv[k] - want[k]).abs() < 1e-4, "pf uv[{k}]");
    }
    assert!(pc.faces[1].texture.is_none());

    // Single-texture projects are left alone; too-large ones fail cleanly.
    let mut solo = Project::default();
    solo.textures.push(solid_texture("solo", 8, [1, 2, 3, 255]));
    assert!(pack_project_atlas(&mut solo, 4096).is_none());
    assert_eq!(solo.textures.len(), 1);
}

#[test]
fn exporters_handle_ezy_fixture_and_format_parsing() {
    let bytes = fixture("ezy_model.cpmproject");
    let loaded = io::cpm::import_cpmproject(&bytes, "ezy_Model").expect("import ezy_model");
    let p = &loaded.project;
    for fmt in ExportFormat::ALL {
        let (name, out) = export_format(p, fmt, "ezy", Some(0)).expect("export ezy");
        assert!(!out.main.is_empty(), "{name} empty");
    }
    // glTF with per-face cubes and multiple materials still validates as JSON
    // and every accessor resolves.
    let (_, out) = export_format(p, ExportFormat::Gltf, "ezy", None).expect("gltf");
    let gltf = parse_json(&out.main);
    assert!(!gltf["meshes"][0]["primitives"].as_array().expect("prims").is_empty());
    // OBJ writes one vt per vertex.
    let (_, out) = export_format(p, ExportFormat::Obj, "ezy", None).expect("obj");
    let obj = String::from_utf8(out.main).expect("utf8");
    let nv = obj.lines().filter(|l| l.starts_with("v ")).count();
    let nt = obj.lines().filter(|l| l.starts_with("vt ")).count();
    assert!(nv > 0);
    assert_eq!(nv, nt);
    // Registries.
    for fmt in ExportFormat::ALL {
        assert_eq!(ExportFormat::from_id(fmt.id()), Some(fmt));
    }
    assert_eq!(ExportFormat::from_id("GLB"), Some(ExportFormat::Gltf));
    assert_eq!(ExportFormat::from_id("nope"), None);
}
