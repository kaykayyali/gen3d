// Sockets and glowing bulbs along a path, sized to fit: marquee and sign lights, a string of lamps, a lit border.
// The sockets stand on z = 0 and point +z; turn the whole row with the item's site. Bulbs never touch.
import "_lib" as lib;

fn help() {
    #{
        role: "sub_assembly", makes: "a row of metal sockets with glowing bulbs along a line, an arc or round a rectangle, never touching",
        units: "mm; the row lies in the x-y plane centred on the origin, sockets on z = 0 pointing +z; a line runs along x, an arc is centred on its circle's middle and opens about +y",
        fields: #{
            path: "line, arc or border (needed)",
            size: "line [length]; arc [radius, degrees 10 to 360]; border [width, height] (needed)",
            count: "how many bulbs, 1 to 120; give count or pitch, not both",
            pitch: "distance between bulb centres along the path; border and a full circle round it off to fit evenly",
            bulb: "bulb radius, 2 to 100; default from the spacing, or 8",
            socket: "height of the cup under each bulb, 0 for none; default 0.8 x bulb",
            colour: "[r, g, b] 0 to 1; default warm white [1, 0.82, 0.5]",
            glow: "emission strength 0.5 to 20; default 4"
        },
        places: #{ row: "the row's middle, facing +z, as big as the row (bulb_<n> for each bulb, same direction)" },
        example: #{ path: "arc", size: [300, 140], count: 9, bulb: 12, socket: 10, colour: [1.0, 0.8, 0.4], glow: 5 }
    }
}

// where the s-th mm along the path lies; closed paths wrap
fn at(kind, size, s) {
    if kind == "line" { return [s - size[0] / 2.0, 0.0]; }
    if kind == "arc" {
        let a = -lib::rad(size[1]) / 2.0 + s / size[0];
        return [size[0] * a.sin(), size[0] * a.cos()];
    }
    let w = size[0]; let h = size[1];
    let t = (s + w / 2.0) % (2.0 * (w + h));
    if t < w { [t - w / 2.0, -h / 2.0] }
    else if t < w + h { [w / 2.0, t - w - h / 2.0] }
    else if t < 2.0 * w + h { [w / 2.0 - (t - w - h), h / 2.0] }
    else { [-w / 2.0, h / 2.0 - (t - 2.0 * w - h)] }
}
fn total(kind, size) {
    if kind == "line" { size[0] } else if kind == "arc" { size[0] * lib::rad(size[1]) } else { 2.0 * (size[0] + size[1]) }
}
fn closed(kind, size) { kind == "border" || (kind == "arc" && size[1] >= 359.99) }

// n bulbs at the given pitch (0 spreads them over the path); [start, step]
fn layout(kind, size, n, pitch, br) {
    let len = total(kind, size);
    if closed(kind, size) { let st = len / n; return [0.0, st]; }
    let free = len - 2.0 * br;
    let st = if pitch > 0.0 { pitch } else if n > 1 { free / (n - 1) } else { 0.0 };
    [br + (free - st * (n - 1)) / 2.0, st]
}
// the smallest distance between neighbouring bulbs for n of them, negative when they do not fit on the path
fn gap(kind, size, n, pitch, br) {
    let l = layout(kind, size, n, pitch, br);
    if l[0] < br - 0.001 && !closed(kind, size) { return -1.0; }
    let ps = [];
    for i in 0..n { ps.push(at(kind, size, l[0] + l[1] * i)); }
    let m = 1.0e9;
    let top = if closed(kind, size) { n } else { n - 1 };
    for i in 0..top {
        let a = ps[i]; let b = ps[(i + 1) % n];
        let d = ((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1])).sqrt();
        if d < m { m = d; }
    }
    m
}

