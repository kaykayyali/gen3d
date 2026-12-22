---
purpose: Rules for gen3d that no tool enforces (so they are not ADRs)
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-22
---

# Standing rules

- Look in the sim (agent-base G27; Kay, 2026-12-18: "leave notes in the system about LOOKING IN THE SIM for each project"). The sim here is `review/studio.sh --bake <scene.json|-> <model.glb> <dir>`: the bake refuses a model that fails the UV or mesh gate, and a near-black picture fails the run. Open `sheet.png`, `sheet_joins.png`, `sheet_faces.png` and `sheet_uv.png` yourself and say what you saw before calling a generator done.
