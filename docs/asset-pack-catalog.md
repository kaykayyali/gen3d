---
purpose: 18-pack Godot 4 mega polygon capability benchmark mapping real-world genres to gen3d kernels, reusable sub-assemblies, and pipeline waves
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-27
---
# Best of GODOT 4 Mega Polygon Assets Bundle — `gen3d` Capability & Decomposition Benchmark

> **Role of this document (`docs/decisions/D-14-agent-asset-pipeline-vision.md`)**: This catalog is a **requirements and decomposition benchmark**, *not* a list of 400 bespoke scripts to hand-code into `gen3d`. Its job is to surface the minimal set of **geometry kernels, reusable sub-assemblies, construction knowledge, stylization rules, and pack/export capabilities** needed so any agent can compose AAA assets across all 18 genres on demand.

Source: Humble Bundle **"Best of GODOT 4 Mega Polygon Assets Bundle"** (18 Animpic Studio packs, ~4,400+ low-poly models) mapped against `c:\Users\kayka\projects\gen3d`.

## Summary Scoreboard

| Metric | Current State |
|---|---|
| **Public Rhai scripts (`scripts/*.rhai`, excluding `_*.rhai`)** | **93** generators (plus 6 private helper libraries: `_arch`, `_conn`, `_hardware`, `_lib`, `_standards`, `_works`) |
| **Rust core generators (`crates/gen-*`)** | **8** (`run`, `plate`, `turned`, `case`, `body`, `lamp`, `kit`, `mount`) |
| **Shipped Phase 2 geometry kernels (`crates/shape/src/poly.rs`)** | `extrude` (concave + inner holes), `profile_sweep` (open/closed mitered), `loft_frames` (arbitrary 3D frames), `hollow_tube`, `mirrored` (winding/UV/Site/Port/Motion safe) |
| **Shipped style & export modes** | `--art-style realistic \| styled \| cartoony`, embedded 512Ã—512 Palette Gradient Atlas, `--godot` (`TEXCOORD_2`/`TEXCOORD_3` shader masks, clean `COLOR_0`, free `TEXCOORD_1`), opt-in `--collision` (`-colonly` AABB), lossless recipe replay, pivoted `MOTION_*_turn\|slide` nodes |
| **Shipped Wave E organic/fabric kernels (`crates/shape/src/organic.rs`)** | `K6` `faceted_solid`, `K7` `tapered_tube` / `branch_skeleton`, `K8` `drape_sheet` / `drape_canopy` (all closed manifold, exposed to Rhai) |
| **Remaining optional kernel** | Optional `K9` `text_mesh` (extruded 3D signage glyphs) |
| **Buildable right now (0 new Rust kernels)** | **Waves Aâ€“D** (~75â€“80% of all bundle archetypes) |

> **Status Legend**
> - **`Built`** â€” Existing `gen3d` generator(s) already cover this archetype (exact script/crate names listed).
> - **`Partial`** â€” Some sub-types or components exist; remaining variants can be built now with zero new kernels.
> - **`Ready Now`** â€” Not built yet, but every required geometry kernel already exists in `gen3d`.
> - **`Needs Kernel`** â€” Waiting on a Wave E kernel (`K6` convex `faceted_solid`, `K7` `branch_skeleton`, `K8` `drape_sheet`, or `K9` `text_mesh`).

*(Note: Every new public generator still starts with a Kay-answered subject brief in `docs/briefs/` per `docs/briefs/README.md` before code is written.)*

---

## 1. Bundle Pack Inventory (All 18 Packs)

| # | Pack Name (Animpic Studio) | Est. Models | MSRP | Core Domain & Categories | Current `gen3d` Coverage |
|---|---|---:|---:|---|---|
| 1 | **POLY - Megapolis City Pack** | 800+ | \$59.99 | City props (254), landscape (89), roads (82), text/signs (62), railway depot (57), buildings (43), farm (36), vehicles (35), airport (31), fences (29), tech (29), sea (24), racing track (22), sea port (20) | **Low** (~10% â€” frontage kit & hydrants/pipes started; needs roofs, roads, rails, vehicles, signs) |
| 2 | **POLY - Survival Subway** | 500+ | \$44.99 | Exteriors (68), addons (67), items/props (103), walls/floors (47), pipes (44), tunnels (41), doors/windows (35), train modular (20), wires (20), stairs (14), platforms (13) | **Medium-Low** (~25% â€” pipes, valves, doors, lamps, switchboards, floors, wall bays built) |
| 3 | **POLY - Mega Sci-Fi Sandbox** | 500+ | \$29.99 | Mineral/crystal deposits (75), conveyors (43), interior (43), alien nature (40), transitions (30), lab (25), modular habitats (17), vehicles/misc (7+) | **Low** (~12% â€” kit panels, ducts, tanks, lamps exist; crystals/alien flora need `K6`/`K7`) |
| 4 | **POLY - Mega Survival Construction Kit** | 465 | \$44.99 | Modular wood/masonry/metal building parts (321), interior/exterior furnishings (80), props (48), environment elements (16) | **Medium-Low** (~20% â€” modular warehouse bays, clerestory windows, shutters, awnings, downspouts, floors built) |
| 5 | **POLY - New York City** | 387 | \$44.99 | Modular facades, curved/straight walls, fire escapes, trims, balconies, roofs (268); street/rooftop props, water tanks, AC, awnings, road segments (119) | **Medium-Low** (~22% â€” wall bays, windows, awnings, downspouts, water tank, hydrant built; needs brick bays, roofs, fire escapes) |
| 6 | **POLY - Nature Pack** | 364 | \$34.99 | Rocks/boulders/cliffs (235), grass/flowers/mushrooms (64), trees (41), trunks/stumps (14), bushes (11), clouds (9) | **0%** (needs Wave E: `K6` + `K7`) |
| 7 | **POLY - Mega Survival Kit** | 310â€“370 | \$44.99 | Survival props/camps/tents/containers/meds/comms (227+), weapon attachments (54), melee/tools (15), firearms (14) | **Low** (~10% â€” drums, cans, rag, lamps, tools started) |
| 8 | **POLY - Farm** | 297 | \$19.99 | Barns, farmhouses, silos, greenhouses, windmills, water towers, sheds, crops, hay bales, soil tiles, fences, rural vehicles & tools | **Low** (~8% â€” tank/awning/spoked wheel foundations only) |
| 9 | **POLY - Mega Weapons Kit Modular** | 294 | \$34.99 | Weapon attachments/rails/scopes/barrels/stocks (111), ammo/mags/boxes (102), firearms (32), armory props (29), melee (11), explosives (9) | **0%** (**Ready Now** â€” Wave C via typed `Port`s + `extrude` + `loft_frames` + `lathe`) |
| 10 | **POLY - Mega Survival Food** | 232 | \$19.99 | Canned goods (open/closed), MREs/cartons, fruits, vegetables, meats/fish, bottles/jugs/cans, cooking pots/camp grills | **Low** (~5% â€” grease can/turned primitives; produce needs `K6`) |
| 11 | **POLY - Mega Survival Tools** | 219 | \$29.99 | Hand & power tools (70), workshop gear/machines/generators (50), cargo/raw materials (35), utility melee/hardware/lighting (25+) | **Medium** (~35% â€” work bench, tool board, pump, dynamo, oil engine, winch, lamps, grease can, rag built) |
| 12 | **POLY - Workshop** | 212 | \$29.99 | Modular garage/shop building shells, workbenches, tools, diesel generators, barrels, pallets, utilities, cables/pipes, living furniture | **High** (~55% â€” frontage shell, shutter, window, awning, downspout, bench, shelf, lockers, drums, lamps, pipes, radiators, fire gear built) |
| 13 | **POLY - Mega Survival Medical Kit** | ~190 | \$19.99 | Field hospital tents, isolation room modules, hospital beds, wheelchairs, monitors, IV stands, lab equipment, first-aid kits, meds, syringes | **Low** (~8% â€” `bed_frame`, `tube_frame`, `spoked_wheel`, `kit` panels exist) |
| 14 | **POLY - Military Shooting Range** | 168 | \$14.99 | Guard towers, range modules, modular buildings, perimeter fences/barriers, targets, planning tables, tire stacks, ladders, lighting, tactical rifles | **Low** (~12% â€” modular bay, lamps, ducts, fire gear, winch exist) |
| 15 | **POLY - Houses** | 92 | â€” | Residential/commercial/apartment buildings (68), streets/sidewalks/lights (18), passenger/utility vehicles + helicopter (6) | **Low** (~10% â€” wall/window/awning core ready; needs pitched roofs, roads, vehicles) |
| 16 | **POLY - Lite Halloween** | 69 | â€” | Spooky buildings/towers (18), graveyard fences/gates/paths (11), pumpkins/gravestones/trees/ghosts/props (40) | **0%** (graveyard fences/stones ready now; pumpkins/trees need `K6`/`K7`) |
| 17 | **POLY - Medieval Camp** | 47 | â€” | Swords/spears/axes/shields/helmets/racks (19), round tents/awnings/canopies, carts/wagons, crates/barrels/chests/baskets/campfires (28) | **Low** (~5% â€” `spoked_wheel`, `tube_frame`, `rag` exist; tents need `K8`) |
| 18 | **POLY - Survival Vehicles Kit** | 19 | \$14.99 | Tanker trucks, armored ambulance, pickups/cars/off-roaders, plus improvised timber/plate armor, window grilles, cages, spiked bumpers | **0%** (**Ready Now** â€” Wave D via `loft_frames` + `extrude` + `mirrored` + `spoked_wheel`) |

