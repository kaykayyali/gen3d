// Reusable shrouded multi-blade rotating axial fan with flared bell-mouth venturi shroud, bolted mounting ears,
// twisted cambered airfoil blades (`loft_frames`), domed spinner nose cone, rear motor spider, and wire safety guard.
// Mounting base sits at Z = 0 facing -Z; shroud, impeller and guard protrude along +Z.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a reusable bell-mouth shrouded axial fan with twisted airfoil blades, spinner cone, wire guard, mounting ears and optional plenum mount shaft",
       fits: #{ kind: "fan", min: [240, 240, 40], max: [1200, 1200, 320], styles: ["industrial", "old works"], ports: ["mount", "airflow"], swings: true },
       moves: "the pitched airfoil impeller and spinner cone rotate freely about +Z",
       units: "mm",
       fields: #{
           radius: "clear inner shroud radius in mm, 100 to 550 (280)",
           shroud_h: "height of bell-mouth shroud collar along +Z in mm, 36 to 140 (56)",
           blades: "number of impeller blades, 3 to 8 (5)",
           angle: "initial impeller rotation angle in degrees, 0 to 360 (25)",
           guard: "true to add concentric wire guard rings and cross bars (true)",
           hub_drop: "optional stationary center mount shaft dropping below Z = 0 in mm, 0 to 180 (0)",
           paint: "paint of shroud collar and blades (steel)",
           trim: "paint of hub, guard, spider and mount shaft (iron)"
       },
       places: #{ base: "mounting ring plane at Z = 0 facing -Z" },
       example: #{ radius: 280, shroud_h: 56, blades: 5, angle: 25, guard: true, hub_drop: 0, paint: "steel", trim: "iron" } }
}

