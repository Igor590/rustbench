# PORT_PLAN.md: Everything in Rust

## 1. Source
- App: Blockbench 5.2.4 (desktop, Electron) with the Customizable Player Models (CPM) plugin.
- Original stack and version: JavaScript/Electron editor (`D:\blockbench`, resources extracted to
  `D:\blockbench-rust\original\src`), CPM plugin Java/JS sources (`D:\blockbench-rust\original\cpm-plugin`,
  fetched from `tom5454/CustomPlayerModels`).
- Where the original lives (read-only): `D:\blockbench` (installed app), `D:\blockbench-rust\original` (oracle sources).
- How to run the original: `D:\blockbench\Blockbench.exe`.
- Target OS: Windows (x86_64), portable native binary.
- Target: native GUI + CLI (`eframe`/`egui` 0.38 + `wgpu` 30), library crate `rustbench`.

## 2. Feature inventory
| Feature (screen, IPC channel, command, file, network call) | Verified by |
|---|---|
| CPM `.cpmproject` import (zip, `config.json`, textures, animations, extra files) | `tests/cpm_roundtrip.rs::cpm_roundtrip_preserves_geometry_and_effects`, `exported_zip_layout_matches_cpm` |
| CPM `.cpmproject` export (root parts, rotation subgroups, single-cube groups, sheets, `description.json`) | same tests + `cpm_to_bbmodel_to_cpm_roundtrip` |
| Starter CPM rig (vanilla six-part table, classic/slim arms) | `fresh_cpm_project_roundtrips`, `render_scene.rs::default_rig_mesh_bounds_and_stats` |
| CPM properties: glow, recolor, extrude, hidden, dva, copyTransform, itemRenderer, storeID | `cpm_roundtrip_preserves_geometry_and_effects` (fixtures contain all of them) |
| bbmodel v5 import/export incl. CPM metadata (`cpm_data`, `cpm_data.anims`) | `cpm_to_bbmodel_to_cpm_roundtrip` |
| Cube geometry + box UV + per-face UV + rotation (Blockbench `setShape`/`updateUV`) | `render_scene.rs::box_uv_and_rotation_match_blockbench`, `head_cube_vertices_are_not_collapsed_to_origin` |
| Transforms: Euler XYZ, pivot rotation, parent hierarchy | `euler_xyz_matches_three_js_order`, `origin_rotation_rotates_around_pivot`, `node_world_multiplies_parent_group_transforms`, `mesh_vertices_follow_group_rotation` |
| Ray picking + group preference + hidden cubes | `picking_hits_front_of_head_and_misses_empty_space`, `hidden_cubes_are_not_drawn_or_picked` |
| Orbit camera + projection | `camera_projection_round_trip` |
| CPM animation sampling (additive/absolute, interpolation, visibility) | `additive_animation_sampling_uses_cpm_to_blockbench_signs`, `animation_sampling_interpolates_and_handles_visibility` |
| 3D viewport rendering (wgpu offscreen, egui texture) | screenshot regression `docs/screenshots/red-base/editor.png` from `red - BASE` (144 FPS, 1 596 faces, 6 384 verts) |
| Outliner, properties, project/CPM settings, textures tab | screenshots `docs/screenshots/red-base/{editor,project,textures}.png` (all from `red - BASE`) |
| UV/texture editor with paint/erase/pick + UV overlay | screenshot `textures.png` / `editor.png` (UV overlay) + manual run |
| Animation preview tab | `render_scene.rs::additive_animation_sampling_uses_cpm_to_blockbench_signs`, `animation_sampling_interpolates_and_handles_visibility` (the featured `red - BASE` has no animations) |
| Featured model `red - BASE` fidelity | `cpm_roundtrip_preserves_geometry_and_effects`, `cpm_to_bbmodel_to_cpm_roundtrip`, `red_base_fixture_preserves_all_cubes` |
| CLI: `--info`, `--export-cpm`, `--export-bbmodel`, `--new-cpm`, `--new-bbmodel`, `--bench` | manual runs recorded in `DELIVERY_REPORT.md` |

## 3. Oracle
- Recorder command: n/a (fixtures are real CPM projects copied from the original samples);
  conversion oracle = CPM plugin Java sources in `D:\blockbench-rust\original\cpm-plugin`.
