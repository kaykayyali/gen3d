---
purpose: Subject brief for System 2 of the lamppost decomposition — universal fastened_plate mount generator (flat plate, tapered clamp collar, gusseted bracket), lean Rust helpers, and structural_post ring_<i> Option A contract alignment (D-10, D-11, D-14, D-15)
owner: kaykayyali
issue: "#41"
last-reviewed: 2026-12-29
---

# Brief: Fastened Plate / Clamp Collar / Gusseted Bracket (`fastened_plate`) — System 2 of 4

System 2 of the 4-system lamppost / street-fixture decomposition:

1. System 1 — Flanged Post / Pole / Pedestal (`structural_post`) + Rust `shape::layout` & `shape::fastener`
2. **System 2 — Fastened Plate / Collar / Bolt-Pattern (`fastened_plate`, this brief)** + 3 universal Rust helpers + `structural_post` `ring_<i>` Option A contract fix
3. System 3 — Curved Pipe / Bracket Arm
4. System 4 — Luminaire / Optical Enclosure

Real-world engineering standards and references:

- ISO metric fastener & joint practice: ISO 4014 (hex head bolts), ISO 4032 (hex nuts), ISO 7089 (plain washers), ISO 4762 (socket head cap screws / SHCS), minimum edge distance `1.5 × M`, minimum pitch `2.5 × M`, and counterbore bottom margin (`plate_t >= socket_k + 2.5 mm`).
- Pole-mounting & split-collar practice (EN 40 / AASHTO structural supports): tapered wrap bands, U-bolt saddle brackets, and gusseted cantilever flanges that transfer shear and bending moment from flat hardware into round, polygonal, tapered, or H-beam shafts without daylight gaps or fastener-gusset collisions.

## Why build it

Existing `scripts/` has no `role: "mount"` generator: `rail_mount.rhai` covers Picatinny weapon rail accessories, `spring_mount.rhai` is a coil-spring machine isolator, `scripts/_rigging.rhai::pole_collar` is a thin guy-line eye ring without bolts or a flat pad, and `scripts/_conn.rhai::wall_arm` is a prototype pipe-rack strut. System 1 (`structural_post`) exposed two real physical gaps that block clean composition across genres:

1. On `g1_civil` (tapered octagonal highway pole), `face_0_front` at `z = 1900 mm` is only `78.3 mm` wide, whereas `electrical_box.rhai` requires a minimum width of `90 mm` (`on_site` rightly refuses it).
2. On `g4_frontier` (tapered round timber pole, `r(1800) = 104.7 mm`, `0.79°` taper), mounting a flat `130–150 mm` box tangent to `face_0_front` leaves an `18.5–24.0 mm` daylight gap at the box's vertical edges.

Building one universal `fastened_plate` mount system solves flat bolted/riveted plates, tapered wrap collars with dead-flush mounting pads, and gusseted shelf/socket brackets across civil, industrial, sci-fi, and rustic/frontier scenes with zero bespoke forks — reusable beyond lampposts on vehicles, consoles, bulkheads, tanks, and piping racks. Seen from street distance down to hero close-ups of counterbored SHCS pockets, U-bolt threads, gaskets, and collar taper seams.

## What the real thing is for

Provides the bolted, riveted, or clamped load-transfer interface between a structural support (flat wall, bulkhead, H-beam flange, octagonal column, or tapered round pole) and attached hardware (electrical junction/disconnect boxes, bracket arms, signage, conduits, sensors, or pipework). A good one seats dead-flush against both flat and curved/tapered bodies, places ISO fasteners at valid pitch and edge clearances strictly clear of gussets and bosses, supports counterbored flush heads where snag clearance matters, and exposes clean typed `Port` and `Site` surfaces for downstream attachments.

## How it is made and held

### Layer A — Minimal Universal Rust Mechanics (`crates/shape` + `crates/gen-script` bindings)

Reuses existing `shape::layout` (`pattern_circle`, `pattern_rect`, `array_radial`, `mirror_pair`, `snap_port`, `snap_port_to`), `shape::fastener` (`ISO_BOLT_SPECS` M6–M30, `hex_bolt_washer`, `anchor_stud`, `socket_cap`, `rivet_domed`, `validate_fastener_pattern`), and `shape::poly` (`extrude_poly`, `extrude_beveled`, `fillet_poly`, `loft_frames`, `curved_shell`, `mirror_part`) directly — zero duplication.

