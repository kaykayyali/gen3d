---
purpose: The one brief of the old-works family (NAGER), written after its first build; what Kay said and what was never put to him
owner: kaykayyali
issue: "#4"
last-reviewed: 2026-12-23
---

# Brief: the old machine works (one family, 31 generators)

Written after the first build, not before it: the order of `docs/briefs/README.md` was not kept, because the task came
as "build the Plant room tonight". No photo or maker's drawing is linked yet; the answers below are from general
knowledge of slow oil engines, plunger pumps and slate boards of 1900 to 1940. Before these go back to gen3d proper,
each generator owes its own file with linked pictures.

## Why build it

The NAGER crew wing's Plant room (painting `wing-concept/plant-s2.jpg`), seen from 1 to 3 m in first person. gen3d had
a pump, a tank and a cabinet of today, no engine, no fan, no switchboard, nothing of the 1930s.

## What the real thing is for

A generating set makes the bunker's power; the borehole pump lifts its water; the fan pulls the foul air out; the board
switches the circuits. A good one can be oiled, opened and mended by hand: doors, oil cups, glands and handwheels are
where a hand reaches them.

## How it is made and held

Cast iron bolted to cast iron on studs with hex nuts; machines on a cast bed, the bed on coil springs, the springs on
a concrete block; pipes flanged and bolted; a slate panel in an angle frame on wall stays. Counts are fields.

## What moves, carries and connects

Crankshaft, flywheel, coupling and dynamo armature turn on one line; push rods and rockers; the governor's balls; the
pump's crank, rod and plunger; the belt; valve wheels; switch blades (field `open`). Every pipe, duct and cable ends in
a port or in a wall sleeve.

## What touches it

Hands on handwheels, switch grips, door handles, the crank of the winch, oil cups. Oil under bearings, in the drip
tray. Heat on the exhaust. Nothing of this is drawn yet: paint and wear are Quality's (BUILD.md).

## What varies

Cylinders 2 or 3, flywheel radius, sizes of every part (see `review/sweep.py` for the ranges), paints by name.
What never varies: the order on the shaft, the working side at -y, flow from in to out.

## How the program does it

| Tool (generator) | Makes | Used by |
|---|---|---|
| foundation_block | concrete block with pits | engine set, pump, fan |
| spring_mount, bed_frame | coil spring mount; cast bed on mounts | engine set |
| crankcase | engine block: foot, inspection doors, main bearings | engine set |
| engine_cylinder | jacket, head, studs, injector, valve gear | engine set |
| camshaft_housing | cam box with fuel pump and plungers | engine set |
| flyball_governor, lubricator | governor; sight-feed lubricator | engine set |
| flywheel, pedestal_bearing, shaft_coupling | running gear | engine set |
| dynamo | dynamo or motor with terminal box | engine set, pump |
| silencer, day_tank | exhaust pot; fuel tank on a column | engine set |
| drip_tray, valve_chest, air_vessel, plunger_drive | pump parts | pump |
| fan_ring | axial fan in a cast ring with guard and motor | fan |
| riveted_tank | riveted vessel on legs with nozzles | cooling tank |
| knife_switch, panel_meter, cartridge_fuse | board parts | switchboard |
| hand_winch | crab winch | (free; Kay named it) |
| gate_valve | flanged valve with handwheel | service_run |
| service_run | pipe, duct, tray or conduit along a given line | works_room |
| oil_engine_set, borehole_pump, extract_fan, slate_switchboard | the machines: assemblies of the above | works_room |
| works_room | machines and runs from a plan | plan/plant.py |
| works_catalogue | every part in rows: the sheet to look at | review |

Cannot do: no wear, no dirt, no decals, no texture of its own (flat paints); small boxes cost 112 triangles each because
the engine rings their ends for the texture layout, so `_works.rhai` has `sq` for square bars.
Pictures: `out/parts/look/cat-row*.png` (parts), `out/look-plant/plant-*.png` (room).

## Kay's answer

> "I want gen3d to be able to build these components please" (2026-12-22, with the painting plant-s2)

> "make sure to break down the shapes into function parts, and reusable generator tools. like engine blocks, winch,
> cam shaft housing, etc. you can decide." (2026-12-23)

The other points of this brief have not been put to Kay.
