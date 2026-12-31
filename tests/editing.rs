//! Headless editor-action tests: selection, clipboard, transforms, flags,
//! CPM animation keyframe editing, texture operations and painting.

use rustbench::app::{EditorMode, RustbenchApp};
use rustbench::io;
use rustbench::model::{Node, Project};

fn fixture(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("missing fixture {}: {e}", path.display()))
}

fn app_from(name: &str) -> RustbenchApp {
    let bytes = fixture(name);
    let loaded = io::cpm::import_cpmproject(&bytes, name).expect("import fixture");
    RustbenchApp::headless(loaded.project)
}

fn red() -> RustbenchApp {
    app_from("red_base.cpmproject")
}

fn anim_fixture() -> RustbenchApp {
    app_from("ezy_model.cpmproject")
}

fn bounds(app: &RustbenchApp, ids: &[String]) -> Option<([f32; 3], [f32; 3])> {
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for id in ids {
        let c = app.project.cube(id)?;
        for i in 0..3 {
            lo[i] = lo[i].min(c.from[i]);
            hi[i] = hi[i].max(c.to[i]);
        }
    }
    Some((lo, hi))
}

#[test]
fn find_replace_and_undo_restore_names() {
    let mut app = red();
    let cube_names: Vec<String> = app.project.cubes.iter().map(|c| c.name.clone()).collect();
    let group_names: Vec<String> = app.project.groups.iter().map(|g| g.name.clone()).collect();
    let hits = app.project.cubes.iter().filter(|c| c.name.contains("cube")).count()
        + app.project.groups.iter().filter(|g| g.name.contains("cube")).count();
    assert!(hits > 0, "red fixture should contain cube names");

    app.push_undo();
    let n = app.find_replace_names("cube", "part");
    assert_eq!(n, hits);
    assert!(app.project.cubes.iter().all(|c| !c.name.contains("cube")));
    assert!(app.project.groups.iter().all(|g| !g.name.contains("cube")));
    assert!(app.project.cubes.iter().any(|c| c.name.contains("part")));
    assert!(app.dirty);

    app.undo();
    let after_cubes: Vec<String> = app.project.cubes.iter().map(|c| c.name.clone()).collect();
    let after_groups: Vec<String> = app.project.groups.iter().map(|g| g.name.clone()).collect();
    assert_eq!(after_cubes, cube_names);
    assert_eq!(after_groups, group_names);

    // Empty needle never matches.
    assert_eq!(app.find_replace_names("", "x"), 0);
}

#[test]
fn copy_paste_clones_cube_with_offset_and_unique_name() {
    let mut app = red();
    let orig = app.project.cubes.iter().find(|c| c.name == "cube").cloned().or_else(|| app.project.cubes.first().cloned()).expect("cube");
    let cubes_before = app.project.cubes.len();
    app.select(Some(Node::Cube(orig.uuid.clone())));
    app.copy_selected();
    app.paste_clipboard();
    assert_eq!(app.project.cubes.len(), cubes_before + 1);
    let sel = app.selection.clone().expect("pasted node selected");
    let new_id = match sel {
        Node::Cube(id) => id,
        Node::Group(_) => panic!("expected pasted cube"),
    };
    let new_cube = app.project.cube(&new_id).expect("pasted cube exists");
    assert_ne!(new_cube.uuid, orig.uuid);
    assert_ne!(new_cube.store_id, orig.store_id);
    assert_ne!(new_cube.name, orig.name);
    assert!((new_cube.from[0] - (orig.from[0] + 1.0)).abs() < 1e-4, "paste shifts +1 on X");
    assert!((new_cube.to[1] - orig.to[1]).abs() < 1e-4);
    // Every cube name remains unique after paste.
    let mut names: Vec<&str> = app.project.cubes.iter().map(|c| c.name.as_str()).collect();
    names.sort_unstable();
    let total = names.len();
    names.dedup();
    assert_eq!(names.len(), total, "cube names must stay unique");

    app.undo();
    assert_eq!(app.project.cubes.len(), cubes_before);
}

