---
purpose: What gen3d promises other repos and users
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-22
---

# Contract

- `gen3d make <generator> <spec.json|-> --out <file.glb|.stl>` prints one JSON report; exit 0 made, 1 the spec cannot work (with why), 2 wrong use (test: `crates/gen3d/tests/sweep.rs`)
- Every part of every model is closed, has no triangle without area or UV area, and faces outwards (test: `crates/gen3d/tests/sweep.rs`)
- Nothing that moves cuts into anything: a door through its whole 180 degrees, a case's lid through 130; a script says what turns or slides with `m.turns` and `m.slides` (test: `crates/gen-script/src/lib.rs`)
