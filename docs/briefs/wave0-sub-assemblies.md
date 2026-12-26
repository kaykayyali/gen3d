---
purpose: Subject brief for the 6 Wave 0 reusable sub-assemblies extracted from the frontage and rooftop kits (D-14, D-10, D-11)
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-26
---

# Brief: Wave 0 reusable sub-assemblies (6 shared parts)

Extracted from the existing modular workshop frontage and rooftop kits (`workshop_wall_bay`, `rooftop_ac_unit`, `rooftop_water_tank`, `roof_skylight_hatch`) so repeated hardware and structures exist once as general `Site`/`Port`-exposing sub-assemblies (`role: "sub_assembly"`) rather than duplicated inline across object scripts.

## Why build it

Per D-14, D-10, and D-11, every reusable part must live once and pay off across multiple asset types: HVAC cabinets, wall vents, lockers, generators, server racks, water tanks, fire escapes, guard towers, silos, crates, chests, shipping containers, wall bays, bridges, street poles, and electrical consoles. Extracting these 6 sub-assemblies proves `gen3d catalog`, `scripts/_standards.rhai`, and Rhai `m.on_site()` / `m.snap()` composition on real production assets before building Wave A2+.

## What the real thing is for

- `louver_bank`: rain-shedding angled blade intake/exhaust grille for HVAC units, mechanical walls, lockers, and generator enclosures.
- `axial_fan`: shrouded multi-blade rotating condenser/exhaust fan with wire safety guard and optional center mount shaft.
- `ladder_section`: OSHA-proportioned fixed steel access ladder (420 mm width, 300 mm rung pitch, 170 mm standoff) with wall tie brackets and optional safety hoop cage starting at 2150 mm.
- `strap_hinge`: surface-mounted heavy barrel-knuckle strap hinge with fixed flanking ear bracket and swinging leaf pivoting cleanly through 0–120°.
- `structural_column`: vertical structural load-bearing column (`ibeam`, `box`, `round`, or `timber`) with optional bolted baseplate and top cap plate.
- `electrical_box`: NEMA-style cast junction, disconnect, or switch enclosure with lid seam, corner screws, optional side operating lever, and top/bottom conduit gland hubs.

## How it is made and held

- `louver_bank`: perimeter mitered/framed steel channel overlapping angled flat louver slats (or twin recessed vertical rear tie-bars when `framed: false` so every slat merges into one rigid skin). Back mounting plane sits at `Z = 0` facing `-Z`.
- `axial_fan`: rolled steel shroud band, concentric `loop_tube` wire guard rings held by crossed radial rods anchored to the shroud rim, rotating hub + 14°-pitched flat blades extending across the hub center, and an optional stationary center mount shaft below the hub.
- `ladder_section`: twin vertical round steel side rails at `Y = -standoff`, horizontal rung array embedded into both rails, standoff wall tie brackets spanning back to `Y = 0`, and optional hoop cage (`r = 360 mm`) bound by 3 vertical flat bars starting at 2150 mm.
- `strap_hinge`: fixed mounting bracket with twin flanking ear cheeks outside the knuckle width and rear mounting bolts; moving barrel knuckle centered on the X pin axis joined to the strap leaf offset above the pin so upward rotation clears the ears and bracket cleanly.
- `structural_column`: `profile_sweep` rolled I-beam (`arch::column_ibeam_section`), rectangular box/timber (`n::crate`), or round steel rod (`rod`), embedded 2 mm into optional bolted baseplate (`Z = 0..26`) and top cap plate (`Z = height-22..height`).
- `electrical_box`: beveled cast enclosure (`n::cast`), raised cover lid with 4 corner screws, optional `+X` operating lever on `disconnect` style, and brass/steel conduit gland collars at bottom/top (`-Y`/`+Y`).

## What moves, carries and connects

- `louver_bank`: static rigid assembly; exposes `Site` `back` (`[0, 0, -1]`) and `Port` `mount` (`kind: "surface_mount"`).
- `axial_fan`: `MOTION_0_turn` rotating impeller about `+Z` (`0..360°`); exposes `Site` `base`, `Port` `mount` (`kind: "fan_mount"`), and `Port` `airflow` (`kind: "airflow"`).
- `ladder_section`: static rigid assembly; exposes `Site` `back` (`[0, 1, 0]` at `Y = 0`), `Port` `base` (`-Z`), and `Port` `top` (`+Z`).
- `strap_hinge`: `MOTION_0_turn` pivoting barrel knuckle and strap leaf about `+X` (`0..-120°`); exposes `Port` `pivot` (`kind: "hinge_pivot"`), `Site` `host_mount`, and swung `Site` `leaf_mount`.
- `structural_column`: static rigid assembly transferring axial loads to `Z = 0`; exposes `Port` `bottom` (`-Z`), `Port` `top` (`+Z`, `kind: "structural_column"`), and 4 side `Site`s (`front`, `back`, `left`, `right`).
- `electrical_box`: static rigid assembly; exposes `Site` `back`, `Site` `front`, `Port` `conduit_bottom` (`kind: "conduit"`), and `Port` `conduit_top` (`kind: "conduit"`).

