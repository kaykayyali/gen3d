// A door, flap or lid on a hinge: a leaf in a frame, a barrel hinge on one edge, a pull or knob on the other, opened by
// any angle. It stands upright in the x-z plane, centred on x, from z = 0; the front faces -y and it opens to the front.
// Things put "to" the leaf's sites are given as if it were shut and swing with it.
import "_lib" as lib;

fn help() {
    #{
        role: "sub_assembly", makes: "a door, flap or lid on a hinge, in a frame, with hinge knuckles and a pull or knob; opens by any angle",
        moves: "the leaf turns on its hinges",
        units: "mm; stands upright in the x-z plane, centred on x, from z = 0; front faces -y and it opens to the front; turn it with the item's turn to lay it flat as a lid or hatch",
        fields: #{
            size: "[width, height] of the leaf (needed)",
            thickness: "of the leaf (needed), 2 mm to a fifth of the short side",
            hinge: "left, right, top or bottom: the edge it turns on, seen from the front; default left",
            open: "degrees, 0 shut to 180; default 0",
            frame: "width of the frame round the leaf, 0 for none; default a tenth of the short side",
            knuckles: "how many hinge barrels along the hinge edge, 2 to 7; default from the length",
            handle: "pull, knob or none; default pull",
            gap: "between leaf and frame, default 2% of the short side",
            face: "panel (sunk panels framed by stiles and rails, both sides), planks (upright boards with V grooves) or flat; default panel",
            panels: "sunk panels along the long side for face panel, 1 to 4; default 1, or 2 on a leaf over 1.6 times as long as wide"
        },
        places: #{ leaf: "the leaf's sites leaf_front and leaf_back: give positions as if it were shut; they swing with it" },
        example: #{ size: [300, 420], thickness: 18, hinge: "left", open: 60, handle: "pull" }
    }
}

