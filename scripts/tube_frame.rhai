// A frame of round tubes welded at named nodes: chair and table frames, racks, stands, roll cages, a bike frame.
// Where exactly two tubes meet the tube bends round the corner; where three or more meet, or a tube ends, the joint is
// a weld; a branch butting into a tube that runs on through gets a weld bead of its own. The tubes are one closed
// solid. Coordinates are mm in the item's own space, z up.
import "_lib" as lib;

fn help() {
    #{
        role: "sub_assembly", makes: "a frame of round tubes joined at named nodes, bent where two meet, welded where more meet; the tubes are one solid, and a branch that butts into a tube running through gets a weld bead (part frame_weld_<node>_<branch>, painted like the frame)",
        units: "mm, in the item's own space, z up; place it with pos like any item",
        fields: #{
            nodes: "{name: [x, y, z]} the points the tubes join (needed)",
            tubes: "[[from, to] or [from, to, radius]] between nodes (needed)",
            radius: "of the tubes, 3 to 150; default 12",
            bend: "radius of the bend where exactly two tubes meet, 0 for a sharp mitre; default 3 x radius",
            caps: "true puts a rounded cap on every free tube end; default true",
            feet: "names of nodes that get a round foot pad"
        },
        places: #{ node: "every node is a site node_<name> facing up, for things to sit on" },
        example: #{
            nodes: #{ fl: [-200, -200, 0], fr: [200, -200, 0], bl: [-200, 200, 0], br: [200, 200, 0], tfl: [-180, -180, 450], tfr: [180, -180, 450], tbl: [-180, 180, 450], tbr: [180, 180, 450] },
            tubes: [["fl", "tfl"], ["fr", "tfr"], ["bl", "tbl"], ["br", "tbr"], ["tfl", "tfr"], ["tfr", "tbr"], ["tbr", "tbl"], ["tbl", "tfl"], ["fl", "fr"], ["bl", "br"]],
            radius: 12, bend: 30, feet: ["fl", "fr", "bl", "br"]
        }
    }
}

// The points of a round bend at corner p between the directions back to a and on to b.
fn bend_at(a, p, b, r, room) {
    let d1 = vunit(vsub(a, p));
    let d2 = vunit(vsub(b, p));
    let c = lib::clamp(vdot(d1, d2), -1.0, 1.0);
    let th = c.acos();
    if th > PI() - 0.02 || r <= 0.0 { return [p]; }
    // the bend starts this far before the corner; a short tube gets a tighter bend
    let t = lib::lo(r / (th / 2.0).tan(), room);
    let rr = t * (th / 2.0).tan();
    let t1 = vadd(p, vmul(d1, t));
    let t2 = vadd(p, vmul(d2, t));
    let centre = vadd(p, vmul(vunit(vadd(d1, d2)), rr / (th / 2.0).sin()));
    let axis = vcross(vsub(t1, centre), vsub(t2, centre));
    let sweep = PI() - th;
    let n = arc_steps(lib::clamp((sweep / 0.2).ceiling(), 3.0, 16.0).to_int(), rr, sweep * 180.0 / PI());
    let out = [];
    for i in 0..=n { out.push(turn_point(t1, centre, axis, sweep * 180.0 / PI() * i / n)); }
    out
}

// The bead of a fillet weld where a branch tube (direction d from the node, radius r) butts into a tube that runs
// through the node (axis a, radius rr): a small tube along the curve where the branch's surface meets the run's.
fn weld_bead(name, c, a, rr, d, r, steel) {
    let u = vcross(d, a);
    if vlen(u) < 0.1 { u = vcross(d, [1.0, 0.0, 0.0]); }
    if vlen(u) < 0.1 { u = vcross(d, [0.0, 1.0, 0.0]); }
    u = vunit(u);
    let v = vcross(d, u);
    let da = vdot(d, a);
    let dp = vsub(d, vmul(a, da));
    let dd = vdot(dp, dp);
    let n = lib::hi(24, arc_steps(48, r, 360.0));
    let b = 0.2 * lib::lo(r, rr);
    // the height up the branch, round it, where the branch's surface meets the run's
    let ts = [];
    for i in 0..n {
        let f = 2.0 * PI() * i / n;
        let w = vadd(vmul(u, r * f.cos()), vmul(v, r * f.sin()));
        let wp = vsub(w, vmul(a, vdot(w, a)));
        // |wp + dp t| = rr: the outer root is where the branch leaves the run's surface
        let bq = vdot(wp, dp);
        let disc = bq * bq - dd * (vdot(wp, wp) - rr * rr);
        ts.push(if disc > 0.0 && dd > 1e-6 { (-bq + disc.sqrt()) / dd } else { 0.0 });
    }
    // smoothed round the loop: where the two tubes are near the same size the crossing curve turns sharply at the
    // sides, sharper than the bead is thick, and the bead would cross itself
    for pass in 0..6 {
        let sm = [];
        for i in 0..n { sm.push(0.25 * ts[(i + n - 1) % n] + 0.5 * ts[i] + 0.25 * ts[(i + 1) % n]); }
        ts = sm;
    }
    let pts = [];
    for i in 0..n {
        let f = 2.0 * PI() * i / n;
        let w = vadd(vmul(u, r * f.cos()), vmul(v, r * f.sin()));
        let q = vadd(w, vmul(d, ts[i]));
        pts.push(vadd(c, q));
    }
    loop_tube(name, steel, pts, b)
}

