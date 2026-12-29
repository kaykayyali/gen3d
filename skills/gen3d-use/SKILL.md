---
name: gen3d-use
description: Generate 3D assets, scenes, or asset packs with gen3d; choose art styles (realistic/styled/cartoony), atlas/Godot/collision/LOD exports; or compose project-local assets via GEN3D_SCRIPTS.
purpose: Agent skill for discovering, composing, exporting, and verifying 3D assets with gen3d
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-29
---

# Using gen3d

Discover what already exists before writing custom scripts, then build and verify closed `.glb`/`.stl` outputs with the CLI.

## Steps

1. **Discover** the available generators, specs, and ergonomics from the binary (never guess field names):
   ```sh
   gen3d catalog [--role r] [--kind k]
   gen3d params <generator>
   gen3d standards
   ```
   Check `docs/slots.md` when snapping parts through `Site`/`Slot`/`Port` interfaces.

2. **Choose the composition path** (keep project-specific one-offs outside core `gen3d`):
   - **Single asset**: `gen3d make <generator> <spec.json|-> --out <file.glb|.stl>`
   - **Multi-part assembly**: `gen3d make scene <scene.json> --out <file.glb>` (connects parts on `Site`s and routes pipes/cables between `Port`s)
   - **Asset pack**: `gen3d pack check|build packs/<name>.yaml --out dist/<name>` (4 curated packs ship in `packs/`: `workshop`, `civil-street`, `cargo-logistics`, `field-outpost`)
   - **Project-local generators**: point `GEN3D_SCRIPTS` at your project's Rhai directory to extend `gen3d` without modifying this repo.

3. **Select style, quality, and export flags**:
   - `--art-style realistic|styled|cartoony`
   - `--quality draft|game|hero|<mm>` (or `--triangles N`)
   - `--atlas` / `--atlas-exact` / `--no-atlas` for palette-atlas output
   - `--godot`, `--collision`, `--lods`, `--theme <name>` for engine-ready bundles (every exported `.glb` also gets a `gen3d.collision/1` sidecar `.json` with `box`/`cylinder`/`roller` shapes and optional Euler `turn`)
   - `sign_fixture` supports optional raised 3D lettering via `text` (backed by `K9` `text_mesh`)
   - `gen3d refine <model.glb> --out <fine.glb> --quality hero` reruns the recipe embedded in the `.glb`
   - `gen3d lod <model.glb> --out <stem>` emits `<stem>_hero.glb`, `<stem>_game.glb`, `<stem>_draft.glb`

4. **Prove and visually inspect** before handing off the asset:
   ```sh
   gen3d check <generator> <spec.json|-> --proof --strict
   gen3d render <model.glb> --out <dir> --env studio|night [--renderer auto|cpu|gpu]
   ```
   Open the rendered contact sheets and check for disconnected parts, z-fighting, UV bleed, or clipped motion. For full PBR bakes and material audits, invoke `gen3d-review`.

## Completion criteria

- CLI exits `0` and prints a JSON report with `ok: true`, `not_merged: []`, and zero mesh/UV faults.
- `gen3d check --proof --strict` passes.
- Rendered preview sheets are opened and visually confirmed.
