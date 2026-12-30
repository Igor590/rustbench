<div align="center">

# Rustbench

**Native Rust rebuild of Blockbench 5.2.4 with full Customizable Player Models (CPM) plugin support — built for speed.**

[![Rust](https://img.shields.io/badge/Rust-2024-18181B?style=flat-square&logo=rust&logoColor=FF2A2A)](https://www.rust-lang.org)
[![egui](https://img.shields.io/badge/UI-egui%200.38%20%2B%20wgpu%2030-18181B?style=flat-square&logo=rust&logoColor=FF2A2A)](https://github.com/emilk/egui)
[![License](https://img.shields.io/badge/license-MIT-18181B?style=flat-square)](LICENSE)
[![Tests](https://img.shields.io/badge/tests-18%20passing-18181B?style=flat-square)](#testing)

<img src="docs/screenshots/red-base/editor.png" alt="Rustbench editor with the red - BASE CPM model open" width="100%" />

</div>

## Why

Blockbench is an Electron app: a Chromium renderer, a JavaScript editor and a plugin runtime for
every workflow. Rustbench rebuilds the editor as a single native executable (~15 MB) with a wgpu
renderer and keeps the part that matters for Minecraft players: the **CPM plugin** — import, edit,
preview and export `.cpmproject` archives with every CPM property, animation, description and extra
file preserved.

- **Fast I/O** — the featured **`red - BASE`** project (133 cubes, 139 groups, 256x256 UV layout
  over a 512x512 skin) imports in **~5.8 ms** and exports in **~2.9 ms**; smaller 77-cube CPM
  projects load in **~2.7 ms** and export in **~1.7 ms** (release build, median of 300 runs).
- **Fast rendering** — **~1.3 ms** to rebuild the scene mesh for `red - BASE` (1 596 faces,
  3 192 triangles, 6 384 vertices across the opaque and translucent buffers) and **~0.1 ms** of CPU
  render submission per frame; the editor sits at the display refresh rate (144 FPS on the test
  machine).
- **Exact geometry** — cube vertices, face order, box-UV layout and UV rotation are ported from
  Blockbench's `three_custom.js` / `cube.js`, so textures land on the same faces as in Blockbench.
- **No stubs** — every feature listed below works end to end; `todo!()`, `unimplemented!()`,
  `unwrap()` and `unsafe` do not appear in `src/`.

## Screenshots

All screenshots show the **`red - BASE`** CPM model (`tests/fixtures/red_base.cpmproject`).

| Project & CPM settings | Textures, UV overlay and export |
|---|---|
| ![Project tab](docs/screenshots/red-base/project.png) | ![Textures tab](docs/screenshots/red-base/textures.png) |

## Features

### Editor
- **Outliner** — hierarchical tree with selection, visibility toggle, collapse, inline rename
  (double-click or context menu), duplicate, delete and reorder.
- **3D viewport** — wgpu renderer with an offscreen colour + depth target sampled by egui:
  opaque and alpha-blended passes, per-texture draw batches, glow/recolor shading, ground grid,
  hover outline and orange selection outline.
- **Camera** — orbit (LMB drag or RMB drag), pan (MMB drag), zoom (wheel), view presets
  (Front / Back / Left / Right / Top / Reset), `F` focuses the selection, double-click focuses too.
- **Picking** — ray-cast against rotated cube AABBs; `Ctrl`+click selects the parent group;
  clicking an already selected cube selects its group.
- **Properties panel** — element tab (position, size, pivot, rotation, inflate, Box UV, mirror UV,
  UV offset, per-face texture / enabled / rotation / UV rect, glow, recolor colour, extrude data,
  storeID), group tab (pivot, rotation, visibility, CPM hidden, disable vanilla animation,
  copy transform, item renderer), project tab (name, format, resolution, Box UV, CPM skin type,
  hide head if skull, armor/bed offsets, invisible glow, statistics), textures tab and animations tab.
- **UV / texture editor** — checkerboard preview, zoom/fit, pixel paint, erase, colour picker,
  texel RGBA readout, UV overlay for the selected cube with the active face highlighted.
- **CPM animation preview** — list of animations from the project with duration/frames/loop/additive
  badges, play/pause/stop, speed, timeline scrubbing and live pose application (position, rotation,
  scale, visibility and colour channels). The `red - BASE` project ships without animations; the
  preview is exercised by the `Claude_Teste1` / `Claude_Teste2` fixtures in the tests.
- **Undo / redo** — 64-step snapshot history covering viewport and property edits, add/duplicate/delete,
  rename, visibility, texture edits and skin-type changes.
- **File handling** — open/save `.cpmproject` and `.bbmodel`, export to either format from any
  project, "New CPM project" dialog (resolution + skin type) and "New free project".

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
median of 300 import/export round trips; the featured row is stable across runs):

| Fixture | Cubes / groups / anims | UV / skin | Import median (avg) | Export median (avg) |
|---|---|---|---|---|
| **`red_base.cpmproject`** (`red - BASE`, featured) | 133 / 139, 0 animations | 256x256 over 512x512 | **5.84 ms** (5.95) | **2.95 ms** (3.10) |
| `Claude_Teste1.cpmproject` | 77 / 83, 5 animations | 128x128 over 256x256 | **2.73 ms** (2.78) | **1.68 ms** (1.75) |
| `Claude_Teste2.cpmproject` | 102 / 108, 5 animations | 256x256 over 256x256 | **4.90–5.48 ms** | **2.70–3.09 ms** |

In-editor frame budget (HUD in the screenshots, release build, `red - BASE`):
mesh rebuild **1.24–1.40 ms** (133 cubes, 1 596 faces, 3 192 triangles, 6 384 vertices across the
opaque and translucent buffers), CPU render submission **0.09–0.22 ms**, steady **144 FPS**
(frame time 6.75–7.22 ms, dominated by vsync). Debug build measures 67–72 FPS.

Design choices behind those numbers:
- textures are decoded once with the `image` crate and kept as RGBA; PNG re-encoding after pixel
  painting is deferred until save/export;
- the scene mesh is rebuilt and uploaded only when the project, selection, hover or animation pose
  changes — camera orbit/pan/zoom only updates a uniform buffer;
- draw calls are batched per texture;
- egui textures for the UV panel are refreshed only when `texture_rev` changes.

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
| `RUSTBENCH_TAB=element\|project\|textures\|animations` | right panel tab |
| `RUSTBENCH_ANIM=<index\|name>` / `RUSTBENCH_ANIM_TIME=<ms>` | preview a CPM animation at a given time |
| `RUSTBENCH_SCREENSHOT=<png>` / `RUSTBENCH_SCREENSHOT_FRAMES=<n>` | save a screenshot and exit |

The screenshots in `docs/screenshots/red-base/` were captured from `red - BASE.cpmproject` at 1440x900:

```powershell
$env:RUSTBENCH_OPEN   = "$HOME\Downloads\red - BASE.cpmproject"
$env:RUSTBENCH_SELECT = "head"
$env:RUSTBENCH_TAB    = "element"        # project | textures
$env:RUSTBENCH_SCREENSHOT        = "docs\screenshots\red-base\editor.png"
$env:RUSTBENCH_SCREENSHOT_FRAMES = "160"
.\target\release\rustbench.exe
```

## Architecture

```
src/
  model/      core data model (cubes, faces, groups, textures, CPM metadata) + vanilla part tables
  io/         cpm.rs (.cpmproject zip codec), bbmodel.rs (bbmodel v5 codec), mod.rs (dispatch)
  render/     scene.rs (transforms, mesh builder, picking, orbit camera)
              gpu.rs   (wgpu pipelines, offscreen target, texture upload, egui texture registration)
  ui/         theme, toolbar, viewport, outliner, properties, texture_editor, animations, dialogs
  app.rs      editor state, file/edit operations, undo history, animation sampling, screenshot hook
  main.rs     CLI + GUI entry point
```

- **Coordinates** follow Blockbench: X right, Y up, Z south, units in pixels (16 px = 1 block);
  the character faces -Z.
- **Transforms** use Three.js `Euler` order `'XYZ'` (`Rx * Ry * Rz`) applied around each element's
  origin: `T(origin) * R * T(-origin)`, multiplied parent-to-child.
- **Renderer**: wgpu 30 via eframe/egui 0.38; offscreen `Rgba8Unorm` target + `Depth32Float`,
  opaque pass (alpha test), blended pass with depth write off for translucent pixels, line
  pipeline for grid/outlines. The mesh shader applies simple hemisphere + key lighting, glow
  full-bright and CPM recolor tint.
- **CPM animations**: frame components are converted from CPM space to Blockbench space with the
  same rules as the plugin (`x`/`y` negated, non-additive frames subtract the part rest pose) and
  linearly interpolated between frames.

## Testing

```powershell
cargo test
```

18 tests, all passing:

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

The fixtures are real CPM projects: `red_base.cpmproject` is the `red - BASE.cpmproject` model
(133 cubes, 139 groups) used in every screenshot; `Claude_Teste1` and `Claude_Teste2` bring 5 CPM
animations each and CPM effects (glow, recolor, extrude, copyTransform, itemRenderer). The oracle
for conversions is the CPM plugin's Java source (`BlockbenchImport`, `BlockbenchExport`,
`CPMCodec`, `ProjectGenerator`, `FaceUV`, `RootGroups`), with the relevant tables ported to
`src/model/parts.rs` and `src/io/cpm.rs`.

## Known limitations

- **Scope**: Rustbench targets the CPM modelling workflow. It is not a full Blockbench clone: there
  is no generic plugin runtime (only the CPM plugin is built in), no keyframe/timeline editor, no
  free-form mesh editing and no texture atlas packer.
- **Extrude effect**: extrude flags, UV data and texture sheets are imported, edited and exported,
  but the viewport renders the cube faces flat instead of displacing individual skin pixels along
  the normal.
- **Animation interpolation**: preview interpolates linearly between frames; CPM's per-frame
  interpolator curves (ease in/out, bezier) are not evaluated.
- **Mirror flag on forced per-face cubes**: when a box-UV cube has a zero/sub-pixel dimension,
  CPM's `mirror` is baked into its UV rects on import and exported as per-face UVs (same as the
  plugin); the boolean flag itself is only stored for box-UV cubes.
- **Blockbench parity of the UI**: panel layout mirrors Blockbench (outliner left, viewport centre,
  properties right, UV/texture bottom), not pixel-for-pixel.
- **Gate scripts**: `verify_gate.py` / `leaf_order.py` from the porting workflow could not be run
  in the build environment (no Python or Node available); their checklist was applied manually and
  is recorded in `PORT_PLAN.md`.

## Credits

- [Blockbench](https://github.com/JannisX11/blockbench) by JannisX11 (geometry/UV conventions, UI inspiration).
- [Custom Player Models](https://github.com/tom5454/CustomPlayerModels) plugin by tom5454 (CPM format and conversions).
- Built with [egui/eframe](https://github.com/emilk/egui) and [wgpu](https://wgpu.rs).

## License

MIT — see [LICENSE](LICENSE).
