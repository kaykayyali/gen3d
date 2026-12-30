---
purpose: Design of slots (named snap points on every face), sizing to a slot, ports, 2D backing, affinity trace export, Draft-1 agent economics, a cable router, fastened joins, surface detail, bridging mounts and lamps for the gen3d engine
owner: kaykayyali
issue: "#47"
last-reviewed: 2026-12-30
---

# Slots, joins and detail for generators

Status: approved by Kay 2026-12-17 (D-13); being built. Kay's idea (2026-12-17, #11): every generated item offers snap points at fixed
fractions of each face, in levels and in a row/column matrix, checked against the item's bounds. A designer then says
"a plate on the back, a lamp on the plate, a wire from the lamp to cell 2,2 of the back plate that does not cross the
hull" and never types a coordinate.

## 1. Why

Measured on the robot and espresso builds of #11 (a small local model designing, one build each):

| Problem | Evidence |
|---|---|
| The model guesses positions as fractions (`pos: [0.37, 0.62]`) and only learns that a spot is taken when the engine refuses it | 21 to 48 refused tries per build |
| The model guesses sizes in mm | refusals like "it is 40 x 560 mm and the site only 331 x 531" |
| Cables need hand-written waypoints on several faces | hoses were refused more than any other item; neither robot got its hose bundle; the critic of the 2026-12-17 body run says the hoses "float free" and end "dangling in open air" |
| Nothing tells the model where things already are | items overlap (antenna on the lifting post, hose over the hatch) |

The aim is fewer refused tries per build and cables that end where the brief says, with no loss in the checks that
everything holds.

## 2. What exists today

- Every generator returns **sites**: `Site { name, at: Xf, size: [w, h], taken: [[x0, y0, x1, y1]] }`, a flat
  rectangle with a position and orientation, its usable size and the areas already used (`crates/shape`). The body,
  case, plate, turned and library generators all emit them.
- A scene item attaches with `to: "<item>.<site>"` plus `pos: [across, up]` as fractions, or `grid` + `area` for copies.
  The scene checks fit and overlap, marks the area taken and refuses with the nearest free place
  (`crates/gen3d/src/scene.rs`).
- A placed item's own sites join the scene as `<item>.<site>`, so stacking already works recursively.
- Runs take points on sites (`{to, pos}`), are led round edges and corners, get clips by themselves, and are refused when
  they pass through another part (`route`, `goes_through`). `holds_together` refuses anything loose.

So slots are a layer on top of sites, not a new system: named, discrete addresses, a size the child can fill, and an
occupancy list the model sees before it tries.

## 3. Terms

| Term | Meaning |
|---|---|
| face | a site: one flat usable rectangle of an item (`hull.back`, `plate.top`) |
| level | how finely a face is divided |
| cell | one rectangle of that division; its middle is the snap point |
| slot | a cell with its frame, size and state, addressed `<item>.<face>:<row>,<col>` |
| port | a directed point where a cable or pipe end plugs in, with a diameter |
| run | a cable, hose, pipe or neon tube between two ends |

## 4. Addressing

**Levels.** Level L divides each face into (2L-1) x (2L-1) cells that tile it: level 1 is the whole face (one cell),
level 2 is 3 x 3, level 3 is 5 x 5, level 4 is 7 x 7. Odd counts keep a middle cell at every level, at the same point.
Level 2 is the default and is the 3 x 3 matrix of the request.

The other choice, dyadic points (1, 3, 7 per axis at k/2^L), nests: every coarse point stays a point at every finer
level. It does not tile the face into cells a child can fill, so this design takes the odd tiling (Kay, D-13).

**Reading order.** `row,col` from the top left, seen from outside the face, as in a matrix: `1,1` top left, `1,3` top right,
`2,2` middle, `3,1` bottom left. On a top face, row 3 is the front edge. On a bottom face, seen from below, row 1 is the
front edge. This is the one convention; today's `pos` from the lower left stays only for free fractions.

**Writing an address.** `hull.back:2,2` (level 2), `hull.back@3:1,5` (level 3), `hull.back:1,1-1,3` (a span: the
rectangle covering those cells, for a strip across the top).

**Long, thin faces.** A 3 x 3 on a 600 x 80 strip makes cells 200 x 27. The generator caps the cell aspect at 1:3 by
lowering the count on the short axis (that strip becomes 3 x 1 at level 2) and reports the grid it used. The counts
follow only from the face size, so an address means the same cell every time the same item is made.

