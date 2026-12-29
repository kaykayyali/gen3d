---
name: gen3d-architecture
description: Decompose target 3D objects into universal gen3d source-part systems reusable across 3-4+ genres, define Rust kernel vs Rhai sub-assembly boundaries, and draft typed Site/Port, fastener, symmetry, UV, and material specs before coding.
purpose: Agent skill for decomposing composite objects into universal gen3d source-part systems
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-29
---

# Designing universal gen3d source-part systems

Design reusable procedural systems, not bespoke one-off asset recipes (`D-10`, `D-11`, `D-14`, `D-15`).

## 1. Read canonical rules first

- `docs/decisions/D-10-generators-stack-on-sites.md` (`Site`/`Port`/mount stacking)
- `docs/decisions/D-11-library-of-sub-assemblies.md` (general sub-assemblies)
- `docs/decisions/D-14-agent-asset-pipeline-vision.md` (pipeline, not catalog)
- `docs/decisions/D-15-single-current-standard.md` (single current standard)
- `docs/standing-rules.md` & `docs/briefs/README.md`
- Existing engine APIs: `crates/shape/src/lib.rs`, `crates/gen-script/src/lib.rs`, `crates/gen3d/src/slots.rs`, `scripts/_hardware.rhai`, `scripts/_conn.rhai`

## 2. Decomposition rule

1. Break a target composite object into physical source parts (e.g., structural member, fastened plate/collar, bracket arm, optical enclosure).
2. Reject any part that only fits one object. Each source part must prove **4 distinct uses across 3-4 genres** (e.g., civil street, industrial/dieselpunk, sci-fi/tactical, rustic/post-apoc) using the exact same generator and real `Site`/`Port` snaps to neighboring parts — zero forks.
3. Put **universal mechanics in Rust** (`crates/shape` + `crates/gen-script`):
   - Patterns & symmetry (`pattern_circle`, `pattern_rect`, `array_radial`, `mirror_pair`)
   - Typed port snapping & compatibility (`snap_port`, `kind` + gender + size)
   - ISO fastener tables & build-time validators (`pitch >= 2.5 x M`, `edge >= 1.5 x M`)
   - Connectivity & seating (`shape::touch`)
4. Put **parameterized physical source parts on top** (strict material/logic rules, zero hardcoded child fixtures from another system).

## 3. Step 1 design spec checklist

Every Step 1 spec must include:
- Real-world load path, materials, joinery, moving vs welded skins, and wear zones.
- Exact parameter table (names, ranges/enums, physical effects, invalid combos refused).
- Typed `Port` & `Site` contract (names, `kind`, outward normals, dimensions, clear of gussets/bolts/collars).
- UV & material budget (`UV_TILE_MM` real scale, continuous shaft/loft UVs, `<= 5-6` semantic materials from `materials.yaml`).
- 4-genre reuse matrix naming 4 concrete uses and exact neighbor `Site`/`Port` snaps.
- Red/green validation criteria (what must fail in Rust tests + what Step 2 `PREVIEW` and Step 3 `BAKED 2048` must show).
- Draft `docs/briefs/<subject>.md` with required front matter (`purpose`, `owner`, `issue`, `last-reviewed`). Leave `## Kay's answer` empty for the owner to record verbatim.

## 4. Three-step approval gate

Advance one source-part system at a time:
1. **Step 1 — Design spec approved** (no coding before approval).
2. **Step 2 — 4-genre `PREVIEW (unbaked)` geometry approved** (plus red/green validator proofs).
3. **Step 3 — `BAKED 2048` + UV/material/export sign-off** before starting the next system.
