// PROTOTYPE. A cable junction box: say which cables arrive from which side; the box sizes itself, spaces the entries on a
// pitch and gives every one its gland.
import "_lib" as lib;
import "_conn" as c;

fn help() {
    #{
        makes: "PROTOTYPE: a junction box that sizes itself to the cables arriving on each side; every entry gets a metric gland (EN 62444) on a spanner-clear pitch",
        units: "mm; the box hangs on the wall y = 0 and its lid faces -y",
        fields: #{ entries: "side -> list of cable diameters, sides left, right, top, bottom, as in {left: [8, 8, 12], bottom: [20]} (needed)", lead: "length of cable drawn out of each gland; default 0: none, the port is the gland's mouth and a run brings the cable" },
        places: #{ lid: "the lid" },
        example: #{ entries: #{ left: [8, 8, 12], right: [6, 6, 6, 6], bottom: [20, 20], top: [14] }, lead: 220 }
    }
}
fn make(s) {
    lib::only(s, ["entries", "lead"]);
    let e = lib::need(s, "entries"); let lead = lib::or(s, "lead", 0.0);
    let dirs = #{ left: [-1.0, 0.0, 0.0], right: [1.0, 0.0, 0.0], top: [0.0, 0.0, 1.0], bottom: [0.0, 0.0, -1.0] };
    let need = #{ left: 0.0, right: 0.0, top: 0.0, bottom: 0.0 }; let pitch = #{}; let gl = #{}; let big = 24.0;
    for side in e.keys() {
        if !dirs.contains(side) { throw `there is no side ${side}; the sides are left, right, top, bottom`; }
        let gs = []; let p = 0.0;
        for d in e[side] { let g = c::gland_for(d); gs.push(g); p = lib::hi(p, g.af * 1.155 + 12.0); big = lib::hi(big, g.af); }   // across corners plus room for a spanner
        gl[side] = gs; pitch[side] = p; need[side] = p * gs.len().to_float() + 24.0;
    }
    let w = lib::hi(120.0, lib::hi(need.top, need.bottom)); let h = lib::hi(120.0, lib::hi(need.left, need.right));
    let dep = lib::hi(70.0, big * 1.155 + 34.0);
    if w > 800.0 || h > 800.0 { throw `that many entries on one side makes a box ${lib::round1(w)} x ${lib::round1(h)}: spread them over more sides (800 at most)`; }
    let grey = mat("M_Box", [0.60, 0.62, 0.64], 0.0, 0.55, "powder_coat"); let lidm = mat("M_Box_Lid", [0.70, 0.72, 0.74], 0.0, 0.5, "powder_coat");
    let brass = mat("M_Gland", [0.78, 0.76, 0.70], 1.0, 0.3, "brass"); let black = mat("M_Cable", [0.03, 0.03, 0.035], 0.0, 0.7, "rubber");
    let m = model(); let f = [0.0, -1.0, 0.0];
    m.add(c::aim(slab("box", grey, w, h, dep, 10.0, 3.0), [0.0, 0.0, 0.0], f));
    m.add(c::aim(slab("lid", lidm, w + 6.0, h + 6.0, 7.0, 12.0, 2.0), [0.0, -dep + 1.0, 0.0], f));
    // four lugs behind the corners, each screwed to the wall
    for sx in [-1.0, 1.0] { for sz in [-1.0, 1.0] {
        let lx = sx * (w / 2.0 - 15.0); let lz = sz * (h / 2.0 + 9.0);
        m.add(c::aim(slab(`lug${sx}${sz}`, grey, 26.0, 34.0, 5.0, 6.0, 1.0), [lx, 0.0, lz], f));
        m.add(lathe(`lug_screw${sx}${sz}`, screw_steel(), [lx, -5.0, lz + sz * 4.0], f, [[0.0, 0.0], [5.5, 0.0], [5.5, 1.5], [3.5, 3.6], [0.0, 3.6]]));
    } }
    let k = 0;
    for sx in [-1.0, 1.0] { for sz in [-1.0, 1.0] {
        m.add(lathe(`lid_screw${k}`, screw_steel(), [sx * (w / 2.0 - 9.0), -dep - 5.5, sz * (h / 2.0 - 9.0)], f, [[0.0, 0.0], [4.5, 0.0], [4.5, 1.5], [3.0, 3.2], [0.0, 3.2]])); k += 1;
    } }
    let chosen = [];
    for side in e.keys() {
        let d = dirs[side]; let gs = gl[side]; let n = gs.len(); let p = pitch[side];
        for i in 0..n {
            let t = (i.to_float() - (n - 1).to_float() / 2.0) * p;
            let o = if side == "left" || side == "right" { [d[0] * w / 2.0, -dep / 2.0, -t] } else { [t, -dep / 2.0, d[2] * h / 2.0] };
            let cd = e[side][i]; let g = gs[i]; let tag = `${side}_${i + 1}`;
            m.add(c::gland(tag, o, d, g, cd, brass, black));
            if lead > g.len + 1.0 { m.add(tube(`${tag}_cable`, black, [c::at(o, d, g.len - 2.0), c::at(o, d, lead)], cd / 2.0)); }
            m.port(tag, c::at(o, d, lib::hi(lead, g.len)), d, #{ kind: "cable", size: cd, gender: "sym" });
            chosen.push(`${tag}: ${cd} mm cable, gland M${g.M.to_int()} (${g.lo}-${g.hi})`);
        }
    }
    m.site("lid", f, [0.0, -dep - 6.0, 0.0], [w - 30.0, h - 30.0]);
    m.report("box", [w, dep, h]); m.report("pitch", pitch); m.report("glands", chosen);
    m
}
