// A lever, arm or crank: a round pivot boss, an arm out from it at an angle, and a grip at the end. With pair, a second arm
// and grip 180 degrees opposite (bicycle cranks). Built about the pivot at the origin, the boss pointing out along axis.
import "_lib" as lib;

fn help() {
    #{
        role: "sub_assembly", makes: "a lever, arm or crank: a pivot boss, an arm (round rod or flat bar) out from it at an angle, and an end grip (ball, bar, pedal, knob or plate); optionally a second arm opposite",
        units: "mm; the pivot is at the origin and the boss sticks out along axis (y by default); angle 0 points the arm up (z; for axis z, +y) and turns by the right-hand rule about the axis",
        fields: #{
            length: "pivot centre to grip centre, 20 to 2000 (needed)",
            angle: "degrees from up about the pivot axis, -360 to 360; default 0",
            radius: "of a round arm, or half the width of a flat one, 2 to a fifth of the length; default length / 25, at least 3",
            arm: "round or flat; default round",
            grip: "ball, bar, pedal, knob, plate or none; default ball",
            boss: "[radius, length] of the pivot boss; default [2 x radius, 2.6 x radius]; radius at least 1.2 x arm radius, length at least 2 x arm radius",
            axis: "x, y or z, the way the pivot points; default y",
            pair: "true adds a second arm and grip 180 degrees opposite; default false"
        },
        places: #{ pivot: "on the boss face, normal along the axis", tip: "at the grip, facing out along the axis (tip2 for the second arm)" },
        example: #{ length: 170, angle: 40, radius: 7, arm: "flat", grip: "pedal", boss: [16, 22], axis: "y", pair: true }
    }
}

// Local frame: boss along +z, arm along +y. Turn it by angle about the pivot axis, then lay the axis along x, y or z.
fn orient(p, axis, deg) {
    let q = p.turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], deg);
    if axis == "y" { q.turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 180.0).turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0) }
    else if axis == "x" { q.turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0).turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 90.0) }
    else { q }
}
fn orient_part_pt(p, axis, deg) {
    let o = [0.0, 0.0, 0.0];
    let q = turn_point(p, o, [0.0, 0.0, 1.0], deg);
    if axis == "y" { turn_point(turn_point(q, o, [0.0, 0.0, 1.0], 180.0), o, [1.0, 0.0, 0.0], -90.0) }
    else if axis == "x" { turn_point(turn_point(q, o, [0.0, 0.0, 1.0], 90.0), o, [0.0, 1.0, 0.0], 90.0) }
    else { q }
}

// One arm and its grip along +y from the pivot, as a list of parts, in the boss's middle plane zc.
fn arm_parts(k, len, r, zc, form, grip, mA, mG) {
    let ps = [];
    if form == "flat" { ps.push(slab(`arm${k}`, mA, 2.0 * r, len, lib::lo(2.0 * r, 1.6 * r), 0.9 * r, 0.15 * r).moved([0.0, len / 2.0, zc - 0.8 * r])); }
    else { ps.push(rod(`arm${k}`, mA, [0.0, 0.0, zc], [0.0, len, zc], r)); }
    let t = [0.0, len, zc];
    switch grip {
        "ball" => { ps.push(ball(`grip${k}`, mG, t, 1.9 * r)); }
        "bar" => { ps.push(rod(`grip${k}`, mG, [0.0, len, zc - 3.5 * r], [0.0, len, zc + 3.5 * r], 1.25 * r)); }
        "pedal" => {
            ps.push(rod(`spindle${k}`, mG, t, [0.0, len, zc + 2.4 * r], 0.7 * r));
            ps.push(slab(`grip${k}`, mG, 8.0 * r, 4.0 * r, 1.4 * r, 0.8 * r, 0.25 * r).moved([0.0, len, zc + 2.4 * r - 0.2 * r]));
        }
        "knob" => { ps.push(lathe(`grip${k}`, mG, [0.0, len, zc], [0.0, 0.0, 1.0], [[0.0, 0.0], [0.9 * r, 0.0], [0.9 * r, 1.4 * r], [2.2 * r, 2.0 * r], [2.4 * r, 3.2 * r], [1.8 * r, 4.2 * r], [0.0, 4.4 * r]])); }
        "plate" => { ps.push(slab(`grip${k}`, mG, 8.0 * r, 6.0 * r, 0.8 * r, 0.8 * r, 0.2 * r).moved([0.0, len + 2.0 * r, zc - 0.4 * r])); }
    }
    ps
}

