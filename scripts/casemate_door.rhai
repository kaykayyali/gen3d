// A casemate door: a riveted steel plate leaf with edge bands and cross bands, hung on strap hinges in front of an angle
// frame, held shut by latch dogs that turn onto wedges on the frame; a lock box, a pull handle, a small bolted hatch.
// Inside x +-width/2, z 0..height; the wall's room side is at y = -thickness/2 and the leaf opens to -y. The frame's face
// laps 40 onto the wall round the opening and stands 12 proud of it; its lining runs through the wall.
import "_works" as n;
fn help() {
    #{ role: "archetype", makes: "a riveted steel casemate door in its frame for a wall opening, with latch dogs, strap hinges and a lock box",
       fits: #{ kind: "door", min: [700, 100, 1900], max: [1300, 1000, 2400], clear: 1300, trim: 45, styles: ["industrial", "old works"], ports: [], swings: true },
       moves: "the leaf turns on its hinges",
       units: "mm",
       fields: #{ box: "[width of the opening, wall thickness, height of the opening] (needed)", open: "degrees, 0 shut to 105 (0)", hand: "left or right: the side of the hinges seen from the room (left)",
                  paint: "of the leaf (oxblood)", frame: "paint of the frame (steel)", seed: "not used: one door is like the next" },
       places: #{ leaf: "site leaf_front on the leaf, a clear patch for a sign; give positions as if shut, it swings with the leaf" },
       example: #{ box: [900, 200, 2050], open: 25 } }
}
fn make(s) {
    n::fields(s, ["box", "open", "hand", "paint", "frame"]);
    if !s.contains("box") { throw "box is [width of the opening, wall thickness, height of the opening] in mm"; }
    let b = s.box.map(|x| num(x)); let w = b[0]; let t = b[1]; let h = b[2]; let deg = n::opt(s, "open", 0.0);
    if w < 700.0 || w > 1300.0 || h < 1900.0 || h > 2400.0 || t < 100.0 { throw `a casemate door is for an opening 700 to 1300 wide and 1900 to 2400 high in a wall of 100 or more, not ${b}`; }
    if deg < 0.0 || deg > 105.0 { throw `open is 0 to 105 degrees, not ${deg}`; }
    let hs = if n::opt(s, "hand", "left") == "right" { 1.0 } else { -1.0 };     // the hinges' side
    let pl = n::paint(n::opt(s, "paint", "oxblood")); let fr = n::paint(n::opt(s, "frame", "steel")); let bs = n::bright(); let br = n::brass(); let ir = n::iron();
    let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0]; let m = model(); let fixed = []; let mv = [];
    let yw = -t / 2.0; let yf = yw - 12.0;                                    // the wall's face, the frame's face
    // ---- the frame: an angle round the opening, its lining through the wall, a low sill
    for g in [-1.0, 1.0] { fixed.push(n::crate(`frame_jamb${g}`, fr, [g * (w / 2.0 + 20.0), (yf + t / 2.0) / 2.0, (h + 40.0) / 2.0], 40.0, t / 2.0 - yf, h + 40.0)); }
    fixed.push(n::crate("frame_head", fr, [0.0, (yf + t / 2.0) / 2.0, h + 20.0], w, t / 2.0 - yf, 40.0));
    fixed.push(n::crate("frame_sill", fr, [0.0, (yf + t / 2.0) / 2.0, 9.0], w, t / 2.0 - yf, 18.0));
    // ---- the leaf: a plate that laps 26 onto the frame, 12 thick, 4 clear of it
    let lw = w + 52.0; let lh = h + 26.0 - 22.0; let zl = 22.0 + lh / 2.0; let yb = yf - 4.0; let yp = yb - 6.0; let yo = yb - 12.0;   // back, middle, front of the plate
    mv.push(n::crate("leaf", pl, [0.0, yp, zl], lw, 12.0, lh));
    let bw = 70.0; let yo2 = yo - 4.0;                                       // bands 8 thick, sunk 1 into the plate
    for g in [-1.0, 1.0] { mv.push(n::crate(`edge_band${g}`, pl, [g * (lw / 2.0 - bw / 2.0), yo - 3.5, zl], bw - 4.0, 9.0, lh - 4.0)); }   // 2 inside the plate's edge all round
    for g in [-1.0, 1.0] { mv.push(n::crate(`end_band${g}`, pl, [0.0, yo - 3.5, zl + g * (lh / 2.0 - bw / 2.0)], lw - 2.0 * bw + 4.0, 9.0, bw - 4.0)); }
    let zc = [22.0 + 0.36 * lh, 22.0 + 0.66 * lh];
    let k = 0; for z in zc { k += 1; mv.push(n::crate(`cross_band${k}`, pl, [0.0, yo - 3.5, z], lw - 2.0 * bw + 4.0, 9.0, 110.0)); }
    // rivets: round heads along every band
    let rv = |nm, x, z| rod(nm, pl, [x, yo - 7.0, z], [x, yo - 14.0, z], 11.0, 10);
    let nz = (lh / 125.0).round().to_int(); let nx = ((lw - 2.0 * bw) / 125.0).round().to_int();
    for g in [-1.0, 1.0] { for i in 0..nz { mv.push(rv.call(`rivet_e${g}_${i}`, g * (lw / 2.0 - bw / 2.0), 22.0 + lh * (i.to_float() + 0.5) / nz.to_float())); } }
    for i in 0..nx { let x = (lw - 2.0 * bw) * ((i.to_float() + 0.5) / nx.to_float() - 0.5);
        for g in [-1.0, 1.0] { mv.push(rv.call(`rivet_t${g}_${i}`, x, zl + g * (lh / 2.0 - bw / 2.0))); }
        let k = 0; for z in zc { k += 1; for e in [-1.0, 1.0] { mv.push(rv.call(`rivet_c${k}_${e}_${i}`, x, z + e * 32.0)); } } }
    // ---- hinges: a strap on the leaf, a knuckle on its edge, a bracket on the frame
    let xh = hs * (lw / 2.0 + 26.0); let yh = yo - 6.0; let o = [xh, yh, 0.0];
    let k = 0; for z in [22.0 + 0.14 * lh, 22.0 + 0.5 * lh, 22.0 + 0.86 * lh] { k += 1;
        mv.push(n::crate(`hinge${k}_strap`, ir, [hs * (lw / 2.0 - 150.0), yo - 15.0, z], 340.0, 14.0, 62.0));
        for e in [0.2, 0.55, 0.9] { mv.push(n::hex(`hinge${k}_bolt${e}`, bs, [hs * (lw / 2.0 - 320.0 * e), yo - 22.0, z], F, 26.0, 10.0)); }
        mv.push(rod(`hinge${k}_eye`, ir, [xh, yh, z - 32.0], [xh, yh, z + 33.0], 20.0, 12));
        mv.push(rod(`hinge${k}_pin`, bs, [xh, yh, z + 30.0], [xh, yh, z + 44.0], 9.0, 10));
        fixed.push(rod(`hinge${k}_cup`, ir, [xh, yh, z - 76.0], [xh, yh, z - 33.0], 20.0, 12));
        fixed.push(n::crate(`hinge${k}_bracket`, ir, [xh + hs * 6.0, (yh + yf) / 2.0 + 8.0, z - 55.0], 30.0, yf - yh - 16.0, 40.0)); }
    // ---- latch dogs on the other three sides: a wedge on the frame, a boss and a lever on the leaf
    let dog = |nm, p, u| {                                                    // p: on the leaf's edge, u: outward
        let q = [p[0] - u[0] * 44.0, yo - 4.0, p[2] - u[2] * 44.0];
        [rod(`${nm}_boss`, ir, [q[0], yo - 6.0, q[2]], [q[0], yo - 34.0, q[2]], 24.0, 10),
         n::hex(`${nm}_nut`, bs, [q[0], yo - 33.0, q[2]], F, 30.0, 12.0),
         n::sq(`${nm}_lever`, ir, [q[0] - u[0] * 20.0, yo - 22.0, q[2] - u[2] * 20.0], [q[0] + u[0] * 66.0, yo - 22.0, q[2] + u[2] * 66.0], 22.0),
         n::sq(`${nm}_handle`, ir, [q[0] - u[0] * 16.0, yo - 22.0, q[2] - u[2] * 16.0], [q[0] - u[0] * 16.0 + u[2] * 120.0 + u[0] * 0.0, yo - 30.0, q[2] - u[2] * 16.0 - u[0].abs() * 120.0], 18.0)] };
    let wedge = |nm, p, u| n::crate(nm, ir, [p[0] + u[0] * 8.0, (yf + yo - 9.0) / 2.0, p[2] + u[2] * 8.0], if u[0] != 0.0 { 14.0 } else { 60.0 }, yf - (yo - 9.0), if u[0] != 0.0 { 60.0 } else { 14.0 });
    let dogs = [];
    for z in [22.0 + 0.2 * lh, 22.0 + 0.8 * lh] { dogs.push([[-hs * lw / 2.0, 0.0, z], [-hs, 0.0, 0.0]]); }
    dogs.push([[-hs * 0.2 * lw, 0.0, 22.0 + lh], [0.0, 0.0, 1.0]]);
    let k = 0; for dg in dogs { k += 1; mv.append(dog.call(`dog${k}`, dg[0], dg[1])); fixed.push(wedge.call(`dog${k}_wedge`, dg[0], dg[1])); }
    // ---- lock box with its keyhole plate, pull handle, a bolted hatch at eye height
    let xl = -hs * (lw / 2.0 - bw - 75.0); let zk = 22.0 + 0.5 * lh;
    mv.push(n::cast("lock_box", ir, [xl, yo - 26.0, zk], 130.0, 44.0, 170.0, 6.0));
    mv.push(n::crate("lock_plate", br, [xl, yo - 49.5, zk - 20.0], 46.0, 3.0, 84.0)); mv.push(rod("lock_keyhole", n::slate(), [xl, yo - 50.0, zk - 20.0], [xl, yo - 52.5, zk - 20.0], 7.0, 10));
    mv.push(tube("pull", bs, [[xl, yo - 4.0, zk + 150.0], [xl, yo - 60.0, zk + 150.0], [xl, yo - 60.0, zk + 320.0], [xl, yo - 4.0, zk + 320.0]], 9.0, 10));
    let zh = n::lo(1560.0, 22.0 + 0.76 * lh);
    mv.push(n::crate("hatch", pl, [0.0, yo - 5.0, zh], 200.0, 10.0, 150.0)); mv.append(n::corners("hatch_bolt", bs, [0.0, yo - 9.0, zh], [1.0, 0.0, 0.0], Z, F, 170.0, 120.0, 20.0, 8.0));
    mv.push(tube("hatch_knob", bs, [[-30.0, yo - 8.0, zh], [-30.0, yo - 34.0, zh], [30.0, yo - 34.0, zh], [30.0, yo - 8.0, zh]], 6.0, 10));
    // ---- the leaf as it stands
    let ang = hs * deg; let turned = [];
    for p in mv { turned.push(p.turned(o, Z, ang)); }
    m.add(fixed); m.add(turned);
    m.turns(turned, o, Z, -ang, hs * 105.0 - ang);
    let zs = (zc[1] + 55.0 + zh - 75.0) / 2.0;
    m.site("leaf_front", F, [0.0, yo - 0.5, 22.0 + 0.51 * lh - 20.0], [0.3 * lw, 0.1 * lh]);
    m.swing("leaf", o, Z, ang);
    m.report("hinge_axis", #{ point: o, direction: Z, opened_by: deg });
    m
}
