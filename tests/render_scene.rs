//! Renderer/scene tests: transforms, Blockbench-exact geometry, UV layout, picking, animation sampling.

use glam::{Mat4, Vec3};
use rustbench::app::sample_cpm_animation;
use rustbench::model::{Cube, Group, Node, Project, new_uuid};
use rustbench::render::scene::{
    OrbitCamera, build_scene_mesh, euler_xyz_matrix, node_world, origin_rotation, pick_cube, pick_target,
};

fn find_cube<'a>(p: &'a Project, name: &str) -> &'a Cube {
    p.cubes.iter().find(|c| c.name == name).expect("cube exists")
}

#[test]
fn default_rig_mesh_bounds_and_stats() {
    let p = Project::new_cpm("test");
    let cam = OrbitCamera::default();
    let mesh = build_scene_mesh(&p, None, None, None, cam.eye(), false);
    assert_eq!(mesh.stats.cubes_drawn, 6);
    // 6 cubes x 6 faces, each face is pushed to both the opaque and translucent buffers.
    assert_eq!(mesh.stats.faces, 6 * 6 * 2);
    assert_eq!(mesh.stats.vertices, 6 * 24 * 2);
    assert_eq!(mesh.stats.triangles, 6 * 12 * 2);

    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for v in &mesh.opaque.vertices {
        let q = Vec3::from_array(v.pos);
        min = min.min(q);
        max = max.max(q);
    }
    // Vanilla rig: arms span x -8..8, feet at y=0, head top at y=32, depth -4..4.
    assert!((min.x + 8.0).abs() < 1e-4, "min.x = {}", min.x);
    assert!((max.x - 8.0).abs() < 1e-4, "max.x = {}", max.x);
    assert!((min.y - 0.0).abs() < 1e-4, "min.y = {}", min.y);
    assert!((max.y - 32.0).abs() < 1e-4, "max.y = {}", max.y);
    assert!((min.z + 4.0).abs() < 1e-4, "min.z = {}", min.z);
    assert!((max.z - 4.0).abs() < 1e-4, "max.z = {}", max.z);
}

#[test]
fn head_cube_vertices_are_not_collapsed_to_origin() {
    // Regression: cube geometry must stay in absolute model space; the world
    // matrix already rotates around the origin via T(o) * R * T(-o).
    let p = Project::new_cpm("test");
    let head = find_cube(&p, "head");
    let cam = OrbitCamera::default();
    let mesh = build_scene_mesh(&p, None, None, None, cam.eye(), false);
    // The head is the first cube pushed: 6 faces x 4 vertices = 24 vertices.
    let ys: Vec<f32> = mesh.opaque.vertices[..24].iter().map(|v| v.pos[1]).collect();
    let min_y = ys.iter().cloned().fold(f32::INFINITY, f32::min);
    let max_y = ys.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    assert!((min_y - head.from[1]).abs() < 1e-4, "head min y = {min_y}");
    assert!((max_y - head.to[1]).abs() < 1e-4, "head max y = {max_y}");
    assert!(min_y >= 24.0, "head must stay on top of the body, got {min_y}");
}

#[test]
fn euler_xyz_matches_three_js_order() {
    // Three.js Euler 'XYZ' builds Rx * Ry * Rz.
    let rot = [30.0f32, 45.0, 60.0];
    let ours = euler_xyz_matrix(rot);
    let (rx, ry, rz) = (rot[0].to_radians(), rot[1].to_radians(), rot[2].to_radians());
    let expected = Mat4::from_rotation_x(rx) * Mat4::from_rotation_y(ry) * Mat4::from_rotation_z(rz);
    for i in 0..4 {
        for j in 0..4 {
            assert!((ours.col(i)[j] - expected.col(i)[j]).abs() < 1e-5, "mismatch at {i},{j}");
        }
    }
}

#[test]
fn origin_rotation_rotates_around_pivot() {
    let m = origin_rotation([0.0, 16.0, 0.0], [0.0, 0.0, 90.0]);
    let p = m.transform_point3(Vec3::new(4.0, 18.0, 0.0));
    assert!((p.x - -2.0).abs() < 1e-4, "x = {}", p.x);
    assert!((p.y - 20.0).abs() < 1e-4, "y = {}", p.y);
    let pivot = m.transform_point3(Vec3::new(0.0, 16.0, 0.0));
    assert!(pivot.distance(Vec3::new(0.0, 16.0, 0.0)) < 1e-4);
}

