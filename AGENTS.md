---
purpose: Where things are in gen3d, for agents
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-22
---

# Agents working on gen3d

Base rules: agent-base `AGENTS.md` (installed on every host). This file says where this project's things are.

- **Work**: issues in this repo (`https://git.damascusfront.net/kaykayyali/gen3d/issues`); labels, statuses, milestones and the release chain:
  agent-base `SDLC.md`. In flight = assignee + `status/in-progress` + the branch named in the issue.
  PRs: `refs/for/<integration branch> -o topic=agent/<you>/<issue#>` (`main`, or `develop` where the repo has one).
- **Docs standard**: `docs/layout.md` says where every file goes (enforced); ADRs in `docs/adr/` are Kay's, decisions
  in `docs/decisions/`, runbooks in `docs/runbooks/`. Load the `project-docs` skill before adding or moving a doc.
- **Hard knowledge** (architecture, conventions, runbooks): `docs/` here. Read `README.md` first. Change it in
  the same commit as the change it describes.
- **Project memory**: Hindsight `shared`, tag `project:gen3d`. Recall with that tag before starting; retain
  observations with `project:gen3d`, `by:<you>`, `status:unverified` (Hermes specialists hand them to HaBB).
- **Deploy / run**: `cargo build --release`; `cargo test --workspace`. `crates/gen3d/tests/sweep.rs` puts random ordinary specs through every
  generator and fails on any mesh fault; run one with `cargo test --test sweep -- lever`. A push to `main` deploys nothing.
- **A new generator** starts with its brief, before any code: `docs/briefs/README.md` has the questions you answer and put to Kay.
- **Don't**: never loosen `Part::faults` or the sweep to let a generator pass; fix the mesh. A new generator gets a line in the sweep and is
  looked at (`docs/standing-rules.md`) before it is called done.
