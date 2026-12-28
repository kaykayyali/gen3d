---
purpose: Subject brief for the 4 Phase C1 vessels, signage, barriers and console reusable sub-assemblies (D-14, D-15, D-10, D-11)
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-27
---

# Brief: Phase C1 vessels, signage, barriers and console sub-assemblies (`pressure_vessel`, `sign_fixture`, `barrier_block`, `control_console`)

Reference sheet shown to Kay: `docs/briefs/phase-c1-vessels-street-ref.jpg` (2x2 studio sheet: top-left teal industrial gas cylinder and olive stamped-steel fuel jerrycan, top-right blank red octagon and yellow diamond street signs with 3-lens traffic signal head, bottom-left precast concrete Jersey barrier with weighted bollard and striped folding sawhorse barricade, bottom-right angled steel operator control desk console and vented dark-steel server rack cabinet).

## Why build it

City, subway, workshop, survival, medical, sci-fi, and military-range packs all compose street corners, control rooms, and fuel/utility depots out of the same four assemblies: a pressurized vessel/fuel can, a pole- or wall-mounted sign/signal head, a chainable traffic barrier/bollard, and an operator console/server rack hosting `gen-kit` interface modules.

## What the real thing is for

- `pressure_vessel`: stores compressed welding/oxygen gas (cylinder), portable liquid fuel (jerrycan), or pressurized suppressant (extinguisher tank) with protective collars and valve outlets.
- `sign_fixture`: communicates road control or facility labeling at 2.1–4.5 m height via geometric blank sign plates, visored 3-lens traffic signals, or illuminated lightboxes snapped to `pole_mast` or walls.
- `barrier_block`: channels traffic and marks hazards using concrete Jersey F-shape barriers, bolted steel bollards, or folding A-frame construction barricades.
- `control_console`: houses industrial or sci-fi operator displays, keyboards, switches, gauges, and rack-mounted compute blades inside ergonomic angled desks, server racks, or wall kiosks.

## How it is made and held

- `pressure_vessel`: domed spun-steel cylinder on a rolled foot ring with neck guard collar and brass valve + spoked handwheel; stamped beveled jerrycan with mirrored X-ribs, triple tubular carry handle, and flip-cap spout; compact extinguisher tank on rubber boot with valve, squeeze lever, gauge, and hose.
- `sign_fixture`: octagonal, diamond, or rectangular aluminum sign plate with raised border rim and rear pole clamp bracket; beveled dark traffic-signal housing with yellow backplate, 3 red/amber/green visored glow lenses, and mast arms; deep framed lightbox cabinet with glowing diffuser face and cable gland.
- `barrier_block`: extruded precast concrete New Jersey F-shape profile with base forklift slots and interlocking ends; bolted square baseplate bollard with domed steel post and hazard bands; mirrored galvanized A-frame sawhorse with twin striped boards and carriage bolts.
- `control_console`: skid-mounted lower cabinet with slatted vents, ~18° sloped deck, ~72° display turret hosting `gen-kit` `display`/`keyboard` modules (when `kit_insert: true`), rear service door, and cable glands; 4-post vented server rack with framed doors, internal blades, and status LEDs; sloped wall kiosk with mounting ears and E-stop.

## What moves, carries and connects

- `pressure_vessel`: static; exposes `Port` `top_valve` (`pipe_port`, `+Z`), `Site` `base`, and `Site` `top`.
- `sign_fixture`: static; faces `-Y`, exposes rear `Port` `mount` (`sign_mount`, `+Y`) snapping onto `pole_mast.sign_mount` / `arm_tip` or walls, and `Site` `face`.
- `barrier_block`: static; exposes end chain `Port`s `left` / `right` (`barrier_chain`), `Site` `top`, and `Site` `base` resting flush on `path_deck.top`.
- `control_console`: static; exposes `Site`s `screen_bay`, `control_deck`, `top`, and `base`, plus rear `Port` `conduit_in` (`conduit`).

