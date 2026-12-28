// A borehole pump of about 1930, put together from part generators: drip_tray, valve_chest, air_vessel, plunger_drive, dynamo (as its motor), foundation_block; this file adds the suction out of the floor with a draw-off cock, the neck, the belt and the delivery. Back at +y. Ports: in (the floor), out (top of the box), power (the motor).
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "an old borehole plunger pump with air vessel, belt-driven from a motor",
       fits: #{ kind: "machine", min: [700, 500, 1500], max: [1000, 800, 2000], clear: 700, styles: ["industrial", "old works"], ports: ["in", "out", "power", "fire"] },
       units: "mm",
       fields: #{ box: "[width, depth, height] (800, 610, 1800)", suction: "[x, y] where the suction comes out of the floor ([200, -45])", delivery: "[x, y] where the delivery ends at the top ([0, -245])", dn: "size of both, 50 to 100 (100)", fire: "[x, y, z, size] a second outlet with a flange, teed off the delivery, for a fire main (none)" },
       example: #{ box: [800, 610, 1800] } }
}
fn make(s) {
    n::fields(s, ["box", "suction", "delivery", "dn", "fire"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let bx = n::opt(s, "box", [800.0, 610.0, 1800.0]); let w = num(bx[0]); let d = num(bx[1]); let h = num(bx[2]);
    let su = n::opt(s, "suction", [200.0, -45.0]); let de = n::opt(s, "delivery", [0.0, -245.0]); let dn = n::opt(s, "dn", 100.0);
    let sx = num(su[0]); let sy = num(su[1]); let dx = num(de[0]); let dy = num(de[1]); let e = if sx >= 0.0 { 1.0 } else { -1.0 };   // the motor stands on the other side
    let ox = n::oxblood(); let st = n::steel(); let ir = n::iron(); let br = n::brass(); let bs = n::bright(); let f = c::flange(dn); let rd = f.od / 2.0;
    m.place("tray", gen("drip_tray", #{ size: [260.0, 380.0] }).moved([sx + e * 60.0, sy - 20.0, 0.0]));
    // suction: floor flange, pipe with one bolted joint, into the chest; a draw-off cock over the tray
    let zc0 = 520.0; let ch = 380.0;
    m.add(n::band("suction_floor_flange", ir, [sx, sy, 12.0], Z, 0.0, f.D / 2.0 + 10.0, 0.0, 22.0, 20));
    m.add(n::ring("suction_floor_bolt", bs, [sx, sy, 34.0], Z, f.K / 2.0, 6, f.af, 12.0));
    m.add(rod("suction_pipe", ir, [sx, sy, 20.0], [sx, sy, zc0 + 10.0], f.od / 2.0, 16));
    m.add(n::band("suction_joint", ir, [sx, sy, 290.0], Z, 0.0, f.D / 2.0, 0.0, 2.0 * f.C + 2.0, 20));
    m.add(n::ring("suction_joint_bolt", bs, [sx, sy, 290.0 + 2.0 * f.C + 2.0], Z, f.K / 2.0, 6, f.af, 12.0));
    m.add(n::ring("suction_joint_nut", bs, [sx, sy, 290.0], [0.0, 0.0, -1.0], f.K / 2.0, 6, f.af, 12.0));
    m.port("in", [sx, sy, 0.0], [0.0, 0.0, -1.0], #{ kind: "flange", size: dn });
    let cy = sy - f.od / 2.0;
    m.add(rod("cock_stub", br, [sx, cy + 4.0, 200.0], [sx, cy - 70.0, 200.0], 14.0, 10));
    m.add(tube("cock_spout", br, [[sx, cy - 60.0, 200.0], [sx, cy - 95.0, 200.0], [sx, cy - 95.0, 150.0]], 11.0, 10));
    m.add(n::crate("cock_key", br, [sx, cy - 40.0, 232.0], 70.0, 12.0, 10.0));
    m.add(rod("cock_plug", br, [sx, cy - 40.0, 196.0], [sx, cy - 40.0, 230.0], 9.0, 6));
    m.place("chest", gen("valve_chest", #{ size: [210.0, 190.0, ch] }).moved([sx, sy, zc0]));
    let za = zc0 + ch;
    m.place("air_vessel", gen("air_vessel", #{ radius: 80.0, height: n::lo(h - za - 120.0, 900.0) }).moved([sx, sy, za]));
    // the drive on its own plinth and base beside the chest
    let px = sx - e * 250.0; let py = n::lo(sy + 150.0, d / 2.0 - 190.0); let z0 = 200.0; let rp = 90.0; let hp = 500.0; let rpu = 165.0;
    m.place("plinth", gen("foundation_block", #{ size: [520.0, 380.0, 140.0], bevel: 10.0 }).moved([px - e * 90.0, py + 10.0, 0.0]));
    m.add(n::cast("base", ox, [px - e * 90.0, py + 10.0, 170.0], 470.0, 330.0, 60.0, 10.0));
    m.add(n::corners("base_bolt", bs, [px - e * 90.0, py + 10.0, 200.0], X, Y, Z, 420.0, 280.0, 30.0, 14.0));
    m.place("drive", gen("plunger_drive", #{ radius: rp, height: hp, frame: 330.0, pulley: rpu, pulley_side: 1.0 }).moved([px, py, z0]));
    m.add(tube("neck", st, [[px, py, zc0 + 120.0], [sx, py, zc0 + 120.0], [sx, sy + 60.0, zc0 + 120.0]], 55.0, 12));
    let yb = py + rp + 35.0; let zk = z0 + hp + 330.0; let xm = px - e * 210.0; let zm = z0 + 150.0; let rs = 55.0; let ml = 256.0;
    m.place("motor", gen("dynamo", #{ sides: 16, radius: 120.0, length: ml, axis: 150.0, terminal: "top", gland: "up", shaft: 120.0 }).turned([0.0, 0.0, 0.0], Z, -90.0).moved([xm, yb - 70.0 - ml / 2.0, zm]));
    m.add(n::drum("motor_pulley", st, [xm, yb - 24.0, zm], Y, rs, 0.0, 48.0, 14));
    m.add(n::belt("belt", [px, zk], rpu, [xm, zm], rs, yb, 8.0));
    m.port("power", [xm, yb - 70.0 - ml / 2.0 - 0.3 * ml + 0.0, zm + 120.0 - 5.9 + 53.9 + 15.7], Z, #{ kind: "cable", size: 14.0 });
    // delivery: out of the chest's side, round to its place, up to the top with a flange
    let po = [dx, dy, h];
    m.add(tube("delivery", ir, [[sx - e * 100.0, sy - 40.0, zc0 + 290.0], [dx, sy - 40.0, zc0 + 290.0], [dx, dy, zc0 + 290.0], [dx, dy, zc0 + 420.0], [dx, dy, h - n::flange_len(rd) + 4.0]], rd, 14));
    m.add(n::flange("delivery_flange", ir, po, Z, rd, 8)); m.port("out", po, Z, #{ kind: "flange", size: dn });
    if s.contains("fire") { let q = s.fire; let fx = num(q[0]); let fy = num(q[1]); let fz = num(q[2]); let rf = num(q[3]) / 2.0; let zt = n::lo(fz - 3.2 * rf - 160.0, zc0 + 620.0); let fl = n::flange_len(rf);
        m.add(tube("fire_branch", ir, [[dx, dy, zt], [fx, fy, zt], [fx, fy, fz - fl - 1.6 * rf]], rd, 10));
        m.add(n::band("fire_tee", ir, [dx, dy, zt - rd - 14.0], Z, 0.0, rd + 9.0, 0.0, 2.0 * rd + 28.0, 10));
        m.add(lathe("fire_increaser", ir, [fx, fy, fz - fl - 1.6 * rf - 2.0], Z, [[0.0, 0.0], [rd + 6.0, 0.0], [rd + 6.0, 14.0], [rf, 1.3 * rf], [rf, 1.6 * rf + fl], [0.0, 1.6 * rf + fl]], 12));
        m.add(n::flange("fire_flange", ir, [fx, fy, fz], Z, rf, 8)); m.port("fire", [fx, fy, fz], Z, #{ kind: "flange", size: 2.0 * rf }); }
    m.add(c::bar("nameplate", br, [px - e * 90.0, py + 10.0 - 166.0, 170.0], X, F, 150.0, 36.0, 4.0));
    m
}
