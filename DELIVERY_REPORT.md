# Delivery report — Rustbench

## Summary
Native Rust rebuild of Blockbench 5.2.4 focused on the CPM (Customizable Player Models) workflow
and on performance, with a Blockbench-style interface. Single ~18.8 MB release executable with an
egui + wgpu editor, full `.cpmproject` / `.bbmodel` codecs, CPM animation **preview and editing**
(animation list, keyframe list, timeline dock, bone/keyframe inspector, all seven CPM
interpolators), CPM extrude slab rendering, six mesh/image exporters (OBJ + MTL + PNG, binary STL,
glTF 2.0 embedded, Java Block/Item JSON, Bedrock geometry JSON, PNG), texture atlas packing,
texture/UV editor with painting tools, **direct 3D painting on the model**, **texture resizing**
(Scale and Canvas modes), **interactive move/resize/rotate gizmo** in the viewport, outliner with
multi-selection and context menus, Edit/Paint/Animate modes, Blockbench dark palette and embedded
Assistant / Font Awesome / Material Icons fonts.

Two real models ship as fixtures and cover the README, screenshots, tests and benchmarks:
- **`red - BASE`** (`tests/fixtures/red_base.cpmproject`) — 133 cubes, 139 groups, 256x256 UV
  layout over a 512x512 skin, 6 root parts, 0 CPM animations.
- **`ezy_Model`** (`tests/fixtures/ezy_model.cpmproject`) — 100 cubes, 106 groups, 4096x4096 UV
  layout over a 512x512 skin, 6 root parts, 14 CPM animations (including `p`, 54 frames / 8000 ms),
  2 glow cubes, 3 recolored cubes, 3 item renderer groups; used for every README screenshot.

## Units delivered (leaf -> root)
| Unit | Rust location | Oracle | Status |
|---|---|---|---|
| Vanilla part tables | `src/model/parts.rs` | CPM `PlayerPartValues`, `RootGroups` | done |
| Core model + box UV | `src/model/mod.rs` | Blockbench `cube.js updateUV`, `three_custom.js setShape` | done |
| CPM import | `src/io/cpm.rs` | `BlockbenchImport`, `CPMCodec`, `FaceUV` | done |
| CPM export | `src/io/cpm.rs` | `BlockbenchExport`, `ProjectGenerator` | done |
| bbmodel v5 codec | `src/io/bbmodel.rs` | Blockbench bbmodel format + CPM `cpm_data` | done |
| CPM interpolators | `src/anim.rs` | CPM `animation/interpolator/*`, `util/RotationInterpolator` | done |
| Mesh/image exporters | `src/io/export.rs` | Blockbench `obj.js`, `stl.js`, `gltf.js`, `bedrock.js`, `java_block.ts` | done |
| Texture atlas | `src/io/atlas.rs` | Blockbench texture atlas semantics | done (shelf packing) |
| Scene/transforms/picking/camera + extrude slab | `src/render/scene.rs` | Three.js conventions, CPM `BoxRender.ExtrudedMesh` | done |
| wgpu renderer + checkerboard background | `src/render/gpu.rs` | offscreen target + egui native texture + fullscreen checker pass | done |
| Editor state, undo, anim sampling | `src/app.rs` | CPM `Animation`, `InterpolatorChannel`, `AnimFrame` | done |
| Editor actions (copy/paste, rotate, flip, flags, find/replace, CPM parts, keyframes, texture ops, painting, atlas, 3D paint, texture resize, gizmo drag) | `src/app.rs` | Blockbench 5.2.4 menus / CPM animation JSON schema / `textures.js resizeDialog` / `edit_transform.js` | done, covered by `tests/editing.rs` |
| Theme, embedded fonts, widgets | `src/ui/theme.rs`, `assets/fonts/` | Blockbench `.bbtheme` palette, Assistant + FA + Material Icons metrics | done |
| Layout, splitters, status bar | `src/ui/mod.rs` | Blockbench 5.2.4 layout at 1440x900 | done |
| Menu bar, shortcuts, tab bar, mode toolbars | `src/ui/toolbar.rs` | Blockbench 5.2.4 menu inventory (`out/bb_menus.txt`) | done (CPM scope + exporters) |
| Outliner | `src/ui/outliner.rs` | Blockbench outliner (28 px rows, icons, eye, search, context menu) | done |
| Properties tabs (Transform/Project/Textures/Animations/Paint) | `src/ui/properties.rs` | Blockbench properties panel | done |
| Viewport (camera, interactive gizmo, 3D paint, orbit axes, overlays) | `src/ui/viewport.rs` | Blockbench viewport controls / paint mode | done |
| UV / Paint / Textures panels | `src/ui/texture_editor.rs` | Blockbench UV + Paint panels | done |
| Animation panels + timeline | `src/ui/animations.rs` | Blockbench Animate mode / CPM animation frames + interpolator selector | done |
| Dialogs (About, New, Settings, Resize Texture, Find & Replace, close, warnings, error) | `src/ui/dialogs.rs` | Blockbench `resizeDialog` | done |
| CLI (`--info`, `--export`, `--export-cpm`, `--export-bbmodel`, `--bench`, `--new-*`) + GUI entry | `src/main.rs` | — | done |