---

## 2. Master Object Table (Bundle Catalog + Logical Additions)

All dimensions are real-world `W Ã— D Ã— H` in `mm` (Z-up, matching `gen3d`).

### A. Architecture & Modular Buildings

| Object / Archetype | Pack(s) | Dimensions (mm) | Description & Key Features | Base Family | Status (`gen3d`) |
|---|---|---|---|---|---|
| Modular Wall (Solid / Interior / Exterior) | NYC, Construction, Workshop, Subway, Range, Med | `4000 Ã— 200â€“250 Ã— 3000â€“3600` | Straight wall bay; wood, brick, concrete, corrugated metal, tiled metro; intact + breached variants | `B1` arch_bay | **Built** (`workshop_wall_bay` â€” Panel B corrugated + concrete dado + I-beam; brick/wood/breached variants Ready Now) |
| Wall with Window / Door / Garage Opening | NYC, Construction, Workshop, Subway, Houses | `4000 Ã— 200â€“250 Ã— 3000â€“3600` | Wall bay with framed cutout(s), sill/lintel, optional boarded/barred overlay | `B1` arch_bay | **Built** (`workshop_wall_bay`: `clerestory`, `shutter`, `door_window`) |
| Curved Facade / Corner Bay | NYC, Sci-Fi, Megapolis | `4000 Ã— 4000 Ã— 3000â€“3600` | 90Â° exterior/interior corner, chamfered or radiused urban corner bay | `B1` arch_bay | **Ready Now** (`profile_sweep` + `extrude`) â€” Wave A1 |
| Floor / Ceiling / Foundation Slab | Construction, Workshop, Subway, Sci-Fi, Med | `4000 Ã— 4000 Ã— 200` | Snap-grid slab; solid, recessed pit, hatch opening, damaged/collapsed edge | `B1` arch_bay | **Built** (`poured_floor`, `foundation_block`, `floor_duct_cover`) |
| Structural Column / Pillar / Pilaster | NYC, Subway, Construction, Range | `400 Ã— 400 Ã— 3000â€“3600` | Square, chamfered, cylindrical, or I-beam column with base plinth and capital | `B1` arch_bay | **Partial** (I-beam columns inside `workshop_wall_bay`, `lane_frame`; standalone column Ready Now) â€” Wave A1 |
| Roof Module (Flat / Parapet) | NYC, Megapolis, Workshop, Construction | `4000 Ã— 4000 Ã— 600` | Flat slab with perimeter parapet wall, coping cap, gravel/tar top, skylight cutout | `B2` roof_vault | **Ready Now** (`extrude` + `profile_sweep`) â€” Wave A1 |
| Roof Module (Gabled / Hipped / Shed / Barn) | Farm, Houses, Construction, Halloween | `4000 Ã— 4000 Ã— 1800` | Pitched roof planes with ridge beam, eaves overhang, fascia, dormers, shingle/tin ribs | `B2` roof_vault | **Ready Now** (`corrugated_roof_sheet` + `extrude` + `mirrored`) â€” Wave A1 |
| Arched Tunnel / Dome / Vault Shell | Subway, Sci-Fi, Farm (Greenhouse) | `6000 Ã— 4000 Ã— 4500` | Barrel-vaulted concrete subway bore, glazed arch greenhouse, octagonal/domed sci-fi habitat | `B2` roof_vault | **Ready Now** (`profile_sweep` + `arch2` + `loft_frames`) â€” Wave A1 |
| Prefab Multi-Story Building / Skyscraper | Megapolis, NYC, Houses, Halloween | `12000 Ã— 12000 Ã— 12000â€“60000` | Stacked modular bays + ground storefront + cornice + rooftop mechanicals | `B1`+`B2` (composed) | **Ready Now** (scene composition of bays + roofs) â€” Wave A1 |
| Agricultural Barn / Shed / Silo / Windmill | Farm, Megapolis | `10000 Ã— 16000 Ã— 7500` (barn); `Ã˜4500 Ã— 12000` (silo) | Timber-framed barn, cylindrical grain silo + conical cap, lattice windmill + bladed rotor | `B1`+`B2`+`B6`+`B7` | **Ready Now** (`lathe` + `tube_frame` + bays) â€” Wave A1/D |
| Guard Tower / Water Tower / Hangar | Range, Farm, NYC, Megapolis | `3000 Ã— 3000 Ã— 9000` (tower); `24000 Ã— 30000 Ã— 10000` (hangar) | Braced four-leg frame + platform cabin or elevated tank; vaulted steel hangar | `B7`+`B1`+`B6` | **Ready Now** (`riveted_tank` + `tube_frame` + roof vault) â€” Wave A1 |
| Residential / Shop / Security / Bulkhead Door | All building packs | `900 Ã— 50 Ã— 2100` (single); `1800 Ã— 80 Ã— 2200` (double) | Hinged leaf in jamb frame, handle/bar/wheel lock, swings 0â€“180Â° | `B3` opening | **Built** (`casemate_door`, `hinged_panel`, `niche_frame`) |
| Garage / Roll-Up / Sliding Barn Door | Workshop, Farm, Subway | `2600â€“3200 Ã— 120â€“250 Ã— 2700â€“2800` | Slatted sectional/roller shutter in tracks or sliding plank leaf on top rail | `B3` opening | **Built** (`roller_shutter` â€” sliding curtain `MOTION_0_slide`, switch/chain hoist; barn door variant Ready Now) |
| Window (Sash / Storefront / Arched / Barred) | NYC, Houses, Construction, Subway, Halloween | `1200â€“2800 Ã— 150â€“250 Ã— 900â€“1600` | Mullioned frame, recessed glass pane, sill, shutters or iron security bars / planks | `B3` opening | **Built** (`factory_window` â€” multi-pane + `MOTION_0_turn` awning vent; arched/barred variants Ready Now) |
| Staircase (Straight / L / U / Spiral) | NYC, Construction, Subway, Workshop | `1200 Ã— 3600 Ã— 3000â€“3600` | Stringers, risers, treads, landings, handrails; concrete, steel grate, or timber | `B4` stair_ladder | **Ready Now** (`extrude` stringer + `profile_sweep` rail + `mirrored`) â€” Wave A2 |
| Exterior Fire Escape & Balcony | NYC, Houses | `2400 Ã— 1100 Ã— 3000` | Cantilevered steel grate landing, picket railing, angled drop stair + wall brackets | `B4` stair_ladder | **Ready Now** (`extrude` + `profile_sweep` + `mirrored`) â€” Wave A2 |
| Wall / Roof Ladder & Cage | Workshop, Range, NYC, Subway, Sci-Fi | `450 Ã— 150 Ã— 3500` | Twin side rails, rung array, stand-off wall brackets, optional safety hoop cage | `B4` stair_ladder | **Ready Now** (`rod` + `loop_tube` + `mirrored`) â€” Wave A2 |
| Shopfront Awning / Entry Canopy | NYC, Houses, Medieval | `2800â€“3000 Ã— 1100â€“1200 Ã— 900` | Sloped ribbed canopy on steel brackets/tie-rods (fabric scalloped version needs `K8`) | `B7`+`B16` | **Built** (`street_awning` â€” corrugated steel + gusset/tie-rod; fabric canopy needs `K8`) |
| Gutter, Downspout & Roof Vent Pack | `[Logical]` / Workshop / NYC | `4000 Ã— 150 Ã— 120` (gutter); `Ã˜96 Ã— 3400` (pipe) | Half-round/box eaves trough, elbows, wall straps, whirlybird/ridge vents | `B5` path_segment | **Built** (`rain_downspout` â€” hollow pipe, hopper, straps, kickout/drain; eaves gutter & roof vent Ready Now) â€” Wave A1 |
| `[Logical]` Modular Interior Partition & Drop Ceiling | â€” | `2000 Ã— 100 Ã— 2700` | Office/lab drywall partitions, glazed walls, suspended T-bar ceiling grid + light troffers | `B1` arch_bay | **Ready Now** â€” Wave A1 |
| `[Logical]` Elevator Shaft / Car & Escalator | â€” | `2200 Ã— 2200 Ã— 3000` | Sliding bi-parting doors, cab interior, call panel; stepped escalator truss + handrail | `B3`+`B4` | **Ready Now** â€” Wave A2 |
| `[Logical]` Modular Scaffolding System | â€” | `2400 Ã— 1200 Ã— 2000` | Tubular H-frames, cross-braces, plank decks, toe boards, caster/base jacks | `B7` frame_furniture | **Ready Now** (`tube_frame` + planks) â€” Wave B |

