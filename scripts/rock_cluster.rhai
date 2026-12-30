// Planar-faceted stone boulder cluster, stratified cliff outcrop, jointed basalt rib, or basalt-hosted crystal deposit.
// Uses pure-Rust K6 `faceted_solid_ex`, `fracture_cluster`, `crystal_cluster`, and `top_ledge_site`.
// Rests flat on Z = 0 with embeddable base and verified contiguous flat-ledge top Site (omitted on jointed basalt ribs and pointed crystals).
import "_works" as n;
import "_standards" as std;

fn help() {
    #{ role: "sub_assembly",
       makes: "a fractured stone boulder cluster, stratified cliff outcrop, jointed basalt rib, or basalt-hosted hexagonal crystal deposit",
       fits: #{ kind: "rock", min: [400, 400, 250], max: [6000, 6000, 6000], styles: ["industrial", "old works"], ports: [] },
       units: "mm",
       fields: #{
           style: "boulder, cliff, basalt_rib, or crystal_deposit (boulder)",
           size: "[width, depth, height] in mm, 400..6000 x 400..6000 x 250..5000 ([1800, 1400, 1150]); basalt_rib: 1200..6000 x 1200..6000 x 1800..6000 ([4000, 3000, 5000])",
           count: "number of boulder/crystal cluster members, 1 to 6 (4); omit for basalt_rib",
           seed: "deterministic layout seed, 1 to 999 (11, basalt_rib 23)",
           paint: "optional rock paint override",
           trim: "optional crystal/strata/basalt crest accent override"
       },
       places: #{ base: "embeddable flat bottom site at Z = 0", top: "highest verified contiguous flat ledge site (omitted on basalt ribs and pointed crystal spires)" },
       example: #{ style: "boulder", size: [1800, 1400, 1150], count: 4, seed: 11 } }
}

// Return angular slope-derived scree fragments tucked right against the rock toe near Z = 0.
fn toe_scree(m, mats, w, d, h, n_chips, seed, dl, z_base) {
    let planes = if dl >= 2 { 11 } else { 8 };
    let chip = if dl >= 2 { 4.5 } else { 0.0 };
    let ps = [];
    for i in 0..n_chips {
        let ang = 2.0 * PI() * (i.to_float() + 0.25) / n_chips.to_float() + dice(seed, i * 19) * 0.35;
        let ca = ang.cos();
        let sa = ang.sin();
        let cr = n::lo(w, d) * (0.055 + 0.025 * dice(seed, i * 23));
        let cm = mats[i % mats.len()];
        let probe_r = n::hi(w, d) * 0.75 + 200.0;
        let hit = surface_hit(m, [probe_r * ca, probe_r * sa, n::hi(18.0, h * 0.05)], [-ca, -sa, 0.0]);
        let px = if hit != () { hit.pos[0] + ca * cr * 0.45 } else { w * 0.36 * ca };
        let py = if hit != () { hit.pos[1] + sa * cr * 0.45 } else { d * 0.34 * sa };
        let pz = z_base + 0.35 * i.to_float();
        let rock = faceted_solid_ex(`scree_${i}`, cm, [cr * 1.28, cr * 0.92, cr * 0.54], planes, seed * 41 + i * 7, true, 0, chip);
        ps.push(rock.moved([px, py, pz]));
    }
    ps
}

