//! CPM-native animation tests: editor classification (`AnimationsLoaderV1`),
//! value-layer / state-driven remapping (`EditorAnim.animate` + `dynamic_step`),
//! animated texture compositing (`AnimatedTexture`) and keyframe defaults.

use rustbench::anim::{
    AnimatedRegion, CpmAnimKind, anim_meta, animated_regions, apply_animated_regions, dynamic_step,
};
use rustbench::app::{RustbenchApp, sample_cpm_animation_with_param};
use rustbench::io;
use rustbench::model::{Node, Project};
use rustbench::ui::animations::describe;
use serde_json::json;

fn component_at(app: &RustbenchApp, ai: usize, fi: usize, sid: i64) -> Option<serde_json::Value> {
    app.project
        .cpm
        .animations
        .get(ai)?
        .1
        .get("frames")?
        .as_array()?
        .get(fi)?
        .get("components")?
        .as_array()?
        .iter()
        .find(|c| c.get("storeID").and_then(|v| v.as_i64()) == Some(sid))
        .cloned()
}

fn fixture_animations() -> Vec<(String, serde_json::Value)> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ezy_model.cpmproject");
    let bytes = std::fs::read(&path).expect("read fixture");
    let loaded = io::cpm::import_cpmproject(&bytes, "ezy_model.cpmproject").expect("import fixture");
    loaded.project.cpm.animations
}

#[test]
fn classifies_gesture_name_prefixes_like_cpm() {
    let layer = anim_meta("g_Hat_uuid.json", &json!({"name": "$layer$Hat", "duration": 400, "additive": true}));
    assert_eq!(layer.kind, CpmAnimKind::Layer);
    assert_eq!(layer.display_name, "Hat");
    assert_eq!(layer.raw_name, "$layer$Hat");
    assert!(layer.additive);
    assert_eq!(layer.badge(), "LAYER");
    assert!(!layer.is_dynamic());
    // Loader defaults (AnimationsLoaderV1.loadAnimation).
    assert_eq!(layer.priority, 0);
    assert_eq!(layer.order, 0);
    assert_eq!(layer.layer_default, 0.0);
    assert_eq!(layer.max_value, 100);
    assert!(layer.layer_controlled);
    assert!(layer.interpolate_value);
    assert!(!layer.looping);
    assert!(!layer.command);
    assert!(!layer.must_finish);
    assert!(!layer.hidden);
    assert!(!layer.is_property);
    assert_eq!(layer.group, None);

    let vl = anim_meta(
        "g_Blink_uuid.json",
        &json!({
            "name": "$value$Blink", "maxValue": 0, "layerDefault": 0.25,
            "layerControlled": false, "interpolateVal": false
        }),
    );
    assert_eq!(vl.kind, CpmAnimKind::ValueLayer);
    assert_eq!(vl.display_name, "Blink");
    assert_eq!(vl.layer_default, 0.25);
    assert_eq!(vl.max_value, 0);
    assert_eq!(vl.value_max(), 255, "CPM treats maxValue 0 as 255");
    assert!(!vl.layer_controlled);
    assert!(!vl.interpolate_value);
    assert!(vl.is_dynamic());
    assert_eq!(vl.badge(), "VALUE LAYER");

    let pre = anim_meta("g_Setup_uuid.json", &json!({"name": "$pre$Startup"}));
    assert_eq!(pre.kind, CpmAnimKind::Setup);
    assert_eq!(pre.display_name, "Startup");
    assert!(pre.kind.is_staged());
    let post = anim_meta("g_Finish_uuid.json", &json!({"name": "$post$Cooldown"}));
    assert_eq!(post.kind, CpmAnimKind::Finish);
    assert_eq!(post.display_name, "Cooldown");

    let gesture = anim_meta(
        "g_Wave_uuid.json",
        &json!({
            "name": "Wave", "command": true, "mustFinish": true, "hidden": true,
            "isProperty": true, "priority": 7, "order": 3, "group": "Emotes"
        }),
    );
    assert_eq!(gesture.kind, CpmAnimKind::Gesture);
    assert_eq!(gesture.display_name, "Wave");
    assert!(gesture.command);
    assert!(gesture.must_finish);
    assert!(gesture.hidden);
    assert!(gesture.is_property);
    assert_eq!(gesture.priority, 7);
    assert_eq!(gesture.order, 3);
    assert_eq!(gesture.group.as_deref(), Some("Emotes"));
    assert_eq!(gesture.badge(), "GESTURE");

    let empty_group = anim_meta("g_Wave_uuid.json", &json!({"name": "Wave", "group": ""}));
    assert_eq!(empty_group.group, None, "empty group string is omitted");
}

