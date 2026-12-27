// Vehicle wheel assembly: mud-terrain staggered tread tire, deep-dish open-spoke steel rim, hub cap, and optional inboard disc brake rotor.
// Axle along X, resting flat on Z = 0 centered at (0, 0), outboard +X, inboard hub mounting face at -hub_off.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a vehicle wheel with staggered-tread rubber tire, deep-dish open-spoke steel rim, hub cap, and optional inboard ventilated disc brake rotor",
       fits: #{ kind: "wheel", min: [140, 420, 420], max: [460, 1280, 1280], styles: ["industrial", "old works"], ports: ["hub"] },
       units: "mm",
       fields: #{
           style: "offroad, street, heavy_truck, or trailer (offroad)",
           diameter: "outer tire diameter in mm, 420 to 1250 (740)",
           width: "tire section width in mm, 140 to 420 (245)",
           lugs: "lug nut count, 4 to 10 (6)",
           brake_rotor: "true to add inboard ventilated disc brake rotor and caliper (true)",
           paint: "optional rim paint override",
           trim: "optional hub/caliper paint override"
       },
       places: #{ ground: "tire contact patch site at Z = 0" },
       example: #{ style: "offroad", diameter: 740, width: 245, lugs: 6, brake_rotor: true } }
}

// Tapered mud-terrain lug block oriented radially along +Z at local center (cx, 0, cz).
fn tread_lug(nm, m, cx, cz, bw, bt, bh, tap) {
    let hx = bw * 0.5;
    let hy = bt * 0.5;
    let b_r = [[-hx, -hy], [hx, -hy], [hx, hy], [-hx, hy]];
    let t_r = [[-hx * tap, -hy * tap], [hx * tap, -hy * tap], [hx * tap, hy * tap], [-hx * tap, hy * tap]];
    loft(nm, m, [[b_r, -bh * 0.5], [t_r, bh * 0.5]]).moved([cx, 0.0, cz])
}

// Concave stamped steel spoke bridging radially from the recessed hub plate to the outer rim barrel.
fn rim_spoke(nm, m, r_in, r_out, x_in, x_out, w_in, w_out, thick, r_axle, ang_deg, dl) {
    let ti = thick * 0.5;
    let to = thick * 0.44;
    let wi = w_in * 0.5;
    let wo = w_out * 0.5;
    let ri_pts = [[x_in - ti, -wi], [x_in + ti, -wi], [x_in + ti, wi], [x_in - ti, wi]];
    let ro_pts = [[x_out - to, -wo], [x_out + to, -wo], [x_out + to, wo], [x_out - to, wo]];
    let part = if dl >= 1 {
        let xm = x_in + (x_out - x_in) * 0.62;
        let wm = (wi + wo) * 0.52;
        let tm = (ti + to) * 0.52;
        let rm_pts = [[xm - tm, -wm], [xm + tm, -wm], [xm + tm, wm], [xm - tm, wm]];
        loft(nm, m, [[ri_pts, r_in], [rm_pts, (r_in + r_out) * 0.5], [ro_pts, r_out]])
    } else {
        loft(nm, m, [[ri_pts, r_in], [ro_pts, r_out]])
    };
    part.moved([0.0, 0.0, r_axle]).turned([0.0, 0.0, r_axle], [1.0, 0.0, 0.0], ang_deg)
}

