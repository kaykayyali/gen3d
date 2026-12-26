// Reusable shrouded multi-blade rotating axial fan with concentric wire safety guard and optional center mount shaft.
// Mounting base sits at Z = 0 facing -Z; shroud collar, impeller and guard protrude along +Z.
import "_works" as n;
import "_standards" as std;

fn help() {
    #{ role: "sub_assembly",
       makes: "a reusable shrouded rotating axial fan with pitched impeller blades, concentric wire guard and optional plenum mount shaft",
       fits: #{ kind: "fan", min: [240, 240, 40], max: [1200, 1200, 320], styles: ["industrial", "old works"], ports: ["mount", "airflow"], swings: true },
       moves: "the pitched impeller rotates freely about +Z",
       units: "mm",
       fields: #{
           radius: "clear inner shroud radius in mm, 100 to 550 (280)",
           shroud_h: "height of cylindrical shroud collar along +Z in mm, 36 to 140 (56)",
           blades: "number of pitched impeller blades, 3 to 8 (5)",
           angle: "initial impeller rotation angle in degrees, 0 to 360 (25)",
           guard: "true to add concentric wire guard rings and cross bars (true)",
           hub_drop: "optional stationary center mount shaft dropping below Z = 0 in mm, 0 to 180 (0)",
           paint: "paint of shroud collar and blades (steel)",
           trim: "paint of hub, guard and mount shaft (iron)"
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
    let steps = std::circle_sides(r);
    let wall_t = std::style_scale(22.0, 1.15, 1.35);

    let m = model();
    let fixed = [];
    let mv = [];

    // ---- 1. Cylindrical shroud collar resting at Z = 0..sh
    fixed.push(n::band("shroud", mp, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], r - 2.0, r + wall_t, 0.0, sh, steps));

    // ---- 2. Optional concentric wire safety guard anchored on the shroud rim
    if has_guard {
        let gz = sh - 6.0;
        let wire_r = std::style_scale(4.5, 1.15, 1.4);
        for frac in [0.42, 0.72, 0.96] {
            let rg = r * frac;
            let pts = [];
            for k in 0..steps {
                let a = 2.0 * PI() * k.to_float() / steps.to_float();
                pts.push([rg * a.cos(), rg * a.sin(), gz]);
            }
            fixed.push(loop_tube(`guard_ring_${frac}`, mt, pts, wire_r, 6));
        }
        let bar_r = std::style_scale(5.0, 1.15, 1.4);
        fixed.push(rod("guard_bar_x", mt, [-r - wall_t * 0.55, 0.0, gz], [r + wall_t * 0.55, 0.0, gz], bar_r, 6));
        fixed.push(rod("guard_bar_y", mt, [0.0, -r - wall_t * 0.55, gz], [0.0, r + wall_t * 0.55, gz], bar_r, 6));
    }

    // ---- 3. Rotating impeller hub + pitched blades (always above Z = 0 when hub_drop == 0, clear below guard)
    let hub_r = n::hi(26.0, r * 0.24);
    let guard_bot = if has_guard { sh - 11.0 } else { sh };
    let hub_z0 = 2.0;
    let hub_top = n::lo(guard_bot - 12.0, n::hi(16.0, sh * 0.56));
    let hub_zc = (hub_z0 + hub_top) / 2.0;
    let max_pitch_z = n::hi(3.5, n::lo(hub_zc - 1.5, guard_bot - 3.5 - hub_zc) - 4.5);
    let max_blade_w = n::hi(24.0, n::lo(72.0, n::lo(r * 0.24, max_pitch_z / 0.121)));

    mv.push(rod("hub", mt, [0.0, 0.0, hub_z0], [0.0, 0.0, hub_top], hub_r, 12));
    // Stationary center bearing shaft meeting hub underside flush (reaches Z = 0 even when hub_drop == 0)
    fixed.push(rod("mount_shaft", mt, [0.0, 0.0, -drop], [0.0, 0.0, hub_z0], n::lo(14.0, hub_r * 0.48), 8));

    let r_out = r - n::hi(18.0, r * 0.09);
    for bi in 0..nb {
        let a = ang + 360.0 * bi.to_float() / nb.to_float();
        let bl = n::crate(`blade_${bi}`, mp, [r_out * 0.5 - 7.0, 0.0, hub_zc], r_out + 14.0, max_blade_w, 9.0)
            .turned([0.0, 0.0, hub_zc], [1.0, 0.0, 0.0], 14.0)
            .turned([0.0, 0.0, hub_zc], [0.0, 0.0, 1.0], a);
        mv.push(bl);
    }

    m.add(fixed);
    m.add(mv);
    m.turns(mv, [0.0, 0.0, hub_zc], [0.0, 0.0, 1.0], 0.0, 360.0);
    m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [2.0 * r, 2.0 * r]);
    m.port("mount", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], #{ kind: "fan_mount", size: 2.0 * r, gender: "male", radius: r });
    m.port("airflow", [0.0, 0.0, sh], [0.0, 0.0, 1.0], #{ kind: "airflow", size: 2.0 * r, gender: "sym", radius: r });
    m.report("axial_fan", #{ radius: r, shroud_h: sh, blades: nb, guard: has_guard, hub_drop: drop });
    m
}
