# Delivery report — Rustbench

## Summary
Native Rust rebuild of Blockbench 5.2.4 focused on the CPM (Customizable Player Models) workflow
and on performance, with a Blockbench-style interface. Single ~19.1 MB release executable with an
egui + wgpu editor, full `.cpmproject` / `.bbmodel` codecs, CPM-native animation support
(classification identical to CPM's loader, state-driven preview for value layers and poses, full
CPM settings editor, animated texture regions composited live in the viewport, keyframe list,
timeline dock, bone/keyframe inspector, all seven CPM interpolators), CPM extrude slab rendering,
six mesh/image exporters (OBJ + MTL + PNG, binary STL, glTF 2.0 embedded, Java Block/Item JSON,
Bedrock geometry JSON, PNG), texture atlas packing, texture/UV editor with painting tools,
**direct 3D painting on the model**, **texture resizing** (Scale and Canvas modes), **interactive
move/resize/rotate gizmo** in the viewport, **built-in update checker** (GitHub Releases check,
release notes dialog, verified download and in-place executable swap with restart), **no console
window** on GUI launch (CLI output still attaches to the calling terminal), outliner with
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
| CPM animation classification + metadata + dynamic state stepping + animated texture regions | `src/anim.rs` | CPM `AnimationsLoaderV1`, `VanillaPose`, `AnimFrame`, `EditorAnim`, `AnimatedTexture` | done, 9 tests (`tests/cpm_anim.rs`) |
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
| Animation panels + timeline (kind/flag badges, state parameter slider, CPM settings editor, animated textures list, KEYFRAME/ANIMATION tabs) | `src/ui/animations.rs` | Blockbench Animate mode / CPM `AnimationsLoaderV1`, `EditorAnim`, `AnimatedTexture` | done |
| Dialogs (About, New, Settings, Resize Texture, Update, Find & Replace, close, warnings, error) | `src/ui/dialogs.rs` | Blockbench `resizeDialog`; GitHub Releases REST API | done |
| Update checker / installer | `src/update.rs` | GitHub `GET /repos/Igor590/rustbench/releases/latest`, semver 2.0 precedence | done, 8 unit tests + mock end-to-end run |
| CLI (`--info`, `--export`, `--export-cpm`, `--export-bbmodel`, `--bench`, `--check-update`, `--new-*`) + GUI entry | `src/main.rs` | — | done |
| Windows GUI subsystem + console attach for CLI | `src/main.rs` | `consolex = { version = "0.1.0", default-features = false }` | done, PE subsystem 2 |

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
| `cargo test --release` | PASS — 68/68 (8 update + 9 CPM animation + 6 codec/round-trip + 13 renderer/scene + 19 editor actions + 13 parity) |
| Update checker against live GitHub API (`rustbench --check-update`, v0.5.0 build and v0.4.0 build after publishing v0.5.0) | PASS — v0.4.0: `latest: v0.5.0`, exe asset 19,068,416 bytes matching SHA-256, `update available: v0.5.0`; v0.5.0: `up to date` |
| Live update v0.4.0 -> v0.5.0 (copy of the v0.4.0 exe, auto-download hook, real GitHub release) | PASS — downloaded real `rustbench.exe`, verified size/SHA-256, replaced its own exe (`rustbench.exe.old` kept), showing "Rustbench v0.5.0 is installed" |
| Windows console behaviour (release exe) | PASS — PE subsystem 2 (GUI, no console window); `--help`/`--info`/`--bench` attach to the parent console and print; `cmd /c "... --info ... > file 2>&1"` redirects into the file and exits 0 |
| Animated texture preview in the GUI | PASS — same fixture captured at t=100 ms and t=600 ms; only the animated region's pixels change (8x8 probe: 9 diff pixels inside its viewport bounds), 64x64 demo region switches cyan -> magenta |
| Update end-to-end with local mock release (auto-check, dialog, curl download, size/SHA-256 verify, swap, installed dialog) | PASS — copied exe replaced by the mock payload, `.old` backup kept, installed dialog rendered |
| Round-trip idempotence on both real fixtures (`red - BASE`, `ezy_Model`) | PASS |
| `red - BASE` structure/flags test (`red_base_fixture_preserves_all_cubes`) | PASS |
| `ezy_Model` structure/animations/effects test (`ezy_model_fixture_preserves_geometry_animations_and_effects`) | PASS |
| CPM -> bbmodel -> CPM fidelity on both fixtures | PASS |
| Zip layout/schema vs CPM expectations | PASS (on `ezy_Model`) |
| Editor action tests (`tests/editing.rs`, headless `RustbenchApp::headless`) | PASS 19/19 |
| CPM animation tests (`tests/cpm_anim.rs`) | PASS 9/9 |
| Parity tests (`tests/parity.rs`: interpolators, extrude, exporters, atlas) | PASS 13/13 |
| No `unwrap()`, `expect()`, `todo!()`, `unimplemented!()`, `panic!()`, `unsafe` in `src/` | PASS |
| Screenshot regression (1440x900, `ezy_Model` and the animated-texture variant) | PASS — `docs/screenshots/ezy/{editor,paint,animate,project,textures,cpm_animations}.png`, `docs/screenshots/cpm_animated_texture.png` |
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

