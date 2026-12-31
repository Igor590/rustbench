//! CPM round-trip and conversion fidelity tests against real fixtures.

use rustbench::io;
use rustbench::model::{Node, Project};

fn fixture(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("missing fixture {}: {e}", path.display()))
}

fn approx(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

fn cmp_projects(label: &str, a: &Project, b: &Project, diffs: &mut Vec<String>) {
    let mut d = |msg: String| {
        if diffs.len() < 80 {
            diffs.push(format!("[{label}] {msg}"));
        }
    };
    if a.cubes.len() != b.cubes.len() {
        d(format!("cube count {} vs {}", a.cubes.len(), b.cubes.len()));
        return;
    }
    if a.groups.len() != b.groups.len() {
        d(format!("group count {} vs {}", a.groups.len(), b.groups.len()));
    }
    if a.root.len() != b.root.len() {
        d(format!("root count {} vs {}", a.root.len(), b.root.len()));
    }
    // Outliner structure: compare names in walk order.
    let wa: Vec<String> = a
        .walk()
        .into_iter()
        .map(|(n, chain)| {
            let name = match &n {
                Node::Cube(id) => a.cube(id).map(|c| format!("cube:{}", c.name)).unwrap_or_default(),
                Node::Group(id) => a.group(id).map(|g| format!("group:{}", g.name)).unwrap_or_default(),
            };
            format!("{}@{}", name, chain.len())
        })
        .collect();
    let wb: Vec<String> = b
        .walk()
        .into_iter()
        .map(|(n, chain)| {
            let name = match &n {
                Node::Cube(id) => b.cube(id).map(|c| format!("cube:{}", c.name)).unwrap_or_default(),
                Node::Group(id) => b.group(id).map(|g| format!("group:{}", g.name)).unwrap_or_default(),
            };
            format!("{}@{}", name, chain.len())
        })
        .collect();
    if wa != wb {
        for (i, (x, y)) in wa.iter().zip(wb.iter()).enumerate() {
            if x != y {
                d(format!("outliner walk mismatch at {i}: {x} vs {y}"));
                break;
            }
        }
        if wa.len() != wb.len() {
            d(format!("walk len {} vs {}", wa.len(), wb.len()));
        }
    }
    for (i, (ca, cb)) in a.cubes.iter().zip(b.cubes.iter()).enumerate() {
        for k in 0..3 {
            if !approx(ca.from[k], cb.from[k], 0.02) || !approx(ca.to[k], cb.to[k], 0.02) {
                d(format!("cube {i} '{}' bounds {:?}..{:?} vs {:?}..{:?}", ca.name, ca.from, ca.to, cb.from, cb.to));
                break;
            }
            if !approx(ca.rotation[k], cb.rotation[k], 0.02) {
                d(format!("cube {i} '{}' rotation {:?} vs {:?}", ca.name, ca.rotation, cb.rotation));
                break;
            }
        }
        if !approx(ca.inflate, cb.inflate, 0.011) {
            d(format!("cube {i} '{}' inflate {} vs {}", ca.name, ca.inflate, cb.inflate));
        }
        if ca.box_uv != cb.box_uv {
            d(format!("cube {i} '{}' box_uv {} vs {}", ca.name, ca.box_uv, cb.box_uv));
        }
        if ca.glow != cb.glow {
            d(format!("cube {i} '{}' glow {} vs {}", ca.name, ca.glow, cb.glow));
        }
        if ca.recolor.is_some() != cb.recolor.is_some() {
            d(format!("cube {i} '{}' recolor {:?} vs {:?}", ca.name, ca.recolor, cb.recolor));
        }
        if ca.extrude != cb.extrude {
            d(format!("cube {i} '{}' extrude {} vs {}", ca.name, ca.extrude, cb.extrude));
        }
        // CPM only stores `mirror` for box-UV cubes. Forced per-face cubes bake the
        // mirroring into their UV rects on import, so the flag itself is not round-tripped;
        // the effective UVs below still have to match exactly.
        if ca.box_uv && cb.box_uv && ca.mirror_uv != cb.mirror_uv {
            d(format!("cube {i} '{}' mirror_uv {} vs {}", ca.name, ca.mirror_uv, cb.mirror_uv));
        }
        if ca.visibility != cb.visibility {
            d(format!("cube {i} '{}' visibility {} vs {}", ca.name, ca.visibility, cb.visibility));
        }
        let ua = ca.effective_uvs();
        let ub = cb.effective_uvs();
        for f in 0..6 {
            for k in 0..4 {
                if !approx(ua[f][k], ub[f][k], 0.51) {
                    d(format!(
                        "cube {i} '{}' face {f} uv {:?} vs {:?} (box_uv {} / {})",
                        ca.name, ua[f], ub[f], ca.box_uv, cb.box_uv
                    ));
                    break;
                }
            }
            let face_has_uv = ua[f].iter().any(|v| v.abs() > 1e-4);
            if face_has_uv && ca.faces[f].rotation.rem_euclid(360) != cb.faces[f].rotation.rem_euclid(360) {
                d(format!(
                    "cube {i} '{}' face {f} rotation {} vs {}",
                    ca.name, ca.faces[f].rotation, cb.faces[f].rotation
                ));
            }
        }
    }
    for (i, (ga, gb)) in a.groups.iter().zip(b.groups.iter()).enumerate() {
        for k in 0..3 {
            if !approx(ga.origin[k], gb.origin[k], 0.02) {
                d(format!("group {i} '{}' origin {:?} vs {:?}", ga.name, ga.origin, gb.origin));
                break;
            }
            if !approx(ga.rotation[k], gb.rotation[k], 0.02) {
                d(format!("group {i} '{}' rotation {:?} vs {:?}", ga.name, ga.rotation, gb.rotation));
                break;
            }
        }
        if ga.hidden != gb.hidden {
            d(format!("group {i} '{}' hidden {} vs {}", ga.name, ga.hidden, gb.hidden));
        }
        if ga.disable_vanilla_anim != gb.disable_vanilla_anim {
            d(format!("group {i} '{}' dva {} vs {}", ga.name, ga.disable_vanilla_anim, gb.disable_vanilla_anim));
        }
        if ga.copy_transform.is_some() != gb.copy_transform.is_some() {
            d(format!("group {i} '{}' copy_transform presence differs", ga.name));
        }
    }
    if a.cpm.skin_type != b.cpm.skin_type {
        d(format!("skin_type {} vs {}", a.cpm.skin_type, b.cpm.skin_type));
    }
    if a.cpm.hide_head_if_skull != b.cpm.hide_head_if_skull {
        d(format!("hide_head_if_skull differs"));
    }
    if a.cpm.remove_armor_offset != b.cpm.remove_armor_offset {
        d(format!("remove_armor_offset differs"));
    }
    if a.texture_width != b.texture_width || a.texture_height != b.texture_height {
        d(format!("resolution {}x{} vs {}x{}", a.texture_width, a.texture_height, b.texture_width, b.texture_height));
    }
    if a.cpm.animations.len() != b.cpm.animations.len() {
        d(format!("animations {} vs {}", a.cpm.animations.len(), b.cpm.animations.len()));
    }
}

fn assert_clean(label: &str, diffs: Vec<String>) {
    if !diffs.is_empty() {
        panic!("{label}: {} differences:\n{}", diffs.len(), diffs.join("\n"));
    }
}

#[test]
fn cpm_roundtrip_preserves_geometry_and_effects() {
    for name in ["ezy_model.cpmproject", "red_base.cpmproject"] {
        let bytes = fixture(name);
        let a = io::cpm::import_cpmproject(&bytes, "a").expect("import original");
        let (zip, warnings) = io::cpm::export_cpmproject(&a.project);
        let b = io::cpm::import_cpmproject(&zip, "b").expect("import roundtrip");
        let mut diffs = Vec::new();
        cmp_projects(name, &a.project, &b.project, &mut diffs);
        for w in &warnings {
            diffs.push(format!("unexpected warning: {w}"));
        }
        assert_clean(name, diffs);

        // A second round trip must be a fixed point (idempotent).
        let (zip2, _) = io::cpm::export_cpmproject(&b.project);
        let c = io::cpm::import_cpmproject(&zip2, "c").expect("import roundtrip 2");
        let mut diffs2 = Vec::new();
        cmp_projects(&format!("{name}#2"), &b.project, &c.project, &mut diffs2);
        assert_clean(&format!("{name} second round trip"), diffs2);
    }
}

#[test]
fn cpm_to_bbmodel_to_cpm_roundtrip() {
    for name in ["ezy_model.cpmproject", "red_base.cpmproject"] {
        let bytes = fixture(name);
        let a = io::cpm::import_cpmproject(&bytes, "a").expect("import original");
        let text = io::bbmodel::export_bbmodel(&a.project).expect("export bbmodel");
        let bb = io::bbmodel::import_bbmodel(text.as_bytes(), "bb").expect("import bbmodel");
        assert_eq!(bb.project.format.id(), "cpm");
        let mut diffs = Vec::new();
        cmp_projects(&format!("{name}->bbmodel"), &a.project, &bb.project, &mut diffs);
        assert_clean(&format!("{name} cpm->bbmodel"), diffs);

        let (zip, _) = io::cpm::export_cpmproject(&bb.project);
        let c = io::cpm::import_cpmproject(&zip, "c").expect("re-import cpm");
        let mut diffs2 = Vec::new();
        cmp_projects(&format!("{name}->bbmodel->cpm"), &a.project, &c.project, &mut diffs2);
        assert_clean(&format!("{name} cpm->bbmodel->cpm"), diffs2);
    }
}

#[test]
fn red_base_fixture_preserves_all_cubes() {
    let bytes = fixture("red_base.cpmproject");
    let a = io::cpm::import_cpmproject(&bytes, "red - BASE").expect("import red base");
    let p = &a.project;
    assert_eq!(p.cubes.len(), 133);
    assert_eq!(p.groups.len(), 139);
    assert_eq!(p.root.len(), 6);
    assert_eq!((p.texture_width, p.texture_height), (256, 256));
    assert_eq!(p.textures.len(), 1);
    let tex = &p.textures[0];
    assert_eq!((tex.width, tex.height), (512, 512));
    assert!(p.cpm.animations.is_empty());
    // 21 cubes carry explicit faceUV; zero-thickness / sub-pixel cubes are forced to
    // per-face UV by the importer as well, leaving 60 box-UV cubes.
    assert_eq!(p.cubes.iter().filter(|c| c.box_uv).count(), 60);
    assert_eq!(p.cubes.iter().filter(|c| !c.box_uv).count(), 73);
    assert_eq!(p.cubes.iter().filter(|c| c.mirror_uv).count(), 33);
    // Root part ids and CPM flags survive the import.
    let roots: Vec<&str> = p
        .root
        .iter()
        .filter_map(|n| match n {
            Node::Group(id) => p.group(id).map(|g| g.name.as_str()),
            Node::Cube(_) => None,
        })
        .collect();
    assert_eq!(roots, vec!["head", "body", "left_arm", "right_arm", "left_leg", "right_leg"]);
    assert!(p.cpm.hide_head_if_skull);
    assert!(p.cpm.remove_armor_offset);
    assert!(!p.cpm.remove_bed_offset);
    assert!(!p.cpm.invis_glow);
    // Blockbench uniquifies duplicated CPM names on import (cube, cube1, cube2, ...).
    let names: std::collections::HashSet<&str> = p.cubes.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names.len(), p.cubes.len(), "cube names must be unique after import");
    assert!(names.contains("cabelofrente"));
    let groups: Vec<&str> = p.groups.iter().map(|g| g.name.as_str()).collect();
    assert!(groups.contains(&"glasses"));
    assert!(groups.contains(&"sombrancelha"));
}