#[test]
fn node_world_multiplies_parent_group_transforms() {
    let mut p = Project::default();
    let gid = new_uuid();
    let mut g = Group::new(gid.clone(), "root", [0.0, 16.0, 0.0]);
    g.rotation = [0.0, 0.0, 90.0];
    let cid = new_uuid();
    let mut cube = Cube::new(cid.clone(), "child", [0.0, 16.0, 0.0], [4.0, 20.0, 0.0]);
    cube.origin = [0.0, 16.0, 0.0];
    g.children.push(Node::Cube(cid.clone()));
    p.cubes.push(cube);
    p.groups.push(g);
    p.root.push(Node::Group(gid));

    let world = node_world(&p, &Node::Cube(cid.clone()), None);
    let corner = world.transform_point3(Vec3::new(4.0, 20.0, 0.0));
    // Rotate (4,4) by 90 degrees around the pivot (0,16): (-4,4) -> (-4,20).
    assert!((corner.x - -4.0).abs() < 1e-4, "x = {}", corner.x);
    assert!((corner.y - 20.0).abs() < 1e-4, "y = {}", corner.y);
}

#[test]
fn mesh_vertices_follow_group_rotation() {
    let mut p = Project::default();
    let gid = new_uuid();
    let mut g = Group::new(gid.clone(), "root", [0.0, 0.0, 0.0]);
    g.rotation = [0.0, 90.0, 0.0];
    let cid = new_uuid();
    let mut cube = Cube::new(cid.clone(), "c", [2.0, 0.0, -1.0], [4.0, 2.0, 1.0]);
    cube.origin = [0.0, 0.0, 0.0];
    g.children.push(Node::Cube(cid));
    p.cubes.push(cube);
    p.groups.push(g);
    p.root.push(Node::Group(gid));

    let mesh = build_scene_mesh(&p, None, None, None, Vec3::new(0.0, 0.0, 10.0), false);
    // Rotating +90 degrees around Y maps +X to -Z: x in 2..4 becomes z in -4..-2.
    for v in &mesh.opaque.vertices {
        assert!(v.pos[0] >= -1.0001 && v.pos[0] <= 1.0001, "x = {}", v.pos[0]);
        assert!(v.pos[2] <= -2.0 + 1e-4 && v.pos[2] >= -4.0 - 1e-4, "z = {}", v.pos[2]);
    }
}

