// A door, flap or lid on a hinge: a leaf in a frame, a barrel hinge on one edge, a pull or knob on the other, opened by
// any angle. It stands upright in the x-z plane, centred on x, from z = 0; the front faces -y and it opens to the front.
// Things put "to" the leaf's sites are given as if it were shut and swing with it.
import "_lib" as lib;

fn help() {
    #{
        makes: "a door, flap or lid on a hinge, in a frame, with hinge knuckles and a pull or knob; opens by any angle",
        units: "mm; stands upright in the x-z plane, centred on x, from z = 0; front faces -y and it opens to the front; turn it with the item's turn to lay it flat as a lid or hatch",
        fields: #{
            size: "[width, height] of the leaf (needed)",
            thickness: "of the leaf (needed), 2 mm to a fifth of the short side",
            hinge: "left, right, top or bottom: the edge it turns on, seen from the front; default left",
            open: "degrees, 0 shut to 180; default 0",
            frame: "width of the frame round the leaf, 0 for none; default a tenth of the short side",
            knuckles: "how many hinge barrels along the hinge edge, 2 to 7; default from the length",
            handle: "pull, knob or none; default pull",
            gap: "between leaf and frame, default 2% of the short side"
        },
        places: #{ leaf: "the leaf's sites leaf_front and leaf_back: give positions as if it were shut; they swing with it" },
        example: #{ size: [300, 420], thickness: 18, hinge: "left", open: 60, handle: "pull" }
    }
}