#[test]
fn exported_zip_layout_matches_cpm() {
    let bytes = fixture("ezy_model.cpmproject");
    let a = io::cpm::import_cpmproject(&bytes, "a").expect("import original");
    let (zip, _) = io::cpm::export_cpmproject(&a.project);
    let mut ar = zip::ZipArchive::new(std::io::Cursor::new(zip)).expect("valid zip");
    let names: Vec<String> = (0..ar.len()).map(|i| ar.by_index(i).expect("entry").name().unwrap_or_default().to_string()).collect();
    for required in ["config.json", "description.json", "skin.png"] {
        assert!(names.iter().any(|n| n == required), "missing {required} in {names:?}");
    }
    assert_eq!(names.iter().filter(|n| n.starts_with("animations/")).count(), a.project.cpm.animations.len());
    // Config must carry the CPM schema fields the CPM editor reads.
    let mut cfg = String::new();
    use std::io::Read;
    ar.by_name("config.json").expect("config").read_to_string(&mut cfg).expect("read config");
    let v: serde_json::Value = serde_json::from_str(&cfg).expect("config json");
    for key in ["version", "elements", "skinType", "scaling", "hideHeadIfSkull", "removeArmorOffset", "scalingEx", "firstPersonHand", "removeBedOffset", "enableInvisGlow", "textures", "skinSize"] {
        assert!(v.get(key).is_some(), "config.json missing key {key}");
    }
    assert_eq!(v["skinSize"]["x"], 4096);
    assert_eq!(v["skinSize"]["y"], 4096);
    let els = v["elements"].as_array().expect("elements");
    assert_eq!(els.len(), 6);
    assert_eq!(els[0]["id"], "head");
    assert_eq!(els[0]["show"], false);
    assert_eq!(els[0]["showInEditor"], true);
}

