// PROTOTYPE. The pipe sizes of _conn.rhai as a set of gauge rings, one a DN. The room's router (connect.rs) reads the
// sizes from this generator's report, so the table lives in one place: _conn.rhai.
import "_conn" as c;
fn help() {
    #{ makes: "PROTOTYPE: a gauge ring for every pipe size there is, with the size table in its report (EN 1092-1 PN16)",
       units: "mm", fields: #{}, places: #{}, example: #{} }
}
fn make(s) {
    let m = model(); let x = 0.0; let rows = [];
    let steel = mat("M_Gauge", [0.6, 0.6, 0.62], 1.0, 0.4);
    for dn in c::dns() {
        let f = c::flange(dn);
        x += f.D / 2.0 + 20.0;
        m.add(lathe(`dn${dn.to_int()}`, steel, [x, 0.0, 0.0], [0.0, 0.0, 1.0], [[f.od / 2.0, 0.0], [f.D / 2.0, 0.0], [f.D / 2.0, f.C], [f.od / 2.0, f.C]], c::ns(f.D / 2.0)));
        x += f.D / 2.0;
        rows.push(#{ dn: dn, od: f.od, D: f.D, C: f.C, hub: f.hub, g: f.g, ff: f.ff, R: f.R, len: c::flange_len(f), valve: c::valve_len(f), reducer: c::reducer_len(dn) });
    }
    m.report("sizes", rows);
    m
}
