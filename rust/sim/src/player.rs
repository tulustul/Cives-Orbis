//! Players: identity and nation-derived colors.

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
}
