---
purpose: Subject brief for the 4 Phase B1 civil and circulation reusable sub-assemblies (D-14, D-15, D-10, D-11)
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-26
---

# Brief: Phase B1 civil and circulation sub-assemblies (`stair_flight`, `railing_fence`, `path_deck`, `pole_mast`)

Reference sheet shown to Kay: `docs/briefs/phase-b1-civil-ref.jpg` (2x2 studio sheet: top-left industrial steel stair flight, top-right tubular handrail & security fence bay, bottom-left crowned 2-lane road & ballast rail track, bottom-right tapered galvanized street lamp / utility pole mast).

## Why build it

Urban, industrial, warehouse, subway, military-range, and rooftop scenes all repeat the same four circulation primitives: stairs between floor elevations, guardrails/fences along edges and stair slopes, linear road/rail/conveyor decks with matching end ports, and tapered poles carrying lamps, signs, or cross-arms. Building them once as reusable `Site`/`Port`-exposing sub-assemblies (`role: "sub_assembly"`) lets consuming projects compose multi-story exteriors and streets without hand-coding bespoke geometry.

## What the real thing is for

- `stair_flight`: connects lower and upper floor elevations at OSHA industrial proportions (175 mm rise, 270 mm run, 1000 mm default clear width) with optional top/bottom landing plates.
- `railing_fence`: protects elevated edges, stairs (matching `slope_deg`), and site perimeters in `industrial_tube`, `picket`, `mesh_frame`, `balcony`, or `barbed_security` styles.
- `path_deck`: edge-matching modular linear deck segment (`road_2lane` with crowned asphalt, beveled curbs, sidewalks, lane markings; `rail_track` with ballast bed, timber sleepers, dual steel I-rails; `conveyor_bed` with channel side rails and roller array) with straight or curved (`turn_deg`) sweep.
- `pole_mast`: vertical tapered steel or timber mast on a bolted octagonal/round/flanged anchor baseplate supporting `none`, `cantilever`, `double`, or `cross_arm` attachments compatible with `lamp`/`caged_lamp`.

## How it is made and held

- `stair_flight`: twin C-channel / solid / open stringers, beveled anti-slip tread plates (steel diamond-plate, concrete, or timber), bolted bottom/top anchor baseplates (`_hardware.rhai`), optional landing plates, and welded riser/stringer corner gussets at `detail_level >= 1`.
- `railing_fence`: vertical posts on bolted square baseplates with top caps, horizontal rails joined with collar sleeves at `detail_level >= 1`, infill pickets/mesh bars/balcony bars or angled security outriggers with tension strands, optional toe-kick plate, and matching left/right `rail_join` ports.
- `path_deck`: `profile_sweep` linear or arc-swept deck cross-section (`road_2lane`: subbase + crowned asphalt + raised curbs + sidewalks + painted dashes; `rail_track`: trapezoidal ballast prism + arrayed sleepers + twin I-rails + tie plates/clips at `detail_level >= 1`; `conveyor_bed`: steel side channels + floor legs/brackets + arrayed rollers + end bearings).
- `pole_mast`: `lathe` tapered tubular/timber mast shaft, gusseted bolted octagon/round/flanged baseplate (`hw::bolt_washer` + `hw::gusset_yz`), recessed lower wiring access hatch (`detail_level >= 1`), finial cap, and optional curved `tube` cantilever arm(s) or bolted insulator `cross_arm`.

## What moves, carries and connects

All four are static rigid assemblies transferring loads to `Z = 0`:
- `stair_flight`: exposes `Port` `bottom` (`stair_end`, `-Y`), `Port` `top` (`stair_end`, `+Y`), and slope-oriented `Site`s `rail_left` / `rail_right`.
- `railing_fence`: exposes `Port` `left` (`rail_join`, `-X`), `Port` `right` (`rail_join`, `+X`), and `Site` `base`.
- `path_deck`: exposes `Port` `start` (`path_end`, `-Y`), `Port` `end` (`path_end`, tangent along swept end), and `Site` `top`.
- `pole_mast`: exposes `Port` `base` (`pole_base`, `-Z`), `Port` `top` (`pole_top`, `+Z`), `Port` `arm_tip` (`lamp_mount`, when armed), and `Site` `sign_mount`.