Adds only **3 lean, universal missing primitives** in Rust (plus Rhai bindings):

| Function | Signature / Behavior | Reusable Across |
|---|---|---|
| `shape::poly::tapered_arc_band` | `(name, mat, r_bot, r_top, height, wall_t, arc_start_deg, arc_span_deg, steps) -> Result<Part, String>`. Closed watertight curved-wall shell lofted from `r_bot` to `r_top` across `Z = -height/2 .. +height/2` with continuous arc-length UVs scaled by `UV_TILE_MM = 1500.0`. (Existing `curved_shell` only extrudes a constant-radius straight arc with zero taper.) Refuses `r_bot <= 0`, `r_top <= 0`, `height <= 1`, `wall_t < 1`, `arc_span_deg <= 5 \|\| > 360`. | Pole clamp collars, barrel hoops, tank straps, pipe saddles, vehicle fenders |
| `shape::fastener::validate_fastener_clearance` | `(points, normal, size_m, kind, plate_t, obstacles: &[([f64; 3], [f64; 3])]) -> Result<(), String>`. Enforces (a) counterbore bottom margin `plate_t >= spec.socket_k + 2.5` for counterbored `socket_cap` so pockets never punch through the back face, and (b) fastener envelope radius (`washer_od * 0.5` / `socket_d * 0.5` / `rivet_d * 0.5`) + `2.0 mm` wrench margin clear of obstacle AABBs (gussets, ribs, bosses, sockets). Returns actionable `Err` naming fastener index, obstacle index, measured gap, and required clearance. | Every bolted plate, bracket, flange, console panel, and chassis |
| `shape::fastener::validate_fastener_pattern_poly` | `(points, size_m, outline_2d) -> Result<(), String>`. Extends `validate_fastener_pattern` (which only checks centered `[hx, hy]` rects and circles) to verify all fastener pairs satisfy `pitch >= 2.5 × M`, every point lies inside the CCW 2D polygon, and minimum point-to-edge distance `>= 1.5 × M` — preventing bolts from overhanging 45° chamfered or octagonal corners. | Chamfered/octagonal baseplates, bolted plates, flanges, bulkhead hatches |

*Explicitly kept out of Rust:* U-bolt arcs, split clamp ears, saddle pad bridges, and receiver sockets stay in Rhai using existing `tube`, `extrude_beveled`, `mirror_pair`, `array_radial`, and `shape::fastener`.

### Layer B — Universal Source Part (`scripts/fastened_plate.rhai`, `role: "mount"`)

One canonical generator covering three universal mount architectures (`form`), zero forks:

- **`flat_plate`**: chamfered rectangle (`rect_chamfered`), rounded rectangle (`rect_rounded`), `octagonal`, or `round` plate fastened with `hex_bolt_washer`, `socket_cap` (optional sub-flush counterbore CSG cut), `rivet_domed`, or `anchor_stud` via `corners` / `perimeter` / `grid` / `circle` layouts. Optional recessed perimeter `rubber` gasket, optional raised central standoff boss (`boss_h`), optional symmetric stiffening `gussets` validated clear of bolt heads.
- **`clamp_collar`**: clamps onto any `round`, `octagonal`, `hex`, or `square_chamfered` shaft (straight or tapered via `shaft_d_bot` / `shaft_d_top`):
  - `split_two_bolt`: twin `tapered_arc_band` (or polygonal) split half-shells with `±X` clamping ears and opposing hex bolts (`mirror_pair`).
  - `u_bolt_saddle`: rear threaded U-bolt (`tube` arc + straight legs through saddle ears with washers/nuts) opposing a contoured front saddle bridge.
  - Extrudes a **dead-flush flat front mounting pad** (`pad_w × pad_h`) bridged solidly back to the shaft surface with zero daylight gap, exposing `pad_front` (`Site`) and `bracket_out` (`Port`).
