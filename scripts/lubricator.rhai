// A mechanical sight-feed lubricator: a brass box with a glass for each feed and a ratchet arm. Stands on z = 0; feed i of k leaves upward at x = -w/2 + w (i + 0.5) / k, z = height + 50.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "sub_assembly", makes: "a brass sight-feed lubricator",
       units: "mm",
       fields: #{ feeds: "(4)", size: "[width, depth, height] (150, 90, 110)" },
       example: #{ feeds: 4 } }
}
fn make(s) {
    n::fields(s, ["feeds", "size"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let k = n::opt(s, "feeds", 4.0).to_int(); let sz = n::opt(s, "size", [150.0, 90.0, 110.0]); let w = num(sz[0]); let d = num(sz[1]); let h = num(sz[2]); let br = n::brass();
    m.add(n::cast("box", br, [0.0, 0.0, h / 2.0], w, d, h, 5.0));
    for i in 0..k { let x = -w / 2.0 + w * (i.to_float() + 0.5) / k.to_float(); m.add(rod(`glass${i}`, n::glass(), [x, 0.0, h - 2.0], [x, 0.0, h + 40.0], 9.0, 6)); m.add(rod(`union${i}`, br, [x, 0.0, h + 38.0], [x, 0.0, h + 50.0], 7.0, 6)); }
    m.add(n::cast("lid", br, [0.0, 0.0, h + 4.0], w + 10.0, d + 10.0, 8.0, 3.0));
    m.add(n::corners("lid_screw", n::bright(), [0.0, 0.0, h + 8.0], X, Y, Z, w - 10.0, d - 14.0, 9.0, 3.5));
    m.add(n::sq("lid_hinge", br, [-w / 2.0 + 14.0, d / 2.0 + 5.0, h + 4.0], [w / 2.0 - 14.0, d / 2.0 + 5.0, h + 4.0], 8.0));
    m.add(n::band("level_bezel", br, [0.0, -d / 2.0, 0.45 * h], F, 0.0, 0.2 * h, 0.0, 6.0, 10));
    m.add(rod("level_glass", n::glass(), [0.0, -d / 2.0 - 4.0, 0.45 * h], [0.0, -d / 2.0 - 8.0, 0.45 * h], 0.14 * h, 10));
    m.add(rod("drain_plug", br, [w / 2.0 - 20.0, -d / 2.0, 14.0], [w / 2.0 - 20.0, -d / 2.0 - 12.0, 14.0], 7.0, 6));
    m.add(rod("ratchet_arm", n::bright(), [w / 2.0, 0.0, 0.6 * h], [w / 2.0 + 14.0, -70.0, 0.6 * h + 40.0], 5.0, 5));
    m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [w, d]);
    m.port("feed_out", [0.0, 0.0, h + 50.0], Z, #{ kind: "oil_feed", size: w, gender: "male", radius: 7.0 });
    m
}
