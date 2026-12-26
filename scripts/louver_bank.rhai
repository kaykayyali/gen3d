// Reusable framed or tie-barred rain-shedding louver vent bank.
// Back mounting plane sits at Z = 0 facing -Z; angled slats protrude along +Z.
// Width along X [-w/2..+w/2], height along Y [-h/2..+h/2].
import "_works" as n;
import "_standards" as std;

fn help() {
    #{ role: "sub_assembly",
       makes: "a reusable framed or tie-barred angled louver vent panel for HVAC cabinets, mechanical walls, lockers and generator enclosures",
       fits: #{ kind: "vent", min: [300, 200, 20], max: [2400, 1600, 100], styles: ["industrial", "old works"], ports: ["mount"] },
       units: "mm",
       fields: #{
           size: "[width X, height Y] in mm ([960, 560])",
           depth: "frame/slat projection depth in mm, 20 to 80 (32)",
           slats: "number of slats (0 for style-aware auto, or 3 to 20)",
           angle: "slat rain-shed pitch angle in degrees, 15 to 55 (26)",
           framed: "true for perimeter steel frame, false for open slats with rear tie-bars (true)",
           paint: "paint of louver slats (steel)",
           trim: "paint of perimeter frame or rear tie-bars (iron)"
       },
       places: #{ back: "back mounting plane at Z = 0 facing -Z" },
       example: #{ size: [960, 560], depth: 32, angle: 26, framed: true, paint: "steel", trim: "iron" } }
}

fn make(s) {
    n::fields(s, ["size", "depth", "slats", "angle", "framed", "paint", "trim"]);
    let sz = if s.contains("size") && s.size != () { s.size.map(|x| num(x)) } else { [960.0, 560.0] };
    if sz.len() != 2 { throw `size must be [width, height] in mm, not ${sz}`; }
    let w = sz[0]; let h = sz[1];
    if w < 300.0 || w > 2400.0 || h < 200.0 || h > 1600.0 {
        throw `louver_bank expects size 300..2400 x 200..1600 mm, not ${sz}`;
    }
    let dep = n::opt(s, "depth", 32.0);
    if dep < 20.0 || dep > 80.0 { throw `depth must be 20..80 mm, not ${dep}`; }
    let ang = n::opt(s, "angle", 26.0);
    if ang < 15.0 || ang > 55.0 { throw `angle must be 15..55 degrees, not ${ang}`; }
    let framed = if s.contains("framed") && s.framed != () { s.framed } else { true };
    let req_slats = n::opt(s, "slats", 0.0).round().to_int();
    let n_slats = if req_slats == 0 {
        let base = std::style_count(10, 7, 5);
        let scaled = (base.to_float() * h / 560.0).round().to_int();
        if scaled < 3 { 3 } else if scaled > 20 { 20 } else { scaled }
    } else if req_slats < 3 || req_slats > 20 {
        throw `slats must be 0 (auto) or 3..20, not ${req_slats}`;
    } else {
        req_slats
    };

    let ms = n::paint(n::opt(s, "paint", "steel"));
    let mf = n::paint(n::opt(s, "trim", "iron"));
    let m = model();

    let ft = if framed { std::style_scale(22.0, 1.2, 1.4) } else { 0.0 };
    let inner_h = h - 2.0 * ft;
    let inner_w = w - 2.0 * ft;
    let slat_t = std::style_scale(10.0, 1.2, 1.35);
    let slat_d = dep * 0.92;
    let slat_w = if framed { inner_w + 16.0 } else { w };

    if framed {
        // Perimeter box channel frame sitting at Z = 0..dep
        m.add(n::crate("frame_bot", mf, [0.0, -h / 2.0 + ft / 2.0, dep / 2.0], w, ft, dep));
        m.add(n::crate("frame_top", mf, [0.0, h / 2.0 - ft / 2.0, dep / 2.0], w, ft, dep));
        m.add(n::crate("frame_l", mf, [-w / 2.0 + ft / 2.0, 0.0, dep / 2.0], ft, inner_h + 4.0, dep));
        m.add(n::crate("frame_r", mf, [w / 2.0 - ft / 2.0, 0.0, dep / 2.0], ft, inner_h + 4.0, dep));
    } else {
        // Twin recessed rear tie-bars anchoring every slat into one solid rig
        let bar_w = std::style_scale(18.0, 1.15, 1.35);
        for gx in [-1.0, 1.0] {
            m.add(n::crate(`tie_bar_${gx}`, mf, [gx * w * 0.34, 0.0, 5.0], bar_w, h - 10.0, 10.0));
        }
    }

    // Angled slats spanning X, tilted around X so rain sheds toward -Y (down) and +Z (out)
    let pitch_pad = slat_t * 1.1;
    let y0 = -inner_h / 2.0 + pitch_pad;
    let y1 = inner_h / 2.0 - pitch_pad;
    if y1 <= y0 + 10.0 {
        let slat = n::crate("slat_0", ms, [0.0, 0.0, dep * 0.50], slat_w, slat_t, slat_d)
            .turned([0.0, 0.0, dep * 0.50], [1.0, 0.0, 0.0], ang);
        m.add(slat);
    } else {
        for i in 0..n_slats {
            let sy = y0 + (y1 - y0) * i.to_float() / (n_slats - 1).to_float();
            // Center of slat at Z = dep * 0.45 so tilted rear edge reaches Z <= 4 mm (flush with tie-bars / mount plane)
            let scz = dep * 0.46;
            let slat = n::crate(`slat_${i}`, ms, [0.0, sy, scz], slat_w, slat_t, slat_d)
                .turned([0.0, sy, scz], [1.0, 0.0, 0.0], ang);
            m.add(slat);
        }
    }

    m.site("back", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [w, h]);
    m.port("mount", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], #{ kind: "surface_mount", size: w, gender: "male", radius: n::lo(w, h) / 2.0 });
    m.report("louver_bank", #{ width: w, height: h, depth: dep, slats: n_slats, framed: framed });
    m
}
