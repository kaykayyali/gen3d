//! Independent artistic style policy (separate from thematic `style` in `compose` and geometric `quality` chord tolerance).
//! Realistic preserves exact existing gen3d behavior; Styled targets crisp faceted low-poly (Animpic/Synty);
//! Cartoony targets smooth chunky stylized silhouettes.
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ArtStyle {
    #[default]
    Realistic = 0,
    Styled = 1,
    Cartoony = 2,
}

impl ArtStyle {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "realistic" | "real" => Ok(Self::Realistic),
            "styled" | "stylized" | "lowpoly" => Ok(Self::Styled),
            "cartoony" | "cartoon" | "toon" => Ok(Self::Cartoony),
            other => Err(format!("art-style {other} is not known: realistic, styled or cartoony")),
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Realistic => "realistic",
            Self::Styled => "styled",
            Self::Cartoony => "cartoony",
        }
    }
    pub fn default_atlas(self) -> bool {
        !matches!(self, Self::Realistic)
    }
    /// Crease angle threshold in degrees for Part::normals().
    pub fn crease_deg(self) -> f64 {
        match self {
            Self::Realistic => 40.0,
            Self::Styled => 5.0,
            Self::Cartoony => 65.0,
        }
    }
    /// Maximum round-curve sides for curved surfaces (n > 7); None keeps quality::sides untouched.
    pub fn sides_cap(self, r: f64) -> Option<usize> {
        match self {
            Self::Realistic => None,
            Self::Styled => Some(if r > 150.0 { 10 } else { 8 }),
            Self::Cartoony => Some(if r > 150.0 { 16 } else { 12 }),
        }
    }
    /// Slab bevel radius & quarter-round step count: (radius, steps).
    pub fn slab_bevel(self, bevel: f64, min_dim: f64) -> (f64, usize) {
        match self {
            Self::Realistic => (bevel.clamp(0.0, 0.45 * min_dim), 4),
            Self::Styled => ((bevel * 1.6).clamp(0.0, 0.42 * min_dim), 1),
            Self::Cartoony => ((bevel * 2.0).clamp(0.0, 0.45 * min_dim), 3),
        }
    }
}

static STYLE: AtomicU8 = AtomicU8::new(0);

pub fn get() -> ArtStyle {
    match STYLE.load(Ordering::Relaxed) {
        1 => ArtStyle::Styled,
        2 => ArtStyle::Cartoony,
        _ => ArtStyle::Realistic,
    }
}

pub fn set(s: ArtStyle) {
    STYLE.store(s as u8, Ordering::Relaxed);
}
