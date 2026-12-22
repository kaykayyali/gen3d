---
purpose: What gen3d is and how to run it
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-22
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
```

| Path | What |
|---|---|
| `crates/shape` | meshes, booleans, UVs, checks, glTF and STL |
| `crates/gen-*` | the generators in Rust; `gen-script` runs the Rhai ones |
| `crates/gen3d` | the program, scenes, slots and cuts |
| `scripts/` | the generators in Rhai |
| `review/` | bake a model and take its review pictures |
| `docs/slots.md` | design of slots, joins, runs and struts |
