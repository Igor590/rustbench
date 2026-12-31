<div align="center">

# Rustbench

**Native Rust rebuild of Blockbench 5.2.4 with full Customizable Player Models (CPM) plugin support — built for speed, styled like the original.**

[![Rust](https://img.shields.io/badge/Rust-2024-18181B?style=flat-square&logo=rust&logoColor=FF2A2A)](https://www.rust-lang.org)
[![egui](https://img.shields.io/badge/UI-egui%200.38%20%2B%20wgpu%2030-18181B?style=flat-square&logo=rust&logoColor=FF2A2A)](https://github.com/emilk/egui)
[![License](https://img.shields.io/badge/license-MIT-18181B?style=flat-square)](LICENSE)
[![Tests](https://img.shields.io/badge/tests-32%20passing-18181B?style=flat-square)](#testing)

<img src="docs/screenshots/red-base/editor.png" alt="Rustbench editor with the red - BASE CPM model open in Edit mode" width="100%" />

</div>

## Why

Blockbench is an Electron app: a Chromium renderer, a JavaScript editor and a plugin runtime for
every workflow. Rustbench rebuilds the editor as a single native executable (~18 MB) with a wgpu
renderer and keeps the part that matters for Minecraft players: the **CPM plugin** — import, edit,
preview and export `.cpmproject` archives with every CPM property, animation, description and extra
file preserved — inside a UI that follows Blockbench's layout, palette and iconography.

- **Fast I/O** — the featured **`red - BASE`** project (133 cubes, 139 groups, 256x256 UV layout
  over a 512x512 skin) imports in **~5.9–6.0 ms** (median) and exports in **~3.0 ms**; smaller
  77-cube CPM projects load in **~2.7 ms** and export in **~1.7 ms** (release build, median of 300
  runs).
- **Fast rendering** — **~1.3 ms** to rebuild the scene mesh for `red - BASE` (1 596 faces,
  3 192 triangles, 6 384 vertices across the opaque and translucent buffers) and **~0.1 ms** of CPU
  render submission per frame; the editor sits at the display refresh rate (144 FPS on the test
  machine).
- **Exact geometry** — cube vertices, face order, box-UV layout and UV rotation are ported from
  Blockbench's `three_custom.js` / `cube.js`, so textures land on the same faces as in Blockbench.
- **Blockbench look** — original `.bbtheme` palette (`#0f1012` frame, `#1e2127` panels,
  `#3e90ff` accent), Assistant body font, Font Awesome + Material Icons glyphs, 30 px menu bar,
  34 px tab bar with Edit/Paint/Animate mode switch, 28 px outliner rows, colored-corner numeric
  fields, bottom status bar with key hints and FPS.
- **No stubs** — every feature listed below works end to end; `todo!()`, `unimplemented!()`,
  `unwrap()` and `unsafe` do not appear in `src/`.

## Screenshots

| Edit mode — Transform tab, UV panel, outliner | Paint mode — texture canvas, brush and color |
|---|---|
| ![Edit mode](docs/screenshots/red-base/editor.png) | ![Paint mode](docs/screenshots/red-base/paint.png) |
| **Animate mode — timeline and keyframe editor** | **Project tab — CPM settings and statistics** |
| ![Animate mode](docs/screenshots/red-base/animate.png) | ![Project tab](docs/screenshots/red-base/project.png) |

`editor.png`, `paint.png`, `project.png` and `textures.png` show **`red - BASE`**
(`tests/fixtures/red_base.cpmproject`). `animate.png` uses the `Claude_Teste1` fixture because
`red - BASE` ships with **0 CPM animations**; it shows the animation list, per-frame keyframe list,
scrubbing timeline, viewport pose and the bone/keyframe inspector.

## Features

### Blockbench-style workspace
- **Chrome** — menu bar (File, Edit, mode menus, Tools, View, Help, CPM), project tab bar with
  close/`+`, Edit / Paint / Animate mode switcher, per-mode center toolbar, 26 px status bar with
  key-hint chips and FPS counter.
- **Menus** — File (New CPM Project, New Free Project, Open, Save, Save As, Export, Settings);
  Edit (Undo/Redo,
  Cut/Copy/Paste, Add Cube/Group, Duplicate, Rename, Delete, Find and Replace, Unlock Everything,
  Selection, Editing Mode); Transform (Rotate ±90 on X/Y/Z, Flip around origin or in place,
  Center Pivot, toggle Visibility/Export/Shade/Mirror UV/Lock, Move); UV (Zoom, Select Face,
  Box/Mirror UV, face rotation, overlay/pixel-grid toggles); Image (Flip X/Y, Rotate CW/CCW,
  Invert, Grayscale, Clear); Paint (tool, mirror, grid, overlay, brush size); Animation
  (new/delete animation, add frame, add/delete keyframe, play/pause, speed); Keyframe (add,
  delete, reset to rest pose); Timeline (play, jump to start/end, zoom); Tools (Main Tools, Remove
  Blank Faces); View (Camera presets Front/Back/Left/Right/Top/Bottom, Reset View, Focus on
  Selection, toggles for ground grid, checkerboard, gizmo, FPS, performance overlay, Reset
  Layout); Help; CPM (Skin Type, Project Settings, Animations, effects Glow/Recolor/Hidden, Add
  Parts, Reset Vanilla Rig).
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
  add/load/remove, export. **Animations** (when an animation is selected).
- **3D viewport** — wgpu offscreen renderer (opaque + translucent passes, per-texture batches,
  glow/recolor shading, ground grid, checkerboard background), orange selection outline, hover
  outline, X/Y/Z selection gizmo with center handle (parent or world space), colored orbit axis
  widget, hover pick preview. Camera: **RMB drag orbit**, **MMB drag pan**, **wheel zoom**,
  **LMB click select** (`Ctrl` selects the group, clicking a selected cube selects its group),
  double-click or `F` focuses, view presets in View menu.
- **UV / Textures panel** (left, Edit mode) — header with `UV` + resolution + fit button, face
  navigation (North/East/South/West/Up/Down), checkered texture canvas with wheel zoom and fit,
  live UV overlay for the selected cube(s) with the active face highlighted, U/V/W/H readout, tool
  row (paint toggle, eyedropper, fit, zoom, flip, rotate, pixel grid, color swatch), and the
  Textures list with 32 px thumbnails, resolution/scale subtitle, add/load/remove, save as PNG and
  "switch to Paint mode".
- **Dialogs** — About, New CPM project (resolution + skin type), Settings (grid, checkerboard,
  gizmo, HUD, gizmo space, FPS, paint options, reset layout), Find and Replace, Close project
  confirmation, import notes, error dialog.
- **Shortcuts** — `Ctrl+Z` / `Ctrl+Shift+Z` / `Ctrl+Y`, `Ctrl+S` / `Ctrl+Shift+S`, `Ctrl+O`,
  `Ctrl+N`, `Ctrl+D`, `Ctrl+C/X/V`, `Ctrl+A`, `Ctrl+F`, `Delete`, `F`, `Space` play/pause, `K`
  add keyframe, `F2` rename, `+` add cube, `1`/`2`/`3` switch Edit/Paint/Animate, `Escape`
  cancel. Menu entries for features outside the CPM scope (mesh tools, other export formats) are
  shown disabled, like Blockbench's own disabled actions.

### Modes
- **Edit** — Move / Resize / Rotate / Pivot / Vertex tool strip, Parent/World gizmo space dropdown,
  flip button, selection transforms (rotate ±90° around selection center, mirror on X/Y/Z around
  the selection center or world origin, center pivots), copy/cut/paste (paste shifts +1 on X,
  clones entire group subtrees, keeps names unique, assigns new UUIDs and store IDs), duplicate,
  delete (skips locked elements and selects the parent), select all/none/invert, lock/unlock,
  find & replace names, 64-step undo/redo.
- **Paint** — large texture canvas with Brush, Eraser, Bucket Fill and Color Picker; brush size,
  opacity, color swatches + RGB fields; mirror painting, pixel grid, live UV overlay; drag strokes
  with line interpolation and a brush footprint cursor; `Alt` temporary picker; texel RGBA
  readout; image operations (Flip X/Y, Rotate CW/CCW, Invert, Grayscale, Clear) with undo. The
  viewport hides the transform gizmo while painting.
- **Animate** — animations panel (add/delete/play, duration, frame count, LOOP/ADD badges),
  per-frame keyframe list with component summaries, timeline dock (jump to start/end, step
  frame, play/pause, time readout, ruler with adaptive ticks, frame bands, playhead scrubbing by
  click/drag, keyframe diamonds, zoom via buttons or wheel, add/remove frame) and the
  bone/keyframe inspector: add or update a keyframe for the selected bone/cube at the playhead
  (`K`), edit visibility, position, rotation and scale, delete the keyframe, and create a new CPM
  animation from scratch. Playback and scrubbing apply the live pose in the viewport.
- **Texture / image editor** — flip, rotate, invert, grayscale, clear, pixel paint, brush, flood
  fill, picker, PNG load/save, blank texture creation; PNG re-encoding is deferred until save.

### CPM parts and properties
- **CPM part buttons** (Tools / CPM menus and outliner `+`): add cape, elytra, armor parts, and
  second-layer duplicates of the six player parts (`head_dup`, `body_dup`, ...), skipped if
  already present.
- **Reset to vanilla rig** — rebuilds the classic/slim six-part rig while keeping textures.
- **CPM animation data** — animations are read from and written back to `animations/*.json`
  verbatim; new animations and keyframes use the CPM frame/component schema (`storeID`, `pos`,
  `rotation`, `scale`, `show`, `color`).

### CPM format (`.cpmproject`)
- `config.json`: elements tree with `pos`, `rotation`, `show`, `showInEditor`, `dup`, `storeID`,
  `disableVanillaAnim`, `nameColor`; cubes with `offset`, `size`, `mcScale`, `inflate`, `mirror`,
  `singleTex`, `extrude`, `glow`, `recolor`, `hidden`, `texture`, `textureSize`, `u`, `v`,
  `faceUV`, `children`, `copyTransform`, `itemRenderer`.
- Face UV conversion (`faceUV` <-> per-face UV rects), `singleTex`/`extrude` texture sheets,
  `boxToPFUV` (box UV -> per-face UV), UP/DOWN face rotation handling, degenerate UV rect
  preservation and the all-zero empty-rect rule from the plugin's `FaceUV.isEmpty`.
- Effects: glow, recolor (including colour cubes without texture), extrude, hidden,
  copy transform (resolved against the source part at import and rebuilt on export).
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

## Performance

Measured on the development machine with `rustbench --bench <fixture> 300` (release profile,
median of 300 import/export round trips):

| Fixture | Cubes / groups / anims | UV / skin | Import median (avg) | Export median (avg) |
|---|---|---|---|---|
| **`red_base.cpmproject`** (`red - BASE`, featured) | 133 / 139, 0 animations | 256x256 over 512x512 | **5.87–6.04 ms** (6.06–6.65) | **2.96–3.12 ms** (3.12–3.20) |
| `Claude_Teste1.cpmproject` | 77 / 83, 5 animations | 128x128 over 256x256 | **2.71 ms** (2.77) | **1.70 ms** (1.78) |
| `Claude_Teste2.cpmproject` | 102 / 108, 5 animations | 256x256 over 256x256 | **5.15 ms** (5.41) | **3.19 ms** (3.17) |

In-editor frame budget (release build, `red - BASE`, HUD enabled from Settings):
mesh rebuild **1.24–1.40 ms** (133 cubes, 1 596 faces, 3 192 triangles, 6 384 vertices across the
opaque and translucent buffers), CPU render submission **0.09–0.22 ms**, steady **144 FPS**
(frame time 6.75–7.22 ms, dominated by vsync). Release executable: **18.2 MB** (17.4 MiB).
Debug build measures 67–72 FPS.

Design choices behind those numbers:
- textures are decoded once with the `image` crate and kept as RGBA; PNG re-encoding after pixel
  painting is deferred until save/export;
- the scene mesh is rebuilt and uploaded only when the project, selection, hover or animation pose
  changes — camera orbit/pan/zoom only updates a uniform buffer;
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
.\target\release\rustbench.exe tests\fixtures\red_base.cpmproject   # featured model
```

CLI commands:

```
rustbench [file.cpmproject|file.bbmodel]        open the editor (GUI)
rustbench --info <file>                         print project summary
rustbench --export-cpm <in> <out.cpmproject>    convert any supported file to CPM
rustbench --export-bbmodel <in> <out.bbmodel>   convert any supported file to bbmodel
rustbench --new-cpm <out.cpmproject>            write a fresh CPM starter project
rustbench --new-bbmodel <out.bbmodel>           write a fresh bbmodel project
rustbench --bench <file> [iterations]           time import/export round trips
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
| `RUSTBENCH_SCREENSHOT=<png>` / `RUSTBENCH_SCREENSHOT_FRAMES=<n>` | save a screenshot and exit |

The screenshots in `docs/screenshots/red-base/` were captured at 1440x900:

```powershell
$env:RUSTBENCH_OPEN   = "$HOME\Downloads\red - BASE.cpmproject"
$env:RUSTBENCH_SELECT = "cube"
$env:RUSTBENCH_MODE   = "edit"           # paint | animate
$env:RUSTBENCH_TAB    = "element"        # project | textures
$env:RUSTBENCH_SCREENSHOT        = "docs\screenshots\red-base\editor.png"
$env:RUSTBENCH_SCREENSHOT_FRAMES = "60"
.\target\release\rustbench.exe
```

## Architecture

```
src/
  model/      core data model (cubes, faces, groups, textures, CPM metadata) + vanilla part tables
  io/         cpm.rs (.cpmproject zip codec), bbmodel.rs (bbmodel v5 codec), mod.rs (dispatch)
  render/     scene.rs (transforms, mesh builder, picking, orbit camera)
              gpu.rs   (wgpu pipelines, offscreen + checkerboard targets, texture upload)
  ui/         theme.rs (palette, embedded fonts, helpers), mod.rs (layout, splitters, status bar)
              toolbar.rs (menus, shortcuts, tab bar, mode toolbars), outliner.rs, properties.rs
              viewport.rs, texture_editor.rs, animations.rs, dialogs.rs
  app.rs      editor state, file/edit/paint/animation operations, undo history, sampling, hooks
  main.rs     CLI + GUI entry point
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
  same rules as the plugin (`x`/`y` negated, non-additive frames subtract the part rest pose) and
  linearly interpolated between frames.

## Testing

```powershell
cargo test
```

32 tests, all passing:

- `tests/cpm_roundtrip.rs` (5 tests) — CPM round trip and idempotence for the three real fixtures
  (`red - BASE`, `Claude_Teste1`, `Claude_Teste2`); a dedicated `red_base` test asserting 133
  cubes, 139 groups, 6 root parts, 512x512 skin, 60 box-UV / 73 per-face cubes (21 explicit
  `faceUV` + 52 zero-thickness cubes forced by the importer), 33 mirrored cubes and the CPM
  project flags; CPM -> bbmodel -> CPM round trip; exported zip layout/schema; fresh starter rig
  geometry against the plugin's `ProjectGenerator`.
- `tests/render_scene.rs` (13 tests) — rig mesh bounds, head geometry regression, Euler order,
  pivot rotation, parent transform multiplication, group rotation in the mesh, Blockbench box-UV
  layout and 90-degree UV rotation, ray picking, hidden cubes, selection outline/grid line counts,
  camera projection round trip, additive animation sign mapping, interpolation and visibility.
- `tests/editing.rs` (14 headless app tests via `RustbenchApp::headless`) — find & replace + undo,
  copy/paste of cubes and whole group subtrees (offset, unique names, new store IDs), delete with
  lock handling and parent selection, 90-degree rotate round trip, in-place mirror, visibility/box
  UV/face UV/pivot-center flags with undo/redo, CPM keyframe add/edit/reset/remove and frame
  add/remove, creating and deleting animations, texture operations (flip/rotate/invert/grayscale)
  with undo, brush/flood-fill/paint pixel precision, CPM second-layer parts + export + reset rig,
  mode switching, and the `red - BASE` structure (133 cubes / 139 groups / 6 root parts / 512x512
  skin).

The fixtures are real CPM projects: `red_base.cpmproject` is the `red - BASE.cpmproject` model
(133 cubes, 139 groups) used in every screenshot and benchmark; `Claude_Teste1` and
`Claude_Teste2` bring 5 CPM animations each and CPM effects (glow, recolor, extrude, copyTransform,
itemRenderer). The oracle for conversions is the CPM plugin's Java source (`BlockbenchImport`,
`BlockbenchExport`, `CPMCodec`, `ProjectGenerator`, `FaceUV`, `RootGroups`), with the relevant
tables ported to `src/model/parts.rs` and `src/io/cpm.rs`; the visual oracle is the installed
Blockbench 5.2.4 running the same `red - BASE` model at 1440x900 (layout metrics, palette, fonts
and menus).

## Known limitations

- **Scope**: Rustbench targets the CPM modelling workflow with a Blockbench-style editor. It is
  not a literal 1:1 clone of every Blockbench feature: there is no generic JavaScript plugin
  runtime (the CPM plugin is built in), no free-form mesh modelling (Mesh / Generic Model), no
  texture atlas packer, no skin presets library and no UV packing tools.
- **Export formats**: `.cpmproject` and `.bbmodel` are supported; other Blockbench export formats
  (OBJ, GLTF, Java entity, Bedrock, etc.) are not implemented.
- **Extrude effect**: extrude flags, UV data and texture sheets are imported, edited and exported,
  but the viewport renders the cube faces flat instead of displacing individual skin pixels along
  the normal.
- **Animation interpolation**: preview interpolates linearly between frames; CPM's per-frame
  interpolator curves (ease in/out, bezier) are not evaluated. Animation editing covers CPM
  animations; Blockbench's generic animation format is preserved in `.bbmodel` round trips only.
- **Mirror flag on forced per-face cubes**: when a box-UV cube has a zero/sub-pixel dimension,
  CPM's `mirror` is baked into its UV rects on import and exported as per-face UVs (same as the
  plugin); the boolean flag itself is only stored for box-UV cubes.
- **UI parity**: the layout, palette, fonts, menus, panel metrics and controls follow Blockbench
  5.2.4 at 1440x900, but the UI is rebuilt with egui rather than being pixel-identical; some
  Blockbench panels (e.g. Animations as a separate right tab, generic paint texturing layers) are
  simplified.
- **Gate scripts**: `verify_gate.py` / `leaf_order.py` from the porting workflow could not be run
  in the build environment (no Python or Node available); their checklist was applied manually and
  is recorded in `PORT_PLAN.md`.

## Credits

- [Blockbench](https://github.com/JannisX11/blockbench) by JannisX11 (geometry/UV conventions, UI
  layout, palette and menu design).
- [Custom Player Models](https://github.com/tom5454/CustomPlayerModels) plugin by tom5454 (CPM
  format and conversions).
- Fonts: [Assistant](https://github.com/hafontia/Assistant) (SIL OFL 1.1),
  [Font Awesome 5 Free](https://fontawesome.com) (SIL OFL 1.1) and
  [Material Icons](https://fonts.google.com/icons) (Apache License 2.0); license texts are in
  `assets/fonts/`.
- Built with [egui/eframe](https://github.com/emilk/egui) and [wgpu](https://wgpu.rs).

## License

MIT — see [LICENSE](LICENSE). Embedded fonts keep their own licenses (see `assets/fonts/`).
