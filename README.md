---
purpose: What gen3d is and how to run it
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-26
---

# gen3d

Procedural 3D generators. A spec goes in as JSON; a closed mesh with UVs and PBR materials comes out as `.glb` or `.stl`,
or a reason why the spec cannot work. The kernels, the checks and the older generators are Rust; the newer generators are
Rhai scripts, read on every call, so a rule changes without a rebuild.

```
cargo build --release
gen3d list                                   # the generators
gen3d params hinged_panel                    # the fields of one, with an example
gen3d make hinged_panel spec.json --out door.glb
gen3d make scene scene.json --out thing.glb  # many generators put together so that they hold
gen3d make run s.json --out p.glb --quality draft|game|hero|<mm>   # or --triangles 8000; --soften 2
gen3d make gate_valve s.json --out v.glb --art-style realistic|styled|cartoony [--atlas|--no-atlas] [--godot] [--collision]
gen3d pack check|build packs/workshop.yaml --out dist/workshop --art-style styled --godot [--collision] [--lods] [--theme industrial]
gen3d check run s.json                        # make and measure, write nothing
gen3d refine thing.glb --out fine.glb --quality hero   # run the recipe stored in the file again (keeps condition & art-style)
gen3d lod thing.glb --out thing               # thing_hero.glb, thing_game.glb, thing_draft.glb
gen3d measure thing.glb --against fine.glb    # triangles, size, walls, sharp edges, error in mm
```

| Path | What |
|---|---|
| `crates/shape` | meshes, booleans, polygon extrude/profile sweep/loft/mirror kernels, UVs, style/palette-atlas export, checks, glTF and STL |
| `crates/gen-*` | the generators in Rust; `gen-script` runs the Rhai ones |
| `crates/gen3d` | the program, scenes, slots and cuts |
| `scripts/` | the generators in Rhai (and private `_*.rhai` construction kits) |
| `crates/gen3d/tests/proto/` | stand-in machines and room topics that only the compose tests use (no briefs, not generators of the program) |
| `review/` | bake a model and take its review pictures (`BAKED <size>` for realistic PBR, `ATLAS <size>` for palette-atlas styled/cartoony). `studio.sh --room dark` (or `auto`) lights bare metal and glass; `pale` is the default. `test_metal.py` checks that metal and glass come through the bake |
| `docs/slots.md` | design of slots, joins, runs and struts |