fn make(s) {
    lib::only(s, ["path", "size", "count", "pitch", "bulb", "socket", "colour", "glow"]);
    let kind = lib::one_of("path", lib::need(s, "path"), ["line", "arc", "border"]);
    let sz = lib::need(s, "size");
    let want = if kind == "line" { 1 } else { 2 };
    if type_of(sz) != "array" || sz.len() != want { throw `size for a ${kind} is ${if kind == "line" { "[length]" } else if kind == "arc" { "[radius, degrees]" } else { "[width, height]" }}`; }
    let size = [];
    for v in sz { size.push(num(v)); }
    if kind == "line" { lib::within("length", size[0], 10.0, 20000.0); }
    else if kind == "arc" { lib::within("radius", size[0], 10.0, 10000.0); lib::within("degrees", size[1], 10.0, 360.0); }
    else { lib::within("width", size[0], 10.0, 10000.0); lib::within("height", size[1], 10.0, 10000.0); }
    if s.contains("count") == s.contains("pitch") { throw "give exactly one of count or pitch"; }
    let len = total(kind, size);
    let pitch0 = if s.contains("pitch") { lib::within("pitch", num(s.pitch), 2.0, 5000.0) } else { 0.0 };
    let n = 0;
    if s.contains("count") {
        let c = lib::within("count", num(s.count), 1.0, 120.0);
        if c != c.floor() { throw "count must be a whole number"; }
        n = c.to_int();
    } else {
        n = if closed(kind, size) { (len / pitch0 + 0.001).floor().to_int() } else { ((len - 0.0) / pitch0 + 0.001).floor().to_int() };
        if n < 1 { throw `pitch ${pitch0} is longer than the path (${lib::round1(len)}); use a pitch under ${lib::round1(len)}`; }
    }
    let br = lib::within("bulb", num(lib::or(s, "bulb", lib::clamp(0.4 * (if pitch0 > 0.0 { pitch0 } else { len / lib::hi(1, n) }), 2.0, 40.0))), 2.0, 100.0);
    // open paths: the bulbs sit inside the ends, so a pitch fits only as many as the free length takes
    if pitch0 > 0.0 && !closed(kind, size) { n = lib::hi(1, ((len - 2.0 * br) / pitch0 + 0.001).floor().to_int() + 1); }
    if n > 120 { throw `${n} bulbs is more than 120: use a larger pitch or fewer`; }
    let sh = lib::within("socket", num(lib::or(s, "socket", 0.8 * br)), 0.0, 4.0 * br);
    let col = lib::or(s, "colour", [1.0, 0.82, 0.5]);
    if type_of(col) != "array" || col.len() != 3 { throw "colour is [r, g, b], each 0 to 1"; }
    for c in col { lib::within("colour", c, 0.0, 1.0); }
    let k = lib::within("glow", num(lib::or(s, "glow", 4.0)), 0.5, 20.0);

    // the bulbs must not touch (5% clear), and n must fit the path
    let need = 2.0 * br * 1.05;
    if gap(kind, size, n, pitch0, br) < need {
        let best = 0;
        for m in 1..=120 { if m > 1 && gap(kind, size, m, 0.0, br) < need { break; } best = m; }
        let what = if kind == "line" { "a line" } else if kind == "arc" { "an arc" } else { "this border" };
        let at_p = if pitch0 > 0.0 { ` at pitch ${pitch0} (bulbs ${lib::round1(need)} apart at the least)` } else { "" };
        throw `${n} bulbs of radius ${br} do not fit on ${what} ${lib::round1(len)} long${at_p}: the most that fits is ${best}; use count ${best}, a pitch of ${lib::round1(need)} or more, or a smaller bulb`;
    }

    let l = layout(kind, size, n, pitch0, br);
    let steel = mat("M_Bulb_Socket", [0.6, 0.58, 0.52], 1.0, 0.4);
    let light = glow("M_Bulb_Glow", col, k);
    let m = model();
    let top = 0.0;
    let o = [-1000000.0, -1000000.0]; let q = [1000000.0, 1000000.0];
    for i in 0..n {
        let p = at(kind, size, l[0] + l[1] * i);
        if sh > 0.0 {
            let rr = 0.85 * br;
            m.add(lathe(`socket_${i}`, steel, [p[0], p[1], 0.0], [0.0, 0.0, 1.0], [[0.0, 0.0], [0.8 * rr, 0.0], [rr, 0.12 * sh], [rr, 0.75 * sh], [1.05 * rr, sh], [0.7 * rr, sh], [0.0, sh]]));
        }
        let z = if sh > 0.0 { sh + 0.7 * br } else { br };
        m.add(ball(`bulb_${i}`, light, [p[0], p[1], z], br));
        m.site(`bulb_${i}`, [0.0, 0.0, 1.0], [p[0], p[1], z + br], [2.0 * br, 2.0 * br]);
        top = z + br;
        if p[0] - br < q[0] { q[0] = p[0] - br; } if p[1] - br < q[1] { q[1] = p[1] - br; }
        if p[0] + br > o[0] { o[0] = p[0] + br; } if p[1] + br > o[1] { o[1] = p[1] + br; }
    }
    m.site("row", [0.0, 0.0, 1.0], [(o[0] + q[0]) / 2.0, (o[1] + q[1]) / 2.0, top], [o[0] - q[0], o[1] - q[1]]);
    m.report("count", n);
    m.report("pitch_mm", lib::round1(l[1]));
    m.report("height_mm", lib::round1(top));
    m
}
