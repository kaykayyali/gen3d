// Vehicle wheel assembly: treaded rubber tire, deep-dish lugged steel rim, center hub, and optional inboard disc brake rotor.
// Axle along X, resting flat on Z = 0 centered at (0, 0), outboard +X, inboard hub mounting face at -hub_off.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a vehicle wheel with treaded rubber tire, deep-dish lugged steel rim, hub cap, and optional inboard ventilated disc brake rotor",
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
    let sides = if dl >= 2 { 32 } else if dl == 1 { 22 } else { 14 };
    let lug_h = if st == "offroad" { n::lo(22.0, r * 0.06) } else if st == "heavy_truck" { 14.0 } else { 8.0 };
    let carcass_r = r - lug_h * 0.6;
    let m_tire = n::rubber();
    let m_rim = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Rim_Steel", [0.22, 0.23, 0.24], 0.88, 0.38, "steel") };
    let m_hub = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { n::iron() };
    let m = model();

    // ---- 1. Turned tire carcass (axis +X centered at [0, 0, r])
    let t_prof = [
        [rim_r * 0.96, -hw * 0.84],
        [rim_r * 1.12, -hw * 0.96],
        [carcass_r * 0.86, -hw],
        [carcass_r * 0.98, -hw * 0.88],
        [carcass_r, -hw * 0.72],
        [carcass_r, hw * 0.72],
        [carcass_r * 0.98, hw * 0.88],
        [carcass_r * 0.86, hw],
        [rim_r * 1.12, hw * 0.96],
        [rim_r * 0.96, hw * 0.84]
    ];
    m.add(lathe("tire_carcass", m_tire, [0.0, 0.0, r], [1.0, 0.0, 0.0], t_prof, sides));

    // ---- 2. Tread lug blocks embedded 6 mm into crown (<= 24 blocks so CSG merge stays fast!)
    let n_tread = if st == "offroad" {
        if dl >= 2 { 24 } else if dl == 1 { 18 } else { 12 }
    } else if st == "heavy_truck" {
        if dl >= 2 { 20 } else { 12 }
    } else {
        if dl >= 2 { 16 } else { 0 }
    };
    if n_tread > 0 {
        let block_t = r * 2.0 * PI() / n_tread.to_float() * (if st == "offroad" { 0.56 } else { 0.44 });
        let bw = w * (if st == "offroad" { 0.78 } else { 0.74 });
        for i in 0..n_tread {
            let ang = 360.0 * i.to_float() / n_tread.to_float();
            let rad_c = carcass_r + lug_h * 0.1 - 3.0;
            let b = n::crate(`lug_${i}`, m_tire, [0.0, 0.0, r + rad_c], bw, block_t, lug_h + 6.0)
                .turned([0.0, 0.0, r], [1.0, 0.0, 0.0], ang);
            m.add(b);
        }
    } else {
        // Street/trailer draft circumferential tread ribs
        for gx in [-w * 0.24, 0.0, w * 0.24] {
            m.add(n::band(`rib_${gx.round().to_int()}`, m_tire, [gx - w * 0.08, 0.0, r], [1.0, 0.0, 0.0], carcass_r - 3.0, r, 0.0, w * 0.16, sides));
        }
    }

    // ---- 3. Deep-dish stamped steel rim + bead lip + center hub cap + lug nuts
    let r_prof = [
        [rim_r * 0.24, -hw * 0.62],
        [rim_r * 0.99, -hw * 0.80],
        [rim_r * 1.04, -hw * 0.76],
        [rim_r * 1.04, -hw * 0.64],
        [rim_r * 0.90, -hw * 0.64],
        [rim_r * 0.88, hw * 0.26],
        [rim_r * 0.58, hw * 0.34],
        [rim_r * 0.58, hw * 0.50],
        [rim_r * 0.90, hw * 0.56],
        [rim_r * 1.04, hw * 0.66],
        [rim_r * 1.04, hw * 0.78],
        [rim_r * 0.98, hw * 0.82],
        [rim_r * 0.24, hw * 0.52]
    ];
    m.add(lathe("wheel_rim", m_rim, [0.0, 0.0, r], [1.0, 0.0, 0.0], r_prof, sides));
    // Central hub cap protruding on outboard +X
    m.add(n::drum("hub_cap", m_hub, [hw * 0.26, 0.0, r], [1.0, 0.0, 0.0], rim_r * 0.28, 0.0, hw * 0.42, sides));
    let lug_r = rim_r * 0.44;
    for i in 0..n_lugs {
        let a = 2.0 * PI() * i.to_float() / n_lugs.to_float();
        let ly = lug_r * a.cos();
        let lz = r + lug_r * a.sin();
        if dl >= 1 {
            m.add(hw::bolt_washer(`lug_nut_${i}`, n::bright(), [hw * 0.48, ly, lz], [1.0, 0.0, 0.0], n::lo(rim_r * 0.14, 24.0), 16.0));
        } else {
            m.add(n::hex(`lug_nut_${i}`, n::bright(), [hw * 0.48, ly, lz], [1.0, 0.0, 0.0], n::lo(rim_r * 0.14, 24.0), 16.0));
        }
    }
    // Beadlock perimeter bolts at hero detail on offroad rims
    if st == "offroad" && dl >= 2 {
        for i in 0..12 {
            let a = 2.0 * PI() * i.to_float() / 12.0;
            m.add(n::hex(`bead_${i}`, n::bright(), [hw * 0.78, rim_r * 0.96 * a.cos(), r + rim_r * 0.96 * a.sin()], [1.0, 0.0, 0.0], 13.0, 9.0));
        }
    }

    // ---- 4. Optional inboard ventilated disc brake rotor + caliper
    let hub_off = hw * 0.64;
    if has_rotor && st != "trailer" {
        let rot_r = rim_r * 0.78;
        m.add(n::band("brake_rotor", n::bright(), [-hw * 0.42, 0.0, r], [1.0, 0.0, 0.0], rot_r * 0.46, rot_r, 0.0, 26.0, sides));
        m.add(n::drum("rotor_hat", m_hub, [-hw * 0.56, 0.0, r], [1.0, 0.0, 0.0], rot_r * 0.48, 0.0, hw * 0.24, sides));
        if dl >= 1 {
            m.add(hw::bevel_box("caliper", m_hub, [-hw * 0.30, rot_r * 0.86, r + rot_r * 0.18], 84.0, 108.0, 148.0, 8.0));
        }
        hub_off = hw * 0.56;
    }

    m.port("hub", [-hub_off, 0.0, r], [-1.0, 0.0, 0.0], #{ kind: "wheel_hub", size: rim_r * 0.9, gender: "male", radius: rim_r * 0.44 });
    m.site("ground", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [w, r * 0.5]);
    m.report("vehicle_wheel", #{ style: st, diameter: diam, width: w, rim_r: rim_r, hub_off: hub_off, lugs: n_lugs });
    m
}