### B. Civil Infrastructure, Transit & Perimeter

| Object / Archetype | Pack(s) | Dimensions (mm) | Description & Key Features | Base Family | Status (`gen3d`) |
|---|---|---|---|---|---|
| Road Segment (Straight / Curve / T / X / Highway) | Megapolis, NYC, Houses | `8000 Ã— 8000 Ã— 200` (2-lane) | Crowned asphalt profile, lane markings, raised concrete curbs, sidewalk aprons, crosswalks | `B5` path_segment | **Ready Now** (`profile_sweep` + `extrude`) â€” Wave A3 |
| Racing Track Segment, Curbs & Tire Wall | Megapolis | `12000 Ã— 8000 Ã— 300` | Painted apex rumble strips, catch fencing, stacked tire barriers, overhead start/finish gantry | `B5`+`B12` | **Ready Now** (`profile_sweep` + `lathe` tires) â€” Wave A3 |
| Railway / Subway Track & Switch | Megapolis, Subway | `2400 Ã— 4000 Ã— 220` | Ballast bed, timber/concrete sleepers, dual steel I-profile rails, third-rail shroud, turnout frog | `B5` path_segment | **Ready Now** (`profile_sweep` + `ibeam_section`) â€” Wave A3 |
| Subway Station Platform & Turnstile | Subway, Megapolis | `4000 Ã— 4000 Ã— 1100` | Raised deck, tactile yellow warning strip, benches, fare gate turnstile, ticket booth | `B1`+`B8` | **Ready Now** â€” Wave A3 |
| Sea Port Pier, Dock & Bollard | Megapolis | `6000 Ã— 8000 Ã— 2500` | Piling deck, timber fenders, mooring cleats/bollards, container gantry crane | `B1`+`B7`+`B12` | **Ready Now** â€” Wave A3 |
| Airport Runway, Control Tower & Jet Bridge | Megapolis | `24000 Ã— 16000 Ã— 100` (runway) | Marked tarmac slabs, radar dome tower, accordion passenger boarding bridge | `B5`+`B1`+`B7` | **Ready Now** â€” Wave A3/D |
| Fence / Barrier / Gate (Wood / Chain-Link / Iron / Concrete) | Farm, Range, NYC, Megapolis, Halloween, Construction | `3000 Ã— 150 Ã— 1200â€“2400` | Posts + rails + pickets/mesh/barbed wire; Jersey concrete barrier (`3000 Ã— 600 Ã— 850`) | `B5` path_segment | **Ready Now** (`profile_sweep` Jersey barrier, `extrude` pickets, `mirrored`) â€” Wave A3 |
| Street Lamp / Traffic Light / Utility Pole | NYC, Megapolis, Houses, Range | `400 Ã— 1200 Ã— 5500â€“8000` | Tapered mast, cantilevered arm, lamp head or 3-lens signal box, cross-arms + insulators + wires | `B13`+`B5` | **Partial** (`caged_lamp`, `bulb_row`, `gen-lamp` built; tall street pole & signal box Ready Now) â€” Wave A3 |
| Fire Hydrant / Manhole / Storm Grate | NYC, Megapolis, Subway | `Ã˜350 Ã— 800` (hydrant); `Ã˜700 Ã— 40` (manhole) | Turned/flanged hydrant body + side nozzles + cap; recessed cast-iron grate/cover | `B12` small_prop | **Partial** (`hydrant` wall hydrant built; street pillar hydrant & manhole Ready Now) â€” Wave A3 |
| Overhead Pipe Run, HVAC Duct & Cable Bundle | Subway, Workshop, Sci-Fi | `Ã˜50â€“300 Ã— 4000` | Straight/elbow/T runs, flanges, valves, rectangular sheet-metal ducts, hanging cables | `B5` path_segment | **Built** (`service_run`, `gen-run`, `gate_valve`, `valve_tag`) |
| Road Sign / Shop Sign / Billboard / 3D Text | Megapolis, NYC, Subway, Range | `600 Ã— 50 Ã— 2400` to `8000 Ã— 600 Ã— 4500` | Post-mounted signs, projecting shop signs, lit rooftop billboards; extruded 3D lettering needs `K9` | `B13` sign_fixture | **Partial** (blank/panel boards Ready Now; extruded glyphs **Needs Kernel** `K9`) â€” Wave A3 / E |
| `[Logical]` Modular Bridge / Overpass & Culvert | â€” | `10000 Ã— 12000 Ã— 6000` | Pier bents, box girders, bridge deck, guardrails, arched drainage culvert | `B1`+`B5` | **Ready Now** â€” Wave A3 |
| `[Logical]` Bus Shelter, Parking Meter & EV Charger | â€” | `3600 Ã— 1600 Ã— 2400` (shelter) | Glazed frame shelter + bench + ad box; post meter; pedestal charger + coiled cable | `B7`+`B8`+`B5` | **Ready Now** â€” Wave A3 |
| `[Logical]` Sewer / Utility Tunnel System | â€” | `3000 Ã— 4000 Ã— 3000` | Circular brick/concrete bore, walkways, drainage channel, iron grates, ladder shaft | `B2`+`B5` | **Ready Now** â€” Wave A1/A3 |