#[test]
fn ezy_model_fixture_preserves_geometry_animations_and_effects() {
    let bytes = fixture("ezy_model.cpmproject");
    let res = io::cpm::import_cpmproject(&bytes, "ezy_Model").expect("import ezy model");
    assert!(res.warnings.is_empty(), "unexpected warnings: {:?}", res.warnings);
    let p = &res.project;
    assert_eq!(p.cubes.len(), 100);
    assert_eq!(p.groups.len(), 106);
    assert_eq!(p.root.len(), 6);
    assert_eq!((p.texture_width, p.texture_height), (4096, 4096));
    assert_eq!(p.textures.len(), 1);
    let tex = &p.textures[0];
    assert_eq!((tex.width, tex.height), (512, 512));
    assert_eq!((tex.uv_width, tex.uv_height), (4096, 4096));
    // All 14 animation files parse, including the one whose JSON contains a
    // legacy single-byte accented character in the layer name.
    assert_eq!(p.cpm.animations.len(), 14);
    let names: Vec<&str> = p
        .cpm
        .animations
        .iter()
        .filter_map(|(_, v)| v.get("name").and_then(|n| n.as_str()))
        .collect();
    assert!(names.contains(&"p"));
    assert!(names.contains(&"respirar"));
    assert!(names.iter().any(|n| n.contains("Cabe")), "layer animation name decoded: {names:?}");
    let biggest = p
        .cpm
        .animations
        .iter()
        .max_by_key(|(_, v)| v.get("frames").and_then(|f| f.as_array()).map(|a| a.len()).unwrap_or(0))
        .expect("animations");
    assert_eq!(biggest.1["frames"].as_array().map(|a| a.len()), Some(54));
    // CPM effects used by this model survive import.
    assert_eq!(p.cubes.iter().filter(|c| c.glow).count(), 2);
    assert_eq!(p.cubes.iter().filter(|c| c.recolor.is_some()).count(), 3);
    assert_eq!(p.groups.iter().filter(|g| g.item_renderer.is_some()).count(), 3);
    assert_eq!(p.cubes.iter().filter(|c| !c.box_uv).count(), 100);
    let roots: Vec<&str> = p
        .root
        .iter()
        .filter_map(|n| match n {
            Node::Group(id) => p.group(id).map(|g| g.name.as_str()),
            Node::Cube(_) => None,
        })
        .collect();
    assert_eq!(roots, vec!["head", "body", "left_arm", "right_arm", "left_leg", "right_leg"]);
    let unique: std::collections::HashSet<&str> = p.cubes.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(unique.len(), p.cubes.len(), "cube names must be unique after import");
}

