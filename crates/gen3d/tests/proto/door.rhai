// PROTOTYPE filler: a door for an opening: the hinged_panel generator, sized to the opening, with seeded face, handle, hinge side and opening.
import "_proto" as pr;
fn help() {
    #{ makes: "PROTOTYPE: a door in its frame that fits an opening",
       fits: #{ kind: "door", min: [600, 60, 1800], max: [1600, 400, 2600], clear: 1200, styles: [], ports: [], swings: true },
       moves: "the leaf turns in its frame",
       fields: #{ box: "[width of the opening, wall thickness, height of the opening]", style: "any", seed: "another number, another door" },
       example: #{ box: [1000, 150, 2100], seed: 2 } }
}
fn make(s) {
    let a = pr::ask(s);
    let frame = 60.0; let gap = 4.0;
    let face = pr::pick(a.seed, 1, ["panel", "planks", "flat"]);
    let spec = #{ size: [a.w - 2.0 * frame - 2.0 * gap, a.h - 2.0 * frame - 2.0 * gap], thickness: 45.0, frame: frame, gap: gap,
        hinge: pr::pick(a.seed, 2, ["left", "right"]), open: pr::pick(a.seed, 3, [0.0, 0.0, 25.0, 70.0]), handle: pr::pick(a.seed, 4, ["pull", "knob"]), face: face };
    if face == "panel" { spec.panels = 1 + (dice(a.seed, 5) * 3.0).to_int(); }
    let d = gen("hinged_panel", spec);
    let b = d.bounds();
    let m = model();
    // on the floor, centred in the opening, flush with the room side of the wall
    m.place("door", d.moved([-(b[0][0] + b[1][0]) / 2.0, 0.0, -b[0][2]]));
    m
}