fn make(s) {
    lib::only(s, ["size", "thickness", "hinge", "open", "frame", "knuckles", "handle", "gap", "face", "panels"]);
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
    let kn = lib::or(s, "knuckles", lib::clamp((along / 120.0).round(), 2.0, 4.0) * 2.0 - 1.0);
    let kn = lib::within("knuckles", kn, 2.0, 7.0).to_int();

    let paint = mat("M_Panel", [0.5, 0.5, 0.52], 0.0, 0.45);
    let dark = mat("M_Panel_Frame", [0.08, 0.08, 0.09], 0.6, 0.4);
    let bevel = 0.2 * t;
    // the leaf: made lying with its thickness along y, so a slab of width x thickness, raised by its height
    let z0 = fw + gap;
    let leaf = slab("leaf", paint, w, t, h, 0.04 * short, bevel).moved([0.0, 0.0, z0]);
    // the face: a plain slab reads as a block, so a leaf is framed and panelled, or boarded, as doors and lids are made
    let face = lib::one_of("face", lib::or(s, "face", "panel"), ["panel", "planks", "flat"]);
    let long = lib::hi(w, h);
    let np = lib::within("panels", lib::or(s, "panels", if long > 1.6 * short { 2.0 } else { 1.0 }), 1.0, 4.0).to_int();
    if face == "panel" && t >= 6.0 && short >= 60.0 {
        let sw = 0.16 * short;               // stiles and rails
        let rd = 0.22 * t;                   // how deep each panel is sunk, front and back
        let cuts = [];
        let along_h = h >= w;
        let span = (if along_h { h } else { w }) - 2.0 * sw;
        let each = (span - (np - 1) * sw) / np;
        for k in 0..np {
            let a0 = sw + k * (each + sw);
            let q = if along_h { [0.0, z0 + a0, w - 2.0 * sw, each] } else { [-w / 2.0 + a0 + each / 2.0, z0 + sw, each, h - 2.0 * sw] };
            let cx = q[0]; let cz = q[1]; let pw = q[2]; let ph = q[3];
            for fy in [-t / 2.0, t / 2.0] {
                cuts.push(slab("x", paint, pw, 2.0 * rd, ph, 0.0, 0.8 * rd).moved([cx, fy, cz]));
            }
        }
        leaf = cut(leaf, cuts);
    } else if face == "planks" && t >= 4.0 {
        let n = lib::clamp((w / (0.14 * short + 40.0)).round(), 2.0, 12.0).to_int();
        let gw = lib::clamp(0.012 * w, 1.0, 5.0);
        let cuts = [];
        for k in 1..n {
            let x = -w / 2.0 + k * w / n;
            cuts.push(slab("x", paint, gw, 0.3 * t, h + 2.0, 0.0, 0.45 * gw).moved([x, -t / 2.0, z0 - 1.0]));
        }
        leaf = cut(leaf, cuts);
    }
    let parts = [leaf];
    let swing = [];

    // frame: four bars round the leaf, one solid. Flush with the leaf at the front, where the hinge barrels turn (standing
    // proud there it cut into them), and a little deeper than the leaf at the back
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
        parts.push(join(bars).named("frame").moved([0.0, 0.15 * t, 0.0]));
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
    // the barrels run on each other with a hair between them; a wider gap reads as a break in the hinge
    let play = lib::clamp(0.004 * pitch, 0.1, 0.4);
    let pin = fitting();
    for i in 0..k {
        let a = start + pitch * i + play;
        let b = start + pitch * (i + 1) - play;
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
    // the pin runs inside the knuckles and is capped at both ends by a domed button (a bare pin end reads as unfinished)
    let e0 = start + play;
    let e1 = start + 0.8 * span - play;
    // with an even number of barrels the last one is the leaf's and turns under its cap: that cap sits on the pin, clear of it
    let top = if k % 2 == 0 { 0.1 } else { -0.3 };
    parts.push(rod("hinge_pin", pin, vadd(o, vmul(axis, e0)), vadd(o, vmul(axis, e1 + lib::hi(top + 0.1, 0.0))), 0.4 * r));
    let dome = [[0.0, 0.0], [r, 0.0], [r, 0.12 * r], [0.85 * r, 0.32 * r], [0.55 * r, 0.45 * r], [0.2 * r, 0.5 * r], [0.0, 0.51 * r]];
    // sunk a little into the end knuckles, so that the merge makes them one solid
    parts.push(lathe("hinge_cap_top", pin, vadd(o, vmul(axis, e1 + top)), axis, dome));
    parts.push(lathe("hinge_cap_bottom", pin, vadd(o, vmul(axis, e0 + 0.3)), vmul(axis, -1.0), dome));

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
            // up from the leaf, a quarter round, along, a quarter round, and back
            let q = 1.4 * hr;
            let path = [vadd(a, [0.0, 0.3 * hr, 0.0])];
            for e in 0..2 {
                let end = if e == 0 { a } else { b };
                let inward = if e == 0 { up } else { vmul(up, -1.0) };
                let c = vadd(vadd(end, vmul(inward, q)), [0.0, out + q, 0.0]);
                let nq = arc_steps(8, q, 90.0);
                for i in 0..=nq {
                    let g = (if e == 0 { i } else { nq - i }) * 90.0 / nq;
                    path.push(vadd(c, vadd(vmul(inward, -q * cos(g.to_radians())), [0.0, -q * sin(g.to_radians()), 0.0])));
                }
            }
            path.push(vadd(b, [0.0, 0.3 * hr, 0.0]));
            swing.push(tube("handle", fitting(), path, 0.5 * hr));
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
    m.turns(turned, o, axis, -deg, sign * 180.0 - deg);
    m.site("leaf_front", [0.0, -1.0, 0.0], [0.0, -t / 2.0, zc], [w - 2.0 * bevel, h - 2.0 * bevel]);
    m.site("leaf_back", [0.0, 1.0, 0.0], [0.0, t / 2.0, zc], [w - 2.0 * bevel, h - 2.0 * bevel]);
    m.swing("leaf", o, axis, deg);
    m.report("hinge_axis", #{ point: o, direction: axis, opened_by: deg });
    m.report("outside", [w + 2.0 * (gap + fw), h + 2.0 * (gap + fw)]);
    m
}
