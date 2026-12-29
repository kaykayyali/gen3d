---
purpose: Subject brief for System 3 of the lamppost decomposition — universal bracket_arm source-part generator, 3D path/tapered-sweep Rust kernels, and fastened_plate Option B contract alignment (D-10, D-11, D-14, D-15)
owner: kaykayyali
issue: "#43"
last-reviewed: 2026-12-29
---

# Brief: Bracket Arm / Cantilever Boom (`bracket_arm`) — System 3 of 4

System 3 of the 4-system lamppost / street-fixture decomposition:

1. System 1 — Flanged Post / Pole / Pedestal (`structural_post`) + Rust `shape::layout` & `shape::fastener`
2. System 2 — Fastened Plate / Collar / Bolt-Pattern (`fastened_plate`) + `tapered_arc_band`, `validate_fastener_clearance`, `validate_fastener_pattern_poly`
3. **System 3 — Curved Pipe / Bracket Arm (`bracket_arm`, this brief)** + `validate_pipe_bend`, `fillet_path_3d`, `tapered_sweep` + `fastened_plate` Option B contract fix
4. System 4 — Luminaire / Optical Enclosure

Real-world engineering standards and references:

- EN 40 (*Lighting columns*, Parts 1–5): cantilever bracket arms, reach/rise proportions, slip-fit vs bolted flange roots, and horizontal `Ø60 mm` luminaire spigots/tenons.
- AASHTO *LRFD Specifications for Structural Supports for Highway Signs, Luminaires, and Traffic Signals*: cantilever wind/dead-load moment path, knee-brace/strut triangulation, and gusseted bolted root connections.
- ASME B31.3 / EN 10253 cold-bend radius practice: minimum centerline bend radius `>= 1.5 ×` section depth/OD for cold-bent pipe and tubing without wall kinking or buckling, plus tangent-consumption bounds so adjacent bends never overlap.
- ISO metric fastener standards: ISO 4014 (hex bolts), ISO 4032 (hex nuts), ISO 7089 (plain washers), and ISO 4762 (socket head cap screws / SHCS).

## Why build it

Existing `pole_mast.rhai` hardcodes a simple constant-radius tubular arm, brace rod, and luminaire head directly inside one monolithic pole script, while `scripts/_conn.rhai::elbows` handles only orthogonal 90° pipe runs and `scripts/tube_frame.rhai::bend_at` silently clamps bend radii for circular tubes. Neither supports tapered polygonal/chamfered/I-beam/timber arms, rotation-minimizing parallel-transport frames through vertical bends, structural bend-ratio validation, or typed `Port`/`Site` contracts snapping to `structural_post` and `fastened_plate`.

Separating curved 3D path/sweep math into universal Rust kernels (`validate_pipe_bend`, `fillet_path_3d`, `tapered_sweep`) and isolating the cantilever arm into `bracket_arm` (`role: "sub_assembly"`) provides one reusable physical arm/boom/gooseneck/gallows beam across civil, industrial, sci-fi, and rustic/frontier scenes — and beyond lampposts for CCTV booms, signage cantilevers, conduit sweeps, and overhead crane jibs.

## What the real thing is for

Projects a luminaire, optical pod, lantern, sign, sensor, or pendant load horizontally away from a vertical post, H-beam, or wall mount while transferring cantilever bending moment and shear cleanly back into the root flange, spigot, or slip-socket. A good one obeys real bend radii (no impossible kinks or floating braces), anchors any structural strut/tie strictly inside real root flange hardware rather than against a bare curved shaft or wedge, uses continuous tapered geometry without twist snaps through vertical segments, and exposes honest typed `Port` and `Site` datums.

## How it is made and held

### Layer A — Minimal Universal Rust Kernels (`crates/shape/src/poly.rs` + `crates/gen-script/src/lib.rs`)

Adds **3 lean, universal missing primitives** (no existing overlap in `crates/shape/src/*.rs`):