**Recursion.** Depth comes from children, not from finer grids: once a plate is on `hull.back:2,2`, its own faces offer
`plate.top:3,3`. Addresses chain naturally, and they are computed when the item is placed, not stored in a separate
file: generators are deterministic, so a YAML or JSON file of snap points would only be a cache. The scene report lists
them (section 8).

## 5. A slot

```json
{"slot": "hull.back:2,2", "level": 2, "grid": [3, 3],
 "frame": {"at": [0, 300, 170], "x": [-1, 0, 0], "y": [0, 0.15, 0.99], "out": [0, 0.99, -0.15]},
 "cell": [113, 89], "free": [113, 89], "state": "free", "kinds": ["mount"]}
```

- `frame` is the transform of the request: where it is and how it faces. There is no scale: `cell` replaces it, because
  what a child needs is how big it may be.
- `state`: `free`; `partial` (part of the cell is used, and `free` is the largest free rectangle centred on the slot);
  `taken` (by which item); `outside` (the cell's middle is not on the usable face: a rounded corner, a hinge, the lock).
- Bounds check: a cell is clipped to the face's usable outline minus `taken`. Cells outside are reported, never
  renumbered, so addresses stay stable.

## 6. Placing on a slot

```json
{"name": "hatch", "gen": "plate", "spec": {"thickness": 6, "corner": 20}, "to": "hull.back:2,2", "fill": 0.85}
```

- `fill: 0.85` sizes the child to 85 % of the slot's free rectangle, keeping its own proportions when it has some (a lamp
  stays round). The model may still give `size`; then the slot only places it.
- A span (`"to": "hull.back:1,1-1,3"`) fills the covering rectangle.
- After placing, the child's footprint marks the cells it covers `taken` or `partial`, exactly as `taken` works today.

## 7. Affinity: what may go where

Each slot carries kinds; each generator says which kind it needs. An item placed on a slot of the wrong kind is refused,
with the slots that would take it.

| Kind | Offered by | Taken by |
|---|---|---|
| `mount` | every standing or top face | plates, lamps, library assemblies, turned pieces |
| `under` | bottom faces | skids, legs, wheels, feet (the body is then lifted so they stand on the floor) |
| `port` | library assemblies (sockets, battery terminals, lamp backs), pipe ends | run ends of a matching diameter |

This is deliberately small. More kinds (an axle, a hinge, a rail to slide on) come with moving parts, not now.

## 8. What the model sees

After each group the report lists every face's slots in one line, so the model picks from what is free instead of
guessing:

```
hull.back 3x3 (113x89): free 1,1 1,2 1,3 2,1 2,3 3,1 3,3 | taken 2,2 hatch | partial 3,2 (60x89)
hull.front 3x3 (113x89): free all but 2,2 eye
lamp.back: port p0 (d 12, free)
```

## 9. Ports and the cable router

A run names only its ends; the engine finds the way.

```json
{"name": "lamp_wire", "gen": "run", "spec": {"kind": "cable", "radius": 5,
  "from": "lamp.port_left", "to": "hull.back:2,2", "along": "surface", "clear": 8}}
```

- Ends: a port (plugs in), a slot (ends in a screwed block on that cell, as today), or an item (the nearest free port
  of matching diameter).
- `along: "surface"` (default): the path stays on the host's faces at `off` from them. The router searches a graph whose
  nodes are the level-3 cells of every face of the host items and whose edges join neighbouring cells, across face edges
  and through corner faces. Taken cells and cells within `clear` of other parts are closed. A* on path length, then the
  cell path is turned into points on sites and handed to today's `route` (round the edges) and clips.
