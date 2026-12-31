---
purpose: Subject brief for the procedural rock primitive kernel and generator (weathering, height-based crumbling, measurements, archetypes, intersection pruning, and two-rock composable formations)
owner: kaykayyali
issue: "#56"
last-reviewed: 2026-12-30
---

# Brief: Procedural Rock Primitive (`rock`)

A universal pure-Rust rock primitive (`crates/shape/src/rock.rs`) and Rhai generator (`scripts/rock.rhai`, `role: "primitive"`) supporting single rocks, measurement-driven clusters, procedural weathering and sedimentary strata, height-based crumbling, 6 geological archetypes, 5-stage intersection/useless-geometry elimination, and two-rock composable formations (`bridge`, `overhang`, `walkway_mountain`).

## Why build it

Existing `rock_cluster.rhai` builds fixed-layout convex-hull clusters using `faceted_solid_ex` without continuous weathering/fissure noise, sedimentary strata dipping planes, height-based crumbling profiles, cross-section slice measurements, multi-mode intersection pruning (`fuse`/`carve`/`separate`), or procedural two-rock connection formats. Level-design, nature, canyon, cliff, and outpost scenes need a single reusable rock primitive that measures real spans, clearances, slopes, and plateaus and composes any two unique rocks into bridges, overhanging shelters, or mountain walkways.

## What the real thing is for

- Single terrain anchors and cliff walls (`boulder`, `mesa`, `cliff`, `overhang`, `spire`, `talus_slope`).
- Multi-rock outcrops sharing dominant geological cleavage families with buried geometry removed (`fuse` or `carve`) or cleanly separated (`separate`).
- Composable two-rock formations where the engine measures opposing anchor patches, builds structurally grounded stone spans/canopies/walkways, and verifies walkable clearance or underpass headroom.

## How it is made and held

- Subdivided watertight icosphere (`subdiv = 2` for draft/styled, `3` for hero) deformed by an orientation-preserving diffeomorphism combining smooth-max cleavage planes, multi-octave fBm weathering, ridged crack fissures, dipping sedimentary strata bands, archetype radial/shear warps, and a 3-zone `CrumbleProfile` (`base_talus`, `mid_recess`, `rim_spall`).
- Exact Manifold plane cuts flatten the embeddable base (`Z = 0`), mesa caprock plateau (`Z = height`), and overhang lower shelter alcove.
- 5-stage `fuse_and_prune_rocks` pipeline performs ground clipping, volume-ordered intersection resolution (`fuse`, `carve`, or `separate`), subsumed-rock elimination (`>= 85%` overlap), disconnected micro-fragment/floating-chip pruning, safe decimation guarded against volume loss and self-intersections, and oriented positive-winding box UV reprojection at `UV_TILE_MM = 1500.0`.
- Two-rock connections (`rock_connect`) use `rock_measure` and `rock_measure_anchor` to loft embedded weathered arch bridges, cantilevered caprock overhangs with compression corbels, or grade-constrained mountain walkways carved via open-sky battered trench booleans.

## What moves, carries and connects

- Static rigid geometry (no moving joints); same-material touching solids merge cleanly (`not_merged: []`).
- Exposes `Site`s: `base` (`-Z` at `Z = 0`), `top` (verified contiguous plateau or ledge), `bridge_deck` (arch bridge), `shelter_floor` (overhang), and `summit` (walkway mountain).
- Exposes typed `Port`s: `entry_a` / `entry_b` (`walkway`), `alcove_front` (`opening`), and `walkway_start` / `walkway_end` (`walkway`).

## What touches it

Wind abrasion, freeze-thaw rim spalling, talus scree accumulation at cliff toes, dust settling on upward ledges, and crevice darkening in bedding seams (`granite`, `basalt`, `slate`, `sandstone`, `limestone` — all `class: stone`, `corrosion: false`).

## What varies

- `mode`: `single` | `cluster` | `connect`.
- `archetype`: `boulder` | `mesa` | `cliff` | `overhang` | `spire` | `talus_slope`.
- `size`: `[100..30000, 100..30000, 100..30000]` mm.
- `weathering`: `0..1`, `strata`: `0..1`, `strata_dip_deg`: `-35..35`, `crumble`: `0..1` or `{ amount, base_talus, mid_recess, rim_spall }`.
- `intersection`: `fuse` | `carve` | `separate`, `count`: `1..10`.
- `connect_format`: `bridge` | `overhang` | `walkway_mountain`, plus `width`, `clearance`, `overhang_reach`, `walkway_headroom`, `max_grade_deg`, `deck_z`, `rock_a`, `rock_b`.

## How the program does it

- Pure-Rust kernel in `crates/shape/src/rock.rs` with Rhai bindings in `crates/gen-script/src/lib.rs` and CLI primitive `scripts/rock.rhai`.
- `detail_level()` 0/1/2 scales icosphere subdivision (2 vs 3), loft station density, and safe decimation tolerance so `hero` strictly exceeds `styled`/`draft`.
- Verified with `rock_measure` (7 cross-section slices, taper/waist ratios, overhang depth & clearance, cardinal flank slopes, top plateau, COM/stability margin) and `PruneStats` reported in JSON output.
- Limits: uses oriented box-projected UVs (real-world `UV_TILE_MM = 1500.0`, zero folded UVs) rather than conformal LSCM unwrap; cannot simulate dynamic rockfall physics.
- Visual review sheets: `rock_archetypes_preview.png` and `rock_connect_preview.png` rendered via `gen3d check --proof --strict --png`.

## What it covers

### rock

Universal procedural rock primitive supporting single archetypes (`boulder`, `mesa`, `cliff`, `overhang`, `spire`, `talus_slope`), weathering, strata, height-based crumbling, geometry measurements, 5-stage intersection/useless-geometry pruning (`fuse`/`carve`/`separate`), clusters, and two-rock composable formations (`bridge`, `overhang`, `walkway_mountain`). Verified in `rock_archetypes_preview.png` and `rock_connect_preview.png`.

## Kay's answer

> "Implement a new rock primitive. Which can create 1 rock, or rock clusters, with procedural weathering, and height based crumbling that allows the procedural system to take measure ments, and apply common rock formation archetypes, like a mesa, cliff, overhang, etc. Design how rocks might intersect, and how to eliminate useless geometry, and also support taking 2 unique rocks, and procedurally connecting them to form new composable formats like a rock bridge, a rock over hang, or a rock mountain with a defined walkway" (2026-12-30)

For: rock.
