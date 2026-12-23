---
purpose: The brief of the old machine works (the Plant room Kay looked at): its 31 generators, Kay's two sentences, and what was never put to him
owner: kaykayyali
issue: "#9"
last-reviewed: 2026-12-23
---

# Brief: the old machine works (the Plant room; 31 generators)

Written after the first build, not before it: the order of `docs/briefs/README.md` was not kept, because the task came
as "build the Plant room tonight". The answers below are from general knowledge of slow oil engines, plunger pumps and
slate boards of 1900 to 1940, not from the linked machines: the links were found afterwards (search of 2026-12-23,
the pages not yet read through), so step 1 of the README is only half paid.

Real ones, for the four machines:
- Engine set: Ruston & Hornsby oil engines and generator sets, [Grace's Guide](https://www.gracesguide.co.uk/Ruston_and_Hornsby); a [Ruston & Hornsby stationary engine at Museum Wales](https://museum.wales/collections/online/object/03cc2232-4f06-332d-9f32-1d5af20ae2db).
- Pump: a [belt-driven piston water pump at Ingenium](https://collections.ingeniumcanada.org/item/1980.0358.001); [the action of the air vessel](https://www.middlewich-heritage.org.uk/wp-content/uploads/2020/11/Action-of-the-Air-Vessel.pdf).
- Fan: an [axial fan in a cast iron ring, 1920 to 1930, Deutsches Bergbau-Museum](https://westfalen.museum-digital.de/pdf/object/14041.pdf?lang=en); a [belt-driven Walker fan at Museum Wales](https://museum.wales/collections/online/object/0cc6c026-8b90-380e-9a75-d2ca94831be6).
- Switchboard: a [slate switchboard with knife switches and meters, about 1930, Science Museum Group](https://collection.sciencemuseumgroup.org.uk/objects/co8566964/switchboard); a [Westinghouse knife switch on slate, The Henry Ford](https://www.thehenryford.org/collections/explore/artifact/156879).

Not in this brief: riveted_tank, column_radiator, hydrant, hose_box, tool_board, grease_can, rag, valve_tag,
floor_duct_cover, niche_frame, lane_frame. They were built beside it and Kay has not been asked about them
(`docs/decisions/D-9-one-brief-per-thing-kay-looked-at.md`).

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

Cylinders 2 or 3, flywheel radius, sizes of every part (see `crates/gen3d/tests/sweep.rs` for the ranges), paints by name.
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

## What it covers

The pictures named are the baked review sheets (`review/studio.sh --bake`) of the machine or of the catalogue; none is
baked yet (2026-12-23), the grey renders of the build are outside the repository.

### oil_engine_set

The generating set: a slow vertical oil engine of two or three cylinders, flywheel and dynamo on one shaft, on a bed, springs and a concrete block. In Kay's picture, left of the middle. Picture: `oil_engine_set/sheet.png`.

### borehole_pump

The plunger pump on its drip tray with motor, belt, valve chest and air vessel. In Kay's picture, at the right wall. Picture: `borehole_pump/sheet.png`.

### extract_fan

The extract fan in its ring on a plinth, belt-driven, with the duct's first collar. In Kay's picture, at the back wall. Picture: `extract_fan/sheet.png`.

### slate_switchboard

The slate board in an angle frame on wall stays, with meters, knife switches and fuses. In Kay's picture, on the wall beside the engine. Picture: `slate_switchboard/sheet.png`.

### gate_valve

A flanged gate valve with handwheel and rising stem. In Kay's picture on the pipes. Picture: `works_catalogue/close_gate_valve.png`.

### service_run

One pipe, duct, cable tray or conduit through its points, with flanges, bends, lagging and brackets. In Kay's picture: the pipes, the fan's duct and the exhaust flue. Picture: `works_room/sheet.png`.

### works_room

Makes nothing new: the machines and runs of a plan put together as one room, the way the picture shows them. Picture: `works_room/sheet.png` (the whole).

### works_catalogue

Makes nothing new: every part of this brief stood in rows, the sheet a reviewer looks at. Picture: `works_catalogue/sheet.png` (the whole).

### foundation_block

The concrete block with pits under a machine; part of engine set, pump and fan. Picture: `works_catalogue/close_foundation_block.png`.

### spring_mount

A coil-spring mount between bed and block; part of the engine set. Picture: `works_catalogue/close_spring_mount.png`.

### bed_frame

The cast bed of two rails with machined pads; part of the engine set. Picture: `works_catalogue/close_bed_frame.png`.

### crankcase

The engine block Kay named: foot, inspection doors, main bearing caps; part of the engine set. Picture: `works_catalogue/close_crankcase.png`.

### engine_cylinder

One cylinder: water jacket, head on studs, injector, rockers and push rods; part of the engine set. Picture: `works_catalogue/close_engine_cylinder.png`.

### camshaft_housing

The camshaft housing Kay named: the cam box along the block with fuel pump plungers; part of the engine set. Picture: `works_catalogue/close_camshaft_housing.png`.

### flyball_governor

The governor with two balls on arms above its spindle; part of the engine set. Picture: `works_catalogue/close_flyball_governor.png`.

### lubricator

A sight-feed lubricator: brass box with glasses and feed pipes; part of the engine set. Picture: `works_catalogue/close_lubricator.png`.

### flywheel

The spoked cast flywheel with a split hub; part of the engine set. Picture: `works_catalogue/close_flywheel.png`.

### pedestal_bearing

The outboard bearing on its pedestal with cap and oil cup; part of the engine set. Picture: `works_catalogue/close_pedestal_bearing.png`.

### shaft_coupling

Two bolted flange halves between engine and dynamo; part of the engine set. Picture: `works_catalogue/close_shaft_coupling.png`.

### dynamo

The dynamo (also the pump's and fan's motor): barrel with end bells, feet, terminal box; in Kay's picture the red machine on the engine's shaft. Picture: `works_catalogue/close_dynamo.png`.

### silencer

The exhaust pot between engine and flue; in Kay's picture; part of the engine set. Picture: `works_catalogue/close_silencer.png`.

### day_tank

The small fuel tank on a column with sight glass and cock; part of the engine set. Picture: `works_catalogue/close_day_tank.png`.

### drip_tray

The rimmed sheet tray under a machine that drips; in Kay's picture under the pump. Picture: `works_catalogue/close_drip_tray.png`.

### valve_chest

The pump's valve box with bolted covers; part of the pump. Picture: `works_catalogue/close_valve_chest.png`.

### air_vessel

The domed vessel on the pump's delivery that smooths the strokes, with a gauge; part of the pump. Picture: `works_catalogue/close_air_vessel.png`.

### plunger_drive

Crank, rod, crosshead and plunger in an A-frame with the belt pulley; part of the pump. Picture: `works_catalogue/close_plunger_drive.png`.

### fan_ring

The fan's ring with blades on a hub and a wire guard; part of the fan. Picture: `works_catalogue/close_fan_ring.png`.

### knife_switch

One knife switch on its base, open or shut; part of the switchboard. Picture: `works_catalogue/close_knife_switch.png`.

### panel_meter

A round panel meter with bezel and dial; part of the switchboard. Picture: `works_catalogue/close_panel_meter.png`.

### cartridge_fuse

A cartridge fuse in its clips; part of the switchboard. Picture: `works_catalogue/close_cartridge_fuse.png`.

### hand_winch

The winch Kay named: a crab winch with drum, gears, pawl and crank. Picture: `works_catalogue/close_hand_winch.png`.

## Kay's answer

> "I want gen3d to be able to build these components please" (2026-12-22, with the painting plant-s2)

For: oil_engine_set, borehole_pump, extract_fan, slate_switchboard, gate_valve, service_run, works_room, works_catalogue.

> "make sure to break down the shapes into function parts, and reusable generator tools. like engine blocks, winch,
> cam shaft housing, etc. you can decide." (2026-12-23)

For: foundation_block, spring_mount, bed_frame, crankcase, engine_cylinder, camshaft_housing, flyball_governor, lubricator, flywheel, pedestal_bearing, shaft_coupling, dynamo, silencer, day_tank, drip_tray, valve_chest, air_vessel, plunger_drive, fan_ring, knife_switch, panel_meter, cartridge_fuse, hand_winch.

These two sentences say what to build and how to split it. They are not a read of the seven answers above: those have
not been put to Kay.
