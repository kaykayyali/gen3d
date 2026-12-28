// Heavy-duty industrial swivel caster wheel with 4-hole square top plate or threaded stem,
// ball-bearing swivel raceway, stamped U-fork yoke (mirrored), hex axle bolt + nut, and
// spoked/solid rubber-tired wheel. Wheel bottom rests at Z = 0, mount plate/stem at Z = total_h.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a heavy-duty industrial swivel caster wheel with bolted top plate or stem, bearing raceway, U-fork yoke, axle bolt and spoked or solid rubber-tired wheel",
       fits: #{ kind: "caster", min: [50, 50, 75], max: [320, 320, 420], styles: ["industrial", "old works"], ports: ["mount"] },
       units: "mm",
       fields: #{
           wheel_d: "outer rubber tire diameter in mm, 60 to 300 (150)",
           wheel_w: "tire tread width in mm, 24 to 80 (44)",
           swivel_deg: "caster fork swivel rotation about Z in degrees, 0 to 360 (0)",
           brake: "true to add rear foot brake pedal lever (false)",
           mount: "plate or stem (plate)",
           wheel: "spoked or solid (spoked)",
           paint: "paint of wheel core (iron)",
           trim: "paint of fork yoke, raceway and top plate (galv)"
       },
       places: #{ ground: "wheel floor contact at Z = 0 facing -Z" },
       example: #{ wheel_d: 150, wheel_w: 44, swivel_deg: 25, brake: false, mount: "plate", wheel: "spoked" } }
}

