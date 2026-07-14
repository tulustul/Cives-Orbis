//! Units: instances of a `data::UnitDefinition` owned by a player.

use data::CellId;

use crate::{PlayerId, UnitPath};

/// Action points are tracked in half-points: every terrain cost is a multiple
/// of 0.5 AP, so movement arithmetic stays in exact integers.
pub const HALF_AP_PER_AP: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UnitId(pub u32);

#[derive(Debug, Clone)]
pub struct Unit {
    pub id: UnitId,
    pub definition_id: String,
    pub player: PlayerId,
    pub cell: CellId,
    /// Action points left this turn, in half-points.
    pub ap_half_left: u32,
    /// Queued movement, consumed by [`crate::GameState::move_along_path`].
    pub path: Option<UnitPath>,
}

impl Unit {
    /// Full turn budget in half-points.
    pub fn max_ap_half(&self) -> u32 {
        let definition = data::unit_definitions()
            .get(&self.definition_id)
            .expect("unit definition missing");
        definition.action_points * HALF_AP_PER_AP
    }

    /// How far this unit sees, in cells (the TS `getVisibleTiles` range).
    pub fn sight_range(&self) -> u32 {
        let definition = data::unit_definitions()
            .get(&self.definition_id)
            .expect("unit definition missing");
        definition.sight_range
    }
}
