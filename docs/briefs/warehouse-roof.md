---
purpose: The brief of the Wave A1 modular warehouse roof and rooftop-equipment kit (5 generators on the 4000 x 4000 mm bay grid)
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-26
---

# Brief: warehouse roofs and rooftop gear (5 generators)

No generated reference image was attached (image generator returned HTTP 503 capacity error on 2026-12-26); Kay approved proceeding directly from real-world industrial specs:
- Flat industrial parapet roofs: 250 mm parapet wall thickness matching `workshop_wall_bay`, 300–1200 mm parapet height above finished roof (AFR), dark steel coping cap, scupper drain notch, 600–900 mm clearance from parapet wall to roof curb edges.
- Bilco / Karp / Greenheck curb standards: ladder access roof hatch `762 × 914 mm` clear opening on a `305 mm` steel curb with outward mounting flange; industrial skylight curb `1000 × 1000` to `1200 × 2400 mm` at `150–300 mm` curb height above finished roof membrane.
- Commercial rooftop HVAC condensers: louvered sheet-metal cabinet on steel curb rails, recessed top circular fan shroud with rotating impeller blades and wire guard ring, copper refrigerant line ports.
- NYC wooden rooftop water tanks: `3050–4000 mm` (10–13 ft) nominal diameter staved cedar/redwood barrel (`2500–3600 mm` tall) bound by tensioned galvanized/iron hoops, conical roof, elevated `2400–4500 mm` on a braced 4-leg steel trestle with steel dunnage beams, access ladder, and central insulated riser pipe.
- Eaves gutters: `4000 mm` bay-spanning box or half-round sheet-metal trough with rear fascia hanger brackets, end caps, and bottom circular drop outlet matching `rain_downspout`'s `eave_inlet` port.

## Why build it

With `workshop_wall_bay`, `factory_window`, `roller_shutter`, `street_awning`, and `rain_downspout` shipped, `gen3d` could build warehouse street walls but could not cap them into complete buildings. These five pieces snap directly onto `bay_top` (`4000 mm` X-grid, `250 mm` wall thickness), complete both flat urban parapet and pitched corrugated warehouse silhouettes, and supply the signature rooftop equipment shared across the *Workshop*, *New York City*, *Survival Construction*, and *Houses* packs.

## What the real thing is for

Closing a modular building against rain and snow (`warehouse_roof_bay`), directing runoff into downspouts (`eaves_gutter`), admitting daylight and roof maintenance access (`roof_skylight_hatch`), housing building cooling/ventilation (`rooftop_ac_unit`), and storing gravity-fed domestic and fire-suppression water (`rooftop_water_tank`).

## How it is made and held

- `warehouse_roof_bay`: structural `200 mm` slab deck (optionally with an exact `extrude` opening cutout for a hatch or skylight). In `flat` mode: `250 mm` perimeter parapet walls on selected open edges (`parapets`: `front`, `sides`, `back`, `all`, `none`), stepped dark-steel coping cap (`profile_sweep`), and scupper notch. In `shed` or `gable` mode: sloped double-sided corrugated steel deck (`corrugated_roof_sheet`), exposed steel eaves/ridge beams, gable end infill triangles, ridge cap (`profile_sweep`), and fascia bargeboards.
- `roof_skylight_hatch`: insulated welded steel curb with outward base flange (`extrude` hollow curb ring via `rect2` hole). In `skylight` mode: mitered steel glazing frame (`surround_xz`), T-mullions, rabbeted glass panes. In `hatch` mode: flanged overlapping steel lid with cross stiffeners, rear barrel hinges, and front brass latch handle (`MOTION_0_turn` 0–95°).
- `rooftop_ac_unit`: twin steel mounting curb rails, louvered sheet-metal cabinet with recessed top circular fan opening (`extrude` outer + circular hole), side louver slat banks (style-aware density), circular sheet-steel fan shroud ring, pitched multi-blade rotating impeller (`MOTION_0_turn`), concentric wire fan guard rings, side electrical disconnect box, and dual copper refrigerant ports.
- `rooftop_water_tank`: four braced steel trestle legs standing on bolted baseplates, horizontal girts and diagonal cross-bracing, upper steel dunnage beams carrying a circular timber platform deck, lathe-turned staved wooden barrel with vertical stave ribs, tensioned iron hoops with turnbuckle lugs, conical pitched roof with overhang & finial vent cap, vertical side access ladder (`mirrored` rails + rung array), and central insulated riser pipe (`hollow_tube` + bottom flange port).
- `eaves_gutter`: `profile_sweep` U-box or half-round open-top gutter trough (closed manifold wall thickness), optional end caps (`mirrored`), bolted fascia hanger brackets evenly spaced along the run, and a vertical circular drop outlet tube (`hollow_tube`) connecting to `rain_downspout`.

## What moves, carries and connects

- `warehouse_roof_bay` snaps onto `workshop_wall_bay`'s `bay_top` via `arch_stack` (bottom `Z = 0`), chains horizontally via `arch_bay` (±X/±Y), and exposes top `roof_deck` mounting `site`s plus `eave_gutter` edge ports.
- `roof_skylight_hatch` mounts on `roof_deck` (`bottom Z = 0`). In `hatch` mode the lid pivots open 0–95° about its rear hinge (`MOTION_0_turn`).
- `rooftop_ac_unit` rests on steel curb rails (`Z = 0`), spins its top impeller blade assembly (`MOTION_0_turn`), and exports typed copper refrigerant/power `Port`s (`suction`, `liquid`, `power`).
- `rooftop_water_tank` transfers weight through its four trestle legs and baseplates to `Z = 0`, and exports a flanged `riser_bottom` port pointing `-Z`.
- `eaves_gutter` bolts along `-Y` fascia (`y = 0` mounting plane) and exports a `-Z` `downspout_out` port matching `rain_downspout`'s `eave_inlet`.

