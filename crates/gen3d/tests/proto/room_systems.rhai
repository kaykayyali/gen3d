// PROTOTYPE. Draws what connect.rs planned for a room: every item of the plan is one fitting of _conn.rhai, placed in the
// room's own millimetres. The plan decides where; this file and _conn.rhai decide how it looks.
import "_lib" as lib;
import "_conn" as c;

fn help() {
    #{
        makes: "PROTOTYPE: the pipes, joints, supports, tray and cables of a room, from a plan (a list of items, each one fitting at a place)",
        units: "mm; the room's own frame",
        fields: #{ items: "list of {t: pipe | mate | joint | weld | saddle | reducer | valve | cap | sleeve | arm | hanger | tag | gully | cable | conduit | clip | bar, ...} (needed)" },
        places: #{},
        example: #{ items: [#{ t: "pipe", svc: "supply", r: 44.45, path: [[0, 0, 500], [1000, 0, 500]] }, #{ t: "mate", svc: "supply", dn: 80, o: [0, 0, 500], d: [1, 0, 0], cover: false },
                            #{ t: "valve", svc: "supply", dn: 80, o: [500, 0, 500], d: [1, 0, 0], w: [0, 0, 1] }, #{ t: "tag", svc: "supply", r: 44.45, o: [800, 0, 500], d: [1, 0, 0], n: [0, -1, 0] }] }
    }
}
// the paint of a service; a name is one colour
fn paint(svc) {
    switch svc {
        "supply" => mat("M_Pipe_Supply", [0.10, 0.36, 0.24], 0.3, 0.5),
        "discharge" => mat("M_Pipe_Discharge", [0.16, 0.33, 0.55], 0.3, 0.5),
        "outlet" => mat("M_Pipe_Outlet", [0.58, 0.60, 0.62], 0.6, 0.42),
        "drain" => mat("M_Pipe_Drain", [0.11, 0.11, 0.12], 0.4, 0.6),
        _ => mat("M_Pipe_Blank", [0.42, 0.43, 0.45], 0.8, 0.45)
    }
}
fn band(svc) {
    switch svc {
        "supply" => mat("M_Band_Supply", [0.85, 0.85, 0.80], 0.0, 0.6),
        "discharge" => mat("M_Band_Discharge", [0.90, 0.70, 0.10], 0.0, 0.6),
        "outlet" => mat("M_Band_Outlet", [0.10, 0.45, 0.25], 0.0, 0.6),
        _ => mat("M_Band_Other", [0.8, 0.8, 0.8], 0.0, 0.6)
    }
}
fn make(s) {
    lib::only(s, ["items"]);
    let bolt = mat("M_Bolt", [0.72, 0.73, 0.75], 1.0, 0.35); let rubber = mat("M_Gasket", [0.05, 0.05, 0.05], 0.0, 0.8);
    let red = mat("M_Handwheel", [0.65, 0.08, 0.06], 0.2, 0.5); let galv = mat("M_Support", [0.52, 0.54, 0.56], 0.7, 0.5);
    let plate = mat("M_Escutcheon", [0.80, 0.81, 0.82], 1.0, 0.3); let white = mat("M_Tag_Plate", [0.92, 0.92, 0.88], 0.0, 0.6); let ink = mat("M_Tag_Arrow", [0.04, 0.04, 0.05], 0.0, 0.6);
    let iron = mat("M_Gully_Iron", [0.20, 0.20, 0.21], 0.6, 0.6); let dark = mat("M_Gully_Pit", [0.02, 0.02, 0.02], 0.0, 0.9);
    let cable = mat("M_Cable", [0.03, 0.03, 0.035], 0.0, 0.7); let conduit = mat("M_Conduit", [0.62, 0.64, 0.66], 0.8, 0.4); let tray = mat("M_Tray", [0.66, 0.68, 0.70], 0.8, 0.45);
    let m = model(); let k = 0;
    for it in lib::need(s, "items") {
        k += 1; let tag = `${it.t}${k}`;
        switch it.t {
            "pipe" => m.add(tube(tag, paint(it.svc), it.path, it.r, c::ns(it.r))),
            // the half that meets a machine's own flange, with gasket and bolts; cover: a blind flange instead
            "mate" => {
                let f = c::flange(it.dn);
                m.add(c::flange_mate(tag, it.o, it.d, f, paint(it.svc), bolt, rubber, it.cover));
                if !it.cover { m.add(c::weld(`${tag}_weld`, paint(it.svc), c::at(it.o, it.d, c::flange_len(f)), it.d, f.od / 2.0)); }
            },
            // both halves, in the line: cover closes a dead end
            "joint" => {
                let f = c::flange(it.dn);
                m.add(c::flange_joint(tag, it.o, it.d, f, paint(it.svc), bolt, rubber, it.cover));
                m.add(c::weld(`${tag}_weld`, paint(it.svc), c::at(it.o, it.d, -c::flange_len(f)), it.d, f.od / 2.0));
            },
            "weld" => m.add(c::weld(tag, paint(it.svc), it.o, it.d, it.r)),
            "saddle" => m.add(c::saddle_weld(tag, paint(it.svc), it.o, it.along, it.d, it.rt, it.rb)),
            "reducer" => m.add(c::reducer(tag, paint(it.svc), it.o, it.d, it.big, it.small)),
            "valve" => m.add(c::gate_valve(tag, it.o, it.d, it.w, c::flange(it.dn), paint(it.svc), bolt, rubber, red)),
            "cap" => m.add(c::end_cap(tag, paint(it.svc), it.o, it.d, it.r)),
            "sleeve" => m.add(c::wall_sleeve(tag, it.o, it.d, it.r, it.wall, galv, plate)),
            "arm" => m.add(c::wall_arm(tag, it.o, it.n, it.a, it.len, it.pipes, galv, bolt)),
            "hanger" => m.add(c::rod_hanger(tag, it.o, it.d, it.r, it.top, galv, bolt)),
            "tag" => m.add(c::flow_tag(tag, it.o, it.d, it.n, it.r, band(it.svc), white, ink)),
            "gully" => m.add(c::gully(tag, it.o, iron, dark)),
            "cable" => m.add(tube(tag, cable, it.path, it.r, 8)),
            "conduit" => {
                m.add(tube(tag, conduit, it.path, it.r, 10));
                let n = it.path.len();
                m.add(lathe(`${tag}_bush_a`, conduit, it.path[0], vsub(it.path[1], it.path[0]), [[it.r - 1.0, -2.0], [it.r + 3.5, -2.0], [it.r + 3.5, 14.0], [it.r - 1.0, 14.0]], 10));
                m.add(lathe(`${tag}_bush_b`, conduit, it.path[n - 1], vsub(it.path[n - 2], it.path[n - 1]), [[it.r - 1.0, -2.0], [it.r + 3.5, -2.0], [it.r + 3.5, 14.0], [it.r - 1.0, 14.0]], 10));
            },
            "clip" => m.add(c::wall_clip(tag, it.o, it.n, it.d, it.r, it.off, galv)),
            // a plain bar of the tray or a support: from a to b, sy wide, sz high (n: its up)
            "bar" => { let d = vsub(it.b, it.a); m.add(c::bar(tag, if it.m == "tray" { tray } else { galv }, vmul(vadd(it.a, it.b), 0.5), vunit(d), it.n, vlen(d), it.sy, it.sz)); },
            _ => throw `room_systems: there is no item ${it.t}`
        }
    }
    m
}
