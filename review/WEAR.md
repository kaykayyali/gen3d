---
purpose: How the bake paints wear from the shape of a part, its one setting and its limits
owner: kaykayyali
issue: "#9"
last-reviewed: 2026-12-23
---

# Wear in the bake (`review/wear.py`)

`bake.py` paints wear from the shape of the part. There is one setting and no work per model:

    python review/bake.py scene.json model.glb out.glb --worn 0.5

0 is new, 0.2 lightly used, 0.5 worn, 0.8 neglected. Without `--worn`, the scene's `worn` counts, then its `condition`, else 0.5:

| new | kept | dusty | greasy | worn | wet | filthy | rusted_out |
|---|---|---|---|---|---|---|---|
| 0 | 0.2 | 0.3 | 0.4 | 0.5 | 0.6 | 0.8 | 1 |

A glb carries its recipe with the condition worked in, but not the condition's name. For a glb baked without a scene, say `--worn`.

## Where each kind of wear goes

| Picture | Where | On |
|---|---|---|
| `rim`, `rust`, `bare` | A chip: primer round it, rust in it, dark metal at its heart. On outer edges, feet, handles, round bolts, more low down | paint |
| `rust` | also runs down from chips, bolts and joints where water stays | paint, steel |
| `stain` | the paint itself browned, round chips and runs and low down | paint |
| `dirt` | joints, inner corners, ledges, low down | all |
| `polish` | outer edges and handles | steel, other metals |

Chip width follows the size of each piece/region: 1.1 mm x sqrt(region_size / 100 mm), between 0.6 and 9 mm. Fasteners and handles inherit their host piece's region scale, and separate glTF nodes/primitives are never welded together across touching faces, so a wheel rim wears at the same local chip scale standalone or mounted on a 5 m vehicle.

Material classes (`class` / `corrosion` / `made_of`) restrict wear and marks semantically: nonferrous metals, anodized aluminum, optical lenses/crystals, textiles, and organics never receive ferrous rust or `drippingRust` stains, and textiles block `oil` marks to preserve matte roughness.

An edge is a place where the surface of one piece turns by 30 to 60 degrees or more within about one chip width. A round tube
is none, whatever its number of triangles. Bolts and handles are found by size, slimness and how far they stand off.

## Limits

- Down is -Y in the file. A part that is hung or laid otherwise in the room gets its runs and low dirt in the wrong direction.
- A plate that is one piece with its bolts has no bolts for this step.
- The recipe's own `wear` amounts (chips, edges, crevices, scratches) are not used any more; oil, dust, stains and watermarks are,
  and scratches on bare metal.
- `wear.py` reaches the texture-bake skill by replacing `tc.UNDER` and `scrape.masks` at run time. The skill needs a proper way in.

## Tests

`python review/test_wear.py`: simple shapes with known answers, about 20 seconds. No Blender, no TextureCraft.
