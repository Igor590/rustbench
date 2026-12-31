# PORT_PLAN.md: Everything in Rust

## 1. Source
- App: Blockbench 5.2.4 (desktop, Electron) with the Customizable Player Models (CPM) plugin.
- Original stack and version: JavaScript/Electron editor (`D:\blockbench`, resources extracted to
  `D:\blockbench-rust\original\src`), CPM plugin Java/JS sources (`D:\blockbench-rust\original\cpm-plugin`,
  fetched from `tom5454/CustomPlayerModels`, full tarball extracted under
  `out/cpm-src-extract/CustomPlayerModels-master`).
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
| CPM properties: glow, recolor, extrude, hidden, dva, copyTransform, itemRenderer, storeID | `cpm_roundtrip_preserves_geometry_and_effects`; `ezy_model_fixture_preserves_geometry_animations_and_effects` (glow 2, recolor 3, itemRenderer groups 3); extrude/copyTransform exercised by `parity.rs` and codec round-trip paths |
| bbmodel v5 import/export incl. CPM metadata (`cpm_data`, `cpm_data.anims`) | `cpm_to_bbmodel_to_cpm_roundtrip` |
| Cube geometry + box UV + per-face UV + rotation (Blockbench `setShape`/`updateUV`) | `render_scene.rs::box_uv_and_rotation_match_blockbench`, `head_cube_vertices_are_not_collapsed_to_origin` |
| CPM extrude slab rendering (front/back + edge-bleed walls, texture-pixel UVs) | `parity.rs::extrude_cube_renders_six_quad_slab_with_edge_uvs`, `extrude_uses_texture_pixel_size_not_uv_resolution`, `export_buffers_respect_export_flag_and_extrude` |
| Transforms: Euler XYZ, pivot rotation, parent hierarchy | `euler_xyz_matches_three_js_order`, `origin_rotation_rotates_around_pivot`, `node_world_multiplies_parent_group_transforms`, `mesh_vertices_follow_group_rotation` |
| Ray picking + group preference + hidden cubes | `picking_hits_front_of_head_and_misses_empty_space`, `hidden_cubes_are_not_drawn_or_picked` |
| Orbit camera + projection (RMB orbit, MMB pan, wheel zoom, LMB select) | `camera_projection_round_trip`, screenshot regression |
| CPM animation sampling (7 interpolators, spline padding, rotation unwrap, additive/absolute, rest fallback, visibility) | `render_scene.rs::additive_animation_sampling_uses_cpm_to_blockbench_signs`, `animation_sampling_interpolates_and_handles_visibility`; `parity.rs::interpolators_match_cpm_kernels`, `trig_interpolators_follow_sine_easing`, `no_interpolate_steps_and_wraps_like_cpm`, `spline_interpolators_pass_through_frames_and_wrap`, `rotation_channels_unwrap_and_take_the_short_way`, `sampled_animation_respects_interpolator_field` |
| Animation interpolator selector (7 kinds) with undo | `editing.rs::animation_interpolator_can_be_read_and_changed_with_undo` |
| CPM animation classification (VanillaPose, layer/value/setup/finish/gesture), state-driven `dynamic_step` preview, CPM settings editor, animated textures (`config.json` `anim[]`) | `tests/cpm_anim.rs` (9 tests: classification, fixture, dynamic step, value-layer sampling, region parsing, stepped/interpolated compositing, keyframe defaults, metadata editing/undo); screenshots `docs/screenshots/ezy/cpm_animations.png`, `docs/screenshots/cpm_animated_texture.png` |
| Windows GUI launch without console window; CLI attaches to the invoking console, redirects stay intact | PE subsystem 2 check, direct `--help`/`--info`/`--bench` runs, `cmd /c "... --info ... > file 2>&1"` |
| 3D viewport rendering (wgpu offscreen, checkerboard background, egui texture, gizmo, orbit axes) | screenshot regression `docs/screenshots/ezy/{editor,paint}.png` from `ezy_Model` |
| Selection / clipboard (copy, cut, paste with +1 X offset, group subtree cloning, unique names) | `editing.rs::copy_paste_clones_cube_with_offset_and_unique_name`, `copy_paste_clones_group_subtree` |
| Delete with locks + parent selection, duplicate, select all/none/invert | `editing.rs::delete_respects_locks_and_selects_parent` |
| Rotate ±90, flip in place / around origin, center pivots, face UV rotation, Box UV toggle | `editing.rs::rotate_selected_90_degrees_swaps_bounds_and_reverses`, `flip_selected_mirrors_two_cube_selection_in_place`, `flags_uv_toggles_and_pivot_center` |
| Flags: visibility, export, shade, mirror UV, lock + undo/redo | `editing.rs::flags_uv_toggles_and_pivot_center` |
| Find & replace names | `editing.rs::find_replace_and_undo_restore_names` |
| CPM parts: second layer, cape, elytra, armor; reset to vanilla rig | `editing.rs::add_cpm_layer2_parts_and_reset_rig` |
| CPM animation editing: create/delete animation, add/update/reset/delete keyframe, edit pos/rot/scale/show, add/remove frame | `editing.rs::animation_keyframe_add_edit_remove_and_frames`, `animation_create_and_delete` |
| Paint tools: pixel, brush, eraser, bucket fill, picker, mirror flag, texture ops (flip/rotate/invert/grayscale/clear) + undo | `editing.rs::texture_operations_are_self_inverse_and_undoable`, `painting_brush_flood_fill_and_picker_pixels` |
| Texture atlas packing (shelf, power-of-two, pixel blit, UV remap, box-UV conversion, undo) | `parity.rs::atlas_plan_shelf_packs_into_power_of_two`, `atlas_packing_blits_pixels_and_remaps_box_and_face_uvs`; `editing.rs::pack_atlas_is_undoable_and_requires_two_textures` |
| Mesh/image exports: OBJ+MTL+PNG, binary STL, glTF 2.0 embedded, Java Block/Item JSON, Bedrock geometry JSON, PNG | `parity.rs::mesh_exporters_produce_consistent_files`, `exporters_handle_ezy_fixture_and_format_parsing`; CLI manual run recorded in `DELIVERY_REPORT.md` |
| Modes Edit / Paint / Animate and right-panel tab state | `editing.rs::modes_switch_and_keep_right_tab_consistent`, screenshots |
| Outliner, properties tabs, textures list, timeline, dialogs, settings | screenshots `docs/screenshots/ezy/{editor,paint,animate,project,textures,cpm_animations}.png`, `docs/screenshots/cpm_animated_texture.png` |
| Featured models `red - BASE` and `ezy_Model` fidelity | `cpm_roundtrip_preserves_geometry_and_effects`, `cpm_to_bbmodel_to_cpm_roundtrip`, `red_base_fixture_preserves_all_cubes`, `ezy_model_fixture_preserves_geometry_animations_and_effects`, `editing.rs::project_meta_roundtrip_keeps_cpm_fields` |
| CLI: `--info`, `--export <fmt>`, `--export-cpm`, `--export-bbmodel`, `--new-cpm`, `--new-bbmodel`, `--bench` | manual runs recorded in `DELIVERY_REPORT.md` |

