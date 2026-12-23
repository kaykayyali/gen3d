---
purpose: Design notes of the PC session for the prototype systems layer of a room (pipes and cables between ports); not a brief answered by Kay in the form of docs/briefs
owner: kaykayyali
issue: "#9"
last-reviewed: 2026-12-23
---

# The systems layer of a room (PROTOTYPE brief, iteration 1)

After `fill`, `connect.rs` reads the ports of the filled boxes and joins them, so that the room reads as a working plant.
Rust plans (what joins what, where every run goes, that nothing is hit) and checks; Rhai (`room_joints.rhai`, `_conn.rhai`)
draws every pipe, joint, support and cable from the plan, so a look changes without a rebuild.

## How a plant room is piped (the rules built in)
- **Lines from the ports.** A machine with `in`, `out` and `power` is a pump; one with `in`/`top`, `out`, `drain` is a vessel.
  `supply`: through a wall on a header to every pump `in`. `discharge`: every pump `out` on a header to every vessel `in`
  (no pump: it comes through a wall; no vessel: it leaves through one). `outlet`: every vessel `out` to a header that
  leaves through a wall. `drain`: each one down to its own floor gully.
- **Headers run in lanes** round the walls, parallel, 300 mm apart (two blind flanges of the biggest header side by side), bottoms of pipe level on shared wall arms
  (cantilever strut, back plate, four anchors, a U-bolt a pipe) at 1.8 m spans or less, 2.14 m or more above the floor.
  A header is one size above its branches. It leaves through the wall it runs into (sleeve and escutcheon), never
  across another header; its dead end is a blind flange.
- **Branches** leave a header downwards (saddle weld), travel below the headers (so every crossing is a change of
  level), and come to the machine with a mating flange, gasket and bolts on the machine's own half. Corners are
  long-radius elbows with a bead each end; an offset too short for two elbows is a pair of 45s or less. A port smaller
  than the line gets a reducer. One gate valve a branch, on the riser at 0.9 to 1.7 m when the riser passes there.
- **Never through** a machine's box, a door and its swing, another machine's clear space below 2 m, a wall or another
  run. The first leg out of a port may cross its own machine's box (the port is inside it), and a riser may stand in
  the first 400 mm of its own machine's clear space.
- **Electrics above water.** A ladder tray high on the wall (above the headers), a lane a cable, as wide as the
  cables need. From a cabinet's `cable` port each cable goes to the wall, up it in cleats and over the tray's back
  rail into its lane; at each machine it leaves over the rail, down the wall in conduit to a junction box (four lugs,
  screws), and a slack cable goes to `power`. A machine away from the walls gets a conduit across at tray height and a
  drop. No cabinet, or a cabinet that feeds nothing: the tray leaves through a wall.
- **A cable is laid only where it is free**: each path is tried against boxes, pipes, supports and the cables already
  laid, at a few places along the wall; one that finds no free path is not drawn and the report says what was in the way.
- **The first bend of a branch is outside its own machine's box**: only the straight piece on the port's axis may be
  inside.
- **Room at a machine's ends** (`beside` in topics.json, kept by the block-out): a pump's suction and a vessel's side
  nozzles point along the wall; without 450 to 500 mm of free wall there no riser can stand. The riser stands where its
  bend is clear of the machine's own box, and further out by a pipe's width at a time when nozzles are one above the other.
- **A port keeps the space in front of it** until its own pipe is laid (one that points up: the air above it as far as
  the headers). **A branch crosses under another header; it does not run along under it** for more than 1.5 m.
- **A safety valve** (`relief`) blows off through its own pipe to a floor gully, with no valve in it. The fall of a
  drain or a relief pipe stands outside its machine's box.
- **A conduit across from the tray never comes down through the tray**: one that would is given up with the reason.
- **Nothing left open**: a flange port nobody joins gets a blind flange and a line in the report saying why and what
  change would let it be joined.

## Open points
- **`beside` thins the rooms.** The free wall at a pump's and a vessel's ends costs wall: over the sweep's 80 rooms, 20
  have fewer machines than the topic's least (3 without it) and a room has 1 to 5 machines instead of 3 to 7. The room's
  note says so each time. Not solved. Likely ways out, in this order: tell the generator which of its ends has free wall
  and let it turn its nozzle that way, so that one end needs the space and not both; let two machines share one gap when
  their nozzles do not face each other; put the second machine of a pair on the opposite wall. Each needs the block-out
  to know a machine's nozzle side before it is made, which it does not today.

## Order of work
ports -> lines and lanes -> branches (nearest first, each an obstacle for the next) -> header extents and exits ->
drains -> blinds -> arms, hangers, tags -> tray, boxes, cables -> audit (every capsule against boxes, doors, walls and
the other runs; anything that fails is taken out and reported).

## Checks
`cargo test --release -p gen3d sweep` makes 40 seeds of two rooms (80 rooms, about 10 s) and fails on any hit of the
audit, on fewer than nine ports in ten joined, on a port left open without a reason and a fix, and on a layer over
250 000 triangles. The report of a room has `systems.look`: one place of each kind of fitting, for close pictures.
A hex head or nut is a six-sided rod (20 triangles); `rod`, `lathe`, `tube` and `loop_tube` take a number of sides.

## Options
`GEN3D_OPEN=s,w` leaves those walls out of the picture (the two nearest the camera); `GEN3D_SYSTEMS=0` leaves the layer out.
