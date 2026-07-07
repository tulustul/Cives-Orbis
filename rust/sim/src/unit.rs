//! Units: instances of a `data::UnitDefinition` owned by a player.

use crate::PlayerId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UnitId(pub u32);

#[derive(Debug, Clone)]
pub struct Unit {
    pub id: UnitId,
    pub definition_id: String,
    pub player: PlayerId,
    pub tile: (u32, u32),
}
