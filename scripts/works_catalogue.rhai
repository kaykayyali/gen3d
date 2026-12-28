// Every part generator of the old machine works, each made from its own example and stood in rows: the sheet to look at after a change, and the list of what there is. Row 1: block, bed, spring mount, crankcase, cylinder, camshaft housing, governor, lubricator, silencer, day tank. Row 2: flywheel, pedestal bearing, coupling, dynamo, winch, drip tray, valve chest, air vessel, plunger drive, fan ring. Row 3: riveted tank, knife switch, meter, fuse.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "scene", makes: "all old-works part generators stood in rows",
       units: "mm",
       fields: #{  },
       example: #{} }
}
fn make(s) {
    n::fields(s, []);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let rows = [["foundation_block", "bed_frame", "spring_mount", "crankcase", "engine_cylinder", "camshaft_housing", "flyball_governor", "lubricator", "silencer", "day_tank"], ["flywheel", "pedestal_bearing", "shaft_coupling", "dynamo", "hand_winch", "drip_tray", "valve_chest", "air_vessel", "plunger_drive", "fan_ring"], ["riveted_tank", "knife_switch", "panel_meter", "cartridge_fuse", "gate_valve", "grease_can", "rag", "tool_board", "floor_duct_cover"]];
    let need = #{ foundation_block: #{ size: [1200, 800, 350], pits: [[-200, 0, 260, 420, 240]] }, bed_frame: #{ length: 2160, plates: [[-900, 300], [0, 900], [860, 520]], mounts: [-1040, -330, 330, 1000] }, floor_duct_cover: #{ length: 1340 }, riveted_tank: #{ nozzles: [["hot", 1850, 1, 40], ["cold", 700, 1, 40]] } };
    let y = 0.0; let k = 0;
    for row in rows { let x = 0.0; let deep = 0.0;
        for g in row { k += 1; let part = gen(g, if need.contains(g) { need[g] } else { #{} }); let b = part.bounds(); let wx = b[1][0] - b[0][0];
            m.place(`p${k}_${g}`, part.moved([x - b[0][0], y - b[0][1], -b[0][2]])); x += wx + 220.0; deep = n::hi(deep, b[1][1] - b[0][1]); }
        y += deep + 500.0; }
    m
}
