//! Gameplay logic: the deterministic simulation core. Commands in, game
//! events out. Bevy-free by design.

mod player;
mod state;
mod unit;

pub use player::*;
pub use state::*;
pub use unit::*;
