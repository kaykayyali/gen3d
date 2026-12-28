// Cantilevered corrugated-steel industrial warehouse entrance / storefront awning (Panel B archetype).
// Wall mounting plane at Y = 0, projecting outward to -Y by `depth`; back top ledger aligns at Z = 0 (or stands on Z >= 0
// with front drip edge at Z = 0 so it sits neatly on a ground/preview floor while still snapping onto a facade site).
// Convention here: bottom of wall brackets sits at Z = 0; canopy ledger at Z = bracket_h; canopy slopes down toward -Y.
import "_works" as n;
import "_arch" as arch;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a cantilevered corrugated-steel industrial awning with wall ledger, sloped box-rib canopy, front drip fascia and steel gusset brackets or diagonal tension tie-rods",
       fits: #{ kind: "awning", min: [1000, 500, 400], max: [6000, 2200, 1400], styles: ["industrial", "old works"], ports: ["wall_mount"] },
       units: "mm",
       fields: #{
           width: "awning width along the facade in mm (2800)",
           depth: "outward projection from the wall in mm (1100)",
           pitch: "downward roof slope in degrees, 5 to 25 (12)",
           support: "brackets (under-canopy gussets) or tie_rods (overhead tension rods) (brackets)",
           roof: "paint of the corrugated steel roof sheet (galv)",
           frame: "paint of the steel ledger, fascia and brackets/rods (steel)",
           seed: "not used"
       },
       places: #{ under_lamp: "site under_lamp beneath the canopy center for a bulkhead or caged lamp" },
       example: #{ width: 2800, depth: 1100, pitch: 12, support: "brackets", roof: "galv", frame: "steel" } }
}

