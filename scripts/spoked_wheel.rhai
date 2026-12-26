// A wire-spoked wheel: a hub with two flanges, crossed (tangent) spokes laced alternately to the left and right flange,
// a rim, a tyre and the two axle stubs. It is centred at the middle of the axle and stands upright: with the axis along
// x it rolls along y. Every spoke starts inside a flange and ends inside the rim.
import "_lib" as lib;

fn help() {
    #{
        role: "sub_assembly", makes: "a wire-spoked wheel (bicycle, cart, pram, motorcycle): hub with two flanges, crossed spokes, rim, tyre and axle stubs",
        units: "mm; centred at the middle of the axle; with axis x or y it stands upright and its lowest point is at z = -radius; with axis z it lies flat",
        fields: #{
            radius: "to the outside of the tyre, 40 to 2000 (needed)",
            width: "of the tyre, or of the rim when there is no tyre (needed)",
            hub: "[radius, length]: radius of the flanges the spokes start in, length over both flanges; default from radius and width",
            spokes: "how many, even, 8 to 48, a multiple of 4 when they cross; default 32",
            cross: "how many spokes each one crosses, 0 (radial) to 3; default the most that fits, up to 3",
            tyre: "thickness of the tyre outside the rim, 0 for a bare rim; default 8% of radius",
            axis: "x, y or z: the direction of the axle; default x"
        },
        places: #{
            axle: "sites axle_left and axle_right at the two stub ends, facing out along the axis: fix the wheel to a fork or frame there",
            contact: "site contact at the lowest point of the tyre, facing down (with axis z: at -y, facing -y)"
        },
        example: #{ radius: 330, width: 32, hub: [28, 100], spokes: 32, cross: 3, tyre: 28, axis: "x" }
    }
}

// A point given along the axis, out from it and round it.
fn at(f, a, r, th) { vadd(vmul(f.a, a), vadd(vmul(f.u, r * th.cos()), vmul(f.v, r * th.sin()))) }

