// Vehicle wheel assembly: conformal staggered tread tire, rolled-lip deep-dish open-spoke rim, hub cap, valve stem,
// and optional inboard ventilated disc brake rotor + stationary slotted caliper.
// Axle along X, resting flat on Z = 0 centered at (0, 0), outboard +X, shared inboard hub mounting plane at -hub_off.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a vehicle wheel with conformal-tread rubber tire, rolled-lip open-spoke rim, valve stem, hub cap, and optional inboard disc brake rotor with stationary slotted caliper",
       fits: #{ kind: "wheel", min: [140, 420, 420], max: [460, 1280, 1280], styles: ["industrial", "old works"], ports: ["hub"] },
       units: "mm",
       fields: #{
           style: "offroad, street, heavy_truck, or trailer (offroad)",
           diameter: "outer tire diameter in mm, 420 to 1250 (740)",
           width: "tire section width in mm, 140 to 420 (245)",
           lugs: "lug nut count, 4 to 10 (6)",
           brake_rotor: "true to add inboard ventilated disc brake rotor and stationary slotted caliper (true, false on trailer)",
           paint: "optional rim paint override",
           trim: "optional hub/caliper paint override"
       },
       places: #{ ground: "tire contact patch site at Z = 0" },
       example: #{ style: "offroad", diameter: 740, width: 245, lugs: 6, brake_rotor: true } }
}

// Contoured stamped/cast spoke bridging radially from the hub plate to the outer rim barrel with hub fillet.
fn rim_spoke(nm, m, r_in, r_out, x_in, x_out, w_in, w_out, thick, r_axle, ang_deg, dl) {
    let ti = thick * 0.52;
    let tm = thick * 0.46;
    let to = thick * 0.42;
    let wi = w_in * 0.5;
    let wo = w_out * 0.5;
    let c_in = n::lo(wi * 0.25, 4.0);
    let c_out = n::lo(wo * 0.22, 3.0);
    let sec_fn = |x_c, t_h, w_h, c| {
        [[x_c - t_h + c, -w_h], [x_c + t_h - c, -w_h], [x_c + t_h, -w_h + c], [x_c + t_h, w_h - c],
         [x_c + t_h - c, w_h], [x_c - t_h + c, w_h], [x_c - t_h, w_h - c], [x_c - t_h, -w_h + c]]
    };
    let part = if dl >= 1 {
        let r_fillet = r_in + (r_out - r_in) * 0.14;
        let r_mid = r_in + (r_out - r_in) * 0.62;
        let xm = x_in + (x_out - x_in) * 0.60;
        let wm = (wi + wo) * 0.50;
        let xf = x_in + (x_out - x_in) * 0.12;
        let wf = wi * 1.16;
        loft(nm, m, [
            [sec_fn.call(x_in, ti * 1.15, wf, c_in), r_in],
            [sec_fn.call(xf, ti, wi, c_in), r_fillet],
            [sec_fn.call(xm, tm, wm, c_out), r_mid],
            [sec_fn.call(x_out, to, wo, c_out), r_out]
        ])
    } else {
        let s0 = [[x_in - ti, -wi], [x_in + ti, -wi], [x_in + ti, wi], [x_in - ti, wi]];
        let s1 = [[x_out - to, -wo], [x_out + to, -wo], [x_out + to, wo], [x_out - to, wo]];
        loft(nm, m, [[s0, r_in], [s1, r_out]])
    };
    part.moved([0.0, 0.0, r_axle]).turned([0.0, 0.0, r_axle], [1.0, 0.0, 0.0], ang_deg)
}

