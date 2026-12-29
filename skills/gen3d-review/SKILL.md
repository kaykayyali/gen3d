---
name: gen3d-review
description: Render diagnostic PNG sheets (gen3d render), run PBR TextureCraft bakes (review/studio.sh, review/bake.py), or audit mesh/UV/wear/material issues (too_coarse, UV bleed, dark renders, disconnected assemblies, unexpected rust).
purpose: Agent skill for proving, baking, and visually auditing gen3d models
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-28
---

# Reviewing and baking gen3d models

Run fast CPU proofs and previews before spending time on 2048px PBR bakes, following `docs/runbooks/bake-and-audit.md` and `docs/standing-rules.md`.

## Steps

1. **Red/green validator proofs** (for any new physical rule or validator):
   - Prove the validator fails **red** on violating inputs (e.g., overlapping bolt pitch, overhanging plate edge, mismatched port kind, gapped attachment) with an actionable error message before accepting **green**.

2. **CPU proof and fast preview** (Step 2 gate; up to 3 concurrent previews):
   ```sh
   gen3d check <generator> <spec.json|-> --proof --strict
   gen3d render <model.glb> --out <dir> --env studio|night [--renderer auto|cpu|gpu]
   ```
   Or preview in Blender via `review/studio.sh --preview [--room pale|dark|auto|studio|night] <model.glb> <out_dir>`.
   - For universal source parts, render a **4-genre `PREVIEW (unbaked)` contact sheet** showing real neighbor `Site`/`Port` snaps before baking.
   - Use `dark`, `studio`, or `night` lighting when inspecting bare metal and glass (`pale` is default).
   - Write to a stable `<out_dir>`: `gen3d render` and `review/studio.sh` rotate only the previous run into `prev/` (or `.prev.png`).
   - Run `review/blender.sh` for GPU Blender renders (set `LOOK_HOST` only when offloading to a remote host).

3. **Hero PBR bake** (Step 3 gate; serialize to 1 GPU bake slot via `gen3d_tc_gpu.lock`):
   ```sh
   review/studio.sh --bake <scene.json|-> --size 2048 [--worn X] [--cpu-bake] [--exact-uv] [--no-cache] <model.glb> <out_dir>
   ```
   - `--full-check` runs the pure-Rust 8-gate proof (`gen3d measure --proof --uv-packed --strict`); pass `--blender-check` to force legacy Blender checking.
   - Keep fast UV packing default; reserve `--exact-uv` for final hero sign-off.
   - Pass `--cpu-bake` (or set `TC_CPU_BAKE=1`) if GPU bakes stall repeatedly.
   - Set `GEN3D_WEAR_WORKERS=1` on Windows to avoid scipy thread-safety crashes.
   - Check `review/test_metal.py` when validating bare metal or glass pass-through.

4. **Audit `bake.json` and open every sheet**:
   - Confirm `bake.json` parses with `ok: true`, `triangles_without_uv: 0`, `too_coarse: {}` (with tiling `TEXCOORD_1` micro-detail enabled), and `mesh_gate` starting with `"pass"`.
   - Inspect `unresolved_undersampling`, `hardware_uv_reuse`, `micro_detail`, and `cache` status.
   - Open `sheet.png`, `sheet_close.png`, `sheet_joins.png`, `sheet_faces.png`, and `sheet_uv.png` (plus `uv_checker.png`, `normals.png`, `materials.png`, `uv_map.png`, `defects.png` from `gen3d render`) and report what you actually see.
   - Share only sheets stamped `BAKED <size>` as final baked outputs (`PREVIEW` stamps are for layout/geometry checks).

## Completion criteria

- `bake.json` reports `ok: true`, `triangles_without_uv: 0`, and a passing `mesh_gate`.
- Every relevant contact sheet is opened and checked for gaps, clipping, UV stretch/bleed, dark lighting, and unexpected wear or rust.
- Any `RENDER WARNING: on the CPU` or solver loop exceeding 3 attempts / 15 min is fixed or escalated rather than tuned blindly.