- From an end that stands off the surface (a lamp's port), the run goes straight to the nearest open cell of the face
  under it first.
- When there is no way, the refusal names what blocks it ("every way from hull.back to hull.front is closed by thruster_l
  and thruster_r; free cells on hull.top row 1 would open one").
- `goes_through` and `holds_together` stay as the final checks. The router only makes passing them likely.

The worked example of the request, in this form:

```json
[{"name": "hull", "gen": "body", "spec": {"size": [400, 600, 300], "round": 70, "taper": 0.85}},
 {"name": "plate_l", "gen": "plate", "spec": {"thickness": 6}, "to": "hull.left:2,2", "fill": 0.8},
 {"name": "plate_r", "gen": "plate", "spec": {"thickness": 6}, "to": "hull.right:2,2", "fill": 0.8},
 {"name": "plate_f", "gen": "plate", "spec": {"thickness": 6}, "to": "hull.front:2,2", "fill": 0.8},
 {"name": "plate_b", "gen": "plate", "spec": {"thickness": 6}, "to": "hull.back:2,2", "fill": 0.8},
 {"name": "lamp", "gen": "lamp", "spec": {}, "to": "plate_f.top:2,2", "fill": 0.5},
 {"name": "w1", "gen": "run", "spec": {"kind": "cable", "radius": 4, "from": "lamp.port_left", "to": "plate_f.top:2,1"}},
 {"name": "w2", "gen": "run", "spec": {"kind": "cable", "radius": 4, "from": "plate_f.top:3,3", "to": "plate_b.top:2,2", "along": "surface"}}]
```

(`lamp` is the lamp generator of section 13.) `w2` leaves the front plate, goes round the hull's corner and along its flank, and ends on the back plate; the router
keeps it on the surface and off the other plates.

## 10. Every join is fastened

Kay (2026-12-17): "a plate bolted to a hull should have some kind of mount connecting it, rivets, screws, nuts + bolts".
Today a plate on a hull is two solids that touch. When an item lands on a slot, the scene adds the fixing as part of the
join, sized from what is joined:

```json
{"name": "plate_b", "gen": "plate", "spec": {"thickness": 6}, "to": "hull.back:2,2", "fill": 0.8, "fix": "screws"}
```

| `fix` | What is made | Default for |
|---|---|---|
| `screws` | heads (pan, hex or socket cap) in countersunk or plain holes, one near each corner, more along long edges | plates, panels, hatches |
| `rivets` | domed heads in a row along every edge at a pitch of 4 to 8 diameters | thin skins, straps, sheet over a frame |
| `bolts` | bolt heads on one side, washer and nut on the other, where both sides can be seen | flanges, brackets, the feet of struts (section 12) |
| `weld` | a bead round the foot | steel parts on steel |
| `clips` | today's mount styles | runs |
| `none` | nothing: moulded or glued | lenses, labels |

Size follows the thinner part: screw diameter about 0.6 to 1 x the plate thickness, from M3 to M12, inset 1.5 diameters
from the edge. Heads take a lighter material than what they sit on unless the scene says otherwise, as mounts do now.
Every fixing is checked like any part: it must touch both, and its holes must not cut through anything else.

## 11. Surface detail: bevels, insets, holes

Generators give flat, plain faces. They gain a `detail` list, applied to a face or to a slot:

| Detail | Example |
|---|---|
| `bevel` / `chamfer` | edges of a plate, a body's corners (plates have `bevel` today; body and case get it too) |
| `inset` | a recessed panel in a slot, with a rim: `{"inset": "hull.left:2,2", "depth": 4}` |
| `raised` | a raised panel, the reverse |
| `seam` | a groove between panels, along a row or column line of the grid |
| `holes` | through, blind or countersunk holes, in a grid or a pattern: `{"holes": "plate.top", "grid": [4, 2], "d": 6}` |
| `slots` | long holes and vents |

The catch: the engine has no boolean operations. Every solid is lofted or swept, so it cannot cut a hole or a recess
into a finished solid. Two ways:

1. **Build features into the outline.** A plate becomes an outline with inner loops (holes, slots), extruded, and an
   inset becomes a stepped loft. This needs only a polygon-with-holes triangulation in `shape`. It covers plates, panels,
   bezels and flanges, which are most of the detail, but not a recess into a lofted body.
2. **A mesh boolean core.** A robust boolean library (Manifold is the usual choice: it keeps solids closed) gives
   difference and union on any solid, so a recess or a hole can go into anything. It is a new dependency, needs Kay's OK,
   and its Rust bindings are not checked yet.

Decided: 2, now (D-13). Candidate: `manifold-rust`, a pure-Rust port of Manifold (Apache-2.0), to be proven on Windows first.

## 12. Mounts that reach: struts and brackets

The skids do not touch the hull; something has to hold them. A strut is placed between two ends and makes its own shape:

```json
{"name": "strut", "gen": "strut", "spec": {"style": "tube", "d": 20},
 "from": "skid_l.top:1,2", "to": "hull.bottom:3,1", "fix": "bolts", "copies": "along skid_l.top row 1, 3"}
```

- **Snap**: when the ends face each other in line, a straight strut of the computed length.
- **Bend**: when they are offset, one or two bends (a dogleg or an L) with a set bend radius, solved like a run with
  two fixed ends. Today's run generator already bends a tube between points; a strut is a rigid run with a section
  (tube, flat bar, angle, box) and a foot plate at each end.
- Foot plates take the slot's orientation, so the strut meets a tilted wall square to it, and carry the fixing of
  section 10.
- Refused when it would pass through another part, with what blocks it.

The same generator makes brackets for lamps, antennas and handles that stand off a wall.

## 13. Heads on mounts: lamps

Kay: lamps "might be fixed directly, on a hinge or gimbal. They could be bell shaped, square shaped, other shapes". A
lamp is a head plus a mount:

| Head | | Mount | |
|---|---|---|---|
| `bell` | flared shade, round lens | `fixed` | flat base, screwed |
| `can` | straight cylinder, deep bezel | `hinge` | a U yoke with one tilt axis and a locking knob |
| `box` | square housing, flat lens, fins on the back | `gimbal` | two rings, tilt and pan |
| `dome` | half sphere, caged | `arm` | a short arm on a ball joint |
| `panel` | flat bar of LEDs | | |
| `ring` | a ring light round an opening | | |

- `aim: [x, y, z]` or `aim: "<item>"`: the mount works out its own angles so the head points there; a fixed lamp can
  only point along the face it is on.
- Every lamp has a `port` on its back for its cable (section 9), and its lens takes the scene's glow material.
- The pattern (head + mount + aim + port) also fits cameras, antennas, thrusters and sensors. Build lamps first and
  reuse the mounts for those.

## 14. Other systems that do some of this

| System | What it has | Checked |
|---|---|---|
| BOSL2 (OpenSCAD) | anchors as vectors of -1, 0, 1 on the bounding box (`TOP+LEFT`); `attach(parent, child)`, `position()`, `align=`, `spin`; `named_anchor()` for custom points | yes, [attachments.scad](https://github.com/BelfrySCAD/BOSL2/wiki/attachments.scad), 2026-12-17 |
| build123d | joints carried by parts: rigid, revolute, linear, cylindrical, ball; `GridLocations` for grids | yes, [joints](https://build123d.readthedocs.io/en/latest/reference/joints.html), [cheat sheet](https://build123d.readthedocs.io/en/latest/reference/cheat_sheet.html) |
| CadQuery assemblies | faces tagged with `.tag()`; constraints Point, Axis, Plane, PointInPlane, PointOnLine, Fixed... | yes, [assy](https://cadquery.readthedocs.io/en/latest/assy.html) |
| Kerbal Space Program | typed attach nodes with a position, direction and size per part | no (the wiki blocks fetching) |
| Engine sockets (Unreal sockets, Godot markers, glTF nodes) | named frames only | not needed |

BOSL2's anchors are the closest to level 2 (a 3 x 3 on each face of the box). None of them offers what a language model
needs here: a small set of discrete addresses, a size to fill, occupancy known before trying, and routing. Nothing is
taken over from them; the engine already has the hard parts (sites, fit, checks).

## 15. How we know it worked

Same briefs (robot, espresso), same seed, library and body on, before and after:

| Measure | Now | Target |
|---|---|---|
| refused tries per build | 21 to 48 | under 10 |
| joins without a visible fixing | all | none |
| hose bundle present and plugged at both ends (robot) | 0 of 2 builds | yes |
| critic faults about loose or misplaced cables | present | none |
| blind judge, before vs after | - | after wins |

One build each is a first look, as before; a claim of better needs the repeated runs of `confirm_ab`.

## 16. Build order

1. Slot addresses on existing sites, states and the report line (section 8). Parsing an address into today's `pos` and
   `area` makes it work with everything that exists. Small.
2. `fill` and spans.
3. Fastened joins (section 10): the biggest gain in look for the least work, since every join gets it.
4. Kinds and ports on the library assemblies and the run ends.
5. The router.
6. Struts (section 12) and lamps (section 13).
7. Outline holes, insets and bevels (section 11, way 1).
8. The prompt: teach addresses, `fill`, `fix`, `from`/`to` runs and struts; drop `pos` from the examples.
9. The before/after runs of section 15, adding one measure: a blind judge on "looks made, not bland".

Steps 1 to 3 can be measured on their own before the router.

## 17. Decided and open

Decided by Kay on 2026-12-17 (D-13): build this design; top and bottom faces read as in section 4; holes
and recesses on a mesh boolean core now (section 11, way 2), not outline features first.

Levels tile the face (1, 3, 5, 7 cells per side), Kay 2026-12-17: "Tile (1, 3, 5)".

## 18. Generators in Rhai

Kay, 2026-12-17: rules and generators move to Rhai so they change without a rebuild; Rust keeps the kernels and checks.
`crates/gen-script` runs `scripts/<name>.rhai` (read on every call; `GEN3D_SCRIPTS` points elsewhere).
A script defines `help()` and `make(s)`, refuses with `throw`, and gets these kernels: `slab`, `loft`, `rod`, `lathe`,
`ball`, `tube`, `join`, `cut`, `moved`, `turned`, vector maths, and `model()` with `add`, `site`, `swing`, `report`.
Every part still goes through `finish` (closed, no thin triangles, UVs), and the scene's checks apply as to any item.
`gen3d list` and `params` include the scripts, and `design.py` gives them to the model with no change of its own.

First scripts, from the gaps the mashup briefs showed (slot-machine mailbox, bike stool):

| Script | Makes | Replaces |
|---|---|---|
| `hinged_panel` | a leaf in a frame on barrel knuckles, pull or knob, hinge on any edge, open 0 to 180 degrees, sites that swing with it | a plate floating beside the opening (the mailbox's mail door) |
| `tube_frame` | round tubes between named nodes, bent where two meet, welded where more meet, one solid, feet, a site per node | chains of runs that never join (stool and rack frames) |
| `spoked_wheel` | rim, tyre, hub flanges, crossed or radial spokes, axle stubs; sites at the axle ends and the tyre contact | 28 hand-placed spoke runs per bike wheel, zigzag spoke runs refused |
| `chain_loop` | a closed chain (plates and rollers, whole links) or belt round wheels in one plane, outer tangents; reports path length | closed runs that run into themselves (the stool's missing chain) |
| `lever` | pivot boss, round or flat arm at an angle, grip (ball, bar, pedal, knob, plate), optional opposite pair; sites at pivot and tip | the mailbox's straight-pipe lever, hand-placed crank and pedal sets |
| `bulb_row` | sockets and glowing bulbs along a line, arc or rectangle border, refused with the most that fits | grids of bulbs with no room ("copy has no room") on a marquee |

## 19. Live Affinity Architecture, 2D Port Backing, Trace Export & Draft-1 Agent Economics (`D-47`, `#47`)

### Core values & token economics

Every geometric invariant solved inside Rust (`snap`, `on_site`, `fill`, 2D `footprint`/`bolt_span`, `surface_clearance`, `audit_mast_installation`, and the `Run` router) is fewer tokens an agent spends writing fragile coordinate math, trig, or Euler rotations. On Attempt 1 of an unfamiliar build, the goal is a **connected, watertight, inspectable draft** (~380 declarative tokens vs ~5,200 tokens of bespoke geometry code), backed by machine-readable trace diagnostics so Iteration 2 fixes exact joint or proportion findings instead of guessing.

### Unified primitive contract

| Primitive | Models | Agent Addressing | Rust Solver Enforces | Emitted Truth |
|---|---|---|---|---|
| **Site + Slot** (`D-10`, `D-13`, `#47`) | Flat mounting faces and purpose-named elevation zones (`service_front`, `sign_front`, `crest_front`; `face_0_front` kept for compatibility) | `to: "hull.back:2,2"`, `fill: 0.85`, or `m.on_site(...)` | Odd 3×3 / 5×5 aspect-capped tiling, `taken` occupancy rects, bounds fit, `site_valid` ray check | `SITE_<item>__<site>` GLB nodes + slots summary line |
| **Port + `snap`** (`#47`) | Directed mechanical couplings (pipes, tenons, collars, bolted flanges, clevises, rails) | `m.snap("arm", arm, "root", "collar.bracket_out", 0)` | Anti-parallel frame alignment, `kind`, `gender`, scalar 5% check *or* exact 2D `footprint` (`[w, h]`) & `bolt_span` (`[bx, by]`) backing | `PORT_*` nodes (`footprint_mm`, `bolt_span_mm`) + `bolt_margin_mm` / `flange_margin_mm` |
| **Run Router & Clearance** (`scene.rs`, `touch.rs`) | Cables, hoses, pipes, neon tubes; triangle-to-triangle clearances | `from: "lamp.port_l"`, `to: "hull.back:2,2"`, `validate_clearance(a, b, min_mm, label)` | Edge wrapping, clips, bend radius, `goes_through`, `holds_together`, true 3D clearance | Blocked-path obstacle bounds + exact `min_mm` gap |

### GLB affinity contract & `review/affinity.py`

Every composed scene or Rhai `Model` exported by `gen3d` writes:

- **`SITE_<item>__<site>`** empty nodes at exact world transforms with `size_mm` and `taken_mm` extras.
- **`PORT_<item>__<port>`** empty nodes with `kind`, `gender`, `size_mm`, and optional `footprint_mm` / `bolt_span_mm` extras.
- **`asset.extras.affinity_traces`**: ordered list of solver steps recording `op` (`snap` / `on_site`), parent/child names, port/site names, transform delta (`delta_pct`), and 2D backing margins (`bolt_margin_mm`, `flange_margin_mm`).

Run the mandatory dual-stage X-ray diagnostic (Blender renders X-ray views + camera projection JSON; system Python composites with Pillow):

```sh
blender --background --python-exit-code 1 --python review/affinity.py -- <model.glb> --out <affinity.png> [--json <metrics.json>]
```

The output sheet carries the Teal `#0F5473` provenance header (`GEN3D AFFINITY MAP & SNAP-TRACE DIAGNOSTIC — LIVE SITE / PORT / TRANSFORM SOLVER`), `5x JOINT ZOOM` insets for collar/flange joins, and pass/fail margin callouts.

### Canonical `Port.kind` vocabulary & existing-generator tiers

All generators share a small closed canonical port vocabulary so new sub-assemblies snap cleanly onto existing hosts without ad-hoc kind strings:

`flange`, `bracket_mount`, `mount_ring`, `pole_top`, `pole_base`, `pendant_mount`, `clevis`, `round_socket`, `pipe`, `cable`, `picatinny_rail`, `wheel_hub`, `stage_ring`, `barrier_chain`.

- **Tier A (Full 2D backing + elevation zones):** `structural_post`, `fastened_plate`, `bracket_arm` (and `luminaire_head` on `#46`).
- **Tier B (Typed `Port`s + automatic `SITE_*`/`PORT_*`/`affinity_traces`):** `vehicle_chassis`, `vehicle_wheel`, `rail_mount`, `pole_mast`, `sign_fixture`, `barrier_block`, `pressure_vessel`, `control_console`, `tarp_canopy`, `sandbag_wall` — retrofit by adding `footprint` / `bolt_span` to rectangular flange ports.
- **Tier C (Primitives with `Site` + `Slot` grids):** `body`, `case`, `plate`, `turned`, `library` — adding axial `top`/`bottom` typed `Port`s turns primitives directly into stackable stage blocks.

### Machine enforcement (`G7`) & Draft-1 next targets

To prevent convention drift across agents:

1. **Registry gate:** Lock canonical `Port.kind` names in Rust and refuse ad-hoc strings unless added through a decision/ADR.
2. **Runtime parity gate:** Every `sub_assembly` exposes `>= 1` ray-valid `Site` or typed `Port` (with 2D `footprint` on planar flange kinds); `help().places` and `help().fits.ports` match runtime exports 1:1.
3. **2-host proof (`D-11`):** Every new public `sub_assembly` snaps/mounts onto at least 2 distinct hosts in `crates/gen3d/tests/composition.rs` with `overhang_failures == 0`, empty `not_merged`, and a visually inspected `review/affinity.py` sheet.

Planned Draft-1 ergonomics follow-ups (tracked separately from `#47`): declarative `"snap": "host.port"` directly in `scene.json`, host-port `auto-fit` inheritance (extending `Slot`'s `fill` idea to `Port` diameters and backing pads), and `strict: false` visual draft mode that still emits GLB + red-circled `affinity.py` diagnostics on Attempt 1.