## Fixtures
- `tests/fixtures/red_base.cpmproject` — copy of the user's `red - BASE.cpmproject`: 133 cubes,
  139 groups, 6 root parts, 256x256 UV layout over a 512x512 skin (`skin.png` 14 634 bytes),
  0 CPM animations; 60 box-UV cubes, 21 cubes with explicit `faceUV`, 52 zero-thickness /
  sub-pixel cubes forced to per-face UV by the importer, 33 mirrored cubes, 0 extrude/glow/recolor.
- `tests/fixtures/ezy_model.cpmproject` — copy of the user's `ezy_Model.cpmproject`: 100 cubes,
  106 groups, 6 root parts, 4096x4096 UV over a 512x512 skin (`skin.png` 21 366 bytes), 14 CPM
  animations (including `p` 54 frames / 8000 ms, `respirar` 4 frames / 3300 ms, `a` 3 frames /
  5000 ms, plus 1-frame vanilla poses/layers), 2 glow cubes, 3 recolored cubes, 3 item renderer
  groups, 100 per-face / zero-thickness cubes. One animation file contains a legacy single-byte
  `ç` (`0xE7`) in its layer name; the importer decodes it leniently and loads all 14 animations
  with no warnings.
- Tests, screenshots and benchmarks run exclusively against `red - BASE` and `ezy_Model`.

## Gate status
| Gate | Result |
|---|---|
| `cargo build --release` | PASS (0 warnings) |
| `cargo test --release` | PASS — 51/51 (6 codec/round-trip + 13 renderer/scene + 19 editor actions + 13 parity) |
| Round-trip idempotence on both real fixtures (`red - BASE`, `ezy_Model`) | PASS |
| `red - BASE` structure/flags test (`red_base_fixture_preserves_all_cubes`) | PASS |
| `ezy_Model` structure/animations/effects test (`ezy_model_fixture_preserves_geometry_animations_and_effects`) | PASS |
| CPM -> bbmodel -> CPM fidelity on both fixtures | PASS |
| Zip layout/schema vs CPM expectations | PASS (on `ezy_Model`) |
| Editor action tests (`tests/editing.rs`, headless `RustbenchApp::headless`) | PASS 19/19 |
| Parity tests (`tests/parity.rs`: interpolators, extrude, exporters, atlas) | PASS 13/13 |
| No `unwrap()`, `expect()`, `todo!()`, `unimplemented!()`, `panic!()`, `unsafe` in `src/` | PASS |
| Screenshot regression (5 states at 1440x900, `ezy_Model`) | PASS — `docs/screenshots/ezy/{editor,paint,animate,project,textures}.png` |
| `verify_gate.py` / `leaf_order.py` | NOT RUN — Python/Node unavailable in this environment |

Round 3 fixes (feedback from the user's friend: "cannot paint the model", "cannot increase the
texture size", "cannot manipulate cubes"):
- **3D painting** — `pick_surface` in `src/render/scene.rs` raycasts the actual textured cube
  triangles (Möller–Trumbore over the same face positions/UVs used by the mesh builder, including
  face rotation, box UV and per-texture UV resolution vs PNG pixel size) and returns cube, face,
  texture and texel; `RustbenchApp::paint_model_at` paints that texel with the active tool
  (Paint, Erase, Pick, Fill), interpolates drag strokes, keeps one undo step per stroke and selects
  the hit face/texture. The viewport implements the Paint-mode drag, shows a brush cursor and
  ignores the overlay buttons.
- **Resize texture** — `RustbenchApp::resize_texture` (undoable, 1–4096 px) plus the "Resize
  texture" dialog (`src/ui/dialogs.rs`, opened from the Textures toolbar, the texture context
  menu, the Textures tab, the Project tab Resolution row and the Image menu): Scale mode performs
  a nearest-neighbour pixel resample keeping every UV untouched (so the model keeps its look with
  more pixels to paint on), Canvas mode pads/crops the canvas with pixels anchored top-left and
  new area transparent. PNG is re-encoded lazily on save/export.
