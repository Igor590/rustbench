# Delivery report — Rustbench

## Summary
Native Rust rebuild of Blockbench 5.2.4 focused on the CPM (Customizable Player Models) workflow
and on performance, now with a Blockbench-style interface. Single ~18 MB release executable with
an egui + wgpu editor, full `.cpmproject` / `.bbmodel` codecs, CPM animation **preview and editing**
(animation list, keyframe list, timeline dock, bone/keyframe inspector), texture/UV editor with
painting tools, outliner with multi-selection and context menus, Edit/Paint/Animate modes,
Blockbench dark palette and embedded Assistant / Font Awesome / Material Icons fonts.

The featured model in the README, screenshots and benchmarks is **`red - BASE.cpmproject`**
(133 cubes, 139 groups, 256x256 UV layout over a 512x512 skin, 6 root parts, 0 CPM animations),
shipped in the repository as `tests/fixtures/red_base.cpmproject`.

## Units delivered (leaf -> root)
| Unit | Rust location | Oracle | Status |
|---|---|---|---|
| Vanilla part tables | `src/model/parts.rs` | CPM `PlayerPartValues`, `RootGroups` | done |
| Core model + box UV | `src/model/mod.rs` | Blockbench `cube.js updateUV`, `three_custom.js setShape` | done |
| CPM import | `src/io/cpm.rs` | `BlockbenchImport`, `CPMCodec`, `FaceUV` | done |
| CPM export | `src/io/cpm.rs` | `BlockbenchExport`, `ProjectGenerator` | done |
| bbmodel v5 codec | `src/io/bbmodel.rs` | Blockbench bbmodel format + CPM `cpm_data` | done |
| Scene/transforms/picking/camera | `src/render/scene.rs` | Three.js conventions ported | done |
| wgpu renderer + checkerboard background | `src/render/gpu.rs` | offscreen target + egui native texture + fullscreen checker pass | done |
| Editor state, undo, anim sampling | `src/app.rs` | CPM `AnimFrame` / `BlockbenchImport.convertAnim` | done |
| Editor actions (copy/paste, rotate, flip, flags, find/replace, CPM parts, keyframes, texture ops, painting) | `src/app.rs` | Blockbench 5.2.4 menus / CPM animation JSON schema | done, covered by `tests/editing.rs` |
| Theme, embedded fonts, widgets | `src/ui/theme.rs`, `assets/fonts/` | Blockbench `.bbtheme` palette, Assistant + FA + Material Icons metrics | done |
| Layout, splitters, status bar | `src/ui/mod.rs` | Blockbench 5.2.4 layout at 1440x900 | done |
| Menu bar, shortcuts, tab bar, mode toolbars | `src/ui/toolbar.rs` | Blockbench 5.2.4 menu inventory (`out/bb_menus.txt`) | done (CPM scope) |
| Outliner | `src/ui/outliner.rs` | Blockbench outliner (28 px rows, icons, eye, search, context menu) | done |
| Properties tabs (Transform/Project/Textures/Animations/Paint) | `src/ui/properties.rs` | Blockbench properties panel | done |
| Viewport (camera, gizmo, orbit axes, overlays) | `src/ui/viewport.rs` | Blockbench viewport controls | done |
| UV / Paint / Textures panels | `src/ui/texture_editor.rs` | Blockbench UV + Paint panels | done |
| Animation panels + timeline | `src/ui/animations.rs` | Blockbench Animate mode / CPM animation frames | done |
| Dialogs (About, New, Settings, Find & Replace, close, warnings, error) | `src/ui/dialogs.rs` | — | done |
| CLI + GUI entry | `src/main.rs` | — | done |

## Fixtures
- `tests/fixtures/red_base.cpmproject` — copy of the user's `red - BASE.cpmproject`: 133 cubes,
  139 groups, 6 root parts, 256x256 UV layout over a 512x512 skin (`skin.png` 14 634 bytes),
  0 CPM animations; 60 box-UV cubes, 21 cubes with explicit `faceUV`, 52 zero-thickness /
  sub-pixel cubes forced to per-face UV by the importer, 33 mirrored cubes, 0 extrude/glow/recolor.
- `tests/fixtures/claude_teste1.cpmproject` — 77 cubes, 83 groups, 6 root parts, 128x128 UV over a
  256x256 skin, 5 CPM animations, CPM effects.
- `tests/fixtures/claude_teste2.cpmproject` — 102 cubes, 108 groups, 6 root parts, 256x256 UV over
  a 256x256 skin, 5 CPM animations, CPM effects.

## Gate status
| Gate | Result |
|---|---|
| `cargo build --release` | PASS (0 warnings) |
| `cargo test --release` | PASS — 32/32 (5 codec/round-trip + 13 renderer/scene + 14 editor actions) |
| Round-trip idempotence on all three real fixtures (`red - BASE`, `Claude_Teste1/2`) | PASS |
| `red - BASE` structure/flags test (`red_base_fixture_preserves_all_cubes`) | PASS |
| CPM -> bbmodel -> CPM fidelity on all three fixtures | PASS |
| Zip layout/schema vs CPM expectations | PASS |
| Editor action tests (`tests/editing.rs`, headless `RustbenchApp::headless`) | PASS 14/14 |
| No `unwrap()`, `expect()`, `todo!()`, `unimplemented!()`, `panic!()`, `unsafe` in `src/` | PASS |
| Screenshot regression (5 states at 1440x900) | PASS — `docs/screenshots/red-base/{editor,paint,animate,project,textures}.png` |
| `verify_gate.py` / `leaf_order.py` | NOT RUN — Python/Node unavailable in this environment |

