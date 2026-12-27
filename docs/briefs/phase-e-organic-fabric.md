---
purpose: Subject brief for Wave E organic and fabric pure-Rust kernels (K6/K7/K8) and 4 pilot sub-assemblies (D-14, D-15, D-10, D-11)
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-27
---

# Brief: Wave E organic and fabric pilot sub-assemblies (`rock_cluster`, `branch_tree`, `tarp_canopy`, `sandbag_wall`)

Reference sheet shown to Kay: `docs/briefs/phase-e-organic-fabric-ref.jpg` (2x2 studio sheet: top-left planar-faceted stylized granite boulder cluster and glowing teal-cyan hexagonal crystal prisms on a dark stone plinth, top-right stylized low-poly deciduous tree with root-flared branching trunk alongside tiered conifer pine and cut stump, bottom-left canvas A-frame survival tent and open four-pole awning canopy with catenary sag, brass grommets and guy ropes with stakes, bottom-right curved stacked burlap sandbag wall beside two full slumped grain sacks).

## Why build it

Nature, Farm, Survival Camps, Medieval Camp, Sci-Fi crystals, Military Shooting Range, Halloween, and Food produce packs were previously blocked at 0% on missing manifold geometry kernels. Introducing pure-Rust `K6` (`faceted_solid`), `K7` (`tapered_tube`/`branch_skeleton`), and `K8` (`drape_sheet`/`drape_canopy`) unlocks all 18 bundle genres inside `gen3d`.

## What the real thing is for

- `rock_cluster`: supplies embeddable boulders, stratified cliff outcrops, and glowing mineral crystal deposits for terrain, mines, and sci-fi sites.
- `branch_tree`: builds deciduous canopy trees, tiered conifers, and flared cut stumps for biomes, farms, camps, and urban streetscapes.
- `tarp_canopy`: shelters field camps, workshops, markets, and medical posts using tensioned canvas A-frame tents, pole awnings, and lean-to tarps.
- `sandbag_wall`: provides modular stacked defensive walls, curved bunker parapets, and slumped grain/cement sack piles.

## How it is made and held

- `rock_cluster`: half-space plane-clipped convex `faceted_solid` granite boulders (flat embeddable bottom on `Z = 0`, plane count scales 10/16/26 with `detail_level()`), stratified stacked cliff blocks, or hexagonal pointed `loft_frames` crystal prisms erupting from a faceted basalt plinth.
- `branch_tree`: root-flared curved trunk and limbs built via `branch_skeleton` (`tapered_tube` sweeps) crowned with overlapping `faceted_solid` foliage lobes (`deciduous`), serrated star-polygon bough tiers (`conifer`), or wide flared trunk with heartwood cut disc (`dead_stump`).
- `tarp_canopy`: timber ridge/corner poles (`rod`), thickened catenary canvas panels built via `drape_canopy` / `drape_sheet` (grid density scales 5×5 / 9×9 / 14×14 with `detail_level()`), brass corner grommets (`dl >= 1`), and angled guy ropes with steel ground stakes.
- `sandbag_wall`: staggered running-bond courses of flat-bottom pinched-end slumped sandbags (`loft_frames` alternating two warm burlap cloth materials so every bag reads cleanly and stays well under CSG batch limits), optional `drape_canopy` rain strip on `curved_bunker`, or upright `faceted_solid` slumped sacks with gathered necks (`sack_pile`).

## What moves, carries and connects

- `rock_cluster`: static; exposes embeddable `Site` `base` (`-Z` at `Z = 0`) and `Site` `top`.
- `branch_tree`: static; exposes `Site` `base` (`-Z` at `Z = 0`) and `Site` `canopy_top`.
- `tarp_canopy`: static; exposes `Site`s `floor` and `ridge_top`, plus corner anchor `Port`s `pole_fl`, `pole_fr`, `pole_bl`, `pole_br`.
- `sandbag_wall`: static; exposes end chain `Port`s `left` / `right` (`barrier_chain`), `Site` `top`, and `Site` `base`.