Round 4 feature (built-in update checker, v0.4.0):
- **Module** — `src/update.rs` (declared in `src/lib.rs`): semantic-version parsing and precedence
  (`parse_version`, `compare_versions`, `is_newer`), GitHub release JSON parsing with exe/zip
  assets and `digest: sha256:...` extraction (`parse_release`), HTTPS transport through the system
  `curl.exe` with `CREATE_NO_WINDOW` (`http_get`, `http_download`, `fetch_latest_release`),
  SHA-256 via `sha2` (`sha256_hex`, `sha256_file`, `verify_download`), in-place swap keeping
  `rustbench.exe.old` (`swap_file`, `install_downloaded`, `cleanup_old_executable`), browser-open
  and relaunch helpers, and the `UpdateManager` state machine (`Idle`, `Checking`, `UpToDate`,
  `Available`, `Downloading`, `Installed`, `Error`) polled from a channel every frame so network
  work never blocks the UI.
- **Startup/manual flow** — `RustbenchApp::new` starts a silent check on launch (skipped with
  `RUSTBENCH_NO_UPDATE_CHECK`, screenshot-only runs, or a saved preference). A newer release
  opens the Update dialog automatically; the Help menu entry shows `Check for Updates...` /
  `Update Available: vX.Y.Z` / `Downloading...` / `Update Installed: ... (restart)` and retries
  from error states; About and Settings expose manual check buttons; the auto-check toggle is
  persisted in `%APPDATA%\Rustbench\settings.json` (`load_auto_check` / `save_auto_check`).
- **Dialog** — `src/ui/dialogs.rs::update_dialog`: checking spinner, up-to-date state, available
  release with version/date/scrollable notes, **Download & Install**, **Open Release Page**,
  **Later**; downloading state; installed state with **Restart now** (reopens the project when
  clean, warns when dirty); error state with retry. The download worker verifies byte size and
  SHA-256 before `swap_file`, then copies the new executable into the running binary's path.
- **CLI** — `rustbench --check-update` runs the same fetch/parse/compare path and prints current
  version, latest release, exe asset size/digest and update status.
- **Dependencies** — `sha2 = "0.11.3"` added with `cargo add` (pulls `digest`, `block-buffer`,
  `crypto-common`, `cpufeatures`, `hybrid-array`, `typenum`, `const-oid`); no async runtime.
- **Tests** — 8 unit tests in `src/update.rs` plus end-to-end verification against a local mock
  release server (auto-check → available dialog with `ezy_Model` loaded; auto-download → verified
  install over a copied exe → installed dialog; target replaced and `rustbench.exe.old` kept)
  and live GitHub API check via `--check-update`.

