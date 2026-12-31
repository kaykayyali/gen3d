---
purpose: What gen3d is and how to run it
owner: kaykayyali
issue: "#47"
last-reviewed: 2026-12-30
---

# gen3d

An **agent-usable procedural 3D asset pipeline**. `gen3d` curates the geometry kernels, construction knowledge
(`Site`/`Slot`/`Port` assembly, fasteners, kinematics, physical checks), reusable sub-assemblies, and multi-style
material/export tooling (`realistic` / `styled` / `cartoony`, PBR bakes, shared palette atlases, LODs, collision) so
developers and coding agents can build game-ready assets on demand (`docs/decisions/D-14-agent-asset-pipeline-vision.md`).

Consuming projects compose the specific assets they need via scenes, `gen()`, pack manifests, and project-local
`GEN3D_SCRIPTS`; this codebase stays focused on the reusable pipeline and sub-assembly library rather than hand-coding
one-off asset catalogs. A JSON spec goes in; a closed, validated mesh with UVs and PBR/atlas materials comes out as
`.glb` or `.stl`, or an error explaining why the spec cannot work. Kernels and validators are Rust; sub-assemblies and
generators are Rhai scripts, loaded on every call, so a construction rule changes without a rebuild.

## Features

- **Validated procedural geometry**: watertight, outward-facing meshes with UV checks and physical clearance validation.
- **Composable construction & Affinity System (`D-47`)**: reusable `Site`/`Slot`/`Port` mounts, 2D `footprint`/`bolt_span` backing, measured `validate_clearance`, `audit_mast_installation`, GLB `SITE_*`/`PORT_*`/`affinity_traces` export, `review/affinity.py` X-ray trace maps, fasteners, kinematics, and shared `scripts/_*.rhai` kits.
- **Multi-style export**: `realistic`, `styled`, and `cartoony` modes with PBR bakes, shared palette atlases, LODs, and exact `gen3d.collision/1` sidecar JSON (`box`/`cylinder`/`roller` + optional Euler `turn`) written beside every exported `.glb`.
- **Pack builds**: 4 curated declarative YAML manifests (`packs/workshop.yaml`, `civil-street.yaml`, `cargo-logistics.yaml`, `field-outpost.yaml`) built into organized output directories with `catalog.json` and collision sidecars for engines like Godot.
- **Live script iteration**: Rhai generators are read at runtime with no Rust recompilation required.

## Quickstart

```sh
cargo build --release --features gpu   # GPU workstations (wgpu MSAA/shadows/SSAO); omit --features gpu on headless CI
gen3d list                                   # list available generators
gen3d catalog [--role r] [--kind k]          # structured discovery: roles, kinds, ports, sites, kit modules
gen3d standards                              # canonical ergonomics, modular grid, and art-style proportion curves
gen3d audit [--quick]                        # enforce D-15 uniformity: names, roles, 3-mode builds, sites/ports, packs
gen3d params hinged_panel                    # inspect a generator's fields and example spec
gen3d make hinged_panel spec.json --out door.glb
gen3d make scene scene.json --out thing.glb  # assemble multiple generators together
gen3d make run s.json --out p.glb --quality draft|game|hero|<mm>   # or --triangles 8000; --soften 2
gen3d make gate_valve s.json --out v.glb --art-style realistic|styled|cartoony [--atlas|--atlas-exact|--no-atlas] [--godot] [--collision]
gen3d pack check|build packs/workshop.yaml --out dist/workshop --art-style styled --godot [--collision] [--lods] [--theme industrial]
gen3d check run s.json [--proof] [--strict] [--uv-packed] [--size 2048] [--png dir|file] [--env studio|night] [--renderer auto|cpu|gpu]  # build, measure, prove & preview PNG
gen3d render thing.glb --out dir|file [--env studio|night] [--renderer auto|cpu|gpu] [--res 512] [--proof]  # 6-view baked-PBR PNG + uv_checker/normals/materials/uv_map/defects (rotates prior render to prev/ or .prev.png; CPU default; 4x MSAA + PCF shadows + SSAO with --features gpu)
gen3d refine thing.glb --out fine.glb --quality hero   # rerun the recipe stored in a .glb (keeps condition & art-style)
gen3d lod thing.glb --out thing               # thing_hero.glb, thing_game.glb, thing_draft.glb
gen3d measure thing.glb [--against fine.glb] [--proof] [--strict] [--uv-packed] [--size 2048] [--png dir|file] [--env studio|night] [--renderer auto|cpu|gpu]  # triangles, size, walls, sharp edges, error in mm
```

