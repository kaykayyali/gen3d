---
purpose: Family brief for riveted iron lining generators (hall wall kit, tunnel rib and ring, tread plate, lattice arm, lamp)
owner: kaykayyali
issue: "#9"
last-reviewed: 2026-12-23
---

# Riveted iron lining (subject brief)

Subject covering RIVET's bunker architecture and entrance ironwork: **hall wall kit** (coffered cast-iron lining plate, corner post, built-up riveted frame, waler, bracket, door surround), **tunnel rib and ring** (bolted cast-iron entrance ring + bulkhead + Commons/Mess half-ellipse cast-iron arch ribs and struts), **tread plate**, **lattice arm**, and **lamp**. Every generator replaces its one-off Blender mesh with the same asset name, bounding box, material slots, `UVMap` (`1 = 100 cm`), and `WearUV` contract (`GEN3D.md` R41).

### Real-world photo sheet for Kay (`riveted_iron_lining_choices.png`, RIVET pick first)
1. **[RIVET PICK] 1920s Heavy Sand-Cast Bolted Iron · Heavy Wet & Rust Wear** — [Curvy tunnel, Mail Rail London (1914–1927)](https://commons.wikimedia.org/wiki/File:Curvy_tunnel_(13267751974).jpg) (CC BY 2.0): 1920s (~100 yr), heavy coffered cast-iron segments with 120–150 mm flanges & M30 bolts, heavy damp seepage, calcified lime drips, dark rust & grime, narrow-gauge rails.
2. **1939 Heavy Riveted Plate-Steel Frame + Iron Tube · Medium Dry Soot Wear** — [Wartime flood barrier & iron tube, Mail Rail London (1939)](https://commons.wikimedia.org/wiki/File:Flood_barrier_(13267567473).jpg) (CC BY 2.0): 1939 wartime civil-defence steelwork, dense double dome-rivet rows & angle portal frames fronting bolted iron rings, dry industrial soot & stencilled numbers.
3. **1960s Maintained Heavy Cast-Iron Segments · Clean / Low Wear** — [Victoria Line cast-iron tunnel lining segments (1960s)](https://commons.wikimedia.org/wiki/File:2016_Flickr_file_IMG_4289_(27699434431).jpg) (CC BY-SA 2.0): 1960s post-war heavy bolted cast-iron coffers & riveted steel cable trays, clean dark paint, dry, minimal rust.
4. **Mid-Century Light Corrugated Bolted-Steel Liner · Clean Galvanised** — [Multi-plate corrugated steel tunnel liner assembly](https://commons.wikimedia.org/wiki/File:Culvert_assembly.jpg) (CC BY-SA 3.0): mid-century/modern light stamped corrugated sheet steel bolted at lap seams, clean galvanised finish, no deep cast coffers.

Engineering references & real sizes:
- Bolted cast-iron tunnel lining rings, internal flanges, stiffening ribs, caulking grooves, and central grout holes: [Stanton Ironworks (Grace's Guide)](https://www.gracesguide.co.uk/Stanton_Ironworks), [Tunnelling shield — cast-iron segments (Wikipedia)](https://en.wikipedia.org/wiki/Tunnelling_shield), [London Transport Museum collections](https://www.ltmuseum.co.uk/collections), and Bertram H. M. Hewett & Sigvald Johannesson, [*Shield and Compressed Air Tunneling* (McGraw-Hill, 1922, Ch. VI Cast Iron Lining)](https://archive.org/details/shieldcompressed00hewerich) — standard 12 ft 6 in (3,810 mm) tube rings, 510–610 mm (20–24 in) ring width, 38–64 mm flange thickness, 50 mm (1¼ in BSP) threaded grout plug, 19–25 mm structural bolts.
- Square bolted coffered cast-iron / pressed-steel lining plates (4 ft / 1,220 mm module, BS 1563 & BS 1564): [Braithwaite & Co. sectional plates](https://www.braithwaite.co.uk/) and [Braithwaite & Co. (Wikipedia)](https://en.wikipedia.org/wiki/Braithwaite_%26_Co) — 1,220 × 1,220 mm module, 45–95 mm perimeter flanges, 76–200 mm bolt pitch, M16–M30 structural fasteners, internal stiffening ribs and corner lugs.

## Why build it

Every bunker room (Main Hall 12,000 × 9,800 × 7,500 mm, Tunnel 2 Entrance 3,190 × 1,115 × 3,090 mm, Commons 4,800 × 3,000 mm vault, Mess 3,000 × 3,000 mm vault) is seen continuously from 0.5–3 m under grazing raking light (player headlamps, wall sconces, side hand-lamps). Relief must read cleanly down to 10 mm at 1 m.

Existing generators cannot build this family:
- `gen-plate` (`crates/gen-plate/src/lib.rs`) makes only a flat chamfered slab with optional raised vent bars — no recessed coffered pockets, concave casting fillets, scalloped cross-ribs, bolt flanges, or grout plugs.
- `gen-kit` (`crates/gen-kit/src/kit.rs`) builds futuristic console panels/slabs/bezels with socket screws — no heavy foundry iron flanges, hex bolts, dome rivet rows, or riveted angle columns.
- `gen-turned` (`crates/gen-turned/src/lib.rs`) is strictly axis-symmetric about Z — useful only for individual bosses, washers, grout plugs, and lamp shades, not rectangular plates or open elliptical ribs.
- `gen-body` (`crates/gen-body/src/lib.rs`) produces a single convex lofted hull — cannot hollow coffered pockets, sweep open I-sections along arches, or populate structural fastener rows.
- `gen-lamp` (`crates/gen-lamp/src/lib.rs`) provides a dome head with wire cage and arm mount (good base for the tunnel lamp head), but lacks riveted/cast foundry wall brackets, non-emissive unpowered opal lens option, and NAGER slot naming.
- Miner's `_works.rhai` (`v6/gen3d/nager/_works.rhai`) already supplies NAGER material contracts (`oxblood`, `steel`, `iron`, `brass`, `bright`, `bone`) and reusable small-part helpers (`hex`, `stud`, `ring`, `corners`, `band`, `flange`, `sleeve`) that this family will share once `_works.rhai` lands in PR 2.

## What the real thing is for

Cast-iron tunnel segments and wall lining plates retain wet rock and earth pressure underground, transfer ground loads through bolted perimeter flanges into steel ribs/columns, and allow pressure-grouting of tail voids through a central threaded plug. Riveted steel frames, walers, door surrounds, and lattice brackets carry roof/deck loads and hang heavy pipe runs and lamps without cracking cast iron in tension. Pressed chequer tread plate drains water and gives traction over narrow-gauge rail sills at the bunker threshold.

## How it is made and held

- **Hall lining plates** (`1,200 × 1,200`, `600 × 1,200`, `850 / 950 / 450 × 1,200 mm`; depth `120 mm` standard, `114 mm` slim in the `<= 150 mm` Front arrivals band): sand-cast grey iron (`M_NIND_HallKit_OxbloodCast`), `9 mm` back skin, `92 mm` wide × `120 mm` deep perimeter flanges, four deep pockets with `110 mm` rounded corners and sweeping bottom fillets, one vertical + one horizontal scalloped rib curving from full `120 mm` flange depth down to half height (`~62 mm`) at the crossing, central cast grout boss with `50 mm` threaded iron collar and `24 mm` square-drive plug, four circular corner bosses with oversized M36 bolts, and M30 hex bolts + washers (`M_NIND_HallKit_BareIron`) at `200 mm` pitch around all four flanges (20 bolts per full plate). Seated on a `300 mm` concrete kerb in two rows (`Z = 300..2,700 mm`).
- **Hall corner posts, frames, walers, brackets & door surrounds**: built-up mild-steel angles and web plates (`M_NIND_HallKit_SteelFrame`) joined by `21 mm` dome rivets (`M_NIND_HallKit_BareIron`) at `100 mm` pitch, bolted splice collars at `Z = 1,500` and `4,800 mm`, anchor-bolted foot plates on the `Z = 300 mm` kerb, and stamped brass bay plates (`M_NIND_HallKit_BrassPlate`). Frames span `7,200 mm` (`Z = 300..7,500 mm`), `300 mm` wide × `200 mm` deep (`150 mm` slim in Front arrivals). Walers span bay-to-bay (`2,100 / 1,900 / 1,230 / 800 / 150 mm` corner closure) at `Z = 2,700..3,000 mm`. Door surrounds frame `900 × 2,300` (`Lab_door`), `1,400 × 2,300` (`Crew_door`), `1,400 × 2,500` (`Vault_entry`, `<= 150 mm` deep), and `3,400 × 3,200 mm` openings.
- **Tunnel ring & arch ribs**: cast-iron ring segments (`3,190 mm` OD entrance ring with 4 deep circumferential ribs, crossing beams, bored upper joint plates, foot drainage slots, and 3-plate riveted bulkhead with tapered stiffeners; Commons half-ellipse `4,800 × 3,000 mm` `MainRib 220 × 210 mm` & `MiddleRib <= 140 mm` with 8-bolt M30 splice joints at `Z = 620`, `2,260`, `3,000 mm` and bolted `1,470 mm` struts; Mess half-ellipse `3,000 × 3,000 mm` `ShortEndRib 160 × 140 mm`).
- **Tread plate, lattice arm & lamp**: `1,280 mm` wide pressed steel chequer sill with turned-down edges, two riveted lap joints, timber sleepers and broken narrow-gauge rails (`Y <= 1,580 / 1,500 mm`); riveted laced-angle bracket arm; cast-iron bulkhead/tunnel cage lamp (`320 × 267 × 460 mm` wall lamp or entrance bracket lamp) bolted via 4-bolt base flange.

## What moves, carries and connects

- Every piece in this family is **rigid / static** (no sliding or swinging parts; moving doors and handles belong to Gallery). Because adjacent cast sub-parts never move against each other, each casting merges into one watertight outer skin (`csg::merge`), keeping separate material groups (`oxblood`, `steel`, `bare_iron`, `brass`, `opal_lens`) clean.
- **Load & connection interfaces (ports / sites):**
  - Lining plates mate edge-to-edge on their `±X` and `±Z` perimeter flanges, back face flush on `Y = 0` concrete wall, front face inward `+Y`.
  - Frames bolt down to the `Z = 300 mm` kerb (`foot` site), receive walers on their `±X` cheeks at `Z = 2,700..3,000 mm`, and carry pipe brackets/clamps (`pipes_above_waler` `Z = 3,000..3,400 mm`).
  - Tunnel ring mates to bulkhead (`J2`), hinge seats (`J6`, 8-bolt flat seats clear of `R < 1,310 mm`), and tread sill (`J7`) per `assembly.json` v4 (`26c57626`).
  - Arch ribs bolt to floor pads (`Z = 0`) and receive longitudinal struts at bolted web cleats.
  - Lamps expose a rear `cable` conduit port and a 4-bolt wall-mount base site.

## What touches it

- **Water & damp**: groundwater seepage runs down concrete above the waler, pools in lower pocket corners and flange ledges, weeps under every M30 bolt head and dome rivet row, and collects in the kerb gutter and entrance foot slots.
- **Hands, boots & cargo**: boots polish the tread chequer diamond tops and rail crowns; workers scuff lower plates (`Z = 300..1,200 mm`), door jambs (`Z = 800..1,500 mm`), and bay number plates; oil drips around the entrance sill and machinery bays.
- **Nothing**: upper frame webs (`Z > 3,500 mm`) and rear pocket ceilings see dust and damp only, no foot or hand polish.
- Geometry provides clean, unbaked surfaces with dual UV channels (`UVMap` at `1 = 100 cm` + non-overlapping `WearUV` identical across LODs); Quality paints all chipping, rust blooms, calcified drips, and oil on `WearUV`.

## What varies

- **Plate width & depth**: `450, 600, 850, 950, 1,200 mm` wide (2 pockets when `< 1,050 mm`, 4 pockets when `>= 1,050 mm`); height `1,200 mm` fixed; depth `120 mm` standard or `114 mm` slim (`<= 150 mm` over bolts in Front arrivals).
- **Waler span & depth**: `150` (`Corner15`), `800`, `1,230`, `1,900`, `2,100 mm` span; depth `196 mm` standard or `141 mm` slim; height `300 mm` fixed.
- **Frame height & depth**: `7,200 mm` (`rooms.json` Hall) or parametric `3,000..8,500 mm`; depth `200 mm` standard or `150 mm` slim; rivet pitch `100 mm` fixed.
- **Door surround opening**: `[900, 2300]`, `[1400, 2300]`, `[1400, 2500]` (`<= 150 mm` deep), `[3400, 3200] mm`, plus configurable cast-iron cheek width (`100..160 mm`) to close flush to neighbouring frames.
- **Tunnel ribs**: half-ellipse (`[half_w, spring_z, rise_z]`: Commons `[2400, 2000, 1000]`, Mess `[1500, 2000, 1000]`) or full circular ring (`OD 3,190 mm`, `12` segments); flange width `140..220 mm`, depth `140..210 mm`, splice joints at configurable heights.
- **Never varies**: `1:1 cm` FBX export (`UnitScaleFactor = 1.0`, `Lcl Scaling = [1, 1, 1]`), `UVMap` `1 = 100 cm`, non-overlapping `WearUV` across `LOD0/1/2`, M30/M36 foundry bolt scale, `100 mm` rivet pitch, and `2.4–3.2 cm` casting fillets.

## How the program does it

Each generator lives as a Rhai script in `scripts/` (sharing NAGER paints and bolt/rivet helpers with Miner's `_works.rhai`), producing exact bounding boxes and part names matching our accepted kits, followed by the Blender LOD / `WearUV` / `UVMap 100 cm` / FBX pass.

### Engine gaps found in `~/projects/gen3d` (main `ecc4b4c` + `pc/quality`) and size of each gap

1. **Swept arbitrary 2D profile along a 3D curve (`sweep_profile` — needed for curved tunnel ribs, half-ellipse arch ribs, entrance ring segments, and I-beam flanges with fillets):**
   - *Current state:* `Part::sweep` (`crates/shape/src/lib.rs:224`) sweeps only a polar radius `r(i, angle)` (round tubes). `Part::loft` (`crates/shape/src/lib.rs:354`) stacks only horizontal `Z`-planar outlines. Neither can sweep an I-section with concave casting fillets along a half-ellipse or circular ring.
   - *Gap size:* **Small (~60–80 lines in `crates/shape/src/lib.rs` + ~25 lines Rhai binding in `crates/gen-script/src/lib.rs`).** Reuses `frames(&pts)` / `loop_frames(&pts)`.
2. **Concave 2D end caps (`earcut` / ear-clipping triangulation — needed for L-angles, I-beams, C-channel walers, L-shaped corner posts, and gusset plates):**
   - *Current state:* `Part::loft` end caps (`crates/shape/src/lib.rs:371-398`) fan every perimeter vertex straight to the polygon centroid `mid`. On any concave profile (I-beam, L-angle, C-channel, corner post), those radial edges cross outside the outline, producing inverted faces that fail `Part::faults()`.
   - *Gap size:* **Small (~70 lines in `crates/shape/src/lib.rs` for 2D ear-clipping triangulation on non-convex caps, shared by `loft` and `sweep_profile`).**
3. **Dished / curved relief & variable-profile filleted ribs (`round_rect` in Rhai, `sweep_profile_var`, and `bend_arc` — needed for curved cast-iron ring segments with pockets, scalloped cross-ribs, and spherical/dished panels):**
   - *Current state:* `Part::loft` CAN build deep flat coffered pockets (`up, over, and down inside` — proven in `scripts-proto/riveted_iron_plate.rhai` below!), and scalloped ribs can be lofted along `Z` and rotated (`turned`), then boolean-merged via `csg::merge`. However: (a) `round_rect` is not exposed to Rhai (`gen-script`), forcing manual corner sampling; (b) bending a pocketed segment onto a cylinder radius (Tunnel 2 ring segments) has no `bend_arc(part, radius, axis)` warp; (c) concave root fillets on a rib intersecting a curved skin require either `sweep_profile_var` or filleting in `shape`.
   - *Gap size:* **Small–Medium (~15 lines to expose `round_rect` in `gen-script`; ~45 lines for `bend_arc` in `shape`; ~50 lines for `sweep_profile_var`).**
4. **Fastener / rivet rows & hex-sided rods (`rod`/`lathe` optional `sides` arg + shared `_iron.rhai` bolt/rivet-row helpers):**
   - *Current state:* On `main`, `gen-script` (`crates/gen-script/src/lib.rs:88-102`) hardcodes `round_sides(r)` on `rod` and `16..192` sides on `lathe` — there is no `sides` parameter (so a 6-sided hex bolt head cannot use `rod(..., 6)` like Miner's `_works.rhai` expects; the prototype had to build hex heads via `loft`). There is no built-in `bolt_row` / `rivet_row` helper.
   - *Gap size:* **Tiny (~25 lines in `crates/gen-script/src/lib.rs` for optional `sides` overloads on `rod`/`lathe` + ~60 lines in `scripts/_iron.rhai` for `m30_bolt`, `dome_rivet`, `bolt_row`, `rivet_row`, building on Miner's `_works.rhai`).**
5. **UV tile scale (`UV_TILE_MM`) & dual UV channels (`UVMap 100 cm` + `WearUV`):**
   - *Current state:* `crates/shape/src/lib.rs:11` hardcodes `UV_TILE_MM = 1500.0` (1 = 150 cm, vs NAGER's 1 = 100 cm rule), and `shape::glb` writes only `TEXCOORD_0`.
   - *Gap size:* **Tiny (~10 lines in `shape` to set/configure `UV_TILE_MM = 1000.0`); `WearUV` packing and LOD transfer stay in the Blender bake/FBX conversion step (`GEN3D.md`).**

### Review pictures that verify each point
- **Prototype plate comparison (delivered now):** `qa/gen3d_plate_proto/plate_proto_comparison.png` — side-by-side 1 m raking hand-lamp render placing the Gen3D prototype (`scripts-proto/riveted_iron_plate.rhai`, `riveted_iron_plate_proto.glb`, box `119.70 × 16.43 × 119.70 cm`, `ok: true`, `every_part_closed: true`, `not_merged: []`, `10,056` tris) directly beside the passed Blender `SM_NIND_Hall_LiningPlate.fbx` (`119.70 × 16.43 × 119.70 cm`, `2,108` tris). *Measured budget note:* `main`'s fixed `0.15 mm` chord `lathe` + `Part::loft`'s 6-ring end caps inflate the prototype to `10,056` tris vs Blender's `2,108` — directly confirming why `pc/quality` chord tolerance + `rod`/`lathe` `sides` control are needed for game LOD budgets.
- **Future family bakes (after Kay answers & engine gaps land):** 1 m side hand-lamp sheets for (1) Hall plate + frame + waler + corner + door surround bay, (2) Tunnel 2 ring segment + Commons half-ellipse rib, (3) Tread chequer plate + rails, (4) Lattice bracket arm + bulkhead lamp.

## What it covers

### iron_lining_plate
Bolted coffered cast-iron wall lining plate (`1,200 / 950 / 850 / 600 / 450 × 1,200 mm`, standard `120 mm` & slim `114 mm` arrivals depth) with `R = 112 mm` rounded pockets, scalloped cross-ribs, central threaded grout plug, corner bosses and M30/M36 perimeter bolts — the primary bolted iron lining shown in the decision sheet. Shown in `plate_proto_comparison.png` and `iron_lining_plate_baked.png`.

### iron_wall_frame
Built-up riveted steel hall column frame (`7,200 mm` tall, `300 × 200 / 150 mm`) and `350 × 350 mm` inside corner post with `100 mm` dome-rivet rows, bolted splice collars, kerb anchor feet and brass bay plates — structural framing holding the iron lining plates between bays. Shown in `iron_wall_frame_baked.png`.

### iron_waler
Built-up riveted steel horizontal waler beam (`150 / 800 / 1,230 / 1,900 / 2,100 mm` spans, `300 mm` tall, `196 / 141 mm` deep) capping the cast-iron wall plates from corner to corner ahead of the deck slab. Shown in `iron_waler_baked.png`.

### iron_door_surround
Riveted steel box-girder portal surround (`900 × 2,300`, `1,400 × 2,300`, `1,400 × 2,500`, `3,400 × 3,200 mm` clear openings) with cast-iron bolted return cheeks — the riveted bulkhead doorway framing shown in Option 2 of the sheet. Shown in `iron_door_surround_baked.png`.

### iron_tunnel_ring
Bolted cast-iron circular entrance ring (`3,190 mm` OD, 4 circumferential ribs, crossing beams, bored upper joint plates, foot drainage slots) and 3-plate riveted bulkhead with tapered stiffeners & J6 hinge seats. Shown in `iron_tunnel_ring_baked.png`.

### iron_tunnel_rib
Cast-iron half-ellipse vault tunnel rib (`Commons 4,800 × 3,000 mm` `MainRib 220 × 210` & `MiddleRib <= 140`, `Mess 3,000 × 3,000 mm` `ShortEndRib 160 × 140`) with 8-bolt M30 splice joints, bolted feet and longitudinal struts — the arched cast-iron tunnel ribs shown in the sheet. Shown in `iron_tunnel_rib_baked.png`.

### iron_tread_plate
Pressed steel chequer sill (`1,280 mm` wide) with turned-down edges, riveted lap joints, timber sleepers and narrow-gauge steel rails — the iron-lined tunnel floor rail threshold shown in Options 1 and 2. Shown in `iron_tread_plate_baked.png`.

### iron_lattice_arm
Riveted laced-angle wall bracket and cantilevered pipe/lamp support arm bolted to the steel frames and walers. Shown in `iron_lattice_arm_baked.png`.

### iron_bulkhead_lamp
Cast-iron cage-guarded bulkhead and tunnel work lamp (`320 × 267 × 460 mm` wall lamp & entrance bracket lamp) with 4-bolt flange mount, rear conduit port and unpowered opal lens — the industrial tunnel lighting visible on the iron rings in the sheet. Shown in `iron_bulkhead_lamp_baked.png`.

## Kay's answer

*(Pending Kay's answer via coordinator — one question with `riveted_iron_lining_choices.png`: "Which of these belongs in your bunker? We build that and split it into reusable parts as we see fit." Never write Kay's answer for him. Once Kay picks, quote his words + date here and add the `For:` line covering only what his pick shows, what he named, and their parts.)*
