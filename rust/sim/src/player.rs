//! Players: identity, nation-derived colors and map knowledge.

use std::collections::HashSet;

use data::CellId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlayerId(pub u32);

#[derive(Debug, Clone)]
pub struct Player {
    pub id: PlayerId,
    pub nation_id: String,
    /// `#rrggbb` hex colors copied from the nation (the TS `PlayerCore` reads
    /// `nation.colors` — players have no colors of their own).
    pub primary_color: String,
    pub secondary_color: String,
    /// Every cell this player has ever seen — permanent, only grows (the TS
    /// `exploredTiles`).
    pub explored_cells: HashSet<CellId>,
    /// Cells currently in view, recomputed from unit sight by
    /// [`crate::GameState::update_visibility`] (the TS `visibleTiles`).
    pub visible_cells: HashSet<CellId>,
}
