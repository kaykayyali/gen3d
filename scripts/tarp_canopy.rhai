// Canvas field A-frame survival tent, 4-pole camp awning canopy, or lean-to tarp with catenary sag,
// brass grommets, and angled guy ropes with steel stakes. Uses pure-Rust K8 `drape_canopy` / `drape_sheet`.
import "_works" as n;
import "_standards" as std;

fn help() {
    #{ role: "sub_assembly",
       makes: "a canvas A-frame survival tent, 4-pole camp awning canopy, or lean-to tarp with catenary sag, grommets, guy ropes, and stakes",
       fits: #{ kind: "canopy", min: [1200, 1200, 900], max: [6600, 6600, 3500], styles: ["industrial", "old works"], ports: ["pole_fl", "pole_fr", "pole_bl", "pole_br"] },
       units: "mm",
       fields: #{
           style: "a_frame_tent, pole_awning, or lean_to (a_frame_tent)",
           size: "[width, depth, height] in mm, 1200..6000 x 1200..6000 x 900..3400 ([2200, 2400, 1450])",
           sag: "catenary canvas sag in mm, 15 to 200 (75)",
           guys: "true to add angled guy ropes and ground stakes (true)",
           paint: "optional canvas cloth paint override",
           trim: "optional pole wood/metal paint override"
       },
       places: #{ floor: "interior sheltered ground site at Z = 0", ridge_top: "top ridge line site" },
       example: #{ style: "a_frame_tent", size: [2200, 2400, 1450], sag: 75, guys: true } }
}

fn gable_grid(w, y, h, nu, nv) {
    let grid = [];
    for i in 0..nu {
        let u = i.to_float() / (nu - 1).to_float();
        let z = u * (h - 28.0);
        let hw = w * 0.5 * (1.0 - u * 0.94);
        let row = [];
        for j in 0..nv {
            let v = j.to_float() / (nv - 1).to_float();
            let x = -hw + 2.0 * hw * v;
            row.push([x, y, z]);
        }
        grid.push(row);
    }
    grid
}

