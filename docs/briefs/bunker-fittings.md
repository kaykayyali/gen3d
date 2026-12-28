---
purpose: The brief of the bunker's fittings and furniture: 19 generators built for an industrial facility's hall and crew wing beside the machine works
owner: kaykayyali
issue: "#9"
last-reviewed: 2026-12-25
---

# Brief: bunker fittings (hall and crew wing; 19 generators)

Written after the build, like `old-works.md`: eleven of these came with the Plant room and were never put to Kay
(`docs/decisions/D-9-one-brief-per-thing-kay-looked-at.md`), eight took the place of the room program's stand-ins.

Real ones, for the four that set the look:
- Door: a [riveted casemate door, Marckolsheim](https://commons.wikimedia.org/wiki/File:Marckolsheim-Casemate_35-3-Porte_blind%C3%A9e.jpg), Maginot Line.
- Pump: a [Tangyes motor-driven centrifugal pump, about 1910](https://commons.wikimedia.org/wiki/File:Lantern_Slide_-_Tangyes_Ltd,_C_Type_7-inch_Electric_Centrifugal_Pump,_circa_1910.jpg).
- Shelf: a [hardware store's storeroom, 1942](https://www.loc.gov/pictures/item/2017840152/).
- Bench: a [workshop bench with vise, drawers and tool wall](https://commons.wikimedia.org/wiki/File:2021-08-19_DDR-Museum_Thale_132.jpg).

The other fifteen are from general knowledge of works fittings of 1910 to 1945; no pictures of real ones are linked.

## Why build it

The rooms round the machines need what people use there: doors, light, water, storage, fire gear. They are seen from
1 to 3 m in first person. gen3d had one plain box for most of them.

## What the real thing is for

Storage (lockers, shelf, drums), work (bench, tool board, grease can, rag), water and heat (pump, tank, radiator), fire
(hydrant, hose box, extinguisher), and the building itself (door, lamp, duct cover, frames, tags). A good one is plain,
heavy, and can be opened, read or grabbed.

## How it is made and held

Plate and angle iron riveted or bolted; cast iron for valves, pump, lamp and vise; sheet steel for lockers, drums and
cans; timber for shelf and bench. Wall things hang on lugs or brackets, floor things stand on feet, legs or a plinth.

## What moves, carries and connects

The casemate door's leaf turns on its hinges, 0 to 105 degrees. Pump, tank and radiator end in ports, so the
router can pipe them. The lamp hangs from its conduit, the tag from its pipe. The rest stands still.

## What touches it

Hands on the door's handle, dogs and lock, the locker hasps, the wheels, the drawer pulls and the vise. Boots at the
lockers' plinth and on the duct cover. Oil at the drums, the grease can and the rag.

## What varies

The size of each (its `box`, `size` or length), paint by name, and by seed the lockers' missing padlocks, the drums'
paints and the shelf's load. `crates/gen3d/tests/sweep.rs` holds the ranges.

## How the program does it

Each is a script in `scripts/` that shares its paints and small parts through `_works.rhai`. The bake
(`review/studio.sh --bake`) adds the wear, and `sheet.png` of each shows its six sides. The program cannot draw cloth
folds or dents: the rag is a thin crumpled slab, and the drums are undented.

## What it covers

### casemate_door
A riveted plate door on strap hinges with latch dogs, a lock box and an angle frame, for a concrete wall. Shown in its `sheet.png`.

### locker_row
Tall steel changing-room lockers under one top, with louvres, hasps, padlocks and brass numbers. Shown in its `sheet.png`.

### pump_set
A centrifugal pump of about 1910 with its motor, coupling and pedestal bearing on one baseplate. Shown in its `sheet.png`.

### riveted_tank
A standing riveted water tank on legs, with a manhole, sight glass and nozzles. Shown in its `sheet.png`.

### caged_lamp
A cast well-glass ceiling lamp in a wire guard, hung from a conduit run. Shown in its `sheet.png`.

### work_bench
A fitter's timber bench with two drawers, a low shelf and a cast vise; it carries the tool board. Shown in its `sheet.png`.

### tool_board
The wall board with spanners, hammer, oil can and rag on pegs. Shown in its `sheet.png`.

### store_shelf
Open timber storeroom shelving loaded with boxes, tins and folded linen. Shown in its `sheet.png`.

### oil_drums
Two steel oil drums standing on an angle-iron stand. Shown in its `sheet.png`.

### grease_can
A small galvanised grease can with a lid, spout and label. Shown in its `sheet.png`.

### rag
A crumpled wiping cloth, lying or hanging. Shown in its `sheet.png`.

### column_radiator
A cast-iron column radiator with a valve and an air cock. Shown in its `sheet.png`.

### hydrant
A wall hydrant: valve, handwheel and hose coupling with its cap. Shown in its `sheet.png`.

### hose_box
A wall cabinet for the fire hose, with a round glass in its door. Shown in its `sheet.png`.

### cone_extinguisher
A cone-shaped soda-acid fire extinguisher on its bracket, under a notice plate. Shown in its `sheet.png`.

### valve_tag
A small enamel plate on a wire, hung from a pipe to name its valve. Shown in its `sheet.png`.

### floor_duct_cover
A run of steel plates over a cable duct in the floor. Shown in its `sheet.png`.

### niche_frame
A steel angle frame round a niche in a wall. Shown in its `sheet.png`.

### lane_frame
A portal of steel channel across a narrow passage: two legs and a beam. Shown in its `sheet.png`.

## Kay's answer

> "Yes, all 19" (2026-12-25, with the baked sheet bunker-fittings.jpg)

For: casemate_door, locker_row, work_bench, tool_board, store_shelf, pump_set, riveted_tank, column_radiator, oil_drums, caged_lamp, hydrant, hose_box, cone_extinguisher, grease_can, rag, valve_tag, floor_duct_cover, niche_frame, lane_frame.

The question was "Do they go into gen3d's main?", over one numbered sheet with a baked picture of each; the quote is
the answer he picked from three.