fn make(s) {
    n::fields(s, ["style", "diameter", "width", "lugs", "brake_rotor", "paint", "trim"]);
    let st = n::opt(s, "style", "offroad");
    let diam = n::opt(s, "diameter", 740.0);
    let w = n::opt(s, "width", 245.0);
    let n_lugs = n::opt(s, "lugs", 6.0).round().to_int();
    let has_rotor = if s.contains("brake_rotor") && s.brake_rotor != () { s.brake_rotor } else { true };
    if st != "offroad" && st != "street" && st != "heavy_truck" && st != "trailer" {
        throw `style must be offroad, street, heavy_truck, or trailer; not ${st}`;
    }
    if diam < 420.0 || diam > 1250.0 { throw `diameter must be 420..1250 mm, not ${diam}`; }
    if w < 140.0 || w > 420.0 { throw `width must be 140..420 mm, not ${w}`; }
    if n_lugs < 4 || n_lugs > 10 { throw `lugs must be 4..10, not ${n_lugs}`; }

    let dl = detail_level();
    let r = diam * 0.5;
    let hw = w * 0.5;
    let rim_r = if st == "heavy_truck" { r * 0.56 } else if st == "offroad" { r * 0.54 } else { r * 0.62 };
    let sides = if dl >= 2 { 32 } else if dl == 1 { 24 } else { 14 };
    let lug_h = if st == "offroad" { n::lo(24.0, r * 0.068) } else if st == "heavy_truck" { n::lo(16.0, r * 0.048) } else { 8.0 };
    let lug_proud = lug_h * 0.65;
    let carcass_r = r - lug_proud;
    let m_tire = n::rubber();
    let m_rim = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Rim_Steel", [0.20, 0.21, 0.23], 0.85, 0.36, "steel") };
    let m_hub = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { n::iron() };
    let m = model();

    // ---- 1. Turned tire carcass with rounded sidewall bulge and flat shoulder crown (axis +X centered at [0, 0, r])
    let t_prof = [
        [rim_r * 0.96, -hw * 0.80],
        [rim_r * 1.06, -hw * 0.92],
        [rim_r * 1.18, -hw * 0.99],
        [carcass_r * 0.85, -hw],
        [carcass_r * 0.95, -hw * 0.95],
        [carcass_r * 0.99, -hw * 0.86],
        [carcass_r, -hw * 0.70],
        [carcass_r, hw * 0.70],
        [carcass_r * 0.99, hw * 0.86],
        [carcass_r * 0.95, hw * 0.95],
        [carcass_r * 0.85, hw],
        [rim_r * 1.18, hw * 0.99],
        [rim_r * 1.06, hw * 0.92],
        [rim_r * 0.96, hw * 0.80]
    ];
    m.add(lathe("tire_carcass", m_tire, [0.0, 0.0, r], [1.0, 0.0, 0.0], t_prof, sides));

    // ---- 2. Staggered chevron mud-terrain tread blocks (<= 24 blocks so total m_tire <= 25 for fast CSG merge)
    if st == "offroad" {
        if dl >= 1 {
            let n_pairs = if dl >= 2 { 12 } else { 8 };
            let pitch = 2.0 * PI() * carcass_r / n_pairs.to_float();
            let block_t = n::lo(pitch * 0.50, w * 0.44);
            let bw = w * 0.39;
            let sag = (block_t * 0.5) * (block_t * 0.5) / (2.0 * carcass_r);
            let sh_drop = carcass_r * 0.025;
            let embed = n::hi(10.0, sag + sh_drop + 4.0);
            let bh = lug_proud + embed;
            let cz = r + carcass_r + lug_proud - bh * 0.5;
            let yaw = 18.0;
            for i in 0..n_pairs {
                let a_l = 360.0 * (i.to_float() + 0.5) / n_pairs.to_float();
                let a_r = 360.0 * i.to_float() / n_pairs.to_float();
                let bl = tread_lug(`lug_l_${i}`, m_tire, -w * 0.21, cz, bw, block_t, bh, 0.82)
                    .turned([-w * 0.21, 0.0, cz], [0.0, 0.0, 1.0], yaw)
                    .turned([0.0, 0.0, r], [1.0, 0.0, 0.0], a_l);
                let br = tread_lug(`lug_r_${i}`, m_tire, w * 0.21, cz, bw, block_t, bh, 0.82)
                    .turned([w * 0.21, 0.0, cz], [0.0, 0.0, 1.0], -yaw)
                    .turned([0.0, 0.0, r], [1.0, 0.0, 0.0], a_r);
                m.add(bl);
                m.add(br);
            }
        } else {
            // Draft LOD: 10 full-width alternating angled mud lugs
            let n_l = 10;
            let pitch = 2.0 * PI() * carcass_r / n_l.to_float();
            let block_t = n::lo(pitch * 0.52, w * 0.42);
            let bw = w * 0.82;
            let sag = (block_t * 0.5) * (block_t * 0.5) / (2.0 * carcass_r);
            let embed = n::hi(9.0, sag + 6.0);
            let bh = lug_proud + embed;
            let cz = r + carcass_r + lug_proud - bh * 0.5;
            for i in 0..n_l {
                let ang = 360.0 * i.to_float() / n_l.to_float();
                let yaw = if i % 2 == 0 { 12.0 } else { -12.0 };
                let b = tread_lug(`lug_${i}`, m_tire, 0.0, cz, bw, block_t, bh, 0.84)
                    .turned([0.0, 0.0, cz], [0.0, 0.0, 1.0], yaw)
                    .turned([0.0, 0.0, r], [1.0, 0.0, 0.0], ang);
                m.add(b);
            }
        }
    } else if st == "heavy_truck" {
        if dl >= 2 {
            let n_pairs = 10;
            let pitch = 2.0 * PI() * carcass_r / n_pairs.to_float();
            let block_t = n::lo(pitch * 0.54, w * 0.42);
            let bw = w * 0.37;
            let sag = (block_t * 0.5) * (block_t * 0.5) / (2.0 * carcass_r);
            let embed = n::hi(9.0, sag + carcass_r * 0.02 + 4.0);
            let bh = lug_proud + embed;
            let cz = r + carcass_r + lug_proud - bh * 0.5;
            for i in 0..n_pairs {
                let a_l = 360.0 * (i.to_float() + 0.5) / n_pairs.to_float();
                let a_r = 360.0 * i.to_float() / n_pairs.to_float();
                m.add(tread_lug(`lug_l_${i}`, m_tire, -w * 0.21, cz, bw, block_t, bh, 0.86)
                    .turned([-w * 0.21, 0.0, cz], [0.0, 0.0, 1.0], 11.0)
                    .turned([0.0, 0.0, r], [1.0, 0.0, 0.0], a_l));
                m.add(tread_lug(`lug_r_${i}`, m_tire, w * 0.21, cz, bw, block_t, bh, 0.86)
                    .turned([w * 0.21, 0.0, cz], [0.0, 0.0, 1.0], -11.0)
                    .turned([0.0, 0.0, r], [1.0, 0.0, 0.0], a_r));
            }
        } else {
            let n_l = if dl >= 1 { 12 } else { 10 };
            let pitch = 2.0 * PI() * carcass_r / n_l.to_float();
            let block_t = n::lo(pitch * 0.48, w * 0.40);
            let sag = (block_t * 0.5) * (block_t * 0.5) / (2.0 * carcass_r);
            let embed = n::hi(8.0, sag + 5.0);
            let bh = lug_proud + embed;
            let cz = r + carcass_r + lug_proud - bh * 0.5;
            for i in 0..n_l {
                let ang = 360.0 * i.to_float() / n_l.to_float();
                m.add(tread_lug(`lug_${i}`, m_tire, 0.0, cz, w * 0.78, block_t, bh, 0.86)
                    .turned([0.0, 0.0, r], [1.0, 0.0, 0.0], ang));
            }
        }
    } else if dl >= 2 {
        // Street / trailer hero detail: subtle staggered low-profile tread blocks
        let n_pairs = 8;
        let pitch = 2.0 * PI() * carcass_r / n_pairs.to_float();
        let block_t = n::lo(pitch * 0.62, w * 0.46);
        let sag = (block_t * 0.5) * (block_t * 0.5) / (2.0 * carcass_r);
        let embed = n::hi(8.0, sag + 4.0);
        let bh = lug_proud + embed;
        let cz = r + carcass_r + lug_proud - bh * 0.5;
        for i in 0..n_pairs {
            let a_l = 360.0 * (i.to_float() + 0.5) / n_pairs.to_float();
            let a_r = 360.0 * i.to_float() / n_pairs.to_float();
            m.add(tread_lug(`rib_l_${i}`, m_tire, -w * 0.20, cz, w * 0.34, block_t, bh, 0.90)
                .turned([-w * 0.20, 0.0, cz], [0.0, 0.0, 1.0], 8.0)
                .turned([0.0, 0.0, r], [1.0, 0.0, 0.0], a_l));
            m.add(tread_lug(`rib_r_${i}`, m_tire, w * 0.20, cz, w * 0.34, block_t, bh, 0.90)
                .turned([w * 0.20, 0.0, cz], [0.0, 0.0, 1.0], -8.0)
                .turned([0.0, 0.0, r], [1.0, 0.0, 0.0], a_r));
        }
    } else {
        // Street / trailer draft & game: crisp circumferential tread ribs
        for gx in [-w * 0.24, 0.0, w * 0.24] {
            m.add(n::band(`rib_${gx.round().to_int()}`, m_tire, [gx - w * 0.08, 0.0, r], [1.0, 0.0, 0.0], carcass_r - 3.0, r, 0.0, w * 0.16, sides));
        }
    }

    // ---- 3. Deep-dish hollow rim barrel + recessed center hub plate + REAL OPEN radial spokes
    let r_barrel = [
        [rim_r * 0.84, -hw * 0.78],
        [rim_r * 0.99, -hw * 0.80],
        [rim_r * 1.04, -hw * 0.76],
        [rim_r * 1.04, -hw * 0.64],
        [rim_r * 0.90, -hw * 0.64],
        [rim_r * 0.88, hw * 0.44],
        [rim_r * 0.92, hw * 0.54],
        [rim_r * 1.04, hw * 0.64],
        [rim_r * 1.04, hw * 0.78],
        [rim_r * 0.98, hw * 0.82],
        [rim_r * 0.82, hw * 0.72],
        [rim_r * 0.80, hw * 0.22],
        [rim_r * 0.82, -hw * 0.64]
    ];
    m.add(lathe("wheel_barrel", m_rim, [0.0, 0.0, r], [1.0, 0.0, 0.0], r_barrel, sides));

    // Recessed inner hub plate (open air windows surround this out to 0.82 * rim_r)
    let hub_prof = [
        [0.0, hw * 0.14],
        [rim_r * 0.53, hw * 0.14],
        [rim_r * 0.56, hw * 0.26],
        [rim_r * 0.52, hw * 0.34],
        [rim_r * 0.30, hw * 0.36],
        [0.0, hw * 0.36]
    ];
    m.add(lathe("wheel_hub_plate", m_rim, [0.0, 0.0, r], [1.0, 0.0, 0.0], hub_prof, sides));

    // Radial spokes leaving wide open cooling windows so the inboard brake rotor & caliper are clearly visible
    let n_spokes = if st == "heavy_truck" { 8 } else if n_lugs <= 5 { 5 } else if n_lugs >= 8 { 8 } else { 6 };
    let sp_w_in = rim_r * (if n_spokes >= 8 { 0.17 } else { 0.22 });
    let sp_w_out = sp_w_in * 0.78;
    let sp_t = n::hi(16.0, hw * 0.16);
    for i in 0..n_spokes {
        let ang = 360.0 * (i.to_float() + 0.5) / n_spokes.to_float();
        m.add(rim_spoke(`spoke_${i}`, m_rim, rim_r * 0.48, rim_r * 0.86, hw * 0.24, hw * 0.38, sp_w_in, sp_w_out, sp_t, r, ang, dl));
    }

    // Protruding central hub cap on outboard +X
    m.add(n::drum("hub_cap", m_hub, [hw * 0.32, 0.0, r], [1.0, 0.0, 0.0], rim_r * 0.24, 0.0, hw * 0.30, sides));
    let lug_r = rim_r * 0.40;
    for i in 0..n_lugs {
        let a = 2.0 * PI() * i.to_float() / n_lugs.to_float();
        let ly = lug_r * a.cos();
        let lz = r + lug_r * a.sin();
        if dl >= 1 {
            m.add(hw::bolt_washer(`lug_nut_${i}`, n::bright(), [hw * 0.33, ly, lz], [1.0, 0.0, 0.0], n::lo(rim_r * 0.12, 22.0), 15.0));
        } else {
            m.add(n::hex(`lug_nut_${i}`, n::bright(), [hw * 0.33, ly, lz], [1.0, 0.0, 0.0], n::lo(rim_r * 0.12, 22.0), 15.0));
        }
    }

    // Beadlock perimeter bolts at hero detail on offroad rims
    if st == "offroad" && dl >= 2 {
        for i in 0..12 {
            let a = 2.0 * PI() * i.to_float() / 12.0;
            m.add(n::hex(`bead_${i}`, n::bright(), [hw * 0.78, rim_r * 0.96 * a.cos(), r + rim_r * 0.96 * a.sin()], [1.0, 0.0, 0.0], 13.0, 9.0));
        }
    }

    // ---- 4. Optional inboard ventilated disc brake rotor + caliper (visible behind open spokes!)
    let hub_off = hw * 0.56;
    if has_rotor && st != "trailer" {
        let rot_r = rim_r * 0.78;
        let rot_t = n::lo(26.0, hw * 0.32);
        m.add(n::band("brake_rotor", n::bright(), [-hw * 0.28, 0.0, r], [1.0, 0.0, 0.0], rot_r * 0.44, rot_r, 0.0, rot_t, sides));
        m.add(n::drum("rotor_hat", m_hub, [-hw * 0.44, 0.0, r], [1.0, 0.0, 0.0], rot_r * 0.46, 0.0, hw * 0.22, sides));
        if dl >= 1 {
            let cal_x = -hw * 0.18;
            let cal_w = n::lo(78.0, hw * 0.62);
            let cal_d = n::lo(92.0, rim_r * 0.36);
            let cal_h = n::lo(124.0, rim_r * 0.46);
            m.add(hw::bevel_box("caliper", m_hub, [cal_x, rot_r * 0.84, r + rot_r * 0.20], cal_w, cal_d, cal_h, 8.0));
        }
        hub_off = hw * 0.44;
    }

    m.port("hub", [-hub_off, 0.0, r], [-1.0, 0.0, 0.0], #{ kind: "wheel_hub", size: rim_r * 0.9, gender: "male", radius: rim_r * 0.44 });
    m.site("ground", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [w, r * 0.5]);
    m.report("vehicle_wheel", #{ style: st, diameter: diam, width: w, rim_r: rim_r, hub_off: hub_off, lugs: n_lugs });
    m
}