- **`gusset_bracket`**: bolted backplate (`flat_plate` core) + perpendicular shelf plate or hollow receiver socket (`receiver_kind: "shelf" | "round_socket" | "rect_socket"`), braced by symmetric `mirror_pair` (2) or `array_radial` (3–4) chamfered stiffener gussets validated strictly clear of fastener heads and tool swing.

**Canonical coordinate frames:**
- `flat_plate` and `gusset_bracket`: back mating plane sits at `Z = 0` facing `-Z` (`mount_back`), plate/bracket protrudes along `+Z`. Matches `electrical_box.rhai` (`site("back", [0,0,-1], [0,0,0], [w,h])`) so `on_site(..., child_site: "mount_back")` aligns with zero rotation traps.
- `clamp_collar`: shaft axis runs along `+Z` centered at `(0, 0, 0)`, band spans `Z = -height/2 .. +height/2`. Flat mounting pad faces `-Y` (matching `structural_post.rhai`'s `face_0_front`). `collar_bore` sits at `(0, 0, 0)` facing `[0, 0, -1]` so `snap()` onto a `+Z` shaft port with `roll_deg: 0` preserves `+Z` up.

### Prerequisite Alignment — `structural_post.rhai` `ring_<i>` Option A

Fixes the `ring_<i>` contract mismatch discovered during System 2 design review (`scripts/structural_post.rhai` vs `crates/shape/src/layout.rs` `snap_port_to` tolerances of `5%` on `size` and `10%` on `radius` for `mount_ring`):

- Normalize `ring_<i>` so `size == 2.0 * radius` consistently and set `gender: "male"` (anti-parallel mating with `clamp_collar`'s `collar_bore` `dir: [0, 0, -1]`, `gender: "female"` or `"sym"`).
- Add `ring_band: bool` (default `true` for backward compatibility):
  - `ring_band: true`: draws the existing solid `ring_band_<i>` + `±X` clamping ears and reports the band outer diameter (`radius = rr + band_t`, `size = 2 * (rr + band_t)`).
  - `ring_band: false`: omits the pre-built solid band and ears, emitting a **bare-shaft datum port** (`radius = rr`, `size = 2 * rr`, `gender = "male"`, `dir = [0, 0, +1]`) so `clamp_collar` snaps directly onto the shaft with **zero geometric collision or penetration**.

## What moves, carries and connects

**Static rigid assembly** (no moving hinges or slides — `moves` omitted; rigid same-material parts merge cleanly so `not_merged` is empty). Load travels from attached fixture -> `pad_front` / `mount_front` / `shelf_top` / `bracket_out` / `receiver_out` -> gussets & mounting pad -> plate/backplate or split collar shell -> ISO fasteners / U-bolt -> host wall, H-beam, or tapered pole.

### Typed `Port` & `Site` contract

| Form | Name | Type | `kind` | `gender` | Position & Outward Normal | Nominal `size` / `radius` |
|---|---|---|---|---|---|---|
| `flat_plate` | `mount_back` | `Site` | — | — | `(0, 0, 0)`, dir `[0, 0, -1]` | `[width, height]` |
| `flat_plate` | `mount_front` | `Site` | — | — | `(0, 0, thickness + boss_h)`, dir `[0, 0, +1]` | clear inner rect inside bolt washers (or boss footprint when `boss_h > 0`) |
| `flat_plate` | `bracket_out` | `Port` | `"flange"` | `"sym"` | `(0, 0, thickness + boss_h)`, dir `[0, 0, +1]` | `size = min(width, height)`, `radius = min(width, height) * 0.5` |
| `clamp_collar` | `collar_bore` | `Port` | `"mount_ring"` | `"female"` | `(0, 0, 0)`, dir `[0, 0, -1]` | `size = shaft_d_mid`, `radius = shaft_d_mid * 0.5` (matches `structural_post` Option A `gender: "male"`, `dir: [0,0,+1]`) |
| `clamp_collar` | `pad_front` | `Site` | — | — | `(0, -pad_y, 0)`, dir `[0, -1, 0]` | `[pad_w, pad_h]` (clear of clamping ears and bolt heads) |
| `clamp_collar` | `bracket_out` | `Port` | `"bracket_mount"` | `"female"` | `(0, -pad_y, 0)`, dir `[0, -1, 0]` | `size = min(pad_w, pad_h)`, `radius = min(pad_w, pad_h) * 0.5` |
| `gusset_bracket` | `mount_back` | `Site` | — | — | `(0, 0, 0)`, dir `[0, 0, -1]` | `[width, height]` |
| `gusset_bracket` | `shelf_top` | `Site` | — | — | shelf center on upper face, dir `[0, +1, 0]` (when `receiver_kind == "shelf"`) | `[width_clear, shelf_d]` |
| `gusset_bracket` | `receiver_out` | `Port` | `round_socket`: `"pole_socket"` / `rect_socket`: `"bracket_mount"` / `shelf`: `"flange"` | `"female"` | exact socket mouth or shelf center, outward along `+Z` (or `+Y` per shelf) | `size = receiver_d`, `radius = receiver_d * 0.5` |

### Neighbor integration rules

- **`structural_post` (`ring_<i>`, Option A):** `snap("collar", collar, "collar_bore", "ring_0", 0)` mates `collar_bore` (`female`, `[0,0,-1]`) to `ring_0` (`male`, `[0,0,+1]`) with `size == 2 * radius` passing both `5%` `size` and `10%` `radius` checks in `snap_port_to`. When `ring_band: false`, the collar wraps the bare shaft cleanly with zero solid-band penetration.
- **`structural_post` (`face_0_front`):** `on_site("plate", plate, "face_0_front", #{ child_site: "mount_back" })` seats `flat_plate` or `gusset_bracket` flush on wide flats such as `g3_scifi` `h_beam` (`230 mm` wide >= `220 mm` plate). Always pass `child_site` explicitly so `on_site_child` does not rely on auto-detection.
- **`electrical_box` (`site("back")`):** `on_site("box", box, "pad_front", #{ child_site: "back" })` or `on_site("box", box, "mount_front", #{ child_site: "back" })`. `pad_front` defaults to `>= 150 × 180 mm`, comfortably exceeding `electrical_box`'s `[90, 110, 48]` minimum.
- **System 3 (`bracket_arm`, upcoming):** mates onto `clamp_collar`'s `bracket_out` (`kind: "bracket_mount"`, `female`) or `gusset_bracket`'s `receiver_out` (`kind: "pole_socket"` / `"bracket_mount"`, `female`).

## What touches it

- **Mating faces & gasket seams:** road spray, rain capillary ingress, and condensation trapped under mounting pads and behind bolt washers (`crevices`, `dirt`, `watermarks` on steel/cast iron; protected seam occlusion behind `rubber` gasket).
- **Fastener heads & ear lugs:** socket-wrench and spanner tool marks on hex flats, chamfer edges, and counterbore rims (`edges`, `scratches`, `chips` on `powder_coat`).
- **Bracket shelves & top lips:** wind-blown dust, pigeon/bird droppings, and rain streaking down gusset roots (`dust`, `stains`, `grime`).
- **Non-corroding substances:** `galvanized`, `anodized_aluminum`, `ground_steel`, and `rubber` MUST use verified `materials.yaml` `of` substances with `corrosion: false` so they never pick up ferrous rust under global weathering conditions.

## What varies

### Exact parameter table

| Parameter | Type / Range / Enum | Default | Physical Effect |
|---|---|---|---|
| `form` | `"flat_plate" \| "clamp_collar" \| "gusset_bracket"` | `"flat_plate"` | Selects mount architecture |
| `shape` | `"rect_chamfered" \| "rect_rounded" \| "octagonal" \| "round"` | `"rect_chamfered"` | Plate/backplate contour (`flat_plate`, `gusset_bracket`) |
| `width` | float `60..800` mm | `200` | Plate width (X) or OD for `round`/`octagonal` |
| `height` | float `60..800` mm | `200` | Plate height (Y); collar band width along Z for `clamp_collar` (`40..300`) |
| `thickness` | float `6..60` mm | `14` | Plate / backplate / band wall thickness |
| `fastener_kind` | `"hex_bolt_washer" \| "socket_cap" \| "rivet_domed" \| "anchor_stud"` | `"hex_bolt_washer"` | ISO metric fastener constructor from `shape::fastener` |
| `fastener_m` | enum `6, 8, 10, 12, 16, 20, 24, 30` | `10` | ISO metric nominal diameter `M` |
| `pattern` | `"corners" \| "perimeter" \| "grid" \| "circle"` | `"corners"` | Fastener layout via `shape::layout` |
| `cols` / `rows` | int `1..8` (`>= 2` for `perimeter`) | `2` / `2` | Rectangular pattern counts |
| `bolt_count` | int `3..16` | `6` | Circular pattern count |
| `inset` | float `>= 0` mm | `max(1.5*M + 6, 0.14*min(w,h))` | Edge inset for rectangular patterns |
| `counterbore` | bool | `false` (`true` for `socket_cap` when `thickness >= k + 2.5`) | Sub-flush SHCS recess pocket via CSG cut |
| `gasket` | bool | `false` | Recessed perimeter `rubber` gasket on mating face |
| `boss_h` | float `0..80` mm | `0` | Optional raised central standoff pad/boss |
| `gussets` | enum `0, 2, 4` | `0` (`2` for `gusset_bracket`) | Symmetric stiffening gussets (`mirror_pair` / `array_radial`) |
| `clamp_mode` | `"split_two_bolt" \| "u_bolt_saddle"` | `"split_two_bolt"` | Collar clamping mechanism (`clamp_collar` only) |
| `shaft_section` | `"round" \| "octagonal" \| "hex" \| "square_chamfered"` | `"round"` | Host shaft cross-section matched by collar bore |
| `shaft_d_bot` | float `40..560` mm | `160` | Host shaft OD at collar bottom (`-height/2`) |
| `shaft_d_top` | float `40..560` mm | `shaft_d_bot` | Host shaft OD at collar top (`+height/2`); `<= shaft_d_bot` when tapered |
| `pad_w` / `pad_h` | float `60..420` mm | `max(150, shaft_d_bot * 0.95)` / `max(180, height * 1.4)` | Flat front mounting pad bridging curved/tapered shaft |
| `shelf_d` | float `60..500` mm | `180` | Outward projection of perpendicular shelf/receiver (`gusset_bracket`) |
| `shelf_t` | float `6..40` mm | `12` | Shelf plate or receiver socket wall thickness |
| `receiver_kind` | `"shelf" \| "round_socket" \| "rect_socket"` | `"shelf"` | Outward load-bearing interface (`gusset_bracket`) |
| `receiver_d` | float `24..220` mm | `60` | Inner bore or width of receiver socket |
| `material_kind` | `"galv_steel" \| "painted_steel" \| "cast_iron" \| "anodized_alu"` | `"galv_steel"` | Primary mount substance |
| `paint` / `trim` | optional paint override | material default / `"bright"` | Palette override preserving verified `of` substance |

### Invalid combinations refused (actionable `Err` / `throw`)

- Out-of-range dimensions or unknown enum values.
- `counterbore: true` with `fastener_kind != "socket_cap"`, or `thickness < spec.socket_k + 2.5` (pocket breaks through back face).
- `pattern` failing `pitch < 2.5 × M` or polygon-aware `edge < 1.5 × M` (`validate_fastener_pattern_poly`), including `pattern: "circle"` overhanging chamfered/octagonal corners.
- `gussets > 0` encroaching on any fastener washer/head envelope + `2.0 mm` tool margin (`validate_fastener_clearance`).
- `clamp_collar` with `shaft_d_top > shaft_d_bot` (inverted taper).
- `clamp_collar` with `clamp_mode == "u_bolt_saddle"` and `shaft_section == "square_chamfered"` (U-bolts seat round/poly shafts; flat split clamps serve square).
- `clamp_collar` with `clamp_mode == "u_bolt_saddle"` and `pad_w < shaft_d_bot * 0.5`.
- `clamp_collar` with `clamp_mode == "u_bolt_saddle"` and `gasket: true` (non-continuous sealing ring).
- `gusset_bracket` with `receiver_kind != "shelf"` and `shelf_d < receiver_d + 20`.
- `gusset_bracket` with `gussets == 0` and `shelf_d > 240`.

### 4-genre universal reuse proof matrix (zero forks)

Matches the 4-genre target reference sheet `sys2_fastened_plate_ref.png`:

| # | Genre / Role | Key Parameters | Exact Neighbor Snap & Real Geometry Numbers |
|---|---|---|---|
| 1 | **Modern Civil Street** — Galvanized split two-bolt pole clamp collar + flat saddle pad | `form: "clamp_collar", clamp_mode: "split_two_bolt", shaft_section: "octagonal", shaft_d_bot: 163.0, shaft_d_top: 160.0, height: 110, pad_w: 160, pad_h: 200, fastener_kind: "hex_bolt_washer", fastener_m: 10, material_kind: "galv_steel"` | `snap("collar", collar, "collar_bore", "ring_0", 0)` onto `structural_post` `g1_civil` tapered octagonal shaft at `z ≈ 4200 mm` (`ring_band: false`, `r = 80.7 mm`, `OD = 161.4 mm`; bypasses `78.3 mm` `face_0_front` limit). Exposes `pad_front` (`160×200`) and `bracket_out` (`bracket_mount`, `female`) for System 3 `bracket_arm` or signage. |
| 2 | **Industrial / Dieselpunk Plant** — Heavy riveted & gusseted bulkhead mounting flange | `form: "gusset_bracket", shape: "rect_chamfered", width: 280, height: 320, thickness: 18, fastener_kind: "rivet_domed", fastener_m: 12, pattern: "perimeter", cols: 4, rows: 4, receiver_kind: "round_socket", receiver_d: 60, shelf_d: 190, gussets: 2, material_kind: "cast_iron"` | Bolts/rivets onto steel bulkhead/plant wall (`mount_back` flush at `Z = 0`); twin `mirror_pair` gussets straddle rivets cleanly (`validate_fastener_clearance`); exposes `receiver_out` (`pole_socket`, `female`, `Ø60`) for conduit, pipe, or System 3 arm. |
| 3 | **Sci-Fi / Tactical Outpost** — Chamfered armored plate with counterbored ISO 4762 SHCS, gasket & twin gussets | `form: "flat_plate", shape: "rect_chamfered", width: 220, height: 280, thickness: 22, fastener_kind: "socket_cap", fastener_m: 12, counterbore: true, gasket: true, pattern: "corners", boss_h: 12, gussets: 2, material_kind: "anodized_alu"` | `on_site("plate", plate, "face_0_front", #{ child_site: "mount_back" })` onto `structural_post` `g3_scifi` `h_beam` (`face_0_front` width `230 mm` -> fits `220 mm` plate flush with `5 mm` side margin). Carries `electrical_box` (`style: "disconnect"`, `150×195×68`) on `mount_front` (`child_site: "back"`). |
| 4 | **Rustic / Post-Apoc Frontier** — Galvanized U-bolt saddle clamp on tapered round timber pole | `form: "clamp_collar", clamp_mode: "u_bolt_saddle", shaft_section: "round", shaft_d_bot: 210.8, shaft_d_top: 207.8, height: 140, pad_w: 170, pad_h: 220, fastener_kind: "hex_bolt_washer", fastener_m: 12, material_kind: "galv_steel"` | `snap("collar", collar, "collar_bore", "ring_0", 0)` onto `structural_post` `g4_frontier` tapered timber pole at `z = 1800 mm` (`ring_band: false`, `r(1800) = 104.7 mm`, `OD = 209.3 mm`, taper `0.79°`). Eliminates System 1's `18.5–24.0 mm` flat-box edge daylight gap with a dead-flush `170×220 mm` `pad_front` for `electrical_box` (`style: "junction"`). |

## How the program does it

- **Rust geometry & validators**: `shape::poly::tapered_arc_band` produces continuous tapered arc shells with arc-length UVs at `UV_TILE_MM = 1500.0`; `extrude_poly` / `extrude_beveled` produce planar world-mm UVs; `shape::fastener::validate_fastener_clearance` and `validate_fastener_pattern_poly` enforce counterbore depth, gusset/tool clearances, pitch (`>= 2.5 × M`), and polygon edge distance (`>= 1.5 × M`).
- **Lean semantic material budget (`<= 4` materials)** using verified `crates/shape/src/materials.yaml` `of` substances:
  1. Primary plate / collar / gusset body: `galvanized` | `powder_coat` | `cast_iron` | `anodized_aluminum`
  2. Hardware / secondary clamp ears / U-bolt strap (omitted when `galv_steel` shares material 1): `steel` | `galvanized`
  3. ISO fasteners (`hex_bolt_washer`, `socket_cap`, `anchor_stud`, `rivet_domed`): `ground_steel` | `galvanized`
  4. Perimeter gasket / elastomer liner (only when `gasket: true` or lined collar): `rubber`
- **D-15 single current standard**: zero version forks; supports `realistic`, `styled`, and `cartoony` art styles; `detail_level()` `0`/`1`/`2` scales arc segments, bevels, bolt washer/cap detail, and counterbore hex sockets; passes `--atlas`, `--godot`, `--collision`, rigid CSG merge (`not_merged: []`), `shape::touch` connectivity (`assembly_connected`), `crates/gen3d/tests/sweep.rs`, `cargo test --test uniformity`, and `gen3d audit`. Note: `audit.rs` enforces live `detail_level` scaling and `mountable` automatically on `role == "sub_assembly"`, so `fastened_plate` (`role: "mount"`) verifies both explicitly in its own tests and sweep entry.
- **Known limits**: cannot model helical cut threads on U-bolt legs or anchor studs (stepped cylinders only), elastic elastomer compression deformation under bolt preload, or weld bead fillet puddle ripples beyond bevel/seam transitions.
- **Red/green validation & verification pictures**:
  - Rust unit tests & CLI refusals (must fail *red* with actionable diagnostics): `tapered_arc_band` bounds/bad inputs; `validate_fastener_clearance` thin counterbore (`10 mm` plate with M12 `socket_k = 12 mm`) and gusset-vs-washer overlap; `validate_fastener_pattern_poly` corner overhang inside bounding rect on chamfered plate; `u_bolt_saddle` on `square_chamfered` / with `gasket: true` / inverted taper `shaft_d_top > shaft_d_bot`.
  - Step 2 (`PREVIEW`, unbaked): 4-genre lineup `sheet.png`, `sheet_close.png` (sub-flush counterbored ISO 4762 SHCS `<= -0.35 mm`, hex washers, rivets, U-bolt nuts), `sheet_joins.png` (zero daylight gap on `g4_frontier` timber pole saddle, flush `g3_scifi` `h_beam` mount + `electrical_box`), `sheet_faces.png`, and `sheet_uv.png`.
  - Step 3 (`BAKED 2048`): PBR bake confirming `UV_TILE_MM` scale across flat plates and `tapered_arc_band` arcs, zero rust on `galvanized`/`anodized_aluminum`/`rubber`, crevice occlusion behind gaskets and gusset roots, crisp normal splits, and zero dark/disconnected renders.

## What it covers

### fastened_plate

Universal mounting plate, tapered split clamp collar / U-bolt saddle, and gusseted shelf/socket bracket (`role: "mount"`) with ISO metric fasteners from `shape::fastener`, polygon-aware edge/pitch and gusset-clearance validation, `tapered_arc_band` curved shells, lean `<= 4` semantic materials, and typed `Port`/`Site` contracts snapping to `structural_post` (Option A `ring_<i>` and `face_0_front`), `electrical_box` (`back`), and upcoming System 3 `bracket_arm`. Grounded in `sys2_fastened_plate_ref.png` and verified in Step 2 `PREVIEW` and Step 3 `BAKED` `sheet.png`, `sheet_close.png`, `sheet_joins.png`, `sheet_faces.png`, and `sheet_uv.png`.

## Kay's answer

> "Approve Step 1 spec + Option A: normalize ring_<i> (size = 2*radius, gender = male) and add ring_band: bool (default true; false emits bare-shaft datum for clamp_collar)" (2026-12-29, after reviewing the 4-genre reference sheet)

For: fastened_plate
