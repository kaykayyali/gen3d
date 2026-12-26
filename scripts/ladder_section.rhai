// Reusable OSHA-proportioned fixed steel access ladder with wall tie brackets and optional safety hoop cage.
// Wall-contact plane sits at Y = 0 (back site faces +Y); ladder rails stand off toward -Y at Y = -standoff.
// Spans Z = 0..height, X = [-width/2..+width/2].
import "_works" as n;
import "_standards" as std;

fn help() {
    #{ role: "sub_assembly",
       makes: "a reusable fixed steel access ladder with standoff wall tie brackets and optional OSHA hoop safety cage",
       fits: #{ kind: "ladder", min: [350, 90, 900], max: [850, 900, 8600], styles: ["industrial", "old works"], ports: ["base", "top"] },
       units: "mm",
       fields: #{
           height: "ladder height in mm, 900 to 8000 (3600)",
           width: "rail-to-rail centerline width in mm, 350 to 620 (420)",
           standoff: "distance from wall plane Y = 0 to rail centerline in mm, 90 to 280 (170)",
           rung_pitch: "vertical rung spacing in mm, 240 to 340 (300)",
           cage: "true to add OSHA safety hoop cage above 2150 mm when height >= 2600 (false)",
           ties: "explicit array of bracket Z heights (or omit/0 for automatic spacing)",
           paint: "paint of side rails, tie brackets and cage (steel)",
           rungs: "paint of ladder rungs (bright)"
       },
       places: #{ back: "wall contact plane at Y = 0 facing +Y" },
       example: #{ height: 3600, width: 420, standoff: 170, rung_pitch: 300, cage: false, paint: "steel", rungs: "bright" } }
}

fn make(s) {
    n::fields(s, ["height", "width", "standoff", "rung_pitch", "cage", "ties", "paint", "rungs"]);
    let h = n::opt(s, "height", 3600.0);
    let w = n::opt(s, "width", std::ladder_width());
    let so = n::opt(s, "standoff", std::ladder_standoff());
    let rp = n::opt(s, "rung_pitch", std::ladder_rung_pitch());
    if h < 900.0 || h > 8000.0 { throw `height must be 900..8000 mm, not ${h}`; }
    if w < 350.0 || w > 620.0 { throw `width must be 350..620 mm, not ${w}`; }
    if so < 90.0 || so > 280.0 { throw `standoff must be 90..280 mm, not ${so}`; }
    if rp < 240.0 || rp > 340.0 { throw `rung_pitch must be 240..340 mm, not ${rp}`; }
    let has_cage = if s.contains("cage") && s.cage != () { s.cage } else { false };

    let mp = n::paint(n::opt(s, "paint", "steel"));
    let mr = n::paint(n::opt(s, "rungs", "bright"));
    let rail_r = std::style_scale(18.0, 1.15, 1.3);
    let rung_r = std::style_scale(12.0, 1.15, 1.3);
    let hw = w / 2.0;
    let ly = -so;

    let m = model();

    // ---- 1. Twin side rails (left built, right mirrored)
    let rail_l = rod("rail_l", mp, [-hw, ly, 0.0], [-hw, ly, h], rail_r, 8);
    m.add(rail_l);
    m.add(rail_l.mirrored([1.0, 0.0, 0.0]).named("rail_r"));

    // ---- 2. Rung array spanning rail-to-rail (embedded inside rails)
    let n_rungs = ((h - 120.0) / rp).floor().to_int();
    if n_rungs < 2 { n_rungs = 2; }
    for i in 1..=n_rungs {
        let rz = rp * i.to_float();
        if rz <= h - 90.0 {
            m.add(rod(`rung_${i}`, mr, [-hw, ly, rz], [hw, ly, rz], rung_r, 6));
        }
    }

    // ---- 3. Standoff wall tie brackets (from rail Y = -so back to wall Y = +2 mm for flush contact)
    let tie_zs = [];
    if s.contains("ties") && type_of(s.ties) == "array" && s.ties.len() > 0 {
        for tz in s.ties { tie_zs.push(num(tz)); }
    } else {
        let span = h - 320.0;
        let nt = (span / 1400.0).ceiling().to_int() + 1;
        if nt < 2 { nt = 2; }
        for i in 0..nt {
            tie_zs.push(240.0 + span * i.to_float() / (nt - 1).to_float());
        }
    }
    let tie_t = std::style_scale(28.0, 1.15, 1.3);
    for (tz, ti) in tie_zs {
        let cz = if tz < 40.0 { 40.0 } else if tz > h - 40.0 { h - 40.0 } else { tz };
        let t_l = n::crate(`tie_l_${ti}`, mp, [-hw, (ly + 4.0) / 2.0, cz], tie_t, so + 4.0, 34.0);
        m.add(t_l);
        m.add(t_l.mirrored([1.0, 0.0, 0.0]).named(`tie_r_${ti}`));
    }

    // ---- 4. Optional OSHA hoop safety cage (starts at 2150 mm above base when height >= 2600)
    if has_cage && h >= 2600.0 {
        let z0 = std::ladder_cage_start();
        let z1 = h + 260.0;
        let cage_r = n::hi(340.0, hw + 130.0);
        let n_hoops = ((z1 - z0) / 720.0).ceiling().to_int() + 1;
        if n_hoops < 2 { n_hoops = 2; }
        let segs = 12;
        for hi in 0..n_hoops {
            let hz = z0 + (z1 - z0) * hi.to_float() / (n_hoops - 1).to_float();
            // Smooth semicircular arc sweeping behind the climber, joined to rails by straight tie rods (no sharp tube kink)
            let pts = [];
            for k in 0..=segs {
                let a = -PI() * k.to_float() / segs.to_float();
                let hx = cage_r * a.cos();
                let hy = ly + cage_r * a.sin();
                pts.push([hx, hy, hz]);
            }
            m.add(tube(`cage_hoop_arc_${hi}`, mp, pts, 11.0, 6));
            m.add(rod(`cage_hoop_l_${hi}`, mp, [-hw, ly, hz], [-cage_r, ly, hz], 11.0, 6));
            m.add(rod(`cage_hoop_r_${hi}`, mp, [hw, ly, hz], [cage_r, ly, hz], 11.0, 6));
        }
        // Five vertical flat-bar cage straps welding all hoops together
        for deg in [-150.0, -120.0, -90.0, -60.0, -30.0] {
            let a = deg * PI() / 180.0;
            let sx = cage_r * a.cos();
            let sy = ly + cage_r * a.sin();
            m.add(rod(`cage_bar_${deg.round().to_int()}`, mp, [sx, sy, z0 - 2.0], [sx, sy, z1 + 2.0], 10.0, 6));
        }
        // If cage tops out above rail height, extend rails up to anchor the top hoop tie rods cleanly
        if z1 > h {
            let ext_l = rod("rail_ext_l", mp, [-hw, ly, h - 10.0], [-hw, ly, z1 + 12.0], rail_r, 8);
            m.add(ext_l);
            m.add(ext_l.mirrored([1.0, 0.0, 0.0]).named("rail_ext_r"));
        }
    }

    m.site("back", [0.0, 1.0, 0.0], [0.0, 0.0, h / 2.0], [w, h]);
    m.port("base", [0.0, ly, 0.0], [0.0, 0.0, -1.0], #{ kind: "ladder_end", size: w, gender: "male", radius: rail_r });
    m.port("top", [0.0, ly, h], [0.0, 0.0, 1.0], #{ kind: "ladder_end", size: w, gender: "female", radius: rail_r });
    m.report("ladder_section", #{ height: h, width: w, standoff: so, cage: has_cage && h >= 2600.0 });
    m
}