#[test]
fn classifies_file_prefixes_poses_and_custom_poses() {
    let pose = anim_meta("v_global_p_887e34b1-a72b-4ccd-ac8c-f6c8b7c933f6.json", &json!({"name": "p"}));
    assert_eq!(pose.kind, CpmAnimKind::Pose);
    assert_eq!(pose.pose, Some("global"));
    assert_eq!(pose.display_name, "p");
    assert!(!pose.dynamic_pose);
    assert_eq!(pose.badge(), "POSE · GLOBAL");

    // Prefix matching uses VanillaPose enum order with `starts_with`.
    let sneak_walk = anim_meta("v_sneak_walk__ac3f42c2-046f-4158-83d0-56c4d7d4b631.json", &json!({}));
    assert_eq!(sneak_walk.pose, Some("sneak_walk"));
    assert_eq!(sneak_walk.display_name, "sneak_walk", "fallback strips trailing UUID");
    let climbing = anim_meta("v_climbing_on_ladder__bd0feb7d-ef94-4da8-b2c2-1021970ed6f3.json", &json!({}));
    assert_eq!(climbing.pose, Some("climbing_on_ladder"));
    assert!(!climbing.dynamic_pose);

    // State-driven VanillaPoses (hasStateGetter in CPM).
    for (file, expected) in [
        ("v_bow_right__690b8007-0526-4555-aa71-60cb87eb466e.json", "bow_right"),
        ("v_bow_left__c62ab4b2-1cdf-48a2-ba5c-4ecc80f2f3e5.json", "bow_left"),
        ("v_punch_left__x.json", "punch_left"),
        ("v_punch_right__x.json", "punch_right"),
        ("v_crossbow_ch_left__x.json", "crossbow_ch_left"),
        ("v_crossbow_ch_right__x.json", "crossbow_ch_right"),
        ("v_speaking__x.json", "speaking"),
        ("v_health__x.json", "health"),
        ("v_hunger__x.json", "hunger"),
        ("v_air__x.json", "air"),
        ("v_light__x.json", "light"),
        ("v_head_rotation_yaw__x.json", "head_rotation_yaw"),
        ("v_head_rotation_pitch__x.json", "head_rotation_pitch"),
    ] {
        let m = anim_meta(file, &json!({}));
        assert_eq!(m.pose, Some(expected), "{file}");
        assert!(m.dynamic_pose, "{file} should be state-driven");
        assert!(m.is_dynamic(), "{file}");
        assert_eq!(m.kind, CpmAnimKind::Pose);
    }
    // Non-state-driven poses stay clock-driven.
    for (file, expected) in [
        ("v_crossbow_left__x.json", "crossbow_left"),
        ("v_standing__x.json", "standing"),
        ("v_in_gui__x.json", "in_gui"),
    ] {
        let m = anim_meta(file, &json!({}));
        assert_eq!(m.pose, Some(expected), "{file}");
        assert!(!m.dynamic_pose, "{file}");
    }

    let custom = anim_meta("c_Wave_uuid.json", &json!({"name": "Wave"}));
    assert_eq!(custom.kind, CpmAnimKind::CustomPose);
    assert_eq!(custom.display_name, "Wave");
    assert_eq!(custom.badge(), "CUSTOM POSE");

    let unknown = anim_meta("x_misc.json", &json!({"name": "misc"}));
    assert_eq!(unknown.kind, CpmAnimKind::Unknown);
    assert_eq!(unknown.pose, None);
}