#[test]
fn box_uv_and_rotation_match_blockbench() {
    let mut p = Project::default();
    p.texture_width = 64;
    p.texture_height = 64;
    p.textures.push(rustbench::model::Texture::blank("skin", "skin", 64, 64));
    let cid = new_uuid();
    let mut cube = Cube::new(cid.clone(), "c", [0.0, 0.0, 0.0], [4.0, 4.0, 4.0]);
    cube.box_uv = true;
    cube.uv_offset = [0.0, 0.0];
    for f in &mut cube.faces {
        f.texture = Some("skin".to_string());
        f.enabled = true;
        f.rotation = 0;
    }
    // North face = [dz, dz, dx, dy] = [4, 4, 8, 8].
    let uvs = cube.effective_uvs();
    assert_eq!(uvs[0], [4.0, 4.0, 8.0, 8.0]);
    p.cubes.push(cube.clone());
    p.root.push(Node::Cube(cid.clone()));

    let mesh = build_scene_mesh(&p, None, None, None, Vec3::new(0.0, 0.0, 10.0), false);
    // Face order is east, west, up, down, south, north -> north is the 6th quad (vertices 20..24).
    let base = 20;
    let uv = |k: usize| mesh.opaque.vertices[base + k].uv;
    // Vertex 0 = image top-left, 1 = top-right, 2 = bottom-left, 3 = bottom-right.
    assert!((uv(0)[0] - 4.0 / 64.0).abs() < 1e-6 && (uv(0)[1] - 4.0 / 64.0).abs() < 1e-6);
    assert!((uv(1)[0] - 8.0 / 64.0).abs() < 1e-6 && (uv(1)[1] - 4.0 / 64.0).abs() < 1e-6);
    assert!((uv(2)[0] - 4.0 / 64.0).abs() < 1e-6 && (uv(2)[1] - 8.0 / 64.0).abs() < 1e-6);
    assert!((uv(3)[0] - 8.0 / 64.0).abs() < 1e-6 && (uv(3)[1] - 8.0 / 64.0).abs() < 1e-6);

    // Rotate the north face by 90 degrees clockwise using Blockbench's loop:
    // new[0]=old[2], new[2]=old[3], new[3]=old[1], new[1]=old[0] -> [BL, TL, BR, TR].
    p.cubes[0].faces[0].rotation = 90;
    let mesh = build_scene_mesh(&p, None, None, None, Vec3::new(0.0, 0.0, 10.0), false);
    let uv = |k: usize| mesh.opaque.vertices[base + k].uv;
    assert!((uv(0)[0] - 4.0 / 64.0).abs() < 1e-6 && (uv(0)[1] - 8.0 / 64.0).abs() < 1e-6);
    assert!((uv(1)[0] - 4.0 / 64.0).abs() < 1e-6 && (uv(1)[1] - 4.0 / 64.0).abs() < 1e-6);
    assert!((uv(2)[0] - 8.0 / 64.0).abs() < 1e-6 && (uv(2)[1] - 8.0 / 64.0).abs() < 1e-6);
    assert!((uv(3)[0] - 8.0 / 64.0).abs() < 1e-6 && (uv(3)[1] - 4.0 / 64.0).abs() < 1e-6);
}

#[test]
fn picking_hits_front_of_head_and_misses_empty_space() {
    let p = Project::new_cpm("test");
    let hit = pick_cube(&p, None, Vec3::new(0.0, 28.0, -50.0), Vec3::new(0.0, 0.0, 1.0));
    let (id, dist) = hit.expect("ray should hit the head");
    let head = find_cube(&p, "head");
    assert_eq!(id, head.uuid);
    // Head front face is at z = -4, ray starts at z = -50 -> distance 46.
    assert!((dist - 46.0).abs() < 1e-3, "dist = {dist}");

    assert!(pick_cube(&p, None, Vec3::new(100.0, 100.0, -50.0), Vec3::new(0.0, 0.0, 1.0)).is_none());
    assert!(pick_cube(&p, None, Vec3::new(0.0, 28.0, -50.0), Vec3::new(0.0, 0.0, -1.0)).is_none());

    // Group preference returns the deepest parent group (the "head" part).
    let target = pick_target(&p, None, Vec3::new(0.0, 28.0, -50.0), Vec3::new(0.0, 0.0, 1.0), true);
    match target {
        Some(Node::Group(gid)) => {
            let g = p.group(&gid).expect("group exists");
            assert_eq!(g.name, "head");
        }
        other => panic!("expected head group, got {other:?}"),
    }
}

#[test]
fn hidden_cubes_are_not_drawn_or_picked() {
    let mut p = Project::new_cpm("test");
    let head_id = find_cube(&p, "head").uuid.clone();
    p.cube_mut(&head_id).expect("head cube").visibility = false;
    assert!(pick_cube(&p, None, Vec3::new(0.0, 28.0, -50.0), Vec3::new(0.0, 0.0, 1.0)).is_none());
    let mesh = build_scene_mesh(&p, None, None, None, Vec3::new(0.0, 0.0, 10.0), false);
    assert_eq!(mesh.stats.cubes_drawn, 5);
}

#[test]
fn selection_outline_and_grid_generate_lines() {
    let p = Project::new_cpm("test");
    let head = find_cube(&p, "head");
    let mesh = build_scene_mesh(&p, None, Some(&Node::Cube(head.uuid.clone())), None, Vec3::new(0.0, 0.0, 10.0), true);
    // 12 edges per cube outline (2 vertices each) + grid lines.
    assert!(mesh.lines.len() > 24);
    let mesh_no_grid = build_scene_mesh(&p, None, Some(&Node::Cube(head.uuid.clone())), None, Vec3::new(0.0, 0.0, 10.0), false);
    assert_eq!(mesh_no_grid.lines.len(), 24);
}

