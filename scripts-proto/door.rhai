// PROTOTYPE: a building door for an opening, made the way a steel doorset is made (brief: door.md). A pressed steel frame
// with a face that laps onto the wall, a rebate and a stop; a 45 mm leaf on two butt hinges; a threshold; one of five leaf
// constructions and one of three hardware sets. Frame and hardware keep their real size; only the leaf follows the opening.
// Built inside x +-w/2, z 0..h; the room is at -y and the leaf opens into it. Over 1300 wide there are two leaves.
import "_proto" as pr;
import "_door" as k;

fn help() {
    #{ makes: "PROTOTYPE: a walk-through steel door in its frame for a wall opening: 5 leaf constructions x 3 hardware sets, one leaf or two",
       fits: #{ kind: "door", min: [700, 100, 1900], max: [2400, 1000, 2600], clear: 1300, trim: 45, styles: [], ports: [], swings: true },
       moves: "each leaf turns on its two hinges",
       units: "mm; inside x +-width/2, z 0..height; the wall's room side is at y = -thickness/2 and the leaf opens to -y. The frame's face laps 40 onto the wall round the opening and stands 12 proud of it",
       fields: #{ box: "[width of the opening, wall thickness, height of the opening] (needed)",
                  style: "any; it does not change the door yet",
                  seed: "another number, another door: construction, hardware, hand, paint and how far it stands open, unless given",
                  construction: "flush, panel (pressed panels), louvre (blade bank), vision (window: slit, half or porthole), plate (straps, brace and rivets)",
                  hardware: "lever (lever on rose or plate, closer), panic (push bar at the back, pull and kick plates), wheel (handwheel with lock bars)",
                  open: "degrees, 0 shut to 105; with two leaves the active one opens",
                  hand: "left or right: the side of the hinges (of the active leaf) seen from the room",
                  colors: "{leaf, frame, hardware}: each [r, g, b] 0..1; a material is named by role and colour, so one paint is one material on every door" },
       places: #{ leaf: "site leaf_front on the active leaf, a clear patch for a sign; give positions as if shut, it swings with the leaf" },
       example: #{ box: [900, 150, 2100], seed: 3, construction: "vision", hardware: "lever", open: 30 } }
}