#[test]
fn ezy_fixture_animations_classify_as_cpm_poses_and_layers() {
    let anims = fixture_animations();
    assert_eq!(anims.len(), 14, "fixture contains 14 CPM animations");
    let mut poses = 0usize;
    let mut layers = 0usize;
    let mut dynamic = 0usize;
    for (file, v) in &anims {
        let m = anim_meta(file, v);
        match m.kind {
            CpmAnimKind::Pose => {
                poses += 1;
                assert!(m.pose.is_some(), "{file} should match a VanillaPose");
                if m.dynamic_pose {
                    dynamic += 1;
                }
            }
            CpmAnimKind::Layer => {
                layers += 1;
                assert!(m.display_name == "Cabeça" || m.display_name == "Serio", "{}", m.display_name);
                assert!(m.additive, "fixture layers are additive");
            }
            other => panic!("unexpected kind {other:?} for {file}"),
        }
    }
    assert_eq!(poses, 12);
    assert_eq!(layers, 2);
    assert_eq!(dynamic, 2, "bow_left and bow_right are state-driven");

    let find = |fragment: &str| {
        anims
            .iter()
            .find(|(f, _)| f.contains(fragment))
            .map(|(f, v)| anim_meta(f, v))
            .unwrap_or_else(|| panic!("animation containing {fragment}"))
    };
    assert_eq!(find("v_global_p").pose, Some("global"));
    assert_eq!(find("v_global_respirar").display_name, "respirar");
    assert_eq!(find("v_global_respirar").additive, true);
    assert_eq!(find("g_Cabea").display_name, "Cabeça");
    assert_eq!(find("g_Serio").display_name, "Serio");
    assert_eq!(find("g_Cabea").kind, CpmAnimKind::Layer);

    let ui_info = describe(
        "g_Hat_x.json",
        &json!({"name": "$value$Hat", "duration": 250, "additive": true, "frames": [{"components": []}]}),
    );
    assert_eq!(ui_info.name, "Hat");
    assert_eq!(ui_info.meta.kind, CpmAnimKind::ValueLayer);
    assert_eq!(ui_info.duration, 250.0);
    assert_eq!(ui_info.frames, 1);
    assert!(ui_info.additive);
}

#[test]
fn dynamic_step_matches_cpm_remap() {
    assert!((dynamic_step(0.0, 4) - 0.0).abs() < 1e-9);
    // (int)(0.5 * 1000) % 1001 / 1001 * frames
    assert!((dynamic_step(0.5, 4) - 500.0 / 1001.0 * 4.0).abs() < 1e-6);
    assert!((dynamic_step(1.0, 4) - 1000.0 / 1001.0 * 4.0).abs() < 1e-6);
    assert!((dynamic_step(2.0, 3) - dynamic_step(1.0, 3)).abs() < 1e-9);
    assert!((dynamic_step(-1.0, 3) - 0.0).abs() < 1e-9);
    assert!((dynamic_step(0.3, 1) - 300.0 / 1001.0).abs() < 1e-6);
    assert!((dynamic_step(0.5, 0) - 0.0).abs() < 1e-9);
}

