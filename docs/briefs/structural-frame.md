---
purpose: Subject brief for Object 2 / System 1 — universal structural_frame generator and Rust structural_section / validate_web_holes kernels (D-10, D-11, D-14, D-15, D-47)
owner: kaykayyali
issue: "#53"
last-reviewed: 2026-12-30
---

# Brief: Structural Frame (`structural_frame`) — Object 2, System 1 of 4

System 1 of 4 in the Object 2 (Wheeled / Structural Chassis & Body) decomposition, replacing monolithic vehicle/chassis recipes (`vehicle_chassis.rhai`) with reusable cross-genre source parts:

1. **System 1 — Structural Rail / Ladder / Skid / Spine Frame (`structural_frame`, this brief)**
2. System 2 — Formed Sheet-Metal, Armor & Plank Panels (`sheet_panel`)
3. System 3 — Axle / Suspension / Bogie Modules (`axle_bogie`)
4. System 4 — Cab / Roll-Cage / Glazed Canopy (`canopy_cage`) + 4-genre benchmark & retirement of monolithic `vehicle_chassis.rhai`

Real-world engineering references:

- SAE J1868 / automotive HSLA ladder-frame chassis engineering: lipped C-channel rails with smooth kick-up arches over axle clearances, coined web lightening holes, tubular torsion crossmembers, and rubber-isolated body-mount outriggers.
- AISC Steel Construction Manual (Design Guide 2 — Web Openings in Beams): web lightening hole limits (`d <= 0.62 * clear_web_h`, center pitch `>= 1.5 * max_d`, clear margin from bend tangents and gusset bolts).
- ISO 4014 (hex bolts), ISO 4032 (hex nuts), ISO 7089 (plain washers), and ISO 4762 (socket head cap screws / SHCS).

## Why build it

Existing `scripts/vehicle_chassis.rhai` hardcodes an entire pickup/van/sedan/trailer body in one monolithic 819-line script, and `scripts/bed_frame.rhai` / `scripts/table_frame.rhai` / `scripts/tube_frame.rhai` cover only flat rectangular beds or thin tubular furniture frames. `structural_frame` (`role: "sub_assembly"`) extracts a single universal load-bearing rail frame reusable across civil utility truck chassis, industrial machinery skids, sci-fi rover spines, and frontier timber wagon/trailer underframes — with twist-free kick-up rails, validated coined web lightening holes, bolted gussets, outriggers, and 2D-backed `Port`/`Site` contracts.

## What the real thing is for

Carries vertical payload, cab/body, tank, or equipment dead weight across two symmetric longitudinal beams, resists racking and torsion through gusseted crossmembers / X-braces / drop cradles, and transfers loads cleanly into front/rear bumper or hitch mounts (`front_mount`, `rear_mount`), underside axle/suspension perches (`axle_front`, `axle_rear`), and lateral outriggers (`outrigger_l_*`, `outrigger_r_*`). A good structural frame puts stiffened webs outboard, open channel mouths inboard for bolted gusset access, coined collars around web lightening openings, and zero floating straps or cantilevered unsupported fasteners.

## How it is made and held

### Layer A — New Pure-Rust Kernels (`crates/shape/src/poly.rs` + `crates/gen-script`)

- **`structural_section(kind, dims, fillet_steps)`:** returns strictly CCW, root-filleted, non-self-intersecting 2D profiles for `"c_channel"`, `"lipped_channel"`, `"i_girder"`, `"hat_channel"`, and `"box_chamfer"`. Channel mouths face `+x` in local profile space so `tapered_sweep` along `+Y` with `up_hint = +Z` places flat webs outboard (`±X`) and open mouths inboard on both rails after `mirror_pair`.
- **`validate_web_holes(span_len, clear_web_h, holes_y_d, end_clear)`:** enforces AISC/SAE build-time refusals for oversized diameters (`d > 0.62 * clear_web_h`), insufficient web-post ligaments (`pitch < 1.5 * max_d`), and encroachment into rail ends, bend tangents, or gusset bolt zones.

### Layer B — Universal Source Part (`scripts/structural_frame.rhai`, `role: "sub_assembly"`)

