//! Sum of simplex noise octaves, each with its own (scale, intensity).

use noise::{NoiseFn, Simplex};
use rand::Rng;

pub struct ComplexNoise {
    layers: Vec<(Simplex, f64, f64)>,
}

impl ComplexNoise {
    pub fn new(scales: &[(f64, f64)], rng: &mut impl Rng) -> Self {
        let layers = scales
            .iter()
            .map(|&(scale, intensity)| (Simplex::new(rng.random()), scale, intensity))
            .collect();
        Self { layers }
    }

    /// Samples 3D noise at a point; the caller scales unit-sphere positions so
    /// that one noise-space unit spans roughly one cell.
    pub fn at3(&self, p: [f64; 3]) -> f64 {
        self.layers
            .iter()
            .map(|(noise, scale, intensity)| {
                noise.get([p[0] * scale, p[1] * scale, p[2] * scale]) * intensity
            })
            .sum()
    }
}
