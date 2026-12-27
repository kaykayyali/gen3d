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
       places: #{ base: "ground contact site at Z = 0", top: "top beacon/cap mounting site" },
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
    let m_yell = mat("M_Hazard_Yellow", [0.88, 0.64, 0.06], 0.08, 0.38, "safety_paint");
    let m_org = mat("M_Hazard_Orange", [0.86, 0.28, 0.05], 0.05, 0.42, "safety_paint");
    let m_wht = mat("M_Hazard_White", [0.86, 0.86, 0.84], 0.0, 0.44, "enamel");
    let m_blk = n::iron();

    if st == "jersey" {
        let m_c = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { n::concrete() };
        let bw = 600.0;
        let tw = 170.0;
        let knee_w = 340.0;
        let base_h = h * 0.12;
        let knee_h = h * 0.36;
        // F-shape CCW profile in YZ plane (Y width, Z height), extruded along X
        let prof = [
            [-bw * 0.5, 0.0],
            [bw * 0.5, 0.0],
            [bw * 0.5, base_h],
            [knee_w * 0.5, knee_h],
            [tw * 0.5, h - 14.0],
            [tw * 0.5 - 14.0, h],
            [-tw * 0.5 + 14.0, h],
            [-tw * 0.5, h - 14.0],
            [-knee_w * 0.5, knee_h],
            [-bw * 0.5, base_h]
        ];
        // +90 X maps (u,v,w)->(u,-w,v); +90 Z maps that -> (w,u,v) => X=w, Y=u, Z=v
        let body = extrude("jersey_body", m_c, prof, len_x)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
            .moved([-len_x * 0.5, 0.0, 0.0]);
        if dl >= 1 {
            // Forklift/drainage scupper slots cut through bottom base
            let slots = [];
            for sx in [-len_x * 0.25, len_x * 0.25] {
                slots.push(n::crate(`scupper_${sx.round().to_int()}`, m_c, [sx, 0.0, base_h * 0.36], 210.0, bw + 40.0, base_h * 0.9));
            }
            m.add(cut(body, slots));
            // Recessed lifting holes / tie-pin pockets on both sloped faces
            for sx in [-len_x * 0.32, len_x * 0.32] {
                m.add(n::drum(`pin_hole_${sx.round().to_int()}`, m_blk, [sx, 0.0, h * 0.62], [0.0, 1.0, 0.0], 18.0, -145.0, 145.0, 10));
            }
        } else {
            m.add(body);
        }
        // Interlocking tongue on +X end
        m.add(n::crate("end_key", m_c, [len_x * 0.5 + 22.0, 0.0, h * 0.42], 52.0, 96.0, h * 0.48));
        if stripes && dl >= 1 {
            for sx in [-len_x * 0.34, 0.0, len_x * 0.34] {
                m.add(hw::bevel_box(`marker_${sx.round().to_int()}`, m_yell, [sx, 0.0, h + 14.0], 110.0, 44.0, 32.0, 4.0));
            }
        }
        m.port("left", [-len_x * 0.5, 0.0, h * 0.42], [-1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: bw, gender: "female", radius: 64.0 });
        m.port("right", [len_x * 0.5 + 48.0, 0.0, h * 0.42], [1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: bw, gender: "male", radius: 64.0 });
        m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, h], [len_x * 0.85, tw]);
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
                    m.add(hw::bolt_washer(`bp_b_${bx}_${by}`, n::bright(), [bx * bp_s * 0.36, by * bp_s * 0.36, bp_h], [0.0, 0.0, 1.0], 20.0, 14.0));
                } else {
                    m.add(n::hex(`bp_b_${bx}_${by}`, n::bright(), [bx * bp_s * 0.36, by * bp_s * 0.36, bp_h], [0.0, 0.0, 1.0], 20.0, 14.0));
                }
            }
        }
        // Domed steel pipe post
        let prof = [[0.0, bp_h - 4.0], [pr, bp_h - 4.0], [pr, h - pr * 0.65]];
        let dseg = if dl >= 2 { 6 } else { 3 };
        for i in 1..dseg {
            let a = (PI() * 0.5) * i.to_float() / dseg.to_float();
            prof.push([pr * a.cos(), h - pr * 0.65 + pr * 0.65 * a.sin()]);
        }
        prof.push([0.0, h]);
        m.add(lathe("bollard_post", m_p, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], prof, sides));
        if stripes {
            for bz in [h * 0.32, h * 0.54, h * 0.74] {
                m.add(n::band(`stripe_${bz.round().to_int()}`, m_blk, [0.0, 0.0, bz], [0.0, 0.0, 1.0], pr - 2.0, pr + 2.5, 0.0, 68.0, sides));
            }
        }
        if dl >= 1 {
            for gx in [-1.0, 1.0] {
                m.add(hw::mount_ear_xy(`chain_eye_${gx}`, m_blk, n::bright(), [gx * (pr - 6.0), 0.0, h * 0.78], if gx < 0.0 { 180.0 } else { 0.0 }, 28.0, 38.0, 12.0, false));
            }
        }
        m.port("left", [-pr - 32.0, 0.0, h * 0.78], [-1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: 32.0, gender: "sym", radius: 22.0 });
        m.port("right", [pr + 32.0, 0.0, h * 0.78], [1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: 32.0, gender: "sym", radius: 22.0 });
        m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, h], [pr * 1.4, pr * 1.4]);
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [bp_s, bp_s]);
        m.report("barrier_block", #{ style: st, radius: pr, height: h });
    } else {
        // folding sawhorse barricade
        let m_fr = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { n::galv() };
        let bw = n::lo(len_x, 1500.0);
        let spread = 560.0;
        for sx in [-bw * 0.36, bw * 0.36] {
            for gy in [-1.0, 1.0] {
                m.add(rod(`leg_${sx.round().to_int()}_${gy}`, m_fr, [sx, gy * spread * 0.5, 0.0], [sx, gy * 30.0, h], 19.0, if dl >= 2 { 12 } else { 8 }));
            }
            m.add(hw::bevel_box(`pivot_cap_${sx.round().to_int()}`, m_blk, [sx, 0.0, h - 18.0], 46.0, 76.0, 44.0, 4.0));
            m.add(rod(`stay_${sx.round().to_int()}`, m_fr, [sx, -spread * 0.32, h * 0.34], [sx, spread * 0.32, h * 0.34], 10.0, 6));
        }
        // Twin horizontal striped rails
        for bz in [h * 0.36, h * 0.78] {
            let fy = spread * 0.5 * (1.0 - bz / h) + 26.0;
            m.add(hw::bevel_box(`board_${bz.round().to_int()}`, m_wht, [0.0, -fy, bz], bw, 28.0, 180.0, 3.0));
            if stripes {
                let n_str = 6;
                let sw = bw / n_str.to_float();
                for k in 0..n_str {
                    if k % 2 == 0 {
                        let kx = -bw * 0.5 + (k.to_float() + 0.5) * sw;
                        m.add(n::crate(`str_${bz.round().to_int()}_${k}`, m_org, [kx, -fy - 14.0, bz], sw * 0.62, 6.0, 170.0));
                    }
                }
            }
            if dl >= 1 {
                for sx in [-bw * 0.36, bw * 0.36] {
                    m.add(hw::bolt_washer(`board_b_${bz.round().to_int()}_${sx.round().to_int()}`, n::bright(), [sx, -fy - 14.0, bz], [0.0, -1.0, 0.0], 14.0, 10.0));
                }
            }
        }
        m.port("left", [-bw * 0.5, 0.0, h * 0.55], [-1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: 220.0, gender: "sym", radius: 40.0 });
        m.port("right", [bw * 0.5, 0.0, h * 0.55], [1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: 220.0, gender: "sym", radius: 40.0 });
        m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, h], [bw * 0.8, 120.0]);
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [bw, spread]);
        m.report("barrier_block", #{ style: st, length: bw, height: h });
    }
    m
}
