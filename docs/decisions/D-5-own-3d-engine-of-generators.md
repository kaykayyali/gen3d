---
purpose: Kay's decision of 2026-12-16 to connect Sculta now and build our own Rust engine of procedural 3D generators
owner: kaykayyali
issue: "#5"
last-reviewed: 2026-12-16
id: D-5
date: 2026-12-16
status: active
decided-by: https://git.damascusfront.net/kaykayyali/harness3d/issues/5
---

## Decision

1. Sculta is connected as a modelling tool now and compared with Blender.
2. We build our own engine in Rust: crates for the base shapes, and crates for purpose-built generators such as pipe, cable and wire systems, crates, shelves and sci-fi parts. It has a CAD mode and a creative mode.
3. Every generator has validators and limits inside which it always works. UVs and PBR materials follow one established pattern, taken from NAGER Outfitters.
4. The engine sits behind a CLI or MCP. The small model thinks and checks itself; the output is procedural. Edge cases are fixed when found.

## Kay's words

> Let's connect to it. We can build our own, get it set up, see how it lives up to its task.

> So like, let's just make crates for all of the different type of base meshes that we need to support, and then make crates for procedural like purpose-built generators like pipe systems, cable systems, wire systems.

> there should be like a CAD mode for this, right? But what about creative work?

> each tool and procedural generator could have like basic sort of like validators and limitations, sort of thresholds where things are going to work no matter what, and the agent can just like brain dump that in

> now we can allow a smaller model to just do the thinking, validate its own thinking, get really good at that, and then the output is all procedural and pretty much bulletproof, except for edge cases. And when we find those edge cases, we fix them, right?

## Context

Sculta 0.4.7 rebuilt the test hinge to 20 of 20 and 20 random parts exactly (2026-12-16). It is two weeks old, GPL-3.0 and takes no pull requests. Open: the solid kernel, the script language and the first generators.