## 3. Oracle
- Recorder command: n/a for the codecs (fixtures are real CPM projects copied from the user's
  models); conversion oracle = CPM plugin Java sources in `D:\blockbench-rust\original\cpm-plugin`
  and the extracted upstream tree `out/cpm-src-extract/CustomPlayerModels-master` (interpolators,
  `RotationInterpolator`, `BoxRender.ExtrudedMesh`, loaders/exporters, `AnimationsLoaderV1`,
  `VanillaPose`, `AnimFrame`, `EditorAnim`, `AnimatedTexture`).
- Exporter oracle: Blockbench 5.2.4 `src/formats/standards/obj.js`, `stl.js`, `gltf.js`,
  `bedrock/bedrock.js`, `java/java_block.ts`.
- Visual/UI oracle: installed Blockbench 5.2.4 (`D:\blockbench\Blockbench.exe`) at 1440x900;
  screenshots `out/bb_edit_1440_sel.png`, `out/bb_paint.png`, `out/bb_animate.png`, DOM dump
  `out/bb_dom.txt` and menu/action inventory `out/bb_menus.txt`.
- Fixtures: `tests/fixtures/red_base.cpmproject` (copy of the user's `red - BASE.cpmproject`,
  133 cubes / 139 groups, 0 animations) and `tests/fixtures/ezy_model.cpmproject` (copy of the
  user's `ezy_Model.cpmproject`, 100 cubes / 106 groups, 14 animations, glow/recolor/itemRenderer),
  the only two fixtures used in README, screenshots, tests and benchmarks.
- Nondeterministic values and how they are injected: none in the codecs (new UUIDs/store IDs are
  generated only for newly created or pasted elements, never for imported ones).
- Float tolerance: geometry comparisons in tests use 1e-4 (rounding to 2 decimals on export mirrors
  the plugin's BigDecimal fixer); interpolator comparisons use 1e-6.
- Intentional differences approved by the user: none recorded; documented scope gaps are listed in
  README "Known limitations" and `DELIVERY_REPORT.md` "Known gaps" (no JS plugin runtime, no mesh
  modelling, no FBX/Collada/GLB/Java Entity export, extrude slab approximation, copyTransform not
  simulated in preview, shelf-only atlas, egui UI not pixel-identical).

## 4. Porting queue (Leaf -> Root, from `leaf_order.py`)
<!-- gate:must-be-checked -->
### Leaf units (no internal imports)
- [x] `model/parts.rs` (CPM `PlayerPartValues`/`RootGroups` tables) -> `src/model/parts.rs`: fixtures `red_base`, `ezy_model`, round trip pass
- [x] `model` data model + box UV (`cube.js updateUV`) -> `src/model/mod.rs`: `render_scene.rs::box_uv_and_rotation_match_blockbench`, pass
- [x] `util/three_custom.js setShape` -> `src/render/scene.rs::push_cube_geometry`: `head_cube_vertices_are_not_collapsed_to_origin`, pass
- [x] `CPMCodec`/`FaceUV`/`BlockbenchImport` -> `src/io/cpm.rs` import: `cpm_roundtrip_preserves_geometry_and_effects`, pass
- [x] `BlockbenchExport`/`ProjectGenerator` -> `src/io/cpm.rs` export: `exported_zip_layout_matches_cpm`, `fresh_cpm_project_roundtrips`, pass
- [x] `animation/interpolator/*` + `RotationInterpolator` -> `src/anim.rs`: 6 parity tests pass
- [x] `AnimationsLoaderV1` / `VanillaPose` / `EditorAnim` / `AnimatedTexture` -> `src/anim.rs` (classification, metadata, `dynamic_step`, animated regions): 9 tests in `tests/cpm_anim.rs` pass
- [x] `BoxRender.createTexturedExtruded`/`ExtrudedMesh` -> `src/render/scene.rs::push_extruded_slab`: 3 parity tests pass
- [x] `theme.rs` palette/fonts/widgets -> `src/ui/theme.rs`: visual comparison with `out/bb_edit_1440_sel.png`, screenshots pass

### Core and integration
- [x] bbmodel v5 codec -> `src/io/bbmodel.rs`: `cpm_to_bbmodel_to_cpm_roundtrip`, pass
- [x] Blockbench exporters -> `src/io/export.rs`: `mesh_exporters_produce_consistent_files`, `exporters_handle_ezy_fixture_and_format_parsing`, pass
- [x] Texture atlas -> `src/io/atlas.rs` + `app::pack_atlas`: 3 tests pass
- [x] wgpu renderer + checkerboard background -> `src/render/gpu.rs`: screenshots `docs/screenshots/ezy/{editor,paint}.png`
- [x] CPM animation sampling -> `src/app.rs::sample_cpm_animation` + `src/anim.rs`: 8 tests pass
- [x] CPM-native animation UI (kind badges, state slice slider, CPM settings editor, animated textures, KEYFRAME/ANIMATION right tabs) -> `src/ui/animations.rs` + `src/ui/properties.rs` + `src/render/gpu.rs`: screenshots `ezy/cpm_animations.png`, `cpm_animated_texture.png`
- [x] Editor state/undo/file ops/actions -> `src/app.rs`: `tests/editing.rs` 19/19 + manual GUI run + screenshots (v0.3.0 adds 3D paint, texture resize, interactive gizmo)
- [x] Update checker/installer -> `src/update.rs` + `src/ui/dialogs.rs`: 8 unit tests, live GitHub API `--check-update`, mock release end-to-end (check, download, SHA-256 verify, swap, installed dialog)

### Entrypoint, IPC, UI
- [x] CLI + GUI entry -> `src/main.rs`: `--info`, `--bench`, `--export`, `--export-*`, `--check-update`, GUI launch with file arg; GUI subsystem in release + `consolex` attach for CLI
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
  28 px, 40 px toolbar, 26 px status bar; see `docs/screenshots/ezy/`.
- [x] Window: 1440x900 default, minimum 1024x640, native title bar with dirty-state title
- [ ] Tray, menus, global shortcuts, single instance: out of scope (in-app menu bar + shortcuts
  Ctrl+Z/Y/S/O/N/D/C/X/V/A/F, Del, F2, F, Space, K, `+`, 1/2/3, Esc)
- [x] Existing user data opens in the port: `red - BASE` and `ezy_Model` `.cpmproject` fixtures
  open, render, edit, animate and export (all formats)

## 6. Not verified
- `verify_gate.py --lock-oracle` / `leaf_order.py`: Python and Node are not installed in this
  environment, so the gate scripts could not run. Checklist applied manually.
- Real mouse/keyboard interaction in the new UI (gizmo drag, timeline scrub, ordinary color
  picker, native file dialogs for the new exporters) was not scripted end-to-end; the underlying
  functions are covered by `tests/editing.rs`, `tests/parity.rs` and the CLI, and visual states by
  screenshots driven through the documented `RUSTBENCH_*` automation hooks.
- Blockbench's own UI was compared using captured oracle screenshots and DOM/menu dumps, not by
  pixel diffing.
- Exported files were validated structurally in tests and by manual CLI runs; they were not opened
  in Minecraft, Blockbench or a third-party glTF viewer in this environment.
- `.cpmmodel` binary files are not imported (out of scope; `.cpmproject` and `.bbmodel` are supported).
- The update Restart button was not clicked in the automated run; the download/verify/swap path
  was exercised end to end with a mock release (installed dialog shown, exe replaced, `.old`
  backup kept) and the live GitHub API was checked with `--check-update`. The v0.5.0 release was
  checked from the installed v0.4.0 build with `--check-update` (`latest: v0.5.0`), but a real
  in-place self-update was not clicked through inside the GUI.

## 7. Final gate
`python3 <skill>/scripts/verify_gate.py --root .` — not runnable here (no Python). Manual gate:
release build OK with 0 warnings, 68/68 tests pass (8 update + 9 CPM animation + 6 codec + 13 scene +
19 editing + 13 parity), zero `unwrap`/`expect`/`todo!`/`panic!`/`unsafe` in `src/`, 6/6 screenshot
states captured at 1440x900 (`editor`, `paint`, `animate`, `project`, `textures`, `ezy/cpm_animations`)
plus `docs/screenshots/cpm_animated_texture.png` with `ezy_Model`, PE subsystem 2 verified.