#[test]
fn copy_paste_clones_group_subtree() {
    let mut app = red();
    let group_idx = app
        .project
        .groups
        .iter()
        .position(|g| !g.children.is_empty())
        .expect("a non-empty group");
    let gid = app.project.groups[group_idx].uuid.clone();
    let orig_origin = app.project.groups[group_idx].origin;
    let groups_before = app.project.groups.len();
    let cubes_before = app.project.cubes.len();
    let subtree_groups = app
        .project
        .groups
        .iter()
        .filter(|g| app.project.is_ancestor(&gid, &Node::Group(g.uuid.clone())))
        .count()
        + 1;
    let subtree_cubes = app
        .project
        .cubes
        .iter()
        .filter(|c| app.project.is_ancestor(&gid, &Node::Cube(c.uuid.clone())))
        .count();
    let dup_count = |app: &RustbenchApp| -> usize {
        let mut names: Vec<&str> = app.project.groups.iter().map(|g| g.name.as_str()).collect();
        names.sort_unstable();
        names.len() - {
            names.dedup();
            names.len()
        }
    };
    let dups_before = dup_count(&app);
    app.select(Some(Node::Group(gid.clone())));
    app.copy_selected();
    app.paste_clipboard();
    assert_eq!(app.project.groups.len(), groups_before + subtree_groups);
    assert_eq!(app.project.cubes.len(), cubes_before + subtree_cubes);
    let new_id = match app.selection.clone().expect("pasted group selected") {
        Node::Group(id) => id,
        Node::Cube(_) => panic!("expected pasted group"),
    };
    let new_group = app.project.group(&new_id).expect("pasted group exists");
    assert!((new_group.origin[0] - (orig_origin[0] + 1.0)).abs() < 1e-4);
    assert_ne!(new_group.store_id, app.project.groups[group_idx].store_id);
    assert_eq!(dup_count(&app), dups_before, "pasted groups must not add duplicate names");
}

#[test]
fn delete_respects_locks_and_selects_parent() {
    let mut app = red();
    // Pick a cube that sits inside a group.
    let (cube_id, parent_id) = app
        .project
        .cubes
        .iter()
        .find_map(|c| {
            app.project
                .parent_of(&Node::Cube(c.uuid.clone()))
                .map(|p| (c.uuid.clone(), p))
        })
        .expect("nested cube");
    let cubes_before = app.project.cubes.len();
    let node = Node::Cube(cube_id.clone());
    app.select(Some(node.clone()));
    app.toggle_selected_flag("lock");
    assert!(app.ui.locked.contains(&cube_id));
    app.delete_selected();
    assert_eq!(app.project.cubes.len(), cubes_before, "locked cube must survive delete");
    app.toggle_selected_flag("lock");
    assert!(app.ui.locked.is_empty());
    app.select(Some(node));
    app.delete_selected();
    assert_eq!(app.project.cubes.len(), cubes_before - 1);
    assert!(app.project.cube(&cube_id).is_none());
    assert_eq!(app.selection, Some(Node::Group(parent_id)), "parent group gets selected");
}

#[test]
fn rotate_selected_90_degrees_swaps_bounds_and_reverses() {
    let mut app = red();
    let cube = app.project.cubes.first().cloned().expect("cube");
    let old_size = [
        cube.to[0] - cube.from[0],
        cube.to[1] - cube.from[1],
        cube.to[2] - cube.from[2],
    ];
    app.select(Some(Node::Cube(cube.uuid.clone())));
    app.rotate_selected(1, 90.0); // around Y
    let rotated = app.project.cube(&cube.uuid).expect("cube").clone();
    let new_size = [
        rotated.to[0] - rotated.from[0],
        rotated.to[1] - rotated.from[1],
        rotated.to[2] - rotated.from[2],
    ];
    assert!((new_size[0] - old_size[2]).abs() < 1e-3, "X size becomes Z size: {new_size:?} vs {old_size:?}");
    assert!((new_size[1] - old_size[1]).abs() < 1e-3, "Y size is preserved");
    assert!((new_size[2] - old_size[0]).abs() < 1e-3, "Z size becomes X size");
    app.rotate_selected(1, -90.0);
    let back = app.project.cube(&cube.uuid).expect("cube").clone();
    for i in 0..3 {
        assert!((back.from[i] - cube.from[i]).abs() < 1e-3, "from[{i}] restored");
        assert!((back.to[i] - cube.to[i]).abs() < 1e-3, "to[{i}] restored");
    }
}

