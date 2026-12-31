---
name: gen3d-author
description: Create or modify gen3d Rhai generators (scripts/*.rhai), private kits (scripts/_*.rhai), Rust kernels/mounts, Site/Slot/Port contracts, kinematics (m.turns/m.slides), or pack manifests under D-10/D-11/D-14/D-15.
purpose: Agent skill for authoring reusable gen3d generators, kits, and sub-assemblies
owner: kaykayyali
issue: "#47"
last-reviewed: 2026-12-30
---

# Authoring gen3d generators and kits

`gen3d` is a reusable pipeline and sub-assembly library (`docs/decisions/D-14-agent-asset-pipeline-vision.md`). Author general building blocks that pay off across asset types; keep project-specific one-offs in the consuming project's `GEN3D_SCRIPTS`.

## Steps

1. **Decompose first** (`D-10`, `D-11`, `D-14`):
   - Check `gen3d catalog` and `scripts/_*.rhai` before creating a new generator.
   - Extract repeated hardware and structure (hinges, brackets, louvers, frames, fasteners) into `scripts/_*.rhai` kits or reusable `sub_assembly` generators exposing `Site`s and `Port`s.
   - Consult `docs/slots.md` (§19) and `docs/decisions/D-47-affinity-system-and-draft1-economics.md` for snap-point, 2D port backing, canonical `Port.kind`, and Draft-1 token-efficiency rules.

2. **Write the brief before code** (`docs/briefs/README.md`):
   - Answer all 9 sections for any new public generator (what it is for, how it is held, where it wears, proportions) and record the dated approval quote and `For:` line under `## Kay's answer`.
   - Confirm `cargo test --test briefs` accepts it.

3. **Meet the single current standard** (`D-15`, `docs/standing-rules.md`):
   - Update existing scripts in place; keep one canonical version with zero `_v2`/`_old`/`_legacy`/`_alt`/`_backup` forks.
   - Declare an explicit `role` in `help()`.
   - Support `detail_level()` `0`/`1`/`2`, all three art styles (`realistic`, `styled`, `cartoony`), `--atlas`, `--godot`, and `--collision` (plus `gen3d.collision/1` sidecar `<= 0.1 m` surface-gap audit).
   - Use built-in Rust geometry kernels from Rhai when appropriate: `extrude`, `extrude_beveled`, `profile_sweep`, `loft_frames`, `loft_spline`/`loft_spline_beveled`, `lathe_fluted`, `punched_shell`, `fin_bank`, `mitered_frame`, `faceted_solid`, `branch_skeleton`, `drape_sheet`/`drape_canopy`, and `K9` `text_mesh(name, mat, text, height_mm, depth_mm[, tracking])` for raised signage lettering.
   - Declare moving parts with `m.turns` / `m.slides` (and `moves` in `help()`) so rigid merges keep kinematic clearance intact.
   - Keep semantic material budgets lean (`<= 5-6` materials per source part with explicit `of` substances from `materials.yaml`; never split identical paint surfaces per panel).
   - Emit typed `Port`s (`kind`, `size`, `gender`, plus `footprint: [w, h]` and `bolt_span: [bx, by]` for rectangular/bolted pads and flanges) and clear purpose-named tangent `Site`s computed from exact geometry (e.g., `service_front`, `sign_front`, `crest_front` on masts).
   - Measure real physical clearances with `surface_clearance(a, b)` / `validate_clearance(a, b, min_mm, label)` instead of hardcoded constants.
   - Make Rust validators fail loudly with actionable `Err(String)` messages naming the offending metric and limit.
   - Merge rigid same-material parts cleanly so `not_merged` is empty and assemblies pass `shape::touch` connectivity (`assembly_connected`).

4. **Verify sequentially** (one Cargo writer at a time on Windows; set `CARGO_INCREMENTAL=0` and pass `-j 4`; build with `cargo build --release --features gpu` on GPU workstations — plain `cargo build --release` is only for headless/CPU-only CI, see `skills/gen3d-review/SKILL.md`):
   ```sh
   cargo test --test briefs
   cargo test --test sweep -- <generator>
   cargo test --test uniformity
   gen3d audit
   ```
   Then run `gen3d-review` to prove, render, and inspect the real geometry and textures.

## Completion criteria

- `briefs`, targeted `sweep`, `uniformity`, and `gen3d audit` pass with `0` failures and empty `not_merged`.
- Every new public generator has a line in `crates/gen3d/tests/sweep.rs`.
- Rendered sheets are opened and visually verified via `gen3d-review` before calling the generator done.
