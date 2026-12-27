// Standard Euro 1200 x 800 x 144 mm forklift pallet skid (timber 9-block / stringer or ribbed galvanized steel).
// Lies flat on Z = 0, centered at (0, 0), fork pockets open along -Y/+Y.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a standard Euro timber or ribbed galvanized steel forklift pallet skid with fork entry pockets and stackable top deck site",
       fits: #{ kind: "pallet", min: [550, 550, 105], max: [2500, 1700, 220], styles: ["industrial", "old works"], ports: ["fork_front", "fork_back"] },
       units: "mm",
       fields: #{
           size: "[length X, width Y] in mm ([1200, 800])",
           height: "overall height Z in mm, 110 to 200 (144)",
           material: "timber or steel (timber)",
           runner: "block (9 spacer blocks) or stringer (3 continuous beams) (block)",
           paint: "optional paint override"
       },
       places: #{
           top: "flat cargo_deck top surface site at Z = height",
           base: "floor contact site at Z = 0 facing -Z"
       },
       example: #{ size: [1200, 800], height: 144, material: "timber", runner: "block" } }
}

fn make(s) {
    n::fields(s, ["size", "height", "material", "runner", "paint"]);
    let sz = if s.contains("size") && s.size != () { s.size.map(|x| num(x)) } else { [1200.0, 800.0] };
    if sz.len() != 2 { throw `size must be [length, width] in mm, not ${sz}`; }
    let lx = sz[0]; let wy = sz[1];
    let h = n::opt(s, "height", 144.0);
    let mat_k = n::opt(s, "material", "timber");
    let run_k = n::opt(s, "runner", "block");
    if lx < 600.0 || lx > 2400.0 || wy < 600.0 || wy > 1600.0 { throw `size must be 600..2400 x 600..1600 mm, not ${sz}`; }
    if h < 110.0 || h > 200.0 { throw `height must be 110..200 mm, not ${h}`; }
    if mat_k != "timber" && mat_k != "steel" { throw `material must be timber or steel, not ${mat_k}`; }
    if run_k != "block" && run_k != "stringer" { throw `runner must be block or stringer, not ${run_k}`; }

    let def_p = if mat_k == "steel" { "galv" } else { "wood" };
    let mp = n::paint(n::opt(s, "paint", def_p));
    let bs = n::bright();
    let dl = detail_level();

    let board_t = n::lo(22.0, h * 0.17);
    let mid_t = if run_k == "block" { board_t } else { 0.0 };
    let block_h = h - 2.0 * board_t - mid_t;
    let runner_w = n::lo(115.0, wy * 0.15);
    let y_off = wy * 0.5 - runner_w * 0.5;
    let m = model();

    // ---- 1. Bottom 3 deck runners (along X)
    for (gy, gi) in [-1.0, 0.0, 1.0] {
        let ry = gy * y_off;
        if dl >= 1 {
            m.add(hw::bevel_box(`bot_runner_${gi}`, mp, [0.0, ry, board_t * 0.5], lx, runner_w, board_t, 2.5));
        } else {
            m.add(n::crate(`bot_runner_${gi}`, mp, [0.0, ry, board_t * 0.5], lx, runner_w, board_t));
        }
    }

    // ---- 2. Spacer blocks (9-block 4-way Euro entry) OR 3 continuous stringer beams (2-way)
    if run_k == "block" {
        let blk_l = n::lo(145.0, lx * 0.14);
        let x_off = lx * 0.5 - blk_l * 0.5;
        let cz = board_t + block_h * 0.5;
        for (gx, xi) in [-1.0, 0.0, 1.0] {
            for (gy, yi) in [-1.0, 0.0, 1.0] {
                if dl >= 1 {
                    m.add(hw::bevel_box(`blk_${xi}_${yi}`, mp, [gx * x_off, gy * y_off, cz], blk_l, runner_w, block_h + 2.0, 3.0));
                } else {
                    m.add(n::crate(`blk_${xi}_${yi}`, mp, [gx * x_off, gy * y_off, cz], blk_l, runner_w, block_h + 2.0));
                }
            }
        }
        // 3 cross stringer boards along Y uniting blocks under top deck
        let sz_mid = board_t + block_h + mid_t * 0.5;
        for (gx, xi) in [-1.0, 0.0, 1.0] {
            if dl >= 1 {
                m.add(hw::bevel_box(`cross_${xi}`, mp, [gx * x_off, 0.0, sz_mid], blk_l, wy, mid_t + 2.0, 2.5));
            } else {
                m.add(n::crate(`cross_${xi}`, mp, [gx * x_off, 0.0, sz_mid], blk_l, wy, mid_t + 2.0));
            }
        }
    } else {
        let cz = board_t + block_h * 0.5;
        for (gy, yi) in [-1.0, 0.0, 1.0] {
            if dl >= 1 {
                m.add(hw::bevel_box(`stringer_${yi}`, mp, [0.0, gy * y_off, cz], lx, runner_w * 0.65, block_h + 2.0, 3.0));
            } else {
                m.add(n::crate(`stringer_${yi}`, mp, [0.0, gy * y_off, cz], lx, runner_w * 0.65, block_h + 2.0));
            }
        }
    }

    // ---- 3. Top deck planks (timber) OR ribbed steel slats (galv)
    let n_slats = if mat_k == "steel" { 7 } else { 5 };
    let gap = n::lo(28.0, wy * 0.045);
    let slat_w = (wy - gap * (n_slats - 1).to_float()) / n_slats.to_float();
    let tz = h - board_t * 0.5;
    for i in 0..n_slats {
        let sy = -wy * 0.5 + slat_w * 0.5 + i.to_float() * (slat_w + gap);
        if dl >= 1 {
            m.add(hw::bevel_box(`slat_${i}`, mp, [0.0, sy, tz], lx, slat_w, board_t, 2.5));
            if mat_k == "steel" && dl >= 2 {
                // Raised anti-slip stiffening ribs on galvanized warehouse pallet slats
                m.add(n::crate(`slat_rib_${i}`, mp, [0.0, sy, h + 1.5], lx - 40.0, slat_w * 0.28, 3.0));
            }
            if mat_k == "timber" && dl >= 2 {
                // Nail/rivet heads pinning planks to cross stringers
                for gx in [-1.0, 0.0, 1.0] {
                    m.add(rod(`nail_${i}_${gx}`, bs, [gx * (lx * 0.42), sy, h - 1.0], [gx * (lx * 0.42), sy, h + 2.2], 4.0, 8));
                }
            }
        } else {
            m.add(n::crate(`slat_${i}`, mp, [0.0, sy, tz], lx, slat_w, board_t));
        }
    }

    m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, h], [lx, wy]);
    m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [lx, wy]);
    m.port("fork_front", [0.0, -wy * 0.5, board_t + block_h * 0.5], [0.0, -1.0, 0.0], #{ kind: "fork_pocket", size: lx, gender: "female", radius: block_h * 0.5 });
    m.port("fork_back", [0.0, wy * 0.5, board_t + block_h * 0.5], [0.0, 1.0, 0.0], #{ kind: "fork_pocket", size: lx, gender: "female", radius: block_h * 0.5 });
    m.report("pallet_skid", #{ size: [lx, wy], height: h, material: mat_k, runner: run_k });
    m
}