#[test]
fn flip_selected_mirrors_two_cube_selection_in_place() {
    let mut app = red();
    let a = app.project.cubes[0].clone();
    let b = app.project.cubes[1].clone();
    let ids = vec![a.uuid.clone(), b.uuid.clone()];
    let (lo, hi) = bounds(&app, &ids).expect("bounds");
    let cx = (lo[0] + hi[0]) * 0.5;
    app.select_many(vec![Node::Cube(a.uuid.clone()), Node::Cube(b.uuid.clone())]);
    app.flip_selected(0, true);
    let (lo2, hi2) = bounds(&app, &ids).expect("bounds after flip");
    let cx2 = (lo2[0] + hi2[0]) * 0.5;
    assert!((cx2 - cx).abs() < 1e-3, "selection center stays put");
    let na = app.project.cube(&a.uuid).expect("a").clone();
    let nb = app.project.cube(&b.uuid).expect("b").clone();
    // The two cubes exchanged X places around the center (account for rotation).
    let expect_a_from = 2.0 * cx - a.to[0];
    let expect_b_from = 2.0 * cx - b.to[0];
    let mut got = [na.from[0], nb.from[0]];
    got.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    let mut exp = [expect_a_from, expect_b_from];
    exp.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    assert!((got[0] - exp[0]).abs() < 1e-3 && (got[1] - exp[1]).abs() < 1e-3);
}

#[test]
fn flags_uv_toggles_and_pivot_center() {
    let mut app = red();
    let cube = app.project.cubes.first().cloned().expect("cube");
    app.select(Some(Node::Cube(cube.uuid.clone())));
    let vis = app.project.cube(&cube.uuid).expect("cube").visibility;
    app.toggle_selected_flag("visibility");
    assert_eq!(app.project.cube(&cube.uuid).expect("cube").visibility, !vis);
    app.undo();
    assert_eq!(app.project.cube(&cube.uuid).expect("cube").visibility, vis);
    app.redo();
    assert_eq!(app.project.cube(&cube.uuid).expect("cube").visibility, !vis);

    let box_uv = app.project.cube(&cube.uuid).expect("cube").box_uv;
    app.toggle_box_uv_selected();
    assert_eq!(app.project.cube(&cube.uuid).expect("cube").box_uv, !box_uv);

    app.ui.selected_face = 2;
    let rot_before = app.project.cube(&cube.uuid).expect("cube").faces[2].rotation;
    app.rotate_selected_face_uv(90);
    let rot_after = app.project.cube(&cube.uuid).expect("cube").faces[2].rotation;
    assert_eq!(rot_after, (rot_before + 1).rem_euclid(4));

    app.center_selected_pivots([true, true, true]);
    let c = app.project.cube(&cube.uuid).expect("cube").clone();
    for i in 0..3 {
        let mid = (c.from[i] + c.to[i]) * 0.5;
        assert!((c.origin[i] - mid).abs() < 1e-3, "pivot centered on axis {i}");
    }
}

#[test]
fn animation_keyframe_add_edit_remove_and_frames() {
    let mut app = anim_fixture();
    let ai = app
        .project
        .cpm
        .animations
        .iter()
        .position(|(_, v)| v.get("name").and_then(|n| n.as_str()) == Some("respirar"))
        .expect("respirar animation");
    app.select_animation(Some(ai));
    assert_eq!(app.anim.selected, Some(ai));
    assert_eq!(app.anim_frame_count(ai), 4);
    let dur = app.anim_duration(ai);
    assert!((dur - 3300.0).abs() < 1.0, "respirar duration is 3300 ms, got {dur}");

    app.anim.time_ms = 0.0;
    assert_eq!(app.anim_frame_at_time(ai, 0.0), 0);
    assert_eq!(app.anim_frame_at_time(ai, dur * 0.75), 3);

    // Pick a group without a keyframe on frame 0.
    let existing: Vec<i64> = app.project.cpm.animations[ai]
        .1
        .get("frames")
        .and_then(|f| f.as_array())
        .and_then(|frames| frames.first())
        .and_then(|fr| fr.get("components"))
        .and_then(|c| c.as_array())
        .map(|arr| arr.iter().filter_map(|c| c.get("storeID").and_then(|v| v.as_i64())).collect())
        .unwrap_or_default();
    let target = app
        .project
        .groups
        .iter()
        .find(|g| !existing.contains(&g.store_id))
        .map(|g| (g.uuid.clone(), g.store_id))
        .expect("group without keyframe");
    let sid = target.1;
    app.select(Some(Node::Group(target.0.clone())));

    let frames_before = app.project.cpm.animations[ai].1["frames"].as_array().map(|a| a.len()).unwrap_or(0);
    assert!(frames_before >= 2);
    assert!(!app.anim_update_has_component(ai, 0, sid));

    assert!(app.anim_add_keyframe(Some(sid)), "keyframe should be added");
    assert!(app.anim_update_has_component(ai, 0, sid));
    assert_eq!(app.ui.selected_keyframe, Some((sid, 0)));

    // Edit the component: rotate 45 degrees around Y and hide it.
    let mut comp = app.anim_component_clone(ai, 0, sid).expect("component exists");
    comp["rotation"]["y"] = serde_json::json!(45.0);
    comp["show"] = serde_json::json!(false);
    app.anim_write_component(ai, 0, sid, &comp);
    let stored = app.anim_component_clone(ai, 0, sid).expect("component stored");
    assert_eq!(stored["rotation"]["y"].as_f64(), Some(45.0));
    assert_eq!(stored["show"].as_bool(), Some(false));

    // Adding again resets the keyframe to the rest pose.
    assert!(app.anim_add_keyframe(Some(sid)));
    let reset = app.anim_component_clone(ai, 0, sid).expect("component reset");
    assert_ne!(reset["rotation"]["y"].as_f64(), Some(45.0));
    assert_eq!(reset["show"].as_bool(), Some(true));

    // Remove.
    app.anim_remove_keyframe(ai, 0, sid);
    assert!(!app.anim_update_has_component(ai, 0, sid));

    // Frame add / remove.
    let n0 = app.anim_frame_count(ai);
    app.anim_add_frame(ai);
    assert_eq!(app.anim_frame_count(ai), n0 + 1);
    app.anim_remove_frame(ai, (n0) as usize);
    assert_eq!(app.anim_frame_count(ai), n0);
    // Always keeps at least one frame.
    while app.anim_frame_count(ai) > 1 {
        let last = app.anim_frame_count(ai) - 1;
        app.anim_remove_frame(ai, last);
    }
    app.anim_remove_frame(ai, 0);
    assert_eq!(app.anim_frame_count(ai), 1);
}

