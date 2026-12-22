---
purpose: Rules for gen3d that no tool enforces (so they are not ADRs)
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-22
---

# Standing rules

- Before a new generator, or a rework to make one look more real, answer the questions of `docs/briefs/README.md` and put them to Kay (Kay, 2026-12-22: "I think the core problem here is that you built it without asking me what makes that generator good"). `cargo test --test briefs` refuses a new generator without his answer; nothing checks a rework, so that one is on you.
- Look in the sim (agent-base G27; Kay, 2026-12-18: "leave notes in the system about LOOKING IN THE SIM for each project"). The sim here is `review/studio.sh --bake <scene.json|-> <model.glb> <dir>`: the bake refuses a model that fails the UV or mesh gate, and a near-black picture fails the run. It stamps every picture BAKED and its map size, or PREVIEW: Kay is sent only stamped BAKED pictures. For a view it does not take, give it a camera (`shots.json`), never a renderer of your own. Open `sheet.png`, `sheet_close.png`, `sheet_joins.png`, `sheet_faces.png` and `sheet_uv.png` yourself and say what you saw before calling a generator done.
- One rigid thing leaves its generator as one outer skin a material (Kay, 2026-12-22: "They should be getting merged so that there's one uniform outer geometry, and we also don't have any unseen internal geometry"). The program does it (`shape::csg::merge`) for every item; parts that turn on each other (a door on its hinge, the links of a chain) stay apart, and a script says so with `moves` in its `help()`. The report names what could not be merged under `not_merged`, and the sweep fails unless it is empty.
- Wear goes where the thing would scrape: evenly along the outside edges, less on the inside, never only on the corners (Kay, 2026-12-22: "the scraping would happen a little more uniformly on the outside edges and less on the inside edges, not only on the corners").