fn make(s) {
    lib::only(s, ["nodes", "tubes", "radius", "bend", "caps", "feet"]);
    let nodes = lib::need(s, "nodes");
    let tubes = lib::need(s, "tubes");
    if type_of(nodes) != "map" || nodes.len() < 2 { throw "nodes is {name: [x, y, z]}, two or more"; }
    if type_of(tubes) != "array" || tubes.len() < 1 || tubes.len() > 80 { throw "tubes is a list of 1 to 80 [from, to] or [from, to, radius]"; }
    let r0 = lib::within("radius", lib::or(s, "radius", 12.0), 3.0, 150.0);
    let bend = lib::within("bend", lib::or(s, "bend", 3.0 * r0), 0.0, 3000.0);
    let caps = lib::or(s, "caps", true);
    let feet = lib::or(s, "feet", []);
    let bad = [];
    for k in nodes.keys() {
        let p = nodes[k];
        if type_of(p) != "array" || p.len() != 3 { bad.push(`node ${k} must be [x, y, z]`); }
    }
    // each tube: its ends, its radius; the graph of who meets whom
    let ts = [];
    let deg = #{};
    let seen = #{};
    for i in 0..tubes.len() {
        let q = tubes[i];
        if type_of(q) != "array" || q.len() < 2 || q.len() > 3 { bad.push(`tube ${i} must be [from, to] or [from, to, radius]`); continue; }
        let a = q[0]; let b = q[1];
        if !nodes.contains(a) || !nodes.contains(b) { bad.push(`tube ${i}: no node named ${if nodes.contains(a) { b } else { a }}; the nodes are ${nodes.keys()}`); continue; }
        if a == b { bad.push(`tube ${i} goes from ${a} to itself`); continue; }
        let key = if a < b { `${a}|${b}` } else { `${b}|${a}` };
        if seen.contains(key) { bad.push(`tube ${i}: ${a} to ${b} is there twice`); continue; }
        seen[key] = true;
        let r = if q.len() == 3 { lib::within(`tube ${i} radius`, q[2], 3.0, 150.0) } else { r0 };
        let l = vlen(vsub(nodes[b], nodes[a]));
        if l < 3.0 * r { bad.push(`tube ${i} from ${a} to ${b} is ${lib::round1(l)} long, shorter than 3 x its radius ${r}`); continue; }
        ts.push(#{ a: a, b: b, r: r, used: false });
        deg[a] = lib::or(deg, a, 0) + 1;
        deg[b] = lib::or(deg, b, 0) + 1;
    }
    for f in feet { if !nodes.contains(f) { bad.push(`foot ${f}: no such node`); } }
    if bad.len() > 0 { throw bad; }

    // chains: walk from tube to tube through nodes where two tubes of the same radius meet, and straight on through
    // a node where more meet when it goes on within 15 degrees (a leg through its stretcher weld): the tube there is one
    // piece, bent if it must, and the branch butts in
    let chains = [];
    let through = #{};
    for i in 0..ts.len() {
        if ts[i].used { continue; }
        // go back to where this chain starts
        let path = [ts[i].a, ts[i].b];
        ts[i].used = true;
        for dir in 0..2 {
            loop {
                let end = if dir == 0 { path[path.len() - 1] } else { path[0] };
                let prev = if dir == 0 { path[path.len() - 2] } else { path[1] };
                if path.len() > 2 && path[0] == path[path.len() - 1] { break; }
                let came = vunit(vsub(nodes[end], nodes[prev]));
                let next = -1;
                for j in 0..ts.len() {
                    if ts[j].used || ts[j].r != ts[i].r || (ts[j].a != end && ts[j].b != end) { continue; }
                    let o = if ts[j].a == end { ts[j].b } else { ts[j].a };
                    if deg[end] == 2 || vdot(came, vunit(vsub(nodes[o], nodes[end]))) > 0.966 { next = j; break; }
                }
                if next < 0 { break; }
                through[end] = true;
                ts[next].used = true;
                let o = if ts[next].a == end { ts[next].b } else { ts[next].a };
                if dir == 0 { path.push(o); } else { path.insert(0, o); }
            }
        }
        chains.push(#{ path: path, r: ts[i].r });
    }

    let steel = mat("M_Tube", [0.55, 0.56, 0.58], 1.0, 0.35);
    let solids = [];
    let total = 0.0;
    // where a reviewer should look closely: every bend and every node a tube reaches
    let joins = [];
    for c in chains {
        let names = c.path;
        let closed = names.len() > 3 && names[0] == names[names.len() - 1];
        let pts = [];
        for n in names { pts.push(nodes[n]); }
        // a closed loop starts half way along its first tube, so every corner bends
        if closed {
            let m = vmul(vadd(pts[0], pts[1]), 0.5);
            pts.remove(pts.len() - 1);
            pts.remove(0);
            pts.insert(0, m);
            pts.push(nodes[names[0]]);
            pts.push(m);
        }
        let line = [pts[0]];
        for k in 1..pts.len() - 1 {
            let room = 0.45 * lib::lo(vlen(vsub(pts[k], pts[k - 1])), vlen(vsub(pts[k + 1], pts[k])));
            let b = bend_at(pts[k - 1], pts[k], pts[k + 1], bend, room);
            joins.push(b[b.len() / 2]);
            line += b;
        }
        line.push(pts[pts.len() - 1]);
        for k in 1..line.len() { total += vlen(vsub(line[k], line[k - 1])); }
        solids.push(tube("frame", steel, line, c.r));
    }
    // a branch that butts into a tube running through the node gets a fillet weld: a bead round the curve where the
    // two surfaces meet (a bare butt joint read as a tube stuck on, harness3d chair review 2026-12-18)
    // (a part of its own laid over the joint: joined into the frame, three round surfaces crossing near one curve
    // leave the boolean open or with needles for some tube sizes)
    let welds = [];
    let runs = #{};
    for c in chains {
        let p = c.path;
        for k in 1..p.len() - 1 {
            if p[k] in through { runs[p[k]] = #{ axis: vunit(vsub(nodes[p[k + 1]], nodes[p[k - 1]])), r: c.r }; }
        }
    }
    for c in chains {
        let p = c.path;
        if p.len() > 3 && p[0] == p[p.len() - 1] { continue; }
        for e in [[p[0], p[1]], [p[p.len() - 1], p[p.len() - 2]]] {
            if !(e[0] in runs) || lib::or(deg, e[0], 0) < 3 { continue; }
            welds.push(weld_bead(`frame_weld_${e[0]}_${e[1]}`, nodes[e[0]], runs[e[0]].axis, runs[e[0]].r, vunit(vsub(nodes[e[1]], nodes[e[0]])), c.r, steel));
        }
    }
    // welds where three or more meet, or where a chain ends at a node others also reach; caps on free ends
    for n in nodes.keys() {
        let d = lib::or(deg, n, 0);
        if d == 0 { continue; }
        let r = r0;
        for t in ts { if t.a == n || t.b == n { r = lib::hi(r, t.r); } }
        if d != 2 || !(n in through) { joins.push(nodes[n]); }
        if d >= 2 && !(n in through) { solids.push(ball("frame", steel, nodes[n], r)); }
        else if d == 1 && caps { solids.push(ball("frame", steel, nodes[n], r)); }
    }
    let m = model();
    m.add(join(solids).named("frame"));
    for w in welds { m.add(w); }
    for f in feet {
        let p = nodes[f];
        let fr = 1.7 * r0;
        m.add(lathe(`foot_${f}`, mat("M_Rubber", [0.02, 0.02, 0.02], 0.0, 0.8), [p[0], p[1], p[2] - r0 - 0.35 * fr], [0.0, 0.0, 1.0],
            [[0.0, 0.0], [0.92 * fr, 0.0], [fr, 0.12 * fr], [fr, 0.3 * fr], [0.6 * r0, 0.5 * fr + 0.6 * r0], [0.0, 0.5 * fr + 0.6 * r0]]));
    }
    for n in nodes.keys() {
        let p = nodes[n];
        m.site(`node_${n}`, [0.0, 0.0, 1.0], [p[0], p[1], p[2] + r0], [2.0 * r0, 2.0 * r0]);
    }
    m.report("tube_length_mm", total.round());
    m.report("joints", deg);
    m.report("joins", joins);
    m
}
