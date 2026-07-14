//! Static game data: type definitions (units, buildings, techs, resources, …),
//! loading them from data files, and the spherical cell grid the world lives on.

mod grid;
mod map;
mod nations;
mod river;
mod tile;
mod units;

pub(crate) use nations::JsonItems;

pub use grid::*;
pub use map::*;
pub use nations::*;
pub use river::*;
pub use tile::*;
pub use units::*;
