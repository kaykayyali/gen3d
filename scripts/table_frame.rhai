// Structural steel-and-timber leg-and-apron frame for workbenches, rolling carts, and scaffolds.
// Features corner gusset plates with bolts, lower H-stretchers, optional lower shelf, leveling feet /
// baseplates / caster sockets, and 4 bottom `caster_mount` Ports accepting `caster_wheel`.
// Bottom rests at Z = 0, top apron/frame rim sits at Z = height.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a structural steel-and-timber leg-and-apron frame for workbenches, carts or scaffolds with bolted corner gussets, stretchers, optional shelf and 4 caster_mount leg ports",
       fits: #{ kind: "table_frame", min: [550, 380, 380], max: [3300, 1700, 2500], styles: ["industrial", "old works"], ports: ["leg_fl", "leg_fr", "leg_bl", "leg_br"] },
       units: "mm",
       fields: #{
           size: "[width X, depth Y, height Z] in mm ([1600, 800, 860])",
           style: "workbench, cart, or scaffold (workbench)",
           feet: "leveling, plate, or socket (leveling)",
           shelf_h: "height of optional lower shelf in mm (0 for none, 120..height-180)",
           paint: "paint of steel legs, gussets and stretchers (steel)",
           trim: "paint of upper apron rails and shelf deck (wood)"
       },
       places: #{
           top: "flat table_top mounting site at Z = height",
           lower_shelf: "lower shelf cargo site when shelf_h > 0"
       },
       example: #{ size: [1600, 800, 860], style: "workbench", feet: "leveling", shelf_h: 220, paint: "steel", trim: "wood" } }
}