Round 5 feature (CPM-native animations, animated textures, console fix, v0.5.0):
- **Console window fix** — `src/main.rs` switches release builds to the Windows GUI subsystem
  (`#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`), so opening a project from
  Explorer no longer leaves a `cmd` window behind the editor. On Windows the `consolex` crate
  (version 0.1.0, `default-features = false`, added with `cargo add`) attaches to the parent
  console when the process is a CLI invocation (`is_gui_invocation` checks whether both the raw
  stdout and stderr handles are null; redirected/piped output skips the attach and is written
  untouched). When a new console had to be allocated the process waits for a key so its output
  stays readable.
- **CPM animation classification** (`src/anim.rs`) — `CpmAnimMeta { kind, pose, raw_name, looping,
  additive, hidden, command, layer_controlled, must_finish, is_property, interpolate_value,
  interpolate, priority, order, max_value, layer_default, group }`, `anim_meta`, `clean_file_stem`
  and `dynamic_step`. Classification mirrors `AnimationsLoaderV1.loadAnimation`: `v_<pose>` file
  stems are prefix-matched against the `VanillaPose` table in enum order (dynamic when the pose
  has a state getter), `c_` is a custom pose, `g_` takes its type from the name prefix
  (`$layer$`, `$value$`, `$pre$`, `$post$`, else gesture), `s_`/`f_` are setup/finish. Defaults
  match the loader: priority/order/layerDefault 0, maxValue 100 (`0` behaves as 255),
  layerControlled and interpolateVal true, rest false.
- **State-driven preview** (`src/app.rs`) — value layers and state-driven poses sample
  `dynamic_step(param, frames) = (int)(param.clamp(0,1) * 1000) % 1001 / 1001 * frames` from a
  manual 0..1 parameter (`AnimPlayer.param`); they ignore the clock and disable playback. Timed
  animations keep play/stop/speed/scrub, now through `anim_set_time`/`anim_current_frame`.
- **CPM settings editor** (`src/ui/animations.rs`, `RustbenchApp::set_anim_property`) — edit
  duration, raw name (prefix-aware), the eight flag chips, priority/order, maxValue/layerDefault
  for value layers, group (empty removes the key) and interpolator; one undo step per change,
  written back into the animation JSON with CPM semantics. Keyframe creation now writes CPM
  defaults for the three components: additive animations write zero pos/rot/scale, absolute
  animations write the element's rest pose, and `color` is CPM hex (`ffffff` or cube recolor).
- **Animated textures** (`src/anim.rs`, `src/render/gpu.rs`, `src/app.rs`) — `config.json`
  `textures.<sheet>.anim[]` is parsed into `AnimatedRegion { from, start, size, frame_count,
  frame_time, an_x, interpolate }`; `apply_animated_regions` composites the current frame strip
  (stepped copy, or RGB blend between current and next frame with the current frame's alpha when
  `interpolate` is true; `frame = floor(t / frameTime) % frameCount`). The GPU upload hashes the
  composed RGBA with FNV so the texture is re-uploaded only when the frame changes, and
  `RUSTBENCH_TEXTURE_ANIM_TIME` freezes the clock for screenshots.
- **UI** — Animate-mode right panel now has **KEYFRAME** / **ANIMATION** tabs (`bone_panel` +
  `animations::settings_panel`); the ANIMATIONS tab shows the classified list with colored kind
  badges, duration/frame count and LOOP/ADD chips (bounded scroll list), a PREVIEW section with
  the state slider for dynamic animations and an ANIMATED TEXTURES summary; the timeline dock
  shows the state-driven playhead and disables play for dynamic animations; the right property
  tab strip shrinks to fit four tabs (`compact`); `--info` prints per-animation badges, a type
  summary and animated regions.
- **Tests** — `tests/cpm_anim.rs` (9 tests) covers classification, the `ezy_Model` fixture (14
  animations: 12 POSE including dynamic `bow_left`/`bow_right`, 2 LAYER), `dynamic_step`, value
  layer sampling through the app parameter, animated-region parsing, stepped and interpolated
  compositing, keyframe defaults and metadata editing with undo/JSON write-back.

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
- `ezy/cpm_animations.png` — Animate mode with the right panel on the **ANIMATION** tab,
  `bow_right` selected: POSE · BOW_RIGHT badge, state parameter slider, CPM settings chips and
  the state-driven timeline; left panel shows the classified animation list (`LAYER`,
  `POSE · BOW_LEFT`, `POSE · GLOBAL`, ...) and keyframes.
