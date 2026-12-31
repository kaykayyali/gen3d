// Universal procedural rock primitive: single rock, measurement-driven rock cluster, or two-rock
// composable formation (`bridge`, `overhang`, `walkway_mountain`) with procedural weathering,
// sedimentary strata, height-based crumbling, 5-stage intersection pruning, and exact measurements.
import "_works" as n;

fn help() {
    #{ role: "primitive",
       makes: "a procedural rock, rock cluster, or two-rock composable formation (bridge, overhang, walkway_mountain) with weathering, strata, height-based crumbling, geometry measurements, and intersection pruning",
       fits: #{ kind: "rock", min: [200, 200, 150], max: [30000, 30000, 20000], styles: ["industrial", "old works"], ports: ["walkway", "opening"] },
       units: "mm",
       fields: #{
           mode: "single, cluster, or connect (single)",
           archetype: "boulder, mesa, cliff, overhang, spire, or talus_slope (mesa)",
           size: "[width, depth, height] in mm, 100..30000 ([2400, 1900, 1400])",
           weathering: "0.0..1.0 weathering/fissure strength (0.5)",
           strata: "0.0..1.0 sedimentary bedding strength (0.65)",
           strata_dip_deg: "-35..35 bedding plane tilt in degrees (0)",
           crumble: "0.0..1.0 scalar OR #{ amount, base_talus, mid_recess, rim_spall } (0.4)",
           material: "granite, basalt, slate, sandstone, or limestone (sandstone)",
           accent_material: "optional secondary stone for cluster carve/fuse contrast",
           count: "cluster member count, 1..10 (4)",
           intersection: "fuse, carve, or separate (fuse)",
           connect_format: "bridge, overhang, or walkway_mountain (bridge)",
           span: "center-to-center distance in mm between rock_a and rock_b for connect mode (3600)",
           width: "bridge/walkway deck width in mm (900)",
           clearance: "bridge underpass or overhang shelter headroom in mm (950)",
           overhang_reach: "cantilever brow projection in mm for connect overhang (1200)",
           walkway_headroom: "open corridor headroom in mm for walkway_mountain (1900)",
           max_grade_deg: "maximum ramp grade in degrees for walkway_mountain, 5..45 (26)",
           deck_z: "optional explicit deck/summit elevation in mm",
           rock_a: "optional spec map for first unique rock in connect mode",
           rock_b: "optional spec map for second unique rock in connect mode",
           seed: "deterministic seed, 1..99999 (17)",
           paint: "optional paint override"
       },
       places: #{
           base: "grounded bottom site at Z = 0",
           top: "flat plateau or verified top ledge site",
           bridge_deck: "walkable arch deck site (connect bridge)",
           shelter_floor: "covered alcove floor site (connect overhang)",
           summit: "upper trail landing site (connect walkway_mountain)"
       },
       example: #{ mode: "single", archetype: "mesa", size: [2400, 1900, 1400], weathering: 0.5, strata: 0.65, crumble: 0.4, seed: 17 } }
}

fn stone_mat(tag, name, style) {
    // Calibrated linear RGB albedo (avoid washed-out sRGB-bright chalky stone under PBR).
    if name == "granite" {
        if style == "cartoony" { mat(tag, [0.28, 0.275, 0.27], 0.0, 0.78, "granite") }
        else if style == "styled" { mat(tag, [0.22, 0.215, 0.21], 0.0, 0.80, "granite") }
        else { mat(tag, [0.16, 0.155, 0.15], 0.0, 0.78, "granite") }
    } else if name == "basalt" {
        if style == "cartoony" { mat(tag, [0.10, 0.11, 0.13], 0.0, 0.76, "basalt") }
        else if style == "styled" { mat(tag, [0.07, 0.075, 0.085], 0.0, 0.78, "basalt") }
        else { mat(tag, [0.045, 0.048, 0.055], 0.0, 0.76, "basalt") }
    } else if name == "slate" {
        if style == "cartoony" { mat(tag, [0.16, 0.19, 0.22], 0.0, 0.80, "slate") }
        else if style == "styled" { mat(tag, [0.12, 0.14, 0.16], 0.0, 0.82, "slate") }
        else { mat(tag, [0.085, 0.098, 0.112], 0.0, 0.80, "slate") }
    } else if name == "sandstone" {
        if style == "cartoony" { mat(tag, [0.38, 0.20, 0.095], 0.0, 0.82, "sandstone") }
        else if style == "styled" { mat(tag, [0.30, 0.15, 0.075], 0.0, 0.86, "sandstone") }
        else { mat(tag, [0.24, 0.115, 0.055], 0.0, 0.84, "sandstone") }
    } else if name == "limestone" {
        if style == "cartoony" { mat(tag, [0.50, 0.46, 0.38], 0.0, 0.84, "limestone") }
        else if style == "styled" { mat(tag, [0.42, 0.39, 0.32], 0.0, 0.86, "limestone") }
        else { mat(tag, [0.34, 0.31, 0.25], 0.0, 0.85, "limestone") }
    } else {
        throw `material must be granite, basalt, slate, sandstone, or limestone; not ${name}`
    }
}

