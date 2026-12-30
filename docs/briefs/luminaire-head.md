---
purpose: Subject brief for System 4 (final) of the lamppost decomposition — universal luminaire_head optical enclosure source part and zero-bespoke 4-system lamppost composition (D-10, D-11, D-14, D-15)
owner: kaykayyali
issue: "#46"
last-reviewed: 2026-12-30
---

# Brief: Luminaire Head / Optical Enclosure (`luminaire_head`) — System 4 of 4

System 4 (final) of the 4-system lamppost / street-fixture decomposition:

1. System 1 — Flanged Post / Pole / Pedestal (`structural_post`, #39, PR #40 merged)
2. System 2 — Fastened Plate / Collar / Bolt-Pattern (`fastened_plate`, #41, PR #42 merged)
3. System 3 — Curved Pipe / Bracket Arm (`bracket_arm`, #43/#44, PR #45 merged)
4. **System 4 — Luminaire / Optical Enclosure (`luminaire_head`, this brief)** + zero-bespoke 4-system lamppost composition

Real-world engineering standards and references:

- EN 60598 / IEC 60598 (*Luminaires — General requirements and tests*): IP65/66 optical enclosures, thermal dissipation fins, vapor-tight well-glass jars, wire guard clearances, and protected internal lamp cavities.
- ANSI C136.10 / C136.41: 3-/7-pin twist-lock NEMA photocell receptacles mounted on upward-facing dorsal pads and horizontal `Ø60 mm` tenon slip-fitters.
- ISO 4014 (hex bolts), ISO 4032 (hex nuts), ISO 7089 (plain washers), and ISO 4762 (socket head cap screws / SHCS).

## Why build it

Existing `crates/gen-lamp/src/lib.rs` and `scripts/caged_lamp.rhai` build standalone fixed-context lamps without typed `Port`/`Site` snap alignment to `structural_post` or `bracket_arm` tips, without ANSI NEMA photocell bosses, without die-cast aerodynamic cobra housings or gimballed `2×2` tactical flood pods, and without integral forged `bail_eye` carriage lanterns sized for `clevis_lug` jaws. `luminaire_head` (`role: "sub_assembly"`) supplies one universal optical enclosure reusable across civil streetlights, industrial vapor-tight pendants, sci-fi tactical flood pods, frontier hanging storm lanterns, and post-top fixtures — snapping directly onto every approved System 3 `bracket_arm.tip` port plus `structural_post.top`.

## What the real thing is for

Protects, cools, aims, and optically directs an active or unlit light source while sealing weather/dust out of the emitter cavity and transferring dead-weight and wind loads back through its mount collar, threaded gallery, bolted yoke flange, or forged bail eye into the supporting arm or post. A good one keeps real clearances around glass shells, guards, and hinged yokes; avoids coplanar z-fighting between glazing and housing lips; places cooling fins and photocells only on physically sensible surfaces; and mates cleanly at `0.0%` port delta with zero floating or impossible parts.

## How it is made and held

### Layer A — Rust Kernel Upgrade (PR #50 / `#47`)

Upgraded from baseline `e04ed81` to leverage the 5 new `crates/shape/src/poly.rs` manufacturing/optical kernels and measured clearance validator shipped in PR `#50` (`#47`):

- **`cobra_aero`:** `loft_spline_beveled` replaces piecewise-linear `loft_frames` for a continuous die-cast dorsal hood.
- **`bell_cage`:** `lathe_fluted` replaces horizontal lathe ridges with vertical prismatic sinusoidal optical flutes; `wire_cage` upper ribs re-anchor onto the outer bell rim and pass build-time `validate_clearance(..., 8.0, "wire_cage_to_well_glass")` (eliminating the `e04ed81` `6.27 mm` overlap!).
- **`flood_pod`:** `fin_bank` replaces slab blocks on both rear (`+Y`) and dorsal (`+Z`) heatsinks with drafted, root-filleted, tip-beveled cast fins; rotated pod + visor + fins pass `validate_clearance(..., 4.0, "flood_pod_to_yoke")`.
- **`carriage_lantern`:** `punched_shell` creates true upright arched ventilated chimney slots (replacing solid cylinder + blocks), and `mitered_frame` (`"rebate"`) replaces flat rings around the tilted trapezoidal glazing panes.

### Layer B — Universal Source Part (`scripts/luminaire_head.rhai`, `role: "sub_assembly"`)

**Canonical coordinate frame:** `+Z` = UP, `mount_in` sits at `[0, 0, 0]`. Horizontal mounts (`side_slip`, `flange_yoke`) orient `mount_in.dir = [0, +1, 0]` so `Xf::align_dirs([0, +1, 0], [0, +1, 0]) == Xf::ID` (avoiding the `180°` flip trap), extending the optical head outward along `-Y`, top `+Z`, lens `-Z`.

- **`side_slip` (`cobra_aero`):** Rear cast slip-fitter sleeve wraps `[0, 0..+84, 0]` (`OD = mount_d + 16`) over the `96 mm` horizontal `Ø60 mm` tenon with twin `-Z` clamping bosses and ISO hex set-bolts; multi-station `loft_frames` teardrop shell carries `fin_count` dorsal cooling fins, rear latch clip, and NEMA photocell dome (or clear `photocell_top` `Site`); recessed underside bezel frames clear contoured `optical_polycarbonate` `refractor_dome` over recessed `emissive_optic` LED plate.
- **`pendant_thread` (`bell_cage`):** Fluted sand-cast neck gallery (`array_radial` ribs, `+10 mm` overlap onto nozzle) flares into a thick-walled (`5–7 mm`) RLM bell reflector dome (`lathe`); hollow `well_glass` jar (`wall_t = 5 mm`, 3 prismatic ribs) encloses a suspended stem + warm-amber filament bulb (`>= 6 mm` clear of glass); heavy `wire_cage` (`3` `loop_tube` hoops + `6–8` `fillet_path_3d` vertical ribs, `>= 10 mm` clear of glass) welds into the gallery flange.
- **`flange_yoke` (`flood_pod`):** Circular mating flange disc (`Ø120 mm`, `t = 14 mm`, `y = 0 .. -14`) swallows the `7.6 mm` bolt heads protruding from `bracket_arm.tip` (`flange`) and mirrors `8 × M8` cap nuts/bolts at `r = 46 mm` (`BCD 92 mm`, `phase = 22.5°`); chamfered U-yoke bracket carries ISO hex pivot-lock bolts and holds a faceted chamfered rectangular pod pitched by `tilt_deg` about `+X` (negative `tilt_deg` pitches the optical front face downward toward `-Z`), with `fin_count` rear/dorsal CNC heatsink fins, 3-sided angled `visor_hood`, and `2×2` `multi_lens` reflector array behind a recessed clear `glass` pane.
- **`bail_eye` (`carriage_lantern`):** Single solid integral forged iron eye lug in the `YZ` plane (`X` thickness `14 mm < 22 mm` inside `24 mm` clevis jaw, outer ring radius `16 mm < 18 mm` clearing `20.24 mm` yoke underside, bore `Ø10.4 mm` around `M10` pin) descends into a tiered vented cupola chimney, tapered 4-sided iron mullion frame (`mullion_frame`) with brass side door latch and mini knuckle hinges, 4 tilted clear `glass` side panes (`4 mm` thick, rabbeted `+2.5 mm` into mullions), internal brass oil burner pedestal + warm wick bulb (`>= 12 mm` clear of panes), and turned bottom oil basin with finial knob.
- **`post_top`:** Vertical slip-fit collar (`z = 0 .. +78`, twin opposing horizontal set-bolts) mounting any upright enclosure on `structural_post.top` (`Ø60 mm` `+Z`), or transitioning via an integral cast neck for `cobra_aero`.

## What moves, carries and connects

**Static rigid assembly** (`moves` omitted; same-material overlapping parts merge cleanly into `not_merged: []` with `1.5–3.0 mm` overlaps). Load flows from glass/reflector/guard -> housing -> mount collar / gallery / U-yoke / bail eye -> `bracket_arm.tip` or `structural_post.top`.

### Typed `Port` & `Site` contract

| Name | Type | `kind` | `gender` | Position & Outward Normal | Nominal `size` / `radius` |
|---|---|---|---|---|---|
| `mount_in` (`side_slip`) | `Port` | `"pole_top"` | `"female"` | `[0, 0, 0]`, `[0, +1, 0]` | `mount_d` / `mount_d * 0.5` |
| `mount_in` (`pendant_thread`) | `Port` | `"pendant_mount"` | `"female"` | `[0, 0, 0]`, `[0, 0, +1]` | `mount_d` / `mount_d * 0.5` |
| `mount_in` (`flange_yoke`) | `Port` | `"flange"` | `"sym"` | `[0, 0, 0]`, `[0, +1, 0]` | `mount_d` / `mount_d * 0.5` |
| `mount_in` (`bail_eye`) | `Port` | `"clevis"` | `"male"` | `[0, 0, 0]`, `[0, 0, +1]` | `mount_d` / `mount_d * 0.5` |
| `mount_in` (`post_top`) | `Port` | `"pole_top"` | `"female"` | `[0, 0, 0]`, `[0, 0, -1]` | `mount_d` / `mount_d * 0.5` |
| `photocell_top` | `Site` | — | — | top flat pad on `cobra_aero` / `flood_pod` when `photocell: false`, `[0, 0, +1]` | `[82, 82]` |

## What touches it

- **Housing crown, fins & visor hood:** UV weathering, wind-blown dust, rain streaking down fluted galleries and cooling-fin valleys (`dust`, `dirt`, `crevices`, `grime`, `edges`).
- **Mount collars, yoke pivots & bail eye:** spanner scrapes, fretting around set-bolts and `M10` cross-pin, and moisture traps inside bolted seams (`crevices`, `edges`, `scratches`, `watermarks`).
- **Glass & polycarbonate optics:** light rim dust and faint surface wear only (`optical` class excludes rust, oil, and paint chips).
- **Non-corroding substances:** `galvanized`, `anodized_aluminum`, `brass`, `ground_steel`, `glass`, `optical_polycarbonate`, and `emissive_optic` all carry `corrosion: false` in `materials.yaml`.

## What varies

### Parameter table

| Parameter | Type / Range / Enum | Default | Physical Effect |
|---|---|---|---|
| `body_kind` | `"cobra_aero" \| "bell_cage" \| "flood_pod" \| "carriage_lantern"` | `"cobra_aero"` | Enclosure architecture & internal optics |
| `mount_kind` | `"side_slip" \| "pendant_thread" \| "flange_yoke" \| "bail_eye" \| "post_top"` | per `body_kind` | Mount interface & `mount_in` port contract |
| `optic_kind` | `"refractor_dome" \| "well_glass" \| "multi_lens" \| "paned_glass"` | per `body_kind` | Optical lens / glass shell type |
| `guard_kind` | `"none" \| "wire_cage" \| "visor_hood" \| "mullion_frame"` | per `body_kind` | Physical glass/glare guard hardware |
| `fin_count` | int `0..18` | `6` (`cobra_aero`), `9` (`flood_pod`), `0` (others) | Heat-sink cooling fins |
| `tilt_deg` | float `-60..60` | `0` (`-25` on `flood_pod`) | Pitch angle inside yoke (`flange_yoke` only; negative aims down) |
| `lit` | bool | `true` | Active `emissive_optic` glow vs unlit reflector/optic |
| `photocell` | bool | `true` (`cobra_aero`), `false` (others) | NEMA twist-lock photocell dome on `+Z` crown |
| `width` / `length` / `height` | float `140..700` / `140..850` / `90..550` mm | body-specific | Enclosure envelope dimensions |
| `mount_d` | float `24..180` mm | `60` / `48` / `120` | Exact nominal mating diameter (`size == 2 * radius`) |
| `fastener_m` | enum `6, 8, 10, 12` | `8` | ISO metric fastener size via `shape::fastener` |
| `material_kind` | `"galv_steel" \| "cast_iron" \| "anodized_alu" \| "powder_coat"` | body-specific | Primary housing substance |
| `paint` / `trim` | optional paint override | material default / `"bright"` | Palette override preserving verified `of` substance |

### Invalid combinations refused (actionable `throw`)

- Unknown enum values or dimensions outside valid ranges.
- `tilt_deg != 0` on non-yoke mounts (`side_slip`, `pendant_thread`, `bail_eye`, `post_top`).
- `mount_kind == "flange_yoke"` where rotated pod + `visor_hood` clips yoke crossbar (`yoke_depth < half_len_rotated + 10.0`).
- `guard_kind == "wire_cage"` radial inner clearance `< 8.0 mm` outside glass shell.
- `mount_kind == "bail_eye"` lug thickness `>= 22.0 mm` or outer radius above pin `>= 18.0 mm`.
- Optical lens/glass shell within `< 2.0 mm` of housing face (prevents z-fighting).
- `fin_count > 0` on `bell_cage` or `carriage_lantern`.
- `photocell: true` on hanging mounts (`pendant_thread`, `bail_eye`).
- `mount_kind == "flange_yoke"` with `mount_d < 80.0 mm`.

### 4-genre full-lamppost composition proof matrix (`0.0%` snap deltas)

| # | Genre | Complete 4-System Chain | `luminaire_head` Spec |
|---|---|---|---|
| 1 | **Civil Street** | `structural_post` (`octagonal`) → `clamp_collar` (`split_two_bolt`) → `bracket_arm` (`upsweep_arc`, `tenon Ø60`) | `cobra_aero`, `side_slip`, `refractor_dome`, `6` fins, `photocell: true`, `mount_d: 60`, `galv_steel` |
| 2 | **Industrial** | `gusset_bracket` (`round_socket Ø60`) → `bracket_arm` (`gooseneck`, `brace_kind: "none"`, `drop_pendant Ø48`) | `bell_cage`, `pendant_thread`, `well_glass`, `wire_cage`, `mount_d: 48`, `cast_iron` |
| 3 | **Sci-Fi** | `structural_post` (`h_beam`) → `flat_plate` (`boss_h: 12`) → `bracket_arm` (`angled_knee`, `flange Ø120`) | `flood_pod`, `flange_yoke`, `multi_lens`, `visor_hood`, `9` fins, `tilt_deg: -25`, `mount_d: 120`, `anodized_alu` |
| 4 | **Frontier** | `structural_post` (`timber`) → `u_bolt_saddle` → `bracket_arm` (`timber_beam`, `clevis_lug 48`) | `carriage_lantern`, `bail_eye`, `paned_glass`, `mullion_frame`, `mount_d: 48`, `cast_iron`, brass trim |
| 5 | **Post-Top (Bonus)** | `structural_post` (`top_kind: "tenon", Ø60`) | `carriage_lantern` or `cobra_aero`, `post_top`, `mount_d: 60` |

## How the program does it

- **Existing Rust kernels only (`0` new kernels):** `lathe`, `loft_frames`, `extrude_beveled`, `formed_sheet`, `loop_tube`, `tube`, `fillet_path_3d`, `array_radial`, `mirror_pair`, `shape::layout`, and `shape::fastener` with `1.5–3.0 mm` same-material overlaps so rigid CSG merges cleanly (`not_merged: []`).
- **Lean semantic materials (`<= 4` total):** housing (`galvanized` / `cast_iron` / `anodized_aluminum` / `powder_coat`), trim/cage/yoke/mullions (`galvanized` / `brass` / `ground_steel`), optical shell (`glass` / `optical_polycarbonate`), and emitter (`emissive_optic` when `lit: true`).
- **D-15 single current standard:** zero version forks; supports `realistic`, `styled`, and `cartoony`; `detail_level()` `0`/`1`/`2` scales curve/bevel/fastener segments (`hero_tris > styled_tris`); passes `--atlas`, `--godot`, `--collision`, `sweep.rs`, `composition.rs`, `uniformity.rs`, and `briefs.rs`.
- **Known limits:** cannot simulate photometric IES beam distribution, refractive caustics, or flexible wiring inside the yoke hinge.
- **Verification pictures:** `sys4_luminaire_head_baked_4genres.png`, `sys4_luminaire_head_baked_joins.png`, `sys4_v3_lamppost_full_4genres_preview.png`, and `sys4_v3_lamppost_affinity_map.png` (Step 3 `BAKED 2048` TextureCraft PBR across all 4 genres: `ok: true`, `triangles_without_uv: 0`, `mesh_gate: pass (rust-bvh)`, `too_coarse: {}`, `overhang_failures: 0`).

## What it covers

### luminaire_head

Universal optical enclosure and luminaire head (`role: "sub_assembly"`) supporting `cobra_aero`, `bell_cage`, `flood_pod`, and `carriage_lantern` bodies across `side_slip`, `pendant_thread`, `flange_yoke`, `bail_eye`, and `post_top` mounts with `0.0%` snap deltas to every approved System 3 `bracket_arm.tip` port and `structural_post.top`, lean `<= 4` semantic materials, and strict physical clearance refusals. Verified in `sheet.png`, `sheet_close.png`, and `sheet_joins.png` (Step 2 geometry review pending before Step 3 `BAKED 2048` PBR pass).

## Kay's answer

> "proceed" (2026-12-30, with sys4_luminaire_head_ref.png)
>
> "Yeah, let's do the polish and then let's merge up. This looks great. This is a huge improvement and it's a lot more logical." (2026-12-30, approving Step 2 geometry polish and Step 3 `BAKED 2048` PBR pass)

For: luminaire_head
