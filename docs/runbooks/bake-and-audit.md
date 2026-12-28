---
purpose: Four-stage multi-asset bake and audit runbook (concurrency, pre-flight, and GPU stall avoidance)
owner: kaykayyali
issue: "#21"
last-reviewed: 2026-12-28
---

# Multi-asset bake and audit wave

Last verified: 2026-12-28 by agy/whiteboi

## Purpose

Run multi-generator batches on WhiteBoi without Cargo `.pdb` locks, TextureCraft GPU stall piling, or unverified assemblies reaching 2048px bakes (one Cargo writer, one GPU bake slot, up to 3 preview renders).

## Steps

| Stage | Concurrency | Action |
|---|---|---|
| 1. CPU proof | `1` Cargo writer | Run `gen3d check <gen> <spec> --proof --strict`, targeted `cargo test --test composition` + `cargo test --test sweep -- <gen>`, and confirm `shape::touch` connectivity (`assembly_connected`) and `make.json` parity. Fix gaps or intersections before touching Blender. |
| 2. Fast preview | up to `3` concurrent | Run `review/studio.sh --preview <model.glb> <out_dir>` with fast UV packing; inspect `sheet.png`, `sheet_joins.png`, and `sheet_close.png`. |
| 3. Hero bake | `1` GPU bake (`gen3d_tc_gpu.lock`) | Run `review/bake.py --full-check` (uses pure-Rust `gen3d measure --proof --uv-packed --strict` by default; pass `--blender-check` for legacy Blender `mesh_check.py`) via `review/studio.sh --bake <scene> --size 2048 [--worn X] [--cpu-bake] [--exact-uv] <model.glb> <out_dir>`. |
| 4. Streaming audit | overlaps stage 3 | Hand each finished `baked.glb` and contact sheets to an independent reviewer immediately while the next asset bakes. |

Set `TC_CPU_BAKE=1` (or pass `--cpu-bake`) when TextureCraft GPU bakes stall repeatedly (`agent-base#241` cuts GPU stall timeout `90 s -> 35 s`). Keep `GEN3D_WEAR_WORKERS=1` on Windows to avoid scipy thread-safety crashes.

## Verify

- `bake.json` parses as valid JSON with `ok: true`, `triangles_without_uv: 0`, and `mesh_gate` starting with `"pass"` (`"pass (rust-bvh)"` or `"pass (blender)"` from `--full-check`).
- Review `too_coarse` / `unresolved_undersampling` and open `sheet.png`, `sheet_close.png`, `sheet_joins.png`, `sheet_faces.png`, and `sheet_uv.png` before marking a generator done.
