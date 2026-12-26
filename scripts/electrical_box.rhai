// Reusable cast NEMA electrical junction, disconnect or switch box with lid fasteners, optional side lever and conduit glands.
// Back mounting plane sits at Z = 0 facing -Z; enclosure protrudes along +Z.
// Width along X [-w/2..+w/2], height along Y [-h/2..+h/2].
import "_works" as n;
import "_standards" as std;

fn help() {
    #{ role: "sub_assembly",
       makes: "a reusable cast NEMA electrical junction, disconnect or switch box with lid screws, optional side lever and conduit gland ports",
       fits: #{ kind: "electrical_box", min: [90, 110, 48], max: [500, 650, 220], styles: ["industrial", "old works"], ports: ["conduit_bottom", "conduit_top"] },
       units: "mm",
       fields: #{
           size: "[width X, height Y, depth Z] in mm ([130, 165, 74])",
           style: "junction, disconnect or switch (junction)",
           lever: "true to add side disconnect operating lever on +X face (true for disconnect, false otherwise)",
           glands: "conduit gland placement: bottom, top, both or none (both)",
           paint: "paint of enclosure body (iron)",
           trim: "paint of screws and conduit glands (bright)"
       },
       places: #{
           back: "back mounting plane at Z = 0 facing -Z",
           front: "front cover face at Z = depth facing +Z"
       },
       example: #{ size: [150, 195, 68], style: "disconnect", lever: true, glands: "bottom", paint: "steel", trim: "bright" } }
}

fn make(s) {
    n::fields(s, ["size", "style", "lever", "glands", "paint", "trim"]);
    let sz = if s.contains("size") && s.size != () { s.size.map(|x| num(x)) } else { [130.0, 165.0, 74.0] };
    if sz.len() != 3 { throw `size must be [width, height, depth] in mm, not ${sz}`; }
    let w = sz[0]; let h = sz[1]; let d = sz[2];
    if w < 90.0 || w > 500.0 || h < 110.0 || h > 650.0 || d < 48.0 || d > 220.0 {
        throw `electrical_box expects size 90..500 x 110..650 x 48..220 mm, not ${sz}`;
    }
    let st = n::opt(s, "style", "junction");
    if st != "junction" && st != "disconnect" && st != "switch" {
        throw `style must be junction, disconnect or switch, not ${st}`;
    }
    let has_lever = if s.contains("lever") && s.lever != () { s.lever } else { st == "disconnect" };
    let glands = n::opt(s, "glands", "both");
    if glands != "bottom" && glands != "top" && glands != "both" && glands != "none" {
        throw `glands must be bottom, top, both or none, not ${glands}`;
    }

    let mp = n::paint(n::opt(s, "paint", if st == "junction" { "iron" } else { "steel" }));
    let bs = n::paint(n::opt(s, "trim", "bright"));
    let ir = n::iron();

    let m = model();

    // ---- 1. Beveled cast enclosure body resting on Z = 0..d
    let body_d = d - 8.0;
    m.add(n::cast("body", mp, [0.0, 0.0, body_d / 2.0], w, h, body_d, 6.0));
    // Raised cover lid + 4 corner hex fasteners
    m.add(n::crate("lid", mp, [0.0, 0.0, body_d + 4.0], w - 12.0, h - 12.0, 8.0));
    m.add(n::corners("lid_bolt", bs, [0.0, 0.0, d], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], w - 34.0, h - 34.0, std::style_scale(14.0, 1.15, 1.3), 6.0));

    // ---- 2. Style-specific face / side operating hardware
    if has_lever {
        let ly = h * 0.14;
        let lz = d * 0.62;
        m.add(rod("lever_hub", ir, [w / 2.0 - 4.0, ly, lz], [w / 2.0 + 18.0, ly, lz], 11.0, 8));
        m.add(rod("lever_arm", ir, [w / 2.0 + 14.0, ly, lz], [w / 2.0 + 26.0, ly + 42.0, lz + 26.0], 7.0, 6));
    }
    if st == "switch" {
        m.add(n::crate("switch_bezel", ir, [0.0, 0.0, d + 4.0], w * 0.34, h * 0.32, 8.0));
        m.add(rod("switch_toggle", n::oxblood(), [0.0, -h * 0.04, d + 6.0], [0.0, h * 0.08, d + 28.0], 7.0, 6));
    }

    // ---- 3. Conduit gland collars at bottom (-Y) / top (+Y)
    let gr = std::style_scale(16.0, 1.1, 1.25);
    let gl = 16.0;
    if glands == "bottom" || glands == "both" {
        m.add(rod("gland_bottom", bs, [0.0, -h / 2.0 + 4.0, body_d * 0.50], [0.0, -h / 2.0 - gl, body_d * 0.50], gr, 8));
    }
    if glands == "top" || glands == "both" {
        m.add(rod("gland_top", bs, [0.0, h / 2.0 - 4.0, body_d * 0.50], [0.0, h / 2.0 + gl, body_d * 0.50], gr, 8));
    }

    m.site("back", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [w, h]);
    m.site("front", [0.0, 0.0, 1.0], [0.0, 0.0, d], [w - 16.0, h - 16.0]);
    m.port("conduit_bottom", [0.0, -h / 2.0 - if glands == "bottom" || glands == "both" { gl } else { 0.0 }, body_d * 0.50], [0.0, -1.0, 0.0], #{ kind: "conduit", size: 25.0, gender: "female", radius: 12.5 });
    m.port("conduit_top", [0.0, h / 2.0 + if glands == "top" || glands == "both" { gl } else { 0.0 }, body_d * 0.50], [0.0, 1.0, 0.0], #{ kind: "conduit", size: 25.0, gender: "female", radius: 12.5 });
    m.report("electrical_box", #{ width: w, height: h, depth: d, style: st, lever: has_lever, glands: glands });
    m
}
