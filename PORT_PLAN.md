# PORT_PLAN.md: Everything in Rust

## 1. Source
- App: Blockbench 5.2.4 (desktop, Electron) with the Customizable Player Models (CPM) plugin.
- Original stack and version: JavaScript/Electron editor (`D:\blockbench`, resources extracted to
  `D:\blockbench-rust\original\src`), CPM plugin Java/JS sources (`D:\blockbench-rust\original\cpm-plugin`,
  fetched from `tom5454/CustomPlayerModels`).
- Where the original lives (read-only): `D:\blockbench` (installed app), `D:\blockbench-rust\original` (oracle sources).
- How to run the original: `D:\blockbench\Blockbench.exe` (visual oracle; driven at 1440x900 with
  `red - BASE.cpmproject` over the Chrome DevTools protocol for layout metrics, screenshots and the
  menu inventory in `out/bb_menus.txt`).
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
| Orbit camera + projection (RMB orbit, MMB pan, wheel zoom, LMB select) | `camera_projection_round_trip`, screenshot regression |
| CPM animation sampling (additive/absolute, interpolation, visibility) | `additive_animation_sampling_uses_cpm_to_blockbench_signs`, `animation_sampling_interpolates_and_handles_visibility` |
| 3D viewport rendering (wgpu offscreen, checkerboard background, egui texture, gizmo, orbit axes) | screenshot regression `docs/screenshots/red-base/{editor,paint}.png` from `red - BASE` |
| Selection / clipboard (copy, cut, paste with +1 X offset, group subtree cloning, unique names) | `editing.rs::copy_paste_clones_cube_with_offset_and_unique_name`, `copy_paste_clones_group_subtree` |
| Delete with locks + parent selection, duplicate, select all/none/invert | `editing.rs::delete_respects_locks_and_selects_parent` |
| Rotate ±90, flip in place / around origin, center pivots, face UV rotation, Box UV toggle | `editing.rs::rotate_selected_90_degrees_swaps_bounds_and_reverses`, `flip_selected_mirrors_two_cube_selection_in_place`, `flags_uv_toggles_and_pivot_center` |
| Flags: visibility, export, shade, mirror UV, lock + undo/redo | `editing.rs::flags_uv_toggles_and_pivot_center` |
| Find & replace names | `editing.rs::find_replace_and_undo_restore_names` |
| CPM parts: second layer, cape, elytra, armor; reset to vanilla rig | `editing.rs::add_cpm_layer2_parts_and_reset_rig` |
| CPM animation editing: create/delete animation, add/update/reset/delete keyframe, edit pos/rot/scale/show, add/remove frame | `editing.rs::animation_keyframe_add_edit_remove_and_frames`, `animation_create_and_delete` |
| Paint tools: pixel, brush, eraser, bucket fill, picker, mirror flag, texture ops (flip/rotate/invert/grayscale/clear) + undo | `editing.rs::texture_operations_are_self_inverse_and_undoable`, `painting_brush_flood_fill_and_picker_pixels` |
| Modes Edit / Paint / Animate and right-panel tab state | `editing.rs::modes_switch_and_keep_right_tab_consistent`, screenshots |
| Outliner, properties tabs, textures list, timeline, dialogs, settings | screenshots `docs/screenshots/red-base/{editor,paint,animate,project,textures}.png` |
| Featured model `red - BASE` fidelity | `cpm_roundtrip_preserves_geometry_and_effects`, `cpm_to_bbmodel_to_cpm_roundtrip`, `red_base_fixture_preserves_all_cubes`, `editing.rs::project_meta_roundtrip_keeps_cpm_fields` |
| CLI: `--info`, `--export-cpm`, `--export-bbmodel`, `--new-cpm`, `--new-bbmodel`, `--bench` | manual runs recorded in `DELIVERY_REPORT.md` |

## 3. Oracle
- Recorder command: n/a for the codecs (fixtures are real CPM projects copied from the original
  samples); conversion oracle = CPM plugin Java sources in `D:\blockbench-rust\original\cpm-plugin`.
- Visual/UI oracle: installed Blockbench 5.2.4 (`D:\blockbench\Blockbench.exe`) running the same
  `red - BASE.cpmproject` at 1440x900; screenshots `out/bb_edit_1440_sel.png`, `out/bb_paint.png`,
  `out/bb_animate.png`, DOM dump `out/bb_dom.txt` and menu/action inventory `out/bb_menus.txt`.
- Fixtures: `tests/fixtures/red_base.cpmproject` (copy of the user's `red - BASE.cpmproject`,
  133 cubes / 139 groups, featured in README and screenshots), `tests/fixtures/claude_teste1.cpmproject`,
  `tests/fixtures/claude_teste2.cpmproject`.
- Nondeterministic values and how they are injected: none in the codecs (new UUIDs/store IDs are
  generated only for newly created or pasted elements, never for imported ones).