// Curved U-slotted stationary brake caliper straddling the rotor disc with >= 4.5 mm axial & radial clearance.
fn slotted_caliper(nm, m, r_axle, slot_x0, slot_x1, cheek_t, r_in, r_slot_out, r_bridge_out, dl) {
    // Arc centered at +Z around [0, 0, r_axle].
    // With tangent z_dir = [0, cos(a), sin(a)] for a in [-18..+18 deg],
    // Frame::at has x = [+1, 0, 0] (+X axial) and y = cross(z, x) = [0, sin(a), -cos(a)] (-R radial inward).
    let r_mid = (r_in + r_bridge_out) * 0.5;
    let y_in = r_mid - r_in;
    let y_so = r_mid - r_slot_out;
    let y_bo = r_mid - r_bridge_out;
    let x0 = slot_x0 - cheek_t;
    let x1 = slot_x0;
    let x2 = slot_x1;
    let x3 = slot_x1 + cheek_t;
    let ch = if dl >= 1 { n::lo(3.0, cheek_t * 0.22) } else { 0.0 };
    // CCW U-section in (local_x = +X, local_y = -R), opening toward +y (axle) with bridge at -y (outer R)
    let sec = if ch > 0.4 {
        [
            [x0 + ch, y_bo],
            [x3 - ch, y_bo],
            [x3, y_bo + ch],
            [x3, y_in - ch],
            [x3 - ch, y_in],
            [x2 + ch, y_in],
            [x2, y_in - ch],
            [x2, y_so + ch],
            [x2 - ch, y_so],
            [x1 + ch, y_so],
            [x1, y_so + ch],
            [x1, y_in - ch],
            [x1 - ch, y_in],
            [x0 + ch, y_in],
            [x0, y_in - ch],
            [x0, y_bo + ch]
        ]
    } else {
        [
            [x0, y_bo],
            [x3, y_bo],
            [x3, y_in],
            [x2, y_in],
            [x2, y_so],
            [x1, y_so],
            [x1, y_in],
            [x0, y_in]
        ]
    };
    let steps = if dl >= 2 { 6 } else if dl == 1 { 4 } else { 2 };
    let span_deg = 36.0;
    let rings = [];
    for k in 0..=steps {
        let a = (-0.5 * span_deg + span_deg * k.to_float() / steps.to_float()) * PI() / 180.0;
        let orig = [0.0, -r_mid * a.sin(), r_axle + r_mid * a.cos()];
        let tan = [0.0, a.cos(), a.sin()];
        rings.push([orig, tan, sec]);
    }
    let bev = if dl >= 1 { n::lo(3.0, cheek_t * 0.18) } else { 0.0 };
    loft_frames_ex(nm, m, rings, true, bev)
}