### C. Vehicles & Transport

| Object / Archetype | Pack(s) | Dimensions (mm) | Description & Key Features | Base Family | Status (`gen3d`) |
|---|---|---|---|---|---|
| Passenger Car / Sedan / Hatchback / Taxi | Megapolis, Houses, Survival Vehicles | `1800 Ã— 4500 Ã— 1450` | Sculpted low-poly body shell, wheel wells, 4 wheels, cabin greenhouse, bumpers, lights | `B9` vehicle_chassis | **Ready Now** (`loft_frames` + `extrude` + `mirrored` + `spoked_wheel`) â€” Wave D |
| Pickup Truck / Utility SUV / Off-Roader | Survival Vehicles, Farm, Houses, Megapolis | `1950 Ã— 5200 Ã— 1850` | Cab + open cargo bed (or SUV), lifted suspension, spare tire, roll bar | `B9` vehicle_chassis | **Ready Now** â€” Wave D |
| Armored Ambulance / Utility Van | Survival Vehicles, Megapolis | `2150 Ã— 5800 Ã— 2550` | Box rear body on cab chassis, rear double doors, lightbar, side lockers | `B9` vehicle_chassis | **Ready Now** â€” Wave D |
| Heavy Semi-Truck & Tanker / Cargo Trailer | Survival Vehicles, Megapolis | `2500 Ã— 14500 Ã— 3600` | Cab-over/conventional tractor, 6â€“10 wheels, fifth-wheel coupling, tank/box trailer | `B9`+`B6` | **Ready Now** â€” Wave D |
| City Bus / School Bus | Megapolis | `2550 Ã— 11500 Ã— 3100` | Long glazed box hull, folding entry doors, roof HVAC pods | `B9` vehicle_chassis | **Ready Now** â€” Wave D |
| Modular Subway Train Car / Locomotive | Subway, Megapolis | `2900 Ã— 16000 Ã— 3500` | End cab + mid-car modules, bogie trucks, couplers, sliding pocket doors, benches | `B9`+`B7` | **Ready Now** â€” Wave D |
| Farm Tractor & Trailer | Farm, Megapolis | `2100 Ã— 3800 Ã— 2500` | Open/cabbed rear, narrow hood, oversized lugged rear tires + small fronts, trailer | `B9` vehicle_chassis | **Ready Now** â€” Wave D |
| Sci-Fi Planetary Rover | Sci-Fi | `2400 Ã— 4200 Ã— 2100` | Faceted pressurized hull, 6 articulated wheel bogies, solar/antenna mast, cargo rack | `B9`+`B8` | **Ready Now** â€” Wave D |
| Helicopter / Light Aircraft / Cargo Ship | Houses, Megapolis | `2400 Ã— 11000 Ã— 3200` (heli); `14000 Ã— 40000 Ã— 12000` (ship) | Streamlined fuselage/hull, rotor blades/wings, landing skids/gear, bridge superstructure | `B9` vehicle_chassis | **Ready Now** (`loft_frames` + `mirrored`) â€” Wave D |
| Medieval Wooden Cart / Covered Wagon | Medieval Camp, Farm | `1500 Ã— 2800 Ã— 1400` | Plank bed, timber side rails, shafts, spoked wooden wheels (canvas hood needs `K8`) | `B9`+`B7`+`B16` | **Partial** (`spoked_wheel` built; open cart Ready Now; hooped canvas **Needs Kernel** `K8`) â€” Wave D/E |
| Vehicle Armor Add-Ons (Grilles, Rams, Cages) | Survival Vehicles | `400â€“2000 Ã— 150 Ã— 400â€“900` | Slot-mounted rebar window grilles, spiked plow/bull bar, bolted armor, roof rack | `B7`+`B1` | **Ready Now** (`extrude` + `tube_frame` + `mirrored`) â€” Wave D |
| `[Logical]` Motorcycle / Bicycle / ATV | â€” | `800 Ã— 2100 Ã— 1150` | Tubular frame, 2â€“4 spoked/treaded wheels, handlebars, saddle, fuel tank | `B7`+`B9` | **Partial** (`tube_frame`, `spoked_wheel`, `chain_loop` built) â€” Wave D |
| `[Logical]` Forklift / Excavator / Skid-Steer | â€” | `1200 Ã— 2500 Ã— 2100` (forklift) | Counterweight body, ROPS cage, vertical mast + forks or articulated boom + bucket | `B9`+`B8` | **Ready Now** â€” Wave D |

### D. Sci-Fi, Industrial & Workshop Machinery

| Object / Archetype | Pack(s) | Dimensions (mm) | Description & Key Features | Base Family | Status (`gen3d`) |
|---|---|---|---|---|---|
| Conveyor Belt, Roller, Curve & Splitter | Sci-Fi | `1000 Ã— 2000 Ã— 900` | Modular side rails, legs, rollers/belt bed, 90Â° curves, inclines, sorting gates | `B5`+`B8` | **Ready Now** (`profile_sweep` + `rod` arrays) â€” Wave D |
| Diesel Generator / Compressor / Pump Set | Workshop, Tools, Subway, Sci-Fi | `1400 Ã— 800 Ã— 1100` | Skid frame, engine block, radiator, fuel tank, exhaust muffler, control panel | `B8` machine_unit | **Built** (`pump_set`, `oil_engine_set`, `borehole_pump`, `dynamo`, `silencer`, `day_tank`, `air_vessel`, `plunger_drive`, `hand_winch`) |
| Workshop Machine Tools (Lathe, Welder, Furnace, Mixer) | Tools, Workshop | `1500 Ã— 700 Ã— 1300` (lathe); `Ã˜700 Ã— 1200` (mixer) | Cast pedestal/frame, turned chuck/drum, guard hoods, handwheels, cables | `B8` machine_unit | **Partial** (`flywheel`, `flyball_governor`, `crankcase`, `engine_cylinder`, `camshaft_housing`, `pedestal_bearing`, `shaft_coupling`, `lubricator`, `valve_chest`, `spring_mount`, `drip_tray`) |
| Sci-Fi Lab Console, Server Rack & Cryo/Tech Pod | Sci-Fi, Med, Subway | `1200 Ã— 800 Ã— 1500` (console); `800 Ã— 900 Ã— 2100` (rack) | Angled screen bezel, keypad/dials (`kit`), blinking server blades, glass cylinder pod | `B8` machine_unit | **Partial** (`gen-body`, `gen-kit`, `gen-case` built; angled console & cryo pod Ready Now) â€” Wave D |
| Electrical Switchboard, Fuse Box & Junction Box | Workshop, Subway, Sci-Fi | `600 Ã— 250 Ã— 900` | Wall-mounted enclosure, hinged lid, conduit glands/ports, breakers, analog gauges | `B8` machine_unit | **Built** (`slate_switchboard`, `knife_switch`, `panel_meter`, `cartridge_fuse`, `gen-case`) |
| HVAC / Outdoor AC Unit, Fan & Radiator | NYC, Workshop, Subway | `850 Ã— 350 Ã— 650` | Louvered sheet-metal box, recessed circular fan shroud + blades, copper ports | `B8` machine_unit | **Built** (`extract_fan`, `fan_ring`, `column_radiator`; rooftop louvered AC box Ready Now) â€” Wave A1 |
| Rooftop Water Tank & Pressure Vessel / Silo | NYC, Farm, Sci-Fi | `Ã˜3000 Ã— 4500` (rooftop); `Ã˜1200 Ã— 2400` (vessel) | Staved wood or riveted steel cylinder on trestle legs, conical roof, ladder, riser pipe | `B6`+`B7` | **Built** (`riveted_tank`, `air_vessel`, `day_tank`; wooden NYC rooftop tank Ready Now) â€” Wave A1 |
| `[Logical]` Solar Panel Array & Wind Turbine | â€” | `2000 Ã— 1100 Ã— 1200` (solar) | Tilted framed photovoltaic grid on stanchion; tapered mast + nacelle + 3 airfoil blades | `B8`+`B7` | **Ready Now** (`loft_frames` blades) â€” Wave D |
| `[Logical]` Robotic Arm / Overhead Bridge Crane | â€” | `600 Ã— 600 Ã— 1800` (arm) | Rotating base, articulated linkages, wrist gripper; twin-girder crane + trolley hoist | `B8`+`B7` | **Ready Now** â€” Wave D |

