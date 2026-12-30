# Delivery report — Rustbench

## Summary
Native Rust rebuild of Blockbench 5.2.4 focused on the CPM (Customizable Player Models) workflow
and on performance. Single ~15 MB release executable with an egui + wgpu editor, full
`.cpmproject` / `.bbmodel` codecs, CPM animation preview, texture/UV editor, undo history and CLI tools.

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
- `tests/fixtures/claude_teste1.cpmproject` — 77 cubes, 83 groups, 6 root parts, 128x128 UV over a
  256x256 skin, 5 CPM animations.
- `tests/fixtures/claude_teste2.cpmproject` — 102 cubes, 108 groups, 6 root parts, 256x256 UV over
  a 256x256 skin, 5 CPM animations.

## Gate status
| Gate | Result |
|---|---|
| `cargo build --release` | PASS (0 warnings) |
| `cargo test` | PASS — 17/17 (4 codec/round-trip + 13 renderer/scene) |
| Round-trip idempotence on both real fixtures | PASS |
| CPM -> bbmodel -> CPM fidelity | PASS |
| Zip layout/schema vs CPM expectations | PASS |
| No `unwrap()`, `expect()`, `todo!()`, `unimplemented!()`, `panic!()`, `unsafe` in `src/` | PASS |
| Screenshot regression (3 states) | PASS — `docs/screenshots/` |
| `verify_gate.py` / `leaf_order.py` | NOT RUN — Python/Node unavailable in this environment |

## Benchmarks (release, Windows, median of 300 runs)
| Fixture | Import median (avg) | Export median (avg) |
|---|---|---|
| `claude_teste1.cpmproject` | 2.710 ms (2.761 ms) | 1.716 ms (1.809 ms) |
| `claude_teste2.cpmproject` | 4.880 ms (4.954 ms) | 2.677 ms (2.736 ms) |

Editor frame (sample 1, release, 868x551 offscreen viewport): mesh rebuild 0.58–0.60 ms,
CPU render submission 0.09–0.11 ms, steady 144 FPS / 6.57–6.92 ms frame time.
Debug build measured 67–72 FPS with mesh rebuild ~3.2 ms.

## Known gaps
- CPM extrude pixel displacement is preserved in data but rendered flat.
- Animation preview interpolates linearly (no per-frame easing curves).
- No generic Blockbench plugin runtime, keyframe editor or mesh editing tools.
- `.cpmmodel` binary import not implemented.
- Gate scripts not executed (see above).