#[test]
fn camera_projection_round_trip() {
    let cam = OrbitCamera::default();
    let aspect = 16.0 / 9.0;
    let (w, h) = (1600.0, 900.0);
    let p = Vec3::new(0.0, 28.0, -4.0);
    let (sx, sy) = cam.project(p, aspect, w, h).expect("point is in front of camera");
    assert!(sx > 0.0 && sx < w && sy > 0.0 && sy < h, "projected to ({sx}, {sy})");
    let nx = sx / w * 2.0 - 1.0;
    let ny = 1.0 - sy / h * 2.0;
    let (o, d) = cam.ray_ndc(nx, ny, aspect);
    // The ray through the projected point must pass through the original point.
    let to_p = p - o;
    let cross = to_p.cross(d).length();
    assert!(cross < 1e-2, "ray misses point, cross = {cross}");
}

#[test]
fn additive_animation_sampling_uses_cpm_to_blockbench_signs() {
    let mut p = Project::new_cpm("test");
    let head_group = p.groups.iter().find(|g| g.name == "head").expect("head group").clone();
    let sid = head_group.store_id;
    p.groups.iter_mut().find(|g| g.uuid == head_group.uuid).unwrap().store_id = 77;
    let anim = serde_json::json!({
        "name": "test", "duration": 1000.0, "loop": false, "additive": true,
        "frames": [
            { "components": [ { "storeID": 77, "pos": {"x": 1.0, "y": 2.0, "z": 3.0}, "rotation": {"x": 10.0, "y": 20.0, "z": 30.0}, "scale": {"x": 1.0, "y": 1.0, "z": 1.0}, "show": true, "color": "0" } ] },
            { "components": [ { "storeID": 77, "pos": {"x": 1.0, "y": 2.0, "z": 3.0}, "rotation": {"x": 10.0, "y": 20.0, "z": 30.0}, "scale": {"x": 1.0, "y": 1.0, "z": 1.0}, "show": true, "color": "0" } ] }
        ]
    });
    let sampled = sample_cpm_animation(&p, &anim, 250.0);
    let pose = sampled.get(&77).expect("pose for storeID 77");
    // CPM -> Blockbench: x and y are negated, z is kept.
    assert!((pose.pos_delta[0] + 1.0).abs() < 1e-4);
    assert!((pose.pos_delta[1] + 2.0).abs() < 1e-4);
    assert!((pose.pos_delta[2] - 3.0).abs() < 1e-4);
    assert!((pose.rot_delta[0] + 10.0).abs() < 1e-4);
    assert!((pose.rot_delta[1] + 20.0).abs() < 1e-4);
    assert!((pose.rot_delta[2] - 30.0).abs() < 1e-4);
    let _ = sid;
}

#[test]
fn animation_sampling_interpolates_and_handles_visibility() {
    let p = Project::new_cpm("test");
    let cube = find_cube(&p, "head");
    let sid = cube.store_id;
    let anim = serde_json::json!({
        "name": "blink", "duration": 1000.0, "loop": false, "additive": true,
        "frames": [
            { "components": [ { "storeID": sid, "pos": {"x": 0.0, "y": 0.0, "z": 0.0}, "rotation": {"x": 0.0, "y": 0.0, "z": 0.0}, "show": true } ] },
            { "components": [ { "storeID": sid, "pos": {"x": 0.0, "y": 0.0, "z": 0.0}, "rotation": {"x": 0.0, "y": 0.0, "z": 0.0}, "show": false } ] }
        ]
    });
    let start = sample_cpm_animation(&p, &anim, 0.0);
    assert!(start.get(&sid).map(|p| p.visible).unwrap_or(true));
    // 2 frames over 1000 ms: frame 0 sits at 0 ms and frame 1 at 500 ms.
    // Between them the visibility comes from the earlier frame (show=true).
    let mid = sample_cpm_animation(&p, &anim, 250.0);
    let pose = mid.get(&sid).expect("mid pose");
    assert!(pose.visible);
    let end = sample_cpm_animation(&p, &anim, 500.0);
    assert!(!end.get(&sid).expect("end pose").visible);
}
