//! Players: identity, nation-derived colors and map knowledge.

use std::collections::HashSet;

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
    /// Every tile this player has ever seen — permanent, only grows (the TS
    /// `exploredTiles`).
    pub explored_tiles: HashSet<(u32, u32)>,
    /// Tiles currently in view, recomputed from unit sight by
    /// [`crate::GameState::update_visibility`] (the TS `visibleTiles`).
    pub visible_tiles: HashSet<(u32, u32)>,
}
