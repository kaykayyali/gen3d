//! One quality setting for every curve. A generator knows its true circles, so a finer or coarser level is the same
//! generator run again with another chord tolerance (how far a flat facet may stray from the true curve, mm), never a
//! subdivision or a decimation of the mesh. Unset, every generator keeps the counts it was written with.
use std::sync::atomic::{AtomicU64, Ordering};

static TOL: AtomicU64 = AtomicU64::new(0);

pub const LEVELS: [(&str, f64); 3] = [("draft", 0.8), ("game", 0.2), ("hero", 0.02)];

/// The chord tolerance in mm, if one is set.
pub fn tol() -> Option<f64> { let t = f64::from_bits(TOL.load(Ordering::Relaxed)); (t > 0.0).then_some(t) }
pub fn set(tol: Option<f64>) { TOL.store(tol.unwrap_or(0.0).to_bits(), Ordering::Relaxed) }

/// Geometric & tertiary detail tier exposed to scripts: 0 = draft/styled low-poly, 1 = game/cartoony, 2 = hero/AAA.
pub fn detail_level() -> i64 {
    let art = crate::style::get();
    if matches!(art, crate::style::ArtStyle::Styled) || tol().is_some_and(|t| t >= 0.5) {
        0
    } else if matches!(art, crate::style::ArtStyle::Realistic) && tol().is_none_or(|t| t <= 0.05) {
        2
    } else {
        1
    }
}

/// Sides of a circle of radius r under the tolerance, 6 to 192, a multiple of 2.
fn circle(r: f64, t: f64) -> usize {
    let a = (1.0 - t / r.max(1e-3)).clamp(0.0, 1.0).acos().max(1e-3);
    (((std::f64::consts::PI / a).ceil() as usize + 1) / 2 * 2).clamp(8, 192)
}
/// Sides round a circle of radius r that a generator asked `n` for. Seven or fewer is a shape (a hex nut), not a curve.
pub fn sides(n: usize, r: f64) -> usize {
    let base = match tol() { Some(t) if n > 7 => circle(r, t), _ => n };
    match crate::style::get().sides_cap(r) {
        Some(cap) if n > 7 => base.min(cap).max(6),
        _ => base,
    }
}
/// Straight steps along an arc of radius r through `turn` radians, where a generator would use `n`.
pub fn steps(n: usize, r: f64, turn: f64) -> usize {
    let base = match tol() {
        Some(t) => { let full = circle(r, t) as f64; ((full * turn.abs() / std::f64::consts::TAU).ceil() as usize).max(2) }
        None => n,
    };
    match crate::style::get().sides_cap(r) {
        Some(cap) if n > 4 => {
            let max_steps = ((cap as f64 * turn.abs() / std::f64::consts::TAU).ceil() as usize).max(2);
            base.min(max_steps).max(2)
        }
        _ => base,
    }
}