- **Orientation & ground datum:** `+Y` front, `-Y` rear, symmetric rails at `X = ±gauge/2`, `+Z` up; resting bottom shifted to `Z = 0.0`.
- **Per-rail collision separation:** Longitudinal rails share `m_frame` and remain disjoint across `X = 0` (`gauge >= 560 >> rail_w`), while crossmembers, gussets, outriggers, straps, endplates, and drop cradles use `m_hw` / `m_cradle` so rigid CSG merges cleanly (`not_merged: []`) and `gen3d.collision/1` keeps tight per-rail collision boxes (`max_surface_gap_m <= 0.1 m`).
- **4 distinct crossmember architectures:** `tubular_k` (round torsion tube + end collars + stamped arched rear crossmember + riveted flared gussets + optional curved stamped U-channel engine cradle with drain holes), `gusseted_channel` (4 full-height flush-coped I-girder/C-channel cross-bearers + 4-bolt top splice plates + web shear cleats/bolts + optional beveled sump pan `cradle`), `x_brace` (CNC-milled diagonal X-truss + turret ring boss + 6-bolt corner saddle clamps + optional 2-level 45°-swept lower belly sub-frame cage), and `bolstered_timber` (3 full-depth mortised oak bolsters + overhanging chamfered sill horns + dark forged 3-face U-band straps, top T-straps & 8 interior 90° L-angle corner brackets).
- **4 end interfaces:** `bumper_horns` (open slotted 4-bolt projecting horns + recessed winch pad when tapered on metal, or exposed oak sill horns + bolster draw-plate on timber), `splice_plate` (CNC-pocketed bulkhead + lower tow-eyes + twin 6-bolt corner blocks), `shackle_lugs` (oversized corner end-bolster lifting/towing clevis shackles + pins + cotters), and `a_tongue` (`front_end` only: converging oak hounds + cross-stretcher + stepped wrought-iron saddle straps + forged nose strap & tall drop-pin clevis hitch).
- **4 lateral outrigger types:** `body_perch` (open-front stamped U-channel gusseted brackets + stepped 2-tier rubber isolator pucks + lower protruding threaded stem/locknut), `side_flange` (open 2-window triangulated K-truss arms + 4-bolt root flange + 6-bolt tip plates), `anchor_tabs` (drilled 3-hole `Z = 0` floor-anchor flange tabs welded flush along the lower outer rail flange), and `stake_pockets` (heavy forged rectangular-bar U-loop iron pockets bolted to outer oak/steel rail faces).

## What moves, carries and connects

Static rigid assembly (`moves` omitted). Load path: deck / outriggers → gusseted crossmembers → longitudinal rails → `axle_*` / `front_mount` / `rear_mount` ports.

### Typed `Port` & `Site` contract (`D-47` canonical kinds)

| Name | Type | `kind` | `gender` | Normal | Backing / Notes |
|---|---|---|---|---|---|
| `front_mount`, `rear_mount` | `Port` | `"flange"` or `"clevis"` | `"female"` | `[0, ±1, 0]` | 2D `footprint` + `bolt_span` on flange ends; `size: 48` on clevis |
| `axle_front`, `axle_rear` | `Port` | `"flange"` | `"female"` | `[0, 0, -1]` | 2D `footprint` + `bolt_span` under rail/kick-up perches |
| `outrigger_l_<i>`, `outrigger_r_<i>` | `Port` | `"flange"` (`body_perch`) or `"bracket_mount"` | `"female"` | `[0, 0, 1]` or `[∓1, 0, 0]` | 2D `footprint` (+ `bolt_span` on side plates) |
| `deck_front`, `deck_mid`, `deck_rear` | `Site` | — | — | `[0, 0, 1]` | Supported upper bearer/deck zones |
| `belly_bay` | `Site` | — | — | `[0, 0, 1]` | Emitted when `cradle: true` or `profile == "dropped_belly"` |
| `rail_web_l`, `rail_web_r` | `Site` | — | — | `[∓1, 0, 0]` | Clear outer rail web faces |
| `base` | `Site` | — | — | `[0, 0, -1]` | Resting contact plane at `Z = 0` |

## What touches it

Road grit, water spray, and underside debris collect on lower flanges, crossmember gussets, sump pans, and rubber isolator brackets (`dirt`, `crevices`, `edges`, `watermarks`, `grime`). Forged iron straps and e-coat steel wear at bolt flats and tow-pin bores; anodized alloy frames and zinc/brushed hardware carry `corrosion: false`.

## What varies