## What touches it

Sun, wind, rain, and standing water across coping caps, roof membranes, corrugated ribs, skylight glass, louvers, gutter troughs, and tank roof. Boots and knee contact around roof hatches, tank ladder rungs, and AC service panels. Oil/rust streaks below steel hoops, AC condensate pan, and coping drip edges.

## What varies

- `warehouse_roof_bay`: `box` (`w` 2000–6000, `d` 2000–6000, `deck_t` 150–300 mm), `mode` (`flat` | `shed` | `gable`), `pitch` (5–25° for pitched modes), `parapet_h` (300–1200 mm for flat), `parapets` (`front` | `sides` | `back` | `all` | `none`), `opening` (`none` | `skylight` | `hatch`), paints.
- `roof_skylight_hatch`: `kind` (`skylight` | `hatch`), `size` (`[w, d]`), `curb_h` (150–450 mm), `open` (0–95° for hatch), `cols` (0–5 mullions for skylight), paints.
- `rooftop_ac_unit`: `box` (`[w, d, h]`), `fans` (1 or 2), `angle` (impeller rotation 0–360°), `paint`, `trim`.
- `rooftop_water_tank`: `diameter` (2200–4200 mm), `barrel_h` (2200–4000 mm), `leg_h` (1800–4800 mm), `hoops` (5–10), `ladder` (`true` | `false`), paints.
- `eaves_gutter`: `length` (1000–6000 mm), `width` (100–240 mm), `depth` (90–200 mm), `section` (`box` | `half_round`), `outlet` (`left` | `center` | `right` | `none`), `closed_ends` (`true` | `false`), paints.
- All five adapt cleanly across `--art-style realistic`, `styled`, and `cartoony` with zero new Rust kernels.

## How the program does it

- Roof slabs with exact skylight/hatch openings and hollow steel curbs/AC top shrouds: `extrude` with inner holes (`crates/shape/src/poly.rs::extrude_poly`). Checked in `warehouse_roof_bay`, `roof_skylight_hatch`, and `rooftop_ac_unit` `sheet.png`.
- Coping caps, ridge caps, bargeboards, and box/half-round gutter channels: `profile_sweep` (`crates/shape/src/poly.rs::profile_sweep`). Checked in `warehouse_roof_bay` and `eaves_gutter` `sheet.png` / `sheet_joins.png`.
- Double-sided corrugated roof planes: `_arch.rhai::corrugated_roof_sheet`. Checked in `warehouse_roof_bay` `sheet.png`.
- Tapered conical tank roof, barrel staves, and flanged riser pipe: `lathe`, `rod`, and `hollow_tube`. Checked in `rooftop_water_tank` `sheet.png`.
- Symmetric rafters, ladder rails, end caps, and trestle legs: `mirrored`.
- Hinged hatch lid and rotating condenser fan: `m.turns` emitting `MOTION_0_turn` nodes.
- What the program cannot do: individual gravel pebbles on tar-and-gravel membranes (handled by `materials.yaml` / `BAKED` PBR noise on realistic, clean matte swatch on styled/cartoony) and sagging tension cables inside tank turnbuckles.

## What it covers

### warehouse_roof_bay
A `4000 × 4000 mm` modular warehouse roof deck supporting both flat parapet (`250 mm` parapet + coping cap + scupper) and low-pitch corrugated shed/gable modes with optional skylight/hatch cutout. Shown in `warehouse_roof_bay` `sheet.png`.

### roof_skylight_hatch
A curb-mounted industrial roof penetration: multi-pane framed wired-glass skylight or hinged steel ladder access roof hatch (`MOTION_0_turn`). Shown in `roof_skylight_hatch` `sheet.png`.

### rooftop_ac_unit
A commercial louvered HVAC condenser unit on steel curb rails with recessed top fan shroud, rotating impeller blades (`MOTION_0_turn`), wire guard rings, disconnect box, and copper refrigerant ports. Shown in `rooftop_ac_unit` `sheet.png`.

### rooftop_water_tank
A staved-wood & iron-hooped NYC rooftop water tank with conical roof, braced 4-leg steel trestle, dunnage beams, access ladder, and central hollow riser pipe. Shown in `rooftop_water_tank` `sheet.png`.

### eaves_gutter
A bay-spanning box or half-round sheet-metal eaves gutter with fascia hanger brackets, optional end caps, and circular drop outlet tube matching `rain_downspout`. Shown in `eaves_gutter` `sheet.png`.

## Kay's answer

> "Full 5-piece kit: warehouse_roof_bay, roof_skylight_hatch, rooftop_ac_unit, rooftop_water_tank, eaves_gutter"
> "Both flat parapet and low-pitch corrugated shed/gable modes on warehouse_roof_bay (4000 x 4000 mm bay grid)"
> "Approve Wave A1 without a generated image this turn (record this answer + real dimension specs in docs/briefs/warehouse-roof.md and build now)" (2026-12-26)

For: warehouse_roof_bay, roof_skylight_hatch, rooftop_ac_unit, rooftop_water_tank, eaves_gutter.