- `docs/screenshots/cpm_animated_texture.png` — Animations tab of a copy of `ezy_Model` whose
  `skin` declares a 2-frame / 500 ms animated region (64x64 at (128,0), X axis): the viewport
  shows frame 0 (cyan body) at t = 100 ms, the UV canvas shows the source sheet with both frames,
  and the panel lists the region under ANIMATED TEXTURES.
- `docs/screenshots/update.png` — Update dialog (v0.4.0 build, simulated v0.5.0 release served
  by a local mock endpoint, `ezy_Model` loaded): version/date, release notes, Download & Install,
  Open Release Page and Later.

The old top-level `docs/screenshots/*.png` captures were replaced by `docs/screenshots/ezy/`.

## Benchmarks (release, Windows, `--bench <fixture> 300`)
| Fixture | Import median (avg) | Export median (avg) |
|---|---|---|
| `red_base.cpmproject` | **8.77 ms** (8.96 ms) | **4.36 ms** (4.46 ms) |
| `ezy_model.cpmproject` | **9.49 ms** (9.71 ms) | **5.20 ms** (5.32 ms) |

The v0.4.0 executable measured side by side under the same machine load gives the same medians
(e.g. `red_base` 8.20–8.71 ms import / 4.23–4.38 ms export, `ezy_Model` 9.73 ms / 5.18 ms), so the
new classification and animated-texture parsing add no measurable import/export cost; the higher
absolute numbers compared with the v0.4.0 notes are machine load, not a regression.

`--info` on `ezy_Model.cpmproject`: 100 cubes, 106 groups, 1 texture (512x512, UV 4096x4096,
21 366 bytes PNG), 6 root parts, 14 CPM animations (12 POSE, 2 LAYER; `bow_left`/`bow_right`
marked state-driven), 0 animated texture regions, 1 extra file, 0 warnings, load 10.8 ms.

Editor frame (release, `red - BASE`): mesh rebuild 1.24–1.40 ms, CPU render submission
0.09–0.22 ms, steady 144 FPS / 6.75–7.22 ms frame time. Release binary **19,068,416 bytes**
(18.2 MiB).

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
- **CPM animation preview** — `interpolateVal` per-component interpolation and expression
  components are not evaluated; CPM's live game state is replaced by the manual state parameter
  slider and layers/value layers are sampled on the whole model rather than through the in-game
  layer stack; `hidden` animations are listed. Editing covers CPM animations; Blockbench's generic
  animation format is preserved in `.bbmodel` round trips only.
- **Animated textures** — `config.json` `textures.<sheet>.anim[]` regions are composited live in
  the viewport texture only (the 2D UV canvas and exported PNG keep the source sheet); there is
  no UI to create or edit animated regions yet, they are read from the project and listed in the
  Animations tab and `--info`.
- **Texture resize / 3D paint details** — resize supports Scale (nearest resample, UVs untouched)
  and Canvas (top-left pad/crop, transparent fill) up to 4096 px, without the Resize Texture
  dialog's animated texture frame count or crop fill color/repeat options; 3D paint interpolates
  strokes in texture space, so a drag across separate UV islands paints a line between them.
- **Auto-update** — checks GitHub Releases over HTTPS with the system `curl.exe`, downloads the
  full `rustbench.exe` asset (no incremental/delta patches) and swaps it beside the running
  executable, so the executable's folder must be writable and a release must attach an `.exe`
  asset; integrity checks rely on the asset SHA-256 digest from the GitHub API over HTTPS (no
  Authenticode/code-signing verification). Only the auto-check preference is persisted; other
  settings reset per launch.
- **UI parity** — rebuilt in egui, not pixel-identical; generic Blockbench paint layers/texture
  groups and some panels are simplified.
- **Gate scripts** — `verify_gate.py` / `leaf_order.py` not executed (no Python/Node).