### E. Furniture, Medical & Interior Fixtures

| Object / Archetype | Pack(s) | Dimensions (mm) | Description & Key Features | Base Family | Status (`gen3d`) |
|---|---|---|---|---|---|
| Workbench + Vise + Pegboard | Workshop, Tools, Construction | `1800 Ã— 750 Ã— 900` | Heavy timber/steel frame, lower shelf, bolted bench vise, perforated tool board | `B7`+`B8` | **Built** (`work_bench`, `tool_board`) |
| Industrial Shelving / Weapon Rack / Locker Row | Workshop, Weapons, Med, Subway | `1200 Ã— 500 Ã— 2000` | Slotted angle/tube uprights, shelves or rifle slots; vented sheet-steel locker doors | `B7`+`B6` | **Built** (`store_shelf`, `locker_row`; gun rack Ready Now) â€” Wave B |
| Rolling Tool Cart / Medical Cart | Tools, Med, Workshop | `800 Ã— 500 Ã— 900` | Sheet-steel drawer cabinet on 4 swivel casters with push handle & top tray | `B6`+`B7` | **Ready Now** â€” Wave B |
| Tables, Desks, Chairs, Stools & Sofas | Workshop, Construction, NYC, Sci-Fi, Range | `1400 Ã— 800 Ã— 750` (table); `480 Ã— 500 Ã— 850` (chair) | Legged/pedestal frames + tabletops, slatted/cushioned seats, cafÃ© sets, planning tables | `B7`+`B16` | **Ready Now** (`tube_frame` + `slab` + `loft_frames`) â€” Wave B |
| Hospital Bed, Exam Table & Folding Cot | Med, Survival Kit | `950 Ã— 2100 Ã— 900` | Tubular frame, wheeled legs, side safety rails, mattress slab + pillow, backrest | `B7`+`B16` | **Partial** (`bed_frame` engine/machine bed frame exists; hospital bed Ready Now) â€” Wave B |
| Wheelchair & Privacy Screen | Med | `680 Ã— 1050 Ã— 920` (chair) | Tubular folding frame, large spoked rear wheels + front casters, sling seat; screen | `B7`+`B16` | **Ready Now** (`tube_frame` + `spoked_wheel`) â€” Wave B |
| IV Stand, Vital Monitor & Defibrillator | Med | `Ã˜550 Ã— 1900` (IV); `350 Ã— 250 Ã— 300` (monitor) | Star-caster base, telescoping pole, dual hooks; screen chassis + leads + paddles | `B8`+`B7`+`B12` | **Ready Now** â€” Wave B |
| Lab Microscope, Centrifuge & Medical Scale | Med, Sci-Fi | `200 Ã— 260 Ã— 380` (microscope) | Curved arm, stage plate, turned turret/eyepiece; stepped pan/column balance | `B8`+`B12` | **Ready Now** â€” Wave B |
| Kitchen & Bath Fixtures (Stove, Sink, Fridge, Toilet) | Workshop, Construction, Houses | `600 Ã— 600 Ã— 850` (stove); `700 Ã— 750 Ã— 1800` (fridge) | Enamel/steel boxes, burners/dials, recessed basins + faucets, ceramic bowl + cistern | `B6`+`B8`+`B12` | **Ready Now** â€” Wave B |
| Field Tent, Military Tent & Medieval Pavilion | Med, Survival Kit, Medieval Camp | `2200 Ã— 1500 Ã— 1200` (camp); `6000 Ã— 8000 Ã— 3200` (med) | Pole/hoop frame + draped fabric roof/walls, guy ropes + stakes, rolled entry flap | `B7`+`B16` | **Needs Kernel** (`K8` `drape_sheet` for natural sagged cloth; rigid A-frame possible now) â€” Wave E |
| Electronics (TV, Radio, PC Monitor, Walkie-Talkie) | Workshop, Survival Kit, Sci-Fi | `550 Ã— 400 Ã— 450` (CRT); `70 Ã— 40 Ã— 220` (radio) | Beveled housing, recessed screen, antenna whip, speaker grille, knobs | `B8`+`B12` | **Ready Now** (`gen-case` + `gen-kit`) â€” Wave B/D |
| `[Logical]` Vending Machine, ATM & Cash Register | â€” | `1000 Ã— 850 Ã— 1850` (vending) | Glass-front cabinet, product trays, keypad, pickup flap; counter POS terminal | `B8`+`B6` | **Ready Now** â€” Wave B |
| `[Logical]` Office Desk, Filing Cabinet & Whiteboard | â€” | `450 Ã— 620 Ã— 1320` (cabinet) | Stacked pull drawers + label pulls; wall-mounted framed board + marker tray | `B6`+`B7` | **Ready Now** â€” Wave B |

### F. Containers, Barrels, Cargo & Storage

| Object / Archetype | Pack(s) | Dimensions (mm) | Description & Key Features | Base Family | Status (`gen3d`) |
|---|---|---|---|---|---|
| Shipping Container (20ft / 40ft) | Tools, Megapolis, Range, Subway | `2438 Ã— 6058 Ã— 2591` | Corrugated steel walls, corner castings, double end doors with locking rods (open/closed) | `B6` vessel_box | **Ready Now** (`corrugated_wall_band` + `mirrored` + `m.turns`) â€” Wave B |
| Wooden Crate, Pallet & Banded Chest | All packs | `800 Ã— 800 Ã— 800` (crate); `1200 Ã— 800 Ã— 144` (pallet) | Corner posts, slatted/solid planks, diagonal bracing; arched/flat-lid chest + iron straps | `B6` vessel_box | **Ready Now** (`extrude` + `profile_sweep` + `m.turns`) â€” Wave B |
| Metal Drum / Oil Barrel & Wooden Barrel | Workshop, Tools, Survival, Subway, Medieval, Farm | `Ã˜580 Ã— 880` (drum); `Ã˜600 Ã— 900` (wood) | Rolled chime ribs, bung caps; bilged stave profile + iron hoops | `B6` vessel_box | **Built** (`oil_drums` steel drums + stand; wooden stave barrel Ready Now) â€” Wave B |
| Fuel Jerrycan & Pressurized Gas Cylinder | Workshop, Tools, Survival, Sci-Fi | `340 Ã— 165 Ã— 470` (can); `Ã˜230 Ã— 1350` (cylinder) | Stamped X-rib steel can + triple handle + spout; domed tank + neck ring + valve | `B6` vessel_box | **Ready Now** (`extrude` + `lathe` + `tube`) â€” Wave B |
| First-Aid Box, Ammo Case & Toolbox | Med, Weapons, Tools, Survival | `320 Ã— 200 Ã— 120` to `480 Ã— 240 Ã— 220` | Clamshell hinged case, carry handle, clasps, embossed cross/stencil | `B6` vessel_box | **Partial** (`hose_box`, `gen-case` built; toolbox/ammo/med variants Ready Now) â€” Wave B |
| Cardboard Box, Paint Tin, Basket & Cement Sack | Tools, Workshop, Food, Medieval, Farm | `450 Ã— 350 Ã— 350` (box); `Ã˜170 Ã— 200` (tin); `500 Ã— 350 Ã— 140` (sack) | Flapped carton; bail-handle tin; woven tapered basket; slumped filled sack/sandbag | `B6`+`B16` | **Partial** (`grease_can` built; carton/tin Ready Now; slumped sack/sandbag **Needs Kernel** `K8`/`K6`) â€” Wave B/E |
| `[Logical]` Dumpster, Wheelie Bin & Caged IBC Tote | â€” | `1800 Ã— 1200 Ã— 1300` (dumpster); `1200 Ã— 1000 Ã— 1160` (IBC) | Tapered steel bin + twin hinged lids; poly tank inside tubular steel pallet cage | `B6`+`B7` | **Ready Now** (`extrude` + `tube_frame` + `m.turns`) â€” Wave B |

