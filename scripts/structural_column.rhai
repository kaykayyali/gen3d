// Reusable structural load-bearing column (ibeam, box, round or timber) with optional bolted baseplate and top cap plate.
// Stands upright along +Z from Z = 0 to Z = height, centered on (0, 0).
import "_works" as n;
import "_arch" as arch;
import "_standards" as std;

fn help() {
    #{ role: "sub_assembly",
       makes: "a reusable structural column (I-beam, box, round or timber) with optional bolted baseplate and top cap plate",
       fits: #{ kind: "column", min: [80, 80, 600], max: [520, 520, 8000], styles: ["industrial", "old works"], ports: ["bottom", "top"] },
       units: "mm",
       fields: #{
           height: "total column height Z = 0..height in mm, 600 to 8000 (3440)",
           section: "ibeam, box, round or timber (ibeam)",
           width: "flange / section width along X in mm, 80 to 450 (180)",
           depth: "section depth along Y in mm, 80 to 450 (240)",
           baseplate: "true to add bolted baseplate at Z = 0..26 (true)",
           cap: "true to add top cap plate at Z = height-22..height (false)",
           bolts: "true to add 4 corner anchor bolt heads on baseplate (true)",
           paint: "paint of column and plates (steel)",
           trim: "paint of anchor bolts (bright)"
       },
       places: #{
           front: "exterior face facing -Y",
           back: "rear face facing +Y",
           left: "left face facing -X",
           right: "right face facing +X"
       },
       example: #{ height: 3440, section: "ibeam", width: 180, depth: 240, baseplate: true, cap: false, bolts: true, paint: "steel" } }
}

fn make(s) {
    n::fields(s, ["height", "section", "width", "depth", "baseplate", "cap", "bolts", "paint", "trim"]);
    let h = n::opt(s, "height", 3440.0);
    let sec = n::opt(s, "section", "ibeam");
    if sec != "ibeam" && sec != "box" && sec != "round" && sec != "timber" {
        throw `section must be ibeam, box, round or timber, not ${sec}`;
    }
    let w = n::opt(s, "width", 180.0);
    let d = n::opt(s, "depth", 240.0);
    if h < 600.0 || h > 8000.0 { throw `height must be 600..8000 mm, not ${h}`; }
    if w < 80.0 || w > 450.0 || d < 80.0 || d > 450.0 { throw `width/depth must be 80..450 mm, not ${w} x ${d}`; }
    let has_bp = if s.contains("baseplate") && s.baseplate != () { s.baseplate } else { true };
    let has_cap = if s.contains("cap") && s.cap != () { s.cap } else { false };
    let has_bolts = if s.contains("bolts") && s.bolts != () { s.bolts } else { true };

    let def_paint = if sec == "timber" { "wood" } else { "steel" };
    let mp = n::paint(n::opt(s, "paint", def_paint));
    let mplate = if sec == "timber" { n::steel() } else { mp };
    let bs = n::paint(n::opt(s, "trim", "bright"));

    let bp_h = if has_bp { 26.0 } else { 0.0 };
    let cap_h = if has_cap { 22.0 } else { 0.0 };
    let sz0 = if has_bp { bp_h - 4.0 } else { 0.0 };
    let sz1 = if has_cap { h - cap_h + 4.0 } else { h };
    let sh = sz1 - sz0;
    let m = model();

    // ---- 1. Column shaft (embeds 4 mm into baseplate/cap for tight CSG union)
    if sec == "ibeam" {
        let tf = n::hi(10.0, n::lo(w, d) * 0.09);
        let tw = n::hi(8.0, n::lo(w, d) * 0.065);
        let prof = arch::column_ibeam_section(w, d, tf, tw);
        m.add(profile_sweep("shaft", mp, prof, [[0.0, 0.0, sz0], [0.0, 0.0, sz1]], false));
    } else if sec == "box" || sec == "timber" {
        m.add(n::crate("shaft", mp, [0.0, 0.0, (sz0 + sz1) / 2.0], w, d, sh));
    } else {
        let r = n::lo(w, d) / 2.0;
        m.add(rod("shaft", mp, [0.0, 0.0, sz0], [0.0, 0.0, sz1], r, std::circle_sides(r)));
    }

    // ---- 2. Optional baseplate + corner anchor bolts (strictly seated onto plate corners)
    if has_bp {
        let pad = std::style_scale(60.0, 1.15, 1.25);
        let bpw = w + pad;
        let bpd = d + pad;
        m.add(n::crate("baseplate", mplate, [0.0, 0.0, bp_h / 2.0], bpw, bpd, bp_h));
        if has_bolts {
            let bx = w / 2.0 + pad * 0.28;
            let by = d / 2.0 + pad * 0.28;
            if sec == "ibeam" {
                // Keep bolts cleanly proud outside the flanges along Y and near flange tips along X
                m.add(n::corners("base_bolt", bs, [0.0, 0.0, bp_h], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], w - 28.0, d + 32.0, 22.0, 14.0));
            } else {
                m.add(n::corners("base_bolt", bs, [0.0, 0.0, bp_h], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], 2.0 * bx, 2.0 * by, 22.0, 14.0));
            }
        }
    }

    // ---- 3. Optional top cap plate
    if has_cap {
        let pad = 44.0;
        m.add(n::crate("cap_plate", mplate, [0.0, 0.0, h - cap_h / 2.0], w + pad, d + pad, cap_h));
    }

    let eff_r = n::lo(w, d) / 2.0;
    let face_y = if sec == "round" { eff_r } else { d / 2.0 };
    let face_x = if sec == "round" { eff_r } else { w / 2.0 };
    m.site("front", [0.0, -1.0, 0.0], [0.0, -face_y, h / 2.0], [w, sh]);
    m.site("back", [0.0, 1.0, 0.0], [0.0, face_y, h / 2.0], [w, sh]);
    m.site("left", [-1.0, 0.0, 0.0], [-face_x, 0.0, h / 2.0], [d, sh]);
    m.site("right", [1.0, 0.0, 0.0], [face_x, 0.0, h / 2.0], [d, sh]);
    m.port("bottom", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], #{ kind: "structural_column", size: w, gender: "male", radius: eff_r });
    m.port("top", [0.0, 0.0, h], [0.0, 0.0, 1.0], #{ kind: "structural_column", size: w, gender: "female", radius: eff_r });
    m.report("structural_column", #{ height: h, section: sec, width: w, depth: d, baseplate: has_bp, cap: has_cap });
    m
}
