// PROTOTYPE dressing: a linear batten lamp, on the ceiling or hung on two rods or chains. The box's top is the ceiling.
import "_dress" as d;
fn help() {
    #{ makes: "PROTOTYPE: a linear LED or fluorescent batten lamp",
       fits: #{ kind: "lamp", min: [620, 180, 100], max: [2200, 500, 1500], clear: 0, styles: ["industrial"], ports: [] },
       fields: #{ box: "[width, depth, height]", style: "industrial", seed: "another number, another lamp" },
       example: #{ box: [1300, 300, 450], seed: 2 } }
}
fn make(s) {
    let w = num(s.box[0]); let h = num(s.box[2]);
    let seed = if s.contains("seed") && s.seed != () { num(s.seed) } else { 1.0 };
    let fit = [600.0, 1200.0, 1200.0, 1500.0].filter(|l| l <= w - 10.0);
    if fit.len() > 1 && fit.contains(1200.0) { fit = fit.filter(|l| l >= 1200.0); }
    if fit.len() == 0 { throw "a batten needs 610 mm of width"; }
    let l = d::pick(seed, 1, fit);
    let kind = d::which(seed, 2, 3);                          // 0 sealed LED diffuser, 1 two bare tubes in a reflector, 2 sealed with a wire guard
    let warm = dice(seed, 3) < 0.3;
    let lit = if warm { glow("M_Batten_Light_Warm", [1.0, 0.82, 0.56], 4.0) } else { glow("M_Batten_Light_Cool", [0.86, 0.93, 1.0], 4.0) };
    let pi = d::which(seed, 4, 2);
    let body = mat(`M_Batten_Body_${pi}`, [[0.5, 0.52, 0.53], [0.72, 0.72, 0.7]][pi], 0.1, 0.45, "powder_coat");
    let drop = h - 90.0;                                      // what is left under the ceiling for hanging
    let hang = drop >= 75.0 && dice(seed, 5) < 0.75;
    let len = d::pick(seed, 6, [200.0, 350.0, 500.0]); if len > drop - 10.0 { len = drop - 10.0; }
    let top = if hang { h - len } else { h };                 // top of the lamp
    let z = top - 90.0;
    let xl = -l / 2.0; let xr = l / 2.0;
    let m = model();
    if kind == 1 {
        m.add(d::prism_x("spine", body, [[-30.0, top - 8.0], [30.0, top - 8.0], [30.0, top], [-30.0, top]], xl + 6.0, xr - 6.0));
        for sy in [-1.0, 1.0] { m.add(d::prism_x(`reflector${sy}`, body, [[sy * 24.0, top - 3.0], [sy * 24.0, top - 14.0], [sy * 74.0, top - 58.0], [sy * 75.0, top - 50.0]], xl + 6.0, xr - 6.0)); }
        for sy in [-1.0, 1.0] { m.add(rod(`tube${sy}`, lit, [xl + 34.0, sy * 31.0, z + 34.0], [xr - 34.0, sy * 31.0, z + 34.0], 13.0)); }
        for x in [xl, xr - 36.0] {
            m.add(d::bx(`cap${x}`, body, [x, -75.0, z + 22.0], [x + 36.0, 75.0, top], 9.0));
            for sy in [-1.0, 1.0] { m.add(rod(`socket${x}_${sy}`, d::white(), [x + 8.0, sy * 31.0, z + 34.0], [x + 44.0, sy * 31.0, z + 34.0], 17.0)); }
        }
    } else {
        m.add(d::bx("housing", body, [xl + 24.0, -68.0, top - 42.0], [xr - 24.0, 68.0, top], 10.0));
        m.add(d::bx("gasket", d::black(), [xl + 30.0, -70.0, top - 48.0], [xr - 30.0, 70.0, top - 40.0], 2.0));
        let sec = [[-69.0, top - 46.0], [-60.0, z + 18.0], [-42.0, z + 4.0], [-18.0, z], [18.0, z], [42.0, z + 4.0], [60.0, z + 18.0], [69.0, top - 46.0]];
        m.add(d::prism_x("diffuser", lit, sec, xl + 34.0, xr - 34.0));
        for x in [xl, xr - 40.0] { m.add(d::bx(`cap${x}`, body, [x, -75.0, z + 1.0], [x + 40.0, 75.0, top], 14.0)); }
        let nc = if l > 900.0 { 3 } else { 1 };
        for i in 0..nc {
            let x = xl + l * (i + 1) / (nc + 1);
            for sy in [-1.0, 1.0] { m.add(d::bx(`clip${i}_${sy}`, d::chrome(), [x - 11.0, sy * 72.0 - 3.0, top - 62.0], [x + 11.0, sy * 72.0 + 3.0, top - 30.0], 1.5)); }
        }
        if kind == 2 {
            let guard = d::black();
            let zg = z - 6.0;
            for y in [-44.0, 0.0, 44.0] { m.add(rod(`wire${y}`, guard, [xl + 30.0, y, zg + 2.0 + 0.004 * y * y], [xr - 30.0, y, zg + 2.0 + 0.004 * y * y], 3.0)); }
            let nr = (l / 320.0).to_int();
            for i in 0..(nr + 1) { let x = xl + 44.0 + i * (l - 88.0) / nr;
                m.add(tube(`hoop${i}`, guard, [[x, -73.0, top - 34.0], [x, -66.0, z + 14.0], [x, -44.0, zg + 9.0], [x, 0.0, zg + 1.0], [x, 44.0, zg + 9.0], [x, 66.0, z + 14.0], [x, 73.0, top - 34.0]], 3.0)); }
        }
    }
    if hang {
        let chain = dice(seed, 7) < 0.4;
        for x in [xl + 0.14 * l, xr - 0.14 * l] {
            m.add(rod(`canopy${x}`, body, [x, 0.0, h - 14.0], [x, 0.0, h], 30.0));
            m.add(rod(`boss${x}`, d::zinc(), [x, 0.0, top - 2.0], [x, 0.0, top + 12.0], 11.0));
            if chain {
                let n = ((len - 12.0) / 55.0).ceiling().to_int(); let st = (len - 12.0) / n;
                for k in 0..n {
                    let zc = top + 10.0 + st * (k + 0.5); let a = st / 2.0 + 4.0; let ring = [];
                    for j in 0..8 { let t = 2.0 * PI() * j / 8.0; let u = 8.0 * t.cos(); ring.push(if k % 2 == 0 { [x + u, 0.0, zc + a * t.sin()] } else { [x, u, zc + a * t.sin()] }); }
                    if zc + a + 3.0 <= h { m.add(loop_tube(`link${x}_${k}`, d::zinc(), ring, 2.6)); } else { m.add(rod(`link_end${x}`, d::zinc(), [x, 0.0, zc - a], [x, 0.0, h - 8.0], 3.0)); }
                }
            } else {
                m.add(rod(`hanger${x}`, d::zinc(), [x, 0.0, top + 8.0], [x, 0.0, h - 10.0], 7.0));
            }
        }
        // the feed hangs in a loose bow from the lamp's back to the ceiling, longer than the gap it crosses
        let a = [xr - 40.0, 0.0, top + 2.0]; let b = [xr - 0.14 * l + 24.0, 0.0, h - 4.0]; let path = [[a[0], 0.0, top - 8.0]];
        let gap = b[2] - a[2]; let bow = if gap < 260.0 { 0.16 * gap } else { 42.0 };
        for i in 0..11 { let t = i / 10.0; let s = 4.0 * t * (1.0 - t);
            path.push([a[0] + (b[0] - a[0]) * t * t * (3.0 - 2.0 * t) + 0.12 * gap * s, bow * (2.0 * PI() * t * 0.5).sin(), a[2] + gap * t - 0.2 * gap * s]); }
        m.add(tube("feed", d::black(), path, 4.0));
    }
    m
}