fn make(s) {
    n::fields(s, ["wheel_d", "wheel_w", "swivel_deg", "brake", "mount", "wheel", "paint", "trim"]);
    let wd = n::opt(s, "wheel_d", 150.0);
    let ww = n::opt(s, "wheel_w", 44.0);
    let sw = n::opt(s, "swivel_deg", 0.0);
    let mount_k = n::opt(s, "mount", "plate");
    let wheel_k = n::opt(s, "wheel", "spoked");
    if wd < 60.0 || wd > 300.0 { throw `wheel_d must be 60..300 mm, not ${wd}`; }
    if ww < 24.0 || ww > 80.0 { throw `wheel_w must be 24..80 mm, not ${ww}`; }
    if mount_k != "plate" && mount_k != "stem" { throw `mount must be plate or stem, not ${mount_k}`; }
    if wheel_k != "spoked" && wheel_k != "solid" { throw `wheel must be spoked or solid, not ${wheel_k}`; }
    let has_brake = if s.contains("brake") && s.brake != () { s.brake } else { false };

    let mw = n::paint(n::opt(s, "paint", "iron"));
    let mf = n::paint(n::opt(s, "trim", "galv"));
    let rub = n::rubber();
    let bs = n::bright();
    let dl = detail_level();

    let wr = wd * 0.5;
    let hw_w = ww * 0.5;
    let trail = wr * 0.42;           // caster axle offset behind swivel axis (toward +Y)
    let yoke_t = n::hi(5.0, wd * 0.045);
    let yoke_x = hw_w + yoke_t + 3.0;
    let race_z = wd + n::hi(12.0, wd * 0.14);
    let race_h = n::hi(14.0, wd * 0.12);
    let plate_t = n::hi(6.0, wd * 0.055);
    let total_h = if mount_k == "plate" { race_z + race_h + plate_t } else { race_z + race_h + n::hi(32.0, wd * 0.25) };
    let sides = if dl >= 2 { 28 } else if dl == 1 { 20 } else { 12 };
    let m = model();

    let fork = [];

    // ---- 1. Rubber tire + spoked or solid metal wheel centered at (0, trail, wr)
    let tire_r_in = wr * 0.78;
    let tire_chamf = n::lo(4.0, ww * 0.16);
    let t_prof = [
        [tire_r_in, -hw_w], [wr - tire_chamf, -hw_w], [wr, -hw_w + tire_chamf],
        [wr, hw_w - tire_chamf], [wr - tire_chamf, hw_w], [tire_r_in, hw_w]
    ];
    fork.push(lathe("tire", rub, [0.0, trail, wr], [1.0, 0.0, 0.0], t_prof, sides));
    // Swap lathe axis: `lathe` builds along +X cleanly using local axis = [1,0,0]
    let hub_r = wr * 0.28;
    fork.push(n::drum("wheel_hub", mw, [-hw_w - 2.0, trail, wr], [1.0, 0.0, 0.0], hub_r, 0.0, ww + 4.0, if dl >= 2 { 18 } else { 12 }));
    fork.push(n::band("wheel_rim", mw, [-hw_w * 0.88, trail, wr], [1.0, 0.0, 0.0], tire_r_in - n::hi(8.0, wr * 0.14), tire_r_in + 2.0, 0.0, ww * 0.88, sides));
    if wheel_k == "spoked" {
        let n_sp = if dl >= 2 { 6 } else { 5 };
        for i in 0..n_sp {
            let a = 2.0 * PI() * i.to_float() / n_sp.to_float();
            let sy = trail + (tire_r_in - 3.0) * a.cos();
            let sz = wr + (tire_r_in - 3.0) * a.sin();
            fork.push(rod(`spoke_${i}`, mw, [0.0, trail, wr], [0.0, sy, sz], n::hi(4.5, ww * 0.15), if dl >= 2 { 8 } else { 6 }));
        }
    } else {
        fork.push(n::drum("wheel_web", mw, [-hw_w * 0.45, trail, wr], [1.0, 0.0, 0.0], tire_r_in + 1.0, 0.0, ww * 0.45, sides));
    }

    // ---- 2. Stamped steel U-fork yoke (left built, right mirrored) + hex axle bolt & nut
    let fork_poly = [
        [-wr * 0.22, wr * 0.72],
        [trail + wr * 0.28, wr * 0.72],
        [trail + wr * 0.28, race_z + 2.0],
        [-wr * 0.45, race_z + 2.0],
        [-wr * 0.45, race_z - n::hi(14.0, wr * 0.24)]
    ];
    let fl = extrude("fork_arm_l", mf, fork_poly, [], yoke_t)
        .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
        .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
        .moved([-yoke_x - yoke_t * 0.5, 0.0, 0.0]);
    fork.push(fl);
    fork.push(fl.mirrored([1.0, 0.0, 0.0]).named("fork_arm_r"));
    // Fork top bridge crown uniting both legs under the swivel raceway
    let crown_w = 2.0 * yoke_x + yoke_t;
    let crown_d = trail + wr * 0.74;
    if dl >= 1 {
        fork.push(hw::bevel_box("fork_crown", mf, [0.0, trail * 0.36, race_z - 3.0], crown_w, crown_d, n::hi(12.0, wd * 0.10), 2.5));
    } else {
        fork.push(n::crate("fork_crown", mf, [0.0, trail * 0.36, race_z - 3.0], crown_w, crown_d, n::hi(12.0, wd * 0.10)));
    }
    // Axle bolt shaft + hex head/nut
    fork.push(rod("axle", bs, [-(yoke_x + yoke_t), trail, wr], [yoke_x + yoke_t, trail, wr], n::hi(5.0, wd * 0.055), if dl >= 2 { 12 } else { 8 }));
    if dl >= 1 {
        fork.append(hw::bolt_washer("axle_head", bs, [yoke_x + yoke_t * 0.5, trail, wr], [1.0, 0.0, 0.0], n::hi(12.0, wd * 0.11), n::hi(6.0, wd * 0.06)));
        fork.append(hw::bolt_washer("axle_nut", bs, [-(yoke_x + yoke_t * 0.5), trail, wr], [-1.0, 0.0, 0.0], n::hi(12.0, wd * 0.11), n::hi(6.0, wd * 0.06)));
    } else {
        fork.push(n::hex("axle_head", bs, [yoke_x + yoke_t * 0.5, trail, wr], [1.0, 0.0, 0.0], n::hi(12.0, wd * 0.11), n::hi(6.0, wd * 0.06)));
        fork.push(n::hex("axle_nut", bs, [-(yoke_x + yoke_t * 0.5), trail, wr], [-1.0, 0.0, 0.0], n::hi(12.0, wd * 0.11), n::hi(6.0, wd * 0.06)));
    }

    // Optional foot brake pedal lever protruding behind fork
    if has_brake {
        let bp_y = trail + wr * 0.85;
        let bp_z = wr * 1.48;
        fork.push(rod("brake_arm", mf, [0.0, trail + wr * 0.25, race_z - 12.0], [0.0, bp_y, bp_z], n::hi(5.0, wd * 0.045), 8));
        if dl >= 1 {
            fork.push(hw::bevel_box("brake_pad", n::paint("oxblood"), [0.0, bp_y + 12.0, bp_z], n::hi(28.0, ww * 0.85), 34.0, 10.0, 2.0));
        } else {
            fork.push(n::crate("brake_pad", n::paint("oxblood"), [0.0, bp_y + 12.0, bp_z], n::hi(28.0, ww * 0.85), 32.0, 10.0));
        }
    }

    // Apply fork swivel rotation about Z axis through (0, 0, 0)
    for p in fork {
        m.add(p.turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], sw));
    }

    // ---- 3. Swivel ball-bearing raceway collar + top mounting plate or threaded stem
    let race_r = n::hi(22.0, ww * 0.72);
    m.add(n::drum("race_collar", mf, [0.0, 0.0, race_z], [0.0, 0.0, 1.0], race_r, 0.0, race_h + 2.0, sides));
    if dl >= 2 {
        // Subtle recessed bearing ball ring around raceway waist
        m.add(n::band("race_ring", bs, [0.0, 0.0, race_z + race_h * 0.36], [0.0, 0.0, 1.0], race_r - 2.0, race_r + 3.0, 0.0, race_h * 0.28, sides));
    }

    let plate_w = n::hi(62.0, wd * 0.62);
    if mount_k == "plate" {
        let pz = race_z + race_h + plate_t * 0.5;
        if dl >= 1 {
            m.add(hw::bevel_box("top_plate", mf, [0.0, 0.0, pz], plate_w, plate_w, plate_t, 2.5));
            for gx in [-1.0, 1.0] {
                for gy in [-1.0, 1.0] {
                    m.add(hw::bolt_washer(`plate_b_${gx}_${gy}`, bs, [gx * plate_w * 0.34, gy * plate_w * 0.34, race_z + race_h], [0.0, 0.0, -1.0], n::hi(9.0, plate_w * 0.12), n::hi(4.5, plate_t * 0.7)));
                }
            }
        } else {
            m.add(n::crate("top_plate", mf, [0.0, 0.0, pz], plate_w, plate_w, plate_t));
        }
        m.port("mount", [0.0, 0.0, total_h], [0.0, 0.0, 1.0], #{ kind: "caster_mount", size: plate_w, gender: "male", radius: plate_w * 0.5 });
    } else {
        let stem_r = n::hi(8.0, wd * 0.075);
        m.add(rod("stem", bs, [0.0, 0.0, race_z + race_h - 2.0], [0.0, 0.0, total_h], stem_r, if dl >= 2 { 14 } else { 8 }));
        m.port("mount", [0.0, 0.0, total_h], [0.0, 0.0, 1.0], #{ kind: "caster_mount", size: stem_r * 2.0, gender: "male", radius: stem_r });
    }

    m.site("ground", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [plate_w, plate_w]);
    m.report("caster_wheel", #{ wheel_d: wd, wheel_w: ww, swivel_deg: sw, mount: mount_k, wheel: wheel_k, total_h: total_h });
    m
}