fn make(s) {
    n::fields(s, ["width", "depth", "pitch", "support", "roof", "frame"]);
    let w = n::opt(s, "width", 2800.0);
    let d = n::opt(s, "depth", 1100.0);
    let pitch = n::opt(s, "pitch", 12.0);
    if w < 1000.0 || w > 6000.0 { throw `width must be 1000..6000 mm, not ${w}`; }
    if d < 500.0 || d > 2200.0 { throw `depth must be 500..2200 mm, not ${d}`; }
    if pitch < 5.0 || pitch > 25.0 { throw `pitch must be 5..25 degrees, not ${pitch}`; }
    let sup = n::opt(s, "support", "brackets");
    if sup != "brackets" && sup != "tie_rods" { throw `support must be brackets or tie_rods, not ${sup}`; }

    let mr = n::paint(n::opt(s, "roof", "galv"));
    let mf = n::paint(n::opt(s, "frame", "steel"));
    let bs = n::bright();

    let rad = pitch * PI() / 180.0;
    let drop = d * rad.tan();
    let slope_len = d / rad.cos();
    let base_z = if sup == "brackets" { n::hi(460.0, d * 0.42) } else { drop + 120.0 };
    let z_back = base_z;               // ledger underside height at wall Y = 0
    let z_front = z_back - drop;       // front beam underside height at Y = -d
    let rib_p = arch::rib_pitch();
    let rib_d = arch::rib_depth();
    let sheet_t = 10.0;
    let dl = detail_level();

    let m = model();

    // ---- 1. Wall-mounted steel ledger channel + anchor bolts along Y = 0
    let ledger_h = 110.0;
    let ledger_d = 56.0;
    if dl >= 1 {
        m.add(hw::bevel_box("wall_ledger", mf, [0.0, -ledger_d / 2.0, z_back - ledger_h / 2.0 + 24.0], w, ledger_d, ledger_h, 3.0));
    } else {
        m.add(n::crate("wall_ledger", mf, [0.0, -ledger_d / 2.0, z_back - ledger_h / 2.0 + 24.0], w, ledger_d, ledger_h));
    }
    // Wall flashing lip tucked above corrugated sheet
    let flash_sec = [[0.0, 0.0], [65.0, 0.0], [65.0, 14.0], [18.0, 26.0], [18.0, 84.0], [0.0, 84.0]];
    m.add(arch::trim_run_x("wall_flashing", mf, flash_sec, -w / 2.0, w / 2.0, 0.0, z_back + rib_d + sheet_t - 4.0));

    // ---- 2. Sloped double-sided corrugated steel roof deck (visible from both top and underside!)
    // Tilting about +X by +pitch moves -Y points DOWN in -Z: check right-hand rule: +X cross (0, -1, 0) = (0, 0, -1)!
    let roof = arch::corrugated_roof_sheet("corrugated_roof", mr, w - 24.0, slope_len, rib_p, rib_d, sheet_t)
        .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], pitch)
        .moved([0.0, 0.0, z_back]);
    m.add(roof);

    // ---- 3. Front gutter / drip fascia beam (K2 profile_sweep) + side cheek flashings (K4 mirrored)
    let fascia_h = 115.0;
    let fascia_sec = if dl >= 1 {
        [
            [-32.0, -28.0],
            [48.0, -28.0],
            [48.0, -10.0],
            [44.0, -6.0],
            [44.0, fascia_h - 24.0],
            [24.0, fascia_h - 24.0],
            [24.0, 0.0],
            [-32.0, 0.0]
        ]
    } else {
        [
            [-32.0, -24.0],
            [44.0, -24.0],
            [44.0, fascia_h - 24.0],
            [24.0, fascia_h - 24.0],
            [24.0, 0.0],
            [-32.0, 0.0]
        ]
    };
    m.add(arch::trim_run_x("front_fascia", mf, fascia_sec, -w / 2.0 - 10.0, w / 2.0 + 10.0, -d, z_front));

    // Side cheek bargeboards following the exact roof pitch (left extruded in YZ, mirrored to right)
    let cheek_poly = [
        [0.0, z_back - 36.0],
        [d + 44.0, z_front - 24.0],
        [d + 44.0, z_front + fascia_h - 24.0],
        [0.0, z_back + rib_d + sheet_t + 32.0]
    ];
    // Extrude cheek in XY where x = outward (-Y), y = Z, thickness = 24 mm along X.
    // +90 about X gives (x, -z, y); -90 about Z gives (-z, -x, y) -> outward goes strictly to -Y!
    let cheek_l = extrude("side_cheek_l", mf, cheek_poly, [], 24.0)
        .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
        .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], -90.0)
        .moved([-w / 2.0 + 12.0, 0.0, 0.0]);
    m.add(cheek_l);
    m.add(cheek_l.mirrored([1.0, 0.0, 0.0]).named("side_cheek_r"));

    // Transverse steel purlin bar at mid-depth under the corrugated sheet
    let mid_y = -d * 0.5;
    let mid_z = (z_back + z_front) / 2.0 - 22.0;
    m.add(n::crate("mid_purlin", mf, [0.0, mid_y, mid_z], w - 24.0, 44.0, 44.0));

    // ---- 4. Support structure: welded steel gusset brackets OR overhead diagonal tension tie-rods
    let n_sup = (w / 1500.0).ceiling().to_int() + 1;
    if n_sup < 2 { n_sup = 2; }
    let inset_x = n::lo(160.0, w * 0.12);
    let xs = [];
    for i in 0..n_sup {
        xs.push(-w / 2.0 + inset_x + (w - 2.0 * inset_x) * i.to_float() / (n_sup - 1).to_float());
    }

    if sup == "brackets" {
        let br_d = d * 0.88;
        let br_z_front = z_back - br_d * rad.tan() - 26.0;
        let br_z_bot = 0.0;
        // Welded triangular steel gusset web with lightening cutout hole (K1!) + diagonal knee strut
        let web_outer = [
            [0.0, br_z_bot],
            [0.0, z_back - 10.0],
            [br_d, br_z_front],
            [br_d, br_z_front - 42.0],
            [56.0, br_z_bot]
        ];
        let br_h = z_back - br_z_bot;
        let web_holes = [];
        if br_d > 580.0 && br_h > 360.0 {
            // Triangular lightening hole inside the gusset plate
            web_holes.push([
                [76.0, br_z_bot + 115.0],
                [76.0, z_back - 115.0],
                [br_d * 0.56, br_z_front - 58.0]
            ]);
        }
        let idx = 0;
        for bx in xs {
            idx += 1;
            let web = extrude(`bracket_web_${idx}`, mf, web_outer, web_holes, 16.0)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], -90.0)
                .moved([bx + 8.0, 0.0, 0.0]);
            m.add(web);
            // Wall mounting backing plate + 4 hex anchor bolts
            if dl >= 1 {
                m.add(hw::bevel_box(`bracket_plate_${idx}`, mf, [bx, -9.0, (br_z_bot + z_back) / 2.0], 98.0, 18.0, br_h, 3.0));
            } else {
                m.add(n::crate(`bracket_plate_${idx}`, mf, [bx, -9.0, (br_z_bot + z_back) / 2.0], 96.0, 18.0, br_h));
            }
            m.add(n::corners(`bracket_bolt_${idx}`, bs, [bx, -18.0, (br_z_bot + z_back) / 2.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0], 56.0, br_h - 80.0, 18.0, 10.0));
        }
    } else {
        // Overhead diagonal galvanized steel tension tie-rods with wall clevis plates and turnbuckles
        let z_anc = z_back + n::hi(440.0, d * 0.45);
        let y_hit = -d * 0.86;
        let z_hit = z_back - (-y_hit) * rad.tan() + rib_d + sheet_t + 8.0;
        let idx = 0;
        for bx in xs {
            idx += 1;
            // Wall anchor plate + bolts + clevis lug
            if dl >= 1 {
                m.add(hw::bevel_box(`tie_wall_plate_${idx}`, mf, [bx, -9.0, z_anc], 102.0, 18.0, 122.0, 3.0));
            } else {
                m.add(n::crate(`tie_wall_plate_${idx}`, mf, [bx, -9.0, z_anc], 100.0, 18.0, 120.0));
            }
            m.add(n::corners(`tie_bolt_${idx}`, bs, [bx, -18.0, z_anc], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0], 60.0, 76.0, 16.0, 9.0));
            m.add(n::crate(`tie_lug_top_${idx}`, mf, [bx, -36.0, z_anc], 24.0, 48.0, 46.0));
            m.add(n::crate(`tie_lug_bot_${idx}`, mf, [bx, y_hit, z_hit + 14.0], 24.0, 48.0, 44.0));
            let p0 = [bx, -42.0, z_anc];
            let p1 = [bx, y_hit, z_hit + 24.0];
            m.add(rod(`tie_rod_${idx}`, bs, p0, p1, 10.0, if dl >= 2 { 14 } else { 10 }));
            // Center turnbuckle sleeve + locknuts & clevis pins at detail_level >= 1
            let pm = [(p0[0] + p1[0]) / 2.0, (p0[1] + p1[1]) / 2.0, (p0[2] + p1[2]) / 2.0];
            let dir = vunit(vsub(p1, p0));
            m.add(rod(`tie_turnbuckle_${idx}`, mf, vadd(pm, vmul(dir, -72.0)), vadd(pm, vmul(dir, 72.0)), 18.0, 6));
            if dl >= 1 {
                for g in [-1.0, 1.0] {
                    m.add(n::band(`tie_locknut_${idx}_${g}`, bs, vadd(pm, vmul(dir, g * 76.0)), vmul(dir, g), 8.0, 16.0, -8.0, 8.0, 6));
                }
                m.add(rod(`tie_pin_top_${idx}`, bs, [bx - 18.0, -42.0, z_anc], [bx + 18.0, -42.0, z_anc], 8.0, 10));
                m.add(rod(`tie_pin_bot_${idx}`, bs, [bx - 18.0, y_hit, z_hit + 24.0], [bx + 18.0, y_hit, z_hit + 24.0], 8.0, 10));
            }
        }
    }

    m.port("wall_mount", [0.0, 0.0, z_back], [0.0, 1.0, 0.0], #{ kind: "wall_mount", size: w, gender: "male", radius: 60.0 });
    m.site("under_lamp", [0.0, 0.0, -1.0], [0.0, -d * 0.45, mid_z - 22.0], [w * 0.5, d * 0.4]);
    m.report("awning", #{ width: w, depth: d, pitch_deg: pitch, support: sup, brackets: n_sup });
    m
}
