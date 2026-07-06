use noise::{NoiseFn, Simplex};
use rand::Rng;

/// Sum of simplex noise octaves, each with its own (scale, intensity).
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

    pub fn at(&self, x: f64, y: f64) -> f64 {
        self.layers
            .iter()
            .map(|(noise, scale, intensity)| noise.get([x * scale, y * scale]) * intensity)
            .sum()
    }
}
