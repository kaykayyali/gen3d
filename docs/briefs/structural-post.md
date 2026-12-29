---
purpose: Subject brief for System 1 of the lamppost decomposition — Rust layout/fastener mechanics and the universal structural_post source-part generator (D-10, D-11, D-14, D-15)
owner: kaykayyali
issue: "#39"
last-reviewed: 2026-12-29
---

# Brief: Structural Post (`structural_post`) — System 1 of 4

System 1 of the 4-system lamppost / street-fixture decomposition:

1. **System 1 — Flanged Post / Pole / Pedestal (`structural_post`, this brief)** + Rust `shape::layout` & `shape::fastener`
2. System 2 — Fastened Plate / Collar / Bolt-Pattern
3. System 3 — Curved Pipe / Bracket Arm
4. System 4 — Luminaire / Optical Enclosure

Real-world engineering standards referenced:

- EN 40 (*Lighting columns*, Parts 1–5): tapered octagonal steel shafts, base compartments/handholes, flange-plate mounting, and post-top tenon vs side-entry bracket interfaces — [Irish Standards EN 40-2](https://www.standards.ie/) and [Valmont Structures Europe](https://www.valmontstructures.eu/).
- AASHTO *LRFD Specifications for Structural Supports for Highway Signs, Luminaires, and Traffic Signals* (1st Ed. + interims): cantilever wind-load path, baseplate gussets, anchor bolt circles, and fatigue-critical handhole reinforcement — [AASHTO Publications](https://www.transportation.org/).
- ISO metric fastener standards:
  - ISO 4014 — Hexagon head bolts (partial thread)
  - ISO 4032 — Hexagon regular nuts (style 1)
  - ISO 7089 — Plain washers (normal series, grade A)
  - ISO 4762 — Hexagon socket head cap screws (SHCS)

## Why build it

Existing `pole_mast.rhai` bundles the vertical shaft, baseplate, wiring hatch, cantilever/double/cross arm, luminaire head, and ceramic insulators inside one monolithic script, so callers cannot reuse just the structural shaft with a different arm, luminaire, or street fixture. Existing `structural_column.rhai` covers straight building columns (`ibeam`, `box`, `round`, `timber`) but has no taper, no handhole cutout, no fluted cast-iron column profile, no molded pedestal plinth, no timber saddle-shoe through-bolts, and no mid-shaft mount rings.

Separating pure mechanics into Rust (`shape::layout`, `shape::fastener`) and isolating the vertical load-bearing member into `structural_post` gives every civil, industrial, sci-fi, and rustic/frontier scene one reusable, standards-grounded post/pole/pedestal primitive that snaps cleanly to bases, collars, arms, lamps, boxes, and signs without bespoke forks. Seen from full street-corridor distance down to hero close-ups of anchor studs, handhole gaskets, and fluting.

## What the real thing is for

Carries vertical dead load and lateral wind/cantilever bending moment from overhead luminaires, traffic signals, banner/bracket arms, CCTV masts, electrical disconnect boxes, and signage down into a concrete foundation, deck slab, or ground plinth. A good one puts steel where bending moment peaks (wider base, optional radial gussets, tapered shaft), protects internal wiring with a flush recessed handhole near ground level, offers standardized top interfaces (slip-fit tenon, bolted flange, open receiver socket, or weather cap), and maintains flat/tangent mount zones clear of gussets and weld seams.

## How it is made and held

### Layer A — Universal Rust mechanics (`crates/shape` + `crates/gen-script` bindings)

#### 1. `shape::layout` (`crates/shape/src/layout.rs`)

| Function | Signature / Parameters | Behavior & Contract |
|---|---|---|
| `pattern_circle` | `(origin, normal, radius, count, phase_deg)` | Returns `count` orthonormal frames/positions around `origin` in the plane perpendicular to `normal`. Default `phase_deg = 180.0 / count` so fasteners straddle principal centerlines (matching flange practice in `scripts/_conn.rhai`). Fails with `Err(String)` when `count == 0` or `radius <= 0.0` or `normal` is degenerate. |
| `pattern_rect` | `(frame, w, h, cols, rows, inset, mode)` | `mode` in `"perimeter" \| "grid" \| "corners"`. Distributes points in `frame`'s local XY plane inset by `inset` from each edge (`w - 2*inset`, `h - 2*inset`). Refuses `inset < 0.0`, `2*inset >= min(w, h)`, invalid `mode`, or `cols`/`rows` below minimum for the chosen mode (`corners` requires 4 corner points). |
| `array_radial` | `(parts, origin, axis, count, phase_deg)` | Clones `parts` into `count` equally spaced angular instances about `(origin, axis)` starting at `phase_deg`, suffixing instance names deterministically. Refuses `count == 0` or degenerate `axis`. |
| `mirror_pair` | `(parts, origin, normal)` | Keeps the original `parts` and appends reflected twins via `shape::poly::mirror_part` (preserving outward winding and UV handedness). Refuses degenerate `normal`. |
| `snap_port` | `(child_port, target_pos, target_dir, roll_deg)` | Computes rigid `Xf` aligning `child_port.dir` anti-parallel to `target_dir` (`Xf::align_dirs(child_port.dir, -target_dir)`), applying `roll_deg` about `target_dir`, and translating `child_port.pos` onto `target_pos`. Validates `kind` compatibility (and optional gender/size check in the full port-to-port overload used by `gen-script`'s `snap`), returning actionable `Err(String)` naming both ports and expected `kind`. |

#### 2. `shape::fastener` (`crates/shape/src/fastener.rs`)

ISO metric fastener table (`M6`–`M30`, millimetres; minimum clearances per bolted-joint practice: `min_edge = 1.5 * M`, `min_pitch = 2.5 * M`):

| Size (`M`) | Pitch (`P`) | Hex AF (`s`, ISO 4014/4032) | Hex Head `h` (`k`, ISO 4014) | Nut `h` (`m`, ISO 4032) | Washer OD (`d2`, ISO 7089) | Washer `t` (`h`, ISO 7089) | Socket Cap OD (`dk`, ISO 4762) | Socket Cap `h` (`k`, ISO 4762) | Allen Key (`s`, ISO 4762) | `min_edge` (`1.5×M`) | `min_pitch` (`2.5×M`) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| M6 | 1.00 | 10.0 | 4.0 | 5.2 | 12.0 | 1.6 | 10.0 | 6.0 | 5.0 | 9.0 | 15.0 |
| M8 | 1.25 | 13.0 | 5.3 | 6.8 | 16.0 | 1.6 | 13.0 | 8.0 | 6.0 | 12.0 | 20.0 |
| M10 | 1.50 | 16.0 | 6.4 | 8.4 | 20.0 | 2.0 | 16.0 | 10.0 | 8.0 | 15.0 | 25.0 |
| M12 | 1.75 | 18.0 | 7.5 | 10.8 | 24.0 | 2.5 | 18.0 | 12.0 | 10.0 | 18.0 | 30.0 |
| M16 | 2.00 | 24.0 | 10.0 | 14.8 | 30.0 | 3.0 | 24.0 | 16.0 | 14.0 | 24.0 | 40.0 |
| M20 | 2.50 | 30.0 | 12.5 | 18.0 | 37.0 | 3.0 | 30.0 | 20.0 | 17.0 | 30.0 | 50.0 |
| M24 | 3.00 | 36.0 | 15.0 | 21.5 | 44.0 | 4.0 | 36.0 | 24.0 | 19.0 | 36.0 | 60.0 |
| M30 | 3.50 | 46.0 | 18.7 | 25.6 | 56.0 | 4.0 | 45.0 | 30.0 | 22.0 | 45.0 | 75.0 |

Closed-solid constructors (each returns watertight `Part`(s) scaled to `detail_level()` 0/1/2 with `UV_TILE_MM` UVs):

- `hex_bolt_washer(name, mat, origin, normal, size_m, shank_len)`: ISO 7089 plain washer + ISO 4014 hex head (+ chamfered top cap at `detail_level() >= 2`; plain hex at `0`). Embeds `-1.0 mm` into mating face for clean CSG union.
- `anchor_stud(name, mat, origin, normal, size_m, projection_mm)`: ISO 7089 washer + ISO 4032 leveling/top hex nut + threaded stud stub projecting above nut.
- `socket_cap(name, mat, origin, normal, size_m, head_flush, counterbore)`: ISO 4762 cylindrical socket-head cap screw with recessed Allen socket; when `counterbore = true`, returns an accompanying oversized clearance pocket cutter (`dk + clearance`, depth `k + 1.2 mm`) so host flanges cut cleanly and seat the head flush/sub-flush (`<= -0.35 mm`).
- `rivet_domed(name, mat, origin, normal, size_m)`: button/domed structural rivet head for collars, clamps, and historic riveted bases.
- `validate_fastener_pattern(points, size_m, min_edge_clearance) -> Result<(), String>`: checks every pair distance (`pitch >= 2.5 * M`) and every supplied edge clearance (`edge >= 1.5 * M`). Returns actionable `Err(String)` naming the offending indices, measured mm value, ISO size `M`, and required minimum limit.

Note: `hex_bolt_washer`, `anchor_stud`, `socket_cap`, and `rivet_domed` replace ad-hoc inline bolt/nut geometry in new scripts while keeping existing `scripts/_hardware.rhai` helpers compatible (`D-15`).

### Layer B — Universal source part (`scripts/structural_post.rhai`, `role: "sub_assembly"`)

**Vertical structural member ONLY** — zero hardcoded bracket arms, luminaires, cross-arms, insulators, or signs. Stands upright along `+Z` from `Z = 0` to `Z = height`, centered on `(0, 0)`.

- **Base assemblies (`base_kind`)**:
  - `flanged_plate`: square chamfered or octagonal baseplate (`bp_t = 22..36 mm`) + 4 or 8 `anchor_stud` / `hex_bolt_washer` / `socket_cap` fasteners placed via `pattern_rect(..., "corners")` or `pattern_circle(...)` + radial stiffener gussets via `array_radial(...)` validated by `validate_fastener_pattern`.
  - `pedestal_plinth`: molded octagonal/round cast-iron or concrete stepped plinth skirt (`~15–22%` of height, capped by a swaged transition collar) bolted down with 8 straddling fasteners.
  - `concrete_collar`: cylindrical/chamfered precast concrete collar pier embracing shaft base with chamfered drip edge and anchor flange ring.
  - `timber_shoe`: galvanized steel U-channel saddle shoe anchored down to a concrete collar/pad with 4 base fasteners and 2 horizontal cross through-bolts (`mirror_pair`) clamping the timber butt clear of ground moisture.
- **Handhole (`handhole`)**:
  - `recessed_oval` / `recessed_rect`: reinforced welded frame boss + recessed cover plate with tamper-resistant fasteners and perimeter rubber gasket, placed at `z = min(950, height * 0.24)` facing `-Y` (or rotated clear of gussets). **Explicitly refused on solid `timber` material** (`throw` naming the invalid combo).
  - `none`: continuous shaft face (used for solid timber or compact stanchions).
- **Top termination (`top_kind`)**:
  - `tenon`: stepped slip-fit cylindrical spigot (`Ø60 mm` default when `top_r >= 35 mm`, else proportional) for post-top luminaires or bracket slip-fit collars.
  - `flange`: bolted circular flange plate with `pattern_circle` fasteners (validated by `validate_fastener_pattern`) ready for `caged_lamp` / bolted fixture heads.
  - `socket`: hollow open receiver socket with collar lip and set-screw bosses for plug-in masts/arms.
  - `cap`: beveled domed/flat weather cap closing the top against rain ingress.
- **Mount rings (`mount_rings`)**: optional array of fractional (`0.0..=1.0`) or absolute mm heights placing structural clamp/weld collar bands with typed `ring_<i>` `Port`s and unobstructed tangent `Site`s.

## What moves, carries and connects

**Static rigid assembly** (no moving hinges or slides — `moves` omitted, rigid same-material parts merge cleanly so `not_merged` is empty). Load travels from attached fixtures -> `top` / `ring_<i>` / `face_<i>_front` -> shaft shell/web -> transition collar / radial gussets -> baseplate / plinth / saddle shoe -> anchor bolts -> foundation.

### Typed `Port` & `Site` contract

| Name | Type | `kind` | `gender` | Position & Outward Normal | Nominal `size` / `radius` |
|---|---|---|---|---|---|
| `base` | `Port` | `"pole_base"` | `"male"` | `(0, 0, 0)`, dir `[0, 0, -1]` | `size = baseplate_span`, `radius = baseplate_outer_r` |
| `top` | `Port` | `tenon`: `"pole_top"`, `flange`: `"flange"`, `socket`: `"pole_socket"`, `cap`: `"pole_cap"` | `tenon`/`cap`: `"male"`, `flange`: `"sym"`, `socket`: `"female"` | `(0, 0, height)`, dir `[0, 0, +1]` | `tenon`: `size = tenon_d` (`60` default), `flange`: `size = flange_od`, `socket`: `size = bore_d`, `cap`: `size = top_r * 2` |
| `ring_<i>` | `Port` | `"mount_ring"` | `"female"` | `(0, 0, ring_z_i)`, dir `[0, 0, +1]` | `size = r(ring_z_i) * 2`, `radius = r(ring_z_i) + band_t` |
| `face_<i>_front` | `Site` | — | — | Exact tangent plane on shaft at `-Y` (and `face_<i>_back`/`_left`/`_right` when `radial_sites: true`) at `r(z_i)` | Width `<=` flat face chord (or `>= 2 * r_i * sin(pi/8)` for polygonal / bounded chord for `round`), height clear of base gussets, transition collar, handhole boss, and top fitting |

Clearance rule: every emitted `Site` MUST compute its exact surface radius `r(z)` (accounting for `tapered`, `stepped`, or `straight` profile) and clip its vertical Z band to stay strictly outside gusset height, pedestal plinth collar, handhole opening frame (+`40 mm`), mount-ring bands, and top flange/socket clearance.

### Neighbor integration check (verified against current repo scripts)

- `scripts/electrical_box.rhai` already exposes `site("back", [0,0,-1], [0,0,0], [w,h])`, `site("front", ...)`, `port("conduit_bottom", ...)`, and `port("conduit_top", ...)`. `on_site("box", box, "face_0_front", #{ child_site: "back" })` snaps natively.
- `scripts/foundation_block.rhai` currently exposes **no `Port`s or `Site`s** (only `m.report("top", h)`). Step 2 composition places `structural_post` at `z = foundation_top` using the reported height (and flags whether `foundation_block` should gain a typed `top` `Site`/`Port` in a follow-up PR).
- `scripts/caged_lamp.rhai` currently exposes **no `Port`s or `Site`s** (`fits.ports: []`; it hangs from an overhead conduit run). Step 2 industrial composition seats/aligns it visually on `top` flange as a proof stand-in until System 4 provides the universal Luminaire/Optical Enclosure with typed ports.

## What touches it

- **Base zone (`0..400 mm`)**: street splash, de-icing salt, lawn-trimmer scrapes, dog/pedestrian scuffs, and ponding water at concrete collar joints (`crevices`, `dirt`, `watermarks`, `grime`).
- **Mid-shaft (`800..2200 mm`)**: hands leaning on the post, handhole servicing tool chips around fasteners, tape/poster adhesive residue, and strapped brackets/boxes (`edges`, `scratches`, `chips` on painted steel).
- **Upper shaft & top (`> 2200 mm`)**: rain streaks down flutes/seams, UV chalking, bird droppings, and wind-blown dust on top flange ledges (`dust`, `stains`).
- **Protected interiors**: inside recessed handhole gasket grooves and under flange gusset overhangs (`crevices` without heavy UV chalking).
- **Non-corroding substances**: `galvanized`, `precast_concrete`, `concrete`, `wood`, `sealed_hardwood`, and `rubber` MUST carry `corrosion: false` in `materials.yaml` so they never pick up ferrous rust even under global `rusted_out` conditions.

## What varies

### Exact parameter table

| Parameter | Type / Range / Enum | Default | Physical Effect |
|---|---|---|---|
| `height` | float `600..12000` mm | `6000` | Total height from `Z = 0` to `top` port plane |
| `base_r` | float `40..280` mm | `120` | Outer radius (or half-width for `square_chamfered`/`h_beam`) at shaft base |
| `top_r` | optional float `24..base_r` mm | `0.54 * base_r` (`tapered`), `0.78 * base_r` (`stepped`), `base_r` (`straight`) | Upper shaft radius; refused if `> base_r` |
| `section` | `"round" \| "octagonal" \| "hex" \| "square_chamfered" \| "fluted" \| "h_beam"` | `"octagonal"` | Cross-section profile (`fluted` uses concave semicircular flutes around circumference; `h_beam` uses rolled steel web + flanges) |
| `profile` | `"tapered" \| "stepped" \| "straight"` | `"tapered"` | Axial transition along height (`stepped` adds swaged collar at step height) |
| `base_kind` | `"flanged_plate" \| "pedestal_plinth" \| "concrete_collar" \| "timber_shoe"` | `"flanged_plate"` | Base anchoring hardware and load-transfer geometry |
| `material_kind` | `"galv_steel" \| "painted_steel" \| "cast_iron" \| "concrete" \| "timber"` | `"galv_steel"` | Primary shaft substance & default fastener/trim pairing |
| `handhole` | `"none" \| "recessed_oval" \| "recessed_rect"` | `"recessed_oval"` (`none` for `timber`) | Access opening near base with frame boss, gasket, cover, and fasteners |
| `top_kind` | `"tenon" \| "flange" \| "socket" \| "cap"` | `"tenon"` | Top termination geometry and typed `top` `Port` |
| `mount_rings` | array of floats (each `0.0..=1.0` fraction OR `> 1.0` mm height) | `[]` | Places clamp/weld collar bands with `ring_<i>` `Port`s and clear `Site`s |
| `radial_sites` | optional bool | `false` | Emit `_back`, `_left`, `_right` sites in addition to `face_<i>_front` |
| `paint` | optional paint name | material default | Overrides primary shaft paint color while keeping `of` substance valid |
| `trim` | optional paint name | `"bright"` | Overrides fastener/hardware trim finish |

### Invalid combinations refused (actionable `Err` / `throw`)

- `height` outside `600..12000` or `base_r` outside `40..280`.
- `top_r > base_r` or `top_r < 24` or `top_r != base_r` when `profile == "straight"`.
- `handhole != "none"` with `material_kind == "timber"` (solid timber poles cannot carry recessed steel handhole pockets).
- `base_kind == "timber_shoe"` with `material_kind == "concrete"` or `material_kind == "cast_iron"` (saddle shoes clamp rectangular/round timber posts).
- `section == "h_beam"` with `material_kind == "timber"` or `material_kind == "concrete"` or `profile == "tapered"` (rolled H-beams are straight/stepped metal sections).
- `section == "fluted"` with `material_kind == "timber"` or `section == "fluted"` + `handhole == "recessed_rect"` on `base_r < 75 mm` (too narrow for frame boss clear of flutes).
- Any `mount_rings` entry falling inside the base gusset/plinth zone, overlapping the handhole frame (+`40 mm`), exceeding `height - top_clearance`, or closer than `120 mm` to another ring.
- Any generated fastener ring or rectangular bolt layout failing `shape::fastener::validate_fastener_pattern` (`pitch < 2.5 * M` or `edge < 1.5 * M`).

### 4-genre reuse matrix (zero forks)

| # | Genre / Role | Key Parameters | Exact Neighbor Snap / Integration |
|---|---|---|---|
| 1 | **Modern Civil Street** — 6 m tapered octagonal highway light pole | `height: 6000, base_r: 120, section: "octagonal", profile: "tapered", base_kind: "flanged_plate", material_kind: "galv_steel", handhole: "recessed_oval", top_kind: "tenon"` (`Ø60` spigot), 4 × M20 `anchor_stud` + 4 radial gussets | `base` (`pole_base`, male) seated onto `foundation_block` top (`z = h_top`); System 3 bracket arm / System 4 luminaire slip-fits `top` (`pole_top`, male) |
| 2 | **Industrial / Dieselpunk Plant** — 3.6 m stepped fluted cast-iron column | `height: 3600, base_r: 110, section: "fluted", profile: "stepped", base_kind: "pedestal_plinth", material_kind: "cast_iron", handhole: "none", top_kind: "flange"`, 8 straddling plinth bolts + swaged transition collar | `top` (`flange`, sym) hosts `caged_lamp` (Step 2 visual proof stand-in; System 4 fixture snaps directly once built) |
| 3 | **Sci-Fi / Tactical Outpost** — 4.2 m straight chamfered H-beam heavy steel mast | `height: 4200, base_r: 115, section: "h_beam", profile: "straight", base_kind: "flanged_plate", material_kind: "painted_steel", handhole: "none", top_kind: "socket"`, gusseted deck flange + counterbored ISO 4762 `socket_cap` screws, `mount_rings: [1600]` | `electrical_box` (`style: "disconnect"`) mounts onto `face_0_front` via `child_site: "back"`; open `top` (`pole_socket`, female) receives antenna/sensor mast |
| 4 | **Rustic / Post-Apoc Frontier** — 4.5 m tapered timber utility post | `height: 4500, base_r: 125, section: "round", profile: "tapered", base_kind: "timber_shoe", material_kind: "timber", handhole: "none", top_kind: "cap"`, galvanized steel saddle shoe on concrete collar + cross through-bolts + iron clamp bands (`mount_rings: [1800, 3200]`) | `face_0_front` hosts side utility/lantern bracket or `electrical_box` (`style: "junction"`); clamp bands expose `ring_0`/`ring_1` (`mount_ring`, female) for guy wires or cross-brackets |

## How the program does it

- **Rust kernels & UV scale**:
  - `fluted` and `h_beam` shafts loft/sweep continuous cross-sections along `+Z` with arc-length continuous UVs normalized by `UV_TILE_MM = 1500.0` (`Part::loft` / `profile_sweep`), keeping seams aligned to a whole number of wear tiles (`WEAR_MM`) and preserving crisp crease normals (`>= 40°` crease angle splits hard H-beam/octagonal edges while smoothing cylindrical flutes).
  - `flanged_plate`, `pedestal_plinth`, `concrete_collar`, and `timber_shoe` reuse `shape::layout` (`pattern_circle`, `pattern_rect`, `array_radial`, `mirror_pair`) and `shape::fastener` (`hex_bolt_washer`, `anchor_stud`, `socket_cap` with counterbore CSG cut, `rivet_domed`).
- **Lean semantic material budget (`<= 5` materials per generated post)** using verified `crates/shape/src/materials.yaml` `of` substances:
  1. Primary shaft material (`galvanized` / `powder_coat` or `enamel` / `cast_iron` / `precast_concrete` / `wood`)
  2. Structural hardware / baseplate / shoe / collar (`steel` or `galvanized`)
  3. Fasteners / studs / bolts (`ground_steel` or `galvanized`)
  4. Handhole gasket / elastomer seal (`rubber`, only when `handhole != "none"`)
  5. Optional plinth/collar pad (`precast_concrete`, only on `concrete_collar` / `timber_shoe`)
- **D-15 single current standard**: supports `realistic`, `styled`, and `cartoony` art styles; `detail_level()` `0`/`1`/`2` scales facet counts, flute resolution, bevels, and bolt cap detail; passes `--atlas`, `--godot`, `--collision`, rigid CSG merge (`not_merged: []`), `shape::touch` connectivity (`assembly_connected`), `crates/gen3d/tests/sweep.rs`, `cargo test --test uniformity`, and `gen3d audit`.
- **Known limits**: cannot represent internal conduit wiring inside hollow poles, rolled thread helices on anchor studs (represented as stepped cylinders), or wood knots/bark checks beyond procedural `wood` texture variation.
- **Verification pictures**:
  - Step 2 (`PREVIEW`, unbaked): 4-genre lineup `sheet.png` + `sheet_close.png` (anchor studs, counterbored `socket_cap`, flutes, `timber_shoe` through-bolts) + `sheet_joins.png` (handhole seating, plinth-to-shaft transition collar, `electrical_box` on `face_0_front`) + `sheet_faces.png` / `sheet_uv.png` + red/green Rust unit tests for `shape::layout` and `shape::fastener`.
  - Step 3 (`BAKED 2048`): `review/studio.sh --bake --size 2048` on all 4 genre fixtures confirming UV continuity, wear placement (no rust on `galvanized`/`concrete`/`wood`), crisp normal splits on `h_beam`/`octagonal`/`fluted`, and zero dark/disconnected renders.

## What it covers

### structural_post

Universal vertical structural member (tapered, stepped, or straight; round, octagonal, hex, chamfered square, fluted, or H-beam) with flanged plate, molded pedestal plinth, concrete collar, or timber saddle-shoe base, optional recessed handhole, configurable top termination (`tenon`, `flange`, `socket`, `cap`), ISO metric fasteners built via `shape::fastener` and placed via `shape::layout`, and typed `Port`/`Site` contracts — zero hardcoded arms or luminaires. Shown in Step 2 `PREVIEW` and Step 3 `BAKED` `sheet.png`, `sheet_close.png`, `sheet_joins.png`, `sheet_faces.png`, and `sheet_uv.png`.

## Kay's answer

> "Lamppost / Street Fixture — breaks into 4 universal systems: (1) Flanged Post/Pole/Pedestal, (2) Fastened Plate/Collar/Bolt-Pattern, (3) Curved Pipe/Bracket Arm, (4) Luminaire/Optical Enclosure"
> "Approve Step 1 spec as-is — proceed to Step 2" (2026-12-29; both selected as recommended options in session interview)

For: structural_post
