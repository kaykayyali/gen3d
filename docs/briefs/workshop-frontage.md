---
purpose: The brief of the modular industrial warehouse street-frontage kit (5 generators on the 4000 x 3600 x 250 mm bay grid)
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-26
---

# Brief: modular workshop / warehouse street frontage (5 generators)

Reference sheet shown to Kay: `docs/briefs/workshop-frontage-ref.jpg` (4-panel architectural study, Panels A–D; Kay selected **Panel B** — corrugated steel and exposed steel I-beam warehouse bay with clerestory windows, corrugated awning, and exterior conduit — on the `4000 × 3600 × 250 mm` heavy factory bay grid).

Real-world structural precedents informing dimensions and joinery:
- Structural steel warehouse bays: standard 4.0 m column center-to-center bay with W180/HEB180-class rolled I-beam stanchions, 250 mm concrete/masonry lower dado plinth (~900 mm high to take forklift and pallet impacts), and trapezoidal box-rib corrugated steel wall cladding (160 mm rib pitch, 24 mm rib depth) above.
- Industrial steel-sash clerestory windows: rolled-steel Crittall-style Z/T-bar perimeter surround and mullions with a top-hung awning vent sash (opening 0–45°) and sloped weathered sill.
- Commercial rolling loading-bay shutters: interlocking galvanized steel laths (~75 mm slat pitch) running inside folded U-channel jamb guides into an overhead sheet-steel coil hood box, terminated by a heavy T-bar astragal and rubber floor weatherseal.
- Cantilevered industrial entrance awnings: sloped corrugated steel canopy (12° shed pitch) with perimeter drip fascia carried on welded triangular steel gusset brackets or diagonal tension tie-rods bolted to the facade.
- Commercial rainwater downspouts: 96–100 mm hollow galvanized sheet-metal pipe with a flared top collector hopper, upper swan-neck offset from the roof eave back to the facade, bolted standoff wall straps every ~1 m, slip-joint beaded collars, and an angled discharge shoe.

## Why build it

`gen3d` had interior machines, doors, and props, but no modular exterior building-shell kit capable of assembling streets, workshops, and factory frontages comparable to polygon asset packs across `realistic`, `styled`, and `cartoony` modes. These five pieces are viewed from 1 m to 20 m in first-person or isometric/third-person scenes and validate the Phase 2 geometry kernels (`extrude` with holes, `profile_sweep`, `loft_frames`, `hollow_tube`, `mirrored`) on real architectural joinery.

## What the real thing is for

Enclosing a working warehouse or repair bay against rain and wind while admitting daylight high above bench height (clerestory windows), opening wide for vehicles or pallet jacks (rolling shutter), sheltering doorways and loading docks from rain (cantilevered awning), and carrying roof runoff cleanly clear of the plinth (downspout). A good modular bay snaps flush to its neighbours along X and Z without gaps, z-fighting, or misaligned trims.

## How it is made and held

- `workshop_wall_bay`: 250 mm structural masonry/concrete core wall extruded with exact cutouts; cast-concrete lower dado plinth with sloped drip cap; trapezoidal corrugated steel exterior cladding panels; exposed rolled steel I-beam edge columns and roof coping fascia bolted through end plates; galvanized surface electrical conduit held by saddle clips into a cast junction box.
- `factory_window`: mitered steel perimeter surround frame lapping 30 mm over the exterior opening, sloped exterior sill, T-bar steel mullions and transoms, recessed flat glass pane, and hinged top-hung vent sash with side stay arm and brass latch.
- `roller_shutter`: left/right folded U-channel guide tracks bolted to jambs with hex anchors, overhead sheet-steel hood box with bolted end plates, interlocking profiled steel curtain slats, bottom T-bar with rubber seal, twin tubular pull handles, brass cylinder lock, and side key-switch box or hand-chain hoist.
- `street_awning`: wall ledger channel with hex bolts, sloped trapezoidal corrugated steel roof sheet, mitered front gutter/fascia and side cheek flashings, supported by either welded steel triangular gusset brackets or overhead diagonal tie-rods with clevis forks and wall anchor plates.
- `rain_downspout`: flared sheet-metal collector hopper head at the eave, hollow round or rectangular sheet-metal conductor pipe with swan-neck eave offset, beaded slip-joint collars, bolted standoff wall strap brackets, and bottom kick-out splash shoe or drain boot.

## What moves, carries and connects

- `workshop_wall_bay` carries the cladding, columns, and openings and exposes symmetric `arch_bay` (±X) and `arch_stack` (+Z) snap ports plus opening ports (`opening_window`, `opening_shutter`, `opening_door`) and exterior mounting `site`s (`sign_band`, `awning_mount`).
- `factory_window` has a hinged top-hung vent sash (`open`: 0–45°) exported as a pivoted `MOTION_0_turn` node about its upper hinge axis, plus an `opening_mount` male port.
- `roller_shutter` has a vertically sliding slatted curtain (`open`: 0.0–0.85 of opening height) exported as a `MOTION_0_slide` node along +Z, plus an `opening_mount` male port.
- `street_awning` transfers roof and wind load through its wall ledger and brackets/tie-rods into the facade (`y = 0` mounting plane, projecting to `-Y`) and exposes an underside `under_lamp` site.
- `rain_downspout` connects top hopper runoff down to ground discharge along the wall face (`y = 0` mounting plane) via bolted standoff straps.

## What touches it