fn make(s) {
    n::fields(s, ["size", "style", "feet", "shelf_h", "paint", "trim"]);
    let sz = if s.contains("size") && s.size != () { s.size.map(|x| num(x)) } else { [1600.0, 800.0, 860.0] };
    if sz.len() != 3 { throw `size must be [width, depth, height] in mm, not ${sz}`; }
    let w = sz[0]; let d = sz[1]; let h = sz[2];
    if w < 600.0 || w > 3200.0 || d < 400.0 || d > 1600.0 || h < 400.0 || h > 2400.0 {
        throw `size must be 600..3200 x 400..1600 x 400..2400 mm, not ${sz}`;
    }
    let style_k = n::opt(s, "style", "workbench");
    let feet_k = n::opt(s, "feet", "leveling");
    let shelf_h = n::opt(s, "shelf_h", 0.0);
    if style_k != "workbench" && style_k != "cart" && style_k != "scaffold" { throw `style must be workbench, cart, or scaffold; not ${style_k}`; }
    if feet_k != "leveling" && feet_k != "plate" && feet_k != "socket" { throw `feet must be leveling, plate, or socket; not ${feet_k}`; }
    if shelf_h != 0.0 && (shelf_h < 120.0 || shelf_h > h - 180.0) { throw `shelf_h must be 0 or 120..${h - 180.0}, not ${shelf_h}`; }

    let mp = n::paint(n::opt(s, "paint", "steel"));
    let mt = n::paint(n::opt(s, "trim", if style_k == "workbench" { "wood" } else { "steel" }));
    let bs = n::bright();
    let dl = detail_level();

    let leg_w = std::style_scale(if style_k == "scaffold" { 52.0 } else { 64.0 }, 1.12, 1.22);
    let lx = w * 0.5 - leg_w * 0.5;
    let ly = d * 0.5 - leg_w * 0.5;
    let foot_h = if feet_k == "leveling" { 42.0 } else if feet_k == "plate" { 18.0 } else { 0.0 };
    let apron_h = n::lo(108.0, h * 0.16);
    let apron_t = if style_k == "workbench" { 42.0 } else { 32.0 };
    let m = model();

    // ---- 1. Four vertical legs + feet/baseplates/caster sockets
    for gx in [-1.0, 1.0] {
        for gy in [-1.0, 1.0] {
            let px = gx * lx; let py = gy * ly;
            if style_k == "scaffold" {
                let lsides = if dl >= 2 { 16 } else { 10 };
                m.add(rod(`leg_${gx}_${gy}`, mp, [px, py, foot_h], [px, py, h], leg_w * 0.5, lsides));
            } else if dl >= 1 {
                m.add(hw::bevel_box(`leg_${gx}_${gy}`, mp, [px, py, foot_h + (h - foot_h) * 0.5], leg_w, leg_w, h - foot_h, 3.0));
            } else {
                m.add(n::crate(`leg_${gx}_${gy}`, mp, [px, py, foot_h + (h - foot_h) * 0.5], leg_w, leg_w, h - foot_h));
            }
            if feet_k == "leveling" {
                let fs = if dl >= 2 { 16 } else { 10 };
                m.add(n::drum(`pad_${gx}_${gy}`, n::rubber(), [px, py, 0.0], [0.0, 0.0, 1.0], leg_w * 0.62, 0.0, 14.0, fs));
                m.add(rod(`stem_${gx}_${gy}`, bs, [px, py, 12.0], [px, py, foot_h + 2.0], leg_w * 0.18, if dl >= 2 { 12 } else { 6 }));
                if dl >= 1 {
                    m.add(n::hex(`l_nut_${gx}_${gy}`, bs, [px, py, foot_h - 14.0], [0.0, 0.0, 1.0], leg_w * 0.44, 10.0));
                }
            } else if feet_k == "plate" {
                if dl >= 1 {
                    m.add(hw::bevel_box(`fp_${gx}_${gy}`, mp, [px, py, 9.0], leg_w + 48.0, leg_w + 48.0, 18.0, 2.5));
                    for bx in [-1.0, 1.0] {
                        for by in [-1.0, 1.0] {
                            m.add(hw::bolt_washer(`fpb_${gx}_${gy}_${bx}_${by}`, bs, [px + bx * (leg_w * 0.5 + 10.0), py + by * (leg_w * 0.5 + 10.0), 18.0], [0.0, 0.0, 1.0], 12.0, 7.0));
                        }
                    }
                } else {
                    m.add(n::crate(`fp_${gx}_${gy}`, mp, [px, py, 9.0], leg_w + 44.0, leg_w + 44.0, 18.0));
                }
            }
        }
    }

    // ---- 2. Upper perimeter apron rails (front/back along X, left/right along Y) + bolted corner gusset plates
    let az = h - apron_h * 0.5;
    for gy in [-1.0, 1.0] {
        let py = gy * ly;
        if dl >= 1 {
            m.add(hw::bevel_box(`apron_x_${gy}`, mt, [0.0, py, az], w - leg_w * 0.8, apron_t, apron_h, 3.0));
        } else {
            m.add(n::crate(`apron_x_${gy}`, mt, [0.0, py, az], w - leg_w * 0.8, apron_t, apron_h));
        }
    }
    for gx in [-1.0, 1.0] {
        let px = gx * lx;
        if dl >= 1 {
            m.add(hw::bevel_box(`apron_y_${gx}`, mt, [px, 0.0, az], apron_t, d - leg_w * 0.8, apron_h, 3.0));
        } else {
            m.add(n::crate(`apron_y_${gx}`, mt, [px, 0.0, az], apron_t, d - leg_w * 0.8, apron_h));
        }
    }
    // Corner gusset plates bracing apron joints onto legs
    let gw = n::lo(115.0, w * 0.14);
    let gh = apron_h + n::lo(52.0, h * 0.08);
    for gx in [-1.0, 1.0] {
        for gy in [-1.0, 1.0] {
            let cx = gx * (w * 0.5 - gw * 0.48);
            let cy = gy * (d * 0.5 + 3.0);
            if dl >= 1 {
                m.add(hw::bevel_box(`gus_x_${gx}_${gy}`, mp, [cx, cy, h - gh * 0.5], gw, 12.0, gh, 2.5));
                for (bx, bxi) in [-0.28, 0.28] {
                    m.add(hw::bolt_washer(`gusb_${gx}_${gy}_${bxi}`, bs, [cx + gx * gw * bx, gy * (d * 0.5 + 9.0), h - gh * 0.34], [0.0, gy, 0.0], 13.0, 7.0));
                }
            } else {
                m.add(n::crate(`gus_x_${gx}_${gy}`, mp, [cx, cy, h - gh * 0.5], gw, 10.0, gh));
            }
        }
    }

    // ---- 3. Lower H-stretcher rails (side bars + center longitudinal bar) + optional lower shelf deck
    let sz_r = if shelf_h > 0.0 { shelf_h } else { n::hi(foot_h + 150.0, h * 0.24) };
    let str_h = 46.0;
    for gx in [-1.0, 1.0] {
        if dl >= 1 {
            m.add(hw::bevel_box(`str_y_${gx}`, mp, [gx * lx, 0.0, sz_r], 38.0, d - leg_w * 0.5, str_h, 2.5));
        } else {
            m.add(n::crate(`str_y_${gx}`, mp, [gx * lx, 0.0, sz_r], 38.0, d - leg_w * 0.5, str_h));
        }
    }
    if dl >= 1 {
        m.add(hw::bevel_box("str_mid_x", mp, [0.0, 0.0, sz_r], w - leg_w * 0.5, 42.0, str_h, 2.5));
    } else {
        m.add(n::crate("str_mid_x", mp, [0.0, 0.0, sz_r], w - leg_w * 0.5, 42.0, str_h));
    }
    // Scaffold diagonal X-bracing on back side
    if style_k == "scaffold" {
        m.add(rod("xbr_a", mp, [-lx, ly, sz_r], [lx, ly, h - apron_h], 14.0, 8));
        m.add(rod("xbr_b", mp, [lx, ly, sz_r], [-lx, ly, h - apron_h], 14.0, 8));
    }
    if shelf_h > 0.0 {
        let sh_t = 24.0;
        if dl >= 1 {
            m.add(hw::bevel_box("lower_shelf_deck", mt, [0.0, 0.0, sz_r + str_h * 0.5 + sh_t * 0.5 - 2.0], w - 16.0, d - 16.0, sh_t, 2.5));
        } else {
            m.add(n::crate("lower_shelf_deck", mt, [0.0, 0.0, sz_r + str_h * 0.5 + sh_t * 0.5 - 2.0], w - 16.0, d - 16.0, sh_t));
        }
        m.site("lower_shelf", [0.0, 0.0, 1.0], [0.0, 0.0, sz_r + str_h * 0.5 + sh_t - 2.0], [w - 80.0, d - 80.0]);
    }

    m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, h], [w, d]);
    m.port("leg_fl", [-lx, -ly, 0.0], [0.0, 0.0, -1.0], #{ kind: "caster_mount", size: leg_w, gender: "female", radius: leg_w * 0.5 });
    m.port("leg_fr", [lx, -ly, 0.0], [0.0, 0.0, -1.0], #{ kind: "caster_mount", size: leg_w, gender: "female", radius: leg_w * 0.5 });
    m.port("leg_bl", [-lx, ly, 0.0], [0.0, 0.0, -1.0], #{ kind: "caster_mount", size: leg_w, gender: "female", radius: leg_w * 0.5 });
    m.port("leg_br", [lx, ly, 0.0], [0.0, 0.0, -1.0], #{ kind: "caster_mount", size: leg_w, gender: "female", radius: leg_w * 0.5 });
    m.report("table_frame", #{ size: [w, d, h], style: style_k, feet: feet_k, shelf_h: shelf_h });
    m
}