fn make(s) {
    lib::only(s, ["size", "thickness", "hinge", "open", "frame", "knuckles", "handle", "gap"]);
    let size = lib::need(s, "size");
    if type_of(size) != "array" || size.len() != 2 { throw "size is [width, height]"; }
    let w = lib::within("width", size[0], 20.0, 5000.0);
    let h = lib::within("height", size[1], 20.0, 5000.0);
    let short = lib::lo(w, h);
    let t = lib::within("thickness", lib::need(s, "thickness"), 2.0, lib::hi(2.0, 0.2 * short));
    let side = lib::one_of("hinge", lib::or(s, "hinge", "left"), ["left", "right", "top", "bottom"]);
    let open = lib::within("open", lib::or(s, "open", 0.0), 0.0, 180.0);
    let fw = lib::within("frame", lib::or(s, "frame", 0.1 * short), 0.0, 0.3 * short);
    let gap = lib::within("gap", lib::or(s, "gap", 0.02 * short), 0.5, 0.08 * short);
    let handle = lib::one_of("handle", lib::or(s, "handle", "pull"), ["pull", "knob", "none"]);
    let along = if side == "left" || side == "right" { h } else { w };
    let kn = lib::or(s, "knuckles", lib::clamp((along / 120.0).round(), 2.0, 5.0) * 2.0 - 1.0);
    let kn = lib::within("knuckles", kn, 2.0, 7.0).to_int();

    let paint = mat("M_Panel", [0.5, 0.5, 0.52], 0.0, 0.45);
    let dark = mat("M_Panel_Frame", [0.08, 0.08, 0.09], 0.6, 0.4);
    let bevel = 0.2 * t;
    // the leaf: made lying with its thickness along y, so a slab of width x thickness, raised by its height
    let z0 = fw + gap;
    let leaf = slab("leaf", paint, w, t, h, 0.04 * short, bevel).moved([0.0, 0.0, z0]);
    let parts = [leaf];
    let swing = [];

    // frame: four bars round the leaf, as deep as the leaf and a little more, one solid
    if fw > 0.0 {
        let d = 1.3 * t;
        let ow = w + 2.0 * (gap + fw);
        let oh = h + 2.0 * (gap + fw);
        let bars = [
            slab("frame", dark, ow, d, fw, 0.0, 0.15 * fw),
            slab("frame", dark, ow, d, fw, 0.0, 0.15 * fw).moved([0.0, 0.0, oh - fw]),
            slab("frame", dark, fw, d, oh, 0.0, 0.15 * fw).moved([-(ow - fw) / 2.0, 0.0, 0.0]),
            slab("frame", dark, fw, d, oh, 0.0, 0.15 * fw).moved([(ow - fw) / 2.0, 0.0, 0.0])
        ];
        parts.push(join(bars).named("frame"));
    }

    // the hinge line runs in front of the leaf's front face, just outside the hinged edge
    let r = lib::clamp(0.45 * t, 2.0, 0.04 * short + 2.0);
    let yh = -t / 2.0 - r;
    let zc = z0 + h / 2.0;
    let o = []; let axis = []; let span = 0.0;
    switch side {
        "left" => { o = [-w / 2.0 - gap / 2.0, yh, z0]; axis = [0.0, 0.0, 1.0]; span = h; }
        "right" => { o = [w / 2.0 + gap / 2.0, yh, z0]; axis = [0.0, 0.0, 1.0]; span = h; }
        "top" => { o = [-w / 2.0, yh, z0 + h + gap / 2.0]; axis = [1.0, 0.0, 0.0]; span = w; }
        "bottom" => { o = [-w / 2.0, yh, z0 - gap / 2.0]; axis = [1.0, 0.0, 0.0]; span = w; }
    }
    // which way is "to the front": the leaf's middle must end up at lower y
    let mid = [0.0, 0.0, zc];
    let sign = if turn_point(mid, o, axis, 30.0)[1] < turn_point(mid, o, axis, -30.0)[1] { 1.0 } else { -1.0 };
    let deg = sign * open;

    // knuckles: evenly along the hinge, the odd ones on the leaf, the even ones on the frame, all on one pin
    let k = kn;
    let pitch = span * 0.8 / k;
    let start = span * 0.1;
    let pin = fitting();
    for i in 0..k {
        let a = start + pitch * i + 0.04 * pitch;
        let b = start + pitch * (i + 1) - 0.04 * pitch;
        let p0 = vadd(o, vmul(axis, a));
        let p1 = vadd(o, vmul(axis, b));
        let barrel = lathe(`hinge_knuckle${i}`, pin, p0, axis, [[0.45 * r, 0.0], [0.9 * r, 0.0], [r, 0.1 * r], [r, b - a - 0.1 * r], [0.9 * r, b - a], [0.45 * r, b - a]]);
        // its leaf: a thin plate from the barrel onto the face it belongs to
        let on_leaf = i % 2 == 1;
        let toward = if side == "left" { [1.0, 0.0, 0.0] } else if side == "right" { [-1.0, 0.0, 0.0] } else if side == "top" { [0.0, 0.0, -1.0] } else { [0.0, 0.0, 1.0] };
        let dir = if on_leaf { toward } else { vmul(toward, -1.0) };
        // a frame-side plate stays on the frame's face, short of its outer edge
        let reach = if on_leaf { 3.2 * r } else { lib::hi(0.5 * r, lib::lo(3.2 * r, gap / 2.0 + 0.85 * fw - 0.4 * r)) };
        let c = vadd(vadd(vmul(vadd(p0, p1), 0.5), vmul(dir, reach / 2.0 + 0.4 * r)), [0.0, r - 0.05 * t, 0.0]);
        let ln = b - a;
        let plate = if side == "left" || side == "right" { slab(`hinge_leaf${i}`, pin, reach, 0.35 * r, ln, 0.1 * r, 0.05 * r).moved([c[0], c[1], c[2] - ln / 2.0]) }
                    else { slab(`hinge_leaf${i}`, pin, ln, 0.35 * r, reach, 0.1 * r, 0.05 * r).moved([c[0], c[1], c[2] - reach / 2.0]) };
        // with no frame the fixed barrels stand alone, held by whatever the panel is put on
        if on_leaf { swing.push(barrel); swing.push(plate); } else if fw > 0.0 { parts.push(barrel); parts.push(plate); } else { parts.push(barrel); }
    }
    parts.push(rod("hinge_pin", pin, vadd(o, vmul(axis, start - 0.02 * span)), vadd(o, vmul(axis, start + 0.8 * span + 0.02 * span)), 0.4 * r));

    // the handle sits on the front, near the free edge
    if handle != "none" {
        let fy = -t / 2.0;
        let at = switch side {
            "left" => [w / 2.0 - 0.12 * w, fy, zc],
            "right" => [-w / 2.0 + 0.12 * w, fy, zc],
            "top" => [0.0, fy, z0 + 0.12 * h],
            "bottom" => [0.0, fy, z0 + h - 0.12 * h]
        };
        let hr = lib::clamp(0.05 * short, 4.0, 16.0);
        if handle == "knob" {
            swing.push(lathe("handle", fitting(), at, [0.0, -1.0, 0.0], [[0.0, 0.0], [0.55 * hr, 0.0], [0.5 * hr, 1.2 * hr], [1.3 * hr, 1.8 * hr], [1.4 * hr, 2.4 * hr], [1.1 * hr, 2.9 * hr], [0.0, 3.0 * hr]]));
        } else {
            let l = lib::clamp(0.35 * (if side == "left" || side == "right" { h } else { w }), 4.0 * hr, 300.0);
            let up = if side == "left" || side == "right" { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
            let out = -2.4 * hr;
            let a = vsub(at, vmul(up, l / 2.0));
            let b = vadd(at, vmul(up, l / 2.0));
            let q = 0.6 * hr;
            swing.push(tube("handle", fitting(), [vadd(a, [0.0, 0.3 * hr, 0.0]), vadd(a, [0.0, out + q, 0.0]), vadd(vadd(a, vmul(up, q)), [0.0, out, 0.0]), vadd(vsub(b, vmul(up, q)), [0.0, out, 0.0]), vadd(b, [0.0, out + q, 0.0]), vadd(b, [0.0, 0.3 * hr, 0.0])], 0.5 * hr));
        }
    }

    let m = model();
    // the leaf turns with its knuckles and handle
    let moving = [parts[0]];
    moving += swing;
    let turned = [];
    for p in moving { turned.push(p.turned(o, axis, deg)); }
    m.add(turned);
    for i in 1..parts.len() { m.add(parts[i]); }
    m.site("leaf_front", [0.0, -1.0, 0.0], [0.0, -t / 2.0, zc], [w - 2.0 * bevel, h - 2.0 * bevel]);
    m.site("leaf_back", [0.0, 1.0, 0.0], [0.0, t / 2.0, zc], [w - 2.0 * bevel, h - 2.0 * bevel]);
    m.swing("leaf", o, axis, deg);
    m.report("hinge_axis", #{ point: o, direction: axis, opened_by: deg });
    m.report("outside", [w + 2.0 * (gap + fw), h + 2.0 * (gap + fw)]);
    m
}
