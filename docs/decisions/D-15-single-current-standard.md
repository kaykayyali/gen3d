---
purpose: Kay's decision of 2026-12-26 that gen3d enforces one current capability standard across every generator with zero version forks or stragglers
owner: kaykayyali
issue: "#15"
last-reviewed: 2026-12-26
id: D-15
date: 2026-12-26
status: active
decided-by: https://git.damascusfront.net/kaykayyali/gen3d/issues/1
---

## Decision

1. **Uniform capability invariant**: Every generator in `gen3d` (Rust built-ins, every public script in `scripts/*.rhai`, and every `library` module) always supports the full current capability set: explicit `role` + `help()` contract, multi-style output (`realistic` / `styled` / `cartoony`), multi-tier `detail_level()` (`draft`=0, `game`=1, `hero`=2), `--atlas`, `--godot`, `--collision`, and zero `Part::faults` with empty `not_merged`.
2. **Zero version drift**: Never add `_v2`, `_old`, `_legacy`, `_new`, `_copy`, `_alt`, `_orig`, `_tmp`, or `_backup` forks, and never leave straggler scripts on an older tier. When the pipeline gains a capability, upgrade shared kits and every affected generator in the same wave and add the check to `gen3d audit`.
3. **Downstream update-in-place**: `gen3d` maintains one canonical source per generator. Downstream packs and consuming projects re-run `gen3d` / `gen3d pack build` to update their outputs in place rather than pinning divergent forks.
4. **Built-in enforcement**: `gen3d audit` and `crates/gen3d/tests/uniformity.rs` enforce these invariants on every generator and pack manifest with zero exemptions.

## Kay's words

> "Upgrade the remaining 2 Wave 0 sub-assemblies"
>
> I expect all assets to always have the same abilities.
>
> This project NEVER allows scripts to be out of date.
>
> make sure thats 100% built in. WE  NEVER allow inconsistent or multiple versions. we output, and we maintain, downstream tools then update in place.

(2026-12-26, directing the upgrade of the remaining Wave 0 sub-assemblies and built-in uniformity enforcement across `gen3d`.)

## Context

After proving `detail_level()`, `fillet_poly`, `extrude_beveled`, and `scripts/_hardware.rhai` on a 5-script vertical slice (`axial_fan`, `electrical_box`, `strap_hinge`, `louver_bank`, `rooftop_ac_unit`), `ladder_section`, `structural_column`, and earlier frontage/roof/old-works scripts were left on mixed tiers and without explicit `role` declarations. `D-15` locks the invariant that `gen3d` never carries stale or forked generator versions: shared kits (`_works.rhai`, `_hardware.rhai`, `_standards.rhai`) carry automatic tier scaling, every public script declares an explicit `role`, and `gen3d audit` enforces parity across every build mode and pack manifest.