fn build_sub_rock(tag, m, defaults, cfg_map, dl) {
    let arch = if cfg_map != () && cfg_map.contains("archetype") { cfg_map.archetype } else { defaults.archetype };
    let sz = if cfg_map != () && cfg_map.contains("size") { cfg_map.size } else { defaults.size };
    let seed = if cfg_map != () && cfg_map.contains("seed") { cfg_map.seed } else { defaults.seed };
    let cleav_seed = if cfg_map != () && cfg_map.contains("cleavage_seed") { cfg_map.cleavage_seed } else if defaults.contains("cleavage_seed") { defaults.cleavage_seed } else { seed };
    let weather = if cfg_map != () && cfg_map.contains("weathering") { cfg_map.weathering } else { defaults.weathering };
    let strata = if cfg_map != () && cfg_map.contains("strata") { cfg_map.strata } else { defaults.strata };
    let dip = if cfg_map != () && cfg_map.contains("strata_dip_deg") { cfg_map.strata_dip_deg } else { defaults.strata_dip_deg };
    let crumble = if cfg_map != () && cfg_map.contains("crumble") { cfg_map.crumble } else { defaults.crumble };
    let sub = if dl >= 2 { 3 } else { 2 };
    let r = rock_solid(tag, m, #{
        archetype: arch,
        size: sz,
        weathering: weather,
        strata: strata,
        strata_dip_deg: dip,
        crumble: crumble,
        flat_bottom: true,
        subdiv: sub,
        seed: seed,
        cleavage_seed: cleav_seed
    });
    if cfg_map != () && cfg_map.contains("at") && cfg_map.at != () {
        r = r.moved(cfg_map.at);
    }
    r
}