fn make(s) {
    let a = pr::ask(s);
    for key in s.keys() { if !["box", "style", "seed", "construction", "hardware", "open", "hand", "colors"].contains(key) { throw `unknown field ${key}; the fields are box, style, seed, construction, hardware, open, hand, colors`; } }
    let W = a.w; let D = a.d; let H = a.h;
    if W < 700.0 || W > 2400.0 { throw `the opening is ${W} wide: a door takes 700 to 2400`; }
    if H < 1900.0 || H > 2600.0 { throw `the opening is ${H} high: a door takes 1900 to 2600`; }
    if D < 100.0 { throw `the wall is ${D} thick: the frame needs 100`; }
    let cons_all = ["flush", "panel", "louvre", "vision", "plate"]; let hw_all = ["lever", "panic", "wheel"];
    let v15 = (dice(a.seed, 1) * 15.0).to_int() % 15;
    let cons = k::given(s, "construction", cons_all[v15 % 5]);
    let hw = k::given(s, "hardware", hw_all[v15 / 5]);
    if !cons_all.contains(cons) { throw `construction must be one of ${cons_all}, not ${cons}`; }
    if !hw_all.contains(hw) { throw `hardware must be one of ${hw_all}, not ${hw}`; }
    let hand = k::given(s, "hand", pr::pick(a.seed, 2, ["left", "right"]));
    if hand != "left" && hand != "right" { throw `hand is left or right, not ${hand}`; }
    let open = num(k::given(s, "open", pr::pick(a.seed, 3, [0.0, 0.0, 0.0, 18.0, 80.0])));
    if open < 0.0 || open > 105.0 { throw `open ${open} must be between 0 and 105`; }

    // paint by role; the name carries the colour
    let pal = [[[0.16, 0.33, 0.24], [0.08, 0.09, 0.09]], [[0.62, 0.42, 0.08], [0.09, 0.09, 0.1]], [[0.2, 0.3, 0.45], [0.5, 0.52, 0.53]],
               [[0.45, 0.14, 0.1], [0.1, 0.1, 0.11]], [[0.4, 0.42, 0.41], [0.17, 0.19, 0.19]], [[0.72, 0.71, 0.66], [0.22, 0.25, 0.27]]];
    let pc = pr::pick(a.seed, 4, pal);
    let col = #{ leaf: pc[0], frame: pc[1], hardware: if dice(a.seed, 5) < 0.75 { [0.62, 0.63, 0.64] } else { [0.06, 0.06, 0.065] } };
    if s.contains("colors") && s.colors != () {
        if type_of(s.colors) != "map" { throw "colors is {leaf, frame, hardware}, each [r, g, b]"; }
        for r in s.colors.keys() {
            if !["leaf", "frame", "hardware"].contains(r) { throw `colors has the roles leaf, frame and hardware, not ${r}`; }
            let c3 = s.colors[r];
            if type_of(c3) != "array" || c3.len() != 3 { throw `colors.${r} is [r, g, b], each 0 to 1`; }
            col[r] = [num(c3[0]), num(c3[1]), num(c3[2])];
        }
    }
    let c = #{ seed: a.seed, cons: cons, hw: hw, D: D,
        paint: mat(`M_Door_Leaf_${k::hex(col.leaf)}`, col.leaf, 0.1, 0.5, "powder_coat"),
        frame: mat(`M_Door_Frame_${k::hex(col.frame)}`, col.frame, 0.2, 0.5, "powder_coat"),
        steel: mat(`M_Door_Hardware_${k::hex(col.hardware)}`, col.hardware, 1.0, 0.36, "steel"),
        glass: mat("M_Door_Glass", [0.04, 0.08, 0.09], 0.0, 0.06),
        // the fixed sizes of a steel doorset
        J: 34.0, S: 16.0, P: 12.0, T: 40.0, tl: 45.0, g: 3.0, R: 48.0, rb: 8.5, th: 12.0 };
    let yw = -D / 2.0;                 // the wall's room face
    c.yf = yw - c.P;                   // the frame's face, and the leaf's front
    c.yb = pr::lo(D / 2.0, yw + 220.0);
    let xl = -W / 2.0; let xr = W / 2.0;
    let zb = c.th + 4.0; let zt = H - c.J - c.g;
    c.zb = zb; c.zt = zt;

    let m = model();
    let two = W > 1300.0;
    let lx0 = xl + c.J + c.g; let lx1 = xr - c.J - c.g;
    let L = if two { (lx1 - lx0 - 4.0) / 2.0 } else { lx1 - lx0 };
    let left = #{ xh: lx0, sx: 1.0, L: L, tag: "" }; let right = #{ xh: lx1, sx: -1.0, L: L, tag: "" };
    let act = if hand == "left" { left } else { right };
    let leaves = [act];
    if two { let other = if hand == "left" { right } else { left }; other.tag = "2"; leaves.push(other); }

    // the frame: two jambs and a head, each a face that laps the wall, a body in the opening and a stop; one solid
    let fr = k::frame(c, xl, xr, yw, H);
    let fixed = [];
    let strikes = [];
    if !two {
        // the strike: a plate on the jamb's rebate with the hole the latch bolt falls in
        let xj = act.xh + act.sx * (L + c.g);
        let hole = k::blk("x", c.steel, xj - act.sx * 2.0, xj + act.sx * 13.0, c.yf + 15.0, c.yf + 30.0, 1006.0, 1034.0);
        fr = cut(fr, [hole]);
        strikes.push(cut(k::blk("strike", c.steel, xj - act.sx * 0.6, xj + act.sx * 1.5, c.yf + 5.0, c.yf + 39.0, 955.0, 1085.0), [hole]).named("strike"));
    }
    fixed.push(fr.named("frame"));
    fixed += strikes;
    fixed.push(k::threshold(c, xl, xr));
    fixed.push(k::seal(c, xl, xr, H));

    let n = 0;
    for lf in leaves {
        let active = n == 0;
        let deg = if active { -lf.sx * open } else { 0.0 };
        let o = [lf.xh - lf.sx * c.g / 2.0, c.yf - c.rb, 0.0];
        let ax = [0.0, 0.0, 1.0];
        let built = k::leaf(c, lf, active);
        let mv = built.mv;
        for z in [zt - 240.0, zb + 260.0] {
            let hn = if z > 1000.0 { "top" } else { "bottom" };
            let h = k::hinge(c, lf, z, `hinge${lf.tag}_${hn}`);
            fixed.push(h[0]); mv.push(h[1]);
        }
        if active && hw == "lever" {
            let cl = k::closer(c, lf, o, deg);
            mv.push(cl[0]); fixed.push(cl[1]);
        }
        let turned = [];
        for p in mv { turned.push(p.turned(o, ax, deg)); }
        m.add(turned);
        m.turns(turned, o, ax, -deg, -lf.sx * 105.0 - deg);
        if active {
            m.site("leaf_front", [0.0, -1.0, 0.0], [lf.xh + lf.sx * built.sign[0], c.yf - built.off, built.sign[1]], [built.sign[2], built.sign[3]]);
            m.swing("leaf", o, ax, deg);
            m.report("hinge_axis", #{ point: o, direction: ax, opened_by: deg });
        }
        n += 1;
    }
    m.add(fixed);
    m.report("door", #{ construction: cons, hardware: hw, hand: hand, leaves: leaves.len(), leaf: [L, zt - zb, c.tl], clear_width: if two { 2.0 * L + 4.0 } else { L }, open: open,
        colors: col });
    m
}