fn make(s) {
    n::fields(s, ["radius", "shroud_h", "blades", "angle", "guard", "hub_drop", "paint", "trim"]);
    let r = n::opt(s, "radius", 280.0);
    if r < 100.0 || r > 550.0 { throw `radius must be 100..550 mm, not ${r}`; }
    let sh = n::opt(s, "shroud_h", 56.0);
    if sh < 36.0 || sh > 140.0 { throw `shroud_h must be 36..140 mm, not ${sh}`; }
    let nb = n::opt(s, "blades", 5.0).round().to_int();
    if nb < 3 || nb > 8 { throw `blades must be 3..8, not ${nb}`; }
    let ang = n::opt(s, "angle", 25.0);
    let has_guard = if s.contains("guard") && s.guard != () { s.guard } else { true };
    let drop = n::opt(s, "hub_drop", 0.0);
    if drop < 0.0 || drop > 180.0 { throw `hub_drop must be 0..180 mm, not ${drop}`; }

    let mp = n::paint(n::opt(s, "paint", "steel"));
    let mt = n::paint(n::opt(s, "trim", "iron"));
    let bs = n::bright();
    let dl = detail_level();
    let steps = if dl >= 2 { 40 } else if dl == 1 { 24 } else { std::circle_sides(r) };
    let wall_t = std::style_scale(22.0, 1.15, 1.35);

    let m = model();
    let fixed = [];
    let mv = [];

    // ---- 1. Shroud: flared bell-mouth venturi lathe profile at med/hero detail, clean band at low
    if dl >= 1 {
        let rim = wall_t + 14.0;
        let flare = n::lo(16.0, wall_t * 0.72);
        let prof = [
            [r - 2.0, 0.0],
            [r + rim, 0.0],
            [r + rim, 10.0],
            [r + wall_t * 0.72, 13.0],
            [r + wall_t * 0.72, sh - 16.0],
            [r + wall_t * 0.72 + flare * 0.45, sh - 8.0],
            [r + wall_t * 0.72 + flare, sh - 3.0],
            [r + wall_t * 0.72 + flare, sh],
            [r + 6.0, sh],
            [r + 1.0, sh - 7.0],
            [r - 2.0, sh - 18.0]
        ];
        fixed.push(lathe("shroud", mp, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], prof, steps));
        // 4 rounded bolted flange mounting ears around the base rim
        let ear_w = n::lo(42.0, r * 0.24);
        let ear_reach = n::lo(38.0, r * 0.20);
        for ea in [45.0, 135.0, 225.0, 315.0] {
            let rad = ea * PI() / 180.0;
            let eo = [(r + rim - 4.0) * rad.cos(), (r + rim - 4.0) * rad.sin(), 0.0];
            fixed.append(hw::mount_ear_xy(`ear_${ea.round().to_int()}`, mp, bs, eo, ea, ear_w, ear_reach, 10.0, true));
        }
    } else {
        fixed.push(n::band("shroud", mp, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], r - 2.0, r + wall_t, 0.0, sh, steps));
    }

    // ---- 2. Optional concentric wire safety guard anchored on shroud top rim
    let guard_bot = if has_guard { sh - 11.0 } else { sh };
    if has_guard {
        let gz = sh - 6.0;
        let wire_r = std::style_scale(4.5, 1.15, 1.4);
        let fracs = if dl >= 2 { [0.30, 0.54, 0.77, 0.96] } else { [0.42, 0.72, 0.96] };
        let g_steps = if dl >= 2 { 32 } else if dl == 1 { 20 } else { steps };
        for frac in fracs {
            let rg = r * frac;
            let pts = [];
            for k in 0..g_steps {
                let a = 2.0 * PI() * k.to_float() / g_steps.to_float();
                pts.push([rg * a.cos(), rg * a.sin(), gz]);
            }
            fixed.push(loop_tube(`guard_ring_${frac}`, mt, pts, wire_r, if dl >= 2 { 8 } else { 6 }));
        }
        let bar_r = std::style_scale(5.0, 1.15, 1.4);
        let bar_end = r + wall_t * 0.65;
        fixed.push(rod("guard_bar_x", mt, [-bar_end, 0.0, gz], [bar_end, 0.0, gz], bar_r, if dl >= 2 { 8 } else { 6 }));
        fixed.push(rod("guard_bar_y", mt, [0.0, -bar_end, gz], [0.0, bar_end, gz], bar_r, if dl >= 2 { 8 } else { 6 }));
        if dl >= 2 {
            // Small eyelet anchor bosses where guard bars screw into the bell-mouth lip
            for ba in [0.0, 90.0, 180.0, 270.0] {
                let a = ba * PI() / 180.0;
                let bo = [(r + wall_t * 0.48) * a.cos(), (r + wall_t * 0.48) * a.sin(), sh - 8.0];
                fixed.push(rod(`guard_boss_${ba.round().to_int()}`, bs, bo, [bo[0], bo[1], sh + 3.0], 7.0, 8));
            }
        }
    }

    // ---- 3. Impeller hub, domed spinner nose cone, rear spider & twisted airfoil blades
    let hub_r = n::hi(26.0, r * 0.24);
    let hub_z0 = if dl >= 1 && sh >= 48.0 { 10.0 } else { 2.0 };
    let hub_top = n::lo(guard_bot - 12.0, n::hi(hub_z0 + 14.0, sh * 0.58));
    let hub_zc = (hub_z0 + hub_top) / 2.0;

    if dl >= 1 {
        let cone_h = n::lo(guard_bot - 4.0, hub_top + 11.0);
        let hub_prof = [
            [0.0, hub_z0], [hub_r, hub_z0], [hub_r, hub_top - 4.0],
            [hub_r * 0.86, hub_top + 2.0], [hub_r * 0.48, cone_h - 3.0], [0.0, cone_h]
        ];
        mv.push(lathe("hub", mt, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], hub_prof, if dl >= 2 { 24 } else { 14 }));
        if dl >= 2 {
            mv.push(n::hex("spinner_nut", bs, [0.0, 0.0, cone_h - 1.5], [0.0, 0.0, 1.0], n::lo(16.0, hub_r * 0.42), 5.0));
        }
        // Stationary 3-arm motor spider connecting bearing boss to shroud base (strictly below hub_z0)
        if hub_z0 >= 8.0 {
            for si in 0..3 {
                let sa = 2.0 * PI() * si.to_float() / 3.0 + 0.52;
                fixed.push(rod(`spider_${si}`, mt, [0.0, 0.0, 4.0], [(r + 4.0) * sa.cos(), (r + 4.0) * sa.sin(), 4.0], 4.0, 6));
            }
        }
    } else {
        mv.push(rod("hub", mt, [0.0, 0.0, hub_z0], [0.0, 0.0, hub_top], hub_r, 12));
    }

    // Stationary center bearing shaft meeting hub underside flush (reaches Z = 0 even when hub_drop == 0)
    fixed.push(rod("mount_shaft", mt, [0.0, 0.0, -drop], [0.0, 0.0, hub_z0], n::lo(14.0, hub_r * 0.48), if dl >= 2 { 16 } else { 8 }));

    let r_out = r - n::hi(18.0, r * 0.09);
    let max_half_z = n::hi(3.5, n::lo(hub_zc - (hub_z0 + 0.5), guard_bot - 3.5 - hub_zc));
    let max_blade_w = n::hi(22.0, n::lo(72.0, n::lo(r * 0.24, (max_half_z - 3.5) / 0.24)));

    for bi in 0..nb {
        let a = ang + 360.0 * bi.to_float() / nb.to_float();
        let bl = if dl >= 1 {
            hw::airfoil_blade(`blade_${bi}`, mp, hub_r * 0.45, r_out, hub_zc, max_blade_w * 0.80, max_blade_w, 6.0, 26.0, 12.0)
                .turned([0.0, 0.0, hub_zc], [0.0, 0.0, 1.0], a)
        } else {
            n::crate(`blade_${bi}`, mp, [r_out * 0.5 - 7.0, 0.0, hub_zc], r_out + 14.0, max_blade_w, 9.0)
                .turned([0.0, 0.0, hub_zc], [1.0, 0.0, 0.0], 14.0)
                .turned([0.0, 0.0, hub_zc], [0.0, 0.0, 1.0], a)
        };
        mv.push(bl);
    }

    m.add(fixed);
    m.add(mv);
    m.turns(mv, [0.0, 0.0, hub_zc], [0.0, 0.0, 1.0], 0.0, 360.0);
    m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [2.0 * r, 2.0 * r]);
    m.port("mount", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], #{ kind: "fan_mount", size: 2.0 * r, gender: "male", radius: r });
    m.port("airflow", [0.0, 0.0, sh], [0.0, 0.0, 1.0], #{ kind: "airflow", size: 2.0 * r, gender: "sym", radius: r });
    m.report("axial_fan", #{ radius: r, shroud_h: sh, blades: nb, guard: has_guard, hub_drop: drop, detail: dl });
    m
}