fn make(s) {
    n::fields(s, [
        "mode", "archetype", "size", "weathering", "strata", "strata_dip_deg",
        "crumble", "material", "accent_material", "count", "intersection",
        "connect_format", "span", "width", "clearance", "overhang_reach",
        "walkway_headroom", "max_grade_deg", "deck_z", "rock_a", "rock_b",
        "seed", "paint"
    ]);
    let mode = n::opt(s, "mode", "single");
    if mode != "single" && mode != "cluster" && mode != "connect" {
        throw `mode must be single, cluster, or connect; not ${mode}`;
    }
    let arch = n::opt(s, "archetype", "mesa");
    let sz = n::opt(s, "size", [2400.0, 1900.0, 1400.0]);
    let weather = n::opt(s, "weathering", 0.5);
    let strata = n::opt(s, "strata", 0.65);
    let dip = n::opt(s, "strata_dip_deg", 0.0);
    let crumble = n::opt(s, "crumble", 0.4);
    let mat_name = n::opt(s, "material", "sandstone");
    let seed = n::opt(s, "seed", 17.0).round().to_int();
    if seed < 1 || seed > 99999 { throw `seed must be 1..99999, not ${seed}`; }

    let dl = detail_level();
    let style = art_style();
    let has_paint = s.contains("paint") && s.paint != ();
    let m_main = if has_paint { n::paint(s.paint) } else { stone_mat("M_Rock_Main", mat_name, style) };
    let decimate_tol = if dl >= 2 { 0.0 } else if dl == 1 { 1.2 } else { 6.0 };
    let subdiv_single = if dl >= 2 { 4 } else if dl == 1 { 3 } else { 2 };
    let subdiv_multi = if dl >= 1 { 3 } else { 2 };
    let m = model();

    if mode == "single" {
        let primary = rock_solid("rock", m_main, #{
            archetype: arch,
            size: sz,
            weathering: weather,
            strata: strata,
            strata_dip_deg: dip,
            crumble: crumble,
            flat_bottom: true,
            subdiv: subdiv_single,
            seed: seed
        });
        let parts = [primary];
        let prune_stats = #{ raw_parts: 1, final_parts: 1, triangles_eliminated: 0, buried_volume_eliminated_mm3: 0.0, subsumed_rocks_dropped: 0, fragments_pruned: 0 };
        m.add(parts);
        let met = rock_measure(m);
        m.site("base", [0.0, 0.0, -1.0], [met.center[0], met.center[1], 0.0], [n::hi(120.0, met.size[0] * 0.85), n::hi(120.0, met.size[1] * 0.85)]);
        let min_top = n::hi(10000.0, met.size[0] * met.size[1] * 0.03);
        if !m.add_top_ledge_site("top", min_top, 24.0) {
            if met.top_plateau_rect[0] >= 120.0 && met.top_plateau_rect[1] >= 120.0 {
                m.site("top", [0.0, 0.0, 1.0], met.top_plateau_center, met.top_plateau_rect);
            }
        }
        m.report("rock", #{ mode: mode, archetype: arch, art_style: style, metrics: met, prune_stats: prune_stats, seed: seed });
        return m;
    }

    if mode == "cluster" {
        let cnt = n::opt(s, "count", 4.0).round().to_int();
        let im = n::opt(s, "intersection", "fuse");
        let opts = #{
            archetype: arch,
            size: sz,
            weathering: weather,
            strata: strata,
            strata_dip_deg: dip,
            crumble: crumble,
            flat_bottom: true,
            subdiv: subdiv_multi,
            seed: seed,
            count: cnt,
            intersection: im,
            decimate_tol: decimate_tol
        };
        if s.contains("accent_material") && s.accent_material != () {
            opts.accent_mat = stone_mat("M_Rock_Accent", s.accent_material, style);
        }
        let res = rock_cluster_solid("rock", m_main, opts);
        m.add_rock_result(res);
        if im == "carve" || im == "separate" {
            for p in res.parts {
                m.region(p, p.name);
                if im == "separate" {
                    m.separable(p);
                }
            }
        }
        m.report("rock", #{ mode: mode, archetype: arch, intersection: im, count: cnt, metrics: res.metrics, prune_stats: res.prune_stats, seed: seed });
        return m;
    }

    // mode == "connect"
    let fmt = n::opt(s, "connect_format", "bridge");
    let span = n::opt(s, "span", 3600.0);
    let width = n::opt(s, "width", 900.0);
    let clearance = n::opt(s, "clearance", 950.0);
    let reach = n::opt(s, "overhang_reach", 1200.0);
    let headroom = n::opt(s, "walkway_headroom", 1900.0);
    let max_grade = n::opt(s, "max_grade_deg", 26.0);
    let deck_z = n::opt(s, "deck_z", ());

    let def_a = #{
        archetype: "cliff",
        size: [1800.0, 1700.0, 2000.0],
        weathering: weather,
        strata: strata,
        strata_dip_deg: dip,
        crumble: crumble,
        seed: seed,
        cleavage_seed: seed
    };
    let def_b = #{
        archetype: "mesa",
        size: [2100.0, 1900.0, 2500.0],
        weathering: weather,
        strata: strata,
        strata_dip_deg: dip,
        crumble: crumble,
        seed: seed + 17,
        cleavage_seed: seed
    };
    let ra_cfg = n::opt(s, "rock_a", ());
    let rb_cfg = n::opt(s, "rock_b", ());
    let rock_a = build_sub_rock("rock_a", m_main, def_a, ra_cfg, dl);
    let rock_b = build_sub_rock("rock_b", m_main, def_b, rb_cfg, dl);
    if rb_cfg == () || !rb_cfg.contains("at") || rb_cfg.at == () {
        rock_b = rock_b.moved([span, 0.0, 0.0]);
    }
    let res = rock_connect("rock_conn", m_main, rock_a, rock_b, #{
        format: fmt,
        seed: seed,
        width_mm: width,
        clearance_mm: clearance,
        deck_z_mm: deck_z,
        overhang_reach_mm: reach,
        walkway_width_mm: width,
        walkway_headroom_mm: headroom,
        max_grade_deg: max_grade,
        weathering: weather,
        strata: strata,
        crumble: crumble,
        subdiv: if dl >= 2 { 4 } else if dl == 1 { 3 } else { 2 },
        decimate_tol: if dl >= 2 { 0.0 } else if dl == 1 { 1.5 } else { 4.0 }
    });
    m.add_rock_result(res);
    m.report("rock", #{
        mode: mode,
        connect_format: fmt,
        metrics: res.metrics,
        prune_stats: res.prune_stats,
        waypoints: res.waypoints,
        clearance_mm: res.clearance_mm,
        seed: seed
    });
    m
}