### G. Weapons, Attachments, Tools & Tactical Props

| Object / Archetype | Pack(s) | Dimensions (mm) | Description & Key Features | Base Family | Status (`gen3d`) |
|---|---|---|---|---|---|
| Modular Firearms (Pistol, SMG, Shotgun, AR, LMG, Sniper, Launcher) | Weapons, Survival Kit, Range | `35 Ã— 210 Ã— 140` to `75 Ã— 1150 Ã— 240` | Receiver with typed ports (`barrel_lug`, `muzzle`, `top_rail`, `magwell`, `stock_tang`, `grip`) | `B10` modular_weapon | **Ready Now** (`extrude` + `loft_frames` + typed `Port`s) â€” Wave C |
| Weapon Attachments (Scopes, Barrels, Stocks, Grips, Muzzles, Bipods, Lights) | Weapons, Survival Kit, Range | `40 Ã— 150 Ã— 55` (scope); `Ã˜35 Ã— 180` (suppressor) | Snap-on rail/thread modules: optics, suppressors, brakes, foregrips, laser pods | `B10` modular_weapon | **Ready Now** (`lathe` + `extrude` + `profile_sweep`) â€” Wave C |
| Ammunition (Magazines, Loose Rounds, Ammo Boxes) | Weapons, Range | `25 Ã— 70 Ã— 180` (mag); `Ã˜10 Ã— 55` (round) | Curved/box/drum mags, turned brass+copper cartridges, hinged steel ammo cans | `B10`+`B12`+`B6` | **Ready Now** (`profile_sweep` + `lathe` + `extrude`) â€” Wave C |
| Explosives (Grenades, Mines, Satchel) | Weapons | `Ã˜60 Ã— 115` (grenade); `Ã˜250 Ã— 90` (mine) | Segmented pineapple/smooth body + spoon/pin fuse; disc mine + pressure plate | `B12` small_prop | **Ready Now** (`lathe` + `extrude` + `loop_tube`) â€” Wave C |
| Medieval & Melee Weapons (Swords, Spears, Axes, Knives, Shields, Helmets) | Medieval Camp, Weapons, Survival Kit, Tools | `120 Ã— 950 Ã— 40` (sword); `Ã˜650 Ã— 60` (shield) | Profiled beveled blades, crossguards, pommels, shafts, bossed shields, domed helmets | `B11` hand_tool | **Ready Now** (`loft_frames` + `extrude` + `lathe`) â€” Wave C |
| Hand Tools (Hammer, Wrench, Screwdriver, Pliers, Saw, Axe, Shovel, Pick) | Tools, Workshop, Farm, Survival | `30 Ã— 320 Ã— 120` (hammer); `250 Ã— 1350 Ã— 90` (shovel) | Ergonomic shaft/handle + forged steel working head/jaw/blade/teeth | `B11` hand_tool | **Partial** (`tool_board` + `lever` built; standalone full-detail tools Ready Now) â€” Wave C |
| Power Tools (Drill, Grinder, Jigsaw, Chainsaw) | Tools, Workshop | `80 Ã— 230 Ã— 220` (drill); `240 Ã— 850 Ã— 260` (chainsaw) | Pistol-grip motor body, battery pack, chuck/guard/bar + chain loop | `B10`+`B11` | **Ready Now** (`extrude` + `chain_loop` + `loft_frames`) â€” Wave C |
| Shooting Range Targets, Baffles & Sandbag Walls | Range | `600 Ã— 100 Ã— 1650` (target); `2400 Ã— 500 Ã— 1100` (sandbags) | Human silhouette/bulls-eye board on stand; stacked slumped sandbags | `B13`+`B16` | **Partial** (silhouette targets Ready Now; sandbags **Needs Kernel** `K8`/`K6`) â€” Wave A3/E |
| Lantern, Flashlight, Compass, Rope Coil & Backpack | Tools, Survival Kit, Medieval | `Ã˜140 Ã— 280` (lantern); `340 Ã— 200 Ã— 500` (pack) | Caged/glass lantern, knurled torch tube, looped rope, pocketed fabric backpack | `B12`+`B16` | **Partial** (`caged_lamp`, `cone_extinguisher` built; rope/torch Ready Now; backpack needs `K8`) â€” Wave C/E |
| `[Logical]` Bow / Crossbow, Padlock & Chain | â€” | `60 Ã— 1500 Ã— 280` (bow) | Curved riser + limbs + bowstring; shackle padlock + linked chain | `B11`+`B5` | **Partial** (`chain_loop` built; bow/padlock Ready Now) â€” Wave C |

### H. Food, Drink & Medical Consumables

| Object / Archetype | Pack(s) | Dimensions (mm) | Description & Key Features | Base Family | Status (`gen3d`) |
|---|---|---|---|---|---|
| Tin Cans & Soda Cans (Closed / Open) | Food, Survival Kit | `Ã˜75 Ã— 110` (food); `Ã˜66 Ã— 122` (soda) | Ribbed/smooth turned cylinder, rolled rim, optional hinged peeled lid | `B12` small_prop | **Ready Now** (`lathe` + `extrude`) â€” Wave C |
| Bottles, Jars, Jugs, Flasks & Beakers | Food, Med, Sci-Fi | `Ã˜75 Ã— 240` (bottle); `Ã˜110 Ã— 180` (Erlenmeyer) | Lathe-turned glass/plastic profile, screw neck/cap, liquid fill level, handle | `B12` small_prop | **Ready Now** (`lathe` + `hollow_tube`) â€” Wave C |
| Milk Cartons, Food Boxes & MRE Pouches | Food, Survival Kit | `70 Ã— 70 Ã— 210` (carton); `160 Ã— 35 Ã— 240` (MRE) | Gable-top folded prism; beveled rectangular carton; pillowed heat-sealed pouch | `B6`+`B16` | **Ready Now** (carton/box via `loft_frames`; soft MRE pouch better with `K8`) â€” Wave C |
| Pill Bottles, Syringes, Ampoules, Bandages & Blood Bags | Med, Survival Kit | `Ã˜45 Ã— 90` (pills); `Ã˜20 Ã— 140` (syringe); `120 Ã— 25 Ã— 180` (bag) | Turned vials + ribbed cap; barrel + plunger + needle; rolled gauze; flat IV pouch + tube | `B12`+`B16` | **Ready Now** (`lathe` + `tube` + `loft_frames`) â€” Wave C |
| Cooking Pots, Pans, Campfire & Grill | Food, Medieval Camp, Survival | `Ã˜260 Ã— 160` (pot); `Ã˜1100 Ã— 450` (campfire) | Hollow turned pot/pan + riveted handles; stone ring + crossed logs + cooking tripod | `B12`+`B15`+`B7` | **Partial** (pot/pan/tripod Ready Now; irregular campfire stones need `K6`) â€” Wave C/E |
| Fresh Produce, Meat & Bread | Food, Farm, Halloween | `Ã˜80` (apple) to `Ã˜300 Ã— 260` (pumpkin) | Stylized faceted/displaced organic solids: fruits, veg, loaves, steaks, pumpkins | `B16` soft_form | **Needs Kernel** (`K6` `faceted_solid`) â€” Wave E |

