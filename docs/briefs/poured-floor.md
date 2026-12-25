---
purpose: Subject brief for the poured concrete floor of the bunker hall
owner: kaykayyali
issue: "#9"
last-reviewed: 2026-12-23
---

# Poured concrete floor (subject brief)

The floor people stand on in the hall of the bunker, 1,200 x 980 cm, with the gutter along its walls.

Real ones: not linked yet. A search of the web and of Wikimedia Commons on 2026-12-23 gave no usable picture. Step 1 of the README is still owed by the builder, before the pull request.

## Why build it

The hall is the first room behind the hatch and the largest, and its floor is seen from 1.6 m all the time. Lane, Plant, Mess and Commons have poured floors too. `slab` makes a clean block, and `foundation_block` a clean block with pits: neither has bays, joints or a gutter.

## What the real thing is for

It carries machines and trolleys and leads water to a gutter. A good one is flat where things stand and can be mended bay by bay.

## How it is made and held

Poured in bays of 240 x 240 cm, 20 thick, on the lines of the wall frames (x and y at ±120, ±360). The outer bays run on 40 under the walls. A joint 1.2 wide between bays, filled with bitumen that stays a little below the top. Gutter all round, 20.5 to 41.5 cm from the wall and 12 deep, with a rebate 3 deep in which the grating lies loose. In the hall it runs on in front of the doors, under its grating.

## What moves, carries and connects

Nothing moves. Each bay is one skin, and so is the bitumen. The load goes straight into the ground.

## What touches it

- Boots and trolleys: from the hatch to the stations and the stairs, polished and darker. The edges of a joint chip there.
- Machines: oil under them, in places the scene names.
- Water: from the walls into the gutter, dark at the kerb.

## What varies

- Room size, bay size (200 to 300) or given joint lines, thickness, joint width (0.6 to 2.5).
- Gutter or none, its width (15 to 30), depth (8 to 20), distance from the wall, and where it stops for a way.
- How much is broken: none to 5 % of the edges.
- Never: the top is at 0, and nothing rises above it.

## How the program does it

- Bays, joints, gutter, rebate: `loft`, `join` and `cut`. Picture: `hall_floor_baked.png`.
- Broken edges: **not in the engine yet.** `relief()` is agreed with the owner of the engine and comes later; until then every lip is a ruler line. Picture: `gutter_lip_baked.png`, hand lamp from the side at 1 m.
- Anything finer than 1 cm: in the material's bump, not in the mesh.
- Oil and boot paths: the program cannot know where people walk; the scene has to say it, and they are painted in the bake.
- Grating, kerb and wall are not part of it.

## What it covers

### poured_floor
Floor of a room in bays with joints, and a gutter along the walls with the rebate for a grating. The painting of the hall wall shows the concrete floor, the gutter and its grating at the foot of the wall (`wall-1.jpg`); the bake is `hall_floor_baked.png`.

## Kay's answer

> "Yes, build the hall and crew wing in this style" (2026-12-22, with the painting wall-1.jpg)

For: poured_floor

His words say what to build and in which look. They are not a read of the seven answers above: those have not been put to Kay.
