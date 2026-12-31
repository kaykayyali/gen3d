---
purpose: Four-stage multi-asset bake and audit runbook (concurrency, pre-flight, and GPU stall avoidance)
owner: kaykayyali
issue: "#21"
last-reviewed: 2026-12-30
---

# Multi-asset bake and audit wave

Last verified: 2026-12-28 by maintainer

## Purpose

Run multi-generator batches on Windows without Cargo `.pdb` locks, TextureCraft GPU stall piling, or unverified assemblies reaching 2048px bakes (one Cargo writer, one GPU bake slot, up to 3 preview renders).

## Steps

| Stage | Concurrency | Action |
|---|---|---|
| 1. CPU proof | `1` Cargo writer | Run `gen3d check <gen> <spec> --proof --strict`, targeted `cargo test --test composition` + `cargo test --test sweep -- <gen>`, and confirm `shape::touch` connectivity (`assembly_connected`) and `make.json` parity. Fix gaps or intersections before touching Blender. |
| 2. Fast preview | up to `3` concurrent | Run `gen3d render <model.glb> --out <dir> --env studio|night [--renderer auto|cpu|gpu]` (pure-Rust CPU baked-PBR sheet + `uv_checker.png`, `normals.png`, `materials.png` with legend, `uv_map.png` mip-bleed heatmap, and `defects.png`; with `--features gpu`, 4× MSAA `wgpu`, PCF key-light shadows, depth-buffer SSAO, and screen-space z-fight diag), or `review/studio.sh --preview [--room pale|dark|auto|studio|hero|night] <model.glb> <out_dir>` and inspect `sheet.png`, `sheet_joins.png`, and `sheet_close.png`. Both rotate the prior render into `<out_dir>/prev/` (or `<name>.prev.png`) so only current + last are kept. |
| 3. Hero bake | `1` GPU bake (`gen3d_tc_gpu.lock`) | Run `review/bake.py --full-check` (pure-Rust `gen3d measure --proof --uv-packed --strict` verified 16/16 against Blender `mesh_check.py`, plus 2D UV occupancy and mip-1 bleed reporting; `--blender-check` forces legacy Blender). Stages (`uv`, `proof`, `bake`) are content-addressed cached under `GEN3D_BAKE_CACHE` (`~/.cache/gen3d/bake`, `--no-cache` to bypass). Repeated small hardware (`<= 250 mm`) reuses prototype UVs (`--no-hardware-uv-reuse` to disable), solid wood finishes receive per-piece 3D rings/knots/checks/end-grain via `solid_wood.py`, `bake.py` enforces binary metallic, 35 mm world-space AO, and `--size 0` auto up to `4096`, and undersampled/hero materials receive calibrated tiling `TEXCOORD_1` micro-detail normal/roughness maps (`#20`, `--no-micro-detail` to disable) via `review/studio.sh --bake <scene> --size 0 --room hero [--worn X] [--cpu-bake] [--exact-uv] [--no-cache] <model.glb> <out_dir>`. |
| 4. Streaming audit | overlaps stage 3 | Hand each finished `baked.glb` and contact sheets to an independent reviewer immediately while the next asset bakes. |

Set `TC_CPU_BAKE=1` (or pass `--cpu-bake`) when TextureCraft GPU bakes stall repeatedly (35 s GPU stall timeout, down from 90 s). Keep `GEN3D_WEAR_WORKERS=1` on Windows to avoid scipy thread-safety crashes. `GEN3D_WEAR_MAX_SIZE` defaults to `1024` (evaluates wear masks with UV-gutter padding before bilinear upsampling to the output texture size, cutting CPU `scrape` time ~4–5×); set `GEN3D_WEAR_MAX_SIZE=2048` (or `0`) for full-resolution wear masks.

## CPU vs. GPU selection

Build with `cargo build --release --features gpu` on GPU workstations; reserve plain `cargo build --release` for headless/CPU-only CI.

- **Geometry & `--proof` (BVH):** always CPU (`MeshBvh`) — exact, deterministic, fast.
- **Fast preview (`gen3d check --png` / `gen3d render`):** GPU (`--features gpu`, `wgpu` 4× MSAA, PCF shadows, SSAO, `TEXCOORD_1` micro-detail) on workstations; CPU only on headless CI or pure topology/UV checks (`defects.png`, `uv_checker.png`). `--renderer auto` warns on `stderr` and emits `renderer_fallback` when built without `--features gpu`.
- **Hero preview & PBR bake (`review/studio.sh`):** Blender always runs on GPU (`RENDER WARNING: on the CPU` is a fault); TextureCraft bakes start on GPU (~15–25 s, 1 slot) and fall back to `--cpu-bake` (~60–90 s) if stalls occur. See `skills/gen3d-review/SKILL.md` for the full matrix.

## Verify

- `bake.json` parses as valid JSON with `ok: true`, `triangles_without_uv: 0`, `too_coarse: {}` (with tiling micro-detail enabled), and `mesh_gate` starting with `"pass"` (`"pass (rust-bvh)"` or `"pass (blender)"` from `--full-check`).
- Check `cache` (`uv`/`proof`/`bake`), `hardware_uv_reuse`, `micro_detail`, and `unresolved_undersampling`, and open `sheet.png`, `sheet_close.png`, `sheet_joins.png`, `sheet_faces.png`, and `sheet_uv.png` before marking a generator done.