fn make(s) {
    n::fields(s, ["style", "size", "count", "seed", "paint", "trim"]);
    let st = n::opt(s, "style", "boulder");
    if st == "basalt_rib" { return basalt_rib(s); }
    let sz = n::opt(s, "size", [1800.0, 1400.0, 1150.0]);
    let cnt = n::opt(s, "count", 4.0).round().to_int();
    let seed = n::opt(s, "seed", 11.0).round().to_int();
    if st != "boulder" && st != "cliff" && st != "crystal_deposit" {
        throw `style must be boulder, cliff, basalt_rib, or crystal_deposit; not ${st}`;
    }
    let w = sz[0]; let d = sz[1]; let h = sz[2];
    if w < 400.0 || w > 6000.0 || d < 400.0 || d > 6000.0 || h < 250.0 || h > 5000.0 {
        throw `size must be 400..6000 x 400..6000 x 250..5000 mm, not ${w} x ${d} x ${h}`;
    }
    if cnt < 1 || cnt > 6 { throw `count must be 1..6, not ${cnt}`; }
    if seed < 1 || seed > 999 { throw `seed must be 1..999, not ${seed}`; }

    let dl = detail_level();
    let has_paint = s.contains("paint") && s.paint != ();
    let has_trim = s.contains("trim") && s.trim != ();
    let m_granite = if has_paint { n::paint(s.paint) } else { mat("M_Granite_Main", [0.40, 0.40, 0.39], 0.0, 0.88, "granite") };
    let m_granite_sec = if has_paint { n::paint(s.paint) } else { mat("M_Granite_Secondary", [0.35, 0.36, 0.36], 0.0, 0.90, "granite") };
    let m_basalt = if has_paint { n::paint(s.paint) } else { mat("M_Basalt_Dark", [0.19, 0.20, 0.22], 0.0, 0.86, "basalt") };
    let m_slate = if has_paint { n::paint(s.paint) } else { mat("M_Slate_Cool", [0.29, 0.31, 0.31], 0.0, 0.89, "slate") };
    let m = model();

    let planes_hero = if dl >= 2 { 20 } else if dl == 1 { 16 } else { 12 };
    let planes_sec = if dl >= 2 { 16 } else if dl == 1 { 13 } else { 10 };
    let chip_hero = if dl >= 2 { n::lo(14.0, n::lo(w, d) * 0.015) } else if dl == 1 { n::lo(7.0, n::lo(w, d) * 0.008) } else { 0.0 };
    let chip_sec = if dl >= 2 { n::lo(10.0, n::lo(w, d) * 0.012) } else if dl == 1 { n::lo(5.0, n::lo(w, d) * 0.006) } else { 0.0 };
    let cuts_hero = if dl >= 2 { 2 } else if dl == 1 { 1 } else { 0 };
    let cuts_sec = if dl >= 2 { 1 } else { 0 };

    if st == "boulder" {
        // Shared geological cleavage families via fracture_cluster + secondary fractured slabs/scree in basalt/slate
        let core_cnt = if cnt >= 3 { cnt - 1 } else { cnt };
        let cluster = fracture_cluster("rock", m_granite, [w * 0.84, d * 0.84, h * 0.98], core_cnt, seed);
        m.add(cluster);

        if cnt >= 2 {
            // Secondary slate shoulder grounded against right flank
            let s_r = [w * 0.22, d * 0.24, h * 0.38];
            m.add(faceted_solid_ex("rock_shoulder", m_slate, s_r, planes_sec, seed * 23 + 7, true, cuts_sec, chip_sec)
                .moved([w * 0.25, -d * 0.05, 0.70]));
        }
        if cnt >= 3 {
            // Low basalt foreground slab grounding the cluster silhouette
            let slab_r = [w * 0.26, d * 0.19, h * 0.22];
            m.add(faceted_solid_ex("rock_slab", m_basalt, slab_r, planes_sec, seed * 37 + 11, true, cuts_sec, chip_sec)
                .moved([-w * 0.07, -d * 0.25, 0.35]));
        }
        if dl >= 1 {
            let n_chips = if dl >= 2 { 6 } else { 3 };
            m.add(toe_scree(m, [m_basalt, m_slate, m_granite_sec], w, d, h, n_chips, seed, dl, 1.05));
        }
    } else if st == "cliff" {
        // Stratified fractured outcrop with shared cleavage planes, concave overhang cuts, and talus buttresses
        let tiers = if dl >= 2 { 4 } else { 3 };
        let tier_h = h / tiers.to_float();
        let lean_x = (dice(seed, 5) - 0.5) * 0.16;
        let lean_y = -0.12;
        for i in 0..tiers {
            let t = i.to_float() / tiers.to_float();
            let flare = if i == tiers - 1 { 1.05 } else { 1.0 - t * 0.15 };
            let sc_x = flare;
            let sc_y = flare * (1.0 - t * 0.11);
            let off_x = (dice(seed, i * 11) - 0.5) * w * 0.12 + lean_x * w * t;
            let off_y = (dice(seed, i * 13) - 0.5) * d * 0.10 + lean_y * d * t;
            let rz = tier_h * 0.58;
            let z0 = i.to_float() * tier_h * 0.72;
            let sm = if i == 0 { m_granite } else if i % 2 == 0 { m_granite_sec } else { m_slate };
            let t_cuts = if i == tiers - 1 { cuts_hero } else { cuts_sec };
            let t_chip = if i == tiers - 1 { chip_hero } else { chip_sec };
            m.add(faceted_solid_ex(`strata_${i}`, sm, [w * 0.45 * sc_x, d * 0.39 * sc_y, rz], planes_hero, seed * 31 + i * 19, true, t_cuts, t_chip)
                .moved([off_x, off_y, z0]));
            if i < tiers - 1 {
                m.add(faceted_solid_ex(`crevice_${i}`, m_basalt, [w * 0.37 * sc_x, d * 0.30 * sc_y, tier_h * 0.28], planes_sec, seed * 53 + i * 13, true, 0, chip_sec * 0.6)
                    .moved([off_x * 0.9, off_y * 0.9, z0 + tier_h * 0.55]));
            }
        }
        if dl >= 1 {
            m.add(faceted_solid_ex("cliff_buttress_l", m_basalt, [w * 0.19, d * 0.20, h * 0.24], planes_sec, seed * 61 + 3, true, cuts_sec, chip_sec)
                .moved([-w * 0.33, -d * 0.14, 0.35]));
            m.add(faceted_solid_ex("cliff_buttress_r", m_slate, [w * 0.18, d * 0.18, h * 0.18], planes_sec, seed * 67 + 9, true, 0, chip_sec)
                .moved([w * 0.32, -d * 0.18, 0.70]));
            let n_chips = if dl >= 2 { 5 } else { 2 };
            m.add(toe_scree(m, [m_basalt, m_slate], w, d, h, n_chips, seed + 7, dl, 1.05));
        }
    } else {
        // crystal_deposit: fractured basalt plinth with substrate-ray-seated translucent mineral crystals (`crystal` recipe)
        let m_crys = if has_trim {
            n::paint(s.trim)
        } else {
            mat_lit("M_Crystal_Teal", [0.06, 0.36, 0.38], 0.0, 0.12, [0.10, 0.72, 0.70], 0.55, "crystal")
        };
        let m_crys_core = if has_trim {
            n::paint(s.trim)
        } else {
            mat_lit("M_Crystal_Core", [0.05, 0.30, 0.34], 0.0, 0.14, [0.08, 0.62, 0.64], 0.42, "crystal")
        };
        let m_crys_tip = if has_trim {
            n::paint(s.trim)
        } else {
            mat_lit("M_Crystal_Tip", [0.08, 0.42, 0.44], 0.0, 0.10, [0.12, 0.78, 0.74], 0.62, "crystal")
        };

        let base_h = n::lo(h * 0.28, 300.0);
        let plinth = faceted_solid_ex("crystal_plinth", m_basalt, [w * 0.45, d * 0.43, base_h * 0.66], planes_hero, seed * 19, true, cuts_sec, chip_hero);
        m.add(plinth);

        let max_crys_len = n::hi(45.0, h * 0.78);
        let max_crys_r = n::hi(8.0, n::lo(w, d) * 0.095);
        let main_cnt = if dl >= 1 { cnt } else { n::hi(2.0, (cnt - 1).to_float()).round().to_int() };
        m.add(crystal_cluster("crys_main", m_crys, m_basalt, plinth, main_cnt, max_crys_len, max_crys_r, seed * 13 + 3));

        if dl >= 1 {
            let wedge_l = faceted_solid_ex("plinth_wedge_l", m_slate, [w * 0.21, d * 0.21, base_h * 0.50], planes_sec, seed * 29 + 5, true, 0, chip_sec)
                .moved([-w * 0.26, -d * 0.14, 0.5]);
            let wedge_r = faceted_solid_ex("plinth_wedge_r", m_slate, [w * 0.19, d * 0.19, base_h * 0.44], planes_sec, seed * 31 + 9, true, 0, chip_sec)
                .moved([w * 0.27, d * 0.12, 1.0]);
            m.add(wedge_l);
            m.add(wedge_r);
            m.add(crystal_cluster("crys_sub", m_crys_core, m_slate, wedge_l, n::hi(2.0, (cnt / 2).to_float()).round().to_int(), max_crys_len * 0.52, max_crys_r * 0.64, seed * 23 + 7));
            if dl >= 2 {
                m.add(crystal_cluster("crys_tip", m_crys_tip, m_slate, wedge_r, 2, max_crys_len * 0.44, max_crys_r * 0.56, seed * 37 + 11));
            }
        }
    }

    let bb = bounds_of(m);
    let bx = n::hi(120.0, (bb[1][0] - bb[0][0]) * 0.85);
    let by = n::hi(120.0, (bb[1][1] - bb[0][1]) * 0.85);
    let bcx = 0.5 * (bb[0][0] + bb[1][0]);
    let bcy = 0.5 * (bb[0][1] + bb[1][1]);
    m.site("base", [0.0, 0.0, -1.0], [bcx, bcy, 0.0], [bx, by]);

    if st == "crystal_deposit" {
        // Pointed crystal spires cannot host a flat top mount; publish `top` ONLY if an unobstructed >= 200x200 mm basalt shoulder exists.
        let ledge = top_ledge_site(m, 40000.0, 15.0);
        if ledge != () && ledge.size[0] >= 200.0 && ledge.size[1] >= 200.0 {
            m.add_top_ledge_site("top", 40000.0, 15.0);
        }
    } else {
        let min_ledge = n::hi(900.0, w * d * 0.0020);
        if !m.add_top_ledge_site("top", min_ledge, 24.0) {
            m.add_top_ledge_site("top", min_ledge, 35.0);
        }
    }

    m.report("rock_cluster", #{ style: st, size: sz, count: cnt, seed: seed });
    m
}

// Superellipse-like cross section. Reuse the major fracture directions up
// the face so the fine breakage cannot turn a single joint into rubble noise.
fn basalt_layer(key, level, z, cx, cy, rx, ry, wear, sides) {
    let outline = [];
    for j in 0..sides {
        let a = (j.to_float() + 0.12 + 0.24 * dice(key, j+10)) * 2.0 * PI() / sides.to_float();
        let x = a.cos();
        let y = a.sin();
        let edge = 1.0 / (x*x*x*x + y*y*y*y).sqrt().sqrt();
        let chip = dice(key, 100+level*31+j);
        let r = edge * (1.0 - 0.08*dice(key, 10+j) - wear*chip*chip);
        outline.push([cx + rx*r*x, cy + ry*r*y]);
    }
    [outline, z]
}

// A single buttress has a continuous bearing surface and six interlocked
// joints. Its chipped summit makes no promise of a flat upper mount.
fn basalt_rib(s) {
    n::fields(s, ["style", "size", "seed", "paint", "trim"]);
    let sz = n::opt(s, "size", [4000.0, 3000.0, 5000.0]);
    if type_of(sz) != "array" || sz.len() != 3 {
        throw "basalt_rib size must be [width, depth, height] in mm";
    }
    let value = n::opt(s, "seed", 23.0);
    if value < 1.0 || value > 999.0 || value != value.round() {
        throw "basalt_rib seed must be an integer from 1 to 999";
    }
    let seed = value.to_int();
    let w = sz[0].to_float(); let d = sz[1].to_float(); let h = sz[2].to_float();
    if w<1200.0 || d<1200.0 || h<1800.0 || w>6000.0 || d>6000.0 || h>6000.0 {
        throw "size outside [1200,1200,1800]..[6000,6000,6000] mm";
    }
    let m = model();
    let paint = n::opt(s, "paint", ());
    let trim = n::opt(s, "trim", ());
    let foot = if paint != () { n::paint(paint) } else { mat("M_Basalt_Heart", [0.14,0.14,0.18], 0.0,0.91,"basalt") };
    let joint = if paint != () { n::paint(paint) } else { mat("M_Basalt_Joint", [0.20,0.20,0.24], 0.0,0.88,"basalt") };
    let cap = if trim != () { n::paint(trim) } else { mat("M_Basalt_Crest", [0.25,0.24,0.28], 0.0,0.85,"basalt") };
    let dl = detail_level();
    let lean = 0.12 * (dice(seed,4)-0.5);
    let rings = [];
    let steps = [[0.0,1.0],[0.32,0.985],[0.39,0.93],[0.43,0.955],[0.57,0.82],[0.68,0.48]];
    let i = 0;
    for pair in steps {
        let t = pair[0]; let r = pair[1];
        rings.push(basalt_layer(seed,i,t*h,lean*t*w,0.0,0.5*w*r,0.5*d*r,0.025+t*0.21,10+2*dl));
        i += 1;
    }
    m.add(loft("basalt_root", foot, rings));
    // Columnar joints begin inside the unbroken substrate. Different
    // recession rates along the fault leave stepped, offset summits.
    // Stagger the main fracture line. A thick central slab and two
    // narrower shoulders survive; thin ribs terminate well below its peak.
    let sign = if seed%2==0 { -1.0 } else { 1.0 };
    let fault = 0.09*(dice(seed,11)-0.5);
    let blocks = [
        [sign*0.07, fault, 0.278,0.42,1.0],
        [-sign*0.231,0.06,0.218,0.36,0.74+0.208*dice(seed,19)],
        [sign*0.297,0.10,0.153,0.295,0.60+0.245*dice(seed,22)],
        [-sign*0.18,-0.29,0.208,0.177,0.58+0.208*dice(seed,25)],
        [sign*0.198,-0.266,0.169,0.19,0.58+0.278*dice(seed,26)],
        [-sign*0.029,0.29,0.196,0.16,0.64+0.215*dice(seed,27)]];
    let j = 0;
    for block in blocks {
        let key = seed*37 + j*17;
        let top = block[4];
        let z0 = 0.12 + 0.032*j.to_float();
        let dx = lean + (dice(key,1)-0.5)*0.13;
        let dy = (dice(key,2)-0.5)*0.12;
        let split = [];
        let k = 0;
        let broken = 0.41 + 0.39*dice(key,15);
        for cross in [[0.0,1.0],[0.44,1.055],[0.71,0.916],[0.81,0.96],[0.94,0.81],[1.0,broken]] {
            let f = cross[0]; let t = z0+(top-z0)*f;
            let breakage = t*t;
            let cx = (block[0] + dx*t + 0.045*breakage*(dice(key,76+k)-0.5))*w;
            let cy = (block[1] + dy*t + 0.061*breakage*(dice(key,83+k)-0.5))*d;
            let r = cross[1];
            split.push(basalt_layer(key,k,t*h,cx,cy,w*block[2]*r,d*block[3]*r,0.045+0.47*breakage,7+2*dl));
            k+=1;
        }
        m.add(loft("joint_"+j, if j%2==0 { joint } else { cap }, split));
        j+=1;
    }
    // Near-surface spalls rest against the crown. Their embedded toes
    // carry the sharp ends; rake and chip depth increase with exposure.
    for v in 0..(dl+1) {
        let key = seed*71+v*17;
        let side = if v%2==0 { -1.0 } else { 1.0 };
        let rise = 0.77 + 0.08*dice(key,19);
        let sliver = faceted_solid_ex("spall_"+v, cap, [0.071*w,0.11*d,0.133*h],
            10+dl*2,key,true,dl,2.0+2.0*dl.to_float());
        m.add(sliver.turned([0.0,0.0,0.0],[1.0,0.0,0.0], -side*12.0).moved(
            [(sign*0.063+lean*rise)*w, side*0.282*d, h*(rise-0.145)]));
    }
    m.site("base",[0.0,0.0,-1.0],[0.0,0.0,0.0],[0.54*w,0.54*d]);
    m.report("rock_cluster", #{ style: "basalt_rib", size: sz, seed: seed });
    m
}