#[test]
fn animation_create_and_delete() {
    let mut app = red();
    assert_eq!(app.project.cpm.animations.len(), 0);
    app.add_cpm_animation();
    assert_eq!(app.project.cpm.animations.len(), 1);
    assert_eq!(app.anim.selected, Some(0));
    assert!(app.anim_frame_count(0) >= 1);
    let ai = 0;
    // A fresh animation should accept a keyframe for the selected cube.
    let cube = app.project.cubes.first().cloned().expect("cube");
    app.select(Some(Node::Cube(cube.uuid.clone())));
    assert!(app.anim_add_keyframe(None));
    assert!(app.anim_update_has_component(ai, 0, cube.store_id));
    app.delete_cpm_animation(0);
    assert_eq!(app.project.cpm.animations.len(), 0);
    assert_eq!(app.anim.selected, None);
}

#[test]
fn texture_operations_are_self_inverse_and_undoable() {
    let mut app = red();
    let orig = app.project.textures[0].rgba.clone();
    assert_eq!(orig.len(), 512 * 512 * 4);
    assert!(app.apply_texture_operation("flip_x"));
    assert_ne!(app.project.textures[0].rgba, orig, "flip must alter the skin");
    assert!(app.apply_texture_operation("flip_x"));
    assert_eq!(app.project.textures[0].rgba, orig, "flip_x twice is identity");
    for _ in 0..4 {
        assert!(app.apply_texture_operation("rotate_cw"));
    }
    assert_eq!(app.project.textures[0].rgba, orig, "four clockwise rotations are identity");
    assert!(app.apply_texture_operation("rotate_ccw"));
    assert!(app.apply_texture_operation("rotate_cw"));
    assert_eq!(app.project.textures[0].rgba, orig);
    assert!(app.apply_texture_operation("invert"));
    assert_ne!(app.project.textures[0].rgba, orig);
    assert!(app.apply_texture_operation("invert"));
    assert_eq!(app.project.textures[0].rgba, orig);
    assert!(app.apply_texture_operation("grayscale"));
    assert_ne!(app.project.textures[0].rgba, orig);
    app.undo();
    assert_eq!(app.project.textures[0].rgba, orig, "undo restores the texture bytes");
}

