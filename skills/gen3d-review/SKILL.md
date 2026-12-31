---
name: gen3d-review
description: Render diagnostic PNG sheets (gen3d render), run PBR TextureCraft bakes (review/studio.sh, review/bake.py), or audit mesh/UV/wear/material issues (too_coarse, UV bleed, dark renders, disconnected assemblies, unexpected rust).
purpose: Agent skill for proving, baking, and visually auditing gen3d models
owner: kaykayyali
issue: "#47"
last-reviewed: 2026-12-30
---

# Reviewing and baking gen3d models

Run fast BVH proofs and previews before spending time on 2048px PBR bakes, following `docs/runbooks/bake-and-audit.md` and `docs/standing-rules.md`.

## CPU vs. GPU selection matrix

| Layer | CPU | GPU | Pros / cons & rule |
|---|---|---|---|
| **1. Geometry & `--proof` (BVH)** | Pure-Rust `MeshBvh` | *N/A (CPU only)* | **Always CPU.** Exact manifold CSG, self-intersection, UV, and raycast checks are deterministic and fast. |
| **2. Fast preview (`gen3d check --png` / `gen3d render`)** | Default `cargo build --release` (`render.rs`, `RUST-CPU`) | `cargo build --release --features gpu` (`render_gpu.rs`, `wgpu 24`) | **CPU:** zero extra compile deps, works on headless CI, deterministic — *no* MSAA, shadows, or SSAO (makes organic/rock forms look flat/low-poly). **GPU (`wgpu`):** 4× MSAA, 1024px PCF shadows, Vogel-disk SSAO crevices, `TEXCOORD_1` micro-detail — slower initial compile and needs Vulkan/DX12. **Rule:** build with `--features gpu` on GPU workstations; use CPU only on headless CI or pure topology/UV checks (`defects.png`, `uv_checker.png`). `--renderer auto` warns on `stderr` and sets `renderer_fallback` if built without `--features gpu`. |
| **3. Hero preview & PBR bake (`review/studio.sh`)** | TextureCraft `--cpu-bake` (`TC_CPU_BAKE=1`, ~60–90 s, reliable) | Blender GPU (`blender.sh`, always GPU) + TextureCraft GPU (~15–25 s, 35 s stall timeout) | **Blender render:** always GPU (`RENDER WARNING: on the CPU` is a fault). **TextureCraft bake:** start on GPU (1 slot via `gen3d_tc_gpu.lock`) for ~4× speed; pass `--cpu-bake` if GPU stalls. Require a Step 3 2048px bake before judging organic/stone surface realism. |

## Steps

1. **Red/green validator proofs** (for any new physical rule or validator):
   - Prove the validator fails **red** on violating inputs (e.g., overlapping bolt pitch, overhanging plate edge, mismatched port kind, gapped attachment) with an actionable error message before accepting **green**.

2. **BVH proof and fast preview (CPU vs. GPU)** (Step 2 gate; up to 3 concurrent previews):
   ```sh
   gen3d check <generator> <spec.json|-> --proof --strict
   gen3d render <model.glb> --out <dir> --env studio|night [--renderer auto|cpu|gpu]
   ```
   Or preview in Blender via `review/studio.sh --preview [--room pale|dark|auto|studio|night] <model.glb> <out_dir>`.
   - For universal source parts, render a **4-genre `PREVIEW (unbaked)` contact sheet** showing real neighbor `Site`/`Port` snaps before baking.
   - Use `dark`, `studio`, or `night` lighting when inspecting bare metal and glass (`auto` is default in `review/studio.sh`, picking `dark` for metallic/glass models and `pale` otherwise).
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
   - **Automated Affinity Map & Snap-Trace diagnostic** (mandatory for every composed item per `D-47`):
     ```sh
     blender --background --python-exit-code 1 --python review/affinity.py -- <model.glb> --out <affinity.png> [--json <metrics.json>]
     ```
     Reads `PORT_*`, `SITE_*`, and `asset.extras.affinity_traces` directly from the GLB and stamps the Teal `#0F5473` provenance header bar (`GEN3D AFFINITY MAP & SNAP-TRACE DIAGNOSTIC — LIVE SITE / PORT / TRANSFORM SOLVER`) with `5x JOINT ZOOM` insets and bolt-backing metrics.
   - **Mandatory provenance header bars (no guessing AI vs Gen3D):** Every multi-tile composite sheet MUST include a full-width `60 px` top header bar (`28 pt` bold white) AND a large per-tile top-left badge (`22 pt` bold):
     - Step 1 AI mockup — Magenta `#A81C83`: `AI-GENERATED CONCEPT MOCKUP — NOT GEN3D GEOMETRY (STEP 1 DESIGN TARGET)` / badge `AI MOCKUP (NOT GEN3D)`
     - Step 2 real `gen3d` preview — Amber `#C86400`: `GENERATED BY GEN3D — REAL PROCEDURAL 3D MESH (STEP 2 UNBAKED PREVIEW)` / badge `GEN3D MESH • PREVIEW`
     - Step 3 real `gen3d` bake — Emerald `#16793B`: `GENERATED BY GEN3D — REAL 3D MESH + BAKED 2048 PBR (STEP 3 FINAL)` / badge `GEN3D MESH • BAKED 2048`
     - Affinity diagnostic — Teal `#0F5473`: `GEN3D AFFINITY MAP & SNAP-TRACE DIAGNOSTIC — LIVE SITE / PORT / TRANSFORM SOLVER` / badge `GEN3D AFFINITY TRACE`

## Completion criteria

- `bake.json` reports `ok: true`, `triangles_without_uv: 0`, and a passing `mesh_gate`.
- Every relevant contact sheet is opened and checked for gaps, clipping, UV stretch/bleed, dark lighting, and unexpected wear or rust.
- Any `RENDER WARNING: on the CPU` or solver loop exceeding 3 attempts / 15 min is fixed or escalated rather than tuned blindly.