| Function | Signature / Behavior | Reusable Across |
|---|---|---|
| `validate_pipe_bend` | `(waypoints: &[V3], radii: &[f64], section_depth_mm: f64, min_clr_ratio: f64) -> Result<(), String>`. Enforces `waypoints.len() >= 2`, finite distinct segments `>= 1e-3 mm`, `radii.len() == waypoints.len() - 2` (with scalar convenience overload in Rhai), centerline bend radius `r_i >= min_clr_ratio * section_depth_mm` (default `1.5` for cold-bent pipe/conduit; `0.0` allowed for welded `angled_knee` miters), and tangent consumption `t_{i-1} + t_i <= seg_len(i-1, i)` where `t_i = r_i * tan(turn_angle_i / 2)`. Fails loudly with offending corner/segment index and exact limit. | Bracket arms, exhaust headers, roll cages, handrails, pipework |
| `fillet_path_3d` | `(waypoints: &[V3], radii: &[f64], arc_tol_mm: f64) -> Result<Vec<V3>, String>`. Runs shared tangent-consumption validation first (zero silent clamping). Replaces interior corners (`turn_angle > 1e-3 rad`) with true circular arcs whose chord-sagitta error is `<= arc_tol_mm`, scaled through `shape::quality::steps` for automatic `detail_level()` `0/1/2` tessellation. Deduplicates points `< 1e-4 mm`. | Goosenecks, handrails, tubing, conduit sweeps, brackets |
| `tapered_sweep` | `(name, material, sec_start: &[P2], sec_end: &[P2], path: &[V3], up_hint: V3) -> Result<Part, String>`. Eliminates the `side(z)` 90° twist snap when `\|tangent.z\|` crosses `0.9` in `shape::frames(path)` by seeding rotation-minimizing parallel-transport frames from explicit `up_hint` (fallback perpendicular only if `\|dot(unit(up_hint), tan[0])\| > 0.99`). Linearly interpolates `sec_start -> sec_end` by cumulative arc length `s[i] / s_total`, applies clamped planar miter compensation (`<= 2.5×`), and delegates to `loft_frames(..., true)` for ear-clipped concave caps and continuous `UV_TILE_MM = 1500.0` UVs. | Tapered bracket arms, booms, crane jibs, swept structural ribs, vehicle bumpers |

Existing `profile_sweep` keeps its exact signature for full backward compatibility.

### Layer B — Universal Source Part (`scripts/bracket_arm.rhai`, `role: "sub_assembly"`)

**Role:** `role: "sub_assembly"` — chosen over `"mount"` because `crates/gen3d/src/audit.rs` automatically enforces both `mountable` (`!sites.is_empty() || !ports.is_empty()`) and live `detail_level` scaling (`hero_tris > styled_tris`) for `sub_assembly`.

**Canonical coordinate frame:**
- Root mating plane sits at `Z = 0` facing `-Z` (`root` port at `[0, 0, 0]`, `dir: [0, 0, -1]`).
- Arm reaches outward along `+Z` (`0 -> reach`).
- Arm rises upward along `+Y` (`rise` along `+Y`, `tapered_sweep` `up_hint = [0, 1, 0]`).
- Under `snap_port_to(child.root [0,0,-1], host [0,-1,0], roll=0)`, `Xf::align_dirs([0,0,-1], [0,1,0])` rotates `+90°` about `+X`, mapping `+Z -> -Y` (outward from pole/wall), `+Y -> +Z` (strictly world up), and `+X -> +X`.
- **Orientation trap note:** `Xf::face([0,0,-1])` sets `y = [0, -1, 0]` while `on_site_child` preserves `+h.y` via `h_flip`, so `on_site(..., child_site: "root_back")` flips `+Y` upside-down unless `roll: 180` is passed. Always prefer `snap_port_to(..., roll=0)` for asymmetric cantilevered arms.

**Sub-assemblies & joinery:**
- **Arm profiles (`profile_kind`)**: `upsweep_arc` (smooth upward arc), `gooseneck` (self-supporting 180° curved pipe returning downward), `angled_knee` (mitered bent/welded knee beam), `straight` (level or pitched cantilever beam).
- **Cross-sections (`section`)**: `round`, `octagonal`, `box_chamfered`, `i_beam`, `timber_beam` (matching vertex counts start to end for continuous `tapered_sweep`).
- **Root hardware (`root_kind`)**: `bolted_flange` (chamfered rectangular plate with ISO fasteners validated by `validate_fastener_pattern_poly` and `validate_fastener_clearance`), `round_flange` (circular bolted flange), `spigot` (cylindrical insert plug for `round_socket` / `pole_socket`), `slip_socket` (female receiver collar for post-top tenons).
- **Structural bracing (`brace_kind`)**: `none` (self-supporting, mandatory for clean industrial gooseneck pipework), `under_strut` (compression diagonal strut anchored solidly between lower flange face and arm underside), `over_tie` (tension rod/tie anchored solidly between upper flange face and arm top), `knee_gusset` (chamfered triangular gusset plate(s) straddling flange fasteners cleanly). Decorative `scroll_arch` is **excluded** — impossible wedge-mounted pipework is disallowed.
- **Tip interface (`tip_kind`)**: `tenon` (horizontal `Ø60 mm` default spigot), `drop_pendant` (downward vertical pendant nozzle), `flange` (circular bolted gimbal/fixture flange), `clevis_lug` (twin forged jaw plates with cross-pin for hanging lanterns).
- **Dual arms (`arms: 1 | 2`)**: `arms: 2` builds symmetric lateral splayed/parallel twin arms via `mirror_pair` across `X = 0` on bolted mounts, or opposing `180°` twin arms when `root_kind == "slip_socket"`.