#[test]
fn painting_brush_flood_fill_and_picker_pixels() {
    let mut app = red();
    let w = app.project.textures[0].width;
    let pixel = |app: &RustbenchApp, x: u32, y: u32| -> [u8; 4] {
        let off = ((y * w + x) * 4) as usize;
        let r = &app.project.textures[0].rgba;
        [r[off], r[off + 1], r[off + 2], r[off + 3]]
    };
    app.paint_pixel(0, 3, 4, [10, 20, 30, 255]);
    assert_eq!(pixel(&app, 3, 4), [10, 20, 30, 255]);

    // 3x3 brush around (10, 10).
    let before_8_10 = pixel(&app, 8, 10);
    let before_8_8 = pixel(&app, 8, 8);
    let before_12_10 = pixel(&app, 12, 10);
    app.paint_brush(0, 10, 10, [1, 2, 3, 255], 3);
    assert_eq!(pixel(&app, 10, 10), [1, 2, 3, 255]);
    assert_eq!(pixel(&app, 9, 9), [1, 2, 3, 255]);
    assert_eq!(pixel(&app, 11, 11), [1, 2, 3, 255]);
    assert_eq!(pixel(&app, 8, 10), before_8_10, "pixel outside radius untouched");
    assert_eq!(pixel(&app, 8, 8), before_8_8);
    assert_eq!(pixel(&app, 12, 10), before_12_10);

    // Flood fill from a corner: transparent region gets the new color, stops at opaque pixels.
    let corner = pixel(&app, 0, 0);
    let new_col = [200, 100, 50, 255];
    assert_ne!(corner, new_col);
    let mut app2 = red();
    assert!(app2.flood_fill_pixel(0, 0, 0, new_col));
    assert_eq!({
        let off = 0usize;
        let r = &app2.project.textures[0].rgba;
        [r[off], r[off + 1], r[off + 2], r[off + 3]]
    }, new_col);
    // Filling with the same color is a no-op.
    assert!(!app2.flood_fill_pixel(0, 0, 0, new_col));
    // Out-of-bounds is rejected.
    assert!(!app2.flood_fill_pixel(0, -1, 0, [1, 1, 1, 1]));
}

#[test]
fn add_cpm_layer2_parts_and_reset_rig() {
    let mut app = red();
    let groups_before = app.project.groups.len();
    let cubes_before = app.project.cubes.len();
    app.add_cpm_part("layer2");
    assert!(app.project.groups.len() > groups_before, "layer2 adds duplicate player parts");
    assert!(app.project.cubes.len() > cubes_before);
    assert!(app.project.groups.iter().any(|g| g.name.ends_with("_dup")), "duplicate roots use the _dup suffix");
    let roots: Vec<&str> = app
        .project
        .groups
        .iter()
        .filter(|g| app.project.parent_of(&Node::Group(g.uuid.clone())).is_none())
        .map(|g| g.name.as_str())
        .collect();
    assert!(roots.len() >= 12, "original + duplicated root parts, got {roots:?}");

    // Export still succeeds with duplicated roots present.
    let (zip, _warnings) = io::cpm::export_cpmproject(&app.project);
    let re = io::cpm::import_cpmproject(&zip, "dup-export").expect("re-import export");
    assert!(re.project.groups.len() >= groups_before);

    // Reset restores the plain vanilla rig and clears selection/locks.
    app.select_all();
    app.reset_to_vanilla_rig();
    assert_eq!(app.project.groups.len(), 6);
    assert!(app.selection.is_none());
    assert!(app.ui.locked.is_empty());
}

#[test]
fn modes_switch_and_keep_right_tab_consistent() {
    let mut app = red();
    assert_eq!(app.mode, EditorMode::Edit);
    app.ui.right_tab = rustbench::ui::RightTab::Animations;
    app.set_mode(EditorMode::Paint);
    assert_eq!(app.mode, EditorMode::Paint);
    app.set_mode(EditorMode::Animate);
    assert_eq!(app.mode, EditorMode::Animate);
    app.set_mode(EditorMode::Edit);
    assert_eq!(app.mode, EditorMode::Edit);
    assert_ne!(app.ui.right_tab, rustbench::ui::RightTab::Animations);
}

// Small extension helpers used only by tests, built on public project JSON.
trait AnimTestExt {
    fn anim_update_has_component(&self, anim_idx: usize, frame_idx: usize, sid: i64) -> bool;
    fn anim_component_clone(&self, anim_idx: usize, frame_idx: usize, sid: i64) -> Option<serde_json::Value>;
}

impl AnimTestExt for RustbenchApp {
    fn anim_update_has_component(&self, anim_idx: usize, frame_idx: usize, sid: i64) -> bool {
        self.anim_component_clone(anim_idx, frame_idx, sid).is_some()
    }