## What touches it

Weather, rain runoff, dirt buildup inside louver troughs, grease and hand wear along ladder rungs and disconnect levers, salt/rust along baseplates and hinge knuckles, and surface scrapes along raised column flanges and junction box corners.

## What varies

- `louver_bank`: `size` (`[w, h]`, `300..2400 × 200..1600 mm`), `depth` (`20..80 mm`), `slats` (`0` auto or `3..20`), `angle` (`15..55°`), `framed`, `paint`, `trim`.
- `axial_fan`: `radius` (`100..550 mm`), `shroud_h` (`36..140 mm`), `blades` (`3..8`), `angle` (`0..360°`), `guard`, `hub_drop` (`0..180 mm`), `paint`, `trim`.
- `ladder_section`: `height` (`900..8000 mm`), `width` (`350..620 mm`), `standoff` (`90..280 mm`), `rung_pitch` (`240..340 mm`), `cage`, `ties`, `paint`, `rungs`.
- `strap_hinge`: `leaf_len` (`80..450 mm`), `leaf_w` (`36..100 mm`), `knuckle_r` (`10..24 mm`), `knuckle_w` (`40..120 mm`), `reach` (`24..120 mm`), `drop` (`24..80 mm`), `open` (`0..120°`), `paint`.
- `structural_column`: `height` (`600..8000 mm`), `section` (`ibeam`, `box`, `round`, `timber`), `width` (`80..450 mm`), `depth` (`80..450 mm`), `baseplate`, `cap`, `bolts`, `paint`.
- `electrical_box`: `size` (`[w, h, d]`, `90..500 × 110..650 × 48..220 mm`), `style` (`junction`, `disconnect`, `switch`), `lever`, `glands` (`bottom`, `top`, `both`, `none`), `paint`, `trim`.
- All 6 scale slat count, facet count, and hardware/trim thickness via `scripts/_standards.rhai` across `realistic`, `styled`, and `cartoony`.

## How the program does it

- Shared proportions and art-style curves: `scripts/_standards.rhai` + `gen3d standards`.
- Discovery metadata: each script declares `role: "sub_assembly"` in `help()`, indexed by `gen3d catalog`.
- Composition primitives: Rhai `m.on_site()` and `m.snap()` transform parts, `Site`s, `Port`s, and `m.turns` pivots automatically.
- Cross-host proof (D-11): `crates/gen3d/tests/composition.rs` verifies each sub-assembly mounts cleanly on at least two distinct hosts in strict scenes (`strict: true`, zero loose parts).
- What the program cannot do: stamped sheet-metal louvers with rolled hems or punched keyholes inside box interiors (handled as clean closed manifold blocks). Checked in each sub-assembly's `sheet.png` and `sheet_close.png`.

## What it covers

### louver_bank
A framed or tie-barred angled rain-shedding louver vent panel (`Z = 0` back mounting plane) reused on `rooftop_ac_unit` and general enclosures. Shown in `louver_bank` `sheet.png`.

### axial_fan
A shrouded multi-blade rotating axial fan with wire safety guard and optional center mount shaft (`Z = 0` mounting plane) reused on `rooftop_ac_unit` and wall exhausts. Shown in `axial_fan` `sheet.png`.

### ladder_section
A fixed steel access ladder with wall tie brackets and optional OSHA hoop cage (`Y = 0` back mounting plane) reused on `rooftop_water_tank` and `workshop_wall_bay`. Shown in `ladder_section` `sheet.png`.

### strap_hinge
A heavy barrel-knuckle strap hinge with flanking ear bracket and swinging leaf (`0..120°`) reused on `roof_skylight_hatch` and lidded chests/crates. Shown in `strap_hinge` `sheet.png`.

### structural_column
A load-bearing `ibeam`, `box`, `round`, or `timber` column with optional bolted baseplate and top cap reused in `workshop_wall_bay`, `rooftop_water_tank`, and deck frames. Shown in `structural_column` `sheet.png`.

### electrical_box
A cast NEMA junction, disconnect, or switch box with lid fasteners, optional side lever, and conduit gland ports reused on `rooftop_ac_unit`, `workshop_wall_bay`, and structural columns. Shown in `electrical_box` `sheet.png`.

## Kay's answer

> "(Recommended) Start Phase A now: gen3d catalog + Rhai site/port snap + _standards.rhai + extract & prove the 6 Wave 0 sub-assemblies" (2026-12-26)

For: louver_bank, axial_fan, ladder_section, strap_hinge, structural_column, electrical_box.