fn make(s) {
    n::fields(s, ["style", "size", "sag", "guys", "paint", "trim"]);
    let st = n::opt(s, "style", "a_frame_tent");
    let sz = n::opt(s, "size", if st == "pole_awning" { [2800.0, 2400.0, 2100.0] } else { [2200.0, 2400.0, 1450.0] });
    let sag = n::opt(s, "sag", 75.0);
    let with_guys = if s.contains("guys") && s.guys != () { s.guys } else { true };
    if st != "a_frame_tent" && st != "pole_awning" && st != "lean_to" {
        throw `style must be a_frame_tent, pole_awning, or lean_to; not ${st}`;
    }
    let w = sz[0]; let d = sz[1]; let h = sz[2];
    if w < 1200.0 || w > 6000.0 || d < 1200.0 || d > 6000.0 || h < 900.0 || h > 3400.0 {
        throw `size must be 1200..6000 x 1200..6000 x 900..3400 mm, not ${w} x ${d} x ${h}`;
    }
    if sag < 15.0 || sag > 200.0 { throw `sag must be 15..200 mm, not ${sag}`; }

    let dl = detail_level();
    let nu = if dl >= 2 { 14 } else if dl == 1 { 9 } else { 5 };
    let nv = if dl >= 2 { 14 } else if dl == 1 { 9 } else { 5 };
    let t_cloth = 14.0;
    let m_canvas = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Tent_Canvas", [0.48, 0.44, 0.30], 0.0, 0.94, "cloth") };
    let m_pole = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { n::wood() };
    let m_rope = n::lagging();
    let m_stake = n::steel();
    let p_sides = if dl >= 2 { 12 } else { 8 };
    let m = model();

    let hw = w * 0.5;
    let hd = d * 0.5;
    let pole_r = std::style_scale(22.0, 1.15, 1.25);

    if st == "a_frame_tent" {
        // Front & rear vertical poles + horizontal ridgepole
        for py in [-hd * 0.96, hd * 0.96] {
            m.add(rod(`pole_${py.round().to_int()}`, m_pole, [0.0, py, 0.0], [0.0, py, h + 65.0], pole_r, p_sides));
        }
        m.add(rod("ridge_pole", m_pole, [0.0, -hd * 1.02, h - 18.0], [0.0, hd * 1.02, h - 18.0], pole_r * 0.92, p_sides));
        // Left & right sloped catenary roof canvas panels
        m.add(drape_canopy("roof_l", m_canvas, [[-hw, -hd, 14.0], [-hw, hd, 14.0], [0.0, hd, h], [0.0, -hd, h]], nu, nv, sag * 0.72, 12.0, t_cloth));
        m.add(drape_canopy("roof_r", m_canvas, [[0.0, -hd, h], [0.0, hd, h], [hw, hd, 14.0], [hw, -hd, 14.0]], nu, nv, sag * 0.72, 12.0, t_cloth));
        // Rear triangular gable canvas wall
        m.add(drape_sheet("rear_gable", m_canvas, gable_grid(w, hd - 10.0, h, nu, nv), t_cloth));
        // Parted front entry door flaps
        m.add(drape_canopy("flap_l", m_canvas, [[-hw * 0.96, -hd + 8.0, 16.0], [-hw * 0.24, -hd - 24.0, 16.0], [0.0, -hd + 10.0, h - 18.0], [-hw * 0.06, -hd + 10.0, h - 18.0]], if dl >= 1 { 7 } else { 4 }, if dl >= 1 { 7 } else { 4 }, sag * 0.28, 8.0, t_cloth));
        m.add(drape_canopy("flap_r", m_canvas, [[hw * 0.24, -hd - 24.0, 16.0], [hw * 0.96, -hd + 8.0, 16.0], [hw * 0.06, -hd + 10.0, h - 18.0], [0.0, -hd + 10.0, h - 18.0]], if dl >= 1 { 7 } else { 4 }, if dl >= 1 { 7 } else { 4 }, sag * 0.28, 8.0, t_cloth));
        if dl >= 1 {
            for gx in [-hw, hw] {
                for gy in [-hd, hd] {
                    m.add(n::band(`grommet_${gx.round().to_int()}_${gy.round().to_int()}`, n::brass(), [gx, gy, 8.0], [0.0, 0.0, 1.0], 8.0, 20.0, 0.0, 16.0, 10));
                }
            }
        }
        if with_guys {
            for gx in [-1.0, 1.0] {
                for gy in [-hd * 0.92, 0.0, hd * 0.92] {
                    let sx = gx * (hw + 420.0);
                    m.add(rod(`guy_${gx}_${gy.round().to_int()}`, m_rope, [gx * hw, gy, 18.0], [sx, gy, 42.0], 6.0, 6));
                    m.add(rod(`stake_${gx}_${gy.round().to_int()}`, m_stake, [sx, gy, 0.0], [sx + gx * 45.0, gy, 120.0], 10.0, 6));
                }
            }
        }
    } else if st == "pole_awning" {
        for gx in [-1.0, 1.0] {
            for gy in [-1.0, 1.0] {
                let px = gx * hw * 0.96;
                let py = gy * hd * 0.96;
                m.add(rod(`corner_pole_${gx}_${gy}`, m_pole, [px, py, 0.0], [px, py, h + 75.0], pole_r, p_sides));
                if dl >= 1 {
                    m.add(n::band(`grom_${gx}_${gy}`, n::brass(), [px, py, h - 18.0], [0.0, 0.0, 1.0], pole_r * 0.85, pole_r * 1.45, 0.0, 24.0, 10));
                }
                if with_guys {
                    let sx = gx * (hw + 480.0);
                    let sy = gy * (hd + 480.0);
                    m.add(rod(`guy_${gx}_${gy}`, m_rope, [px, py, h - 12.0], [sx, sy, 36.0], 6.5, 6));
                    m.add(rod(`stake_${gx}_${gy}`, m_stake, [sx, sy, 0.0], [sx + gx * 55.0, sy + gy * 55.0, 140.0], 11.0, 6));
                }
            }
        }
        m.add(drape_canopy("awning_tarp", m_canvas, [[-hw, -hd, h], [hw, -hd, h], [hw, hd, h], [-hw, hd, h]], nu, nv, sag, 14.0, t_cloth));
    } else {
        // lean_to
        let low_h = n::hi(420.0, h * 0.34);
        for gx in [-1.0, 1.0] {
            m.add(rod(`front_pole_${gx}`, m_pole, [gx * hw * 0.96, -hd * 0.96, 0.0], [gx * hw * 0.96, -hd * 0.96, h + 60.0], pole_r, p_sides));
            m.add(rod(`rear_pole_${gx}`, m_pole, [gx * hw * 0.96, hd * 0.96, 0.0], [gx * hw * 0.96, hd * 0.96, low_h + 45.0], pole_r * 0.88, p_sides));
            if with_guys {
                let sx = gx * (hw + 420.0);
                m.add(rod(`guy_f_${gx}`, m_rope, [gx * hw * 0.96, -hd * 0.96, h - 10.0], [sx, -hd - 400.0, 36.0], 6.0, 6));
                m.add(rod(`stake_f_${gx}`, m_stake, [sx, -hd - 400.0, 0.0], [sx + gx * 45.0, -hd - 430.0, 130.0], 10.0, 6));
            }
        }
        m.add(rod("front_bar", m_pole, [-hw * 1.02, -hd * 0.96, h - 16.0], [hw * 1.02, -hd * 0.96, h - 16.0], pole_r * 0.86, p_sides));
        m.add(drape_canopy("lean_tarp", m_canvas, [[-hw, -hd, h], [hw, -hd, h], [hw, hd, low_h], [-hw, hd, low_h]], nu, nv, sag, 14.0, t_cloth));
    }

    m.port("pole_fl", [-hw * 0.96, -hd * 0.96, 0.0], [0.0, 0.0, -1.0], #{ kind: "anchor_post", size: 44.0, gender: "male", radius: pole_r });
    m.port("pole_fr", [hw * 0.96, -hd * 0.96, 0.0], [0.0, 0.0, -1.0], #{ kind: "anchor_post", size: 44.0, gender: "male", radius: pole_r });
    m.port("pole_bl", [-hw * 0.96, hd * 0.96, 0.0], [0.0, 0.0, -1.0], #{ kind: "anchor_post", size: 44.0, gender: "male", radius: pole_r });
    m.port("pole_br", [hw * 0.96, hd * 0.96, 0.0], [0.0, 0.0, -1.0], #{ kind: "anchor_post", size: 44.0, gender: "male", radius: pole_r });
    m.site("floor", [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [w * 0.88, d * 0.88]);
    m.site("ridge_top", [0.0, 0.0, 1.0], [0.0, 0.0, h], [w * 0.4, d]);
    m.report("tarp_canopy", #{ style: st, size: sz, sag: sag, guys: with_guys });
    m
}
