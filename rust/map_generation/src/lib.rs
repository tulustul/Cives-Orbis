//! Procedural map generation: terrain, climate and rivers. Outputs a plain
//! `MapData` description hydrated by `sim`.

mod complex_noise;
mod generator;
mod rivers;
mod tile_predicates;

pub use generator::{GeneratorOptions, generate_map};
pub use tile_predicates::{are_wetlands_possible, is_forestable};
