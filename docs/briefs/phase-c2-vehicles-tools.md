---
purpose: Subject brief for the 4 Phase C2 vehicle, hand-tool and modular rail-mount reusable sub-assemblies (D-14, D-15, D-10, D-11)
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-27
---

# Brief: Phase C2 vehicle, hand-tool and modular rail-mount sub-assemblies (`vehicle_wheel`, `vehicle_chassis`, `hand_tool`, `rail_mount`)

Reference sheet shown to Kay: `docs/briefs/phase-c2-vehicles-tools-ref.jpg` (2x2 studio sheet: top-left off-road deep-lug tire on 6-lug deep-dish steel rim with ventilated disc brake rotor, top-right faceted low-poly utility pickup truck body shell on jack stands with open wheel arches and hub flanges, bottom-left claw hammer, chrome open-end spanner wrench, wood splitting axe and hex-bar crowbar, bottom-right matte-black Picatinny rail section with telescopic scope optic, baffled suppressor and tactical vertical foregrip).

## Why build it

Vehicle, megapolis, farm, survival-tools, workshop, medieval, shooting-range, and modular-weapons packs all reuse four core hardware assemblies: a lugged vehicle wheel with inboard hub port, a modular chassis shell exposing axle ports and cargo sites, ergonomic forged hand tools, and typed Picatinny/muzzle rail attachments.

## What the real thing is for

- `vehicle_wheel`: carries pickup, van, sedan, and trailer loads across road or off-road terrain, bolting directly onto `vehicle_chassis` `wheel_hub` axle ports.
- `vehicle_chassis`: provides the structural ladder frame, sculpted cab greenhouse, fenders, lights, bumper, and rear bed/box/flatbed body with clean cargo and armor sites.
- `hand_tool`: delivers recognizable workshop and survival utility tools (hammer, wrench, axe, crowbar, shovel, pickaxe) sized for human hands (`Ø28–38 mm`) and pegboard hanging.
- `rail_mount`: demonstrates Wave C typed-port modularity for firearms and tactical gear using MIL-STD-1913 Picatinny rail slots, dual-ring telescopic optics, baffled muzzle suppressors, and vertical foregrips.

## How it is made and held

- `vehicle_wheel`: turned rubber tire carcass with radial tread lug blocks embedded 6 mm into the crown (12/18/24 blocks scaling with `detail_level()`), deep-dish stamped steel rim with center cap and hex lug nuts, and optional inboard ventilated disc brake rotor with caliper.
- `vehicle_chassis`: twin C-channel ladder frame rails with crossmembers, solid axles, differential pumpkin, leaf/coil spring blocks (`dl >= 1`), inboard hub flanges, lofted faceted hood/cab/greenhouse with recessed tinted glass, front steel bumper + grille + glow headlights, arched fenders, and `pickup`/`van`/`sedan`/`trailer` rear bodies.
- `hand_tool`: lofted oval wood shafts/helves joined to forged steel hammer poll+V-claw, beveled open/box wrench, wedge axe head, hex-bar gooseneck crowbar, socketed curved shovel blade + D-grip, or pick+adze mattock head.
- `rail_mount`: dovetail-section Picatinny base rail bar with transverse recoil teeth and bottom hex screws; turned aluminum scope tube with glass lenses, central turrets, and split mount rings; fluted baffled suppressor body with QD locking collar; contoured polymer foregrip with clamp block.

## What moves, carries and connects

- `vehicle_wheel`: static wheel orientation resting on `Z = 0`; exposes inboard `Port` `hub` (`wheel_hub`, male, `-X`) and `Site` `ground` (`-Z`).
- `vehicle_chassis`: static shell facing `+Y`; exposes 4 (trailer: 2) female `wheel_hub` `Port`s (`wheel_fl`, `wheel_fr`, `wheel_rl`, `wheel_rr`), plus `Site`s `bed`, `roof_rack`, `front_bumper`, and `base`; optionally auto-mounts `gen("vehicle_wheel", ...)` when `wheels: true`.
- `hand_tool`: static resting on `Z >= 0` along `+Y`; exposes `Port` `grip` (`hand_grip`), `Port` `hang` (`peg_hook`), and `Site` `base`.
- `rail_mount`: static along `+Y`; `rail_section` exposes `Port` `rail_top` (`picatinny_rail`, male, `+Z`) and `Site` `bottom`; `scope_optic` and `foregrip` expose `rail_clamp` (`picatinny_rail`, female); `suppressor` exposes `muzzle_in` / `muzzle_out` (`muzzle_thread`).