fn make(s) {
    lib::only(s, ["length", "angle", "radius", "arm", "grip", "boss", "axis", "pair"]);
    let len = lib::within("length", num(lib::need(s, "length")), 20.0, 2000.0);
    let r = lib::within("radius", num(lib::or(s, "radius", lib::hi(3.0, len / 25.0))), 2.0, lib::hi(2.0, len / 5.0));
    let deg = lib::within("angle", num(lib::or(s, "angle", 0.0)), -360.0, 360.0);
    let form = lib::one_of("arm", lib::or(s, "arm", "round"), ["round", "flat"]);
    let grip = lib::one_of("grip", lib::or(s, "grip", "ball"), ["ball", "bar", "pedal", "knob", "plate", "none"]);
    let axis = lib::one_of("axis", lib::or(s, "axis", "y"), ["x", "y", "z"]);
    let pair = lib::or(s, "pair", false);
    if type_of(pair) != "bool" { throw "pair is true or false"; }
    let boss = lib::or(s, "boss", [2.0 * r, 2.6 * r]);
    if type_of(boss) != "array" || boss.len() != 2 { throw "boss is [radius, length]"; }
    let br = lib::within("boss radius", num(boss[0]), 1.2 * r, 4.0 * len);
    let bl = lib::within("boss length", num(boss[1]), 2.0 * r, 4.0 * len);
    let reach = 4.4 * r;
    if len < br + 2.0 * r { throw `length ${len} is too short for a boss of radius ${br}: make the length at least ${lib::round1(br + 2.0 * r)} or shrink the boss`; }
    let gripr = if grip == "ball" { 1.9 * r } else { 0.0 };
    if gripr > 0.0 && len < br + gripr + r { throw `length ${len} leaves no arm between the boss and the ball grip: lengthen it to ${lib::round1(br + gripr + r)} or more, or thin the arm`; }

    let metal = mat("M_Lever_Arm", [0.55, 0.56, 0.58], 1.0, 0.35);
    let dark = mat("M_Lever_Grip", [0.06, 0.06, 0.07], 0.2, 0.6);
    let zc = bl / 2.0;
    let boss_p = lathe("boss", metal, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [[0.0, 0.0], [0.9 * br, 0.0], [br, 0.08 * bl], [br, 0.92 * bl], [0.9 * br, bl], [0.0, bl]]);
    let parts = arm_parts("", len, r, zc, form, grip, metal, dark);
    if pair { parts += arm_parts("2", len, r, zc, form, grip, metal, dark).map(|p| p.turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 180.0)); }
    parts.push(boss_p);
    let m = model();
    for p in parts { m.add(orient(p, axis, deg)); }
    let o = [0.0, 0.0, 0.0];
    let ax = orient_part_pt([0.0, 0.0, 1.0], axis, 0.0);
    m.site("pivot", ax, orient_part_pt([0.0, 0.0, bl], axis, 0.0), [2.0 * br, 2.0 * br]);
    let tipz = if grip == "pedal" { zc + 2.4 * r + 1.2 * r } else if grip == "bar" { zc + 3.5 * r } else if grip == "knob" { zc + 4.4 * r } else { zc + r };
    let tl = if grip == "plate" { len + 2.0 * r } else { len };
    m.site("tip", ax, orient_part_pt([0.0, tl, tipz], axis, deg), [2.0 * r, 2.0 * r]);
    if pair { m.site("tip2", ax, orient_part_pt([0.0, -tl, tipz], axis, deg), [2.0 * r, 2.0 * r]); }
    m.report("pivot", [0.0, 0.0, 0.0]);
    m.report("axis", ax);
    m.report("angle", deg);
    m
}