#[test]
fn value_layer_preview_samples_through_state_parameter() {
    let project = Project::new_cpm("test");
    let sid = project.cubes.iter().find(|c| c.name == "head").expect("head cube").store_id;
    let comp = |deg: f32| {
        json!({
            "storeID": sid,
            "pos": {"x": 0.0, "y": 0.0, "z": 0.0},
            "rotation": {"x": 0.0, "y": deg, "z": 0.0},
            "scale": {"x": 1.0, "y": 1.0, "z": 1.0},
            "show": true, "color": "0"
        })
    };
    let anim = json!({
        "name": "$value$Turn", "duration": 1000, "loop": false, "additive": true,
        "interpolator": "no_interpolate",
        "frames": [
            {"components": [comp(0.0)]},
            {"components": [comp(30.0)]},
            {"components": [comp(60.0)]}
        ]
    });
    // dynamic_step(0.0, 3) = 0 -> frame 0; 0.5 -> 1.498 -> frame 1; 1.0 -> 2.997 -> frame 2.
    let p0 = sample_cpm_animation_with_param(&project, &anim, 0.0);
    assert_eq!(p0.get(&sid).expect("pose 0").rot_delta[1], 0.0);
    let p5 = sample_cpm_animation_with_param(&project, &anim, 0.5);
    assert!((p5.get(&sid).expect("pose 0.5").rot_delta[1] + 30.0).abs() < 1e-3, "CPM negates Y");
    let p1 = sample_cpm_animation_with_param(&project, &anim, 1.0);
    assert!((p1.get(&sid).expect("pose 1").rot_delta[1] + 60.0).abs() < 1e-3);

    // App wiring: selecting a dynamic animation disables playback and
    // update_anim_overrides uses `anim.param` instead of `anim.time_ms`.
    let mut app = RustbenchApp::headless(project);
    app.project.cpm.animations.push(("g_Turn_x.json".into(), anim));
    app.select_animation(Some(0));
    assert!(app.anim_is_dynamic(0));
    assert_eq!(app.anim.param, 0.0);
    app.anim.playing = true;
    app.anim.param = 0.5;
    app.anim_rev += 1;
    app.update_anim_overrides(1.0);
    assert!(!app.anim.playing, "dynamic animations ignore clock playback");
    let pose = app.anim_overrides.get(&sid).expect("sampled pose");
    assert!((pose.rot_delta[1] + 30.0).abs() < 1e-3);
    assert_eq!(app.anim_current_frame(0), 1);

    app.anim_set_time(0, 900.0, true);
    assert!((app.anim.param - 0.9).abs() < 1e-4);
    assert_eq!(app.anim_current_frame(0), 2);
}

#[test]
fn animated_region_parser_reads_config_textures_section() {
    let section = json!({
        "skin": {
            "customGridSize": false,
            "anim": [
                {"frameTime": 100, "frameCount": 4, "start": {"x": 0, "y": 0}, "size": {"x": 2, "y": 2},
                 "from": {"x": 2, "y": 0}, "anX": true, "interpolate": false},
                {"frameTime": 50, "frameCount": 2, "start": {"x": 0, "y": 2}, "size": {"x": 2, "y": 2},
                 "from": {"x": 0, "y": 0}, "anX": false, "interpolate": true}
            ]
        },
        "cape": {"anim": [{"frameTime": 200, "frameCount": 2, "start": {"x": 0, "y": 0},
                          "size": {"x": 1, "y": 1}, "from": {"x": 0, "y": 0}}]},
        "elytra": {"anim": []}
    });
    let regions = animated_regions(Some(&section));
    assert_eq!(regions.len(), 2);
    assert_eq!(regions["skin"].len(), 2);
    let r0 = &regions["skin"][0];
    assert_eq!(r0.frame_time, 100);
    assert_eq!(r0.frame_count, 4);
    assert_eq!(r0.start, [0, 0]);
    assert_eq!(r0.size, [2, 2]);
    assert_eq!(r0.from, [2, 0]);
    assert!(r0.an_x);
    assert!(!r0.interpolate);
    let r1 = &regions["skin"][1];
    assert!(!r1.an_x);
    assert!(r1.interpolate);
    assert_eq!(regions["cape"][0].frame_count, 2);
    assert_eq!(regions["cape"][0].an_x, false);
    assert!(!regions.contains_key("elytra"), "empty anim lists are omitted");
    assert!(animated_regions(None).is_empty());
}

fn animated_source() -> Vec<u8> {
    // 8x2 RGBA. Source frames for an anX region at from (2,0) size 2x2:
    // frame 0 at x=2..4 (red, alpha 200), frame 1 at x=4..6 (green, alpha 50),
    // frame 2 at x=6..8 (blue, alpha 255).
    let mut img = vec![0u8; 8 * 2 * 4];
    for y in 0..2usize {
        for (x, c) in [
            (0usize, [0u8, 0, 0, 0]),
            (1, [0, 0, 0, 0]),
            (2, [255, 0, 0, 200]),
            (3, [255, 0, 0, 200]),
            (4, [0, 255, 0, 50]),
            (5, [0, 255, 0, 50]),
            (6, [0, 0, 255, 255]),
            (7, [0, 0, 255, 255]),
        ] {
            let i = (y * 8 + x) * 4;
            img[i..i + 4].copy_from_slice(&c);
        }
    }
    img
}

fn px(img: &[u8], w: usize, x: usize, y: usize) -> [u8; 4] {
    let i = (y * w + x) * 4;
    [img[i], img[i + 1], img[i + 2], img[i + 3]]
}