## What touches it

Mud, gravel, and curb scuffing on tire lugs and brake dust on rims; wheel-arch stone chips and bed scratches on chassis shells; sweaty/oily palms on tool handles and impact wear on forged faces; anodized rail edge wear and heat discoloration on suppressors.

## What varies

- `vehicle_wheel`: `style` (`offroad`/`street`/`heavy_truck`/`trailer`), `diameter` (420–1250, default 740), `width` (140–420, default 245), `lugs` (4–10, default 6), `brake_rotor` (`bool`).
- `vehicle_chassis`: `style` (`pickup`/`van`/`sedan`/`trailer`), `length` (2400–6800, default 5000), `width` (1500–2400, default 1920), `clearance` (180–480, default 310), `wheels` (`bool`).
- `hand_tool`: `style` (`hammer`/`wrench`/`axe`/`crowbar`/`shovel`/`pickaxe`), `length` (`0` default ergonomic or 200–1400).
- `rail_mount`: `style` (`rail_section`/`scope_optic`/`suppressor`/`foregrip`), `length` (`0` default or 60–420), `slots` (4–24, default 12).

## How the program does it

- Pure-existing kernels (`loft_frames`, `profile_sweep`, `extrude_beveled`, `lathe`, `mirrored`) plus `scripts/_works.rhai`, `scripts/_standards.rhai`, `scripts/_hardware.rhai`.
- `detail_level()` 0/1/2 scales tread lug count, rim bolts, suspension springs, door handles/mirrors, tool bevels, and suppressor fluting (`D-15`).
- What it cannot simulate procedurally is live rubber tire deformation or knurling micro-textures (handled via PBR bump maps).
- Checked in `sheet.png` (`ATLAS 512` styled for all 4 + `BAKED` hero for `vehicle_wheel` and `vehicle_chassis`) and strict cross-host scene `phase_c2_vehicle_and_rail` in `crates/gen3d/tests/composition.rs`.

## What it covers

### vehicle_wheel
Off-road/street/truck/trailer treaded tire with deep-dish lugged rim and optional inboard ventilated disc brake rotor (top-left of `phase-c2-vehicles-tools-ref.jpg`). Shown in `phase_c_vehicle_wheel_styled.png` and `phase_c_vehicle_wheel_hero.png`.

### vehicle_chassis
Faceted low-poly pickup, van, sedan, or trailer ladder frame and body shell exposing `wheel_hub` axle ports and cargo sites (top-right of `phase-c2-vehicles-tools-ref.jpg`). Shown in `phase_c_vehicle_chassis_styled.png` and `phase_c_vehicle_chassis_hero.png`.

### hand_tool
Six forged workshop and survival hand tools (`hammer`, `wrench`, `axe`, `crowbar`, `shovel`, `pickaxe`) with grip and hang ports (bottom-left of `phase-c2-vehicles-tools-ref.jpg`). Shown in `phase_c_hand_tool_styled.png`.

### rail_mount
Picatinny accessory rail section and quick-detach `scope_optic`, `suppressor`, and `foregrip` modules with typed ports (bottom-right of `phase-c2-vehicles-tools-ref.jpg`). Shown in `phase_c_rail_mount_styled.png`.

## Kay's answer

> "(Recommended) All 3 tracks in parallel waves (Phase C1 + C2: 8 sub-assemblies + Wave E Rust kernels K6/K7/K8 + 4 organic/fabric pilots = 12 generators closing all 18 bundle packs)"
> "(Recommended) Use the reference-sheet defaults & contracts (sign_fixture->pole_mast, barrier_block->path_deck, control_console hosting gen-kit slots, vehicle_wheel->vehicle_chassis axle ports, rail_mount typed Picatinny/muzzle ports, Wave E K6/K7/K8 manifold kernels)" (2026-12-27, with `docs/briefs/phase-c2-vehicles-tools-ref.jpg`)

For: vehicle_wheel, vehicle_chassis, hand_tool, rail_mount.
