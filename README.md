---
purpose: What gen3d is and how to run it
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-28
---

# gen3d

An **agent-usable procedural 3D asset pipeline**. `gen3d` curates the geometry kernels, construction knowledge
(`Site`/`Slot`/`Port` assembly, fasteners, kinematics, physical checks), reusable sub-assemblies, and multi-style
material/export tooling (`realistic` / `styled` / `cartoony`, PBR bakes, shared palette atlases, LODs, collision) so
any agent can build AAA game-ready assets on demand (`docs/decisions/D-14-agent-asset-pipeline-vision.md`).

Consuming projects compose the specific assets they need via scenes, `gen()`, pack manifests, and project-local
`GEN3D_SCRIPTS`; this codebase stays focused on the reusable pipeline and sub-assembly library rather than hand-coding
one-off asset catalogs. A JSON spec goes in; a closed, validated mesh with UVs and PBR/atlas materials comes out as
`.glb` or `.stl`, or a reason why the spec cannot work. Kernels and validators are Rust; sub-assemblies and generators
are Rhai scripts, read on every call, so a construction rule changes without a rebuild.

```
cargo build --release
gen3d list                                   # the generators
gen3d catalog [--role r] [--kind k]          # structured discovery: roles, kinds, ports, sites, kit modules
gen3d standards                              # canonical ergonomics, modular grid, and art-style proportion curves
gen3d audit [--quick]                        # enforce D-15 uniformity: names, roles, 3-mode builds, sites/ports, packs
gen3d params hinged_panel                    # the fields of one, with an example
gen3d make hinged_panel spec.json --out door.glb
gen3d make scene scene.json --out thing.glb  # many generators put together so that they hold
gen3d make run s.json --out p.glb --quality draft|game|hero|<mm>   # or --triangles 8000; --soften 2
gen3d make gate_valve s.json --out v.glb --art-style realistic|styled|cartoony [--atlas|--atlas-exact|--no-atlas] [--godot] [--collision]
gen3d pack check|build packs/workshop.yaml --out dist/workshop --art-style styled --godot [--collision] [--lods] [--theme industrial]
gen3d check run s.json [--proof] [--strict] [--uv-packed] [--size 2048] [--png dir|file] [--env studio|night] [--renderer auto|cpu|gpu]  # make, measure, prove & preview PNG
gen3d render thing.glb --out dir|file [--env studio|night] [--renderer auto|cpu|gpu] [--res 512] [--proof]  # 6-view baked-PBR PNG + uv_checker/normals/materials/uv_map/defects (rotates prior render to prev/ or .prev.png; CPU default; 4x MSAA + PCF shadows + SSAO with --features gpu)
gen3d refine thing.glb --out fine.glb --quality hero   # run the recipe stored in the file again (keeps condition & art-style)
gen3d lod thing.glb --out thing               # thing_hero.glb, thing_game.glb, thing_draft.glb
gen3d measure thing.glb [--against fine.glb] [--proof] [--strict] [--uv-packed] [--size 2048] [--png dir|file] [--env studio|night] [--renderer auto|cpu|gpu]  # triangles, size, walls, sharp edges, error in mm
```

| Path | What |
|---|---|
| `crates/shape` | meshes, booleans, polygon extrude/profile sweep/loft/mirror and organic/fabric kernels (`K6`–`K8`), UVs, style/palette-atlas export, checks, glTF and STL |
| `crates/gen-*` | the generators in Rust; `gen-script` runs the Rhai ones |
| `crates/gen3d` | the program, scenes, slots and cuts |
| `scripts/` | the generators in Rhai (and private `_*.rhai` construction kits) |
| `crates/gen3d/tests/proto/` | stand-in machines and room topics that only the compose tests use (no briefs, not generators of the program) |
| `review/` | bake a model and take its review pictures (`BAKED <size>` for realistic PBR, `ATLAS <size>` for palette-atlas styled/cartoony). Includes content-addressed stage cache (`--no-cache`), scoped hardware UV reuse (`uv_dedup.py`, `--no-hardware-uv-reuse`), and tiling `TEXCOORD_1` micro-detail PBR (`micro_detail.py`, `--no-micro-detail`). `studio.sh --room pale|dark|auto|studio|night` (`studio` HDRI softboxes, `night` HDRI with warm amber key / cool cyan fill / magenta rim). `test_metal.py` checks that metal and glass come through the bake |
| `docs/slots.md` | design of slots, joins, runs and struts |