### I. Nature, Crops, Terrain & Seasonal Props

| Object / Archetype | Pack(s) | Dimensions (mm) | Description & Key Features | Base Family | Status (`gen3d`) |
|---|---|---|---|---|---|
| Trees (Deciduous, Conifer, Dead, Alien) | Nature, Farm, Sci-Fi, Range, Halloween, Megapolis | `Ã˜3500â€“7000 Ã— 5000â€“14000` | Tapered branching trunk + faceted low-poly leaf canopy clusters or conifer cones | `B14` flora_plant | **Needs Kernel** (`K7` `branch_skeleton` + `K6` canopy blobs) â€” Wave E |
| Fallen Logs, Stumps & Timber Piles | Nature, Farm, Tools, Range | `Ã˜350 Ã— 2500` (log); `Ã˜600 Ã— 500` (stump) | Tapered/flared root-butt cylinders with jagged split ends and bark ridges | `B14` flora_plant | **Needs Kernel** (`K7` + `K6`) â€” Wave E |
| Bushes, Grass Clumps, Flowers & Mushrooms | Nature, Range, Farm, Sci-Fi | `Ã˜900 Ã— 700` (bush); `Ã˜400 Ã— 350` (grass) | Multi-blob faceted foliage; curved blade tufts; stemmed blooms & domed caps | `B14` flora_plant | **Needs Kernel** (`K6` / `K7`) â€” Wave E |
| Farm Crops & Hay Bales | Farm, Megapolis | `1000 Ã— 1000 Ã— 1800` (corn); `Ã˜1500 Ã— 1200` (round bale) | Rowed stalks/ears/leaves; rectangular bound or cylindrical hay bales on furrowed tile | `B14`+`B16` | **Partial** (hay bales Ready Now via `lathe`/`extrude`; leafy crops need `K7`) â€” Wave E |
| Rocks, Boulders, Cliffs & Debris Rubble | Nature, Subway, Megapolis, Farm | `Ã˜200` (stone) to `6000 Ã— 4000 Ã— 5000` (cliff) | Planar-clipped / faceted closed rock volumes; concrete rebar rubble chunks | `B15` rock_terrain | **Needs Kernel** (`K6` convex plane-clipped `faceted_solid`) â€” Wave E |
| Sci-Fi Mineral & Crystal Deposits | Sci-Fi | `1200 Ã— 1200 Ã— 1600` | Clustered hexagonal/faceted crystal prisms erupting from displaced rock base | `B15` rock_terrain | **Needs Kernel** (`K6` base; crystal spikes alone possible via `extrude`/`loft`) â€” Wave E |
| Terrain Tiles, Water Planes & Clouds | Nature, Farm, Megapolis | `8000 Ã— 8000 Ã— 500` (tile); `4000 Ã— 2500 Ã— 1200` (cloud) | Edge-matching heightfield tiles (flat/slope/furrowed/shore); faceted water; clouds | `B15` rock_terrain | **Needs Kernel** (`K6` / heightfield tile helper) â€” Wave E |
| Gravestones, Jack-o'-Lanterns & Seasonal Props | Halloween | `600 Ã— 120 Ã— 1100` (stone); `Ã˜320 Ã— 280` (pumpkin) | Arched/cross extruded stone slabs with relief chips; ribbed carved pumpkin | `B13`+`B16` | **Partial** (gravestones Ready Now via `arch2`+`relief`; carved pumpkin needs `K6`) â€” Wave E |
| `[Logical]` Desert / Tropical / Snow Biome Flora & Caves | â€” | `Ã˜1200 Ã— 4000` (cactus/palm) | Saguaro/palm trunks + fronds, snowdrifts/icicles, modular rock cave arch/tunnel tiles | `B14`+`B15` | **Needs Kernel** (`K6` + `K7`) â€” Wave E |

---

## 3. Recognition, Function, Stylization, Customizations & Material Zones (`B1`â€“`B16`)

*Guidance from Gemini Carbon & GPT-6.3 Astra: treat `B1`â€“`B16` as catalog categories and private `scripts/_*.rhai` construction libraries â€” never giant mega-generators.*