Fixed while adding the editor action tests:
- pasting a group subtree could create duplicate names among sibling clones (the name is now
  reserved before the children are cloned);
- deleting a locked selection cleared the selection (it now stays selected so it can be unlocked);
- face UV rotation is stored in quarter-turn steps; menu deltas (degrees) are now converted
  correctly (90 deg = one step);
- `toggle_selected_flag` now pushes an undo snapshot;
- paint color RGB fields now display 0–255 values instead of raw 0–1 floats.

Notes from the `red - BASE` fixture:
- `mirror` is only stored by CPM for box-UV cubes. Cubes with a zero-thickness dimension are
  forced to per-face UV on import and their mirroring is baked into the UV rects (same as the CPM
  plugin's `boxToPFUV`), so the boolean flag is not written back for them; effective UVs still
  match exactly across round trips.
- CPM duplicate cube names are uniquified on import (`cube`, `cube1`, ...) as Blockbench does;
  duplicate source group names are preserved, freshly pasted clones always get fresh names.
- Negative zero (`-0.0`) does not appear in numeric property fields.

## UI overhaul (Blockbench 5.2.4 parity in scope)
- **Palette and type**: Blockbench `.bbtheme` colors (`#0f1012` frame, `#1e2127` UI, `#181b1f`
  panels, `#3e90ff` accent, axis colors, status colors); embedded `Assistant` (body),
  `Assistant SemiBold` (headings), `Font Awesome 5 Solid/Regular` and `Material Icons` (all
  licenses shipped in `assets/fonts/`).
- **Chrome**: 30 px menu bar, 34 px tab bar (232 px rounded project tab + `+` + 30 px
  Edit/Paint/Animate mode selector), 40 px per-mode toolbar, 26 px status bar with key hint chips
  and FPS; draggable vertical splitters in both sidebars; collapsible panels.
- **Left sidebar**: Edit = UV panel (face nav, checkered canvas, UV overlay, readout, tool row) +
  Textures list; Paint = large paint canvas + Textures; Animate = Animations + Keyframes.
- **Right sidebar**: top = tabbed properties (Transform/Project/Textures/Animations) or KEYFRAME
  inspector in Animate mode; bottom = Outliner.
- **Viewport**: RMB orbit, MMB pan, wheel zoom, LMB select, selection gizmo, orbit axis widget,
  corner overlay buttons, optional HUD.
- **Animate**: timeline dock (transport, ruler, frame bands, playhead scrub, keyframe diamonds,
  zoom, frame add/remove).

## Screenshots (`docs/screenshots/red-base/`, 1440x900, release build)
- `editor.png` — `red - BASE`, Edit mode, cube selected, Transform tab, UV overlay; 1440x900.
- `paint.png` — `red - BASE`, Paint mode, paint canvas, brush/color panel, textured viewport.
- `project.png` — `red - BASE`, Project tab: format, resolution, CPM settings and statistics
  (133 cubes, 139 groups, 6 root parts, 1 texture).
- `textures.png` — `red - BASE`, Textures tab with `skin` thumbnail and export buttons.
- `animate.png` — `Claude_Teste1` fixture (5 CPM animations; `red - BASE` has 0), animation
  `respirar` at 1700 ms: animation list, frame keyframes, timeline with keyframe diamond, live
  pose and KEYFRAME inspector.

## Benchmarks (release, Windows, `--bench <fixture> 300`)
| Fixture | Import median (avg) | Export median (avg) |
|---|---|---|
| `red_base.cpmproject` (featured) | 5.87–6.04 ms (6.06–6.65 ms) — 4 runs | 2.96–3.12 ms (3.12–3.20 ms) |
| `claude_teste1.cpmproject` | 2.71 ms (2.77 ms) | 1.70 ms (1.78 ms) |
| `claude_teste2.cpmproject` | 5.15 ms (5.41 ms) | 3.19 ms (3.17 ms) |

`--info` on `red - BASE.cpmproject`: 133 cubes, 139 groups, 1 texture (512x512, UV 256x256,
14 634 bytes PNG), 6 root parts, 0 CPM animations, 0 extra files.

Editor frame (release, `red - BASE`): mesh rebuild 1.24–1.40 ms, CPU render submission
0.09–0.22 ms, steady 144 FPS / 6.75–7.22 ms frame time (renderer and mesh path unchanged by the
UI overhaul). Release binary 18.2 MB (17.4 MiB), +2.7 MB for the embedded fonts and new panels.

## Known gaps
- CPM extrude pixel displacement is preserved in data but rendered flat.
- Animation preview interpolates linearly (no per-frame easing curves).
- No generic Blockbench plugin runtime, mesh modelling, other export formats (OBJ/GLTF/Java, etc.)
  or texture atlas packer; those menu entries appear disabled.
- `.cpmmodel` binary import not implemented.
- UI layout/palette/metrics follow Blockbench 5.2.4 but the UI is rebuilt with egui and is not
  pixel-identical.
- `verify_gate.py` / `leaf_order.py` not executed (see above).
