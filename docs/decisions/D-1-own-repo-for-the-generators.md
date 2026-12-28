---
purpose: Kay's decision of 2026-12-22 that the 3D generators get a repo of their own, and that small local models no longer test them
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-22
id: D-1
date: 2026-12-22
status: active
decided-by: issue #1
---

## Decision

1. The procedural 3D generators move out of the earlier 3D prototype into this repo, in Rust and Rhai. The prototype repo links back to it later.
2. Small local models are no longer used to test them. The work is the implementation and improvement of the system itself.
3. The mesh faults the sweep found are fixed first.

## Kay's words

> Fix the faults, but we won't be testing small local models anymore because the latest frontier coding models cannot reliably test smaller models. So what we'll do instead is we'll focus purely on the implementation and improvement of the prototype system.

> I specifically am interested in the generative 3D capabilities. So what I would like to do is actually move the generative 3D capabilities into a novel repo where we can focus on just that tooling in Rust and Rye, and we can then link back into the prototype system later.

## Context

"Rye" is Rhai, the script language the newer generators are written in. The history of the earlier prototype's `engine/` came along;
D-5, D-8, D-10, D-11 and D-13 were made in the prototype repo and keep their numbers. `design.py`, in which a small local model designs an object,
stayed in the prototype repo.