| Family | Visual Signature (Recognizability) | Mechanical / Spatial Truth | Realistic â†’ Styled â†’ Cartoony | 1â€“3 Customizations | Material Zones |
|---|---|---|---|---|---|
| **B1. `arch_bay`** | Plinth/dado, main field, cornice/header, deep reveals (â‰¥100 mm), cladding direction | Exact snap-grid edge ports (`4000 Ã— 3600 Ã— 250 mm`), recessed opening frames, flat `Site`s | Real: crisp 2â€“5 mm joints Â· Styled: 1.4Ã— reveal, 1.5Ã— trim Â· Cartoony: 1â€“3Â° taper, 2Ã— quoins | Breach/damage state Â· Cladding relief Â· Trim profile | `wall_field`, `plinth_dado`, `trim_cornice`, `inner_core`, `tactile_accent` |
| **B2. `roof_vault`** | Ridge cap, overhanging eaves/soffits, parapet shadow line, arch ribs | Water pitch â‰¥15Â° or scupper, spans `B1` top ports, internal clearance | Real: thin flashing Â· Styled: 1.6Ã— eaves/ribs Â· Cartoony: flared eaves, +10Â° pitch | Roof shape Â· Dormer/skylight insert Â· Rib/bracing density | `roof_surface`, `fascia_coping`, `structural_ribs`, `glazing_skylight`, `gutter_metal` |
| **B3. `opening`** | Recessed shadow box, hardware focal point (handle/wheel at 950â€“1050 mm), mullions | Verified `turns`/`slides` clearance, jamb reveal fit, sloped sill | Real: 45 mm leaf, 20 mm muntin Â· Styled: 1.5Ã— frame/hardware Â· Cartoony: 2Ã— frame, chunky lock | Motion/open state Â· Fortification (bars/planks) Â· Glazing/lite | `frame_jamb`, `leaf_panel`, `hardware_metal`, `glass_pane`, `barricade_addon` |
| **B4. `stair_ladder`** | Sawtooth steps, diagonal handrail, parallel climbable rungs | 175 mm rise / 270 mm run, headroom â‰¥2100 mm, rail 950â€“1050 mm | Real: slim stringers Â· Styled: chunky treads/balusters Â· Cartoony: fewer steeper steps | Layout (straight/L/U/spiral/fire escape) Â· Railing/cage Â· Tread type | `stringer_frame`, `tread_deck`, `handrail_guard`, `bracket_hardware` |
| **B5. `path_segment`** | Parallel rails+sleepers, crowned road+curb+stripe, repeating fence bays | Matching end `Port`s (gauge/lane/DN), grounded posts/clamps | Real: fine markings Â· Styled: 1.4Ã— curbs/stripes Â· Cartoony: rounded curbs, exaggerated sag | Junction topology (straight/curve/T/X) Â· Edge dress Â· Wear/break | `primary_deck_run`, `curb_support`, `rail_metal`, `marking_accent`, `fastener_clamp` |
| **B6. `vessel_box`** | Corrugations, X-braces, hoops, stamped X-rib, clasps | Hollow interior when open, stackable `Site`s, grip handles (110 mm) | Real: thin sheet Â· Styled: 1.5Ã— ribs/clasps Â· Cartoony: belly bulge, tapered box | Access/fill state Â· Reinforcement style Â· Dent/age preset | `shell_body`, `ribs_bands_frame`, `hardware_clasp`, `stencil_label`, `interior_lining` |
| **B7. `frame_furniture`** | Support skeleton separated from top/cushion; human height cues (450/750/900 mm) | Feet touch `z=0`, knee clearance, host `Site`s for props | Real: slim tubes Â· Styled: 1.3Ã— thicker legs Â· Cartoony: flared legs, puffy pads | Base/mobility (pads/casters) Â· Storage add-ons Â· Upholstery | `frame_structure`, `surface_top`, `soft_pad_upholstery`, `hardware_caster`, `accent_trim` |
| **B8. `machine_unit`** | Cooling fins/louvers/fan, angled screen/dials/E-stop, exhaust/pipe I/O | Composes `kit` panels on `Slot`s + typed pipe/cable `Port`s | Real: dense louvers Â· Styled: 5â€“8 chunky slats, 1.6Ã— knobs Â· Cartoony: oversized dials/stacks | Interface deck Â· Enclosure mount Â· Active/emissive state | `housing_painted`, `bare_metal_mech`, `faceplate_dark`, `rubber_mount`, `glass_screen`, `emissive_indicator` |
| **B9. `vehicle_chassis`** | Hood:greenhouse:rear ratio, wheel arches, front grille+headlights | Separate wheels at axle `Port`s, ground clearance, armor/rack `Site`s | Real: smooth curves Â· Styled: crisp faceted planes, 1.1Ã— wheels Â· Cartoony: 0.85Ã— wheelbase, 1.3Ã— tires | Body class/rear module Â· Survival upfit (grilles/ram) Â· Damage/open doors | `body_paint`, `chassis_undercarriage`, `tire_rubber`, `wheel_rim_chrome`, `window_glass`, `headlight_taillight_glow`, `addon_armor` |
| **B10. `modular_weapon`** | Side profile: receiver, trigger guard, 15â€“22Â° grip, barrel, mag, stock | Typed `Port`s (`barrel_lug`, `muzzle`, `top_rail`, `magwell`, `stock_tang`) | Real: true bores Â· Styled: 1.25Ã— thicker rails/barrel Â· Cartoony: oversized muzzle/scope | Platform/action Â· Attachment loadout Â· Furniture material | `receiver_metal`, `furniture_polymer_wood`, `barrel_dark_steel`, `grip_rubber`, `optic_glass`, `brass_accent_ammo` |
| **B11. `hand_tool`** | Handle-to-head ratio, working business end vs. ergonomic grip | Grip `Ã˜28â€“38 mm`, clear hold `Port`, helmet interior clears head | Real: 3â€“6 mm blades Â· Styled: 1.5â€“2Ã— thicker spines Â· Cartoony: 1.5Ã— head/guard | Head/blade archetype Â· Grip/guard style Â· Battle/wear state | `forged_head_blade`, `handle_wood_grip`, `ferrule_guard_metal`, `wrap_leather_tape` |
| **B12. `small_prop`** | Pure 2D lathe silhouette (shoulder+neck+cap, flange, pineapple ring) | Flat `z=0` base, hollow glass interior, separate cap/liquid | Real: exact glass wall Â· Styled: 10â€“14 sides, +15% pickup scale Â· Cartoony: bulbous curves | Open/fill state Â· Silhouette family Â· Label band zone | `vessel_primary`, `cap_rim_metal`, `label_print`, `liquid_inner`, `emissive_glow` |
| **B13. `sign_fixture`** | Geometric outline (octagon, diamond, arched stone, 3-hood light) | Clearance 2100â€“4500 mm, rear mounting brackets, glare hoods | Real: 2â€“4 mm plate Â· Styled: 15â€“25 mm beveled rim Â· Cartoony: crooked post, bold rim | Mount type Â· Face content (symbol/text/light) Â· Condition | `post_frame_metal`, `board_face`, `border_text_accent`, `lens_emissive`, `base_concrete` |
| **B14. `flora_plant`** | Root flare â†’ tapered trunk â†’ distinct crown silhouette | Embeddable root skirt, walkable 2200 mm clearance, closed blobs | Real: multi-order branches Â· Styled: 3â€“9 faceted canopy lobes Â· Cartoony: puffy tiers | Species archetype Â· Lifecycle (mature/stump/log) Â· Density/lean | `bark_trunk`, `heartwood_cut`, `foliage_canopy`, `foliage_highlight` |
| **B15. `rock_terrain`** | Fracture planes, strata, hex crystals, flat-bottom clouds | Watertight embeddable base, exact edge-match tile seams | Real: strata noise Â· Styled: sharp Voronoi facets Â· Cartoony: chunky beveled blocks | Fracture grammar Â· Scale/aspect Â· Moss/snow/ore dressing | `rock_primary`, `rock_strata_dark`, `top_moss_snow`, `crystal_emissive_ore` |
| **B16. `soft_form`** | Catenary sag, pinched corners, rope ties, slumped flat bottom | Anchored to poles/floor, thickened shell (3â€“15 mm), stackable | Real: fine folds Â· Styled: 3â€“5 broad creases Â· Cartoony: plump inflated + deep cuts | Tension/fullness Â· Binding/patch Â· Organic preset | `fabric_skin_primary`, `trim_stitch_binding`, `rope_strap`, `interior_cut_flesh` |

---

## 4. Recommended Remake Waves

| Wave | New Rust Kernels | Subject Brief(s) to Run | Packs Unlocked Most |
|---|---|---|---|
| **Wave A1 â€” Roofs & Rooftop Gear** | **0** | Parapet flat roof, gabled/shed corrugated roof, skylight/hatch, rooftop AC unit, wooden rooftop water tank, eaves gutter (`4000 mm` bay snap) | Workshop, NYC, Construction, Houses |
| **Wave A2 â€” Stairs, Fire Escapes & Ladders** | **0** | Straight/L industrial steel stair, NYC fire escape landing + drop ladder, caged wall ladder | NYC, Workshop, Subway, Military Range |
| **Wave A3 â€” Streets, Transit & Perimeter** | **0** | Road straight/curve/T/X with curb & sidewalk, railway/subway track, chain-link/iron fence + Jersey barrier, street lamp + traffic signal, pillar hydrant + manhole, blank post/wall signs | Megapolis, NYC, Subway, Houses, Range |
| **Wave B â€” Cargo, Containers & Furniture/Medical** | **0** | 20ft/40ft shipping container (open/closed doors), wooden crate + Euro pallet + chest, jerrycan + gas cylinder + dumpster + IBC tote, rolling tool cart, table/chair/desk, hospital bed + wheelchair + IV stand, scaffolding | Workshop, Tools, Survival, Medical, Megapolis, Range |
| **Wave C â€” Modular Weapons, Hand Tools & Consumables** | **0** | Typed-port modular firearm receiver + scopes/suppressors/mags/stocks/grips, hand & power tools (hammer/wrench/axe/saw/drill/chainsaw/sword/shield), cans/bottles/flasks/syringes/grenades | Mega Weapons Kit, Survival Tools, Survival Food (non-produce), Medical, Medieval melee |
| **Wave D â€” Low-Poly Vehicles & Sci-Fi Sandbox** | **0** | Sedan/pickup/van/semi-tanker/subway car/forklift/cart + bolt-on armor grilles & plow rams; modular conveyors, angled sci-fi consoles, server racks, cryo pods | Survival Vehicles, Megapolis, Subway, Sci-Fi Sandbox |
| **Wave E â€” Nature, Geology, Soft Forms & 3D Text** | **3â€“4 small kernels** (`K6`, `K7`, `K8`, optional `K9`) | Plane-clipped boulders/cliffs/crystals/terrain tiles/clouds, branching trees/stumps/crops, catenary tents/tarps/sandbags/sacks, produce/pumpkins, extruded 3D text signs | Nature Pack, Farm, Medieval tents, Food produce, Halloween, Sci-Fi crystals |