### Prerequisite Alignment — `fastened_plate.rhai` Option B

Fixes the `flat_plate.bracket_out` mismatch discovered during System 3 design review:

- Previously, `scripts/fastened_plate.rhai` emitted `flat_plate.bracket_out` with `kind: "flange"`, `gender: "sym"`, and `size: min(width, height)` (`220.0 mm` on Genre 3), overhanging the four corner counterbored SHCS fasteners (`mount_front` clear boss is `150 × 210 mm`).
- **Option B update:** emit `port_d = if boss_h > 0.5 { lo(site_w, site_h) } else { lo(clear_w, clear_h) }` (`150.0 mm` on Genre 3), `kind: "bracket_mount"`, and `gender: "female"` so `flat_plate.bracket_out` matches `clamp_collar.bracket_out` and keeps `bracket_arm`'s bolted root flange strictly inside the unobstructed boss/inner zone.

## What moves, carries and connects

**Static rigid assembly** (no moving hinges or slides — `moves` omitted; rigid same-material parts merge cleanly so `not_merged` is empty). Load travels from attached luminaire/fixture -> `tip` port -> arm cross-section (and `under_strut`/`over_tie`/`knee_gusset` when present) -> `root` flange/spigot/slip-socket -> host `fastened_plate` or `structural_post`.

### Typed `Port` & `Site` contract

| Name | Type | `kind` | `gender` | Position & Outward Normal | Nominal `size` / `radius` |
|---|---|---|---|---|---|
| `root` | `Port` | `bolted_flange`: `"bracket_mount"`, `round_flange`: `"flange"`, `spigot`: `"pole_socket"`, `slip_socket`: `"pole_top"` | `bolted_flange`: `"male"`, `round_flange`: `"sym"`, `spigot`: `"male"`, `slip_socket`: `"female"` | `(0, 0, 0)`, dir `[0, 0, -1]` | `size = root_port_size`, `radius = root_port_size * 0.5` |
| `root_back` | `Site` | — | — | `(0, 0, 0)`, dir `[0, 0, -1]` | `[root_flange_w, root_flange_h]` (flanged roots) |
| `tip` | `Port` | `tenon`: `"pole_top"`, `drop_pendant`: `"pendant_mount"`, `flange`: `"flange"`, `clevis_lug`: `"clevis"` | `tenon`/`drop_pendant`: `"male"`, `flange`: `"sym"`, `clevis_lug`: `"female"` | exact tip datum; `tenon`: `[0, 0, +1]`, `drop_pendant`/`flange`/`clevis_lug`: `[0, -1, 0]` | `size = tip_d`, `radius = tip_d * 0.5` (`size == 2 * radius` everywhere) |
| `arm_top` | `Site` | — | — | midpoint of straight/knee upper face when run length `>= 200 mm`, facing `+Y` | `[arm_width_at_mid, run_len - 40]` |
| `arm_under` | `Site` | — | — | midpoint of straight/knee underside when run length `>= 200 mm` and clear of brace, facing `-Y` | `[arm_width_at_mid, run_len - 40]` |

## What touches it

- **Root flange, gusset roots & bolt heads:** rain runoff, salt spray, and spanner/socket tool marks around hex flats and counterbores (`crevices`, `dirt`, `watermarks`, `edges`, `scratches`).
- **Arm top & bend extrados:** wind-blown dust, UV exposure, bird droppings, and rain streaking down tapered flanks (`dust`, `stains`, `grime`).
- **Tip interface & clevis pin:** lamp-head vibration fretting, mounting clamp scrapes, and water ingress around tenon/pendant collars (`edges`, `chips`, `crevices`).
- **Non-corroding substances:** `galvanized`, `anodized_aluminum`, `ground_steel`, `wood`, and `rubber` MUST carry `corrosion: false` in `materials.yaml` so they never pick up ferrous rust under global weathering conditions.

