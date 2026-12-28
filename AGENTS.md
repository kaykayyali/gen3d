---
purpose: Vision, architecture rules, and where things are in gen3d, for agents
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-28
---

# Agents working on gen3d

Base rules: agent-base `AGENTS.md` (installed on every host). This file states the mission of `gen3d` and where its things live.

## Vision (D-14, D-15, D-10, D-11)

`gen3d` is a **curated, agent-usable 3D asset pipeline** — geometry kernels, construction knowledge (`Site`/`Slot`/`Port`,
fasteners, kinematics, physical validators), reusable sub-assemblies, and multi-style material/export tooling
(`realistic` / `styled` / `cartoony`, PBR bakes, palette atlases, LODs, collision) so **any agent can assemble AAA 3D
assets on demand** for its project.

- **Pipeline, not a catalog** (`docs/decisions/D-14-agent-asset-pipeline-vision.md`): this codebase curates the reusable
  engine, construction knowledge, and general sub-assemblies. Consuming projects assemble what they need when they need
  it via scenes, `gen()`, `packs/*.yaml`, and project-local `GEN3D_SCRIPTS` folders.
- **Compose from reusable sub-assemblies** (`docs/decisions/D-10-generators-stack-on-sites.md`, `D-11`): build general
  parts and mounts that expose `Site`s / `Port`s and pay off on objects other than the one they were first built for.
  Extract repeated hardware and structures (hinges, louvers, fans, ladders, brackets, frames, boxes) into shared
  sub-generators or `scripts/_*.rhai` kits rather than coding bespoke, monolithic per-asset scripts.
- **Knowledge first**: encode *why* a thing looks recognizable and works physically (real proportions, clearances, joinery,
  wear zones, functional motion) into reusable rules and validators so agents can rely on the engine instead of guessing.

## Where things are & workflow

- **Work**: issues in this repo (`https://git.damascusfront.net/kaykayyali/gen3d/issues`); labels, statuses, milestones and the release chain:
  agent-base `SDLC.md`. In flight = assignee + `status/in-progress` + the branch named in the issue.
  PRs: `refs/for/<integration branch> -o topic=agent/<you>/<issue#>` (`main`, or `develop` where the repo has one).
- **Docs standard**: `docs/layout.md` says where every file goes (enforced); ADRs in `docs/adr/` are Kay's, decisions
  in `docs/decisions/`, runbooks in `docs/runbooks/`. Load the `project-docs` skill before adding or moving a doc.
- **Hard knowledge** (architecture, conventions, runbooks): `docs/` here. Read `README.md` and `docs/decisions/D-14-agent-asset-pipeline-vision.md`
  first. Change `README.md` in the same commit as the change it describes.
- **Project memory**: Hindsight `shared`, tag `project:gen3d`. Recall with that tag before starting; retain
  observations with `project:gen3d`, `by:<you>`, `status:unverified` (Hermes specialists hand them to HaBB).
- **Deploy / run**: `cargo build --release`; `cargo test --workspace` (one Cargo writer at a time on Windows; see `docs/standing-rules.md` and `docs/runbooks/bake-and-audit.md` for preview-first bake/audit waves). `crates/gen3d/tests/sweep.rs` puts random ordinary specs through every
  generator and fails on any mesh fault; run one with `cargo test --test sweep -- lever`. A push to `main` deploys nothing.
- **Before adding a generator**: first check whether the need is a missing **geometry kernel**, a **reusable sub-assembly /
  mount**, or a **scene/pack composition** of existing parts. Every new public generator starts with its brief, before
  any code: `docs/briefs/README.md` has the questions you answer and put to Kay.
- **Single current standard** (`docs/decisions/D-15-single-current-standard.md`): every generator always supports the full current capability set (explicit `role`, `realistic`/`styled`/`cartoony`, `detail_level()` 0/1/2, `--atlas`, `--godot`, `--collision`). Never add `_v2`/`_old`/`_legacy`/`_alt` forks or leave stragglers behind. Run `gen3d audit` (`cargo test --test uniformity`) after any generator or kit change; downstream tools update in place by re-running `gen3d`.
- **Verification**: keep `Part::faults`, the sweep, and `gen3d audit` strict — fix the mesh or script, never the check. Every new public generator
  gets a line in `crates/gen3d/tests/sweep.rs` and is visually inspected (`docs/standing-rules.md`) before it is called done.
