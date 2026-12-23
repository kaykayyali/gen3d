---
purpose: Design notes of the PC session for the prototype of the pump set; not a brief answered by Kay in the form of docs/briefs
owner: kaykayyali
issue: "#9"
last-reviewed: 2026-12-23
---

# Pump set: design brief

What it is: an end-suction centrifugal pump, long-coupled to a foot-mounted motor on a common baseplate (the EN 733 /
ISO 2858 layout: Grundfos NK, KSB Etanorm). The most common pump in a plant room, so a fitter knows it at a glance.

How it works: water enters along the shaft into the eye of the impeller, is thrown outwards, and is collected by the
volute, a channel that grows round the impeller from the tongue to the throat and leaves upwards. That growth is why the
casing is a snail and not a disc: left of the discharge the wall is close to the shaft, right of it far.

What must be seen, from the suction end to the motor:
- suction nozzle and flange on the shaft line; conical front wall of the casing
- volute casing, snail outline, rounded rim; discharge nozzle up (on the centre line, or tangential on small ones), flange on top
- casing cover with its ring of nuts; drain plug below, vent plug on top; pressure gauge on a stand-off at the discharge
- bearing bracket: lantern, bearing housing with end covers, support foot, constant-level oiler, breather, name plate
- bare shaft, spacer coupling, coupling guard (sheet hood bolted to the base, safety colour)
- TEFC motor: drive-end shield, finned frame (fins cut to a square envelope), feet on risers (motor shaft is lower than the
  pump's), terminal box on top with lid screws and a cable gland, fan cowl with grille, lifting eye, name plate
- baseplate: channel-section frame (toes out, anchors through the lower flange) or folded plate with lifting holes and
  anchor lugs; on a concrete plinth

Sizes (mm; pump: suction DN - discharge DN - impeller; h1 shaft above base, h2 discharge flange above shaft):

| class | flanges in/out | h1 | h2 | motor frame | set length | plinth width |
|---|---|---|---|---|---|---|
| 50-40-160 | DN50 / DN40 | 132 | 160 | IEC 100 (3 kW) | 890 | 420 |
| 80-50-200 | DN80 / DN50 | 160 | 200 | IEC 132 (7.5 kW) | 1080 | 480 |
| 100-80-250 | DN100 / DN80 | 200 | 250 | IEC 160 (15 kW) | 1405 | 560 |
| 150-100-315 | DN150 / DN100 | 250 | 315 | IEC 200 (30 kW) | 1590 | 660 |

The box picks the class (the biggest that fits, sometimes one smaller); hardware is never scaled. Pump lengths are shorter
than ISO 2858 (f = 290 to 480 instead of 385 to 530) so that the small set fits a 900 box; the values are from memory of the
tables, to be checked before shipping.

Choices a seed makes: class, motor left or right, discharge on centre line or tangential (to the back or front), baseplate
kind, plinth height, fin count, gland to the back or the end, palette.

Ports: `in` (flange, axial, at the end), `out` (flange, up), `power` (cable, at the gland's mouth).