## What touches it

Foot traffic and boot wear across stair treads and sidewalks, hands along tubular handrails, vehicle tires across crowned asphalt, rail wheels across steel rail heads, weather/rain/salt pooling on anchor baseplates, gussets, and cross-arm insulators.

## What varies

- `stair_flight`: `width` (600–2400), `steps` (3–24), `rise` (150–205), `run` (220–340), `material` (`steel`/`concrete`/`timber`), `stringer` (`channel`/`solid`/`open`), `landing_bot`/`landing_top` (`bool`), `paint`/`tread`.
- `railing_fence`: `length` (600–4000), `height` (800–2600), `style` (`industrial_tube`/`picket`/`mesh_frame`/`balcony`/`barbed_security`), `slope_deg` (-40..40), `toe_kick` (`bool`), `paint`/`trim`.
- `path_deck`: `mode` (`road_2lane`/`rail_track`/`conveyor_bed`), `length` (1200–8000), `turn_deg` (-90..90), `width` (auto per mode or custom), `curbs`/`markings` (`bool`).
- `pole_mast`: `height` (2400–12000), `base_r` (90–220), `material` (`galv`/`steel`/`timber`), `base` (`octagon`/`round`/`flanged`), `arm` (`none`/`cantilever`/`double`/`cross_arm`), `access_hatch` (`bool`).

## How the program does it

- Shared ergonomics and style curves via `scripts/_standards.rhai`; tertiary hardware (beveled plates, bolt+washer fasteners, gussets) via `scripts/_hardware.rhai`.
- `detail_level()` 0/1/2 scales circle facets, tread anti-slip ribs, tie plates, gussets, collar sleeves, insulators, and beveled edges from one canonical script per generator (`D-15`).
- Swept linear/curved decks use `profile_sweep` along generated tangent paths; what it cannot do automatically is stamped diamond-plate micro-bumping (modeled as raised macro anti-slip ribs at hero tier and left to TextureCraft PBR normal maps for micro grain).
- Checked in `sheet.png` for each generator (`BAKED` hero + `ATLAS 512` styled) and in strict cross-host scenes in `crates/gen3d/tests/composition.rs`.

## What it covers

### stair_flight
A modular industrial straight stair flight with stringers, beveled treads, anchor baseplates, optional landings, and handrail `Site`s (top-left of `phase-b1-civil-ref.jpg`). Shown in `stair_flight` `sheet.png`.

### railing_fence
A modular post-and-rail handrail or perimeter security fence bay with slope support and bolted baseplates (top-right of `phase-b1-civil-ref.jpg`). Shown in `railing_fence` `sheet.png`.

### path_deck
A modular straight or curved linear deck segment for 2-lane road, gravel-ballast rail track, or roller conveyor bed (bottom-left of `phase-b1-civil-ref.jpg`). Shown in `path_deck` `sheet.png`.

### pole_mast
A tapered street lamp or utility pole mast on a gusseted bolted baseplate with optional cantilever luminaire arm(s) or insulator cross-arm (bottom-right of `phase-b1-civil-ref.jpg`). Shown in `pole_mast` `sheet.png`.

## Kay's answer

> "(Recommended) Build all 8 Phase B sub-assemblies together in one parallel wave (B1 civil + B2 cargo/frames)"
> "(Recommended) Use the reference-sheet defaults: OSHA 175/270 mm stair_flight + slope-snapping railing_fence; path_deck covering road_2lane/rail_track/conveyor_bed with turn_deg; pole_mast with lamp_mount/sign_mount ports" (2026-12-26, with `docs/briefs/phase-b1-civil-ref.jpg`)

For: stair_flight, railing_fence, path_deck, pole_mast.