#[test]
fn animated_texture_compositing_matches_cpm_copy_frame() {
    let src = animated_source();
    let region = AnimatedRegion {
        frame_time: 100,
        frame_count: 3,
        start: [0, 0],
        size: [2, 2],
        from: [2, 0],
        an_x: true,
        interpolate: false,
    };
    // frame = floor(t / frameTime) % frameCount
    let out0 = apply_animated_regions(&src, 8, 2, &[region.clone()], 0.0);
    assert_eq!(px(&out0, 8, 0, 0), [255, 0, 0, 200]);
    assert_eq!(px(&out0, 8, 1, 1), [255, 0, 0, 200]);
    // Source pixels outside the destination are untouched.
    assert_eq!(px(&out0, 8, 7, 0), [0, 0, 255, 255]);
    assert_eq!(px(&out0, 8, 2, 0), [255, 0, 0, 200]);

    let out99 = apply_animated_regions(&src, 8, 2, &[region.clone()], 99.9);
    assert_eq!(px(&out99, 8, 0, 0), [255, 0, 0, 200], "still frame 0 before 100 ms");
    let out100 = apply_animated_regions(&src, 8, 2, &[region.clone()], 100.0);
    assert_eq!(px(&out100, 8, 0, 1), [0, 255, 0, 50]);
    let out250 = apply_animated_regions(&src, 8, 2, &[region.clone()], 250.0);
    assert_eq!(px(&out250, 8, 1, 0), [0, 0, 255, 255]);
    let out300 = apply_animated_regions(&src, 8, 2, &[region.clone()], 300.0);
    assert_eq!(px(&out300, 8, 0, 0), [255, 0, 0, 200], "wraps to frame 0");

    // Vertical (anX = false) regions advance along Y.
    let mut vertical = vec![0u8; 2 * 6 * 4];
    for y in 0..6usize {
        let c = match y / 2 {
            0 => [10u8, 0, 0, 255],
            1 => [0, 20, 0, 255],
            _ => [0, 0, 30, 255],
        };
        for x in 0..2usize {
            let i = (y * 2 + x) * 4;
            vertical[i..i + 4].copy_from_slice(&c);
        }
    }
    let vr = AnimatedRegion {
        frame_time: 100,
        frame_count: 3,
        start: [0, 0],
        size: [2, 2],
        from: [0, 0],
        an_x: false,
        interpolate: false,
    };
    assert_eq!(px(&apply_animated_regions(&vertical, 2, 6, &[vr.clone()], 0.0), 2, 1, 1), [10, 0, 0, 255]);
    assert_eq!(px(&apply_animated_regions(&vertical, 2, 6, &[vr.clone()], 100.0), 2, 0, 0), [0, 20, 0, 255]);
    assert_eq!(px(&apply_animated_regions(&vertical, 2, 6, &[vr.clone()], 200.0), 2, 1, 0), [0, 0, 30, 255]);

    // Invalid buffers are returned unchanged.
    let tiny = apply_animated_regions(&[1, 2, 3], 2, 2, &[region.clone()], 0.0);
    assert_eq!(tiny, vec![1, 2, 3]);
    // Zero frame time / frame count never divides by zero.
    let zero = AnimatedRegion { frame_time: 0, ..region };
    assert_eq!(apply_animated_regions(&src, 8, 2, &[zero], 50.0), src);
}

#[test]
fn animated_texture_interpolation_blends_current_and_next_frame() {
    let src = animated_source();
    let region = AnimatedRegion {
        frame_time: 100,
        frame_count: 3,
        start: [0, 0],
        size: [2, 2],
        from: [2, 0],
        an_x: true,
        interpolate: true,
    };
    // t=0 -> frame 0 exactly.
    let out0 = apply_animated_regions(&src, 8, 2, &[region.clone()], 0.0);
    assert_eq!(px(&out0, 8, 0, 0), [255, 0, 0, 200]);
    // t=50 -> 50/50 blend of frame 0 (red, a=200) and frame 1 (green, a=50);
    // alpha comes from the first frame only.
    let out50 = apply_animated_regions(&src, 8, 2, &[region.clone()], 50.0);
    assert_eq!(px(&out50, 8, 0, 0), [127, 127, 0, 200]);
    // t=250 -> frame 2 (blue) -> next frame 0 (red), alpha=255 from frame 2.
    let out250 = apply_animated_regions(&src, 8, 2, &[region.clone()], 250.0);
    assert_eq!(px(&out250, 8, 1, 1), [127, 0, 127, 255]);
}