    fn anim_component_clone(&self, anim_idx: usize, frame_idx: usize, sid: i64) -> Option<serde_json::Value> {
        self.project
            .cpm
            .animations
            .get(anim_idx)?
            .1
            .get("frames")?
            .as_array()?
            .get(frame_idx)?
            .get("components")?
            .as_array()?
            .iter()
            .find(|c| c.get("storeID").and_then(|v| v.as_i64()) == Some(sid))
            .cloned()
    }
}

#[test]
fn animation_interpolator_can_be_read_and_changed_with_undo() {
    use rustbench::anim::InterpKind;
    let mut app = anim_fixture();
    let pi = app
        .project
        .cpm
        .animations
        .iter()
        .position(|(_, v)| v.get("name").and_then(|n| n.as_str()) == Some("p"))
        .expect("p animation");
    app.select_animation(Some(pi));
    assert_eq!(app.anim_interpolator(pi), InterpKind::PolyLoop);
    assert_eq!(app.anim_frame_count(pi), 54);
    assert!((app.anim_duration(pi) - 8000.0).abs() < 1.0);

    app.set_anim_interpolator(pi, InterpKind::TrigLoop);
    assert_eq!(app.anim_interpolator(pi), InterpKind::TrigLoop);
    assert_eq!(
        app.project.cpm.animations[pi].1.get("interpolator").and_then(|v| v.as_str()),
        Some("trig_loop")
    );
    assert!(app.dirty);

    // Setting the same value again is a no-op (no extra undo entry).
    let undo_len = app.undo_stack.len();
    app.set_anim_interpolator(pi, InterpKind::TrigLoop);
    assert_eq!(app.undo_stack.len(), undo_len);

    app.undo();
    assert_eq!(app.anim_interpolator(pi), InterpKind::PolyLoop);

    // A fresh animation starts with poly_loop and can be switched to step.
    app.add_cpm_animation();
    let last = app.project.cpm.animations.len() - 1;
    assert_eq!(app.anim_interpolator(last), InterpKind::PolyLoop);
    for kind in InterpKind::ALL {
        app.set_anim_interpolator(last, kind);
        assert_eq!(app.anim_interpolator(last), kind);
    }
}

#[test]
fn pack_atlas_is_undoable_and_requires_two_textures() {
    let mut app = red();
    // red_base only has a single skin texture.
    assert!(!app.pack_atlas());
    assert_eq!(app.project.textures.len(), 1);

    let mut t2 = rustbench::model::Texture::blank("cape", "cape", 64, 64);
    t2.uv_width = 64;
    t2.uv_height = 64;
    let t2_id = t2.uuid.clone();
    let t1_id = app.project.textures[0].uuid.clone();
    app.project.textures.push(t2);
    // Point one face of one cube at the second texture.
    let cube_idx = app
        .project
        .cubes
        .iter()
        .position(|c| c.faces.iter().any(|f| f.texture.as_deref() == Some(t1_id.as_str())))
        .expect("textured cube");
    for f in &mut app.project.cubes[cube_idx].faces {
        if f.texture.is_some() {
            f.texture = Some(t2_id.clone());
        }
    }
    let tex_before = app.project.textures.clone();
    let count = app.project.cubes.len();
    assert!(app.pack_atlas());
    assert_eq!(app.project.textures.len(), 1);
    assert_eq!(app.project.textures[0].name, "atlas");
    assert_eq!(app.project.cubes.len(), count);
    assert!(app.project.cubes.iter().all(|c| !c.box_uv));
    assert!(app.dirty);

    app.undo();
    assert_eq!(app.project.textures.len(), 2);
    assert_eq!(app.project.textures[0].uuid, tex_before[0].uuid);
    assert_eq!(app.project.textures[1].uuid, tex_before[1].uuid);
    app.redo();
    assert_eq!(app.project.textures.len(), 1);
    assert_eq!(app.project.textures[0].name, "atlas");
}

#[test]
fn project_meta_roundtrip_keeps_cpm_fields() {
    let app = red();
    let p: &Project = &app.project;
    assert_eq!(p.texture_width, 256);
    assert_eq!(p.texture_height, 256);
    assert_eq!(p.cubes.len(), 133);
    assert_eq!(p.groups.len(), 139);
    assert_eq!(p.root.len(), 6);
    assert_eq!(p.textures.len(), 1);
    assert_eq!(p.textures[0].width, 512);
    assert_eq!(p.textures[0].height, 512);
    assert_eq!(p.textures[0].rgba.len(), 512 * 512 * 4);
}