#[test]
fn fresh_cpm_project_roundtrips() {
    let p = Project::new_cpm("starter");
    let (zip, warnings) = io::cpm::export_cpmproject(&p);
    assert!(warnings.is_empty(), "warnings: {warnings:?}");
    let loaded = io::cpm::import_cpmproject(&zip, "starter").expect("import starter");
    assert_eq!(loaded.project.cubes.len(), 6);
    assert_eq!(loaded.project.root.len(), 6);
    let names: Vec<String> = loaded.project.cubes.iter().map(|c| c.name.clone()).collect();
    assert_eq!(names, vec!["head", "body", "left_arm", "right_arm", "left_leg", "right_leg"]);
    let head = &loaded.project.cubes[0];
    assert_eq!(head.size(), [8.0, 8.0, 8.0]);
    assert_eq!(head.uv_offset, [0.0, 0.0]);
    let body = &loaded.project.cubes[1];
    assert_eq!(body.size(), [8.0, 12.0, 4.0]);
    assert_eq!(body.uv_offset, [16.0, 16.0]);
    // Layout matches the CPM plugin's ProjectGenerator: feet at y=0, head on top.
    assert_eq!(head.from, [-4.0, 24.0, -4.0]);
    assert_eq!(head.to, [4.0, 32.0, 4.0]);
    assert_eq!(body.from, [-4.0, 12.0, -2.0]);
    assert_eq!(body.to, [4.0, 24.0, 2.0]);
    // CPM's left arm (x=+5 in CPM space) lands on Blockbench -X, like the plugin.
    let larm = &loaded.project.cubes[2];
    assert_eq!(larm.size(), [4.0, 12.0, 4.0]);
    assert_eq!(larm.from, [-8.0, 12.0, -2.0]);
    let rarm = &loaded.project.cubes[3];
    assert_eq!(rarm.from, [4.0, 12.0, -2.0]);
}