## What varies

### Exact parameter table

| Parameter | Type / Range / Enum | Default | Physical Effect |
|---|---|---|---|
| `profile_kind` | `"upsweep_arc" \| "gooseneck" \| "angled_knee" \| "straight"` | `"upsweep_arc"` | Waypoint curve template swept via `fillet_path_3d` + `tapered_sweep` |
| `section` | `"round" \| "octagonal" \| "box_chamfered" \| "i_beam" \| "timber_beam"` | `"round"` | Cross-section profile (constant vertex count start→end) |
| `reach` | float `250..3600` mm | `1400` | Horizontal outward projection (`+Z`) from root plane to tip |
| `rise` | float `-400..1600` mm | `420` | Vertical elevation delta (`+Y`) from root center to tip |
| `bend_r` | float `>= 0` mm | auto (`max(1.5 * root_size, 0.16 * reach)`) | Centerline bend radius (`0` permitted only on `angled_knee` / `straight`) |
| `root_size` | float `32..240` mm | `88` | Outer diameter / depth of arm section at root (`Z = 0`) |
| `tip_size` | float `24..root_size` mm | `60` | Outer diameter / depth of arm section at tip |
| `arms` | int `1 \| 2` | `1` | Single arm or symmetric twin arms |
| `root_kind` | `"bolted_flange" \| "slip_socket" \| "spigot" \| "round_flange"` | `"bolted_flange"` | Root mating hardware & `root` port `kind` |
| `root_flange_w` / `root_flange_h` | float `60..420` mm | `160` / `200` | Root plate/flange dimensions (`bolted_flange` / `round_flange`) |
| `root_port_size` | float `24..420` mm | auto (`min(root_flange_w, root_flange_h)` or `root_size`) | Exact nominal mating `size` for `snap_port_to` |
| `brace_kind` | `"none" \| "under_strut" \| "over_tie" \| "knee_gusset"` | `"under_strut"` | Secondary structural bracing (no `scroll_arch`) |
| `tip_kind` | `"tenon" \| "drop_pendant" \| "flange" \| "clevis_lug"` | `"tenon"` | Tip fixture interface & `tip` port `kind`/`dir` |
| `tip_d` | float `24..180` mm | `60` (`tenon`/`drop_pendant`), `120` (`flange`), `48` (`clevis_lug`) | Tip tenon OD, pendant nozzle OD, flange OD, or clevis jaw width |
| `fastener_m` | enum `6, 8, 10, 12, 16, 20` | `10` | ISO metric fastener size via `shape::fastener` |
| `material_kind` | `"galv_steel" \| "cast_iron" \| "anodized_alu" \| "timber"` | `"galv_steel"` | Primary arm substance (`<= 4` semantic materials total) |
| `paint` / `trim` | optional paint override | material default / `"bright"` | Palette override preserving verified `of` substance |

### Invalid combinations refused (actionable `Err` / `throw`)

- `reach` outside `250..3600`, `rise` outside `-400..1600`, `tip_size > root_size`, `arms` not in `[1, 2]`, or unknown enum values.
- `bend_r` failing `validate_pipe_bend` (`bend_r < 1.5 × root_size` on `upsweep_arc` / `gooseneck`, or tangent overlap `t_{i-1} + t_i > seg_len`).
- `section == "timber_beam"` with `profile_kind == "upsweep_arc"` or `"gooseneck"` (solid timber cannot be cold-bent).
- `section == "i_beam"` with `profile_kind == "gooseneck"` or `material_kind == "timber"`.
- **Tightened brace anchor & triangle refusals:**
  - `brace_kind == "under_strut"` or `"over_tie"` with `root_kind == "spigot"` or `"round_flange"` (no vertical flange plate to anchor the brace heel — prevents impossible floating struts or wedge attachments).
  - `brace_kind == "under_strut"` or `"over_tie"` with `root_flange_h < root_size + 140.0` (insufficient vertical anchor span on root flange for clean structural triangulation).
  - `brace_kind == "under_strut"` or `"over_tie"` with `reach < 450.0` (strut collides with root flange and tip hardware).
