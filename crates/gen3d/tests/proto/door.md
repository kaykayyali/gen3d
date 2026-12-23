---
purpose: Design notes of the PC session for the prototype of the steel doorset; not a brief answered by Kay in the form of docs/briefs
owner: kaykayyali
issue: "#9"
last-reviewed: 2026-12-23
---

# Door: design brief (prototype, iteration 1)

Kay, 2026-12-22: "you took like a medicine cabinet door and then you just made one hinge. There should only be like 2
hinges. The doors don't really work." So: not a stretched cabinet flap, a building door built the way one is made.

## What makes it read as a real walk-through door

From 4 m: a frame that is a separate, darker band round the leaf and laps onto the wall; a leaf with one bold pattern
(panels, louvre bank, window, straps); hardware at hand height on the free edge; two hinges on the other; a dark
shadow gap all round; a threshold. From 50 cm: the hinge has knuckles, a pin and button tips; the handle stands on a
rose or plate with a neck; the leaf sits in a rebate against a stop, it does not float in a hole.

The frame and the hardware never scale with the opening. Only the leaf does. A wide opening gets two leaves.

## Sizes (mm), from hollow-metal frame and steel doorset practice

| Thing | Size |
|---|---|
| Frame: pressed steel, face to the room | 50 face; laps 40 onto the wall, 12 proud of it (the casing) |
| Rebate and stop | rebate 48 deep (leaf 45 + 3 for the seal), stop 16 high; second rebate at the back when the wall is 140+ |
| Leaf | 45 thick; 3 gap at jambs and head, 4 over the threshold; front flush with the frame face |
| Threshold | 12 high saddle, bevelled, between the jambs |
| Hinges | 2 butt hinges 127 high, 17 barrel, 5 knuckles (3 frame, 2 leaf), pin with button tips; centres 240 from the leaf top, 260 from its bottom; plates on the leaf edge and in the jamb rebate, 3 screws each |
| Handle height | 1020 to the lever or bar; backset 60 from the leaf edge |
| Latch | edge plate 24 x 200 with a bolt stub; strike plate 30 x 120 on the jamb, with its hole |
| Closer | body 230 x 62 x 44 on the leaf top, hinge side; two-bar arm to a shoe on the head; the arm follows `open` |
| Double leaf | opening over 1300: two equal leaves, 4 between them, hardware on the active one; two flush bolts in the edge of the other |

Real tall steel doors carry three hinges; two here on Kay's word.

## Constructions (5) x hardware (3) = 15

| Construction | Large pattern |
|---|---|
| `flush` | plain steel skin |
| `panel` | pressed panels, sunk both sides: two, three, or four in a cross (seed) |
| `louvre` | a bank of slanted blades in a bead, low; a second bank high on some seeds |
| `vision` | a window with a bead and glass: slit at the latch side, half-glazed, or a porthole (seed) |
| `plate` | plate with three straps, a diagonal brace between them and rivet rows |

| Hardware | Room side (pull) | Back (push) |
|---|---|---|
| `lever` | lever on a rose or long plate, cylinder; closer on top | lever |
| `panic` | pull on a plate, kick plate | push bar across the leaf, kick plate |
| `wheel` | handwheel on a hub with two lock bars in guides, deadbolt slide | lever |

## Paint

Colours by role: `colors: {leaf, frame, hardware}`, each [r, g, b]. A material is named by role and colour
(`M_Door_Leaf_2A5440`), so the same paint on two doors is one material in the file. Default from the seed.

## What the program proves

`m.turns`: each leaf from shut to 100 degrees cuts into nothing (frame, stop, threshold, the other leaf, the closer
arm). The closer arm is solved for the asked angle, so it is whole at any `open`.

## Not done

Latch bolts are shown drawn back (a rigid check cannot retract them). No astragal on the double door: a lap there
would be cut by the leaf that opens second. No texture work.
