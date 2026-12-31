<div align="center">

# Rustbench

**Native Rust rebuild of Blockbench 5.2.4 with full Customizable Player Models (CPM) plugin support — built for speed, styled like the original.**

[![Rust](https://img.shields.io/badge/Rust-2024-18181B?style=flat-square&logo=rust&logoColor=FF2A2A)](https://www.rust-lang.org)
[![egui](https://img.shields.io/badge/UI-egui%200.38%20%2B%20wgpu%2030-18181B?style=flat-square&logo=rust&logoColor=FF2A2A)](https://github.com/emilk/egui)
[![License](https://img.shields.io/badge/license-MIT-18181B?style=flat-square)](LICENSE)
[![Tests](https://img.shields.io/badge/tests-68%20passing-18181B?style=flat-square)](#testing)

<img src="docs/screenshots/ezy/editor.png" alt="Rustbench editor with the ezy_Model CPM model open in Edit mode" width="100%" />

</div>

## Why

Blockbench is an Electron app: a Chromium renderer, a JavaScript editor and a plugin runtime for
every workflow. Rustbench rebuilds the editor as a single native executable (~19.0 MB) with a wgpu
renderer and keeps the part that matters for Minecraft players: the **CPM plugin** — import, edit,
preview and export `.cpmproject` archives with every CPM property, animation, description and extra
file preserved — inside a UI that follows Blockbench's layout, palette and iconography.

- **Fast I/O** — the featured **`red - BASE`** project (133 cubes, 139 groups, 256x256 UV layout
  over a 512x512 skin) imports in **~8.8 ms** (median) and exports in **~4.4 ms**; the animated
  **`ezy_Model`** (100 cubes, 106 groups, 14 CPM animations, 4096x4096 UV over a 512x512 skin)
  imports in **~9.5 ms** and exports in **~5.2 ms** (release build, median of 300 runs). The v0.4.0
  binary measured side by side under the same machine load gives the same medians, so the v0.5.0
  animation and animated-texture parsing adds no measurable cost.
- **Fast rendering** — **~1.3 ms** to rebuild the scene mesh for `red - BASE` (1 596 faces,
  3 192 triangles, 6 384 vertices across the opaque and translucent buffers) and **~0.1 ms** of CPU
  render submission per frame; the editor sits at the display refresh rate (144 FPS on the test
  machine). CPM animated texture regions are recomposited only when their frame changes.
- **CPM-native animations** — every animation is classified the way CPM's own loader does it
  (vanilla pose, custom pose, layer, value layer, gesture, setup, finish), state-driven poses and
  value layers are previewed with the manual state parameter and CPM's exact
  `(int)(v*1000) % 1001 / 1001 * frames` stepping, all CPM editor settings are editable in place,
  and CPM animated textures declared in `config.json` (`textures.<sheet>.anim[]`) are composited
  live in the viewport (stepped or interpolated, X or Y strip).
- **Clean launch** — GUI launches open no console window; CLI invocations print to the terminal
  they were started from, and redirected or piped output is left untouched.
- **Exact geometry** — cube vertices, face order, box-UV layout, UV rotation, CPM extrude slabs and
  all seven CPM animation interpolators (spline, linear, trigonometric, step — loop and single) are
  ported from Blockbench and the CPM Java sources, so models and animations look the same as in
  CPM/Blockbench.
- **Export anywhere** — `.cpmproject`, `.bbmodel`, Wavefront OBJ (+MTL +PNG), binary STL, glTF 2.0
  (single file with embedded buffer and PNG textures), Minecraft Java Block/Item JSON, Bedrock
  geometry JSON and PNG textures, from the File menu or the `--export` CLI.
- **Blockbench look** — original `.bbtheme` palette (`#0f1012` frame, `#1e2127` panels,
  `#3e90ff` accent), Assistant body font, Font Awesome + Material Icons glyphs, 30 px menu bar,
  34 px tab bar with Edit/Paint/Animate mode switch, 28 px outliner rows, colored-corner numeric
  fields, bottom status bar with key hints and FPS.
- **No stubs** — every feature listed below works end to end; `todo!()`, `unimplemented!()`,
  `unwrap()` and `unsafe` do not appear in `src/`.

## Screenshots

| Edit mode — interactive gizmo, Transform tab, UV panel, outliner | Paint mode — 3D painting on the model, texture canvas, brush and color |
|---|---|
| ![Edit mode](docs/screenshots/ezy/editor.png) | ![Paint mode](docs/screenshots/ezy/paint.png) |
| **Animate mode — timeline and keyframe editor** | **Project tab — CPM settings and statistics** |
| ![Animate mode](docs/screenshots/ezy/animate.png) | ![Project tab](docs/screenshots/ezy/project.png) |
| **Animate mode — ANIMATION tab: CPM preview, state slider, flags** | **Animations tab — live CPM animated texture region** |
| ![CPM animation settings](docs/screenshots/ezy/cpm_animations.png) | ![CPM animated texture preview](docs/screenshots/cpm_animated_texture.png) |

All five workspace captures (including `textures.png`) show **`ezy_Model`**
(`tests/fixtures/ezy_model.cpmproject`, the user's animated CPM model): 100 cubes, 106 groups,
6 root parts, 4096x4096 UV layout over a 512x512 `skin.png`, 14 CPM animations (including the
54-frame / 8000 ms animation `p`), glow/recolor effects and item renderer groups. `animate.png`
shows `p` at 3200 ms (frame 22/54) with the animation list scrolled to the selection, the per-frame
keyframe list, the scrubbing timeline, the live viewport pose and the keyframe inspector.

`cpm_animations.png` shows the Animate-mode right panel switched to its **ANIMATION** tab with the
state-driven pose `bow_right` selected: POSE · BOW_RIGHT badge, the Pose parameter slider at 0.000,
CPM settings (duration, name, Loop/Additive/Hidden/Command chips) and the "1 frames · state"
timeline, while the left panel shows the classified animation list (`LAYER`, `POSE · BOW_LEFT`,
`POSE · GLOBAL`, ...). `cpm_animated_texture.png` shows the Animations tab of a copy of `ezy_Model`
whose `skin` declares a 2-frame / 500 ms animated region (64x64 at (128,0), X axis): the viewport
shows frame 0 (cyan body) at t = 100 ms and the panel lists the region under ANIMATED TEXTURES.

## Features

### Blockbench-style workspace
- **Chrome** — menu bar (File, Edit, mode menus, Tools, View, Help, CPM), project tab bar with
  close/`+`, Edit / Paint / Animate mode switcher, per-mode center toolbar, 26 px status bar with
  key-hint chips and FPS counter.
- **Menus** — File (New CPM Project, New Free Project, Open, Save, Save As, Export to OBJ / STL /
  glTF / Java Block / Bedrock Geometry / PNG, Settings); Edit (Undo/Redo, Cut/Copy/Paste, Add
  Cube/Group, Duplicate, Rename, Delete, Find and Replace, Unlock Everything, Selection, Editing
  Mode); Transform (Rotate ±90 on X/Y/Z, Flip around origin or in place, Center Pivot, toggle
  Visibility/Export/Shade/Mirror UV/Lock, Move); UV (Zoom, Select Face, Box/Mirror UV, face
  rotation, overlay/pixel-grid toggles); Image (Flip X/Y, Rotate CW/CCW, Invert, Grayscale, Pack
  Texture Atlas, Clear); Paint (tool, mirror, grid, overlay, brush size); Animation (new/delete
  animation, add frame, add/delete keyframe, play/pause, speed); Keyframe (add, delete, reset to
  rest pose); Timeline (play, jump to start/end, zoom); Tools (Main Tools, Remove Blank Faces);
  View (Camera presets Front/Back/Left/Right/Top/Bottom, Reset View, Focus on Selection, toggles
  for ground grid, checkerboard, gizmo, FPS, performance overlay, Reset Layout); Help (**Check for
  Updates...** / **Update Available: vX.Y.Z**, About, Import Notes); CPM (Skin Type, Project
  Settings, Animations, effects Glow/Recolor/Hidden, Add Parts, Reset Vanilla Rig).
- **Outliner** (bottom-right) — 28 px rows with chevrons, folder/cube icons, indentation, eye
  visibility toggle, lock badge, inline rename (F2 / double-click), search (`Ctrl+F`), sort,
  collapsed-state memory, multi-selection (`Ctrl` toggle, `Shift` range), selection count, add menu
  (cube, group, CPM parts), folder/duplicate/sort buttons, context menu (rename, duplicate,
  copy/cut, add cube/group inside, visibility, lock, center pivot, delete).
- **Properties** (top-right, Blockbench tab strip with accent bar and kebab) — **Transform**:
  Position / Size / Pivot Point / Rotation / Inflate with colored-corner fields, icon actions
  (center pivot, etc.) and toggle chips (Box UV, Mirror UV, Visible, Export, Shade, Locked), UV
  section (UV offset, autouv, face buttons N/E/S/W/U/D, texture selector, UV rect), CPM section
  (glow, extrude, recolor color, extrude UV, store ID, regenerate) or group inspector (pivot,
  rotation, visibility/export/hidden/disable vanilla animation/locked, copy transform, item
  renderer, store ID). **Project**: name, format, resolution, box UV, CPM skin type, hide head if
  skull, armor/bed offsets, invisible glow, statistics. **Textures**: list with thumbnails,
  add/load/remove, "Pack Atlas (merge all textures)", export. **Animations** (ANIMATIONS tab, shown
  whenever an animation is previewed or edited): animation list with kind badges, preview
  controls (play/stop/speed/scrub, or a state parameter slider for CPM value layers and
  state-driven poses), the full CPM settings editor (see CPM animations below) and the
  animated-texture region list.
- **3D viewport** — wgpu offscreen renderer (opaque + translucent passes, per-texture batches,
  glow/recolor shading, CPM extrude slabs, ground grid, checkerboard background), orange selection
  outline, hover outline, X/Y/Z selection gizmo with center handle (parent or world space), colored
  orbit axis widget, hover pick preview. **Interactive gizmo**: drag the X/Y/Z arrows in Edit mode
  to **Move / Resize / Rotate** the selection (Move also has a free center handle on the camera
  plane; Resize grows the `to` side with `Alt` growing both sides; Rotate snaps to 15° and `Ctrl`
  for 1°; drag readout shows the live value; one undo step per drag). Camera: **RMB drag orbit**,
  **MMB drag pan**, **wheel zoom**, **LMB click select** (`Ctrl` selects the group, clicking a
  selected cube selects its group), double-click or `F` focuses, view presets in View menu.
- **UV / Textures panel** (left, Edit mode) — header with `UV` + resolution + fit button, face
  navigation (North/East/South/West/Up/Down), checkered texture canvas with wheel zoom and fit,
  live UV overlay for the selected cube(s) with the active face highlighted, U/V/W/H readout, tool
  row (paint toggle, eyedropper, fit, zoom, flip, rotate, pixel grid, color swatch), and the
  Textures list with 32 px thumbnails, resolution/scale subtitle, add/load/remove, **Resize
  texture**, save as PNG and "switch to Paint mode".
- **Dialogs** — About (with Check for Updates), New CPM project (resolution + skin type), Settings
  (grid, checkerboard, gizmo, HUD, gizmo space, FPS, paint options, update preference, reset
  layout), **Resize texture** (width/height with 2x/128+/512/1024 presets, Scale vs Canvas mode),
  **Update** (checking, up to date, available with release notes, downloading, installed/restart,
  errors), Find and Replace, Close project confirmation, import notes, error dialog.
- **Shortcuts** — `Ctrl+Z` / `Ctrl+Shift+Z` / `Ctrl+Y`, `Ctrl+S` / `Ctrl+Shift+S`, `Ctrl+O`,
  `Ctrl+N`, `Ctrl+D`, `Ctrl+C/X/V`, `Ctrl+A`, `Ctrl+F`, `Delete`, `F`, `Space` play/pause, `K`
  add keyframe, `F2` rename, `+` add cube, `1`/`2`/`3` switch Edit/Paint/Animate, `Escape`
  cancel. Menu entries for features outside the ported scope (mesh tools, Java Entity / FBX
  export, etc.) are shown disabled, like Blockbench's own disabled actions.

### Modes
- **Edit** — Move / Resize / Rotate / Pivot / Vertex tool strip, Parent/World gizmo space dropdown,
  flip button, **drag-able viewport gizmo** (Move along X/Y/Z or free on the camera plane; Resize
  pulls the `to` side along one axis or both sides with `Alt`; Rotate around X/Y/Z with 15° snap
  and `Ctrl` for 1° fine steps, working in parent or world space), selection transforms (rotate
  ±90° around selection center, mirror on X/Y/Z around the selection center or world origin,
  center pivots), copy/cut/paste (paste shifts +1 on X, clones entire group subtrees, keeps names
  unique, assigns new UUIDs and store IDs), duplicate, delete (skips locked elements and selects
  the parent), select all/none/invert, lock/unlock, find & replace names, 64-step undo/redo.
- **Paint** — **paint directly on the 3D model**: clicking and dragging on the viewport raycasts
  the actual cube triangles, maps the hit through the face UVs (including box UV, per-face UV,
  face rotation and UV resolution vs PNG pixel size) to a texture pixel and paints with the active
  brush (Paint, Erase, Pick, Fill), interpolating strokes between pointer positions and showing a
  brush cursor; the hit cube face and texture become selected. The large 2D texture canvas also
  supports Brush, Eraser, Bucket Fill and Color Picker; brush size, opacity, color swatches + RGB
  fields; mirror painting, pixel grid, live UV overlay; texel RGBA readout; image operations
  (Flip X/Y, Rotate CW/CCW, Invert, Grayscale, Clear) and **Resize Texture** with undo. The
  viewport hides the transform gizmo while painting.
- **Animate** — animations panel (add/delete/play, duration, frame count, colored kind badges —
  POSE, CUSTOM POSE, LAYER, VALUE LAYER, GESTURE, SETUP, FINISH — plus LOOP/ADD chips and
  duration/frame count in every row; cleaned fallback names for CPM files like
  `v_bow_right__<uuid>.json` -> `bow_right`), per-frame keyframe list, timeline dock (jump to
  start/end, step frame, play/pause, time readout, ruler with adaptive ticks, frame bands, playhead
  scrubbing by click/drag, keyframe diamonds, zoom via buttons or wheel, add/remove frame) and the
  right panel with **KEYFRAME** / **ANIMATION** tabs: the Keyframe tab adds or updates a keyframe
  for the selected bone/cube at the playhead (`K`), edits visibility, position, rotation and scale,
  deletes the keyframe and switches the interpolator; the **ANIMATION** tab previews the selected
  animation — timed animations get play/stop/speed/scrub, while CPM **value layers** and
  **state-driven vanilla poses** get a state parameter slider (0..1) that drives CPM's
  `dynamic_step` frame selection like the in-game layer/pose state, with the timeline showing
  "N frames · state" and the playhead following the parameter. Create a new CPM animation from
  scratch from either panel. Playback and scrubbing sample every channel through the animation's
  CPM interpolator and apply the live pose in the viewport.
- **Texture / image editor** — flip, rotate, invert, grayscale, clear, pixel paint, brush, flood
  fill, picker, PNG load/save, blank texture creation, **Resize Texture** (Scale mode resamples
  the image with nearest neighbour and keeps all UVs so the model looks identical with more pixels
  to paint on; Canvas mode keeps existing pixels at the top-left, fills the new area transparent
  and leaves UVs untouched; 1–4096 px, undoable); PNG re-encoding is deferred until save.
  **Pack Texture Atlas** merges every texture into one power-of-two atlas (shelf packing) and
  remaps cube UVs.

### CPM parts, effects and properties
- **CPM part buttons** (Tools / CPM menus and outliner `+`): add cape, elytra, armor parts, and
  second-layer duplicates of the six player parts (`head_dup`, `body_dup`, ...), skipped if
  already present.
- **Reset to vanilla rig** — rebuilds the classic/slim six-part rig while keeping textures.
- **Effects**: glow (full-bright in the shader), recolor (textured or colour-only cubes, plus
  animated colour channels), extrude (CPM slab rendering: the cube becomes a textured front/back
  pair plus four walls that stretch the adjacent edge texels across the thickness, using the CPM
  `u`/`v`/`textureSize` rect in texture-pixel space), hidden, copy transform (resolved against the
  source part at import and rebuilt on export), item renderer slots.
- **CPM animations** — animations are read from and written back to `animations/*.json` verbatim;
  new animations and keyframes use the CPM frame/component schema (`storeID`, `pos`, `rotation`,
  `scale`, `show`, `color`). Classification mirrors CPM's `AnimationsLoaderV1.loadAnimation`:
  - `v_<pose>...` files are matched against the `VanillaPose` enum in order (`bow_left`,
    `bow_right`, `climbing_on_ladder`, `falling`, `global`, `running`, `sleeping`, `sneak_walk`,
    `sneaking`, `walking`, ...); poses with a state getter (`hasStateGetter`) are dynamic;
  - `c_` files are custom poses; `g_` files take their type from the name prefix — `$layer$`
    layer, `$value$` value layer, `$pre$` setup, `$post$` finish, otherwise gesture; `s_`/`f_`
    setup/finish; unknown prefixes stay "Unknown". Display names strip the prefix and the UUID;
  - **state-driven preview**: value layers and state-driven poses ignore the clock and sample frame
    `dynamic_step(param, frames) = (int)(param.clamp(0,1) * 1000) % 1001 / 1001 * frames` from a
    manual parameter (0..1), shown as "value X / maxValue" for value layers (`maxValue` 0 behaves
    as 255, matching `value_max`) or as the pose parameter. Timed animations play, stop, change
    speed and scrub as before;
  - **CPM settings editor** (ANIMATIONS tab and Animate-mode ANIMATION tab): duration, raw `name`
    (keeping or adding `$layer$`/`$value$`/`$pre$`/`$post$` prefixes), toggle chips for `loop`,
    `additive`, `hidden`, `command`, `layerControlled`, `mustFinish`, `isProperty`, `interpolateVal`,
    `priority` / `order`, `maxValue` / `layerDefault` (value layers), `group` (cleared -> key removed)
    and the interpolator. CPM loader defaults are used when keys are missing (priority/order/
    layerDefault 0, maxValue 100, layerControlled and interpolateVal true, rest false). Every edit
    is one undo step and is written back into the animation JSON;
  - **animated textures**: `textures.<sheet>.anim[]` from `config.json` is parsed into regions
    (`from`, `start`, `size`, `frameCount`, `frameTime`, `anX`, `interpolate`); the viewport texture
    is recomposited on the CPU only when the frame changes — stepped copies of the frame strip, or
    RGB blending between the current and next frame with the current frame's alpha when
    `interpolate` is true (`frame = floor(t / frameTime) % frameCount`). Regions are listed under
    ANIMATED TEXTURES and in `--info`;
  - sampling mirrors CPM's `Animation` + `InterpolatorChannel`:
  - interpolators `poly_loop` (default), `poly_single`, `linear_loop`, `linear_single`,
    `trig_loop`, `trig_single`, `no_interpolate` (step);
  - cubic splines are natural splines over the padded frame array (loop: `N+5` samples at
    `x = -2..N+2`; single: clamped endpoints at `x = -1..N`), matching Apache Commons Math as used
    by CPM;
  - rotation channels are converted to radians, unwrapped through CPM's `RotationInterpolator`
    rules (350° -> 10° passes through 360°) and converted back to degrees;
  - visibility is evaluated at `floor(step)`, and frames missing a component fall back to the rest
    pose (absolute) or channel defaults (additive), like CPM's `AnimFrame.toArray`;
  - loop animations wrap `time % duration`, one-shot animations clamp.

### CPM format (`.cpmproject`)
- `config.json`: elements tree with `pos`, `rotation`, `show`, `showInEditor`, `dup`, `storeID`,
  `disableVanillaAnim`, `nameColor`; cubes with `offset`, `size`, `mcScale`, `inflate`, `mirror`,
  `singleTex`, `extrude`, `glow`, `recolor`, `hidden`, `texture`, `textureSize`, `u`, `v`,
  `faceUV`, `children`, `copyTransform`, `itemRenderer`.
- Face UV conversion (`faceUV` <-> per-face UV rects), `singleTex`/`extrude` texture sheets,
  `boxToPFUV` (box UV -> per-face UV), UP/DOWN face rotation handling, degenerate UV rect
  preservation and the all-zero empty-rect rule from the plugin's `FaceUV.isEmpty`.
- Duplicate group names receive globally unique suffixes on import (`pupila`, `pupila1`, then a
  literal `pupila2` does not collide) so export -> re-import is idempotent.
- Lenient charset decoding for animation/description JSON: CPM on Windows occasionally writes
  legacy single-byte characters (e.g. a lone `0xE7` for `ç` in `$layer$Cabeça`); those files now
  load without warnings.
- `description.json`, `animations/*.json`, `anim_enc.json`, `textures` / `firstPersonHand` /
  `scaling` / `scalingEx` config sections and unknown zip entries are preserved byte-for-byte.
- Store IDs are preserved and deterministic on export, matching the plugin's `RootGroups` table
  for vanilla parts and custom root parts.

### Blockbench format (`.bbmodel` v5.0)
- Round-trips CPM projects through bbmodel with full fidelity: cubes and groups carry their CPM
  properties, animations are kept verbatim, and CPM metadata (`skinType`, `removeArmorOffset`,
  `scaling`, `desc`, `textures`, `firstPersonHand`, `cpm_data.anims`) travels in project `cpm_data`.
- Embedded `data:image/png;base64` textures, outliner with legacy inline groups, resolution and
  Box UV flags.

### Mesh and image exports
| Format | Output | Notes |
|---|---|---|
| Wavefront OBJ | `<name>.obj` + `<name>.mtl` + `<tex>.png` per texture | `v` / `vt` (V flipped) / `vn`, triangles with reversed Blockbench winding, `usemtl` per texture batch, `map_Kd` in the MTL |
| Binary STL | `<name>.stl` | 80-byte header, triangle count, 50 bytes per triangle with face normals |
| glTF 2.0 | `<name>.gltf` (single JSON file) | Embedded base64 buffer, PNG data-URI images, accessors/bufferViews/samplers/materials per texture batch, nearest filtering, `MASK` alpha |
| Java Block/Item | `<name>.json` (+ PNG companions) | `elements` with `from`/`to`/`rotation`/`rotated`, faces with `uv` scaled to 16, `texture` refs, `texture_size` and `textures` (including `particle`) |
| Bedrock geometry | `<name>.geo.json` | `format_version` 1.12.0, `minecraft:geometry` with texture width/height, bones from groups (pivot/rotation with X negated), root cubes in `bb_main`, box UV and per-face UV rules |
| PNG texture | `<tex>.png` | Re-encoded from current RGBA pixels so unsaved paint edits are included |

Geometry comes from the same mesh builder as the viewport (`render::scene::build_export_buffers`),
so box UV, per-face UV, rotations, inflate, extrude slabs and glow/recolor tints match what is on
screen. Cube and group `export` flags are honoured; editor visibility (eye icon) does not hide
geometry from exports, matching Blockbench.

### Automatic updates
- **Startup check** — the app silently queries `GET https://api.github.com/repos/Igor590/rustbench/releases/latest`
  (through Windows' built-in `curl.exe`, no async runtime) and compares the release tag against the
  compiled-in version with semantic-version precedence. If a newer version exists, the **Update
  available** dialog opens with the release notes; if the build is current, nothing pops up.
- **Manual check** — Help > **Check for Updates...** (label changes to **Update Available:
  vX.Y.Z** / Downloading / Update Installed) or the button in About; the Settings dialog has a
  "Check for updates automatically on startup" toggle persisted in
  `%APPDATA%\Rustbench\settings.json`, and shows the running version with **Check now...**.
- **Download, verify, install** — **Download & Install** downloads the release `rustbench.exe`
  asset in a background thread, checks its byte size and SHA-256 against GitHub's `digest` field,
  moves the running executable to `rustbench.exe.old` and places the new binary in its spot; the
  installed dialog offers **Restart now** (reopens the current project when it has no unsaved
  changes). The `.old` backup is cleaned up on the next start. Release page and retry buttons
  cover failures, and portable installs are updated in place with no installer.
- **CLI** — `rustbench --check-update` prints the current version, latest GitHub release, asset
  size/SHA-256 and whether an update is available.

![Update dialog with a simulated v0.5.0 release over ezy_Model](docs/screenshots/update.png)

### Texture atlas
- **Pack Texture Atlas** (Image menu, Textures tab, `io::atlas::pack_project_atlas`) shelf-packs
  every texture into one power-of-two atlas (up to 4096 px, smallest-area layout), blits the RGBA
  pixels, converts box-UV cubes to per-face UVs with the remapped rects (mirrored box UVs keep
  mirrored rects), remaps face textures/UVs and scales from the texture's UV resolution to its
  pixel size (CPM skins such as 4096 UV over 512 px). Undoable and covered by tests.

## Performance

Measured on the development machine with `rustbench --bench <fixture> 300` (release profile,
median of 300 import/export round trips):

| Fixture | Cubes / groups / anims | UV / skin | Import median (avg) | Export median (avg) |
|---|---|---|---|---|
| **`red_base.cpmproject`** (`red - BASE`) | 133 / 139, 0 animations | 256x256 over 512x512 | **8.77 ms** (8.96) | **4.36 ms** (4.46) |
| **`ezy_model.cpmproject`** (`ezy_Model`) | 100 / 106, 14 animations | 4096x4096 over 512x512 | **9.49 ms** (9.71) | **5.20 ms** (5.32) |

The v0.4.0 executable benchmarked side by side under the same machine load gives the same medians
(within run-to-run noise); the slower absolute numbers compared with the v0.4.0 notes reflect the
machine being busier during this measurement, not a code change.

In-editor frame budget (release build, `red - BASE`, HUD enabled from Settings):
mesh rebuild **1.24–1.40 ms** (133 cubes, 1 596 faces, 3 192 triangles, 6 384 vertices across the
opaque and translucent buffers), CPU render submission **0.09–0.22 ms**, steady **144 FPS**
(frame time 6.75–7.22 ms, dominated by vsync). Release executable: **19.1 MB** (18.2 MiB).
Debug build measures 67–72 FPS.

Design choices behind those numbers:
- textures are decoded once with the `image` crate and kept as RGBA; PNG re-encoding after pixel
  painting is deferred until save/export;
- the scene mesh is rebuilt and uploaded only when the project, selection, hover or animation pose
  changes — camera orbit/pan/zoom only updates a uniform buffer;
- extrude cubes are drawn as a 6-quad slab (CPM draws `dx + dy` extra hidden strips); animation
  sampling builds one spline per channel per query;
- draw calls are batched per texture;
- egui textures for the UV panel are refreshed only when `texture_rev` changes;
- the UI is immediate-mode egui with custom-painted rows, fields and toolbars (no web view, no
  DOM, no JavaScript runtime).

## Quick start

Requirements: Rust toolchain (edition 2024, tested with the toolchain in `D:\rust`) and a Vulkan /
DX12 / Metal capable GPU (wgpu).

```powershell
cargo build --release
.\target\release\rustbench.exe                     # open the editor
.\target\release\rustbench.exe model.cpmproject    # open a file directly
.\target\release\rustbench.exe tests\fixtures\ezy_model.cpmproject   # animated model
```

CLI commands:

```
rustbench [file.cpmproject|file.bbmodel]        open the editor (GUI)
rustbench --info <file>                         print project summary
rustbench --export-cpm <in> <out.cpmproject>    convert any supported file to CPM
rustbench --export-bbmodel <in> <out.bbmodel>   convert any supported file to bbmodel
rustbench --export <fmt> <in> <out>             export obj|stl|gltf|java|bedrock|png
rustbench --new-cpm <out.cpmproject>            write a fresh CPM starter project
rustbench --new-bbmodel <out.bbmodel>           write a fresh bbmodel project
rustbench --bench <file> [iterations]           time import/export round trips
rustbench --check-update                        check GitHub Releases for a newer version
```

### Automation hooks (used for screenshot regression)

| Variable | Effect |
|---|---|
| `RUSTBENCH_OPEN=<file>` | open a project at startup |
| `RUSTBENCH_SELECT=<name>` | select the first cube/group with that name |
| `RUSTBENCH_MODE=edit\|paint\|animate` | start in the given mode |
| `RUSTBENCH_TAB=element\|project\|textures\|animations` | right panel tab |
| `RUSTBENCH_TEXTOOL=paint\|erase\|pick\|fill\|none` | active paint tool |
| `RUSTBENCH_ANIM=<index\|name>` / `RUSTBENCH_ANIM_TIME=<ms>` | preview a CPM animation at a given time |
| `RUSTBENCH_ANIM_TAB=animation` | start with the Animate-mode right panel on the ANIMATION tab |
| `RUSTBENCH_TEXTURE_ANIM_TIME=<ms>` | freeze the CPM animated-texture clock at a given time (viewport screenshots) |
| `RUSTBENCH_SCREENSHOT=<png>` / `RUSTBENCH_SCREENSHOT_FRAMES=<n>` | save a screenshot and exit |
| `RUSTBENCH_NO_UPDATE_CHECK=1` | skip the automatic startup update check |
| `RUSTBENCH_UPDATE_API_URL=<url>` | use another release endpoint (enables local mock servers for tests; `RUSTBENCH_UPDATE_ALLOW_HTTP=1` allows plain localhost HTTP without the URL override) |
| `RUSTBENCH_UPDATE_AUTO_DOWNLOAD=1` | automation hook: start downloading as soon as an update is offered |

The screenshots in `docs/screenshots/ezy/` were captured at 1440x900:

```powershell
$env:RUSTBENCH_OPEN   = "tests\fixtures\ezy_model.cpmproject"
$env:RUSTBENCH_SELECT = "Head Item"
$env:RUSTBENCH_MODE   = "animate"        # edit | paint
$env:RUSTBENCH_ANIM   = "p"
$env:RUSTBENCH_ANIM_TIME = "3200"
$env:RUSTBENCH_SCREENSHOT        = "docs\screenshots\ezy\animate.png"
$env:RUSTBENCH_SCREENSHOT_FRAMES = "60"
.\target\release\rustbench.exe
```

## Architecture

```
src/
  model/      core data model (cubes, faces, groups, textures, CPM metadata) + vanilla part tables
  anim.rs     CPM interpolator kernels (natural cubic spline, linear, trig, step, rotation unwrap),
              CPM animation classification/metadata, dynamic_step, animated texture compositing
  io/         cpm.rs (.cpmproject zip codec), bbmodel.rs (bbmodel v5 codec),
              export.rs (OBJ/MTL, STL, glTF 2.0, Java block, Bedrock, PNG), atlas.rs, mod.rs
  render/     scene.rs (transforms, mesh builder, extrude slabs, picking, orbit camera)
              gpu.rs   (wgpu pipelines, offscreen + checkerboard targets, animated texture upload)
  ui/         theme.rs (palette, embedded fonts, helpers), mod.rs (layout, splitters, status bar)
              toolbar.rs (menus, shortcuts, tab bar, mode toolbars), outliner.rs, properties.rs
              viewport.rs, texture_editor.rs, animations.rs, dialogs.rs
  app.rs      editor state, file/edit/paint/animation operations, undo history, sampling, hooks
  update.rs   GitHub Releases update checker, verification, in-place installer, settings file
  main.rs     CLI + GUI entry point (Windows GUI subsystem in release, console attach for CLI)
assets/fonts/ embedded Assistant (OFL), Font Awesome 5 Free (OFL), Material Icons (Apache 2.0)
```

- **Coordinates** follow Blockbench: X right, Y up, Z south, units in pixels (16 px = 1 block);
  the character faces -Z.
- **Transforms** use Three.js `Euler` order `'XYZ'` (`Rx * Ry * Rz`) applied around each element's
  origin: `T(origin) * R * T(-origin)`, multiplied parent-to-child.
- **Renderer**: wgpu 30 via eframe/egui 0.38; offscreen `Rgba8Unorm` target + `Depth32Float`,
  opaque pass (alpha test), blended pass with depth write off for translucent pixels, line
  pipeline for grid/outlines, fullscreen checkerboard background pass. The mesh shader applies
  simple hemisphere + key lighting, glow full-bright and CPM recolor tint.
- **CPM animations**: frame components are converted from CPM space to Blockbench space with the
  same rules as the plugin (`x`/`y` negated, non-additive frames relative to the rest pose) and
  every channel is sampled through `anim::sample_channel` with the animation's interpolator.
- **Windows entry point**: release builds use the GUI subsystem (`windows_subsystem = "windows"`),
  so launching the editor creates no console window. When the executable is started from an
  existing console with its output redirected (pipes, `>`, `2>&1`, `cmd /c`), the `consolex`
  attach path is skipped and stdout/stderr are written normally.

## Testing

```powershell
cargo test
```

68 tests, all passing:

- `src/update.rs` unit tests (8 tests) — semantic-version parsing/ordering (`v` prefix,
  pre-releases, build metadata, invalid input), GitHub release JSON parsing (exe/zip assets,
  SHA-256 digests, API/format errors), SHA-256 verification and download mismatch detection,
  executable swap/backup, update phase labels and the manager's auto/manual UI rules.
- `tests/cpm_anim.rs` (9 tests) — CPM animation classification on real file names (`v_bow_left`,
  `v_global_*`, `g_Cabeça`, `g_Serio`, `c_`, `$value$`, `$pre$`, `$post$`, unknown prefix),
  the `ezy_Model` fixture (14 animations: 12 POSE including dynamic `bow_left` / `bow_right`,
  2 LAYER `Cabeça` / `Serio`), `dynamic_step` wrap/rounding semantics, sampling value layers
  through the app's parameter slider, `config.json` `textures.<sheet>.anim[]` parsing, stepped
  and interpolated animated texture compositing (RGB blend, current-frame alpha), keyframe
  defaults (additive zeroes, absolute rest pose, CPM `color` hex) and CPM metadata editing with
  undo and JSON write-back.
- `tests/cpm_roundtrip.rs` (6 tests) — CPM round trip and idempotence for both real fixtures
  (`red - BASE`, `ezy_Model`); a dedicated `red_base` test asserting 133 cubes, 139 groups, 6 root
  parts, 512x512 skin, 60 box-UV / 73 per-face cubes (21 explicit `faceUV` + 52 zero-thickness
  cubes forced by the importer), 33 mirrored cubes and the CPM project flags; a dedicated
  `ezy_model` test asserting 100 cubes, 106 groups, 6 root parts, 4096x4096 UV over a 512x512
  skin, 14 parsed animations (including the 54-frame `p` and the legacy-charset layer name),
  2 glow cubes, 3 recolored cubes and 3 item renderer groups; CPM -> bbmodel -> CPM round trip;
  exported zip layout/schema; fresh starter rig geometry against `ProjectGenerator`.
- `tests/render_scene.rs` (13 tests) — rig mesh bounds, head geometry regression, Euler order,
  pivot rotation, parent transform multiplication, group rotation in the mesh, Blockbench box-UV
  layout and 90-degree UV rotation, ray picking, hidden cubes, selection outline/grid line counts,
  camera projection round trip, additive animation sign mapping, interpolation and visibility.
- `tests/editing.rs` (19 headless app tests via `RustbenchApp::headless`) — find & replace + undo,
  copy/paste of cubes and whole group subtrees, delete with lock handling and parent selection,
  90-degree rotate round trip, in-place mirror, visibility/box UV/face UV/pivot-center flags with
  undo/redo, CPM keyframe add/edit/reset/remove and frame add/remove (on `ezy_Model`, 4-frame
  `respirar`), animation create/delete, animation interpolator read/change with undo, atlas pack
  with undo/redo, texture operations with undo, brush/flood-fill/paint pixel precision, CPM
  second-layer parts + export + reset rig, mode switching, and the `red - BASE` structure;
  **3D paint on the model** (raycast face/UV pick, stroke interpolation and single undo step,
  pick and bucket fill through the viewport), **Resize texture** (Scale mode 2x pixel resample
  with UVs untouched, Canvas mode pad and crop keeping pixels top-left, undo chain and invalid
  sizes) and **interactive gizmo** (Move along Y, Resize one-sided and Alt both-sides, Rotate
  around X with 15° snap, undo restoring every drag).
- `tests/parity.rs` (13 tests) — CPM interpolator kernels (linear, trig, step, natural cubic
  splines, rotation unwrapping), `sample_cpm_animation` interpolator selection, extrude slab
  geometry and edge UVs (including UV-resolution vs texture-pixel-size regression), export flag
  handling, OBJ/STL/glTF/Java/Bedrock/PNG structural validation on `red - BASE` and `ezy_Model`,
  atlas shelf planning and pixel/UV remapping.

The updater was also verified end to end against a local mock release server (auto-check opens
the available dialog, download through `curl.exe`, size + SHA-256 verification, swap of a copied
executable and the installed/restart dialog), against the live GitHub API via
`rustbench --check-update`, and live from v0.4.0 to v0.5.0: a copy of the v0.4.0 build run with
the auto-download hook fetched the published v0.5.0 release, verified its size and SHA-256,
replaced its own executable (kept as `rustbench.exe.old`) and showed "Rustbench v0.5.0 is
installed".

The Windows console fix was verified on the release executable: the PE subsystem is `2` (GUI),
`--help` / `--info` / `--bench` run from PowerShell share the parent console and print normally,
and `cmd /c "... --info ... > file 2>&1"` writes the output to the file and exits 0. The animated
texture preview was verified in the GUI by capturing the same model at t = 100 ms (frame 0) and
t = 600 ms (frame 1): with a small 8x8 probe region the two captures differ in 9 pixels, all
inside the viewport bounds of that region, and with the 64x64 demo region used in the screenshot
the body switches from cyan to magenta while the rest of the frame stays identical.

The fixtures are real CPM projects: `red_base.cpmproject` is `red - BASE.cpmproject` (133 cubes,
139 groups, 0 animations) and `ezy_model.cpmproject` is `ezy_Model.cpmproject` (100 cubes,
106 groups, 14 animations, glow/recolor effects, item renderer groups). The oracle for conversions
is the CPM plugin's Java source (`BlockbenchImport`, `BlockbenchExport`, `CPMCodec`,
`ProjectGenerator`, `FaceUV`, `RootGroups`, `animation/interpolator/*`,
`util/RotationInterpolator`, `BoxRender.ExtrudedMesh`) and Blockbench's own exporters
(`obj.js`, `stl.js`, `gltf.js`, `bedrock.js`, `java_block.ts`); the visual oracle is the installed
Blockbench 5.2.4 at 1440x900.

## Known limitations

- **Not a literal 1:1 Blockbench clone**: there is no generic JavaScript plugin runtime (the CPM
  plugin is built in, so third-party Blockbench JS plugins do not run), no free-form mesh
  modelling or per-vertex mesh editing (Mesh / Generic Model element type), no skin presets
  library, no UV packing tools beyond **Pack Texture Atlas**, and no Bedrock/Java entity animation
  editing beyond CPM animations.
- **Export formats not implemented**: FBX, Collada (DAE), binary `.glb`, Java Entity (`.java` /
  `.json` entity models), `.cpmmodel` binary import, OptiFine/JPM/Other model formats, and
  Blockbench's screenshot/PNG-sequence renderer.
- **Extrude effect**: rendered as the CPM slab (front/back image + four edge-bleed walls) rather
  than individually displaced skin pixels per geometry voxel; the negative `textureSize` mirror
  variant is not flipped. Data (`u`, `v`, `textureSize`) is imported/edited/exported and rendered
  on the slab.
- **copyTransform**: preserved on import/export and in `.bbmodel`, but the viewport preview does
  not simulate the source part's animation onto the copying part.
- **Atlas packing**: shelf packing into one power-of-two atlas up to 4096 px; textures larger
  than that or not fitting fail with a toast; no rotation/maxrects packing, and box-UV cubes are
  converted to per-face UVs.
- **Mirror flag on forced per-face cubes**: when a box-UV cube has a zero/sub-pixel dimension,
  CPM's `mirror` is baked into its UV rects on import and exported as per-face UVs (same as the
  plugin); the boolean flag itself is only stored for box-UV cubes.
- **CPM animation preview**: per-component `interpolateVal` interpolation and expression-driven
  components are not evaluated; CPM's live game state (cursor, attack progress, item stack) is
  replaced by the manual state parameter slider and value layers are sampled on the whole model
  rather than through the in-game layer stack. `hidden` CPM animations are listed like the others.
  Editing covers CPM animations; Blockbench's generic animation format is preserved in `.bbmodel`
  round trips only.
- **Texture resize**: implements Blockbench's Scale mode (nearest-neighbour resample, UVs
  unchanged) and a simple Canvas mode (top-left pad/crop, transparent fill, UVs unchanged) up to
  4096 px; the Resize Texture dialog's animated-texture frame count, crop-fill color/repeat options
  are not implemented. 3D painting edits the whole texture pixel under the cursor; it does not
  resolve per-polygon UV islands, so dragging across separate UV islands paints a straight line in
  texture space between them.
- **Animated textures**: `config.json` `textures.<sheet>.anim[]` regions are composited live in
  the viewport texture only (the 2D UV canvas and exported PNG keep the source sheet). There is no
  UI to create or edit animated regions yet; they are read from the project and listed in the
  Animations tab and `--info`.
- **Auto-update**: checks GitHub Releases over HTTPS using the system `curl.exe` (Windows 10/11),
  downloads the full `rustbench.exe` asset (no delta patches) and swaps it beside the running
  binary, so the folder containing the executable must be writable and releases must attach an
  `.exe` asset; integrity relies on the asset SHA-256 digest returned by the GitHub API over
  HTTPS (no Authenticode/code-signing verification). Auto-check runs once per launch and the
  preference is stored in `%APPDATA%\Rustbench\settings.json`; other settings are not persisted.
- **UI parity**: the layout, palette, fonts, menus, panel metrics and controls follow Blockbench
  5.2.4 at 1440x900, but the UI is rebuilt with egui rather than being pixel-identical.
- **Gate scripts**: `verify_gate.py` / `leaf_order.py` from the porting workflow could not be run
  in the build environment (no Python or Node available); their checklist was applied manually and
  is recorded in `PORT_PLAN.md`.

## Credits

- [Blockbench](https://github.com/JannisX11/blockbench) by JannisX11 (geometry/UV conventions, UI
  layout, palette and menu design, exporter conventions).
- [Custom Player Models](https://github.com/tom5454/CustomPlayerModels) plugin by tom5454 (CPM
  format, conversions, interpolators and extrude rendering).
- Fonts: [Assistant](https://github.com/hafontia/Assistant) (SIL OFL 1.1),
  [Font Awesome 5 Free](https://fontawesome.com) (SIL OFL 1.1) and
  [Material Icons](https://fonts.google.com/icons) (Apache License 2.0); license texts are in
  `assets/fonts/`.
- Built with [egui/eframe](https://github.com/emilk/egui) and [wgpu](https://wgpu.rs).

## License

MIT — see [LICENSE](LICENSE). Embedded fonts keep their own licenses (see `assets/fonts/`).