fn make(s) {
    lib::only(s, ["radius", "width", "hub", "spokes", "cross", "tyre", "axis"]);
    let rad = lib::within("radius", lib::need(s, "radius"), 40.0, 2000.0);
    let w = lib::within("width", lib::need(s, "width"), lib::hi(4.0, 0.02 * rad), 0.8 * rad);
    let ty = lib::within("tyre", lib::or(s, "tyre", 0.08 * rad), 0.0, 0.4 * rad);
    if ty > 0.0 && ty < 2.0 { throw `tyre ${ty} is too thin to make: use 2 or more, or 0 for a bare rim`; }
    let axis = lib::one_of("axis", lib::or(s, "axis", "x"), ["x", "y", "z"]);
    let n = lib::within("spokes", lib::or(s, "spokes", 32.0), 8.0, 48.0);
    if n != n.round() || n % 2.0 != 0.0 { throw `spokes ${n} must be an even whole number`; }
    let rs = lib::clamp(0.005 * rad, 0.8, 5.0);          // spoke radius
    let ro = rad - ty;                                    // rim outside
    let rd = lib::clamp(0.055 * rad, 3.0, 45.0);          // rim depth
    let ri = ro - rd;
    let rw = if ty > 0.0 { 0.8 * w } else { w };
    let hub = lib::or(s, "hub", [lib::clamp(0.09 * rad, 8.0 * rs, 0.5 * ri), lib::hi(1.6 * w, 12.0 * rs)]);
    if type_of(hub) != "array" || hub.len() != 2 { throw "hub is [radius, length]"; }
    let hf = lib::within("hub radius", hub[0], lib::hi(6.0, 8.0 * rs), 0.6 * ri);
    let hl = lib::within("hub length", hub[1], lib::hi(8.0, 10.0 * rs), 4.0 * rad);
    // a spoke may lean until it leaves its flange as a tangent; further and it would run through the hub
    let step = 4.0 * PI() / n;
    let rh = hf - 1.5 * rs;
    let most = ((rh / ri).acos() / step).floor();
    let cross = lib::within("cross", lib::or(s, "cross", lib::lo(3.0, most)), 0.0, 3.0);
    if cross != cross.round() { throw `cross ${cross} must be a whole number`; }
    let ni = n.to_int();
    if cross > most { throw `cross ${cross.to_int()} does not fit ${ni} spokes on a hub of radius ${hf}: each spoke would run through the hub; use cross ${most.to_int()}${if most > 0.0 { " or less" } else { " (radial)" }}, more spokes or a smaller hub`; }
    if cross > 0.0 && ni % 4 != 0 { throw `${ni} spokes cannot be laced crossed: use a multiple of 4 (${ni - 2} or ${ni + 2}), or cross 0`; }

    let f = switch axis {
        "x" => #{ a: [1.0, 0.0, 0.0], u: [0.0, 1.0, 0.0], v: [0.0, 0.0, 1.0] },
        "y" => #{ a: [0.0, 1.0, 0.0], u: [-1.0, 0.0, 0.0], v: [0.0, 0.0, 1.0] },
        "z" => #{ a: [0.0, 0.0, 1.0], u: [1.0, 0.0, 0.0], v: [0.0, 1.0, 0.0] }
    };
    let steel = mat("M_Wheel_Rim", [0.62, 0.63, 0.65], 1.0, 0.3);
    let wire = mat("M_Wheel_Spoke", [0.7, 0.71, 0.73], 1.0, 0.25);
    let hubm = mat("M_Wheel_Hub", [0.5, 0.51, 0.53], 1.0, 0.35);
    let rubber = mat("M_Wheel_Tyre", [0.03, 0.03, 0.03], 0.0, 0.9);
    let m = model();

    // rim: a ring with a shallow V towards the hub, the spokes end in its thick middle
    let e = 0.3 * rd;
    m.add(lathe("rim", steel, vmul(f.a, -rw / 2.0), f.a, [[ri, 0.25 * rw], [ro - e, 0.0], [ro, 0.0], [ro, rw], [ro - e, rw], [ri, 0.75 * rw]]));
    // tyre: sits a little into the rim, round shoulders, a flatter tread
    if ty > 0.0 {
        let r0 = ro - 0.1 * rd;
        let o = [];
        let ns = arc_steps(10, lib::hi(w / 2.0, rad - r0), 180.0);
        for i in 0..=ns {
            let t = PI() * i / ns;
            o.push([r0 + (rad - r0) * t.sin() ** 0.6, w / 2.0 - w / 2.0 * t.cos()]);
        }
        m.add(lathe("tyre", rubber, vmul(f.a, -w / 2.0), f.a, o));
    }
    // hub: two flanges and a waisted barrel, bored for the axle
    let ft = lib::clamp(0.08 * hl, 3.0 * rs, 0.3 * hl);  // flange thickness
    let hb = 0.55 * hf;                                   // barrel
    let ra = 0.45 * hb;                                   // axle
    let tp = lib::lo(0.5 * (hf - hb), 0.3 * (hl - 2.0 * ft));
    m.add(lathe("hub", hubm, vmul(f.a, -hl / 2.0), f.a, [[0.9 * ra, 0.0], [hf, 0.0], [hf, ft], [hb, ft + tp], [hb, hl - ft - tp], [hf, hl - ft], [hf, hl], [0.9 * ra, hl]]));
    let stub = lib::clamp(0.25 * hl, 4.0, 40.0);
    let end = hl / 2.0 + stub;
    m.add(rod("axle", hubm, vmul(f.a, -end), vmul(f.a, end), ra));

    // spokes: rim holes evenly round, in turn to the left and the right flange; in each flange every other spoke leans
    // forward and the rest back by `cross` hole spacings, on the two faces of the flange so that they pass each other
    let length = 0.0;
    for i in 0..ni {
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let lean = if (i / 2) % 2 == 0 { -1.0 } else { 1.0 };
        let th = 2.0 * PI() * i / n;
        let a = at(f, side * (hl / 2.0 - ft / 2.0) + lean * 0.35 * ft, rh, th + lean * cross * step);
        let b = at(f, side * 0.15 * rw, ri + 0.35 * rd, th);
        length = vlen(vsub(b, a));
        m.add(rod(`spoke_${i}`, wire, a, b, rs));
    }

    let down = if axis == "z" { [0.0, -1.0, 0.0] } else { [0.0, 0.0, -1.0] };
    m.site("axle_left", vmul(f.a, -1.0), vmul(f.a, -end), [2.0 * ra, 2.0 * ra]);
    m.site("axle_right", f.a, vmul(f.a, end), [2.0 * ra, 2.0 * ra]);
    m.site("contact", down, vmul(down, rad), [0.6 * w, 0.6 * w]);
    m.report("spoke_length_mm", lib::round1(length));
    m.report("crossed", cross);
    m.report("rim", #{ inside_radius: lib::round1(ri), outside_radius: lib::round1(ro), width: lib::round1(rw) });
    m.report("axle", #{ radius: lib::round1(ra), length: lib::round1(2.0 * end) });
    m
}