- Float tolerance: geometry comparisons in tests use 1e-4 (rounding to 2 decimals on export mirrors
  the plugin's BigDecimal fixer).
- Intentional differences approved by the user: none recorded; documented scope gaps are listed in
  README "Known limitations" (extrude pixel displacement not rendered, linear animation
  interpolation, CPM plugin only, mirror flag baked into UVs for forced per-face cubes as in the
  CPM plugin, UI rebuilt with egui rather than pixel-identical).

## 4. Porting queue (Leaf -> Root, from `leaf_order.py`)
<!-- gate:must-be-checked -->
### Leaf units (no internal imports)
- [x] `model/parts.rs` (CPM `PlayerPartValues`/`RootGroups` tables) -> `src/model/parts.rs`: fixtures `red_base`, `claude_teste1/2`, round trip pass
- [x] `model` data model + box UV (`cube.js updateUV`) -> `src/model/mod.rs`: `render_scene.rs::box_uv_and_rotation_match_blockbench`, pass
- [x] `util/three_custom.js setShape` -> `src/render/scene.rs::push_cube_geometry`: `head_cube_vertices_are_not_collapsed_to_origin`, pass
- [x] `CPMCodec`/`FaceUV`/`BlockbenchImport` -> `src/io/cpm.rs` import: `cpm_roundtrip_preserves_geometry_and_effects`, pass
- [x] `BlockbenchExport`/`ProjectGenerator` -> `src/io/cpm.rs` export: `exported_zip_layout_matches_cpm`, `fresh_cpm_project_roundtrips`, pass
- [x] `theme.rs` palette/fonts/widgets -> `src/ui/theme.rs`: visual comparison with `out/bb_edit_1440_sel.png`, screenshots pass

### Core and integration
- [x] bbmodel v5 codec -> `src/io/bbmodel.rs`: `cpm_to_bbmodel_to_cpm_roundtrip`, pass
- [x] wgpu renderer + checkerboard background -> `src/render/gpu.rs`: screenshots `docs/screenshots/red-base/{editor,paint}.png`
- [x] CPM animation sampling -> `src/app.rs::sample_cpm_animation`: 2 tests pass
- [x] Editor state/undo/file ops/actions -> `src/app.rs`: `tests/editing.rs` 14/14 + manual GUI run + screenshots

### Entrypoint, IPC, UI
- [x] CLI + GUI entry -> `src/main.rs`: `--info`, `--bench`, `--export-*`, GUI launch with file arg
- [x] egui panels (toolbar, outliner, viewport, properties, texture editor, animations, dialogs) -> `src/ui/*`: screenshots
<!-- /gate -->

## 5. UI and desktop parity
<!-- gate:must-be-checked -->
- [x] Assets reused: Blockbench `.bbtheme` palette values re-created as constants; fonts embedded
  from open-licensed families used by Blockbench (Assistant OFL, Font Awesome 5 Free OFL, Material
  Icons Apache 2.0, license files in `assets/fonts/`); no Blockbench JavaScript/HTML code copied;
  textures come from project files (plus procedural checkerboard).
- [x] Each screen and state compared at the same size: 1440x900 against `out/bb_edit_1440_sel.png`,
  `out/bb_paint.png`, `out/bb_animate.png` — menu bar 30 px, tab bar 34 px with 232 px project tab
  and Edit/Paint/Animate selector, left sidebar 332/366 px, right sidebar ~314 px, outliner rows
  28 px, 40 px toolbar, 26 px status bar; see `docs/screenshots/red-base/`.
- [x] Window: 1440x900 default, minimum 1024x640, native title bar with dirty-state title
- [ ] Tray, menus, global shortcuts, single instance: out of scope (in-app menu bar + shortcuts
  Ctrl+Z/Y/S/O/N/D/C/X/V/A/F, Del, F2, F, Space, K, `+`, 1/2/3, Esc)
- [x] Existing user data opens in the port: `red - BASE` and both Claude `.cpmproject` fixtures open, render, edit and export

## 6. Not verified
- `verify_gate.py --lock-oracle` / `leaf_order.py`: Python and Node are not installed in this
  environment, so the gate scripts could not run. Checklist applied manually.
- Real mouse/keyboard interaction in the new UI (gizmo drag, timeline scrub, ordinary color
  picker) was not scripted end-to-end; the underlying editor actions are covered by
  `tests/editing.rs`, rendering/picking/camera math by `tests/render_scene.rs`, and visual states by
  screenshots. Screenshots are driven through the documented `RUSTBENCH_*` automation hooks.
- Blockbench's own UI was compared using captured oracle screenshots and DOM/menu dumps, not by
  pixel diffing.
- `.cpmmodel` binary files are not imported (out of scope; `.cpmproject` and `.bbmodel` are supported).

## 7. Final gate
`python3 <skill>/scripts/verify_gate.py --root .` — not runnable here (no Python). Manual gate:
release build OK with 0 warnings, 32/32 tests pass (5 codec + 13 scene + 14 editing), zero
`unwrap`/`expect`/`todo!`/`panic!`/`unsafe` in `src/`, 5/5 screenshot states captured at 1440x900
(`editor`, `paint`, `animate`, `project`, `textures`).
