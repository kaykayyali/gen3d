---
purpose: Kay's decision of 2026-12-17 to build slots, fastened joins and a mesh boolean core into the gen3d engine
owner: kaykayyali
issue: "#13"
last-reviewed: 2026-12-17
id: D-13
date: 2026-12-17
status: active
decided-by: https://git.damascusfront.net/kaykayyali/harness3d/issues/11
---

## Decision

1. The engine gets slots as designed in `engine/SLOTS.md` (branch `agent/whiteboi/1-dsh`): named snap points in levels and a
   row/column matrix on every face, checked against the owning item's bounds, a child sized to its slot, ports, a cable
   router, fastened joins (screws, rivets, bolts and nuts), surface detail, struts that snap or bend to their target, and
   lamps as a head on a mount. Build order as in that doc, slot addresses first.
2. Top and bottom faces read row 1 at the back edge (top) and at the front edge (bottom).
3. Holes and recesses are built on a mesh boolean core now, not deferred.
4. Levels tile the face: level L is (2L-1) x (2L-1) cells, so 1, 3, 5, 7 cells per side; an address is read with its level.

## Kay's words

> I approve.
> 2. Yes
> 4. Holes and recesses will be critical, we should add mesh boolean now

and, asked whether levels tile the face or nest:

> Tile (1, 3, 5)

and, on what the generators should make (2026-12-17):

> a plate bolted to a hull should have some kind of mount connecting it, rivets, screws, nuts + bolts
> the skid pipes might need mounting bars to connect to something. the mount should snap, or bend to connect to its target.
> Lamps might be fixed directly, on a hinge or gimbal. They could be bell shaped, square shaped, other shapes

## Context

Robot and espresso builds of #11 lost 21 to 48 tries each to refusals, mostly guessed positions, guessed sizes and hoses.
Kay proposed snap points at fixed fractions of each face; the design doc adds sizes, occupancy, typed ports and routing.
Tiling was picked over nesting (1, 3, 7 points that stay valid at finer levels) because each address is then an area with
a size a child can fill.
