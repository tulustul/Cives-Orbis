//! Procedural map generation: terrain, climate and rivers. Outputs a plain
//! `MapData` description hydrated by `sim`.

mod complex_noise;
mod generator;
mod rivers;
mod starting_locations;
mod tile_predicates;

pub use generator::{GeneratorOptions, generate_map};
pub use starting_locations::generate_starting_locations;
pub use tile_predicates::{are_wetlands_possible, is_forestable};
