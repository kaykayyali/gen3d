// Precast concrete Jersey F-shape road barrier, bolted hazard bollard, or folding sawhorse barricade.
// Rests flat on Z = 0 centered at (0, 0), chaining along X via left/right barrier_chain Ports.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a precast concrete Jersey road barrier, bolted hazard steel bollard, or folding striped sawhorse barricade",
       fits: #{ kind: "barrier", min: [260, 260, 650], max: [3650, 820, 1250], styles: ["industrial", "old works"], ports: ["left", "right"] },
       units: "mm",
       fields: #{
           style: "jersey, bollard, or barricade (jersey)",
           length: "span along X in mm, 600 to 3600 (2400)",
           height: "height Z = 0..height in mm, 650 to 1200 (850)",
           stripes: "true to add high-visibility hazard bands/markers (true)",
           paint: "optional primary paint override",
           trim: "optional stripe/hardware paint override"
       },
       places: #{ base: "ground contact site at Z = 0", top: "unobstructed top beacon/cap mounting site" },
       example: #{ style: "jersey", length: 2400, height: 850, stripes: true } }
}

fn make(s) {
    n::fields(s, ["style", "length", "height", "stripes", "paint", "trim"]);
    let st = n::opt(s, "style", "jersey");
    let len_x = n::opt(s, "length", 2400.0);
    let h = n::opt(s, "height", 850.0);
    let stripes = if s.contains("stripes") && s.stripes != () { s.stripes } else { true };
    if st != "jersey" && st != "bollard" && st != "barricade" {
        throw `style must be jersey, bollard, or barricade; not ${st}`;
    }
    if len_x < 600.0 || len_x > 3600.0 { throw `length must be 600..3600 mm, not ${len_x}`; }
    if h < 650.0 || h > 1200.0 { throw `height must be 650..1200 mm, not ${h}`; }

    let dl = detail_level();
    let m = model();
    let m_yell = mat("M_Hazard_Yellow", [0.88, 0.64, 0.06], 0.04, 0.36, "safety_paint");
    let m_org = mat("M_Hazard_Orange", [0.86, 0.28, 0.05], 0.04, 0.40, "safety_paint");
    let m_wht = mat("M_Hazard_White", [0.86, 0.86, 0.84], 0.0, 0.42, "enamel");
    let m_dark_paint = mat("M_Hazard_Black", [0.04, 0.04, 0.045], 0.02, 0.38, "safety_paint");
    let m_refl = mat("M_Safety_Reflector", [0.96, 0.68, 0.06], 0.0, 0.14, "retroreflector");
    let m_blk = n::iron();
    let m_hw = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { n::bright() };

    if st == "jersey" {
        let m_c = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Precast_Concrete", [0.42, 0.41, 0.38], 0.0, 0.88, "precast_concrete") };
        let bw = 600.0;
        let tw = 170.0;
        let crown_w = tw - 28.0; // 142 mm flat top crown between 14 mm top chamfers
        let knee_w = 340.0;
        let base_h = h * 0.12;
        let knee_h = h * 0.36;
        let end_chamfer = 6.0;

        // F-shape CCW profile in YZ plane (Y width, Z height), extruded along X with 6-12 mm end-face casting chamfers
        let prof = [
            [-bw * 0.5, 0.0],
            [bw * 0.5, 0.0],
            [bw * 0.5, base_h],
            [knee_w * 0.5, knee_h],
            [tw * 0.5, h - 14.0],
            [crown_w * 0.5, h],
            [-crown_w * 0.5, h],
            [-tw * 0.5, h - 14.0],
            [-knee_w * 0.5, knee_h],
            [-bw * 0.5, base_h]
        ];
        // +90 X maps (u,v,w)->(u,-w,v); +90 Z maps that -> (w,u,v) => X=w, Y=u, Z=v
        let body = extrude_beveled("jersey_body", m_c, prof, len_x, end_chamfer)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
            .moved([-len_x * 0.5, 0.0, 0.0]);

        // Cutters preserved at ALL detail levels including draft (dl == 0):
        // 1) Drainage / forklift scupper slots with 8-10 mm mouth casting chamfers
        let scup_h = n::lo(base_h * 0.86, 95.0);
        let scup_w = 210.0;
        let shw = scup_w * 0.5;
        let mc = 10.0;
        let cutters = [];
        for sx in [-len_x * 0.25, len_x * 0.25] {
            let throat = [[-shw, -scup_h], [shw, -scup_h], [shw - 14.0, 4.0], [-shw + 14.0, 4.0]];
            let mouth = [[-shw - mc, -scup_h - mc], [shw + mc, -scup_h - mc], [shw - 4.0, 8.0], [-shw + 4.0, 8.0]];
            cutters.push(loft_frames(`scupper_${sx.round().to_int()}`, m_c, [
                [[sx, -bw * 0.5 - 16.0, 0.0], [0.0, 1.0, 0.0], mouth],
                [[sx, -bw * 0.5 + 10.0, 0.0], [0.0, 1.0, 0.0], throat],
                [[sx, bw * 0.5 - 10.0, 0.0], [0.0, 1.0, 0.0], throat],
                [[sx, bw * 0.5 + 16.0, 0.0], [0.0, 1.0, 0.0], mouth]
            ], true));
        }

        // 2) Real lifting through-hole cutters (+ chamfered pocket mouths & recessed steel sleeves at game/hero)
        let pin_z = h * 0.58;
        let t_face = (pin_z - knee_h) / ((h - 14.0) - knee_h);
        let face_hw = knee_w * 0.5 * (1.0 - t_face) + tw * 0.5 * t_face;
        let pin_sides = if dl >= 2 { 18 } else if dl == 1 { 12 } else { 8 };
        for sx in [-len_x * 0.32, len_x * 0.32] {
            if dl >= 1 {
                cutters.push(lathe(`pin_hole_${sx.round().to_int()}`, m_c, [sx, 0.0, pin_z], [0.0, 1.0, 0.0], [
                    [0.0, -(face_hw + 22.0)],
                    [28.0, -(face_hw + 22.0)],
                    [28.0, -(face_hw + 2.0)],
                    [19.0, -(face_hw - 10.0)],
                    [18.0, face_hw - 10.0],
                    [28.0, face_hw + 2.0],
                    [28.0, face_hw + 22.0],
                    [0.0, face_hw + 22.0]
                ], pin_sides));
                // Recessed hollow lifting sleeve strictly >= 10 mm inside concrete faces (open bore r = 14 mm)
                let sl_hw = face_hw - 10.0;
                m.add(lathe(`pin_sleeve_${sx.round().to_int()}`, m_blk, [sx, 0.0, pin_z], [0.0, 1.0, 0.0], [
                    [14.0, -sl_hw], [19.5, -sl_hw], [19.5, sl_hw], [14.0, sl_hw]
                ], pin_sides));
            } else {
                cutters.push(rod(`pin_hole_${sx.round().to_int()}`, m_c, [sx, -(face_hw + 18.0), pin_z], [sx, face_hw + 18.0, pin_z], 18.0, pin_sides));
            }
        }

        // 3) Complementary tongue (+X) and female pocket socket (-X) from shared interlock_pair (+3 mm clearance)
        let key_z = h * 0.42;
        let key_w = 96.0;
        let key_d = 44.0;
        let key_h = h * 0.44;
        let ik_pos = hw::interlock_pair("end_key", m_c, [len_x * 0.5, 0.0, key_z], [1.0, 0.0, 0.0], key_w, key_d, key_h, 3.0);
        let ik_neg = hw::interlock_pair("end_sock", m_c, [-len_x * 0.5, 0.0, key_z], [1.0, 0.0, 0.0], key_w, key_d, key_h, 3.0);
        cutters.push(ik_neg.female_cutter);

        m.add(cut(body, cutters));
        m.add(ik_pos.male_part);

        // Top prismatic retroreflector markers placed near the ends, leaving central crown unobstructed
        if stripes && dl >= 1 {
            let m_hous = if dl >= 1 { m_blk } else { m_yell };
            for sx in [-len_x * 0.38, len_x * 0.38] {
                m.add(hw::reflector_marker(`marker_${sx.round().to_int()}`, m_hous, m_refl, m_hw, [sx, 0.0, h], [0.0, 0.0, 1.0], 100.0, 44.0, 14.0));
            }
        }

        // 2 mm joint gap keeps concrete ends visually flush (<= 4 mm) with zero overlap while tongue locks 42 mm into 47 mm socket
        m.port("left", [-len_x * 0.5 - 1.0, 0.0, key_z], [-1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: bw, gender: "female", radius: 64.0 });
        m.port("right", [len_x * 0.5 + 1.0, 0.0, key_z], [1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: bw, gender: "male", radius: 64.0 });

        // Unobstructed top crown beacon Sites matching actual 142 mm flat crown width, clear of markers at ±0.38*len_x
        m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, h], [len_x * 0.52, crown_w]);
        m.site("top_l", [0.0, 0.0, 1.0], [-len_x * 0.16, 0.0, h], [len_x * 0.20, crown_w]);
        m.site("top_r", [0.0, 0.0, 1.0], [len_x * 0.16, 0.0, h], [len_x * 0.20, crown_w]);
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [len_x, bw]);
        m.report("barrier_block", #{ style: st, length: len_x, height: h });
    } else if st == "bollard" {
        let m_p = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { m_yell };
        let pr = std::style_scale(82.0, 1.15, 1.25);
        let bp_s = pr * 3.1;
        let bp_h = 20.0;
        let sides = if dl >= 2 { 24 } else if dl == 1 { 16 } else { 10 };
        m.add(hw::bevel_box("baseplate", m_blk, [0.0, 0.0, bp_h * 0.5], bp_s, bp_s, bp_h, 3.0));
        for bx in [-1.0, 1.0] {
            for by in [-1.0, 1.0] {
                if dl >= 1 {
                    m.add(hw::bolt_washer(`bp_b_${bx}_${by}`, m_hw, [bx * bp_s * 0.36, by * bp_s * 0.36, bp_h], [0.0, 0.0, 1.0], 20.0, 14.0));
                } else {
                    m.add(n::hex(`bp_b_${bx}_${by}`, m_hw, [bx * bp_s * 0.36, by * bp_s * 0.36, bp_h], [0.0, 0.0, 1.0], 20.0, 14.0));
                }
            }
        }
        // Domed steel pipe post with small flat top cap platform matching top Site
        let cap_r = pr * 0.52;
        let dome_h = pr * 0.58;
        let prof = [[0.0, bp_h - 4.0], [pr, bp_h - 4.0], [pr, h - dome_h]];
        let dseg = if dl >= 2 { 6 } else { 3 };
        for i in 1..=dseg {
            let a = (PI() * 0.5) * i.to_float() / dseg.to_float();
            let r_i = cap_r + (pr - cap_r) * a.cos();
            let z_i = h - dome_h + dome_h * a.sin();
            prof.push([r_i, z_i]);
        }
        prof.push([0.0, h]);
        m.add(lathe("bollard_post", m_p, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], prof, sides));
        if stripes {
            for bz in [h * 0.32, h * 0.54] {
                m.add(n::band(`stripe_${bz.round().to_int()}`, m_dark_paint, [0.0, 0.0, bz], [0.0, 0.0, 1.0], pr - 2.0, pr + 2.5, 0.0, 68.0, sides));
            }
            m.add(n::band("stripe_refl", if dl >= 1 { m_refl } else { m_dark_paint }, [0.0, 0.0, h * 0.74], [0.0, 0.0, 1.0], pr - 2.0, pr + 2.8, 0.0, 68.0, sides));
        }
        if dl >= 1 {
            for gx in [-1.0, 1.0] {
                let ear = hw::mount_ear_xy(`chain_eye_${gx}`, m_blk, m_hw, [gx * (pr - 6.0), 0.0, h * 0.78], if gx < 0.0 { 180.0 } else { 0.0 }, 28.0, 38.0, 12.0, false);
                let eye_hole = rod(`eye_hole_${gx}`, m_blk, [gx * (pr + 16.0), 0.0, h * 0.78 - 4.0], [gx * (pr + 16.0), 0.0, h * 0.78 + 16.0], 7.5, 10);
                m.add(cut(ear[0], [eye_hole]));
            }
        }
        m.port("left", [-pr - 32.0, 0.0, h * 0.78], [-1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: 32.0, gender: "sym", radius: 22.0 });
        m.port("right", [pr + 32.0, 0.0, h * 0.78], [1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: 32.0, gender: "sym", radius: 22.0 });
        m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, h], [cap_r * 1.6, cap_r * 1.6]);
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [bp_s, bp_s]);
        m.report("barrier_block", #{ style: st, radius: pr, height: h });
    } else {
        // folding sawhorse barricade
        let m_fr = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { n::galv() };
        let bw = n::lo(len_x, 1500.0);
        let spread = 560.0;
        let leg_s = if dl >= 2 { 14 } else if dl == 1 { 10 } else { 8 };
        for sx in [-bw * 0.36, bw * 0.36] {
            for gy in [-1.0, 1.0] {
                m.add(rod(`leg_${sx.round().to_int()}_${gy}`, m_fr, [sx, gy * spread * 0.5, 0.0], [sx, gy * 30.0, h - 8.0], 19.0, leg_s));
            }
            m.add(hw::bevel_box(`pivot_cap_${sx.round().to_int()}`, m_blk, [sx, 0.0, h - 22.0], 46.0, 76.0, 44.0, 4.0));
            m.add(rod(`stay_${sx.round().to_int()}`, m_fr, [sx, -spread * 0.32, h * 0.34], [sx, spread * 0.32, h * 0.34], 10.0, if dl >= 2 { 10 } else { 6 }));
        }
        // Top header bar tying pivot caps cleanly at Z = h for top Site support
        m.add(hw::bevel_box("top_header", m_fr, [0.0, 0.0, h - 14.0], bw * 0.72, 42.0, 28.0, 3.0));
        // Twin horizontal striped rails
        for bz in [h * 0.36, h * 0.76] {
            let fy = spread * 0.5 * (1.0 - bz / h) + 26.0;
            m.add(hw::bevel_box(`board_${bz.round().to_int()}`, m_wht, [0.0, -fy, bz], bw, 28.0, 180.0, 3.0));
            if stripes {
                let n_str = 6;
                let sw = bw / n_str.to_float();
                for k in 0..n_str {
                    if k % 2 == 0 {
                        let kx = -bw * 0.5 + (k.to_float() + 0.5) * sw;
                        m.add(hw::bevel_box(`str_${bz.round().to_int()}_${k}`, m_org, [kx, -fy - 14.0, bz], sw * 0.62, 6.0, 168.0, 1.5));
                    }
                }
            }
            if dl >= 1 {
                for sx in [-bw * 0.36, bw * 0.36] {
                    m.add(hw::bolt_washer(`board_b_${bz.round().to_int()}_${sx.round().to_int()}`, m_hw, [sx, -fy - 14.0, bz], [0.0, -1.0, 0.0], 14.0, 10.0));
                }
            }
        }
        m.port("left", [-bw * 0.5, 0.0, h * 0.55], [-1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: 220.0, gender: "sym", radius: 40.0 });
        m.port("right", [bw * 0.5, 0.0, h * 0.55], [1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: 220.0, gender: "sym", radius: 40.0 });
        m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, h], [bw * 0.70, 40.0]);
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [bw, spread]);
        m.report("barrier_block", #{ style: st, length: bw, height: h });
    }
    m
}