- **Interactive gizmo** — `src/ui/viewport.rs` now hit-tests the X/Y/Z arrows and the center
  handle and highlights the hovered/active handle; `RustbenchApp::begin/update/end_gizmo_drag`
  drags Move (axis planes or free camera-plane move), Resize (`to` side, or both sides with
  `Alt`) and Rotate (parent/world space, 15° snap, `Ctrl` for 1°) from a per-drag element
  snapshot, with a single undo step, a floating drag readout and no selection change when clicking
  the gizmo.

Fixed while implementing parity:
- CPM duplicate group names could collide with literal names (`pupila`, `pupila` -> `pupila1`,
  then a literal `pupila2` produced duplicate `pupila2`); names are now globally unique on import
  so export -> re-import is idempotent (`ezy_Model` round trip passes).
- CPM animation JSON written with a legacy single-byte charset (lone `0xE7` for `ç`) failed to
  parse; the importer now falls back to a mixed UTF-8/Latin-1 decode.
- Extrude slab UVs must be normalised by the PNG pixel size, not the CPM UV resolution (e.g.
  4096 UV over a 512 px skin); covered by `extrude_uses_texture_pixel_size_not_uv_resolution`.
- Animation preview sampled linearly only; it now implements all CPM interpolator kinds, spline
  padding, rotation unwrapping and `floor(step)` visibility.
- CPM animation file names like `v_bow_right__<uuid>.json` showed the raw UUID in the list; the
  fallback display name now strips prefixes and the UUID, and the list scrolls to the selection.

Earlier fixes kept (from the UI/editor-action work):
- pasting a group subtree reserves names before cloning children;
- deleting a locked selection keeps it selected;
- face UV rotation is stored in quarter turns and menu deltas convert degrees;
- `toggle_selected_flag` pushes an undo snapshot;
- paint RGB fields display 0-255 values.