| Parameter | Range / Enum | Default | Physical Effect / Refusal |
|---|---|---|---|
| `length` | `1600..7200` mm | `4200` | Longitudinal rail span |
| `gauge` | `560..1600` mm | `860` | Rail center-to-center spacing |
| `rail_h` / `rail_w` / `wall_t` | `90..260` / `45..130` / `4..16` mm | `140` / `65` / `6` (`10` `i_girder`) | Rail section envelope; wall ratio checked in Rust |
| `section` | `lipped_channel`, `c_channel`, `i_girder`, `box_tube`, `timber_beam` | `lipped_channel` | Cross-section profile |
| `profile` / `kickup_h` | `flat`, `kickup_rear`, `double_kickup`, `dropped_belly` / `0..220` mm | `double_kickup` / `95` (`0` flat) | Refuses `kickup_h > 0` on `flat` |
| `front_taper` | `0.0..0.30` | `0.22` (`lipped_channel` + `double_kickup`), `0.0` else | Planform S-bend front-bay waisting; refuses `< 2200` mm length or `< 260` mm front bay |
| `crossmembers` / `cradle` | `gusseted_channel`, `tubular_k`, `x_brace`, `bolstered_timber` / bool | per `section` | Bay bracing + optional lower cradle/sump pan/belly cage |
| `front_end` / `rear_end` | `bumper_horns`, `splice_plate`, `shackle_lugs`, `a_tongue` (front) | `bumper_horns` | Refuses `a_tongue` on `rear_end` |
| `outriggers` / `outrigger_pairs` | `none`, `body_perch`, `side_flange`, `anchor_tabs`, `stake_pockets` / `0..4` | `body_perch` / `2` | Refuses mismatch between `none` and count |
| `web_holes` | `0..8` | `4` (`lipped_channel`/`box_tube`), `0` else | Refuses `> 0` on `timber_beam` and AISC violations |
| `web_pockets` | bool | `true` (`box_tube`), `false` else | CNC weight-relief pockets (`box_tube`) / kick-up embosses (`lipped_channel`); refused on `timber_beam` |
| `fastener_m` | `8, 10, 12, 16` | `10` | ISO metric fastener sizing |
| `material_kind` | `ecoat_steel`, `oxide_steel`, `anodized_alloy`, `oiled_timber` | per `section` | Primary substance (`<= 5` semantic materials) |
| `paint` / `trim` | optional palette name | default | Color override preserving `of` substance |

## How the program does it

- **Kernels:** `structural_section`, `validate_web_holes`, `validate_pipe_bend`, `fillet_path_3d`, `tapered_sweep`, `extrude_beveled`, `lathe`, `rod`, `tube`, `mirror_pair`, `pattern_rect`, `validate_fastener_pattern_rect`, `hex_bolt_washer`, `socket_cap`, and `validate_clearance`.
- **UV & material budget:** `UV_TILE_MM = 1500 mm` continuous rail sweep UVs; `<= 5` semantic material slots.
- **D-15 parity:** single unversioned generator; supports `realistic`/`styled`/`cartoony`, `detail_level()` `0`/`1`/`2` (`hero_tris > styled_tris`), `--atlas`, `--godot`, `--collision`.
- **Known limits:** does not simulate FEA bending stress, weld bead metallurgy, or brake-line clips along the inner web.
- **Verification pictures:** `obj2_sys1_structural_frame_4genres_preview.png`, `obj2_sys1_structural_frame_closeups_preview.png`, `obj2_sys1_composed_4genres_preview.png`, `obj2_sys1_structural_frame_affinity_map.png`, `obj2_sys1_structural_frame_baked_4genres.png`, and `obj2_sys1_structural_frame_baked_joins.png` (Step 2 `PREVIEW` + close-ups + Teal `#0F5473` Affinity Map + Step 3 Emerald `#16793B` `BAKED 2048` PBR pass).

## What it covers

### structural_frame

Universal symmetric structural rail / ladder / machinery-skid / rover-spine / timber wagon underframe (`role: "sub_assembly"`) supporting 5 cross-sections, 4 elevation profiles, front planform S-bend taper (`front_taper`), 4 crossmember architectures, 4 end interfaces, 4 lateral outrigger systems (including `anchor_tabs`), CNC web pockets / kick-up stiffening embosses (`web_pockets`), validated coined web lightening holes, and 2D-backed canonical `Port`/`Site` contracts. Verified in `obj2_sys1_structural_frame_4genres_preview.png`, `obj2_sys1_structural_frame_closeups_preview.png`, `obj2_sys1_composed_4genres_preview.png`, `obj2_sys1_structural_frame_affinity_map.png`, `obj2_sys1_structural_frame_baked_4genres.png`, and `obj2_sys1_structural_frame_baked_joins.png`.

## Kay's answer

> "(Recommended) Approve Step 1 spec as-is — proceed to Step 2 (implement Rust structural_section + validate_web_holes and scripts/structural_frame.rhai, then deliver 4-genre PREVIEW renders + Teal #0F5473 Affinity Maps)" (2026-12-30, with obj2_sys1_structural_frame_ref.png)

For: structural_frame