- `root_kind == "bolted_flange"` fasteners failing `validate_fastener_pattern_poly` or `validate_fastener_clearance` against arm root socket or knee gussets.
- `root_kind == "spigot"` with `root_port_size > root_size * 1.1`.
- `tip_kind == "drop_pendant"` on flat `straight` (`rise == 0`) without a downward bend stub.

### 4-genre universal reuse proof matrix (zero forks)

| # | Genre / Role | Key Parameters | Exact Neighbor Snap & Real Geometry Numbers |
|---|---|---|---|
| 1 | **Modern Civil Street** — Galvanized tapered octagonal upsweep + under-strut + Ø60 tenon | `profile_kind: "upsweep_arc", section: "octagonal", reach: 1600, rise: 550, root_size: 100, tip_size: 62, root_kind: "bolted_flange", root_flange_w: 160, root_flange_h: 248, root_port_size: 160, brace_kind: "under_strut", tip_kind: "tenon", tip_d: 60, material_kind: "galv_steel"` | `structural_post` `g1_civil` (`ring_band: false`, `mount_rings: [4200]` -> `r = 80.7`, `OD = 161.4`) → `fastened_plate` `clamp_collar` (`split_two_bolt`, `octagonal`, `pad_w: 160, pad_h: 250`, `bracket_out: {kind: "bracket_mount", gender: "female", size: 160.0}`) → `snap("arm", arm, "root", "collar.bracket_out", 0)` (`0.0%` delta, `root_flange_h >= 100 + 140` satisfied). Exposes `tip` (`pole_top`, `male`, `Ø60`, horizontal) for System 4 cobra-head luminaire. |
| 2 | **Industrial / Dieselpunk Plant** — Self-supporting cast-iron 180° gooseneck pipe + vertical pendant nozzle | `profile_kind: "gooseneck", section: "round", reach: 950, rise: 360, bend_r: 210, root_size: 60, tip_size: 48, root_kind: "spigot", root_port_size: 60, brace_kind: "none", tip_kind: "drop_pendant", tip_d: 48, material_kind: "cast_iron"` | `fastened_plate` `gusset_bracket` (`receiver_kind: "round_socket", receiver_d: 60, shelf_d: 190` -> `receiver_out: {kind: "pole_socket", gender: "female", size: 60.0, radius: 30.0}`) → `snap("arm", arm, "root", "gb.receiver_out", 0)` (`0.0%` delta). **No supporting brace pipe** (`brace_kind: "none"` — self-supporting gooseneck eliminating the impossible wedge-attached strut). `up_hint = [0, 1, 0]` keeps vertical sweep twist-free. Exposes downward `tip` (`pendant_mount`, `male`, `Ø48`, `[0,-1,0]`) for System 4 caged/bell luminaire. |
| 3 | **Sci-Fi / Tactical Outpost** — Anodized chamfered box-beam angled-knee boom + knee gussets + top pad + gimbal flange | `profile_kind: "angled_knee", section: "box_chamfered", reach: 1100, rise: 380, bend_r: 0, root_size: 110, tip_size: 72, root_kind: "bolted_flange", root_flange_w: 148, root_flange_h: 196, root_port_size: 150, brace_kind: "knee_gusset", tip_kind: "flange", tip_d: 120, material_kind: "anodized_alu"` | `structural_post` `g3_scifi` (`h_beam`, `face_0_front` width `230 mm`) → `fastened_plate` `flat_plate` (`220×280`, `M12` SHCS, `boss_h: 12` -> Option B `bracket_out: {kind: "bracket_mount", gender: "female", size: 150.0}`) → `snap("arm", arm, "root", "plate.bracket_out", 0)` (`0.0%` delta, flange sits cleanly inside `150 × 210 mm` boss clear of corner SHCS heads). Exposes `arm_top` site (`>= 200 mm`) + downward `tip` (`flange`, `sym`, `Ø120`) for System 4 gimballed optics pod. |
| 4 | **Rustic / Post-Apoc Frontier** — Chamfered timber gallows beam + 45° under-strut knee-brace + iron strap bands + forged clevis lug | `profile_kind: "straight", section: "timber_beam", reach: 850, rise: 0, bend_r: 0, root_size: 120, tip_size: 100, root_kind: "bolted_flange", root_flange_w: 168, root_flange_h: 264, root_port_size: 170, brace_kind: "under_strut", tip_kind: "clevis_lug", tip_d: 48, material_kind: "timber"` | `structural_post` `g4_frontier` (`timber`, `ring_band: false`, `mount_rings: [1800, 3200]`; at `z = 3200`, `r = 85.26`, `OD = 170.5`) → `fastened_plate` `clamp_collar` (`u_bolt_saddle`, `pad_w: 170, pad_h: 270`, `bracket_out: {kind: "bracket_mount", gender: "female", size: 170.0}`) → `snap("arm", arm, "root", "collar.bracket_out", 0)` (`0.0%` delta, `root_flange_h >= 120 + 140` satisfied). Exposes `arm_top` / `arm_under` sites + downward `tip` (`clevis`, `female`, `48 mm` jaw w/ cross-pin) for System 4 hanging lantern. |