## What touches it

Wrench knocks and grime on gas valves and jerrycan handles, road spray and bird/rain streaks on sign rims and visors, bumper scrapes and boot scuffs on Jersey barriers and bollards, and greasy hands and dust on console desks, E-stops, and server rack handles.

## What varies

- `pressure_vessel`: `style` (`cylinder`/`jerrycan`/`extinguisher_tank`), `radius` (80–260, default 115), `height` (380–1650, default 1350), `guard` (`bool`).
- `sign_fixture`: `style` (`road_sign`/`traffic_signal`/`lightbox`), `shape` (`octagon`/`diamond`/`rect`), `size` ([300–2400, 260–1600], default `[600, 600]`), `bracket` (`pole`/`wall`/`none`).
- `barrier_block`: `style` (`jersey`/`bollard`/`barricade`), `length` (600–3600, default 2400), `height` (650–1200, default 850), `stripes` (`bool`).
- `control_console`: `style` (`angled_desk`/`server_rack`/`wall_kiosk`), `size` ([400–2400, 220–1400, 450–2400], default `[1200, 760, 1320]`), `kit_insert` (`bool`).

## How the program does it

- Reuses `scripts/_works.rhai`, `scripts/_standards.rhai`, `scripts/_hardware.rhai`, and `gen-kit` (`display`, `keyboard`) via `gen(...)`.
- `detail_level()` 0/1/2 scales corner fillets, bevels, bolt+washer fasteners, valve handwheels, sun-visor thickness, and rack blade detail from one canonical script (`D-15`).
- What it cannot encode directly is printed road-sign lettering or fine perforated mesh pores (handled by TextureCraft/decal textures or Wave E `K9`).
- Checked in `sheet.png` (`ATLAS 512` styled + `BAKED` hero on `pressure_vessel` and `control_console`) and strict cross-host scene `phase_c1_street_station` in `crates/gen3d/tests/composition.rs`.

## What it covers

### pressure_vessel
Tall steel gas cylinder, stamped X-rib fuel jerrycan, and compact extinguisher tank with valve/gauge fittings (top-left of `phase-c1-vessels-street-ref.jpg`). Shown in `phase_c_pressure_vessel_styled.png` and `phase_c_pressure_vessel_hero.png`.

### sign_fixture
Octagonal/diamond/rect road sign boards, visored 3-lens traffic signal head, and illuminated lightbox with pole/wall rear bracket (top-right of `phase-c1-vessels-street-ref.jpg`). Shown in `phase_c_sign_fixture_styled.png`.

### barrier_block
Precast concrete Jersey road barrier, bolted hazard bollard, and striped folding sawhorse barricade (bottom-left of `phase-c1-vessels-street-ref.jpg`). Shown in `phase_c_barrier_block_styled.png`.

### control_console
Angled steel operator control desk console (hosting `gen-kit` slots), vented server rack cabinet, and wall HMI kiosk (bottom-right of `phase-c1-vessels-street-ref.jpg`). Shown in `phase_c_control_console_styled.png` and `phase_c_control_console_hero.png`.

## Kay's answer

> "(Recommended) All 3 tracks in parallel waves (Phase C1 + C2: 8 sub-assemblies + Wave E Rust kernels K6/K7/K8 + 4 organic/fabric pilots = 12 generators closing all 18 bundle packs)"
> "(Recommended) Use the reference-sheet defaults & contracts (sign_fixture->pole_mast, barrier_block->path_deck, control_console hosting gen-kit slots, vehicle_wheel->vehicle_chassis axle ports, rail_mount typed Picatinny/muzzle ports, Wave E K6/K7/K8 manifold kernels)" (2026-12-27, with `docs/briefs/phase-c1-vessels-street-ref.jpg`)

For: pressure_vessel, sign_fixture, barrier_block, control_console.