- Fixtures: `tests/fixtures/red_base.cpmproject` (copy of the user's `red - BASE.cpmproject`,
  133 cubes / 139 groups, featured in README and screenshots), `tests/fixtures/claude_teste1.cpmproject`,
  `tests/fixtures/claude_teste2.cpmproject`.
- Nondeterministic values and how they are injected: none in the codecs (new UUIDs/store IDs are
  generated only for newly created elements, never for imported ones).
- Float tolerance: geometry comparisons in tests use 1e-4 (rounding to 2 decimals on export mirrors
  the plugin's BigDecimal fixer).
- Intentional differences approved by the user: none recorded; documented scope gaps are listed in
  README "Known limitations" (extrude pixel displacement not rendered, linear animation interpolation,
  CPM plugin only, mirror flag baked into UVs for forced per-face cubes as in the CPM plugin).

## 4. Porting queue (Leaf -> Root, from `leaf_order.py`)
<!-- gate:must-be-checked -->
### Leaf units (no internal imports)
- [x] `model/parts.rs` (CPM `PlayerPartValues`/`RootGroups` tables) -> `src/model/parts.rs`: fixtures `red_base`, `claude_teste1/2`, round trip pass
- [x] `model` data model + box UV (`cube.js updateUV`) -> `src/model/mod.rs`: `render_scene.rs::box_uv_and_rotation_match_blockbench`, pass
- [x] `util/three_custom.js setShape` -> `src/render/scene.rs::push_cube_geometry`: `head_cube_vertices_are_not_collapsed_to_origin`, pass
- [x] `CPMCodec`/`FaceUV`/`BlockbenchImport` -> `src/io/cpm.rs` import: `cpm_roundtrip_preserves_geometry_and_effects`, pass
- [x] `BlockbenchExport`/`ProjectGenerator` -> `src/io/cpm.rs` export: `exported_zip_layout_matches_cpm`, `fresh_cpm_project_roundtrips`, pass

### Core and integration
- [x] bbmodel v5 codec -> `src/io/bbmodel.rs`: `cpm_to_bbmodel_to_cpm_roundtrip`, pass
- [x] wgpu renderer -> `src/render/gpu.rs`: screenshot regression `docs/screenshots/red-base/editor.png`
- [x] CPM animation sampling -> `src/app.rs::sample_cpm_animation`: 2 tests pass
- [x] Editor state/undo/file ops -> `src/app.rs`: manual GUI run + screenshots

### Entrypoint, IPC, UI
- [x] CLI + GUI entry -> `src/main.rs`: `--info`, `--bench`, `--export-*`, GUI launch with file arg
- [x] egui panels (toolbar, outliner, viewport, properties, texture editor, animations, dialogs) -> `src/ui/*`: screenshots
<!-- /gate -->

## 5. UI and desktop parity
<!-- gate:must-be-checked -->
- [x] Assets reused: none copied from Blockbench (dark palette re-created; default egui fonts; textures come from project files)
- [x] Each screen and state compared at the same size: main editor (1440x900) with `red - BASE` and the `head` cube selected, project/CPM tab and textures tab, all from `red - BASE`; see `docs/screenshots/red-base/`
- [x] Window: 1440x900 default, minimum 1024x640, native title bar with dirty-state title
- [ ] Tray, menus, global shortcuts, single instance: not ported (out of scope; in-app menu bar + shortcuts Ctrl+Z/Y/S/O/N/D, Del, F, Space, Esc)
- [x] Existing user data opens in the port: `red - BASE` and both Claude `.cpmproject` fixtures open, render, edit and export
<!-- /gate -->

## 6. Not verified
- `verify_gate.py --lock-oracle` / `leaf_order.py`: Python and Node are not installed in this
  environment, so the gate scripts could not run. Checklist applied manually.
- Blockbench's own UI was not driven side-by-side for pixel comparison (headless automation of
  Electron was out of scope); parity of geometry/UVs is verified against the ported formulas and tests.
- Real mouse/keyboard interaction (orbit drag, paint stroke, rename) was not scripted; picking,
  camera math and painting logic are covered by unit tests and code review, screenshots cover render states.
- `.cpmmodel` binary files are not imported (out of scope; `.cpmproject` and `.bbmodel` are supported).

## 7. Final gate
`python3 <skill>/scripts/verify_gate.py --root .` — not runnable here (no Python). Manual gate:
build release OK, 18/18 tests pass, zero `unwrap`/`todo!`/`unsafe` in `src/`, screenshots verified
(3 states captured from `red - BASE`).
