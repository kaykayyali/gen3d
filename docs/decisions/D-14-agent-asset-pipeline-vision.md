---
purpose: Kay's decision of 2026-12-26 that gen3d is an agent-usable 3D asset pipeline of kernels, construction knowledge and reusable sub-assemblies, not a catalog of one-off asset scripts
owner: kaykayyali
issue: "#14"
last-reviewed: 2026-12-26
id: D-14
date: 2026-12-26
status: active
decided-by: https://git.damascusfront.net/kaykayyali/gen3d/issues/1
---

## Decision

1. **Product vision**: `gen3d` is a **curated, agent-usable 3D asset pipeline** — geometry kernels, construction knowledge (`Site`/`Slot`/`Port`, fasteners, clearances, kinematics, physical validators), reusable sub-assemblies, and multi-style material/export tooling (`realistic` / `styled` / `cartoony`, PBR baking, shared palette atlases, LODs, collision) so **any agent can build AAA 3D assets on demand** for its project.
2. **Core vs. project boundary**: Consuming projects build the specific assets they need when they need them via composition (scenes, `gen()`, `GEN3D_SCRIPTS`, pack manifests). The `gen3d` repository stays focused on the pipeline, kernels, validation, construction knowledge, and **general, reusable sub-assemblies** — never a bloated catalog of bespoke one-off asset scripts.
3. **Decomposition rule (reinforcing D-10 & D-11)**: Before adding a public generator, identify the missing **kernel**, **reusable sub-assembly / mount**, or **construction knowledge** it exposes. Every new sub-assembly must carry `Site`s / `Port`s and pay off on objects other than the one it was first built for.
4. **Role of asset-pack benchmarks**: External asset packs (such as the 18-pack Humble Bundle in `docs/asset-pack-catalog.md`) serve as **stress-tests and decomposition benchmarks** to uncover missing kernels, sub-assemblies, stylization rules, and export features — not a list of 400 bespoke scripts to hand-code into core `gen3d`.

## Kay's words

> if i wanted 400 godot items, i could just pay the 25$
> what i want is a system that agents can use to build anything thats needed for a 3d project, so its really focused on the information and knowledge needed to do thay. the sub assemblies and scripting allow projects to build what they need when they need it, but the code base is purely focused on building and curating an asset pipeline system that any agent can use and build AAA assets for their needs

(2026-12-26, reviewing how new frontage and rooftop generators were being added to `gen3d`.)

## Context

After building the multi-style/palette-atlas pipeline, Phase 2 geometry kernels, and `gen3d pack`, ten new frontage and rooftop generators were written as standalone object-specific Rhai scripts that duplicated sub-parts inline (ladders, strap hinges, louver banks, fan shrouds/impellers, disconnect boxes, baseplates, brackets). Kay caught the drift immediately and locked the repo's mission back onto D-5, D-10, and D-11: `gen3d` curates the reusable pipeline, construction knowledge, and composable sub-assembly library that empowers agents across projects, rather than hand-coding static asset catalogs.
