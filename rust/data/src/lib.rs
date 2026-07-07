//! Static game data: type definitions (units, buildings, techs, resources, …)
//! and loading them from data files.

mod corner;
mod map;
mod nations;
mod river;
mod tile;
mod units;

pub(crate) use nations::JsonItems;

pub use corner::*;
pub use map::*;
pub use nations::*;
pub use river::*;
pub use tile::*;
pub use units::*;
