// Shared construction knowledge, human ergonomics, modular architectural grids, and multi-style proportion rules
// (D-14: encode why real things look recognizable and work physically in one reusable place).
// Private helper module — not a public generator.

// ---- Human ergonomics & architectural clearances (mm) ----
fn seat_h() { 450.0 }
fn desk_h() { 750.0 }
fn bench_h() { 900.0 }
fn handle_h() { 1000.0 }
fn handrail_h() { 1020.0 }
fn door_w() { 900.0 }
fn door_h() { 2100.0 }
fn headroom_min() { 2100.0 }
fn stair_rise() { 175.0 }
fn stair_run() { 270.0 }
fn ladder_width() { 420.0 }
fn ladder_rung_pitch() { 300.0 }
fn ladder_standoff() { 170.0 }
fn ladder_cage_start() { 2150.0 }
fn grip_dia() { 32.0 }

// ---- Modular architectural grid (mm) ----
fn bay_w() { 4000.0 }
fn bay_h() { 3600.0 }
fn wall_t() { 250.0 }
fn slab_t() { 200.0 }

// ---- Multi-style proportion helpers (realistic -> styled -> cartoony) ----
fn style_scale(real_val, styled_mul, cartoony_mul) {
    switch art_style() {
        "styled" => real_val * styled_mul,
        "cartoony" => real_val * cartoony_mul,
        _ => real_val
    }
}

fn style_count(real_n, styled_n, cartoony_n) {
    switch art_style() {
        "styled" => styled_n,
        "cartoony" => cartoony_n,
        _ => real_n
    }
}

fn trim_scale() { style_scale(1.0, 1.35, 1.70) }
fn hardware_scale() { style_scale(1.0, 1.35, 1.75) }

// Detail tier gates driven by `detail_level()` (0 = draft/styled, 1 = game/cartoony, 2 = hero/AAA).
fn is_hero() { detail_level() >= 2 }
fn is_med() { detail_level() >= 1 }
fn is_low() { detail_level() == 0 }

fn circle_sides(r) {
    let base = if r > 350.0 { 28 } else if r > 120.0 { 24 } else { 16 };
    switch art_style() {
        "cartoony" => if base > 14 { 14 } else { 10 },
        "styled" => if base > 18 { 18 } else { 12 },
        _ => base
    }
}

// Regular 2D circle polygon (CCW) centred at (cx, cy) with radius r.
fn circle_poly(cx, cy, r, steps) {
    let n = if steps < 6 { 6 } else { steps };
    let pts = [];
    for i in 0..n {
        let a = 2.0 * PI() * i.to_float() / n.to_float();
        pts.push([cx + r * a.cos(), cy + r * a.sin()]);
    }
    pts
}