## What touches it

Ground soil, moss, and wind weathering on boulders and tree trunks; rain pooling, dust, and rope tension creases on canvas canopies; mud wicking, boot scuffs, and burlap fray on lower sandbag courses and tied sack necks.

## What varies

- `rock_cluster`: `style` (`boulder`/`cliff`/`crystal_deposit`), `size` ([400–6000, 400–6000, 250–5000], default `[1800, 1400, 1150]`), `count` (1–6, default 4), `seed` (1–999).
- `branch_tree`: `style` (`deciduous`/`conifer`/`dead_stump`), `height` (600–12000, default 5600), `canopy_r` (600–3600, default 2000), `seed` (1–999).
- `tarp_canopy`: `style` (`a_frame_tent`/`pole_awning`/`lean_to`), `size` ([1200–6000, 1200–6000, 900–3400], default `[2200, 2400, 1450]`), `sag` (15–200, default 75), `guys` (`bool`).
- `sandbag_wall`: `style` (`straight_wall`/`curved_bunker`/`sack_pile`), `length` (900–3600, default 2200), `courses` (2–6, default 4), `curve_deg` (-90..90, default 0), `seed` (1–999).

## How the program does it

- Driven by new pure-Rust manifold kernels in `crates/shape/src/organic.rs` (`faceted_solid`, `tapered_tube`, `branch_skeleton`, `drape_sheet`, `drape_canopy`), all exposed to Rhai in `crates/gen-script/src/lib.rs`.
- `detail_level()` 0/1/2 scales clip plane count, branch sub-forks, canopy tessellation grid, and sandbag longitudinal segments (`D-15`).
- What it cannot simulate is wind cloth dynamics or alpha-cutout pine needles (solid watertight manifold meshes only, compatible with `Part::faults()` and Godot collision).
- Checked in `sheet.png` (`ATLAS 512` styled for all 4 + `BAKED` hero for `rock_cluster` and `tarp_canopy`) and strict cross-host scene `phase_e_field_camp` in `crates/gen3d/tests/composition.rs`.

## What it covers

### rock_cluster
Planar-faceted granite boulder cluster, stratified cliff outcrop, and glowing teal-cyan crystal deposit on stone plinth (top-left of `phase-e-organic-fabric-ref.jpg`). Shown in `phase_c_rock_cluster_styled.png` and `phase_c_rock_cluster_hero.png`.

### branch_tree
Stylized low-poly deciduous tree with flared branching trunk, tiered conifer pine, and cut stump (top-right of `phase-e-organic-fabric-ref.jpg`). Shown in `phase_c_branch_tree_styled.png`.

### tarp_canopy
Canvas A-frame survival tent, four-pole camp awning, and lean-to tarp with catenary sag, grommets, guy ropes, and stakes (bottom-left of `phase-e-organic-fabric-ref.jpg`). Shown in `phase_c_tarp_canopy_styled.png` and `phase_c_tarp_canopy_hero.png`.

### sandbag_wall
Stacked straight or curved burlap sandbag wall and slumped full grain/cement sack pile (bottom-right of `phase-e-organic-fabric-ref.jpg`). Shown in `phase_c_sandbag_wall_styled.png`.

## Kay's answer

> "(Recommended) All 3 tracks in parallel waves (Phase C1 + C2: 8 sub-assemblies + Wave E Rust kernels K6/K7/K8 + 4 organic/fabric pilots = 12 generators closing all 18 bundle packs)"
> "(Recommended) Use the reference-sheet defaults & contracts (sign_fixture->pole_mast, barrier_block->path_deck, control_console hosting gen-kit slots, vehicle_wheel->vehicle_chassis axle ports, rail_mount typed Picatinny/muzzle ports, Wave E K6/K7/K8 manifold kernels)" (2026-12-27, with `docs/briefs/phase-e-organic-fabric-ref.jpg`)

For: rock_cluster, branch_tree, tarp_canopy, sandbag_wall.