#[test]
fn cpm_keyframe_defaults_and_metadata_editing() {
    let mut app = RustbenchApp::headless(Project::new_cpm("test"));
    let cube = app.project.cubes.iter().find(|c| c.name == "head").cloned().expect("head cube");
    let sid = cube.store_id;
    app.select(Some(Node::Cube(cube.uuid.clone())));

    // Additive animation: new keyframes store additive zeros (CPM default) and
    // a real white hex colour instead of "0" (which parses as black in CPM).
    app.project.cpm.animations.push((
        "g_Add_x.json".into(),
        json!({
            "name": "$layer$Add", "duration": 1000, "loop": false, "additive": true,
            "interpolator": "poly_loop",
            "frames": [{"components": []}, {"components": []}]
        }),
    ));
    app.select_animation(Some(0));
    assert!(app.anim_add_keyframe(None));
    let comp = component_at(&app, 0, 0, sid).expect("additive component");
    for key in ["pos", "rotation"] {
        for axis in ["x", "y", "z"] {
            assert_eq!(comp[key][axis].as_f64(), Some(0.0), "{key}.{axis} must be additive zero");
        }
    }
    assert_eq!(comp["color"].as_str(), Some("ffffff"));
    assert_eq!(comp["scale"]["y"].as_f64(), Some(1.0));
    assert_eq!(comp["show"].as_bool(), Some(true));

    // Absolute pose animation: keyframes reset to the element rest pose.
    app.project.cpm.animations.push((
        "v_standing_x.json".into(),
        json!({
            "name": "stand", "duration": 1000, "loop": false, "additive": false,
            "interpolator": "poly_loop", "frames": [{"components": []}]
        }),
    ));
    app.select_animation(Some(1));
    assert!(app.anim_add_keyframe(None));
    let comp = component_at(&app, 1, 0, sid).expect("absolute component");
    assert_eq!(comp["color"].as_str(), Some("ffffff"));
    assert!(comp["pos"]["x"].as_f64().is_some());
    assert_eq!(comp["scale"]["x"].as_f64(), Some(1.0));
    assert_eq!(comp["show"].as_bool(), Some(true));

    // Editing every CPM flag through set_anim_property round-trips to anim_meta.
    app.set_anim_property(1, "priority", json!(7));
    app.set_anim_property(1, "order", json!(-2));
    app.set_anim_property(1, "maxValue", json!(40));
    app.set_anim_property(1, "layerDefault", json!(0.5));
    app.set_anim_property(1, "hidden", json!(true));
    app.set_anim_property(1, "command", json!(true));
    app.set_anim_property(1, "mustFinish", json!(true));
    app.set_anim_property(1, "isProperty", json!(true));
    app.set_anim_property(1, "layerControlled", json!(false));
    app.set_anim_property(1, "interpolateVal", json!(false));
    app.set_anim_property(1, "group", json!("Emotes"));
    let meta = app.anim_meta(1).expect("meta");
    assert_eq!(meta.priority, 7);
    assert_eq!(meta.order, -2);
    assert_eq!(meta.max_value, 40);
    assert_eq!(meta.layer_default, 0.5);
    assert!(meta.hidden && meta.command && meta.must_finish && meta.is_property);
    assert!(!meta.layer_controlled && !meta.interpolate_value);
    assert_eq!(meta.group.as_deref(), Some("Emotes"));

    // Null removes the key (CPM default) and undo restores the previous value.
    app.set_anim_property(1, "group", serde_json::Value::Null);
    assert_eq!(app.anim_meta(1).expect("meta").group, None);
    assert!(app.project.cpm.animations[1].1.get("group").is_none());
    app.undo();
    assert_eq!(app.anim_meta(1).expect("meta").group.as_deref(), Some("Emotes"));
}