Notes from the `red - BASE` fixture:
- `mirror` is only stored by CPM for box-UV cubes. Cubes with a zero-thickness dimension are
  forced to per-face UV on import and their mirroring is baked into the UV rects (same as the CPM
  plugin's `boxToPFUV`), so the boolean flag is not written back for them; effective UVs still
  match exactly across round trips.
- CPM duplicate cube names are uniquified on import (`cube`, `cube1`, ...) as Blockbench does;
  freshly pasted clones always get fresh names.
- Negative zero (`-0.0`) does not appear in numeric property fields.

## Parity features added in this round
- **CPM extrude rendering** (`src/render/scene.rs`): extrude cubes render as a 6-quad slab — front
  (+Z) and mirrored back (-Z) faces with the `u*ts .. +ceil(w*ts)` × `v*ts .. +ceil(h*ts)` rect
  in texture pixels, plus four walls sampling the adjacent edge texel column/row centre (west =
  left column, east = right column, up = top row, down = bottom row). CPM builds `dx + dy` hidden
  wall strips; one quad per wall is visually identical with nearest sampling and cheaper.
- **CPM interpolators** (`src/anim.rs`, `src/app.rs`, `src/ui/animations.rs`): `poly_loop`
  (default), `poly_single`, `linear_loop`, `linear_single`, `trig_loop`, `trig_single`,
  `no_interpolate`; natural cubic spline with CPM's padded arrays; `RotationInterpolator` unwrap
  in radians; per-channel sampling over all frames; rest-pose fallback for missing components;
  visibility at `floor(step)`; interpolator dropdown in the animation inspector writing
  `interpolator` JSON with undo.
- **Exporters** (`src/io/export.rs`, `src/main.rs --export`, File > Export menu): OBJ + MTL + PNG
  companions (V flipped, triangle winding reversed, per-texture `usemtl`), binary STL, glTF 2.0
  single file with embedded base64 buffer and PNG data URIs (nearest samplers, alpha mask
  materials), Java Block/Item JSON (elements with rotation/`rotated`, UVs scaled to 16, textures
  and particle), Bedrock geometry JSON (`format_version` 1.12.0, bones from groups with negated
  X pivot/rotation, `bb_main` for root cubes, up/down UV quirk), PNG texture export re-encoded
  from current pixels. Geometry is shared with the viewport mesh builder and honours `export`
  flags.
- **Texture atlas** (`src/io/atlas.rs`, `app::pack_atlas`, Image menu + Textures tab): shelf
  packing into the smallest-area power-of-two atlas (max 4096 px), RGBA blit, box-UV cubes
  converted to per-face UVs, mirrored box UVs preserved, UV-resolution-to-pixel scaling, undoable.
- **UI polish** (`src/ui/animations.rs`, `src/ui/toolbar.rs`): cleaned CPM file fallback names,
  animation list auto-scroll to selection, toolbar animation name uses the display name with a
  separator before the time.

## Screenshots (`docs/screenshots/ezy/`, 1440x900, release build, all using `ezy_Model`)
- `editor.png` — Edit mode, `Head` cube selected with the X/Y/Z gizmo at its pivot, Transform tab
  (position/size/pivot/rotation), UV editor, outliner and the Resize texture button in Textures.
- `paint.png` — Paint mode, textured model in the viewport ready for direct 3D painting, 512x512
  texture canvas in the Paint panel, brush/color panel and Textures list.
- `animate.png` — Animate mode, animation `p` at 3200 ms (frame 22/54), selected row visible in
  the animations list, per-frame keyframe list, 54-frame timeline with keyframe diamonds, live
  pose with glow/recolor effects, KEYFRAME inspector for `Head Item`.
- `project.png` — Project tab: name, format CPM, 4096x4096 resolution, CPM settings and
  statistics (100 cubes, 106 groups, 6 root parts, 1 texture).
- `textures.png` — Textures tab with `skin` thumbnail (512x512, 1x) and export buttons.

The old top-level `docs/screenshots/*.png` captures were replaced by `docs/screenshots/ezy/`.

## Benchmarks (release, Windows, `--bench <fixture> 300`)
| Fixture | Import median (avg) | Export median (avg) |
|---|---|---|
| `red_base.cpmproject` | **5.58 ms** (5.63 ms) | **2.84 ms** (2.95 ms) |
| `ezy_model.cpmproject` | **6.40 ms** (6.24 ms) | **3.28 ms** (3.34 ms) |

`--info` on `ezy_Model.cpmproject`: 100 cubes, 106 groups, 1 texture (512x512, UV 4096x4096,
21 366 bytes PNG), 6 root parts, 14 CPM animations, 1 extra file, 0 warnings, load 7.9 ms.

Editor frame (release, `red - BASE`): mesh rebuild 1.24–1.40 ms, CPU render submission
0.09–0.22 ms, steady 144 FPS / 6.75–7.22 ms frame time. Release binary **18,754,048 bytes**
(17.9 MiB).

## Known gaps (not done and why)
- **Generic JavaScript plugin runtime** — not feasible in a native Rust rebuild without embedding
  a JS engine and re-implementing Blockbench's DOM/plugin API; the CPM plugin is built in instead.
- **Mesh / Generic Model elements** — Blockbench's free-form mesh with per-vertex UVs and editing
  tools is not implemented; adding a third node type would touch ~180 matches across 15 files and
  lacks a complete editing UI, so it was left out to keep the app light and stable.
- **FBX, Collada, binary GLB, Java Entity exports, `.cpmmodel` binary import** — not implemented.
- **Extrude** — slab rendering matches CPM visually, but the negative-`textureSize` mirror variant
  is not flipped and geometry does not create per-pixel voxel displacement.
- **copyTransform** — preserved in data (import/export/bbmodel) but not simulated during
  animation preview.
- **Atlas packing** — shelf packing only (no MaxRects/rotation), 4096 px limit, box-UV cubes
  become per-face cubes.
- **CPM animation preview** — `interpolateVal` per-component flag and expression components not
  evaluated; `hidden` animations are listed.
- **Texture resize / 3D paint details** — resize supports Scale (nearest resample, UVs untouched)
  and Canvas (top-left pad/crop, transparent fill) up to 4096 px, without Blockbench's animated
  texture frame count or crop fill color/repeat options; 3D paint interpolates strokes in texture
  space, so a drag across separate UV islands paints a line between them.
- **UI parity** — rebuilt in egui, not pixel-identical; generic Blockbench paint layers/texture
  groups and some panels are simplified.
- **Gate scripts** — `verify_gate.py` / `leaf_order.py` not executed (no Python/Node).