Rain, wind, and sun across roof coping, corrugated ribs, window sills, awning sheets, and downspout hoppers (vertical grime streaks below sills, lintels, and fascia). Hands on the roller shutter pull handles, lock cylinder, key switch, and window vent latch. Boots, pallets, and road splash on the lower concrete dado plinth, shutter bottom rubber seal, and downspout kick-out shoe.

## What varies

- Bay size (`box`: `w` 1800–6000 mm, `t` 150–450 mm, `h` 2600–5000 mm; default `4000 × 250 × 3600`), layout (`clerestory` | `shutter` | `door_window` | `solid`), dado height, and conduit toggle.
- Window dimensions (`600–4000 × 100–450 × 500–2600 mm`), pane grid (`cols`, `rows`), and vent opening angle (`0–45°`).
- Shutter dimensions (`1200–4500 × 120–450 × 1800–4000 mm`), open fraction (`0.0–0.85`), and hoist mode (`switch` | `chain` | `none`).
- Awning width (`1000–6000 mm`), projection depth (`500–2200 mm`), roof pitch (`5–25°`), and support type (`brackets` | `tie_rods`).
- Downspout height (`1200–6000 mm`), pipe radius (`30–80 mm`), swan-neck offset (`60–400 mm`), profile (`round` | `square`), and bottom shoe (`kickout` | `drain`).
- All five accept palette paint names and render cleanly across `--art-style realistic` (full PBR bake), `styled` (palette gradient atlas + simplified crisp profiles), and `cartoony` (chunkier proportions + smooth palette atlas). What never varies: the `-Y` exterior facing convention, zero-fault closed solids, and exact port alignment on the 4000 × 3600 × 250 mm grid.

## How the program does it

- Concave wall shells with doorways and multiple window cutouts: `extrude` (`crates/shape/src/poly.rs::extrude_poly`) with inner hole bridging and ear-clipping. Checked in `workshop_wall_bay` `sheet.png` and `sheet_joins.png`.
- Exposed I-beams, roof coping fascia, window perimeter surround, shutter U-guides, and awning fascia: `profile_sweep` (`crates/shape/src/poly.rs::profile_sweep`) with planar corner miters. Checked in `workshop_wall_bay`, `factory_window`, `roller_shutter`, and `street_awning` `sheet.png` / `sheet_joins.png`.
- Tapered rainwater collector hopper: `loft_frames` (`crates/shape/src/poly.rs::loft_frames`). Checked in `rain_downspout` `sheet.png`.
- Genuine hollow cylindrical rainwater pipe with open bore at the discharge shoe: `hollow_tube` (`Part::sweep` with wall thickness). Checked in `rain_downspout` `sheet.png` and `sheet_joins.png`.
- Symmetric columns, shutter tracks, and awning brackets: `mirrored` (`crates/shape/src/poly.rs::mirror_part`).
- Pivoted vent sash and sliding shutter curtain: `m.turns` / `m.slides` emitting glTF `MOTION_0_turn` and `MOTION_0_slide` nodes.
- Shared profiles and snap ports live in `scripts/_arch.rhai`; shared paints and fasteners live in `scripts/_works.rhai`.
- What the program cannot do: individual corrugated sheet overlap screws at 100 mm pitch (modeled as structural seam trim and primary anchor bolts instead) and rolled curtain coil geometry hidden inside the closed hood box.

## What it covers

### workshop_wall_bay
A 4000 × 3600 × 250 mm modular industrial warehouse street bay (Panel B archetype) with concrete lower dado plinth, trapezoidal corrugated steel cladding, exposed steel I-beam edge columns, roof coping fascia, surface conduit, and snap-port cutouts (`clerestory`, `shutter`, `door_window`, `solid`). Shown in `workshop_wall_bay` `sheet.png`.

### factory_window
An industrial rolled-steel multi-pane clerestory or workshop sash window with mitered perimeter surround, sloped exterior sill, T-mullions, recessed glazing, and an operable top-hung awning vent sash (`MOTION_0_turn`). Shown in `factory_window` `sheet.png`.

### roller_shutter
A galvanized interlocking-slat warehouse loading-bay rolling shutter with bolted U-channel side guides, overhead coil hood box, bottom T-bar astragal with weatherseal and pull handles, key-switch or chain hoist, and vertical slide motion (`MOTION_0_slide`). Shown in `roller_shutter` `sheet.png`.

### street_awning
A cantilevered corrugated-steel warehouse entrance and window awning with wall ledger channel, sloped box-rib roof deck, perimeter drip fascia, and either welded steel gusset brackets or diagonal tension tie-rods. Shown in `street_awning` `sheet.png`.

### rain_downspout
An exterior warehouse rainwater conductor assembly with flared collector hopper head, hollow round or rectangular swan-neck pipe, beaded slip-joint collars, bolted wall standoff straps, and bottom kick-out shoe or drain boot. Shown in `rain_downspout` `sheet.png`.

## Kay's answer

> "Panel B: Corrugated steel & exposed I-beam warehouse bay (clerestory windows, corrugated awning, conduit)"
> "4000 mm full bay x 3600 mm tall ground floor x 250 mm masonry wall (heavier factory clearance)"
> "Full 5-piece frontage kit: workshop_wall_bay, factory_window, roller_shutter, street_awning, rain_downspout" (2026-12-26, with workshop-frontage-ref.jpg)

For: workshop_wall_bay, factory_window, roller_shutter, street_awning, rain_downspout.