## How the program does it

- **Rust geometry & UV scale**: `validate_pipe_bend` and `fillet_path_3d` guarantee kink-free, non-overlapping 3D bends scaled by `shape::quality::steps`; `tapered_sweep` builds twist-free parallel-transport frames seeded by `up_hint` and delegates to `loft_frames` for ear-clipped caps and continuous arc-length UVs normalized by `UV_TILE_MM = 1500.0`.
- **Lean semantic material budget (`<= 4` materials)** using verified `crates/shape/src/materials.yaml` `of` substances:
  1. Primary arm body: `galvanized` | `cast_iron` | `anodized_aluminum` | `wood`
  2. Secondary hardware (flanges, gussets, iron straps, brace brackets, clevis): `steel` | `galvanized`
  3. ISO fasteners & clevis pin: `ground_steel` | `galvanized`
  4. Optional elastomer grommet/collar sleeve: `rubber`
- **D-15 single current standard**: zero version forks; supports `realistic`, `styled`, and `cartoony` art styles; `detail_level()` `0`/`1`/`2` scales bend arc density, bevels, and ISO fastener detail; passes `--atlas`, `--godot`, `--collision`, rigid CSG merge (`not_merged: []`), `shape::touch` connectivity (`assembly_connected`), `crates/gen3d/tests/sweep.rs`, `cargo test --test uniformity`, and `gen3d audit`.
- **Visual verification provenance & material tracking**: every review sheet carries an explicit provenance banner distinguishing `AI MOCKUP`, `GEN3D MESH • PREVIEW`, and `GEN3D MESH • BAKED 2048`. Procedural PBR bake / TextureCraft material refinement quality is tracked **separately** and is **not approved yet** — Step 1/Step 2 sign-off covers physical geometry, joinery, and contracts only.
- **Known limits**: cannot simulate structural deflection under wind load, helical bolt threads, or wood grain knots beyond procedural variation.
- **Verification pictures**:
  - Step 2 (`GEN3D MESH • PREVIEW`, unbaked): 4-genre lineup `sheet.png`, `sheet_close.png` (root flanges, fasteners, self-supporting gooseneck, clevis pin, knee gussets), `sheet_joins.png` (zero gap on every `snap()` interface and brace anchor), `sheet_faces.png`, and `sheet_uv.png`.
  - Step 3 (`GEN3D MESH • BAKED 2048`): UV continuity across curved tapered sweeps and zero rust on non-corroding substances (material look-dev polish tracked separately).

## What it covers

### bracket_arm

Universal cantilever bracket arm, gooseneck pipe, angled-knee boom, and timber gallows beam (`role: "sub_assembly"`) built on `validate_pipe_bend`, `fillet_path_3d`, and `up_hint`-seeded `tapered_sweep`, with tightened structural brace anchor refusals (excluding decorative `scroll_arch` and using a self-supporting `brace_kind: "none"` industrial gooseneck), Option B `fastened_plate.bracket_out` alignment (`150.0 mm` clear boss on Genre 3), lean `<= 4` semantic materials, and typed `Port`/`Site` contracts snapping to `structural_post`, `fastened_plate`, and System 4 luminaires. Verified in `sheet.png`, `sheet_close.png`, `sheet_joins.png`, `sheet_faces.png`, and `sheet_uv.png` (physical direction approved; material refinement quality tracked separately).

## Kay's answer

> "The goose neck supporting pipe is an impossible part and attaches to a supporting wedge, which is not usable. The other sections look great. I suggest that for the industrial format, we don't need that supporting pipe." (2026-12-29)
> "Approved." (2026-12-29)
> "I'd also argue that the materials that are being generated by TextureCraft are not being refined enough. I'm only approving the physical direction here, not the materials. Many of the materials are not up to quality." (2026-12-29)

For: bracket_arm
