---
purpose: Kay's decision of 2026-12-30 establishing the Affinity System's Draft-1 token-economics principles, mandatory Affinity Map traces, 2D port backing, and machine enforcement gates
owner: kaykayyali
issue: "#47"
last-reviewed: 2026-12-30
id: D-47
date: 2026-12-30
status: active
decided-by: issue #47
---

## Decision

1. **Code owns spatial invariants to save agent tokens and enable Draft-1 reasoning**: Pushing alignment, occupancy, 2D flange/bolt backing, measured surface clearance, and cable routing into Rust (`Site` / `Slot` / `Port` / `Run`) replaces bespoke coordinate math scripts with declarative assemblies so Attempt 1 produces a connected, watertight, inspectable draft without custom code per item.
2. **2D physical backing and functional elevation zones**: Rectangular flange and pad ports declare 2D `footprint` and `bolt_span` checked in `Model::snap` (preventing mid-air bolt overhangs that scalar diameter checks miss). Tall masts expose purpose-named functional elevation zones (`service_front`, `sign_front`, `crest_front`) audited by `shape::touch::audit_mast_installation`.
3. **Mandatory Affinity Map trace on every composed item**: Every composed assembly exports `SITE_*` nodes, `PORT_*` metadata (`footprint_mm`, `bolt_span_mm`), and `asset.extras.affinity_traces` in glTF/GLB, and ships with an automated `review/affinity.py` X-ray trace sheet carrying the Teal `#0F5473` provenance header and `5x JOINT ZOOM` insets.
4. **Machine enforcement (`G7`) for existing and future generators**: `gen3d audit` and CI govern composability via a closed canonical `Port.kind` vocabulary, `help().places` / `help().fits.ports` runtime parity, `site_valid` ray checks, and cross-genre `composition.rs` proofs (`>= 2` distinct hosts for every new `sub_assembly`).

## Kay's words

> "Moving forward, i want an image showing an affinity map for each composed item, with traces showing how the affinity/snap system worked out where to place thing."
>
> "I don't think everything needs to work perfectly from day one when an agent says, \"Hey, I want to make a rocket ship.\" Maybe they don't always get a perfect rocket ship on day one or attempt one. However, their ability to reason and understand the system without having to make custom code every time is critical to making this tool useful because everything the code can do is something fewer tokens can be used to generate a better outcome."
>
> "Let's embed the affinity system architecture explainer and make sure that its core values and system are well documented inside of the project."

(2026-12-30, directing the Affinity System architecture, mandatory trace maps, and Draft-1 token-economics standard in `gen3d`.)

## Context

Pre-upgrade System 4 lamppost compositions (`#46`) passed scalar `5%` diameter port checks despite `-41 mm` and `-12 mm` mid-air bolt overhangs on mismatched collar pads, `50–70%` dead upper mast shafts, and `1.36 mm` wire-cage pinches. PR `#50` (`#47`) shipped `AffinityTrace` + `SITE_*`/`PORT_*` GLB export, `review/affinity.py`, 2D `footprint`/`bolt_span` validation, `surface_clearance` / `validate_clearance`, functional mast elevation zones, `audit_mast_installation`, and 5 new `poly.rs` kernels (`loft_spline` / `loft_spline_beveled`, `lathe_fluted`, `punched_shell`, `fin_bank`, `mitered_frame`). `D-47` codifies the Affinity System's core design values and Draft-1 ergonomics so every existing and future generator leverages it meaningfully.
