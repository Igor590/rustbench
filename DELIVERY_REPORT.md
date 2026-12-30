# Delivery report — Rustbench

## Summary
Native Rust rebuild of Blockbench 5.2.4 focused on the CPM (Customizable Player Models) workflow
and on performance. Single ~15 MB release executable with an egui + wgpu editor, full
`.cpmproject` / `.bbmodel` codecs, CPM animation preview, texture/UV editor, undo history and CLI tools.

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
| wgpu renderer | `src/render/gpu.rs` | offscreen target + egui native texture | done |
| Editor state, undo, anim sampling | `src/app.rs` | CPM `AnimFrame` / `BlockbenchImport.convertAnim` | done |
| UI panels & dialogs | `src/ui/*` | Blockbench layout concepts | done |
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
| `cargo test` | PASS — 18/18 (5 codec/round-trip + 13 renderer/scene) |
| Round-trip idempotence on all three real fixtures (`red - BASE`, `Claude_Teste1/2`) | PASS |
| `red - BASE` structure/flags test (`red_base_fixture_preserves_all_cubes`) | PASS |
| CPM -> bbmodel -> CPM fidelity on all three fixtures | PASS |
| Zip layout/schema vs CPM expectations | PASS |
| No `unwrap()`, `expect()`, `todo!()`, `unimplemented!()`, `panic!()`, `unsafe` in `src/` | PASS |
| Screenshot regression (3 states, all from `red - BASE`) | PASS — `docs/screenshots/red-base/{editor,project,textures}.png` |
| `verify_gate.py` / `leaf_order.py` | NOT RUN — Python/Node unavailable in this environment |

Notes from the `red - BASE` fixture:
- `mirror` is only stored by CPM for box-UV cubes. Cubes with a zero-thickness dimension are
  forced to per-face UV on import and their mirroring is baked into the UV rects (same as the CPM
  plugin's `boxToPFUV`), so the boolean flag is not written back for them; effective UVs still
  match exactly across round trips. The test comparator therefore checks `mirror_uv` only for
  box-UV cubes.
- CPM duplicate cube names are uniquified on import (`cube`, `cube1`, ...) as Blockbench does.
- Fixed while validating this model: negative zero (`-0.0`) no longer appears in numeric
  property fields.

## Screenshots (`docs/screenshots/red-base/`, 1440x900, release build, `red - BASE`)
- `editor.png` — Element tab with the `head` cube selected, outliner tree, UV overlay and HUD
  (144 FPS, 133 cubes / 1 596 faces / 3 192 triangles / 6 384 vertices).
- `project.png` — Project tab: name `red - BASE`, 256x256 resolution, CPM settings and statistics.
- `textures.png` — Textures tab: 512x512 `skin` texture, export buttons, UV overlay.
- The previous `animation.png` screenshot was removed: `red - BASE` has no CPM animations. The
  animation preview remains implemented and covered by tests and the `Claude_Teste1/2` fixtures.

## Benchmarks (release, Windows, `--bench <fixture> 300`)
| Fixture | Import median (avg) | Export median (avg) |
|---|---|---|
| `red_base.cpmproject` (featured) | 5.84 ms (5.95 ms) — 3 runs: 5.83–5.85 ms | 2.95 ms (3.10 ms) — 3 runs: 2.93–2.95 ms |
| `claude_teste1.cpmproject` | 2.73 ms (2.78 ms) | 1.68 ms (1.75 ms) |
| `claude_teste2.cpmproject` | 4.90–5.48 ms | 2.70–3.09 ms |

`--info` on `red_base.cpmproject`: 133 cubes, 139 groups, 1 texture (512x512, UV 256x256,
14 634 bytes PNG), 6 root parts, 0 CPM animations, 0 extra files.

Editor frame (release, 868x551 offscreen viewport, `red - BASE`): mesh rebuild 1.24–1.40 ms,
CPU render submission 0.09–0.22 ms, steady 144 FPS / 6.75–7.22 ms frame time. Debug build
measured 67–72 FPS with mesh rebuild ~3.2 ms (Claude sample 1).

## Known gaps
- CPM extrude pixel displacement is preserved in data but rendered flat.
- Animation preview interpolates linearly (no per-frame easing curves).
- No generic Blockbench plugin runtime, keyframe editor or mesh editing tools.
- `.cpmmodel` binary import not implemented.
- `mirror` boolean is not round-tripped for forced per-face cubes (baked into UVs instead, as in
  the plugin).
- Gate scripts not executed (see above).