fn make(s) {
    n::fields(s, ["style", "diameter", "width", "lugs", "brake_rotor", "paint", "trim"]);
    let st = n::opt(s, "style", "offroad");
    let diam = n::opt(s, "diameter", 740.0);
    let w = n::opt(s, "width", 245.0);
    let n_lugs = n::opt(s, "lugs", 6.0).round().to_int();
    let has_rotor = if s.contains("brake_rotor") && s.brake_rotor != () { s.brake_rotor } else { st != "trailer" };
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
    let sides = if dl >= 2 { 36 } else if dl == 1 { 24 } else { 14 };
    let tread_depth = if st == "offroad" {
        n::hi(10.0, n::lo(16.0, r * 0.045))
    } else if st == "heavy_truck" {
        n::hi(9.0, n::lo(12.0, r * 0.034))
    } else {
        n::hi(8.0, n::lo(9.5, r * 0.026))
    };
    // Keep tire_carcass 1.5 mm below tread groove floor (zero coplanar faces) while conformal_tread base embeds >= 2.8 mm inside carcass
    let carcass_r = r - tread_depth - 1.5;

    let m_tire = mat("M_Tire_Rubber", [0.045, 0.047, 0.050], 0.0, 0.84, "tire_rubber");
    let m_rim = if s.contains("paint") && s.paint != () {
        n::paint(s.paint)
    } else if st == "street" {
        mat("M_Rim_Alloy", [0.62, 0.64, 0.67], 0.88, 0.28, "anodized_aluminum")
    } else {
        mat("M_Rim_Steel", [0.20, 0.21, 0.23], 0.12, 0.36, "painted_sheet_steel")
    };
    let m_rim_face = if s.contains("paint") && s.paint != () {
        n::paint(s.paint)
    } else if st == "street" {
        mat("M_Rim_Face_Alloy", [0.64, 0.66, 0.69], 0.88, 0.26, "anodized_aluminum")
    } else {
        mat("M_Rim_Face", [0.21, 0.22, 0.24], 0.14, 0.34, "painted_sheet_steel")
    };
    let m_hub = if s.contains("trim") && s.trim != () {
        n::paint(s.trim)
    } else {
        mat("M_Hub_Iron", [0.08, 0.082, 0.088], 0.72, 0.56, "cast_iron")
    };
    let m_hub_cap = if s.contains("trim") && s.trim != () {
        n::paint(s.trim)
    } else {
        mat("M_Hub_Cap", [0.54, 0.56, 0.59], 0.92, 0.22, "brushed_steel")
    };
    let m_carrier = mat("M_Hub_Carrier", [0.14, 0.145, 0.155], 0.65, 0.48, "cast_iron");
    let m_rotor = mat("M_Brake_Disc", [0.64, 0.65, 0.68], 0.96, 0.20, "brake_disc");
    let m_caliper = if s.contains("trim") && s.trim != () {
        n::paint(s.trim)
    } else {
        mat("M_Brake_Caliper", [0.38, 0.07, 0.06], 0.15, 0.38, "enamel")
    };
    let m = model();
    let spin_parts = [];

    // ---- 1. Turned tire carcass with bead seat, protective rim guard lip, molded sidewall bulge & shoulder curve
    let t_prof = if dl >= 1 {
        [
            [rim_r * 0.97, -hw * 0.74],
            [rim_r * 1.03, -hw * 0.84],
            [rim_r * 1.08, -hw * 0.91],
            [rim_r * 1.15, -hw * 0.94],
            [carcass_r * 0.82, -hw],
            [carcass_r * 0.93, -hw * 0.96],
            [carcass_r * 0.988, -hw * 0.88],
            [carcass_r, -hw * 0.78],
            [carcass_r, hw * 0.78],
            [carcass_r * 0.988, hw * 0.88],
            [carcass_r * 0.93, hw * 0.96],
            [carcass_r * 0.82, hw],
            [rim_r * 1.15, hw * 0.94],
            [rim_r * 1.08, hw * 0.91],
            [rim_r * 1.03, hw * 0.84],
            [rim_r * 0.97, hw * 0.74]
        ]
    } else {
        [
            [rim_r * 0.97, -hw * 0.76],
            [rim_r * 1.12, -hw * 0.94],
            [carcass_r * 0.85, -hw],
            [carcass_r * 0.985, -hw * 0.88],
            [carcass_r, -hw * 0.78],
            [carcass_r, hw * 0.78],
            [carcass_r * 0.985, hw * 0.88],
            [carcass_r * 0.85, hw],
            [rim_r * 1.12, hw * 0.94],
            [rim_r * 0.97, hw * 0.76]
        ]
    };
    let carcass = lathe("tire_carcass", m_tire, [0.0, 0.0, r], [1.0, 0.0, 0.0], t_prof, sides);
    m.add(carcass);
    spin_parts.push(carcass.name);

    // ---- 2. Connected conformal tread wrapped onto carcass (symmetric odd row count, curved arc segs, r <= diam/2)
    let tread_rows = if dl == 0 {
        3
    } else if st == "offroad" {
        5
    } else if st == "heavy_truck" {
        5
    } else {
        5
    };
    let tread_pitches = if dl >= 2 {
        if st == "offroad" { 16 } else if st == "heavy_truck" { 14 } else { 18 }
    } else if dl == 1 {
        if st == "offroad" { 12 } else if st == "heavy_truck" { 12 } else { 14 }
    } else {
        8
    };
    let tread_w = w * 0.78;
    let groove_taper = n::lo(3.6, tread_depth * 0.45);
    let root_fillet = n::lo(2.6, tread_depth * 0.35);
    let tread_segs = if dl >= 2 { 10 } else if dl == 1 { 8 } else { 6 };
    let tread = conformal_tread("tire_tread", m_tire, r, tread_w, tread_rows, tread_pitches, tread_depth, groove_taper, root_fillet, tread_segs)
        .moved([0.0, 0.0, r]);
    m.add(tread);
    spin_parts.push(tread.name);

    // Molded sidewall shoulder ribs & dual scuff/bead rings on offroad / heavy_truck at game & hero detail
    if dl >= 1 && (st == "offroad" || st == "heavy_truck") {
        let rib_r_in = rim_r * 1.16;
        let rib_r_out = carcass_r * 0.94;
        let n_sw = if dl >= 2 { 16 } else { 10 };
        let sw_w = n::lo(22.0, (2.0 * PI() * rib_r_out / n_sw.to_float()) * 0.34);
        for sx in [-1.0, 1.0] {
            m.add(n::band(`bead_ring_${sx.round().to_int()}`, m_tire, [sx * (hw * 0.92), 0.0, r], [sx, 0.0, 0.0], rim_r * 1.12, rim_r * 1.18, 0.0, 4.5, sides));
            spin_parts.push(`bead_ring_${sx.round().to_int()}`);
        }
        if dl >= 2 {
            m.add(n::band("scuff_rib_out", m_tire, [hw * 0.96, 0.0, r], [1.0, 0.0, 0.0], carcass_r * 0.77, carcass_r * 0.80, 0.0, 3.8, sides));
            spin_parts.push("scuff_rib_out");
            let sw_h = (rib_r_out - rib_r_in) * 0.65;
            let sw_x = hw * 0.98;
            let sw_t = 5.5;
            for i in 0..n_sw {
                let a = 360.0 * i.to_float() / n_sw.to_float();
                let r_c = rib_r_out - sw_h * 0.5;
                let s0 = [[-sw_t * 0.9, -sw_w * 0.52], [sw_t * 0.9, -sw_w * 0.52], [sw_t * 0.9, sw_w * 0.52], [-sw_t * 0.9, sw_w * 0.52]];
                let s1 = [[-sw_t, -sw_w * 0.44], [sw_t, -sw_w * 0.44], [sw_t, sw_w * 0.44], [-sw_t, sw_w * 0.44]];
                let s2 = [[-sw_t * 0.60, -sw_w * 0.30], [sw_t * 0.60, -sw_w * 0.30], [sw_t * 0.60, sw_w * 0.30], [-sw_t * 0.60, sw_w * 0.30]];
                let lug_sw = loft(`sw_rib_${i}`, m_tire, [[s0, r_c - sw_h * 0.5], [s1, r_c], [s2, r_c + sw_h * 0.5]])
                    .moved([sw_x, 0.0, r])
                    .turned([0.0, 0.0, r], [1.0, 0.0, 0.0], a);
                m.add(lug_sw);
                spin_parts.push(lug_sw.name);
            }
        }
    }

    // ---- 3. Rim barrel with bead seat & rolled outer rim lips, hub mounting stack around shared x = -hub_off
    let hub_off = hw * 0.44;
    let hub_flange_r = rim_r * 0.42;
    let rotor_hat_t = n::lo(22.0, hw * 0.20);
    let barrel_id = rim_r * 0.90;

    let r_barrel = if dl >= 1 {
        [
            [barrel_id - 5.0, -hw * 0.72],
            [rim_r * 0.94, -hw * 0.76],
            [rim_r * 0.98, -hw * 0.82],
            [rim_r * 1.05, -hw * 0.80],
            [rim_r * 1.06, -hw * 0.74],
            [rim_r * 1.04, -hw * 0.67],
            [rim_r * 0.96, -hw * 0.64],
            [barrel_id, -hw * 0.54],
            [barrel_id, hw * 0.44],
            [rim_r * 0.95, hw * 0.54],
            [rim_r * 1.04, hw * 0.65],
            [rim_r * 1.06, hw * 0.76],
            [rim_r * 1.03, hw * 0.82],
            [rim_r * 0.96, hw * 0.81],
            [rim_r * 0.91, hw * 0.72],
            [barrel_id - 5.0, hw * 0.52],
            [barrel_id - 5.0, -hw * 0.52]
        ]
    } else {
        [
            [barrel_id - 5.0, -hw * 0.74],
            [rim_r * 1.04, -hw * 0.78],
            [rim_r * 1.04, -hw * 0.66],
            [barrel_id, -hw * 0.56],
            [barrel_id, hw * 0.46],
            [rim_r * 1.04, hw * 0.66],
            [rim_r * 1.04, hw * 0.78],
            [barrel_id - 5.0, hw * 0.68],
            [barrel_id - 5.0, -hw * 0.54]
        ]
    };
    m.add(lathe("wheel_barrel", m_rim, [0.0, 0.0, r], [1.0, 0.0, 0.0], r_barrel, sides));
    spin_parts.push("wheel_barrel");

    // Hub mounting plate: mates dead-flush against rotor_hat outboard (-hub_off + rotor_hat_t) when has_rotor,
    // or directly at the shared hub mounting plane (-hub_off) when !has_rotor!
    let hub_inboard_x = if has_rotor { -hub_off + rotor_hat_t } else { -hub_off };
    let hub_prof = [
        [0.0, hub_inboard_x],
        [hub_flange_r, hub_inboard_x],
        [hub_flange_r, hw * 0.14],
        [rim_r * 0.53, hw * 0.18],
        [rim_r * 0.55, hw * 0.28],
        [rim_r * 0.50, hw * 0.36],
        [rim_r * 0.28, hw * 0.36],
        [0.0, hw * 0.36]
    ];
    m.add(lathe("wheel_hub_plate", m_rim_face, [0.0, 0.0, r], [1.0, 0.0, 0.0], hub_prof, sides));
    spin_parts.push("wheel_hub_plate");

    // Radial spokes leaving wide open cooling windows so inboard brake rotor & caliper are clearly visible
    let n_spokes = if st == "heavy_truck" { 8 } else if n_lugs <= 5 { 5 } else if n_lugs >= 8 { 8 } else { 6 };
    let sp_w_in = rim_r * (if n_spokes >= 8 { 0.17 } else { 0.22 });
    let sp_w_out = sp_w_in * 0.78;
    let sp_t = n::lo(n::hi(10.0, hw * 0.13), 18.0);
    for i in 0..n_spokes {
        let ang = 360.0 * (i.to_float() + 0.5) / n_spokes.to_float();
        let sp = rim_spoke(`spoke_${i}`, m_rim_face, rim_r * 0.46, rim_r * 0.92, hw * 0.24, hw * 0.46, sp_w_in, sp_w_out, sp_t, r, ang, dl);
        m.add(sp);
        spin_parts.push(sp.name);
    }

    // Protruding central hub cap on outboard +X (brushed steel) + galvanized lug nuts (zero corrosion halo)
    m.add(n::drum("hub_cap", m_hub_cap, [hw * 0.32, 0.0, r], [1.0, 0.0, 0.0], rim_r * 0.24, 0.0, hw * 0.28, sides));
    spin_parts.push("hub_cap");

    let lug_r = rim_r * 0.39;
    let m_lug = mat("M_Lug_Steel", [0.68, 0.69, 0.71], 0.90, 0.26, "galvanized");
    for i in 0..n_lugs {
        let a = 2.0 * PI() * i.to_float() / n_lugs.to_float();
        let ly = lug_r * a.cos();
        let lz = r + lug_r * a.sin();
        if dl >= 1 {
            let bparts = hw::bolt_washer(`lug_nut_${i}`, m_lug, [hw * 0.33, ly, lz], [1.0, 0.0, 0.0], n::lo(rim_r * 0.11, 20.0), 15.0);
            for bp in bparts {
                spin_parts.push(bp.name);
                m.add(bp);
            }
        } else {
            let h = n::hex(`lug_nut_${i}`, m_lug, [hw * 0.33, ly, lz], [1.0, 0.0, 0.0], n::lo(rim_r * 0.11, 20.0), 15.0);
            spin_parts.push(h.name);
            m.add(h);
        }
    }

    // Valve stem + cap protruding from inner rim dish between spokes
    if dl >= 1 {
        let va = 2.0 * PI() * (0.25 / n_spokes.to_float());
        let vr = barrel_id * 0.96;
        let v_orig = [hw * 0.44, vr * va.cos(), r + vr * va.sin()];
        let v_dir = n::unit([0.82, -0.57 * va.cos(), -0.57 * va.sin()]);
        let vs_sides = if dl >= 2 { 12 } else { 8 };
        let stem = lathe("valve_stem", n::brass(), v_orig, v_dir, [
            [0.0, -4.0], [6.5, -4.0], [6.5, 4.0], [4.5, 6.0], [4.5, 22.0], [5.5, 22.0], [5.5, 30.0], [0.0, 30.0]
        ], vs_sides);
        m.add(stem);
        spin_parts.push(stem.name);
    }

    // Beadlock clamp ring + perimeter bolts at hero detail on offroad rims (strictly clear of tire rubber & barrel lip)
    if st == "offroad" && dl >= 2 {
        let bl_r_in = rim_r * 0.85;
        let bl_r_out = rim_r * 0.955;
        let bl_x0 = hw * 0.79;
        let bl_x1 = hw * 0.86;
        m.add(lathe("beadlock_ring", m_rim_face, [0.0, 0.0, r], [1.0, 0.0, 0.0], [
            [bl_r_in, bl_x0], [bl_r_out, bl_x0], [bl_r_out, bl_x1], [bl_r_in, bl_x1]
        ], sides));
        spin_parts.push("beadlock_ring");
        let bd_rad = n::lo(8.5, rim_r * 0.042);
        let bd_r = rim_r * 0.902;
        for i in 0..12 {
            let a = 2.0 * PI() * i.to_float() / 12.0;
            let bd = n::hex(`bead_${i}`, m_lug, [bl_x1 - 0.5, bd_r * a.cos(), r + bd_r * a.sin()], [1.0, 0.0, 0.0], bd_rad, 7.5);
            spin_parts.push(bd.name);
            m.add(bd);
        }
    }

    // ---- 4. Optional inboard ventilated disc brake rotor (spins with wheel) + stationary slotted caliper & carrier mount
    if has_rotor {
        let rot_r = rim_r * 0.66;
        let rot_ir = hub_flange_r + 2.0;
        let rot_t = n::lo(20.0, hw * 0.20);
        let rot_x0 = -hub_off + rotor_hat_t * 0.50;
        let rot_x1 = rot_x0 + rot_t;
        let hat_flange_r = n::hi(rot_ir + 8.0, rot_r * 0.68);
        // Zero-overlap stepped rotor hat: inner mounting boss extends to -hub_off + rotor_hat_t;
        // outer unswept bell shelf stops cleanly at x = rot_x0 back-to-back against brake_rotor!
        let hat_prof = [
            [0.0, -hub_off],
            [hat_flange_r, -hub_off],
            [hat_flange_r, rot_x0],
            [hub_flange_r, rot_x0],
            [hub_flange_r, -hub_off + rotor_hat_t],
            [0.0, -hub_off + rotor_hat_t]
        ];
        m.add(lathe("rotor_hat", m_hub, [0.0, 0.0, r], [1.0, 0.0, 0.0], hat_prof, sides));
        spin_parts.push("rotor_hat");

        // Ventilated rotor cheek profile (two discs + central cooling air gap groove at hero/game)
        let r_prof = if dl >= 1 && rot_t >= 12.0 {
            let cheek = rot_t * 0.34;
            [
                [rot_ir, rot_x0],
                [rot_r, rot_x0],
                [rot_r, rot_x0 + cheek],
                [rot_r * 0.88, rot_x0 + cheek],
                [rot_r * 0.88, rot_x1 - cheek],
                [rot_r, rot_x1 - cheek],
                [rot_r, rot_x1],
                [rot_ir, rot_x1]
            ]
        } else {
            [[rot_ir, rot_x0], [rot_r, rot_x0], [rot_r, rot_x1], [rot_ir, rot_x1]]
        };
        m.add(lathe("brake_rotor", m_rotor, [0.0, 0.0, r], [1.0, 0.0, 0.0], r_prof, sides));
        spin_parts.push("brake_rotor");

        // Stationary carrier-mounted U-slotted caliper straddling brake_rotor with >= 4.5 mm clearance
        // Excluded from wheel spin_parts!
        let ax_clear = 4.5;
        let rad_clear = 4.5;
        let cheek_t = n::lo(15.0, hw * 0.14);
        let cal_r_in = n::hi(hat_flange_r + 4.0, rot_r * 0.74);
        let cal_r_slot_out = rot_r + rad_clear;
        let barrel_apothem = (barrel_id - 5.0) * (if art_style() == "styled" { if rim_r > 150.0 { 0.951 } else { 0.923 } } else { 0.978 });
        let cal_r_bridge_out = n::lo(cal_r_slot_out + n::hi(8.0, cheek_t * 1.15), barrel_apothem - 4.5);
        m.add(slotted_caliper("caliper", m_caliper, r, rot_x0 - ax_clear, rot_x1 + ax_clear, cheek_t, cal_r_in, cal_r_slot_out, cal_r_bridge_out, dl));

        // Stationary inboard hub carrier plate + integral radial bracket ear (`caliper_mount`) + axial bridge (`caliper_bracket`)
        // Positioned at x = -hub_off - 14.0 .. -hub_off - 2.0 (2 mm clear of rotating rotor_hat, and solid overlap with chassis hub/carrier flanges!)
        let brk_r = cal_r_in + (cal_r_slot_out - cal_r_in) * 0.28;
        let brk_w = n::lo(48.0, rot_r * 0.36);
        let brk_hw = brk_w * 0.5 + 2.0;
        let mnt_x0 = -hub_off - 10.0;
        let mnt_x1 = -hub_off - 2.0;
        let mnt_r = hub_flange_r * 0.96;
        let mnt_pts = [
            [-brk_hw, r + brk_r + 8.0],
            [-brk_hw, r + mnt_r * 0.88]
        ];
        let n_arc = if dl >= 1 { 10 } else { 6 };
        for k in 0..=n_arc {
            let a = (135.0 + 270.0 * k.to_float() / n_arc.to_float()) * PI() / 180.0;
            mnt_pts.push([mnt_r * a.cos(), r + mnt_r * a.sin()]);
        }
        mnt_pts.push([brk_hw, r + mnt_r * 0.88]);
        mnt_pts.push([brk_hw, r + brk_r + 8.0]);
        let mnt_bev = if dl >= 1 { 1.5 } else { 0.0 };
        m.add(extrude_beveled("caliper_mount", m_carrier, mnt_pts, mnt_x1 - mnt_x0, mnt_bev)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
            .moved([mnt_x0, 0.0, 0.0]));
        let brk_x0 = mnt_x0 + 1.5;
        let brk_x1 = rot_x0 - ax_clear + 2.0;
        if brk_x1 > brk_x0 + 2.0 {
            m.add(hw::bevel_box("caliper_bracket", m_hub, [(brk_x0 + brk_x1) * 0.5, 0.0, r + brk_r], brk_x1 - brk_x0, brk_w, n::lo(28.0, (cal_r_slot_out - cal_r_in) * 0.6), 2.5));
        }
    }

    // Register ONLY rotating assembly in wheel spin motion (caliper + caliper_bracket + caliper_mount stay stationary!)
    m.turns(spin_parts, [0.0, 0.0, r], [1.0, 0.0, 0.0], 0.0, 360.0);

    // Derive ground Site directly from actual <= 1 mm tire tread footprint vertices
    let tb = bounds_of(tread);
    let cb = bounds_of(carcass);
    let min_z = n::lo(tb[0][2], cb[0][2]);
    let gs_slab = block("_gs_cut", m_tire, [-w, -diam, min_z + 1.0], [w, diam, diam + 50.0]);
    let contact_patch = cut(tread, [gs_slab]);
    let gb = bounds_of(contact_patch);
    let patch_x = if gb[1][0] > gb[0][0] { gb[1][0] - gb[0][0] } else { tread_w * 0.80 };
    let patch_y = if gb[1][1] > gb[0][1] { gb[1][1] - gb[0][1] } else { 2.0 * (2.0 * r * 1.0).sqrt() };
    let gx = if gb[1][0] > gb[0][0] { (gb[0][0] + gb[1][0]) * 0.5 } else { 0.0 };
    let gy = if gb[1][1] > gb[0][1] { (gb[0][1] + gb[1][1]) * 0.5 } else { 0.0 };
    m.port("hub", [-hub_off, 0.0, r], [-1.0, 0.0, 0.0], #{ kind: "wheel_hub", size: hub_flange_r * 2.0, gender: "male", radius: hub_flange_r });
    m.site("ground", [0.0, 0.0, -1.0], [gx, gy, min_z], [patch_x, patch_y]);
    m.report("vehicle_wheel", #{ style: st, diameter: diam, width: w, rim_r: rim_r, hub_off: hub_off, brake_rotor: has_rotor, lugs: n_lugs });
    m
}