## Agent roles and skills

Cross-harness role definitions live in `agents/` (`gen3d-architect`, `gen3d-coder`, `gen3d-tester`), and reusable `SKILL.md` guides live in `skills/`:

- [`skills/gen3d-architecture/SKILL.md`](skills/gen3d-architecture/SKILL.md) — decompose targets into universal 3–4 genre source-part systems, Rust vs Rhai split, and 3-step approval gates.
- [`skills/gen3d-use/SKILL.md`](skills/gen3d-use/SKILL.md) — discover generators, compose scenes/packs, export across styles, and verify outputs.
- [`skills/gen3d-author/SKILL.md`](skills/gen3d-author/SKILL.md) — author reusable Rhai generators, `_*.rhai` kits, and Rust kernels under D-10/D-11/D-14/D-15.
- [`skills/gen3d-review/SKILL.md`](skills/gen3d-review/SKILL.md) — run red/green validator proofs, CPU proofs, Rust PBR previews, TextureCraft bakes, and contact-sheet audits.

Symlink or copy the folders into your agent's skills directory (for example `.claude/skills/` or `~/.agents/skills/`) to load them automatically.

## Repository layout

| Path | What |
|---|---|
| `crates/shape` | meshes, booleans, polygon extrude/profile sweep/spline loft/fluted lathe/punched shell/fin bank/mitered frame/mirror, `structural_section` (rolled `i_girder` root fillets) & `validate_web_holes` validators, organic/fabric kernels (`K6`–`K8`), procedural rock primitive/measurements/pruning/two-rock connectors (`rock.rs`, `sdf.rs`), extruded 3D signage glyphs (`K9` `text_mesh`), 2D `Port` footprint/bolt-backing & measured surface clearance validators, `SITE_*`/`PORT_*`/`affinity_traces` GLB export, oriented `gen3d.collision/1` sidecars, UVs, style/palette-atlas export, checks, glTF and STL |
| `crates/gen-*` | Rust generators; `gen-script` runs the Rhai ones |
| `crates/gen3d` | CLI program, scenes, slots, and cuts |
| `scripts/` | Rhai generators and private `_*.rhai` construction kits |
| `packs/` | declarative asset-pack manifests built by `gen3d pack` |
| `crates/gen3d/tests/proto/` | stand-in fixtures used only by compose tests (not public generators) |
| `review/` | bake a model and render review sheets (`BAKED <size>` for realistic PBR, `ATLAS <size>` for palette-atlas styled/cartoony). Includes content-addressed stage cache (`--no-cache`), scoped hardware UV reuse (`uv_dedup.py`, `--no-hardware-uv-reuse`), `GEN3D_WEAR_MAX_SIZE` (default `1024`) gutter-padded wear acceleration with high-res FFT upsampling, per-piece 3D solid-wood grain/knots/checks/end-grain (`solid_wood.py`), binary metallic & 35 mm world-space AO baking (`bake.py`, `--size 0` auto up to `4096`), and calibrated tiling `TEXCOORD_1` micro-detail PBR (`micro_detail.py`, `--no-micro-detail`, incl. `mill_scale`). `studio.sh --room pale|dark|auto|studio|hero|night` (`hero` uses dark diffuse stage, glossy-only `studio.exr`, 3 strip lights, 85 mm lens, 256 samples; `studio` HDRI softboxes; `night` HDRI with warm amber key / cool cyan fill / magenta rim). `test_metal.py` checks metal and glass through the bake |
| `docs/slots.md` | design of slots, joins, runs, struts, live Affinity System (`D-47`), trace export, and Draft-1 ergonomics |
| `docs/standing-rules.md` | project conventions and verification rules |
| `agents/` | cross-harness agent role definitions (`gen3d-architect`, `gen3d-coder`, `gen3d-tester`) |
| `skills/` | agent skills (`gen3d-architecture`, `gen3d-use`, `gen3d-author`, `gen3d-review`) for coding agents |
