---
purpose: Kay's decision of 2026-12-22 that the 3D generators get a repo of their own, and that Qwen no longer tests them
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-22
id: D-1
date: 2026-12-22
status: active
decided-by: https://git.damascusfront.net/kaykayyali/gen3d/issues/1
---

## Decision

1. The procedural 3D generators move out of harness3d into this repo, in Rust and Rhai. harness3d links back to it later.
2. Qwen is no longer used to test them. The work is the implementation and improvement of the system itself.
3. The mesh faults the sweep found are fixed first.

## Kay's words

> Fix the faults, but we won't be testing Qwen anymore because the latest Claude Code models cannot reliably test smaller models. So what we'll do instead is we'll focus purely on the implementation and improvement of the harness3d system.

> I specifically am interested in the generative 3D capabilities. So what I would like to do is actually move the generative 3D capabilities into a novel repo where we can focus on just that tooling in Rust and Rye, and we can then link back into the harness3d system later.

## Context

"Rye" is Rhai, the script language the newer generators are written in. The history of harness3d's `engine/` came along;
D-5, D-8, D-10, D-11 and D-13 were made in harness3d and keep their numbers. `design.py`, in which Qwen designs an object,
stayed in harness3d.
