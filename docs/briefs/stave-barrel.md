---
purpose: Subject brief for a staved wooden barrel (`stave_barrel`), first used for a stylized animated scene
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-27
---

# Brief: a staved wooden barrel (`stave_barrel`)

Reference sheet: `docs/briefs/stave-barrel-ref.jpg`. A clean honey oak, B used and dry, C old and stained, and the barrel
the show draws today.
Photos, Wikimedia Commons: A [Fassring](https://commons.wikimedia.org/wiki/File:Fassring.jpg) (Firma meiser, attribution);
B [Aldeia do Imigrante 46](https://commons.wikimedia.org/wiki/File:Aldeia_do_Imigrante,_Parque_Aldeia_do_Imigrante,_Nova_Petrópolis,_Brazil_46.JPG) (Eugenio Hansen, OFS, CC BY-SA 3.0);
C [Barrel AM 614993-1](https://commons.wikimedia.org/wiki/File:Barrel_(AM_614993-1).jpg) (Auckland Museum, CC BY 4.0). Cropped to fit, captions added.

## Why build it

A storage barrel for a stylized animated scene has to turn in a shot and still look like the drawn one. The trial export lost its planks,
grain and tally marks. The wooden barrel is also an open row in `docs/asset-pack-catalog.md` (section F: workshop, farm,
medieval, survival). It is seen from about 2 m to 10 m, whole, beside line art.

## What the real thing is for

It holds liquid or dry goods and one person can roll it on its belly. A good one is tight: planks pressed edge to edge by
the hoops, nothing glued or nailed.

## How it is made and held

- Real American oak barrel: 34 to 36 in (864 to 914 mm) tall, heads about 21 in (533 mm), 31 to 33 staves, six steel hoops
  ([Rabbit Hole](https://www.rabbitholedistillery.com/blogs/bourbon-101/bourbon-barrel-101-aging-and-construction)).
- The show's barrel: 1463 mm tall, 927 mm across the belly, 732 mm at the ends. Pick: keep these; the size is the show's.
- Staves: 18, wider than real ones, as the show draws them (about 160 mm at the belly). Each runs end to end, bends with
  the belly and tapers to both ends. A shallow groove at every joint, all the way round.
- Hoops: six iron bands, 67 mm tall, standing 11 mm proud, round the whole barrel, with rivets at the drawn spacing.
- Lid: four boards, a ring pull and two iron clamps that follow the curve of the staves.
- Bung in the belly; brass tap with a red handle near the foot.

## What moves, carries and connects

The lid turns on its back edge, so it stays a part of its own (`moves`). The trial has the lid shut. Everything else is one
rigid thing: one skin a material. It stands on the flat end of its staves.

## What touches it

- Hands: the lid edge, the ring pull and the tap are rubbed lighter.
- Floor: the bottom hoop and stave ends are scuffed, with dirt low down.
- Rolling and knocks: scratches along the belly, worn iron on the outer edges of the middle hoops.
- Drips: a darker run under the tap. Not inside the grooves: those collect dirt instead.

## What varies

- Size, stave count (12 to 32), hoops (4 to 8), lid or closed head, tap, bung, amount of wear.
- Never: the staves run the full height, the hoops go right round, the widest point is the middle.

## How the program does it

| Point | What makes it | What it cannot do | Picture |
|---|---|---|---|
| Staves and grooves | geometry, one bent plank repeated round | a stave with its own warp | `sheet.png` |
| Stave tints | a small shade step a stave, as the show draws | | `sheet.png` |
| Hoops, clamps, tap, lid | geometry, clamps set on the stave curve | | `sheet_close.png` |
| Grain, scratches, dirt | the `wood` material, baked (`review/bake.py`) | a chosen mark in a chosen place | `sheet_close.png` |
| Tally marks | stamped on the baked colour, in the downstream adapter | found no tool for it in the bake | stylized clip |

The generator is general. The scene's sizes, colours and tally marks live in the consuming project as its spec, not here.
The consuming renderer reads one texture a model, and the bake makes one set a material, so the adapter merges them and takes the colour only;
the renderer's own light and outline stay. Unproven until the first bake: whether the grain reads as drawn at scene scale. If it is too
fine, it gets larger and fewer marks, not more contrast.

**Ready means:** the UV and mesh gates pass; the picture is stamped BAKED; beside the drawn barrel, in the same light, the
clip shows planks, grain, tally marks, unbroken hoops and clamps with square tops, from every side it turns to.

## What it covers

### stave_barrel

The staved barrel with six hoops, boarded lid, bung and tap, right-hand picture of `stave-barrel-ref.jpg`. To be shown in
`sheet.png` and `sheet_close.png`.

## Kay's answer

> Wear: "B, used and dry (Recommended)". Build: "Yes, build and bake it (Recommended)" (2026-12-27, with `docs/briefs/stave-barrel-ref.jpg`)

For: stave_barrel.
