---
purpose: Vision, architecture rules, and where things are in gen3d, for contributors and agents
owner: kaykayyali
issue: "#47"
last-reviewed: 2026-12-30
---

# Working on gen3d

This file states the mission, architecture rules, and workflow conventions for contributors and coding agents working in `gen3d`.

## Vision (D-14, D-15, D-47, D-10, D-11)

`gen3d` is a **curated, agent-usable 3D asset pipeline** — geometry kernels, construction knowledge (`Site`/`Slot`/`Port`,
2D backing, `affinity_traces`, fasteners, kinematics, physical validators), reusable sub-assemblies, and multi-style material/export tooling
(`realistic` / `styled` / `cartoony`, PBR bakes, palette atlases, LODs, collision) so **any agent can assemble AAA 3D
assets on demand** for its project.

- **Pipeline, not a catalog** (`docs/decisions/D-14-agent-asset-pipeline-vision.md`): this codebase curates the reusable
  engine, construction knowledge, and general sub-assemblies. Consuming projects assemble what they need when they need
  it via scenes, `gen()`, `packs/*.yaml`, and project-local `GEN3D_SCRIPTS` folders.
- **Affinity System & Draft-1 token efficiency** (`docs/decisions/D-47-affinity-system-and-draft1-economics.md`, `docs/slots.md` §19):
  everything Rust solves (`snap`, `on_site`, `fill`, 2D `footprint`/`bolt_span`, `validate_clearance`, `audit_mast_installation`,
  `SITE_*`/`PORT_*`/`affinity_traces`) is fewer tokens an agent spends writing bespoke math. Every composed item ships with an
  inspected `review/affinity.py` Teal `#0F5473` Affinity Map.
- **Compose from reusable sub-assemblies** (`docs/decisions/D-10-generators-stack-on-sites.md`, `D-11`): build general
  parts and mounts that expose `Site`s / `Port`s and pay off on objects other than the one they were first built for.
  Extract repeated hardware and structures (hinges, louvers, fans, ladders, brackets, frames, boxes) into shared
  sub-generators or `scripts/_*.rhai` kits rather than coding bespoke, monolithic per-asset scripts.
- **Knowledge first**: encode *why* a thing looks recognizable and works physically (real proportions, clearances, joinery,
  wear zones, functional motion) into reusable rules and validators so agents can rely on the engine instead of guessing.

## Where things are & workflow

- **Issues & PRs**: track work in repository issues and submit pull requests against the default branch. Keep changes focused and link the issue in the PR description.
- **Docs standard**: `docs/layout.md` defines where every file goes (enforced by CI); ADRs live in `docs/adr/`, decisions in `docs/decisions/`, and runbooks in `docs/runbooks/`. Every Markdown file carries `purpose`, `owner`, `issue`, and `last-reviewed` front matter.
- **Reference docs**: read `README.md`, `docs/decisions/D-14-agent-asset-pipeline-vision.md`, and `docs/standing-rules.md` first. Update `README.md` in the same commit as any change it describes.
- **Build & test**: `cargo build --release --features gpu` on GPU workstations (`wgpu` MSAA/shadows/SSAO previews; see `skills/gen3d-review/SKILL.md`), or plain `cargo build --release` on headless/CPU-only CI; `cargo test --workspace` (use one Cargo writer at a time on Windows; see `docs/standing-rules.md` and `docs/runbooks/bake-and-audit.md` for preview-first bake/audit waves). `crates/gen3d/tests/sweep.rs` puts random ordinary specs through every generator and fails on any mesh fault; run one with `cargo test --test sweep -- lever`.
- **Before adding a generator**: first check whether the need is a missing **geometry kernel**, a **reusable sub-assembly / mount**, or a **scene/pack composition** of existing parts. Every new public generator starts with its brief before any code: `docs/briefs/README.md` lists the questions to answer first.
- **Single current standard** (`docs/decisions/D-15-single-current-standard.md`): every generator always supports the full current capability set (explicit `role`, `realistic`/`styled`/`cartoony`, `detail_level()` 0/1/2, `--atlas`, `--godot`, `--collision`). Never add `_v2`/`_old`/`_legacy`/`_alt` forks or leave stragglers behind. Run `gen3d audit` (`cargo test --test uniformity`) after any generator or kit change; downstream tools update in place by re-running `gen3d`.
- **Verification**: keep `Part::faults`, the sweep, and `gen3d audit` strict — fix the mesh or script, never the check. Every new public generator gets a line in `crates/gen3d/tests/sweep.rs` and is visually inspected (`docs/standing-rules.md`) before it is called done.
